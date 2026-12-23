"""Writes the Bsim3 parity twins (T104): one .cir, one .msl and one matrix.toml row per cell, from one table of cards.

The two files of a twin carry the same card: the ngspice regression card of tests/bsim3 (defaults dropped on both sides,
so that no twin sets a param to its default) with the changes of the cell. Run with python3; it rewrites the matrix
directory crates/piperine-parity/tests/spice/bsim/bsim3 (devices.msl aside) and prints the params no twin sets.
"""
import re, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
MSL = ROOT / 'crates/piperine-language/std/spice/bsim/bsim3.msl'
OUT = ROOT / 'crates/piperine-parity/tests/spice/bsim/bsim3'

def params():
    text = MSL.read_text()
    body = text[text.index('pub module Bsim3'):]
    body = body[:body.index('\n}\n')]
    found = {}
    for line in body.split('\n'):
        m = re.match(r'^    ([a-z_0-9]+): (.*);$', line)
        if not m or line.strip().startswith('let ') or line.strip().startswith('signal '):
            continue
        name, rest = m.group(1), m.group(2)
        rest = rest.split(' where ')[0]
        if ' = ' in rest:
            kind, default = rest.split(' = ', 1)
        else:
            kind, default = rest, None
        found[name] = (kind.strip(), default.strip() if default else None)
    return found

PARAMS = params()

def number(text):
    try:
        return float(text)
    except (TypeError, ValueError):
        return None

def msl_value(name, value):
    kind, _ = PARAMS[name]
    if kind == 'f64':
        return float_text(value)
    if kind == 'Option<f64>':
        return f'Some({float_text(value)})'
    if kind == 'i32':
        return str(int(float(value)))
    if kind == 'bool':
        return 'true' if value else 'false'
    raise ValueError(name)

def float_text(value):
    text = repr(float(value)).replace('e+', 'e')
    return text

def is_default(name, value):
    kind, default = PARAMS[name]
    if default is None:
        return False
    if kind == 'bool':
        return (default == 'true') == bool(value)
    d = number(default)
    return d is not None and d == float(value)

def card_text(card):
    """The ngspice card text and the MSL alias body, defaults dropped on both sides."""
    kept = {k: v for k, v in card.items() if k != 'polarity' and not is_default(k, v)}
    return kept

BASE = dict(
    binunit=1, paramchk=1, mobmod=1, capmod=3, acnqsmod=0, noimod=1, tnom=27, nch=1.7e17, tox=1.5e-08, toxm=1.5e-08,
    wint=0.0, lint=0.0, ll=0.0, wl=0.0, lln=1.0, wln=1.0, lw=0.0, ww=0.0, lwn=1.0, wwn=1.0, lwl=0.0, wwl=0.0, xpart=0.0,
    xl=-30e-09, vth0=0.7, k1=0.5, k2=0.0, k3=80.0, k3b=0.0, w0=2.5e-06, dvt0=2.2, dvt1=0.53, dvt2=-0.032, nlx=1.74e-07,
    dvt0w=0.0, dvt1w=5.3e6, dvt2w=-0.032, dsub=0.56, xj=1.5e-07, ngate=0.0, cdsc=2.4e-04, cdscb=0.0, cdscd=0.0, cit=0.0,
    voff=-0.08, nfactor=1.0, eta0=0.08, etab=-0.07, vfb=-0.55, u0=670.0, ua=2.25e-09, ub=5.87e-19, uc=-4.65e-11, vsat=8e04,
    a0=1.0, ags=0.0, a1=0.0, a2=1.0, b0=0.0, b1=0.0, keta=-0.047, dwg=0.0, dwb=0.0, pclm=1.3, pdiblc1=0.39, pdiblc2=0.0086,
    pdiblcb=0.0, drout=0.56, pvag=0.0, delta=0.01, pscbe1=4.24e8, pscbe2=1e-05, rsh=10.0, rdsw=100.0, prwg=0.0, prwb=0.0,
    wr=1.0, alpha0=0.0, alpha1=0.0, beta0=30.0, cgbo=0.0, cgdl=2e-10, cgsl=2e-10, ckappa=0.6, acde=1.0, moin=15.0, noff=0.9,
    voffcv=0.02, kt1=-0.11, kt1l=0.0, kt2=-0.022, ute=-1.48, ua1=4.31e-09, ub1=-7.61e-18, uc1=-5.6e-11, prt=0.0, at=3.3e04,
    ijth=0.1, js=0.0001, jsw=0.0, pb=1.0, cj=0.0005, mj=0.5, pbsw=1.0, cjsw=5e-10, mjsw=0.33, pbswg=1.0, cjswg=5e-10,
    mjswg=0.33, tpb=0.005, tcj=0.001, tpbsw=0.005, tcjsw=0.001, tpbswg=0.005, tcjswg=0.001, xti=3.0,
)
NMOS = dict(BASE, polarity='nmos')
PMOS = dict(BASE, polarity='pmos', vth0=-0.7, u0=250.0)

def with_card(card, **changes):
    merged = dict(card)
    merged.update(changes)
    return merged

class Device:
    """One transistor of a twin: its name, nodes, card and instance params."""
    def __init__(self, name, nodes, card, instance):
        self.name, self.nodes, self.card, self.instance = name, nodes, card, instance

ELM_TERMS = ['elm', 'lelm', 'welm', 'pelm']
# The params the factor of `tconst_factor` reads off a card as their defaults: one that moves leff, leffCV or the sized nlx
LENGTH_OFFSETS = ['ll', 'lw', 'lwl', 'llc', 'lwc', 'lwlc', 'lnlx', 'wnlx', 'pnlx']

def tconst_factor(card, instance):
    """The factor sqrt(1 + nlx/leff) / leffCV^2 of deviation BSIM3-3 when the device runs a charge node or the AC NQS model,
    else None: ngspice's instance tconst (b3temp.c 802-803) divides by that root where leffCV^2 is meant (620-621), so the
    ngspice card writes every elm term times the factor and ngspice's tconst is the one the twin computes."""
    if not instance.get('nqsmod') and not card.get('acnqsmod'):
        return None
    for name in LENGTH_OFFSETS:
        if card.get(name, 0.0) != 0.0:
            raise ValueError(f'tconst_factor reads no {name}')
    lint = card.get('lint', 0.0)
    leff = instance['l'] + card.get('xl', 0.0) - 2.0 * lint
    leff_cv = instance['l'] + card.get('xl', 0.0) - 2.0 * card.get('dlc', lint)
    return (1.0 + card.get('nlx', 1.74e-7) / leff) ** 0.5 / leff_cv ** 2

def ngspice_card(kept, factor):
    """The params the ngspice card writes: `kept`, with every elm term times `factor` when there is one (`elm` written even
    at its default)."""
    if factor is None:
        return kept
    scaled = dict(kept)
    scaled.setdefault('elm', number(PARAMS['elm'][1]))
    for name in ELM_TERMS:
        if name in scaled:
            scaled[name] = scaled[name] * factor
    return scaled

