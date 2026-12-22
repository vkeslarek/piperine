"""Writes the parity matrices of HiSIM_HV 1 and 2 (T143): crates/piperine-parity/tests/spice/hisim/hisim_hv{1,2}/.

One table of cases; each case writes a `.cir` (ngspice-47) and a `.msl` (the twin) from the QA card of
`~/Git/ngspice-47/tests/hisimhv{1,2}/nmos/parameters/{nmos,pmos}Parameters` plus the case's overrides, and one or more
cells of `matrix.toml`. The decks of `tests/hisimhv{1,2}/{nmos,pmos}/qaSpec` are translated by `qa.py`.
Run: python3 gen.py 1; python3 gen.py 2 (from this directory), then python3 coverage.py 1; python3 coverage.py 2.
"""
import os, re, sys, shutil
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from params import read, modules
from card import card
from values import VALUES
import qa
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6))  # the repository root
NGSPICE = os.environ.get('NGSPICE_SOURCE', os.path.expanduser('~/Git/ngspice-47'))  # ngspice-47's source tree, read only

GEN = int(sys.argv[1]) if len(sys.argv) > 1 else 1
VERSION = {1: '1.24', 2: '2.20'}[GEN]
OUT = os.path.join(REPO, f'crates/piperine-parity/tests/spice/hisim/hisim_hv{GEN}')
BASE = f'HisimHv{GEN}'
PARAMS = read(GEN)[BASE]
BY_MSL = {p[0]: p for p in PARAMS}
NG_TO_MSL = {p[3]: p[0] for p in PARAMS if p[3]}
KNOWN = set(NG_TO_MSL)
INSTANCE_ONLY = set('ad as dtemp l m nf ngcon nrd nrs nsubcdfm off pd ps sa sb sd w xgl xgw'.split())
CARDS = {pol: [(n, v) for n, v in card(GEN, pol) if n in KNOWN] for pol in ('nmos', 'pmos')}
DROPPED = sorted({n for pol in ('nmos', 'pmos') for n, _ in card(GEN, pol) if n not in KNOWN and n != 'version'})
L0, W0 = 5e-6, 50e-6

VARIANTS = {
    # module, extra .cir nodes, extra MSL nodes, overrides the list needs, extra signals
    'plain': (BASE, '', '', {}, []),
    'substrate': (BASE + 'Substrate', ' sub', ', sub', {'cosubnode': 1}, ['sub']),
    'heating': (BASE + 'SelfHeating', ' t', ', t', {'coselfheat': 1}, ['t']),
    'substrate_heating': (BASE + 'SubstrateSelfHeating', ' sub t', ', sub, t', {'cosubnode': 1, 'coselfheat': 1}, ['sub', 't']),
}


def number(value):
    """A float literal both sides read the same."""
    x = float(value)
    return repr(x + 0.0 if x != 0.0 else 0.0)


def default_of(ng):
    msl = NG_TO_MSL[ng]
    default = BY_MSL[msl][2]
    try:
        return float(default)
    except (TypeError, ValueError):
        return None


def base_of(ng, pol='nmos'):
    """The value of `ng` in the QA card, else its default, else its row of values.py."""
    value = dict(CARDS[pol]).get(ng)
    if value is not None and float(value) != 0.0:
        return float(value)
    default = default_of(ng)
    if default not in (None, 0.0):
        return default
    if ng in VALUES:
        return float(VALUES[ng])
    if ng[-1] in 'ds' and ng[:-1] in KNOWN:
        return base_of(ng[:-1], pol)
    return None


def moved(ng, pol='nmos'):
    """The value a perturbation sets `ng` to: its row of values.py, else 1.1 times its base."""
    in_card = dict(CARDS[pol]).get(ng)
    if ng in VALUES and not (in_card is not None and float(in_card) == float(VALUES[ng])) and default_of(ng) != float(VALUES[ng]):
        return VALUES[ng]
    base = base_of(ng, pol)
    if base is None:
        raise SystemExit(f'hisim_hv{GEN}: no value for `{ng}`: add a row to values.py')
    return float(f'{base * 1.1:.6g}')


def perturb(*names, **fixed):
    """The overrides that move every name of `names` this model knows, plus `fixed` as given."""
    out = {n: moved(n) for n in names if n in KNOWN}
    out.update({k: v for k, v in fixed.items() if k in KNOWN})
    return out


class Case:
    """One twin: its circuit, card overrides and cells."""

    def __init__(self, name, condition, variant='plain', kind='direct', bias=None, analysis=None, overrides=None,
                 instance=None, cells=None, temp=None, l=L0, w=W0, ac=None, ic=None, off=False, gens=(1, 2),
                 base_card=True, polarities=('nmos', 'pmos'), signed=True, resistor=100.0, pulse=(1e-7, 1e-9, 1e-9, 2e-6, 4e-6)):
        self.name, self.condition, self.variant, self.kind = name, condition, variant, kind
        self.bias = dict(vd=0.0, vg=0.0, vs=0.0, vb=0.0, vsub=0.0) | (bias or {})
        self.analysis, self.cells, self.temp, self.l, self.w, self.ac = analysis, cells, temp, l, w, ac
        self.overrides = {k: v for k, v in (overrides or {}).items() if k in KNOWN}
        self.instance = {k: v for k, v in (instance or {}).items() if k in KNOWN}
        self.ic, self.off, self.gens, self.base_card, self.polarities = ic, off, gens, base_card, polarities
        self.signed, self.resistor, self.pulse = signed, resistor, pulse


CASES = []


def add(*args, **kwargs):
    case = Case(*args, **kwargs)
    if GEN in case.gens:
        CASES.append(case)


def dc(source, start, stop, step):
    return ('dc', source, start, stop, step)


def DC_I(*q):
    return [(list(q), 'DC_CURRENT')]


def AC_I(*q):
    return [(list(q), 'AC_MAGNITUDE')]


NOISE = [(['onoise', 'onoise_total'], 'NOISE')]
VD_SWEEP = dc('vd', 0.0, 20.0, 0.5)
VG_SWEEP = dc('vg', 0.0, 10.0, 0.25)
AC_GRID = ('ac', 'dec 5 1e3 1e9')
NOISE_GRID = ('noise', 'dec 10 1e3 1e8')

# ---------------------------------------------------------------- the MOS rows at high voltage
for vb, btag in ((0.0, 'zero'), (-0.5, 'half'), (-1.5, 'deep')):
    add(f'idvd_vg75_vbs_{btag}', f'id-vds to 20 V at vgs = 7.5 V, vbs = {vb} V (the fourth gate bias beside the QA decks 2.5, 5, 10 V): drain and bulk currents', bias=dict(vg=7.5, vb=vb), analysis=VD_SWEEP, cells=DC_I('i(vd)', 'i(vb)'))
    add(f'idvg_low_vd_vbs_{btag}', f'id-vgs to 10 V at the low vds = 0.1 V, vbs = {vb} V', bias=dict(vd=0.1, vb=vb), analysis=VG_SWEEP, cells=DC_I('i(vd)'))
for vd, tag in ((0.1, 'low_vd'), (20.0, 'high_vd')):
    add(f'subthreshold_{tag}', f'subthreshold: id-vgs from -1 V to 3 V at vds = {vd} V', bias=dict(vd=vd), analysis=dc('vg', -1.0, 3.0, 0.05), cells=DC_I('i(vd)'))
for vg in (5.0, 10.0):
    add(f'reverse_vg{int(vg)}', f'reverse mode: vds from 0 to -5 V at vgs = {vg} V (the drift region on the source side of the current)', bias=dict(vg=vg), analysis=dc('vd', 0.0, -5.0, -0.1), cells=DC_I('i(vd)', 'i(vs)'))
add('reverse_symmetric', 'reverse mode of the symmetric device (cosym 1 with the source-side drift ldrift1s, ldrift2s, novers, lovers, rs): vds from 0 to -10 V at vgs = 5 V', bias=dict(vg=5.0), analysis=dc('vd', 0.0, -10.0, -0.25),
    overrides=perturb('ldrift1s', 'ldrift2s', 'novers', 'lovers', 'rs', cosym=1), cells=DC_I('i(vd)', 'i(vs)'))
