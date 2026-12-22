"""Translates ngspice-47's `tests/hisimhv{1,2}/{nmos,pmos}/qaSpec` into twins of the HiSIM_HV matrix (T143).

Each DC test: every value of its biasList at 27 C, and the middle value at each other temperature of its list.
Each AC test with a bias sweep: three points of the sweep (first, middle, last) at 27 C and the middle one at each other
temperature, driven at the gate and at the drain. Each acFreq test: its frequency sweep, driven at the gate.
Each noise test: every value of its biasList, the drain fed through 100 Ohm from the QA's drain bias.
A QA point in LEFT_OUT is not written: its test's parameters move none of its quantities above the contract's floor, so it
answers what another point answers; the matrix header names each with its reason (ngspice-47 runs, sm-f fix round 1).
"""
import os, re
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6))  # the repository root
NGSPICE = os.environ.get('NGSPICE_SOURCE', os.path.expanduser('~/Git/ngspice-47'))  # ngspice-47's source tree, read only

QUANTITY = {'d': 'i(vd)', 'g': 'i(vg)', 's': 'i(vs)', 'b': 'i(vb)'}

# (the pattern of the twin names left out, the gens it holds for, the reason), measured by putting each parameter of the test
# back to the card's value in ngspice-47 and comparing the point's quantities under its contract
JUNCTION_AREAS = ('dcSw_Id1_vb0_jd and dcSw_ld2 are dcSw_Id1_vb0 with the junction areas: at vbs = 0 the reverse junction '
                  'current they add to I(d) is at most 1.25e-17 A, under the floor of DC_CURRENT, so their points answer what '
                  'the points of dcSw_Id1_vb0 answer')
LEFT_OUT = [
    (r'qa_dcsw_(id1_vb0_jd|ld2)_', (1, 2), JUNCTION_AREAS),
    (r'qa_dcsw_corbnet_', (1, 2), 'dcSw_corbnet (no card) answers what dcSw_corg answers, the defaults\' I(d): a gate '
     'resistance and a body network carry no DC current at vbs = 0 without impact ionization (rel 0), so the points of '
     'dcSw_corg hold the default card in DC and the selectors are compared by acVd_corg, acVd_corbnet and the rows '
     'ac_gate_resistance, ac_body_network'),
    (r'qa_dcsw_cotemp[23]_', (1, 2), 'dcSw_COTEMP2 and dcSw_COTEMP3 answer what dcSw_COTEMP1 answers: they set cotemp '
     'without self-heating, and cotemp chooses only how the self-heating rise enters the temperature dependences '
     '(hsmhvtemp_eval.h 93-281), which is 0 with coselfheat 0 (rel 0); the rows self_heating_cotemp1-3 compare cotemp under '
     'self-heating'),
    (r'pmos_qa_dcsw_corsrd2_', (1, 2), 'the pmos card has rd = rs = 0, so dcSw_corsrd2 answers what dcSw_corsrd0 answers for '
     'the pmos (rel under 1e-3)'),
    (r'qa_dcsw_gidl_vg10_', (1,), 'at V(g) = 10 V no GIDL current flows: cogidl moves neither I(d) nor I(b) (rel under 1e-3); '
     'the V(g) = 2.5 V and 5 V points of dcSw_gidl compare it'),
]
# the points of the AC tests whose parameters move none of the admittances at that drive (the admittances from the gate
# do not see the drain junction areas, the drain held at AC ground)
LEFT_OUT_POINTS = {
    1: ['nmos_qa_acvd_corbnet_vd20_t27_d',
        'pmos_qa_acvd_coisti_vdm20_t27_g',
        'pmos_qa_acvd_corbnet_vdm1_t27_g', 'pmos_qa_acvd_corbnet_vdm20_t27_d'],
    2: ['nmos_qa_acvd_coisti_vd20_t27_g',
        'nmos_qa_acvd_corbnet_vd1_t27_g', 'nmos_qa_acvd_corbnet_vd10_t27_d', 'nmos_qa_acvd_corbnet_vd20_t27_d',
        'nmos_qa_acvg_qovadd_vg10_t27_g',
        'nmos_qa_acvg_qovadd_vg10_t27_d',
        'pmos_qa_acvd_cvdsover_vdm20_t27_g',
        'pmos_qa_acvd_coisti_vdm10_t27_g', 'pmos_qa_acvd_coisti_vdm20_t27_g', 'pmos_qa_acvd_corbnet_vdm1_t27_g',
        'pmos_qa_acvd_corbnet_vdm10_t27_d', 'pmos_qa_acvd_corbnet_vdm20_t27_d', 'pmos_qa_acvd_rdrbb_vdm20_t27_g',
        'pmos_qa_acvg_qovadd_vgm10_t27_g',
        'pmos_qa_acvg_qovadd_vgm10_t27_d'],
}
# the points that answer what another written point answers, within the contract (measured with ngspice-47 in sm-f fix round
# 3): the point, and the point it equals; HiSIM_HV 1 has no qovadd, so its acVg_QOVADD test is the card at those biases
DUPLICATES = {
    1: {'nmos_qa_acvg_qovadd_vg10_t27_g': 'nmos_qa_acvd_coadov_vd1_t27_g', 'nmos_qa_acvg_qovadd_vg10_t27_d': 'nmos_qa_acvd_coadov_vd1_t27_d',
        'pmos_qa_acvg_qovadd_vgm10_t27_g': 'pmos_qa_acvd_coadov_vdm1_t27_g', 'pmos_qa_acvg_qovadd_vgm10_t27_d': 'pmos_qa_acvd_coadov_vdm1_t27_d',
        'nmos_qa_acvg_qovadd_vg5_t27_g': 'nmos_qa_acvd_vd1_t27_g', 'pmos_qa_acvg_qovadd_vgm5_t27_g': 'pmos_qa_acvd_vdm1_t27_g'},
    2: {'nmos_qa_acvd_corbnet_vd10_t150_d': 'nmos_qa_acvd_coadov_vd10_t150_d', 'pmos_qa_acvd_corbnet_vdm10_t150_d': 'pmos_qa_acvd_coadov_vdm10_t150_d',
        'nmos_qa_acvd_rdrbb_vd20_t27_g': 'nmos_qa_acvd_cvdsover_vd20_t27_g', 'pmos_qa_acvd_rdrbb_vdm10_t150_g': 'pmos_qa_acvd_cvdsover_vdm10_t150_g',
        'pmos_qa_acvd_coisti_vdm10_t150_g': 'pmos_qa_acvd_coadov_vdm10_t150_g',
        'nmos_qa_acvg_qovadd_vg5_t27_g': 'nmos_qa_acvd_vd1_t27_g', 'pmos_qa_acvg_qovadd_vgm5_t27_g': 'pmos_qa_acvd_vdm1_t27_g'},
}
POINTS_REASON = ('the parameters of its test move none of the three admittances at that drive and bias (rel under 1e-3); '
                 'the other points of the test compare them')


