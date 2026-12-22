"""Translates ngspice-47's `tests/hisimhv{1,2}/{nmos,pmos}/qaSpec` into twins of the HiSIM_HV matrix (T143).

Each DC test: every value of its biasList at 27 C, and the middle value at each other temperature of its list.
Each AC test with a bias sweep: three points of the sweep (first, middle, last) at 27 C and the middle one at each other
temperature, driven at the gate and at the drain. Each acFreq test: its frequency sweep, driven at the gate.
Each noise test: every value of its biasList, the drain fed through 100 Ohm from the QA's drain bias.
"""
import os, re
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6))  # the repository root
NGSPICE = os.environ.get('NGSPICE_SOURCE', os.path.expanduser('~/Git/ngspice-47'))  # ngspice-47's source tree, read only

QUANTITY = {'d': 'i(vd)', 'g': 'i(vg)', 's': 'i(vs)', 'b': 'i(vb)'}


def parse(gen, pol):
    path = os.path.join(NGSPICE, f'tests/hisimhv{gen}/{pol}/qaSpec')
    text = open(path).read()
    general = re.search(r'^temperature\s+(.+)$', text.split('// Specific tests')[0], re.M)
    temps = [float(x) for x in general.group(1).split()]
    tests = []
    current = None
    for line in text.split('// Specific tests')[1].split('\n'):
        words = line.split()
        if not words or words[0].startswith('//'):
            continue
        key, rest = words[0], words[1:]
        if key == 'test':
            current = {'name': rest[0], 'temperature': temps, 'biases': {}, 'model': [], 'instance': {}, 'card': False}
            tests.append(current)
        elif key == 'temperature':
            current['temperature'] = [float(x) for x in rest]
        elif key == 'biases':
            for w in rest:
                node, value = re.match(r'V\((\w+)\)=(\S+)', w).groups()
                current['biases'][node] = float(value)
        elif key == 'biasList':
            node, values = re.match(r'V\((\w+)\)=(\S+)', rest[0]).groups()
            current['list'] = (node, [float(x) for x in values.split(',')])
        elif key == 'biasSweep':
            node, values = re.match(r'V\((\w+)\)=(\S+)', rest[0]).groups()
            current['sweep'] = (node, [float(x) for x in values.split(',')])
        elif key == 'outputs':
            current['outputs'] = rest
        elif key == 'freq':
            current['freq'] = ' '.join(rest)
        elif key == 'instanceParameters':
            for w in rest:
                k, v = w.split('=')
                current['instance'][k.lower()] = float(v)
        elif key == 'modelParameters':
            for w in rest:
                if w.startswith('parameters/'):
                    current['card'] = True
                else:
                    k, v = w.split('=')
                    current['model'].append((k.lower(), float(v)))
    return tests


def tag(value):
    text = f'{abs(value):g}'.replace('.', 'p')
    return ('m' if value < 0 else '') + text


def ttag(temp):
    return {27.0: '27', -50.0: 'm50', 150.0: '150'}.get(temp, tag(temp))


def write(gen, G):
    """Writes every QA twin of both polarities; the cells, and the refused tests with their reasons."""
    rows, notes = [], []
    for pol in ('nmos', 'pmos'):
        for test in parse(gen, pol):
            rows += write_test(gen, G, pol, test, notes if pol == 'nmos' else [])
    return rows, notes


