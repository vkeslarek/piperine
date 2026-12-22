"""The parity matrices of the BSIM3SOI models (task T132): `bsim3_soi_pd`, `bsim3_soi_fd`, `bsim3_soi_dd`.

Run: python3 gen_bsim3soi.py pd|fd|dd. Writes crates/piperine-parity/tests/spice/soi/bsim3_soi_<x>/ and prints the params
no twin sets to a non-default value.
"""
import os, sys, shutil
sys.path.insert(0, os.path.dirname(__file__))
from params import module_params
from cards import card as read_card, NG
from twin import Case, Card, Param, number, write_matrix, write_devices
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6))  # the repository root
NGSPICE = os.environ.get('NGSPICE_SOURCE', os.path.expanduser('~/Git/ngspice-47'))  # ngspice-47's source tree, read only

ROOT = REPO + '/crates/piperine-parity/tests/spice/soi/'

MODELS = {
    'pd': dict(file='bsim3_soi_pd.msl', base='Bsim3SoiPd', sub='bsim3soipd', level=57, nmod='nmospd.mod', pmod='pmospd.mod',
               long='partially depleted BSIM3SOI transistor (ngspice level 57, B3SOIPD 2.2.3)'),
    'fd': dict(file='bsim3_soi_fd.msl', base='Bsim3SoiFd', sub='bsim3soifd', level=55, nmod='nmosfd.mod', pmod='pmosfd.mod',
               long='fully depleted BSIM3SOI transistor (ngspice level 55, B3SOIFD 2.1)'),
    'dd': dict(file='bsim3_soi_dd.msl', base='Bsim3SoiDd', sub='bsim3soidd', level=56, nmod='nmosdd.mod', pmod='pmosdd.mod',
               long='dynamically depleted BSIM3SOI transistor (ngspice level 56, B3SOIDD 2.1)'),
}

INSTANCE = {
    'pd': ['l', 'w', 'm', 'ad', 'as_', 'pd', 'ps', 'nrd', 'nrs', 'off', 'bjtoff', 'debug', 'rth0', 'cth0', 'nrb', 'frbody', 'nbc', 'nseg', 'pdbcp', 'psbcp', 'agbcp', 'aebcp', 'vbsusr'],
    'fd': ['l', 'w', 'm', 'ad', 'as_', 'pd', 'ps', 'nrd', 'nrs', 'off', 'bjtoff', 'debug', 'rth0', 'cth0', 'nrb'],
    'dd': ['l', 'w', 'm', 'ad', 'as_', 'pd', 'ps', 'nrd', 'nrs', 'off', 'bjtoff', 'debug', 'rth0', 'cth0', 'nrb'],
}
# rth0 and cth0 are model params of the cards too: they stay on the card unless a case places them on the instance.
CARD_SIDE = {'rth0', 'cth0'}
MSL_ONLY = {'polarity', 'temp', 'dtemp', 'ic'}
# Never in the full card: each has its own case (the reason is in the case's title).
FULL_EXCLUDED = {'polarity', 'l', 'w', 'm', 'off', 'debug', 'vbsusr', 'temp', 'dtemp', 'ic', 'ddmod', 'binunit'}

# The values a full card gives the params whose default is zero or left out and that the cards of ngspice's tests leave alone.
HAND = {
    'a1': 0.02, 'ad': 2e-11, 'as_': 2e-11, 'pd': 1.4e-05, 'ps': 1.4e-05, 'aebcp': 1e-12, 'agbcp': 1e-12, 'pdbcp': 1e-06, 'psbcp': 1e-06,
    'agidl': 1e-15, 'bgidl': 1e9, 'alpha0': 1e-8, 'beta0': 0.05, 'bjtoff': 1, 'cdscb': 1e-05, 'cdscd': 1e-05, 'cgeo': 1e-12,
    'cit': 1e-05, 'csdmin': 2e-4, 'cth0': 1e-05, 'delvt': 0.02, 'dlbg': 1e-08, 'dlcb': 1e-08, 'dtoxcv': 1e-10, 'dvt0w': 0.1,
    'dwb': 1e-09, 'dwg': 1e-09, 'dwbc': 1e-07, 'dwc': 1e-08, 'dlc': 1e-08, 'fbjtii': 0.1, 'gamma1': 0.6, 'gamma2': 0.4, 'vbx': -1.0,
    'igmod': 1, 'istun': 1e-05, 'k1w1': 1e-07, 'k1w2': 1e-07, 'k3': 2.0, 'kf': 1e-26, 'kt1l': 1e-09, 'lii': 1e-08,
    'll': 1e-16, 'lw': 1e-16, 'lwl': 1e-22, 'llc': 1e-16, 'lwc': 1e-16, 'lwlc': 1e-22, 'wl': 1e-16, 'ww': 1e-16, 'wwl': 1e-22,
    'wlc': 1e-16, 'wwc': 1e-16, 'wwlc': 1e-22, 'nbc': 1.0, 'noia': 1.2e20, 'noib': 6e4, 'noic': -1.2e-12, 'paramchk': 1,
    'prwg': 0.05, 'rbody': 10.0, 'rbsh': 10.0, 'rsh': 10.0, 'shmod': 1, 'sii2': 0.01, 'siid': 0.01, 'tii': 0.1, 'toxqm': 5e-09,
    'tpbswg': 1e-04, 'vbsa': 0.05, 'vsdfb': -1.0, 'vsdth': -0.4, 'vtun0': 0.1, 'wint': 5e-09, 'wth0': 1e-07, 'xj': 8e-08,
    'xpart': 0.4, 'nseg': 2.0, 'nrd': 2.0, 'nrs': 2.0, 'nrb': 2.0, 'frbody': 1.5, 'noimod': 2, 'capmod': 3, 'mobmod': 2,
    'rth0': 0.005, 'a2': 0.9,
}
# Per model where the shared value does not suit.
HAND_MODEL = {
    'fd': {'capmod': 2},
    'dd': {'capmod': 2},
}


