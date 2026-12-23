import sys
sys.path.insert(0, '.')
from twins import *
level = int(sys.argv[1])
G = {'l': 10e-6, 'w': 50e-6, 'ad': 100e-12, 'as': 100e-12, 'pd': 40e-6, 'ps': 40e-6}
def geo(**k):
    d = dict(G); d.update(k); return d
N = {'test_nmos': ('nmos', {})}
P = {'test_pmos': ('pmos', {})}
B = f'BSIM{level}'
cases = []
TIGHT = '.options reltol=1e-6 abstol=1e-12 vntol=1e-9 trtol=1'  # ngspice's own solution, tight enough to be a small part of the contract
TIGHT_DC = '.options reltol=1e-6 abstol=1e-15 vntol=1e-9 itl1=5000 itl2=500'
def add(*a, **k):
    cases.append(Case(level, 'matrix', *a, **k))

# ngspice's own deck: the transfer curves at five body biases
elements = [('V', 'vds', ['n3', '0'], 0.05), ('V', 'vgs', ['n2', '0'], 0.0)]
for i, vb in enumerate([0.0, -1.0, -2.0, -3.0, -4.0], start=1):
    elements.append(('V', f'v{i}', ['n3', f'n{i}3'], 0.0))
    elements.append(('V', f'vbs{i}', [f'n{i+3}', '0'], vb))
    elements.append(('M', f'mn{i}', [f'n{i}3', 'n2', '0', f'n{i+3}'], ('test_nmos', dict(G))))
add('deck_transfer', f'ngspice-47\'s tests/bsim{level}/test.cir: the transfer curves of five n-channel transistors at vds = 0.05 V and vbs = 0, -1, -2, -3, -4 V', 'dc', [f'i(v{i})' for i in range(1, 6)], 'DC_CURRENT', elements, '.dc vgs 0 5 0.01', N)

def transfer(name, condition, vds, vbs, params, cards=N, sweep='.dc v1 0 5 0.05', pol=1.0):
    add(name, condition, 'dc', ['i(v2)'], 'DC_CURRENT',
        [('V', 'v1', ['g', '0'], 0.0), ('V', 'v2', ['d', '0'], pol * vds), ('V', 'v3', ['b', '0'], pol * vbs), ('M', 'm1', ['d', 'g', '0', 'b'], (list(cards)[0], params))], sweep, cards)

# from 0.05 V: the BSIM1 of ngspice-47 reaches vds = 0 only by source stepping
OUTPUT = '.dc v2 0.05 5 0.05' if level == 1 else '.dc v2 0 5 0.05'
def output(name, condition, vgs, params, cards=N, sweep=OUTPUT, pol=1.0, vbs=0.0):
    add(name, condition, 'dc', ['i(v2)'], 'DC_CURRENT',
        [('V', 'v1', ['g', '0'], pol * vgs), ('V', 'v2', ['d', '0'], 0.0), ('V', 'v3', ['b', '0'], pol * vbs), ('M', 'm1', ['d', 'g', '0', 'b'], (list(cards)[0], params))], sweep, cards)

