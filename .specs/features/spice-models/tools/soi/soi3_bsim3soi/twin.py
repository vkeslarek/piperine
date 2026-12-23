"""Writes the twins of a parity matrix: each case a `.cir` for ngspice-47 and a `.msl` for piperine, from one description.

A case holds elements (sources, resistors, capacitors, devices, helper subcircuits), one analysis card, options, and the
cells of `matrix.toml` it feeds. Node `0` of ngspice is `gnd` in MSL; every other node keeps its name.
"""
import os, re, sys

sys.path.append(os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..')))
from claims import Claims

# ngspice's own tolerances (reltol 1e-3, abstol 1e-12, vntol 1e-6) leave a transient up to tens of times the bound from its own limit
# at the corners of a pulse: every transient deck solves each step to these
TRANSIENT_OPTIONS = '.options reltol=1e-6 abstol=1e-12 vntol=1e-9 trtol=1'
# the same for an operating point, a point of a sweep and the point a small-signal analysis stands on: ngspice's own tolerances leave a current up to
# 0.99 of the bound from the solution; the iteration limits let it end from its own Newton where it would step the sources
POINT_OPTIONS = '.options reltol=1e-6 abstol=1e-15 vntol=1e-9 itl1=5000 itl2=500'
# what a turned case says of its circuit
TURNED = '; the drain and the source of the device exchanged, so the sources of the drain drive its source'
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6))  # the repository root
NGSPICE = os.environ.get('NGSPICE_SOURCE', os.path.expanduser('~/Git/ngspice-47'))  # ngspice-47's source tree, read only

RESERVED = {'in', 'out', 'type', 'mod', 'use', 'let', 'module', 'signal', 'fn', 'if', 'else', 'match', 'for', 'analog', 'digital', 'pub', 'alias', 'const', 'where', 'as', 'gnd'}


def number(text):
    """The repr of a float written as text: one spelling on both sides."""
    value = float(text)
    return repr(value)


def msl_node(node):
    return 'gnd' if node == '0' else node


class Param:
    """A param of a module: its MSL name, its type, and how a value is written in MSL."""

    def __init__(self, name, type_, default):
        self.name, self.type, self.default = name, type_, default

    def msl(self, value):
        t = self.type
        if t == 'bool':
            return 'true' if str(value).lower() in ('1', 'true') else 'false'
        if t == 'i32':
            return str(int(float(value)))
        if t == 'Option<i32>':
            return 'Some(%d)' % int(float(value))
        if t == 'Option<f64>':
            return 'Some(%s)' % number(value)
        if t == 'f64':
            return number(value)
        return str(value)


class Card:
    """A model card: the ngspice model name, its type word and level, the MSL alias and module, and its params in order."""

    def __init__(self, spice_name, spice_type, level, alias, module, model_params, polarity_msl):
        self.spice_name, self.spice_type, self.level = spice_name, spice_type, level
        self.alias, self.module = alias, module
        self.model_params = model_params  # list of (spice_key, msl_name, value_text)
        self.polarity_msl = polarity_msl  # e.g. 'polarity: MosfetPolarity::Pmos'

    def cir(self):
        lines = ['.model %s %s level=%s' % (self.spice_name, self.spice_type, self.level)] if self.level else ['.model %s %s' % (self.spice_name, self.spice_type)]
        for key, value, _, _ in self.model_params:
            if key is None:
                continue
            text = str(value)
            integer = text.lstrip('+-').isdigit()
            lines.append('+ %s=%s' % (key, text if integer or not self.numeric(text) else number(text)))
        return lines


def _numeric(value):
    try:
        float(value)
        return True
    except ValueError:
        return False


Card.numeric = staticmethod(_numeric)


