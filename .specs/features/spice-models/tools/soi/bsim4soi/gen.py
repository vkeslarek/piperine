"""Writes the parity matrix of Bsim4Soi (T135): crates/piperine-parity/tests/spice/soi/bsim4_soi/.

One table of cases; each case writes a `.cir` (ngspice) and a `.msl` (the twin) from the CMC QA card of
`~/Git/ngspice-47/tests/bsimsoi/{nmos,pmos}/parameters` plus the case's overrides, and one or more cells of
`matrix.toml`. Run: python3 gen.py (from this directory).
"""
import copy, os, re, sys, shutil

# ngspice's own tolerances (reltol 1e-3, abstol 1e-12, vntol 1e-6) leave a transient up to tens of times the bound from its own limit
# at the corners of a pulse: every transient deck solves each step to these
TRANSIENT_OPTIONS = '.options reltol=1e-6 abstol=1e-12 vntol=1e-9 trtol=1'
# an operating point, a sweep and the point a small-signal analysis stands on: ngspice's own tolerances leave a current up to 0.99 of the
# bound from the solution, and with its own iteration limits it would step the sources where Newton ends
POINT_OPTIONS = '.options reltol=1e-6 abstol=1e-15 vntol=1e-9 itl1=5000 itl2=500'
sys.path[:0] = [os.path.dirname(os.path.abspath(__file__)), os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'))]
from params import read
from card import card
from binned import binned_bases
from claims import Claims
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6))  # the repository root
NGSPICE = os.environ.get('NGSPICE_SOURCE', os.path.expanduser('~/Git/ngspice-47'))  # ngspice-47's source tree, read only

OUT = os.path.join(REPO, 'crates/piperine-parity/tests/spice/soi/bsim4_soi')
PARAMS = read()['Bsim4Soi']
BY_MSL = {p[0]: p for p in PARAMS}
NG_TO_MSL = {p[3]: p[0] for p in PARAMS if p[3]}
NG_TO_MSL['igbmod'] = 'igmod'
INSTANCE_ONLY = set('l w m nf sa sb sd ad as pd ps nrd nrs off bjtoff debug nrb nbc nseg pdbcp psbcp agbcp agbcp2 agbcpd aebcp vbsusr delvto'.split())
CARD = [(n, v) for n, v in card('nmos')]
L0, W0 = 0.04e-6, 0.2e-6

VARIANTS = {
    # module, extra .cir nodes after e, extra MSL nodes, flag, signals
    'floating': ('Bsim4Soi', '', '', '', []),
    'contact': ('Bsim4SoiBodyContact', ' p', ', p', '', ['p']),
    'node': ('Bsim4SoiBodyNode', ' p b', ', p, b', '', ['p', 'b']),
    'heating': ('Bsim4SoiSelfHeating', ' t', ', t', ' tnodeout', ['t']),
    'contact_heating': ('Bsim4SoiBodyContactSelfHeating', ' p t', ', p, t', ' tnodeout', ['p', 't']),
    'node_heating': ('Bsim4SoiBodyNodeSelfHeating', ' p b t', ', p, b, t', ' tnodeout', ['p', 'b', 't']),
}


def number(value):
    """A float literal both sides read the same."""
    x = float(value)
    return repr(x + 0.0 if x != 0.0 else 0.0)


class Case:
    """One twin: its circuit, card overrides and cells."""

    def __init__(self, name, condition, variant='floating', kind='direct', bias=None, analysis=None, overrides=None,
                 instance=None, cells=None, temp=None, l=L0, w=W0, ac=None, drop=(), ic=None, off=False, pmos=None,
                 polarities=('nmos', 'pmos')):
        self.turned = False
        self.point_options = POINT_OPTIONS
        self.name, self.condition, self.variant, self.kind = name, condition, variant, kind
        self.bias = dict(vd=0.0, vg=0.0, ve=0.0, vp=0.0, vs=0.0) | (bias or {})
        self.analysis = analysis
        self.overrides = overrides or {}
        self.instance = instance or {}
        self.cells = cells
        self.temp, self.l, self.w, self.ac, self.drop, self.ic, self.off = temp, l, w, ac, set(drop), ic, off
        self.polarities = polarities
        self.pmos = pmos or {}  # the values that replace the overrides on the pmos twin, where the C reads a signed quantity


CASES = []


def add(*args, **kwargs):
    CASES.append(Case(*args, **kwargs))


def turn(*names, words='', **changes):
    """The named cases again with the drain and the source of the device exchanged, so the same rig holds the mode the C reaches by
    swapping them: which side each current, charge, resistance and noise source lands on, and which side's params it reads.
    `changes` replace fields of the case and `words` say so, where the mode needs a rig of its own."""
    for name in names:
        case = copy.copy(next(c for c in CASES if c.name == name))
        case.name, case.turned = f'turned_{name}', True
        case.condition = f'{case.condition}; the drain and the source of the device exchanged, so the sources of the drain drive its source{words}'
        for field, value in changes.items():
            setattr(case, field, case.bias | value if field == 'bias' else value)
        CASES.append(case)


def dc(source, start, stop, step):
    return ('dc', source, start, stop, step)


DC_I = lambda *q: [(list(q), 'DC_CURRENT')]
AC_I = lambda *q: [(list(q), 'AC_MAGNITUDE')]
NOISE = [(['onoise', 'onoise_total'], 'NOISE')]

# ---------------------------------------------------------------- the MOS rows: id-vgs, id-vds, body biases
VG_SWEEP = dc('vg', 0.0, 1.2, 0.05)
VD_SWEEP = dc('vd', 0.0, 1.2, 0.05)
for vd, tag in ((0.05, 'low_vd'), (1.2, 'high_vd')):
    add(f'idvg_{tag}', f'id-vgs at vds = {vd} V, the body floating, the back gate at 0 V', bias=dict(vd=vd), analysis=VG_SWEEP, cells=DC_I('i(vd)'))
for vg in (0.4, 0.7, 1.0, 1.2):
    add(f'idvd_vg{int(vg*10):02d}', f'id-vds at vgs = {vg} V, the body floating', bias=dict(vg=vg), analysis=VD_SWEEP, cells=DC_I('i(vd)'))
for vp, ptag in ((0.0, 'zero'), (-0.3, 'reverse'), (0.2, 'forward')):
    for vd, tag in ((0.05, 'low_vd'), (1.2, 'high_vd')):
        # at vds = 0.05 V the body current is junction leakage under the contract floor (below 1e-12 A): the drain current alone
        quantities = ('i(vd)', 'i(vp)') if vd > 0.1 else ('i(vd)',)
        add(f'contact_idvg_{tag}_vbs_{ptag}', f'id-vgs at vds = {vd} V, the body tied to the contact at vbs = {vp} V (ideal contact, bodyMod 2)', variant='contact', bias=dict(vd=vd, vp=vp), analysis=VG_SWEEP, cells=DC_I(*quantities))
    for vg in (0.4, 0.7, 1.0, 1.2):
        add(f'contact_idvd_vg{int(vg*10):02d}_vbs_{ptag}', f'id-vds at vgs = {vg} V, the body tied to the contact at vbs = {vp} V', variant='contact', bias=dict(vg=vg, vp=vp), analysis=VD_SWEEP, cells=DC_I('i(vd)', 'i(vp)'))
# The CMC card's film (nch = 1e19, tsi = 90 nm) never depletes fully: vbs0t of b4soiset.c 2232-2241 is about -66 V, so soimod 3
# selects 0 and the full-depletion module (soimod 1, the back gate in DC) changes nothing. The thin-film card (nch = 1e17) puts
# vbs0t at about 0.13 V, between the default vbs0pd = 0 and vbs0fd = 0.5: the cells of full depletion run on it.
THIN = {'nch': 1e17}
# At vds = 1.2 V impact ionization lifts the floating body above vbs0, where soimod 1 is BSIMPD again: there the back gate is
# read through soimod 2, whose body is held at vbs0 (b4soild.c 2208-2224).
for ve, etag in ((-1.0, 'negative'), (1.0, 'positive')):
    for vd, tag, soimod in ((0.05, 'low_vd', 1), (1.2, 'high_vd', 2)):
        add(f'idvg_{tag}_back_gate_{etag}', f'soimod {soimod} on the thin-film card (nch = 1e17): id-vgs at vds = {vd} V, the body floating, the back gate at {ve} V', bias=dict(vd=vd, ve=ve), analysis=VG_SWEEP, overrides=THIN | {'soimod': soimod}, cells=DC_I('i(vd)'))
for vd, tag in ((0.05, 'low_vd'), (1.2, 'high_vd')):
    add(f'subthreshold_{tag}', f'subthreshold: id-vgs from -0.3 V to 0.5 V at vds = {vd} V', bias=dict(vd=vd), analysis=dc('vg', -0.3, 0.5, 0.02), cells=DC_I('i(vd)'))
for vg in (0.6, 1.0):
    add(f'reverse_vg{int(vg*10):02d}', f'reverse mode: vds from 0 to -1.2 V at vgs = {vg} V', bias=dict(vg=vg), analysis=dc('vd', 0.0, -1.2, -0.05), cells=DC_I('i(vd)', 'i(vs)'))
add('saturation_kink', 'the floating-body kink: id-vds to 1.6 V at vgs = 1.2 V (impact ionization charges the body)', bias=dict(vg=1.2), analysis=dc('vd', 0.0, 1.6, 0.05), cells=DC_I('i(vd)'))

# ---------------------------------------------------------------- soimod, fdmod
for soimod in (1, 2):
    add(f'soimod{soimod}_idvd', f'soimod {soimod}: id-vds at vgs = 1.0 V', bias=dict(vg=1.0), analysis=VD_SWEEP, overrides={'soimod': soimod}, cells=DC_I('i(vd)'))
    add(f'soimod{soimod}_idvg', f'soimod {soimod}: id-vgs at vds = 1.2 V', bias=dict(vd=1.2), analysis=VG_SWEEP, overrides={'soimod': soimod}, cells=DC_I('i(vd)'))
    # soimod 2 removes the body and its contact (b4soiset.c 2266-2270): i(vp) is 0, so the cell compares the drain at vgs = 0.7 V
    vg_contact, quantities = (0.7, ('i(vd)',)) if soimod == 2 else (1.0, ('i(vd)', 'i(vp)'))
    add(f'soimod{soimod}_contact_idvd', f'soimod {soimod}, the body contact at the source: id-vds at vgs = {vg_contact} V', variant='contact', bias=dict(vg=vg_contact), analysis=VD_SWEEP, overrides={'soimod': soimod}, cells=DC_I(*quantities))
FD_PARAMS = {'vbsa': 0.05, 'nofffd': 3.0, 'vofffd': -0.02, 'k1b': 0.9, 'k2b': 0.05, 'dk2b': 0.2, 'dvbd0': 0.1, 'dvbd1': 0.2, 'moinfd': 900.0}
# nsub sets the back-gate flat band vfbb (b4soild.c 1151-1162), read only by the full-depletion body of soimod 1-3 (Vesfb, 1584, 1741-2195)
add('soimod1_full_depletion_params', 'soimod 1 on the thin-film card with the full-depletion parameters (vbsa, nofffd = 3, vofffd, k1b, k2b, dk2b, dvbd0, dvbd1, moinfd) and nsub = 2e17: id-vgs from -0.3 V at vds = 0.05 V, the back gate at 1 V', bias=dict(vd=0.05, ve=1.0), analysis=dc('vg', -0.3, 1.2, 0.05), overrides=THIN | {'soimod': 1} | FD_PARAMS | {'nsub': 2e17}, cells=DC_I('i(vd)'))
# fdmod 1 adds vsce to vds in the dvbd0 term of Vbs0 (b4soild.c 1752-1758, 2177-2183): the card's dvbd0 = 0 leaves it out, so the
# fdmod 1 cells set dvbd0 = 0.3, dvbd1 = 0.2
add('soimod1_fdmod1', 'soimod 1 on the thin-film card, fdmod 1 (the improved dVbi with vsce, cdsbs, dvbd0): id-vgs at vds = 0.05 V, the back gate at 1 V', bias=dict(vd=0.05, ve=1.0), analysis=VG_SWEEP, overrides=THIN | {'soimod': 1, 'fdmod': 1, 'vsce': 0.3, 'cdsbs': 0.1, 'dvbd0': 0.3, 'dvbd1': 0.2}, cells=DC_I('i(vd)'))
# soimod 3 on the thin-film card (vbs0t about 0.13 V, b4soiset.c 2232-2260): each branch of the choice
add('soimod3_idvd', 'soimod 3 on the thin-film card, the default vbs0pd = 0 and vbs0fd = 0.5 V choosing 1: id-vds at vgs = 1.0 V', bias=dict(vg=1.0), analysis=VD_SWEEP, overrides=THIN | {'soimod': 3}, cells=DC_I('i(vd)'))
add('soimod3_idvg', 'soimod 3 on the thin-film card, vbs0fd = 0.1 V choosing 2 (ideal full depletion): id-vgs at vds = 1.2 V', bias=dict(vd=1.2), analysis=VG_SWEEP, overrides=THIN | {'soimod': 3, 'vbs0fd': 0.1}, cells=DC_I('i(vd)'))
add('soimod3_contact_idvd', 'soimod 3 on the thin-film card, vbs0pd = 0.2 V choosing 0, the body contact at the source: id-vds at vgs = 1.0 V', variant='contact', bias=dict(vg=1.0), analysis=VD_SWEEP, overrides=THIN | {'soimod': 3, 'vbs0pd': 0.2}, cells=DC_I('i(vd)', 'i(vp)'))
add('soimod3_fdmod1', 'soimod 3 on the thin-film card choosing 1, fdmod 1 (vsce, cdsbs, dvbd0): id-vgs at vds = 0.05 V, the back gate at -1 V', bias=dict(vd=0.05, ve=-1.0), analysis=VG_SWEEP, overrides=THIN | {'soimod': 3, 'fdmod': 1, 'vsce': 0.3, 'cdsbs': 0.02, 'dvbd0': 0.3, 'dvbd1': 0.2}, cells=DC_I('i(vd)'))
add('soimod3_thresholds', 'soimod 3 on the thin-film card choosing 2 by vbs0pd = -0.5 V and vbs0fd = 0.05 V: id-vds at vgs = 1.0 V', bias=dict(vg=1.0), analysis=VD_SWEEP, overrides=THIN | {'soimod': 3, 'vbs0pd': -0.5, 'vbs0fd': 0.05}, cells=DC_I('i(vd)'))

# ---------------------------------------------------------------- mobmod, rdsmod, process-derived against given
# mobmod 4 (b4soild.c 3262-3300): eu is the power of the ua term, which the card's ua = 2.25e-9 (a mobmod 1 value) keeps near 0, so the
# cell sets ua = 0.5; ucste and ud1 scale ucs and ud by T / tnom (3280-3281), 1 at 27 C, so the cell runs at 150 C. eu = 1.3 is off
# both defaults (1.67 nmos, 1.0 pmos, b4soiset.c 336).
for mobmod in (2, 3, 4):
    extra = {'eu': 1.3, 'ua': 0.5, 'ucs': 1.5, 'ucste': -0.5, 'ud': 0.05, 'ud1': 0.5} if mobmod == 4 else {}
    add(f'mobmod{mobmod}', f'mobmod {mobmod}: id-vgs at vds = 0.05 V' + (' (eu, ua, ucs, ucste, ud, ud1 set) at 150 C' if extra else ''), bias=dict(vd=0.05), analysis=VG_SWEEP, overrides={'mobmod': mobmod} | extra, temp=150.0 if extra else None, cells=DC_I('i(vd)'))
