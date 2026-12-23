"""The parity matrices of the BSIM3SOI models (task T132): `bsim3_soi_pd`, `bsim3_soi_fd`, `bsim3_soi_dd`.

Run: python3 gen_bsim3soi.py pd|fd|dd. Writes crates/piperine-parity/tests/spice/soi/bsim3_soi_<x>/ and prints the params
no twin sets to a non-default value.
"""
import copy, os, sys, shutil
sys.path.insert(0, os.path.dirname(__file__))
from params import module_params
from cards import card as read_card, NG
from twin import Case, Card, Param, TURNED, number, write_matrix, write_devices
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
MSL_ONLY = {'polarity', 'ic'}
# Never in the full card: each has its own case (the reason is in the case's title).
FULL_EXCLUDED = {'polarity', 'l', 'w', 'm', 'off', 'debug', 'vbsusr', 'ic', 'ddmod', 'binunit'}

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
        # a change to None leaves the param out of the card
        values = [(n, changes.pop(n, v)) for n, v in values]
        values = [(n, v) for n, v in values if v is not None]
        for n, v in changes.items():
            if v is None:
                continue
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
        ic = instance.pop('ic', None)  # ngspice's ic=vds,vgs,vbs,ves,vps: an element the card leaves out is `None` in the param `ic`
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
            fields.append((None, 'ic: [%s]' % ', '.join(['Some(%s)' % number(v) for v in ic] + ['None'] * (5 - len(ic)))))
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

    def body_bias_moves(self, vb):
        """Whether a tied body at `vb` asks ngspice a question of its own: B3SOIFD's body bias moves no current (ngspice-47
        gives -0.3, 0, 0.3 and 0.5 V the same answer to the last digit), B3SOIDD's -0.3 V gives the answer of 0 V."""
        if self.m.key == 'fd':
            return vb == 0.0
        if self.m.key == 'dd':
            return vb >= 0.0
        return True

    def quiet(self):
        """The quantities ngspice holds at 0 for this model: B3SOIFD loads no current into the body contact or the body
        (`b3soifdld.c` 3131-3139), so its `i(vp)`, `i(vb)` and `v(p)` are 0 in every deck."""
        return {'i(vp)', 'i(vb)', 'v(p)'} if self.m.key == 'fd' else set()

    def drop_quiet(self):
        """Takes the quantities of `quiet` out of every cell; a cell left empty goes."""
        quiet = self.quiet()
        for case in self.cases:
            for cell in case.cells:
                cell['quantities'] = [q for q in cell['quantities'] if q not in quiet]
            case.cells = [cell for cell in case.cells if cell['quantities']]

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
            # B3SOIDD's t4 at 0 V gives t5_ve0's answer
            if not self.body_bias_moves(float(vb)) or self.m.key == 'fd' or (self.m.key == 'dd' and float(vb) == 0.0):
                continue  # B3SOIFD: the tied body at 0 V is t5_ve0's floating body (see the header)
            c = self.new('t4_vb%s' % tag, "ngspice's tests/%s/t4.cir, its second sweep taken at a body contact bias of %s V: an n-channel tied-body transfer characteristic at vds 0.05 V%s" % (self.m.spec['sub'], vb, self.PD_LIST if self.m.key == 'pd' else ''))
            c.source('vd', 'd', '0', 0.05); c.source('vs', 's', '0', 0.0); c.source('ve', 'e', '0', 0.0); c.source('vg', 'g', '0', 3.0); c.source('vb', 'b', '0', vb)
            self.place(c, 'm1', self.card(c, 'nmos', 'contact'), 'contact', 'd', 'g', 's', 'e', p='b', instance={'w': '1e-05', 'l': '2.5e-07'})
            c.analysis = '.dc vg 0 1.5 0.01'
            if float(vb) <= 0.0:
                # the contact at or below the source's potential carries less than the floor (B3SOIPD 9.4e-13 A at -0.3 V)
                c.cell('dc', ['i(vs)'], 'DC_CURRENT', 'the source current')
            else:
                c.cell('dc', ['i(vs)', 'i(vb)'], 'DC_CURRENT', 'the source and body contact currents')

    def deck_t5(self):
        for ve, tag in (('-4.0', 'm4'), ('0.0', '0'), ('4.0', '4')):
            if self.m.key == 'pd' and ve != '0.0':
                continue  # B3SOIPD: ngspice-47 gives the three back gate biases the same i(vs) (see the header)
            c = self.new('t5_ve%s' % tag, "ngspice's tests/%s/t5.cir, its second sweep taken at a back gate bias of %s V: an n-channel floating-body transfer characteristic at vds 0.05 V" % (self.m.spec['sub'], ve))
            c.source('vd', 'd', '0', 0.05); c.source('vs', 's', '0', 0.0); c.source('ve', 'e', '0', ve); c.source('vg', 'g', '0', 3.0)
            self.place(c, 'm1', self.card(c, 'nmos', 'floating'), 'floating', 'd', 'g', 's', 'e', instance={'w': '1e-05', 'l': '2.5e-07'})
            c.analysis = '.dc vg 0 1.5 0.01'
            c.cell('dc', ['i(vs)'], 'DC_CURRENT', 'the source current')

    def inverter(self, c, nmos_instance=None):
        """The inverter of inv2.cir between `dd`, `ss` and the back gate `e`, input `nin`, output `nout`; `nmos_instance`
        adds instance params to the n-channel device."""
        self.place(c, 'm1', self.card(c, 'pmos', 'floating'), 'floating', 'nout', 'nin', 'dd', 'e', instance={'w': '2e-05', 'l': '2.5e-07'})
        self.place(c, 'm2', self.card(c, 'nmos', 'floating'), 'floating', 'nout', 'nin', 'ss', 'e', instance={'w': '1e-05', 'l': '2.5e-07'} | (nmos_instance or {}))

    def deck_inv2(self):
        c = self.new('inv2', "ngspice's tests/%s/inv2.cir (its nodes in and out named nin and nout, its options left out): a floating-body CMOS inverter, the back gate at 1.25 V, its transfer curve" % self.m.spec['sub'])
        c.source('vin', 'nin', '0', 2.5); c.source('vdd', 'dd', '0', 2.5); c.source('vss', 'ss', '0', 0.0); c.source('ve', 'e', '0', 1.25)
        self.inverter(c)
        c.analysis = '.dc vin 0 2.5 0.01'
        c.cell('dc', ['v(nout)'], 'DC_VOLTAGE', 'the output voltage')

    def inverter_transient(self, name='inverter_transient', what='the intrinsic, overlap and junction charges in transient', nmos_instance=None):
        # B3SOIDD: from an input at 0 V ngspice-47 aborts at the first time point ('Timestep too small ... trouble with node
        # ve#branch', its operating point found by source stepping only); from 0.5 V it steps
        # the others start 0.2 V from the rail, where a voltage is held by its own size and not by the floor of 1e-6 V
        low, high = (0.5, 2.0) if self.m.key == 'dd' else (0.2, 2.5)
        c = self.new(name, 'the inverter of inv2.cir driven by a %g to %g V pulse through 10 kOhm and loaded by 50 fF: %s' % (low, high, what))
        c.pulse('vin', 'drive', '0', low, low, high, 1e-10, 2e-10, 2e-10, 8e-10, 1.0)
        c.resistor('rin', 'drive', 'nin', 10000.0)
        c.source('vdd', 'dd', '0', 2.5); c.source('vss', 'ss', '0', 0.0); c.source('ve', 'e', '0', 0.0)
        self.inverter(c, nmos_instance)
        c.capacitor('cl', 'nout', '0', 5e-14)
        c.analysis = '.tran 20p 2.4n 0 2p'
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
                              "the floating body is a signal inside the device module; the walker reads a reported value (`@m1[name=device.name]`, SPM-17) at an operating point only, and RampVg2 is a transient, so the drain voltage of the case ramp_vg2 is compared instead (the case reported_quantities compares reported values at an operating point)"))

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
        if self.m.key == 'dd':
            self.refusals.append(("ngspice's tests/bsim3soidd/ring51.cir: the oscillation of the 51-stage ring", 'tran', "ngspice has no waveform to compare: it solves the ring only at its loose tolerances and a coarse step, where v(buf) is some 900 times the bound from the run at a step five times finer, and two finer runs are some 700 times the bound from each other; at tight tolerances it ends with 'Timestep too small' (a device leaving a gate at 0 V, the fault that ends inverter_transient from an input at 0 V). The charges of both polarities are held by inverter_transient"))
            return
        c = self.new('ring51_transient', "ngspice's tests/%s/ring51.cir (its nodes in and out named nin and nout, its options left out): the 51-stage floating-body ring oscillator, held by the 2 V between its ends until the supply has settled and then released, its transient" % self.m.spec['sub'])
        # the deck of ngspice releases the ring while the supply ramps, when every inner node is still near its unstable point:
        # the waveform is then set by the step and not by the model
        c.pulse('vin', 'nin', 'nout', 2.0, 2.0, 0.0, 3e-09, 5e-10, 1.0, 1.0, 1.0)
        c.pulse('vdd', 'dd', '0', 0.0, 0.0, 2.0, 0.0, 1e-09, 1.0, 1.0, 1.0)
        self.ring(c)
        c.analysis = '.tran 0.05n 5.5n 3n 5p'
        c.transient_options = c.transient_options.replace('reltol=1e-6', 'reltol=1e-7')
        c.cell('tran', ['v(buf)'], 'TRAN_VOLTAGE', 'the output of the buffer after the ring')
        if self.m.key == 'pd':
            c = self.new('ring51_dc', "ngspice's tests/bsim3soipd/ring51.cir (its nodes in and out named nin and nout, its options left out): the 51-stage ring oscillator, its supply swept from 0 to 2 V")
            c.source('vin', 'nin', 'nout', 2.0)
            c.source('vdd', 'dd', '0', 0.0)
            self.ring(c)
            c.analysis = '.dc vdd 0 2 0.01'
            c.point_options = c.point_options.split(' itl1')[0]  # 204 devices: gmin stepping ends where 5000 iterations take minutes
            c.cell('dc', ['v(nout)'], 'DC_VOLTAGE', 'the output of the ring')
        else:
            self.refusals.append(("ngspice's tests/%s/ring51.cir: the supply sweep" % self.m.spec['sub'], 'dc', "the deck comments its `.dc vdd 0 2 0.01` out (`*.dc`), so ngspice's own regression has no DC run of this model's ring" + ('' if self.m.key == 'dd' else '; the transient is the case ring51_transient')))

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

    def biases(self, name, title, polarity, variant, swept, values, fixed, changes=None, instance=None, full=False):
        """Operating points in the place of a sweep: one device of the card per value, alike in all but the bias `swept` (`vd` or `vg`),
        the other held at `fixed`, each drain on a source of its own. With `shmod` 1 a `.dc` sweep of ngspice is not a row of
        operating points: `here->phi` keeps the temperature of the point before (ledger B3SOIPD-7, B3SOIFD-6, B3SOIDD-5)."""
        given = ', '.join('%g' % value for value in values)
        c = self.new(name, '%s, %s at %s V, a device each' % (title, swept, given))
        c.source('vs', 's', '0', 0.0); c.source('ve', 'e', '0', 0.0)
        p = b = t = None
        if 'contact' in variant or 'node' in variant:
            c.source('vp', 'p', '0', 0.0); p = 'p'
        if swept == 'vd':
            c.source('vg', 'g', '0', fixed)
        inst = {'w': '1e-05', 'l': '2.5e-07'}
        if full:
            inst.update(self.full_instance())
        inst.update(instance or {})
        card = self.card(c, polarity, variant, changes, full=full)
        for index, value in enumerate(values, 1):
            drain, gate = 'd%d' % index, 'g' if swept == 'vd' else 'g%d' % index
            c.source('vd%d' % index, drain, '0', value if swept == 'vd' else fixed)
            if swept == 'vg':
                c.source('vg%d' % index, gate, '0', value)
            if 'node' in variant:
                b = 'b%d' % index if self.m.key == 'pd' else '0'  # as in `bias`
            if 'heating' in variant:
                t = 't%d' % index
            self.place(c, 'm%d' % index, card, variant, drain, gate, 's', 'e', p=p, b=b, t=t, instance=inst)
        c.analysis = '.op'
        c.cell('op', ['i(vd%d)' % index for index in range(1, len(values) + 1)], 'DC_CURRENT', 'the drain currents')
        return c

    def lagging_sweep(self):
        """The reason cell of the sweeps with self-heating, on the device of `self_heating_contact`."""
        ledger, lines, swept, alone, bounds, count = {
            'pd': ('B3SOIPD-7', 'b3soipdld.c 361, 434-439 and 630', '3.241434e-3', '3.227491e-3', '4.3', 'every one of the eight sweeps of these cards, 0.9 to 5.4 times the bound'),
            'fd': ('B3SOIFD-6', 'b3soifdld.c 435', '2.893146e-3', '2.897487e-3', '1.5', 'the seven sweeps of these cards, 0.8 to 1.7 times the bound'),
            'dd': ('B3SOIDD-5', 'b3soiddld.c 462-466', '2.907632e-3', '2.912355e-3', '1.6', 'the seven sweeps of these cards, 0.8 to 2.4 times the bound')}[self.m.key]
        self.refusals.append(('the drain sweep of self_heating_contact (n-channel, shmod 1), vds 0 to 3 V in steps of 0.05 V: the drain current i(vd)', 'dc',
                              'a measured ngspice bug (ledger %s): with self-heating the load recomputes the surface potential phi from a temperature it holds from before the solution (%s), and a point of a sweep starts from the point before it (dctrcurv.c), so each point is solved with the phi of the point before: at vds 3 V the sweep gives %s A and an operating point at that bias alone %s A, %s times the bound. In MSL a dc sweep is a row of operating points (spec 14.15.5), so the library gives the second. Measured in %s; the cases self_heating_* and full_card_* compare operating points' % (ledger, lines, swept, alone, bounds, count)))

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

    def ac(self, name, title, vg, vdd, polarity='nmos', variant='floating', changes=None, instance=None, full=False, binned=None):
        c = self.new(name, title + ', the drain fed from %g V through 10 kOhm and the gate from %g V through 100 kOhm' % (vdd, vg))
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
        self.place(c, 'm1', self.card(c, polarity, variant, changes, full=full, binned=binned), variant, 'd', 'g', 's', 'e', p=p, instance=inst)
        c.analysis = '.ac dec 10 1k 10G'
        c.cell('ac', ['v(g)', 'v(d)'], 'AC_MAGNITUDE', 'the gate and drain voltages, magnitude and phase')
        return c

    def pmos_self_heating(self, card, heat):
        """B3SOIFD's and B3SOIDD's p-channel device with self-heating. ngspice's terminal current is wrong there (deviations.md
        B3SOIFD-5, B3SOIDD-4: the temperature term of the equivalent current is multiplied by the polarity twice), so no cell compares
        it: the case compares the values the instance reports, which the load evaluates at the temperature the device reaches and
        which are the current that heats it."""
        key = self.m.key
        ledger, lines, rise, wrong, right, bounds = {
            'fd': ('B3SOIFD-5', 'b3soifdld.c 3014-3018', '5.44385', '2.298872e-3', '2.390967e-3', '38.5'),
            'dd': ('B3SOIDD-4', 'b3soiddld.c 3894-3898', '5.88247', '2.480536e-3', '2.583493e-3', '39.9')}[key]
        c = self.new('pmos_self_heating', 'a p-channel floating-body device (%s, shmod 1) at vds -3 V and vgs -2 V, %s K above the run\'s temperature: the values ngspice reports of the instance (b3soi%sask.c), taken at the temperature it reaches' % (card, rise, key))
        self.bias(c, 'pmos', 'floating', -3.0, -2.0, changes=heat)
        c.analysis = '.op'
        c.cell('op', ['@m1[%s=device.%s]' % (q, q) for q in ('ids', 'gm', 'gds', 'vth', 'vdsat')], 'DC_CURRENT', 'the reported ids (the current that heats the device), gm, gds, vth and vdsat')
        self.refusals.append(('the device of pmos_self_heating (p-channel, shmod 1) at vds -3 V and vgs -2 V: the drain current i(vd)', 'op',
                              'a measured ngspice bug (ledger %s): %s put GmT delTemp inside the parenthesis multiplied by the polarity, with GmT already multiplied by it, so the converged current of a p-channel device is Ids + 2 gmT delTemp. ngspice gives i(vd) %s A where the instance reports ids %s A, %s times the bound; the rise of %s K is the thermal resistance 758.95 K/W (that of the n-channel self_heating_* cases, at every point of their sweeps) times 3 V times the reported ids. The library draws the reported ids' % (ledger, lines, wrong, right, bounds, rise)))

    def back_gate_transient(self, full, name='full_card_back_gate_transient', what='ad, as 2e-11 and pd, ps 1.4e-5', instance=None, binned=None, changes=None):
        """The full card's diffusion-to-back-gate charge in transient: the back gate driven through 100 kOhm across every branch
        of qse and qde (b3soifdld.c 2615-2723), the areas and perimeters given. With shmod 1 ngspice evaluates the operating point
        and the first step at the nominal `phi` and the later ones at that of the device's temperature (b3soifdld.c 361, 435,
        710-739; the same lines in the other two), so the back gate jumps by some 1e-4 V at the second step, whenever that is: a
        waveform that follows the step and not the model. The heating is held by the self_heating_* cases."""
        c = self.new(name, 'an n-channel floating-body device of %s, %s, vds 1 V and vgs 1 V, shmod 0, its back gate pulsed from 0 to 3 V through 100 kOhm: the diffusion-to-back-gate charges qde, qse through vsdfb, vsdth and the sidewall' % (full, what))
        c.source('vd', 'd', '0', 1.0); c.source('vg', 'g', '0', 1.0); c.source('vs', 's', '0', 0.0)
        c.pulse('vback', 'drive', '0', 0.0, 0.0, 3.0, 1e-10, 5e-10, 5e-10, 2e-09, 5e-09)
        c.resistor('re', 'drive', 'e', 100000.0)
        inst = {'w': '1e-05', 'l': '2.5e-07'}
        inst.update(self.full_instance())
        inst.update(instance or {})
        self.place(c, 'm1', self.card(c, 'nmos', 'floating', dict(changes or {}, shmod='0'), full=True, binned=binned), 'floating', 'd', 'g', 's', 'e', instance=inst)
        c.analysis = '.tran 25p 5n 0 2.5p'
        c.cell('tran', ['v(e)'], 'TRAN_VOLTAGE', 'the back gate voltage')
        return c

    def sidewall_alone(self, name, perimeter):
        """One instance of the two of the ledger's shared-sidewall case (B3SOIFD-3, B3SOIDD-3), placed alone: the full card with
        wint -5e-7 (weff 11 um against w 10 um), csdesw 1e-10 and no rth0, cth0, its perimeters `perimeter`, vds 1 V, vgs 1 V and
        its back gate pulsed from 0 to 3 V through 100 kOhm: the value that instance has in ngspice when no other of its size
        comes first, and the one the library gives it in any design."""
        c = self.new(name, 'one n-channel floating-body device of the full card with wint -5e-7 (weff 11 um against w 10 um), csdesw 1e-10 and no rth0, cth0, pd = ps = %s, alone: vds 1 V, vgs 1 V, its back gate pulsed from 0 to 3 V through 100 kOhm (the instance %s of the reason cell of ledger %s-3, alone; the sidewall csesw, cdesw of the perimeter %s weff)' % (perimeter, 'm1' if float(perimeter) == 0.0 else 'm2', self.m.spec['sub'].upper().replace('BSIM3SOI', 'B3SOI'), 'below' if float(perimeter) == 0.0 else 'beyond'))
        c.source('vd', 'd', '0', 1.0); c.source('vg', 'g', '0', 1.0); c.source('vs', 's', '0', 0.0)
        c.pulse('vback', 'drive', '0', 0.0, 0.0, 3.0, 1e-10, 5e-10, 5e-10, 2e-09, 5e-09)
        c.resistor('re', 'drive', 'e', 100000.0)
        card = self.card(c, 'nmos', 'floating', {'wint': '-5e-07', 'csdesw': '1e-10', 'rth0': None, 'cth0': None}, full=True)
        self.place(c, 'm1', card, 'floating', 'd', 'g', 's', 'e', instance={'w': '1e-05', 'l': '2.5e-07', 'pd': perimeter, 'ps': perimeter})
        c.analysis = '.tran 0.01n 3n 0 1p'
        c.cell('tran', ['v(e)'], 'TRAN_VOLTAGE', 'the back gate voltage')
        return c

    def noise(self, name, title, changes=None, full=False, instance=None, vg=1.0, vdd=2.0):
        c = self.new(name, title)
        c.source('vdd', 'dd', '0', vdd); c.resistor('rd', 'dd', 'd', 2000.0, noisy=True)
        c.source('vg', 'g', '0', vg, ac=1.0); c.source('vs', 's', '0', 0.0); c.source('ve', 'e', '0', 0.0)
        ch = {'kf': '1e-26', 'af': '1.2', 'ef': '1.1'}
        ch.update(changes or {})
        inst = {'w': '1e-05', 'l': '2.5e-07'}
        if full:
            inst.update(self.full_instance())
        inst.update(instance or {})
        self.place(c, 'm1', self.card(c, 'nmos', 'floating', ch, full=full), 'floating', 'd', 'g', 's', 'e', instance=inst)
        c.analysis = '.noise v(d) vg dec 10 10 100meg'
        if self.m.key == 'fd':
            # b3soifdnoi.c 250 leaves the logarithm of the floating-body source unset and the integration reads it: ngspice's
            # total is not a number (deviations.md B3SOIFD-4), so the density alone is compared
            c.cell('noise', ['onoise'], 'NOISE', 'the output noise density')
        else:
            c.cell('noise', ['onoise', 'onoise_total'], 'NOISE', 'the output noise density and its total')
        return c

    def turned(self, *names):
        """The named cases again with the drain and the source of the device exchanged: which side each current, charge and noise source
        lands on in reverse mode, and which side's params it reads."""
        for name in names:
            case = copy.deepcopy(next(c for c in self.cases if c.name == name))
            case.name = 'turned_' + name
            for cell in case.cells:
                cell['case'] = case.name
                cell['condition'] = cell['condition'].replace(case.title, case.title + TURNED, 1)
            case.turn()
            self.cases.append(case)

    def reverse_mode(self):
        """The mechanisms the C exchanges when the drain is below the source, with the two sides' values unlike. The self-heating of
        B3SOIPD is not among them: ngspice has it wrong in reverse mode (ledger B3SOIPD-6)."""
        nm = "the card of tests/%s/%s" % (self.m.spec['sub'], self.m.spec['nmod'])
        self.ac('ac_overlaps_unlike', 'the capacitances of an n-channel floating-body device (%s with cgdo 5e-10, cgso 2e-10, cgdl 1e-9, cgsl 4e-10 and ckappa 0.1), the overlaps of the two sides unlike' % nm, 0.7, 2.0,
                changes={'cgdo': '5e-10', 'cgso': '2e-10', 'cgdl': '1e-09', 'cgsl': '4e-10', 'ckappa': '0.1'})
        self.turned('ac_overlaps_unlike', 'noise_noimod4', *{
            'pd': ('binned_ionization', 'binned_bipolar', 'gate_induced_drain_leakage', 'gate_current_igmod1'),
            'dd': ('binned_ionization', 'gate_induced_drain_leakage', 'self_heating_contact'),
            'fd': ('output_contact_vg10', 'self_heating_contact')}[self.m.key])

    def generated(self):
        m = self.m
        sub = m.spec['sub']
        nm = "the card of tests/%s/%s" % (sub, m.spec['nmod'])
        pm = "the card of tests/%s/%s" % (sub, m.spec['pmod'])
        # id-vgs at high vds at three body biases (t4 holds the low vds)
        for vb, tag in ((-0.3, 'm03'), (0.0, '00'), (0.3, '03')):
            if not self.body_bias_moves(vb):
                continue
            self.transfer('transfer_high_vb%s' % tag, 'an n-channel tied-body device (%s), vds 1.5 V, the body contact at %s V' % (nm, vb), vb=vb, currents=['i(vd)', 'i(vp)'])
        # id-vds at four vgs, tied body (t3 holds the floating body)
        for vg, tag in ((0.5, '05'), (1.0, '10'), (2.0, '20'), (3.0, '30')):
            self.output('output_contact_vg%s' % tag, 'an n-channel tied-body device (%s), vgs %s V, the contact at the source' % (nm, vg), variant='contact', vg=vg, currents=['i(vd)', 'i(vp)'])
        self.output('reverse_floating', 'an n-channel floating-body device (%s) in reverse mode, vgs 1.5 V' % nm, reverse=True)
        # each terminal list at a gate bias of its own: at one bias ngspice gives the lists of a body that no current reaches the
        # same answer (B3SOIFD: the floating and tied bodies alike), and two cells would ask one question
        self.output('reverse_contact', 'an n-channel tied-body device (%s) in reverse mode, vgs 1.2 V' % nm, variant='contact', vg=1.2, reverse=True)
        # the other polarity
        self.output('pmos_output_floating', 'a p-channel floating-body device (%s), vgs -1.5 V, its kink' % pm, polarity='pmos')
        self.transfer('pmos_transfer_low', 'a p-channel tied-body device (%s), vds -0.05 V' % pm, polarity='pmos', vd=-0.05)
        self.transfer('pmos_transfer_high', 'a p-channel tied-body device (%s), vds -1.5 V' % pm, polarity='pmos', vd=-1.5)
        self.output('pmos_reverse', 'a p-channel floating-body device (%s) in reverse mode, vgs -1.5 V' % pm, polarity='pmos', reverse=True)
        # the six-terminal list
        c = self.output('body_node_output', 'an n-channel device of six terminals (%s): %s' % (nm, 'the body a node of its own, joined to the grounded contact by rbody' if m.key == 'pd' else 'the contact grounded and the sixth node, which the model never reads, grounded'), variant='node', vg=1.5)
        if m.key == 'pd':
            c = self.new('body_node_op', 'an n-channel device of six terminals (%s) at vds 1.5 V and vgs 1.5 V, the body a node of its own joined by rbody to the contact at -0.2 V' % nm)
            self.bias(c, 'nmos', 'node', 1.5, 1.5, vb=-0.2)
            c.analysis = '.op'
            c.cell('op', ['v(b)'], 'DC_VOLTAGE', 'the body voltage')
            c.cell('op', ['i(vd)', 'i(vp)'], 'DC_CURRENT', 'the drain and contact currents')
        # self-heating: the biases of each case are those at which every param that moves the sweep moves a drain current
        heat = {'shmod': '1'}
        at = {'pd': {'internal': (0.05, 1.15, 3.0), 'port': (0.05, 1.1, 1.55, 3.0), 'contact': (0.5, 3.0), 'node': (0.4, 1.25, 3.0)},
              'fd': {'internal': (0.2, 1.2, 3.0), 'port': (0.2, 1.0, 3.0), 'contact': (0.75, 3.0), 'node': (0.5, 3.0)},
              'dd': {'internal': (0.2, 1.5, 2.2, 3.0), 'port': (0.2, 1.15, 1.9, 3.0), 'contact': (0.9, 3.0), 'node': (0.65, 3.0)}}[m.key]
        self.biases('self_heating_internal', 'n-channel floating-body devices of four terminals (%s, shmod 1) at vgs 2 V, the temperature node inside the device' % nm, 'nmos', 'floating', 'vd', at['internal'], 2.0, changes=heat)
        self.biases('self_heating_port', 'n-channel floating-body devices with their temperature terminals (%s, shmod 1) at vgs 1.8 V%s' % (nm, ', the deck the six-node list d g s e b t with b on a net of its own (b3soipddef.h 40-42: the sixth node is the temperature node, and with no seventh the body floats)' if m.key == 'pd' else ' (ngspice keeps the node inside, the twin leaves the terminal to the device)'), 'nmos', 'heating', 'vd', at['port'], 1.8, changes=heat)
        self.biases('self_heating_contact', 'n-channel tied-body devices with their temperature terminals (%s, shmod 1) at vgs 1.6 V' % nm, 'nmos', 'contact_heating', 'vd', at['contact'], 1.6, changes=heat)
        self.biases('self_heating_node', 'n-channel devices of six terminals and the temperature terminal (%s, shmod 1) at vgs 1.4 V' % nm, 'nmos', 'node_heating', 'vd', at['node'], 1.4, changes=heat)
        self.lagging_sweep()
        if m.key == 'pd':
            self.biases('pmos_self_heating', 'p-channel floating-body devices (%s, shmod 1) at vgs -2 V' % pm, 'pmos', 'floating', 'vd', (-0.15, -2.3, -3.0), -2.0, changes=heat)
        else:
            self.pmos_self_heating(pm, heat)
        # B3SOIDD: from a gate at 0 V ngspice-47 aborts at the first steps ('Timestep too small ... trouble with node ve#branch');
        # from 0.5 V it steps
        low = 0.5 if m.key == 'dd' else 0.0
        # on the cards' own rth0 (0.005, 0.006) with cth0 1e-5 the thermal time constant is far beyond the 4 ns run and cth0 moves
        # v(d) by less than the bound; rth0 0.05 with these values puts it inside the pulse
        thermal = {'shmod': '1', 'rth0': '0.05', 'cth0': '1e-09' if m.key == 'pd' else '1e-07'}
        given = '5e-10' if m.key == 'pd' else '2e-08'  # the instance's cth0, which replaces the card's
        # one case takes cth0 from the instance, over the card's, and one from the card alone
        for name, on_card, on_instance, words in (('self_heating_transient', thermal['cth0'], {'cth0': given}, '%s on the card and %s on the instance' % (thermal['cth0'], given)),
                                                  ('self_heating_transient_card', given, {}, '%s on the card' % given)):
            c = self.new(name, 'an n-channel floating-body device (%s, shmod 1%s, cth0 %s) fed through 1 kOhm, its gate pulsed%s to 2 V: the thermal time constant in transient%s' % (nm, ', rth0 0.05', words, ' from %g' % low if low else '', '; compared from 50 ps, after the jump of v(d) at its second point, where phi takes the temperature' if m.key == 'dd' else ''))
            c.source('vdd', 'dd', '0', 2.5); c.resistor('rd', 'dd', 'd', 1000.0)
            c.pulse('vg', 'g', '0', low, low, 2.0, 1e-10, 1e-10, 1e-10, 2e-09, 1.0)
            c.source('vs', 's', '0', 0.0); c.source('ve', 'e', '0', 0.0)
            self.place(c, 'm1', self.card(c, 'nmos', 'floating', dict(thermal, cth0=on_card)), 'floating', 'd', 'g', 's', 'e', instance=dict({'w': '1e-05', 'l': '2.5e-07'}, **on_instance))
            # B3SOIDD conducts before the pulse: v(d) jumps by 4 mV at the second point, whatever the step, where phi takes the
            # temperature (b3soiddld.c 462-467; 1.9 times the bound), so the comparison starts at 50 ps
            c.analysis = '.tran 50p 4n 50p 2.5p' if m.key == 'dd' else '.tran 50p 4n 0 2.5p'
            c.transient_options = c.transient_options.replace('reltol=1e-6', 'reltol=1e-7')
            c.cell('tran', ['v(d)'], 'TRAN_VOLTAGE', 'the drain voltage')
        # the junctions of the body
        for name, sweep, what in (('junction_forward', '.dc vp 0 0.9 0.02', 'forward'), ('junction_reverse', '.dc vp -2 0 0.05', 'reverse')):
            if m.key == 'fd' or (m.key == 'dd' and what == 'reverse'):
                continue  # no current above the floor (see the header)
            c = self.new(name, 'the body junctions of an n-channel tied-body device (%s) %s biased from the contact, drain, source and gate at 0 V' % (nm, what))
            self.bias(c, 'nmos', 'contact', 0.0, 0.0)
            c.analysis = sweep
            c.cell('dc', ['i(vp)', 'i(vd)', 'i(vs)'], 'DC_CURRENT', 'the contact, drain and source currents')
        # capacitances in AC at six biases
        cap = m.card_value('nmos', 'capmod') or '2'
        for name, vg, vdd, what in (('ac_accumulation', -1.0, 0.0, 'accumulation'), ('ac_depletion', 0.3, 0.05, 'depletion'), ('ac_linear', 1.5, 0.1, 'the linear region'),
                                    ('ac_saturation', 1.5, 2.0, 'strong inversion'), ('ac_pinched_off', 0.7, 5.0, 'saturation'), ('ac_reverse', 1.5, -0.5, 'reverse mode')):
            self.ac(name, 'the capacitances of an n-channel floating-body device (%s, capmod %s) in %s' % (nm, cap, what), vg, vdd)
        self.ac('ac_contact_saturation', 'the capacitances of an n-channel tied-body device (%s), the contact grounded' % nm, 1.3, 2.0, variant='contact')
        self.ac('pmos_ac_saturation', 'the capacitances of a p-channel floating-body device (%s)' % pm, -1.5, -2.0, polarity='pmos')
        for value in ('0', '2', '3'):
            if value == cap or (m.key in ('fd', 'dd') and value == '2'):
                continue  # B3SOIFD, B3SOIDD: capmod 2 gives the card's capmod 3 answer (see the header)
            self.ac('ac_saturation_capmod%s' % value, 'the capacitances of an n-channel floating-body device (%s) with capmod %s%s' % (nm, value, ': no intrinsic charge' if value == '0' else ''), 1.5, 2.0, changes={'capmod': value})
        for value, tag in (('0.5', '05'), ('1.0', '10')):
            # the gate at 0.7 V: in strong inversion xpart 0.5 moves no answer beyond the contract (B3SOIFD, B3SOIDD, measured)
            self.ac('ac_saturation_xpart%s' % tag, 'the capacitances of an n-channel floating-body device (%s) with xpart %s' % (nm, value), 0.7, 2.0, changes={'xpart': value})
        self.inverter_transient()
        # noise per noimod
        for value in ('1', '2', '3', '4'):
            self.noise('noise_noimod%s' % value, 'the noise of an n-channel floating-body device (%s, kf 1e-26, af 1.2, ef 1.1, noimod %s) with the drain fed through 2 kOhm' % (nm, value), {'noimod': value})
        if m.key == 'fd':
            self.refusals.append(('the noise of noise_noimod1: the integrated output noise onoise_total', 'noise',
                                  'a measured ngspice bug (ledger B3SOIFD-4): b3soifdnoi.c 250 sets the density of the floating-body source to 0 and never writes its logarithm, which the integration (290-295) reads, so ngspice prints onoise_total as not a number (0x7ff8000000000000) while every density is finite. The library has the integral of the densities; the noise cases compare the density onoise'))
        # mobmod
        # mobmod 3 has no case: the cards' mobmod 0 runs its law (the else branch of b3soi*ld.c), so it would ask t4_vbm03's
        # question (B3SOIPD) or t5_ve0's (B3SOIFD, B3SOIDD, whose body bias moves nothing here) (see the header)
        for value in ('1', '2'):
            # the body contact at -0.3 V: at a body bias of 0 mobmod 1 and 3 are one law (B3SOIPD: the same i(vd), measured)
            self.transfer('mobmod%s' % value, 'an n-channel tied-body device (%s, mobmod %s), vds 0.05 V, the body contact at -0.3 V' % (nm, value), vd=0.05, vb=-0.3, changes={'mobmod': value})
        # temperatures and tnom
        for temp, tag in (('-40', 'm40'), ('125', '125')):
            self.output('temperature_%s_output' % tag, 'an n-channel floating-body device (%s) at %s °C, vgs 1.5 V' % (nm, temp), options=['.options temp=%s' % temp])
            self.transfer('temperature_%s_transfer' % tag, 'an n-channel tied-body device (%s) at %s °C, vds 0.05 V' % (nm, temp), vd=0.05, options=['.options temp=%s' % temp])
        self.transfer('tnom_50', 'an n-channel tied-body device (%s with tnom 50 °C) at 27 °C, vds 1.5 V' % nm, changes={'tnom': '50.0'})
        # BSIM3SOI has no instance temp or dtemp (b3soi*.c): the device runs at the run's temperature
        self.transfer('temperature_75_saturation', 'an n-channel tied-body device (%s) at 75 °C, the run\'s temperature, which the instance takes (ngspice\'s BSIM3SOI instance has no temp or dtemp), vds 1.5 V' % nm,
                      options=['.options temp=75'])
        # b3soi*check.c (fd, dd 176, 317-348; pd 212, 323-345): paramchk 1 replaces a2 above 1 by 1 and a1 by 0, and a
        # negative rdsw by 0
        self.output('paramchk_clamps', 'an n-channel floating-body device (%s with paramchk 1, a2 1.5, a1 0.5 and rdsw -100, which the check replaces by a2 1, a1 0 and rdsw 0), vgs 1.5 V' % nm,
                    changes={'paramchk': '1', 'a2': '1.5', 'a1': '0.5', 'rdsw': '-100.0'})
        # the body coefficients the size block reads when k1 and k2 are left out (b3soi*temp.c: k1, k2 from gamma1, gamma2,
        # vbx, vbm and xt); the card gives k1 and k2, which no other case leaves out
        self.transfer('body_coefficients', 'an n-channel tied-body device (%s without k1 and k2, which gamma1 0.5, gamma2 0.4, vbx -1 and vbm -2 give), vds 1.5 V' % nm,
                      changes={'k1': None, 'k2': None, 'gamma1': '0.5', 'gamma2': '0.4', 'vbx': '-1.0', 'vbm': '-2.0'})
        self.transfer('body_coefficients_xt', 'an n-channel tied-body device (%s without k1, k2 and vbx, which gamma1 0.5, gamma2 0.4, vbm -2 and xt 1.2e-7 give), vds 1.5 V' % nm,
                      changes={'k1': None, 'k2': None, 'vbx': None, 'gamma1': '0.5', 'gamma2': '0.4', 'vbm': '-2.0', 'xt': '1.2e-07'})
        # uc1 moves uc away from tnom; the card's uc (in m/V^2) acts in mobmod 1, where it multiplies the body bias
        self.transfer('mobmod1_temperature', 'an n-channel tied-body device (%s, mobmod 1, uc1 -1e-9) at 125 °C, vds 0.05 V, the body contact at -0.3 V' % nm, vd=0.05, vb=-0.3,
                      changes={'mobmod': '1', 'uc1': '-1e-09'}, options=['.options temp=125'])
        # ckappa shapes the lightly doped overlap charge of cgdl and cgsl, which the card holds at 1e-20
        self.ac('ac_overlap_lightly_doped', 'the capacitances of an n-channel floating-body device (%s with cgdl, cgsl 1e-9 and ckappa 0.1)' % nm, 0.7, 2.0,
                changes={'cgdl': '1e-09', 'cgsl': '1e-09', 'ckappa': '0.1'})
        # em is read by the flicker noise of noimod 2 and 3 beyond saturation (b3soi*noi.c: the length of the pinched-off
        # region), which the noise cases at vgs 1 V and a 2 V supply through 2 kOhm do not reach
        # noif scales the shot noise of the body-source current (b3soiddnoi.c 252, b3soipdnoi.c), which B3SOIFD has not
        saturation = {'noimod': '2', 'em': '20000000.0', 'noia': '1e+21', 'noib': '1000000.0', 'noic': '1e-12'}
        if m.key != 'fd':
            saturation['noif'] = '3.0'
        self.noise('noise_saturation', 'the noise of an n-channel floating-body device (%s, noimod 2, em 2e7, noia 1e21, noib 1e6, noic 1e-12%s) deep in saturation: vgs 0.7 V and a 3 V supply through 2 kOhm' % (nm, ', noif 3' if m.key != 'fd' else ''),
                   saturation, vg=0.7, vdd=3.0)
        if m.key != 'fd':
            # the gate-induced drain leakage into the body (b3soi*ld.c: weff agidl T1 exp(-bgidl / T1)), read at the contact;
            # the card's agidl 1e-15 gives currents below the floor
            # ngidl 1.0: the default of B3SOIPD and B3SOIDD is 1.2, so a 1.2 would ask nothing of it
            c = self.new('gate_induced_drain_leakage', 'an n-channel tied-body device (%s with agidl 1e-10, bgidl 1e9 and ngidl 1.0), vds 3 V, the gate swept from -2 to 0 V: the drain leakage into the body' % nm)
            self.bias(c, 'nmos', 'contact', 3.0, 0.0, changes={'agidl': '1e-10', 'bgidl': '1000000000.0', 'ngidl': '1.0'})
            c.analysis = '.dc vg -2 0 0.05'
            c.cell('dc', ['i(vd)', 'i(vp)'], 'DC_CURRENT', 'the drain and contact currents')
        # the setter's rescale of a doping given in 1/m^3 (b3soi*mpar.c: nch above 1e20 and ngate above 1e23 times 1e-6)
        self.transfer('doping_per_cubic_metre', 'an n-channel tied-body device (%s with nch 4e23 and ngate 5e25, which the setter takes in 1/m^3: 4e17 and 5e19 per cm^3), vds 1.5 V' % nm,
                      changes={'nch': '4e+23', 'ngate': '5e+25'})
        # the offsets of the effective length and width (b3soi*temp.c: dl = lint + ll / L^lln + lw / W^lwn + lwl / (L^lln W^lwn),
        # dw likewise of wint, wl, wln, ww, wwn, wwl): the full card's 1e-16 move them by less than the floor, so each is
        # given here a value that moves its offset by a few percent of l or w, the exponents 1.1
        offsets = {'ll': '5.5e-16', 'lw': '3.2e-14', 'lwl': '1.8e-21', 'lln': '1.1', 'lwn': '1.1',
                   'wl': '1.65e-14', 'ww': '9.6e-13', 'wwl': '5.3e-20', 'wln': '1.1', 'wwn': '1.1'}
        # B3SOIDD has no wwl (b3soidd.c)
        offsets = {k: v for k, v in offsets.items() if k in m.params}
        self.transfer('geometry_offsets', 'an n-channel tied-body device (%s with ll 5.5e-16, lw 3.2e-14, lwl 1.8e-21, wl 1.65e-14, ww 9.6e-13%s and the exponents lln, lwn, wln, wwn 1.1: each offset about 1e-8 m of l or 3e-7 m of w), vds 1.5 V' % (nm, ', wwl 5.3e-20' if 'wwl' in offsets else ''),
                      changes=offsets)
        # kt2 (of the body bias) and ub1 act away from tnom, where the cards give their defaults: here at 125 °C, given, in the
        # linear region (B3SOIFD: its body bias moves nothing, so the body is held at the source)
        heated = {'kt2': '0.05', 'ub1': '-1.5e-17', 'kt1l': '2e-08'}
        self.transfer('temperature_coefficients', 'an n-channel tied-body device (%s with kt2 0.05, kt1l 2e-8 and ub1 -1.5e-17) at 125 °C, vds 0.05 V, the contact at %s V' % (nm, '0' if m.key == 'fd' else '-0.3'),
                      vd=0.05, vb=0.0 if m.key == 'fd' else -0.3, changes=heated, options=['.options temp=125'])
        # the geometry grid
        for l, w, tag in (('2.5e-07', '1e-06', 'short_narrow'), ('2.5e-07', '2e-05', 'short_wide'), ('2e-06', '1e-06', 'long_narrow'), ('2e-06', '2e-05', 'long_wide')):
            self.transfer('geometry_%s' % tag, 'an n-channel tied-body device (%s), l %s m and w %s m, vds 1.5 V' % (nm, l, w), instance={'l': l, 'w': w})
        # binned cards
        self.binned()
        # the full card
        full = 'every param of the module the cards of tests/%s leave at their defaults given another value (the full card)' % sub
        at = {'pd': ((0.05, 1.15, 1.65, 3.0), (0.0, 0.05, 0.35, 1.5)), 'fd': ((0.05, 0.9, 3.0), (0.1, 0.15, 0.4, 1.5)), 'dd': ((0.05, 0.9, 1.4, 1.8, 2.2, 3.0), (0.0, 0.05, 0.1, 0.15, 0.4, 0.6, 1.5))}[m.key]
        self.biases('full_card_output', 'n-channel floating-body devices of %s at vgs 1.5 V' % full, 'nmos', 'floating', 'vd', at[0], 1.5, full=True)
        self.biases('full_card_transfer', 'n-channel floating-body devices of %s at vds 1.5 V' % full, 'nmos', 'floating', 'vg', at[1], 1.5, full=True)
        if m.key in ('fd', 'dd'):
            # b3soifdacld.c 234-258 and b3soiddacld.c 235-255 leave the diffusion-to-back-gate capacitances gcde, gcse out of the
            # AC load that the transient load stamps (deviations.md B3SOIFD-2, B3SOIDD-2): the AC case holds the areas and
            # perimeters at 0, where both are 0, and the case full_card_back_gate_transient compares that charge in transient
            self.ac('full_card_ac', 'the capacitances of an n-channel floating-body device of %s, ad, as, pd and ps 0 so the diffusion-to-back-gate charge is 0 (ngspice-47 leaves it out of its AC load, deviations.md %s-2)' % (full, m.spec['sub'].upper().replace('BSIM3SOI', 'B3SOI')),
                    1.5, 2.0, full=True, instance={'ad': '0.0', 'as_': '0.0', 'pd': '0.0', 'ps': '0.0'})
            self.back_gate_transient(full)
            # the sidewall beyond weff and the binned vsdfb, vsdth: pd, ps 2e-4 and the binning terms of the two thresholds
            self.back_gate_transient(full, 'back_gate_transient_sidewall', 'ad, as 2e-11, pd, ps 2e-4 and the binning terms lvsdfb, lvsdth 0.02, wvsdfb, wvsdth 0.5 and pvsdfb, pvsdth 0.2',
                                     instance={'pd': '0.0002', 'ps': '0.0002'},
                                     binned=[('lvsdfb', '0.02'), ('wvsdfb', '0.5'), ('pvsdfb', '0.2'), ('lvsdth', '0.02'), ('wvsdth', '0.5'), ('pvsdth', '0.2')])
            # b3soi{fd,dd}temp.c compute the sidewall csesw, cdesw inside the size block, from the perimeters of the first instance
            # of a size, and every instance of the size reads it (deviations.md B3SOIFD-3, B3SOIDD-3, a measured ngspice bug)
            led = m.spec['sub'].upper().replace('BSIM3SOI', 'B3SOI')
            # each of the two instances alone: the library's value of each, which the reason cell below states for m1
            self.sidewall_alone('sidewall_below_weff_alone', '0.0')
            self.sidewall_alone('sidewall_beyond_weff_alone', '3e-05')
            moved, alone, at = {'fd': ('1.751844', '2.085937', '0.965 ns'), 'dd': ('1.645639', '2.262104', '0.665 ns')}[m.key]
            self.refusals.append(('two n-channel floating-body devices of one size (the card of full_card_back_gate_transient with wint -5e-7, so weff 11 um against w 10 um, csdesw 1e-10, no rth0, cth0 on the card): m1 with pd = ps = 0, m2 with pd = ps = 3e-5, the deck writing m1 first, each with vds 1 V, vgs 1 V and its back gate pulsed from 0 to 3 V through 100 kOhm: the back-gate voltage of each', 'tran',
                                  'a measured ngspice bug (ledger %s-3): %stemp.c computes the sidewall csesw, cdesw (the perimeter beyond weff) inside the size block, from the perimeters of the first instance of a size it reaches (ngspice takes instances in reverse, so m2), and every instance of the size reads it, so m1 runs with the sidewall of m2. Its back-gate voltage is %s V at %s, where m1 alone gives %s V (m2 agrees with m2 alone). The library gives each instance its own sidewall, so m1 gives %s V' % (led, 'b3soi' + m.key, moved, at, alone, alone)))
        else:
            self.ac('full_card_ac', 'the capacitances of an n-channel floating-body device of %s' % full, 1.5, 2.0, full=True)
            self.back_gate_transient(full, 'back_gate_transient_sidewall', 'ad, as 2e-11, pd, ps 2e-4 and the binning terms lvsdfb, lvsdth 0.02, wvsdfb, wvsdth 0.5 and pvsdfb, pvsdth 0.2',
                                     instance={'pd': '0.0002', 'ps': '0.0002'}, changes={'vsdfb': '1.5', 'vsdth': '0.5'},
                                     binned=[('lvsdfb', '0.02'), ('wvsdfb', '0.5'), ('pvsdfb', '0.2'), ('lvsdth', '0.02'), ('wvsdth', '0.5'), ('pvsdth', '0.2')])
            self.back_gate_transient(full, 'back_gate_transient_doping', 'ad, as 2e-11, pd, ps 2e-4, vsdfb and vsdth left out so the substrate doping nsub gives them, and the binning terms lnsub -1e15, wnsub -4e16, pnsub -1e16',
                                     instance={'pd': '0.0002', 'ps': '0.0002'}, changes={'vsdfb': None, 'vsdth': None},
                                     binned=[('lnsub', '-1e+15'), ('wnsub', '-4e+16'), ('pnsub', '-1e+16')])
        self.noise('full_card_noise', 'the noise of an n-channel floating-body device of %s, the drain fed from 2 V through 2 kOhm' % full, full=True)
        # the instance params and the flags
        inst = {'m': '2.0', 'ad': '2e-11', 'as_': '2e-11', 'pd': '1.4e-05', 'ps': '1.4e-05', 'nrd': '2.0', 'nrs': '3.0', 'nrb': '2.0', 'rth0': '0.004', 'cth0': '2e-05'}
        if m.key == 'pd':
            inst.update({'frbody': '1.5', 'nbc': '1.0', 'nseg': '2.0', 'pdbcp': '1e-06', 'psbcp': '1e-06', 'agbcp': '1e-12', 'aebcp': '1e-12', 'vbsusr': '0.1'})
        c = self.new('instance_parameters', 'an n-channel tied-body device (%s with rsh 10 and shmod 1) at vds 1.5 V and vgs 1.5 V with every instance param given: m 2, the areas, perimeters and squares, rth0 and cth0 of the instance%s' % (nm, ', the body contact parasitics and vbsusr, which no operating point reads' if m.key == 'pd' else ''))
        self.bias(c, 'nmos', 'contact', 1.5, 1.5, changes={'rsh': '10.0', 'shmod': '1'}, instance=inst)
        c.analysis = '.op'
        if m.key == 'dd':
            # B3SOIDD's contact at the source's potential carries 4e-13 A here, below the floor
            c.cell('op', ['i(vd)'], 'DC_CURRENT', 'the drain current')
        else:
            if m.key == 'pd':
                # b3soipdld.c 4056 stamps BdpPtr without m: with m 2 ngspice's contact current is wrong (deviations.md B3SOIPD-1), so
                # m 2 compares the drain current and m 1, with every other param as here, the contact current
                c.cell('op', ['i(vd)'], 'DC_CURRENT', 'the drain current')
                single = self.new('instance_parameters_single', 'the device of instance_parameters with m 1: the contact current')
                self.bias(single, 'nmos', 'contact', 1.5, 1.5, changes={'rsh': '10.0', 'shmod': '1'}, instance=inst | {'m': '1.0'})
                single.analysis = '.op'
                single.cell('op', ['i(vd)', 'i(vp)'], 'DC_CURRENT', 'the drain and contact currents')
                self.refusals.append(('the device of instance_parameters (m 2, the body tied) at vds 1.5 V and vgs 1.5 V: the contact current i(vp)', 'op',
                                      'a measured ngspice bug (ledger B3SOIPD-1): b3soipdld.c 4056 stamps the drain-prime column of the body row without m, where the right side of the row (3993) has m, so the solution keeps (m - 1)(-gigd + gcbdb + gbbdp) times the voltage of the drain-prime node on the body row, a current that depends on the choice of the reference node. ngspice gives i(vp) 4.6314e-10 A at m 1 and -5.476e-9 A at m 2 (-2.717e-8 A with every source raised by 5 V, 1.622e-8 A with every source lowered by 5 V); two devices of m 1 in parallel give 9.263e-10 A, which is what the library gives at m 2'))
            else:
                c.cell('op', ['i(vd)', 'i(vp)'], 'DC_CURRENT', 'the drain and contact currents')
        if m.key == 'dd':
            # b3soiddset.c 1014-1027 and b3soiddld.c 2484-2540: a tied body with rbody or rbsh given is bodyMod 1, the body behind
            # rbody / sqrt(Vcs) in series with rbsh times the squares nrb (b3soiddtemp.c 85-86); the card has neither, so its
            # contact cases tie the body ideally. With the contact at the source's potential ngspice-47 reaches no operating
            # point of bodyMod 1 (a DC sweep runs past 300 s, measured), so the contact is fed from 0.9 V through 1 kOhm: its
            # forward body current (about 0.3 uA) drops 0.1 V across the body resistance
            c = self.new('body_resistance_op', 'an n-channel tied-body device (%s with rbody 1e4 and rbsh 1e4, nrb 2 on the instance: bodyMod 1) at vgs 1.2 V, its drain fed from 1.5 V and its contact from 0.9 V, each through 1 kOhm: the body behind its resistance' % nm)
            c.source('vdd', 'dd', '0', 1.5); c.resistor('rd', 'dd', 'd', 1000.0)
            c.source('vg', 'g', '0', 1.2); c.source('vs', 's', '0', 0.0); c.source('ve', 'e', '0', 0.0)
            c.source('vp', 'contact', '0', 0.9); c.resistor('rp', 'contact', 'p', 1000.0)
            card = self.card(c, 'nmos', 'contact', {'rbody': '10000.0', 'rbsh': '10000.0'})
            self.place(c, 'm1', card, 'contact', 'd', 'g', 's', 'e', p='p', instance={'w': '1e-05', 'l': '2.5e-07', 'nrb': '2.0'})
            c.analysis = '.op'
            c.cell('op', ['v(d)'], 'DC_VOLTAGE', 'the drain voltage')
            c.cell('op', ['i(vdd)', 'i(vp)'], 'DC_CURRENT', 'the supply and contact currents')
        if m.key != 'fd':
            # B3SOIFD: off seeds only the first iteration and bjtoff is stored and never read, so the two cases would give
            # debug_op's and output_contact_vg10's answers (see the header)
            c = self.new('device_off', 'an n-channel tied-body device (%s) at vds 1.5 V and vgs 1.5 V given off, which only seeds the first iteration' % nm)
            self.bias(c, 'nmos', 'contact', 1.5, 1.5, instance={'off': 'true'})
            c.analysis = '.op'
            c.cell('op', ['i(vd)', 'i(vp)'], 'DC_CURRENT', 'the drain and contact currents')
            self.output('bjtoff', 'an n-channel floating-body device (%s) with bjtoff 1: the parasitic bipolar current off, vgs 1.0 V' % nm, vg=1.0, instance={'bjtoff': '1'})
        # SPM-17: the values ngspice reports of the instance (b3soi*ask.c), read on the placed private module of the terminal list
        c = self.new('reported_quantities', 'an n-channel floating-body device (%s) at vds 1.5 V and vgs 1.0 V: the drain current, the conductances, the threshold and the saturation voltage ngspice reports of the instance (b3soi%sask.c)' % (nm, m.key))
        self.bias(c, 'nmos', 'floating', 1.5, 1.0)
        c.analysis = '.op'
        # B3SOIFD reports gmbs 0 here (its body is not loaded, see the header)
        reported = ('ids', 'gm', 'gds', 'vth', 'vdsat') if m.key == 'fd' else ('ids', 'gm', 'gds', 'gmbs', 'vth', 'vdsat')
        c.cell('op', ['@m1[%s=device.%s]' % (q, q) for q in reported], 'DC_CURRENT', 'the reported %s and %s' % (', '.join(reported[:-1]), reported[-1]))
        # the other polarity, in reverse mode and with m 3: b3soi*ask.c reports the mode's values and scales the currents and
        # conductances by m
        # B3SOIPD with m 1: with m 2 or 3 ngspice-47's Newton ends this operating point at a point that is no solution (ids
        # -7.4e18 A, the body at -2.39 V; the stamp without m of deviations.md B3SOIPD-1), with m 1 at the true one (measured)
        multiplier = '1.0' if m.key == 'pd' else '3.0'
        c = self.new('reported_quantities_pmos_reverse', '%s p-channel tied-body device%s (%s, m %s) in reverse mode, the drain at 1 V above the source, the gate at -1.2 V and the contact at the source: the values ngspice reports of the instance (b3soi%sask.c)' % ('one' if m.key == 'pd' else 'three parallel', '' if m.key == 'pd' else 's', pm, multiplier[0], m.key))
        self.bias(c, 'pmos', 'contact', 1.0, -1.2, instance={'m': multiplier})
        c.analysis = '.op'
        c.cell('op', ['@m1[%s=device.%s]' % (q, q) for q in reported], 'DC_CURRENT', 'the reported %s and %s' % (', '.join(reported[:-1]), reported[-1]))
        c = self.new('debug_op', 'an n-channel floating-body device (%s) with debug 2: the observation nodes the model adds hold internal values and change no current' % nm)
        self.bias(c, 'nmos', 'floating', 1.5, 1.5, instance={'debug': '2'})
        c.analysis = '.op'
        c.cell('op', ['i(vd)'], 'DC_CURRENT', 'the drain current')
        if m.key == 'pd':
            # b3soipdld.c 2274-2500: the gate-to-body tunnelling current of igmod 1, of inversion (ebg, vevb, alphagb1, betagb1,
            # vgb1) and of accumulation (vecb, alphagb2, betagb2, vgb2), each through the oxide ratio of toxref, toxqm and ntox
            # (b3soipdtemp.c 643) and the clamp of voxh and deltavox. On the card's 4.5 nm oxide it is below the floor; with a
            # 1.5 nm oxide and the gate swept through both signs every param of the set moves it
            tunnel = {'igmod': '1', 'tox': '1.5e-09', 'toxqm': '1.6e-09', 'toxref': '1.4e-09', 'ntox': '1.2', 'ebg': '0.6', 'vevb': '0.08',
                      'alphagb1': '0.25', 'betagb1': '0.035', 'vgb1': '3.0', 'vecb': '0.03', 'alphagb2': '0.45', 'betagb2': '0.055', 'vgb2': '3.0',
                      'voxh': '1.5', 'deltavox': '0.01'}
            c = self.new('gate_current_igmod1', 'an n-channel tied-body device (%s with tox 1.5 nm and igmod 1: toxqm 1.6 nm, toxref 1.4 nm, ntox 1.2, ebg 0.6, vevb 0.08, alphagb1 0.25, betagb1 0.035, vgb1 3, vecb 0.03, alphagb2 0.45, betagb2 0.055, vgb2 3, voxh 1.5, deltavox 0.01), vds 1.5 V, the gate swept from -1.5 to 2 V: the gate-to-body tunnelling current in accumulation and inversion' % nm)
            self.bias(c, 'nmos', 'contact', 1.5, 0.0, changes=tunnel)
            c.analysis = '.dc vg -1.5 2 0.05'
            c.cell('dc', ['i(vd)', 'i(vg)', 'i(vp)'], 'DC_CURRENT', 'the drain, gate and contact currents')
            # b3soipdld.c 305-316: with vbsusr the small-signal load evaluates the device at vbs = vbsusr
            self.ac('ac_vbsusr', 'the capacitances of an n-channel floating-body device (%s with capmod 3, vbsusr 0.5), the small-signal load at vbs = vbsusr' % nm, 1.5, 2.0, changes={'capmod': '3'}, instance={'vbsusr': '0.5'})
            self.noise('noise_vbsusr', 'the noise of an n-channel floating-body device (%s, kf 1e-26, af 1.2, ef 1.1, vbsusr 0.5) with the drain fed through 2 kOhm: the noise load at vbs = vbsusr' % nm, instance={'vbsusr': '0.5'})
            # b3soipdacld.c 262 and 298 stamp the body row with m, but the operating point keeps the residue of b3soipdld.c 4056
            # (deviations.md B3SOIPD-1), which is proportional to the drain voltage: the drain is held near 0 V (3.7 mV), where
            # m 2 agrees with two devices of m 1 within 0.15 of the bound (measured)
            self.ac('ac_multiplier', 'the capacitances of two parallel n-channel floating-body devices (%s, m 2) in the linear region, the drain at 3.7 mV' % nm, 1.5, 0.5, instance={'m': '2.0'})
            # b3soipdld.c 327-348 and 3779-3790: with vbsusr given, the first step integrates from the charges of a load at
            # vbs = vbsusr (ledger B3SOIPD-5: the module's evaluation vbsusr_load, its charges the ddt arguments at the
            # operating point)
            self.inverter_transient('inverter_transient_vbsusr', 'vbsusr 0.5 on the n-channel device, so the first step starts from its charges at vbs = vbsusr', nmos_instance={'vbsusr': '0.5'})
            # b3soipdld.c 305-325 with dcop.c 87 and 113: with vbsusr given, the values an operating point reports are those of
            # the load ngspice makes after it at vbs = vbsusr (ledger B3SOIPD-4: the module's evaluation vbsusr_load, read
            # under is_operating_point())
            c = self.new('reported_quantities_vbsusr', 'an n-channel floating-body device (%s, vbsusr 0.5) at vds 1.5 V and vgs 1.0 V: the quantities ngspice reports of the instance (b3soipdask.c), those of its load at vbs = vbsusr after the solve' % nm)
            self.bias(c, 'nmos', 'floating', 1.5, 1.0, instance={'vbsusr': '0.5'})
            c.analysis = '.op'
            c.cell('op', ['@m1[%s=device.%s]' % (q, q) for q in ('ids', 'gm', 'gds', 'gmbs', 'vth', 'vdsat', 'vbs')], 'DC_CURRENT', 'the reported ids, gm, gds, gmbs, vth, vdsat and vbs')
            # b3soipdtemp.c 661 checks the perimeters inside the size block (122-851): ngspice raises those of the first instance of a
            # size only (deviations.md B3SOIPD-3, a measured ngspice bug)
            self.refusals.append(('two n-channel floating-body devices of one size (%s with wint -5e-7, so weff 11 um against w 10 um, and csdesw 1e-10; pd = ps = 0, below weff) at vgs 1.5 V and vds 2 V, the back gate of each driven by its own source with AC 1: the AC current of each back-gate source' % nm, 'ac',
                                  'a measured ngspice bug (ledger B3SOIPD-3): b3soipdcheck.c 159-173 raises pd and ps below weff to weff from inside the size block of b3soipdtemp.c (122-851, the call at 661), which runs for the first instance of a size only, so ngspice raises one of the two. Its back-gate current at 1 MHz is -4.15574e-11 - 9.66889e-9 j A for the raised instance (the second of the deck) and for one instance alone, and -4.15574e-11 - 8.64985e-9 j A for the other (10.5 percent of the magnitude, 96 times the AC_MAGNITUDE bound; at 1 GHz -8.65312e-6 j against -7.63408e-6 j A). The library raises each instance, so it gives both the raised value, -9.66889e-9 j A at 1 MHz'))
        # the gate to back-gate overlap cgeo leff beside the oxide capacitance of a narrow device
        self.ac('ac_back_gate_overlap', 'the capacitances of an n-channel floating-body device (%s with cgeo 5e-10), w 1 um' % nm, 1.5, 0.1, changes={'cgeo': '5e-10'}, instance={'w': '1e-06'})
        if m.key != 'fd':
            # xtun is the temperature exponent of the tunnelling current: read away from tnom
            c = self.new('tunnelling_temperature', 'the junction tunnelling current of an n-channel tied-body device (%s with istun 2e4, xtun 1%s) at 125 °C, the drain, source and gate at 0 V, the contact swept from -2 to 0 V' % (nm, ', vtun0 0.5' if m.key == 'pd' else ''))
            self.bias(c, 'nmos', 'contact', 0.0, 0.0, changes={'istun': '20000.0', 'xtun': '1.0'} | ({'vtun0': '0.5'} if m.key == 'pd' else {}))
            c.options = ['.options temp=125']
            c.analysis = '.dc vp -2 0 0.05'
            c.cell('dc', ['i(vd)', 'i(vp)'], 'DC_CURRENT', 'the drain and contact currents')
        if m.key == 'pd':
            c = self.new('contact_resistance', 'an n-channel tied-body device (%s with rbody 1e4, rhalo 1e10, rbsh 1e4, and nrb 2 and frbody 2 on the instance): the forward body junctions behind the body resistance and the contact\'s, the drain, source and gate at 0 V, the contact swept from 0 to 0.9 V' % nm)
            self.bias(c, 'nmos', 'contact', 0.0, 0.0, changes={'rbody': '10000.0', 'rhalo': '10000000000.0', 'rbsh': '10000.0'}, instance={'nrb': '2.0', 'frbody': '2.0'})
            c.analysis = '.dc vp 0 0.9 0.02'
            c.cell('dc', ['i(vd)', 'i(vp)'], 'DC_CURRENT', 'the drain and contact currents')
            self.biases('self_heating_narrow', 'n-channel floating-body devices (%s with shmod 1 and wth0 1e-6), w 1 um, at vgs 2 V: the thermal resistance of a narrow device' % nm, 'nmos', 'floating', 'vd', (0.9, 1.25, 3.0), 2.0, changes={'shmod': '1', 'wth0': '1e-06'}, instance={'w': '1e-06'})
            self.transfer('body_factor_narrow', 'an n-channel tied-body device (%s with k1w1 1e-6 and k1w2 5e-7), w 1 um, vds 0.05 V, the contact at -0.3 V: the body factor of a narrow device' % nm, vd=0.05, vb=-0.3, changes={'k1w1': '1e-06', 'k1w2': '5e-07'}, instance={'w': '1e-06'})
            self.ac('ac_geometry_offsets', 'the capacitances of an n-channel floating-body device (%s with the offsets of the charges\' length and width: llc 5.5e-16, lwc 3.2e-14, lwlc 1.8e-21, wlc 1.65e-14, wwc 9.6e-13, wwlc 5.3e-20, dwc 3e-7 and the exponents lln, lwn, wln, wwn 1.1)' % nm, 1.5, 0.1,
                    changes={'llc': '5.5e-16', 'lwc': '3.2e-14', 'lwlc': '1.8e-21', 'wlc': '1.65e-14', 'wwc': '9.6e-13', 'wwlc': '5.3e-20', 'dwc': '3e-07', 'lln': '1.1', 'lwn': '1.1', 'wln': '1.1', 'wwn': '1.1'})
            c = self.ac('ac_junction_sidewall_hot', 'the gate-side junction capacitance of an n-channel floating-body device (%s with cjswg 1e-9, tcjswg 2e-3, tpbswg 2e-3, mjswg 0.4) at 125 °C' % nm, -1.0, 1.0, changes={'cjswg': '1e-09', 'tcjswg': '0.002', 'tpbswg': '0.002', 'mjswg': '0.4'})
            c.options = ['.options temp=125']
            c = self.new('ac_diffusion_charge', 'the diffusion charge of the body junctions of an n-channel tied-body device (%s with tt 1e-8 and ldif0 3): the contact driven at 0.6 V through 1 kOhm, the drain, source and gate at 0 V' % nm)
            c.source('vin', 'drive', '0', 0.6, ac=1.0); c.resistor('rp', 'drive', 'p', 1000.0)
            c.source('vd', 'd', '0', 0.0); c.source('vg', 'g', '0', 0.0); c.source('vs', 's', '0', 0.0); c.source('ve', 'e', '0', 0.0)
            self.place(c, 'm1', self.card(c, 'nmos', 'contact', {'tt': '1e-08', 'ldif0': '3.0'}), 'contact', 'd', 'g', 's', 'e', p='p', instance={'w': '1e-05', 'l': '2.5e-07'})
            c.analysis = '.ac dec 10 1k 10G'
            c.cell('ac', ['v(p)'], 'AC_MAGNITUDE', 'the contact voltage, magnitude and phase')
        # initial conditions
        c = self.new('initial_conditions', 'an n-channel tied-body device (%s with rsh 10) started from ic=vds,vgs,vbs,ves,vps = 1, 1, 0.2, 0, 0.2 V, the voltages of the terminals (ngspice: the same voltages by .ic%s): each terminal but the source on 10 pF, the drain fed through 10 kOhm from 1.5 V, the gate and the back gate through 1 kOhm, the contact on 10 kOhm' % (nm, ' with uic' if m.key == 'pd' else ''))
        c.source('vdd', 'dd', '0', 1.5); c.resistor('rd', 'dd', 'd', 10000.0); c.capacitor('cd', 'd', '0', 1e-11)
        c.source('vg', 'gg', '0', 1.0); c.resistor('rg', 'gg', 'g', 1000.0); c.capacitor('cg', 'g', '0', 1e-11); c.source('vs', 's', '0', 0.0)
        c.source('ve', 'ee', '0', 0.0); c.resistor('re', 'ee', 'e', 1000.0); c.capacitor('ce', 'e', '0', 1e-11)
        c.resistor('rp', 'p', '0', 10000.0); c.capacitor('cp', 'p', '0', 1e-11)
        self.place(c, 'm1', self.card(c, 'nmos', 'contact', {'rsh': '10.0'}), 'contact', 'd', 'g', 's', 'e', p='p', instance={'w': '1e-05', 'l': '2.5e-07', 'ic': (1.0, 1.0, 0.2, 0.0, 0.2)})
        # ngspice-47 stops with a segmentation fault at the operating point of a BSIM3SOI-PD deck with .ic, so that one starts with uic
        c.options = ['.ic v(d)=1 v(g)=1 v(e)=0 v(p)=0.2' + (' v(m1_b)=0.2' if m.key == 'pd' else '')]
        c.analysis = '.tran 50p 2n 10p 5p' + (' uic' if m.key == 'pd' else '')
        c.cell('tran', ['v(d)', 'v(p)'], 'TRAN_VOLTAGE', 'the drain and contact voltages')
        if m.key == 'fd':
            self.refusals.append(('the body contact behind a resistance (rbody or rbsh above 0, bodyMod 1): the device of output_contact_vg10 with rbody 10000', 'dc',
                                  'a measured ngspice bug (ledger B3SOIFD-8): b3soifdset.c 1014-1027 puts the body on a node of its own, to which b3soifdld.c gives no row, so the matrix is singular (check node m1#Body) and ngspice-47 ends no operating point; the contact cases tie the body ideally'))
        # the terminal lists ngspice cannot write
        if m.key in ('fd', 'dd'):
            self.refusals.append(('a temperature terminal tied to an outside thermal network', 'dc', 'ngspice-47 keeps the temperature node of %s inside the device and never connects an outside node to it (%sset.c), so a network on the terminal t has no ngspice deck; the cases self_heating_* leave the terminal to the device' % (m.spec['sub'].upper().replace('BSIM3SOI', 'B3SOI'), 'b3soi' + m.key)))

    # The bases whose binning terms the binned cases give ten times larger (each about 50 percent of its base): at 5 percent
    # their terms move no compared current above the floor (measured on ngspice-47), the base's own share of the current
    # being small on the card (cdsc 2e-5 against Cox, ua times the vertical field, a card's a1 0 or k3b 0, ...)
    BOOST = {
        'pd': {
            'a1', 'a2', 'acde', 'aely', 'agidl', 'ahli', 'b0', 'b1', 'bgidl', 'cdsc', 'cdscb', 'cdscd', 'cit', 'delvt',
            'dvt0w', 'dvt2w', 'dwb', 'dwg', 'fbjtii', 'isbjt', 'istun', 'k1w2', 'kb1', 'keta', 'lbjt0', 'moin', 'nbjt',
            'ngidl', 'nsub', 'ntun', 'pdiblc2', 'pdiblcb', 'prwb', 'prwg', 'sii1', 'sii2', 'siid', 'ua', 'uc', 'vabjt',
            'vtun0', 'wr',
        },
        'fd': {
            'a0', 'a1', 'a2', 'ags', 'b0', 'b1', 'cdsc', 'cdscb', 'cdscd', 'cit', 'delp', 'dvt2w', 'dwb', 'dwg', 'k3b', 'keta',
            'pdiblc2', 'pdiblcb', 'prwb', 'prwg', 'ua', 'uc', 'w0', 'wr',
        },
        'dd': {
            'a1', 'a2', 'agidl', 'alpha0', 'b0', 'b1', 'bii', 'cdsc', 'cdscb', 'cdscd', 'cit', 'delp', 'dii', 'dvt2w', 'dwb',
            'dwg', 'istun', 'kbjt1', 'ngidl', 'ntun', 'pdiblc2', 'prwg', 'ua', 'uc', 'wr',
        },
    }

    # The narrow-width and bias-dependent width terms the binned cases give beside the binning terms: at w 1 um each moves the
    # drain current (b3soi*ld.c: Weff of dwg, dwb; Abulk of b0, b1; the subthreshold swing of cdscb, cdscd)
    NARROW = {'dwg': '1e-08', 'dwb': '1e-08', 'b0': '1e-06', 'b1': '1e-07', 'cdscb': '0.01', 'cdscd': '0.01'}

    def binned_terms(self, factors, boost=False):
        """Every binning term of the model, each `factors[kind]` times the full card's value of its base (its default where the
        full card zeroes it); with `boost`, the terms of the bases of `BOOST` ten times larger."""
        m = self.m
        binned = []
        for name in m.order:
            if not m.is_binned(name):
                continue
            base = m.binned_base(name)
            value = float(m.full(base)) if base not in FULL_EXCLUDED else 1.0
            if value == 0.0:
                # the card zeroes the base (rdsw, etab, dvt1w, ...): the binning terms are scaled from its default instead
                value = m.default(base) or 1.0
            scale = 10.0 if boost and base in self.BOOST[m.key] else 1.0
            binned.append((name, repr(value * factors[name[0]] * scale)))
        return binned

    # The mechanisms whose binning terms the cards of `binned` leave without effect (the base is 0 on the card, another term
    # hides it, or no DC current reads it), each on a device where the mechanism carries the compared quantity: per model a list
    # of (case, words, deck, extra changes of the card, {base: (its value, the shift each of its three terms gives it)})
    MECHANISMS = {
        'pd': [
            ('swing', 'the subthreshold swing of cdsc, cdscb, cdscd', 'subthreshold', {}, {'cdsc': (2.4e-4, 5e-4), 'cdscb': (1e-4, -5e-4), 'cdscd': (1e-4, 5e-4)}),
            ('narrow_width', 'the narrow-width threshold of dvt0w, dvt1w, dvt2w', 'subthreshold', {}, {'dvt0w': (0.5, 0.1), 'dvt1w': (2e5, 5e4), 'dvt2w': (-0.03, -0.1)}),
            ('width_and_bulk', 'the bias-dependent width of dwg, dwb and the bulk-charge terms b0, b1', 'saturation', {}, {'dwg': (1e-8, 1e-8), 'dwb': (1e-8, 2e-8), 'b0': (3e-6, 1e-6), 'b1': (1e-7, 3e-7)}),
            ('saturation_voltage', 'the saturation terms a1, a2 below 1', 'saturation', {}, {'a1': (0.05, 0.05), 'a2': (0.6, 0.05)}),
            ('mobility', 'the body-bias mobility term uc in mobmod 1', 'linear', {'mobmod': '1'}, {'uc': (-4e-10, -1e-10)}),
            ('series_resistance', 'the series resistance rdsw 200 with its bias terms prwb, prwg and its width exponent wr', 'linear', {'rdsw': '200.0'}, {'prwb': (-0.2, 0.3), 'prwg': (0.02, 0.05), 'wr': (1.0, 0.1)}, 3.0),
            ('charge_inversion', 'the inversion charge of moin, delvt in capmod 3', 'charge_inversion', {'capmod': '3'}, {'moin': (15.0, 5.0), 'delvt': (0.02, 0.05)}, 10.0),
            ('charge_accumulation', 'the accumulation charge centroid of acde in capmod 3 with nch 1e17', 'charge_accumulation', {'capmod': '3', 'nch': '1e+17'}, {'acde': (0.5, 0.8)}, 50.0, 2.0),
            ('back_gate_coupling', 'the back-gate coupling kb1', 'charge_accumulation', {}, {'kb1': (1.0, 0.3)}),
            ('leakage', 'the gate-induced leakage of agidl, bgidl, ngidl', 'leakage', {}, {'agidl': (1e-10, 2e-11), 'bgidl': (1e9, 1e8), 'ngidl': (1.0, 0.1)}),
            ('tunnelling', 'the junction tunnelling current of istun, ntun, vtun0', 'tunnelling', {}, {'istun': (2e4, 2e3), 'ntun': (14.0, 2.0), 'vtun0': (0.5, 0.2)}),
            ('bipolar', 'the parasitic bipolar transistor of vabjt, aely, ahli and its share fbjtii of the impact ionization (isbjt 0.01)', 'bipolar', {'isbjt': '0.01'}, {'vabjt': (3.0, 2.0), 'aely': (2e6, 1e7), 'ahli': (1e-9, 5e-10), 'fbjtii': (0.5, 0.5)}),
            ('ionization', 'the impact ionization terms sii2, siid', 'ionization', {}, {'sii2': (0.05, 0.05), 'siid': (0.05, 0.05)}),
        ],
        'fd': [
            ('swing', 'the subthreshold swing of cdsc, cdscb, cdscd', 'subthreshold', {}, {'cdsc': (2.4e-4, 5e-4), 'cdscb': (1e-4, -5e-4), 'cdscd': (1e-4, 5e-4)}),
            ('narrow_width', 'the narrow-width threshold of dvt0w, dvt1w, dvt2w', 'subthreshold', {}, {'dvt0w': (0.5, 0.1), 'dvt1w': (2e5, 5e4), 'dvt2w': (-0.03, -0.1)}),
            ('width_and_bulk', 'the bias-dependent width of dwg, dwb and the bulk-charge terms b0, b1', 'saturation', {}, {'dwg': (1e-8, 1e-8), 'dwb': (1e-8, 2e-8), 'b0': (3e-6, 1e-6), 'b1': (1e-7, 3e-7)}),
            ('saturation_voltage', 'the saturation terms a1, a2 below 1', 'saturation', {}, {'a1': (0.05, 0.05), 'a2': (0.6, 0.05)}),
            ('mobility', 'the body-bias mobility term uc in mobmod 1', 'linear', {'mobmod': '1'}, {'uc': (-4e-10, -1e-10)}),
            ('series_resistance', 'the series resistance rdsw 200 with its bias terms prwb, prwg and its width exponent wr', 'linear', {'rdsw': '200.0'}, {'prwb': (-0.2, 0.3), 'prwg': (0.02, 0.05), 'wr': (1.0, 0.1)}, 3.0),
            ('body_potential', 'the limit delp of the body potential below phi', 'linear', {}, {'delp': (0.02, 0.02)}),
        ],
        'dd': [
            ('swing', 'the subthreshold swing of cdsc, cdscb, cdscd', 'subthreshold', {}, {'cdsc': (2.4e-4, 5e-4), 'cdscb': (1e-4, -5e-4), 'cdscd': (1e-4, 5e-4)}),
            ('narrow_width', 'the narrow-width threshold of dvt0w, dvt1w, dvt2w', 'subthreshold', {}, {'dvt0w': (0.5, 0.1), 'dvt1w': (2e5, 5e4), 'dvt2w': (-0.03, -0.1)}),
            ('width_and_bulk', 'the bias-dependent width of dwg, dwb and the bulk-charge terms b0, b1', 'saturation', {}, {'dwg': (1e-8, 1e-8), 'dwb': (1e-8, 2e-8), 'b0': (3e-6, 1e-6), 'b1': (1e-7, 3e-7)}),
            ('saturation_voltage', 'the saturation terms a1, a2 below 1', 'saturation', {}, {'a1': (0.05, 0.05), 'a2': (0.6, 0.05)}),
            ('mobility', 'the body-bias mobility term uc in mobmod 1', 'linear', {'mobmod': '1'}, {'uc': (-4e-10, -1e-10)}),
            ('series_resistance', 'the series resistance rdsw 200 with its bias terms prwb, prwg and its width exponent wr', 'linear', {'rdsw': '200.0'}, {'prwb': (-0.2, 0.3), 'prwg': (0.02, 0.05), 'wr': (1.0, 0.1)}, 3.0),
            ('body_potential', 'the limit delp of the body potential below phi', 'linear', {}, {'delp': (0.02, 0.02)}),
            ('leakage', 'the gate-induced leakage of agidl, bgidl, ngidl', 'leakage', {}, {'agidl': (1e-10, 2e-11), 'bgidl': (1e9, 1e8), 'ngidl': (1.0, 0.1)}),
            ('tunnelling', 'the junction tunnelling current of istun, ntun', 'tunnelling', {}, {'istun': (2e4, 2e3), 'ntun': (14.0, 2.0)}),
            ('recombination', 'the junction recombination current of isrec', 'recombination', {}, {'isrec': (0.5, 0.2)}),
            ('ionization', 'the impact ionization term cii', 'ionization', {}, {'cii': (0.8, 0.2)}),
        ],
    }

    def mechanism(self, name, words, deck, changes, terms, width=1.0, length=0.25):
        """The binning terms of one mechanism alone, on a device of w `width`, l `length` um: each base at a value the mechanism acts at, and each of
        its l, w and p terms shifting it by the amount given (the coefficient is the shift times l, w and l w in um)."""
        nm = "the card of tests/%s/%s" % (self.m.spec['sub'], self.m.spec['nmod'])
        scales = {'l': length, 'w': width, 'p': length * width}
        binned = []
        for base, (_, shift) in terms.items():
            plain = base.rstrip('_')
            binned += [(kind + plain, '%.4g' % (shift * scale)) for kind, scale in scales.items()]
        given = {base: repr(value) for base, (value, _) in terms.items()}
        given.update(changes)
        given['binunit'] = '1'
        title = 'an n-channel %s-body device (%s, w %g um, l %g um), the l, w and p binning terms of ' + words + ' alone'
        tied = self.m.key != 'fd'
        case = 'binned_' + name
        instance = {'w': '%g' % (width * 1e-6), 'l': '%g' % (length * 1e-6)}
        if deck.startswith('charge'):
            vg, vdd, where = {'charge_inversion': (0.6, 0.1, 'moderate inversion'), 'charge_accumulation': (-0.95, 0.0, 'accumulation')}[deck]
            self.ac(case, title % ('floating', nm, width, length) + ': the capacitances in ' + where, vg, vdd, changes=given, binned=binned, instance=instance)
            return
        text = title % ('tied' if tied else 'floating', nm, width, length)
        contact = {'leakage': 0.0, 'tunnelling': 0.0, 'bipolar': 0.6, 'ionization': 0.0}.get(deck, -0.3)
        if tied and deck not in ('tunnelling', 'recombination'):
            text += ', the contact at %g V' % contact
        bias = dict(changes=given, binned=binned, instance=instance, variant='contact' if tied else 'floating', vb=contact if tied else 0.0)
        both = ['i(vd)', 'i(vp)']
        if deck == 'subthreshold':
            self.transfer(case, text + ', vds 1.5 V', vd=1.5, **bias)
        elif deck == 'linear':
            self.transfer(case, text + ', vds 0.05 V', vd=0.05, **bias)
        elif deck == 'saturation':
            self.output(case, text + ', vgs 1.5 V', vg=1.5, **bias)
        elif deck == 'bipolar':
            self.output(case, text + ', vgs 0 V', vg=0.0, currents=both, **bias)
        elif deck == 'ionization':
            self.output(case, text + ', vgs 1 V', vg=1.0, currents=both, **bias)
        elif deck in ('leakage', 'tunnelling', 'recombination'):
            vd, sweep, where = {'leakage': (3.0, '.dc vg -2 0 0.05', ', vds 3 V, the gate swept from -2 to 0 V'), 'tunnelling': (0.0, '.dc vp -2 0 0.05', ', the drain, source and gate at 0 V, the contact swept from -2 to 0 V'), 'recombination': (0.0, '.dc vp 0 0.6 0.02', ', the drain, source and gate at 0 V, the contact swept from 0 to 0.6 V')}[deck]
            c = self.new(case, text + where)
            self.bias(c, 'nmos', 'contact', vd, 0.0, changes=given, instance=instance, binned=binned)
            c.analysis = sweep
            c.cell('dc', both, 'DC_CURRENT', 'the drain and contact currents')
        else:
            raise SystemExit('no deck ' + deck)

    def binned(self):
        m = self.m
        for mechanism in self.MECHANISMS[m.key]:
            self.mechanism(*mechanism)
        nm = "the card of tests/%s/%s" % (m.spec['sub'], m.spec['nmod'])
        # the metre terms are half the micron ones converted, so the two cases ask different binned values (converted
        # exactly, ngspice gives the two the same answer to the last digit)
        for unit, tag, scale_l, scale_p in (('1', 'micron', 1.0, 1.0), ('0', 'metre', 0.5e-6, 0.5e-12)):
            binned = self.binned_terms({'l': 0.01 * scale_l, 'w': 0.1 * scale_l, 'p': 0.001 * scale_p})
            changes = {'binunit': unit}
            what = 'every length, width and cross-term binning param given, binunit %s (lengths in %s%s)' % (unit, 'µm' if unit == '1' else 'm', '' if unit == '1' else ', each term half the micron case\'s')
            self.transfer('binned_%s_transfer' % tag, 'an n-channel floating-body device (%s), %s, vds 1.5 V' % (nm, what), variant='floating', changes=changes, binned=binned)
            if unit == '1':
                self.output('binned_%s_output' % tag, 'an n-channel floating-body device (%s), %s, vgs 1.5 V' % (nm, what), changes=changes, binned=binned)
        # a narrow device (w 1 um: weff about 0.9 um, leff about 0.23 um) where every term moves its base by about 5 percent,
        # the terms of the bases of BOOST by about 50, with the narrow-width terms of NARROW: the terms the wide cases above
        # leave below the floor
        binned = self.binned_terms({'l': 0.012, 'w': 0.05, 'p': 0.01}, boost=True)
        changes = {'binunit': '1'}
        changes.update(self.NARROW)
        what = 'every binning param given, binunit 1, each term about 5 percent of its base (50 for a few bases), dwg, dwb 1e-8, b0 1e-6, b1 1e-7, cdscb, cdscd 1e-2, w 1 um'
        narrow = {'w': '1e-06'}
        # B3SOIDD at vds 1.45 V and above: between vgs 0.25 and 0.45 V two states of the body hold, and which one ngspice ends in
        # depends on the point before (measured), so the drain stays at 1.4 V, where a sweep and the points alone agree
        vds = 1.4 if self.m.key == 'dd' else 1.5
        self.transfer('binned_narrow_transfer', 'an n-channel floating-body device (%s), %s, vds %g V' % (nm, what, vds), variant='floating', vd=vds, changes=changes, binned=binned, instance=narrow)
        self.output('binned_narrow_output', 'an n-channel floating-body device (%s), %s, vgs 1.5 V' % (nm, what), changes=changes, binned=binned, instance=narrow)
        # the linear region with the body held below the source (B3SOIFD: floating, its body bias moves nothing): the mobility,
        # the series resistance and the body-bias terms
        if m.key == 'fd':
            self.transfer('binned_narrow_linear', 'an n-channel floating-body device (%s), %s, vds 0.05 V' % (nm, what), variant='floating', vd=0.05, changes=changes, binned=binned, instance=narrow)
        else:
            self.transfer('binned_narrow_linear', 'an n-channel tied-body device (%s), %s, vds 0.05 V, the contact at -0.3 V' % (nm, what), vd=0.05, vb=-0.3, changes=changes, binned=binned, instance=narrow)
        if m.key == 'fd':
            self.coverage_minimum_current(nm)
        elif m.key == 'dd':
            self.coverage_body(nm)

    def coverage_minimum_current(self, nm):
        """The least body current of B3SOIFD, 5e-2 weff tsi times the larger of isdif and isrec (b3soifdtemp.c 743-744), half of it loaded at the
        drain and half at the source (b3soifdld.c 2181, 2193): the one place the two reach the circuit. The densities are raised until it is
        above the floor, and each is the larger in a case of its own."""
        for name, other, words in (('isdif', 'isrec', 'diffusion'), ('isrec', 'isdif', 'recombination')):
            terms = [('l' + name, '100'), ('w' + name, '3000'), ('p' + name, '500')]
            self.transfer('coverage_minimum_current_%s' % words, 'an n-channel floating-body device (%s, %s 0), vds 1.5 V, the least body current of the %s density: %s 1000, %s' % (
                nm, other, words, name, ', '.join('%s %s' % term for term in terms)), variant='floating', changes={name: '1000', other: '0', 'binunit': '1'}, binned=terms)

    def coverage_body(self, nm):
        """The params of B3SOIDD that act where the body current sets the body voltage."""
        self.output('coverage_bipolar_temperature', 'an n-channel floating-body device (%s) at -40 °C, vgs 1.5 V, the temperature coefficient of the bipolar current: xbjt 3' % nm,
                    changes={'xbjt': '3'}, options=['.options temp=-40'])
        terms = [('lpdiblcb', '-0.02'), ('wpdiblcb', '-0.1'), ('ppdiblcb', '-0.02')]
        self.transfer('coverage_drain_barrier', 'an n-channel floating-body device (%s, w 1 um), vds 1.4 V, the size terms of the body effect on the drain-induced barrier: %s' % (
            nm, ', '.join('%s %s' % term for term in terms)), variant='floating', vd=1.4, changes={'binunit': '1'}, binned=terms, instance={'w': '1e-06'})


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