class Model:
    def __init__(self, key):
        self.key = key
        self.spec = MODELS[key]
        raw = module_params(self.spec['file'], self.spec['base'])
        self.params = {q['name']: Param(q['name'], q['type'], q['default']) for q in raw}
        self.docs = {q['name']: q['doc'] for q in raw}
        self.order = [q['name'] for q in raw]
        self.cards = {'nmos': self.read('nmod'), 'pmos': self.read('pmod')}
        self.instance = INSTANCE[key]

    def read(self, which):
        pairs = read_card(NG + self.spec['sub'] + '/' + self.spec[which])
        if self.key in ('fd', 'dd'):
            # `xdif` is the second name of `xbjt` in B3SOIFD and B3SOIDD (b3soifdmpar.c, b3soiddmpar.c); the cards give both one value
            pairs = [(k, v) for k, v in pairs if k != 'xdif']
        return pairs

    @staticmethod
    def msl_name(key):
        return key + '_' if key in ('as', 'pub') else key

    @staticmethod
    def spice_name(name):
        return name.rstrip('_')

    def default(self, name):
        text = self.params[name].default
        if text in (None, 'None'):
            return None
        try:
            return float(text.replace('_', ''))
        except ValueError:
            return None

    def is_binned(self, name):
        doc = self.docs[name]
        base = name[1:].rstrip('_')
        exists = base in self.params or base + '_' in self.params
        return exists and name[0] in 'lwp' and (doc.startswith('Length dependence') or doc.startswith('Width dependence') or doc.startswith('Cross-term dependence'))

    def card_value(self, polarity, name):
        for key, value in self.cards[polarity]:
            if self.msl_name(key) == name:
                return value
        return None

    def full(self, name):
        """The non-default value the full card gives `name` (nmos)."""
        card = self.card_value('nmos', name)
        default = self.default(name)
        if card is not None and (default is None or float(card) != default):
            return card
        hand = dict(HAND)
        hand.update(HAND_MODEL.get(self.key, {}))
        if name in hand:
            return repr(hand[name]) if not isinstance(hand[name], int) else str(hand[name])
        if default not in (None, 0.0):
            if self.params[name].type.startswith('i32'):
                raise SystemExit('no full value for the selector ' + name)
            return repr(default * 1.1)
        raise SystemExit('%s: no full value for %s (%s)' % (self.key, name, self.docs[name][:60]))

    def binned_base(self, name):
        base = name[1:].rstrip('_')
        if base not in self.params and base + '_' in self.params:
            base = base + '_'
        if base not in self.params:
            raise SystemExit('no base for ' + name)
        return base