add('body_diode_forward', 'the body junctions forward: vbs from 0 to 0.8 V, the other terminals at 0 V: bulk and drain currents', analysis=dc('vb', 0.0, 0.8, 0.02), instance={'ad': 2.5e-11, 'as': 2.5e-11, 'pd': 1e-5, 'ps': 1e-5}, cells=DC_I('i(vb)', 'i(vd)'))
JUNCTION_REVERSE = perturb('cisb', 'cvb', 'ctemp', 'cisbk', 'divx', 'xti2', 'js0sw', 'vdiffj', 'cvbk')
for temp, ttag in ((None, 'room'), (150.0, 'hot')):
    add(f'body_diode_reverse_{ttag}', 'the junctions in reverse to 20 V on the drain with the reverse-bias parameters (cisb, cvb, ctemp, cisbk, divx, xti2, js0sw, vdiffj)' + (' at 150 C' if temp else ''), analysis=dc('vd', 0.0, 20.0, 0.5),
        overrides=JUNCTION_REVERSE, instance={'ad': 2.5e-11, 'as': 2.5e-11, 'pd': 1e-5, 'ps': 1e-5}, temp=temp, cells=DC_I('i(vd)', 'i(vb)'))
add('body_diode_junction_params', 'the forward junctions with js0, nj, njsw, xti moved: vbs from 0 to 0.8 V', analysis=dc('vb', 0.0, 0.8, 0.02), overrides=perturb('js0', 'nj', 'njsw', 'xti'),
    instance={'ad': 2.5e-11, 'as': 2.5e-11, 'pd': 1e-5, 'ps': 1e-5}, cells=DC_I('i(vb)', 'i(vd)'))
JD = ['js0', 'js0sw', 'nj', 'njsw', 'xti', 'cj', 'cjsw', 'cjswg', 'mj', 'mjsw', 'mjswg', 'pb', 'pbsw', 'pbswg', 'xti2', 'cisb', 'cvb', 'ctemp', 'cisbk', 'divx', 'vdiffj']
JD_DRAIN = {f'{n}d': float(f'{moved(n) * 1.05:.6g}') for n in JD if f'{n}d' in KNOWN}
JD_SOURCE = {f'{n}s': float(f'{moved(n) * 0.95:.6g}') for n in JD if f'{n}s' in KNOWN}
add('junctions_drain_source', 'the drain and source junctions with their own parameters (the *d and *s sets of HiSIM_HV 2): vbs from -1 to 0.8 V at vds = 0.5 V', bias=dict(vd=0.5), analysis=dc('vb', -1.0, 0.8, 0.02),
    overrides=JD_DRAIN | JD_SOURCE, instance={'ad': 2.5e-11, 'as': 2e-11, 'pd': 1e-5, 'ps': 8e-6}, gens=(2,), cells=DC_I('i(vb)', 'i(vd)', 'i(vs)'))
add('ac_junctions_drain_source', 'the drain and source junction capacitances of their own sets: the admittances from the bulk at vgs = 0 V, vds = 5 V', bias=dict(vd=5.0), analysis=AC_GRID, ac='vb',
    overrides=JD_DRAIN | JD_SOURCE, instance={'ad': 2.5e-11, 'as': 2e-11, 'pd': 1e-5, 'ps': 8e-6}, gens=(2,), cells=AC_I('i(vb)', 'i(vd)', 'i(vs)'))

# ---------------------------------------------------------------- the drift region
DRIFT_BIAS = perturb('rdvg11', 'rdvg12', 'rdvb', 'rd20', 'rd21', 'rd22', 'rd22d', 'rd24', 'rd25', 'rd23', 'rdvd', 'rdvdl', 'rdvdlp', 'rdov11', 'rdov12', 'rdov13', 'rdict1', 'rdict2', 'rdslp1', 'rdslp2', 'qdftvd')
for vb, btag in ((0.0, 'zero'), (-1.5, 'deep')):
    add(f'drift_bias_dependence_vbs_{btag}', f'the drift resistance (corsrd 3) with its gate, drain and bulk dependences moved (rdvg11, rdvg12, rdvb, rd20-rd25, rdvd, rdvdl, rdov11-13, rdict1-2, rdslp1-2): id-vds at vgs = 5 V, vbs = {vb} V', bias=dict(vg=5.0, vb=vb), analysis=VD_SWEEP, overrides=DRIFT_BIAS, cells=DC_I('i(vd)'))
