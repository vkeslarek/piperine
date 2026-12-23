"""Translates ngspice-47's `tests/hisim/{nmos,pmos}/qaSpec` into twins of the HiSIM 2 matrix (T140).

Each DC test: every value of its biasList at 27 C, and the middle value at -55 C and 150 C (the test's temperature list).
Each acVd test: three points of its V(d) sweep (first, middle, last) at 27 C and the middle one at the other temperatures,
driven at the gate and at the drain; G(d,g), G(d,d), C(g,s), C(g,d) are read as the admittances i(vd), i(vg), i(vs).
Each acFreq test: its own frequency sweep at each temperature, driven at the gate; C(g,g), C(g,s), C(g,d) are read as the
admittances i(vg), i(vs), i(vd).
Each noise test, N(g): the gate fed from the QA gate bias through 1 kOhm, the output noise at the gate, at every value of
its biasList (the QA deck reads the gate's noise current; the resistor turns it into a voltage both sides print).
The pmos qaSpec gives its own negated biases and the pmos card, so its twins are written unsigned.
"""
import os, re
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6))  # the repository root
NGSPICE = os.environ.get('NGSPICE_SOURCE', os.path.expanduser('~/Git/ngspice-47'))  # ngspice-47's source tree, read only

QUANTITY = {'d': 'i(vd)', 'g': 'i(vg)', 's': 'i(vs)', 'b': 'i(vb)'}


def parse(pol):
    path = os.path.join(NGSPICE, f'tests/hisim/{pol}/qaSpec')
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
            current['sweep'] = (node, [round(float(x), 6) for x in values.split(',')])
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
    return {27.0: '27', -55.0: 'm55', 150.0: '150'}.get(temp, tag(temp))


def slug(name):
    return re.sub(r'[^a-z0-9]+', '_', name.lower()).strip('_')


# The QA cells that repeat another test's: in ngspice-47 each agrees with the cell of the test named, at the same bias and
# temperature, within the contract of its quantities everywhere (measured; the selector or parameter it sets acts on no
# compared quantity of that analysis at that bias), so a twin could not tell them apart and the matrix leaves them out.
# Each entry: the test repeated, and per polarity the values of the test's biasList left out (None: every cell).
ALL = {'nmos': None, 'pmos': None}
SAME_AS = {
    '22_dcSweep_CORBNET=1': ('21_dcSweep_CORBNET=0', ALL),  # the card's body resistances (tens of Ohm) carry uA in DC
    '19_dcSweep_CORG=0': ('20_dcSweep_CORG=1', ALL),  # the gate resistance is no DC element
    # GIDL acts only at the nmos V(g) = 0.4 V sweep; the WPE densities of the QA (nsubcwpe = 1e-16) act at the low gate biases
    '12_dcSweep_COGIDL=1': ('20_dcSweep_CORG=1', {'nmos': [0.6, 0.8, 1.0, 1.2, 1.5, 1.8], 'pmos': None}),
    '16_dcSweep_WPE': ('20_dcSweep_CORG=1', {'nmos': [1.5, 1.8], 'pmos': [-1.8]}),
    **{name: ('45_acFreq_COOVLP=1', ALL) for name in (
        '46_acFreq_COISUB=0', '48_acFreq_COIIGS=0', '50_acFreq_COGIDL=0', '51_acFreq_COGIDL=1', '52_acFreq_COSTI=0', '53_acFreq_COSTI=1',
        '55_acFreq_COADOV=1', '56_acFreq_CONQS=0', '57_acFreq_CONQS=1', '60_acFreq_CORBNET=0', '61_acFreq_CORBNET=1',
        '62_acFreq_COFLICK=0', '63_acFreq_COFLICK=1', '64_acFreq_COTHRML=0', '65_acFreq_COTHRML=1', '66_acFreq_COIGN=0', '67_acFreq_COIGN=1',
        '68_acFreq_WPE', '69_acFreq_CODFM=0')},
}

# The QA tests whose selector is off while the parameters it gates are set: their values repeat another test's, but no other
# cell sets those parameters with the selector off, so a module that read them regardless would pass every other cell; each
# is kept at one point per polarity (the value of its biasList, at its first temperature), where the test of the selector on
# differs from it by more than the contract (measured in ngspice-47).
# Their values equal those of the test named in SAME_AS before (21, 20, 45): that is what a module which honours the selector gives.
ONE_POINT = {
    '6_dcSweep_COISUB=0': ({'nmos': 1.0, 'pmos': -1.0}, '21_dcSweep_CORBNET=0'),  # sub1, sub2l, svgs, svds, slg, svbs set; QA 7 is the same with coisub 1
    '23_dcSweep_CODFM=0': ({'nmos': 1.0, 'pmos': -1.0}, '20_dcSweep_CORG=1'),  # the instance's nsubcdfm; QA 24 is the same with codfm 1
    '58_acFreq_CORG=0': ({'nmos': None, 'pmos': None}, '45_acFreq_COOVLP=1'),  # rshg and the instance's ngcon in AC; QA 59 is the same with corg 1
}


def write(G):
    """Writes every QA twin of both polarities but the repeats of `SAME_AS`; the cells, and the refused tests with their reasons."""
    rows, notes = [], []
    for pol in ('nmos', 'pmos'):
        for test in parse(pol):
            rows += write_test(G, pol, test)
    return rows, notes