transfer('transfer_saturation', f'the transfer curve of an n-channel {B} transistor in saturation at vds = 3 V and vbs = 0 V', 3.0, 0.0, geo())
transfer('transfer_linear', f'the transfer curve of an n-channel {B} transistor in the linear region at vds = 0.1 V and vbs = -1 V', 0.1, -1.0, geo())
transfer('subthreshold', f'the subthreshold current of an n-channel {B} transistor at vds = 0.1 V and vbs = 0 V, the gate from 0 to 1.5 V', 0.1, 0.0, geo(), sweep='.dc v1 0 1.5 0.01')
transfer('body_forward', f'the transfer curve of an n-channel {B} transistor at vds = 3 V with the bulk junction forward biased at vbs = 0.3 V', 3.0, 0.3, geo())
output('output_low', f'the output curve of an n-channel {B} transistor at vgs = 2 V', 2.0, geo())
output('output_high', f'the output curve of an n-channel {B} transistor at vgs = 4 V and vbs = -2 V', 4.0, geo(), vbs=-2.0)
output('reverse_mode', f'the drain and the source exchanged: the output curve of an n-channel {B} transistor at vgs = 3 V and vbs = -4 V from vds = -2.975 V to 3 V, both junctions in reverse (the sweep steps over vds = 0, where the BSIM1 of ngspice-47 aborts with a timestep too small)', 3.0, geo(), sweep='.dc v2 -2.975 3 0.05', vbs=-4.0)
transfer('transfer_pmos', f'the transfer curve of a p-channel {B} transistor of the same card in saturation at vds = -3 V', 3.0, 0.0, geo(), cards=P, sweep='.dc v1 0 -5 -0.05', pol=-1.0)
output('output_pmos', f'the output curve of a p-channel {B} transistor at vgs = -3 V', 3.0, geo(), cards=P, sweep='.dc v2 -0.05 -5 -0.05' if level == 1 else '.dc v2 0 -5 -0.05', pol=-1.0)
for name, l, w in [('short', 2e-6, 50e-6), ('long', 50e-6, 50e-6), ('narrow', 10e-6, 2e-6), ('wide', 10e-6, 200e-6), ('short_narrow', 2e-6, 2e-6), ('short_wide', 2e-6, 200e-6), ('long_narrow', 50e-6, 2e-6), ('long_wide', 50e-6, 200e-6)]:
    transfer(f'geometry_{name}', f'the geometry grid: the transfer curve at vds = 3 V of an n-channel {B} transistor of l = {l*1e6:g} um and w = {w*1e6:g} um', 3.0, 0.0, geo(l=l, w=w))
transfer('multiplier', f'the transfer curve at vds = 3 V of two n-channel {B} transistors in parallel (m = 2)', 3.0, 0.0, geo(m=2.0))
add('junction_forward', f'the bulk junction of an n-channel {B} transistor swept forward from 0 to 0.8 V, drain and source grounded through their resistances', 'dc', ['i(v3)'], 'DC_CURRENT',
    [('V', 'v1', ['g', '0'], 0.0), ('V', 'v3', ['b', '0'], 0.0), ('M', 'm1', ['0', 'g', '0', 'b'], ('test_nmos', geo()))], '.dc v3 0 0.8 0.01', N)
add('smoke_off', f'an n-channel {B} transistor with off, its drain through 1 kOhm from 5 V and its gate at 3 V: the operating point', 'op', ['v(d)'], 'DC_VOLTAGE',
    [('V', 'vsupply', ['vdd', '0'], 5.0), ('R', 'rd', ['vdd', 'd'], 1000.0), ('V', 'vg', ['g', '0'], 3.0), ('M', 'm1', ['d', 'g', '0', '0'], ('test_nmos', geo(off=True)))], '.op', N)
for name, temp in [('temperature_cold', -40.0), ('temperature_hot', 125.0)]:
    add(name, f'at {temp:g} C: the transfer curve at vds = 3 V of an n-channel {B} transistor; measured, the output of ngspice-47 is that of transfer_saturation: neither it nor the model reads the run temperature in the current (only the noise does)', 'dc', ['i(v2)'], 'DC_CURRENT',
        [('V', 'v1', ['g', '0'], 0.0), ('V', 'v2', ['d', '0'], 3.0), ('V', 'v3', ['b', '0'], 0.0), ('M', 'm1', ['d', 'g', '0', 'b'], ('test_nmos', geo()))], '.dc v1 0 5 0.05', N, options=f'.options temp={temp!r}')
add('temperature_tnom', f'with tnom = 50 C: the transfer curve at vds = 3 V of an n-channel {B} transistor, which has no tnom: the output is that of transfer_saturation', 'dc', ['i(v2)'], 'DC_CURRENT',
    [('V', 'v1', ['g', '0'], 0.0), ('V', 'v2', ['d', '0'], 3.0), ('V', 'v3', ['b', '0'], 0.0), ('M', 'm1', ['d', 'g', '0', 'b'], ('test_nmos', geo()))], '.dc v1 0 5 0.05', N, options='.options tnom=50.0')