def write_twin(case, condition, elements, devices, analysis_card, options, held=()):
    nodes = set()
    cir = [f'* {condition}']
    factors = {tconst_factor(device.card, device.instance) for device in devices} - {None}
    if len(factors) > 1:
        raise ValueError(f'{case}: one tconst factor per twin')
    for factor in factors:
        cir.append(f"* the card writes elm (and lelm, welm, pelm) times sqrt(1 + nlx/leff) / leffCV^2 = {factor:.9e}: ngspice's "
                   "instance tconst (b3temp.c 802-803) divides by that root where leffCV^2 is meant, so the card makes ngspice's "
                   "tconst the one the twin computes (deviation BSIM3-3)")
    msl_lines = []
    cards_seen = {}
    for kind, name, a, b, value in elements:
        nodes.update([a, b])
    for device in devices:
        nodes.update(device.nodes)
    for kind, name, a, b, value in elements:
        if kind == 'V':
            dc, ac, pulse = value
            text = f'{name.upper()} {a} {b} DC {dc}'
            if ac:
                text += f' AC {ac}'
            if pulse:
                text = f'{name.upper()} {a} {b} PULSE({" ".join(str(x) for x in pulse)})'
            cir.append(text)
            if pulse:
                v1, v2, td, tr, tf, pw, per = pulse
                msl_lines.append(f'    let {name} = VoltageSource({node(a)}, {node(b)}) {{ waveform: pulse {{ v1: {float_text(v1)}, v2: {float_text(v2)}, td: {td}, tr: {tr}, tf: {tf}, pw: Some({pw}), per: Some({per}) }} }};')
            else:
                fields = f'dc: {float_text(dc)}' + (f', ac: {float_text(ac)}' if ac else '')
                msl_lines.append(f'    let {name} = Source {{ {fields} }}({node(a)}, {node(b)});')
        elif kind == 'R':
            cir.append(f'{name.upper()} {a} {b} {value}')
            module = 'NoisyResistor' if analysis_card.startswith('.noise') else 'Resistor'
            msl_lines.append(f'    let {name} = {module} {{ r: {float_text(value)} }}({node(a)}, {node(b)});')
        elif kind == 'C':
            cir.append(f'{name.upper()} {a} {b} {value}')
            msl_lines.append(f'    let {name} = Capacitor {{ c: {float_text(value)} }}({node(a)}, {node(b)});')
    models = []
    aliases = []
    for device in devices:
        kept = card_text(device.card)
        factor = tconst_factor(device.card, device.instance)
        key = (device.card['polarity'], tuple(sorted(kept.items())), factor)
        if key not in cards_seen:
            label = device.card['polarity'][0] + 'card' + (str(len(cards_seen)) if cards_seen else '')
            alias = 'Card' if not cards_seen else f'Card{len(cards_seen)}'
            cards_seen[key] = (label, alias)
            ng = ' '.join(f'{ngspice_model_name(k)}={ng_value(v)}' for k, v in ngspice_card(kept, factor).items())
            models.append(f'.model {label} {device.card["polarity"]} (level=8 version=3.3.0 {ng})')
            fields = []
            if device.card['polarity'] == 'pmos':
                fields.append('polarity: MosfetPolarity::Pmos')
            fields += [f'{k}: {msl_value(k, v)}' for k, v in kept.items()]
            aliases.append(f'/// The card `{label}` of `{case}.cir`.\nalias {alias} = Bsim3 {{ {", ".join(fields)} }};')
        label, alias = cards_seen[key]
        instance = {k: v for k, v in device.instance.items()}
        ng_instance = ' '.join(f'{ngspice_instance_name(k)}={ng_value(v)}' if not isinstance(v, bool) else k for k, v in instance.items())
        cir.append(f'{device.name.upper()} {" ".join(device.nodes)} {label} {ng_instance}'.rstrip())
        fields = ', '.join(f'{k}: {msl_value(k, v)}' for k, v in instance.items())
        msl_lines.append(f'    let {device.name} = {alias} {{ {fields} }}({", ".join(node(n) for n in device.nodes)});')
    cir += models
    for option in options:
        cir.append(option)
    cir.append(analysis_card)
    cir.append('.end')
    signals = sorted(n for n in nodes if n != '0')
    module_name = ''.join(part.capitalize() for part in case.split('_'))
    uses = ['mod devices;', 'use devices::*;', 'use std::spice::bsim::Bsim3;']
    if any(d.card['polarity'] == 'pmos' for d in devices):
        uses.append('use std::spice::mosfet::MosfetPolarity;')
    if any(e[0] == 'V' and e[4][2] for e in elements):
        uses.append('use std::spice::source::{VoltageSource, pulse};')
    msl = [f'//! Twin of `{case}.cir`: {condition}.'] + uses + [''] + aliases + ['', f'module {module_name}() {{']
    for s in signals:
        initial = ' = 0.0' if s in held else ''
        msl.append(f'    signal {node(s)}: Electrical{initial};')
    msl += msl_lines + ['}']
    (OUT / f'{case}.cir').write_text('\n'.join(cir) + '\n')
    (OUT / f'{case}.msl').write_text('\n'.join(msl) + '\n')

RESERVED = {'out', 'in', 'mod', 'use', 'let', 'fn', 'as', 'gnd'}

def node(name):
    if name == '0':
        return 'gnd'
    return f'r#{name}' if name in RESERVED else name

def ngspice_model_name(name):
    """The name ngspice reads for a model param: `pub_` (a keyword renamed, design 3.2 rule 3) is `pub`."""
    return 'pub' if name == 'pub_' else name

def ngspice_instance_name(name):
    return 'as' if name == 'as_' else name

def ng_value(value):
    return float_text(value) if isinstance(value, float) else str(value)

SKIPPED_BASES = {'l', 'w', 'wl', 'wlc'}

def binned_terms(card):
    """Every length, width and cross term of a binned parameter whose value on `card` (or default) is not zero: 1 %, 1 % and
    0.1 % of it, so that each term moves the sized value a little and every one is set by a twin."""
    terms = {}
    for name in PARAMS:
        base = 'ub' if name == 'pub_' else name[1:]
        if name[0] not in 'lwp' or base in SKIPPED_BASES or base not in PARAMS or name in ('lwlc', 'wwlc'):
            continue
        if name != 'pub_' and name[1:] != base:
            continue
        value = card.get(base)
        if value is None:
            value = number(PARAMS[base][1])
        if not value:
            continue
        share = 0.001 if name[0] == 'p' else 0.01
        terms[name] = share * value
    return terms

CELLS = []
ROWS = []

# ngspice's own tolerance of 1e-3 leaves a golden up to a whole bound of the contract off its solution
TIGHT = '.options reltol=1e-6 abstol=1e-15 vntol=1e-9 itl1=5000 itl2=500'

def cell(case, condition, analysis, quantities, contract, elements, devices, analysis_card, options=(), held=()):
    if analysis != 'tran':
        options = (*options, TIGHT)
    write_twin(case, condition, elements, devices, analysis_card, options, held)
    quoted = ', '.join(f'"{q}"' for q in quantities)
    ROWS.append(f'[[cell]]\ncondition = "{condition}"\nanalysis = "{analysis}"\ncase = "{case}"\nquantities = [{quoted}]\ncontract = "{contract}"\n')

def refused(condition, analysis, reason):
    ROWS.append(f'[[cell]]\ncondition = "{condition}"\nanalysis = "{analysis}"\nreason = "{reason}"\n')

def closed_form(case, condition, analysis, elements, devices, analysis_card, reason):
    """A twin held by a closed-form test of `tests/parity/spice/bsim.rs`, not by ngspice: its row is a reason."""
    write_twin(case, condition, elements, devices, analysis_card, ())
    refused(condition, analysis, reason)

def V(name, a, b, dc=0.0, ac=0.0, pulse=None):
    return ('V', name, a, b, (dc, ac, pulse))

def R(name, a, b, r):
    return ('R', name, a, b, r)

def C(name, a, b, c):
    return ('C', name, a, b, c)

WIDE = dict(w=10e-6, l=1e-6)

def gate_sweep(case, condition, card, vd, vb, start, stop, step, instance=WIDE, options=()):
    sign = -1.0 if card['polarity'] == 'pmos' else 1.0
    cell(case, condition, 'dc', ['i(v2)'], 'DC_CURRENT',
         [V('v1', 'g', '0', 0.0), V('v2', 'd', '0', sign * vd), V('v3', 'b', '0', sign * vb)],
         [Device('m1', ['d', 'g', '0', 'b'], card, instance)], f'.dc V1 {sign * start} {sign * stop} {sign * step}', options)

def drain_sweep(case, condition, card, vg, vb, start, stop, step, instance=WIDE, options=()):
    sign = -1.0 if card['polarity'] == 'pmos' else 1.0
    cell(case, condition, 'dc', ['i(v1)'], 'DC_CURRENT',
         [V('v1', 'd', '0', 0.0), V('v2', 'g', '0', sign * vg), V('v3', 'b', '0', sign * vb)],
         [Device('m1', ['d', 'g', '0', 'b'], card, instance)], f'.dc V1 {sign * start} {sign * stop} {sign * step}', options)

def bulk_sweep(case, condition, card, instance=WIDE, stop=0.8, quantities=('i(v1)',), options=()):
    cell(case, condition, 'dc', list(quantities), 'DC_CURRENT',
         [V('v1', 'b', '0', 0.0), V('v2', 'g', '0', 0.0), V('v3', 'd', '0', 0.0)],
         [Device('m1', ['d', 'g', '0', 'b'], card, instance)], f'.dc V1 -2.0 {stop} 0.05', options)

def ac_cell(case, condition, card, vg, vd, vb=0.0, instance=WIDE, contract='AC_MAGNITUDE', options=()):
    sign = -1.0 if card['polarity'] == 'pmos' else 1.0
    cell(case, condition, 'ac', ['v(g)', 'v(d)'], contract,
         [V('v1', 'vg', '0', sign * vg, 1.0), R('rg', 'vg', 'g', 100000.0), V('v2', 'vdd', '0', sign * vd), R('rd', 'vdd', 'd', 1000.0), V('v3', 'b', '0', sign * vb)],
         [Device('m1', ['d', 'g', '0', 'b'], card, instance)], '.ac dec 10 1e6 1e10', options)