# rdsmod 1 puts gdtot = G / (1 + G Rd) with G = 1 / (rsh nrd) beside the channel (b4soild.c 6136-6200, b4soitemp.c 1652-1666): with the
# card's rsh = 0, G is 0 and the bias-dependent resistances move nothing. rsh = 100 makes G Rd about 1.
add('rdsmod1', 'rdsmod 1, the bias-dependent source and drain resistances (rsw = 200, rdw = 250, rswmin, rdwmin, the width exponent wr = 0.8) behind rsh = 100: id-vds at vgs = 1.2 V', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides={'rdsmod': 1, 'rsw': 200.0, 'rdw': 250.0, 'rswmin': 5.0, 'rdwmin': 6.0, 'wr': 0.8, 'rsh': 100.0}, cells=DC_I('i(vd)'))
add('process_derived', 'the threshold derived from the process (no k1, k2: gamma1, gamma2, vbx, vbm): id-vgs at vds = 0.05 V, vbs = -0.3 V', variant='contact', bias=dict(vd=0.05, vp=-0.3), analysis=VG_SWEEP, drop=('k1', 'k2'), overrides={'gamma1': 0.5, 'gamma2': 0.45, 'vbx': -1.0, 'vbm': -2.5}, cells=DC_I('i(vd)'))
# xt sets vbx only when vbx is not given (b4soitemp.c 1386-1393): a cell without vbx, xt = 50 nm
add('process_derived_xt', 'the threshold derived from the process with vbx from xt = 50 nm (no k1, k2, vbx: gamma1, gamma2, vbm, xt): id-vgs at vds = 0.05 V, vbs = -0.3 V', variant='contact', bias=dict(vd=0.05, vp=-0.3), analysis=VG_SWEEP, drop=('k1', 'k2'), overrides={'gamma1': 0.5, 'gamma2': 0.45, 'vbm': -2.5, 'xt': 5e-8}, cells=DC_I('i(vd)'))
add('given_threshold', 'the threshold given (vth0 = 0.35 V, vfb = -0.95 V): id-vgs at vds = 0.05 V, vbs = -0.3 V', variant='contact', bias=dict(vd=0.05, vp=-0.3), analysis=VG_SWEEP, overrides={'vth0': 0.35, 'vfb': -0.95}, cells=DC_I('i(vd)'))

# ---------------------------------------------------------------- gate current
# The CMC card's aigc = 1, aigsd = 0.43 (b4soiset.c 738-748 defaults, in the units of 7.46e11 * toxqm of b4soitemp.c 1340-1361) put
# the exponent of the channel tunnelling current of b4soild.c 5135-5160 near -1500: the current is MIN_EXPL. The gate cells take
# values of BSIM4's scale (aigc = aigsd = 0.008, bigc = bigsd = 0.0008, cigc = cigsd = 0.03) and a wide device (w = 10 um, gate to
# 2 V), so the tunnelling currents stand above the contract floor for both polarities (the pmos factor is 1.17e12 * toxqm).
IGC = {'aigc': 0.008, 'bigc': 0.0008, 'cigc': 0.03, 'aigsd': 0.008, 'bigsd': 0.0008, 'cigsd': 0.03}
GATE_SWEEP = dc('vg', 0.0, 2.0, 0.05)
W_GATE = 10e-6
for igbmod, igcmod in ((0, 0), (1, 0), (0, 1), (1, 1)):
    # dlcig defaults to lint (2e-9 on the card): 1e-8 moves the edge currents
    extra = {'dlcig': 1e-8} if (igbmod, igcmod) == (1, 1) else {}
    # with both off the gate carries no current at all: i(vg) is compared against that zero, which any selector left on breaks
    quantities = ('i(vg)', 'i(vd)')
    add(f'gate_current_igbmod{igbmod}_igcmod{igcmod}', f'the gate current with igbmod {igbmod}, igcmod {igcmod} (tunnelling values of the BSIM4 scale, w = 10 um): id-vgs at vds = 0.05 V, the gate and drain currents' + (' (dlcig set)' if extra else ''), bias=dict(vd=0.05), analysis=GATE_SWEEP, w=W_GATE, overrides={'igbmod': igbmod, 'igcmod': igcmod} | IGC | extra, cells=DC_I(*quantities))
# The agbcp2 current flows only with the gate below Vfb2 against the contact (b4soild.c 5564-5619) and its exponent is
# -bgbc2n toxqm (aigbcp2 + ...), -2330 aigbcp2 on the card: the default aigbcp2 = 0.043 leaves MIN_EXPL. aigbcp2 = 0.006 with
# agbcp2 = 1e-14 puts it at 1e-9 A to 1e-7 A from vgs = -1 V to -2 V. agbcpd widens the area of the gate-to-body tunnelling
# (b4soild.c 5384, 5486), read above the threshold. The capacitances agbcp, aebcp and the perimeters pdbcp, psbcp have their own
# cells (ac_body_contact_overlap, ac_capacitance_extras, body_contact_perimeters).
add('gate_body_contact_overlap', 'the gate-to-body-contact overlap current (agbcp2 = 1e-14 with aigbcp2 = 0.006, bigbcp2, cigbcp2) and the gate-to-body tunnelling area agbcpd: id-vgs from -2 V to 2 V at vds = 0.05 V, the gate and contact currents', variant='contact', bias=dict(vd=0.05), analysis=dc('vg', -2.0, 2.0, 0.05),
    overrides={'aigbcp2': 0.006, 'bigbcp2': 0.0006, 'cigbcp2': 0.002}, instance={'agbcp2': 1e-14, 'agbcpd': 1e-13}, cells=DC_I('i(vg)', 'i(vp)'))
add('ac_body_contact_overlap', 'the gate-to-body-contact overlap capacitances (agbcp = 4e-14, agbcp2 = 2e-14; b4soild.c 6471-6479): the admittances from the gate at vgs = vds = 0.6 V', variant='contact', bias=dict(vg=0.6, vd=0.6), analysis=('ac', 'dec 5 1e6 1e11'), ac='vg',
    instance={'agbcp': 4e-14, 'agbcp2': 2e-14}, cells=AC_I('i(vg)', 'i(vp)', 'i(vd)'))
# pdbcp and psbcp widen the drain and source diodes (wdiod, wdios of b4soitemp.c 259-262): the junctions forward, each its own side
add('body_contact_perimeters', 'the body-contact perimeters pdbcp = 1e-7, psbcp = 5e-8 (the junction widths): vbs from 0 to 0.8 V at vds = 0: body, drain and source currents', variant='contact', analysis=dc('vp', 0.0, 0.8, 0.02),
    instance={'pdbcp': 1e-7, 'psbcp': 5e-8}, cells=DC_I('i(vp)', 'i(vd)', 'i(vs)'))

# ---------------------------------------------------------------- GIDL, impact ionization
GIDL_SWEEP = dc('vg', -0.6, 0.4, 0.02)
# GIDL is agidl T1 exp(-bgidl / T1) with T1 = (vds - vgs - egidl) / (3 toxe) (b4soild.c 4131-4191): bgidl = 2.3e9 and egidl = 0.8
# leave it at 3e-14 A; bgidl = 1e9, egidl = 0.6 lift it to 1e-10 A
add('gidlmod0', 'gidlmod 0: GIDL by agidl, bgidl = 1e9, cgidl, egidl = 0.6, at vds = 1.2 V, the body tied to the source: drain and body currents', variant='contact', bias=dict(vd=1.2), analysis=GIDL_SWEEP,
    overrides={'agidl': 1e-9, 'bgidl': 1e9, 'cgidl': 0.4, 'egidl': 0.6}, cells=DC_I('i(vd)', 'i(vp)'))
add('gidlmod1', 'gidlmod 1: GIDL by its own parameters (rgidl, kgidl, fgidl) at vds = 1.2 V, the body tied to the source: drain and body currents', variant='contact', bias=dict(vd=1.2), analysis=GIDL_SWEEP,
    overrides={'gidlmod': 1, 'agidl': 1e-9, 'bgidl': 1e9, 'egidl': 0.6, 'rgidl': 0.8, 'kgidl': 0.1, 'fgidl': 0.2}, cells=DC_I('i(vd)', 'i(vp)'))
# GISL, the source side (b4soild.c 4065-4130 and 4193-4275), flows with -vds - rgisl vgd - egisl above 0: the gate below the source
# with the drain near it. In gidlmod 0 it is cut by the factor -vbs^3 / (cgisl - vbs^3), zero with the body at the source, so the
# body is held 0.4 V reverse. ngidl stands for egidl when egidl is not given (b4soiset.c 551-558), and egisl defaults to it
# (b4soiset.c 584-586): the gidlmod 0 cell gives ngidl alone. In gidlmod 1, cgidl and cgisl only switch the current off when
# negative (b4soild.c 4208-4212, 4288-4292): they are not set there. w = 10 um lifts the currents to 1e-9 A.
GISL_SWEEP = dc('vg', -1.6, 0.0, 0.04)
add('gisl_gidlmod0', 'gidlmod 0: GISL by agisl, bgisl, cgisl, egisl and GIDL with ngidl = 0.6 in place of egidl, w = 10 um, vds = 0.1 V, the body contact 0.4 V reverse: drain, source and body currents', variant='contact', bias=dict(vd=0.1, vp=-0.4), analysis=GISL_SWEEP, w=W_GATE,
    overrides={'agidl': 1e-9, 'bgidl': 1e9, 'cgidl': 0.4, 'ngidl': 0.6, 'agisl': 2e-9, 'bgisl': 1.2e9, 'cgisl': 0.3, 'egisl': 0.5}, cells=DC_I('i(vd)', 'i(vs)', 'i(vp)'))
add('gisl_gidlmod1', 'gidlmod 1: GISL by agisl, bgisl, egisl, rgisl, kgisl, fgisl beside GIDL, w = 10 um, vds = 0.1 V, the body contact 0.4 V reverse: drain, source and body currents', variant='contact', bias=dict(vd=0.1, vp=-0.4), analysis=GISL_SWEEP, w=W_GATE,
    overrides={'gidlmod': 1, 'agidl': 1e-9, 'bgidl': 1e9, 'egidl': 0.6, 'rgidl': 0.8, 'kgidl': 0.1, 'fgidl': 0.2, 'agisl': 2e-9, 'bgisl': 5e8, 'egisl': 0.4, 'rgisl': 0.9, 'kgisl': 0.3, 'fgisl': 0.05}, cells=DC_I('i(vd)', 'i(vs)', 'i(vp)'))
II_SWEEP = dc('vd', 0.0, 1.6, 0.05)
add('iiimod0', 'iiimod 0: impact ionization at vgs = 1.2 V, the body tied to the source: drain and body currents', variant='contact', bias=dict(vg=1.2), analysis=II_SWEEP, cells=DC_I('i(vd)', 'i(vp)'))
add('iiimod0_saturation', 'iiimod 0 with the saturation terms sii2 = 0.02 and siid = 0.02: impact ionization at vgs = 1.2 V, the body tied to the source: drain and body currents', variant='contact', bias=dict(vg=1.2), analysis=II_SWEEP, overrides={'sii2': 0.02, 'siid': 0.02}, cells=DC_I('i(vd)', 'i(vp)'))
# iiimod 1 adds the bipolar part Iiibjt = T0 Ic T1 T4 (b4soild.c 5887-5964): T0 = (cbjtii + ebjtii leff) / leff,
# T1 = vbci (1 + tvbci (T / tnom - 1)) - (vbs - vds), T4 = exp(-abjtii T1^(mbjtii - 1)). Ic is 0 with the body at the source, so the
# body is held 0.45 V forward; ebjtii = 20 makes ebjtii leff near cbjtii, abjtii = 0.5 puts T4 near 0.6, and the cell runs at 150 C,
# where tvbci acts. fbjtii is read by iiimod 0 alone (b4soild.c 5751-5756).
add('iiimod1', 'iiimod 1 at 150 C: impact ionization with the BJT part (ebjtii = 20, cbjtii, vbci, abjtii = 0.5, mbjtii, tvbci = 0.5), the body 0.45 V forward: drain and body currents', variant='contact', bias=dict(vg=1.2, vp=0.45), analysis=II_SWEEP, temp=150.0,
    overrides={'iiimod': 1, 'ebjtii': 20.0, 'cbjtii': 1e-6, 'vbci': 1.0, 'abjtii': 0.5, 'mbjtii': 0.5, 'tvbci': 0.5}, cells=DC_I('i(vd)', 'i(vp)'))
# iiimod 0 multiplies Ids + fbjtii Ic (b4soild.c 5751): Ic is the bipolar current of a forward body, small beside Ids above the
# threshold, so the gate is at 0 V, the body 0.7 V forward and alpha0 = 5e-7 lifts the impact ionization
add('iiimod0_bjt', 'iiimod 0 with the bipolar current in the impact ionization (fbjtii = 1, alpha0 = 5e-7) and an Early voltage near 60 V (vabjt = 20, aely = 1e9): vgs = 0 V, the body 0.7 V forward: drain and body currents', variant='contact', bias=dict(vg=0.0, vp=0.7), analysis=II_SWEEP,
    overrides={'fbjtii': 1.0, 'alpha0': 5e-7, 'vabjt': 20.0, 'aely': 1e9}, cells=DC_I('i(vd)', 'i(vp)'))
add('iiimod0_bjtoff', 'iiimod 0 with fbjtii = 1, alpha0 = 5e-7 and the bipolar current off (bjtoff = 1): vgs = 0 V, the body 0.7 V forward: drain and body currents', variant='contact', bias=dict(vg=0.0, vp=0.7), analysis=II_SWEEP,
    overrides={'fbjtii': 1.0, 'alpha0': 5e-7}, instance={'bjtoff': 1.0}, cells=DC_I('i(vd)', 'i(vp)'))

# ---------------------------------------------------------------- body junctions
JUNCTION_D = {'ndioded': 1.05, 'xdifd': 1.5, 'xrecd': 3.0, 'xtund': 26.0, 'ntund': 1.1, 'nrecf0d': 1.6, 'nrecr0d': 2.1, 'idbjt': 1.1e-6, 'iddif': 1.1e-4, 'idrec': 1.1e-2,
              'idtun': 5.5e-5, 'vrec0d': 1.1, 'vtun0d': 0.1, 'ahli': 2e-15, 'ln': 3e-6, 'vtun0': 0.05}
