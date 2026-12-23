"""Writes the BSIM1 and BSIM2 twins: each case a .cir with ngspice's test card and a .msl with the alias of that card."""
import re, sys, os
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.environ.get('GENROOT', os.path.normpath(os.path.join(HERE, '../../../../../crates/piperine-parity/tests/spice/bsim')))
NG = os.environ.get('NGSPICE_TESTS', os.path.expanduser('~/Git/ngspice-47/tests'))

def card(level):
    text = open(f'{NG}/bsim{level}/test.cir').read()
    start = text.lower().index('.model')
    body = text[start:text.upper().index('.END', start)]
    lines = [l for l in body.split('\n')[1:] if l.strip().startswith('+')]
    joined = ' '.join(l.strip()[1:] for l in lines)
    pairs = re.findall(r'([A-Za-z0-9]+)\s*=\s*([-+0-9.Ee]+)', joined)
    out = []
    for k, v in pairs:
        k = k.lower()
        if k == 'level':
            continue
        out.append((k, float(v)))
    return out

def literal(x):
    r = repr(float(x))
    return r

def msl_value(level, name, value):
    if level == 1 and name == 'xpart':
        return 'true' if value != 0.0 else 'false'
    return literal(value)

def merged(level, extra):
    items = dict(card(level))
    items.update(extra)
    return [(k, v) for k, v in items.items() if v is not None]

def cir_card(level, name, polarity, extra):
    items = merged(level, extra)
    parts = ' '.join(f'{k}={v!r}' if isinstance(v, float) else f'{k}={v}' for k, v in items)
    return f'.model {name} {polarity} (level={3 + level} {parts})'

def alias(level, name, polarity, extra):
    module = f'Bsim{level}'
    items = merged(level, extra)
    fields = ', '.join([f'polarity: MosfetPolarity::{polarity.capitalize()}'] + [f'{k}: {msl_value(level, k, v)}' for k, v in items])
    return f'/// The card `{name}` of the twins: ngspice-47\'s `tests/bsim{level}/test.cir`' + (' with ' + ', '.join(f'`{k}`' if v is not None else f'no `{k}`' for k, v in extra.items()) if extra else '') + f', {polarity}.\nalias {camel(name)} = {module} {{ {fields} }};\n'

def camel(name):
    return ''.join(p.capitalize() for p in name.split('_'))

INSTANCE_NAMES = {'as': 'as_'}

def instance_msl(params):
    def value(k, v):
        if k in ('vds', 'vgs', 'vbs', 'm'):
            return f'Some({literal(v)})'
        if k == 'off':
            return 'true'
        return literal(v)
    return ', '.join(f'{INSTANCE_NAMES.get(k, k)}: {value(k, v)}' for k, v in params.items())

def instance_cir(params):
    out = []
    ic = []
    for k, v in params.items():
        if k == 'off':
            out.append('off')
        else:
            out.append(f'{k}={v!r}')
    return ' '.join(out)

class Case:
    def __init__(self, level, stage, name, condition, analysis, quantities, contract, elements, analysis_line, cards, options=None, signals=None, extra_cells=None):
        self.__dict__.update(locals())

def element_lines(case):
    cir = []
    msl = []
    for kind, name, nodes, value in case.elements:
        if kind == 'V':
            dc, ac = value if isinstance(value, tuple) else (value, None)
            cir.append(f'{name.upper()} {nodes[0]} {nodes[1]} DC {dc!r}' + (f' AC {ac!r}' if ac is not None else ''))
            msl.append(f'    let {name} = Source {{ dc: {literal(dc)}' + (f', ac: {literal(ac)}' if ac is not None else '') + f' }}({n(nodes[0])}, {n(nodes[1])});')
        elif kind == 'VPULSE':
            cir.append(f'{name.upper()} {nodes[0]} {nodes[1]} PULSE({" ".join(repr(x) for x in value)})')
            msl.append(f'    let {name} = VoltageSource({n(nodes[0])}, {n(nodes[1])}) {{ waveform: pulse {{ v1: {literal(value[0])}, v2: {literal(value[1])}, td: {literal(value[2])}, tr: {literal(value[3])}, tf: {literal(value[4])}, pw: Some({literal(value[5])}), per: Some({literal(value[6])}) }} }};')
        elif kind == 'R':
            cir.append(f'{name.upper()} {nodes[0]} {nodes[1]} {value!r}')
            msl.append(f'    let {name} = Resistor {{ r: {literal(value)} }}({n(nodes[0])}, {n(nodes[1])});')
        elif kind == 'C':
            c, ic = value if isinstance(value, tuple) else (value, None)
            cir.append(f'{name.upper()} {nodes[0]} {nodes[1]} {c!r}' + (f' ic={ic!r}' if ic is not None else ''))
            msl.append(f'    let {name} = Capacitor {{ c: {literal(c)}' + (f', ic: Some({literal(ic)})' if ic is not None else '') + f' }}({n(nodes[0])}, {n(nodes[1])});')
        elif kind == 'M':
            cardname, params = value
            cir.append(f'{name.upper()} {" ".join(nodes)} {cardname} {instance_cir(params)}'.rstrip())
            body = instance_msl(params)
            msl.append(f'    let {name} = {camel(cardname)} {{ {body} }}({", ".join(n(x) for x in nodes)});' if body else f'    let {name} = {camel(cardname)} {{}}({", ".join(n(x) for x in nodes)});')
    return cir, msl

def n(node):
    return 'gnd' if node == '0' else node

def write(case):
    directory = f'{ROOT}/bsim{case.level}'
    os.makedirs(directory, exist_ok=True)
    cir, msl = element_lines(case)
    nodes = []
    for kind, name, ns, value in case.elements:
        for x in ns:
            if x != '0' and x not in nodes:
                nodes.append(x)
    cards = [cir_card(case.level, c, p, e) for c, (p, e) in case.cards.items()]
    with open(f'{directory}/{case.name}.cir', 'w') as f:
        f.write(f'* {case.condition}\n')
        f.write('\n'.join(cir) + '\n')
        f.write('\n'.join(cards) + '\n')
        if case.options:
            f.write(case.options + '\n')
        f.write(case.analysis_line + '\n.end\n')
    aliases = ''.join(alias(case.level, c, p, e) for c, (p, e) in case.cards.items())
    with open(f'{directory}/{case.name}.msl', 'w') as f:
        f.write(f'//! Twin of `{case.name}.cir`: {case.condition}.\n')
        f.write('mod devices;\nuse devices::*;\n')
        kinds = {kind for kind, _, _, _ in case.elements}
        if 'C' in kinds:
            f.write('use std::spice::passive::Capacitor;\n')
        if 'VPULSE' in kinds:
            f.write('use std::spice::source::{VoltageSource, pulse};\n')
        f.write(f'use std::spice::bsim::{{Bsim{case.level}, MosfetPolarity}};\n\n')
        f.write(aliases + '\n')
        f.write(f'/// The twin.\nmodule {camel(case.name)}() {{\n')
        for x in nodes:
            f.write(f'    signal {x}: Electrical;\n')
        f.write('\n'.join(msl) + '\n}\n')

def matrix(cases, level, header):
    lines = [header]
    for c in cases:
        cells = c.extra_cells or [(c.condition, c.contract)]
        for condition, contract in cells:
            lines.append('[[cell]]')
            lines.append(f'condition = "{condition}"')
            lines.append(f'analysis = "{c.analysis}"')
            lines.append(f'case = "{c.name}"')
            lines.append('quantities = [' + ', '.join(f'"{q}"' for q in c.quantities) + ']')
            lines.append(f'contract = "{contract}"')
            lines.append('')
    return lines