# the QA points kept although their test's parameters move none of their quantities above the contract's floor (measured
# with ngspice-47, each parameter of the test put back): each is the only point of its bias, geometry and temperature, so it is
# kept as the QA test's coverage of that point, not as a cell of the test's parameters; (the pattern of the twin names, the
# gens, the reason)
KEPT = [
    (r'qa_dcsw_ig1_(vb1|vb0_jd)_', (1, 2), 'dcSw_Ig1_vb1 and dcSw_Ig1_vb0_jd compare I(g) on the QA card, which has coiigs 0, so '
     'ngspice-47 gives a gate current under the floor of DC_CURRENT at every point (and in HiSIM_HV 2 a bulk current under it '
     'too): the gate-current test compares no gate current, and its points are held by I(d) and I(s) at the biases of the test'),
    (r'qa_dcsw_corg_', (1, 2), 'dcSw_corg has no card: its points are the only DC points of the default parameter set, at -50, '
     '27 and 150 C, and a gate resistance carries no DC current, so corg and rshg move nothing there'),
    (r'qa_dcsw_cotemp1_', (1, 2), 'dcSw_COTEMP1 is the I(d) of the card over V(g) = 10 V, V(d) to 20 V in steps of 2 V; cotemp '
     'acts only under self-heating, which the card leaves off'),
    (r'qa_dcsw_rdrift_revs_', (2,), 'dcSw_RDRIFT_REVS is the one reverse-mode point of the QA drift tests (V(d) = -10 V, the '
     'gate swept); rdrcx = 0.5 moves no I(d) there (rel 0)'),
    (r'qa_acvd_vdm?(1|10|20)_t(27|150)_g', (1, 2), 'the points of acVd driven at the gate: the junction areas of the test '
     'act only through the drain junction, which a drive at the gate with the drain at AC ground does not see; the points '
     'driven at the drain compare the areas'),
    (r'qa_acvg_qovadd_vgm?5_t(27_d|150_[gd])', (2,), 'the points of acVg_QOVADD at V(g) = 5 V, V(d) = 1 V: qovadd moves none '
     'of their admittances (rel under 1e-3), and no other written point has that bias without the junction areas'),
    (r'qa_dcsw_lg2_', (1, 2), 'dcSw_lg2 is the one QA geometry W = 5 um, L = 5 um; its junction areas carry a reverse current '
     'under the floor of DC_CURRENT at vbs = 0'),
    (r'(nmos_qa_dcsw_rs2m_vg0p1|pmos_qa_dcsw_rs2m_vgm0p[16])_', (1, 2), 'the points of dcSw_rs2m with the channel nearly off (V(g) = 0.1 V, and 0.6 V for the '
     'pmos): cosym, rd and rs act on a current that the drift resistance does not limit there'),
    (r'qa_acvd_cosym_', (1,), 'the points of acVd_cosym driven at the drain: cosym (with rd = 0.01, the card\'s value) moves none '
     'of the admittances from the drain at W = 50 um, L = 20 um; the points driven at the gate compare it'),
]


def kept(gen, names):
    """The groups of written twins kept as QA coverage, with the reason of each group."""
    out = []
    for pattern, gens, reason in KEPT:
        twins = [n for n in names if gen in gens and re.search(pattern, n)]
        if twins:
            out.append((twins, reason))
    return out


def left_out(gen, twin):
    """The reason `twin` is not written, or None."""
    if twin in LEFT_OUT_POINTS[gen]:
        return POINTS_REASON
    if twin in DUPLICATES[gen]:
        return (f'it answers what {DUPLICATES[gen][twin]} answers, within the contract (its test\'s parameters move none of its '
                'admittances at that bias and drive' + (', and HiSIM_HV 1 has no qovadd' if 'qovadd' in twin else '') + ')')
    return next((reason for pattern, gens, reason in LEFT_OUT if gen in gens and re.search(pattern, twin)), None)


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
    """Writes every QA twin of both polarities; the cells, the refused tests with their reasons, and the points left out."""
    rows, notes, skipped = [], [], []
    for pol in ('nmos', 'pmos'):
        for test in parse(gen, pol):
            rows += write_test(gen, G, pol, test, notes if pol == 'nmos' else [], skipped)
    return rows, notes, skipped


def write_test(gen, G, pol, test, notes, skipped):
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
        reason = left_out(gen, f'{pol}_{case_name}')
        if reason:
            skipped.append((f'{pol}_{case_name}', reason))
            return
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
