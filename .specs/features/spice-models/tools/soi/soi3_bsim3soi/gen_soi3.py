"""The parity matrix of the SOI3 transistor (task T132): `soi3`. Run: python3 gen_soi3.py."""
import copy, os, sys, shutil
sys.path.insert(0, os.path.dirname(__file__))
from params import module_params
from twin import Case, Card, Param, TURNED, number, write_matrix, write_devices
from gen_bsim3soi import coverage
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6))  # the repository root
NGSPICE = os.environ.get('NGSPICE_SOURCE', os.path.expanduser('~/Git/ngspice-47'))  # ngspice-47's source tree, read only

ROOT = REPO + '/crates/piperine-parity/tests/spice/soi/'
INSTANCE = ['l', 'w', 'm', 'as_', 'ad', 'ab', 'nrd', 'nrs', 'off', 'icvds', 'icvgfs', 'icvgbs', 'icvbs', 'temp', 'rt', 'ct', 'rt1', 'ct1', 'rt2', 'ct2', 'rt3', 'ct3', 'rt4', 'ct4']
MSL_ONLY = {'polarity'}
BASE = {
    'nsoi': [('tof', '1e-08'), ('tob', '4e-07'), ('tb', '2e-07'), ('nsub', '1e+17'), ('u0', '500.0'), ('vto', '0.6'), ('theta', '0.05'), ('lambda', '2e-08'), ('rd', '10.0'), ('rs', '10.0'), ('js', '1e-10')],
    'psoi': [('tof', '1e-08'), ('tob', '4e-07'), ('tb', '2e-07'), ('nsub', '1e+17'), ('u0', '200.0'), ('vto', '-0.6'), ('theta', '0.05'), ('lambda', '2e-08'), ('rd', '10.0'), ('rs', '10.0'), ('js', '1e-10')],
}
VARIANTS = {'floating': 'Soi3', 'body': 'Soi3Body', 'heating': 'Soi3BodySelfHeating'}


