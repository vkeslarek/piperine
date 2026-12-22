"""Writes the parity matrix of HiSIM 2 (T140): crates/piperine-parity/tests/spice/hisim/hisim2/.

One table of cases; each case writes a `.cir` (ngspice-47, level 68) and a `.msl` (the twin) from the QA card of
`~/Git/ngspice-47/tests/hisim/{nmos,pmos}/parameters/{nmos,pmos}Parameters` plus the case's overrides, and one or more
cells of `matrix.toml`. The decks of `tests/hisim/{nmos,pmos}/qaSpec` are translated by `qa.py`.
Run: python3 gen.py (from this directory), then python3 coverage.py.
"""
import os, sys, shutil
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from params import read
from card import card
from values import VALUES
import qa
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6))  # the repository root
NGSPICE = os.environ.get('NGSPICE_SOURCE', os.path.expanduser('~/Git/ngspice-47'))  # ngspice-47's source tree, read only

OUT = os.path.join(REPO, 'crates/piperine-parity/tests/spice/hisim/hisim2')
BASE = 'Hisim2'
PARAMS = read()
BY_MSL = {p[0]: p for p in PARAMS}
NG_TO_MSL = {p[3]: p[0] for p in PARAMS if p[3]}
KNOWN = set(NG_TO_MSL)
# Instance parameters of ngspice's hsm2.c that are not model parameters: they go on the `M` line. The names that are both
# (corbnet, rbpb..rbsb, corg, rshg, ngcon, xgw, xgl, nf, mphdfm) are one param of the module; `ngcon`, `xgw`, `xgl` and `nf`
# go on the `M` line as the QA decks write them, the others on the card.
INSTANCE_ONLY = set('ad as dtemp l m nf ngcon nrd nrs nsubcdfm off pd ps sa sb sd sca scb scc temp w xgl xgw'.split())
CARDS = {pol: [(n, v) for n, v in card(pol) if n in KNOWN] for pol in ('nmos', 'pmos')}
DROPPED = sorted({n for pol in ('nmos', 'pmos') for n, _ in card(pol) if n not in KNOWN})
L0, W0 = 100e-9, 10e-6


def number(value):
    """A float literal both sides read the same."""
    x = float(value)
    return repr(x + 0.0 if x != 0.0 else 0.0)


def default_of(ng):
    default = BY_MSL[NG_TO_MSL[ng]][2]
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
    return None


def moved(ng, pol='nmos'):
    """The value a perturbation sets `ng` to: its row of values.py, else 1.1 times its base."""
    in_card = dict(CARDS[pol]).get(ng)
    if ng in VALUES and not (in_card is not None and float(in_card) == float(VALUES[ng])) and default_of(ng) != float(VALUES[ng]):
        return VALUES[ng]
    base = base_of(ng, pol)
    if base is None:
        raise SystemExit(f'hisim2: no value for `{ng}`: add a row to values.py')
    return float(f'{base * 1.1:.6g}')


def perturb(*names, **fixed):
    """The overrides that move every name of `names`, plus `fixed` as given."""
    for n in list(names) + list(fixed):
        if n not in KNOWN:
            raise SystemExit(f'hisim2: `{n}` is no parameter of Hisim2')
    out = {n: moved(n) for n in names}
    out.update(fixed)
    return out


class Case:
    """One twin: its circuit, card overrides and cells."""

    def __init__(self, name, condition, kind='direct', bias=None, analysis=None, overrides=None, instance=None, cells=None,
                 temp=None, l=L0, w=W0, ac=None, ic=None, off=False, base_card=True, polarities=('nmos', 'pmos'), signed=True,
                 resistor=100.0, pulse=(1e-9, 1e-10, 1e-10, 2.5e-8, 5e-8), high=1.8, gate_resistor=1000.0):
        self.name, self.condition, self.kind = name, condition, kind
        self.bias = dict(vd=0.0, vg=0.0, vs=0.0, vb=0.0) | (bias or {})
        self.analysis, self.cells, self.temp, self.l, self.w, self.ac = analysis, cells, temp, l, w, ac
        for k in list((overrides or {})) + list((instance or {})):
            if k not in KNOWN:
                raise SystemExit(f'hisim2: `{k}` is no parameter of Hisim2 ({name})')
        self.overrides = dict(overrides or {})
        self.instance = dict(instance or {})
        self.ic, self.off, self.base_card, self.polarities = ic, off, base_card, polarities
        self.signed, self.resistor, self.pulse, self.high, self.gate_resistor = signed, resistor, pulse, high, gate_resistor


CASES = []


def add(*args, **kwargs):
    CASES.append(Case(*args, **kwargs))


def dc(source, start, stop, step):
    return ('dc', source, start, stop, step)


def DC_I(*q):
    return [(list(q), 'DC_CURRENT')]


def AC_I(*q):
    return [(list(q), 'AC_MAGNITUDE')]


NOISE = [(['onoise', 'onoise_total'], 'NOISE')]
VD_SWEEP = dc('vd', 0.0, 1.8, 0.05)
VG_SWEEP = dc('vg', 0.0, 1.8, 0.05)
AC_GRID = ('ac', 'dec 5 1e3 1e10')
NOISE_GRID = ('noise', 'dec 10 1e3 1e11')
JUNCTION_AREAS = {'ad': 1e-12, 'as': 1e-12, 'pd': 4e-6, 'ps': 4e-6}
RECIP_OFF = {'corecip': 0}

# ---------------------------------------------------------------- the MOS rows
for vg in (0.6, 1.0, 1.4, 1.8):
    for vb, btag in ((0.0, 'zero'), (-0.5, 'half'), (-1.0, 'deep')):
        add(f'idvd_vg{int(round(vg * 10))}_vbs_{btag}', f'id-vds to 1.8 V at vgs = {vg} V, vbs = {vb} V: drain and bulk currents', bias=dict(vg=vg, vb=vb), analysis=VD_SWEEP, cells=DC_I('i(vd)', 'i(vb)'))
for vd, dtag in ((0.05, 'low_vd'), (1.5, 'high_vd')):
    for vb, btag in ((0.0, 'zero'), (-0.5, 'half'), (-1.0, 'deep')):
        add(f'idvg_{dtag}_vbs_{btag}', f'id-vgs to 1.8 V at vds = {vd} V, vbs = {vb} V', bias=dict(vd=vd, vb=vb), analysis=VG_SWEEP, cells=DC_I('i(vd)', 'i(vs)'))
    add(f'subthreshold_{dtag}', f'subthreshold: id-vgs from -0.3 V to 0.6 V at vds = {vd} V', bias=dict(vd=vd), analysis=dc('vg', -0.3, 0.6, 0.01), cells=DC_I('i(vd)'))
add('forward_body_bias', 'a forward body bias: id-vgs at vds = 0.05 V, vbs = 0.3 V', bias=dict(vd=0.05, vb=0.3), analysis=VG_SWEEP, cells=DC_I('i(vd)', 'i(vb)'))
for vg in (1.0, 1.8):
    add(f'reverse_vg{int(round(vg * 10))}', f'reverse mode: vds from 0 to -1.8 V at vgs = {vg} V (the drain and source exchange their roles)', bias=dict(vg=vg), analysis=dc('vd', 0.0, -1.8, -0.05), cells=DC_I('i(vd)', 'i(vs)'))
add('reverse_series_resistances', 'reverse mode with the series resistances as internal nodes (corsrd = -1, rs, rd, rsh, nrd = 2, nrs = 1.5): vds from 0 to -1.8 V at vgs = 1.2 V', bias=dict(vg=1.2), analysis=dc('vd', 0.0, -1.8, -0.05),
    overrides=perturb('rs', 'rd', 'rsh', corsrd=-1), instance={'nrd': 2.0, 'nrs': 1.5}, cells=DC_I('i(vd)', 'i(vs)'))