def bulk_ac_cell(case, condition, card, vb, vd, instance, options=()):
    """The bulk driven in AC through 10 kOhm at `vb`, the drain held at `vd`, gate and source at 0: both junctions and the
    gate-bulk capacitance load the bulk node."""
    cell(case, condition, 'ac', ['v(b)'], 'AC_MAGNITUDE',
         [V('v1', 'vin', '0', vb, 1.0), R('r1', 'vin', 'b', 10000.0), V('v2', 'd', '0', vd), V('v3', 'g', '0', 0.0)],
         [Device('m1', ['d', 'g', '0', 'b'], card, instance)], '.ac dec 10 1e6 1e10', options)

def drain_ac_cell(case, condition, card, vg, vb=0.0, instance=WIDE, resistance=3000.0, contract='AC_MAGNITUDE'):
    """The drain at 0 V driven in AC through `resistance`, the gate and bulk held: what the drain node sees at vds = 0."""
    sign = -1.0 if card['polarity'] == 'pmos' else 1.0
    cell(case, condition, 'ac', ['v(d)'], contract,
         [V('v1', 'vin', '0', 0.0, 1.0), R('r1', 'vin', 'd', resistance), V('v2', 'g', '0', sign * vg), V('v3', 'b', '0', sign * vb)],
         [Device('m1', ['d', 'g', '0', 'b'], card, instance)], '.ac dec 10 1e6 1e11')

def noise_cell(case, condition, card, vg=1.2, instance=dict(w=10e-6, l=0.2e-6)):
    sign = -1.0 if card['polarity'] == 'pmos' else 1.0
    cell(case, condition, 'noise', ['onoise', 'onoise_total'], 'NOISE',
         [V('v1', 'g', '0', sign * vg, 1.0), V('v2', 'vdd', '0', sign * 1.6), R('rd', 'vdd', 'd', 1000.0)],
         [Device('m1', ['d', 'g', '0', '0'], card, instance)], '.noise v(d) V1 dec 10 1e3 1e8')

def binned_shares(card, bases, share, leff, weff):
    """The length, width and cross terms of each base of `bases` that move its sized value by a share of its value on `card`
    each (`share` a number, or a dict by base with the key `*` for the rest), at the drawn `leff`, `weff` (m) with `binunit` 1
    (terms over µm): `+share` by length, `-share` by width, `+share` by the cross term, so that taking any one term away moves
    the sized value by that share."""
    terms = {}
    length, width = leff * 1e6, weff * 1e6
    for base in bases:
        value = card.get(base)
        if value is None:
            value = number(PARAMS[base][1])
        size = share.get(base, share['*']) if isinstance(share, dict) else share
        terms['l' + base] = size * value * length
        terms['w' + base] = -size * value * width
        terms['pub_' if base == 'ub' else 'p' + base] = size * value * length * width
    return terms

# The step cap of every transient deck: ngspice's answer at this cap moves less than a tenth of TRAN_VOLTAGE against a cap
# twenty times finer (R2-B1), and the twin runs at a tenth of the print step, 0.5 ps, the same cap
TRANSIENT_STEP_CAP = '0.5p'

def tran_cell(case, condition, card, instance=WIDE):
    """A gate step from 0.3 V (below the threshold, so no compared value sits at the absolute floor of the contract, where
    ngspice's step error after the corner is of its size) to 1.8 V through 10 kOhm, the drain through 1 kOhm."""
    cell(case, condition, 'tran', ['v(g)', 'v(d)'], 'TRAN_VOLTAGE',
         [V('v1', 'vg', '0', pulse=(0.3, 1.8, '0.2n', '0.1n', '0.1n', '1n', '2n')), R('rg', 'vg', 'g', 10000.0), V('v2', 'vdd', '0', 1.8), R('rd', 'vdd', 'd', 1000.0)],
         [Device('m1', ['d', 'g', '0', '0'], card, instance)], f'.tran 5p 3n 0 {TRANSIENT_STEP_CAP}')

SMALL = dict(w=0.6e-6, l=0.25e-6)
SMALL_LENGTH, SMALL_WIDTH = 0.25e-6 - 30e-9, 0.6e-6

def full_card(N):
    """The card of the coverage cells (B12): every threshold, mobility, saturation, output-resistance and substrate param
    of the drain current moved off its default, on a short narrow device where each one shows."""
    return with_card(N, cdsc=3e-4, cdscb=-5e-5, cdscd=1e-4, cit=1e-4, nfactor=1.3, xj=2e-7, vsat=9e4, a0=1.3, ags=0.5, a1=0.02, a2=0.6,
                     keta=-0.03, nsub=8e16, ngate=5e19, k2=-0.02, k3=60.0, k3b=2.0, w0=3e-6, nlx=2e-7, dvt0=2.8, dvt1=0.6, dvt2=-0.05, dvt0w=0.5,
                     dvt1w=4e6, dvt2w=-0.2, drout=0.7, ua=2.8e-9, ub=7e-19, voff=-0.1, delta=0.015, prwg=0.2, prwb=-0.5, eta0=0.1,
                     etab=-0.09, pclm=1.6, pdiblc1=0.45, pdiblc2=0.012, pdiblcb=-0.05, pscbe1=1e8, pscbe2=5e-5, pvag=0.5, wr=0.9,
                     dwg=-5e-9, dwb=5e-9, b0=2e-7, b1=3e-7, alpha0=4e-7, alpha1=2.0, beta0=8.0, rdsw=500.0, vfb=-0.5)

TEMPERATURE_CHANGES = dict(kt1=-0.15, kt1l=1e-8, kt2=-0.03, ua1=5e-9, ub1=-9e-18, uc1=-4e-10, at=4e4, ute=-1.7, prt=500.0)

DC_BASES = ['cdsc', 'cdscb', 'cdscd', 'cit', 'nfactor', 'xj', 'vsat', 'a0', 'ags', 'a1', 'a2', 'keta', 'nsub', 'nch', 'ngate', 'k1', 'k2',
            'k3', 'k3b', 'w0', 'nlx', 'dvt0', 'dvt1', 'dvt2', 'dvt0w', 'dvt1w', 'dvt2w', 'drout', 'dsub', 'vth0', 'ua', 'ub', 'uc', 'u0',
            'voff', 'delta', 'rdsw', 'prwg', 'prwb', 'wr', 'eta0', 'etab', 'pclm', 'pdiblc1', 'pdiblc2', 'pdiblcb', 'pscbe1', 'pscbe2',
            'pvag', 'dwg', 'dwb', 'b0', 'b1', 'alpha0', 'alpha1', 'beta0', 'vfb']
TEMPERATURE_BASES = ['kt1', 'kt1l', 'kt2', 'ua1', 'ub1', 'uc1', 'at', 'ute', 'prt']
CHARGE_BASES = ['cgsl', 'cgdl', 'ckappa', 'cf', 'clc', 'cle', 'acde', 'moin', 'noff', 'voffcv']
# The shares of the binned terms: a tenth moves most sized values enough; these need more to move the answer
SHARES = {'*': 0.2, 'cdscb': 0.5, 'ags': 1.5, 'a1': 2.5, 'dvt0w': 0.5, 'dvt2w': 0.5, 'ub': 0.5, 'uc': 1.5, 'delta': 0.5, 'prwg': 0.5,
          'prwb': 0.5, 'pdiblcb': 0.5, 'dwg': 0.5, 'dwb': 0.5, 'b0': 0.5, 'b1': 0.5, 'dvt1w': 0.5, 'pdiblc2': 0.5, 'uc1': 1.0, 'prt': 0.5,
          'ckappa': 0.5, 'clc': 0.5, 'cle': 0.5, 'voffcv': 1.0, 'pscbe1': 0.5, 'pscbe2': 0.5, 'alpha0': 1.0, 'alpha1': 2.0, 'beta0': 0.5,
          'vfbcv': 0.5, 'acde': 2.0, 'moin': 3.0, 'vfb': 0.5, 'noff': 1.0}
BODY_BASES = ['gamma1', 'gamma2', 'vbx', 'vbm']