class Case:
    def __init__(self, name, title):
        self.name, self.title = name, title
        self.elements = []  # (cir_line, msl_line or None)
        self.signals = {}  # name -> nature
        self.cards = []
        self.card_params = {}  # alias -> list of msl 'name: value'
        self.card_modules = {}
        self.helpers = []  # (cir_lines, msl_lines) of subcircuits/modules
        self.uses = set()
        self.options = []
        self.point_options = POINT_OPTIONS
        self.transient_options = TRANSIENT_OPTIONS
        self.analysis = None
        self.cells = []
        self.notes = []

    def node(self, name, nature='Electrical'):
        if name != '0' and name not in self.signals:
            self.signals[name] = nature
        return msl_node(name)

    def source(self, name, p, n, dc, ac=None):
        self.node(p); self.node(n)
        cir = '%s %s %s DC %s' % (name.upper(), p, n, number(dc)) + (' AC %s' % number(ac) if ac is not None else '')
        fields = 'dc: %s' % number(dc) + (', ac: %s' % number(ac) if ac is not None else '')
        self.elements.append((cir, '    let %s = Source { %s }(%s, %s);' % (name.lower(), fields, msl_node(p), msl_node(n))))

    def pulse(self, name, p, n, dc, v1, v2, td, tr, tf, pw, per):
        self.node(p); self.node(n)
        self.uses.add('use std::spice::source::{VoltageSource, pulse};')
        cir = '%s %s %s DC %s PULSE(%s %s %s %s %s %s %s)' % (name.upper(), p, n, number(dc), number(v1), number(v2), number(td), number(tr), number(tf), number(pw), number(per))
        msl = '    let %s = VoltageSource(%s, %s) { dc: Some(%s), waveform: pulse { v1: %s, v2: %s, td: %s, tr: %s, tf: %s, pw: Some(%s), per: Some(%s) } };' % (
            name.lower(), msl_node(p), msl_node(n), number(dc), number(v1), number(v2), number(td), number(tr), number(tf), number(pw), number(per))
        self.elements.append((cir, msl))

    def resistor(self, name, p, n, r, noisy=False):
        self.node(p); self.node(n)
        kind = 'NoisyResistor' if noisy else 'Resistor'
        self.elements.append(('%s %s %s %s' % (name.upper(), p, n, number(r)), '    let %s = %s { r: %s }(%s, %s);' % (name.lower(), kind, number(r), msl_node(p), msl_node(n))))

    def capacitor(self, name, p, n, c, ic=None):
        self.node(p); self.node(n)
        self.uses.add('use std::spice::passive::Capacitor;')
        cir = '%s %s %s %s' % (name.upper(), p, n, number(c)) + (' ic=%s' % number(ic) if ic is not None else '')
        fields = 'c: %s' % number(c) + (', ic: Some(%s)' % number(ic) if ic is not None else '')
        self.elements.append((cir, '    let %s = Capacitor { %s }(%s, %s);' % (name.lower(), fields, msl_node(p), msl_node(n))))

    def card(self, card):
        if card.alias not in [c.alias for c in self.cards]:
            self.cards.append(card)

    def device(self, name, card, spice_nodes, msl_ports, instance, flags=''):
        """instance: list of (spice_text or None, msl 'name: value' or None)."""
        self.card(card)
        spice = ' '.join(t for t, _ in instance if t)
        cir = '%s %s %s %s%s' % (name.upper(), ' '.join(spice_nodes), card.spice_name, spice, (' ' + flags) if flags else '')
        fields = ', '.join(m for _, m in instance if m)
        msl = '    let %s = %s { %s }(%s);' % (name.lower(), card.alias, fields, ', '.join(msl_ports)) if fields else '    let %s = %s(%s);' % (name.lower(), card.alias, ', '.join(msl_ports))
        self.elements.append((cir.rstrip(), msl))

    def turn(self):
        """Exchanges the drain and the source of every device `m<n>`, so the sources of the drain drive its source and the C reaches its
        reverse mode by the exchange of the two."""
        for i, (cir, msl) in enumerate(self.elements):
            if re.match(r'M\d+ ', cir):
                words = cir.split(' ')
                words[1], words[3] = words[3], words[1]
                head, ports = msl.rsplit('(', 1)
                nodes = ports.split(', ')
                nodes[0], nodes[2] = nodes[2], nodes[0]
                self.elements[i] = (' '.join(words), head + '(' + ', '.join(nodes))
        self.title += TURNED

    def raw(self, cir, msl):
        self.elements.append((cir, msl))

    def cell(self, analysis, quantities, contract, what):
        self.cells.append(dict(condition='%s: %s' % (self.title, what), analysis=analysis, case=self.name, quantities=quantities, contract=contract))

    def write(self, directory):
        cir = ['* ' + self.title]
        cir += [c for c, _ in self.elements if c]
        written = set()
        for card in self.cards:
            if card.spice_name not in written:
                written.add(card.spice_name)
                cir += card.cir()
        for helper_cir, _ in self.helpers:
            cir += helper_cir
        cir += self.options
        cir.append(self.transient_options if self.analysis.startswith('.tran') else self.point_options)
        cir.append(self.analysis)
        cir.append('.end')
        open(os.path.join(directory, self.name + '.cir'), 'w').write('\n'.join(cir) + '\n')
        module = ''.join(part.capitalize() for part in self.name.split('_'))
        if module[0].isdigit():
            module = 'Case' + module
        msl = ['//! Twin of `%s.cir`: %s.' % (self.name, self.title)]
        for note in self.notes:
            msl.append('//! ' + note)
        msl += ['mod devices;', 'use devices::*;']
        msl += sorted(self.uses)
        msl.append('')
        for card in self.cards:
            msl.append('/// The card of the twin (`.model %s`).' % card.spice_name)
            msl.append('alias %s = %s {' % (card.alias, card.module))
            if card.polarity_msl:
                msl.append('    %s,' % card.polarity_msl)
            for _, _, name, value in card.model_params:
                msl.append('    %s: %s,' % (name, value))
            msl.append('};')
            msl.append('')
        for _, helper_msl in self.helpers:
            msl += helper_msl
            msl.append('')
        msl.append('module %s() {' % module)
        for name in sorted(self.signals):
            msl.append('    signal %s: %s;' % (name, self.signals[name]))
        msl += [m for _, m in self.elements if m]
        msl.append('}')
        open(os.path.join(directory, self.name + '.msl'), 'w').write('\n'.join(msl) + '\n')