class Bench:
    """Builds the cases of one model."""

    def __init__(self, model):
        self.m = model
        self.cases = []
        self.refusals = []
        self.base = model.spec['base']

    # --- the device -------------------------------------------------------------------------------------------------
    VARIANTS = {
        # variant: (module suffix, spice extra node names of B3SOIFD and B3SOIDD (B3SOIPD: pd_nodes), msl extra port names, unused)
        'floating': ('', [], [], False),
        'contact': ('BodyContact', ['p'], ['p'], False),
        'node': ('BodyNode', ['p', 'b'], ['p', 'b'], False),
        'heating': ('SelfHeating', [], ['t'], False),
        'contact_heating': ('BodyContactSelfHeating', ['p'], ['p', 't'], False),
        'node_heating': ('BodyNodeSelfHeating', ['p', 'b'], ['p', 'b', 't'], False),
    }

    # the sentence a PD case of ngspice's tests adds: the deck of ngspice-47 writes the contact as the seventh node
    PD_LIST = " (ngspice's deck writes the contact as its fifth node, which ngspice-47 binds to the body, so the device floats there; this deck writes the seven-node list d g s e b t p, b3soipddef.h 40-42)"

    def card(self, case, polarity, variant, changes=None, full=False, binned=None, alias_suffix=''):
        m = self.m
        changes = dict(changes or {})
        model_params = []
        if full:
            names = [n for n in m.order if n not in FULL_EXCLUDED and not m.is_binned(n) and (n not in m.instance or n in CARD_SIDE)]
            values = [(n, m.full(n)) for n in names]
        else:
            values = [(m.msl_name(k), v) for k, v in m.cards[polarity]]
        present = {n for n, _ in values}
        values = [(n, changes.pop(n, v)) for n, v in values]
        for n, v in changes.items():
            if n in m.instance and n not in CARD_SIDE:
                raise SystemExit('instance param on a card: ' + n)
            values.append((n, v))
        if binned:
            values += binned
        for n, v in values:
            if n not in m.params:
                raise SystemExit('%s: %s is no param' % (m.key, n))
            model_params.append((m.spice_name(n), v, n, m.params[n].msl(v)))
        suffix, _, _, _ = self.VARIANTS[variant]
        spice = ('N1' if polarity == 'nmos' else 'P1') + alias_suffix
        alias = ('N1' if polarity == 'nmos' else 'P1') + alias_suffix.capitalize() + suffix
        pol = 'polarity: MosfetPolarity::%s' % ('Nmos' if polarity == 'nmos' else 'Pmos')
        case.uses.add('use std::spice::mosfet::MosfetPolarity;')
        case.uses.add('use std::spice::soi::%s;' % (self.base + suffix))
        return Card(spice, polarity, m.spec['level'], alias, self.base + suffix, model_params, pol)

    def place(self, case, name, card, variant, d, g, s, e, p=None, b=None, t=None, instance=None):
        """A device of `variant` on the nodes named; instance: dict msl name -> value text."""
        m = self.m
        suffix, spice_extra, msl_extra, _ = self.VARIANTS[variant]
        nodes = {'p': p, 'b': b, 't': t}
        if m.key == 'pd':
            spice_nodes = [d, g, s, e] + self.pd_nodes(name, variant, p, b, t)
        else:
            spice_nodes = [d, g, s, e] + [nodes[x] for x in spice_extra]
        msl_ports = [case.node(x) for x in (d, g, s, e)] + [case.node(nodes[x], 'Thermal' if x == 't' else 'Electrical') for x in msl_extra]
        flags = ''
        fields = []
        instance = dict(instance or {})
        ic = instance.pop('ic', None)  # ngspice's ic=vds,vgs,vbs,ves,vps: the param `ic` takes all five
        for key, value in instance.items():
            param = m.params[key]
            if key in MSL_ONLY:
                spice = None
            elif param.type == 'bool':
                spice = key if str(value).lower() in ('1', 'true') else None
            else:
                spice = '%s=%s' % (m.spice_name(key), value)
            fields.append((spice, '%s: %s' % (key, param.msl(value))))
        if ic is not None:
            if len(ic) != 5:
                raise ValueError('the param ic takes all five elements: %r' % (ic,))
            fields.append(('ic=' + ','.join(number(v) for v in ic), None))
            fields.append((None, 'ic: Some([%s])' % ', '.join(number(v) for v in ic)))
        case.device(name, card, spice_nodes, msl_ports, fields, flags)

    @staticmethod
    def pd_nodes(name, variant, p, b, t):
        """The nodes after the back gate of a B3SOIPD deck. ngspice-47 binds the fifth, sixth and seventh node to the body, the
        temperature node and the contact (b3soipddef.h 40-42, inp2m.c 150-154), and b3soipdset.c 1175-1251 makes the body
        float when the contact is not given: so a tied body is the seven-node list `d g s e b t p`, and a floating body with
        its temperature node the six-node `d g s e b t`; the nodes the twin lacks are nets of their own (`<name>_b`,
        `<name>_t`), which the device leaves alone (b3soipdset.c 1175-1181 makes its own body, 1255-1265 its own temperature
        node without self-heating)."""
        own_b, own_t = name + '_b', name + '_t'
        return {
            'floating': [],
            'contact': [own_b, own_t, p],
            'node': [b, own_t, p],
            'heating': [own_b, t],
            'contact_heating': [own_b, t, p],
            'node_heating': [b, t, p],
        }[variant]

    def full_instance(self):
        m = self.m
        return {n: m.full(n) for n in m.instance if n not in FULL_EXCLUDED and n not in CARD_SIDE}

    def new(self, name, title):
        case = Case(name, title)
        self.cases.append(case)
        return case

    # --- the cases ----------------------------------------------------------------------------------------------------
    def deck_t3(self):
        for vg, tag in (('0.5', '05'), ('1.0', '10'), ('2.0', '20'), ('3.0', '30')):
            c = self.new('t3_vg%s' % tag, "ngspice's tests/%s/t3.cir, its second sweep taken at vgs %s V (one case per gate voltage), its options left out: an n-channel floating-body output characteristic and its kink" % (self.m.spec['sub'], vg))
            c.source('vd', 'd', '0', 1.5); c.source('vs', 's', '0', 0.0); c.source('ve', 'e', '0', 0.0); c.source('vg', 'g', '0', vg)
            self.place(c, 'm1', self.card(c, 'nmos', 'floating'), 'floating', 'd', 'g', 's', 'e', instance={'w': '1e-05', 'l': '2.5e-07'})
            c.analysis = '.dc vd 0 3 0.01'
            c.cell('dc', ['i(vs)', 'i(vd)'], 'DC_CURRENT', 'the source and drain currents')

    def deck_t4(self):
        for vb, tag in (('-0.3', 'm03'), ('0.0', '00'), ('0.5', '05')):
            c = self.new('t4_vb%s' % tag, "ngspice's tests/%s/t4.cir, its second sweep taken at a body contact bias of %s V: an n-channel tied-body transfer characteristic at vds 0.05 V%s" % (self.m.spec['sub'], vb, self.PD_LIST if self.m.key == 'pd' else ''))
            c.source('vd', 'd', '0', 0.05); c.source('vs', 's', '0', 0.0); c.source('ve', 'e', '0', 0.0); c.source('vg', 'g', '0', 3.0); c.source('vb', 'b', '0', vb)
            self.place(c, 'm1', self.card(c, 'nmos', 'contact'), 'contact', 'd', 'g', 's', 'e', p='b', instance={'w': '1e-05', 'l': '2.5e-07'})
            c.analysis = '.dc vg 0 1.5 0.01'
            c.cell('dc', ['i(vs)', 'i(vb)'], 'DC_CURRENT', 'the source and body contact currents')

    def deck_t5(self):
        for ve, tag in (('-4.0', 'm4'), ('0.0', '0'), ('4.0', '4')):
            c = self.new('t5_ve%s' % tag, "ngspice's tests/%s/t5.cir, its second sweep taken at a back gate bias of %s V: an n-channel floating-body transfer characteristic at vds 0.05 V" % (self.m.spec['sub'], ve))
            c.source('vd', 'd', '0', 0.05); c.source('vs', 's', '0', 0.0); c.source('ve', 'e', '0', ve); c.source('vg', 'g', '0', 3.0)
            self.place(c, 'm1', self.card(c, 'nmos', 'floating'), 'floating', 'd', 'g', 's', 'e', instance={'w': '1e-05', 'l': '2.5e-07'})
            c.analysis = '.dc vg 0 1.5 0.01'
            c.cell('dc', ['i(vs)'], 'DC_CURRENT', 'the source current')

    def inverter(self, c):
        """The inverter of inv2.cir between `dd`, `ss` and the back gate `e`, input `nin`, output `nout`."""
        self.place(c, 'm1', self.card(c, 'pmos', 'floating'), 'floating', 'nout', 'nin', 'dd', 'e', instance={'w': '2e-05', 'l': '2.5e-07'})
        self.place(c, 'm2', self.card(c, 'nmos', 'floating'), 'floating', 'nout', 'nin', 'ss', 'e', instance={'w': '1e-05', 'l': '2.5e-07'})

    def deck_inv2(self):
        c = self.new('inv2', "ngspice's tests/%s/inv2.cir (its nodes in and out named nin and nout, its options left out): a floating-body CMOS inverter, the back gate at 1.25 V, its transfer curve" % self.m.spec['sub'])
        c.source('vin', 'nin', '0', 2.5); c.source('vdd', 'dd', '0', 2.5); c.source('vss', 'ss', '0', 0.0); c.source('ve', 'e', '0', 1.25)
        self.inverter(c)
        c.analysis = '.dc vin 0 2.5 0.01'
        c.cell('dc', ['v(nout)'], 'DC_VOLTAGE', 'the output voltage')

    def inverter_transient(self):
        # B3SOIDD: from an input at 0 V ngspice-47 aborts at the first time point ('Timestep too small ... trouble with node
        # ve#branch', its operating point found by source stepping only); from 0.5 V it steps
        low, high = (0.5, 2.0) if self.m.key == 'dd' else (0.0, 2.5)
        c = self.new('inverter_transient', 'the inverter of inv2.cir driven by a %g to %g V pulse through 1 kOhm and loaded by 10 fF: the intrinsic, overlap and junction charges in transient' % (low, high))
        c.pulse('vin', 'drive', '0', low, low, high, 1e-10, 1e-10, 1e-10, 1e-09, 2e-09)
        c.resistor('rin', 'drive', 'nin', 1000.0)
        c.source('vdd', 'dd', '0', 2.5); c.source('vss', 'ss', '0', 0.0); c.source('ve', 'e', '0', 0.0)
        self.inverter(c)
        c.capacitor('cl', 'nout', '0', 1e-14)
        c.analysis = '.tran 5p 3n'
        c.cell('tran', ['v(nout)', 'v(nin)'], 'TRAN_VOLTAGE', 'the output and input voltages')

    def deck_ramp(self):
        c = self.new('ramp_vg2', "ngspice's tests/%s/RampVg2.cir with debug=-1 (no charge is loaded), its options left out and the drain fed from 1.5 V through 1 kOhm so its current is read as a voltage: an n-channel floating-body device under a gate pulse" % self.m.spec['sub'])
        c.source('vdd', 'dd', '0', 1.5); c.resistor('rd', 'dd', 'd', 1000.0)
        c.pulse('vg', 'g', '0', 0.0, 0.0, 2.0, 2e-11, 1e-10, 1e-10, 2e-10, 6e-10)
        c.source('ve', 'e', '0', 0.0); c.source('vs', 's', '0', 0.0)
        self.place(c, 'm1', self.card(c, 'nmos', 'floating'), 'floating', 'd', 'g', 's', 'e', instance={'w': '1e-05', 'l': '2.5e-07', 'debug': '-1'})
        c.analysis = '.tran 1p 1n'
        c.cell('tran', ['v(d)'], 'TRAN_VOLTAGE', 'the drain voltage')
        self.refusals.append(("ngspice's tests/%s/RampVg2.cir: the body potential @m1[vbs] its print line reads" % self.m.spec['sub'], 'tran',
                              "the floating body is a signal inside the device module, and the walker compares the nodes of the twin's top module and the currents of its sources only; the drain voltage of the case ramp_vg2 is compared instead"))

    def ring_helpers(self, c, polarity_cards):
        n1, p1 = polarity_cards
        dum = self.card(c, 'nmos', 'contact')
        c.card(dum)
        # the subcircuits of lib.h the deck reads, and the dummy of ring51.cir
        dum_nodes = 'ss ss ss ss ' + ('mn1_b mn1_t ss' if self.m.key == 'pd' else 'ss')
        cir = ['.subckt dum ss', 'mn1 %s N1 w=4e-06 l=1.5e-07 debug=1 as=6e-12 ad=6e-12 ps=7e-06 pd=7e-06' % dum_nodes, '.ends dum',
               '.subckt inv1 dd ss sub in out', 'mn1 out in ss sub N1 w=4e-06 l=1.5e-07 as=6e-12 ad=6e-12 ps=7e-06 pd=7e-06',
               'mp1 out in dd sub P1 w=1e-05 l=1.5e-07 as=1.5e-11 ad=1.5e-11 ps=1.3e-05 pd=1.3e-05', '.ends inv1',
               '.subckt inv5 dd ss sub in out', 'xinv1 dd ss sub in 1 inv1', 'xinv2 dd ss sub 1 2 inv1', 'xinv3 dd ss sub 2 3 inv1', 'xinv4 dd ss sub 3 4 inv1', 'xinv5 dd ss sub 4 out inv1', '.ends inv5',
               '.subckt inv25 dd ss sub in out', 'xinv1 dd ss sub in 1 inv5', 'xinv2 dd ss sub 1 2 inv5', 'xinv3 dd ss sub 2 3 inv5', 'xinv4 dd ss sub 3 4 inv5', 'xinv5 dd ss sub 4 out inv5', '.ends inv25']
        msl = ['/// The subcircuit `dum` of ring51.cir: an n-channel body-contact device with its terminals and its contact on `ss` and debug=1%s.' % ('; ngspice-47 reaches the contact of B3SOIPD only as the seventh node, so the deck writes `ss ss ss ss mn1_b mn1_t ss`' if self.m.key == 'pd' else ''),
               'module Dum(ss: Electrical) {',
               '    let mn1 = %s { w: 4e-06, l: 1.5e-07, debug: 1, as_: 6e-12, ad: 6e-12, ps: 7e-06, pd: 7e-06 }(ss, ss, ss, ss, ss);' % dum.alias, '}', '',
               '/// The subcircuit `inv1` of lib.h: one floating-body CMOS inverter, its back gate on `sub`.',
               'module Inv1(dd: Electrical, ss: Electrical, sub: Electrical, a: Electrical, y: Electrical) {',
               '    let mn1 = %s { w: 4e-06, l: 1.5e-07, as_: 6e-12, ad: 6e-12, ps: 7e-06, pd: 7e-06 }(y, a, ss, sub);' % n1.alias,
               '    let mp1 = %s { w: 1e-05, l: 1.5e-07, as_: 1.5e-11, ad: 1.5e-11, ps: 1.3e-05, pd: 1.3e-05 }(y, a, dd, sub);' % p1.alias, '}', '']
        for name, inner in (('Inv5', 'Inv1'), ('Inv25', 'Inv5')):
            msl += ['/// The subcircuit `%s` of lib.h: five `%s` in a chain.' % (name.lower(), inner.lower()),
                    'module %s(dd: Electrical, ss: Electrical, sub: Electrical, a: Electrical, y: Electrical) {' % name,
                    '    signal n1: Electrical;', '    signal n2: Electrical;', '    signal n3: Electrical;', '    signal n4: Electrical;',
                    '    let x1 = %s(dd, ss, sub, a, n1);' % inner, '    let x2 = %s(dd, ss, sub, n1, n2);' % inner, '    let x3 = %s(dd, ss, sub, n2, n3);' % inner,
                    '    let x4 = %s(dd, ss, sub, n3, n4);' % inner, '    let x5 = %s(dd, ss, sub, n4, y);' % inner, '}', '']
        c.helpers.append((cir, msl[:-1]))

    def ring(self, c):
        n1 = self.card(c, 'nmos', 'floating'); p1 = self.card(c, 'pmos', 'floating')
        c.card(n1); c.card(p1)
        self.ring_helpers(c, (n1, p1))
        for node in ('dd', 'ss', 'sub', 'nin', 'nout', 'out25', 'out50', 'buf'):
            c.node(node)
        c.source('vss', 'ss', '0', 0.0); c.source('ve', 'sub', '0', 0.0)
        c.raw('XINV1 dd ss sub nin out25 inv25', '    let xinv1 = Inv25(dd, ss, sub, nin, out25);')
        c.raw('XINV2 dd ss sub out25 out50 inv25', '    let xinv2 = Inv25(dd, ss, sub, out25, out50);')
        c.raw('XINV5 dd ss sub out50 nout inv1', '    let xinv5 = Inv1(dd, ss, sub, out50, nout);')
        c.raw('XINV11 dd ss sub nout buf inv1', '    let xinv11 = Inv1(dd, ss, sub, nout, buf);')
        c.capacitor('cout', 'buf', 'ss', 1e-12)
        c.raw('XDUM ss dum', '    let xdum = Dum(ss);')

    def deck_ring(self):
        c = self.new('ring51_transient', "ngspice's tests/%s/ring51.cir (its nodes in and out named nin and nout, its options left out): the 51-stage floating-body ring oscillator started by the supply ramp and the kick between its ends, its transient" % self.m.spec['sub'])
        c.pulse('vin', 'nin', 'nout', 2.0, 2.0, 0.0, 1e-10, 5e-09, 1.0, 1.0, 1.0)
        c.pulse('vdd', 'dd', '0', 0.0, 0.0, 2.0, 0.0, 1e-09, 1.0, 1.0, 1.0)
        self.ring(c)
        c.analysis = '.tran 0.2n 50n'
        c.cell('tran', ['v(nout)', 'v(buf)'], 'TRAN_VOLTAGE', 'the output of the ring and of its buffer')
        if self.m.key == 'pd':
            c = self.new('ring51_dc', "ngspice's tests/bsim3soipd/ring51.cir (its nodes in and out named nin and nout, its options left out): the 51-stage ring oscillator, its supply swept from 0 to 2 V")
            c.source('vin', 'nin', 'nout', 2.0)
            c.source('vdd', 'dd', '0', 0.0)
            self.ring(c)
            c.analysis = '.dc vdd 0 2 0.01'
            c.cell('dc', ['v(nout)'], 'DC_VOLTAGE', 'the output of the ring')
        else:
            self.refusals.append(("ngspice's tests/%s/ring51.cir: the supply sweep" % self.m.spec['sub'], 'dc', "the deck comments its `.dc vdd 0 2 0.01` out (`*.dc`), so ngspice's own regression has no DC run of this model's ring; the transient is the case ring51_transient"))

    # --- the generated rows -------------------------------------------------------------------------------------------
    def bias(self, c, polarity, variant, vd, vg, vb=0.0, ve=0.0, changes=None, instance=None, alias_suffix='', full=False, binned=None):
        """A device with every terminal on a source: vd, vg, vs, ve, and vp on the body contact."""
        c.source('vd', 'd', '0', vd); c.source('vg', 'g', '0', vg); c.source('vs', 's', '0', 0.0); c.source('ve', 'e', '0', ve)
        p = b = t = None
        if 'contact' in variant or 'node' in variant:
            c.source('vp', 'p', '0', vb); p = 'p'
        if 'node' in variant:
            if self.m.key == 'pd':
                b = 'b'  # B3SOIPD's sixth node is the body: left to the device, joined to the contact by rbody
            else:
                b = '0'  # B3SOIFD and B3SOIDD never read their sixth node: grounded on both sides
        if 'heating' in variant:
            t = 't'
        inst = {'w': '1e-05', 'l': '2.5e-07'}
        if full:
            inst.update(self.full_instance())
        inst.update(instance or {})
        card = self.card(c, polarity, variant, changes, full=full, binned=binned, alias_suffix=alias_suffix)
        self.place(c, 'm1', card, variant, 'd', 'g', 's', 'e', p=p, b=b, t=t, instance=inst)
        return card

    def transfer(self, name, title, polarity='nmos', variant='contact', vd=1.5, vb=0.0, ve=0.0, changes=None, instance=None, options=None, full=False, binned=None, currents=None):
        c = self.new(name, title)
        self.bias(c, polarity, variant, vd, 0.0, vb, ve, changes, instance, full=full, binned=binned)
        c.options = options or []
        c.analysis = '.dc vg 0 1.5 0.05' if polarity == 'nmos' else '.dc vg -1.5 0 0.05'
        c.cell('dc', currents or ['i(vd)'], 'DC_CURRENT', 'the drain current from subthreshold to strong inversion')
        return c

    def output(self, name, title, polarity='nmos', variant='floating', vg=1.5, vb=0.0, changes=None, instance=None, options=None, full=False, binned=None, currents=None, reverse=False):
        c = self.new(name, title)
        sign = 1.0 if polarity == 'nmos' else -1.0
        self.bias(c, polarity, variant, 0.0, sign * vg, vb, 0.0, changes, instance, full=full, binned=binned)
        c.options = options or []
        if reverse:
            c.analysis = '.dc vd -1.5 0 0.05' if polarity == 'nmos' else '.dc vd 0 1.5 0.05'
        else:
            c.analysis = '.dc vd 0 3 0.05' if polarity == 'nmos' else '.dc vd -3 0 0.05'
        c.cell('dc', currents or ['i(vd)'], 'DC_CURRENT', 'the drain current through the linear region into saturation' if not reverse else 'the drain current with the drain below the source')
        return c

    def ac(self, name, title, vg, vdd, polarity='nmos', variant='floating', changes=None, instance=None, full=False):
        c = self.new(name, title)
        c.source('vin', 'vgate', '0', vg, ac=1.0); c.resistor('rg', 'vgate', 'g', 100000.0)
        c.source('vdd', 'dd', '0', vdd); c.resistor('rd', 'dd', 'd', 10000.0)
        c.source('vs', 's', '0', 0.0); c.source('ve', 'e', '0', 0.0)
        p = None
        if variant == 'contact':
            c.source('vp', 'p', '0', 0.0); p = 'p'
        inst = {'w': '1e-05', 'l': '2.5e-07'}
        if full:
            inst.update(self.full_instance())
        inst.update(instance or {})
        self.place(c, 'm1', self.card(c, polarity, variant, changes, full=full), variant, 'd', 'g', 's', 'e', p=p, instance=inst)
        c.analysis = '.ac dec 10 1k 10G'
        c.cell('ac', ['v(g)', 'v(d)'], 'AC_MAGNITUDE', 'the gate and drain voltages, magnitude and phase')
        return c

    def back_gate_transient(self, full):
        """The full card's diffusion-to-back-gate charge in transient: the back gate driven through 100 kOhm across every branch
        of qse and qde (b3soifdld.c 2615-2723), the areas and perimeters given."""
        c = self.new('full_card_back_gate_transient', 'an n-channel floating-body device of %s, ad, as 2e-11 and pd, ps 1.4e-5, vds 1 V and vgs 1 V, its back gate pulsed from 0 to 3 V through 100 kOhm: the diffusion-to-back-gate charges qde, qse through vsdfb, vsdth and the sidewall' % full)
        c.source('vd', 'd', '0', 1.0); c.source('vg', 'g', '0', 1.0); c.source('vs', 's', '0', 0.0)
        c.pulse('vback', 'drive', '0', 0.0, 0.0, 3.0, 1e-10, 5e-10, 5e-10, 2e-09, 5e-09)
        c.resistor('re', 'drive', 'e', 100000.0)
        inst = {'w': '1e-05', 'l': '2.5e-07'}
        inst.update(self.full_instance())
        self.place(c, 'm1', self.card(c, 'nmos', 'floating', full=True), 'floating', 'd', 'g', 's', 'e', instance=inst)
        c.analysis = '.tran 10p 5n'
        c.cell('tran', ['v(e)'], 'TRAN_VOLTAGE', 'the back gate voltage')
        return c

    def noise(self, name, title, changes=None, full=False, instance=None):
        c = self.new(name, title)
        c.source('vdd', 'dd', '0', 2.0); c.resistor('rd', 'dd', 'd', 2000.0, noisy=True)
        c.source('vg', 'g', '0', 1.0, ac=1.0); c.source('vs', 's', '0', 0.0); c.source('ve', 'e', '0', 0.0)
        ch = {'kf': '1e-26', 'af': '1.2', 'ef': '1.1'}
        ch.update(changes or {})
        inst = {'w': '1e-05', 'l': '2.5e-07'}
        if full:
            inst.update(self.full_instance())
        inst.update(instance or {})
        self.place(c, 'm1', self.card(c, 'nmos', 'floating', ch, full=full), 'floating', 'd', 'g', 's', 'e', instance=inst)
        c.analysis = '.noise v(d) vg dec 10 10 100meg'
        c.cell('noise', ['onoise', 'onoise_total'], 'NOISE', 'the output noise density and its total')
        return c

    def generated(self):
        m = self.m
        sub = m.spec['sub']
        nm = "the card of tests/%s/%s" % (sub, m.spec['nmod'])
        pm = "the card of tests/%s/%s" % (sub, m.spec['pmod'])
        # id-vgs at high vds at three body biases (t4 holds the low vds)
        for vb, tag in ((-0.3, 'm03'), (0.0, '00'), (0.3, '03')):
            self.transfer('transfer_high_vb%s' % tag, 'an n-channel tied-body device (%s), vds 1.5 V, the body contact at %s V' % (nm, vb), vb=vb, currents=['i(vd)', 'i(vp)'])
        # id-vds at four vgs, tied body (t3 holds the floating body)
        for vg, tag in ((0.5, '05'), (1.0, '10'), (2.0, '20'), (3.0, '30')):
            self.output('output_contact_vg%s' % tag, 'an n-channel tied-body device (%s), vgs %s V, the contact at the source' % (nm, vg), variant='contact', vg=vg, currents=['i(vd)', 'i(vp)'])
        self.output('reverse_floating', 'an n-channel floating-body device (%s) in reverse mode, vgs 1.5 V' % nm, reverse=True)
        self.output('reverse_contact', 'an n-channel tied-body device (%s) in reverse mode, vgs 1.5 V' % nm, variant='contact', reverse=True)
        # the other polarity
        self.output('pmos_output_floating', 'a p-channel floating-body device (%s), vgs -1.5 V, its kink' % pm, polarity='pmos')
        self.transfer('pmos_transfer_low', 'a p-channel tied-body device (%s), vds -0.05 V' % pm, polarity='pmos', vd=-0.05)
        self.transfer('pmos_transfer_high', 'a p-channel tied-body device (%s), vds -1.5 V' % pm, polarity='pmos', vd=-1.5)
        self.output('pmos_reverse', 'a p-channel floating-body device (%s) in reverse mode, vgs -1.5 V' % pm, polarity='pmos', reverse=True)
        # the six-terminal list
        c = self.output('body_node_output', 'an n-channel device of six terminals (%s): %s' % (nm, 'the body a node of its own, joined to the grounded contact by rbody' if m.key == 'pd' else 'the contact grounded and the sixth node, which the model never reads, grounded'), variant='node', vg=1.5)
        if m.key == 'pd':
            c = self.new('body_node_op', 'an n-channel device of six terminals (%s) at vds 1.5 V and vgs 1.5 V, the body a node of its own joined to the grounded contact by rbody' % nm)
            self.bias(c, 'nmos', 'node', 1.5, 1.5)
            c.analysis = '.op'
            c.cell('op', ['v(b)'], 'DC_VOLTAGE', 'the body voltage')
            c.cell('op', ['i(vd)', 'i(vp)'], 'DC_CURRENT', 'the drain and contact currents')
        # self-heating
        heat = {'shmod': '1'}
        self.output('self_heating_internal', 'an n-channel floating-body device of four terminals (%s, shmod 1): the temperature node inside the device' % nm, vg=2.0, changes=heat)
        self.output('self_heating_port', 'an n-channel floating-body device with its temperature terminal (%s, shmod 1)%s' % (nm, ', the deck the six-node list d g s e b t with b on a net of its own (b3soipddef.h 40-42: the sixth node is the temperature node, and with no seventh the body floats)' if m.key == 'pd' else ': ngspice keeps it inside, the twin leaves the terminal to the device'), variant='heating', vg=2.0, changes=heat)
        self.output('self_heating_contact', 'an n-channel tied-body device with its temperature terminal (%s, shmod 1)' % nm, variant='contact_heating', vg=2.0, changes=heat)
        self.output('self_heating_node', 'an n-channel device of six terminals and the temperature terminal (%s, shmod 1)' % nm, variant='node_heating', vg=2.0, changes=heat)
        self.output('pmos_self_heating', 'a p-channel floating-body device (%s, shmod 1)' % pm, polarity='pmos', vg=2.0, changes=heat)
        # B3SOIDD: from a gate at 0 V ngspice-47 aborts at the first steps ('Timestep too small ... trouble with node ve#branch');
        # from 0.5 V it steps
        low = 0.5 if m.key == 'dd' else 0.0
        c = self.new('self_heating_transient', 'an n-channel floating-body device (%s, shmod 1, cth0 1e-5) fed through 1 kOhm, its gate pulsed%s to 2 V: the thermal time constant in transient' % (nm, ' from %g' % low if low else ''))
        c.source('vdd', 'dd', '0', 2.5); c.resistor('rd', 'dd', 'd', 1000.0)
        c.pulse('vg', 'g', '0', low, low, 2.0, 1e-10, 1e-10, 1e-10, 2e-09, 4e-09)
        c.source('vs', 's', '0', 0.0); c.source('ve', 'e', '0', 0.0)
        self.place(c, 'm1', self.card(c, 'nmos', 'floating', {'shmod': '1', 'cth0': '1e-05'}), 'floating', 'd', 'g', 's', 'e', instance={'w': '1e-05', 'l': '2.5e-07'})
        c.analysis = '.tran 10p 4n'
        c.cell('tran', ['v(d)'], 'TRAN_VOLTAGE', 'the drain voltage')
        # the junctions of the body
        for name, sweep, what in (('junction_forward', '.dc vp 0 0.9 0.02', 'forward'), ('junction_reverse', '.dc vp -2 0 0.05', 'reverse')):
            c = self.new(name, 'the body junctions of an n-channel tied-body device (%s) %s biased from the contact, drain, source and gate at 0 V' % (nm, what))
            self.bias(c, 'nmos', 'contact', 0.0, 0.0)
            c.analysis = sweep
            c.cell('dc', ['i(vp)', 'i(vd)', 'i(vs)'], 'DC_CURRENT', 'the contact, drain and source currents')
        # capacitances in AC at five biases
        cap = m.card_value('nmos', 'capmod') or '2'
        for name, vg, vdd, what in (('ac_accumulation', -1.0, 0.0, 'accumulation'), ('ac_depletion', 0.3, 0.05, 'depletion'), ('ac_linear', 1.5, 0.1, 'the linear region'),
                                    ('ac_saturation', 1.5, 2.0, 'saturation'), ('ac_reverse', 1.5, -0.5, 'reverse mode')):
            self.ac(name, 'the capacitances of an n-channel floating-body device (%s, capmod %s) in %s, the gate driven through 100 kOhm and the drain through 10 kOhm' % (nm, cap, what), vg, vdd)
        self.ac('ac_contact_saturation', 'the capacitances of an n-channel tied-body device (%s) in saturation, the contact grounded' % nm, 1.5, 2.0, variant='contact')
        self.ac('pmos_ac_saturation', 'the capacitances of a p-channel floating-body device (%s) in saturation' % pm, -1.5, -2.0, polarity='pmos')
        for value in ('0', '2', '3'):
            if value == cap:
                continue
            self.ac('ac_saturation_capmod%s' % value, 'the capacitances of an n-channel floating-body device (%s) in saturation with capmod %s%s' % (nm, value, ': no intrinsic charge' if value == '0' else ''), 1.5, 2.0, changes={'capmod': value})
        for value, tag in (('0.5', '05'), ('1.0', '10')):
            self.ac('ac_saturation_xpart%s' % tag, 'the capacitances of an n-channel floating-body device (%s) in saturation with xpart %s' % (nm, value), 1.5, 2.0, changes={'xpart': value})
        self.inverter_transient()
        # noise per noimod
        for value in ('1', '2', '3', '4'):
            self.noise('noise_noimod%s' % value, 'the noise of an n-channel floating-body device (%s, kf 1e-26, af 1.2, ef 1.1, noimod %s) in saturation, the drain fed through 2 kOhm' % (nm, value), {'noimod': value})
        # mobmod
        for value in ('1', '2', '3'):
            self.transfer('mobmod%s' % value, 'an n-channel tied-body device (%s, mobmod %s), vds 0.05 V' % (nm, value), vd=0.05, changes={'mobmod': value})
        # temperatures and tnom
        for temp, tag in (('-40', 'm40'), ('125', '125')):
            self.output('temperature_%s_output' % tag, 'an n-channel floating-body device (%s) at %s °C, vgs 1.5 V' % (nm, temp), options=['.options temp=%s' % temp])
            self.transfer('temperature_%s_transfer' % tag, 'an n-channel tied-body device (%s) at %s °C, vds 0.05 V' % (nm, temp), vd=0.05, options=['.options temp=%s' % temp])
        self.transfer('tnom_50', 'an n-channel tied-body device (%s with tnom 50 °C) at 27 °C, vds 1.5 V' % nm, changes={'tnom': '50.0'})
        self.transfer('instance_temperature', 'an n-channel tied-body device (%s) in a run at 75 °C, the twin naming its instance temperature 75 °C and a dtemp of 10 K, which the given temp overrides (ngspice has no instance temperature)' % nm,
                      options=['.options temp=75'], instance={'temp': '75.0', 'dtemp': '10.0'})
        if m.key in ('fd', 'dd'):
            # b3soi*check.c 176, 317-348: paramchk 1 replaces a2 above 1 by 1 and a1 by 0, and a negative rdsw by 0
            self.output('paramchk_clamps', 'an n-channel floating-body device (%s with paramchk 1, a2 1.5, a1 0.5 and rdsw -100, which the check replaces by a2 1, a1 0 and rdsw 0), vgs 1.5 V' % nm,
                        changes={'paramchk': '1', 'a2': '1.5', 'a1': '0.5', 'rdsw': '-100.0'})
        # the setter's rescale of a doping given in 1/m^3 (b3soi*mpar.c: nch above 1e20 and ngate above 1e23 times 1e-6)
        self.transfer('doping_per_cubic_metre', 'an n-channel tied-body device (%s with nch 4e23 and ngate 5e25, which the setter takes in 1/m^3: 4e17 and 5e19 per cm^3), vds 1.5 V' % nm,
                      changes={'nch': '4e+23', 'ngate': '5e+25'})
        # the geometry grid
        for l, w, tag in (('2.5e-07', '1e-06', 'short_narrow'), ('2.5e-07', '2e-05', 'short_wide'), ('2e-06', '1e-06', 'long_narrow'), ('2e-06', '2e-05', 'long_wide')):
            self.transfer('geometry_%s' % tag, 'an n-channel tied-body device (%s), l %s m and w %s m, vds 1.5 V' % (nm, l, w), instance={'l': l, 'w': w})
        # binned cards
        self.binned()
        # the full card
        full = 'every param of the module the cards of tests/%s leave at their defaults given another value (the full card)' % sub
        self.output('full_card_output', 'an n-channel floating-body device of %s, vgs 1.5 V' % full, full=True)
        self.transfer('full_card_transfer', 'an n-channel floating-body device of %s, vds 1.5 V' % full, variant='floating', full=True)
        if m.key in ('fd', 'dd'):
            # b3soifdacld.c 234-258 and b3soiddacld.c 235-255 leave the diffusion-to-back-gate capacitances gcde, gcse out of the
            # AC load that the transient load stamps (deviations.md B3SOIFD-2, B3SOIDD-2): the AC case holds the areas and
            # perimeters at 0, where both are 0, and the case full_card_back_gate_transient compares that charge in transient
            self.ac('full_card_ac', 'the capacitances of an n-channel floating-body device of %s in saturation, ad, as, pd and ps 0 so the diffusion-to-back-gate charge is 0 (ngspice-47 leaves it out of its AC load, deviations.md %s-2)' % (full, m.spec['sub'].upper().replace('BSIM3SOI', 'B3SOI')),
                    1.5, 2.0, full=True, instance={'ad': '0.0', 'as_': '0.0', 'pd': '0.0', 'ps': '0.0'})
            self.back_gate_transient(full)
        else:
            self.ac('full_card_ac', 'the capacitances of an n-channel floating-body device of %s in saturation' % full, 1.5, 2.0, full=True)
        self.noise('full_card_noise', 'the noise of an n-channel floating-body device of %s in saturation' % full, full=True)
        # the instance params and the flags
        inst = {'m': '2.0', 'ad': '2e-11', 'as_': '2e-11', 'pd': '1.4e-05', 'ps': '1.4e-05', 'nrd': '2.0', 'nrs': '3.0', 'nrb': '2.0', 'rth0': '0.004', 'cth0': '2e-05'}
        if m.key == 'pd':
            inst.update({'frbody': '1.5', 'nbc': '1.0', 'nseg': '2.0', 'pdbcp': '1e-06', 'psbcp': '1e-06', 'agbcp': '1e-12', 'aebcp': '1e-12', 'vbsusr': '0.1'})
        c = self.new('instance_parameters', 'an n-channel tied-body device (%s with rsh 10 and shmod 1) at vds 1.5 V and vgs 1.5 V with every instance param given: m 2, the areas, perimeters and squares, rth0 and cth0 of the instance%s' % (nm, ', the body contact parasitics and vbsusr, which no operating point reads' if m.key == 'pd' else ''))
        self.bias(c, 'nmos', 'contact', 1.5, 1.5, changes={'rsh': '10.0', 'shmod': '1'}, instance=inst)
        c.analysis = '.op'
        c.cell('op', ['i(vd)', 'i(vp)'], 'DC_CURRENT', 'the drain and contact currents')
        c = self.new('device_off', 'an n-channel tied-body device (%s) at vds 1.5 V and vgs 1.5 V given off, which only seeds the first iteration' % nm)
        self.bias(c, 'nmos', 'contact', 1.5, 1.5, instance={'off': 'true'})
        c.analysis = '.op'
        c.cell('op', ['i(vd)', 'i(vp)'], 'DC_CURRENT', 'the drain and contact currents')
        self.output('bjtoff', 'an n-channel floating-body device (%s) with bjtoff 1%s, vgs 1.0 V' % (nm, ', which B3SOIFD stores and never reads' if m.key == 'fd' else ': the parasitic bipolar current off'), vg=1.0, instance={'bjtoff': '1'})
        c = self.new('debug_op', 'an n-channel floating-body device (%s) with debug 2: the observation nodes the model adds hold internal values and change no current' % nm)
        self.bias(c, 'nmos', 'floating', 1.5, 1.5, instance={'debug': '2'})
        c.analysis = '.op'
        c.cell('op', ['i(vd)'], 'DC_CURRENT', 'the drain current')
        if m.key == 'pd':
            self.transfer('gate_current_igmod1', 'an n-channel tied-body device (%s with igmod 1), vds 1.5 V: the gate-to-body tunnelling current' % nm, changes={'igmod': '1'}, currents=['i(vd)', 'i(vg)', 'i(vp)'])
            # b3soipdacld.c 262 and 298 stamp the body row with m: the missing m of b3soipdld.c 4056 (deviations.md B3SOIPD-1) is of
            # the DC and transient Jacobian only, so AC with m 2 is a twin
            # b3soipdld.c 305-316: with vbsusr the small-signal load evaluates the device at vbs = vbsusr
            self.ac('ac_vbsusr', 'the capacitances of an n-channel floating-body device (%s with capmod 3, vbsusr 0.5) in saturation: the small-signal load at vbs = vbsusr' % nm, 1.5, 2.0, changes={'capmod': '3'}, instance={'vbsusr': '0.5'})
            self.noise('noise_vbsusr', 'the noise of an n-channel floating-body device (%s, kf 1e-26, af 1.2, ef 1.1, vbsusr 0.5) in saturation, the drain fed through 2 kOhm: the noise load at vbs = vbsusr' % nm, instance={'vbsusr': '0.5'})
            self.ac('ac_multiplier', 'the capacitances of two parallel n-channel floating-body devices (%s, m 2) in saturation' % nm, 1.5, 2.0, instance={'m': '2.0'})
        # initial conditions
        c = self.new('initial_conditions', 'an n-channel tied-body device (%s with rsh 10, so the drain and source resistances keep the holds of the initial conditions from closing a loop of potentials with the sources and the capacitor) started with uic from ic=vds,vgs,vbs,ves,vps: the drain on 1 pF charged to 1 V and fed through 10 kOhm, the gate held at 1 V, the contact on 10 kOhm' % nm)
        c.source('vdd', 'dd', '0', 1.5); c.resistor('rd', 'dd', 'd', 10000.0); c.capacitor('cd', 'd', '0', 1e-12, ic=1.0)
        c.source('vg', 'g', '0', 1.0); c.source('vs', 's', '0', 0.0); c.source('ve', 'e', '0', 0.0)
        c.resistor('rp', 'p', '0', 10000.0)
        self.place(c, 'm1', self.card(c, 'nmos', 'contact', {'rsh': '10.0'}), 'contact', 'd', 'g', 's', 'e', p='p', instance={'w': '1e-05', 'l': '2.5e-07', 'ic': (1.0, 1.0, 0.0, 0.0, 0.0)})
        c.analysis = '.tran 10p 2n uic'
        c.cell('tran', ['v(d)', 'v(p)'], 'TRAN_VOLTAGE', 'the drain and contact voltages')
        # the terminal lists ngspice cannot write
        if m.key in ('fd', 'dd'):
            self.refusals.append(('a temperature terminal tied to an outside thermal network', 'dc', 'ngspice-47 keeps the temperature node of %s inside the device and never connects an outside node to it (%sset.c), so a network on the terminal t has no ngspice deck; the cases self_heating_* leave the terminal to the device' % (m.spec['sub'].upper().replace('BSIM3SOI', 'B3SOI'), 'b3soi' + m.key)))

    def binned(self):
        m = self.m
        nm = "the card of tests/%s/%s" % (m.spec['sub'], m.spec['nmod'])
        for unit, tag, scale_l, scale_p in (('1', 'micron', 1.0, 1.0), ('0', 'metre', 1e-6, 1e-12)):
            binned = []
            for name in m.order:
                if not m.is_binned(name):
                    continue
                base = m.binned_base(name)
                value = float(m.full(base)) if base not in FULL_EXCLUDED else 1.0
                if value == 0.0:
                    # the card zeroes the base (rdsw, etab, dvt1w, ...): the binning terms are scaled from its default instead
                    value = m.default(base) or 1.0
                kind = name[0]
                factor = {'l': 0.01 * scale_l, 'w': 0.1 * scale_l, 'p': 0.001 * scale_p}[kind]
                binned.append((name, repr(value * factor)))
            changes = {'binunit': unit}
            what = 'every length, width and cross-term binning param given, binunit %s (lengths in %s)' % (unit, 'µm' if unit == '1' else 'm')
            self.transfer('binned_%s_transfer' % tag, 'an n-channel floating-body device (%s), %s, vds 1.5 V' % (nm, what), variant='floating', changes=changes, binned=binned)
            if unit == '1':
                self.output('binned_%s_output' % tag, 'an n-channel floating-body device (%s), %s, vgs 1.5 V' % (nm, what), changes=changes, binned=binned)