def ac(name, condition, cards, vg=2.0, vdd=5.0):
    add(name, condition, 'ac', ['v(g)', 'v(d)'], None,
        [('V', 'v1', ['vin', '0'], (vg, 1.0)), ('R', 'r1', ['vin', 'g'], 100000.0), ('V', 'v2', ['vdd', '0'], vdd), ('R', 'r2', ['vdd', 'd'], 10000.0), ('M', 'm1', ['d', 'g', '0', '0'], (list(cards)[0], geo()))], '.ac dec 10 1k 1G', cards,
        extra_cells=[(condition + ': the magnitude', 'AC_MAGNITUDE'), (condition + ': the phase', 'AC_PHASE')])
ac('gate_ac', f'the charges and overlaps of an n-channel {B} transistor in AC, the gate driven through 100 kOhm at 2 V and the drain through 10 kOhm from 5 V, with the partition of the card', N)
if level == 1:
    ac('gate_ac_partition', 'the same with xpart off (no xpart token on the card: ngspice sets the flag on sight of its name, inpgval.c 86-87): the 40/60 partition of the drain and source charges in saturation', {'nmos_forty_sixty': ('nmos', {'xpart': None})})
else:
    ac('gate_ac_partition', 'the same with xpart = 1, which changes nothing: b2mpar.c 509 stores it as a flag read by no reachable branch', {'nmos_flag_set': ('nmos', {'xpart': 1.0})})
ac('gate_ac_triode', f'the circuit of gate_ac with the gate at 5 V: an n-channel {B} transistor in the linear region (v(d) about {"0.46" if level == 1 else "0.30"} V) in AC; measured, the gain of ngspice-47 at 10 Hz is the slope of its DC to 2e-10', N, vg=5.0)
ac('gate_ac_subthreshold', f'the circuit of gate_ac with the gate at 0.7 V: an n-channel {B} transistor below its threshold in AC; measured, the gain of ngspice-47 at 10 Hz is the slope of its DC to {"6e-7" if level == 1 else "4.4e-4 (b2eval.c, the subthreshold derivatives)"}', N, vg=0.7)
ac('gate_ac_accumulation', f'the circuit of gate_ac with the gate at -2 V: an n-channel {B} transistor in accumulation (vgs - vbs below vfb), the gate charge alone in AC', N, vg=-2.0)
NOISY = {'test_nmos': ('nmos', {})} if level == 1 else {'nmos_resistive': ('nmos', {'rsh': 20.0})}
add('noise_resistances', f'the thermal noise of the drain and the source resistances of an n-channel {B} transistor (rsh nrd = {"70" if level == 1 else "40"} ohm, rsh nrs = {"105" if level == 1 else "60"} ohm), the gate driven through 100 kOhm at 2 V and the drain through 10 kOhm from 5 V: each source at the output, which ngspice computes from real conductances (b{level}noi.c); the channel and flicker sources are the reason cell below', 'noise', ['onoise(m1.rd)', 'onoise(m1.rs)'], 'NOISE',
    [('V', 'v1', ['vin', '0'], (2.0, 1.0)), ('R', 'r1', ['vin', 'g'], 100000.0), ('V', 'v2', ['vdd', '0'], 5.0), ('R', 'r2', ['vdd', 'd'], 10000.0), ('M', 'm1', ['d', 'g', '0', '0'], (list(NOISY)[0], geo(nrd=2.0, nrs=3.0)))], '.noise v(d) v1 dec 10 1k 1G 1', NOISY)
INVERTER = [('V', 'vsupply', ['vdd', '0'], 5.0), ('VPULSE', 'vin', ['inp', '0'], (0.0, 5.0, 1e-9, 2e-9, 2e-9, 20e-9, 50e-9)), ('C', 'cl', ['output', '0'], 1e-12),
     ('M', 'mn', ['output', 'inp', '0', '0'], ('test_nmos', geo())), ('M', 'mp', ['output', 'inp', 'vdd', 'vdd'], ('test_pmos', geo(w=100e-6)))]