add('body_diode_forward', 'the body junctions forward: vbs from 0 to 0.8 V, drain and source at 0 V: body and drain currents', variant='contact', analysis=dc('vp', 0.0, 0.8, 0.02), cells=DC_I('i(vp)', 'i(vd)'))
add('body_diode_reverse', 'the body junctions reverse (recombination): vbs from 0 to -1.0 V: body and drain currents', variant='contact', analysis=dc('vp', 0.0, -1.0, -0.02), cells=DC_I('i(vp)', 'i(vd)'))
add('body_diode_asymmetric', 'the drain junction with its own parameters (idbjt, ahli, ln; the rest of the *d set is held by the hot and drain cells): vbs from -0.6 to 0.8 V at vds = 0.3 V: body and drain currents', variant='contact', bias=dict(vd=0.3), analysis=dc('vp', -0.6, 0.8, 0.02), overrides=JUNCTION_D, cells=DC_I('i(vp)', 'i(vd)'))
add('body_diode_asymmetric_hot', 'the drain junction with its own parameters at 150 C: body and drain currents', variant='contact', bias=dict(vd=0.3), analysis=dc('vp', -0.6, 0.6, 0.02), overrides=JUNCTION_D, temp=150.0, cells=DC_I('i(vp)', 'i(vd)'))
# The drain diode's own currents (b4soild.c 4406-4880: diffusion iddif, ndioded; recombination idrec, nrecf0d, nrecr0d, vrec0d;
# tunnelling idtun, ntund, vtun0d; their temperature exponents xdifd, xtund of b4soitemp.c 1222-1238) on a 10 um device, each set
# well off the source's value, vds = 0: forward at 27 C, reverse to 2 V at 27 C and at 150 C. xrecd scales the recombination with
# temperature: the asymmetric cell at 150 C holds it (xrecd = 3; the card's 2.6e-11 leaves exp(xrecd ...) at 1).
JUNCTION_D_OWN = {'ndioded': 1.2, 'xdifd': 2.0, 'xtund': 35.0, 'ntund': 2.0, 'nrecf0d': 2.0, 'nrecr0d': 3.0, 'iddif': 5e-4, 'idrec': 5e-2, 'idtun': 2.5e-4, 'vrec0d': 0.5, 'vtun0d': 0.3, 'vtun0': 0.6}
add('body_diode_drain_forward', 'the drain diode by its own parameters (iddif, ndioded, idrec, nrecf0d and the rest set well off the source values), w = 10 um: vbs from 0 to 0.8 V at vds = 0: drain and body currents', variant='contact', analysis=dc('vp', 0.0, 0.8, 0.02), overrides=JUNCTION_D_OWN, w=W_GATE, cells=DC_I('i(vd)', 'i(vp)'))
add('body_diode_drain_reverse', 'the drain diode by its own parameters, reverse (recombination nrecr0d, vrec0d, idrec; tunnelling ntund), w = 10 um: vbs from 0 to -2 V at vds = 0: drain and body currents', variant='contact', analysis=dc('vp', 0.0, -2.0, -0.05), overrides=JUNCTION_D_OWN, w=W_GATE, cells=DC_I('i(vd)', 'i(vp)'))
add('body_diode_drain_reverse_hot', 'the drain diode by its own parameters, reverse at 150 C (tunnelling idtun, ntund, vtun0d, xtund; diffusion xdifd), w = 10 um: vbs from 0 to -2 V at vds = 0: drain and body currents', variant='contact', analysis=dc('vp', 0.0, -2.0, -0.05), overrides=JUNCTION_D_OWN, w=W_GATE, temp=150.0, cells=DC_I('i(vd)', 'i(vp)'))
# ahlid divides the drain's bipolar currents by sqrt(1 + ahlid (exp(vbd / Vt) - 1)) (b4soild.c 4628-4690); idbjt = 1e-3 lifts the
# part of them that is a body current, (1 - arfabjt) Ibd3, beside the junction's own
add('body_diode_drain_injection', 'the high injection of the drain junction (ahlid = 1e-10, idbjt = 1e-3; isbjt = 2e-3 for the source), w = 10 um: vbs from 0 to 0.8 V at vds = 0: drain and body currents', variant='contact', analysis=dc('vp', 0.0, 0.8, 0.02), overrides={'ahlid': 1e-10, 'idbjt': 1e-3, 'isbjt': 2e-3}, w=W_GATE, cells=DC_I('i(vd)', 'i(vp)'))
# the drain sidewall capacitance with its own parameters (b4soitemp.c, the *d set of cjswg, mjswg, pbswg and their temperature
# coefficients; each defaults to the source's): a capacitance, so an AC cell from the drain, at 150 C where tcjswgd, tpbswgd act
JUNCTION_D_CV = {'cjswgd': 1.1e-10, 'mjswgd': 0.45, 'pbswgd': 0.75, 'tcjswgd': 3e-3, 'tpbswgd': 1.5e-3}
add('ac_junction_drain_hot', 'the drain sidewall junction capacitance with its own parameters (cjswgd, mjswgd, pbswgd, tcjswgd, tpbswgd) at 150 C, the body tied to the source: the admittances from the drain at vgs = 0, vds = 0.6 V', variant='contact', bias=dict(vd=0.6), analysis=('ac', 'dec 5 1e6 1e11'), ac='vd', overrides=JUNCTION_D_CV, temp=150.0, cells=AC_I('i(vd)', 'i(vp)'))

# the source's coefficients: driven from the body contact, both sidewalls carry the stimulus; the drain takes the source's values
add('ac_junction_source_hot', 'the sidewall junction capacitance temperature coefficients tcjswg = 3e-3, tpbswg = 1.5e-3 at 150 C: the admittances from the body contact at vgs = 0, vds = 0.6 V', variant='contact', bias=dict(vd=0.6), analysis=('ac', 'dec 5 1e6 1e11'), ac='vp', overrides={'tcjswg': 3e-3, 'tpbswg': 1.5e-3}, temp=150.0, cells=AC_I('i(vp)', 'i(vs)'))

# ---------------------------------------------------------------- body contact, body node, self-heating (DC)
# the body resistance drops a voltage only under a body current of microamperes: the junctions forward. rhalo > 0, else
# pParam->rbody is 0 (b4soitemp.c 1120-1127) and only rbsh counts.
add('contact_resistive_idvd', 'the body behind the body resistance (rbody = 50, rhalo = 1e9, frbody = 1.5, rbsh = 100, bodyMod 1): the junctions forward, vbs from 0 to 0.8 V at vgs = 1.0 V, vds = 0.1 V: drain and body currents', variant='contact', bias=dict(vg=1.0, vd=0.1), analysis=dc('vp', 0.0, 0.8, 0.02), overrides={'rbody': 50.0, 'rbsh': 100.0, 'rhalo': 1e9, 'frbody': 1.5}, cells=DC_I('i(vd)', 'i(vp)'))
add('contact_resistive_segments', 'the body contact with nseg = 2, nbc = 1: id-vgs at vds = 1.2 V', variant='contact', bias=dict(vd=1.2), analysis=VG_SWEEP, instance={'nseg': 2.0, 'nbc': 1.0}, cells=DC_I('i(vd)', 'i(vp)'))
add('body_node_idvd', 'six terminals, the body a node joined to the contact (rbody taken as 1 ohm), the contact at vbs = 0.3 V: id-vds at vgs = 1.0 V', variant='node', bias=dict(vg=1.0, vp=0.3), analysis=VD_SWEEP, cells=DC_I('i(vd)', 'i(vp)'))
add('body_node_resistive_idvg', 'six terminals, rbody = 200 with rhalo = 1e9: the junctions forward, vbs from 0 to 0.8 V at vgs = 0.6 V, vds = 0.1 V', variant='node', bias=dict(vg=0.6, vd=0.1), analysis=dc('vp', 0.0, 0.8, 0.02), overrides={'rbody': 200.0, 'rhalo': 1e9}, cells=[(['i(vd)', 'i(vp)'], 'DC_CURRENT')])
# the limits move no voltage or current: ngspice warns of each one exceeded, the library writes a record, and the test
# `the_bsim4_soi_writes_a_record_for_each_limit_ngspice_warns_of` holds the records to the warnings
add('safe_operating_area', 'the eleven limits of b4soisoachk.c, every reverse limit given, at vds = 1.5 V, vgs = 1.0 V, vbs = 0.5 V', variant='node', kind='op', bias=dict(vd=1.5, vg=1.0, vp=0.5, vb=0.5),
    overrides=dict(vgs_max=0.8, vgsr_max=0.9, vgd_max=0.3, vgdr_max=0.4, vgb_max=0.4, vgbr_max=0.3, vds_max=1.0, vbs_max=0.4, vbsr_max=0.3, vbd_max=0.5, vbdr_max=0.8), cells=DC_I('i(vd)'))
add('safe_operating_area_soimod2', 'soimod 2, whose body is no node of the device and stands at 0 V (b4soiset.c 2267-2270), the body terminal driven at 0.5 V: vgb_max = 0.7 V is exceeded by vgs = 1.0 V and vbs_max = 0.3 V is not', variant='node', kind='op',
    bias=dict(vd=1.0, vg=1.0, vb=0.5), overrides=dict(soimod=2, vgb_max=0.7, vbs_max=0.3), cells=DC_I('i(vd)'))
for case in CASES[-2:]:
    case.point_options = POINT_OPTIONS + '\n.options warn=1'
add('self_heating_idvd', 'self-heating (shmod 1, rth0, cth0, wth0): id-vds at vgs = 1.2 V', variant='heating', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides={'shmod': 1, 'wth0': 1e-7}, cells=DC_I('i(vd)'))
add('self_heating_contact_idvd', 'self-heating with the body contact: id-vds at vgs = 1.2 V', variant='contact_heating', bias=dict(vg=1.2), analysis=VD_SWEEP, overrides={'shmod': 1}, cells=DC_I('i(vd)', 'i(vp)'))
add('self_heating_node_idvd', 'self-heating with the body node, the contact at vbs = -0.2 V: id-vds at vgs = 1.2 V', variant='node_heating', bias=dict(vg=1.2, vp=-0.2), analysis=VD_SWEEP, overrides={'shmod': 1}, cells=DC_I('i(vd)', 'i(vp)'))
# at abstol 1e-15 ngspice ends four points of this sweep only by stepping its sources, which leaves 1e-12 S from every node to ground (cktop.c 643)
CASES[-1].point_options = POINT_OPTIONS.replace('abstol=1e-15', 'abstol=1e-13')

# ---------------------------------------------------------------- stress, pocket, mtrlmod
# The LOD exponents and wlod scale lku0, wku0, pku0 and lkvth0, wkvth0, pkvth0 (b4soitemp.c 1491-1505), 0 by default: each is set to a
# fifth at the cell's l and w. lodk2, lodeta0 are powers of that kvth0 (b4soitemp.c 1560-1566), so stk2, steta0 are lifted to move
# k2 and eta0 by 1e-2 and 1e-1. tku0 acts away from tnom (b4soitemp.c 1508-1509): the two-finger cell runs at 150 C.
STRESS = {'saref': 1.2e-6, 'sbref': 1.2e-6, 'wlod': 1e-7, 'ku0': 4e-8, 'kvsat': 0.2, 'kvth0': 2e-9, 'tku0': 1.0, 'llodku0': 1.0, 'wlodku0': 1.0, 'llodvth': 1.0, 'wlodvth': 1.0,
          'stk2': 1e-8, 'lodk2': 2.0, 'steta0': 1e-7, 'lodeta0': 2.0, 'lku0': 8e-9, 'wku0': 6e-8, 'pku0': 2.4e-15, 'lkvth0': 8e-9, 'wkvth0': 6e-8, 'pkvth0': 2.4e-15}
add('stress', 'stress: sa = sb = 0.5 um, sd = 0.3 um with the LOD parameters (the l, w, p scalings of ku0 and kvth0): id-vgs at vds = 1.2 V', bias=dict(vd=1.2), analysis=VG_SWEEP, overrides=STRESS, instance={'sa': 5e-7, 'sb': 5e-7, 'sd': 3e-7}, cells=DC_I('i(vd)'))
add('stress_fingers_hot', 'stress with two fingers (nf = 2, sa, sb, sd) at 150 C (tku0 = 1): id-vds at vgs = 1.0 V', bias=dict(vg=1.0), analysis=VD_SWEEP, overrides=STRESS, instance={'sa': 3e-7, 'sb': 6e-7, 'sd': 2e-7, 'nf': 2.0}, w=4e-7, temp=150.0, cells=DC_I('i(vd)'))
# The values put each term where it acts at l = 0.04 um: dvtp0 the size of leff, dvtp1 and pditsd of 1 / vds, pditsl of 1 / leff,
# fprout of Vgst2Vtm / sqrt(leff) (b4soild.c 1921-1937, 2903-2912, 3794-3806); minv = -1 moves mstar off 0.5 (b4soitemp.c 1090)
POCKET = {'dvtp0': 4e-8, 'dvtp1': 3.0, 'dvtp2': 0.01, 'dvtp3': 0.5, 'dvtp4': 0.05, 'minv': -1.0, 'pdits': 0.1, 'pditsl': 2e7, 'pditsd': 1.0, 'fprout': 1e4, 'k1w1': 1e-7, 'k1w2': 1e-7, 'lpeb': 1e-8}
add('pocket_idvg', 'the pocket implant (dvtp0-4, pdits, pditsl, pditsd, fprout, k1w1, k1w2, lpeb): id-vgs at vds = 1.2 V, vbs = -0.2 V', variant='contact', bias=dict(vd=1.2, vp=-0.2), analysis=VG_SWEEP, overrides={k: v for k, v in POCKET.items() if k != 'minv'}, cells=DC_I('i(vd)'))
add('pocket_idvd', 'the pocket implant with the moderate inversion minv: id-vds at vgs = 1.0 V', bias=dict(vg=1.0), analysis=VD_SWEEP, overrides=POCKET, cells=DC_I('i(vd)'))
# nlx stands for lpe0 when lpe0 is not given (b4soiset.c 517-522); the card gives lpe0
add('lateral_nonuniform_nlx', 'nlx = 1e-8 in place of lpe0 (not given): id-vgs at vds = 1.2 V', bias=dict(vd=1.2), analysis=VG_SWEEP, drop=('lpe0',), overrides={'nlx': 1e-8}, cells=DC_I('i(vd)'))
# mtrlmod 1 fixes epsrox at 3.9 (b4soitemp.c 104-108): epsrox is held by a mtrlmod 0 cell, oxide_permittivity
MTRL = {'mtrlmod': 1, 'eot': 2e-9, 'epsrsub': 11.9, 'ni0sub': 1.5e10, 'bg0sub': 1.17, 'tbgasub': 7.1e-4, 'tbgbsub': 300.0, 'phig': 4.1, 'easub': 4.1, 'epsrgate': 11.0}
# The charge centroid that turns eot into toxp (b4soitemp.c 1690-1915), read by the capmod 3 charge alone: AC cells. leffeot and
# weffeot are metres there (their defaults 1 and 10 remove every short-channel term), and vddeot is the gate voltage with its sign
# (default -1.5 for a pmos, b4soiset.c 104-105): the pmos twin negates it.
MTRL_EOT = {'leffeot': 1e-8, 'weffeot': 5e-9, 'vddeot': 1.2, 'tempeot': 400.0, 'ados': 1.1, 'bdos': 0.9}
add('mtrlmod1_idvg', 'mtrlmod 1 (eot and the material parameters): id-vgs at vds = 1.2 V', bias=dict(vd=1.2), analysis=VG_SWEEP, overrides=MTRL, cells=DC_I('i(vd)'))
# the band gap's temperature terms tbgasub, tbgbsub (b4soild.c 1128-1136) act away from 27 C
add('mtrlmod1_idvg_hot', 'mtrlmod 1 at 150 C (the band gap bg0sub, tbgasub, tbgbsub): id-vgs at vds = 1.2 V', bias=dict(vd=1.2), analysis=VG_SWEEP, overrides=MTRL, temp=150.0, cells=DC_I('i(vd)'))
add('oxide_permittivity', 'the gate oxide permittivity epsrox = 4.2 under mtrlmod 0 (the characteristic length litl, b4soitemp.c 1296-1298): id-vgs at vds = 1.2 V', bias=dict(vd=1.2), analysis=VG_SWEEP, overrides={'epsrox': 4.2}, cells=DC_I('i(vd)'))
# etsi replaces tsi in the film capacitance csi under mtrlmod 1 only (b4soiset.c 2219-2226), and csi enters the full-depletion body of
# soimod 1-3 only (b4soild.c 1727-1742): a soimod 1 cell on the thin-film card with mtrlmod 1
add('soimod1_mtrlmod1', 'soimod 1, fdmod 1 on the thin-film card with mtrlmod 1 and the film thickness etsi = 50 nm: id-vgs at vds = 0.05 V, the back gate at 1 V', bias=dict(vd=0.05, ve=1.0), analysis=VG_SWEEP, overrides=THIN | {'soimod': 1, 'fdmod': 1, 'vsce': 0.3, 'cdsbs': 0.1, 'dvbd0': 0.3, 'dvbd1': 0.2} | MTRL | {'etsi': 5e-8}, cells=DC_I('i(vd)'))
add('mtrlmod1_metal_gate', 'mtrlmod 1 with a metal gate (epsrgate = 0): id-vgs at vds = 0.05 V', bias=dict(vd=0.05), analysis=VG_SWEEP, overrides=MTRL | {'epsrgate': 0.0}, cells=DC_I('i(vd)'))