def charge_card(N):
    """The card of the charge coverage cells (B13): overlaps, the CV offsets of length and width and every charge param off its
    default."""
    return with_card(N, cgso=3e-10, cgdo=3e-10, cgbo=2e-9, cf=5e-11, dlc=3e-8, dwc=2e-8, llc=1e-14, lwc=1e-14, lwlc=1e-20,
                     wlc=1e-14, wwc=5e-14, wwlc=5e-20, cgsl=3e-10, cgdl=3e-10, ckappa=0.8, clc=1e-6, cle=0.8, acde=0.4, moin=8.0,
                     noff=1.2, voffcv=0.05, vfb=-0.6)

def junction_card(N):
    """The card of the junction-capacitance cells (B13): the bottom, sidewall and gate-edge capacitances, potentials and
    gradings off their defaults."""
    return with_card(N, cj=6e-4, mj=0.45, pb=0.9, cjsw=6e-10, mjsw=0.3, pbsw=0.85, cjswg=4e-10, mjswg=0.35, pbswg=0.95)

def full_card_cells(N, P):
    """The cells of the drain-current card (B12): every threshold, mobility, saturation, output-resistance, substrate and
    temperature param off its default, and the reason row of the latch `off` does not decide."""
    full = full_card(N)
    gate_sweep('full_card_saturation', 'every drain-current param off its default, a short narrow device: id against vgs at vds = 1.8 V, vbs = -0.5 V', full, 1.8, -0.5, 0.0, 1.8, 0.1, instance=SMALL)
    gate_sweep('full_card_linear', 'every drain-current param off its default, a short narrow device: id against vgs at vds = 0.05 V, vbs = -0.5 V', full, 0.05, -0.5, 0.0, 1.8, 0.1, instance=SMALL)
    drain_sweep('full_card_output', 'every drain-current param off its default, a short narrow device: id against vds at vgs = 1.2 V, vbs = -0.5 V', full, 1.2, -0.5, 0.0, 1.8, 0.1, instance=SMALL)
    hot = with_card(full, **TEMPERATURE_CHANGES)
    gate_sweep('full_card_temperature', 'the temperature coefficients off their defaults at 100 C: id against vgs at vds = 1.8 V, vbs = -0.5 V', hot, 1.8, -0.5, 0.0, 1.8, 0.1, instance=SMALL, options=('.options temp=100.0',))
    latch(N, P)

def charge_coverage_cells(N):
    """The cells that see the junction and charge params (B13): the junction currents at a temperature, the junction
    capacitances by bias, temperature and `acm`, and every charge param off its default by charge model and region."""
    bulk_sweep('junctions_temperature', 'the junction currents at 100 C: xti, nj, js, jsw and ijth, the bulk from -2 V to 0.7 V', with_card(N, js=2e-4, jsw=1e-10, nj=1.1, xti=2.0, ijth=1e-4), dict(w=10e-6, l=1e-6, ad=2e-11, as_=2e-11, pd=24e-6, ps=24e-6), stop=0.7, options=('.options temp=100.0',))
    areas = dict(w=10e-6, l=1e-6, ad=2e-11, as_=3e-11, pd=24e-6, ps=26e-6)
    junction = junction_card(N)
    bulk_ac_cell('junction_capacitance', 'the junction capacitances, bulk at -1 V and the drain at 0.5 V: bottom, sidewall and gate edge of both junctions in AC', junction, -1.0, 0.5, areas)
    bulk_ac_cell('junction_capacitance_forward', 'the junction capacitances forward biased, the bulk at 0.3 V and the drain at 0', junction, 0.3, 0.0, areas)
    bulk_ac_cell('junction_capacitance_temperature', 'the junction capacitances at 100 C: tcj, tcjsw, tcjswg, tpb, tpbsw, tpbswg', junction, -1.0, 0.5, areas, options=('.options temp=100.0',))
    for value in (1, 2, 3, 11, 12, 13):
        instance = dict(w=10e-6, l=1e-6)
        if value in (12, 13):
            instance.update(ad=2e-11, as_=3e-11, pd=24e-6, ps=26e-6)
        bulk_ac_cell(f'junction_capacitance_acm{value}', f'the junction capacitances of the area calculation method acm = {value} in AC, bulk at -1 V', with_card(junction, acm=value, hdif=1e-6), -1.0, 0.5, instance)
    charge = charge_card(N)
    cv = dict(w=2e-6, l=0.5e-6)
    for label, (vg, vd) in dict(accumulation=(-0.5, 0.05), depletion=(0.4, 0.05), strong=(1.8, 0.05), saturation=(1.2, 1.8)).items():
        ac_cell(f'charge_card_{label}', f'every charge param off its default, capmod 3, {label} (vgs = {vg} V)', charge, vg, vd, instance=cv)
    for capmod in (1, 2):
        ac_cell(f'charge_card_capmod{capmod}', f'every charge param off its default, capmod {capmod} (vgs = 0.6 V, vds about 0.5 V)', with_card(charge, capmod=capmod), 0.6, 0.5, instance=cv)
    ac_cell('charge_card_capmod0', 'capmod 0 with vfbcv = -0.8 V, in depletion (vgs = 0)', with_card(charge, capmod=0, vfbcv=-0.8), 0.0, 0.5, instance=cv)

def default_noise_cells(N, P):
    """The noise of each polarity with `noia`, `noib`, `noic` left out (B15): the defaults that depend on the polarity."""
    noise_cell('noise_pmos_defaults', 'a pmos with noimod = 2 and noia, noib, noic left out: the defaults of a pmos', with_card(P, noimod=2, ef=1.1))
    noise_cell('noise_nmos_defaults', 'an nmos with noimod = 2 and noia, noib, noic left out: the defaults of an nmos', with_card(N, noimod=2, ef=1.1))

def binned_cells(N):
    """The binned terms (B14), each sized so that taking it away moves the answer: the drain current, the temperature
    coefficients, the body effect (`k1`, `k2` left out), the doping, the charges and `elm`."""
    full = full_card(N)
    hot = with_card(full, **TEMPERATURE_CHANGES)
    gate_sweep('binned_drain_current', 'the length, width and cross terms of every drain-current param, each moving its sized value by a tenth', with_card(full, **binned_shares(full, DC_BASES, SHARES, SMALL_LENGTH, SMALL_WIDTH)), 1.8, -0.5, 0.0, 1.8, 0.1, instance=SMALL)
    drain_sweep('binned_drain_output', 'the same terms seen in the output characteristic: id against vds at vgs = 1.2 V, vbs = -0.5 V', with_card(full, **binned_shares(full, DC_BASES, SHARES, SMALL_LENGTH, SMALL_WIDTH)), 1.2, -0.5, 0.0, 1.8, 0.1, instance=SMALL)
    gate_sweep('binned_temperature', 'the length, width and cross terms of the temperature coefficients at 100 C, each moving its sized value by a tenth', with_card(hot, **binned_shares(hot, TEMPERATURE_BASES, SHARES, SMALL_LENGTH, SMALL_WIDTH)), 1.8, -0.5, 0.0, 1.8, 0.1, instance=SMALL, options=('.options temp=100.0',))
    body = with_card(N, gamma1=0.6, gamma2=0.5, vbx=-1.0, vbm=-2.5)
    del body['k1']
    del body['k2']
    gate_sweep('binned_body_effect', 'k1 and k2 left out: the length, width and cross terms of gamma1, gamma2, vbx and vbm, each moving its sized value by a tenth', with_card(body, **binned_shares(body, BODY_BASES, SHARES, SMALL_LENGTH, SMALL_WIDTH)), 0.1, -1.5, 0.0, 1.8, 0.1, instance=SMALL)
    doping = with_card(N, gamma1=0.6, nsub=1e17, xt=3e-7)
    for name in ('k1', 'k2'):
        del doping[name]
    gate_sweep('body_effect_doping', 'k1, k2, gamma2 and vbx left out: gamma2 from nsub, vbx from xt, and the length, width and cross terms of nsub and xt', with_card(doping, **binned_shares(doping, ['nsub', 'xt'], SHARES, SMALL_LENGTH, SMALL_WIDTH)), 0.1, -1.5, 0.0, 1.8, 0.1, instance=SMALL)
    charge = charge_card(N)
    cv = dict(w=2e-6, l=0.5e-6)
    charge_terms = binned_shares(charge, CHARGE_BASES, SHARES, 0.5e-6 - 30e-9, 2e-6)
    for label, (vg, vd) in dict(accumulation=(-1.0, 0.05), depletion=(0.4, 0.05), linear=(1.8, 0.5)).items():
        ac_cell(f'binned_charge_{label}', f'the length, width and cross terms of every charge param, capmod 3, {label} (vgs = {vg} V)', with_card(charge, **charge_terms), vg, vd, instance=cv)
    ac_cell('binned_charge_capmod1', 'the length, width and cross terms of every charge param, capmod 1', with_card(charge, capmod=1, **binned_shares(charge, CHARGE_BASES, SHARES, 0.5e-6 - 30e-9, 2e-6)), 0.6, 0.5, instance=cv)
    # the terms of moin (capmod 3) and voffcv (capmod 1) act most in moderate inversion, where the gate-bias dependent delta
    # phi of b3ld.c 2040-2052 and the offset of VgsteffCV (1597-1610) shape the gate charge (R2-B5)
    ac_cell('binned_charge_moderate', 'the length, width and cross terms of every charge param, capmod 3, moderate inversion (vgs = 1.1 V, vds about 0.05 V)', with_card(charge, **charge_terms), 1.1, 0.05, instance=cv)
    ac_cell('binned_charge_capmod1_inversion', 'the length, width and cross terms of every charge param, capmod 1, in inversion (vgs = 1.0 V, vds about 0.5 V)', with_card(charge, capmod=1, **binned_shares(charge, CHARGE_BASES, SHARES, 0.5e-6 - 30e-9, 2e-6)), 1.0, 0.5, instance=cv)
    ac_cell('binned_charge_capmod0', 'the length, width and cross terms of vfbcv, capmod 0 in depletion', with_card(charge, capmod=0, vfbcv=-0.8, **binned_shares(with_card(charge, vfbcv=-0.8), ['vfbcv'], SHARES, 0.5e-6 - 30e-9, 2e-6)), 0.0, 0.5, instance=cv)
    tran_cell('binned_nqs', 'the length, width and cross terms of elm under nqsmod = 1, a gate step', with_card(N, elm=2.0, **binned_shares(with_card(N, elm=2.0), ['elm'], 0.1, 5e-6 - 30e-9, 10e-6)), instance=dict(w=10e-6, l=5e-6, nqsmod=1))

