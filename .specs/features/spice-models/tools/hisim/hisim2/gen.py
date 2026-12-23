"""Writes the parity matrix of HiSIM 2 (T140): crates/piperine-parity/tests/spice/hisim/hisim2/.

One table of cases; each case writes a `.cir` (ngspice-47, level 68) and a `.msl` (the twin) from the QA card of
`~/Git/ngspice-47/tests/hisim/{nmos,pmos}/parameters/{nmos,pmos}Parameters` plus the case's overrides, and one or more
cells of `matrix.toml`. The decks of `tests/hisim/{nmos,pmos}/qaSpec` are translated by `qa.py`.
Run: python3 gen.py (from this directory), then python3 coverage.py.
"""
import copy
import os, sys, shutil

# ngspice's own tolerances (reltol 1e-3, abstol 1e-12, vntol 1e-6) leave a transient up to tens of times the bound from its own limit
# at the corners of a pulse: every transient deck solves each step to these
TRANSIENT_OPTIONS = '.options reltol=1e-6 abstol=1e-12 vntol=1e-9 trtol=1'
# an operating point, a sweep and the point a small-signal analysis stands on: ngspice's own tolerances leave a current up to 0.99 of the
# bound from the solution, and with its own iteration limits it would step the sources where Newton ends
POINT_OPTIONS = '.options reltol=1e-6 abstol=1e-15 vntol=1e-9 itl1=5000 itl2=500'
sys.path[:0] = [os.path.dirname(os.path.abspath(__file__)), os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'))]
from params import read
from card import card
from values import VALUES
import qa
from claims import Claims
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
                 resistor=100.0, pulse=(1e-9, 1e-10, 1e-10, 1e-9, 1.0), high=1.8, gate_resistor=1000.0, drain_resistor=1000.0):
        self.turned = False
        self.point_options = POINT_OPTIONS
        self.name, self.condition, self.kind = name, condition, kind
        self.bias = dict(vd=0.0, vg=0.0, vs=0.0, vb=0.0) | (bias or {})
        self.analysis, self.cells, self.temp, self.l, self.w, self.ac = analysis, cells, temp, l, w, ac
        for k in list((overrides or {})) + list((instance or {})):
            if k not in KNOWN:
                raise SystemExit(f'hisim2: `{k}` is no parameter of Hisim2 ({name})')
        self.overrides = dict(overrides or {})
        self.instance = dict(instance or {})
        self.ic, self.off, self.base_card, self.polarities = ic, off, base_card, polarities
        self.signed, self.resistor, self.pulse, self.high, self.gate_resistor, self.drain_resistor = signed, resistor, pulse, high, gate_resistor, drain_resistor


CASES = []


def add(*args, **kwargs):
    CASES.append(Case(*args, **kwargs))


def turn(*names):
    """The named cases again with the drain and the source of the device exchanged, so the same rig holds the mode the C reaches by
    swapping them: which side each current, charge, resistance and noise source lands on, and which side's params it reads."""
    for name in names:
        case = copy.copy(next(c for c in CASES if c.name == name))
        case.name, case.turned = f'turned_{name}', True
        case.condition = f'{case.condition}; the drain and the source of the device exchanged, so the sources of the drain drive its source'
        CASES.append(case)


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
JUNCTION_AREAS = {'ad': 1e-12, 'as': 1e-12, 'pd': 25e-6, 'ps': 25e-6}  # perimeters beyond W = 10 um, so the sidewalls count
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
# js0 and js0sw above the card (5e-7, 1e-10), where the bottom (1e-14 A at 1e-12 m^2) and the sidewall (2.5e-14 A at 25 um)
# currents are of one size, so each shows; vdiffj = 1e-5 puts the knee vbdt = nj vt ln(vdiffj / isbd) of hsm2temp.c 689-694
# near 0.5 V, inside the sweep (at the card's 6e-4 it is past 0.8 V); xti and njsw act only away from tnom (hsm2temp.c lines 672-682), so the same junctions at 150 C
JUNCTION_FORWARD = perturb('nj', js0=1e-2, js0sw=1e-9, njsw=2.0, xti=5.0, vdiffj=1e-5)
for temp, ttag in ((None, ''), (150.0, '_hot')):
    add(f'body_diode_junction_params{ttag}', 'the forward junctions with js0 = 1e-2, js0sw = 1e-9, njsw = 2, xti = 5, vdiffj = 1e-5 and nj moved: vbs from 0 to 0.8 V' + (' at 150 C' if temp else ''), analysis=dc('vb', 0.0, 0.8, 0.02),
        overrides=JUNCTION_FORWARD, instance=JUNCTION_AREAS, temp=temp, cells=DC_I('i(vb)', 'i(vd)'))
JUNCTION_REVERSE = perturb('cisb', 'cvb', 'ctemp', 'cisbk', 'cvbk', 'divx', 'xti2', 'js0sw', 'vdiffj')
for temp, ttag in ((None, 'room'), (150.0, 'hot')):
    add(f'body_diode_reverse_{ttag}', 'the junctions in reverse to 1.8 V on the drain with the reverse-bias parameters (cisb, cvb, ctemp, cisbk, cvbk, divx, xti2, js0sw, vdiffj) at vgs = 0 V' + (' at 150 C' if temp else ''), analysis=VD_SWEEP,
        overrides=JUNCTION_REVERSE, instance=JUNCTION_AREAS, temp=temp, cells=DC_I('i(vd)', 'i(vb)'))

# ---------------------------------------------------------------- the selectors at each value
# corsrd -1 and 1 put the same series resistances as nodes or inside the bias loop, so their currents agree within the contract
# at one bias (measured in ngspice-47): the corsrd 1 cell is at vgs = 1.8 V, where no other cell is; their noise differs (rd and rs
# noise sources against the reduced channel noise, noise_series_resistances against noise_induced_gate_corsrd1)
for corsrd, vg in ((-1, 1.2), (1, 1.8), (2, 1.2)):
    add(f'series_resistances_corsrd{"m1" if corsrd < 0 else corsrd}', f'corsrd = {corsrd} with rs, rd, rsh moved and nrd = 2, nrs = 1.5' + {-1: ' (internal nodes)', 1: ' (the resistances inside the bias loop)', 2: ' (the analytical form)'}[corsrd] + f': id-vds at vgs = {vg} V',
        bias=dict(vg=vg), analysis=VD_SWEEP, overrides=perturb('rs', 'rd', 'rsh', corsrd=corsrd), instance={'nrd': 2.0, 'nrs': 1.5}, cells=DC_I('i(vd)'))
# the body resistances at a few kOhm and gbmin = 1e-3 S, where each moves the admittances; the QA values (tens of Ohm) and the
# default gbmin (1e-12 S) are below the contract. In DC the network carries only the substrate and junction currents (uA): a dc
# cell of it agreed with substrate_current within the contract (measured in ngspice-47), so the AC and noise cells hold it.
RBNET = perturb(corbnet=1, rbpb=2000.0, rbpd=3000.0, rbps=2500.0, rbdb=4000.0, rbsb=3500.0, gbmin=1e-3)
# the substrate current at values where it is about 0.1 % of the drain current and every term acts (hsm2temp.c lines 498-519,
# hsm2eval.c lines 5404-5483; the QA card sets every one of them to 0): sub2 = 15 against the default 25, and the length and
# width terms (C_m2cm-scaled, hsm2set.c lines 1223-1229) a few percent of the term they modify; vbs = -0.5 V so svbs acts
ISUB = perturb(**{'coisub': 1, 'sub1': 11.0, 'sub2': 15.0, 'svgs': 0.88, 'svbs': 0.55, 'svds': 0.88, 'slg': 3e-6, 'sub1l': 5e-7, 'sub2l': 5e-7, 'svgsl': 5e-7, 'svgslp': 1.1,
        'svgsw': 5e-5, 'svgswp': 1.1, 'svbsl': 5e-7, 'svbslp': 1.1, 'slgl': 5e-7, 'slglp': 1.1, 'sub1lp': 1.1})
add('substrate_current', 'the substrate current (coisub 1) with sub1, sub2, svgs, svbs, svds, slg, their length and width dependences moved: id-vds at vgs = 1.2 V, vbs = -0.5 V, drain and bulk currents', bias=dict(vg=1.2, vb=-0.5), analysis=VD_SWEEP, overrides=ISUB, cells=DC_I('i(vd)', 'i(vb)'))
add('bulk_potential_change', 'the impact-ionization induced bulk potential change (coisub 1 with the substrate current of substrate_current, ibpc1 = 1e4, ibpc2 = 4): id-vds at vgs = 1.2 V, vbs = -0.5 V', bias=dict(vg=1.2, vb=-0.5), analysis=VD_SWEEP, overrides=ISUB | {'ibpc1': 1e4, 'ibpc2': 4.0}, cells=DC_I('i(vd)', 'i(vb)'))
GIDL = perturb('gidl1', 'gidl2', 'gidl3', 'gidl4', 'gidl5', 'gidl6', 'gidl7', cogidl=1)
add('gidl_idvd', 'GIDL and GISL (cogidl 1) with gidl1-7 moved: vds to 1.8 V at vgs = 0 V, drain and bulk currents', analysis=VD_SWEEP, overrides=GIDL, cells=DC_I('i(vd)', 'i(vb)', 'i(vs)'))
add('gidl_idvg', 'GIDL (cogidl 1): vgs from -1 V to 0.5 V at vds = 1.5 V, drain and bulk currents', bias=dict(vd=1.5), analysis=dc('vg', -1.0, 0.5, 0.05), overrides=GIDL, cells=DC_I('i(vd)', 'i(vb)'))
# gleak4 multiplies (dVth - dPpg) Leff (hsm2eval.c line 5560), a few mV at L = 100 nm, so it is set large; glksd3 adds to
# -glksd2 Vgs (lines 5653, 5676), of order 1e7, so the QA value 0.605 does nothing; igtemp3 multiplies 1/T^2 - 1/Tnom^2
# (hsm2temp.c line 558), of order 1e-6, so it acts only at 150 C and only when large; gleak7 and glkb2 a decade off the card,
# where a tenth moves nothing the contract sees. None has a RANGECHECK in hsm2set.c.
GATE = perturb('gleak1', 'gleak2', 'gleak3', 'gleak5', 'gleak6', 'glksd1', 'glksd2', 'glkb1', 'glkb3', 'egig', 'igtemp2', coiigs=1, gleak4=4000.0, gleak7=1.5e-7, glksd3=-5e6, glkb2=1e6, igtemp3=1e4)
for temp, ttag in ((None, 'room'), (150.0, 'hot')):
    add(f'gate_current_{ttag}', 'the gate currents (coiigs 1) with gleak1-7, glksd1-3, glkb1-3, egig, igtemp2-3 moved: vgs to 1.8 V at vds = 0.05 V' + (' at 150 C' if temp else ''), bias=dict(vd=0.05), analysis=VG_SWEEP,
        overrides=GATE, temp=temp, cells=DC_I('i(vg)', 'i(vd)', 'i(vb)'))