# ---------------------------------------------------------------- instance params, geometry grid
# ad, as, pd, ps size the junction capacitances only: the AC cells hold them (ac_capacitance_extras, ac_junction_params_moved)
add('instance_parasitics', 'the instance: m = 2, nf = 2, nrd, nrs with rsh = 20, delvto = 0.02: id-vds at vgs = 1.0 V', bias=dict(vg=1.0), analysis=VD_SWEEP, overrides={'rsh': 20.0},
    instance={'m': 2.0, 'nf': 2.0, 'nrd': 2.0, 'nrs': 1.5, 'delvto': 0.02}, w=4e-7, cells=DC_I('i(vd)'))
add('instance_flags_op', 'the operating point with off, debug = 1, nrb = 2, paramchk = 1 (none moves this current: the floating body reads no nrb, debug = 1 adds nodes, no value here is one paramchk changes) and the initial conditions ic (which a .op ignores on both sides)', kind='op', bias=dict(vd=1.0, vg=1.0),
    overrides={'paramchk': 1}, instance={'debug': 1.0, 'nrb': 2.0}, ic=(1.0, 1.0, 0.1, 0.0, 0.0), off=True, cells=[(['i(vd)'], 'DC_CURRENT')])
# l = 0.04 um, w = 0.2 um is the geometry of every other cell (idvg_high_vd is its id-vgs at vds = 1.2 V)
# SPM-17: the quantities ngspice reports (b4soiask.c 264-364), by value. The reported lets sit on the placed private module, so
# the twin reads them under `device`.
# The cells run m = 1e6 (b4soiask.c 264-364 multiplies every reported current, conductance, vth and vdsat by m, and the solve is
# m's alone): at m = 1 isub, ibs and ibd are 7e-12, 8e-12 and 3e-13 A, held by the floor of DC_CURRENT rather than its 1e-3.
REPORTED_CURRENTS = ['@m1[ids=device.ids]', '@m1[gm=device.gm]', '@m1[gds=device.gds]', '@m1[gmbs=device.gmbs]', '@m1[isub=device.isub]', '@m1[ibs=device.ibs]', '@m1[ibd=device.ibd]']
REPORTED_VOLTAGES = ['@m1[vth=device.vth]', '@m1[vdsat=device.vdsat]', '@m1[vbs=device.vbs]', '@m1[vgs=device.vgs]', '@m1[vds=device.vds]']
add('reported_op', 'the operating point at vgs = vds = 1.0 V, the body floating, m = 1e6: the quantities ngspice reports, by value', kind='op', bias=dict(vd=1.0, vg=1.0),
    instance={'m': 1e6}, cells=[(REPORTED_CURRENTS, 'DC_CURRENT'), (REPORTED_VOLTAGES, 'DC_VOLTAGE')])
# In reverse mode ngspice swaps ibs with ibd and vbs keeps the source as its reference (b4soild.c 4938-4944, b4soiask.c 264-292)
add('reported_op_reverse', 'the operating point in reverse mode, vgs = 1.0 V, vds = -1.0 V, the body floating, m = 1e6: the quantities ngspice reports, by value', kind='op', bias=dict(vd=-1.0, vg=1.0),
    instance={'m': 1e6}, cells=[(REPORTED_CURRENTS, 'DC_CURRENT'), (REPORTED_VOLTAGES, 'DC_VOLTAGE')])
# b4soild.c 506-530 with dcop.c 87 and 113: with vbsusr given, the values an operating point reports are those of the load
# ngspice makes after it at vbs = vbsusr (ledger B4SOI-4: the module's evaluation vbsusr_load, read under is_operating_point())
add('reported_op_vbsusr', 'the operating point at vgs = vds = 1.0 V, the body floating, vbsusr = 0.1 V, m = 1e6: the quantities ngspice reports, by value, those of its load at vbs = vbsusr after the solve', kind='op', bias=dict(vd=1.0, vg=1.0),
    instance={'vbsusr': 0.1, 'm': 1e6}, cells=[(REPORTED_CURRENTS, 'DC_CURRENT'), (REPORTED_VOLTAGES, 'DC_VOLTAGE')])
# the reported charges and capacitances are of one device whatever m is (b4soiask.c 85-126): w = 0.1 m and l = 1 um lift them to 1e-9 F
# and above the floor. Left out: igb, capbd and capbs, which ngspice writes nowhere (b4soiask.c 121-126, 307) and reports as 0,
# and qg, which it names (b4soi.c 73) and serves by no case; the library gives the three zeros and the gate charge.
REPORTED_CHARGES = [f'@m1[{n}=device.{n}]' for n in ('cgg', 'cgd', 'cgs', 'cbg', 'cbd', 'cbs', 'cdg', 'cdd', 'cds', 'qb', 'qd', 'qs')]
# (cbs passes through 0 near vgs = 1.0 V, vds = 0.1 V)
for vd, vg, tag, words in ((0.05, 0.8, 'linear', 'in the linear region'), (-0.5, 1.0, 'reverse', 'in reverse mode')):
    add(f'reported_charges_{tag}', f'the reported charges and capacitances {words}, vgs = {vg} V, vds = {vd} V, the body floating, w = 0.1 m, l = 1 um: the quantities ngspice reports, by value', kind='op', bias=dict(vd=vd, vg=vg), l=1e-6, w=0.1,
        cells=[(REPORTED_CHARGES, 'AC_MAGNITUDE')])
add('reported_gate_currents', 'the reported gate currents (igs, igd, igcs, igcd) with igcmod 1 and the tunnelling values of gate_current_igbmod1_igcmod1 at vgs = 1.5 V, vds = 0.3 V, w = 10 um, m = 1e6: the quantities ngspice reports, by value', kind='op', bias=dict(vd=0.3, vg=1.5), w=W_GATE,
    overrides={'igbmod': 1, 'igcmod': 1} | IGC, instance={'m': 1e6}, cells=[([f'@m1[{n}=device.{n}]' for n in ('igs', 'igd', 'igcs', 'igcd')], 'DC_CURRENT')])
for vd, vg, vp, name, words in ((1.2, -0.6, 0.0, 'igidl', 'the drain'), (-1.2, -1.8, -1.2, 'igidl', 'the drain (reverse mode: the source node)'), (0.1, -1.4, -0.4, 'igisl', 'the source')):
    tag = name + ('_reverse' if vd < 0.0 else '')
    add(f'reported_{tag}', f'the reported gate-induced leakage of {words}, {name}, with the values of gisl_gidlmod1 at vgs = {vg} V, vds = {vd} V, w = 10 um: the quantity ngspice reports, by value (of one device: b4soiask.c 292-297 do not scale it by m)', kind='op', variant='contact',
        bias=dict(vd=vd, vg=vg, vp=vp), w=W_GATE,
        overrides={'gidlmod': 1, 'agidl': 1e-9, 'bgidl': 1e9, 'egidl': 0.6, 'rgidl': 0.8, 'kgidl': 0.1, 'fgidl': 0.2, 'agisl': 2e-9, 'bgisl': 5e8, 'egisl': 0.4, 'rgisl': 0.9, 'kgisl': 0.3, 'fgisl': 0.05}, cells=[([f'@m1[{name}=device.{name}]'], 'DC_CURRENT')])
for l, w, tag in ((0.04e-6, 5e-6, 'short_wide'), (1e-6, 0.2e-6, 'long_narrow'), (1e-6, 5e-6, 'long_wide'), (0.1e-6, 1e-6, 'middle')):
    add(f'geometry_{tag}', f'geometry {tag.replace("_", " ")} (l = {l*1e6:g} um, w = {w*1e6:g} um): id-vgs at vds = 1.2 V', bias=dict(vd=1.2), analysis=VG_SWEEP, l=l, w=w, cells=DC_I('i(vd)'))
# The length and width reductions: each term ~1 nm at l = 0.1 um, w = 1 um.
LG, WG = 0.1e-6, 1e-6
def reduction(target, length_exponent, width_exponent, with_length=True, with_width=True):
    return target * (LG ** length_exponent if with_length else 1.0) * (WG ** width_exponent if with_width else 1.0)
REDUCTIONS = {'lln': 1.1, 'lwn': 0.9, 'wln': 1.1, 'wwn': 0.9,
              'll': reduction(1e-9, 1.1, 0, True, False), 'lw': reduction(1e-9, 0, 0.9, False, True), 'lwl': reduction(1e-9, 1.1, 0.9),
              'wl': reduction(2e-9, 1.1, 0, True, False), 'ww': reduction(2e-9, 0, 0.9, False, True), 'wwl': reduction(2e-9, 1.1, 0.9),
              'llc': reduction(1.5e-9, 1.1, 0, True, False), 'lwc': reduction(1.5e-9, 0, 0.9, False, True), 'lwlc': reduction(1.5e-9, 1.1, 0.9),
              'wlc': reduction(2.5e-9, 1.1, 0, True, False), 'wwc': reduction(2.5e-9, 0, 0.9, False, True), 'wwlc': reduction(2.5e-9, 1.1, 0.9)}
add('geometry_reductions', 'the length and width reductions (ll, lw, lwl, wl, ww, wwl, lln, lwn, wln, wwn): id-vgs at vds = 1.2 V, l = 0.1 um, w = 1 um', bias=dict(vd=1.2), analysis=VG_SWEEP, l=LG, w=WG, overrides=REDUCTIONS, cells=DC_I('i(vd)'))

# ---------------------------------------------------------------- temperature
for temp in (-50.0, 150.0):
    tag = 'cold' if temp < 0 else 'hot'
    add(f'temperature_{tag}_idvd', f'at {temp:g} C: id-vds at vgs = 1.0 V', bias=dict(vg=1.0), analysis=VD_SWEEP, temp=temp, cells=DC_I('i(vd)'))
    add(f'temperature_{tag}_idvg', f'at {temp:g} C: id-vgs at vds = 1.2 V', bias=dict(vd=1.2), analysis=VG_SWEEP, temp=temp, cells=DC_I('i(vd)'))
    add(f'temperature_{tag}_contact', f'at {temp:g} C, the body tied to the source: id-vds at vgs = 1.0 V', variant='contact', bias=dict(vg=1.0), analysis=VD_SWEEP, temp=temp, cells=DC_I('i(vd)', 'i(vp)'))
add('mobility_temperature', 'the temperature terms of the mobility (ua1, ub1, uc1) at 150 C, vbs = -0.4 V: id-vgs at vds = 0.05 V', variant='contact', bias=dict(vd=0.05, vp=-0.4), analysis=VG_SWEEP, overrides={'ua1': 1e-9, 'ub1': -1.5e-18, 'uc1': -4e-10}, temp=150.0, cells=DC_I('i(vd)'))
add('tnom50_at_27', 'tnom = 50 C run at 27 C: id-vds at vgs = 1.0 V', bias=dict(vg=1.0), analysis=VD_SWEEP, overrides={'tnom': 50.0}, cells=DC_I('i(vd)'))
add('tnom50_at_150', 'tnom = 50 C run at 150 C: id-vgs at vds = 1.2 V', bias=dict(vd=1.2), analysis=VG_SWEEP, overrides={'tnom': 50.0}, temp=150.0, cells=DC_I('i(vd)'))

# ---------------------------------------------------------------- AC: capacitances at five biases, capmod, xpart, vgstcvmod, networks
AC_GRID = ('ac', 'dec 5 1e6 1e11')
for capmod in (2, 3):
    for vg, vd in ((0.0, 0.0), (0.6, 0.0), (1.2, 0.0), (0.6, 1.2), (1.2, 1.2)):
        add(f'ac_capmod{capmod}_vg{int(vg*10):02d}_vd{int(vd*10):02d}', f'capmod {capmod}: the admittances from the gate at vgs = {vg} V, vds = {vd} V', bias=dict(vg=vg, vd=vd), analysis=AC_GRID, ac='vg', overrides={'capmod': capmod}, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)', 'i(ve)'))
    add(f'ac_capmod{capmod}_drain_driven', f'capmod {capmod}: the admittances from the drain at vgs = 1.2 V, vds = 0.6 V', bias=dict(vg=1.2, vd=0.6), analysis=AC_GRID, ac='vd', overrides={'capmod': capmod}, cells=AC_I('i(vd)', 'i(vg)', 'i(vs)'))
    add(f'ac_capmod{capmod}_back_gate_driven', f'capmod {capmod}: the admittances from the back gate at vgs = 0.6 V, vds = 0.6 V', bias=dict(vg=0.6, vd=0.6), analysis=AC_GRID, ac='ve', overrides={'capmod': capmod}, cells=AC_I('i(ve)', 'i(vd)', 'i(vg)'))