add('body_diode_forward', 'the body junctions forward: vbs from 0 to 0.8 V, the other terminals at 0 V: bulk and drain currents', analysis=dc('vb', 0.0, 0.8, 0.02), instance=JUNCTION_AREAS, cells=DC_I('i(vb)', 'i(vd)'))
add('body_diode_junction_params', 'the forward junctions with js0, js0sw, nj, njsw, xti moved: vbs from 0 to 0.8 V', analysis=dc('vb', 0.0, 0.8, 0.02), overrides=perturb('js0', 'js0sw', 'nj', 'njsw', 'xti', 'vdiffj'),
    instance=JUNCTION_AREAS, cells=DC_I('i(vb)', 'i(vd)'))
JUNCTION_REVERSE = perturb('cisb', 'cvb', 'ctemp', 'cisbk', 'cvbk', 'divx', 'xti2', 'js0sw', 'vdiffj')
for temp, ttag in ((None, 'room'), (150.0, 'hot')):
    add(f'body_diode_reverse_{ttag}', 'the junctions in reverse to 1.8 V on the drain with the reverse-bias parameters (cisb, cvb, ctemp, cisbk, cvbk, divx, xti2, js0sw, vdiffj) at vgs = 0 V' + (' at 150 C' if temp else ''), analysis=VD_SWEEP,
        overrides=JUNCTION_REVERSE, instance=JUNCTION_AREAS, temp=temp, cells=DC_I('i(vd)', 'i(vb)'))

# ---------------------------------------------------------------- the selectors at each value
for corsrd in (-1, 1, 2):
    add(f'series_resistances_corsrd{"m1" if corsrd < 0 else corsrd}', f'corsrd = {corsrd} with rs, rd, rsh moved and nrd = 2, nrs = 1.5' + {-1: ' (internal nodes)', 1: ' (the resistances inside the bias loop)', 2: ' (the analytical form)'}[corsrd] + ': id-vds at vgs = 1.2 V',
        bias=dict(vg=1.2), analysis=VD_SWEEP, overrides=perturb('rs', 'rd', 'rsh', corsrd=corsrd), instance={'nrd': 2.0, 'nrs': 1.5}, cells=DC_I('i(vd)'))