def write_test(gen, G, pol, test, notes):
    name = test['name']
    known = [(k, v) for k, v in test['model'] if k in G.KNOWN]
    unknown = [k for k, v in test['model'] if k not in G.KNOWN]
    overrides = dict(known)
    instance = {k: v for k, v in test['instance'].items() if k not in ('l', 'w')}
    l, w = test['instance'].get('l', G.L0), test['instance'].get('w', G.W0)
    model_text = ', '.join(f'{k} = {G.cir_value(k, v)}' for k, v in known) or 'the card as given'
    if not test['card']:
        model_text += ', no card (every other parameter at its default)'
    if unknown:
        model_text += f'; {", ".join(unknown)} left out (ngspice-47 hisimhv{gen} has no such parameter and ignores it)'
    geometry = f'W = {w*1e6:g} um, L = {l*1e6:g} um' + ''.join(f', {k} = {G.number(v)}' for k, v in instance.items())
    outputs = test['outputs']
    temps = test['temperature']
    first = 27.0 if 27.0 in temps else temps[0]
    others = [t for t in temps if t != first]
    rows = []

    def emit(case_name, condition, bias, analysis, cells, temp, ac=None, kind='direct'):
        case = G.Case(case_name, condition, kind=kind, bias=bias, analysis=analysis, overrides=overrides, instance=instance, cells=cells,
                      temp=None if temp == 27.0 else temp, l=l, w=w, ac=ac, base_card=test['card'], signed=False)
        rows.extend(G.write_case(case, pol))

    base = {f'v{node}': value for node, value in test['biases'].items()}
    if 'freq' not in test and all(o.startswith('I(') for o in outputs):
        node, (start, stop, step) = test['sweep']
        quantities = [QUANTITY[o[2]] for o in outputs]
        values = test['list'][1] if 'list' in test else [None]
        middle = values[len(values) // 2]
        for temp in [first] + others:
            for value in (values if temp == first else [middle]):
                bias = dict(base)
                label = ''
                if value is not None:
                    bias[f'v{test["list"][0]}'] = value
                    label = f'_v{test["list"][0]}{tag(value)}'
                fixed = ', '.join(f'V({k[1:]}) = {G.number(v)}' for k, v in sorted(bias.items()))
                emit(f'qa_{name.lower()}{label}_t{ttag(temp)}', f'tests/hisimhv{gen} {name}: {", ".join(outputs)} over V({node}) from {G.number(start)} to {G.number(stop)} V at {fixed}, {temp:g} C; {geometry}; {model_text}',
                     bias, G.dc(f'v{node}', start, stop, step), [(quantities, 'DC_CURRENT')], temp)
    elif 'freq' not in test:
        node, (start, stop, step) = test['sweep']
        stop = round(stop)
        points = [start, (5.0 if node == 'g' else 10.0) * (1 if stop > 0 else -1), stop]
        for temp in [first] + others:
            for value in (points if temp == first else [points[1]]):
                for drive in ('g', 'd'):
                    bias = dict(base) | {f'v{node}': float(value)}
                    fixed = ', '.join(f'V({k[1:]}) = {G.number(v)}' for k, v in sorted(bias.items()))
                    quantities = ['i(vd)', 'i(vg)', 'i(vs)']
                    emit(f'qa_{name.lower()}_v{node}{tag(value)}_t{ttag(temp)}_{drive}', f'tests/hisimhv{gen} {name}: {", ".join(outputs)} as the admittances from the {"gate" if drive == "g" else "drain"} at {fixed}, {temp:g} C (one point of the QA sweep of V({node})); {geometry}; {model_text}',
                         bias, ('ac', 'dec 1 1e6 1e9'), [(quantities, 'AC_MAGNITUDE')], temp, ac=f'v{drive}')
    elif all(o.startswith('C(') for o in outputs):
        fixed = ', '.join(f'V({k[1:]}) = {G.number(v)}' for k, v in sorted(base.items()))
        for temp in [first] + others:
            emit(f'qa_{name.lower()}_t{ttag(temp)}', f'tests/hisimhv{gen} {name}: {", ".join(outputs)} over {test["freq"]} at {fixed}, {temp:g} C, as the admittances from the gate; {geometry}; {model_text}',
                 base, ('ac', test['freq']), [(['i(vg)', 'i(vs)', 'i(vd)'], 'AC_MAGNITUDE')], temp, ac='vg')
    else:
        node, values = test['list']
        for temp in [first] + others:
            for value in values:
                bias = dict(base) | {f'v{node}': value}
                emit(f'qa_{name.lower()}_v{node}{tag(value)}_t{ttag(temp)}', f'tests/hisimhv{gen} {name}: N(d) over {test["freq"]} at V({node}) = {G.number(value)} V, {temp:g} C, the drain fed from {G.number(bias["vd"])} V through 100 Ohm (the QA deck holds it at that value); {geometry}; {model_text}',
                     bias, ('noise', test['freq']), [(['onoise', 'onoise_total'], 'NOISE')], temp, kind='noise')
    return rows