def coverage(model, directory):
    texts = [open(os.path.join(directory, f)).read() for f in os.listdir(directory) if f.endswith('.msl') and f != 'devices.msl']
    texts = ['\n'.join(line.split('//')[0] for line in t.split('\n')) for t in texts]
    uncovered = [n for n in model.order if not any((n + ':') in t or (n + ' :') in t for t in texts)]
    defaulted = []
    for n in model.order:
        d = model.params[n].default
        if d in (None, 'None'):
            continue
        values = []
        for t in texts:
            rest = t
            while (n + ':') in rest:
                at = rest.index(n + ':')
                v = rest[at + len(n) + 1:]
                depth = 0; end = len(v)
                for i, ch in enumerate(v):
                    if ch in '([{': depth += 1
                    elif ch in ')]': depth -= 1
                    elif ch == '}':
                        depth -= 1
                        if depth < 0: end = i; break
                    elif ch == ',' and depth == 0: end = i; break
                values.append(v[:end].strip())
                rest = v[end:]
        if values and all(v == d for v in values):
            defaulted.append(n)
    return uncovered, defaulted


def main(key):
    model = Model(key)
    directory = ROOT + 'bsim3_soi_' + key
    if os.path.isdir(directory):
        shutil.rmtree(directory)
    os.makedirs(directory)
    bench = Bench(model)
    bench.deck_t3(); bench.deck_t4(); bench.deck_t5(); bench.deck_inv2(); bench.deck_ramp(); bench.deck_ring()
    bench.generated()
    for case in bench.cases:
        case.write(directory)
    header = ['The parity matrix of the %s (design §6.2): the library\'s %s and its terminal lists against ngspice-47.' % (model.spec['long'], model.spec['base']),
              "The cards are those of ngspice's tests/%s/{%s,%s}; the decks t3, t4, t5, inv2, RampVg2 and ring51 of that" % (model.spec['sub'], model.spec['nmod'], model.spec['pmod']),
              'directory are translated case by case (a nested sweep becomes one case per value of its second source, `.option` lines',
              'other than temp are left out because the twin has no such knob). Written by T132\'s generator; every twin is compiled.']
    rings = sorted(case.name for case in bench.cases if case.name.startswith('ring51_'))
    if rings:
        header.append('For the build lane: `MatrixWalker::walk_case` splits the cases %s out of this matrix\'s test, each a test of its own, because' % ', '.join(rings))
        header.append('they are heavy (104 instances) and may need their own memory scope.')
    write_matrix(directory, header, bench.cases, bench.refusals)
    write_devices(directory)
    uncovered, defaulted = coverage(model, directory)
    cells = sum(len(c.cells) for c in bench.cases) + len(bench.refusals)
    print('%s: %d cases, %d cells (%d reasons); uncovered %s; defaulted-only %s' % (key, len(bench.cases), cells, len(bench.refusals), uncovered, defaulted))


if __name__ == '__main__':
    for key in sys.argv[1:]:
        main(key)