def latch(N, P):
    """Two cross-coupled inverters: three operating points (two stable, one metastable). `off` is path-only (spec 22.13 rule
    12), so which one a run lands on is no model value: a reason row, no twin (R2-B2)."""
    refused('off on one nmos of a latch of two cross-coupled inverters (w 2u / 4u, l 0.18u, 1.8 V): which of its operating points the run lands on', 'op',
            'off is path-only (spec 22.13 rule 12, 18 rule 5): it seeds the first Newton iterate (b3ld.c 203-215) and never selects an answer. '
            'The latch has three operating points and ngspice-47 lands by its MODEINITJCT path and gmin ladder: off on MN1 gives v(q) 1.8000 V, '
            'v(qb) 1.67e-8 V; off on MP1 the same; off on MN2 (the mirror image) and no off the metastable 0.9130 V on both. A correct module '
            'may land on another of the three, so no cell compares it; off is set by the twins safe_operating_area and safe_operating_area_pmos, '
            'where the circuit has one operating point and off moves i(vb) 7e-6 of itself')

# The five cards of the safe-operating-area bounds that b3soachk.c 36-341 reads (as the Bsim3V32 twins give them): the four
# ways of giving them, no reverse bound (vgs_max also limits the gate-bulk voltage, vbd_max the bulk-source voltage); vgb_max
# and vbs_max alone; every reverse bound without vbs_max (vbd_max limits the forward bulk-source voltage); every bound both
# ways; and vgd_max and vbd_max with their reverse bounds given, on m5 (drain on ground, gate on d, source on g), whose
# forward gate-drain and bulk-drain voltages exceed them
SAFE_OPERATING_AREA_CARDS = [
    dict(vgs_max=1.0, vgd_max=0.5, vds_max=2.0, vbd_max=2.0, lmin=1e-08, lmax=0.001, wmin=1e-08, wmax=0.001),
    dict(vgb_max=1.0, vbs_max=0.25),
    dict(vgs_max=1.0, vgsr_max=0.5, vgd_max=0.5, vgdr_max=0.5, vgb_max=1.0, vgbr_max=0.5, vds_max=5.0, vbd_max=0.25, vbsr_max=0.25, vbdr_max=2.0),
    dict(vgs_max=1.0, vgsr_max=1.0, vgd_max=1.0, vgdr_max=5.0, vgb_max=1.0, vgbr_max=0.25, vds_max=0.5, vbs_max=1.0, vbsr_max=1.0, vbd_max=5.0, vbdr_max=5.0),
    dict(vgd_max=1.0, vgdr_max=5.0, vbs_max=5.0, vbd_max=0.25, vbdr_max=5.0),
]

# The nodes (drain, gate, source, bulk) of each instance of the safe-operating-area twins: m4 has its source on g, m5 its
# drain on ground, gate on d and source on g
SAFE_OPERATING_AREA_NODES = [['d', 'g', '0', 'b'], ['d', 'g', '0', 'b'], ['d', 'g', '0', 'b'], ['d', '0', 'g', 'b'], ['0', 'd', 'g', 'b']]

def safe_operating_area(N, P):
    """The safe-operating-area twins of the record test of tests/parity/spice/bsim.rs: five cards, four, one per way of giving the
    bounds and one that reaches the forward gate-drain and bulk-drain bounds under their reverse ones, at drain 3 V, gate 2 V,
    bulk 0.5 V (m4 with its source on the gate node, m5 with its drain on ground, gate on the drain node and source on the
    gate node), every voltage negated for the p-channel.
    A bound moves no voltage or current, so the cell compares the source currents; m2 starts `off`, which on a circuit of one
    operating point changes the path and not the answer (spec 22.13 rule 12); the bin limits sit on card a, where they move
    nothing either. The decks set `.options warn=1`, under which ngspice prints the warnings the test holds the records to."""
    for case, base, sign, label in (('safe_operating_area', N, 1.0, 'n'), ('safe_operating_area_pmos', P, -1.0, 'p')):
        devices = [Device(f'm{index + 1}', SAFE_OPERATING_AREA_NODES[index], with_card(base, **bounds), dict(w=10e-6, l=10e-6, off=True) if index == 1 else dict(w=10e-6, l=10e-6))
                   for index, bounds in enumerate(SAFE_OPERATING_AREA_CARDS)]
        cell(case, f'the safe-operating-area bounds of b3soachk.c on five {label}-channel cards at one bias (vd {sign * 3.0}, vg {sign * 2.0}, vb {sign * 0.5} V; m4 has its source on g, m5 its drain on ground, gate on d and source on g): each bound moves no voltage or current, it writes a record; m2 starts off', 'op',
             ['i(vd)', 'i(vb)'], 'DC_CURRENT', [V('vd', 'd', '0', sign * 3.0), V('vg', 'g', '0', sign * 2.0), V('vb', 'b', '0', sign * 0.5)], devices, '.op',
             options=('.options warn=1',))