class Soi3Bench:
    def __init__(self):
        raw = module_params('soi3.msl', 'Soi3')
        self.params = {q['name']: Param(q['name'], q['type'], q['default']) for q in raw}
        self.order = [q['name'] for q in raw]
        self.cases = []
        self.refusals = []

    def card(self, case, polarity, variant, changes=None, drop=()):
        changes = dict(changes or {})
        values = [(k, v) for k, v in BASE[polarity] if k not in drop]
        values = [(k, changes.pop(k, v)) for k, v in values] + list(changes.items())
        model_params = []
        for name, value in values:
            if name in INSTANCE:
                raise SystemExit('instance param on the card: ' + name)
            model_params.append((name.rstrip('_'), value, name, self.params[name].msl(value)))
        module = VARIANTS[variant]
        spice = 'NS' if polarity == 'nsoi' else 'PS'
        alias = spice.capitalize() + {'floating': '', 'body': 'Body', 'heating': 'BodySelfHeating'}[variant]
        case.uses.add('use std::spice::soi::{%s, Soi3Polarity};' % module)
        pol = 'polarity: Soi3Polarity::%s' % ('Nsoi' if polarity == 'nsoi' else 'Psoi')
        return Card(spice, polarity, '60', alias, module, model_params, pol)

    def place(self, case, name, card, variant, d, g, s, gb, b=None, t=None, instance=None):
        """ngspice reads all six nodes of SOI3 (soi3set.c reaches no node of its own for a shorter list): a variant's missing
        nodes are fresh, unconnected nodes of the deck, the twin's own signals inside the variant."""
        spice_nodes = [d, g, s, gb, b if b else name + '_b', t if t else name + '_t']
        ports = [case.node(x) for x in (d, g, s, gb)]
        if variant in ('body', 'heating'):
            ports.append(case.node(b))
        if variant == 'heating':
            ports.append(case.node(t, 'Thermal'))
        inst = {'l': '1e-06', 'w': '1e-05'}
        inst.update(instance or {})
        fields = []
        for key, value in inst.items():
            param = self.params[key]
            if key in MSL_ONLY:
                spice = None
            elif param.type == 'bool':
                spice = key if str(value).lower() in ('1', 'true') else None
            else:
                spice = '%s=%s' % (key.rstrip('_'), value)
            fields.append((spice, '%s: %s' % (key, param.msl(value))))
        case.device(name, card, spice_nodes, ports, fields)

    def new(self, name, title):
        case = Case(name, title)
        self.cases.append(case)
        return case

    def bias(self, c, polarity='nsoi', variant='floating', vd=0.0, vg=0.0, vb=0.0, vgb=0.0, changes=None, drop=(), instance=None):
        c.source('vd', 'd', '0', vd); c.source('vg', 'g', '0', vg); c.source('vs', 's', '0', 0.0); c.source('vgb', 'gb', '0', vgb)
        b = t = None
        if variant in ('body', 'heating'):
            c.source('vb', 'b', '0', vb); b = 'b'
        if variant == 'heating':
            t = 't'
        self.place(c, 'm1', self.card(c, polarity, variant, changes, drop), variant, 'd', 'g', 's', 'gb', b=b, t=t, instance=instance)

    def output(self, name, title, polarity='nsoi', variant='floating', vg=1.5, vb=0.0, vgb=0.0, changes=None, drop=(), instance=None, options=None, reverse=False, currents=None):
        c = self.new(name, title)
        sign = 1.0 if polarity == 'nsoi' else -1.0
        self.bias(c, polarity, variant, 0.0, sign * vg, vb, vgb, changes, drop, instance)
        c.options = options or []
        if reverse:
            c.analysis = '.dc vd -2 0 0.05' if polarity == 'nsoi' else '.dc vd 0 2 0.05'
        else:
            c.analysis = '.dc vd 0 3 0.05' if polarity == 'nsoi' else '.dc vd -3 0 0.05'
        c.cell('dc', currents or ['i(vd)'], 'DC_CURRENT', 'the drain current with the drain below the source' if reverse else 'the drain current through the linear region into saturation')
        return c

    def transfer(self, name, title, polarity='nsoi', variant='body', vd=2.0, vb=0.0, vgb=0.0, changes=None, drop=(), instance=None, options=None, currents=None):
        c = self.new(name, title)
        self.bias(c, polarity, variant, vd, 0.0, vb, vgb, changes, drop, instance)
        c.options = options or []
        c.analysis = '.dc vg 0 2 0.05' if polarity == 'nsoi' else '.dc vg -2 0 0.05'
        c.cell('dc', currents or ['i(vd)'], 'DC_CURRENT', 'the drain current from subthreshold to strong inversion')
        return c

    def ac(self, name, title, vg, vdd, polarity='nsoi', variant='floating', changes=None, drop=(), instance=None, vb=0.0):
        c = self.new(name, title + ', the drain fed from %g V through 10 kOhm and the gate from %g V through 100 kOhm' % (vdd, vg))
        c.source('vin', 'vgate', '0', vg, ac=1.0); c.resistor('rg', 'vgate', 'g', 100000.0)
        c.source('vdd', 'dd', '0', vdd); c.resistor('rd', 'dd', 'd', 10000.0)
        c.source('vs', 's', '0', 0.0); c.source('vgb', 'gb', '0', 0.0)
        b = None
        if variant == 'body':
            c.source('vb', 'b', '0', vb); b = 'b'
        self.place(c, 'm1', self.card(c, polarity, variant, changes, drop), variant, 'd', 'g', 's', 'gb', b=b, instance=instance)
        c.analysis = '.ac dec 10 1k 10G'
        c.cell('ac', ['v(g)', 'v(d)'], 'AC_MAGNITUDE', 'the gate and drain voltages, magnitude and phase')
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

    def inverter(self, c, inputs, output, suffix=''):
        self.place(c, 'mp' + suffix, self.card(c, 'psoi', 'floating'), 'floating', output, inputs, 'dd', '0', instance={'l': '1e-06', 'w': '2e-05'})
        self.place(c, 'mn' + suffix, self.card(c, 'nsoi', 'floating'), 'floating', output, inputs, '0', '0', instance={'l': '1e-06', 'w': '1e-05'})

    def build(self):
        base = 'the nsoi card tof 10 nm, tob 400 nm, tb 200 nm, nsub 1e17, u0 500, vto 0.6, theta 0.05, lambda 2e-8 m/V, rd = rs = 10 Ohm, js 1e-10'
        pbase = 'the psoi card of the same oxides and doping, u0 200, vto -0.6'
        for vg, tag in ((1.0, '10'), (1.5, '15'), (2.0, '20'), (3.0, '30')):
            self.output('output_vg%s' % tag, 'an nsoi with its body floating and its default self-heating (%s), vgf %s V' % (base, vg), vg=vg)
        for vb, tag in ((-0.5, 'm05'), (0.0, '00'), (0.3, '03')):
            # the body at the source's potential carries 1e-13 A at vds 0.05 V, below the floor
            self.transfer('transfer_low_vb%s' % tag, 'an nsoi with its body held at %s V (%s), vds 0.05 V' % (vb, base), vd=0.05, vb=vb, currents=['i(vd)'] if vb == 0.0 else ['i(vd)', 'i(vb)'])
            self.transfer('transfer_high_vb%s' % tag, 'an nsoi with its body held at %s V (%s), vds 2 V' % (vb, base), vd=2.0, vb=vb, currents=['i(vd)', 'i(vb)'])
        # one back gate bias: with this card the back gate moves no current (ngspice-47 gives -5, 0, 2, 10 and 20 V the same
        # i(vd) to the last digit), so a second bias would ask the same question
        for vgb, tag in ((-5.0, 'm5'),):
            self.transfer('transfer_back_gate_%s' % tag, 'an nsoi with its body floating (%s), the back gate at %s V, vds 0.05 V' % (base, vgb), variant='floating', vd=0.05, vgb=vgb)
        kink = {'alpha0': '1000000.0', 'lm': '1e-07'}
        self.output('kink_floating', 'an nsoi with its body floating and impact ionisation (%s, alpha0 1e6, lm 100 nm), vgf 1.5 V: the kink' % base, changes=kink)
        self.output('kink_body', 'an nsoi with its body held at the source and impact ionisation (%s, alpha0 1e6, lm 100 nm), vgf 1.5 V: no kink' % base, variant='body', changes=kink, currents=['i(vd)', 'i(vb)'])
        self.output('reverse_floating', 'an nsoi with its body floating (%s) in reverse mode, vgf 1.5 V' % base, reverse=True)
        self.output('reverse_body', 'an nsoi with its body held at the source (%s) in reverse mode, vgf 1.5 V' % base, variant='body', reverse=True)
        self.output('psoi_output', 'a psoi with its body floating (%s), vgf -1.5 V' % pbase, polarity='psoi')
        self.transfer('psoi_transfer_low', 'a psoi with its body held at the source (%s), vds -0.05 V' % pbase, polarity='psoi', vd=-0.05)
        self.transfer('psoi_transfer_high', 'a psoi with its body held at the source (%s), vds -2 V' % pbase, polarity='psoi', vd=-2.0)
        self.output('psoi_reverse', 'a psoi with its body floating (%s) in reverse mode, vgf -1.5 V' % pbase, polarity='psoi', reverse=True)
        # self-heating
        self.output('self_heating_off', 'an nsoi with its body floating (%s, kox 0: no thermal resistance), vgf 2 V' % base, vg=2.0, changes={'kox': '0.0'})
        self.output('self_heating_network', 'an nsoi with its body and its temperature node as terminals (%s), the five-stage thermal network rt, ct, rt1 to rt4, ct1 to ct4 given on the instance, vgf 2 V' % base, variant='heating', vg=2.0,
                    instance={'rt': '5000.0', 'ct': '1e-12', 'rt1': '2000.0', 'ct1': '2e-12', 'rt2': '1000.0', 'ct2': '4e-12', 'rt3': '500.0', 'ct3': '8e-12', 'rt4': '250.0', 'ct4': '1.6e-11'})
        c = self.new('self_heating_network_transient', 'an nsoi with its body and its temperature node as terminals (%s) and the five-stage thermal network of self_heating_network with each stage at a time constant of 1 to 16 ns (ct 2e-13, ct1 1e-12, ct2 4e-12, ct3 1.6e-11, ct4 6.4e-11), fed through 1 kOhm, its gate pulsed to 2 V: the heating through the stages' % base)
        c.source('vdd', 'dd', '0', 3.0); c.resistor('rd', 'dd', 'd', 1000.0)
        c.pulse('vg', 'g', '0', 0.0, 0.0, 2.0, 1e-09, 1e-10, 1e-10, 2e-08, 4e-08)
        c.source('vs', 's', '0', 0.0); c.source('vgb', 'gb', '0', 0.0); c.source('vb', 'b', '0', 0.0)
        self.place(c, 'm1', self.card(c, 'nsoi', 'heating'), 'heating', 'd', 'g', 's', 'gb', b='b', t='t',
                   instance={'rt': '5000.0', 'ct': '2e-13', 'rt1': '2000.0', 'ct1': '1e-12', 'rt2': '1000.0', 'ct2': '4e-12', 'rt3': '1000.0', 'ct3': '1.6e-11', 'rt4': '1000.0', 'ct4': '6.4e-11'})
        c.analysis = '.tran 0.5n 40n 0 50p'
        c.transient_options = '.options reltol=1e-7 abstol=1e-10 vntol=1e-9 trtol=1'
        c.cell('tran', ['v(d)'], 'TRAN_VOLTAGE', 'the drain voltage')
        self.output('self_heating_area', 'an nsoi with its body floating (%s, rta 5e-8 and cta 1e-3 scaling the thermal area, kox 1.2, shsi 750, dsi 2400), vgf 2 V' % base, vg=2.0, changes={'rta': '5e-08', 'cta': '0.001', 'kox': '1.2', 'shsi': '750.0', 'dsi': '2400.0'})
        c = self.new('self_heating_transient', 'an nsoi with its body floating and its default thermal network (%s, kox 1.2, shsi 750, dsi 2400) fed through 1 kOhm, its gate pulsed to 2 V: the thermal time constant' % base)
        c.source('vdd', 'dd', '0', 3.0); c.resistor('rd', 'dd', 'd', 1000.0)
        c.pulse('vg', 'g', '0', 0.0, 0.0, 2.0, 1e-09, 1e-10, 1e-10, 2e-08, 4e-08)
        c.source('vs', 's', '0', 0.0); c.source('vgb', 'gb', '0', 0.0)
        self.place(c, 'm1', self.card(c, 'nsoi', 'floating', {'kox': '1.2', 'shsi': '750.0', 'dsi': '2400.0'}), 'floating', 'd', 'g', 's', 'gb')
        c.analysis = '.tran 0.5n 40n 0 50p'
        c.transient_options = '.options reltol=1e-7 abstol=1e-10 vntol=1e-9 trtol=1'
        c.cell('tran', ['v(d)'], 'TRAN_VOLTAGE', 'the drain voltage')
        c = self.new('self_heating_area_transient', 'an nsoi with its body floating (%s, rta 5e-8 and cta 1e-2 scaling the thermal area) fed through 1 kOhm, its gate pulsed to 2 V: the thermal time constant' % base)
        c.source('vdd', 'dd', '0', 3.0); c.resistor('rd', 'dd', 'd', 1000.0)
        c.pulse('vg', 'g', '0', 0.0, 0.0, 2.0, 1e-09, 1e-10, 1e-10, 2e-08, 4e-08)
        c.source('vs', 's', '0', 0.0); c.source('vgb', 'gb', '0', 0.0)
        self.place(c, 'm1', self.card(c, 'nsoi', 'floating', {'rta': '5e-08', 'cta': '0.01'}), 'floating', 'd', 'g', 's', 'gb')
        c.analysis = '.tran 0.5n 40n 0 50p'
        c.transient_options = '.options reltol=1e-7 abstol=1e-10 vntol=1e-9 trtol=1'
        c.cell('tran', ['v(d)'], 'TRAN_VOLTAGE', 'the drain voltage')
        self.output('self_heating_junctions', 'an nsoi with its body held at 0.7 V (%s with js 1e-6, js1 1e-5, etad1 1.8, chid 1.6e4, chid1 2.1e4, dvt 0.2), vgf 2 V: the junction currents at the temperature the channel heats to' % base, variant='body', vg=2.0, vb=0.7,
                    changes={'js': '1e-06', 'js1': '1e-05', 'etad1': '1.8', 'chid': '16000.0', 'chid1': '21000.0', 'dvt': '0.2'}, currents=['i(vd)', 'i(vb)'])
        # junctions
        # reverse biased, the card's js 1e-10 gives a body current at the floor (i(vb) is gmin's): js 1e-6 lifts it
        for name, sweep, what, changes in (('junction_forward', '.dc vb 0 0.9 0.02', 'forward', None), ('junction_reverse', '.dc vb -3 0 0.05', 'reverse', {'js': '1e-06'})):
            c = self.new(name, 'the body junctions of an nsoi (%s%s) %s biased from its body, drain, source and gates at 0 V' % (base, ', js 1e-6 in place of 1e-10' if changes else '', what))
            self.bias(c, 'nsoi', 'body', changes=changes)
            c.analysis = sweep
            c.cell('dc', ['i(vb)', 'i(vd)', 'i(vs)'], 'DC_CURRENT', 'the body, drain and source currents')
        junction = {'is': '1e-15', 'is1': '1e-14', 'js': '0.0', 'js1': '0.0', 'etad': '1.1', 'etad1': '1.8', 'chid': '13000.0', 'chid1': '14000.0', 'dvt': '0'}
        c = self.new('junction_saturation_currents', 'the body junctions of an nsoi (%s with js 0, is 1e-15, is1 1e-14, etad 1.1, etad1 1.8, chid 1.3e4, chid1 1.4e4, dvt 0) forward biased from its body' % base)
        self.bias(c, 'nsoi', 'body', changes=junction)
        c.analysis = '.dc vb 0 0.9 0.02'
        c.cell('dc', ['i(vb)'], 'DC_CURRENT', 'the body current')
        c = self.new('junction_densities', 'the body junctions of an nsoi (%s with js1 1e-9, a second density) forward biased from its body, at 75 °C' % base)
        self.bias(c, 'nsoi', 'body', changes={'js1': '1e-09'})
        c.options = ['.options temp=75']
        c.analysis = '.dc vb 0 0.9 0.02'
        c.cell('dc', ['i(vb)'], 'DC_CURRENT', 'the body current')
        # AC at six biases
        for name, vg, vdd, what in (('ac_accumulation', -1.0, 0.0, 'accumulation'), ('ac_depletion', 0.3, 0.05, 'depletion'), ('ac_linear', 1.5, 0.1, 'the linear region'),
                                    ('ac_saturation', 1.5, 2.0, 'strong inversion'), ('ac_pinched_off', 1.5, 5.0, 'saturation'), ('ac_reverse', 1.5, -0.5, 'reverse mode')):
            self.ac(name, 'the charges of an nsoi with its body floating (%s) in %s' % (base, what), vg, vdd)
        overlaps = {'cgfso': '2e-10', 'cgfdo': '3e-10', 'cgfbo': '1e-10', 'cgbso': '2e-05', 'cgbdo': '1e-05', 'cgbbo': '1e-05', 'ld': '5e-08', 'fmin': '0.5', 'csf': '0.6', 'nplus': '5e+19'}
        self.ac('ac_overlaps', 'the charges of an nsoi with its body floating (%s with every overlap capacitance given, ld 50 nm, fmin 0.5, csf 0.6, nplus 5e19), the source, drain and body areas given' % base, 1.5, 2.0, changes=overlaps, instance={'as_': '2e-11', 'ad': '2e-11', 'ab': '1e-11'})
        self.ac('ac_overlaps_derived', 'the charges of an nsoi with its body floating (%s with ld 50 nm and fmin 0.5, the overlaps derived)' % base, 1.5, 2.0, changes={'ld': '5e-08', 'fmin': '0.5'})
        self.ac('ac_junction_grading', 'the charges of an nsoi with its body held at -1 V (%s with cj 5e-4, mj 0.4, pb 0.7, fc 0.4)' % base, 1.5, 2.0, variant='body', vb=-1.0, changes={'cj': '0.0005', 'mj': '0.4', 'pb': '0.7', 'fc': '0.4'})
        self.ac('ac_junction_given', 'the charges of an nsoi with its body held at -1 V (%s with cbd and cbs given)' % base, 1.5, 2.0, variant='body', vb=-1.0, changes={'cbd': '2e-15', 'cbs': '2e-15'})
        self.ac('psoi_ac_saturation', 'the charges of a psoi with its body floating (%s)' % pbase, -1.5, -2.0, polarity='psoi')
        # the params whose capacitance or heating the cases above hold at a fixed voltage or temperature: the back gate driven,
        # the body behind a resistance, the junctions of a hot device
        c = self.new('ac_back_gate_driven', 'the charges of an nsoi with its body held at the source (%s with cgbso, cgbdo and cgbbo 1e-2 on areas as, ad and ab of 2e-11, 2e-11 and 1e-11 m^2), its back gate driven through 1 MOhm and its drain fed from 2 V through 10 kOhm, the gate at 1.5 V' % base)
        c.source('vin', 'drive', '0', 0.0, ac=1.0); c.resistor('rgb', 'drive', 'gb', 1000000.0)
        c.source('vdd', 'dd', '0', 2.0); c.resistor('rd', 'dd', 'd', 10000.0)
        c.source('vg', 'g', '0', 1.5); c.source('vs', 's', '0', 0.0); c.source('vb', 'b', '0', 0.0)
        self.place(c, 'm1', self.card(c, 'nsoi', 'body', {'cgbso': '0.01', 'cgbdo': '0.01', 'cgbbo': '0.01'}), 'body', 'd', 'g', 's', 'gb', b='b', instance={'as_': '2e-11', 'ad': '2e-11', 'ab': '1e-11'})
        c.analysis = '.ac dec 10 1k 10G'
        c.cell('ac', ['v(gb)', 'v(d)'], 'AC_MAGNITUDE', 'the back gate and drain voltages, magnitude and phase')
        for name, given, words in (('ac_body_driven_given', {'cbd': '2e-13', 'cbs': '3e-13', 'pb': '0.7', 'mj': '0.4', 'fc': '0.4'}, 'cbd 2e-13, cbs 3e-13, pb 0.7, mj 0.4, fc 0.4'),
                                   ('ac_body_driven_grading', {'nplus': '1e+18'}, 'nplus 1e18, the junction capacitances the doping gives')):
            c = self.new(name, 'the junction charges of an nsoi (%s with %s), its body driven through 1 MOhm at 0.4 V, its drain and source at 0 V and its gate at -1 V' % (base, words))
            c.source('vin', 'drive', '0', 0.4, ac=1.0); c.resistor('rb', 'drive', 'b', 1000000.0)
            c.source('vd', 'd', '0', 0.0); c.source('vg', 'g', '0', -1.0); c.source('vs', 's', '0', 0.0); c.source('vgb', 'gb', '0', 0.0)
            self.place(c, 'm1', self.card(c, 'nsoi', 'body', given), 'body', 'd', 'g', 's', 'gb', b='b')
            c.analysis = '.ac dec 10 1k 10G'
            c.cell('ac', ['v(b)'], 'AC_MAGNITUDE', 'the body voltage, magnitude and phase')
        # noise
        # nlev 3 is the default branch of soi3nois.c 139-170, the flicker law of nlev 0: no case of its own
        for nlev in ('0', '1', '2'):
            c = self.new('noise_nlev%s' % nlev, 'the noise of an nsoi with its body floating (%s, kf 1e-25, af 1.2, nlev %s) in saturation, the drain fed through 2 kOhm' % (base, nlev))
            c.source('vdd', 'dd', '0', 3.0); c.resistor('rd', 'dd', 'd', 2000.0, noisy=True)
            c.source('vg', 'g', '0', 1.5, ac=1.0); c.source('vs', 's', '0', 0.0); c.source('vgb', 'gb', '0', 0.0)
            self.place(c, 'm1', self.card(c, 'nsoi', 'floating', {'kf': '1e-25', 'af': '1.2', 'nlev': nlev}), 'floating', 'd', 'g', 's', 'gb')
            c.analysis = '.noise v(d) vg dec 10 10 100meg'
            c.cell('noise', ['onoise', 'onoise_total'], 'NOISE', 'the output noise density and its total')
        # temperatures
        for temp, tag in (('-40', 'm40'), ('125', '125')):
            # at -40 °C the junctions leak less than ngspice's abstol of 1e-12 A, so its answer for a floating body is anywhere inside that:
            # there the body is held at the source
            held = temp == '-40'
            self.output('temperature_%s_output' % tag, 'an nsoi with its body %s (%s) at %s °C, vgf 1.5 V' % ('held at the source' if held else 'floating', base, temp), variant='body' if held else 'floating', options=['.options temp=%s' % temp])
            self.transfer('temperature_%s_transfer' % tag, 'an nsoi with its body held at the source (%s) at %s °C, vds 0.05 V' % (base, temp), vd=0.05, options=['.options temp=%s' % temp])
        self.transfer('tnom_50', 'an nsoi with its body held at the source (%s with tnom 50 °C, k 1.8, chifb 1e-3, chiphi 5e-4, chibeta 100) at 27 °C, vds 2 V' % base, changes={'tnom': '50.0', 'k': '1.8', 'chifb': '0.001', 'chiphi': '0.0005', 'chibeta': '100.0'})
        self.transfer('instance_temperature', 'an nsoi with its body held at the source (%s, kox 0, so the instance temperature is read) given temp 75 °C in a run at 27 °C' % base,
                      changes={'kox': '0.0'}, instance={'temp': '75.0'})
        # geometry
        for l, w, tag in (('5e-07', '1e-06', 'short_narrow'), ('5e-07', '2e-05', 'short_wide'), ('5e-06', '1e-06', 'long_narrow'), ('5e-06', '2e-05', 'long_wide')):
            self.transfer('geometry_%s' % tag, 'an nsoi with its body held at the source (%s, deltal 2e-8, deltaw 5e-8, sigma 1e-9), l %s m and w %s m, vds 2 V' % (base, l, w), changes={'deltal': '2e-08', 'deltaw': '5e-08', 'sigma': '1e-09'}, instance={'l': l, 'w': w})
        # the alternative forms of the threshold, the mobility and the length modulation
        for tpg in ('-1', '0', '1'):
            self.transfer('threshold_tpg%s' % tpg.replace('-', 'm'), 'an nsoi with its body held at the source (%s without vto, the gate type tpg %s with nqff 1e10, nssf 1e10, nqfb 2e10 and nssb 1e10): the threshold from the doping' % (base, tpg),
                          drop=('vto',), changes={'tpg': tpg, 'nqff': '10000000000.0', 'nssf': '10000000000.0', 'nqfb': '20000000000.0', 'nssb': '10000000000.0'})
        self.transfer('threshold_flat_band', 'an nsoi with its body held at the source (%s without vto: the front flat-band voltage vfbf -0.9 V, the back one vfbb -0.5 V, gammab 0.4)' % base, drop=('vto',), changes={'vfbf': '-0.9', 'vfbb': '-0.5', 'gammab': '0.4'})
        self.transfer('threshold_extracted', 'an nsoi with its body held at the source (%s without vto: vtex 0.6 V extracted at vdex 0.1 V, delta0 0.1)' % base, drop=('vto',), changes={'vtex': '0.6', 'vdex': '0.1', 'delta0': '0.1'})
        self.transfer('given_kp_gamma_phi', 'an nsoi with its body held at the source (%s with kp 4e-5, gamma 0.5 and phi 0.7 given)' % base, changes={'kp': '4e-05', 'gamma': '0.5', 'phi': '0.7'})
        self.output('length_modulation_lx', 'an nsoi with its body floating (%s without lambda: lx 1e-7, vp 0.5, mexp 2), vgf 1.5 V' % base, drop=('lambda',), changes={'lx': '1e-07', 'vp': '0.5', 'mexp': '2.0'})
        self.output('velocity_saturation', 'an nsoi with its body floating (%s with vsat 1e7 cm/s, eta 0.8), vgf 2 V' % base, vg=2.0, changes={'vsat': '10000000.0', 'eta': '0.8'})
        self.output('impact_ionisation', 'an nsoi with its body held at the source (%s with alpha0 1e6, beta0 2e6, lm 1e-7, lm1 1e-8, lm2 1e-9), vgf 1.5 V: the body current' % base, variant='body', changes={'alpha0': '1000000.0', 'beta0': '2000000.0', 'lm': '1e-07', 'lm1': '1e-08', 'lm2': '1e-09'}, currents=['i(vd)', 'i(vb)'])
        self.output('impact_ionisation_heated', 'an nsoi with its body held at the source (%s with alpha0 1e6, beta0 2e6, lm 1e-7, eta 0.8 and chibeta 2000), vgf 2 V: the body current of a device that heats' % base, variant='body', vg=2.0, changes={'alpha0': '1000000.0', 'beta0': '2000000.0', 'lm': '1e-07', 'eta': '0.8', 'chibeta': '2000.0'}, currents=['i(vd)', 'i(vb)'])
        # with its body floating and this bipolar transistor the device latches: at one drain voltage ngspice finds a current of 0.58 mA or
        # of 6.6 mA by the tolerance and the direction of the sweep. The body is held, so the base voltage is the deck's
        self.output('parasitic_bipolar', 'an nsoi with its body held at 0.7 V and its parasitic bipolar transistor (%s with alpha0 1e6, lm 1e-7, betabjt 1e-12, betaexp 2.2: a gain of 16 at 1 um), vgf 1.5 V' % base, variant='body', vb=0.7, currents=['i(vd)', 'i(vb)'], changes={'alpha0': '1000000.0', 'lm': '1e-07', 'betabjt': '1e-12', 'betaexp': '2.2'})
        c = self.new('parasitic_bipolar_transient', 'an nsoi with its body floating and its parasitic bipolar transistor (%s with alpha0 1e6, lm 1e-7, betabjt 10, tauf 1e-11, taur 1e-10, tauexp 0.5) fed through 1 kOhm, its gate pulsed to 2 V' % base)
        c.source('vdd', 'dd', '0', 3.0); c.resistor('rd', 'dd', 'd', 1000.0)
        c.pulse('vg', 'g', '0', 0.0, 0.0, 2.0, 1e-09, 1e-10, 1e-10, 5e-09, 1.0)
        c.source('vs', 's', '0', 0.0); c.source('vgb', 'gb', '0', 0.0)
        self.place(c, 'm1', self.card(c, 'nsoi', 'floating', {'alpha0': '1000000.0', 'lm': '1e-07', 'betabjt': '10.0', 'tauf': '1e-11', 'taur': '1e-10', 'tauexp': '0.5'}), 'floating', 'd', 'g', 's', 'gb')
        c.analysis = '.tran 0.05n 10n 0 1p'
        c.cell('tran', ['v(d)'], 'TRAN_VOLTAGE', 'the drain voltage')
        self.output('sheet_resistance', 'an nsoi with its body floating (%s without rd and rs: rsh 50 Ohm/sq, nrd 2 and nrs 3 squares), vgf 1.5 V' % base, drop=('rd', 'rs'), changes={'rsh': '50.0'}, instance={'nrd': '2.0', 'nrs': '3.0'})
        self.output('width_resistance', 'an nsoi with its body floating (%s without rd and rs: rdw 100 and rsw 150 Ohm µm), vgf 1.5 V' % base, drop=('rd', 'rs'), changes={'rdw': '100.0', 'rsw': '150.0'})
        # SPM-17: the values ngspice reports of the instance (soi3ask.c), read on the placed private module of the terminal list
        c = self.new('reported_quantities', 'an nsoi with its body floating (%s) at vds 2 V and vgf 1.5 V: the drain current, the conductances, the threshold and the saturation voltage ngspice reports of the instance (soi3ask.c)' % base)
        self.bias(c, 'nsoi', 'floating', 2.0, 1.5)
        c.analysis = '.op'
        # gmb, of the back gate, is 0 on this card (the back gate moves no current, see transfer_back_gate_m5)
        c.cell('op', ['@m1[%s=device.%s]' % (q, q) for q in ('id', 'gmf', 'gmbs', 'gds', 'von', 'vdsat')], 'DC_CURRENT', 'the reported id, gmf, gmbs, gds, von and vdsat')
        # the back flat band reaches the reported value alone: SOI3cap ignores it and the back body factor (soi3cap.c 75-77); nssb makes a
        # charge no line reads (soi3temp.c 112)
        for tag, words, changes in (('given', 'vfbf -0.9 V and vfbb -0.5 V given, gammab 0.4', {'vfbf': '-0.9', 'vfbb': '-0.5', 'gammab': '0.4'}),
                                    ('doping', 'from the doping with nqff 1e10, nqfb 2e10 and nssb 1e10', {'nqff': '10000000000.0', 'nqfb': '20000000000.0', 'nssb': '10000000000.0'})):
            c = self.new('reported_flat_bands_%s' % tag, 'an nsoi with its body floating (%s without vto) at vds 2 V and vgf 1.5 V, the flat-band voltages %s: the two ngspice reports of the instance (soi3ask.c 140, 340)' % (base, words))
            self.bias(c, 'nsoi', 'floating', 2.0, 1.5, changes=changes, drop=('vto',))
            c.analysis = '.op'
            c.cell('op', ['@m1[vfbf=device.vfbf]', '@m1[vfbb=device.vfbb]'], 'DC_CURRENT', 'the reported vfbf and vfbb')
        # the other polarity, in reverse mode, with m 3 and at 75 °C, where von is no longer vto (soi3ask.c reports the mode's
        # values, the currents and conductances times m)
        c = self.new('reported_quantities_psoi_reverse', 'three parallel psoi with their bodies floating (%s, m 3) in reverse mode at 75 °C, the drain 1 V above the source and the gate at -1.5 V: the values ngspice reports of the instance (soi3ask.c)' % pbase)
        self.bias(c, 'psoi', 'floating', 1.0, -1.5, instance={'m': '3.0'})
        c.options = ['.options temp=75']
        c.analysis = '.op'
        c.cell('op', ['@m1[%s=device.%s]' % (q, q) for q in ('id', 'gmf', 'gmbs', 'gds', 'von', 'vdsat')], 'DC_CURRENT', 'the reported id, gmf, gmbs, gds, von and vdsat')
        c = self.new('instance_parameters', 'an nsoi with its body held at the source (%s) at vds 2 V and vgf 1.5 V given m 2 and off, which only seeds the first iteration' % base)
        self.bias(c, 'nsoi', 'body', 2.0, 1.5, instance={'m': '2.0', 'off': 'true'})
        c.analysis = '.op'
        c.cell('op', ['i(vd)', 'i(vb)'], 'DC_CURRENT', 'the drain and body currents')
        # initial conditions
        c = self.new('initial_conditions', 'an nsoi with its body held through 1 MOhm (%s) started from icvds 1 V, icvgfs 1 V, icvgbs 0.5 V and icvbs 0.2 V, the voltages of the terminals (ngspice: .ic on the same nodes), the back gate on 10 MOhm: the drain on 1 pF fed through 10 kOhm, the gate through 1 kOhm' % base)
        c.source('vdd', 'dd', '0', 2.0); c.resistor('rd', 'dd', 'd', 10000.0); c.capacitor('cd', 'd', '0', 1e-12)
        c.source('vg', 'gg', '0', 1.0); c.resistor('rg', 'gg', 'g', 1000.0); c.source('vs', 's', '0', 0.0); c.resistor('rgb', 'gb', '0', 1e7); c.resistor('rb', 'b', '0', 1e6)
        self.place(c, 'm1', self.card(c, 'nsoi', 'body'), 'body', 'd', 'g', 's', 'gb', b='b', instance={'icvds': '1.0', 'icvgfs': '1.0', 'icvgbs': '0.5', 'icvbs': '0.2'})
        c.options = ['.ic v(d)=1 v(g)=1 v(gb)=0.5 v(b)=0.2']
        c.analysis = '.tran 0.1n 20n 1n 10p'
        c.cell('tran', ['v(d)', 'v(b)', 'v(gb)'], 'TRAN_VOLTAGE', 'the drain, body and back gate voltages')
        # an inverter and a ring oscillator
        c = self.new('inverter', 'an SOI CMOS inverter of the nsoi and psoi cards, bodies floating, back gates grounded, driven by a pulse through 1 kOhm: its transient')
        c.source('vdd', 'dd', '0', 3.0)
        c.pulse('vin', 'drive', '0', 0.0, 0.0, 3.0, 1e-10, 5e-10, 5e-10, 1e-09, 1.0)
        c.resistor('rin', 'drive', 'nin', 1000.0)
        self.inverter(c, 'nin', 'nout')
        c.capacitor('cl', 'nout', '0', 5e-14)
        # at its default of 100 iterations ngspice falls back to its pseudo-transient operating point, which stops with the body of
        # the p-channel device at 2.74 V where Newton's own iterations give 3 V
        c.options.append('.options itl1=5000')
        c.analysis = '.tran 0.004n 2.5n 0 0.4p'
        c.cell('tran', ['v(nout)', 'v(nin)'], 'TRAN_VOLTAGE', 'the output and input voltages')
        c = self.new('ring_oscillator', 'a three-stage SOI CMOS ring oscillator of the nsoi and psoi cards, bodies floating, 1 pF on each node, started by a 10 ns pulse through 3 kOhm into its first node: the first oscillations')
        c.source('vdd', 'dd', '0', 3.0)
        c.pulse('vk', 'kick', '0', 0.0, 0.0, 3.0, 1e-10, 1e-09, 1e-09, 1e-08, 1.0)
        c.resistor('rk', 'kick', 'n1', 3000.0)
        for node in ('n1', 'n2', 'n3'):
            c.capacitor('c' + node, node, '0', 1e-12)
        self.inverter(c, 'n1', 'n2', '1'); self.inverter(c, 'n2', 'n3', '2'); self.inverter(c, 'n3', 'n1', '3')
        c.analysis = '.tran 0.1n 20n 0 2.5p'
        c.cell('tran', ['v(n1)', 'v(n2)', 'v(n3)'], 'TRAN_VOLTAGE', 'the three node voltages')
        # the mechanisms the C exchanges when the drain is below the source
        self.turned('impact_ionisation', 'parasitic_bipolar', 'ac_overlaps', 'noise_nlev2')
        # refusals
        self.refusals.append(('an nsoi placed with ngspice\'s four- or five-node list', 'op', 'ngspice-47 accepts four to six nodes for SOI3 (inp2m.c) but soi3set.c gives the missing body and temperature nodes -1 and its TSTALLOC asserts on them, so only the six-node list runs; the cases of the variants Soi3 and Soi3Body write six-node decks with fresh unconnected nodes'))
        self.refusals.append(('the back body factor gammab', 'dc', 'ngspice-47 passes gammab to SOI3cap, which ignores it (NG_IGNORE), so no comparison reads it; it is set in the case threshold_flat_band, where both sides ignore it'))