# The cases each model leaves out and the params no case of its matrix can move (each measured on ngspice-47: the param
# scaled by 1.5 on every deck it reaches moves no compared quantity above the contract's absolute floor), with the cause
NO_CELL_MOVES = {
    'pd': [
        'Every cell moves a compared quantity above the floor and no two cells give one answer. Left out: t5 at ve other than',
        '0 (B3SOIPD gives the back gate of a seven-node device no charge a DC sweep reads); mobmod 3 (the cards\' mobmod 0',
        'runs its law, b3soipdld.c 1287, so at vds 0.05 V and the contact at -0.3 V it is t4_vbm03, measured within 0.92 of',
        'the bound).',
        'Params no case moves (each param of every deck taken back to its default, those the defaults hide scaled by 1.5; measured',
        'on ngspice-47): off, which seeds only the first iteration (b3soipdld.c 350), and ic outside initial_conditions. The l, w',
        'and p binning terms the cases binned_micron, binned_metre and binned_narrow leave under the bound are held by the cases',
        'binned_<mechanism>, each on a device where its mechanism acts, and by back_gate_transient_sidewall and _doping.',
    ],
    'fd': [
        'B3SOIFD loads no body current into the body node (b3soifdld.c 3131-3139; with rbody and rbsh 0 the five-node device',
        'runs bodyMod 2): i(vb), i(vp) and v(p) are 0 to the last digit, so no cell compares them, and the body bias moves',
        'no answer. Left out for that reason: t4 (each sweep gives t5_ve0\'s answer), device_off (debug_op\'s), bjtoff',
        '(output_contact_vg10\'s), the junction cases and ac_saturation_capmod2 (capmod 2 and 3 agree to the last digit);',
        'mobmod 3 (the card\'s mobmod 0 runs its law, b3soifdld.c 1547: t5_ve0\'s answer, measured within 0.06 of the bound).',
        'Params no case moves (each param of every deck taken back to its default, those the defaults hide scaled by 1.5; measured',
        'on ngspice-47). Terms of the body current or charge b3soifdld.c computes and never loads: the impact ionization aii bii',
        'cii dii alpha0 alpha1 beta0, the gate-induced leakage agidl bgidl ngidl, the parasitic bipolar, diode, recombination and',
        'tunnel currents edl isbjt istun kbjt1 ndiode ntun xbjt xrec xtun, the l, w and p terms of each, the body',
        'squares nrb (rbody and rbsh above 0 leave ngspice no operating point: ledger B3SOIFD-8), the transit time tt and the gate-body sidewall cjswg mjswg pbswg. isdif and isrec reach the',
        'circuit as the current minIsub alone (b3soifdtemp.c 743-744, b3soifdld.c 2181, 2193), 2.5e-19 A with the card\'s values: the',
        'cases coverage_minimum_current_<mechanism> raise them and their terms above the floor. abp and labp wabp pabp: a',
        'term of the channel, but of the ratio Vcs / (abp Vgst2Vtm) (1493-1494) with Vcs = Vbsdio - Vbs0eff (1119), which is 0',
        'because 1090 sets Vbsdio to Vbs0eff. bjtoff (stored, never read); off (seeds only the first iteration, 349); noif',
        '(b3soifdnoi.c has no body shot noise); ladice0 wadice0 padice0 (the size block stores the binned adice0, which only',
        'b3soifdcheck.c 298 reads, as the model value). The other l, w and p terms the wide and narrow binned cases leave under',
        'the bound are held by the cases binned_<mechanism>, each on a device where its mechanism acts.',
    ],
    'dd': [
        'Left out: t4 at a body bias of -0.3 V and 0 V (the answer of t5_ve0), junction_reverse (the',
        'reverse diode current is 1.3e-17 A, below the floor), ac_saturation_capmod2 (capmod 2 gives ac_saturation\'s',
        'answer of the card\'s capmod 3 within 0.63 of the bound, measured); mobmod 3 (the card\'s mobmod 0 runs its law,',
        'b3soiddld.c 1581: at the contact\'s -0.3 V t5_ve0\'s answer, measured within 0.26 of the bound).',
        'rbody, rbsh and nrb (read by b3soiddtemp.c 85-86 and b3soiddld.c 2489-2530 when a tied body has rbody or rbsh: bodyMod',
        '1) move body_resistance_op; the card has neither, so its contact cases tie the body ideally.',
        'Params no case moves (each param of every deck taken back to its default, those the defaults hide scaled by 1.5; measured',
        'on ngspice-47): off (seeds only the first iteration, b3soiddld.c 378); ladice0 wadice0 padice0 (the size block stores the',
        'binned adice0, which only b3soiddcheck.c 298 reads, as the model value). The l, w and p terms the wide and narrow binned',
        'cases leave under the bound are held by the cases binned_<mechanism>, each on a device where its mechanism acts.',
    ],
}