add('gate_resistance_idvd', 'corg = 1 with rshg = 10, ngcon = 0.1, xgw, xgl: id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides={'corg': 1, 'rshg': 10.0}, instance={'ngcon': 0.1, 'xgw': 1e-7, 'xgl': 1e-8}, cells=DC_I('i(vd)'))
RBNET = perturb('rbpb', 'rbpd', 'rbps', 'rbdb', 'rbsb', 'gbmin', corbnet=1)
add('body_network_idvd', 'corbnet = 1 with rbpb, rbpd, rbps, rbdb, rbsb, gbmin moved and coisub = 1: id-vds at vgs = 1.2 V, drain and bulk currents', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides=RBNET | {'coisub': 1}, instance=JUNCTION_AREAS, cells=DC_I('i(vd)', 'i(vb)'))
ISUB = perturb('sub1', 'sub2', 'svgs', 'svbs', 'svbsl', 'svds', 'slg', 'sub1l', 'sub2l', 'svgsl', 'svgslp', 'svgsw', 'svgswp', 'svbslp', 'slgl', 'slglp', 'sub1lp', coisub=1)
add('substrate_current', 'the substrate current (coisub 1) with sub1, sub2, svgs, svbs, svds, slg, their length and width dependences moved: id-vds at vgs = 1.2 V, drain and bulk currents', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides=ISUB, cells=DC_I('i(vd)', 'i(vb)'))
add('bulk_potential_change', 'the impact-ionization induced bulk potential change (coisub 1, ibpc1, ibpc2): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides=perturb('ibpc1', 'ibpc2', coisub=1), cells=DC_I('i(vd)', 'i(vb)'))
GIDL = perturb('gidl1', 'gidl2', 'gidl3', 'gidl4', 'gidl5', 'gidl6', 'gidl7', cogidl=1)
add('gidl_idvd', 'GIDL and GISL (cogidl 1) with gidl1-7 moved: vds to 1.8 V at vgs = 0 V, drain and bulk currents', analysis=VD_SWEEP, overrides=GIDL, cells=DC_I('i(vd)', 'i(vb)', 'i(vs)'))
add('gidl_idvg', 'GIDL (cogidl 1): vgs from -1 V to 0.5 V at vds = 1.5 V, drain and bulk currents', bias=dict(vd=1.5), analysis=dc('vg', -1.0, 0.5, 0.05), overrides=GIDL, cells=DC_I('i(vd)', 'i(vb)'))
GATE = perturb('gleak1', 'gleak2', 'gleak3', 'gleak4', 'gleak5', 'gleak6', 'gleak7', 'glksd1', 'glksd2', 'glksd3', 'glkb1', 'glkb2', 'glkb3', 'egig', 'igtemp2', 'igtemp3', coiigs=1)
for temp, ttag in ((None, 'room'), (150.0, 'hot')):
    add(f'gate_current_{ttag}', 'the gate currents (coiigs 1) with gleak1-7, glksd1-3, glkb1-3, egig, igtemp2-3 moved: vgs to 1.8 V at vds = 0.05 V' + (' at 150 C' if temp else ''), bias=dict(vd=0.05), analysis=VG_SWEEP,
        overrides=GATE, temp=temp, cells=DC_I('i(vg)', 'i(vd)', 'i(vb)'))
add('gate_current_accumulation', 'the gate-to-bulk current in accumulation (coiigs 1): vgs from -1.5 V to 0 V at vds = 0 V', analysis=dc('vg', -1.5, 0.0, 0.05), overrides=GATE, cells=DC_I('i(vg)', 'i(vb)'))
STI = perturb('nsti', 'wsti', 'wstil', 'wstilp', 'wstiw', 'wstiwp', 'scsti1', 'scsti2', 'vthsti', 'vdsti', 'muesti1', 'muesti2', 'muesti3', 'nsubpsti1', 'nsubpsti2', 'nsubpsti3', 'nsubcsti1', 'nsubcsti2', 'nsubcsti3', 'saref', 'sbref', coisti=1)
add('sti', 'the STI and its stress (coisti 1, every STI parameter moved, sa, sb, sd, nf = 2): subthreshold id-vgs at vds = 1.5 V', bias=dict(vd=1.5), analysis=dc('vg', -0.3, 1.0, 0.02), overrides=STI, instance={'sa': 1e-6, 'sb': 2e-6, 'sd': 1e-6, 'nf': 2.0}, cells=DC_I('i(vd)'))
add('dfm', 'the DFM model (codfm 1, nsubcdfm = 1e17, mphdfm moved): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides=perturb('mphdfm', codfm=1), instance={'nsubcdfm': 1e17}, cells=DC_I('i(vd)'))
add('wpe', 'the well proximity (web, wec, nsubcwpe, nsubpwpe, npextwpe moved; sca, scb, scc on the instance): id-vgs at vds = 1.5 V', bias=dict(vd=1.5), analysis=VG_SWEEP,
    overrides=perturb('web', 'wec', 'nsubcwpe', 'nsubpwpe', 'npextwpe'), instance={'sca': VALUES['sca'], 'scb': VALUES['scb'], 'scc': VALUES['scc']}, cells=DC_I('i(vd)'))
add('ddlt_off', 'coddlt 0 (the old smoothing of Vdseff) with ddltmax, ddltslp, ddltict moved: id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides=perturb('ddltmax', 'ddltslp', 'ddltict', coddlt=0), cells=DC_I('i(vd)'))
add('reciprocity_off', 'corecip 0 (the short-channel terms sc2, scp2, sc4 kept, with sc3vbs) and coqy 1: id-vds at vgs = 1.2 V, vbs = -0.5 V', bias=dict(vg=1.2, vb=-0.5), analysis=VD_SWEEP,
    overrides=perturb('sc2', 'scp2', 'sc4', 'sc3vbs') | RECIP_OFF | {'coqy': 1}, cells=DC_I('i(vd)'))
add('reciprocity_off_idvg', 'corecip 0 with sc2, scp2, sc4 moved: id-vgs at vds = 1.5 V', bias=dict(vd=1.5), analysis=VG_SWEEP, overrides=perturb('sc2', 'scp2', 'sc4') | RECIP_OFF, cells=DC_I('i(vd)'))
add('punch_through_leakage', 'the punch-through current (ptl, ptp, pt2, pt4, pt4p, ptlp) and the drain-induced leakage (gdl, gdlp, gdld): id-vds at vgs = 0 V', analysis=VD_SWEEP,
    overrides=perturb('ptl', 'ptp', 'pt2', 'pt4', 'pt4p', 'ptlp', 'gdl', 'gdlp', 'gdld'), cells=DC_I('i(vd)'))
for pol, floor in (('nmos', -3.0), ('pmos', 3.0)):
    add('accumulation_floor', f'vgsmin = {floor:g} V (the floor of the expected gate bias, mirrored for pmos as its default is, hsm2set.c): id-vgs from -1.5 V to 1 V at vds = 0.05 V', bias=dict(vd=0.05), analysis=dc('vg', -1.5, 1.0, 0.05), overrides={'vgsmin': floor}, polarities=(pol,), cells=DC_I('i(vd)', 'i(vg)'))
add('no_card', 'no model card: every parameter at its default (W = 10 um, L = 100 nm): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, base_card=False, cells=DC_I('i(vd)'))

# ---------------------------------------------------------------- the depletion-mode device (codep 1)
DEP = perturb('ndepm', 'ndepml', 'ndepmlp', 'tndep', 'depleak', 'depleakl', 'depleaklp', 'depeta', 'depmue0', 'depmue0l', 'depmue0lp', 'depmue1', 'depmue1l', 'depmue1lp',
              'depmueback0', 'depmueback0l', 'depmueback0lp', 'depmueback1', 'depmueback1l', 'depmueback1lp', 'depmueph0', 'depmueph1', 'depvmax', 'depvmaxl', 'depvmaxlp',
              'depvdsef1', 'depvdsef1l', 'depvdsef1lp', 'depvdsef2', 'depvdsef2l', 'depvdsef2lp', 'depbb', 'depmuetmp')
add('depletion_idvd', 'the depletion-mode device (codep 1): id-vds at vgs = 0 V', analysis=VD_SWEEP, overrides={'codep': 1}, cells=DC_I('i(vd)', 'i(vb)'))
add('depletion_idvd_on', 'the depletion-mode device (codep 1): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides={'codep': 1}, cells=DC_I('i(vd)'))
add('depletion_idvg', 'the depletion-mode device (codep 1): id-vgs from -1.5 V to 1.8 V at vds = 1.0 V', bias=dict(vd=1.0), analysis=dc('vg', -1.5, 1.8, 0.05), overrides={'codep': 1}, cells=DC_I('i(vd)'))
add('depletion_body_bias', 'the depletion-mode device (codep 1): id-vgs at vds = 0.05 V, vbs = -1 V', bias=dict(vd=0.05, vb=-1.0), analysis=dc('vg', -1.5, 1.8, 0.05), overrides={'codep': 1}, cells=DC_I('i(vd)'))
add('depletion_reverse', 'the depletion-mode device (codep 1) in reverse mode: vds from 0 to -1.5 V at vgs = 0.5 V', bias=dict(vg=0.5), analysis=dc('vd', 0.0, -1.5, -0.05), overrides={'codep': 1}, cells=DC_I('i(vd)', 'i(vs)'))
add('depletion_no_card', 'the depletion-mode device with no card but codep 1 (the depletion defaults of hsm2set.c 522-530: vfbc, nsubc, lp, nsubp, muesr1, corecip, copprv): id-vgs at vds = 1.0 V', bias=dict(vd=1.0), analysis=dc('vg', -1.5, 1.8, 0.05), overrides={'codep': 1}, base_card=False, cells=DC_I('i(vd)'))
for temp, ttag in ((None, 'room'), (150.0, 'hot'), (-55.0, 'cold')):
    add(f'depletion_params_{ttag}', 'the depletion-mode device with every dep* parameter, ndepm and tndep moved: id-vds at vgs = 0.5 V' + (f' at {temp:g} C' if temp else ''), bias=dict(vg=0.5), analysis=VD_SWEEP, overrides=DEP | {'codep': 1}, temp=temp, cells=DC_I('i(vd)'))
add('depletion_params_idvg', 'the depletion-mode device with the dep* parameters moved: id-vgs at vds = 1.0 V', bias=dict(vd=1.0), analysis=dc('vg', -1.5, 1.8, 0.05), overrides=DEP | {'codep': 1}, cells=DC_I('i(vd)'))
add('depletion_series_resistances', 'the depletion-mode device with corsrd = 1 (which hsm2set.c 787-790 resets to -1), rs, rd, rsh moved, nrd = 2, nrs = 1.5: id-vds at vgs = 0.5 V', bias=dict(vg=0.5), analysis=VD_SWEEP,
    overrides=perturb('rs', 'rd', 'rsh', codep=1, corsrd=1), instance={'nrd': 2.0, 'nrs': 1.5}, cells=DC_I('i(vd)'))
add('depletion_features', 'the depletion-mode device with coisub, cogidl, coiigs and coisti 1 (coisti is skipped by hsm2set.c in depletion mode): id-vds at vgs = 0.5 V, drain, bulk and gate currents', bias=dict(vg=0.5), analysis=VD_SWEEP,
    overrides={'codep': 1, 'coisub': 1, 'cogidl': 1, 'coiigs': 1, 'coisti': 1, 'wsti': VALUES['wsti']}, cells=DC_I('i(vd)', 'i(vb)', 'i(vg)'))
add('ac_depletion', 'the depletion-mode device: the admittances from the gate at vgs = 0 V, vds = 1 V', bias=dict(vd=1.0), analysis=AC_GRID, ac='vg', overrides={'codep': 1}, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)', 'i(vb)'))
add('ac_depletion_on', 'the depletion-mode device: the admittances from the drain at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vd', overrides={'codep': 1}, cells=AC_I('i(vd)', 'i(vg)', 'i(vs)'))
add('ac_depletion_nqs', 'the depletion-mode device with conqs 1: the admittances from the gate at vgs = 0.5 V, vds = 1 V', bias=dict(vg=0.5, vd=1.0), analysis=('ac', 'dec 5 1e3 1e11'), ac='vg', overrides=perturb('dly1', 'dly2', codep=1, conqs=1), cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('transient_depletion', 'the depletion-mode device in a transient: the gate steps from 0 to 1.8 V, the drain behind 1 kOhm from 1.8 V', kind='tran_step', bias=dict(vd=1.8), analysis=('tran', '1e-10 5e-08 0 1e-10'), overrides={'codep': 1}, cells=[(['v(d)'], 'TRAN_VOLTAGE')])

# ---------------------------------------------------------------- AC: the admittances, the charge selectors and NQS
for vg, vd in ((0.0, 0.0), (0.6, 0.0), (1.2, 0.0), (0.6, 1.2), (1.2, 1.8)):
    add(f'ac_vg{int(round(vg * 10))}_vd{int(round(vd * 10))}', f'the admittances from the gate at vgs = {vg} V, vds = {vd} V', bias=dict(vg=vg, vd=vd), analysis=AC_GRID, ac='vg', cells=AC_I('i(vg)', 'i(vd)', 'i(vs)', 'i(vb)'))
add('ac_drain_driven', 'the admittances from the drain at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vd', cells=AC_I('i(vd)', 'i(vg)', 'i(vs)'))
add('ac_bulk_driven', 'the admittances from the bulk at vgs = 1.2 V, vds = 1 V, vbs = -0.5 V', bias=dict(vg=1.2, vd=1.0, vb=-0.5), analysis=AC_GRID, ac='vb', instance=JUNCTION_AREAS, cells=AC_I('i(vb)', 'i(vd)', 'i(vg)'))
add('ac_reverse', 'reverse mode: the admittances from the gate at vgs = 1.2 V, vds = -1 V', bias=dict(vg=1.2, vd=-1.0), analysis=AC_GRID, ac='vg', cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
OVERLAP = perturb('ovslp', 'ovmag', 'vfbover', 'nover', 'lover', 'xqy', 'xqy1', 'xqy2', 'qyrat', 'cgbo', 'tpoly', 'pgd1', 'pgd2', 'pgd4', 'kappa')
for vg in (0.3, 1.5):
    add(f'ac_overlap_params_vg{int(round(vg * 10))}', f'the overlap, outer and lateral-field charges moved (ovslp, ovmag, vfbover, nover, lover, xqy, xqy1, xqy2, qyrat, cgbo, tpoly, pgd1, pgd2, pgd4, kappa) with corecip 0 and coqy 1: the admittances from the gate at vgs = {vg} V, vds = 1 V', bias=dict(vg=vg, vd=1.0), analysis=AC_GRID, ac='vg',
        overrides=OVERLAP | RECIP_OFF | {'coqy': 1}, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)', 'i(vb)'))
for coqovsm in (0, 2):
    add(f'ac_overlap_smoothing_{coqovsm}', f'coqovsm {coqovsm} (the smoothing of the overlap charge): the admittances from the gate at vgs = 0.3 V, vds = 1 V', bias=dict(vg=0.3, vd=1.0), analysis=AC_GRID, ac='vg', overrides={'coqovsm': coqovsm}, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('ac_overlap_constant', 'nover = 0 with cgso, cgdo given (the constant overlap capacitances): the admittances from the gate at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vg', overrides=perturb('cgso', 'cgdo', nover=0.0), cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('ac_overlap_not_given', 'nover = 0 with cgso, cgdo not given (the overlap from lover and tox): the admittances from the gate at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vg', overrides={'nover': 0.0}, base_card=False, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('ac_overlap_off', 'coovlp 0 and coadov 0: the admittances from the gate at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vg', overrides={'coovlp': 0, 'coadov': 0}, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('ac_reciprocity_off', 'corecip 0: the admittances from the gate at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vg', overrides=RECIP_OFF, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('ac_gate_resistance', 'the gate resistance (corg 1, rshg = 10, ngcon = 0.1, xgw, xgl): the admittances from the gate at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vg', overrides={'corg': 1, 'rshg': 10.0}, instance={'ngcon': 0.1, 'xgw': 1e-7, 'xgl': 1e-8}, cells=AC_I('i(vg)', 'i(vd)'))
add('ac_body_network', 'the body resistance network (corbnet 1, rbpb, rbpd, rbps, rbdb, rbsb, gbmin moved): the admittances from the drain at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vd', overrides=RBNET, instance=JUNCTION_AREAS, cells=AC_I('i(vd)', 'i(vb)'))
add('ac_series_resistances', 'the series resistances as internal nodes (corsrd -1, rs, rd, rsh moved, nrd = 2, nrs = 1.5): the admittances from the gate at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vg', overrides=perturb('rs', 'rd', 'rsh', corsrd=-1), instance={'nrd': 2.0, 'nrs': 1.5}, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
NQS = perturb('dly1', 'dly2', 'dly3', conqs=1)
for vg, vd in ((0.6, 1.0), (1.2, 1.0), (1.2, 0.0)):
    add(f'ac_nqs_vg{int(round(vg * 10))}_vd{int(round(vd * 10))}', f'the non-quasi-static model (conqs 1, dly1, dly2, dly3 moved): the admittances from the gate at vgs = {vg} V, vds = {vd} V', bias=dict(vg=vg, vd=vd), analysis=('ac', 'dec 5 1e3 1e11'), ac='vg', overrides=NQS, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)', 'i(vb)'))
add('ac_nqs_overlap_off', 'the non-quasi-static model with coadov 0: the admittances from the gate at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=('ac', 'dec 5 1e3 1e11'), ac='vg', overrides=NQS | {'coadov': 0}, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('transient_nqs', 'the non-quasi-static model in a transient (conqs 1, dly1, dly2, dly3 moved): the gate steps from 0 to 1.8 V in 0.1 ns, the drain behind 1 kOhm from 1.8 V', kind='tran_step', bias=dict(vd=1.8), analysis=('tran', '1e-10 5e-08 0 1e-10'),
    overrides=NQS, cells=[(['v(d)'], 'TRAN_VOLTAGE')])
add('transient_nqs_card', 'the non-quasi-static model in a transient with the card\'s delays (conqs 1): the gate steps from 0 to 1.8 V in 0.1 ns, the drain behind 1 kOhm from 1.8 V', kind='tran_step', bias=dict(vd=1.8), analysis=('tran', '1e-10 5e-08 0 1e-10'),
    overrides={'conqs': 1}, cells=[(['v(d)'], 'TRAN_VOLTAGE')])
add('transient_quasi_static', 'the quasi-static model in the same transient (conqs 0): the gate steps from 0 to 1.8 V in 0.1 ns, the drain behind 1 kOhm from 1.8 V', kind='tran_step', bias=dict(vd=1.8), analysis=('tran', '1e-10 5e-08 0 1e-10'),
    cells=[(['v(d)'], 'TRAN_VOLTAGE')])
JCAP = perturb('cj', 'cjsw', 'cjswg', 'mj', 'mjsw', 'mjswg', 'pb', 'pbsw', 'pbswg', 'tcjbd', 'tcjbs', 'tcjbdsw', 'tcjbssw', 'tcjbdswg', 'tcjbsswg')
for temp, ttag in ((None, 'room'), (150.0, 'hot')):
    add(f'ac_junction_capacitance_{ttag}', 'the junction capacitances moved (cj, cjsw, cjswg, mj, mjsw, mjswg, pb, pbsw, pbswg, tcjb*): the admittances from the drain at vgs = 0 V, vds = 1 V' + (' at 150 C' if temp else ''), bias=dict(vd=1.0), analysis=AC_GRID, ac='vd',
        overrides=JCAP, instance=JUNCTION_AREAS, temp=temp, cells=AC_I('i(vd)', 'i(vb)'))

# ---------------------------------------------------------------- noise
NOISE_CASES = [
    ('thermal', 'cothrml 1', {'cothrml': 1}, 1.0),
    ('thermal_low_gate', 'cothrml 1', {'cothrml': 1}, 0.5),
    ('thermal_induced_gate', 'cothrml 1, coign 1', {'cothrml': 1, 'coign': 1}, 1.0),
    ('flicker', 'coflick 1 with nftrp, nfalp, cit, falph moved', perturb('nftrp', 'nfalp', 'cit', 'falph', coflick=1), 1.0),
    ('flicker_card', 'coflick 1 with the card (nftrp = 0, nfalp = 0)', {'coflick': 1}, 1.0),
    ('series_resistances', 'cothrml 1, corsrd -1 with rs, rd, rsh moved, nrd = 2, nrs = 1.5 (the rd and rs thermal noise)', perturb('rs', 'rd', 'rsh', cothrml=1, corsrd=-1), 1.0),
    ('gate_shot', 'cothrml 1, coiigs 1 (the shot noise of igs, igd, igb)', GATE | {'cothrml': 1}, 1.5),
    ('gate_resistance', 'cothrml 1, corg 1 with rshg = 10, ngcon = 0.1 (the gate resistance noise)', {'cothrml': 1, 'corg': 1, 'rshg': 10.0}, 1.0),
    ('body_network', 'cothrml 1, corbnet 1 (the body resistances noise)', RBNET | {'cothrml': 1}, 1.0),
    ('noise_selector', 'cothrml 1, coflick 1 with noise = 0 on the card (hsm2set.c 130 sets it to 1 whatever the card gives)', {'cothrml': 1, 'coflick': 1, 'noise': 0}, 1.0),
    ('depletion', 'the depletion-mode device (codep 1) with coflick 1 and cothrml 1 (which hsm2set.c skips in depletion mode)', {'codep': 1, 'coflick': 1, 'cothrml': 1}, 0.5),
]
for tag, desc, ov, vg in NOISE_CASES:
    instance = {'ngcon': 0.1} if tag == 'gate_resistance' else ({'nrd': 2.0, 'nrs': 1.5} if tag == 'series_resistances' else ({} if tag != 'body_network' else JUNCTION_AREAS))
    add(f'noise_{tag}', f'the output noise at the drain behind 100 Ohm from 1 V, {desc}, vgs = {vg} V', kind='noise', bias=dict(vg=vg, vd=1.0), analysis=NOISE_GRID, overrides=ov, instance=instance, cells=NOISE)
# the induced gate noise with the series resistances inside the bias loop (corsrd 1, 2), where the channel noise G is the
# series of noithrml, Gd and Gs (hsm2noi.c lines 185-196): rd = rs = 1e-3 (100 Ohm each at W = 10 um) put G at 0.35 and 0.27 of
# noithrml and rho^2 = ci^2 noithrml / G at about 0.38 (measured in ngspice-47 by fitting its ign), inside the region where
# the library's pair of sources is the C's density exactly (deviation HSM-1). The gate is fed through 1 kOhm, so the
# induced gate noise and its cross part reach the drain (coign 1 moves onoise by 2.2 % and 2.9 % at 100 GHz); nmos only,
# as the form has no polarity term.
for corsrd in (1, 2):
    add(f'noise_induced_gate_corsrd{corsrd}', f'the output noise at the drain behind 100 Ohm from 1 V, the gate fed through 1 kOhm from 1 V, cothrml 1, coign 1, corsrd {corsrd} with rd = rs = 1e-3 (the channel noise reduced by the internal resistances, rho^2 below 1)',
        kind='noise_gated', bias=dict(vg=1.0, vd=1.0), analysis=NOISE_GRID, overrides={'cothrml': 1, 'coign': 1, 'corsrd': corsrd, 'rd': 1e-3, 'rs': 1e-3, 'rsh': 0.0}, polarities=('nmos',), cells=NOISE)
for temp, ttag in ((150.0, 'hot'), (-55.0, 'cold')):
    add(f'noise_{ttag}', f'the output noise at {temp:g} C, cothrml 1, coflick 1, coign 1, vgs = 1 V', kind='noise', bias=dict(vg=1.0, vd=1.0), analysis=NOISE_GRID, overrides={'cothrml': 1, 'coflick': 1, 'coign': 1}, temp=temp, cells=NOISE)

# ---------------------------------------------------------------- temperature
for temp in (-55.0, 150.0):
    tag = 'cold' if temp < 0 else 'hot'
    add(f'temperature_{tag}_idvd', f'at {temp:g} C: id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, temp=temp, cells=DC_I('i(vd)'))
    add(f'temperature_{tag}_idvg', f'at {temp:g} C: id-vgs at vds = 1.5 V', bias=dict(vd=1.5), analysis=VG_SWEEP, temp=temp, cells=DC_I('i(vd)'))
    add(f'temperature_{tag}_subthreshold', f'at {temp:g} C: subthreshold id-vgs at vds = 0.05 V', bias=dict(vd=0.05), analysis=dc('vg', -0.3, 0.6, 0.01), temp=temp, cells=DC_I('i(vd)'))
    add(f'ac_temperature_{tag}', f'at {temp:g} C: the admittances from the gate at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vg', temp=temp, cells=AC_I('i(vg)', 'i(vd)'))
TEMP = perturb('bgtmp1', 'bgtmp2', 'eg0', 'vtmp', 'muetmp', 'xti', 'tnom')
for temp in (-55.0, 150.0):
    tag = 'cold' if temp < 0 else 'hot'
    add(f'temperature_params_{tag}', f'the temperature parameters moved (bgtmp1, bgtmp2, eg0, vtmp, muetmp, xti) at {temp:g} C: id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP,
        overrides={k: v for k, v in TEMP.items() if k != 'tnom'}, temp=temp, cells=DC_I('i(vd)'))
add('tnom50_at_27', 'tnom = 50 C run at 27 C: id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides={'tnom': 50.0}, cells=DC_I('i(vd)'))
add('tnom50_at_150', 'tnom = 50 C run at 150 C: id-vgs at vds = 1.5 V', bias=dict(vd=1.5), analysis=VG_SWEEP, overrides={'tnom': 50.0}, temp=150.0, cells=DC_I('i(vd)'))
add('ac_tnom50_at_150', 'tnom = 50 C run at 150 C: the admittances from the gate at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vg', overrides={'tnom': 50.0}, temp=150.0, cells=AC_I('i(vg)', 'i(vd)'))
add('device_temperature_offset', 'dtemp = 5 K (the device 5 K above the circuit): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, instance={'dtemp': 5.0}, cells=DC_I('i(vd)'))
add('instance_temperature', 'the instance temperature temp = 75 C with dtemp = 5 K (hsm2temp.c 539-544 adds dtemp to the given temperature too): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, instance={'temp': 75.0, 'dtemp': 5.0}, cells=DC_I('i(vd)'))

# ---------------------------------------------------------------- the channel: threshold, mobility, output conductance
THRESHOLD = perturb('vbi', 'nsubc', 'parl2', 'lp', 'nsubp', 'nsubpl', 'nsubpw', 'nsubpwp', 'scp1', 'scp3', 'sc1', 'sc3', 'ndep', 'ndepl', 'ndeplp', 'ndepw', 'ndepwp', 'ninv', 'ninvd', 'ninvdl', 'ninvdlp', 'wvth0', 'wfc',
                    'nsubcw', 'nsubcwp', 'nsubcw2', 'nsubcwp2', 'nsubcmax', 'qme1', 'qme2', 'qme3', 'scp21', 'scp22', 'bs1', 'bs2', 'lpext', 'npext', 'npextw', 'npextwp', 'vzadd0', 'pzadd0', 'tox', 'vfbc', 'wl2', 'wl2p', 'wl1', 'wl1p')
for vd, tag in ((0.05, 'low_vd'), (1.5, 'high_vd')):
    add(f'threshold_params_{tag}', f'the threshold, short-channel, pocket and quantum parameters moved (vbi, nsubc, parl2, lp, nsubp*, scp1, scp3, sc1, sc3, ndep*, ninv*, wvth0, wfc, nsubcw*, nsubcmax, qme1-3, scp21-22, bs1-2, lpext, npext*, vzadd0, pzadd0, tox, vfbc, wl1, wl2): id-vgs from -0.3 V at vds = {vd} V, vbs = -0.5 V', bias=dict(vd=vd, vb=-0.5), analysis=dc('vg', -0.3, 1.8, 0.05),
        overrides=THRESHOLD, cells=DC_I('i(vd)'))
add('pocket_smoothing', 'the pocket profile with nsubpl = 0.1, nsubpfac = 0.8, nsubpdlt = 0.001 (inside the RANGERESET bounds of hsm2set.c 1211-1212): id-vgs at vds = 1.5 V', bias=dict(vd=1.5), analysis=VG_SWEEP, overrides={'nsubpl': 0.1, 'nsubpfac': 0.8, 'nsubpdlt': 0.001}, cells=DC_I('i(vd)'))
add('flat_band_length', 'vfbcl = 0.8, vfbclp = 1.2 (the gate-length dependence of vfbc) at L = 500 nm: id-vgs at vds = 1.5 V', bias=dict(vd=1.5), analysis=VG_SWEEP, overrides=perturb('vfbcl', 'vfbclp'), l=500e-9, cells=DC_I('i(vd)'))
MOBILITY = perturb('muecb0', 'muecb1', 'muecb0lp', 'muecb1lp', 'mueph0', 'mueph1', 'muephw', 'muepwp', 'muepwd', 'muephl', 'mueplp', 'muepld', 'muephs', 'muepsp', 'muephl2', 'mueplp2', 'muephw2', 'muepwp2',
                   'muesr0', 'muesr1', 'muesrl', 'muesrw', 'mueswp', 'mueslp', 'bb', 'vmax', 'vover', 'voverp', 'vovers', 'voversp')
add('mobility_params_idvd', 'the mobility and velocity parameters moved (muecb0-1 and their length exponents, mueph0-1 with their width, length and size dependences, muesr0-1, muesrl, muesrw, bb, vmax, vover, voverp, vovers, voversp): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides=MOBILITY, cells=DC_I('i(vd)'))
add('mobility_params_idvg', 'the mobility and velocity parameters moved: id-vgs at vds = 0.05 V', bias=dict(vd=0.05), analysis=VG_SWEEP, overrides=MOBILITY, cells=DC_I('i(vd)'))
OUTPUT = perturb('clm1', 'clm2', 'clm3', 'clm5', 'clm6')
add('output_conductance_params', 'the channel-length modulation parameters moved (clm1-3, clm5, clm6): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides=OUTPUT, cells=DC_I('i(vd)'))

# ---------------------------------------------------------------- geometry and the instance
for l, w, tag in ((60e-9, 1e-6, 'short_narrow'), (60e-9, 50e-6, 'short_wide'), (2e-6, 1e-6, 'long_narrow'), (2e-6, 50e-6, 'long_wide'), (500e-9, 5e-6, 'middle')):
    add(f'geometry_{tag}', f'geometry {tag.replace("_", " ")} (l = {l*1e9:g} nm, w = {w*1e6:g} um): id-vgs at vds = 1.5 V', bias=dict(vd=1.5), analysis=VG_SWEEP, l=l, w=w, cells=DC_I('i(vd)'))
    add(f'geometry_{tag}_idvd', f'geometry {tag.replace("_", " ")} (l = {l*1e9:g} nm, w = {w*1e6:g} um): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, l=l, w=w, cells=DC_I('i(vd)'))
    add(f'ac_geometry_{tag}', f'geometry {tag.replace("_", " ")} (l = {l*1e9:g} nm, w = {w*1e6:g} um): the admittances from the gate at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vg', l=l, w=w, cells=AC_I('i(vg)', 'i(vd)'))
REDUCTIONS = perturb('xl', 'xw', 'xld', 'xwd', 'll', 'lld', 'lln', 'wl', 'wld', 'wln')
add('geometry_reductions', 'the length and width offsets (xl, xw, xld, xwd, ll, lld, lln, wl, wld, wln): id-vgs at vds = 1.5 V', bias=dict(vd=1.5), analysis=VG_SWEEP, overrides=REDUCTIONS, cells=DC_I('i(vd)'))
add('instance_multiplier_fingers', 'the instance: m = 2, nf = 2, ad, as, pd, ps, nrd = 2, nrs = 1.5 with rsh = 10 (corsrd -1): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides={'rsh': 10.0, 'corsrd': -1},
    instance={'m': 2.0, 'nf': 2.0, 'ad': 1e-12, 'as': 1.2e-12, 'pd': 4e-6, 'ps': 4.4e-6, 'nrd': 2.0, 'nrs': 1.5}, cells=DC_I('i(vd)', 'i(vb)'))
DIAG = perturb('info', 'show', 'coiprv', 'copprv', 'coerrrep', 'byptol', 'lmin', 'lmax', 'wmin', 'wmax', 'vgs_max', 'vgd_max', 'vgb_max', 'vds_max', 'vbs_max', 'vbd_max', 'vgsr_max', 'vgdr_max', 'vgbr_max', 'vbsr_max', 'vbdr_max')
add('instance_flags_op', 'the operating point with off, the initial conditions ic (which a .op ignores on both sides), and the parameters that print, check or guess only (info, show, coiprv, copprv, coerrrep, byptol, the safe-operating-area limits, lmin-wmax)', kind='op', bias=dict(vd=1.0, vg=1.2),
    overrides=DIAG, ic=(1.0, 1.2, 0.0), off=True, cells=[(['i(vd)', 'i(vg)', 'i(vb)'], 'DC_CURRENT')])


# ---------------------------------------------------------------- binned cards
def binned_params():
    names = {p[0] for p in PARAMS}
    out = {}
    for p in PARAMS:
        name = p[0]
        if name in ('ll', 'wl') or name[0] not in 'lwp' or len(name) < 2:
            continue
        if name[1:] in names and p[3] != 'pb':
            out[p[3]] = BY_MSL[name[1:]][3]
    return out


def binned_overrides(length, width, lbinn=1.0, wbinn=1.0):
    """Every l/w/p param: a shift of about 1 % of its base at (length, width); hsm2set.c 1017-1020 divides by LG^lbinn, WG^wbinn in um."""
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
FEATURES = {'coisub': 1, 'cogidl': 1, 'coiigs': 1, 'coisti': 1, 'wsti': 1e-5}
add('binned_idvd', 'a binned card (every l, w, p parameter about 1 % of its base at L = 100 nm, W = 10 um): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides=BIN, cells=DC_I('i(vd)'))
add('binned_idvg', 'the binned card: id-vgs at vds = 1.5 V, vbs = -0.5 V', bias=dict(vd=1.5, vb=-0.5), analysis=VG_SWEEP, overrides=BIN, cells=DC_I('i(vd)'))
add('binned_other_geometry', 'the binned card at L = 500 nm, W = 2 um: id-vgs at vds = 1.5 V', bias=dict(vd=1.5), analysis=VG_SWEEP, overrides=BIN, l=500e-9, w=2e-6, cells=DC_I('i(vd)'))
add('binned_exponents', 'the binned card with lbinn = 1.1, wbinn = 0.9: id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides=binned_overrides(L0, W0, 1.1, 0.9) | {'lbinn': 1.1, 'wbinn': 0.9}, cells=DC_I('i(vd)'))
add('binned_reciprocity_off', 'the binned card with corecip 0 (so the binned sc2, scp2, sc4 act, which corecip 1 zeroes in hsm2set.c 805-807): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides=BIN | perturb('sc2', 'scp2', 'sc4') | RECIP_OFF, cells=DC_I('i(vd)'))
add('binned_features', 'the binned card with coisub, cogidl, coiigs, coisti on and ibpc1 (so the binned sub*, sv*, gidl*, gleak*, glksd*, glkb*, nsti, wsti, scsti*, vthsti, muesti*, nsubpsti*, nsubcsti*, ibpc* act): id-vds at vgs = 1.2 V, drain, bulk and gate currents', bias=dict(vg=1.2), analysis=VD_SWEEP,
    overrides=BIN | FEATURES | {'ibpc1': VALUES['ibpc1']}, instance={'sa': 1e-6, 'sb': 2e-6, 'sd': 1e-6, 'nf': 2.0}, cells=DC_I('i(vd)', 'i(vb)', 'i(vg)'))
add('binned_junctions', 'the binned card with the junction areas (the binned js0, js0sw, nj, cisbk, vdiffj act): vbs from -1.5 V to 0.8 V at vds = 0.05 V, bulk and drain currents', bias=dict(vd=0.05), analysis=dc('vb', -1.5, 0.8, 0.05), overrides=BIN | perturb('cisb', 'cvb', 'divx'),
    instance=JUNCTION_AREAS, cells=DC_I('i(vb)', 'i(vd)'))
add('ac_binned', 'the binned card with cgso, cgdo given (so the binned cgso, cgdo act with nover = 0): the admittances from the gate at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vg', overrides=BIN | perturb('cgso', 'cgdo', nover=0.0), cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('ac_binned_overlap', 'the binned card with the overlap charge model (the binned lover, vfbover, nover act): the admittances from the gate at vgs = 0.3 V, vds = 1 V', bias=dict(vg=0.3, vd=1.0), analysis=AC_GRID, ac='vg', overrides=BIN | {'vfbover': VALUES['vfbover']}, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('noise_binned', 'the output noise of the binned card (the binned nftrp, nfalp act), cothrml 1, coflick 1, vgs = 1 V', kind='noise', bias=dict(vg=1.0, vd=1.0), analysis=NOISE_GRID, overrides=BIN | perturb('nftrp', 'nfalp', cothrml=1, coflick=1), cells=NOISE)
add('binned_hot', 'the binned card at 150 C: id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides=BIN, temp=150.0, cells=DC_I('i(vd)'))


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
    ty = BY_MSL[NG_TO_MSL[ng]][1]
    return str(int(float(value))) if 'i32' in ty else number(value)


def model_values(case, pol):
    """The card: the QA card (or none) and the case's overrides; ngspice names in card order."""
    over = {k: v for k, v in case.overrides.items() if k not in INSTANCE_ONLY}
    values = [(n, v) for n, v in CARDS[pol]] if case.base_card else []
    values = [(n, over.pop(n, v)) for n, v in values]
    return values + list(over.items())


def device(case, pol, name='m1', nodes='d g s b', msl_nodes='d, g, s, b', width=None, length=None, model='hm'):
    """The .cir line and the MSL placement of the transistor of `case`."""
    inst = {'l': length or case.l, 'w': width or case.w} | {k: v for k, v in case.instance.items()} | {k: v for k, v in case.overrides.items() if k in INSTANCE_ONLY}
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
        if not is_default(msl, v):
            fields.append(f'{msl}: {msl_literal(msl, v)}')
    placement = f'let {name} = {BASE} {{ ' + ', '.join(fields) + f' }}({msl_nodes});'
    return cir, placement


def model_card(case, pol, model='hm'):
    lines = [f'.model {model} {pol} level=68']
    lines += [f'+ {n}={cir_value(n, v) if not isinstance(v, str) else v}' for n, v in model_values(case, pol)]
    return lines


def write_case(case, pol, name=None):
    sign = 1.0 if pol == 'nmos' or not case.signed else -1.0
    b = {k: v * sign for k, v in case.bias.items()}
    name = name or f'{pol}_{case.name}'
    cond = f'{pol}, {case.condition}'
    cir, body, sig = [f'* {cond}'], [], ['b', 'd', 'g', 's']
    uses = {f'use std::spice::hisim::{BASE};'}
    if pol == 'pmos':
        uses.add('use std::spice::mosfet::MosfetPolarity;')
    if case.kind in ('direct', 'op'):
        for src, node in (('vd', 'd'), ('vg', 'g'), ('vs', 's'), ('vb', 'b')):
            ac = ' AC 1' if case.ac == src else ''
            cir.append(f'{src.upper()} {node} 0 DC {number(b[src])}{ac}')
            body.append(f'let {src} = Source {{ dc: {number(b[src])}' + (', ac: 1.0' if ac else '') + f' }}({node}, gnd);')
    elif case.kind == 'noise_gate':
        sig.append('gate_supply')
        cir.append(f'VD d 0 DC {number(b["vd"])}')
        body.append(f'let vd = Source {{ dc: {number(b["vd"])} }}(d, gnd);')
        cir.append(f'VG gate_supply 0 DC {number(b["vg"])} AC 1')
        body.append(f'let vg = Source {{ dc: {number(b["vg"])}, ac: 1.0 }}(gate_supply, gnd);')
        cir += [f'VS s 0 DC {number(b["vs"])}', f'VB b 0 DC {number(b["vb"])}', f'R1 gate_supply g {number(case.resistor)}']
        body += [f'let vs = Source {{ dc: {number(b["vs"])} }}(s, gnd);', f'let vb = Source {{ dc: {number(b["vb"])} }}(b, gnd);',
                 f'let r1 = NoisyResistor {{ r: {number(case.resistor)} }}(gate_supply, g);']
    elif case.kind == 'noise_gated':
        sig += ['supply', 'gate_supply']
        cir.append(f'VDD supply 0 DC {number(b["vd"])}')
        body.append(f'let vdd = Source {{ dc: {number(b["vd"])} }}(supply, gnd);')
        cir.append(f'VG gate_supply 0 DC {number(b["vg"])} AC 1')
        body.append(f'let vg = Source {{ dc: {number(b["vg"])}, ac: 1.0 }}(gate_supply, gnd);')
        cir += [f'VS s 0 DC {number(b["vs"])}', f'VB b 0 DC {number(b["vb"])}', f'R1 supply d {number(case.resistor)}', f'R2 gate_supply g {number(case.gate_resistor)}']
        body += [f'let vs = Source {{ dc: {number(b["vs"])} }}(s, gnd);', f'let vb = Source {{ dc: {number(b["vb"])} }}(b, gnd);',
                 f'let r1 = NoisyResistor {{ r: {number(case.resistor)} }}(supply, d);', f'let r2 = NoisyResistor {{ r: {number(case.gate_resistor)} }}(gate_supply, g);']
    else:
        sig.append('supply')
        r = case.resistor if case.kind == 'noise' else 1000.0
        cir.append(f'VDD supply 0 DC {number(b["vd"])}')
        body.append(f'let vdd = Source {{ dc: {number(b["vd"])} }}(supply, gnd);')
        if case.kind == 'noise':
            cir.append(f'VG g 0 DC {number(b["vg"])} AC 1')
            body.append(f'let vg = Source {{ dc: {number(b["vg"])}, ac: 1.0 }}(g, gnd);')
        else:
            v2 = number(case.high * sign)
            td, tr, tf, pw, per = (number(x) for x in case.pulse)
            cir.append(f'VG g 0 PULSE(0.0 {v2} {td} {tr} {tf} {pw} {per})')
            body.append(f'let vg = VoltageSource(g, gnd) {{ waveform: pulse {{ v1: 0.0, v2: {v2}, td: {td}, tr: {tr}, tf: {tf}, pw: Some({pw}), per: Some({per}) }} }};')
            uses.add('use std::spice::source::{VoltageSource, pulse};')
        cir += [f'VS s 0 DC {number(b["vs"])}', f'VB b 0 DC {number(b["vb"])}', f'R1 supply d {number(r)}']
        body += [f'let vs = Source {{ dc: {number(b["vs"])} }}(s, gnd);', f'let vb = Source {{ dc: {number(b["vb"])} }}(b, gnd);',
                 f'let r1 = {"NoisyResistor" if case.kind == "noise" else "Resistor"} {{ r: {number(r)} }}(supply, d);']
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
        out = 'v(g)' if case.kind == 'noise_gate' else 'v(d)'
        cir.append(f'.noise {out} vg {rest[0]}')
    elif kind == 'tran':
        cir.append(f'.tran {rest[0]}')
    cir.append('.end')
    decls = [f'    signal {x}: Electrical;' for x in sorted(set(sig))]
    note = ' The resistor carries its thermal noise, as ngspice\'s does.' if case.kind in ('noise', 'noise_gate') else (' The resistors carry their thermal noise, as ngspice\'s do.' if case.kind == 'noise_gated' else '')
    msl = [f'//! Twin of `{name}.cir`: {cond}.{note}', 'mod devices;', 'use devices::*;'] + sorted(uses) + ['', f'module {camel(name)}() {{'] + decls + [f'    {line}' for line in body] + ['}']
    open(f'{OUT}/{name}.cir', 'w').write('\n'.join(cir) + '\n')
    open(f'{OUT}/{name}.msl', 'w').write('\n'.join(msl) + '\n')
    return [(name, cond, kind, q, c) for q, c in case.cells]


def write_circuits():
    """The inverter chain and the ring oscillator: both polarities in one circuit, at 1.8 V."""
    rows = []
    base = Case('x', 'x', l=100e-9, w=1e-6)
    def pair(nm, inp, out):
        n_cir, n_msl = device(base, 'nmos', name=f'mn{nm}', nodes=f'{out} {inp} 0 0', msl_nodes=f'{out}, {inp}, gnd, gnd', model='hn')
        p_cir, p_msl = device(base, 'pmos', name=f'mp{nm}', nodes=f'{out} {inp} supply supply', msl_nodes=f'{out}, {inp}, supply, supply', width=2e-6, model='hp')
        return [n_cir, p_cir], [n_msl, p_msl]
    cards = model_card(base, 'nmos', 'hn') + model_card(base, 'pmos', 'hp')
    uses = ['use std::spice::mosfet::MosfetPolarity;', f'use std::spice::hisim::{BASE};']
    name = 'inverter_chain'
    cond = 'an inverter driving an inverter at 1.8 V (nmos and pmos, L = 100 nm, W = 1 um and 2 um): a pulse at the input'
    cir = [f'* {cond}', 'VDD supply 0 DC 1.8', 'VIN input 0 PULSE(0.0 1.8 1e-10 2e-11 2e-11 5e-10 1.2e-09)']
    msl = ['let vdd = Source { dc: 1.8 }(supply, gnd);', 'let vin = VoltageSource(input, gnd) { waveform: pulse { v1: 0.0, v2: 1.8, td: 1e-10, tr: 2e-11, tf: 2e-11, pw: Some(5e-10), per: Some(1.2e-09) } };']
    for nm, a, o in (('1', 'input', 'a'), ('2', 'a', 'z')):
        c, m = pair(nm, a, o); cir += c; msl += m
    cir += cards + ['.tran 1e-12 2.4e-09 0 1e-12', '.end']
    text = [f'//! Twin of `{name}.cir`: {cond}.', 'mod devices;', 'use devices::*;'] + uses + ['use std::spice::source::{VoltageSource, pulse};', '', f'module {camel(name)}() {{'] + [f'    signal {x}: Electrical;' for x in ('a', 'input', 'supply', 'z')] + [f'    {l}' for l in msl] + ['}']
    open(f'{OUT}/{name}.cir', 'w').write('\n'.join(cir) + '\n'); open(f'{OUT}/{name}.msl', 'w').write('\n'.join(text) + '\n')
    rows.append((name, cond, 'tran', ['v(a)', 'v(z)'], 'TRAN_VOLTAGE'))
    name = 'ring_oscillator'
    cond = 'a ring oscillator of three inverters at 1.8 V, started by a current pulse into the first node'
    cir = [f'* {cond}', 'VDD supply 0 DC 1.8', 'I1 0 n1 PULSE(0.0 5e-05 0.0 1e-11 1e-11 5e-11 1.0)']
    msl = ['let vdd = Source { dc: 1.8 }(supply, gnd);', 'let i1 = CurrentSource(gnd, n1) { waveform: pulse { v1: 0.0, v2: 5e-05, td: 0.0, tr: 1e-11, tf: 1e-11, pw: Some(5e-11), per: Some(1.0) } };']
    for nm, a, o in (('1', 'n1', 'n2'), ('2', 'n2', 'n3'), ('3', 'n3', 'n1')):
        c, m = pair(nm, a, o); cir += c; msl += m
    cir += cards + ['.tran 1e-12 1e-09 0 5e-13', '.end']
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
    ('the initial conditions `ic` in a transient with uic', 'tran', 'the walker runs the twin transient from the operating point and reads no `uic` (crates/piperine-parity/src/spice/run.rs TransientComparison::options), so a `uic` deck has no twin of the same run; the `ic` param is set in the operating-point twin `instance_flags_op`, where both sides ignore them'),
    ('binned cards selected by geometry (lmin, lmax, wmin, wmax)', 'dc', 'hsm2set.c only checks the instance against lmin-lmax, wmin-wmax and selects no bin by them (HiSIM 2 has one card with the l, w, p parameters); the binned rows are the l, w, p parameters of one card at two geometries and two binning exponents, and the range parameters are set in `instance_flags_op`'),
]

# the cells a recorded deviation of ngspice-47 touches (.specs/features/spice-models/deviations.md, table HiSIM)
DEVIATIONS = [
    ('the induced gate noise with corsrd 1, rd = 1e-3 and rs = 0 (nmos, the output noise at the drain behind 100 Ohm from 1 V, the gate fed through 1 kOhm from 1 V, cothrml 1, coign 1)', 'noise',
     'recorded deviation of ngspice-47 (HSM-1 of .specs/features/spice-models/deviations.md): with rs = 0 the internal Gs is 0, so hsm2noi.c lines 185-196 set the channel noise conductance G to 0 though Gd > 0, and ngspice books no channel noise under id while lines 237-249 keep in ign the cross part 2 w ci sigma sid Im(conj(Xds) Xgs) of the unreduced sid = 4 k T noithrml; the C density is that of the spectral matrix 4 k T [[0, ci noithrml], [ci noithrml, noithrml]], which is indefinite, so no set of sources gives it and the library drops the cross part. Measured in ngspice-47 on this circuit: onoise.m1.id is 0 and onoise.m1.ign prints nan (its density is negative, -7.1e-20 V^2/Hz at 100 GHz against a total output density of 9.15e-19 V^2/Hz); the cross part, fitted to ngspice\'s ign over gate resistors of 300 Ohm to 10 kOhm and both outputs, is -1.0e-19 V^2/Hz at 100 GHz, so the library\'s output density lies above ngspice\'s by 0.05 % at 1 GHz, 3.5 % at 10 GHz and 10.9 % at 100 GHz (5.3 % on onoise)'),
    ('the output noise with the instance temperature temp = 75 C and dtemp = 5 K (nmos, the drain behind 100 Ohm from 1 V, vgs = 1 V, cothrml 1)', 'noise',
     'recorded deviation of ngspice-47 (HSM-5 of .specs/features/spice-models/deviations.md): with temp and dtemp both given, hsm2temp.c lines 541-543 store ktemp = temp + dtemp and hsm2noi.c lines 141-145 add dtemp to it again, so every thermal noise of the device (id, ign, rd, rs) is taken at 358.15 K while its currents are evaluated at 353.15 K; the library takes the device temperature once. Measured in ngspice-47 against the closed form of the library\'s value (the same device at temp = 80 C, whose currents and noise temperature are both 353.15 K): the DC current is the same, onoise.m1.id is larger by 358.15 / 353.15 = 1.014158 at every frequency, the output density by 1.0079 and onoise_total by 0.40 %; the DC twin instance_temperature holds the currents'),
]


def main():
    if os.path.isdir(OUT):
        shutil.rmtree(OUT)
    os.makedirs(OUT)
    open(f'{OUT}/devices.msl', 'w').write(DEVICES)
    rows = []
    for case in CASES:
        for pol in case.polarities:
            rows += write_case(case, pol)
    qa_rows, qa_notes = qa.write(sys.modules[__name__])
    rows += qa_rows
    rows += write_circuits()
    names = [r[0] for r in rows]
    head = ['# The parity matrix of HiSIM 2.8.0 (T140, design 6.2): the library\'s Hisim2 against ngspice-47 (level 68), from the QA',
            '# cards of `tests/hisim/{nmos,pmos}/parameters/{nmos,pmos}Parameters` (W = 10 um, L = 100 nm unless a row says otherwise; the',
            '# pmos card has tnom = 25 C). The MOS rows, every model selector at each value (the depletion mode codep 1 included), the',
            '# NQS model in AC and transient, the noise, the geometry grid, binned cards, three temperatures (-55, 27, 150 C) and',
            '# tnom = 50 C, and the decks of ngspice\'s tests/hisim translated. Written by a generator from one table of cases',
            '# (.specs/features/spice-models/tools/hisim/hisim2); the pmos twins negate every bias.']
    if DROPPED:
        head.append(f'# The QA card entries ngspice-47 hisim2 does not know are left out: {", ".join(DROPPED)}.')
    head.append('')
    for name, cond, analysis, q, c in rows:
        qs = ', '.join(f'"{x}"' for x in q)
        head += ['[[cell]]', f'condition = "{cond}"', f'analysis = "{analysis}"', f'case = "{name}"', f'quantities = [{qs}]', f'contract = "{c}"', '']
    for cond, analysis, reason in REFUSED + DEVIATIONS + qa_notes:
        head += ['[[cell]]', f'condition = "{cond}"', f'analysis = "{analysis}"', f'reason = "{reason}"', '']
    open(f'{OUT}/matrix.toml', 'w').write('\n'.join(head))
    twins = len(set(names))
    assert len(os.listdir(OUT)) == 2 * twins + 2, 'every twin is a .cir/.msl pair'
    print(f'hisim2: {len(rows)} cells, {twins} twins, {len(REFUSED) + len(DEVIATIONS) + len(qa_notes)} refusals; dropped card entries: {DROPPED}')
    from collections import Counter
    print(Counter(r[2] for r in rows))


if __name__ == '__main__':
    main()