def main():
    bench = Soi3Bench()
    directory = ROOT + 'soi3'
    if os.path.isdir(directory):
        shutil.rmtree(directory)
    os.makedirs(directory)
    bench.build()
    for case in bench.cases:
        case.write(directory)
    header = ['The parity matrix of the SOI3 transistor (ngspice level 60, STAG) (design §6.2): the library\'s Soi3, Soi3Body and',
              'Soi3BodySelfHeating against ngspice-47. ngspice reads all six nodes of SOI3, so a case of a shorter terminal list leaves',
              'its missing nodes unconnected in the deck. ngspice has no regression deck of SOI3; the cards are the smoke matrix\'s.',
              'Written by T132\'s generator.',
              'No case moves vfbb, nqfb, nssb and gammab: they reach the evaluation as the arguments vgB and gammaB of SOI3cap, which ignores',
              'them (soi3cap.c 75-77, soi3load.c 2020 and 2039); off seeds only the first iteration.',
              'No case of its own, measured with ngspice-47: the back gate at a second bias (the card\'s back gate moves no current: -5,',
              '0, 2, 10 and 20 V give the same i(vd) to the last digit) and nlev 3 (soi3nois.c 139-170 runs nlev 0\'s flicker law for it).']
    write_matrix(directory, header, bench.cases, bench.refusals)
    write_devices(directory)

    class View:
        pass
    view = View(); view.order = bench.order; view.params = bench.params
    uncovered, defaulted = coverage(view, directory)
    cells = sum(len(c.cells) for c in bench.cases) + len(bench.refusals)
    print('soi3: %d cases, %d cells (%d reasons); uncovered %s; defaulted-only %s' % (len(bench.cases), cells, len(bench.refusals), uncovered, defaulted))


if __name__ == '__main__':
    main()