for xpart, tag in ((0.0, 'forty_sixty'), (0.5, 'fifty')):
    for capmod in (2, 3):
        add(f'ac_capmod{capmod}_xpart_{tag}', f'capmod {capmod}, xpart {xpart}: the admittances from the gate at vgs = vds = 1.2 V', bias=dict(vg=1.2, vd=1.2), analysis=AC_GRID, ac='vg', overrides={'capmod': capmod, 'xpart': xpart}, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
# acde is the exponent of the charge layer Tcen of capmod 3 in accumulation and depletion (b4soild.c 7900-7935): it moves the
# back-gate admittance of the inverted device
add('ac_capmod3_charge_layer', 'capmod 3 with acde = 0.5: the admittances from the gate at vgs = 1.2 V, vds = 0', bias=dict(vg=1.2), analysis=AC_GRID, ac='vg', overrides={'acde': 0.5}, cells=AC_I('i(vg)', 'i(ve)'))
# 3 takes the else branch of b4soild.c 6490-6561 with 2: the same law, held at a bias and values of its own
# vgstcvmod 0 squares the DC exponential and 1 raises it to 1/mstar (b4soild.c 6490, 6561): with minv = 0 mstar is 1/2 and the two are one
# answer, so the cell of 0 sets minv
for vgstcvmod, vgcv in ((0, 0.4), (2, 0.4), (3, 0.5)):
    extra = {0: {'minv': -0.3}, 2: {'minvcv': -5.0, 'voffcv': -0.1}, 3: {'minvcv': 3.0, 'voffcv': -0.03}}[vgstcvmod]
    add(f'ac_vgstcvmod{vgstcvmod}', f'vgstcvmod {vgstcvmod}' + ' (' + ', '.join(f'{name} = {value:g}' for name, value in extra.items()) + ')' + f': the admittances from the gate at vgs = {vgcv} V, vds = 0.6 V', bias=dict(vg=vgcv, vd=0.6), analysis=AC_GRID, ac='vg', overrides={'vgstcvmod': vgstcvmod} | extra, cells=AC_I('i(vg)', 'i(vd)', 'i(vs)'))
# The source and drain bottom to the substrate (csdmin with vsdfb, vsdth, asd; b4soild.c 9201-9313, b4soitemp.c 1593-1605) scale
# with the instance's as and ad, 0 by default, and the back-gate area aebcp (b4soild.c 7683) is a capacitance to the substrate:
# the cell sets as, ad and drives the back gate. cfrcoeff scales the source sidewall fringe csdesw ln(cfrcoeff (1 + tsi / tbox))
# (ps - w) (b4soitemp.c 1636-1646), 0 while ps is under w: the cell sets ps = 3 um. toxp, set here too, is overwritten by
# tox - dtoxcv (b4soitemp.c 1684-1687) and read by nothing. T10 = -type ves meets vsdfb below vsdth on the nmos and vsdth below
# vsdfb on the pmos with nsub > 0 (b4soild.c 9207-9256, b4soitemp.c 1597-1633): the pmos twin sets them in that order.
add('ac_capacitance_extras', 'capmod 3 with cgeo, csdmin, vsdfb, vsdth, asd, as = 4.5e-13, ad = 4e-13, ps = 3 um and the back-gate contact area aebcp = 5e-13, the sidewall fringe cfrcoeff (toxp set and overwritten): the admittances from the back gate at vgs = 0.6 V, vds = 0.6 V', bias=dict(vg=0.6, vd=0.6), analysis=AC_GRID, ac='ve',
    overrides={'cgeo': 1e-11, 'cfrcoeff': 1.2, 'csdmin': 5e-5, 'vsdfb': -0.8, 'vsdth': 0.3, 'toxp': 1.9e-9, 'asd': 0.4}, instance={'ad': 4e-13, 'as': 4.5e-13, 'ps': 3e-6, 'aebcp': 5e-13}, pmos={'vsdfb': 0.3, 'vsdth': -0.8}, cells=AC_I('i(ve)', 'i(vd)', 'i(vs)'))
# llc, lwc, lwlc, wlc, wwc, wwlc reduce dlc and dwc (b4soitemp.c 218-236), the charge model's length and width: an AC cell
add('ac_geometry_reductions', 'the charge length and width reductions (llc, lwc, lwlc, wlc, wwc, wwlc), l = 0.1 um, w = 1 um: the admittances from the gate at vgs = vds = 0.6 V', bias=dict(vg=0.6, vd=0.6), analysis=AC_GRID, ac='vg', l=LG, w=WG, overrides=REDUCTIONS, cells=AC_I('i(vg)', 'i(vd)'))
add('ac_vbsusr', 'vbsusr = 0.1 V in the small-signal analysis: the admittances from the gate at vgs = vds = 1.0 V', bias=dict(vg=1.0, vd=1.0), analysis=AC_GRID, ac='vg', instance={'vbsusr': 0.1}, cells=AC_I('i(vg)', 'i(vd)'))
add('ac_mtrlmod1', 'mtrlmod 1 with the oxide of the charge from eot (leffeot, weffeot, vddeot, tempeot, ados, bdos): the admittances from the gate at vgs = vds = 1.0 V', bias=dict(vg=1.0, vd=1.0), analysis=AC_GRID, ac='vg', overrides=MTRL | MTRL_EOT, pmos={'vddeot': -1.2}, cells=AC_I('i(vg)', 'i(vd)'))
# rshg = 10 gives a gate resistance of about 6 ohm, under the contract at 100 GHz; 5000 makes it about 3 kOhm
RG = {'rshg': 5000.0, 'ngcon': 2.0, 'xgw': 1e-8, 'xgl': 5e-9, 'xrcrg1': 2.0, 'xrcrg2': 20.0}
# rgatemod 0 has no gate resistance (the set is accepted and read by nothing); xrcrg1, xrcrg2 enter at rgatemod 2 and 3 only
# (b4soild.c 6066-6080)
RG_NAMES = {0: 'the gate set accepted, no gate resistance', 1: 'rshg, ngcon, xgw, xgl', 2: 'rshg, ngcon, xgw, xgl, xrcrg1, xrcrg2', 3: 'rshg, ngcon, xgw, xgl, xrcrg1, xrcrg2'}
for rgatemod in (0, 1, 2, 3):
    add(f'ac_rgatemod{rgatemod}', f'rgatemod {rgatemod} ({RG_NAMES[rgatemod]}): the admittances from the gate at vgs = vds = 1.0 V', bias=dict(vg=1.0, vd=1.0), analysis=AC_GRID, ac='vg', overrides={'rgatemod': rgatemod} | RG, cells=AC_I('i(vg)', 'i(vd)'))
# The body network of rbodymod 1 (b4soitemp.c 1989-1998, b4soild.c 10552-10563): grbdb = gbmin + 1 / rbdb joins the drain
# junction's node to the body, grbsb the source's. At the default 50 ohm both junctions sit on the body and the network moves
# nothing; 1e7 and 2e7 ohm put each junction behind its own resistor, and gbmin = 2e-8 is a fifth of 1 / rbdb. Driven from the
# body contact, both junction branches carry the stimulus. No DC cell: a sweep of the body converges in ngspice only by gmin and
# source stepping, and at a fixed body ngspice's i(vp) carries a current the network does not have (ledger B4SOI-2).
RB = {'rbodymod': 1, 'rbdb': 1e7, 'rbsb': 2e7, 'gbmin': 2e-8}
add('ac_rbodymod1', 'rbodymod 1 (rbdb = 1e7, rbsb = 2e7, gbmin = 2e-8), the body tied to the contact at the source: the admittances from the body contact at vgs = 1.0 V, vds = 0.6 V', variant='contact', bias=dict(vg=1.0, vd=0.6), analysis=AC_GRID, ac='vp', overrides=RB, cells=AC_I('i(vp)', 'i(vd)', 'i(vs)'))
# reversed (vds < 0) the mode's drain junction is the source's own: its current stays on the source-side node (b4soild.c 1493-1494,
# 10112-10113). At vds = -0.6 V ngspice finds the operating point by its transient fallback alone, so the cell runs at -0.3 V
add('ac_rbodymod1_reverse', 'rbodymod 1 (rbdb = 1e7, rbsb = 2e7, gbmin = 2e-8) in reverse mode, the body tied to the contact at the source: the admittances from the body contact at vgs = 1.0 V, vds = -0.3 V: the resistances and the junction charges on the two side nodes (which junction current is on which node is held by reading b4soild.c 9736-9742, 10333-10337, not by this cell: they move it by 0.16 of the bound)', variant='contact', bias=dict(vg=1.0, vd=-0.3), analysis=AC_GRID, ac='vp', overrides=RB, cells=AC_I('i(vp)', 'i(vd)', 'i(vs)'))
add('ac_body_contact', 'the ideal body contact: the admittances from the gate at vgs = vds = 1.0 V', variant='contact', bias=dict(vg=1.0, vd=1.0), analysis=AC_GRID, ac='vg', cells=AC_I('i(vg)', 'i(vd)', 'i(vp)'))
add('ac_body_contact_resistive', 'the body behind rbsh = 1e5: the admittances from the gate at vgs = vds = 1.0 V', variant='contact', bias=dict(vg=1.0, vd=1.0), analysis=AC_GRID, ac='vg', overrides={'rbsh': 1e5}, cells=AC_I('i(vg)', 'i(vd)', 'i(vp)'))
add('ac_body_node', 'the body node behind rbody = 1e5 (rhalo = 1e13) and rbsh = 2e5: the admittances from the body contact at vgs = vds = 1.0 V', variant='node', bias=dict(vg=1.0, vd=1.0), analysis=AC_GRID, ac='vp', overrides={'rbody': 1e5, 'rhalo': 1e13, 'rbsh': 2e5}, cells=AC_I('i(vp)', 'i(vd)'))
# nrb rbsh is the outer body resistance (b4soitemp.c 173-174), read by the body-contact current (b4soild.c 6020-6029)
add('ac_body_node_squares', 'nrb = 3 squares of rbsh = 2e5 between the body node and the contact (rbody = 1e5, rhalo = 1e13): the admittances from the body contact at vgs = vds = 1.0 V', variant='node', bias=dict(vg=1.0, vd=1.0), analysis=AC_GRID, ac='vp', overrides={'rbody': 1e5, 'rhalo': 1e13, 'rbsh': 2e5}, instance={'nrb': 3.0}, cells=AC_I('i(vp)', 'i(vd)'))
# paramchk 1 lets b4soicheck.c change values: 534-541 set a2 above 1 to 1 (and a1 to 0, which a2 = 1 hides), 575-589 zero a negative cgdo, cgso or cgeo
add('ac_paramchk_overlaps', 'paramchk 1 zeroing the negative overlaps cgdo = -2e-10, cgso = -1e-10, cgeo = -1e-10: the admittances from the gate at vgs = vds = 1.0 V', variant='contact', bias=dict(vg=1.0, vd=1.0), analysis=AC_GRID, ac='vg', overrides={'paramchk': 1, 'cgdo': -2e-10, 'cgso': -1e-10, 'cgeo': -1e-10}, cells=AC_I('i(vg)', 'i(vd)'))
add('paramchk_saturation', 'paramchk 1 clamping a2 = 1.2 to 1: id-vds at vgs = 1.0 V', bias=dict(vg=1.0), analysis=VD_SWEEP, overrides={'paramchk': 1, 'a2': 1.2}, cells=DC_I('i(vd)'))
add('paramchk_saturation_low', 'paramchk 1 raising a2 = 0.001 to 0.01: id-vds at vgs = 1.0 V', bias=dict(vg=1.0), analysis=VD_SWEEP, overrides={'paramchk': 1, 'a2': 0.001}, cells=DC_I('i(vd)'))
add('ac_self_heating', 'self-heating: the admittances from the drain at vgs = 1.2 V, vds = 1.0 V (the thermal pole)', variant='heating', bias=dict(vg=1.2, vd=1.0), analysis=('ac', 'dec 5 1e3 1e10'), ac='vd', overrides={'shmod': 1}, cells=AC_I('i(vd)'))
for soimod in (1, 2):
    # soimod 2 removes the body, and with it the back-gate coupling: i(ve) is 0
    quantities = ('i(vg)', 'i(vd)') if soimod == 2 else ('i(vg)', 'i(vd)', 'i(ve)')
    add(f'ac_soimod{soimod}', f'soimod {soimod}: the admittances from the gate at vgs = vds = 1.0 V', bias=dict(vg=1.0, vd=1.0), analysis=AC_GRID, ac='vg', overrides={'soimod': soimod}, cells=AC_I(*quantities))
add('ac_soimod3', 'soimod 3 on the thin-film card choosing 1: the admittances from the gate at vgs = vds = 1.0 V', bias=dict(vg=1.0, vd=1.0), analysis=AC_GRID, ac='vg', overrides=THIN | {'soimod': 3}, cells=AC_I('i(vg)', 'i(vd)', 'i(ve)'))
for temp in (-50.0, 150.0):
    add(f'ac_temperature_{"cold" if temp < 0 else "hot"}', f'at {temp:g} C: the admittances from the gate at vgs = vds = 1.0 V', bias=dict(vg=1.0, vd=1.0), analysis=AC_GRID, ac='vg', temp=temp, cells=AC_I('i(vg)', 'i(vd)'))

# ---------------------------------------------------------------- noise per selector
NOISE_GRID = ('noise', 'dec 5 1e3 1e9')
NOISE_CASES = [
    ('tnoimod0', 'tnoimod 0 (ntnoi = 0.9), fnoimod 0', {'tnoimod': 0, 'ntnoi': 0.9}),
    # tnoia, tnoib enter as 1 + (Vgsteff / (esat Leff))^2 tnoia Leff (b4soinoi.c 207-216): at l = 0.04 um a value near the default 1.5
    # moves nothing, so the cell sets them on the scale of 1 / Leff
    ('tnoimod1', 'tnoimod 1 (tnoia = 2e7, tnoib = 5e7, rnoia, rnoib)', {'tnoimod': 1, 'tnoia': 2e7, 'tnoib': 5e7, 'rnoia': 0.6, 'rnoib': 0.35}),
    ('tnoimod2', 'tnoimod 2', {}),
    ('fnoimod1', 'fnoimod 1 (noia, noib, noic, noif, em = 1e6)', {'fnoimod': 1, 'noia': 5e41, 'noib': 2e26, 'noic': 9e9, 'em': 1e6, 'noif': 1.1}),
    ('fnoimod0_bf', 'fnoimod 0 with bf = 1.8 and w0flk', {'bf': 1.8}),
    ('fnoimod0_no_w0flk', 'fnoimod 0 with w0flk = 0 (the plain kf form)', {'w0flk': 0.0}),
    ('networks', 'the noise of rd, rs (rsh = 50, nrd = nrs = 2) and rg (rgatemod 1, rshg = 1000)', {'rgatemod': 1, 'rshg': 1000.0, 'rsh': 50.0}),
    ('hot', 'at 150 C', {}),
]
for tag, desc, ov in NOISE_CASES:
    instance = {'nrd': 2.0, 'nrs': 2.0} if tag == 'networks' else {}
    add(f'noise_{tag}', f'the output noise at the drain behind 1 kOhm, {desc}, vgs = 0.8 V', kind='noise', bias=dict(vg=0.8, vd=1.0), analysis=NOISE_GRID, overrides=ov, instance=instance, temp=150.0 if tag == 'hot' else None, cells=NOISE)
# the body resistance is frbody rbody rhalo / (2 rbody + rhalo leff) weff / nseg / nf + rbsh (b4soitemp.c 1120-1127, 173): with
# rhalo = 0 it is rbsh alone, and 100 ohm puts its noise under the bound. rbody = 1e5 and rhalo = 1e13 make the first term about
# 1e5 ohm, rbsh = 3e5 the second
add('noise_body_contact_resistive', 'the output noise with the body behind rbody = 1e5, rhalo = 1e13, rbsh = 3e5 (the rbody source of b4soinoi.c 308-314), vgs = 0.8 V', kind='noise', variant='contact', bias=dict(vg=0.8, vd=1.0), analysis=NOISE_GRID, overrides={'rbody': 1e5, 'rbsh': 3e5, 'rhalo': 1e13}, cells=NOISE)
# the thermal noise of rbdb and rbsb (b4soinoi.c 288-298) reaches the drain through the junction capacitances, above 1e9 Hz on a
# wide device; that of rbsb needs the inner source off the ground (rsh nrs = 400 ohm)
add('noise_rbodymod1', 'the output noise of the body network (rbodymod 1, rbdb = 1e3, rbsb = 3e3) to 1e11 Hz, w = 10 um, the source behind rsh nrs = 400 ohm, vgs = 0.8 V', kind='noise', variant='contact', bias=dict(vg=0.8, vd=1.0), analysis=('noise', 'dec 5 1e3 1e11'), w=1e-5, overrides={'rbodymod': 1, 'rbdb': 1e3, 'rbsb': 3e3, 'rsh': 200.0}, instance={'nrs': 2.0}, cells=NOISE)
add('noise_self_heating', 'the output noise under self-heating, vgs = 0.8 V', kind='noise', variant='heating', bias=dict(vg=0.8, vd=1.0), analysis=NOISE_GRID, overrides={'shmod': 1}, cells=NOISE)
add('noise_vbsusr', 'the output noise with vbsusr = 0.1 V (ngspice evaluates the small-signal load of the noise analysis at it, noisean.c 217, b4soild.c 506-517), vgs = 0.8 V', kind='noise', bias=dict(vg=0.8, vd=1.0), analysis=NOISE_GRID, instance={'vbsusr': 0.1}, cells=NOISE)
add('noise_gate_current', 'the shot noise of the gate currents (igs, igd, igb) at vgs = 1.4 V', kind='noise', bias=dict(vg=1.4, vd=1.0), analysis=NOISE_GRID, cells=NOISE)

# ---------------------------------------------------------------- transient: self-heating step
# the p-channel device has no self-heating transient in ngspice (ledger B4SOI-6, the reason cell below)
add('transient_self_heating', 'self-heating in a transient: the gate steps to 1.2 V, the drain behind 10 kOhm heats over rth0 cth0 (cth0 = 2e-6)', kind='tran_step', variant='heating', bias=dict(vd=1.2), analysis=('tran', '2n 1u 0 0.1n'), overrides={'shmod': 1, 'cth0': 2e-6}, polarities=('nmos',), cells=[(['v(d)'], 'TRAN_VOLTAGE')])
add('transient_floating_body', 'the floating body in a transient: the gate steps to 1.2 V, the drain behind 10 kOhm', kind='tran_step', bias=dict(vd=1.2), analysis=('tran', '2n 1u 0 0.1n'), cells=[(['v(d)'], 'TRAN_VOLTAGE')])
add('transient_no_charges', 'debug = -1, which leaves every charge out of the load (b4soild.c 1593, 9451), the floating body in a transient: the gate steps to 1.2 V, the drain behind 10 kOhm', kind='tran_step', bias=dict(vd=1.2), analysis=('tran', '2n 1u 0 0.1n'), instance={'debug': -1.0}, cells=[(['v(d)'], 'TRAN_VOLTAGE')])
# b4soild.c 545-575 and 9797-9815: with vbsusr given, the first step integrates from the charges of a load at vbs = vbsusr
# (ledger B4SOI-3: the module's evaluation vbsusr_load, its charges the ddt arguments at the operating point)
add('transient_floating_body_vbsusr', 'the floating body in a transient with vbsusr = 0.1 V: the first step starts from the charges at vbs = vbsusr; the gate steps to 1.2 V, the drain behind 10 kOhm', kind='tran_step', bias=dict(vd=1.2), analysis=('tran', '2n 1u 0 0.1n'), instance={'vbsusr': 0.1}, cells=[(['v(d)'], 'TRAN_VOLTAGE')])

# ---------------------------------------------------------------- the card's values that equal the defaults, moved
add('gate_current_tunnelling_params', 'the gate tunnelling parameters moved from the card (ebg, vevb, vgb1 = 10), w = 10 um: id-vgs at vds = 0.05 V, the gate and drain currents', bias=dict(vd=0.05), analysis=GATE_SWEEP, w=W_GATE,
    overrides={'ebg': 1.15, 'vevb': 0.08, 'vgb1': 10.0}, cells=DC_I('i(vg)', 'i(vd)'))
# kb1 scales the back-gate charge (b4soild.c 7680, 8856) and noff the charge's Vgsteff (6484): charge only, so they sit here
add('ac_charge_params', 'the charge parameters moved from the card (dtoxcv, clc, cle, dlcb, fbody, dlbg, kb1, noff): the admittances from the gate at vgs = 0.6 V, vds = 0.6 V', bias=dict(vg=0.6, vd=0.6), analysis=AC_GRID, ac='vg',
    overrides={'dtoxcv': 1e-10, 'clc': 2e-8, 'cle': 0.6, 'dlcb': 1e-9, 'fbody': 0.9, 'dlbg': 1e-9, 'kb1': 1.3, 'noff': 1.5}, cells=AC_I('i(vg)', 'i(vd)', 'i(ve)'))
add('ac_junction_grading', 'the sidewall junction grading moved (mjswg = 0.45): the admittances from the drain at vgs = 0 V, vds = 0.6 V', bias=dict(vg=0.0, vd=0.6), analysis=AC_GRID, ac='vd', overrides={'mjswg': 0.45}, cells=AC_I('i(vd)', 'i(vg)'))
# dwbc narrows weff by nbc dwbc (b4soitemp.c 248-250); nbc is 0 by default, so the cell sets nbc = 1
add('contact_width_offset', 'the body-contact width offset dwbc = 2e-8 on one contact (nbc = 1): id-vgs at vds = 1.2 V', variant='contact', bias=dict(vd=1.2), analysis=VG_SWEEP, overrides={'dwbc': 2e-8}, instance={'nbc': 1.0}, cells=DC_I('i(vd)', 'i(vp)'))
# ldif0 scales the diffusion current of the diffusion capacitance only (Iendif, b4soild.c 4693-4700; lratiodif of b4soitemp.c 1679):
# an AC cell with the body forward. With the card's ndif = -1 the term is about 0.02; ndif = 1 makes it about 40.
add('body_diode_forward_ldif0', 'the body junctions 0.6 V forward with ldif0 = 0.8 and ndif = 1 (the diffusion capacitance): the admittances from the body contact at vgs = vds = 0', variant='contact', bias=dict(vp=0.6), analysis=AC_GRID, ac='vp', overrides={'ldif0': 0.8, 'ndif': 1.0}, cells=AC_I('i(vp)', 'i(vd)'))

# dvt1w is the exponent of the dvt0w term and dvt2w its body bias (b4soild.c 1846-1870, 2397-2417): with the card's dvt1w = 0 the
# term is a constant, so the cell sets the three together
add('threshold_params_moved', 'the threshold and subthreshold parameters moved from the card (cdsc, cdscb, cdscd, cit, nfactor, dvt0, dvt1, dvt0w, dvt1w, dvt2w, k3b, etab, toxm): id-vgs from -0.3 V at vds = 1.2 V, vbs = -0.2 V', variant='contact', bias=dict(vd=1.2, vp=-0.2), analysis=dc('vg', -0.3, 1.2, 0.05),
    overrides={'cdsc': 2.6e-4, 'cdscb': -1e-4, 'cdscd': 1e-4, 'cit': 1e-5, 'nfactor': 1.1, 'dvt0': 2.3, 'dvt1': 0.55, 'dvt0w': 1.0, 'dvt1w': 5.3e6, 'dvt2w': -0.3, 'k3b': 0.1, 'etab': -0.06, 'toxm': 1.9e-9}, cells=DC_I('i(vd)', 'i(vp)'))
# ags, b0, b1, keta, ketas are terms of Abulk, which the card's a0 = 0 pins at 1 (b4soild.c 3003-3031): the cell sets a0 = 5
add('output_params_moved', 'the output parameters moved from the card (a0, ags, a1, delta, pclm, pdiblc1, dwg, dwb, b0, b1, keta, ketas, ua): id-vds at vgs = 1.0 V, vbs = -0.2 V', variant='contact', bias=dict(vg=1.0, vp=-0.2), analysis=VD_SWEEP,
    overrides={'a0': 5.0, 'ags': 1.0, 'a1': 0.05, 'delta': 0.012, 'pclm': 1.4, 'pdiblc1': 0.6, 'dwg': 1e-9, 'dwb': 1e-8, 'b0': 2e-7, 'b1': 1e-7, 'keta': 0.1, 'ketas': 0.1, 'ua': 2.4e-9}, cells=DC_I('i(vd)', 'i(vp)'))
add('body_diode_params_moved', 'the body junction parameter moved from the card (ndiode): vbs from 0 to 0.8 V: body and drain currents', variant='contact', analysis=dc('vp', 0.0, 0.8, 0.02), overrides={'ndiode': 1.05}, cells=DC_I('i(vp)', 'i(vd)'))
add('ac_junction_params_moved', 'the sidewall junction capacitance moved (pbswg, cjswg) with the drain perimeter pd = 2 um: the admittances from the drain at vgs = 0 V, vds = 0.6 V', bias=dict(vg=0.0, vd=0.6), analysis=AC_GRID, ac='vd', overrides={'pbswg': 0.75, 'cjswg': 1.1e-10}, instance={'pd': 2e-6}, cells=AC_I('i(vd)', 'i(vg)'))
add('gate_current_params_moved', 'the gate current parameters moved from the card (alphagb1, betagb1, nigc, pigcd, poxedge, ntox, toxqm) with the tunnelling values of the BSIM4 scale, w = 10 um: id-vgs at vds = 0.3 V, the gate and drain currents', bias=dict(vd=0.3), analysis=GATE_SWEEP, w=W_GATE,
    overrides=IGC | {'alphagb1': 0.37, 'betagb1': 0.035, 'nigc': 1.5, 'pigcd': 1.1, 'poxedge': 1.1, 'ntox': 1.5, 'toxqm': 1.95e-9}, cells=DC_I('i(vg)', 'i(vd)'))
# nsd is read by the flat band vfbsd of the edge tunnelling under mtrlmod 1 alone (b4soitemp.c 1300-1328), where Vt ln(nsd / ni) is
# cut at half the gap: nsd = 1e18 stays under it
add('mtrlmod1_gate_current', 'mtrlmod 1 with the gate current and nsd = 1e18, w = 10 um: id-vgs at vds = 0.3 V, the gate and drain currents', bias=dict(vd=0.3), analysis=GATE_SWEEP, w=W_GATE, overrides=MTRL | IGC | {'nsd': 1e18}, cells=DC_I('i(vg)', 'i(vd)'))
# The gate-to-body current in accumulation (vecb, vgb2, alphagb2, betagb2; b4soild.c 5420-5500) flows for vgb below the flat band only
add('gate_body_accumulation', 'the gate-to-body current in accumulation (vecb = 0.3, vgb2, alphagb2, betagb2), w = 10 um: vgs from -2 to 0 V at vds = 0 with the body tied: gate and body currents', variant='contact', bias=dict(vd=0.0), analysis=dc('vg', -2.0, 0.0, 0.05), w=W_GATE,
    overrides={'vecb': 0.3, 'vgb2': 18.0, 'alphagb2': 0.45, 'betagb2': 0.055}, cells=DC_I('i(vg)', 'i(vp)'))

# ---------------------------------------------------------------- binned cards
def binned_overrides(unit_um=True, length=L0, width=W0):
    """Every l/w/p param: a shift of about 1 % of its base at (length, width) with binunit 1 (or 0)."""
    scale = {'a0': 1.0, 'a1': 0.01, 'abjtii': 1e-4, 'agidl': 1e-9, 'ags': 0.2, 'ahli': 1e-15, 'b0': 1e-8, 'b1': 1e-8, 'bgidl': 2.3e9, 'cbjtii': 1e-6, 'cdscb': 1e-4, 'cdscd': 1e-4,
             'cit': 1e-4, 'dvt0w': 0.01, 'dvt1w': 5.3e6, 'dvt2w': -0.032, 'dvtp0': 1e-8, 'dvtp1': 0.1, 'dvtp2': 0.01, 'dvtp3': 0.5, 'dvtp4': 0.05, 'dwb': 1e-9, 'dwg': 1e-9,
             'ebjtii': 1e-3, 'fbjtii': 0.1, 'fgidl': 0.1, 'fprout': 0.5, 'k1w1': 1e-8, 'k1w2': 1e-8, 'k3b': 0.1, 'keta': -0.047, 'ketas': 0.01, 'kgidl': 0.1, 'ku0': 4e-8,
             'kvth0': 2e-9, 'lpeb': 1e-9, 'minv': 0.1, 'minvcv': 0.1, 'pditsd': 0.1, 'ud': 0.05, 'ud1': 0.5, 'vbci': 1.0, 'voffcv': -0.03, 'vtun0': 0.1, 'w0': 1e-7,
             'agisl': 1e-9, 'ahlid': 1e-15, 'bgisl': 2.3e9, 'cgisl': 0.5, 'egidl': 1.2, 'egisl': 1.2, 'eu': 1.67, 'fgisl': 0.1, 'idbjt': 1e-6, 'iddif': 1e-4, 'idrec': 1e-2,
             'idtun': 5e-5, 'kgisl': 0.1, 'ndioded': 1.0, 'ngidl': 1.2, 'nlx': 1.74e-7, 'nrecf0d': 1.5, 'nrecr0d': 2.0, 'ntund': 1.0, 'rgisl': 1.0, 'ucs': 1.67, 'vfb': -1.0,
             'vrec0d': 1.0, 'vsdfb': -0.8, 'vsdth': 0.3, 'vth0': 0.4, 'vtun0d': 0.1, 'xdifd': 1.4551, 'xrecd': 2.6e-11, 'xtund': 25.308}
    card_values = dict(CARD)
    leff_um, weff_um = length * 1e6, width * 1e6
    out = {}
    for name, base in binned_bases().items():
        ng_base = BY_MSL[base][3]
        value = card_values.get(ng_base)
        if value is None or float(value) == 0.0:
            value = BY_MSL[base][2] if BY_MSL[base][2] not in (None,) and not BY_MSL[base][1].startswith(('i32', 'bool')) else None
            if value is not None and float(value) == 0.0:
                value = None
        if value is None:
            value = scale.get(base)
        if value is None:
            continue
        x = 0.01 * float(value)
        factor = {'l': leff_um, 'w': weff_um, 'p': leff_um * weff_um}[name[0]]
        if not unit_um:
            factor *= {'l': 1e-6, 'w': 1e-6, 'p': 1e-12}[name[0]]
        out[BY_MSL[name][3]] = float(f'{x * factor:.4g}')
    return out
BIN = binned_overrides()
BIN_M = binned_overrides(unit_um=False) | {'binunit': 0}
add('binned_idvg', 'a binned card (every l, w, p parameter, binunit 1): id-vgs at vds = 1.2 V', variant='contact', bias=dict(vd=1.2), analysis=VG_SWEEP, overrides=BIN, cells=DC_I('i(vd)', 'i(vp)'))
add('binned_idvd', 'the binned card: id-vds at vgs = 1.0 V', bias=dict(vg=1.0), analysis=VD_SWEEP, overrides=BIN, cells=DC_I('i(vd)'))
add('binned_other_geometry', 'the binned card at l = 0.1 um, w = 1 um: id-vgs at vds = 1.2 V', bias=dict(vd=1.2), analysis=VG_SWEEP, overrides=BIN, l=0.1e-6, w=1e-6, cells=DC_I('i(vd)'))
add('binned_binunit0', 'the binned card in metres (binunit 0): id-vgs at vds = 1.2 V', bias=dict(vd=1.2), analysis=VG_SWEEP, overrides=BIN_M, cells=DC_I('i(vd)'))
add('binned_ac', 'the binned card: the admittances from the gate at vgs = vds = 1.0 V', bias=dict(vg=1.0, vd=1.0), analysis=AC_GRID, ac='vg', overrides=BIN, cells=AC_I('i(vg)', 'i(vd)'))
add('binned_gidl_iii', 'the binned card with GIDL (gidlmod 1) and iiimod 1 on, the body tied to the source: id-vds at vgs = 1.2 V', variant='contact', bias=dict(vg=1.2), analysis=II_SWEEP,
    overrides=BIN | {'gidlmod': 1, 'iiimod': 1, 'agidl': 1e-9, 'bgidl': 1e9, 'agisl': 1e-9, 'bgisl': 1e9, 'abjtii': 1e-4, 'vbci': 1.0}, cells=DC_I('i(vd)', 'i(vp)'))
# rbodymod 1 moves nothing driven from the gate with the drain held (the junctions see no stimulus): ac_rbodymod1 holds it
add('binned_rgatemod3_agbcp2', 'the binned card with rgatemod 3 and agbcp2: the admittances from the gate', variant='contact', bias=dict(vg=1.0, vd=1.0), analysis=AC_GRID, ac='vg',
    overrides=BIN | RG | {'rgatemod': 3}, instance={'agbcp2': 2e-15}, cells=AC_I('i(vg)', 'i(vd)'))

# The binned cards above run at a handful of biases, where a 1 % term moves nothing for 150 of the 183 binned parameters. Each cell
# below is a cell of this table with the l, w and p terms of the parameters that act in it: the value is what each single term adds to
# the parameter at the cell's geometry (binunit 1, so in micrometres), so each of the three moves the cell by itself.
BINNED_SHIFTS = {
    'soimod1_full_depletion_params': {'nsub': 3.9e+17},
    'mobmod4': {'eu': 0.26, 'ucs': 1.7, 'ucste': -2.0, 'ud': 0.01, 'ud1': 1.1},
    'rdsmod1': {'a0': 0.06, 'rdw': 50.0, 'rsw': 110.0, 'ub': 4e-20},
    'given_threshold': {'vfb': -0.16, 'vth0': 0.00078},
    'gate_body_contact_overlap': {'aigbcp2': 8.5e-06, 'bigbcp2': 6e-06, 'cigbcp2': 0.0004},
    'gisl_gidlmod0': {'cgidl': 0.017, 'cgisl': 0.016, 'ngidl': 0.006},
    'gisl_gidlmod1': {'agidl': 5.7e-11, 'agisl': 4.4e-11, 'bgidl': 14000000.0, 'bgisl': 5000000.0, 'egidl': 0.0019, 'egisl': 0.004, 'fgidl': 0.21, 'fgisl': 0.01, 'kgidl': 0.02, 'kgisl': 0.0088, 'rgidl': 0.008, 'rgisl': 0.0017},
    'iiimod0': {'beta0': 0.00015, 'beta1': 0.0002, 'sii2': 0.018, 'siid': 0.012},
    'iiimod1': {'abjtii': 0.1, 'at': 6700.0, 'cbjtii': 2e-07, 'delta': 0.002, 'dwg': 9.1e-10, 'ebjtii': 4.0, 'lbjt0': 2.9e-07, 'mbjtii': 0.1, 'nbjt': 0.017, 'prwb': 0.76, 'ua1': 8.9e-11, 'uc': 8.1e-11, 'uc1': -2e-10, 'vbci': 0.2, 'xbjt': 0.011},
    'iiimod0_bjt': {'aely': 300000000.0, 'fbjtii': 0.8, 'vabjt': 8.0},
    'body_diode_asymmetric': {'ahli': 4e-16},
    'body_diode_asymmetric_hot': {'ntrecf': -0.0055, 'xrecd': 0.0024},
    'body_diode_drain_forward': {'iddif': 5e-05, 'isdif': 1e-05, 'ndioded': 0.01, 'nrecf0d': 0.05},
    'body_diode_drain_reverse': {'idrec': 0.02, 'nrecr0': 0.1, 'nrecr0d': 0.25, 'vrec0': 0.1, 'vrec0d': 0.05},
    'body_diode_drain_reverse_hot': {'idtun': 5e-05, 'istun': 1.1e-06, 'ntun': 0.0011, 'ntund': 0.4, 'vtun0': 0.00086, 'vtun0d': 0.009, 'xdifd': 0.02, 'xtun': 0.047, 'xtund': 0.35},
    'body_diode_drain_injection': {'ahlid': 2.8e-10, 'idbjt': 0.0005, 'isbjt': 0.0002},
    'pocket_idvd': {'a1': 0.002, 'dvtp1': 3.5, 'dvtp2': 0.00017, 'dvtp3': 0.00087, 'dvtp4': 0.00087, 'fprout': 27000.0, 'k1w2': 2e-08, 'lpeb': 2e-09, 'pdits': 0.13, 'pditsd': 2.3, 'pvag': 0.023},
    'lateral_nonuniform_nlx': {'nlx': 1.2e-10},
    'tnom50_at_150': {'cdsc': 0.00018, 'cit': 9.1e-05, 'drout': 0.4, 'dvt0w': 0.002, 'dvt2': 0.025, 'k3': 0.046, 'kt1': -0.0035, 'kt1l': -8e-11, 'kt2': -0.05, 'minv': 0.02, 'ntrecr': -0.031, 'pdiblc1': 1.0, 'pdiblcb': 0.8, 'prt': 10.0, 'prwg': 0.5, 'ub1': -1.8e-19, 'ute': -0.057, 'wr': 0.2, 'xdif': 0.019, 'xj': 1.4e-08},
    'ac_capmod3_charge_layer': {'acde': 0.2},
    'ac_vgstcvmod2': {'ckappa': 0.65, 'noff': 0.2, 'voffcv': -0.0034},
    'ac_vgstcvmod3': {'minvcv': -2.0},
    'ac_capacitance_extras': {'vsdfb': 0.15, 'vsdth': 0.15},
    'ac_rgatemod2': {'xrcrg1': -0.3, 'xrcrg2': -3.0},
    'ac_soimod3': {'delvt': -0.018, 'etab': -0.014, 'kb1': 0.022, 'moin': 20.0, 'rdsw': 0.55, 'sii1': 0.035},
    'body_diode_forward_ldif0': {'ndif': 0.01},
    'threshold_params_moved': {'cdscb': -0.0004, 'cdscd': 0.00016, 'dvt1w': 300000.0, 'dvt2w': -0.06, 'k2': 0.0013, 'k3b': 0.26},
    'output_params_moved': {'ags': 1.3, 'b0': 4e-08, 'b1': 3e-08, 'dwb': 1.4e-08, 'keta': 0.8, 'ketas': 0.13},
    'gate_current_params_moved': {'aigc': 1.3e-05, 'aigsd': 6e-05, 'betagb1': 0.007, 'bigc': 8e-06, 'bigsd': 3.8e-05, 'cigc': 0.0011, 'cigsd': 0.006, 'nigc': 0.35, 'pigcd': 0.22, 'poxedge': 0.01},
    'mtrlmod1_gate_current': {'nsd': 2e+17},
    'gate_body_accumulation': {'alphagb2': 0.0023, 'betagb2': 0.0016},
    'temperature_hot_contact': {'xrec': 0.05},
}
def binned_twin(case, shifts):
    """`case` with the l, w and p terms of each parameter of `shifts`, each term adding its shift at the case's geometry."""
    terms = {}
    for name, base in binned_bases().items():
        if base in shifts:
            scale = {'l': case.l * 1e6, 'w': case.w * 1e6, 'p': case.l * case.w * 1e12}[name[0]]
            terms[BY_MSL[name][3]] = float(f'{shifts[base] * scale:.4g}')
    twin = copy.copy(case)
    twin.name = f'binned_{case.name}'
    twin.condition = f'the l, w and p terms of {", ".join(sorted(shifts))} on this cell: {case.condition}'
    twin.overrides = case.overrides | terms
    return twin


for case_name, shifts in BINNED_SHIFTS.items():
    CASES.append(binned_twin(next(c for c in CASES if c.name == case_name), shifts))

# ---------------------------------------------------------------- the reverse mode of the mechanisms above
turn('contact_idvd_vg10_vbs_zero', 'gisl_gidlmod1', 'gate_current_igbmod1_igcmod1', 'gate_body_contact_overlap', 'ac_body_contact_overlap',
     'noise_body_contact_resistive', 'noise_fnoimod1')
turn('rdsmod1', words='; rswmin = 50 and rdwmin = 60, so each moves the current', overrides=next(c for c in CASES if c.name == 'rdsmod1').overrides | {'rswmin': 50.0, 'rdwmin': 60.0})
turn('self_heating_contact_idvd', words='; rth0 = 0.05', overrides={'shmod': 1, 'rth0': 0.05})
# at vds = 0 the device is in its forward mode and its drain is the ground: 0.2 V on its source turn it, and the current of the drain junction
# is read at vs, which the source junction does not reach
turn('body_diode_drain_reverse', words='; for that mode vds is -0.2 V of the device and not 0, and the current of its drain is read at vs', bias={'vd': 0.2}, cells=DC_I('i(vs)', 'i(vp)'))
# driven from the contact: with the drain of the device at the ground, a stimulus at its source reaches no drain sidewall
turn('ac_junction_drain_hot', words='; driven from the body contact, 0.3 V in reverse and not tied to the source, the admittance of its drain read at vs', bias={'vd': 0.6, 'vp': -0.3}, ac='vp', cells=AC_I('i(vs)', 'i(vp)'))

# ---------------------------------------------------------------- ngspice's tests/bsimsoi, translated
QA_DC = {'dcSweep01': {'soimod': 0, 'mobmod': 1}, 'dcSweep02': {'soimod': 1, 'mobmod': 2}, 'dcSweep03': {'soimod': 3, 'mobmod': 3}}
for test, ov in QA_DC.items():
    for vg in (-1.6, 0.4, 1.6):
        for temp in (27.0, -50.0, 150.0):
            # the transistor is off at V(g) = -1.6 V, where the three tests give one answer; dcSweep03 (soimod 3 choosing 0 on the
            # CMC card, mobmod 3) gives dcSweep01's at 150 C: those points are kept once, in dcSweep01
            if test != 'dcSweep01' and (vg < 0.0 or (test == 'dcSweep03' and temp == 150.0)):
                continue
            vtag = ('m' if vg < 0 else 'p') + f'{abs(vg):.1f}'.replace('.', '')
            ttag = {27.0: '27', -50.0: 'm50', 150.0: '150'}[temp]
            add(f'qa_{test.lower()}_vg{vtag}_t{ttag}', f'tests/bsimsoi {test}: id-vd from 0.1 to 1.6 V at V(g) = {vg} V, {temp:g} C ({", ".join(f"{k}={v}" for k, v in ov.items())})', bias=dict(vg=vg),
                analysis=dc('vd', 0.1, 1.6, 0.1), overrides=ov, temp=None if temp == 27.0 else temp, cells=DC_I('i(vd)'))
QA_ACVD = {'acVd01': {'soimod': 0, 'capmod': 2}, 'acVd02': {'soimod': 1, 'capmod': 3}}
for test, ov in QA_ACVD.items():
    for vd in (0.1, 0.6, 1.2):
        for temp in (27.0, 150.0):
            for drive in ('vg', 'vd'):
                ttag = '27' if temp == 27.0 else '150'
                add(f'qa_{test.lower()}_vd{int(round(vd*10)):02d}_t{ttag}_{drive[1]}', f'tests/bsimsoi {test}: G(d,{drive[1]}) and the gate charges at V(g) = 1.2 V, V(d) = {vd} V, {temp:g} C, driven at the {"gate" if drive == "vg" else "drain"}',
                    bias=dict(vg=1.2, vd=vd), analysis=('ac', 'dec 1 1e6 1e9'), ac=drive, overrides=ov, temp=None if temp == 27.0 else temp, cells=AC_I('i(vd)', 'i(vg)', 'i(vs)'))
for test, ov in {'acFreq01': {'soimod': 0, 'capmod': 2}, 'acFreq02': {'soimod': 3, 'capmod': 3}}.items():
    add(f'qa_{test.lower()}', f'tests/bsimsoi {test}: C(g,g), C(g,s), C(g,d) over 1 kHz to 100 MHz at V(g) = V(d) = 1.2 V', bias=dict(vg=1.2, vd=1.2), analysis=('ac', 'dec 10 1e3 1e8'), ac='vg', overrides=ov, cells=AC_I('i(vg)', 'i(vs)', 'i(vd)'))
QA_NOISE = {'noise01': {'soimod': 0, 'fnoimod': 0, 'tnoimod': 0}, 'noise02': {'soimod': 1, 'fnoimod': 1, 'tnoimod': 1}, 'noise03': {'soimod': 3, 'fnoimod': 1, 'tnoimod': 2}}
for test, ov in QA_NOISE.items():
    for vg in (0.6, 0.8, 1.0):
        add(f'qa_{test}_vg{int(vg*10):02d}', f'tests/bsimsoi {test}: N(d) at V(g) = {vg} V, the drain fed from 1.0 V through 1 kOhm (the QA deck holds it at 1.0 V)', kind='noise', bias=dict(vg=vg, vd=1.0), analysis=('noise', 'dec 10 1e3 1e8'), overrides=ov, cells=NOISE)


# ================================================================ writing
def camel(s):
    return ''.join(w.capitalize() for w in s.split('_'))


def msl_literal(msl, value):
    ty = BY_MSL[msl][1]
    if ty == 'i32':
        return str(int(float(value)))
    if ty == 'bool':
        return 'true' if value else 'false'
    text = number(value)
    return f'Some({text})' if ty.startswith('Option') else text


def is_default(msl, value):
    default = BY_MSL[msl][2]
    if default is None or BY_MSL[msl][1] in ('bool', 'MosfetPolarity'):
        return False
    try:
        return float(default) == float(value)
    except ValueError:
        return False


def model_values(case, pol):
    values = [(n, v) for n, v in CARD if n not in case.drop]
    names = {n for n, _ in values}
    over = case.overrides | (case.pmos if pol == 'pmos' else {})
    values = [(n, over.pop(n, v)) for n, v in values]
    values += list(over.items())
    return values


def device(case, pol, name='m1', nodes=None, msl_nodes=None, width=None, model='mch'):
    """The .cir line and the MSL placement of the transistor of `case`."""
    module, cir_extra, msl_extra, flag, _ = VARIANTS[case.variant]
    drain, source = ('s', 'd') if case.turned else ('d', 's')
    nodes = nodes or f'{drain} g {source} e{cir_extra}'
    msl_nodes = msl_nodes or f'{drain}, g, {source}, e{msl_extra}'
    w = width or case.w
    inst = {'l': case.l, 'w': w} | case.instance
    cir_inst = ' '.join(f'{k}={int(v)}' if BY_MSL[NG_TO_MSL[k]][1] == 'i32' else f'{k}={number(v)}' for k, v in inst.items())
    if case.off:
        cir_inst += ' off'
    if case.ic:
        cir_inst += ' ic=' + ','.join(repr(float(x) * (1 if pol == 'nmos' else -1)) for x in case.ic)
    cir = f'{name.upper()} {nodes} {model} {cir_inst}{flag}'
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
        sign = 1 if pol == 'nmos' else -1
        # of a card's `ic` ngspice keeps the last element alone (b4soipar.c 218-239, ledger B4SOI-5)
        given = len(case.ic) - 1
        fields.append('ic: [' + ', '.join(f'Some({number(float(case.ic[k]) * sign)})' if k == given else 'None' for k in range(5)) + ']')
    for n, v in model_values(case, pol):
        msl = NG_TO_MSL[n]
        if not is_default(msl, v):
            fields.append(f'{msl}: {msl_literal(msl, v)}')
    placement = f'let {name} = {module} {{ ' + ', '.join(fields) + f' }}({msl_nodes});'
    return cir, placement, module


def model_card(case, pol, model='mch'):
    lines = [f'.model {model} {pol} level=10']
    lines += [f'+ {n}={v}' for n, v in model_values(case, pol)]
    return lines


def write_case(case, pol):
    sign = 1.0 if pol == 'nmos' else -1.0
    b = {k: v * sign for k, v in case.bias.items()}
    name = f'{pol}_{case.name}'
    cond = f'{pol}, {case.condition}'
    kept = [n for n in ('vth0', 'kvth0', 'delvto') if (case.overrides | case.instance).get(n) and n not in case.pmos]
    if pol == 'pmos' and kept:
        cond += f'; {", ".join(kept)} with the sign the nmos card has, where a p-channel card would write the other'
    module, _, _, _, signals = VARIANTS[case.variant]
    cir = [f'* {cond}']
    msl_body = []
    sig = []
    uses = {f'use std::spice::soi::{module};'}
    if pol == 'pmos':
        uses.add('use std::spice::mosfet::MosfetPolarity;')
    noisy = case.kind == 'noise'
    if case.kind in ('direct', 'op'):
        sig += ['d', 'g', 's', 'e']
        for src, node in (('vd', 'd'), ('vg', 'g'), ('vs', 's'), ('ve', 'e')):
            ac = ' AC 1' if case.ac == src else ''
            cir.append(f'{src.upper()} {node} 0 DC {number(b[src])}{ac}')
            msl_body.append(f'let {src} = Source {{ dc: {number(b[src])}' + (', ac: 1.0' if ac else '') + f' }}({node}, gnd);')
    elif case.kind == 'noise':
        sig += ['d', 'g', 's', 'e', 'supply']
        cir += [f'VDD supply 0 DC {number(b["vd"])}', f'VG g 0 DC {number(b["vg"])} AC 1', 'VS s 0 DC 0.0', 'VE e 0 DC 0.0', 'R1 supply d 1000.0']
        msl_body += [f'let vdd = Source {{ dc: {number(b["vd"])} }}(supply, gnd);', f'let vg = Source {{ dc: {number(b["vg"])}, ac: 1.0 }}(g, gnd);', 'let vs = Source { dc: 0.0 }(s, gnd);',
                     'let ve = Source { dc: 0.0 }(e, gnd);', 'let r1 = NoisyResistor { r: 1000.0 }(supply, d);']
    elif case.kind == 'tran_step':
        sig += ['d', 'g', 's', 'e', 'supply']
        v2 = number(1.2 * sign)
        cir += [f'VDD supply 0 DC {number(b["vd"])}', f'VG g 0 PULSE(0 {v2} 100n 1n 1n 500n 2u)', 'VS s 0 DC 0.0', 'VE e 0 DC 0.0', 'R1 supply d 10000.0']
        msl_body += [f'let vdd = Source {{ dc: {number(b["vd"])} }}(supply, gnd);', f'let vg = VoltageSource(g, gnd) {{ waveform: pulse {{ v1: 0.0, v2: {v2}, td: 100n, tr: 1n, tf: 1n, pw: Some(500n), per: Some(2u) }} }};',
                     'let vs = Source { dc: 0.0 }(s, gnd);', 'let ve = Source { dc: 0.0 }(e, gnd);', 'let r1 = Resistor { r: 10000.0 }(supply, d);']
        uses.add('use std::spice::source::{VoltageSource, pulse};')
    if 'p' in signals:
        sig.append('p')
        if case.kind == 'noise' or case.kind == 'tran_step':
            cir.append('VP p 0 DC 0.0')
            msl_body.append('let vp = Source { dc: 0.0 }(p, gnd);')
        else:
            ac = ' AC 1' if case.ac == 'vp' else ''
            cir.append(f'VP p 0 DC {number(b["vp"])}{ac}')
            msl_body.append(f'let vp = Source {{ dc: {number(b["vp"])}' + (', ac: 1.0' if ac else '') + ' }(p, gnd);')
    if 'b' in signals:
        sig.append('b')
        if 'vb' in b:
            cir.append(f'VB b 0 DC {number(b["vb"])}')
            msl_body.append(f'let vb = Source {{ dc: {number(b["vb"])} }}(b, gnd);')
    dev_cir, placement, _ = device(case, pol)
    cir.append(dev_cir)
    msl_body.append(placement)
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
        cir += [TRANSIENT_OPTIONS, f'.tran {rest[0]}']
    cir.append('.end')
    decls = [f'    signal {x}: Electrical;' for x in sorted(set(sig))]
    if 't' in signals:
        decls.append('    signal t: Thermal;')
    note = ' The resistor carries its thermal noise, as ngspice\'s does.' if noisy else ''
    msl = [f'//! Twin of `{name}.cir`: {cond}.{note}', 'mod devices;', 'use devices::*;'] + sorted(uses) + ['', f'module {camel(name)}() {{'] + decls + [f'    {line}' for line in msl_body] + ['}']
    open(f'{OUT}/{name}.cir', 'w').write('\n'.join(cir) + '\n')
    open(f'{OUT}/{name}.msl', 'w').write('\n'.join(msl) + '\n')
    analysis = {'op': 'op', 'dc': 'dc', 'ac': 'ac', 'noise': 'noise', 'tran': 'tran'}[kind]
    return [(name, cond, analysis, q, c) for q, c in case.cells]


def write_circuits():
    """The inverter chain and the ring oscillator: both polarities in one circuit."""
    rows = []
    base = Case('x', 'x')
    def pair(nm, inp, out, vdd='supply'):
        n_cir, n_msl, _ = device(base, 'nmos', name=f'mn{nm}', nodes=f'{out} {inp} 0 0', msl_nodes=f'{out}, {inp}, gnd, gnd', model='nch')
        p_cir, p_msl, _ = device(base, 'pmos', name=f'mp{nm}', nodes=f'{out} {inp} {vdd} 0', msl_nodes=f'{out}, {inp}, {vdd}, gnd', width=4e-7, model='pch')
        return [n_cir, p_cir], [n_msl, p_msl]
    def load(value, nodes):
        """A load capacitor at each node: the edges then last many steps, so a run at a finer step gives the same waveform."""
        cir.extend(f'C{node} {node} 0 {value}' for node in nodes)
        msl.extend(f'let c{node} = Capacitor {{ c: {value} }}({node}, gnd);' for node in nodes)
    cards = model_card(base, 'nmos', 'nch') + model_card(base, 'pmos', 'pch')
    uses = ['use std::spice::passive::Capacitor;', 'use std::spice::mosfet::MosfetPolarity;', 'use std::spice::soi::Bsim4Soi;']
    # inverter chain
    name = 'inverter_chain'
    cond = 'an inverter driving an inverter (nmos and pmos, the bodies floating): a pulse at the input, 1e-14 F at each output'
    cir = [f'* {cond}', 'VDD supply 0 DC 1.2', 'VIN input 0 PULSE(0 1.2 50p 50p 50p 200p 1)']
    msl = ['let vdd = Source { dc: 1.2 }(supply, gnd);', 'let vin = VoltageSource(input, gnd) { waveform: pulse { v1: 0.0, v2: 1.2, td: 50p, tr: 50p, tf: 50p, pw: Some(200p), per: Some(1.0) } };']
    for nm, a, o in (('1', 'input', 'a'), ('2', 'a', 'z')):
        c, m = pair(nm, a, o); cir += c; msl += m
    load('1e-14', ('a', 'z'))
    cir += cards + [TRANSIENT_OPTIONS, '.tran 1p 500p 0 0.1p', '.end']
    text = [f'//! Twin of `{name}.cir`: {cond}.', 'mod devices;', 'use devices::*;'] + uses + ['use std::spice::source::{VoltageSource, pulse};', '', f'module {camel(name)}() {{'] + [f'    signal {x}: Electrical;' for x in ('a', 'input', 'supply', 'z')] + [f'    {l}' for l in msl] + ['}']
    open(f'{OUT}/{name}.cir', 'w').write('\n'.join(cir) + '\n'); open(f'{OUT}/{name}.msl', 'w').write('\n'.join(text) + '\n')
    rows.append((name, cond, 'tran', ['v(a)', 'v(z)'], 'TRAN_VOLTAGE'))
    # ring oscillator
    name = 'ring_oscillator'
    cond = 'a ring oscillator of three inverters, started by a current pulse into the first node, 1e-14 F at each node'
    cir = [f'* {cond}', 'VDD supply 0 DC 1.2', 'I1 0 n1 PULSE(0 50u 0 20p 20p 200p 1)']
    msl = ['let vdd = Source { dc: 1.2 }(supply, gnd);', 'let i1 = CurrentSource(gnd, n1) { waveform: pulse { v1: 0.0, v2: 50u, td: 0.0, tr: 20p, tf: 20p, pw: Some(200p), per: Some(1.0) } };']
    for nm, a, o in (('1', 'n1', 'n2'), ('2', 'n2', 'n3'), ('3', 'n3', 'n1')):
        c, m = pair(nm, a, o); cir += c; msl += m
    load('1e-14', ('n1', 'n2', 'n3'))
    cir += cards + [TRANSIENT_OPTIONS, '.tran 5p 1n 0 0.5p', '.end']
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
    ('the NQS options in AC and transient', 'ac', 'BSIMSOI 4.4 has no non-quasi-static charge model: b4soi.c names no `nqsmod`/`trnqsmod`/`acnqsmod` and b4soild.c integrates no NQS charge, so the row has nothing to compare'),
    ('well-proximity parameters', 'dc', 'BSIMSOI 4.4 has no well-proximity effect: b4soi.c names no `sca`/`scb`/`scc`/`web`/`wec`/`kvth0we`, so the row of design 6.2 has no parameter to set'),
    ('binned cards selected by geometry (lmin, lmax, wmin, wmax)', 'dc', 'b4soi.c names no `lmin`/`lmax`/`wmin`/`wmax`, so ngspice selects no bin by size for level 10; the binned rows are the l, w, p parameters of one card at two geometries and both binunits'),
    ('rbodymod 1 with the body floating (four terminals)', 'dc', 'ngspice-47 finds no DC solution: gmin and source stepping fail and only the `Transient op` fallback ends (at rbdb = 50 ohm the log also has `Warning: singular matrix:  check node m1#Body`) (b4soild.c 6287-6289, 6310-6311; ledger B4SOI-2), so the rbodymod 1 cells tie the body to the contact at the source'),
    ('rbodymod 1 with the body tied, DC: the body current i(vp)', 'dc', 'ngspice-47 stamps a current that leaves the device through no terminal (b4soild.c 6289, 9582, 9867, 10550-10558; ledger B4SOI-2): at vgs = 1.0 V the five terminal currents of the nmos card add up to -2.07669e-12 A at vds = 0.6 V and -5.83459e-11 A at 1.2 V in .op with rbdb 1e7, to half of each in a transient at the same bias, and to under 1e-19 A with rbodymod 0; i(vp) is off by the same amount. The library stamps the junction currents alone; the AC twins ac_rbodymod1 and ac_rbodymod1_reverse hold the network and the junction charges; the node of each junction current is held by reading, in both modes'),
    ('the self-heating of a p-channel device in a transient (nmos_transient_self_heating with every voltage turned)', 'tran', 'a measured ngspice bug (ledger B4SOI-6): b4soild.c takes each charge\'s term gcxT delTemp from the current before it turns that current by the polarity (9885-9895, 10269-10281) and stamps the same gcxT in the matrix (10666), with the polarity in it for the body and the back gate (9552, 9592) and without it for the gate, drain and source (9529-9546, under the comment of Wagner): either way the two do not cancel for a p-channel device, which conducts 2 dQ/dT delTemp / h beside its charges\' currents, more as the step h shrinks. On the mirror of the nmos deck ngspice gives v(d) -0.6209 V where the nmos has 0.4149 V at 0.56 us, 333 times the bound, and another waveform at each step. The library integrates the charges with one sign for both polarities'),
    ('the initial conditions `ic` in a transient with uic', 'tran', 'the two runs start from different states: a uic run of ngspice-47 starts the drain, gate, body and back gate at 0 V to the source whatever the five elements of ic say: of an ic of five elements it keeps the fifth alone, the body contact to the source (each case of b4soipar.c 218-239 ends in break; ledger B4SOI-5), and the contact holds no charge, so that element only seeds the first iteration (b4soild.c 583-587; measured on a tied nmos with rbody 1000: ic = 0,0,0,0,0.5 and 0.7,0.6,0.3,0.2,0.5 and 0,0,0,0,0 give the same waveforms to the last digit), while the twin starts from its operating point; the param ic is set in the operating-point twin `instance_flags_op`, where both sides ignore it'),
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
    rows += write_circuits()
    head = ['# The parity matrix of the BSIMSOI 4.4 transistor (ngspice levels 10 and 58, B4SOI; T135, design 6.2): the library\'s Bsim4Soi',
            '# terminal lists against ngspice-47, from the CMC QA cards of `tests/bsimsoi/{nmos,pmos}/parameters` (w = 0.2 um, l = 0.04 um unless',
            '# a row says otherwise). The MOS rows, each soimod, the body contact and node, self-heating, every model selector, stress, the',
            '# geometry grid, binned cards, three temperatures and tnom = 50 C, and the decks of ngspice\'s tests/bsimsoi translated. Written by',
            '# a generator from one table of cases; the pmos twins negate every bias.',
            '# Every parameter the cells set, the l, w and p terms included, moves a compared quantity of at least one cell above its',
            '# contract in ngspice-47 on both polarities: measured by putting each value back to the card\'s, one at a time. A cell names in',
            '# its condition what it is there for; what else it sets is held by another cell. One parameter moves no cell: toxp is',
            '# overwritten before it is read, by tox - dtoxcv (b4soitemp.c 1687) or by the eot iteration (b4soitemp.c 1912). off and ic act',
            '# on the search for the operating point alone: they change the iterate the solve stops at, by 0.31 of the bound at most.',
            '# The case ring_oscillator is a transient of six instances, the heaviest of this matrix.', '']
    claims = Claims('soi/bsim4_soi')
    for name, cond, analysis, q, c in rows:
        qs = ', '.join(f'"{x}"' for x in q)
        head += ['[[cell]]', f'condition = "{claims.condition(name, cond)}"', f'analysis = "{analysis}"', f'case = "{name}"', f'quantities = [{qs}]', f'contract = "{c}"', '']
    for cond, analysis, reason in REFUSED:
        head += ['[[cell]]', f'condition = "{cond}"', f'analysis = "{analysis}"', f'reason = "{reason}"', '']
    open(f'{OUT}/matrix.toml', 'w').write('\n'.join(head))
    print(len(rows), 'cells,', len(CASES) * 2 + 2, 'twins')


if __name__ == '__main__':
    main()