add('gate_current_accumulation', 'the gate-to-bulk current in accumulation (coiigs 1): vgs from -1.5 V to 0 V at vds = 0 V', analysis=dc('vg', -1.5, 0.0, 0.05), overrides=GATE, cells=DC_I('i(vg)', 'i(vb)'))
# the stress terms at a short diffusion (sa = 0.2 um, sb = 0.3 um against saref, sbref of 1.1 um), so Lod_half is far from its
# reference; nsubpsti1, nsubcsti1 and muesti1 are in cm (hsm2set.c lines 1152-1154) and set to 1 um, the *sti2 terms near 1 where 1 / (1 + x) moves (hsm2temp.c 329, 345)
STI = perturb('nsti', 'wsti', 'wstil', 'wstilp', 'wstiw', 'wstiwp', 'scsti1', 'scsti2', 'vthsti', 'vdsti', 'nsubpsti3', 'saref', 'sbref',
              coisti=1, muesti1=1e-4, muesti2=-0.5, muesti3=2.0, nsubpsti1=1e-4, nsubpsti2=3.0, nsubcsti1=1e-4, nsubcsti2=1.0, nsubcsti3=2.0)
add('sti', 'the STI and its stress (coisti 1, every STI parameter moved, sa = 0.2 um, sb = 0.3 um, sd, nf = 2): subthreshold id-vgs at vds = 1.5 V', bias=dict(vd=1.5), analysis=dc('vg', -0.3, 1.0, 0.02), overrides=STI, instance={'sa': 2e-7, 'sb': 3e-7, 'sd': 1e-6, 'nf': 2.0}, cells=DC_I('i(vd)'))
# wl1p acts through wl1 / WL^wl1p in the length the STI width reads (hsm2temp.c 295, 299), and W L of the QA device is 1 um^2, whose every power is 1:
# the device is 2 um wide
add('coverage_sti_length', 'the length the STI width reads, on a device 2 um wide (coisti 1, sa = 0.2 um, sb = 0.3 um): the exponents muesti3 = 1.5 and wl1p = 0.8 with wl1 = 5e-8: id-vgs at vds = 1.5 V',
    bias=dict(vd=1.5), analysis=VG_SWEEP, w=2e-6, overrides=STI | dict(muesti3=1.5, wl1=5e-8, wl1p=0.8), instance={'sa': 2e-7, 'sb': 3e-7}, cells=DC_I('i(vd)'))