if level == 1:
    # ngspice-47's BSIM1 cannot hold a transistor at vds = 0: the plain inverter rests its on transistor there and aborts
    # (timestep too small at 0.58 ns, input constant); a 2 kOhm load to 2.5 V keeps the output in 0.68 to 4.82 V
    add('inverter', f'a CMOS inverter of {B} transistors of the card driving 1 pF and 2 kOhm to 2.5 V, its input a 0 to 5 V pulse of 2 ns edges, step cap 0.02 ns: the output (the load keeps both transistors off vds = 0, where ngspice-47 aborts the unloaded inverter with a timestep too small; measured, the run at 0.02 ns is within 0.47 of the bound of its 1 ps run)', 'tran', ['v(output)'], 'TRAN_VOLTAGE',
        INVERTER + [('R', 'rl', ['output', 'mid'], 2000.0), ('V', 'vmid', ['mid', '0'], 2.5)], '.tran 0.1n 100n 0 0.02n', {**N, **P})
else:
    add('inverter', f'a CMOS inverter of {B} transistors of the card driving 1 pF, its input a 0 to 5 V pulse of 2 ns edges: the output to 22 ns, before the fall of the pulse (ngspice\'s answer jumps there by a step of its own: 5 bounds between 0.5 and 0.2 ps)', 'tran', ['v(output)'], 'TRAN_VOLTAGE',
        INVERTER, '.tran 0.1n 22n 0 5p', {**N, **P}, options=TIGHT)
UIC = {'test_nmos': ('nmos', {})} if level == 1 else {'nmos_resistive': ('nmos', {'rsh': 10.0})}
UICNAME = list(UIC)[0]
add('initial_conditions', f'vds = 2 V and vgs = 5 V of an n-channel {B} transistor with its drain and source resistances held in the operating point of a transient and released: a 100 nF drain capacitor at 2 V discharged through the channel (ngspice: the same node voltages by .ic with uic)', 'tran', ['v(output)'], 'TRAN_VOLTAGE',
    [('V', 'vgate', ['vin', '0'], 5.0), ('R', 'rg', ['vin', 'g'], 1000.0), ('C', 'c1', ['output', '0'], 1e-7), ('M', 'm1', ['output', 'g', '0', '0'], (UICNAME, geo(vds=2.0, vgs=5.0)))], '.ic v(output)=2.0 v(g)=5.0\n.tran 0.05u 5u uic', UIC)
add('initial_conditions_bulk', f'vds, vgs and vbs of an n-channel {B} transistor held in the operating point of a transient and released: the gate charges through 100 kOhm from 5 V, the bulk through 100 kOhm from -1 V into its junction capacitance (ngspice: the same node voltages by .ic)', 'tran', ['v(g)', 'v(b)', 'v(output)'], 'TRAN_VOLTAGE',
    [('V', 'vgate', ['vin', '0'], 5.0), ('R', 'rg', ['vin', 'g'], 100000.0), ('V', 'vbulk', ['vbn', '0'], -1.0), ('R', 'rb', ['vbn', 'b'], 100000.0), ('C', 'c1', ['output', '0'], 1e-9), ('M', 'm1', ['output', 'g', '0', 'b'], (UICNAME, geo(vds=2.0, vgs=3.0, vbs=-0.5)))], '.ic v(output)=2.0 v(g)=3.0 v(b)=-0.5\n.tran 0.05u 5u 0 ' + ('50n' if level == 1 else '5n'), UIC, options=TIGHT.replace('reltol=1e-6', 'reltol=1e-7') if level == 1 else TIGHT)
# the params the card of ngspice's deck leaves at their defaults
if level == 1:
    extra = {'nd': 0.02, 'lphi': 0.02, 'wphi': 0.01, 'ln0': 0.1, 'wn0': 0.05, 'lnb': 0.02, 'wnb': 0.01, 'lnd': 0.01, 'wnd': 0.005, 'wdf': 5.0, 'dell': 1e-7, 'temp': 75.0, 'kf': 1e-26, 'af': 1.2}
else:
    extra = {f'w{k[1:]}' if k.startswith('l') else k: v for k, v in []}
    names = ['vfb', 'phi', 'k1', 'k2', 'mu0b', 'mus0', 'musb', 'mu20', 'mu2b', 'mu2g', 'mu30', 'mu3b', 'mu3g', 'mu40', 'mu4b', 'mu4g', 'ua0', 'uab', 'ub0', 'ubb', 'u10', 'u1d', 'u1b', 'eta0', 'etab', 'n0', 'nd', 'nb', 'vof0', 'vofd', 'vofb', 'ai0', 'aib', 'bi0', 'bib', 'vghigh', 'vglow']
    lvalues = dict(card(2))
    extra = {f'w{n}': round(0.5 * lvalues[f'l{n}'], 6) for n in names if lvalues.get(f'l{n}', 0.0) != 0.0}
    for n in names:
        if f'w{n}' not in extra:
            extra[f'w{n}'] = 0.001
    extra.update({'dw': 0.1, 'temp': 75.0, 'xpart': 1.0, 'rsh': 20.0, 'wdf': 5.0, 'dell': 1e-7, 'kf': 1e-26, 'af': 1.2})