def write_test(G, pol, test):
    name = test['name']
    unknown = [k for k, v in test['model'] if k not in G.KNOWN]
    if unknown:
        raise SystemExit(f'{name}: {unknown} are no parameters of Hisim2')
    overrides = dict(test['model'])
    instance = {k: v for k, v in test['instance'].items() if k not in ('l', 'w')}
    l, w = test['instance'].get('l', G.L0), test['instance'].get('w', G.W0)
    model_text = ', '.join(f'{k} = {G.cir_value(k, v)}' for k, v in test['model']) or 'the card as given'
    geometry = f'W = {w*1e6:g} um, L = {l*1e9:g} nm' + ''.join(f', {k} = {G.number(v)}' for k, v in instance.items())
    outputs = test['outputs']
    temps = test['temperature']
    first = 27.0 if 27.0 in temps else temps[0]
    others = [t for t in temps if t != first and name not in ONE_POINT]
    rows = []
    case_slug = f'qa_{slug(name)}'
    repeated = SAME_AS[name][1][pol] if name in SAME_AS else []
    if repeated is None:
        return rows

    def emit(case_name, condition, bias, analysis, cells, temp, ac=None, kind='direct', resistor=100.0):
        case = G.Case(case_name, condition, kind=kind, bias=bias, analysis=analysis, overrides=overrides, instance=instance, cells=cells,
                      temp=None if temp == 27.0 else temp, l=l, w=w, ac=ac, base_card=test['card'], signed=False, resistor=resistor)
        rows.extend(G.write_case(case, pol))

    base = {f'v{node}': value for node, value in test['biases'].items()}
    if 'freq' not in test and all(o.startswith('I(') for o in outputs):
        node, (start, stop, step) = test['sweep']
        quantities = [QUANTITY[o[2]] for o in outputs]
        if 'i(vd)' not in quantities:  # the drain current too, so a test whose own outputs its selector turns off still holds the bias
            quantities.append('i(vd)')
        values = test['list'][1] if 'list' in test else [None]
        if name in ONE_POINT:
            values = [ONE_POINT[name][0][pol]]
        middle = values[len(values) // 2]
        for temp in [first] + others:
            for value in (values if temp == first else [middle]):
                if value in repeated:
                    continue
                bias = dict(base)
                label = ''
                if value is not None:
                    bias[f'v{test["list"][0]}'] = value
                    label = f'_v{test["list"][0]}{tag(value)}'
                fixed = ', '.join(f'V({k[1:]}) = {G.number(v)}' for k, v in sorted(bias.items()))
                emit(f'{case_slug}{label}_t{ttag(temp)}', f'tests/hisim {name}: {", ".join(outputs)} over V({node}) from {G.number(start)} to {G.number(stop)} V at {fixed}, {temp:g} C; {geometry}; {model_text}',
                     bias, G.dc(f'v{node}', start, stop, step), [(quantities, 'DC_CURRENT')], temp)
    elif 'freq' not in test:
        node, (start, stop, step) = test['sweep']
        points = [start, round((start + stop) / 2, 6), stop]
        for temp in [first] + others:
            for value in (points if temp == first else [points[1]]):
                for drive in ('g', 'd'):
                    bias = dict(base) | {f'v{node}': float(value)}
                    fixed = ', '.join(f'V({k[1:]}) = {G.number(v)}' for k, v in sorted(bias.items()))
                    emit(f'{case_slug}_v{node}{tag(value)}_t{ttag(temp)}_{drive}', f'tests/hisim {name}: {", ".join(outputs)} as the admittances from the {"gate" if drive == "g" else "drain"} at {fixed}, {temp:g} C (one point of the QA sweep of V({node})); {geometry}; {model_text}',
                         bias, ('ac', 'dec 1 1e6 1e9'), [(['i(vd)', 'i(vg)', 'i(vs)'], 'AC_MAGNITUDE')], temp, ac=f'v{drive}')
    elif all(o.startswith('C(') for o in outputs):
        fixed = ', '.join(f'V({k[1:]}) = {G.number(v)}' for k, v in sorted(base.items()))
        for temp in [first] + others:
            emit(f'{case_slug}_t{ttag(temp)}', f'tests/hisim {name}: {", ".join(outputs)} over {test["freq"]} at {fixed}, {temp:g} C, as the admittances from the gate; {geometry}; {model_text}',
                 base, ('ac', test['freq']), [(['i(vg)', 'i(vs)', 'i(vd)'], 'AC_MAGNITUDE')], temp, ac='vg')
    else:
        node, values = test['list']
        for temp in [first] + others:
            for value in values:
                bias = dict(base) | {f'v{node}': value}
                emit(f'{case_slug}_v{node}{tag(value)}_t{ttag(temp)}', f'tests/hisim {name}: {", ".join(outputs)} over {test["freq"]} at V({node}) = {G.number(value)} V, V(d) = {G.number(bias["vd"])} V, {temp:g} C, the gate fed through 1 kOhm and its noise voltage read (the QA deck reads the gate noise current); {geometry}; {model_text}',
                     bias, ('noise', test['freq']), [(['onoise', 'onoise_total'], 'NOISE')], temp, kind='noise_gate', resistor=1000.0)
    return rows