def write_matrix(directory, header, cases, refusals):
    lines = ['# ' + line for line in header] + ['']
    claims = Claims('soi/' + os.path.basename(os.path.normpath(directory)))
    for case in cases:
        for cell in case.cells:
            lines += ['[[cell]]', 'condition = "%s"' % claims.condition(case.name, cell['condition']), 'analysis = "%s"' % cell['analysis'], 'case = "%s"' % cell['case'],
                      'quantities = [%s]' % ', '.join('"%s"' % q for q in cell['quantities']), 'contract = "%s"' % cell['contract'], '']
    for condition, analysis, reason in refusals:
        lines += ['[[cell]]', 'condition = "%s"' % condition, 'analysis = "%s"' % analysis, 'reason = "%s"' % reason, '']
    open(os.path.join(directory, 'matrix.toml'), 'w').write('\n'.join(lines).rstrip('\n') + '\n')


DEVICES = '''//! The twins' own sources and resistors: the library's `Resistor` and `VoltageSource` are not placed here until their phase closes.
//! `NoisyResistor` is the scaffold's (`tests/spice/scaffold/analyses/devices.msl`), the load of the noise cells.
use std::spice::constants::{BOLTZMANN, REFERENCE_TEMPERATURE};
'''


def write_devices(directory):
    base = open(REPO + '/crates/piperine-parity/tests/spice/bipolar/currents/devices.msl').read()
    lines = base.split('\n')
    body = '\n'.join(lines[1:]).rstrip('\n')
    extra = '''

/// A resistor with its thermal noise: a white current of density `4 k T / r` beside its conductance.
pub module NoisyResistor(p: Electrical, n: Electrical) {
    r: f64 where r > 0.0;
}
analog for NoisyResistor {
    i(p, n) +> v(p, n) / r + white_noise(4.0 * BOLTZMANN * temperature().unwrap_or(REFERENCE_TEMPERATURE) / r, "thermal");
}
'''
    open(os.path.join(directory, 'devices.msl'), 'w').write(DEVICES + body + extra)
