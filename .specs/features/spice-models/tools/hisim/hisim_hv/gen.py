"""Writes the parity matrices of HiSIM_HV 1 and 2 (T143): crates/piperine-parity/tests/spice/hisim/hisim_hv{1,2}/.

One table of cases; each case writes a `.cir` (ngspice-47) and a `.msl` (the twin) from the QA card of
`~/Git/ngspice-47/tests/hisimhv{1,2}/nmos/parameters/{nmos,pmos}Parameters` plus the case's overrides, and one or more
cells of `matrix.toml`. The decks of `tests/hisimhv{1,2}/{nmos,pmos}/qaSpec` are translated by `qa.py`.
Run: python3 gen.py 1; python3 gen.py 2 (from this directory), then python3 coverage.py 1; python3 coverage.py 2.
"""
import copy
import os, sys, shutil



# an operating point, a sweep and the point a small-signal analysis stands on: ngspice's own tolerances leave a current up to 0.99 of the
# bound from the solution, and with its own iteration limits it would step the sources where Newton ends
POINT_OPTIONS = '.options reltol=1e-6 abstol=1e-15 vntol=1e-9 itl1=5000 itl2=500'


def transient_options(reltol, vntol='1e-9', abstol='1e-12'):
    """The tolerances of a transient deck. ngspice's own (reltol 1e-3, abstol 1e-12, vntol 1e-6) leave it up to tens of times the
    bound from its own limit at the corners of a pulse; each deck takes the tightest at which ngspice ends the run."""
    return f'.options reltol={reltol} abstol={abstol} vntol={vntol}'
sys.path[:0] = [os.path.dirname(os.path.abspath(__file__)), os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'))]
from params import read, modules
from card import card
from values import VALUES
import qa
from claims import Claims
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
# the ngspice params a public module's terminal list fixes (the module binds them in its placement of the private device
# module and has no param of the name): the deck's card writes the value its node list needs, the twin writes nothing
TERMINAL_LIST = {'cosubnode'}
INSTANCE_ONLY = set('ad as dtemp l m nf ngcon nrd nrs nsubcdfm off pd ps sa sb sd w xgl xgw'.split())
CARDS = {pol: [(n, v) for n, v in card(GEN, pol) if n in KNOWN | TERMINAL_LIST] for pol in ('nmos', 'pmos')}
DROPPED = sorted({n for pol in ('nmos', 'pmos') for n, _ in card(GEN, pol) if n not in KNOWN | TERMINAL_LIST and n != 'version'})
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
                 base_card=True, polarities=('nmos', 'pmos'), signed=True, resistor=100.0, pulse=(1e-7, 1e-9, 1e-9, 2e-6, 4e-6), signed_params=(), removed=(), tolerances=transient_options('1e-6')):
        self.turned = False
        self.point_options = POINT_OPTIONS
        self.name, self.condition, self.variant, self.kind = name, condition, variant, kind
        self.bias = dict(vd=0.0, vg=0.0, vs=0.0, vb=0.0, vsub=0.0) | (bias or {})
        self.analysis, self.cells, self.temp, self.l, self.w, self.ac = analysis, cells, temp, l, w, ac
        self.overrides = {k: v for k, v in (overrides or {}).items() if k in KNOWN}
        self.instance = {k: v for k, v in (instance or {}).items() if k in KNOWN}
        self.ic, self.off, self.gens, self.base_card, self.polarities = ic, off, gens, base_card, polarities
        self.signed, self.resistor, self.pulse, self.tolerances = signed, resistor, pulse, tolerances
        # the card params ngspice multiplies by the polarity `type`: a pmos card writes them negated
        self.signed_params = signed_params
        # the card entries the case leaves out, so ngspice takes them as not given
        self.removed = removed


CASES = []


def add(*args, **kwargs):
    case = Case(*args, **kwargs)
    if GEN in case.gens:
        CASES.append(case)


def turn(*names, analysis=None, cells=None):
    """The named cases again with the drain and the source of the device exchanged, so the same rig holds the mode the C reaches by
    swapping them: which side each current, charge, resistance and noise source lands on, and which side's params it reads.
    `analysis` and `cells` replace theirs."""
    for name in names:
        case = copy.copy(next(c for c in CASES if c.name == name))
        case.name, case.turned = f'turned_{name}', True
        case.condition = f'{case.condition}; the drain and the source of the device exchanged, so the sources of the drain drive its source'
        case.analysis, case.cells = analysis or case.analysis, cells or case.cells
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
# HiSIM_HV 2 with cordrift 1 forces corsrd 0 (hsmhv2set.c 996) and takes the drift from the rdr* model, which reads none of
# the old drift parameters: the cells of those parameters set cordrift 0 (the old drift model) on the HiSIM_HV 2 card
OLD_DRIFT = {'cordrift': 0}
add('reverse_symmetric', 'reverse mode of the symmetric device (cosym 1 with the source-side drift ldrift1s, ldrift2s, novers, lovers, rs' + (', cordrift 0' if GEN == 2 else '') + '): vds from 0 to -10 V at vgs = 5 V', bias=dict(vg=5.0), analysis=dc('vd', 0.0, -10.0, -0.25),
    overrides=perturb('ldrift1s', 'ldrift2s', 'novers', 'lovers', 'rs', 'rdslp1', cosym=1) | OLD_DRIFT, cells=DC_I('i(vd)', 'i(vs)'))