add('drift_lengths', 'the drift lengths: ldrift1 = 1.1 um, ldrift2 = 2 um, loverld and xldld moved: id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP, overrides=perturb('ldrift1', 'ldrift2', 'loverld', 'xldld'), cells=DC_I('i(vd)'))
add('drift_length_alias', ('coldrift 1' if GEN == 1 else 'coldrift 0 (inactivated in HiSIM_HV 2: ngspice warns and keeps Ldrift = ldrift1 + ldrift2, hsmhv2set.c 183-186)') + ' with ldrift = 1.2 um (the alias of ldrift2): id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP, overrides=perturb('ldrift', coldrift=1 if GEN == 1 else 0), cells=DC_I('i(vd)'))
add('drift_impact_ionization', 'the impact ionization of the drift region (coisub 1, subld1, subld2 and in HiSIM_HV 2 subld1l, subld1lp, xpdv, xpvdth, xpvdthg): id-vds at vgs = 5 V, drain and bulk currents', bias=dict(vg=5.0), analysis=VD_SWEEP,
    overrides=perturb('subld1', 'subld2', 'subld1l', 'subld1lp', 'xpdv', 'xpvdth', 'xpvdthg', coisub=1), cells=DC_I('i(vd)', 'i(vb)'))
add('drift_size_dependence', 'the size dependences of the drift resistance (rds, rdsp, rdvds, rdvdsp, rd23l, rd23lp, rd23s, rd23sp) at nf = 4: id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP,
    overrides=perturb('rds', 'rdsp', 'rdvds', 'rdvdsp', 'rd23l', 'rd23lp', 'rd23s', 'rd23sp'), instance={'nf': 4.0}, cells=DC_I('i(vd)'))
add('drift_temperature', 'the temperature dependences of the drift resistance (rdtemp1, rdtemp2, rdvdtemp1, rdvdtemp2) at 150 C: id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP,
    overrides=perturb('rdtemp1', 'rdtemp2', 'rdvdtemp1', 'rdvdtemp2'), temp=150.0, cells=DC_I('i(vd)'))
add('drift_series_resistance_corsrd1', 'corsrd 1 with rd = 0.1, rs = 0.05 and the sheet resistance rsh = 10 with nrd, nrs: id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP,
    overrides={'corsrd': 1, 'rd': 0.1, 'rs': 0.05, 'rsh': 10.0}, instance={'nrd': 2.0, 'nrs': 1.5}, cells=DC_I('i(vd)'))
RDR = perturb('rdrmue', 'rdrvmax', 'rdrmuetmp', 'rdrvtmp', 'rdrdjunc', 'rdrcx', 'rdrcar', 'rdrdl1', 'rdrdl2', 'rdrvmaxw', 'rdrvmaxwp', 'rdrvmaxl', 'rdrvmaxlp', 'rdrmuel', 'rdrmuelp', 'rdrqover', 'rdrbb', 'rdrbbtmp')
for temp, ttag in ((None, 'room'), (150.0, 'hot')):
    add(f'drift_model_{ttag}', 'the drift model of HiSIM_HV 2 (cordrift 1) with every rdr* parameter moved: id-vds at vgs = 10 V' + (' at 150 C' if temp else ''), bias=dict(vg=10.0), analysis=VD_SWEEP, overrides=RDR | {'cordrift': 1}, temp=temp, gens=(2,), cells=DC_I('i(vd)'))
add('drift_model_body_bias', 'the drift model of HiSIM_HV 2 with rdrbb at vbs = -5 V: id-vds at vgs = 10 V', bias=dict(vg=10.0, vb=-5.0), analysis=VD_SWEEP, overrides=perturb('rdrbb', 'rdrbbtmp', cordrift=1), gens=(2,), cells=DC_I('i(vd)', 'i(vb)'))
add('drift_ddlt_off', ('coddlt 0 (the HiSIM_HV 1 form of the smoothing of Vdseff) with ' if GEN == 2 else '') + 'ddltmax, ddltslp, ddltict moved (the smoothing of Vdseff): id-vds at vgs = 5 V', bias=dict(vg=5.0), analysis=VD_SWEEP, overrides=perturb('ddltmax', 'ddltslp', 'ddltict', coddlt=0), cells=DC_I('i(vd)'))
DEP = perturb('ndepm', 'tndep', 'depmue0', 'depmue1', 'depmueback0', 'depmueback1', 'depleak', 'depeta', 'depvmax', 'depvdsef1', 'depvdsef2', 'depmueph0', 'depmueph1', 'depbb', 'depvtmp', 'depmuetmp')
add('depletion_mode_idvd', 'the depletion-mode device (codep 1): id-vds at vgs = 0 V', bias=dict(vg=0.0), analysis=VD_SWEEP, overrides={'codep': 1}, gens=(2,), cells=DC_I('i(vd)'))
add('depletion_mode_idvg', 'the depletion-mode device (codep 1): id-vgs from -5 V to 5 V at vds = 10 V', bias=dict(vd=10.0), analysis=dc('vg', -5.0, 5.0, 0.25), overrides={'codep': 1}, gens=(2,), cells=DC_I('i(vd)'))
add('depletion_mode_params', 'the depletion-mode device with every dep* parameter, ndepm and tndep moved: id-vds at vgs = 2 V', bias=dict(vg=2.0), analysis=VD_SWEEP, overrides=DEP | {'codep': 1}, gens=(2,), cells=DC_I('i(vd)'))
add('depletion_mode_params_hot', 'the depletion-mode device with the dep* parameters at 150 C: id-vgs at vds = 10 V', bias=dict(vd=10.0), analysis=dc('vg', -5.0, 5.0, 0.25), overrides=DEP | {'codep': 1}, temp=150.0, gens=(2,), cells=DC_I('i(vd)'))
add('ac_depletion_mode', 'the depletion-mode device: the admittances from the gate at vgs = 0 V, vds = 10 V', bias=dict(vd=10.0), analysis=AC_GRID, ac='vg', overrides={'codep': 1}, gens=(2,), cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('punch_through_leakage', 'the punch-through current (ptl, ptp, pt2, pt4, pt4p, ptlp) and the drain-induced leakage (gdl, gdlp, gdld) with gdsleak: id-vds at vgs = 0 V', analysis=VD_SWEEP,
    overrides=perturb('ptl', 'ptp', 'pt2', 'pt4', 'pt4p', 'ptlp', 'gdl', 'gdlp', 'gdld', 'gdsleak'), gens=(2,), cells=DC_I('i(vd)'))
add('accumulation_floor', 'vgsmin = -50 V (the floor of the accumulation potential): id-vgs from -10 V to 2 V at vds = 1 V', bias=dict(vd=1.0), analysis=dc('vg', -10.0, 2.0, 0.25), overrides=perturb('vgsmin'), gens=(2,), cells=DC_I('i(vd)', 'i(vg)'))

# ---------------------------------------------------------------- self-heating
add('self_heating_internal_node', 'self-heating with the temperature node internal (four terminals, coselfheat 1): id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP, overrides={'coselfheat': 1}, cells=DC_I('i(vd)'))
for vg in (5.0, 10.0):
    add(f'self_heating_port_vg{int(vg)}', f'self-heating with the temperature node a terminal (coselfheat 1, cosubnode 0): id-vds at vgs = {vg} V', variant='heating', bias=dict(vg=vg), analysis=VD_SWEEP, cells=DC_I('i(vd)'))
add('self_heating_substrate', 'self-heating with the substrate and the temperature node as terminals (cosubnode 1, coselfheat 1), the substrate at 0 V: id-vds at vgs = 10 V', variant='substrate_heating', bias=dict(vg=10.0), analysis=VD_SWEEP, cells=DC_I('i(vd)', 'i(vsub)'))
HEAT = perturb('rth0', 'cth0', 'powrat', 'rthtemp1', 'rthtemp2', 'prattemp1', 'prattemp2', 'rth0w', 'rth0wp', 'rth0nf', 'shemax', 'rth0r')
for temp, ttag in ((None, 'room'), (150.0, 'hot')):
    add(f'self_heating_params_{ttag}', 'self-heating with rth0, cth0, powrat, rthtemp1-2, prattemp1-2, rth0w, rth0wp, rth0nf, shemax, rth0r moved at nf = 2: id-vds at vgs = 10 V' + (' at 150 C' if temp else ''), variant='heating', bias=dict(vg=10.0), analysis=VD_SWEEP,
        overrides=HEAT, instance={'nf': 2.0}, temp=temp, cells=DC_I('i(vd)'))
add('ac_self_heating', 'self-heating: the admittances from the drain at vgs = vds = 10 V (the thermal pole)', variant='heating', bias=dict(vg=10.0, vd=10.0), analysis=('ac', 'dec 5 1e1 1e9'), ac='vd', cells=AC_I('i(vd)', 'i(vg)'))
add('transient_self_heating', 'self-heating in a transient: the gate steps to 10 V, the drain behind 1 kOhm from 20 V heats over rth0 cth0', kind='tran_step', variant='heating', bias=dict(vd=20.0), analysis=('tran', '5e-09 4e-06 0 5e-09'), cells=[(['v(d)'], 'TRAN_VOLTAGE')])
add('noise_self_heating', 'the output noise under self-heating (coselfheat 1, cothrml 1) at vgs = 5 V', kind='noise', variant='heating', bias=dict(vg=5.0, vd=20.0), analysis=NOISE_GRID, overrides={'cothrml': 1}, cells=NOISE)

# ---------------------------------------------------------------- the substrate node
for vsub, stag in ((-5.0, 'minus5'), (-20.0, 'minus20')):
    add(f'substrate_bias_{stag}', f'the substrate as a terminal (cosubnode 1) at {vsub} V: id-vds at vgs = 5 V, drain and substrate currents', variant='substrate', bias=dict(vg=5.0, vsub=vsub), analysis=VD_SWEEP, cells=DC_I('i(vd)', 'i(vsub)'))
add('substrate_sweep', 'the substrate swept from 0 to -20 V at vgs = 5 V, vds = 10 V: drain and substrate currents', variant='substrate', bias=dict(vg=5.0, vd=10.0), analysis=dc('vsub', 0.0, -20.0, -0.5), cells=DC_I('i(vd)', 'i(vsub)'))
SUB = perturb('rdvsub', 'rdvdsub', 'ddrift', 'vbisub', 'nsubsub')
add('substrate_params', 'the substrate parameters moved (rdvsub, rdvdsub, ddrift, vbisub, nsubsub), the substrate at -10 V: id-vds at vgs = 5 V', variant='substrate', bias=dict(vg=5.0, vsub=-10.0), analysis=VD_SWEEP, overrides=SUB, cells=DC_I('i(vd)', 'i(vsub)'))
add('ac_substrate', 'the substrate parameters: the admittances from the substrate at vgs = 5 V, vds = 10 V, vsub = -5 V', variant='substrate', bias=dict(vg=5.0, vd=10.0, vsub=-5.0), analysis=AC_GRID, ac='vsub', overrides=SUB, cells=AC_I('i(vsub)', 'i(vd)'))

# ---------------------------------------------------------------- selectors and their parameters
ISUB = perturb('sub1', 'sub2', 'svgs', 'svbs', 'svbsl', 'svds', 'slg', 'sub1l', 'sub2l', 'svgsl', 'svgslp', 'svgsw', 'svgswp', 'svbslp', 'slgl', 'slglp', 'sub1lp', coisub=1)
add('substrate_current', 'the substrate current (coisub 1) with sub1, sub2, svgs, svbs, svbsl, svds, slg, sub1l, sub2l and their size dependences moved: id-vds at vgs = 5 V, drain and bulk currents', bias=dict(vg=5.0), analysis=VD_SWEEP, overrides=ISUB, cells=DC_I('i(vd)', 'i(vb)'))
add('bulk_potential_change', 'the impact-ionization induced bulk potential change (coisub 1, ibpc1, ibpc2, and in HiSIM_HV 2 ibpc1l, ibpc1lp): id-vds at vgs = 5 V', bias=dict(vg=5.0), analysis=VD_SWEEP, overrides=perturb('ibpc1', 'ibpc2', 'ibpc1l', 'ibpc1lp', coisub=1), cells=DC_I('i(vd)', 'i(vb)'))
GIDL = perturb('gidl1', 'gidl2', 'gidl3', 'gidl4', 'gidl5', cogidl=1)
add('gidl_idvd', 'GIDL (cogidl 1) with gidl1-5 moved: vds to 20 V at vgs = 0 V, drain and bulk currents', analysis=VD_SWEEP, overrides=GIDL, cells=DC_I('i(vd)', 'i(vb)'))
add('gidl_idvg', 'GIDL (cogidl 1): vgs from -5 V to 1 V at vds = 10 V, drain and bulk currents', bias=dict(vd=10.0), analysis=dc('vg', -5.0, 1.0, 0.1), overrides=GIDL, cells=DC_I('i(vd)', 'i(vb)'))
GATE = perturb('gleak1', 'gleak2', 'gleak3', 'gleak4', 'gleak5', 'gleak6', 'gleak7', 'glpart1', 'glksd1', 'glksd2', 'glksd3', 'glkb1', 'glkb2', 'glkb3', 'egig', 'igtemp2', 'igtemp3', 'fn1', 'fn2', 'fn3', 'fvbs', coiigs=1)
for temp, ttag in ((None, 'room'), (150.0, 'hot')):
    add(f'gate_current_{ttag}', 'the gate currents (coiigs 1) with gleak1-7, glpart1, glksd1-3, glkb1-3, egig, igtemp2-3, fn1-3, fvbs moved: vgs to 10 V at vds = 0.1 V, W = 100 um, L = 8 um' + (' at 150 C' if temp else ''), bias=dict(vd=0.1), analysis=VG_SWEEP,
        overrides=GATE, l=8e-6, w=100e-6, temp=temp, cells=DC_I('i(vg)', 'i(vd)', 'i(vb)'))
STI = perturb('nsti', 'wsti', 'wstil', 'wstilp', 'wstiw', 'wstiwp', 'scsti1', 'scsti2', 'vthsti', 'vdsti', 'muesti1', 'muesti2', 'muesti3', 'nsubpsti1', 'nsubpsti2', 'nsubpsti3', 'saref', 'sbref', coisti=1)
add('sti', 'the STI and its stress (coisti 1, every STI parameter moved, sa, sb, sd, nf = 2): subthreshold id-vgs at vds = 10 V', bias=dict(vd=10.0), analysis=dc('vg', -1.0, 3.0, 0.05), overrides=STI, instance={'sa': 1e-6, 'sb': 2e-6, 'sd': 1e-6, 'nf': 2.0}, cells=DC_I('i(vd)'))
add('dfm', 'the DFM model (codfm 1, nsubcdfm = 1e17, mphdfm moved): id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP, overrides=perturb('mphdfm', codfm=1), instance={'nsubcdfm': 1e17}, cells=DC_I('i(vd)'))
add('ac_gate_resistance', 'the gate resistance (corg 1, rshg = 10, xgw, xgl, ngcon = 2): the admittances from the gate at vgs = vds = 10 V', bias=dict(vg=10.0, vd=10.0), analysis=AC_GRID, ac='vg', overrides={'corg': 1, 'rshg': 10.0}, instance={'xgw': 1e-6, 'xgl': 1e-7, 'ngcon': 2.0}, cells=AC_I('i(vg)', 'i(vd)'))
RBNET = perturb('rbpb', 'rbpd', 'rbps', 'rbdb', 'rbsb', 'gbmin', corbnet=1)
add('ac_body_network', 'the body resistance network (corbnet 1, rbpb, rbpd, rbps, rbdb, rbsb, gbmin moved): the admittances from the drain at vgs = 5 V, vds = 10 V', bias=dict(vg=5.0, vd=10.0), analysis=AC_GRID, ac='vd', overrides=RBNET,
    instance={'ad': 2.5e-11, 'as': 2.5e-11, 'pd': 1e-5, 'ps': 1e-5}, cells=AC_I('i(vd)', 'i(vb)'))
add('body_network_idvd', 'the body resistance network (corbnet 1): id-vds at vgs = 5 V, drain and bulk currents', bias=dict(vg=5.0), analysis=VD_SWEEP, overrides=RBNET | {'coisub': 1}, cells=DC_I('i(vd)', 'i(vb)'))
NQS = perturb('dly1', 'dly2', 'dly3', 'dlyov', conqs=1)
add('ac_nqs', 'the non-quasi-static model (conqs 1, dly1, dly2, dly3, dlyov moved): the admittances from the gate at vgs = 5 V, vds = 10 V', bias=dict(vg=5.0, vd=10.0), analysis=('ac', 'dec 5 1e3 1e10'), ac='vg', overrides=NQS, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('transient_nqs', 'the non-quasi-static model in a transient: the gate steps to 10 V in 1 ns, the drain behind 1 kOhm from 20 V', kind='tran_step', bias=dict(vd=20.0), analysis=('tran', '1e-10 1e-07 0 1e-10'), overrides=NQS,
    pulse=(1e-9, 1e-9, 1e-9, 5e-8, 1e-7), cells=[(['v(d)'], 'TRAN_VOLTAGE')])
add('transient_quasi_static', 'the quasi-static model in the same transient (conqs 0): the gate steps to 10 V in 1 ns, the drain behind 1 kOhm from 20 V', kind='tran_step', bias=dict(vd=20.0), analysis=('tran', '1e-10 1e-07 0 1e-10'),
    pulse=(1e-9, 1e-9, 1e-9, 5e-8, 1e-7), cells=[(['v(d)'], 'TRAN_VOLTAGE')])
for coqovsm in (0, 2):
    add(f'ac_overlap_smoothing_{coqovsm}', f'coqovsm {coqovsm} (the smoothing of the overlap charge): the admittances from the gate at vgs = 2 V, vds = 10 V', bias=dict(vg=2.0, vd=10.0), analysis=AC_GRID, ac='vg', overrides=perturb('qovsm', 'rd26', coqovsm=coqovsm), cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('ac_overlap_source', 'the source-side overlap charge (coovlps 1, lovers, novers): the admittances from the gate at vgs = 2 V, vds = 10 V', bias=dict(vg=2.0, vd=10.0), analysis=AC_GRID, ac='vg', overrides=perturb('coovlps', 'lovers', 'novers'), cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))

# ---------------------------------------------------------------- AC: the admittances at five biases and the charge parameters
for vg, vd in ((0.0, 0.0), (5.0, 0.0), (10.0, 0.0), (5.0, 10.0), (10.0, 20.0)):
    add(f'ac_vg{int(vg)}_vd{int(vd)}', f'the admittances from the gate at vgs = {vg} V, vds = {vd} V', bias=dict(vg=vg, vd=vd), analysis=AC_GRID, ac='vg', cells=AC_I('i(vg)', 'i(vd)', 'i(vs)', 'i(vb)'))
add('ac_drain_driven', 'the admittances from the drain at vgs = 5 V, vds = 10 V', bias=dict(vg=5.0, vd=10.0), analysis=AC_GRID, ac='vd', cells=AC_I('i(vd)', 'i(vg)', 'i(vs)'))
add('ac_bulk_driven', 'the admittances from the bulk at vgs = 5 V, vds = 10 V, vbs = -1 V', bias=dict(vg=5.0, vd=10.0, vb=-1.0), analysis=AC_GRID, ac='vb', instance={'ad': 2.5e-11, 'as': 2.5e-11, 'pd': 1e-5, 'ps': 1e-5}, cells=AC_I('i(vb)', 'i(vd)', 'i(vg)'))
OVERLAP = perturb('cgso', 'cgdo', 'cgbo', 'ovslp', 'ovmag', 'vfbover', 'nover', 'xqy', 'xqy1', 'xqy2', 'cvdsover', 'qovadd', 'xwdc', 'loverld', 'tpoly', 'pgd1', 'pgd2', 'pgd3', 'pgd4')
for vg in (2.0, 10.0):
    add(f'ac_overlap_params_vg{int(vg)}', f'the overlap and outer charges moved (cgso, cgdo, cgbo, ovslp, ovmag, vfbover, nover, xqy, xqy1, xqy2, cvdsover, xwdc, tpoly, pgd1-4): the admittances from the gate at vgs = {vg} V, vds = 10 V', bias=dict(vg=vg, vd=10.0), analysis=AC_GRID, ac='vg',
        overrides=OVERLAP, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)', 'i(vb)'))
add('ac_overlap_given_capacitances', 'the constant overlap capacitances (cgso, cgdo given select them) with coovlp 0: the admittances from the gate at vgs = 5 V, vds = 10 V', bias=dict(vg=5.0, vd=10.0), analysis=AC_GRID, ac='vg', overrides=perturb('cgso', 'cgdo', coovlp=0), cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
JCAP = perturb('cj', 'cjsw', 'cjswg', 'mj', 'mjsw', 'mjswg', 'pb', 'pbsw', 'pbswg', 'tcjbd', 'tcjbs', 'tcjbdsw', 'tcjbssw', 'tcjbdswg', 'tcjbsswg')
for temp, ttag in ((None, 'room'), (150.0, 'hot')):
    add(f'ac_junction_capacitance_{ttag}', 'the junction capacitances moved (cj, cjsw, cjswg, mj, mjsw, mjswg, pb, pbsw, pbswg, tcjb*): the admittances from the drain at vgs = 0 V, vds = 5 V' + (' at 150 C' if temp else ''), bias=dict(vd=5.0), analysis=AC_GRID, ac='vd',
        overrides=JCAP, instance={'ad': 2.5e-11, 'as': 2.5e-11, 'pd': 1e-5, 'ps': 1e-5}, temp=temp, cells=AC_I('i(vd)', 'i(vb)'))

# ---------------------------------------------------------------- noise
NOISE_CASES = [
    ('thermal', 'cothrml 1', {'cothrml': 1}, 5.0),
    ('thermal_induced_gate', 'cothrml 1, coign 1', {'cothrml': 1, 'coign': 1}, 10.0),
    ('flicker', 'coflick 1 with nftrp, nfalp, cit, falph moved', perturb('nftrp', 'nfalp', 'cit', 'falph', coflick=1), 5.0),
    ('series_resistances', 'cothrml 1, corsrd 1 with rd = 0.1, rs = 0.05 (the rd and rs thermal noise)', {'cothrml': 1, 'corsrd': 1, 'rd': 0.1, 'rs': 0.05}, 5.0),
    ('noise_selector', 'cothrml 1, coflick 1 with noise = 0 on the card (ngspice sets the noise selector to 1 whatever the card gives)', {'cothrml': 1, 'coflick': 1, 'noise': 0}, 5.0),
]
for tag, desc, ov, vg in NOISE_CASES:
    add(f'noise_{tag}', f'the output noise at the drain behind 100 Ohm from 20 V, {desc}, vgs = {vg} V, W = 100 um, L = 8 um', kind='noise', bias=dict(vg=vg, vd=20.0), analysis=NOISE_GRID, overrides=ov, l=8e-6, w=100e-6, cells=NOISE)
add('noise_hot', 'the output noise at 150 C, cothrml 1, coflick 1, coign 1, vgs = 5 V, W = 100 um, L = 8 um', kind='noise', bias=dict(vg=5.0, vd=20.0), analysis=NOISE_GRID, overrides={'cothrml': 1, 'coflick': 1, 'coign': 1}, l=8e-6, w=100e-6, temp=150.0, cells=NOISE)

# ---------------------------------------------------------------- temperature
for temp in (-50.0, 150.0):
    tag = 'cold' if temp < 0 else 'hot'
    add(f'temperature_{tag}_idvd', f'at {temp:g} C: id-vds at vgs = 5 V', bias=dict(vg=5.0), analysis=VD_SWEEP, temp=temp, cells=DC_I('i(vd)'))
    add(f'temperature_{tag}_idvg', f'at {temp:g} C: id-vgs at vds = 10 V', bias=dict(vd=10.0), analysis=VG_SWEEP, temp=temp, cells=DC_I('i(vd)'))
    add(f'ac_temperature_{tag}', f'at {temp:g} C: the admittances from the gate at vgs = 5 V, vds = 10 V', bias=dict(vg=5.0, vd=10.0), analysis=AC_GRID, ac='vg', temp=temp, cells=AC_I('i(vg)', 'i(vd)'))
TEMP = perturb('bgtmp1', 'bgtmp2', 'eg0', 'vmaxt1', 'vmaxt2', 'vtmp', 'muetmp', 'ninvdt1', 'ninvdt2')
for temp in (-50.0, 150.0):
    tag = 'cold' if temp < 0 else 'hot'
    add(f'temperature_params_{tag}', f'the temperature parameters moved (bgtmp1, bgtmp2, eg0, vmaxt1, vmaxt2, vtmp, muetmp, ninvd with ninvdt1-2) at {temp:g} C: id-vds at vgs = 5 V', bias=dict(vg=5.0), analysis=VD_SWEEP,
        overrides=TEMP | {'ninvd': VALUES['ninvd']}, temp=temp, cells=DC_I('i(vd)'))
add('tnom50_at_27', 'tnom = 50 C run at 27 C: id-vds at vgs = 5 V', bias=dict(vg=5.0), analysis=VD_SWEEP, overrides={'tnom': 50.0}, cells=DC_I('i(vd)'))
add('tnom50_at_150', 'tnom = 50 C run at 150 C: id-vgs at vds = 10 V', bias=dict(vd=10.0), analysis=VG_SWEEP, overrides={'tnom': 50.0}, temp=150.0, cells=DC_I('i(vd)'))
add('device_temperature_offset', 'dtemp = 5 K (the device 5 K above the circuit): id-vds at vgs = 5 V', bias=dict(vg=5.0), analysis=VD_SWEEP, instance={'dtemp': 5.0}, cells=DC_I('i(vd)'))

# ---------------------------------------------------------------- the channel: threshold, mobility, output conductance
THRESHOLD = perturb('vbi', 'nsubc', 'parl2', 'lp', 'nsubp', 'nsubp0', 'nsubwp', 'scp1', 'scp2', 'scp3', 'sc1', 'sc2', 'sc3', 'sc4', 'ndep', 'ndepl', 'ndeplp', 'ninv', 'wvth0', 'wfc', 'nsubcw', 'nsubcwp',
                    'qme1', 'qme2', 'qme3', 'scp21', 'scp22', 'bs1', 'bs2', 'pthrou', 'lpext', 'npext', 'vzadd0', 'pzadd0', 'kappa', 'tox', 'vfbc', 'wl2', 'wl2p', 'ninvd', 'ninvdw', 'ninvdwp')
for vd, tag in ((0.1, 'low_vd'), (10.0, 'high_vd')):
    add(f'threshold_params_{tag}', f'the threshold, short-channel, pocket and quantum parameters moved (vbi, nsubc, parl2, lp, nsubp*, scp1-3, sc1-4, ndep*, ninv*, wvth0, wfc, nsubcw*, qme1-3, scp21-22, bs1-2, pthrou, lpext, npext, vzadd0, pzadd0, kappa, tox, wl2): id-vgs from -1 V at vds = {vd} V, vbs = -1.5 V', bias=dict(vd=vd, vb=-1.5), analysis=dc('vg', -1.0, 10.0, 0.25),
        overrides=THRESHOLD, cells=DC_I('i(vd)'))
MOBILITY = perturb('muecb0', 'muecb1', 'mueph0', 'mueph1', 'muephw', 'muepwp', 'muephl', 'mueplp', 'muephs', 'muepsp', 'muesr0', 'muesr1', 'muesrl', 'muesrw', 'mueswp', 'mueslp', 'bb', 'vmax', 'vover', 'voverp', 'vovers', 'voversp')
add('mobility_params_idvd', 'the mobility and velocity parameters moved (muecb0-1, mueph0-1, muephw/l/s with their exponents, muesr0-1, muesrl, muesrw, bb, vmax, vover, voverp, vovers, voversp): id-vds at vgs = 5 V', bias=dict(vg=5.0), analysis=VD_SWEEP, overrides=MOBILITY, cells=DC_I('i(vd)'))
add('mobility_params_idvg', 'the mobility and velocity parameters moved: id-vgs at vds = 0.1 V', bias=dict(vd=0.1), analysis=VG_SWEEP, overrides=MOBILITY, cells=DC_I('i(vd)'))
OUTPUT = perturb('clm1', 'clm2', 'clm3', 'clm5', 'clm6', 'vbsmin', 'vfbover')
add('output_conductance_params', 'the channel-length modulation and output parameters moved (clm1-3, clm5, clm6, vbsmin): id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP, overrides=OUTPUT, cells=DC_I('i(vd)'))

# ---------------------------------------------------------------- geometry and the instance
for l, w, tag in ((2e-6, 5e-6, 'short_narrow'), (2e-6, 100e-6, 'short_wide'), (20e-6, 5e-6, 'long_narrow'), (20e-6, 100e-6, 'long_wide')):
    add(f'geometry_{tag}', f'geometry {tag.replace("_", " ")} (l = {l*1e6:g} um, w = {w*1e6:g} um): id-vgs at vds = 10 V', bias=dict(vd=10.0), analysis=VG_SWEEP, l=l, w=w, cells=DC_I('i(vd)'))
    add(f'geometry_{tag}_idvd', f'geometry {tag.replace("_", " ")} (l = {l*1e6:g} um, w = {w*1e6:g} um): id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP, l=l, w=w, cells=DC_I('i(vd)'))
REDUCTIONS = perturb('xl', 'xw', 'xld', 'xwd', 'xwdld', 'll', 'lld', 'lln', 'wl', 'wld', 'wln', 'wl1', 'wl1p', 'parl2')
add('geometry_reductions', 'the length and width offsets (xl, xw, xld, xwd, xwdld, ll, lld, lln, wl, wld, wln, wl1, wl1p): id-vgs at vds = 10 V', bias=dict(vd=10.0), analysis=VG_SWEEP, overrides=REDUCTIONS, cells=DC_I('i(vd)'))
add('instance_multiplier_fingers', 'the instance: m = 2, nf = 2, ad, as, pd, ps, nrd = 2, nrs = 1.5 with rsh = 10 (corsrd 1): id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP, overrides={'rsh': 10.0, 'corsrd': 1},
    instance={'m': 2.0, 'nf': 2.0, 'ad': 2.5e-11, 'as': 3e-11, 'pd': 1e-5, 'ps': 1.2e-5, 'nrd': 2.0, 'nrs': 1.5}, cells=DC_I('i(vd)'))
DIAG = perturb('info', 'show', 'coiprv', 'copprv', 'coerrrep', 'isbreak', 'rwell', 'lmin', 'lmax', 'wmin', 'wmax', 'vgs_max', 'vgd_max', 'vgb_max', 'vds_max', 'vbs_max', 'vbd_max', 'vgsr_max', 'vgdr_max', 'vgbr_max', 'vbsr_max', 'vbdr_max', 'cvbk', 'rth0r', 'dlyov')
add('instance_flags_op', 'the operating point with off, the initial conditions ic (which a .op ignores on both sides), and the parameters that print or check only (info, show, coiprv, copprv, the safe-operating-area limits, lmin-wmax)', kind='op', bias=dict(vd=10.0, vg=5.0),
    overrides=DIAG, ic=(10.0, 5.0, 0.0), off=True, cells=[(['i(vd)', 'i(vg)', 'i(vb)'], 'DC_CURRENT')])
add('ac_heating_substrate', 'the six terminals (cosubnode 1, coselfheat 1): the admittances from the gate at vgs = 5 V, vds = 10 V', variant='substrate_heating', bias=dict(vg=5.0, vd=10.0), analysis=AC_GRID, ac='vg', cells=AC_I('i(vg)', 'i(vd)', 'i(vsub)'))


# ---------------------------------------------------------------- binned cards
def binned_params():
    names = {p[0] for p in PARAMS}
    out = {}
    for p in PARAMS:
        name = p[0]
        if name in ('ll', 'wl') or name[0] not in 'lwp' or len(name) < 2:
            continue
        if name[1:] in names:
            out[p[3]] = BY_MSL[name[1:]][3]
    return out


def binned_overrides(length, width, lbinn=1.0, wbinn=1.0):
    """Every l/w/p param: a shift of about 1 % of its base at (length, width); HiSIM divides by LG^lbinn, WG^wbinn in um."""
    lg, wg = length * 1e6, width * 1e6
    out = {}
    for name, base in binned_params().items():
        value = base_of(base)
        if value is None:
            raise SystemExit(f'no base for the binned `{name}` (`{base}`)')
        factor = {'l': lg ** lbinn, 'w': wg ** wbinn, 'p': lg ** lbinn * wg ** wbinn}[name[0]]
        out[name] = float(f'{0.01 * value * factor:.4g}')
    return out


BIN = binned_overrides(L0, W0)
FEATURES = {'coisub': 1, 'cogidl': 1, 'coiigs': 1, 'coisti': 1, 'wsti': 1e-5, 'corsrd': 3}
add('binned_idvd', 'a binned card (every l, w, p parameter about 1 % of its base at L = 5 um, W = 50 um): id-vds at vgs = 5 V', bias=dict(vg=5.0), analysis=VD_SWEEP, overrides=BIN, cells=DC_I('i(vd)'))
add('binned_idvg', 'the binned card: id-vgs at vds = 10 V, vbs = -0.5 V', bias=dict(vd=10.0, vb=-0.5), analysis=VG_SWEEP, overrides=BIN, cells=DC_I('i(vd)'))
add('binned_other_geometry', 'the binned card at L = 2 um, W = 20 um: id-vgs at vds = 10 V', bias=dict(vd=10.0), analysis=VG_SWEEP, overrides=BIN, l=2e-6, w=20e-6, cells=DC_I('i(vd)'))
add('binned_exponents', 'the binned card with lbinn = 1.1, wbinn = 0.9: id-vds at vgs = 5 V', bias=dict(vg=5.0), analysis=VD_SWEEP, overrides=binned_overrides(L0, W0, 1.1, 0.9) | {'lbinn': 1.1, 'wbinn': 0.9}, cells=DC_I('i(vd)'))
add('binned_features', 'the binned card with coisub, cogidl, coiigs, coisti on (so the binned sub*, gidl*, gleak*, glksd*, glkb*, nsti, wsti, scsti*, muesti*, nsubpsti*, ibpc* act): id-vds at vgs = 5 V, drain, bulk and gate currents', bias=dict(vg=5.0), analysis=VD_SWEEP,
    overrides=BIN | FEATURES | {'ibpc1': VALUES['ibpc1']}, instance={'sa': 1e-6, 'sb': 2e-6, 'sd': 1e-6, 'nf': 2.0}, cells=DC_I('i(vd)', 'i(vb)', 'i(vg)'))
add('binned_junctions', 'the binned card with the junction areas: vbs from -5 V to 0.8 V at vds = 1 V, bulk and drain currents', bias=dict(vd=1.0), analysis=dc('vb', -5.0, 0.8, 0.05), overrides=BIN | perturb('cisb', 'cvb', 'divx'),
    instance={'ad': 2.5e-11, 'as': 2.5e-11, 'pd': 1e-5, 'ps': 1e-5}, cells=DC_I('i(vb)', 'i(vd)'))
add('ac_binned', 'the binned card: the admittances from the gate at vgs = 5 V, vds = 10 V', bias=dict(vg=5.0, vd=10.0), analysis=AC_GRID, ac='vg', overrides=BIN | {'cgso': 1e-10, 'cgdo': 1e-10}, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('binned_self_heating', 'the binned card under self-heating (rth0 and powrat binned): id-vds at vgs = 10 V', variant='heating', bias=dict(vg=10.0), analysis=VD_SWEEP, overrides=BIN, cells=DC_I('i(vd)'))
add('noise_binned', 'the output noise of the binned card, cothrml 1, coflick 1, vgs = 5 V', kind='noise', bias=dict(vg=5.0, vd=20.0), analysis=NOISE_GRID, overrides=BIN | {'cothrml': 1, 'coflick': 1}, cells=NOISE)
add('binned_hot', 'the binned card at 150 C: id-vds at vgs = 5 V', bias=dict(vg=5.0), analysis=VD_SWEEP, overrides=BIN, temp=150.0, cells=DC_I('i(vd)'))


# ================================================================ writing
def camel(s):
    return ''.join(w.capitalize() for w in s.split('_'))


def msl_literal(msl, value):
    ty = BY_MSL[msl][1]
    inner = ty[len('Option<'):-1] if ty.startswith('Option<') else ty
    if inner == 'i32':
        text = str(int(float(value)))
    elif inner == 'bool':
        text = 'true' if value else 'false'
    else:
        text = number(value)
    return f'Some({text})' if ty.startswith('Option') else text


def is_default(msl, value):
    ty = BY_MSL[msl][1]
    default = BY_MSL[msl][2]
    if default is None or ty in ('bool', 'MosfetPolarity'):
        return False
    return float(default) == float(value)


def cir_value(ng, value):
    msl = NG_TO_MSL[ng]
    ty = BY_MSL[msl][1]
    return str(int(float(value))) if 'i32' in ty else number(value)


def model_values(case, pol, extra=None):
    """The card: the QA card (or none), the variant's and the case's overrides; ngspice names in card order."""
    over = dict(VARIANTS[case.variant][3]) | case.overrides | (extra or {})
    over = {k: v for k, v in over.items() if k not in INSTANCE_ONLY}
    values = [(n, v) for n, v in CARDS[pol]] if case.base_card else []
    values = [(n, over.pop(n, v)) for n, v in values]
    return values + list(over.items())


def device(case, pol, name='m1', nodes=None, msl_nodes=None, width=None, length=None, model='hm', module=None):
    """The .cir line and the MSL placement of the transistor of `case`."""
    variant_module, cir_extra, msl_extra, _, _ = VARIANTS[case.variant]
    module = module or variant_module
    nodes = nodes or f'd g s b{cir_extra}'
    msl_nodes = msl_nodes or f'd, g, s, b{msl_extra}'
    inst = {'l': length or case.l, 'w': width or case.w} | {k: v for k, v in case.instance.items()}
    cir_inst = ' '.join(f'{k}={cir_value(k, v)}' for k, v in inst.items())
    if case.off:
        cir_inst += ' off'
    sign = 1.0 if pol == 'nmos' or not case.signed else -1.0
    if case.ic:
        cir_inst += ' ic=' + ','.join(number(float(x) * sign) for x in case.ic)
    cir = f'{name.upper()} {nodes} {model} {cir_inst}'
    fields = []
    if pol == 'pmos':
        fields.append('polarity: MosfetPolarity::Pmos')
    for k, v in inst.items():
        msl = NG_TO_MSL[k]
        if not is_default(msl, v):
            fields.append(f'{msl}: {msl_literal(msl, v)}')
    if case.off:
        fields.append('off: true')
    if case.ic:
        fields.append('ic: Some([' + ', '.join(number(float(x) * sign) for x in case.ic) + '])')
    for n, v in model_values(case, pol):
        msl = NG_TO_MSL[n]
        # `cosubnode` is written even at its default: the Substrate lists fix it to 1 as their default, so the twins that
        # write 0 are what set it to a value other than a default of the matrix's modules (the coverage gate)
        if not is_default(msl, v) or msl == 'cosubnode':
            fields.append(f'{msl}: {msl_literal(msl, v)}')
    placement = f'let {name} = {module} {{ ' + ', '.join(fields) + f' }}({msl_nodes});'
    return cir, placement


def model_card(case, pol, model='hm'):
    lines = [f'.model {model} {pol} level=73 version={VERSION}']
    lines += [f'+ {n}={cir_value(n, v) if not isinstance(v, str) else v}' for n, v in model_values(case, pol)]
    return lines


def write_case(case, pol, name=None):
    sign = 1.0 if pol == 'nmos' or not case.signed else -1.0
    b = {k: v * sign for k, v in case.bias.items()}
    name = name or f'{pol}_{case.name}'
    cond = f'{pol}, {case.condition}'
    module, _, _, _, signals = VARIANTS[case.variant]
    cir, body, sig = [f'* {cond}'], [], ['b', 'd', 'g', 's']
    uses = {f'use std::spice::hisim::{module};'}
    if pol == 'pmos':
        uses.add('use std::spice::mosfet::MosfetPolarity;')
    if case.kind in ('direct', 'op'):
        for src, node in (('vd', 'd'), ('vg', 'g'), ('vs', 's'), ('vb', 'b')):
            ac = ' AC 1' if case.ac == src else ''
            cir.append(f'{src.upper()} {node} 0 DC {number(b[src])}{ac}')
            body.append(f'let {src} = Source {{ dc: {number(b[src])}' + (', ac: 1.0' if ac else '') + f' }}({node}, gnd);')
    else:
        sig.append('supply')
        r = case.resistor if case.kind == 'noise' else 1000.0
        cir.append(f'VDD supply 0 DC {number(b["vd"])}')
        body.append(f'let vdd = Source {{ dc: {number(b["vd"])} }}(supply, gnd);')
        if case.kind == 'noise':
            cir.append(f'VG g 0 DC {number(b["vg"])} AC 1')
            body.append(f'let vg = Source {{ dc: {number(b["vg"])}, ac: 1.0 }}(g, gnd);')
        else:
            v2 = number(10.0 * sign)
            td, tr, tf, pw, per = (number(x) for x in case.pulse)
            cir.append(f'VG g 0 PULSE(0.0 {v2} {td} {tr} {tf} {pw} {per})')
            body.append(f'let vg = VoltageSource(g, gnd) {{ waveform: pulse {{ v1: 0.0, v2: {v2}, td: {td}, tr: {tr}, tf: {tf}, pw: Some({pw}), per: Some({per}) }} }};')
            uses.add('use std::spice::source::{VoltageSource, pulse};')
        cir += [f'VS s 0 DC {number(b["vs"])}', f'VB b 0 DC {number(b["vb"])}', f'R1 supply d {number(r)}']
        body += [f'let vs = Source {{ dc: {number(b["vs"])} }}(s, gnd);', f'let vb = Source {{ dc: {number(b["vb"])} }}(b, gnd);',
                 f'let r1 = {"NoisyResistor" if case.kind == "noise" else "Resistor"} {{ r: {number(r)} }}(supply, d);']
    if 'sub' in signals:
        sig.append('sub')
        ac = ' AC 1' if case.ac == 'vsub' else ''
        cir.append(f'VSUB sub 0 DC {number(b["vsub"])}{ac}')
        body.append(f'let vsub = Source {{ dc: {number(b["vsub"])}' + (', ac: 1.0' if ac else '') + ' }(sub, gnd);')
    dev_cir, placement = device(case, pol)
    cir.append(dev_cir)
    body.append(placement)
    cir += model_card(case, pol)
    if case.temp is not None:
        cir.append(f'.options temp={number(case.temp)}')
    kind, *rest = case.analysis if case.analysis else ('op',)
    if kind == 'op':
        cir.append('.op')
    elif kind == 'dc':
        src, start, stop, step = rest
        cir.append(f'.dc {src} {number(start * sign)} {number(stop * sign)} {number(step * sign)}')
    elif kind == 'ac':
        cir.append(f'.ac {rest[0]}')
    elif kind == 'noise':
        cir.append(f'.noise v(d) vg {rest[0]}')
    elif kind == 'tran':
        cir.append(f'.tran {rest[0]}')
    cir.append('.end')
    decls = [f'    signal {x}: Electrical;' for x in sorted(set(sig))]
    if 't' in signals:
        decls.append('    signal t: Thermal;')
    note = ' The resistor carries its thermal noise, as ngspice\'s does.' if case.kind == 'noise' else ''
    msl = [f'//! Twin of `{name}.cir`: {cond}.{note}', 'mod devices;', 'use devices::*;'] + sorted(uses) + ['', f'module {camel(name)}() {{'] + decls + [f'    {line}' for line in body] + ['}']
    open(f'{OUT}/{name}.cir', 'w').write('\n'.join(cir) + '\n')
    open(f'{OUT}/{name}.msl', 'w').write('\n'.join(msl) + '\n')
    return [(name, cond, kind, q, c) for q, c in case.cells]


def write_circuits():
    """The inverter chain and the ring oscillator: both polarities in one circuit, at 10 V."""
    rows = []
    base = Case('x', 'x', l=2e-6, w=20e-6)
    def pair(nm, inp, out):
        n_cir, n_msl = device(base, 'nmos', name=f'mn{nm}', nodes=f'{out} {inp} 0 0', msl_nodes=f'{out}, {inp}, gnd, gnd', model='hn')
        p_cir, p_msl = device(base, 'pmos', name=f'mp{nm}', nodes=f'{out} {inp} supply supply', msl_nodes=f'{out}, {inp}, supply, supply', width=40e-6, model='hp')
        return [n_cir, p_cir], [n_msl, p_msl]
    cards = model_card(base, 'nmos', 'hn') + model_card(base, 'pmos', 'hp')
    uses = ['use std::spice::mosfet::MosfetPolarity;', f'use std::spice::hisim::{BASE};']
    name = 'inverter_chain'
    cond = 'an inverter driving an inverter at 10 V (nmos and pmos, L = 2 um, W = 20 um and 40 um): a pulse at the input'
    cir = [f'* {cond}', 'VDD supply 0 DC 10.0', 'VIN input 0 PULSE(0.0 10.0 2e-08 2e-09 2e-09 1e-07 2.4e-07)']
    msl = ['let vdd = Source { dc: 10.0 }(supply, gnd);', 'let vin = VoltageSource(input, gnd) { waveform: pulse { v1: 0.0, v2: 10.0, td: 2e-08, tr: 2e-09, tf: 2e-09, pw: Some(1e-07), per: Some(2.4e-07) } };']
    for nm, a, o in (('1', 'input', 'a'), ('2', 'a', 'z')):
        c, m = pair(nm, a, o); cir += c; msl += m
    cir += cards + ['.tran 1e-10 5e-07 0 1e-10', '.end']
    text = [f'//! Twin of `{name}.cir`: {cond}.', 'mod devices;', 'use devices::*;'] + uses + ['use std::spice::source::{VoltageSource, pulse};', '', f'module {camel(name)}() {{'] + [f'    signal {x}: Electrical;' for x in ('a', 'input', 'supply', 'z')] + [f'    {l}' for l in msl] + ['}']
    open(f'{OUT}/{name}.cir', 'w').write('\n'.join(cir) + '\n'); open(f'{OUT}/{name}.msl', 'w').write('\n'.join(text) + '\n')
    rows.append((name, cond, 'tran', ['v(a)', 'v(z)'], 'TRAN_VOLTAGE'))
    name = 'ring_oscillator'
    cond = 'a ring oscillator of three inverters at 10 V, started by a current pulse into the first node'
    cir = [f'* {cond}', 'VDD supply 0 DC 10.0', 'I1 0 n1 PULSE(0.0 0.001 0.0 1e-09 1e-09 5e-09 1.0)']
    msl = ['let vdd = Source { dc: 10.0 }(supply, gnd);', 'let i1 = CurrentSource(gnd, n1) { waveform: pulse { v1: 0.0, v2: 0.001, td: 0.0, tr: 1e-09, tf: 1e-09, pw: Some(5e-09), per: Some(1.0) } };']
    for nm, a, o in (('1', 'n1', 'n2'), ('2', 'n2', 'n3'), ('3', 'n3', 'n1')):
        c, m = pair(nm, a, o); cir += c; msl += m
    cir += cards + ['.tran 1e-10 3e-07 0 5e-11', '.end']
    text = [f'//! Twin of `{name}.cir`: {cond}.', 'mod devices;', 'use devices::*;'] + uses + ['use std::spice::source::{CurrentSource, pulse};', '', f'module {camel(name)}() {{'] + [f'    signal {x}: Electrical;' for x in ('n1', 'n2', 'n3', 'supply')] + [f'    {l}' for l in msl] + ['}']
    open(f'{OUT}/{name}.cir', 'w').write('\n'.join(cir) + '\n'); open(f'{OUT}/{name}.msl', 'w').write('\n'.join(text) + '\n')
    rows.append((name, cond, 'tran', ['v(n1)', 'v(n2)', 'v(n3)'], 'TRAN_VOLTAGE'))
    return rows


DEVICES = '''//! The twins' own sources and resistors: the library's `Resistor` and a DC `VoltageSource` whose `dc` a sweep sets are not placed
//! here until their phase closes (spec-closure SC1). The noise cells take the resistor with its thermal noise, as ngspice's
//! resistor has it.
/// An ideal resistor.
pub module Resistor(p: Electrical, n: Electrical) {
    r: f64 where r > 0.0;
}
analog for Resistor { i(p, n) +> v(p, n) / r; }

/// A resistor with its thermal noise: a white current of density `4 k T / r` beside its conductance.
pub module NoisyResistor(p: Electrical, n: Electrical) {
    r: f64 where r > 0.0;
}
analog for NoisyResistor {
    i(p, n) +> v(p, n) / r + white_noise(4.0 * BOLTZMANN_CONSTANT * temperature().unwrap_or(AMBIENT_TEMPERATURE) / r, "thermal");
}

/// An independent voltage source: a DC value scaled by source stepping, plus a small-signal stimulus.
pub module Source(p: Electrical, n: Electrical) {
    dc: f64 = 0.0;
    ac: f64 = 0.0;
}
analog for Source { v(p, n) +> dc * source_scale() + ac_stim(ac); }
'''

REFUSED = [
    ('well-proximity and stress parameters of the BSIM kind', 'dc', 'HiSIM_HV has no well-proximity effect: hsmhv{0}.c names no `sca`/`scb`/`scc`/`web`/`wec`; its stress is the STI/LOD model (`coisti`, sa, sb, sd, the *sti* parameters), which the rows `sti` and `binned_features` cover'),
    ('binned cards selected by geometry (lmin, lmax, wmin, wmax)', 'dc', 'hsmhv{0}set.c only warns when the instance lies outside lmin-lmax, wmin-wmax and selects no bin by them; the binned rows are the l, w, p parameters of one card at two geometries and two binning exponents, and the range parameters are set in `instance_flags_op`'),
    ('the initial conditions `ic` in a transient with uic', 'tran', 'the walker runs the twin transient from the operating point and reads no `uic` (crates/piperine-parity/src/spice/run.rs TransientComparison::options), so a `uic` deck has no twin of the same run; the `ic` param is set in the operating-point twin `instance_flags_op`, where both sides ignore them'),
]


# the AC stamps of hsmhv{0}ld.c that are not the derivative of the charges the device integrates (deviation HSM-3 for
# HiSIM_HV 1, HSM-4 for HiSIM_HV 2): with `cvdsover` not 0 and `coadov` 1 the outer overlap charges are computed; the
# transient integrates qgext and qbext in the gate and bulk states, whose counter-charge goes to the inner source, and qdext
# as a state of the outer drain alone, with no counter-charge; the capacitance matrix `ydyn` that the AC analysis stamps puts
# the counter-charge of all three, the derivatives of qsext = -(qdext + qgext + qbext), on the outer source. The library
# writes the integrated charges (`i(d) +> ddt(qdext)`) and differentiates them exactly
HAND_JACOBIAN = {
    1: ('recorded deviation of ngspice-47, not of the library: with cvdsover not 0 and coadov 1, the transient integrates '
        'Qgext and Qbext in the gate and bulk states (hsmhvld.c lines 2011 and 2017; their counter-charge, cq_sP of line 2365, '
        'on the inner source) and Qdext as a state of the outer drain alone (line 2033, integrated at 2330; cq_sE is only '
        'a Newton correction, 2410-2419), while the capacitance matrix ydyn that hsmhvacld.c stamps puts the derivatives of '
        'Qsext = -(Qdext + Qgext + Qbext) (hsmhveval.c 6195-6214) on the outer source (hsmhvld.c 2088-2092): the AC stamps '
        'are not the derivative of the charges ngspice integrates, which the library writes (i(d) +> ddt(qdext)) and '
        'differentiates exactly; the twin (case {case}) is kept; the deviation is HSM-3 of '
        '.specs/features/spice-models/deviations.md'),
    2: ('recorded deviation of ngspice-47, not of the library: with cvdsover not 0 and coadov 1, the transient integrates '
        'Qgext and Qbext in the gate and bulk states (hsmhv2ld.c lines 2186 and 2192; their counter-charge, cq_sP of line 2540, '
        'on the inner source) and Qdext as a state of the outer drain alone (line 2208, integrated at 2505; cq_sE is only '
        'a Newton correction, 2585-2594), while the capacitance matrix ydyn that hsmhv2acld.c stamps puts the derivatives of '
        'Qsext = -(Qdext + Qgext + Qbext) (hsmhv2eval.c 5934-5960) on the outer source (hsmhv2ld.c 2263-2267): the AC stamps '
        'are not the derivative of the charges ngspice integrates, which the library writes (i(d) +> ddt(qdext)) and '
        'differentiates exactly; the twin (case {case}) is kept; the deviation is HSM-4 of '
        '.specs/features/spice-models/deviations.md'),
}


def outer_overlap_charges(name):
    """Whether the card of the twin `name` makes the outer overlap charges: `cvdsover` (or one of its binning terms) not 0,
    `coadov` not 0; the last entry of a name on the card wins, as in ngspice."""
    values = {}
    for found in re.finditer(r'^\+\s*(\w+)\s*=\s*(\S+)', open(f'{OUT}/{name}.cir').read(), re.M):
        values[found.group(1).lower()] = found.group(2)
    outer = any(float(values.get(key, '0')) != 0.0 for key in ('cvdsover', 'lcvdsover', 'wcvdsover', 'pcvdsover'))
    return outer and float(values.get('coadov', '1')) != 0.0


def main():
    if os.path.isdir(OUT):
        shutil.rmtree(OUT)
    os.makedirs(OUT)
    open(f'{OUT}/devices.msl', 'w').write(DEVICES)
    rows = []
    for case in CASES:
        for pol in case.polarities:
            rows += write_case(case, pol)
    qa_rows, qa_notes = qa.write(GEN, sys.modules[__name__])
    rows += qa_rows
    rows += write_circuits()
    names = [r[0] for r in rows]
    product = {1: 'HiSIM_HV 1.2.4 (ngspice level 73, version 1.24)', 2: 'HiSIM_HV 2.2.0 (ngspice level 73, version 2.20)'}[GEN]
    head = [f'# The parity matrix of {product} (T143, design 6.2): the library\'s {BASE} terminal lists against ngspice-47, from',
            f'# the QA cards of `tests/hisimhv{GEN}/nmos/parameters/{{nmos,pmos}}Parameters` (W = 50 um, L = 5 um unless a row says otherwise).',
            '# The MOS rows at high voltage, the drift region, self-heating, the substrate node, every model selector, the geometry grid,',
            f'# binned cards, three temperatures and tnom = 50 C, and the decks of ngspice\'s tests/hisimhv{GEN} translated. Written by a',
            '# generator from one table of cases; the pmos twins negate every bias.']
    if DROPPED:
        head.append(f'# The QA card entries ngspice-47 hisimhv{GEN} does not know (it warns and ignores them) are left out: {", ".join(DROPPED)}.')
    head.append('')
    deviating = 0
    for name, cond, analysis, q, c in rows:
        if analysis in ('ac', 'noise') and outer_overlap_charges(name):
            head += ['[[cell]]', f'condition = "{cond}"', f'analysis = "{analysis}"', f'reason = "{HAND_JACOBIAN[GEN].format(case=name)}"', '']
            deviating += 1
            continue
        qs = ', '.join(f'"{x}"' for x in q)
        head += ['[[cell]]', f'condition = "{cond}"', f'analysis = "{analysis}"', f'case = "{name}"', f'quantities = [{qs}]', f'contract = "{c}"', '']
    for cond, analysis, reason in REFUSED:
        head += ['[[cell]]', f'condition = "{cond}"', f'analysis = "{analysis}"', f'reason = "{reason.format("" if GEN == 1 else "2")}"', '']
    for cond, analysis, reason in qa_notes:
        head += ['[[cell]]', f'condition = "{cond}"', f'analysis = "{analysis}"', f'reason = "{reason}"', '']
    open(f'{OUT}/matrix.toml', 'w').write('\n'.join(head))
    twins = len({r[0] for r in rows})
    print(f'hisim_hv{GEN}: {len(rows)} cells, {twins} twins, {len(REFUSED) + len(qa_notes) + deviating} refusals; dropped card entries: {DROPPED}')
    from collections import Counter
    print(Counter(r[2] for r in rows))


if __name__ == '__main__':
    main()