COMPLETED = 'the card of the deck with the params it leaves at their defaults given'
CURVE = 'the subthreshold and strong-inversion transfer curve at vds = 0.1 V'
UNREAD = 'no equation of a DC sweep reads'
NARROW = 'the completed card of card_completed at w = 2 um'
def completed(name, condition, vds, vbs, changes, **k):
    """A transfer curve of the completed card with some of its values changed."""
    transfer(name, condition, vds, vbs, k.pop('params', geo(w=2e-6, nrd=2.0, nrs=3.0)), cards={'nmos_completed': ('nmos', {**extra, **changes})}, **k)
if level == 1:
    completed('card_completed', f'{COMPLETED} (ln0, lphi, nd, wn0, wphi; the sensitivities of the subthreshold slope to the bulk and the drain are held by card_completed_body; {UNREAD} the others): {CURVE}', 0.1, 0.0, {}, params=geo(nrd=2.0, nrs=3.0), sweep='.dc v1 0 3 0.01')
    completed('card_completed_body', f'{NARROW}, vds = 0.5 V and vbs = -2 V, where the sensitivities of the subthreshold slope to the bulk and the drain act (lnb, wnb, lnd, wnd)', 0.5, -2.0, {'lnb': 0.3, 'wnb': 0.06, 'lnd': 0.5, 'wnd': 0.1})
else:
    completed('card_completed', f'{COMPLETED} (dw, rsh, temp, wk1, wk2, wn0, wnb, wphi, wua0, wvfb, wvof0; the other sensitivities to the width are held by the card_completed cells at 2 um; {UNREAD} the rest): {CURVE}', 0.1, 0.0, {}, params=geo(nrd=2.0, nrs=3.0), sweep='.dc v1 0 3 0.01')
    completed('card_completed_narrow', f'{NARROW} and vds = 3 V, where the sensitivities to the width weigh 25 times more than at 50 um (weta0, wmu3g, wmu40, wmu4g, wmus0, wnd, wu10, wub0, wvglow, wvofd)', 3.0, 0.0, {})
    completed('card_completed_body', f'{NARROW}, vds = 0.1 V and vbs = -2 V: the sensitivities to the width of the bulk terms of the linear region (wmu0b, wmu20, wmu2b, wmu30, wmu3b, wmu4b, wmusb, wu1d, wuab, wubb, wvghigh, wvofb)', 0.1, -2.0,
              {'wmu0b': 11.0, 'wmusb': 5.0, 'wmu20': -0.4, 'wmu2b': 0.15, 'wmu30': 18.0, 'wmu3b': 1.2, 'wmu4b': 0.13, 'wuab': 0.002, 'wubb': 0.0006, 'wu1d': 0.6, 'wvofb': -0.3, 'wvghigh': 0.05})
    completed('card_completed_impact', f'{NARROW}, vds = 5 V and vbs = -2 V: the sensitivities to the width of the impact ionization and of the saturation (wai0, waib, wbi0, wbib, wetab, wmu2g, wu1b)', 5.0, -2.0,
              {'wmu2g': 0.2, 'wu1b': 0.04, 'wetab': 0.0002, 'wai0': 64.0, 'waib': 39.0, 'wbi0': -7.0, 'wbib': 1.0})
if level == 2:
    transfer('bias_bounds', 'the default vbb = 5: b2eval.c evaluates every bulk-source voltage at 2 vbb = 10 V; the transfer curve at vds = 3 V and vbs = -1 V', 3.0, -1.0, geo(), cards={'nmos_default_bounds': ('nmos', {'vbb': 5.0, 'vgg': 2.0, 'vdd': 1.0})})