add('ac_symmetric_lover', 'the symmetric device (cosym 1) with lover given and lovers left out: ngspice takes the source overlap length from loverld and ignores lover (hsmhvset.c 126, 763-766, 845): the admittances from the gate at vgs = 2 V, vds = 10 V', bias=dict(vg=2.0, vd=10.0), analysis=AC_GRID, ac='vg',
    overrides=perturb('lover', cosym=1), gens=(1,), cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
# the junction rows give perimeters longer than the gate width: ngspice counts a sidewall only where pd, ps exceed weff * nf
# (hsmhveval.c 5513, 5623; hsmhv2eval_dio.c)
JUNCTION_AREAS = {'ad': 2.5e-11, 'as': 2.5e-11, 'pd': 1.2e-4, 'ps': 1.2e-4}
add('body_diode_forward', 'the body junctions forward: vbs from 0 to 0.8 V, the other terminals at 0 V: bulk and drain currents', analysis=dc('vb', 0.0, 0.8, 0.02), instance=JUNCTION_AREAS, cells=DC_I('i(vb)', 'i(vd)'))
# the breakdown term of cisbk grows as exp(vbd cvbk / (nj vt)): 0.3 mA at 5 V, 7e20 A at 20 V, so the sweeps end at 3 V
JUNCTION_REVERSE = perturb('cisb', 'cvb', 'ctemp', 'cisbk', 'divx', 'xti2', 'js0sw', 'vdiffj', 'cvbk')
for temp, ttag in ((None, 'room'), (150.0, 'hot')):
    add(f'body_diode_reverse_{ttag}', 'the junctions in reverse to 3 V on the drain with the reverse-bias parameters (cisb, cvb, ctemp, cisbk, divx, xti2, js0sw, vdiffj)' + (' at 150 C' if temp else ''), analysis=dc('vd', 0.0, 3.0, 0.1),
        overrides=JUNCTION_REVERSE, instance=JUNCTION_AREAS, temp=temp, cells=DC_I('i(vd)', 'i(vb)'))
add('body_diode_junction_params', 'the forward junctions with js0, js0sw, nj, njsw, xti moved at 150 C (xti acts away from tnom; njsw sets the sidewall current of js0sw, which the QA card leaves at 0, hsmhvtemp_eval.h 303-305; js0sw = 1e-13, so the area current of js0 is not hidden under it): vbs from 0 to 0.8 V', analysis=dc('vb', 0.0, 0.8, 0.02), overrides=perturb('js0', 'nj', 'njsw', 'xti', js0sw=1e-13), temp=150.0,
    instance=JUNCTION_AREAS, cells=DC_I('i(vb)', 'i(vd)'))
# vdiffj sets the forward knee of the junction, where the exponential diode current turns linear (hsmhvtemp_eval.h 348-351,
# hsmhv2temp_eval_dio.h): the forward sweep passes it
add('body_diode_forward_knee', 'the body junctions forward past their knee with vdiffj moved (the voltage where the diode current turns from exponential to linear, hsmhvtemp_eval.h 348-351' + ('; in HiSIM_HV 2 it fills vdiffjd and vdiffjs, which the card leaves out, hsmhv2set.c 614, 635' if GEN == 2 else '') + '): vbs from 0 to 1.2 V, the other terminals at 0 V: bulk and drain currents', analysis=dc('vb', 0.0, 1.2, 0.02),
    overrides=perturb('vdiffj'), instance=JUNCTION_AREAS, cells=DC_I('i(vb)', 'i(vd)'))
JD = ['js0', 'js0sw', 'nj', 'njsw', 'xti', 'cj', 'cjsw', 'cjswg', 'mj', 'mjsw', 'mjswg', 'pb', 'pbsw', 'pbswg', 'xti2', 'cisb', 'cvb', 'ctemp', 'cisbk', 'divx', 'vdiffj']
JD_DRAIN = {f'{n}d': float(f'{moved(n) * 1.05:.6g}') for n in JD if f'{n}d' in KNOWN}
JD_SOURCE = {f'{n}s': float(f'{moved(n) * 0.95:.6g}') for n in JD if f'{n}s' in KNOWN}
for temp, ttag in ((None, ''), (150.0, '_hot')):
    add(f'junctions_drain_source{ttag}', 'the drain and source junctions with their own parameters (the *d and *s sets of HiSIM_HV 2): vbs from -1 to 0.8 V at vds = 0.5 V' + (' at 150 C (the temperature parameters xti*, xti2*, ctemp* act away from tnom)' if temp else ''), bias=dict(vd=0.5), analysis=dc('vb', -1.0, 0.8, 0.02),
        overrides=JD_DRAIN | JD_SOURCE, instance={'ad': 2.5e-11, 'as': 2e-11, 'pd': 1.2e-4, 'ps': 1.1e-4}, temp=temp, gens=(2,), cells=DC_I('i(vb)', 'i(vd)', 'i(vs)'))
add('junctions_drain_source_knee', 'the drain and source junctions with their own sets forward past their knee (vdiffjd, vdiffjs, hsmhv2temp_eval_dio.h): vbs from 0 to 1.2 V at vds = 0 V', analysis=dc('vb', 0.0, 1.2, 0.02),
    overrides=JD_DRAIN | JD_SOURCE, instance={'ad': 2.5e-11, 'as': 2e-11, 'pd': 1.2e-4, 'ps': 1.1e-4}, gens=(2,), cells=DC_I('i(vb)', 'i(vd)', 'i(vs)'))
add('ac_junctions_drain_source', 'the drain and source junction capacitances of their own sets: the admittances from the bulk at vgs = 0 V, vds = 5 V, vbs = -1 V (mj*, pb* act away from zero bias)', bias=dict(vd=5.0, vb=-1.0), analysis=AC_GRID, ac='vb',
    overrides=JD_DRAIN | JD_SOURCE, instance={'ad': 2.5e-11, 'as': 2e-11, 'pd': 1.2e-4, 'ps': 1.1e-4}, gens=(2,), cells=AC_I('i(vb)', 'i(vd)', 'i(vs)'))

# ---------------------------------------------------------------- the drift region
DRIFT_BIAS = perturb('rdvg11', 'rdvg12', 'rdvb', 'rd20', 'rd21', 'rd22', 'rd22d', 'rd24', 'rd25', 'rd23', 'rdvd', 'rdvdl', 'rdvdlp', 'rdov11', 'rdov12', 'rdov13', 'rdict1', 'rdict2', 'rdslp1', 'rdslp2', 'qdftvd')
# the pmos card has rd = 0, with which HiSIM_HV 2 evaluates none of the old drift resistance and HiSIM_HV 1 little of it: the rows give it
# the nmos card's 0.01
DRIFT_ON = {'rd': 0.01} | OLD_DRIFT
DRIFT_ON_TEXT = 'corsrd 3, rd = 0.01' + (', cordrift 0' if GEN == 2 else '')
for vb, btag in ((0.0, 'zero'), (-1.5, 'deep')):
    add(f'drift_bias_dependence_vbs_{btag}', f'the drift resistance ({DRIFT_ON_TEXT}) with its gate, drain and bulk dependences moved (rdvg11, rdvg12, rdvb, rd20-rd25, rdvd, rdvdl, rdov11-13, rdict1-2, rdslp1-2): id-vds at vgs = 5 V, vbs = {vb} V', bias=dict(vg=5.0, vb=vb), analysis=VD_SWEEP, overrides=DRIFT_BIAS | {'rdvg12': 20.0, 'rdov11': 0.5, 'rdov12': 1.3} | DRIFT_ON, cells=DC_I('i(vd)'))
add('drift_lengths', f'the drift lengths ({DRIFT_ON_TEXT}): ldrift1 = 1.1 um, ldrift2 = 2 um, loverld and xldld moved, rdslp1 moved (ldrift1 enters with rdslp1, hsmhvtemp_eval.h 200)' + (' with coldrift 0 (inactivated in HiSIM_HV 2: ngspice warns and keeps Ldrift = ldrift1 + ldrift2, hsmhv2set.c 183-186)' if GEN == 2 else '') + ': id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP,
    overrides=perturb('ldrift1', 'ldrift2', 'loverld', 'xldld', 'rdslp1') | ({'coldrift': 0} if GEN == 2 else {}) | DRIFT_ON, cells=DC_I('i(vd)'))
add('drift_length_alias', 'coldrift 1 with ldrift = 1.2 um (the alias of ldrift2) and loverld moved (coldrift 1 leaves loverld out of Ldrift, hsmhveval.c 1011, which only the drift impact ionization reads, 4453): coisub 1 with subld1, subld2 moved, id-vds at vgs = 10 V, drain and bulk currents', bias=dict(vg=10.0), analysis=VD_SWEEP,
    overrides=perturb('ldrift', 'loverld', 'subld1', 'subld2', coldrift=1, coisub=1), gens=(1,), cells=DC_I('i(vd)', 'i(vb)'))
add('drift_impact_ionization', 'the impact ionization of the drift region (coisub 1, subld1, subld2 and in HiSIM_HV 2 subld1l, subld1lp, xpdv, xpvdth, xpvdthg): id-vds at vgs = 5 V, drain and bulk currents', bias=dict(vg=5.0), analysis=VD_SWEEP,
    overrides=perturb('subld1', 'subld2', 'subld1l', 'subld1lp', 'xpdv', 'xpvdth', 'xpvdthg', coisub=1), cells=DC_I('i(vd)', 'i(vb)'))
add('drift_size_dependence', f'the size dependences of the drift resistance ({DRIFT_ON_TEXT}; rds, rdsp, rdvds, rdvdsp, rd23l, rd23lp, rd23s, rd23sp) at nf = 4: id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP,
    overrides={'rds': 100.0, 'rdsp': 1.2, 'rdvds': 100.0, 'rdvdsp': 1.2, 'rd23': 0.02, 'rd23l': -1.0, 'rd23lp': 1.2, 'rd23s': 50.0, 'rd23sp': 1.2} | DRIFT_ON, instance={'nf': 4.0}, cells=DC_I('i(vd)'))
add('drift_temperature', 'the temperature dependences of the drift resistance (rdtemp1 = rdvdtemp1 = 1e-3, rdtemp2 = rdvdtemp2 = 1e-6, rd = 0.01 (the nmos card\'s value; the pmos card has rd = 0, which the temperature factors multiply)' + (', cordrift 0' if GEN == 2 else '') + ') at 150 C: id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP,
    overrides=perturb(rdtemp1=1e-3, rdtemp2=1e-6, rdvdtemp1=1e-3, rdvdtemp2=1e-6, rd=0.01) | OLD_DRIFT, temp=150.0, cells=DC_I('i(vd)'))
add('drift_series_resistance_corsrd1', 'corsrd 1 with rd = 0.1, rs = 0.05, xwdld = 5 um (the drift width of rd, hsmhvtemp.c 202, hsmhveval.c 1358) and the sheet resistance rsh = 10 with nrd, nrs' + (', cordrift 0' if GEN == 2 else '') + ': id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP,
    overrides={'corsrd': 1, 'rd': 0.1, 'rs': 0.05, 'rsh': 10.0, 'xwdld': 5e-6} | OLD_DRIFT, instance={'nrd': 2.0, 'nrs': 1.5}, cells=DC_I('i(vd)'))
RDR = perturb('rdrmue', 'rdrvmax', 'rdrmuetmp', 'rdrvtmp', 'rdrdjunc', 'rdrdl1', 'rdrdl2', 'rdrvmaxw', 'rdrvmaxwp', 'rdrvmaxl', 'rdrvmaxlp', 'rdrmuel', 'rdrmuelp', 'rdrqover', 'rdrbb', 'rdrbbtmp')
for temp, ttag in ((None, 'room'), (150.0, 'hot')):
    add(f'drift_model_{ttag}', 'the drift model of HiSIM_HV 2 (cordrift 1) with the rdr* parameters moved (rdrcar and rdrcx act on another device: drift_model_size, drift_model_charge): id-vds at vgs = 10 V' + (' at 150 C' if temp else ''), bias=dict(vg=10.0), analysis=VD_SWEEP, overrides=RDR | {'cordrift': 1}, temp=temp, gens=(2,), cells=DC_I('i(vd)'))
add('drift_model_body_bias', 'the drift model of HiSIM_HV 2 with rdrbb = 1.5 (the value of the QA deck dcSw_rdrbb) at vbs = -5 V: id-vds at vgs = 10 V', bias=dict(vg=10.0, vb=-5.0), analysis=VD_SWEEP, overrides=perturb('rdrbbtmp', rdrbb=1.5, cordrift=1), gens=(2,), cells=DC_I('i(vd)', 'i(vb)'))
add('drift_ddlt_off', ('coddlt 0 (the HiSIM_HV 1 form of the smoothing of Vdseff) with ' if GEN == 2 else '') + 'ddltmax = 5, ddltslp = 1, ddltict = 2 (the smoothing of Vdseff; a 10 % move stays under the contract): id-vds at vgs = 5 V', bias=dict(vg=5.0), analysis=VD_SWEEP, overrides=perturb(ddltmax=5.0, ddltslp=1.0, ddltict=2.0, coddlt=0), cells=DC_I('i(vd)'))
DEP = perturb('ndepm', 'tndep', 'depmue0', 'depmue1', 'depmueback0', 'depmueback1', 'depleak', 'depeta', 'depvmax', 'depvdsef1', 'depvdsef2', 'depmueph0', 'depmueph1', 'depbb', 'depvtmp', 'depmuetmp')
add('depletion_mode_idvd', 'the depletion-mode device (codep 1): id-vds at vgs = 0 V', bias=dict(vg=0.0), analysis=VD_SWEEP, overrides={'codep': 1}, gens=(2,), cells=DC_I('i(vd)'))
add('depletion_mode_idvg', 'the depletion-mode device (codep 1): id-vgs from -5 V to 5 V at vds = 10 V', bias=dict(vd=10.0), analysis=dc('vg', -5.0, 5.0, 0.25), overrides={'codep': 1}, gens=(2,), cells=DC_I('i(vd)'))
add('depletion_mode_params', 'the depletion-mode device with every dep* parameter, ndepm and tndep moved: id-vds at vgs = 2 V', bias=dict(vg=2.0), analysis=VD_SWEEP, overrides=DEP | {'codep': 1}, gens=(2,), cells=DC_I('i(vd)'))
add('depletion_mode_params_hot', 'the depletion-mode device with the dep* parameters at 150 C: id-vgs at vds = 10 V', bias=dict(vd=10.0), analysis=dc('vg', -5.0, 5.0, 0.25), overrides=DEP | {'codep': 1}, temp=150.0, gens=(2,), cells=DC_I('i(vd)'))
add('ac_depletion_mode', 'the depletion-mode device: the admittances from the gate at vgs = 0 V, vds = 10 V', bias=dict(vd=10.0), analysis=AC_GRID, ac='vg', overrides={'codep': 1}, gens=(2,), cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('drain_source_leakage', 'the drain to source leakage conductance gdsleak: id-vds at vgs = 0 V', analysis=VD_SWEEP, overrides=perturb('gdsleak'), gens=(2,), cells=DC_I('i(vd)'))
add('accumulation_floor', 'vgsmin = -10 V (the floor of the accumulation potential, read only in accumulation, hsmhv2eval.c 2060-2077; ngspice reads type * vgsmin, hsmhv2eval.c 1106, so the pmos card writes +10 V): the admittances from the gate at vgs = -2 V, vds = 0 V', bias=dict(vg=-2.0), analysis=AC_GRID, ac='vg',
    overrides=perturb(vgsmin=-10.0), signed_params=('vgsmin',), gens=(2,), cells=AC_I('i(vg)', 'i(vd)', 'i(vs)', 'i(vb)'))

# ---------------------------------------------------------------- self-heating
add('self_heating_internal_node', 'self-heating with the temperature node internal (four terminals, coselfheat 1): id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP, overrides={'coselfheat': 1}, cells=DC_I('i(vd)'))
for vg in (5.0, 7.5):
    add(f'self_heating_port_vg{vg:g}'.replace('.', 'p'), f'self-heating with the temperature node a terminal (coselfheat 1, cosubnode 0): id-vds at vgs = {vg} V', variant='heating', bias=dict(vg=vg), analysis=VD_SWEEP, cells=DC_I('i(vd)'))
add('self_heating_substrate', 'self-heating with the substrate and the temperature node as terminals (cosubnode 1, coselfheat 1), the substrate at 0 V: id-vds at vgs = 10 V', variant='substrate_heating', bias=dict(vg=10.0), analysis=VD_SWEEP, cells=DC_I('i(vd)', 'i(vsub)'))
HEAT = perturb('rth0', 'cth0', 'powrat', 'rthtemp1', 'rthtemp2', 'prattemp1', 'prattemp2', 'rth0w', 'rth0wp', 'rth0nf', 'shemax', 'rth0r')
for temp, ttag in ((None, 'room'), (150.0, 'hot')):
    add(f'self_heating_params_{ttag}', 'self-heating with rth0, cth0, powrat, rthtemp1-2, prattemp1-2, rth0w, rth0wp, rth0nf, shemax, rth0r moved at nf = 2: id-vds at vgs = 10 V' + (' at 150 C' if temp else ''), variant='heating', bias=dict(vg=10.0), analysis=VD_SWEEP,
        overrides=HEAT, instance={'nf': 2.0}, temp=temp, cells=DC_I('i(vd)'))
add('ac_self_heating', 'self-heating with cth0 moved: the admittances from the drain at vgs = vds = 10 V (the thermal pole)', variant='heating', bias=dict(vg=10.0, vd=10.0), analysis=('ac', 'dec 5 1e1 1e9'), ac='vd', overrides=perturb('cth0'), cells=AC_I('i(vd)', 'i(vg)'))
add('transient_self_heating', 'self-heating in a transient: the gate steps to 10 V, the drain behind 1 kOhm from 20 V heats over rth0 cth0 (cth0 = 3e-5, a time constant of 3 us)', kind='tran_step', variant='heating', bias=dict(vd=20.0), analysis=('tran', '5e-09 4e-06 0 5e-11'), tolerances=transient_options('1e-6', abstol='1e-10') + ' trtol=1', overrides={'cth0': 3e-5}, cells=[(['v(d)'], 'TRAN_VOLTAGE')])
add('noise_self_heating', 'the output noise under self-heating (coselfheat 1, cothrml 1) at vgs = 5 V', kind='noise', variant='heating', bias=dict(vg=5.0, vd=20.0), analysis=NOISE_GRID, overrides={'cothrml': 1}, cells=NOISE)

# ---------------------------------------------------------------- the substrate node
# the pmos substrate at +5 V and +20 V give one answer the contract cannot tell apart: the -20 V row is nmos only
for vsub, stag, pols in ((-5.0, 'minus5', ('nmos', 'pmos')), (-20.0, 'minus20', ('nmos',))):
    add(f'substrate_bias_{stag}', f'the substrate as a terminal (cosubnode 1) at {vsub} V: id-vds at vgs = 5 V, drain and substrate currents', variant='substrate', bias=dict(vg=5.0, vsub=vsub), analysis=VD_SWEEP, polarities=pols, cells=DC_I('i(vd)', 'i(vsub)'))
# the substrate acts only through the depletion of the drift region it sets in the drain resistance (hsmhveval.c 1290-1347,
# hsmhv2eval.c 1387-1444, with nover above 0 and cosym 0): the sweep runs where that resistance carries the current, with
# rd = 0.01 (the nmos card's value; the pmos card has rd = 0) and in HiSIM_HV 2 the old drift model, whose resistance it is
add('substrate_sweep', 'the substrate swept from 0 to -20 V at vgs = vds = 10 V with rd = 0.01' + (', cordrift 0' if GEN == 2 else '') + ' (the substrate sets the depletion of the drift region in the drain resistance): drain and substrate currents', variant='substrate', bias=dict(vg=10.0, vd=10.0), analysis=dc('vsub', 0.0, -20.0, -0.5),
    overrides={'rd': 0.01} | OLD_DRIFT, cells=DC_I('i(vd)', 'i(vsub)'))
SUB = perturb('rdvsub', 'rdvdsub', 'ddrift', 'vbisub', 'nsubsub')
add('substrate_params', 'the substrate parameters moved (rdvsub, rdvdsub, ddrift, vbisub, nsubsub), the substrate at -10 V: id-vds at vgs = 5 V', variant='substrate', bias=dict(vg=5.0, vsub=-10.0), analysis=VD_SWEEP, overrides=SUB, cells=DC_I('i(vd)', 'i(vsub)'))
add('ac_substrate', 'the substrate parameters: the admittances from the substrate at vgs = 5 V, vds = 10 V, vsub = -5 V', variant='substrate', bias=dict(vg=5.0, vd=10.0, vsub=-5.0), analysis=AC_GRID, ac='vsub', overrides=SUB, cells=AC_I('i(vsub)', 'i(vd)'))

# ---------------------------------------------------------------- selectors and their parameters
ISUB = perturb('sub1', 'sub2', 'svgs', 'svbs', 'svbsl', 'svds', 'slg', 'sub1l', 'sub2l', 'svgsl', 'svgslp', 'svgsw', 'svgswp', 'svbslp', 'slgl', 'slglp', 'sub1lp', 'pzadd0', coisub=1)
add('substrate_current', 'the substrate current (coisub 1) with sub1, sub2, svgs, svbs, svbsl, svds, slg, sub1l, sub2l and their size dependences moved, and pzadd0 = 0.01 (the potential of the impact ionization, hsmhveval.c 4299-4315, 4387, 4556): id-vds at vgs = 5 V, drain and bulk currents', bias=dict(vg=5.0), analysis=VD_SWEEP, overrides=ISUB, cells=DC_I('i(vd)', 'i(vb)'))
add('bulk_potential_change', 'the impact-ionization induced bulk potential change (coisub 1, ibpc1, ibpc2, and in HiSIM_HV 2 ibpc1l, ibpc1lp): id-vds at vgs = 5 V', bias=dict(vg=5.0), analysis=VD_SWEEP, overrides=perturb('ibpc1', 'ibpc2', 'ibpc1l', 'ibpc1lp', coisub=1), cells=DC_I('i(vd)', 'i(vb)'))
GIDL = perturb('gidl1', 'gidl2', 'gidl3', 'gidl4', 'gidl5', cogidl=1)
add('gidl_idvd', 'GIDL (cogidl 1) with gidl1-5 moved: vds to 20 V at vgs = 0 V, drain and bulk currents', analysis=VD_SWEEP, overrides=GIDL, cells=DC_I('i(vd)', 'i(vb)'))
add('gidl_idvg', 'GIDL (cogidl 1): vgs from -5 V to 1 V at vds = 10 V, drain and bulk currents', bias=dict(vd=10.0), analysis=dc('vg', -5.0, 1.0, 0.1), overrides=GIDL, cells=DC_I('i(vd)', 'i(vb)'))
GATE = perturb('gleak1', 'gleak2', 'gleak3', 'gleak4', 'gleak5', 'gleak6', 'gleak7', 'glpart1', 'glksd1', 'glksd2', 'glksd3', 'glkb1', 'glkb2', 'glkb3', 'egig', 'igtemp2', 'igtemp3', 'fn1', 'fn2', 'fn3', 'fvbs', coiigs=1)
for temp, ttag in ((None, 'room'), (150.0, 'hot')):
    add(f'gate_current_{ttag}', 'the gate currents (coiigs 1) with gleak1-7, glpart1, glksd1-3, glkb1-3, egig, igtemp2-3, fn1-3, fvbs moved: vgs to 10 V at vds = 0.1 V, W = 100 um, L = 8 um' + (' at 150 C' if temp else ''), bias=dict(vd=0.1), analysis=VG_SWEEP,
        overrides=GATE, l=8e-6, w=100e-6, temp=temp, cells=DC_I('i(vg)', 'i(vd)', 'i(vb)'))
add('gate_current_accumulation', 'the gate currents in accumulation (coiigs 1, the parameters of gate_current_room): the gate-to-bulk tunnelling of glkb1-3 flows only with the gate below the flat band (hsmhveval.c 4715): vgs from 0 V to -10 V at vds = 0.1 V, W = 100 um, L = 8 um', bias=dict(vd=0.1), analysis=dc('vg', 0.0, -10.0, -0.25),
    overrides=GATE, l=8e-6, w=100e-6, cells=DC_I('i(vg)', 'i(vb)'))
STI = perturb('nsti', 'wsti', 'wstil', 'wstilp', 'wstiw', 'wstiwp', 'scsti1', 'scsti2', 'vthsti', 'vdsti', 'muesti1', 'muesti2', 'muesti3', 'nsubpsti1', 'nsubpsti2', 'nsubpsti3', 'saref', 'sbref', coisti=1)
add('sti', 'the STI and its stress (coisti 1, every STI parameter moved, nsubpsti2 = 1 (it enters as 1 / (1 + nsubpsti2), hsmhvtemp.c 248), wl1 and wl1p moved (the smoothed gate length of wstil, hsmhvtemp.c 219-223), sa, sb, sd, nf = 2): subthreshold id-vgs at vds = 10 V', bias=dict(vd=10.0), analysis=dc('vg', -1.0, 3.0, 0.05), overrides=STI | perturb('wl1', 'wl1p', nsubpsti2=1.0), instance={'sa': 1e-6, 'sb': 2e-6, 'sd': 1e-6, 'nf': 2.0}, cells=DC_I('i(vd)'))
add('dfm', 'the DFM model (codfm 1, nsubcdfm = 1e17, mphdfm moved): id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP, overrides=perturb('mphdfm', codfm=1), instance={'nsubcdfm': 1e17}, cells=DC_I('i(vd)'))
add('ac_gate_resistance', 'the gate resistance (corg 1, rshg = 10, xgw, xgl, ngcon = 2): the admittances from the gate at vgs = vds = 10 V', bias=dict(vg=10.0, vd=10.0), analysis=AC_GRID, ac='vg', overrides={'corg': 1, 'rshg': 10.0}, instance={'xgw': 1e-6, 'xgl': 1e-6, 'ngcon': 2.0}, cells=AC_I('i(vg)', 'i(vd)'))
RBNET = perturb('rbpb', 'rbpd', 'rbps', 'rbdb', 'rbsb', gbmin=1e-2, corbnet=1)
add('ac_body_network', 'the body resistance network (corbnet 1, rbpb, rbpd, rbps, rbdb, rbsb moved, gbmin = 1e-2 S beside the 1 / rbp* conductances, hsmhvtemp.c 357-363): the admittances from the drain at vgs = 5 V, vds = 10 V', bias=dict(vg=5.0, vd=10.0), analysis=AC_GRID, ac='vd', overrides=RBNET,
    instance=JUNCTION_AREAS, cells=AC_I('i(vd)', 'i(vb)'))
add('body_network_idvd', 'the body resistance network (corbnet 1): id-vds at vgs = 5 V, drain and bulk currents', bias=dict(vg=5.0), analysis=VD_SWEEP, overrides=RBNET | {'coisub': 1}, cells=DC_I('i(vd)', 'i(vb)'))
NQS = perturb('dly1', 'dly2', 'dly3', 'dlyov', conqs=1)
add('ac_nqs', 'the non-quasi-static model (conqs 1, dly1, dly2, dly3, dlyov moved): the admittances from the gate at vgs = 5 V, vds = 10 V', bias=dict(vg=5.0, vd=10.0), analysis=('ac', 'dec 5 1e3 1e10'), ac='vg', overrides=NQS, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('transient_nqs', 'the non-quasi-static model in a transient: the gate steps to 10 V in 1 ns, the drain behind 1 kOhm from 20 V', kind='tran_step', bias=dict(vd=20.0), analysis=('tran', '1e-10 1.2e-08 0 4e-12'), overrides=NQS,
    pulse=(1e-9, 1e-9, 1e-9, 4e-9, 1.0), tolerances=transient_options('3e-6', '3e-9'), cells=[(['v(d)'], 'TRAN_VOLTAGE')])
add('transient_quasi_static', 'the quasi-static model in the same transient (conqs 0): the gate steps to 10 V in 1 ns, the drain behind 1 kOhm from 20 V', kind='tran_step', bias=dict(vd=20.0), analysis=('tran', '1e-10 1.2e-08 0 4e-12'),
    pulse=(1e-9, 1e-9, 1e-9, 4e-9, 1.0), tolerances=transient_options('3e-6', '3e-9'), cells=[(['v(d)'], 'TRAN_VOLTAGE')])
for coqovsm in (0, 2):
    add(f'ac_overlap_smoothing_{coqovsm}', f'coqovsm {coqovsm} (the smoothing of the overlap charge, which acts with the overlap in accumulation): the admittances from the gate at vgs = -2 V, vds = 10 V', bias=dict(vg=-2.0, vd=10.0), analysis=AC_GRID, ac='vg', overrides=perturb('qovsm', 'rd26', coqovsm=coqovsm), cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('ac_overlap_lover', 'lover given and lovers left out of the card: HiSIM_HV 2 takes the source overlap length from lover (hsmhv2set.c 991): the admittances from the gate at vgs = 2 V, vds = 10 V', bias=dict(vg=2.0, vd=10.0), analysis=AC_GRID, ac='vg',
    overrides=perturb('lover'), removed=('lovers',), gens=(2,), cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('ac_overlap_simplified', 'the simplified drain overlap model (coovlp 1, nover = 0, so ovslp and ovmag act, hsmhveval.c 5160-5163): the admittances from the gate at vgs = 2 V, vds = 10 V', bias=dict(vg=2.0, vd=10.0), analysis=AC_GRID, ac='vg', overrides=perturb('ovslp', 'ovmag', coovlp=1, nover=0.0), cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('ac_overlap_source', 'the source-side overlap charge (coovlps 1, lovers, novers): the admittances from the gate at vgs = 2 V, vds = 10 V', bias=dict(vg=2.0, vd=10.0), analysis=AC_GRID, ac='vg', overrides=perturb('coovlps', 'lovers', 'novers'), cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))

# ---------------------------------------------------------------- AC: the admittances at five biases and the charge parameters
for vg, vd in ((0.0, 0.0), (5.0, 0.0), (10.0, 0.0), (5.0, 10.0), (10.0, 20.0)):
    add(f'ac_vg{int(vg)}_vd{int(vd)}', f'the admittances from the gate at vgs = {vg} V, vds = {vd} V', bias=dict(vg=vg, vd=vd), analysis=AC_GRID, ac='vg', cells=AC_I('i(vg)', 'i(vd)', 'i(vs)', 'i(vb)'))
add('ac_drain_driven', 'the admittances from the drain at vgs = 5 V, vds = 10 V', bias=dict(vg=5.0, vd=10.0), analysis=AC_GRID, ac='vd', cells=AC_I('i(vd)', 'i(vg)', 'i(vs)'))
add('ac_bulk_driven', 'the admittances from the bulk at vgs = 5 V, vds = 10 V, vbs = -1 V', bias=dict(vg=5.0, vd=10.0, vb=-1.0), analysis=AC_GRID, ac='vb', instance=JUNCTION_AREAS, cells=AC_I('i(vb)', 'i(vd)', 'i(vg)'))
OVERLAP = perturb('cgso', 'cgdo', 'cgbo', 'ovslp', 'ovmag', 'vfbover', 'nover', 'xqy', 'xqy1', 'xqy2', 'cvdsover', 'qovadd', 'xwdc', 'loverld', 'tpoly', 'pgd1', 'pgd2', 'pgd3', 'pgd4')
for vg, vb in ((2.0, 0.0), (10.0, -1.5)):
    add(f'ac_overlap_params_vg{int(vg)}', f'the overlap and outer charges moved (cgso, cgdo, cgbo, ovslp, ovmag, vfbover, nover, xqy, xqy1, xqy2, cvdsover, xwdc, tpoly, pgd1-4): the admittances from the gate at vgs = {vg} V, vds = 10 V, vbs = {vb} V (xqy1 acts with vbs, hsmhveval.c 5307)', bias=dict(vg=vg, vd=10.0, vb=vb), analysis=AC_GRID, ac='vg',
        overrides=OVERLAP, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)', 'i(vb)'))
add('ac_lateral_field_bulk', 'the lateral-field-induced charge of the bulk bias (xqy1, xqy2 moved: Qy gains cqyb0 vbs, hsmhvtemp.c 397-398, hsmhveval.c 5307-5310): the admittances from the bulk at vgs = 5 V, vds = 10 V, vbs = -1.5 V', bias=dict(vg=5.0, vd=10.0, vb=-1.5), analysis=AC_GRID, ac='vb',
    overrides=perturb('xqy1', 'xqy2'), cells=AC_I('i(vb)', 'i(vg)', 'i(vd)'))
add('ac_overlap_given_capacitances', 'the constant overlap capacitances (cgso, cgdo given select them) with coovlp 0: the admittances from the gate at vgs = 5 V, vds = 10 V', bias=dict(vg=5.0, vd=10.0), analysis=AC_GRID, ac='vg', overrides=perturb('cgso', 'cgdo', coovlp=0), cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
JCAP = perturb('cj', 'cjsw', 'cjswg', 'mj', 'mjsw', 'mjswg', 'pb', 'pbsw', 'pbswg', 'tcjbd', 'tcjbs', 'tcjbdsw', 'tcjbssw', 'tcjbdswg', 'tcjbsswg')
for temp, ttag in ((None, 'room'), (150.0, 'hot')):
    add(f'ac_junction_capacitance_{ttag}', 'the junction capacitances moved (cj, cjsw, cjswg, mj, mjsw, mjswg, pb, pbsw, pbswg, tcjb*): the admittances from the bulk at vgs = 0 V, vds = 5 V, vbs = -1 V (both junctions reverse biased)' + (' at 150 C' if temp else ''), bias=dict(vd=5.0, vb=-1.0), analysis=AC_GRID, ac='vb',
        overrides=JCAP, instance=JUNCTION_AREAS, temp=temp, cells=AC_I('i(vb)', 'i(vd)', 'i(vs)'))

# ---------------------------------------------------------------- noise
NOISE_CASES = [
    ('thermal', 'cothrml 1', {'cothrml': 1}, 2.5),
    ('flicker', 'coflick 1 with nftrp, nfalp, cit, falph moved', perturb('nftrp', 'nfalp', 'cit', 'falph', coflick=1), 5.0),
    ('series_resistances', 'cothrml 1, corsrd 1 with rd = 10, rs = 5 (the rd and rs thermal noise)' + (', cordrift 0' if GEN == 2 else ''), {'cothrml': 1, 'corsrd': 1, 'rd': 10.0, 'rs': 5.0} | OLD_DRIFT, 5.0),
    ('noise_selector', 'cothrml 1, coflick 1 with noise = 0 on the card (ngspice sets the noise selector to 1 whatever the card gives)', {'cothrml': 1, 'coflick': 1, 'noise': 0}, 5.0),
]
for tag, desc, ov, vg in NOISE_CASES:
    add(f'noise_{tag}', f'the output noise at the drain behind 100 Ohm from 20 V, {desc}, vgs = {vg} V, W = 100 um, L = 8 um', kind='noise', bias=dict(vg=vg, vd=20.0), analysis=NOISE_GRID, overrides=ov, l=8e-6, w=100e-6, cells=NOISE)
# the induced gate noise grows with the square of the frequency (hsmhvnoi.c): its share of the output noise is under the
# contract below about 1e8 Hz, so the row runs to 1e11 Hz
add('noise_induced_gate', 'the output noise at the drain behind 100 Ohm from 20 V, cothrml 1 and the induced gate noise (coign 1), vgs = 5 V, W = 100 um, L = 8 um, to 1e11 Hz', kind='noise', bias=dict(vg=5.0, vd=20.0), analysis=('noise', 'dec 10 1e3 1e11'),
    overrides={'cothrml': 1, 'coign': 1}, l=8e-6, w=100e-6, cells=NOISE)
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
                    'qme1', 'qme2', 'qme3', 'scp21', 'scp22', 'bs1', 'bs2', 'pthrou', 'npext', 'vzadd0', 'pzadd0', 'kappa', 'tox', 'vfbc', 'wl2', 'wl2p', 'ninvd', 'ninvdw', 'ninvdwp', lpext=1e-6)
for vd, tag in ((0.1, 'low_vd'), (10.0, 'high_vd')):
    add(f'threshold_params_{tag}', f'the threshold, short-channel, pocket and quantum parameters moved (vbi, nsubc, parl2, lp, nsubp*, scp1-3, sc1-4, ndep*, ninv*, wvth0, wfc, nsubcw*, qme1-3, scp21-22, bs1-2, pthrou, lpext = 1 um (its default 1e-50 m leaves npext no effect, hsmhvtemp.c 267), npext, vzadd0, pzadd0, kappa, tox, wl2): id-vgs from -1 V at vds = {vd} V, vbs = -1.5 V', bias=dict(vd=vd, vb=-1.5), analysis=dc('vg', -1.0, 10.0, 0.25),
        overrides=THRESHOLD, cells=DC_I('i(vd)'))
MOBILITY = perturb('muecb0', 'muecb1', 'mueph0', 'mueph1', 'muephw', 'muepwp', 'muephl', 'mueplp', 'muephs', 'muepsp', 'muesr0', 'muesr1', 'muesrl', 'muesrw', 'mueswp', 'mueslp', 'bb', 'vmax', 'vover', 'voverp', 'vovers', 'voversp')
add('mobility_params_idvd', 'the mobility and velocity parameters moved (muecb0-1, mueph0-1, muephw/l/s with their exponents, muesr0-1, muesrl, muesrw, bb, vmax, vover, voverp, vovers, voversp): id-vds at vgs = 5 V', bias=dict(vg=5.0), analysis=VD_SWEEP, overrides=MOBILITY, cells=DC_I('i(vd)'))
add('mobility_params_idvg', 'the mobility and velocity parameters moved: id-vgs at vds = 0.1 V', bias=dict(vd=0.1), analysis=VG_SWEEP, overrides=MOBILITY, cells=DC_I('i(vd)'))
# the saturation velocity and its overshoot (vmax0 = (1 + vover / LG^voverp)(1 + vovers / WL^voversp), hsmhvtemp.c 291-292)
# limit the current only where no drain resistance does: corsrd 0 and a short channel
VELOCITY = perturb('vovers', 'voversp', vmax=1.1e7, vover=0.6, voverp=0.6, corsrd=0) | OLD_DRIFT
add('velocity_saturation', 'the saturation velocity and its overshoot moved (vmax = 1.1e7, vover = 0.6, voverp = 0.6, vovers, voversp) with no drain resistance (corsrd 0' + (', cordrift 0' if GEN == 2 else '') + ') at L = 2 um, where the channel limits the current: id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP, overrides=VELOCITY, l=2e-6, cells=DC_I('i(vd)'))
OUTPUT = perturb('vbsmin', 'vfbover', clm1=0.1, clm2=3.0, clm3=2.0, clm5=5.0, clm6=0.1)
add('output_conductance_params', 'the channel-length modulation and output parameters moved (clm1 = 0.1, clm2 = 3, clm3 = 2, clm5 = 5, clm6 = 0.1, vbsmin, vfbover; a 10 % move stays under the contract): id-vds at vgs = 2.5 V, L = 2 um', bias=dict(vg=2.5), analysis=VD_SWEEP, overrides=OUTPUT, l=2e-6, cells=DC_I('i(vd)'))

# ---------------------------------------------------------------- geometry and the instance
for l, w, tag in ((2e-6, 5e-6, 'short_narrow'), (2e-6, 100e-6, 'short_wide'), (20e-6, 5e-6, 'long_narrow'), (20e-6, 100e-6, 'long_wide')):
    add(f'geometry_{tag}', f'geometry {tag.replace("_", " ")} (l = {l*1e6:g} um, w = {w*1e6:g} um): id-vgs at vds = 10 V', bias=dict(vd=10.0), analysis=VG_SWEEP, l=l, w=w, cells=DC_I('i(vd)'))
    add(f'geometry_{tag}_idvd', f'geometry {tag.replace("_", " ")} (l = {l*1e6:g} um, w = {w*1e6:g} um): id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP, l=l, w=w, cells=DC_I('i(vd)'))
REDUCTIONS = perturb('xl', 'xw', 'xld', 'xwd', 'xwdld', 'll', 'lld', 'lln', 'wl', 'wld', 'wln', 'wl1', 'wl1p', 'parl2')
add('geometry_reductions', 'the length and width offsets (xl, xw, xld, xwd, xwdld, ll, lld, lln, wl, wld, wln, wl1, wl1p): id-vgs at vds = 10 V', bias=dict(vd=10.0), analysis=VG_SWEEP, overrides=REDUCTIONS, cells=DC_I('i(vd)'))
add('instance_multiplier_fingers', 'the instance: m = 2, nf = 2, ad, as, pd, ps, nrd = 2, nrs = 1.5 with rsh = 10 (corsrd 1): id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP, overrides={'rsh': 10.0, 'corsrd': 1},
    instance={'m': 2.0, 'nf': 2.0, 'ad': 2.5e-11, 'as': 3e-11, 'pd': 1e-5, 'ps': 1.2e-5, 'nrd': 2.0, 'nrs': 1.5}, cells=DC_I('i(vd)'))
DIAG = perturb('info', 'show', 'coiprv', 'copprv', 'coerrrep', 'isbreak', 'rwell', 'lmin', 'lmax', 'wmin', 'wmax', 'vgs_max', 'vgd_max', 'vgb_max', 'vds_max', 'vbs_max', 'vbd_max', 'vgsr_max', 'vgdr_max', 'vgbr_max', 'vbsr_max', 'vbdr_max', 'cvbk', 'rth0r', 'dlyov')
add('instance_flags_op', 'the operating point at 150 C with off, the initial conditions ic (which a .op ignores on both sides), and the parameters that print or check only (info, show, coiprv, copprv, the safe-operating-area limits, lmin-wmax)', kind='op', bias=dict(vd=10.0, vg=5.0),
    overrides=DIAG, ic=(10.0, 5.0, 0.0), off=True, temp=150.0, cells=[(['i(vd)', 'i(vg)', 'i(vb)'], 'DC_CURRENT')])
# the walker solves a twin from its operating point, where the library holds the branches of a given ic (§16 H7): the start ngspice's
# uic run takes; each terminal but the source is behind a resistor, so the holds close no loop of potentials
add('initial_conditions', 'the initial conditions ic = 4 V, 2 V, -1 V (drain, gate and bulk to source) released in a transient with uic, no drain resistance (corsrd 0' + (', cordrift 0' if GEN == 2 else '') + '), the drain, the gate and the bulk each fed through 10 kOhm from 10 V, 5 V, 0 V', kind='tran_release', bias=dict(vd=10.0, vg=5.0),
    overrides={'corsrd': 0} | OLD_DRIFT, ic=(4.0, 2.0, -1.0), analysis=('tran', '1e-10 4e-08 1e-10 1e-11 uic'), cells=[(['v(d)', 'v(g)', 'v(b)'], 'TRAN_VOLTAGE')])
REPORTED = ['ids', 'gm', 'gds', 'gmbs', 'isub']
add('reported_op', 'the operating point at vgs = 5 V, vds = 10 V, vbs = -1 V with coisub 1: the quantities ngspice reports (ids, gm, gds, gmbs, isub), by value, against the operating-point lets of the device the module places', kind='op', bias=dict(vg=5.0, vd=10.0, vb=-1.0),
    overrides={'coisub': 1}, polarities=('nmos',), cells=[([f'@m1[{name}=device.{name}]' for name in REPORTED], 'DC_CURRENT')])
add('reported_op_reverse', 'the operating point in reverse mode with coisub 1 (vgs = -5 V, vds = -10 V, vbs = -11 V, written for the nmos, the drain the source of the mode, vgd = 5 V): the quantities ngspice reports (ids, gm, gds, gmbs, isub), by value, against the operating-point lets of the device the module places', kind='op', bias=dict(vg=-5.0, vd=-10.0, vb=-11.0),
    overrides={'coisub': 1}, polarities=('pmos',), cells=[([f'@m1[{name}=device.{name}]' for name in REPORTED], 'DC_CURRENT')])
add('reported_op_corsrd2', 'the operating point of reported_op with the old drift model and corsrd 2 (cordrift 0: the source and drain resistances enter the drain current analytically, hsmhv2eval.c 3938-4049, so the reported derivatives carry them): the quantities ngspice reports (ids, gm, gds, gmbs, isub), by value', kind='op', bias=dict(vg=5.0, vd=10.0, vb=-1.0),
    overrides={'coisub': 1, 'corsrd': 2, 'cordrift': 0}, polarities=('nmos',), gens=(2,), cells=[([f'@m1[{name}=device.{name}]' for name in REPORTED], 'DC_CURRENT')])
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
    """Every l/w/p param: a shift of about 10 % of its base at (length, width); HiSIM divides by LG^lbinn, WG^wbinn in um."""
    lg, wg = length * 1e6, width * 1e6
    out = {}
    for name, base in binned_params().items():
        value = base_of(base)
        if value is None:
            raise SystemExit(f'no base for the binned `{name}` (`{base}`)')
        factor = {'l': lg ** lbinn, 'w': wg ** wbinn, 'p': lg ** lbinn * wg ** wbinn}[name[0]]
        out[name] = float(f"{0.1 * value * factor:.4g}")
    return out


BIN = binned_overrides(L0, W0)
FEATURES = {'coisub': 1, 'cogidl': 1, 'coiigs': 1, 'coisti': 1, 'wsti': 1e-5, 'corsrd': 3}
add('binned_idvd', 'a binned card (every l, w, p parameter about 10 % of its base at L = 5 um, W = 50 um): id-vds at vgs = 5 V', bias=dict(vg=5.0), analysis=VD_SWEEP, overrides=BIN, cells=DC_I('i(vd)'))
add('binned_idvg', 'the binned card: id-vgs at vds = 10 V, vbs = -0.5 V', bias=dict(vd=10.0, vb=-0.5), analysis=VG_SWEEP, overrides=BIN, cells=DC_I('i(vd)'))
add('binned_other_geometry', 'the binned card at L = 2 um, W = 20 um: id-vgs at vds = 10 V', bias=dict(vd=10.0), analysis=VG_SWEEP, overrides=BIN, l=2e-6, w=20e-6, cells=DC_I('i(vd)'))
add('binned_exponents', 'the binned card with lbinn = 1.1, wbinn = 0.9 (the coefficients of binned_idvd, so the exponents move the answer): id-vds at vgs = 5 V', bias=dict(vg=5.0), analysis=VD_SWEEP, overrides=BIN | {'lbinn': 1.1, 'wbinn': 0.9}, cells=DC_I('i(vd)'))
add('binned_features', 'the binned card with coisub, cogidl, coiigs, coisti on (so the binned sub*, gidl*, gleak*, glksd*, glkb*, nsti, wsti, scsti*, muesti*, nsubpsti*, ibpc* act): id-vds at vgs = 5 V, drain, bulk and gate currents', bias=dict(vg=5.0), analysis=VD_SWEEP,
    overrides=BIN | FEATURES | {'ibpc1': VALUES['ibpc1']}, instance={'sa': 1e-6, 'sb': 2e-6, 'sd': 1e-6, 'nf': 2.0}, cells=DC_I('i(vd)', 'i(vb)', 'i(vg)'))
add('binned_junctions', 'the binned card with the junction areas: vbs from -5 V to 0.8 V at vds = 1 V, bulk and drain currents', bias=dict(vd=1.0), analysis=dc('vb', -5.0, 0.8, 0.05), overrides=BIN | perturb('cisb', 'cvb', 'divx'),
    instance=JUNCTION_AREAS, cells=DC_I('i(vb)', 'i(vd)'))
add('ac_binned', 'the binned card: the admittances from the gate at vgs = 5 V, vds = 10 V', bias=dict(vg=5.0, vd=10.0), analysis=AC_GRID, ac='vg', overrides=BIN | {'cgso': 1e-10, 'cgdo': 1e-10}, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('binned_self_heating', 'the binned card under self-heating (rth0 and powrat binned): id-vds at vgs = 10 V', variant='heating', bias=dict(vg=10.0), analysis=VD_SWEEP, overrides=BIN, cells=DC_I('i(vd)'))
add('noise_binned', 'the output noise of the binned card, cothrml 1, coflick 1, vgs = 5 V', kind='noise', bias=dict(vg=5.0, vd=20.0), analysis=NOISE_GRID, overrides=BIN | {'cothrml': 1, 'coflick': 1}, cells=NOISE)
# the binned coefficients of the parameters a mechanism row moves, set in that row too: a binned coefficient acts only where
# its parameter acts, and the binned rows above do not switch every mechanism on
BINNED_INTO = {
    'body_diode_reverse_room': ('cisbk', 'vdiffj', 'js0sw'), 'body_diode_reverse_hot': ('cisbk', 'vdiffj', 'js0sw'),
    'body_diode_junction_params': ('js0', 'nj'), 'body_diode_forward_knee': ('vdiffj',),
    'junctions_drain_source_knee': ('js0d', 'js0s', 'js0swd', 'js0sws', 'njd', 'njs', 'cisbkd', 'cisbks', 'vdiffjd', 'vdiffjs'),
    'junctions_drain_source': ('js0d', 'js0s', 'js0swd', 'js0sws', 'njd', 'njs', 'cisbkd', 'cisbks', 'vdiffjd', 'vdiffjs'),
    'junctions_drain_source_hot': ('js0d', 'js0s', 'js0swd', 'js0sws', 'njd', 'njs', 'cisbkd', 'cisbks', 'vdiffjd', 'vdiffjs'),
    'noise_flicker': ('falph',), 'gate_current_room': ('fn2',), 'gate_current_accumulation': ('glkb1', 'glkb2'),
    'gidl_idvd': ('gidl1', 'gidl2'), 'ac_overlap_source': ('novers',), 'threshold_params_low_vd': ('npext',),
    'sti': ('nsubpsti2', 'scsti1'), 'substrate_current': ('svbs',),
    'drift_bias_dependence_vbs_zero': ('rd24', 'rd22', 'rd23', 'rdict1', 'rdov13', 'rdslp1', 'rdvd', 'rdvg11'),
    'drift_bias_dependence_vbs_deep': ('rdvb',), 'drift_series_resistance_corsrd1': ('rs', 'rd'),
}
BINNED_NAMES = binned_params()
for case in CASES:
    bases = BINNED_INTO.get(case.name, ())
    # a binned coefficient of the source junction left out takes the drain's (hsmhv2set.c 746-750, 848-852, 950-954): the
    # source's are set 0.9 times the drain's, so each one moves the answer by itself
    coefficients = {k: (float(f'{v * 0.9:.4g}') if BINNED_NAMES[k] in JD_SOURCE else v) for k, v in BIN.items() if BINNED_NAMES[k] in bases and k in KNOWN}
    if coefficients:
        case.overrides = case.overrides | coefficients
        case.condition += f'; the binned coefficients of {", ".join(b for b in bases if b in KNOWN)} set as on the binned card'
add('binned_hot', 'the binned card at 150 C: id-vds at vgs = 5 V', bias=dict(vg=5.0), analysis=VD_SWEEP, overrides=BIN, temp=150.0, cells=DC_I('i(vd)'))


# ---------------------------------------------------------------- the cotemp selector under self-heating
for cotemp in (1, 2, 3):
    add(f'self_heating_cotemp{cotemp}', f'cotemp {cotemp} under self-heating (coselfheat 1, the temperature node internal) with the temperature coefficients rdtemp1 = rdvdtemp1 = 3e-3, rdtemp2 = rdvdtemp2 = 1e-6, vmaxt1 = 0.5, ninvd = 0.1 with ninvdt1 = 1e-2, rd = 0.05' + (', cordrift 0' if GEN == 2 else '') + ': id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP,
        overrides={'coselfheat': 1, 'cotemp': cotemp, 'rdtemp1': 3e-3, 'rdtemp2': 1e-6, 'rdvdtemp1': 3e-3, 'rdvdtemp2': 1e-6, 'vmaxt1': 0.5, 'ninvd': 0.1, 'ninvdt1': 1e-2, 'rd': 0.05} | OLD_DRIFT, cells=DC_I('i(vd)'))

# ---------------------------------------------------------------- the mechanisms the rows above leave under the contract
def shifted(length=L0, width=W0, **terms):
    """The overrides that give each base of `terms` (name: (its value, a shift)) its value and l, w and p coefficients that
    each add the shift at `length` and `width` (HiSIM divides by LG, WG in um); a model without the base leaves it out."""
    lg, wg = length * 1e6, width * 1e6
    out = {}
    for name, (value, shift) in terms.items():
        out[name] = value
        out |= {f'l{name}': float(f'{shift * lg:.4g}'), f'w{name}': float(f'{shift * wg:.4g}'), f'p{name}': float(f'{shift * lg * wg:.4g}')}
    return out


BELOW = dc('vg', -1.0, 3.0, 0.05)
NARROW, SHORT = 5e-6, 1e-6
THIN = {'xldld': 1e-7}  # the card's xldld = 1 um leaves no channel at L = 1 um (xldld = 1e-7)
NO_DRIFT = {'corsrd': 0} | OLD_DRIFT
NO_DRIFT_TEXT = 'no drain resistance (corsrd 0' + (', cordrift 0' if GEN == 2 else '') + ')'
add('subthreshold_band_gap_hot', 'the band gap temperature terms bgtmp1, bgtmp2 with their l, w, p coefficients at 150 C: id-vgs from -1 V to 3 V at vds = 10 V', bias=dict(vd=10.0), analysis=BELOW, temp=150.0,
    overrides=shifted(bgtmp1=(9.5e-5, 5e-6), bgtmp2=(1.2e-7, 1e-8)), cells=DC_I('i(vd)'))
add('velocity_temperature', f'the temperature slopes of the saturation velocity, vmaxt1 = -2e-3, vmaxt2 = -1e-6 and vtmp with its l, w, p coefficients, at 150 C, {NO_DRIFT_TEXT}, L = 2 um: id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP, temp=150.0, l=2e-6,
    overrides=shifted(2e-6, vtmp=(0.5, 0.15)) | {'vmaxt1': -2e-3, 'vmaxt2': -1e-6} | NO_DRIFT, cells=DC_I('i(vd)'))
add('substrate_current_body_bias', 'the bulk-bias terms of the substrate current (coisub 1, svbs with its l, w, p coefficients, svbsl, svbslp) with the bulk at -3 V, L = 2 um: id-vds at vgs = 5 V, drain and bulk currents', bias=dict(vg=5.0, vb=-3.0), analysis=VD_SWEEP, l=2e-6,
    overrides=shifted(2e-6, svbs=(0.6, 0.2)) | {'svbsl': 1e-6, 'svbslp': 1.1, 'coisub': 1}, cells=DC_I('i(vd)', 'i(vb)'))
add('substrate_current_size', 'the size terms of the substrate current (coisub 1, slg, slgl, slglp' + (', svgs with its l, w, p coefficients, svgsl, svgslp' if GEN == 2 else '') + '), L = 2 um: id-vgs at vds = 10 V, drain and bulk currents', bias=dict(vd=10.0), analysis=VG_SWEEP, l=2e-6,
    overrides={'slg': 3e-8, 'slgl': 1e-4, 'slglp': 1.1, 'coisub': 1} | (shifted(2e-6, svgs=(1.0, 0.2)) | {'svgsl': 1e-4, 'svgslp': 1.1} if GEN == 2 else {}), cells=DC_I('i(vd)', 'i(vb)'))
add('bulk_potential_threshold', 'the threshold share ibpc2 of the impact-ionization induced bulk potential change (coisub 1, ibpc1 1e4), L = 1 um (xldld = 1e-7): id-vds at vgs = 3 V, drain and bulk currents', bias=dict(vg=3.0), analysis=VD_SWEEP, l=SHORT,
    overrides=THIN | {'coisub': 1, 'ibpc1': 1e4, 'ibpc2': 5.0}, cells=DC_I('i(vd)', 'i(vb)'))
add('gate_current_body_bias', 'the Fowler-Nordheim current (coiigs 1, fn1 = 50) with fn2, fn3, fvbs and their l, w, p coefficients, the bulk at -5 V, W = 100 um, L = 8 um: vgs to 10 V at vds = 0.1 V', bias=dict(vd=0.1, vb=-5.0), analysis=VG_SWEEP, l=8e-6, w=100e-6,
    overrides=shifted(8e-6, 100e-6, fn2=(5e6, 5e5), fn3=(0.1, 0.1), fvbs=(0.05, 0.02)) | {'coiigs': 1, 'fn1': 50.0}, cells=DC_I('i(vg)', 'i(vd)', 'i(vb)'))
add('gate_current_source_drain', 'the gate to source and drain tunnelling (coiigs 1) of glksd1, glksd2 with their l, w, p coefficients and glksd3, W = 100 um, L = 8 um: vgs from 0 V to -2.5 V at vds = 0.1 V', bias=dict(vd=0.1), analysis=dc('vg', 0.0, -2.5, -0.05), l=8e-6, w=100e-6,
    overrides=shifted(8e-6, 100e-6, glksd1=(1e-15, 2e-16), glksd2=(5e6, 5e5)) | {'glksd3': 5e6, 'coiigs': 1}, cells=DC_I('i(vg)', 'i(vd)', 'i(vb)'))
add('gate_current_bulk', 'the gate to bulk tunnelling in accumulation (coiigs 1) of glkb1, glkb2 with their l, w, p coefficients, W = 100 um, L = 8 um: vgs from 0 V to -10 V at vds = 0.1 V', bias=dict(vd=0.1), analysis=dc('vg', 0.0, -10.0, -0.25), l=8e-6, w=100e-6,
    overrides=shifted(8e-6, 100e-6, glkb1=(5e-16, 1e-16), glkb2=(1e7, 1e6)) | {'coiigs': 1}, cells=DC_I('i(vg)', 'i(vb)'))
add('gate_current_temperature', 'the temperature terms igtemp2 = 32 and igtemp3 = 3000 of the gate tunnelling and its field term gleak4 (coiigs 1) at 150 C, W = 100 um, L = 8 um: vgs to 10 V at vds = 0.1 V', bias=dict(vd=0.1), analysis=VG_SWEEP, l=8e-6, w=100e-6, temp=150.0,
    overrides={'coiigs': 1, 'igtemp2': 32.0, 'igtemp3': 3000.0, 'gleak4': 1e4}, cells=DC_I('i(vg)', 'i(vd)'))
add('gidl_threshold', 'the threshold share gidl5 of GIDL (cogidl 1), L = 1 um (xldld = 1e-7): vgs from -5 V to 1 V at vds = 10 V, drain and bulk currents', bias=dict(vd=10.0), analysis=dc('vg', -5.0, 1.0, 0.1), l=SHORT, overrides=THIN | {'cogidl': 1, 'gidl5': 1.0}, cells=DC_I('i(vd)', 'i(vb)'))
add('width_offsets_narrow', 'the width offsets (xw = 1e-7, xwd = 5e-8, wl = 2e-11, wld = 1e-6, wln = 1.1) at W = 5 um: id-vgs at vds = 10 V', bias=dict(vd=10.0), analysis=VG_SWEEP, w=NARROW,
    overrides={'xw': 1e-7, 'xwd': 5e-8, 'wl': 2e-11, 'wld': 1e-6, 'wln': 1.1}, cells=DC_I('i(vd)'))
add('ac_width_offset_narrow', 'the width offset xwdc = 1e-7 of the charges at W = 5 um: the admittances from the gate at vgs = 5 V, vds = 0 V', bias=dict(vg=5.0), analysis=AC_GRID, ac='vg', w=NARROW, overrides={'xwdc': 1e-7}, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('length_offsets_short', f'the length offsets (ll = 1e-12, lld = 5e-7, lln = 1.1), {NO_DRIFT_TEXT}, L = 1 um (xldld = 1e-7): id-vgs at vds = 0.1 V', bias=dict(vd=0.1), analysis=VG_SWEEP, l=SHORT, overrides=THIN | {'ll': 1e-12, 'lld': 5e-7, 'lln': 1.1} | NO_DRIFT, cells=DC_I('i(vd)'))
for vd, tag in ((0.1, 'low_vd'), (10.0, 'high_vd')):
    add(f'short_channel_{tag}', f'the short-channel terms sc1, sc2, sc3 with their l, w, p coefficients, sc4, parl2 = 5e-8' + (', scp21, scp22' if GEN == 1 else '') + f', {NO_DRIFT_TEXT}, L = 1 um (xldld = 1e-7): id-vgs from -1 V to 3 V at vds = {vd} V, vbs = -1.5 V', bias=dict(vd=vd, vb=-1.5), analysis=BELOW, l=SHORT,
        overrides=THIN | shifted(SHORT, sc1=(5.0, 1.0), sc2=(0.4, 0.15), sc3=(6e-8, 4.5e-8)) | {'sc4': 0.5, 'parl2': 5e-8} | ({'scp21': 1.0, 'scp22': 0.5} if GEN == 1 else {}) | NO_DRIFT, cells=DC_I('i(vd)'))
add('pocket_punch_through', f'the pocket punch-through term pthrou with its l, w, p coefficients, {NO_DRIFT_TEXT}, L = 1 um (xldld = 1e-7): id-vgs from -1 V to 3 V at vds = 0.1 V', bias=dict(vd=0.1), analysis=BELOW, l=SHORT, gens=(1,), overrides=THIN | shifted(SHORT, pthrou=(0.02, 0.008)) | NO_DRIFT, cells=DC_I('i(vd)'))
add('coulomb_mobility', f'the Coulomb mobility muecb0, muecb1 and the size terms muephw, muepwp, muephl, mueplp, muephs, muepsp of the phonon mobility, {NO_DRIFT_TEXT}, W = 5 um, L = 2 um: id-vgs from -1 V to 3 V at vds = 0.1 V', bias=dict(vd=0.1), analysis=BELOW, l=2e-6, w=NARROW,
    overrides={'muecb0': 300.0, 'muecb1': 50.0, 'muephw': 1.0, 'muepwp': 1.2, 'muephl': 0.5, 'mueplp': 1.2, 'muephs': 1.0, 'muepsp': 1.2} | NO_DRIFT, cells=DC_I('i(vd)'))
add('quantum_threshold', f'the quantum terms qme1, qme2, qme3 at a scale that acts, {NO_DRIFT_TEXT}: id-vgs from 0 V to 10 V at vds = 0.1 V', bias=dict(vd=0.1), analysis=VG_SWEEP, overrides={'qme1': 1e-9, 'qme2': 3.0, 'qme3': 2e-10} | NO_DRIFT, cells=DC_I('i(vd)'))
STRESS = {'sa': 1e-6, 'sb': 2e-6, 'sd': 1e-6, 'nf': 2.0}
add('stress_mobility', f'the STI stress of the mobility (muesti1, muesti2, muesti3 with their l, w, p coefficients, saref, sbref, sa, sb, sd, nf = 2), {NO_DRIFT_TEXT}: id-vgs from 0 V to 10 V at vds = 0.1 V', bias=dict(vd=0.1), analysis=VG_SWEEP,
    overrides=shifted(muesti1=(5e-4, 5e-5), muesti2=(0.3, 0.3), muesti3=(1.2, 0.4)) | {'saref': 2e-5, 'sbref': 4e-5} | NO_DRIFT, instance=STRESS, cells=DC_I('i(vd)'))
add('stress_doping', f'the STI stress of the pocket doping (nsubpsti1, nsubpsti2, nsubpsti3 with their l, w, p coefficients, saref, sbref, sa, sb, sd, nf = 2), {NO_DRIFT_TEXT}, L = 1 um (xldld = 1e-7): id-vgs from -1 V to 3 V at vds = 0.1 V', bias=dict(vd=0.1), analysis=BELOW, l=SHORT,
    overrides=THIN | shifted(SHORT, nsubpsti1=(2e-4, 2e-5), nsubpsti2=(0.3, 0.3), nsubpsti3=(1.2, 0.5)) | {'saref': 2e-5, 'sbref': 4e-5} | NO_DRIFT, instance=STRESS, cells=DC_I('i(vd)'))
add('sti_edge', f'the STI edge current (coisti 1, wsti 1e-7, nsti, vthsti, scsti1, scsti2 with their l, w, p coefficients, wl1, wl1p with wstil), {NO_DRIFT_TEXT}, L = 1 um (xldld = 1e-7), W = 5 um: id-vgs from -1 V to 3 V at vds = 5 V', bias=dict(vd=5.0), analysis=BELOW, l=SHORT, w=NARROW,
    overrides=THIN | shifted(SHORT, NARROW, nsti=(1e17, 1e16), vthsti=(0.1, 0.05), scsti1=(5.0, 1.0), scsti2=(1.0, 0.2)) | {'coisti': 1, 'wsti': 1e-7, 'wstil': 1.0, 'wl1': 2e-6, 'wl1p': 1.2} | NO_DRIFT, cells=DC_I('i(vd)'))
add('noise_interface_traps', 'the output noise with cit = 1e-6 (the interface traps of the flicker noise, coflick 1), vgs = 2.5 V, W = 100 um, L = 8 um', kind='noise', bias=dict(vg=2.5, vd=20.0), analysis=NOISE_GRID, overrides={'coflick': 1, 'cit': 1e-6}, l=8e-6, w=100e-6, cells=NOISE)
add('ac_body_network_resistive', 'the body network (corbnet 1) with rbpb = 100, rbpd = rbps = 500: the admittances from the bulk at vgs = 0 V, vds = 5 V to 1e11 Hz', bias=dict(vd=5.0), analysis=('ac', 'dec 5 1e6 1e11'), ac='vb', overrides={'corbnet': 1, 'rbpb': 100.0, 'rbpd': 500.0, 'rbps': 500.0}, instance=JUNCTION_AREAS,
    cells=AC_I('i(vb)', 'i(vd)', 'i(vs)'))
add('ac_nqs_bulk_delay', 'the bulk delay dly3 = 1e-5 of the non-quasi-static model (conqs 1): the admittances from the bulk at vgs = 5 V, vds = 10 V to 1e11 Hz', bias=dict(vg=5.0, vd=10.0), analysis=('ac', 'dec 5 1e6 1e11'), ac='vb', overrides={'conqs': 1, 'dly3': 1e-5}, cells=AC_I('i(vb)', 'i(vg)', 'i(vd)'))
add('ac_overlap_bias', 'the gate to bulk overlap cgbo and the flat band vfbover with their l, w, p coefficients and tpoly: the admittances from the gate at vgs = 0 V, vds = 5 V', bias=dict(vd=5.0), analysis=AC_GRID, ac='vg',
    overrides=shifted(cgbo=(1e-9, 5e-10), vfbover=(-0.5, -0.1)) | {'tpoly': 4e-7}, cells=AC_I('i(vg)', 'i(vd)', 'i(vb)'))
add('ac_overlap_drain_drop', 'the share cvdsover of the overlap charge taken at the drain terminal, with its l, w, p coefficients, where the drift region drops a voltage: the admittances from the gate at vgs = 10 V, vds = 10 V', bias=dict(vg=10.0, vd=10.0), analysis=AC_GRID, ac='vg',
    overrides=shifted(cvdsover=(0.2, 0.1)), cells=AC_I('i(vg)', 'i(vd)', 'i(vb)'))
add('ac_overlap_source_doping', 'the source overlap doping novers with its l, w, p coefficients (coovlps 1, lovers): the admittances from the source at vgs = -2 V, vds = 0 V', bias=dict(vg=-2.0), analysis=AC_GRID, ac='vs',
    overrides=shifted(novers=(1e17, 2e16)) | {'coovlps': 1, 'lovers': 1e-6}, cells=AC_I('i(vs)', 'i(vg)'))
add('ac_overlap_magnitude', 'the simplified overlap model (coovlp 1, nover 0) with ovslp = 1e-4 and ovmag = 5: the admittances from the gate at vgs = 0 V, vds = 5 V', bias=dict(vd=5.0), analysis=AC_GRID, ac='vg', overrides={'coovlp': 1, 'nover': 0.0, 'ovslp': 1e-4, 'ovmag': 5.0}, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
add('drift_gate_and_bulk', 'the drift resistance terms rd22, rd24 with their l, w, p coefficients, rd22d, rd25 and rd20 (corsrd 3' + (', cordrift 0' if GEN == 2 else '') + ') with the bulk at -3 V: id-vds at vgs = 5 V', bias=dict(vg=5.0, vb=-3.0), analysis=VD_SWEEP,
    overrides=shifted(rd22=(-0.02, -0.005), rd24=(0.0025, 0.0012)) | {'rd': 0.01, 'rd20': 10.0, 'rd25': 1.0, 'rd22d': 0.1} | OLD_DRIFT, cells=DC_I('i(vd)'))
for temp, ttag in ((None, 'room'), (150.0, 'hot')):
    add(f'self_heating_power_{ttag}', 'the power fraction powrat and the thermal resistance rth0 with their l, w, p coefficients, prattemp1, prattemp2, rthtemp1, rthtemp2 under self-heating' + (' (cordrift 0)' if GEN == 2 else '') + ': id-vds at vgs = 10 V' + (' at 150 C' if temp else ''), variant='heating', bias=dict(vg=10.0), analysis=VD_SWEEP, temp=temp,
        overrides=shifted(powrat=(0.5, 0.1), rth0=(0.1, 0.04)) | {'rd': 0.01, 'prattemp1': 1e-3, 'prattemp2': 1e-6, 'rthtemp1': 1e-3, 'rthtemp2': 1e-6} | OLD_DRIFT, cells=DC_I('i(vd)'))
add('area_junction', 'the area current js0 of the junctions with its l, w, p coefficients (js0sw 0), forward: vbs from 0 to 0.8 V', analysis=dc('vb', 0.0, 0.8, 0.02), overrides=shifted(js0=(5e-7, 1e-7)) | {'js0sw': 0.0}, instance=JUNCTION_AREAS, cells=DC_I('i(vb)', 'i(vd)'))
add('punch_through_subthreshold', 'the punch-through current ptl = 1 with ptlp, ptp, pt2, pt4, pt4p: id-vgs from 0 V to 3 V at vds = 20 V, L = 2 um', bias=dict(vd=20.0), analysis=dc('vg', 0.0, 3.0, 0.05), l=2e-6, gens=(2,), overrides={'ptl': 1.0, 'ptlp': 1.1, 'ptp': 3.0, 'pt2': 0.1, 'pt4': 0.1, 'pt4p': 1.1}, cells=DC_I('i(vd)'))
add('drain_leakage_conductance', 'the drain-induced conductance gdl = 0.1 with gdlp, gdld: id-vgs from 0 V to 3 V at vds = 20 V, L = 2 um', bias=dict(vd=20.0), analysis=dc('vg', 0.0, 3.0, 0.05), l=2e-6, gens=(2,), overrides={'gdl': 0.1, 'gdlp': 1.1, 'gdld': 1e-6}, cells=DC_I('i(vd)'))
add('surface_potential_offset', f'the surface-potential offset vzadd0 = 0.1, {NO_DRIFT_TEXT}: id-vds from 0 to 1 V at vgs = 0.5 V', bias=dict(vg=0.5), analysis=dc('vd', 0.0, 1.0, 0.02), gens=(2,), overrides={'vzadd0': 0.1} | NO_DRIFT, cells=DC_I('i(vd)'))
add('channel_length_modulation', f'the channel-length modulation clm1, clm2, clm3 with their l, w, p coefficients, {NO_DRIFT_TEXT}, L = 1 um (xldld = 1e-7): id-vds at vgs = 2 V', bias=dict(vg=2.0), analysis=VD_SWEEP, l=SHORT, overrides=THIN | shifted(SHORT, clm1=(0.3, 0.1), clm2=(2.0, 0.5), clm3=(1.0, 0.3)) | NO_DRIFT, cells=DC_I('i(vd)'))
add('drift_ionization_size', 'the length exponent subld1lp and the gate term xpvdthg of the impact ionization of the drift region (coisub 1): id-vds at vgs = 5 V, drain and bulk currents', bias=dict(vg=5.0), analysis=VD_SWEEP, gens=(2,), overrides={'coisub': 1, 'subld1': 0.5, 'subld2': 1e5, 'subld1l': 1.0, 'subld1lp': 1.3, 'xpdv': 1e5, 'xpvdth': 1.0, 'xpvdthg': 0.3}, cells=DC_I('i(vd)', 'i(vb)'))
add('drift_model_size', 'the size exponents rdrmuelp, rdrvmaxlp, rdrvmaxwp and rdrcar, rdrdl2, rdrvtmp of the drift model (cordrift 1, rdrvmax 3e6) at 150 C, W = 5 um, L = 2 um: id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP, gens=(2,), l=2e-6, w=NARROW, temp=150.0,
    overrides={'cordrift': 1, 'rdrmuel': 1.0, 'rdrmuelp': 1.3, 'rdrvmaxl': 1.0, 'rdrvmaxlp': 1.3, 'rdrvmaxw': 1.0, 'rdrvmaxwp': 1.3, 'rdrvmax': 3e6, 'rdrcar': 5e-8, 'rdrdl2': 9e-7, 'rdrvtmp': 0.5}, cells=DC_I('i(vd)'))
add('drift_model_charge', 'the charge of the drift model (rdrcx, rdrqover, rdrdjunc, rdrdl1), its mobility rdrmue = 200 with rdrmuel, its velocity exponent rdrbb with rdrbbtmp and rdrvmax 3e6 (cordrift 1) at 150 C, W = 5 um, L = 2 um: id-vds at vgs = 10 V', bias=dict(vg=10.0), analysis=VD_SWEEP, gens=(2,), l=2e-6, w=NARROW, temp=150.0,
    overrides={'cordrift': 1, 'rdrvmax': 3e6, 'rdrmue': 200.0, 'rdrmuel': 3.0, 'rdrcx': 0.3, 'rdrdjunc': 5e-7, 'rdrdl1': 3e-7, 'rdrbb': 1.2, 'rdrbbtmp': 0.002, 'rdrqover': 2e5}, cells=DC_I('i(vd)'))
add('area_junctions_drain_source', 'the area currents js0d, js0s of the two junctions with their l, w, p coefficients (js0swd, js0sws 0), forward: vbs from 0 to 0.8 V', analysis=dc('vb', 0.0, 0.8, 0.02), gens=(2,), overrides=shifted(js0d=(8e-7, 1e-7), js0s=(6e-7, 2e-7)) | {'js0swd': 0.0, 'js0sws': 0.0}, instance=JUNCTION_AREAS, cells=DC_I('i(vd)', 'i(vs)'))
add('ac_area_junctions_drain', 'the area, sidewall and gate-edge capacitances of the drain junction (cjd, mjd, pbd, cjswd, mjswd, pbswd, cjswgd, mjswgd, pbswgd): the admittances from the drain at vgs = 0 V, vds = 5 V', bias=dict(vd=5.0), analysis=AC_GRID, ac='vd', gens=(2,), overrides={'cjd': 1e-3, 'mjd': 0.4, 'pbd': 0.8, 'cjswd': 5e-10, 'mjswd': 0.4, 'pbswd': 0.7, 'cjswgd': 1e-9, 'mjswgd': 0.4, 'pbswgd': 0.8}, instance=JUNCTION_AREAS, cells=AC_I('i(vd)', 'i(vb)'))
add('source_junction_reverse_hot', 'the reverse source junction (js0s 1e-5) with xti2s, ctemps, cisbs, cvbs, cisbks and its l, w, p coefficients at 150 C: vs from 0 to 3 V', analysis=dc('vs', 0.0, 3.0, 0.1), gens=(2,), temp=150.0, overrides=shifted(cisbks=(1e-9, 5e-10)) | {'js0s': 1e-5, 'xti2s': 3.0, 'ctemps': 1.0, 'cisbs': 1.0, 'cvbs': 0.1}, instance=JUNCTION_AREAS, cells=DC_I('i(vs)', 'i(vb)'))

add('pocket_body_bias', f'the pocket terms scp1, scp2, scp3 with their l, w, p coefficients and the deep bulk bias bs1, bs2, {NO_DRIFT_TEXT}, L = 1 um (xldld = 1e-7), the bulk at -3 V: id-vgs from -1 V to 3 V at vds = 5 V', bias=dict(vd=5.0, vb=-3.0), analysis=BELOW, l=SHORT,
    overrides=THIN | shifted(SHORT, scp1=(2.0, 0.5), scp2=(0.2, 0.05), scp3=(1e-8, 2e-9)) | {'bs1': 0.05, 'bs2': 0.7} | NO_DRIFT, cells=DC_I('i(vd)'))
add('ac_overlap_given', 'the overlap capacitances cgso, cgdo given with their l, w, p coefficients (coovlp, coovlps 0): the admittances from the gate at vgs = 0 V, vds = 5 V', bias=dict(vd=5.0), analysis=AC_GRID, ac='vg', overrides=shifted(cgso=(1e-10, 5e-11), cgdo=(2e-10, 5e-11)) | {'coovlp': 0, 'coovlps': 0}, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))

# ---------------------------------------------------------------- the reverse mode of the mechanisms above
# the side of the source has no drift region: at 20 V its channel field gives amperes of substrate current, so these end at 5 V, and at 10 V where the resistances
# of the body network move the current only with more of it
turn('substrate_current', analysis=dc('vd', 0.0, 5.0, 0.1))
turn('body_network_idvd', analysis=dc('vd', 0.0, 10.0, 0.25))
turn('gidl_idvg', 'gate_current_room', 'substrate_sweep', 'self_heating_internal_node', 'ac_overlap_params_vg10',
     'ac_body_network', 'ac_nqs', 'ac_self_heating', 'noise_flicker', 'noise_thermal')
# the device's own drain at the ground: the 1e4 S ngspice puts on its series resistance (Res_min, hsmhveval.c 807) leaves the rounding of the
# matrix in i(vd), about the bound in these currents, so the other terminals are compared
turn('body_diode_reverse_room', cells=DC_I('i(vb)'))
if GEN == 2:
    turn('junctions_drain_source', cells=DC_I('i(vb)', 'i(vs)'))

# the params no cell can move, with the reason (each set in some cell all the same, so the twin reads it): the matrix header
# names them
G = 'hsmhv' if GEN == 1 else 'hsmhv2'  # the prefix of ngspice's source files of this model
BIN_RANGE = (f'on one card it is read only by {G}set.c, which warns when the instance lies outside lmin-lmax, wmin-wmax; the '
             'choice of a card among several by these ranges is the netlist reader\'s (refused below)')
SOA = f'a safe-operating-area limit: {G}soachk.c compares the node voltages with it and prints a warning, the solution does not read it'
UNMOVABLE = {
    'info': f'it selects what {G}ld.c prints', 'show': f'it selects what {G}ld.c prints',
    'coiprv': f'read only by {G}set.c', 'copprv': f'it lets {G}eval.c start the surface-potential iteration from the previous solution, which moves the start of the iteration, not its solution',
    'coerrrep': f'it selects whether {G}set.c reports a parameter out of range',
    'isbreak': f'read only by {G}set.c', 'rwell': f'read only by {G}set.c',
    'lmin': BIN_RANGE, 'lmax': BIN_RANGE, 'wmin': BIN_RANGE, 'wmax': BIN_RANGE,
    'vgs_max': SOA, 'vgd_max': SOA, 'vgb_max': SOA, 'vds_max': SOA, 'vbs_max': SOA, 'vbd_max': SOA,
    'vgsr_max': SOA, 'vgdr_max': SOA, 'vgbr_max': SOA, 'vbsr_max': SOA, 'vbdr_max': SOA,
    'dlyov': 'hsmhvset.c 391 (hsmhv2set.c 493) sets it to 0 whatever the card gives', 'rth0r': 'hsmhvset.c 418 (hsmhv2set.c 519) sets it to 0 whatever the card gives (not used in this version)',
    'noise': 'hsmhvset.c 74 (hsmhv2set.c 134) sets the noise selector to 1 whatever the card gives',
    'qdftvd': f'read only by {G}set.c', 'rbdb': f'read only by {G}set.c', 'rbsb': f'read only by {G}set.c',
    'qovsm': 'read only by hsmhvset.c', 'rd26': 'the alias of qovsm (hsmhvset.c 737), which only hsmhvset.c reads',
    'vbsmin': 'its one read, hsmhveval.c 433 (hsmhv2eval.c 515), is commented out',
    'lfalph': 'binned by the set code, but the noise reads the model falph (hsmhvnoi.c 144, hsmhv2noi.c 186)',
    'wfalph': 'binned by the set code, but the noise reads the model falph (hsmhvnoi.c 144, hsmhv2noi.c 186)',
    'pfalph': 'binned by the set code, but the noise reads the model falph (hsmhvnoi.c 144, hsmhv2noi.c 186)',
}
if GEN == 2:
    UNMOVABLE |= {
        'coldrift': 'hsmhv2set.c 183-186 sets it to 1 whatever the card gives (inactivated, Ldrift = ldrift1 + ldrift2)',
        'scp22': 'hsmhv2set.c 1563 resets it to 0 whatever the card gives', 'scp21': 'read only in the term of scp22 (hsmhv2eval.c 1856-1878), which is 0',
        'cvbk': 'read only by hsmhv2set.c, which warns that cvb has inactivated it (hsmhv2set.c 994)',
    }

# ================================================================ writing
def wrapped(text, width=118):
    """`text` as comment lines of the matrix header."""
    lines, line = [], '#'
    for word in text.split():
        if len(line) + 1 + len(word) > width:
            lines.append(line)
            line = '#'
        line += ' ' + word
    return lines + [line]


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
    if ng in TERMINAL_LIST:
        return str(int(float(value)))
    msl = NG_TO_MSL[ng]
    ty = BY_MSL[msl][1]
    return str(int(float(value))) if 'i32' in ty else number(value)


def model_values(case, pol, extra=None):
    """The card: the QA card (or none), the variant's and the case's overrides; ngspice names in card order."""
    over = dict(VARIANTS[case.variant][3]) | case.overrides | (extra or {})
    if pol == 'pmos':
        over = {k: (-v if k in case.signed_params else v) for k, v in over.items()}
    over = {k: v for k, v in over.items() if k not in INSTANCE_ONLY}
    values = [(n, v) for n, v in CARDS[pol] if n not in case.removed] if case.base_card else []
    values = [(n, over.pop(n, v)) for n, v in values]
    return values + list(over.items())


def device(case, pol, name='m1', nodes=None, msl_nodes=None, width=None, length=None, model='hm', module=None):
    """The .cir line and the MSL placement of the transistor of `case`."""
    variant_module, cir_extra, msl_extra, _, _ = VARIANTS[case.variant]
    module = module or variant_module
    drain, source = ('s', 'd') if case.turned else ('d', 's')
    nodes = nodes or f'{drain} g {source} b{cir_extra}'
    msl_nodes = msl_nodes or f'{drain}, g, {source}, b{msl_extra}'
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
        fields.append('ic: [' + ', '.join(f'Some({number(float(x) * sign)})' for x in case.ic) + ']')
    for n, v in model_values(case, pol):
        if n in TERMINAL_LIST:
            continue
        msl = NG_TO_MSL[n]
        if not is_default(msl, v):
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
    elif case.kind == 'tran_release':
        sig += ['supply', 'gate_supply', 'body_supply']
        for src, supply, node, r in (('vd', 'supply', 'd', 'r1'), ('vg', 'gate_supply', 'g', 'r2'), ('vb', 'body_supply', 'b', 'r3')):
            cir += [f'{src.upper()} {supply} 0 DC {number(b[src])}', f'{r.upper()} {supply} {node} 10000.0']
            body += [f'let {src} = Source {{ dc: {number(b[src])} }}({supply}, gnd);', f'let {r} = Resistor {{ r: 10000.0 }}({supply}, {node});']
        cir.append(f'VS s 0 DC {number(b["vs"])}')
        body.append(f'let vs = Source {{ dc: {number(b["vs"])} }}(s, gnd);')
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
        cir.append(f'.noise v(d) vg {rest[0]}')
    elif kind == 'tran':
        cir += [case.tolerances, f'.tran {rest[0]}']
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
    def load(value, nodes):
        """A load capacitor at each node: the edges then last many steps, so a run at a finer step gives the same waveform."""
        cir.extend(f'C{node} {node} 0 {value}' for node in nodes)
        msl.extend(f'let c{node} = Capacitor {{ c: {value} }}({node}, gnd);' for node in nodes)
    cards = model_card(base, 'nmos', 'hn') + model_card(base, 'pmos', 'hp')
    uses = ['use std::spice::passive::Capacitor;', 'use std::spice::mosfet::MosfetPolarity;', f'use std::spice::hisim::{BASE};']
    name = 'inverter_chain'
    cond = 'an inverter driving an inverter at 10 V (nmos and pmos, L = 2 um, W = 20 um and 40 um): a pulse at the input, 1e-12 F at each output'
    cir = [f'* {cond}', 'VDD supply 0 DC 10.0', 'VIN input 0 PULSE(0.0 10.0 2e-08 1e-08 1e-08 1e-07 1.0)']
    msl = ['let vdd = Source { dc: 10.0 }(supply, gnd);', 'let vin = VoltageSource(input, gnd) { waveform: pulse { v1: 0.0, v2: 10.0, td: 2e-08, tr: 1e-08, tf: 1e-08, pw: Some(1e-07), per: Some(1.0) } };']
    for nm, a, o in (('1', 'input', 'a'), ('2', 'a', 'z')):
        c, m = pair(nm, a, o); cir += c; msl += m
    load('1e-12', ('a', 'z'))
    cir += cards + [transient_options('1e-6', abstol='1e-10') + ' trtol=1', '.tran 5e-10 3e-07 0 2.5e-12', '.end']
    text = [f'//! Twin of `{name}.cir`: {cond}.', 'mod devices;', 'use devices::*;'] + uses + ['use std::spice::source::{VoltageSource, pulse};', '', f'module {camel(name)}() {{'] + [f'    signal {x}: Electrical;' for x in ('a', 'input', 'supply', 'z')] + [f'    {l}' for l in msl] + ['}']
    open(f'{OUT}/{name}.cir', 'w').write('\n'.join(cir) + '\n'); open(f'{OUT}/{name}.msl', 'w').write('\n'.join(text) + '\n')
    rows.append((name, cond, 'tran', ['v(a)', 'v(z)'], 'TRAN_VOLTAGE'))
    name = 'ring_oscillator'
    cond = 'a ring oscillator of three inverters at 10 V, started by a current pulse into the first node, 1e-12 F at each node'
    cir = [f'* {cond}', 'VDD supply 0 DC 10.0', 'I1 0 n1 PULSE(0.0 0.001 0.0 1e-09 1e-09 2e-08 1.0)']
    msl = ['let vdd = Source { dc: 10.0 }(supply, gnd);', 'let i1 = CurrentSource(gnd, n1) { waveform: pulse { v1: 0.0, v2: 0.001, td: 0.0, tr: 1e-09, tf: 1e-09, pw: Some(2e-08), per: Some(1.0) } };']
    for nm, a, o in (('1', 'n1', 'n2'), ('2', 'n2', 'n3'), ('3', 'n3', 'n1')):
        c, m = pair(nm, a, o); cir += c; msl += m
    load('1e-12', ('n1', 'n2', 'n3'))
    cir += cards + [transient_options('1e-9'), '.tran 5e-10 1e-07 0 2.5e-12', '.end']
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

# the bin choice among several cards, measured with ngspice-47 on the nmos card: hm.1 (lmin = 0, lmax = 3 um, vfbc = -1.0) and
# hm.2 (lmin = 3 um, lmax = 100 um, vfbc = -1.2), W = 50 um, vgs = vds = 5 V
BIN_SELECTION = {g: ('the choice among the cards hm.1, hm.2, ... of the one whose lmin-lmax, wmin-wmax holds the instance is made by '
                     'the netlist reader of ngspice-47, outside the device (src/spicelib/parser/inpgmod.c lines 309-320 list '
                     f'HiSIMHV{g} as binnable, inp2m.c line 84 calls INPgetModBin with the instance line), and a twin is one module '
                     f'with one set of params, so the selection has no twin. Measured in ngspice-47 with hm.1 (lmin = 0, lmax = 3 um, '
                     f'vfbc = -1.0) and hm.2 (lmin = 3 um, lmax = 100 um, vfbc = -1.2), W = 50 um, vgs = vds = 5 V: L = 2 um gives '
                     f'i(vd) = {a} A, that of hm.1 alone, and L = 5 um {b} A, that of hm.2 alone. The device itself only checks the '
                     f'instance against lmin-lmax, wmin-wmax (hsmhv{"" if g == 1 else "2"}set.c); the binned rows are the l, w, p '
                     'parameters of one card, and the range parameters are set in `instance_flags_op`')
                 for g, a, b in ((1, '-1.4477062657e-02', '-7.9289016987e-03'), (2, '-2.8465581851e-02', '-8.6576653270e-03'))}
REFUSED = [
    ('ic with junction areas, conqs 1, series resistances or self-heating, in a transient with uic', 'tran', 'ngspice starts such a transient from no state of the device (ledger HSM-8): the first load sets the voltage of the drain junction to 0 V whatever ic says (hsmhvld.c 447, hsmhv2ld.c 493) and the two non-quasi-static charges and the temperature rise (hsmhvld.c 456, hsmhv2ld.c 503) to 0, and the inner nodes start at their terminals, where the library starts from the operating point held at ic. Measured against ngspice\'s own transient from an operating point held at the same voltages: 651 times the bound with ad, as, pd, ps given, 1970 with conqs 1, 27.7 with corsrd 3 (nmos), 12 to 39 with coselfheat 1 and rth0 10. initial_conditions compares ic without the four'),
    ('well-proximity and stress parameters of the BSIM kind', 'dc', 'HiSIM_HV has no well-proximity effect: hsmhv{0}.c names no `sca`/`scb`/`scc`/`web`/`wec`; its stress is the STI/LOD model (`coisti`, sa, sb, sd, the *sti* parameters), which the rows `sti` and `binned_features` cover'),
    ('binned cards selected by geometry (lmin, lmax, wmin, wmax)', 'dc', '{1}'),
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
    qa_rows, qa_notes, qa_skipped = qa.write(GEN, sys.modules[__name__])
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
    by_reason = {}
    for twin, reason in qa_skipped:
        by_reason.setdefault(reason, []).append(twin)
    for reason, twins in by_reason.items():
        head += wrapped(f'QA points left out ({", ".join(twins)}): {reason}.')
    for name, reason in UNMOVABLE.items():
        if name in KNOWN:
            head += wrapped(f'`{name}` moves no compared quantity in any cell: {reason}.')
    head += wrapped(f'The substrate current i(vsub) of the substrate rows is 0 in ngspice-47 at every bias: {G}ld.c stamps the '
                    'substrate node only as a control of the drain and source resistances (the columns of the substrate in the '
                    'drain and source rows), with no row of its own, so the substrate draws no current; the cells compare it as the '
                    'check that the twin draws none, and each moves i(vd) with the substrate.')
    for twins, reason in qa.kept(GEN, names):
        head += wrapped(f'QA points kept whose test parameters move none of their quantities ({", ".join(twins)}): {reason}.')
    head += wrapped('Every other param some cell sets away from the QA card moves a compared quantity above its contract, in the nmos '
                    'and in the pmos cells, when put back (measured with ngspice-47, sm-f fix round 4, one param at a time). The params '
                    'whose terms are small on the QA card\'s device (the size, stress, temperature, tunnelling, junction and binning '
                    'terms) are held by the rows that give them a value and a bias where they act.')
    head += wrapped({1: 'One value lies outside the range ngspice checks, which warns and uses it as given (hsmhvset.c 1331): `scp22`, whose range is 0 to 0: 0.5 in the short_channel cells and 0.1 in the threshold_params cells.',
                     2: 'One value lies outside the range ngspice checks, which warns and uses it as given (hsmhv2set.c 1571): `gdl` 0.1 in drain_leakage_conductance, whose range ends at 2.2e-7, where it moves 0.04 of the bound.'}[GEN])
    head += wrapped('The initial conditions `ic` of instance_flags_op move no compared quantity: a `.op` ignores them. The case initial_conditions compares them.')
    head.append('')
    claims = Claims(f'hisim/hisim_hv{GEN}')
    for name, cond, analysis, q, c in rows:
        qs = ', '.join(f'"{x}"' for x in q)
        head += ['[[cell]]', f'condition = "{claims.condition(name, cond)}"', f'analysis = "{analysis}"', f'case = "{name}"', f'quantities = [{qs}]', f'contract = "{c}"', '']
    for cond, analysis, reason in REFUSED:
        head += ['[[cell]]', f'condition = "{cond}"', f'analysis = "{analysis}"', f'reason = "{reason.format("" if GEN == 1 else "2", BIN_SELECTION[GEN])}"', '']
    for cond, analysis, reason in qa_notes:
        head += ['[[cell]]', f'condition = "{cond}"', f'analysis = "{analysis}"', f'reason = "{reason}"', '']
    open(f'{OUT}/matrix.toml', 'w').write('\n'.join(head))
    twins = len({r[0] for r in rows})
    print(f'hisim_hv{GEN}: {len(rows)} cells, {twins} twins, {len(REFUSED) + len(qa_notes)} refusals; dropped card entries: {DROPPED}')
    from collections import Counter
    print(Counter(r[2] for r in rows))


if __name__ == '__main__':
    main()