def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for old in OUT.glob('*.cir'):
        old.unlink()
    for old in OUT.glob('*.msl'):
        if old.name != 'devices.msl':
            old.unlink()
    N, P = NMOS, PMOS
    # smoke twins, one per polarity
    safe = dict(vgs_max=5.0, vgd_max=5.0, vgb_max=5.0, vds_max=5.0, vbs_max=5.0, vbd_max=5.0, vgsr_max=5.0, vgdr_max=5.0, vgbr_max=5.0, vbsr_max=5.0, vbdr_max=5.0)
    cell('smoke_nmos', 'smoke: an nmos of the ngspice regression card at one bias, a resistive load, the safe-operating-area bounds set and not reached', 'op', ['v(d)'], 'DC_VOLTAGE',
         [V('v1', 'g', '0', 1.2), V('v2', 'vdd', '0', 1.8), R('rd', 'vdd', 'd', 1000.0)], [Device('m1', ['d', 'g', '0', '0'], with_card(N, **safe), WIDE)], '.op')
    cell('smoke_pmos', 'smoke: a pmos of the ngspice regression card at one bias, a resistive load', 'op', ['v(d)'], 'DC_VOLTAGE',
         [V('v1', 'g', '0', -1.2), V('v2', 'vdd', '0', -1.8), R('rd', 'vdd', 'd', 1000.0)], [Device('m1', ['d', 'g', '0', '0'], P, WIDE)], '.op')
    # id-vgs at low and high vds, each at three body biases
    for index, vb in enumerate([0.0, -0.5, -1.0]):
        gate_sweep(f'transfer_low_vds_body{index}', f'id against vgs at vds = 0.05 V, vbs = {vb} V (subthreshold to strong inversion)', N, 0.05, vb, 0.0, 1.8, 0.05)
        gate_sweep(f'transfer_high_vds_body{index}', f'id against vgs at vds = 1.8 V, vbs = {vb} V', N, 1.8, vb, 0.0, 1.8, 0.05)
    gate_sweep('subthreshold', 'the subthreshold slope: id against vgs from 0 to 0.6 V at vds = 0.1 V', N, 0.1, 0.0, 0.0, 0.6, 0.01)
    # id-vds at four vgs, and at three body biases
    for vg in [0.6, 1.0, 1.4, 1.8]:
        drain_sweep(f'output_vgs{int(vg * 10)}', f'id against vds at vgs = {vg} V: linear to saturation, the output resistance', N, vg, 0.0, 0.0, 1.8, 0.05)
    for index, vb in enumerate([-0.5, -1.0], start=1):
        drain_sweep(f'output_body{index}', f'id against vds at vgs = 1.2 V, vbs = {vb} V', N, 1.2, vb, 0.0, 1.8, 0.05)
    drain_sweep('reverse_mode', 'the reverse mode: vds from -1.8 V to 0 at vgs = 1.2 V, the source and drain swap', N, 1.2, 0.0, -1.8, 0.0, 0.05)
    gate_sweep('pmos_transfer', 'a pmos: id against vgs at vds = -1.8 V', P, 1.8, 0.0, 0.0, 1.8, 0.05)
    drain_sweep('pmos_output', 'a pmos: id against vds at vgs = -1.2 V', P, 1.2, 0.0, 0.0, 1.8, 0.05)
    # junction diodes forward and reverse
    bulk_sweep('junctions', 'the source and drain junctions from -2 V to 0.8 V on the bulk, past ijth', with_card(N, js=2e-4, jsw=1e-10, nj=1.1, xti=2.0, mj=0.45, mjsw=0.3, ijth=1e-3), dict(w=10e-6, l=1e-6, ad=2e-11, as_=2e-11, pd=24e-6, ps=24e-6))
    # substrate current and output-resistance terms
    drain_sweep('substrate_current', 'the impact-ionization current alpha0, alpha1, beta0 and the DIBL output terms', with_card(N, alpha0=1e-6, alpha1=0.5, beta0=8.0, pdiblcb=-0.05, pvag=0.5), 1.4, 0.0, 0.0, 1.8, 0.05)
    # geometry grid
    geometry = dict(short=(0.18e-6, 10e-6), long=(10e-6, 10e-6), narrow=(1e-6, 0.5e-6), wide=(1e-6, 50e-6),
                    short_narrow=(0.18e-6, 0.5e-6), short_wide=(0.18e-6, 50e-6), long_narrow=(10e-6, 0.5e-6), long_wide=(10e-6, 50e-6))
    for name, (l, w) in geometry.items():
        gate_sweep(f'geometry_{name}', f'the geometry grid, {name.replace("_", " and ")}: l = {l} m, w = {w} m, id against vgs at vds = 1.8 V', N, 1.8, 0.0, 0.0, 1.8, 0.1, instance=dict(w=w, l=l))
    # selectors
    for value in (2, 3):
        gate_sweep(f'mobmod{value}', f'the mobility model mobmod = {value}', with_card(N, mobmod=value), 0.1, -0.5, 0.0, 1.8, 0.05)
    mobmod_other = with_card(N, mobmod=4)
    del mobmod_other['uc']
    gate_sweep('mobmod4', 'mobmod = 4, uc left out: the third form with the uc default of the first (b3ld.c 804-822, b3set.c 170)', mobmod_other, 0.1, -0.5, 0.0, 1.8, 0.05)
    # every charge model by every partition, in the linear region and in saturation (B15)
    for capmod in (0, 1, 2, 3):
        for xpart in (0.0, 0.5, 1.0):
            for region, (vg, vd) in dict(linear=(1.8, 0.05), saturation=(1.2, 1.8)).items():
                ac_cell(f'charge_capmod{capmod}_xpart{int(xpart * 10)}_{region}', f'the charge model capmod = {capmod} with the partition xpart = {xpart} in AC, {region} (vgs = {vg} V, vds about {vd} V)', with_card(N, capmod=capmod, xpart=xpart), vg, vd)
    ac_cell('charge_pmos_linear', 'a pmos in AC in the linear region (vgs = -1.8 V, vds about -0.05 V)', P, 1.8, 0.05)
    ac_cell('charge_pmos_saturation', 'a pmos in AC in saturation (vgs = -1.2 V, vds about -1.8 V)', P, 1.2, 1.8)
    ac_cell('charge_reverse_mode', 'the reverse mode in AC: the drain held below the source (vds about -0.5 V), vgs = 1.2 V', N, 1.2, -0.5)
    ac_cell('xpart_none', 'xpart below 0: no intrinsic charge, the overlaps and junctions alone', with_card(N, xpart=-1.0), 1.0, 1.8)
    for value in range(1, 7):
        extra = dict(noimod=value, kf=1e-30, af=1.2, ef=1.1) if value in (1, 4, 5) else dict(noimod=value, noia=3e20, noib=1e5, noic=-1e-12, em=3e7, ef=1.1, lintnoi=2e-8)
        noise_cell(f'noimod{value}', f'the noise model noimod = {value}: the channel thermal noise and the flicker noise', with_card(N, **extra))
    for value in (1, 2, 3, 11, 12, 13):
        instance = dict(w=10e-6, l=1e-6)
        card = with_card(N, acm=value, hdif=1e-6, js=1e-4, jsw=1e-10, rsh=20.0)
        if value in (12, 13):
            instance.update(ad=2e-11, as_=2e-11, pd=24e-6, ps=24e-6)
        bulk_sweep(f'acm{value}', f'the area calculation method acm = {value}: the junctions and series resistance', card, instance, stop=0.55 if value in (1, 11) else 0.8)
    bulk_sweep('calcacm', 'acm = 12 with calcacm = 1: areas from hdif', with_card(N, acm=12, calcacm=1, hdif=1e-6, js=1e-4, jsw=1e-10), dict(w=10e-6, l=1e-6))
    for value in (1, 2, 3):
        bulk_sweep(f'geo{value}', f'acm = 3 with the shared diffusion geo = {value}: the bulk current and the drain junction alone, to 0.7 V forward (ngspice-47 does not finish at 0.8 V)', with_card(N, acm=3, hdif=1e-6, js=1e-4, jsw=1e-10), dict(w=10e-6, l=1e-6, geo=value), stop=0.7, quantities=('i(v1)', 'i(v3)'))
    gate_sweep('paramchk_off', 'paramchk = 0: the card as given, a2 = 1.2 not replaced (b3check.c 324-333)', with_card(N, paramchk=0, a2=1.2), 1.8, 0.0, 0.0, 1.8, 0.1, instance=dict(w=1e-6, l=0.25e-6))
    gate_sweep('paramchk_on', 'paramchk = 1: a2 = 1.2 is replaced by 1 (b3check.c 324-333)', with_card(N, paramchk=1, a2=1.2), 1.8, 0.0, 0.0, 1.8, 0.1, instance=dict(w=1e-6, l=0.25e-6))
    drain_ac_cell('junction_ac_zero_bias', 'the drain and source junctions at exactly zero bias in AC (b3ld.c 2334-2337, 2384-2387: capbs and capbd are the sum of the three zero-bias capacitances), the channel off', N, 0.0, instance=dict(w=10e-6, l=1e-6, ad=2e-11, as_=2e-11, pd=24e-6, ps=24e-6), resistance=10000.0)
    drain_ac_cell('channel_ac_zero_drain', 'the channel conductance and capacitances at exactly vds = 0 in AC (b3ld.c 976-981, 2122-2127: Vdseff and VdseffCV are 0 with their drain derivative kept), the gate at 1.8 V, capmod 3', N, 1.8, instance=dict(w=10e-6, l=5e-6))
    drain_ac_cell('channel_ac_zero_drain_capmod2', 'capmod 2 at exactly vds = 0 in AC (b3ld.c 1846-1851: VdseffCV is 0 with its drain derivative kept), the gate at 1.8 V', with_card(N, capmod=2), 1.8, instance=dict(w=10e-6, l=5e-6))
    # NQS in AC and transient
    ac_cell('nqs_ac', 'the non-quasi-static charge nqsmod = 1 in AC', N, 1.0, 1.8, instance=dict(w=10e-6, l=5e-6, nqsmod=1))
    tran_cell('nqs_tran', 'the non-quasi-static charge nqsmod = 1 under a gate step, the Elmore constant elm = 2', with_card(N, elm=2.0), instance=dict(w=10e-6, l=5e-6, nqsmod=1))
    ac_cell('acnqs_ac', 'the AC non-quasi-static model acnqsmod = 1 (ngspice regression acFreq_acnqsmod) at vgs = vds = 1.8 V', with_card(N, acnqsmod=1), 1.8, 1.8, instance=dict(w=10e-6, l=5e-6))
    ac_cell('acnqs_with_nqs', 'acnqsmod = 1 with nqsmod = 1: the small-signal relaxation replaces the deficit node in AC', with_card(N, acnqsmod=1), 1.0, 1.8, instance=dict(w=10e-6, l=5e-6, nqsmod=1))
    closed_form('acnqs_common_mode', 'acnqsmod = 1 with the four terminals driven by one AC source at vgs = vds = 1.8 V: no terminal current', 'ac',
                [V('v0', 'cm', '0', 0.0, 1.0), V('vg', 'g', 'cm', 1.8), V('vd', 'd', 'cm', 1.8), V('vs', 's', 'cm', 0.0), V('vb', 'b', 'cm', 0.0)],
                [Device('m1', ['d', 'g', 's', 'b'], with_card(N, acnqsmod=1), dict(w=10e-6, l=5e-6))], '.ac dec 10 1e6 1e10',
                'ngspice-47 stamps the body column of the drain and source rows with the imaginary gmbs part of the opposite sign (b3acld.c 383, 386), so its drain current under a common-mode drive is -2 m Gmbsi, not 0: deviation BSIM3-2. The twin is held by the closed-form test the_acnqs_bsim3_carries_no_current_when_every_terminal_moves_together of tests/parity/spice/bsim.rs')
    refused("the non-quasi-static charge nqsmod = 1 against ngspice's own tconst, the card's elm as written", 'tran',
            "ngspice's instance tconst (b3temp.c 802-803) divides by the stale T0 sqrt(1 + nlx/leff) of line 784 where leffCV^2 is meant "
            "(620-621), so its relaxation rate drops the drift term and elm moves nothing (deviation BSIM3-3); the library computes the "
            "intended tconst, and the cells nqs_ac, nqs_tran, acnqs_ac, acnqs_with_nqs and binned_nqs compare it against cards whose elm "
            "terms make ngspice's tconst the intended one")
    # capacitances in AC at five biases
    for index, (vg, vd) in enumerate([(0.0, 0.0), (0.5, 0.0), (1.0, 0.05), (1.8, 0.05), (1.8, 1.8)]):
        ac_cell(f'capacitance_bias{index}', f'the overlap and intrinsic capacitances in AC at vgs = {vg} V, vds = {vd} V', N, vg, vd)
    ac_cell('capacitance_phase', 'the phase of the gate and drain in AC at vgs = 1.8 V, vds = 1.8 V', N, 1.8, 1.8, contract='AC_PHASE')
    # an inverter and a ring oscillator in transient
    # the low rail at 0.3 V, so the low output is not at the absolute floor of the contract; 0.2 ns edges and a 30 fF load,
    # so ngspice's answer does not depend on its step (R2-B1)
    cell('inverter', 'an inverter of the two polarities between 0.3 V and 2.1 V driving a 30 fF load under a pulse with 0.2 ns edges', 'tran', ['v(out)'], 'TRAN_VOLTAGE',
         [V('v1', 'vin', '0', pulse=(0.3, 2.1, '0.5n', '0.2n', '0.2n', '1n', '2.4n')), V('v2', 'vdd', '0', 2.1), V('v3', 'vss', '0', 0.3), C('cl', 'out', '0', 3e-14)],
         [Device('mn', ['out', 'vin', 'vss', 'vss'], N, dict(w=2e-6, l=0.18e-6)), Device('mp', ['out', 'vin', 'vdd', 'vdd'], P, dict(w=4e-6, l=0.18e-6))], f'.tran 5p 4n 0 {TRANSIENT_STEP_CAP}')
    stages = ['n1', 'n2', 'n3']
    devices = []
    for index, node_in in enumerate(stages):
        node_out = stages[(index + 1) % 3]
        devices.append(Device(f'mn{index + 1}', [node_out, node_in, '0', '0'], N, dict(w=2e-6, l=0.18e-6)))
        devices.append(Device(f'mp{index + 1}', [node_out, node_in, 'vdd', 'vdd'], P, dict(w=4e-6, l=0.18e-6)))
    # 100 fF a stage: a period of about 2 ns, sampled finely enough that ngspice's phase does not depend on its step (R2-B1);
    # the first nanosecond compared, not two periods, since the phase error of a ring grows with every period and over 4 ns
    # 0.1 % of u0 moved the cell 37 times the contract, where it moves the other cells about once (R3-B1)
    cell('ring_oscillator', 'a three-stage ring oscillator with 100 fF a stage started from n1 at 0 V: the first nanosecond', 'tran', ['v(n1)', 'v(n2)'], 'TRAN_VOLTAGE',
         [V('v1', 'vdd', '0', 1.8), C('c1', 'n1', '0', 1e-13), C('c2', 'n2', '0', 1e-13), C('c3', 'n3', '0', 1e-13)], devices, '.tran 1p 1n 0 0.1p', options=('.ic v(n1)=0', '.options reltol=1e-6 abstol=1e-12 vntol=1e-9 trtol=1'), held=('n1',))
    # temperatures and tnom
    for temperature in (-50.0, 150.0):
        gate_sweep(f'temperature{int(temperature)}'.replace('-', 'minus'), f'the temperature {temperature} C: kt1, kt2, ute, ua1, ub1, uc1, at and the junctions', N, 1.8, -3.0, 0.0, 1.8, 0.1, options=(f'.options temp={temperature}',))
    gate_sweep('tnom50', 'a card measured at tnom = 50 C, run at 27 C', with_card(N, tnom=50.0), 1.8, 0.0, 0.0, 1.8, 0.1)
    # a binned card
    gate_sweep('binned', 'a binned card: length, width and cross terms of vth0, k1, u0, vsat, rdsw', with_card(N, lvth0=0.01, wvth0=-0.005, pvth0=0.001, lk1=0.02, wk1=0.01, lu0=5.0, wu0=-2.0, pu0=0.5, lvsat=1000.0, wrdsw=-5.0), 1.8, 0.0, 0.0, 1.8, 0.1, instance=dict(w=2e-6, l=0.5e-6))
    gate_sweep('binunit_meters', 'binunit = 0: the binned terms read in meters', with_card(N, binunit=0, lvth0=1e-8, wvth0=-5e-9), 1.8, 0.0, 0.0, 1.8, 0.1, instance=dict(w=2e-6, l=0.5e-6))
    gate_sweep('process_terms', 'the remaining process terms at 100 C: cdscb, cdscd, cit, ags, poly depletion (ngate), k3b, dvt0w, prwg, prwb, prt, kt1l, b0, b1, dwg, dwb, the offsets of length and width and their exponents, the CV offsets, tox and the bin limits', with_card(N, cdscb=1e-5, cdscd=1e-5, cit=1e-5, ags=1.0, ngate=5e19, k3b=1.0, dvt0w=0.1, prwg=0.05, prwb=-0.2, prt=100.0, kt1l=1e-8, b0=1e-8, b1=5e-7, dwg=-1e-9, dwb=1e-9, cf=1e-10, cgso=1e-10, cgdo=1e-10, tox=1.4e-8, lint=1e-8, wint=5e-8, ll=1e-15, lw=1e-15, lwl=1e-22, wl=1e-15, ww=1e-15, wwl=1e-22, lln=1.1, wln=1.1, lwn=1.1, wwn=1.1, llc=1e-15, lwc=1e-15, lwlc=1e-22, wlc=1e-15, wwc=1e-15, wwlc=1e-22, dlc=2e-8, dwc=3e-8, lintnoi=1e-9, xw=1e-8, lmin=1e-8, lmax=1e-3, wmin=1e-8, wmax=1e-3), 1.8, -0.5, 0.0, 1.8, 0.1, instance=dict(w=0.6e-6, l=0.25e-6), options=('.options temp=100.0',))
    process = with_card(N, cdscb=1e-5, cdscd=1e-5, cit=1e-5, ags=0.02, ngate=5e20, k3b=1.0, dvt0w=0.1, prwg=0.05, prwb=-0.05, prt=10.0, kt1l=1e-9, b0=1e-8, b1=1e-7, dwg=-1e-9, dwb=1e-9, cf=1e-10, cgso=1e-10, cgdo=1e-10, tox=1.4e-8, lint=1e-8, wint=5e-8, ll=1e-15, lw=1e-15, lwl=1e-22, wl=1e-15, ww=1e-15, wwl=1e-22, lln=1.1, wln=1.1, lwn=1.1, wwn=1.1, llc=1e-15, lwc=1e-15, lwlc=1e-22, wlc=1e-15, wwc=1e-15, wwlc=1e-22, dlc=2e-8, dwc=3e-8, lintnoi=1e-9, xw=1e-8, lmin=1e-8, lmax=1e-3, wmin=1e-8, wmax=1e-3)
    gate_sweep('doping_per_cubic_metre', 'nch, lnch, ngate and lngate given in m^-3 (above the thresholds of b3mpar.c): ngspice reads each times 1e-6', with_card(N, nch=2.4e23, lnch=1e22, ngate=5e25, lngate=2e24), 1.8, -0.5, 0.0, 1.8, 0.1, instance=dict(w=10e-6, l=0.5e-6))
    body = with_card(N, gamma1=0.6, gamma2=0.5, vbx=-1.0, vbm=-2.5)
    del body['k1']
    del body['k2']
    body.update({name: value for name, value in binned_terms(body).items() if name[1:] in ('gamma1', 'gamma2', 'vbx')})
    gate_sweep('body_effect_gamma', 'k1 and k2 left out: the body effect from gamma1, gamma2, vbx and vbm', body, 0.1, -1.0, 0.0, 1.8, 0.05)
    drain_sweep('area_calculation_resistance', 'acm = 2: the series resistances of ld, ldif, rdc, rsc, the width multiplier wmlt and xw', with_card(N, acm=2, hdif=1e-6, ld=5e-8, ldif=1e-7, rd=2000.0, rs=2000.0, rdc=20.0, rsc=5.0, wmlt=0.85, xw=1e-8, rsh=20.0), 1.2, 0.0, 0.0, 1.8, 0.05)
    # the holds are between the terminals: the deck's `.ic` holds the same nodes in ngspice's operating point of the transient.
    # Without an operating point (uic) ngspice starts the inner drain and source at icvds, the drop of rsh beside them
    # the drain through 100 kOhm, so it leaves its initial 1 V in a few hundred picoseconds and not in one (R2-B1)
    cell('initial_conditions', 'the initial conditions icvds, icvgs, icvbs held at the terminals in the operating point of a transient (ngspice: .ic on the same nodes) and released, the drain through 100 kOhm', 'tran', ['v(d)', 'v(g)', 'v(b)'], 'TRAN_VOLTAGE',
         [V('v1', 'vg', '0', 1.0), R('rg', 'vg', 'g', 10000.0), V('v2', 'vdd', '0', 1.8), R('rd', 'vdd', 'd', 100000.0), V('v3', 'vb', '0', -0.5), R('rb', 'vb', 'b', 100000.0)],
         [Device('m1', ['d', 'g', '0', 'b'], N, dict(w=10e-6, l=1e-6, icvds=1.0, icvgs=1.2, icvbs=-0.2))], f'.tran 5p 2n 0 {TRANSIENT_STEP_CAP}', options=('.ic v(d)=1.0 v(g)=1.2 v(b)=-0.2',))
    cell('initial_conditions_resistive', 'icvds, icvgs, icvbs held at the terminals of a transistor that carries its drain current through 200 Ohm (nrd = nrs = 20 squares) at each end, so that the inner drain and source stand elsewhere (ngspice: .ic on the same nodes), and released', 'tran', ['v(d)', 'v(g)', 'v(b)'], 'TRAN_VOLTAGE',
         [V('v1', 'vg', '0', 1.2), R('rg', 'vg', 'g', 10000.0), V('v2', 'vdd', '0', 3.0), R('rd', 'vdd', 'd', 10000.0), V('v3', 'vb', '0', 0.0), R('rb', 'vb', 'b', 10000.0)],
         [Device('m1', ['d', 'g', '0', 'b'], N, dict(w=10e-6, l=1e-6, ad=2e-11, as_=2e-11, pd=2.4e-5, ps=2.4e-5, nrd=20.0, nrs=20.0, icvds=1.5, icvgs=1.8, icvbs=-0.4))], '.tran 1p 500p 0 0.1p', options=('.ic v(d)=1.5 v(g)=1.8 v(b)=-0.4', '.options reltol=1e-6 abstol=1e-12 vntol=1e-9 trtol=1'))
    # instance params
    drain_sweep('instance_params', 'nrd, nrs, delvto, mulu0 and the multiplier m', N, 1.2, 0.0, 0.0, 1.8, 0.1, instance=dict(w=10e-6, l=1e-6, nrd=2.0, nrs=2.0, delvto=0.05, mulu0=0.9, m=2.0))
    # ngspice's own regression decks (tests/bsim3/nmos/qaSpec), at one gate bias of each bias list
    for name, (w, l, vb) in dict(lw1=(10e-6, 1e-6, 0.0), lw1_vb1=(10e-6, 1e-6, -0.2), lw2=(10e-6, 0.2e-6, 0.0), lw3=(1e-6, 0.2e-6, 0.0), lw4=(1e-6, 1e-6, 0.0)).items():
        drain_sweep(f'regression_dc_{name}', f'ngspice tests/bsim3 dcSweep_{name}: vds from 0.1 to 1.8 V at vgs = 1.2 V', N, 1.2, vb, 0.1, 1.8, 0.1, instance=dict(w=w, l=l))
    drain_sweep('regression_dc_nrd_nrs', 'ngspice tests/bsim3 dcSweep_nrd_nrs at vgs = 1.2 V', N, 1.2, 0.0, 0.1, 1.8, 0.1, instance=dict(w=10e-6, l=1e-6, nrd=2.0, nrs=2.0))
    drain_sweep('regression_dc_pmos', 'ngspice tests/bsim3 pmos dcSweep_lw1 at vgs = -1.2 V', P, 1.2, 0.0, 0.1, 1.8, 0.1)
    ac_cell('regression_ac_mobmod', 'ngspice tests/bsim3 acFreq_mobmod: mobmod = 2 at vgs = vds = 1.8 V', with_card(N, mobmod=2), 1.8, 1.8)
    noise_cell('regression_noise1', 'ngspice tests/bsim3 noise1 at vgs = 1.4 V', with_card(N, noimod=1, kf=1e-30, af=1.2, ef=1.1), vg=1.4)
    noise_cell('regression_noise2', 'ngspice tests/bsim3 noise2 at vgs = 1.4 V', with_card(N, noimod=2, noia=1e20, noib=5e4, noic=-1.4e-12, em=4.1e7, ef=1.1), vg=1.4)
    full_card_cells(N, P)
    charge_coverage_cells(N)
    default_noise_cells(N, P)
    binned_cells(N)
    safe_operating_area(N, P)
    refused("the reported quantities of b3ask.c (id, ibs, ibd, vth, vdsat, gm, gds, gmbs, gbd, gbs, qg, qd, qb, cqg, cqd, cqb, cgg to cbs, capbd, capbs) against ngspice's @m1[...] after a plain .op", 'op',
            "needs SC3 of tasks.md: the host reads no operating-point variable of an instance (E0801) and the walker compares node voltages and source "
            "currents. ngspice-47 reports every one after a plain .op, the charges and capacitances included: dcop.c 87 loads once more with "
            "MODEINITSMSIG, which b3ld.c 177-179 counts for ChargeComputationNeeded (measured, the default card, w = 1e-05 m, l = 1e-06 m, ad = as = 2e-11 m^2, "
            "pd = ps = 24e-6 m, at vgs 3 V, vds 3.3 V, vbs 0: cgg 1.904363e-14, cgs -1.50223e-14, qg 6.732178e-14, capbd 1.223786e-14 F), so once SC3 lands this is a twin cell at .op; "
            "meanwhile the DC cells hold the currents, the AC cells the conductances and capacitances through the response")
    header = '# The parity matrix of the BSIM3v3.3.0 transistor (design §6.2): the library\'s Bsim3 against ngspice-47.\n# Written by .specs/features/spice-models/tools/bsim3_twins.py (T104); untested (2026-12-22).\n'
    (OUT / 'matrix.toml').write_text(header + '\n' + '\n'.join(ROWS))
    coverage()

def coverage():
    texts = [p.read_text() for p in OUT.glob('*.msl') if p.name != 'devices.msl']
    texts = ['\n'.join(line.split('//')[0] for line in t.split('\n')) for t in texts]
    uncovered = [name for name in PARAMS if not any(f'{name}:' in t or f'{name} :' in t for t in texts)]
    print(len(PARAMS), 'params;', len(uncovered), 'uncovered')
    print('uncovered:', ' '.join(uncovered))

main()