if level == 2:
    output('output_spline_window', 'the output curve of an n-channel BSIM2 transistor from vds = 0 at vgs = 0.75 V, about 0.05 V above its threshold of 0.70 V: inside the spline window between vglow and vghigh, where b2eval.c takes the root of 1 - Exp1, which is 0 at vds = 0 and has a finite derivative there', 0.75, geo(), sweep='.dc v2 0 3 0.05')
for c in cases:
    if level == 2 and c.name in ('body_forward', 'geometry_short_wide'):
        c.options = TIGHT_DC  # its answer moves by more than 0.3 bound with ngspice's default tolerance
    write(c)
reasons = [
    ('the channel and the flicker noise', 'noise', f'ngspice-47 reads inst->B{level}gm and inst->B{level}cd in b{level}noi.c 91 and 98, which bsim{level}def.h defines as indices of the state vector (B{level}states+ 7, B{level}states+ 4): its channel and flicker noise are of an integer index, so it gives no reference; deviation BSIM-1 of deviations.md (interface page decision 8). The library holds 8/3 k T |gm| m and kf m |cd|^af / (f weff leff cox^2) in the_bsim{level}_channel_and_flicker_noise_equal_their_closed_forms; the resistances are the cell noise_resistances'),
    ('the circuit of gate_ac with the drain supply at -5 V: the drain and the source exchanged in AC', 'ac', f'measured at reltol = 1e-10, abstol = 1e-16, vntol = 1e-13 (steps of 1 mV and 10 mV agreeing), the AC gain of ngspice-47 at 10 Hz is not the slope of its own DC there: {"0.028622 against 0.029063 (1.5 %)" if level == 1 else "0.177892 against 0.178649 (0.42 %)"}, v(d) = {"-0.681" if level == 1 else "-0.518"} V. The cause is the forward body bias the reverse mode reaches (the bulk-drain junction at +0.68 V): {"b1eval.c 187-196 holds Vpb = Phi for vbs >= 0 yet keeps dVthdVbs = K2 - 0.5 K1 / SqrtVpb" if level == 1 else "b2eval.c 83-84 writes dVth_dVb with + k2 where the forward-body branch of 68-73 needs - k2 dPhisb_dVb"}; deviation BSIM-{4 if level == 1 else 5} of deviations.md (ngspice bugs): the library holds its AC to its DC by the_reverse_bsim_ac_gain_is_the_slope_of_its_dc'),
] + ([
    ('the circuit of gate_ac with the bulk at -1 V: saturation under reverse body bias in AC', 'ac', 'measured at reltol = 1e-10, abstol = 1e-16, vntol = 1e-13, the AC gain of ngspice-47 at 10 Hz is not the slope of its own DC there, by the same factor 0.8927 from the gate (-4.9219 against -5.5134) and from the bulk (-1.4232 against -1.5943); at vbs = 0 they agree (-4.23150 against -4.23148). The output conductance is negative there (the DC slope of v(d) against the drain supply is 1.120, so gds R = -0.107) and b2eval.c 386 clamps gds at 1e-20 in the stamps (its AC gain from the supply is 1.0000); deviation BSIM-6 of deviations.md (ngspice bugs): the library holds its AC to its DC by the_reverse_body_biased_bsim2_ac_gain_is_the_slope_of_its_dc on analytic/bsim2_body_bias'),
] if level == 2 else []) + [
    ('a sensitivity analysis', 'sens', 'the sens_* parameters are a design 3.9 sens row: no param'),
]
lines = open(f'{ROOT}/bsim{level}/matrix.toml').read().rstrip('\n').split('\n')
lines[0:2] = [f'# The parity matrix of the BSIM{level} transistor (design §6.2): the library\'s Bsim{level} against ngspice-47\'s level {3+level}', f'# with the card of ngspice\'s `tests/bsim{level}/test.cir`: the smoke twins of T9{5+level}, then the matrix of T98.']
lines.append('')
lines += matrix(cases, level, '')[1:]
for condition, analysis, reason in reasons:
    lines += ['[[cell]]', f'condition = "{condition}"', f'analysis = "{analysis}"', f'reason = "{reason}"', '']
open(f'{ROOT}/bsim{level}/matrix.toml', 'w').write('\n'.join(lines).rstrip('\n') + '\n')
print(len(cases))