def main(key):
    model = Model(key)
    directory = ROOT + 'bsim3_soi_' + key
    if os.path.isdir(directory):
        shutil.rmtree(directory)
    os.makedirs(directory)
    bench = Bench(model)
    bench.deck_t3(); bench.deck_t4(); bench.deck_t5(); bench.deck_inv2(); bench.deck_ramp(); bench.deck_ring()
    bench.generated()
    bench.reverse_mode()
    bench.drop_quiet()
    for case in bench.cases:
        case.write(directory)
    header = ['The parity matrix of the %s (design §6.2): the library\'s %s and its terminal lists against ngspice-47.' % (model.spec['long'], model.spec['base']),
              "The cards are those of ngspice's tests/%s/{%s,%s}; the decks t3, t4, t5, inv2, RampVg2 and ring51 of that" % (model.spec['sub'], model.spec['nmod'], model.spec['pmod']),
              'directory are translated case by case (a nested sweep becomes one case per value of its second source, `.option` lines',
              'other than temp are left out because the twin has no such knob). Written by T132\'s generator.']
    header += NO_CELL_MOVES[key]
    write_matrix(directory, header, bench.cases, bench.refusals)
    write_devices(directory)
    uncovered, defaulted = coverage(model, directory)
    cells = sum(len(c.cells) for c in bench.cases) + len(bench.refusals)
    print('%s: %d cases, %d cells (%d reasons); uncovered %s; defaulted-only %s' % (key, len(bench.cases), cells, len(bench.refusals), uncovered, defaulted))


if __name__ == '__main__':
    for key in sys.argv[1:]:
        main(key)