add('dfm', 'the DFM model (codfm 1, nsubcdfm = 1e17, mphdfm moved): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides=perturb('mphdfm', codfm=1), instance={'nsubcdfm': 1e17}, cells=DC_I('i(vd)'))
# the well proximity: nsubc, nsubp and Npext grow by x (sca + web scb + wec scc) (hsm2temp.c lines 217-234); with the instance's
# scb = 2.6e-9 and scc = 3.2e-18, web = 1e8 and wec = 1e17 make each term a fraction of sca. Npext acts only with lpext at L = 500 nm
# (hsm2temp.c 368-375), so npextwpe is moved in its own cell with the extension parameters.
WPE_INSTANCE = {'sca': VALUES['sca'], 'scb': VALUES['scb'], 'scc': VALUES['scc']}
add('wpe', 'the well proximity (nsubcwpe = 1e17, nsubpwpe moved, web = 1e8, wec = 1e17; sca, scb, scc on the instance): id-vgs at vds = 1.5 V', bias=dict(vd=1.5), analysis=VG_SWEEP,
    overrides=perturb('nsubpwpe', web=1e8, wec=1e17, nsubcwpe=1e17), instance=WPE_INSTANCE, cells=DC_I('i(vd)'))
add('wpe_extension', 'the well proximity of the extension density (npextwpe = 5e16 with lpext, npext of threshold_extension_params; sca, scb, scc on the instance) at L = 500 nm: id-vgs from -0.3 V at vds = 0.05 V, vbs = -0.5 V', bias=dict(vd=0.05, vb=-0.5), analysis=dc('vg', -0.3, 1.8, 0.05),
    overrides=perturb(lpext=1e-6, npext=1e18, npextwpe=5e16), l=500e-9, instance=WPE_INSTANCE, cells=DC_I('i(vd)'))
add('ddlt_off', 'coddlt 0 (the old smoothing of Vdseff) with ddltmax = 5, ddltslp = 10, ddltict = 0 (inside the RANGECHECK bounds of hsm2set.c 1204-1206): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides=perturb(coddlt=0, ddltmax=5.0, ddltslp=10.0, ddltict=0.0), cells=DC_I('i(vd)'))
# sc3 is cut to its bound sc3lim only when larger (hsm2temp.c line 800), so sc3 = 1e-5 lets sc3vbs act;
# with corecip 0 the pocket charge term dqb, which hsm2eval.c lines 2336-2343 zero in the corecip 1 path (codqb = 0), carries bs1 and bs2
add('reciprocity_off', 'corecip 0 (the short-channel terms sc2, scp2, sc4 kept, the pocket charge terms bs1, bs2, and sc3 = 1e-5 held at its bound from sc3vbs = -0.5 V, hsm2temp.c 705-803): id-vds at vgs = 1.2 V, vbs = -0.5 V', bias=dict(vg=1.2, vb=-0.5), analysis=VD_SWEEP,
    overrides=perturb('sc2', 'scp2', 'sc4') | RECIP_OFF | {'bs1': 0.1, 'bs2': 0.5, 'sc3': 1e-5, 'sc3vbs': -0.5}, cells=DC_I('i(vd)'))
add('reciprocity_off_idvg', 'corecip 0 with sc2, scp2, sc4 moved: id-vgs at vds = 1.5 V', bias=dict(vd=1.5), analysis=VG_SWEEP, overrides=perturb('sc2', 'scp2', 'sc4') | RECIP_OFF, cells=DC_I('i(vd)'))
add('punch_through_leakage', 'the punch-through current (ptl, ptp, pt2, pt4, pt4p, ptlp) and the drain-induced leakage (gdl, gdlp, gdld): id-vds at vgs = 0 V', analysis=VD_SWEEP,
    overrides=perturb('ptl', 'ptp', 'pt2', 'pt4', 'pt4p', 'ptlp', 'gdld', gdl=0.1, gdlp=0.5), cells=DC_I('i(vd)'))
for pol, floor in (('nmos', -3.0), ('pmos', 3.0)):
    add('accumulation_floor', f'vgsmin = {floor:g} V (the floor of the expected gate bias, mirrored for pmos as its default is, hsm2set.c): id-vgs from -1.5 V to 1 V at vds = 0.05 V', bias=dict(vd=0.05), analysis=dc('vg', -1.5, 1.0, 0.05), overrides={'vgsmin': floor}, polarities=(pol,), cells=DC_I('i(vd)', 'i(vg)'))
add('no_card', 'no model card: every parameter at its default (W = 10 um, L = 100 nm): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, base_card=False, cells=DC_I('i(vd)'))

# ---------------------------------------------------------------- the depletion-mode device (codep 1)
DEP = perturb('ndepm', 'ndepml', 'ndepmlp', 'tndep', 'depeta', 'depmue0', 'depmue0l', 'depmue0lp', 'depmue1', 'depmue1l', 'depmue1lp',
              'depmueback1', 'depmueback1l', 'depmueback1lp', 'depmueph0', 'depmueph1', 'depvmax', 'depvmaxl', 'depvmaxlp',
              'depbb', 'depmuetmp', depmueback0=10.0, depmueback0l=0.5, depmueback0lp=2.0, depvdsef2=2.0)
add('depletion_idvd', 'the depletion-mode device (codep 1): id-vds at vgs = 0 V', analysis=VD_SWEEP, overrides={'codep': 1}, cells=DC_I('i(vd)', 'i(vb)'))
add('depletion_idvd_on', 'the depletion-mode device (codep 1): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides={'codep': 1}, cells=DC_I('i(vd)'))
add('depletion_idvg', 'the depletion-mode device (codep 1): id-vgs from -1.5 V to 1.8 V at vds = 1.0 V', bias=dict(vd=1.0), analysis=dc('vg', -1.5, 1.8, 0.05), overrides={'codep': 1}, cells=DC_I('i(vd)'))
add('depletion_body_bias', 'the depletion-mode device (codep 1): id-vgs at vds = 0.05 V, vbs = -1 V', bias=dict(vd=0.05, vb=-1.0), analysis=dc('vg', -1.5, 1.8, 0.05), overrides={'codep': 1}, cells=DC_I('i(vd)'))
add('depletion_reverse', 'the depletion-mode device (codep 1) in reverse mode: vds from 0 to -1.5 V at vgs = 0.5 V', bias=dict(vg=0.5), analysis=dc('vd', 0.0, -1.5, -0.05), overrides={'codep': 1}, cells=DC_I('i(vd)', 'i(vs)'))
# the leak floor of the depletion device (hsm2eval_dep.h line 1713, Fn_SL_CP of T10 at depleak) acts on the off branch of id-vgs
add('depletion_leak', 'the depletion-mode device (codep 1) with depleak = 2, depleakl = 0.05, depleaklp = 1.5 (hsm2temp.c lines 614-616; depleak inside the RANGECHECK bound 10 of hsm2set.c 777): id-vgs from -1.5 V to 1.8 V at vds = 1.0 V', bias=dict(vd=1.0), analysis=dc('vg', -1.5, 1.8, 0.05), overrides=perturb(codep=1, depleak=2.0, depleakl=0.05, depleaklp=1.5), cells=DC_I('i(vd)'))
# the effective drain bias of the depletion device, (Vgp + depvdsef1 (1 + depvdsef1l / lg^depvdsef1lp) + ...) depvdsef2 (...)
# (hsm2eval_dep.h lines 1704-1713, hsm2temp.c 600-606), shows on the off branch of id-vgs once depvdsef1 is small
add('depletion_vdsef', 'the depletion-mode device (codep 1) with depvdsef1 = 0.2, depvdsef1l = depvdsef2l = 0.5, depvdsef1lp = depvdsef2lp = 0.5: id-vgs from -1.5 V to 1.8 V at vds = 1.0 V', bias=dict(vd=1.0), analysis=dc('vg', -1.5, 1.8, 0.05),
    overrides=perturb(codep=1, depvdsef1=0.2, depvdsef1l=0.5, depvdsef1lp=0.5, depvdsef2l=0.5, depvdsef2lp=0.5), cells=DC_I('i(vd)'))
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
add('transient_depletion', 'the depletion-mode device in a transient: the gate steps from 0 to 1.8 V, the drain behind 100 Ohm from 1.8 V', kind='tran_step', bias=dict(vd=1.8), analysis=('tran', '5e-11 3.2e-09 0 5e-12'), overrides={'codep': 1}, drain_resistor=100.0, cells=[(['v(d)'], 'TRAN_VOLTAGE')])

# ---------------------------------------------------------------- AC: the admittances, the charge selectors and NQS
for vg, vd in ((0.0, 0.0), (0.6, 0.0), (1.2, 0.0), (0.6, 1.2), (1.2, 1.8)):
    add(f'ac_vg{int(round(vg * 10))}_vd{int(round(vd * 10))}', f'the admittances from the gate at vgs = {vg} V, vds = {vd} V', bias=dict(vg=vg, vd=vd), analysis=AC_GRID, ac='vg', cells=AC_I('i(vg)', 'i(vd)', 'i(vs)', 'i(vb)'))
add('ac_drain_driven', 'the admittances from the drain at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vd', cells=AC_I('i(vd)', 'i(vg)', 'i(vs)'))
add('ac_bulk_driven', 'the admittances from the bulk at vgs = 1.2 V, vds = 1 V, vbs = -0.5 V', bias=dict(vg=1.2, vd=1.0, vb=-0.5), analysis=AC_GRID, ac='vb', instance=JUNCTION_AREAS, cells=AC_I('i(vb)', 'i(vd)', 'i(vg)'))
add('ac_reverse', 'reverse mode: the admittances from the gate at vgs = 1.2 V, vds = -1 V', bias=dict(vg=1.2, vd=-1.0), analysis=AC_GRID, ac='vg', cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
OVERLAP = perturb('vfbover', 'nover', 'lover', 'cgbo', 'tpoly', 'pgd1', 'pgd2', 'pgd4', 'kappa')
for vg in (0.3, 1.5):
    add(f'ac_overlap_params_vg{int(round(vg * 10))}', f'the overlap and outer charges moved (vfbover, nover, lover, cgbo, tpoly, pgd1, pgd2, pgd4, kappa) with corecip 0 and coqy 1: the admittances from the gate at vgs = {vg} V, vds = 1 V', bias=dict(vg=vg, vd=1.0), analysis=AC_GRID, ac='vg',
        overrides=OVERLAP | RECIP_OFF | {'coqy': 1}, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)', 'i(vb)'))
# coqovsm 0 and 2 take the overlap surface potential from its lower or upper analytical bound and 1 solves it from them (hsm2eval.c 6172, 6262);
# with the overlap doped 1e18 and in accumulation the three differ from one another by 280 to 838 times the contract (measured in
# ngspice-47, both polarities)
for coqovsm in (0, 1, 2):
    add(f'ac_overlap_smoothing_{coqovsm}', f'coqovsm {coqovsm} (the smoothing of the overlap charge) with nover = 1e18: the admittances from the gate at vgs = -1.5 V, vds = 1.8 V', bias=dict(vg=-1.5, vd=1.8), analysis=AC_GRID, ac='vg', overrides={'coqovsm': coqovsm, 'nover': 1e18}, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('ac_overlap_constant', 'nover = 0 with cgso, cgdo given and ovslp = 1e-7, ovmag = 20 (read only when nover = 0, hsm2eval.c lines 5921-5950): the admittances from the gate at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vg', overrides=perturb('cgso', 'cgdo', nover=0.0, ovslp=1e-7, ovmag=20.0), cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('ac_overlap_not_given', 'nover = 0 with cgso, cgdo not given (the overlap from lover and tox): the admittances from the gate at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vg', overrides={'nover': 0.0}, base_card=False, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
# the lateral-field charge Qy (coqy 1, which corecip 1 turns off in hsm2set.c 808) is -(Ps0 + Vds - T1) Wdpl / xqy with
# T1 = Aclm (Vds + Ps0) + (1 - Aclm) Pslk (hsm2eval.c lines 6627-6648): 0 when clm1 = 1 (the card), so clm1 = 0.9 and xqy = 20 nm
# against the card's 10 nm; xqy1 adds cqyb0 Vbs with cqyb0 = 1e6 W xqy1 / LG^xqy2 (hsm2temp.c 526-527, lines 6656-6659), so
# vbs = -0.5 V and xqy1 = 1e-16 (cqyb0 about 0.2 pF at W = 10 um)
LATERAL = perturb('xqy2', corecip=0, coqy=1, clm1=0.9, xqy=2e-8, xqy1=1e-16, qyrat=0.1)
add('ac_lateral_field', 'the lateral-field-induced charge (corecip 0, coqy 1, clm1 = 0.9, xqy = 20 nm, xqy1 = 1e-16, qyrat = 0.1, xqy2 moved): the admittances from the gate at vgs = 1.5 V, vds = 1 V, vbs = -0.5 V', bias=dict(vg=1.5, vd=1.0, vb=-0.5), analysis=AC_GRID, ac='vg',
    overrides=LATERAL, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)', 'i(vb)'))
# with coadov 0 the overlap charges reach no terminal (hsm2eval.c lines 7907-7909), so coovlp is off with coadov at the card's 1
add('ac_overlap_off', 'coovlp 0: the admittances from the gate at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vg', overrides={'coovlp': 0}, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('ac_reciprocity_off', 'corecip 0 with sc2 = 2, scp2 = 3, sc4 = 2 (the short-channel terms corecip 1 zeroes; corecip alone moves no admittance here): the admittances from the gate at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vg', overrides=RECIP_OFF | perturb(sc2=2.0, scp2=3.0, sc4=2.0), cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('ac_gate_resistance', 'the gate resistance (corg 1, rshg = 10, ngcon = 0.1, xgw, xgl): the admittances from the gate at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vg', overrides={'corg': 1, 'rshg': 10.0}, instance={'ngcon': 0.1, 'xgw': 1e-7, 'xgl': 1e-8}, cells=AC_I('i(vg)', 'i(vd)'))
add('ac_body_network', 'the body resistance network (corbnet 1, rbpb, rbpd, rbps, rbdb, rbsb at a few kOhm, gbmin = 1e-3 S): the admittances from the drain at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vd', overrides=RBNET, instance=JUNCTION_AREAS, cells=AC_I('i(vd)', 'i(vb)'))
add('ac_series_resistances', 'the series resistances as internal nodes (corsrd -1, rs, rd, rsh moved, nrd = 2, nrs = 1.5): the admittances from the gate at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vg', overrides=perturb('rs', 'rd', 'rsh', corsrd=-1), instance={'nrd': 2.0, 'nrs': 1.5}, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
NQS = perturb('dly1', 'dly2', 'dly3', conqs=1)
for vg, vd in ((0.6, 1.0), (1.2, 1.0), (1.2, 0.0)):
    add(f'ac_nqs_vg{int(round(vg * 10))}_vd{int(round(vd * 10))}', f'the non-quasi-static model (conqs 1, dly1, dly2, dly3 moved): the admittances from the gate at vgs = {vg} V, vds = {vd} V', bias=dict(vg=vg, vd=vd), analysis=('ac', 'dec 5 1e3 1e11'), ac='vg', overrides=NQS, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)', 'i(vb)'))
add('ac_nqs_overlap_off', 'the non-quasi-static model with coadov 0: the admittances from the gate at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=('ac', 'dec 5 1e3 1e11'), ac='vg', overrides=NQS | {'coadov': 0}, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('transient_nqs', 'the non-quasi-static model in a transient (conqs 1, dly1, dly2, dly3 moved): the gate steps from 0 to 1.8 V in 0.1 ns, the drain behind 300 Ohm from 1.8 V', kind='tran_step', bias=dict(vd=1.8), analysis=('tran', '5e-11 3.2e-09 0 5e-12'),
    overrides=NQS, drain_resistor=300.0, cells=[(['v(d)'], 'TRAN_VOLTAGE')])
add('transient_nqs_card', 'the non-quasi-static model in a transient with the card\'s delays (conqs 1): the gate steps from 0 to 1.8 V in 0.1 ns, the drain behind 300 Ohm from 1.8 V', kind='tran_step', bias=dict(vd=1.8), analysis=('tran', '5e-11 3.2e-09 0 5e-12'),
    overrides={'conqs': 1}, drain_resistor=300.0, cells=[(['v(d)'], 'TRAN_VOLTAGE')])
add('transient_quasi_static', 'the quasi-static model in the same transient (conqs 0): the gate steps from 0 to 1.8 V in 0.1 ns, the drain behind 300 Ohm from 1.8 V', kind='tran_step', bias=dict(vd=1.8), analysis=('tran', '5e-11 3.2e-09 0 5e-12'),
    drain_resistor=300.0, cells=[(['v(d)'], 'TRAN_VOLTAGE')])
JCAP = perturb('cj', 'cjsw', 'cjswg', 'mj', 'mjsw', 'mjswg', 'pbsw', 'pbswg', 'tcjbd', 'tcjbs', 'tcjbdsw', 'tcjbssw', 'tcjbdswg', 'tcjbsswg', pb=0.6)
for temp, ttag in ((None, 'room'), (150.0, 'hot')):
    add(f'ac_junction_capacitance_{ttag}', 'the junction capacitances moved (cj, cjsw, cjswg, mj, mjsw, mjswg, pb, pbsw, pbswg, tcjb*): the admittances from the bulk, so both junctions show, at vgs = 0 V, vds = 1 V' + (' at 150 C' if temp else ''), bias=dict(vd=1.0), analysis=AC_GRID, ac='vb',
        overrides=JCAP, instance=JUNCTION_AREAS, temp=temp, cells=AC_I('i(vd)', 'i(vb)'))

# ---------------------------------------------------------------- noise
NOISE_CASES = [
    ('thermal', 'cothrml 1', {'cothrml': 1}, 1.0),
    ('thermal_low_gate', 'cothrml 1', {'cothrml': 1}, 0.5),
    ('thermal_induced_gate', 'cothrml 1, coign 1', {'cothrml': 1, 'coign': 1}, 1.0),
    ('flicker', 'coflick 1 with nftrp, nfalp, falph moved and cit = 1e-6 (the card has 0)', perturb('nftrp', 'nfalp', 'falph', coflick=1, cit=1e-6), 1.0),
    ('flicker_trap', 'coflick 1 with nftrp moved alone (nfalp = 0 as the card: the trap term without the mobility fluctuation)', perturb('nftrp', coflick=1), 1.0),
    ('series_resistances', 'cothrml 1, corsrd -1 with rs, rd, rsh moved, nrd = 2, nrs = 1.5 (the rd and rs thermal noise)', perturb('rs', 'rd', 'rsh', cothrml=1, corsrd=-1), 1.0),
    ('gate_resistance', 'cothrml 1, corg 1 with rshg = 10, ngcon = 0.1 (the gate resistance noise)', {'cothrml': 1, 'corg': 1, 'rshg': 10.0}, 1.0),
    ('body_network', 'cothrml 1, corbnet 1 (the body resistances noise)', RBNET | {'cothrml': 1}, 1.0),
    ('noise_selector', 'cothrml 1, coflick 1 with nftrp, nfalp moved and noise = 0 on the card (hsm2set.c 130 sets it to 1 whatever the card gives)', perturb('nftrp', 'nfalp', cothrml=1, coflick=1, noise=0), 1.0),
    ('depletion', 'the depletion-mode device (codep 1) with coflick 1 (nftrp, nfalp moved) and cothrml 1 (which hsm2set.c skips in depletion mode)', perturb('nftrp', 'nfalp', codep=1, coflick=1, cothrml=1), 0.5),
]
for tag, desc, ov, vg in NOISE_CASES:
    instance = {'ngcon': 0.1} if tag == 'gate_resistance' else ({'nrd': 2.0, 'nrs': 1.5} if tag == 'series_resistances' else ({} if tag != 'body_network' else JUNCTION_AREAS))
    add(f'noise_{tag}', f'the output noise at the drain behind 100 Ohm from 1 V, {desc}, vgs = {vg} V', kind='noise', bias=dict(vg=vg, vd=1.0), analysis=NOISE_GRID, overrides=ov, instance=instance, cells=NOISE)
# the induced gate noise with the series resistances inside the bias loop (corsrd 1, 2), where the channel noise G is the
# series of noithrml, Gd and Gs (hsm2noi.c lines 185-196): rd = rs = 1e-3 (100 Ohm each at W = 10 um) put G at 0.35 and 0.27 of
# noithrml and rho^2 = ci^2 noithrml / G at about 0.38 (measured in ngspice-47 by fitting its ign), inside the region where
# the library's pair of sources is the C's density exactly (deviation HSM-1). The gate is fed through 300 Ohm, so the
# induced gate noise and its cross part reach the drain (coign 1 moves onoise by 2.2 % and 2.9 % at 100 GHz); both polarities,
# and once in reverse mode (the drain supply at -1 V, so the mode's drain is the source terminal). rho^2 measured in ngspice-47 from
# its printed noithrml and crl_f (info = 5) with Gd = Gs = 1e-2 S: nmos 0.37 (corsrd 1), 0.36 reverse; pmos 0.23, 0.22, 0.19 reverse.
INDUCED_GATE = {'cothrml': 1, 'coign': 1, 'rd': 1e-3, 'rs': 1e-3, 'rsh': 0.0}
for corsrd in (1, 2):
    add(f'noise_induced_gate_corsrd{corsrd}', f'the output noise at the drain behind 100 Ohm from 1 V, the gate fed through 1 kOhm from 1 V, cothrml 1, coign 1, corsrd {corsrd} with rd = rs = 1e-3 (the channel noise reduced by the internal resistances, rho^2 below 1)',
        kind='noise_gated', bias=dict(vg=1.0, vd=1.0), analysis=NOISE_GRID, overrides=INDUCED_GATE | {'corsrd': corsrd}, cells=NOISE)
add('noise_induced_gate_reverse', 'reverse mode: the output noise at the drain behind 100 Ohm from -1 V, the gate fed through 1 kOhm from 0 V (1 V above the mode\'s source, the drain), cothrml 1, coign 1, corsrd 1 with rd = rs = 1e-3 (rho^2 0.36 in ngspice-47)',
    kind='noise_gated', bias=dict(vg=0.0, vd=-1.0), analysis=NOISE_GRID, overrides=INDUCED_GATE | {'corsrd': 1}, cells=NOISE)
# the shot noise of the gate currents is a noise of the gate's node: a gate on a source hides it
add('noise_gate_shot', 'the output noise at the drain behind 100 Ohm from 1 V, the gate fed through 100 kOhm from 1.5 V, cothrml 1, coiigs 1 (the shot noise of igs, igd, igb)',
    kind='noise_gated', bias=dict(vg=1.5, vd=1.0), analysis=NOISE_GRID, overrides=GATE | {'cothrml': 1}, gate_resistor=100000.0, cells=NOISE)
for temp, ttag in ((150.0, 'hot'), (-55.0, 'cold')):
    add(f'noise_{ttag}', f'the output noise at {temp:g} C, cothrml 1, coflick 1 with nftrp, nfalp moved, coign 1, vgs = 1 V', kind='noise', bias=dict(vg=1.0, vd=1.0), analysis=NOISE_GRID, overrides=perturb('nftrp', 'nfalp', cothrml=1, coflick=1, coign=1), temp=temp, cells=NOISE)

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
# the noise temperature with temp and dtemp both given: hsm2noi.c lines 141-145 take the instance's ktemp, which hsm2temp.c lines
# 540-544 store with dtemp, and add dtemp again, so the thermal noise of the channel, rd and rs is at temp + 2 dtemp while the
# currents are at temp + dtemp (the induced gate part reads noiigate of the evaluation, its cross part the noise temperature)
add('noise_instance_temperature', 'the output noise at the drain behind 100 Ohm from 1 V with the instance temperature temp = 75 C and dtemp = 15 K (the noise taken at temp + 2 dtemp, hsm2noi.c 141-145), cothrml 1, coign 1, corsrd -1 with rs, rd, rsh moved, nrd = 2, nrs = 1.5, vgs = 1 V', kind='noise', bias=dict(vg=1.0, vd=1.0), analysis=NOISE_GRID,
    overrides=perturb('rs', 'rd', 'rsh', cothrml=1, coign=1, corsrd=-1), instance={'temp': 75.0, 'dtemp': 15.0, 'nrd': 2.0, 'nrs': 1.5}, cells=NOISE)

# ---------------------------------------------------------------- the channel: threshold, mobility, output conductance
THRESHOLD = perturb('vbi', 'nsubc', 'parl2', 'lp', 'nsubp', 'scp3', 'sc1', 'ndep', 'ndepl', 'ndeplp', 'ninv', 'ninvd', 'ninvdl', 'ninvdlp', 'wvth0', 'wfc',
                    'qme1', 'qme2', 'qme3', 'scp21', 'scp22', 'vzadd0', 'pzadd0', 'tox', 'vfbc', 'wl2', scp1=0.1, sc3=1e-9)
for vd, tag in ((0.05, 'low_vd'), (1.5, 'high_vd')):
    add(f'threshold_params_{tag}', f'the threshold, short-channel, pocket and quantum parameters moved (vbi, nsubc, parl2, lp, nsubp, scp1, scp3, sc1, sc3, ndep*, ninv*, wvth0, wfc, qme1-3, scp21-22, vzadd0, pzadd0, tox, vfbc, wl2): id-vgs from -0.3 V at vds = {vd} V, vbs = -0.5 V', bias=dict(vd=vd, vb=-0.5), analysis=dc('vg', -0.3, 1.8, 0.05),
        overrides=THRESHOLD, cells=DC_I('i(vd)'))
# the width dependences of the substrate and pocket densities act on a narrow device (W = 0.5 um: at W = 1 um a power of W changes nothing; hsm2temp.c lines 296, 323-340)
THRESHOLD_NARROW = perturb(wl2=0.02, wl2p=1.2, nsubcw=-0.2, nsubcwp=1.5, nsubcw2=-0.1, nsubcwp2=0.5, nsubpw=0.05, nsubpwp=0.5, ndepw=0.1, ndepwp=0.5)
add('threshold_width_params', 'the width dependences of the substrate, pocket and depletion densities moved (wl2, wl2p, nsubcw, nsubcwp, nsubcw2, nsubcwp2, nsubpw, nsubpwp, ndepw, ndepwp) at W = 0.5 um: id-vgs from -0.3 V at vds = 0.05 V, vbs = -0.5 V', bias=dict(vd=0.05, vb=-0.5), analysis=dc('vg', -0.3, 1.8, 0.05),
    overrides=THRESHOLD_NARROW, w=0.5e-6, cells=DC_I('i(vd)'))
# the extension density acts once Lgate exceeds 2 lp (hsm2temp.c lines 368-375: 0.5 Lgate - lp is held at 0 below), so at L = 500 nm
THRESHOLD_LONG = perturb(lpext=1e-6, npext=1e18, npextw=1.0, npextwp=0.5, nsubcmax=1.9e17)
add('threshold_extension_params', 'the extension density and the substrate density bound moved (lpext, npext, npextw, npextwp, nsubcmax) at L = 500 nm: id-vgs from -0.3 V at vds = 0.05 V, vbs = -0.5 V', bias=dict(vd=0.05, vb=-0.5), analysis=dc('vg', -0.3, 1.8, 0.05),
    overrides=THRESHOLD_LONG, l=500e-9, cells=DC_I('i(vd)'))
add('pocket_smoothing', 'the pocket profile with nsubpl = 0.1, nsubpfac = 0.8, nsubpdlt = 0.001 (inside the RANGERESET bounds of hsm2set.c 1211-1212): id-vgs at vds = 1.5 V', bias=dict(vd=1.5), analysis=VG_SWEEP, overrides={'nsubpl': 0.1, 'nsubpfac': 0.8, 'nsubpdlt': 0.001}, cells=DC_I('i(vd)'))
add('flat_band_length', 'vfbcl = 0.8, vfbclp = 1.2 (the gate-length dependence of vfbc) at L = 500 nm: id-vgs at vds = 1.5 V', bias=dict(vd=1.5), analysis=VG_SWEEP, overrides=perturb('vfbcl', 'vfbclp'), l=500e-9, cells=DC_I('i(vd)'))
MOBILITY = perturb('muecb0', 'muecb0lp', 'muecb1lp', 'mueph0', 'mueph1', 'muephw', 'muepwp', 'muepwd', 'muephl', 'muepld', 'muephs', 'muephl2', 'mueplp2',
                   'muesr0', 'muesr1', 'muesrl', 'mueslp', 'bb', 'vmax', 'vover', 'voverp', muecb1=30.0, mueplp=1.0)
add('mobility_params_idvd', 'the mobility and velocity parameters moved (muecb0-1 and their length exponents, mueph0-1 with their width, length and size dependences, muesr0-1, muesrl, muesrw, bb, vmax, vover, voverp, vovers, voversp): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides=MOBILITY, cells=DC_I('i(vd)'))
add('mobility_params_idvg', 'the mobility and velocity parameters moved: id-vgs at vds = 0.05 V', bias=dict(vd=0.05), analysis=VG_SWEEP, overrides=MOBILITY, cells=DC_I('i(vd)'))
# the width terms of the phonon and surface-roughness mobility and the size term of the velocity overshoot act on a narrow
# short device (hsm2temp.c lines 380-400: W, and W L, to a power; at W = 1 um or W L = 1 um^2 a power changes nothing)
MOBILITY_NARROW = perturb(muepsp=0.6, muephw2=-0.1, muepwp2=2.0, muesrw=-0.05, mueswp=0.5, vovers=0.1, voversp=2.0)
add('mobility_width_params', 'the width and size terms of the mobility and the velocity overshoot moved (muepsp, muephw2, muepwp2, muesrw, mueswp, vovers, voversp) at L = 60 nm, W = 0.5 um: id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP,
    overrides=MOBILITY_NARROW, l=60e-9, w=0.5e-6, cells=DC_I('i(vd)'))
OUTPUT = perturb('clm2', 'clm3', 'clm5', 'clm6', clm1=0.9)
add('output_conductance_params', 'the channel-length modulation parameters moved (clm1-3, clm5, clm6): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides=OUTPUT, cells=DC_I('i(vd)'))

# ---------------------------------------------------------------- geometry and the instance
for l, w, tag in ((60e-9, 1e-6, 'short_narrow'), (60e-9, 50e-6, 'short_wide'), (2e-6, 1e-6, 'long_narrow'), (2e-6, 50e-6, 'long_wide'), (500e-9, 5e-6, 'middle')):
    add(f'geometry_{tag}', f'geometry {tag.replace("_", " ")} (l = {l*1e9:g} nm, w = {w*1e6:g} um): id-vgs at vds = 1.5 V', bias=dict(vd=1.5), analysis=VG_SWEEP, l=l, w=w, cells=DC_I('i(vd)'))
    add(f'geometry_{tag}_idvd', f'geometry {tag.replace("_", " ")} (l = {l*1e9:g} nm, w = {w*1e6:g} um): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, l=l, w=w, cells=DC_I('i(vd)'))
    add(f'ac_geometry_{tag}', f'geometry {tag.replace("_", " ")} (l = {l*1e9:g} nm, w = {w*1e6:g} um): the admittances from the gate at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vg', l=l, w=w, cells=AC_I('i(vg)', 'i(vd)'))
# the offsets at a few nm each; lld, lln, wld, wln act only with ll, wl not 0 (hsm2temp.c, dL = xld + ll / (Lgate + lld)^lln)
REDUCTIONS = perturb('xl', 'xld', xw=5e-8, xwd=5e-8, ll=1e-12, lld=1e-7, lln=0.5, wl=1e-8, wld=1e-6, wln=0.5)
add('geometry_reductions', 'the length and width offsets (xl, xw, xld, xwd, ll, lld, lln, wl, wld, wln): id-vgs at vds = 1.5 V', bias=dict(vd=1.5), analysis=VG_SWEEP, overrides=REDUCTIONS, cells=DC_I('i(vd)'))
add('instance_multiplier_fingers', 'the instance: m = 2, nf = 2, ad, as, pd, ps, nrd = 2, nrs = 1.5 with rsh = 10 (corsrd -1): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides={'rsh': 10.0, 'corsrd': -1},
    instance={'m': 2.0, 'nf': 2.0, 'ad': 1e-12, 'as': 1.2e-12, 'pd': 4e-6, 'ps': 4.4e-6, 'nrd': 2.0, 'nrs': 1.5}, cells=DC_I('i(vd)', 'i(vb)'))
# the quantities ngspice reports (hsm2.c OP table, hsm2ask.c), read by value on both sides (SPM-17; Hisim2 is the public
# module itself, so the twin's variable has ngspice's name): at m = 1e6 each is above 1e-9, so the contract holds it at its
# relative 1e-3 rather than at its floor 1e-12; cbg, cbd and cgbo are below that in saturation and are read where they are
# not (reported_linear, reported_accumulation); the charges qb, qg, qd are those of the last load of the operating point,
# made under MODEINITSMSIG (dcop.c 87, hsm2ld.c 292-295)
REPORTED = ('ids', 'gm', 'gds', 'gmbs', 'von', 'vdsat', 'qb', 'qg', 'qd', 'cgg', 'cgd', 'cgs', 'cbs', 'cdg', 'cdd', 'cds', 'cgdo', 'cgso',
            'ibd', 'ibs', 'gbd', 'gbs', 'capbd', 'capbs')


def reported(*names):
    """The cells reading the operating-point variables `names` of m1, each under ngspice's name."""
    return [([f'@m1[{n}={n}]' for n in names], 'DC_CURRENT')]


REPORTED_INSTANCE = {'m': 1e6, 'ad': 1e-10, 'as': 1e-10, 'pd': 25e-6, 'ps': 25e-6}
add('reported_operating_point', 'the reported quantities (ids, gm, gds, gmbs, von, vdsat, the charges and capacitances, the junction currents, conductances and capacitances) at m = 1e6, vgs = 1.2 V, vds = 1 V, vbs = -0.5 V', kind='op',
    bias=dict(vd=1.0, vg=1.2, vb=-0.5), instance=REPORTED_INSTANCE, cells=reported(*REPORTED))
add('reported_leakage', 'the reported substrate and gate currents (isub, igs, igd) with the substrate current of substrate_current and the gate currents of gate_current_room at m = 1e6, vgs = 1.2 V, vds = 1.5 V, vbs = -0.5 V', kind='op',
    bias=dict(vd=1.5, vg=1.2, vb=-0.5), overrides=ISUB | GATE, instance=REPORTED_INSTANCE, cells=reported('isub', 'igs', 'igd', 'ids'))
add('reported_accumulation', 'the reported GIDL, GISL and gate-to-bulk currents (igidl, igisl, igb) with the GIDL of gidl_idvd and the gate currents of gate_current_room at m = 1e6, vgs = -1.5 V, vds = 1.5 V, vbs = -0.3 V (igb needs vbs - vgs above -vfb, hsm2eval.c 5691-5713; igisl a positive vsb, 5850-5861)', kind='op',
    bias=dict(vd=1.5, vg=-1.5, vb=-0.3), overrides=GIDL | GATE, instance=REPORTED_INSTANCE, cells=reported('igidl', 'igisl', 'igb', 'cbg', 'cgg'))
# in the linear region the drain couples to the bulk charge (cbd); the gate-bulk overlap capacitance is cgbo Lgate per
# finger (hsm2eval.c 5995-6000), so the parameter is set where m = 1e6 makes it 1e-8 F
add('reported_linear', 'the reported capacitances of the drain and the bulk in the linear region (cbd, cbs, cdd, cgd, cgg) and the gate-bulk overlap capacitance cgbo with cgbo = 1e-7 F/m at m = 1e6, vgs = 1.2 V, vds = 0.05 V, vbs = -0.5 V', kind='op',
    bias=dict(vd=0.05, vg=1.2, vb=-0.5), overrides={'cgbo': 1e-7}, instance=REPORTED_INSTANCE, cells=reported('cbd', 'cbs', 'cdd', 'cgd', 'cgg', 'cgbo'))
# reverse mode (vds < 0): hsm2eval.c and hsm2ld.c exchange the drain and the source, and the reported slopes and capacitances
# are taken against the mode's drain and source; vbs = -1.5 V keeps the body 0.5 V below the drain, the mode's source
add('reported_reverse', 'the reported quantities of reported_operating_point in reverse mode (the drain and source exchanged) at m = 1e6, vgs = 1.2 V, vds = -1 V, vbs = -1.5 V', kind='op',
    bias=dict(vd=-1.0, vg=1.2, vb=-1.5), instance=REPORTED_INSTANCE, cells=reported(*REPORTED))
# below Vbs = -10.5 V hsm2eval.c lines 1227-1231 hold the body bias at Vbsc = -10.5 V and 7468-7480 extrapolate the current
# but keep the held point's Ids_dVgse and Ids_dVdse, which 7788-7791 report as gm and gds (gmbs is the extrapolation's slope)
# nmos at -11 V (at -12 V the extrapolated current is 0), pmos at -13 V, where the held slopes and the slopes of the extrapolated
# current differ by 12 to 17 times the contract (at -11 V by 2.4 to 3.4)
for pol, vb in (('nmos', -11.0), ('pmos', -13.0)):
    add('reported_held_body_bias', f'the reported drain current and its conductances (ids, gm, gds, gmbs) below the body-bias bound, where gm and gds are the held point\'s slopes (hsm2eval.c 1227-1231, 7468-7480), at m = 1e6, vgs = 1.2 V, vds = 1 V, vbs = {vb:g} V', kind='op',
        bias=dict(vd=1.0, vg=1.2, vb=vb), instance=REPORTED_INSTANCE, polarities=(pol,), cells=reported('ids', 'gm', 'gds', 'gmbs'))
# a point of a DC sweep loads without MODEINITSMSIG (dctrcurv.c), so ngspice reports the charges as 0 there (hsm2ld.c 292-295):
# the charges are a zero check at every point, the drain current at m = 1e6 the compared quantity above the floor
add('reported_charges_sweep', 'the reported charges (qb, qg, qd), which ngspice reports as 0 at a point of a DC sweep, with the drain current at m = 1e6, vgs = 1.2 V, vbs = -0.5 V: vds from 0.5 V to 1 V', kind='direct',
    bias=dict(vg=1.2, vb=-0.5), analysis=dc('vd', 0.5, 1.0, 0.25), instance=REPORTED_INSTANCE, polarities=('nmos',),
    cells=[(['i(vd)', '@m1[qb=qb]', '@m1[qg=qg]', '@m1[qd=qd]'], 'DC_CURRENT')])
DIAG = perturb('info', 'show', 'coiprv', 'copprv', 'coerrrep', 'byptol', 'lmin', 'lmax', 'wmin', 'wmax', 'vgs_max', 'vgd_max', 'vgb_max', 'vds_max', 'vbs_max', 'vbd_max', 'vgsr_max', 'vgdr_max', 'vgbr_max', 'vbsr_max', 'vbdr_max')
add('instance_flags_op', 'the operating point with off, the initial conditions ic (which a .op ignores on both sides), and the parameters that print, check or guess only (info, show, coiprv, copprv, coerrrep, byptol, the safe-operating-area limits, lmin-wmax)', kind='op', bias=dict(vd=1.0, vg=1.2),
    overrides=DIAG, ic=(1.0, 1.2, 0.0), off=True, cells=[(['i(vd)', 'i(vg)', 'i(vb)'], 'DC_CURRENT')])
# the walker solves a twin from its operating point, where the library holds the branches of a given ic (§16 H7): the start ngspice's
# uic run takes; each terminal but the source is behind a resistor, so the holds close no loop of potentials
add('initial_conditions', 'the initial conditions ic = 0.5 V, 0.3 V, -0.4 V (drain, gate and bulk to source) released in a transient with uic, the drain, the gate and the bulk each fed through 10 kOhm from 1.2 V, 1 V, 0 V', kind='tran_release', bias=dict(vd=1.2, vg=1.0),
    ic=(0.5, 0.3, -0.4), analysis=('tran', '2e-12 4e-10 2e-12 1e-13 uic'), cells=[(['v(d)', 'v(g)', 'v(b)'], 'TRAN_VOLTAGE')])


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


def binned_overrides(length, width, bases, base=None, lbinn=1.0, wbinn=1.0, share=0.2):
    """`base` (a cell's overrides) and the l/w/p params of `bases`: each a shift of `share` (20 %) of its base as the cell sets
    it (else the card's) at (length, width); hsm2set.c 1017-1020 adds l / LG^lbinn, w / WG^wbinn, p / (LG^lbinn WG^wbinn), in um, to
    the base, so the three together move it by three times `share`."""
    base = dict(base or {})
    lg, wg = length * 1e6, width * 1e6
    out = dict(base)
    for name, of in binned_params().items():
        if of not in bases:
            continue
        value = base.get(of, base_of(of))
        if value is None:
            raise SystemExit(f'no base for the binned `{name}` (`{of}`)')
        factor = {'l': lg ** lbinn, 'w': wg ** wbinn, 'p': lg ** lbinn * wg ** wbinn}[name[0]]
        out[name] = float(f'{share * value * factor:.4g}')
    return out


# each binned cell carries the binned parameters of the model part it exercises, so each override acts where it is set
BIN_CORE = ('clm1', 'clm2', 'clm3', 'muecb0', 'muecb1', 'mueph1', 'muesr1', 'ndep', 'ninv', 'nsubc', 'nsubp', 'sc1', 'sc3', 'scp1', 'scp3', 'vfbc', 'vmax', 'wfc', 'wl2', 'wvth0')
BIN_RECIP = ('sc2', 'scp2', 'sc4')  # zeroed by corecip 1 (hsm2set.c 804-808)
BIN_TEMP = ('bgtmp1', 'bgtmp2', 'eg0', 'muetmp', 'vtmp')
BIN_SUBSTRATE = ('sub1', 'sub2', 'svbs', 'svds', 'svgs', 'ibpc1', 'ibpc2')
BIN_GATE = ('gleak1', 'gleak2', 'gleak3', 'gleak6', 'glkb1', 'glkb2', 'glksd1', 'glksd2')
BIN_GIDL = ('gidl1', 'gidl2')
BIN_STI = ('nsti', 'wsti', 'scsti1', 'scsti2', 'vthsti', 'muesti1', 'muesti2', 'muesti3', 'nsubcsti1', 'nsubcsti2', 'nsubcsti3', 'nsubpsti1', 'nsubpsti2', 'nsubpsti3')
BIN_JUNCTION = ('cisbk', 'js0', 'js0sw', 'nj', 'vdiffj')
BIN_OVERLAP = ('lover', 'nover', 'vfbover', 'pgd1')
BIN_NOISE = ('nftrp', 'nfalp')
# clm1 at 0.5, so the binned shift does not pass its bound 1 (the card's value); sc3, scp1 and muecb1 large enough that a
# tenth of each moves the current
CORE_BASE = perturb(clm1=0.5, sc3=1e-8, scp1=0.5, muecb1=30.0)
BIN = binned_overrides(L0, W0, BIN_CORE, CORE_BASE)
add('binned_idvd', 'a binned card (the l, w, p parameters of the threshold, mobility and channel-length-modulation bases, each 20 % of its base at L = 100 nm, W = 10 um, with clm1 = 0.5, sc3 = 1e-8, scp1 = 0.5, muecb1 = 30): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides=BIN, cells=DC_I('i(vd)'))
add('binned_idvg', 'the binned card: id-vgs at vds = 1.5 V, vbs = -0.5 V', bias=dict(vd=1.5, vb=-0.5), analysis=VG_SWEEP, overrides=BIN, cells=DC_I('i(vd)'))
add('binned_other_geometry', 'the binned card at L = 500 nm, W = 2 um: id-vgs at vds = 1.5 V', bias=dict(vd=1.5), analysis=VG_SWEEP, overrides=BIN, l=500e-9, w=2e-6, cells=DC_I('i(vd)'))
add('binned_exponents', 'the binned card of binned_idvd with lbinn = 1.1, wbinn = 0.9 (each l, w, p term divided by LG^1.1, WG^0.9 in um, hsm2set.c 1017-1020): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides=BIN | {'lbinn': 1.1, 'wbinn': 0.9}, cells=DC_I('i(vd)'))
add('binned_reciprocity_off', 'the binned card with corecip 0 and sc2 = 2, scp2 = 3, sc4 = 2 with their binned parameters (which corecip 1 zeroes in hsm2set.c 805-807): id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides=binned_overrides(L0, W0, BIN_CORE + BIN_RECIP, CORE_BASE | perturb(sc2=2.0, scp2=3.0, sc4=2.0) | RECIP_OFF), cells=DC_I('i(vd)'))
add('binned_substrate', 'the binned sub1, sub2, svbs, svds, svgs, ibpc1, ibpc2 with the substrate current of substrate_current and the bulk potential change (ibpc1 = 1e5, ibpc2 = 20): id-vds at vgs = 1.2 V, vbs = -0.5 V, drain and bulk currents', bias=dict(vg=1.2, vb=-0.5), analysis=VD_SWEEP,
    overrides=binned_overrides(L0, W0, BIN_SUBSTRATE, ISUB | {'ibpc1': 1e5, 'ibpc2': 20.0}), instance=JUNCTION_AREAS, cells=DC_I('i(vd)', 'i(vb)'))
add('binned_gate_current', 'the binned gleak1-3, gleak6, glkb1-2, glksd1-2 with the gate currents of gate_current_room: vgs from -1.5 V to 1.8 V at vds = 0.05 V, gate, drain and bulk currents', bias=dict(vd=0.05), analysis=dc('vg', -1.5, 1.8, 0.05),
    overrides=binned_overrides(L0, W0, BIN_GATE, GATE), cells=DC_I('i(vg)', 'i(vd)', 'i(vb)'))
add('binned_gidl', 'the binned gidl1, gidl2 with GIDL on (cogidl 1, gidl1-7 of gidl_idvd): vds to 1.8 V at vgs = 0 V, drain and bulk currents', analysis=VD_SWEEP, overrides=binned_overrides(L0, W0, BIN_GIDL, GIDL), cells=DC_I('i(vd)', 'i(vb)'))
# from 0.03 V: below it the STI charge is costi0 (sqrt(x + t) - sqrt(x)) with t a few last digits of x (hsm2eval.c 5163-5194), so the
# current comes in levels some 6 % apart that the rounding of the bias chooses
add('binned_sti', 'the binned STI parameters (each 15 % of its base: at 20 % the pmos device is lost to an FP exception in ngspice-47) with the STI of sti and scsti1 = scsti2 = 0.3 (coisti 1, sa = 0.2 um, sb = 0.3 um, sd, nf = 2): id-vgs from 0.03 V at vds = 1.5 V, lnsubcsti2 three times its 15 %', bias=dict(vd=1.5), analysis=dc('vg', 0.03, 1.01, 0.02),
    overrides=binned_overrides(L0, W0, BIN_STI, STI | {'scsti1': 0.3, 'scsti2': 0.3}, share=0.15) | {'lnsubcsti2': 0.045}, instance={'sa': 2e-7, 'sb': 3e-7, 'sd': 1e-6, 'nf': 2.0}, cells=DC_I('i(vd)'))
add('binned_junctions', 'the binned js0, js0sw, nj, cisbk, vdiffj with the junctions of body_diode_junction_params, cisbk = 1e-9 A with cvbk = 0.05 (the reverse term cisbk (exp(-vbd cvbk / (nj vt)) - 1) of hsm2eval.c 6695-6713 is 0 at the card value of cvbk) and the junction areas: vbs from -1.5 V to 1.1 V at vds = 0.05 V (the binned nj moves the knee of vdiffj near 0.9 V), bulk and drain currents', bias=dict(vd=0.05), analysis=dc('vb', -1.5, 1.1, 0.05), overrides=binned_overrides(L0, W0, BIN_JUNCTION, JUNCTION_FORWARD | perturb('cisb', 'cvb', 'divx', cisbk=1e-9, cvbk=0.05)),
    instance=JUNCTION_AREAS, cells=DC_I('i(vb)', 'i(vd)'))
add('ac_binned', 'the binned cgso, cgdo, given with nover = 0 (so they act): the admittances from the gate at vgs = 1.2 V, vds = 1 V', bias=dict(vg=1.2, vd=1.0), analysis=AC_GRID, ac='vg', overrides=binned_overrides(L0, W0, ('cgso', 'cgdo'), perturb('cgso', 'cgdo', nover=0.0)), cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('ac_binned_overlap', 'the binned lover, nover, vfbover, pgd1 with the overlap charge model: the admittances from the gate at vgs = 0.3 V, vds = 1 V', bias=dict(vg=0.3, vd=1.0), analysis=AC_GRID, ac='vg', overrides=binned_overrides(L0, W0, BIN_OVERLAP, {'vfbover': VALUES['vfbover']}), cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('noise_binned', 'the output noise with the binned nftrp, nfalp, cothrml 1, coflick 1, vgs = 1 V', kind='noise', bias=dict(vg=1.0, vd=1.0), analysis=NOISE_GRID, overrides=binned_overrides(L0, W0, BIN_NOISE, perturb('nftrp', 'nfalp', cothrml=1, coflick=1)), cells=NOISE)
add('binned_hot', 'the binned card with the binned temperature bases (bgtmp1, bgtmp2, eg0, muetmp, vtmp) at 150 C: id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides=binned_overrides(L0, W0, BIN_CORE + BIN_TEMP, CORE_BASE), temp=150.0, cells=DC_I('i(vd)'))

# ---------------------------------------------------------------- the reverse mode of the mechanisms above
turn('substrate_current', 'gidl_idvg', 'gate_current_room', 'body_diode_reverse_room', 'ac_body_network', 'ac_nqs_vg12_vd10', 'noise_flicker')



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


def device(case, pol, name='m1', nodes=None, msl_nodes=None, width=None, length=None, model='hm'):
    """The .cir line and the MSL placement of the transistor of `case`."""
    drain, source = ('s', 'd') if case.turned else ('d', 's')
    nodes = nodes or f'{drain} g {source} b'
    msl_nodes = msl_nodes or f'{drain}, g, {source}, b'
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
        fields.append('ic: [' + ', '.join(f'Some({number(float(x) * sign)})' for x in case.ic) + ']')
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
    elif case.kind == 'tran_release':
        sig += ['supply', 'gate_supply', 'body_supply']
        for src, supply, node, r in (('vd', 'supply', 'd', 'r1'), ('vg', 'gate_supply', 'g', 'r2'), ('vb', 'body_supply', 'b', 'r3')):
            cir += [f'{src.upper()} {supply} 0 DC {number(b[src])}', f'{r.upper()} {supply} {node} 10000.0']
            body += [f'let {src} = Source {{ dc: {number(b[src])} }}({supply}, gnd);', f'let {r} = Resistor {{ r: 10000.0 }}({supply}, {node});']
        cir.append(f'VS s 0 DC {number(b["vs"])}')
        body.append(f'let vs = Source {{ dc: {number(b["vs"])} }}(s, gnd);')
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
        r = case.resistor if case.kind == 'noise' else case.drain_resistor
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
    if kind != 'tran':
        cir.append(case.point_options)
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
        cir += [TRANSIENT_OPTIONS, f'.tran {rest[0]}']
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
    def load(value, nodes):
        """A load capacitor at each node: the edges then last many steps, so a run at a finer step gives the same waveform."""
        cir.extend(f'C{node} {node} 0 {value}' for node in nodes)
        msl.extend(f'let c{node} = Capacitor {{ c: {value} }}({node}, gnd);' for node in nodes)
    cards = model_card(base, 'nmos', 'hn') + model_card(base, 'pmos', 'hp')
    uses = ['use std::spice::passive::Capacitor;', 'use std::spice::mosfet::MosfetPolarity;', f'use std::spice::hisim::{BASE};']
    name = 'inverter_chain'
    cond = 'an inverter driving an inverter at 1.8 V (nmos and pmos, L = 100 nm, W = 1 um and 2 um): a pulse at the input, 2e-14 F at each output'
    cir = [f'* {cond}', 'VDD supply 0 DC 1.8', 'VIN input 0 PULSE(0.0 1.8 1e-10 1e-10 1e-10 3e-10 1.0)']
    msl = ['let vdd = Source { dc: 1.8 }(supply, gnd);', 'let vin = VoltageSource(input, gnd) { waveform: pulse { v1: 0.0, v2: 1.8, td: 1e-10, tr: 1e-10, tf: 1e-10, pw: Some(3e-10), per: Some(1.0) } };']
    for nm, a, o in (('1', 'input', 'a'), ('2', 'a', 'z')):
        c, m = pair(nm, a, o); cir += c; msl += m
    load('2e-14', ('a', 'z'))
    cir += cards + [TRANSIENT_OPTIONS, '.tran 1e-12 8e-10 0 5e-14', '.end']
    text = [f'//! Twin of `{name}.cir`: {cond}.', 'mod devices;', 'use devices::*;'] + uses + ['use std::spice::source::{VoltageSource, pulse};', '', f'module {camel(name)}() {{'] + [f'    signal {x}: Electrical;' for x in ('a', 'input', 'supply', 'z')] + [f'    {l}' for l in msl] + ['}']
    open(f'{OUT}/{name}.cir', 'w').write('\n'.join(cir) + '\n'); open(f'{OUT}/{name}.msl', 'w').write('\n'.join(text) + '\n')
    rows.append((name, cond, 'tran', ['v(a)', 'v(z)'], 'TRAN_VOLTAGE'))
    name = 'ring_oscillator'
    cond = 'a ring oscillator of three inverters at 1.8 V, started by a current pulse into the first node, 2e-14 F at each node'
    cir = [f'* {cond}', 'VDD supply 0 DC 1.8', 'I1 0 n1 PULSE(0.0 0.0001 0.0 2e-11 2e-11 3e-10 1.0)']
    msl = ['let vdd = Source { dc: 1.8 }(supply, gnd);', 'let i1 = CurrentSource(gnd, n1) { waveform: pulse { v1: 0.0, v2: 0.0001, td: 0.0, tr: 2e-11, tf: 2e-11, pw: Some(3e-10), per: Some(1.0) } };']
    for nm, a, o in (('1', 'n1', 'n2'), ('2', 'n2', 'n3'), ('3', 'n3', 'n1')):
        c, m = pair(nm, a, o); cir += c; msl += m
    load('2e-14', ('n1', 'n2', 'n3'))
    cir += cards + [TRANSIENT_OPTIONS, '.tran 2.5e-12 1e-09 0 2.5e-13', '.end']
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

# the params a pmos cell sets that move its compared quantities by less than the contract, each reverted alone in ngspice-47
# (an nmos cell moves each above it): the binned IBPC, STI, muecb and scp2 terms at the pmos card, depleaklp,
# ibpc2, nsubcw2, nsubcwp2
PMOS_UNDER_CONTRACT = ('depleaklp', 'ibpc2', 'libpc1', 'libpc2', 'lmuecb0', 'lmuecb1', 'lnsubcsti1', 'lnsubcsti2', 'lnsubcsti3', 'lscp2', 'nsubcsti1',
                       'nsubcsti2', 'nsubcsti3', 'nsubcw2', 'nsubcwp2', 'pibpc1', 'pibpc2', 'pmuecb0', 'pmuecb1', 'pnsubcsti1', 'pnsubcsti2', 'pnsubcsti3',
                       'pscp2', 'wibpc1', 'wibpc2', 'wmuecb0', 'wmuecb1', 'wnsubcsti1', 'wnsubcsti2', 'wnsubcsti3', 'wscp2')

REFUSED = [
    ('ic with conqs 1 or series resistances, in a transient with uic', 'tran', 'ngspice starts such a transient from no state of the device (ledger HSM-8): the first step takes the past of the two non-quasi-static charges as 0 (hsm2eval.c 7839-7843, 7059-7079) and the inner nodes start at their terminals, where the library starts from the operating point held at ic. Measured against ngspice\'s own transient from an operating point held at the same voltages: 1230 times the bound with conqs 1; with corbnet 1 ngspice ends at the first step (Timestep too small). initial_conditions compares ic without them'),
    ('binned cards selected by geometry (lmin, lmax, wmin, wmax)', 'dc', 'the choice among the cards hm.1, hm.2, ... of the one whose lmin-lmax, wmin-wmax holds the instance is made by the netlist reader of ngspice-47, outside the device (src/spicelib/parser/inpgmod.c lines 309-320 list HiSIM2 as binnable, inp2m.c line 84 calls INPgetModBin with the instance line), and a twin is one module with one set of params, so the selection has no twin. Measured in ngspice-47 with hm.1 (lmin = 0, lmax = 0.2 um, vfbc = -0.9) and hm.2 (lmin = 0.2 um, lmax = 1 um, vfbc = -1.1) at vgs = vds = 1 V, W = 10 um: L = 100 nm gives i(vd) = -3.726717586e-03 A, that of hm.1 alone, and L = 500 nm -2.850456450e-03 A, that of hm.2 alone. The device itself only checks the instance against lmin-lmax, wmin-wmax (hsm2set.c line 1002); the binned rows are the l, w, p parameters of one card, and the range parameters are set in `instance_flags_op`'),
]

# the cells a recorded deviation of ngspice-47 touches (.specs/features/spice-models/deviations.md, table HiSIM)
DEVIATIONS = [
    ('the admittances from the gate below Vbs = -10.5 V (nmos, m = 1000, vgs = 1.2 V, vds = 1 V, vbs = -11 V, the gate driven, i(vd) read)', 'ac',
     'recorded deviation of ngspice-47 (HSM-6 of .specs/features/spice-models/deviations.md): below -10.5 V hsm2eval.c lines 1227-1231 hold the body bias at Vbsc = -10.5 V and lines 7468-7480 extrapolate the current, Ids(Vbsc) + (Vbse - Vbsc) Ids_dVbse, but keep Ids_dVgse and Ids_dVdse of the held point, which hsm2acld.c lines 118 and 208 stamp in the AC matrix; the library reports those slopes as gm and gds (the twin reported_held_body_bias) but its AC is the linearization of the current it computes, which no expression of that current makes the held slopes. Measured in ngspice-47 on this circuit: |i(vd)| = 1.291991e-01 A per volt of the gate from 1 kHz to 1 MHz (the reported gm at m = 1000) against 6.496546e-02 S, the centred difference of its own DC i(vd) over 2 mV (1.989 times); gds 6.652657e-03 S against 2.958010e-03 S (2.249 times); at vbs = -10 V the two agree within 4e-5'),
    ('the induced gate noise with corsrd 1, rd = 1e-3 and rs = 0 (nmos, the output noise at the drain behind 100 Ohm from 1 V, the gate fed through 1 kOhm from 1 V, cothrml 1, coign 1)', 'noise',
     'recorded deviation of ngspice-47 (HSM-1 of .specs/features/spice-models/deviations.md): with rs = 0 the internal Gs is 0, so hsm2noi.c lines 185-196 set the channel noise conductance G to 0 though Gd > 0, and ngspice books no channel noise under id while lines 237-249 keep in ign the cross part 2 w ci sigma sid Im(conj(Xds) Xgs) of the unreduced sid = 4 k T noithrml; the C density is that of the spectral matrix 4 k T [[0, ci noithrml], [ci noithrml, noithrml]], which is indefinite, so no set of sources gives it and the library drops the cross part. Measured in ngspice-47 on this circuit: onoise.m1.id is 0 and onoise.m1.ign prints nan (its density is negative, -7.1e-20 V^2/Hz at 100 GHz against a total output density of 9.15e-19 V^2/Hz); the cross part, fitted to ngspice\'s ign over gate resistors of 300 Ohm to 10 kOhm and both outputs, is -1.0e-19 V^2/Hz at 100 GHz, so the library\'s output density lies above ngspice\'s by 0.05 % at 1 GHz, 3.5 % at 10 GHz and 10.9 % at 100 GHz (5.3 % on onoise)'),
]


# with the pocket and stress terms of these the solution of ngspice goes round below these tolerances (measured)
for case_name, reltol, vntol in (('sti', '1e-5', '1e-9'), ('binned_sti', '1e-4', '1e-7')):
    next(c for c in CASES if c.name == case_name).point_options = f'.options reltol={reltol} abstol=1e-15 vntol={vntol} itl1=5000 itl2=500'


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
    head.append('# The parameters no cell can move, and why (each set in instance_flags_op): info and show print only (hsm2ld.c 117, 692-747);')
    head.append('# coerrrep reports the RANGECHECK bounds (hsm2set.c 76-92); byptol is the bypass tolerance of the load (hsm2ld.c 68), which a')
    head.append('# converged point does not see; coiprv and copprv take the previous iteration as the start of the surface-potential solve')
    head.append('# (hsm2eval.c 1265, 1329), the converged value the same; lmin, lmax, wmin, wmax only check the instance (hsm2set.c 1002; the')
    head.append('# choice among name.N cards is the netlist reader\'s, inpgmod.c 309-320); the *_max limits feed the safe-operating-area')
    head.append('# warnings of hsm2soachk.c only; ic is ignored by .op on both sides (the case initial_conditions compares it); noise is set to 1 whatever the card gives (hsm2set.c 130).')
    head.append('# The selector values whose currents agree within the contract at one bias by the C are at different biases: corsrd -1 and 1')
    head.append('# (the same series resistances as nodes or inside the bias loop; their noise differs). coqovsm 0, 1 and 2 (the overlap')
    head.append('# surface potential from its lower or upper analytical bound, or solved) are at one bias in accumulation with nover = 1e18,')
    head.append('# where each differs from the two others by 280 to 838 times the contract, in both polarities.')
    head.append('# The QA cells left out as repeats (each agrees in ngspice-47 within its contract with the cell of the test after the')
    head.append('# arrow at the same bias; the biasList values left out, per polarity, all when not given):')
    head += [f'#   {name} -> {same}' + ''.join(f'; {pol} V = {", ".join(f"{v:g}" for v in values)}' for pol, values in by_pol.items() if values is not None) for name, (same, by_pol) in qa.SAME_AS.items()]
    head.append('# Moved above the contract in an nmos cell, and by less than the contract in every pmos cell that')
    head.append('# sets them (measured in ngspice-47, each reverted alone; largest 0.99 contract units, the *scp2 terms of binned_reciprocity_off):')
    head.append('# ' + ', '.join(PMOS_UNDER_CONTRACT) + '.')
    head.append('# The QA tests kept at one point per polarity (the selector off with the parameters it gates set; the same test with the')
    head.append('# selector on differs there by more than the contract; each equals in ngspice-47 the test after the arrow, as it should):')
    head += [f'#   {name} -> {same}' + ''.join(f'; {pol} V = {v:g}' for pol, v in by_pol.items() if v is not None) for name, (by_pol, same) in qa.ONE_POINT.items()]
    if DROPPED:
        head.append(f'# The QA card entries ngspice-47 hisim2 does not know are left out: {", ".join(DROPPED)}.')
    head.append('')
    claims = Claims('hisim/hisim2')
    for name, cond, analysis, q, c in rows:
        qs = ', '.join(f'"{x}"' for x in q)
        head += ['[[cell]]', f'condition = "{claims.condition(name, cond)}"', f'analysis = "{analysis}"', f'case = "{name}"', f'quantities = [{qs}]', f'contract = "{c}"', '']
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
