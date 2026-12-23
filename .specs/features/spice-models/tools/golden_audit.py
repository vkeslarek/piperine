#!/usr/bin/env python3
"""Audits the ngspice goldens of the SOI and HiSIM matrices: each `.cir` of a matrix is run again in a form whose answer is
known without the library, so a deck whose golden a right module would not reproduce is found before the build.

    python3 -I tools/golden_audit.py                       # the sixteen matrices of the SOI and HiSIM families
    python3 -I tools/golden_audit.py soi/soi3 hisim        # the matrices named, or all of a family
    python3 -I tools/golden_audit.py soi/soi3 --case ac_   # the cases whose name starts so
    python3 -I tools/golden_audit.py --margins 0.5         # lists also the decks past half of a bound

Five checks, one verdict each per deck (`pass`, `fail`, `explained`, `n/a`):

- `transient`     the compared voltages against a run whose largest step is ten times finer than the deck's and the twin's cap (a
                  tenth of the print step, `TransientComparison::options`), at the print points, under the cell's contract
                  (design 6.1): a golden a finer step moves is a property of ngspice's step, not of the model;
- `solution`      the compared quantities of the other decks against a run at tighter Newton tolerances: ngspice's own `reltol` is the
                  contract's, so a point it left early is off by up to the bound; a transient against one whose operating point
                  Newton's method solved without ngspice's fallbacks;
- `conservation`  the terminal currents of each device, read by 0 V sources put in series with every electrical terminal, sum
                  to zero within the absolute floor of `DC_CURRENT` and its relative bound of the smallest of them; the operating
                  point of an `.ac` or `.noise` deck is run as `.op`. A sum above it that scatters when the meters are moved by
                  0.1 mV and more is the rounding of the matrix and is `explained`;
- `polarity`      the deck against its mirror (the other polarity, every source, sweep and signed param with its sign turned,
                  the params whose default differs by polarity written out): the currents and voltages turn sign, the
                  small-signal voltages and the noise stay. This covers a matrix's own nmos and pmos pairs and the decks with none;
- `heating`       the temperature rise over the power the drain terminal draws is one constant over a sweep, and the same in the
                  mirror.

`explained` is a deviation whose cause is known: a row of `EXPLANATIONS` names the C line and the largest deviation it covers, and the
params that switch the cause off: the deck is run without it and the check has to pass, so the row hides no second cause. A row that explains no
deck is an error, so the table cannot outlive its cause. Every deck a check does not apply to is printed with the reason. The bounds are read from
`crates/piperine-parity/src/contract.rs`: no tolerance is written here. ngspice is `NGSPICE` or the one on `PATH`; three runs
at a time, each under `nice` and a time limit of `TIME_LIMIT` seconds. Exits 1 when a deck fails.
"""
import argparse
import collections
import dataclasses
import itertools
import math
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy

ROOT = Path(__file__).resolve().parents[4]
MATRICES = ROOT / "crates/piperine-parity/tests/spice"
CONTRACT = ROOT / "crates/piperine-parity/src/contract.rs"
TIME_LIMIT = 300
PARALLEL = 3


class Contract:
    """The bounds of `contract.rs`, read from its text: `|a - b| <= abstol + reltol max(|a|, |b|)`."""

    def __init__(self, text):
        found = re.findall(r"pub const (\w+): Self = Self \{\s*reltol: ([\d.e-]+),\s*abstol: ([\d.e-]+)", text)
        self.bounds = {name: (float(relative), float(absolute)) for name, relative, absolute in found}

    def excess(self, name, wanted, actual):
        """The difference over the bound at each point: above 1 the contract tells the two apart."""
        relative, absolute = self.bounds[name]
        return numpy.abs(wanted - actual) / (absolute + relative * numpy.maximum(numpy.abs(wanted), numpy.abs(actual)))


@dataclasses.dataclass(frozen=True)
class Model:
    """What the audit needs of an ngspice model: the roles of the nodes of a device line (`T` the temperature node, `-` a node the
    model never reads), the params that carry the sign of the polarity, and the params whose default differs by polarity (nmos, pmos).
    `dopings` are the defaults of nch and nsub of a model whose back flat band and substrate threshold take the sign of the
    polarity where the other voltages of the frame do not: `Substrate` writes the params that turn them. `outer_power` says the power is that between the terminals, the series
    resistances included, and not that behind them."""

    nodes: str
    signed: tuple = ()
    defaults: dict = dataclasses.field(default_factory=dict)
    signed_instance: tuple = ()
    dopings: tuple = ()
    outer_power: bool = False


BINNED_THRESHOLD = ("vth0", "vtho", "lvth0", "wvth0", "pvth0")
# b3soi*ld.c compares the back-gate voltage of the circuit's frame with vsdfb and vsdth; nsub above 0 is a substrate doped as the
# body, in both polarities
SUBSTRATE = ("vsdfb", "lvsdfb", "wvsdfb", "pvsdfb", "vsdth", "lvsdth", "wvsdth", "pvsdth")
# b3soi*set.c, the same lines in the three
B3SOI = dict(signed=BINNED_THRESHOLD + SUBSTRATE, defaults={"u0": (0.067, 0.025), "noia": (1e20, 9.9e18), "noib": (5e4, 2.4e3), "noic": (-1.4e-12, 1.4e-12)}, dopings=(1.7e17, 6e16))
HISIM_HV_NODES = "dgsbXT"
MODELS = {
    # b4soiset.c 105, 297, 313, 336, 344, 738-748, 1906-1916
    "bsim4_soi": Model("dgsepbT", BINNED_THRESHOLD + SUBSTRATE + ("vddeot", "kvth0"), {
        "u0": (0.067, 0.025), "vddeot": (1.5, -1.5), "eu": (1.67, 1.0), "ucs": (1.67, 1.0),
        "aigc": (0.43, 0.31), "bigc": (0.054, 0.024), "cigc": (0.075, 0.03), "aigsd": (0.43, 0.31), "bigsd": (0.054, 0.024), "cigsd": (0.075, 0.03),
        "noia": (6.25e41, 6.188e40), "noib": (3.125e26, 1.5e25),
    }, ("delvto",), (1.7e17, 6e16)),
    "bsim3_soi_pd": Model("dgsebTp", **B3SOI),
    "bsim3_soi_fd": Model("dgsep--", **B3SOI),
    "bsim3_soi_dd": Model("dgsep--", **B3SOI),
    # soi3temp.c 151-285: the flat bands and the threshold carry the sign, and the fixed charge is one of its own sign in both polarities
    "soi3": Model("dgsebT", ("vto", "vt0", "vfbf", "vfbb", "vtex", "nqff", "nqfb"), outer_power=True),
    # hsm2set.c 269, 295, 481; hsm2eval.c 1164
    "hisim2": Model("dgsb-", ("vgsmin",), {"mueph1": (25.0e3, 9.0e3), "bb": (2.0, 1.0), "vgsmin": (-5.0, 5.0)}),
    # hsmhvset.c 203, 227; hsmhv2set.c 295, 319, 637; hsmhvld.c 1385-1407: with powrat 1, the default, the power is that of vdse
    "hisim_hv1": Model(HISIM_HV_NODES, (), {"mueph1": (25.0e3, 9.0e3), "bb": (2.0, 1.0)}, outer_power=True),
    "hisim_hv2": Model(HISIM_HV_NODES, ("vgsmin",), {"mueph1": (20.0e3, 9.0e3), "bb": (2.0, 1.0), "vgsmin": (-100.0, 100.0)}, outer_power=True),
}


@dataclasses.dataclass(frozen=True)
class Explanation:
    """A deviation the C explains: the check, the matrix and case patterns, the largest excess it covers, the cause, and the card
    params that switch the cause off. The tool runs the deck with those params too: the check then has to pass, so a second
    cause cannot hide behind the row (`options` are ngspice options that do the same). A row with neither is a cause no param switches, held by its limit alone."""

    check: str
    matrix: str
    case: str
    limit: float
    cause: str
    without: tuple = ()
    options: str = ""

    def covers(self, check, matrix, case, excess):
        """Whether this row explains the deviation `excess` of the case."""
        return check == self.check and re.fullmatch(self.matrix, matrix) and re.fullmatch(self.case, case) and excess <= self.limit


EXPLANATIONS = [
    Explanation("heating", "hisim/hisim_hv[12]", "[np]mos_(self_heating_(params|power)|binned_self_heating|qa_dcsw_she).*", 960.0,
                "powrat splits the power between vds and vdse and rthtemp1, rthtemp2 move the resistance with the rise (hsmhvld.c 1385-1407, hsmhvtemp_eval.h 129; hsmhv2ld.c 1530-1549, hsmhv2temp_eval.h 195)",
                (("powrat", 1), ("lpowrat", 0), ("wpowrat", 0), ("ppowrat", 0), ("prattemp1", 0), ("prattemp2", 0), ("rthtemp1", 0), ("rthtemp2", 0))),
    Explanation("heating", "soi/soi3", "reverse_body|self_heating_junctions|(turned_)?parasitic_bipolar", 1000.0, "the drain current holds those of the junctions, the bipolar and the impact ionisation, and the power is the channel's (soi3load.c)",
                (("js", 0), ("js1", 0), ("betabjt", 0), ("alpha0", 0))),
    Explanation("heating", "soi/soi3", "geometry_short_narrow", 3.0, "gmin across the junctions carries some 1e-12 A of a drain current of 1e-9 A, and heats nothing",
                options="gmin=1e-16"),
    Explanation("heating", "hisim/hisim_hv[12]", "nmos_qa_dcsw_nf_rth0w_t27", 3.5, "the rise nears shemax, whose smooth clamp takes from the power (hsmhvld.c 1416-1419)", (("shemax", 1e5),)),
    Explanation("polarity", "soi/soi3", "threshold_tpg0", 1001.0, "tpg 0 is an aluminium gate in both polarities, its work function the 3.2 eV of soi3temp.c 156", (("tpg", 1),)),
    Explanation("polarity", "soi/(smoke_)?bsim3_soi_(pd|fd|dd)", ".*self_heating(?!_transient).*|full_card_(ac|noise|output|transfer)|instance_parameters", 400.0,
                "the thermal terms of the load carry no polarity, so a p-channel device solves another circuit (ledger B3SOIFD-5, B3SOIDD-4, B3SOIPD-6)", (("shmod", 0),)),
    Explanation("polarity", "soi/bsim3_soi_(pd|fd|dd)", "self_heating_transient.*", math.inf,
                "the thermal terms of the load carry no polarity, and the p-channel device they give finds no operating point (ledger B3SOIFD-5, B3SOIDD-4, B3SOIPD-6)", (("shmod", 0),)),
    Explanation("polarity", "soi/bsim4_soi", "nmos_transient_self_heating", 400.0, "the charge terms of the temperature lack the polarity: the p-channel device, not this one, is wrong (ledger B4SOI-6)", (("shmod", 0),)),
    Explanation("conservation", "soi/bsim3_soi_fd", ".*transient.*|initial_conditions|sidewall_.*_alone", 1e8, "the load puts no current in the row of the body: the charge of the body leaves through no terminal (b3soifdld.c 3131-3139)"),
    Explanation("conservation", "soi/(smoke_)?bsim4_soi", "[np]mos_(ac|noise)_rbodymod1", 250.0, "rbodymod 1 stamps a current that leaves through no terminal (ledger B4SOI-2)", (("rbodymod", 0),)),
    Explanation("polarity", "soi/bsim3_soi_pd", "back_gate_transient_doping", 80.0, "the mirror's nsub, vsdfb and vsdth are those of the base doping, not of its size terms", (("lnsub", 0), ("wnsub", 0), ("pnsub", 0))),
    Explanation("conservation", "soi/bsim3_soi_pd", "instance_parameters", 7e3, "one stamp of the body row lacks the multiplier m (ledger B3SOIPD-1)", (("m", 1),)),
    Explanation("polarity", "soi/bsim3_soi_(fd|dd)|soi/bsim4_soi", "binned_.*|[np]mos_binned_soimod1_full_depletion_params", 42.0,
                "the flat band of the back channel has one sign per polarity (b3soi*temp.c 587, b4soitemp.c 1241); the mirror's nsub undoes that of the base doping, not of its size terms",
                (("lnch", 0), ("wnch", 0), ("pnch", 0), ("lnsub", 0), ("wnsub", 0), ("pnsub", 0))),
    Explanation("polarity", "soi/bsim4_soi", "[np]mos_(binned_)?mobmod4", 155.0, "vtfbphi1 of mobmod 4 has a sum of its own per polarity (b4soitemp.c 2009-2013)", (("mobmod", 1),)),
    Explanation("polarity", "soi/bsim4_soi", "[np]mos_.*gate_(current|body).*", 999.0, "the tunnelling constants agbc2n, bgbc2n and agbc2p, bgbc2p are of the carrier (b4soitemp.c 1340, b4soild.c 5582)", (("igcmod", 0), ("igbmod", 0), ("mtrlmod", 0))),
    Explanation("polarity", "soi/(smoke_)?bsim4_soi", ".*soimod2.*", 8.0, "soimod 2 lowers nch to the doping its film can deplete (b4soiset.c 2192-2205) and the mirror's nsub is that of the nch written", (("nch", 1e17),)),
    Explanation("polarity", "soi/bsim4_soi", "[np]mos_.*mtrlmod1.*", 116.0, "the work functions of mtrlmod 1 are measured from the vacuum level (b4soitemp.c 1325, b4soild.c 3185)", (("mtrlmod", 0),)),
]


class Substrate:
    """The substrate of a BSIMSOI card, and the params that give the card of the other polarity the same one, its signs turned
    (b3soi*temp.c 586-625 and 745-790, b4soitemp.c 1241-1283 and 1594-1632)."""

    BOLTZMANN_OVER_CHARGE = 8.617087e-5
    SILICON, OXIDE, CHARGE = 1.03594e-10, 3.453133e-11, 1.60219e-19

    def __init__(self, card, dopings, polarity, temperature):
        self.card, self.polarity = card, polarity
        channel, self.doping = (self.value(name, default) for name, default in zip(("nch", "nsub"), dopings))
        self.channel = channel * 1e-6 if channel > 1e20 else channel  # b3soi*mpar.c: above 1e20 nch is one per cubic metre
        self.thermal = self.BOLTZMANN_OVER_CHARGE * temperature
        gap = 1.16 - 7.02e-4 * temperature ** 2 / (temperature + 1108.0)
        self.intrinsic = 1.45e10 * (temperature / 300.15) ** 1.5 * math.exp(21.5565981 - gap / (2.0 * self.thermal))

    def value(self, name, default):
        """A param of the card."""
        return float(self.card.get(name, default))

    def mirror(self):
        """The params of the mirror before its signed ones are turned: the doping with the opposite back flat band, the voltages and the
        capacitance the card leaves to nsub, and `1 - asd`, since the other polarity measures asd from the other end."""
        opposite = self.channel ** 2 / self.doping if self.doping > 0 else self.intrinsic ** 4 / (self.channel ** 2 * self.doping)
        written = {"nsub": opposite, "asd": 1.0 - self.value("asd", 0.3)}
        flat_band, threshold, least = self.defaults()
        for name, value in (("vsdfb", self.polarity * flat_band), ("vsdth", self.polarity * threshold), ("csdmin", least)):
            if name not in self.card:
                written[name] = value
        return written

    def defaults(self):
        """vsdfb and vsdth over the polarity, and csdmin, as the models take them from nsub."""
        size = abs(self.doping)
        oxide = self.OXIDE / self.value("tbox", 3e-7)
        flat_band = -(self.thermal * math.log(1e20 * size / self.intrinsic ** 2) - 0.3) if self.doping > 0 else -(self.thermal * math.log(1e20 / size) + 0.3)
        bending = 2.0 * self.thermal * math.log(size / self.intrinsic)
        drop = bending + 5.753e-12 * math.sqrt(size) / oxide * math.sqrt(bending)
        base = self.polarity * self.value("vsdfb", 0.0) if "vsdfb" in self.card else flat_band
        depleted = self.SILICON / math.sqrt(2.0 * self.SILICON * bending / (self.CHARGE * size * 1e6))
        return flat_band, base + (drop if self.doping * self.polarity > 0 else -drop) * self.polarity, depleted * oxide / (depleted + oxide)


class Deck:
    """The text of a `.cir` as lines, with the edits a check makes."""

    ANALYSES = (".op", ".dc", ".ac", ".tran", ".noise")

    def __init__(self, model, lines):
        self.model = model
        self.lines = lines

    @staticmethod
    def read(model, path):
        """The deck at `path`, its continuation lines joined to the line they continue."""
        lines = []
        for line in path.read_text().splitlines():
            if line.startswith("+"):
                lines[-1] += " " + line[1:].strip()
            else:
                lines.append(line)
        return Deck(model, lines)

    def text(self):
        """The deck as ngspice reads it, a word of a long line per continuation."""
        out = []
        for line in self.lines:
            words = line.split()
            if len(line) > 400 and not line.startswith("*"):
                out += [" ".join(words[:4])] + ["+ " + " ".join(words[at:at + 12]) for at in range(4, len(words), 12)]
            else:
                out.append(line)
        return "\n".join(out) + "\n"

    def analysis(self):
        """The words of the analysis card."""
        return next(line.split() for line in self.lines if line.split() and line.split()[0].lower() in self.ANALYSES)

    def with_analysis(self, card):
        """The deck with the analysis card `card`."""
        return Deck(self.model, [card if line.split() and line.split()[0].lower() in self.ANALYSES else line for line in self.lines])

    def with_options(self, options):
        """The deck with an `.options` card of `options`, if there are any, in place of those it sets itself."""
        if not options:
            return self
        names = {word.split("=")[0].lower() for word in options.split()}
        kept = [" ".join(word for word in line.split() if word.split("=")[0].lower() not in names) if line.lower().startswith(".options") else line for line in self.lines]
        kept = [line for line in kept if line.lower() != ".options"]
        return Deck(self.model, kept[:-1] + [f".options {options}", kept[-1]])

    def with_params(self, params):
        """The deck with `params` on every card under test, in place of the values given; `m` goes on the devices."""
        names = {name.lower() for name, _ in params}
        lines = []
        for line in self.lines:
            if line.lower().startswith(".model"):
                words = line.replace("(", " ").replace(")", " ").split()
                line = " ".join(words[:3] + [word for word in words[3:] if word.split("=")[0].lower() not in names] + [f"{name}={value}" for name, value in params if name != "m"])
            elif "m" in names and self.is_device(line):
                line = " ".join([word for word in line.split() if not word.lower().startswith("m=")] + [f"m={dict(params)['m']}"])
            lines.append(line)
        return Deck(self.model, lines)

    def cards(self):
        """The `.model` cards: name in lower case, to the dictionary of its params."""
        found = {}
        for line in self.lines:
            if line.lower().startswith(".model"):
                words = line.replace("(", " ").replace(")", " ").split()
                found[words[1].lower()] = {word.split("=")[0].lower(): word.split("=")[1] for word in words[3:]}
        return found

    @staticmethod
    def number(text):
        """The value of a SPICE number."""
        scales = {"meg": 1e6, "t": 1e12, "g": 1e9, "k": 1e3, "m": 1e-3, "u": 1e-6, "n": 1e-9, "p": 1e-12, "f": 1e-15}
        found = re.fullmatch(r"([-+]?[\d.]+(?:e[-+]?\d+)?)(meg|[tgkmunpf])?[a-z]*", text.lower())
        return float(found[1]) * scales.get(found[2], 1.0)

    def is_device(self, line):
        """Whether a line places the model under test: an `M` line that names a card of the deck."""
        return line[:1].lower() == "m" and any(word.lower() in self.cards() for word in line.split()[2:])

    def device(self, line):
        """A device line in its parts: name, the nodes with their roles, the words from the model name on."""
        words = line.split()
        cards = self.cards()
        at = next(index for index, word in enumerate(words) if index > 1 and word.lower() in cards)
        nodes = words[1:at]
        return words[0], list(zip(nodes, self.roles(nodes, cards[words[at].lower()], words[at + 1:]))), words[at:]

    def roles(self, nodes, card, rest):
        """The role of each node of a device line; the lists in which a place has two meanings are told apart as ngspice does."""
        roles = self.model.nodes
        if "tnodeout" in [word.lower() for word in rest]:  # b4soipar.c, inp2m.c: the last node is the temperature node
            return list(roles[:len(nodes) - 1]) + ["T"]
        if roles == HISIM_HV_NODES and len(nodes) == 5:  # hsmhvset.c: cosubnode 0 makes the fifth node the temperature node
            own = {word.split("=")[0].lower(): word.split("=")[1] for word in rest if "=" in word}
            return list(roles[:4]) + ["X" if float(own.get("cosubnode", card.get("cosubnode", "0"))) else "T"]
        return list(roles[:len(nodes)])

    def temperature_nodes(self):
        """The nodes of the deck that hold a temperature rise."""
        return {node for line in self.lines if self.is_device(line) for node, role in self.device(line)[1] if role == "T"}

    def with_sensors(self):
        """The deck with a 0 V source in series with every electrical terminal of every device, and the devices with the names of
        their sources (as the flat circuit names them, a `*` where a subcircuit's instance goes)."""
        lines, devices, inside = [], [], False
        places = collections.Counter(word.lower() for line in self.lines if line[:1] not in "*." for word in line.split()[1:])
        places["0"] = 2
        for line in self.lines:
            inside = line.lower().startswith(".subckt") or (inside and not line.lower().startswith(".ends"))
            if not self.is_device(line):
                lines.append(line)
                continue
            name, nodes, rest = self.device(line)
            own, words = [], [name]
            for index, (node, role) in enumerate(nodes):
                if role in "T-" or places[node.lower()] < 2:  # a node of the device's own has no current to meter
                    words.append(node)
                    continue
                meter = f"sense{index}_{len(devices)}_{name.lower()}"  # two subcircuits may hold devices of one name
                sensor = f"v{meter}"
                lines.append(f"{sensor} {node} {meter} DC 0")
                words.append(meter)
                own.append((sensor, node, role))
            lines.append(" ".join(words + rest))
            devices.append((name.lower(), inside, own))
        return Deck(self.model, lines), devices

    def temperature(self):
        """The temperature of the circuit in kelvin."""
        found = re.search(r"(?im)^\.options.*\btemp=(\S+)", "\n".join(self.lines))
        return (self.number(found[1]) if found else 27.0) + 273.15

    @staticmethod
    def turned(text):
        """A number with its sign turned, in the text's own digits."""
        return "0" if float(re.sub(r"[a-zA-Z]+$", "", text) or 0) == 0 and "e" not in text.lower() else text[1:] if text.startswith("-") else "-" + text.lstrip("+")

    def mirrored(self):
        """The deck of the other polarity: every source, sweep, initial value and signed param with its sign turned."""
        heat = {node.lower() for node in self.temperature_nodes()}
        kept = {line.split()[0].lower() for line in self.lines if line[:1].lower() in "vi" and set(line.lower().split()[1:3]) & heat}
        return Deck(self.model, [self.mirrored_line(line, kept) for line in self.lines])

    def mirrored_line(self, line, kept):
        """One line of the mirror; `kept` names the sources that hold a temperature."""
        lower = line.lower()
        words = line.split()
        if lower.startswith(".model"):
            return self.mirrored_card(line)
        if lower.startswith(".dc") and words[1].lower() not in kept:
            return " ".join(words[:2] + [self.turned(word) for word in words[2:]])
        if line[:1].lower() in "vi" and words[0].lower() not in kept:
            return self.mirrored_source(words)
        if self.is_device(line):
            return " ".join(self.mirrored_word(word) for word in words)
        if line[:1].lower() in "cl":
            return re.sub(r"(?i)\bic=(\S+)", lambda found: "ic=" + self.turned(found[1]), line)
        return line

    def mirrored_word(self, word):
        """A word of a device line: the initial voltages and the signed instance params turn."""
        name, equals, value = word.partition("=")
        if not equals or not (name.lower().startswith("ic") or name.lower() in self.model.signed_instance):
            return word
        return name + "=" + ",".join(self.turned(part) for part in value.split(","))

    def mirrored_source(self, words):
        """A source line: the DC value and the levels of a waveform turn, its times and its AC magnitude stay."""
        line = " ".join(words)
        line = re.sub(r"(?i)\bDC (\S+)", lambda found: "DC " + self.turned(found[1]), line)
        line = re.sub(r"(?i)PULSE\((\S+) (\S+)", lambda found: f"PULSE({self.turned(found[1])} {self.turned(found[2])}", line)
        found = re.search(r"(?i)PWL\(([^)]*)\)", line)
        if found:
            pairs = found[1].split()
            line = line.replace(found[0], "PWL(" + " ".join(value if at % 2 == 0 else self.turned(value) for at, value in enumerate(pairs)) + ")")
        if not re.search(r"(?i)\b(DC|PULSE|PWL)\b", line) and len(words) == 4:
            line = " ".join(words[:3] + [self.turned(words[3])])
        return line

    def mirrored_card(self, line):
        """A `.model` card: the other type, the signed params turned, the defaults of the deck's polarity written out."""
        words = line.replace("(", " ").replace(")", " ").split()
        kind = words[2].lower()
        negative = kind.startswith("p")
        other = {"nmos": "pmos", "pmos": "nmos", "nsoi": "psoi", "psoi": "nsoi"}[kind]
        params = [word.partition("=")[::2] for word in words[3:]]
        given = {name.lower() for name, _ in params}
        params += [(name, repr(pair[negative])) for name, pair in self.model.defaults.items() if name not in given]
        if self.model.dopings:
            written = Substrate({name.lower(): value for name, value in params}, self.model.dopings, -1 if negative else 1, self.temperature()).mirror()
            params = [(name, value) for name, value in params if name.lower() not in ("nsub", "asd")] + [(name, repr(value)) for name, value in written.items()]
        return " ".join(words[:2] + [other] + [f"{name}={self.turned(value) if name.lower() in self.model.signed else value}" for name, value in params])


class Answer:
    """The plots of one ngspice run: each a list of vector names and a table of points."""

    def __init__(self, plots, log):
        self.plots = plots
        self.log = log

    @staticmethod
    def read(path, log):
        """The binary raw file at `path`."""
        content = path.read_bytes() if path.exists() else b""
        plots, position = [], 0
        while (start := content.find(b"Binary:\n", position)) >= 0:
            header = content[position:start].decode(errors="replace")
            count = int(re.search(r"No\. Variables:\s*(\d+)", header)[1])
            points = int(re.search(r"No\. Points:\s*(\d+)", header)[1])
            kind = complex if "complex" in re.search(r"Flags:\s*(.*)", header)[1] else float
            names = [line.split()[1].lower() for line in header.split("Variables:\n")[1].strip().split("\n")]
            size = count * points * (16 if kind is complex else 8)
            plots.append((names, numpy.frombuffer(content[start + 8:start + 8 + size], dtype=kind).reshape(points, count)))
            position = start + 8 + size
        return Answer(plots, log)

    def vector(self, name):
        """The vector `name` as a cell or the raw file writes it; None when the run holds none."""
        reported = re.match(r"@(\w+)\[(\w+)", name)
        name = f"@{reported[1]}[{reported[2]}]" if reported else name.lower()
        for names, table in self.plots:
            for spelling in (name, name + "_spectrum", f"v({name})", f"i({name})"):
                if spelling in names:
                    return table[:, names.index(spelling)]
        return None

    def scale(self):
        """The first vector of the first plot: the time, the frequency or the sweep."""
        return self.plots[0][1][:, 0].real if self.plots else numpy.zeros(0)


class Ngspice:
    """Runs decks in a directory of its own."""

    def __init__(self, directory):
        self.binary = os.environ.get("NGSPICE") or shutil.which("ngspice")
        self.directory = Path(directory)
        self.names = itertools.count()

    def run(self, deck, quantities=(), saved="all"):
        """The answer to `deck`: the vectors `saved` names (every node and source, but ngspice leaves the inner drain and source
        nodes out of `all`), and the reported values among `quantities`."""
        stem = f"deck{next(self.names)}"
        reported = ["@%s[%s]" % re.match(r"@(\w+)\[(\w+)", name).groups() for name in quantities if name.startswith("@")]
        text = re.sub(r"(?mi)^\.end$", " ".join([".save", saved, *reported]) + "\n.end", deck.text())
        netlist, raw = self.directory / f"{stem}.cir", self.directory / f"{stem}.raw"
        netlist.write_text(text)
        try:
            done = subprocess.run(["nice", "-n", "19", "timeout", str(TIME_LIMIT), self.binary, "-b", "-r", raw.name, netlist.name], cwd=self.directory,
                                  capture_output=True, text=True, errors="replace", stdin=subprocess.DEVNULL)
            return Answer.read(raw, done.stdout + done.stderr)
        finally:
            netlist.unlink(missing_ok=True)
            raw.unlink(missing_ok=True)


@dataclasses.dataclass
class Verdict:
    """What a check says of a deck: its status, the largest excess over the bound, and the words of the report."""

    status: str
    excess: float = 0.0
    note: str = ""


class Case:
    """One case of a matrix: its deck, its cells and the answer to the deck as written."""

    def __init__(self, matrix, name, cells, ngspice, contract, without=(), options=""):
        self.matrix, self.name, self.cells = matrix, name, cells
        self.ngspice, self.contract = ngspice, contract
        family = matrix.split("/")[1].removeprefix("smoke_")
        self.deck = Deck.read(MODELS[family], MATRICES / matrix / f"{name}.cir").with_params(without).with_options(options)
        self.quantities = [(name, cell["contract"]) for cell in cells for name in cell["quantities"]]
        self.kind = self.deck.analysis()[0].lower()
        self.answer = self.run(self.deck)

    def run(self, deck):
        """The answer to `deck` with the case's reported values."""
        return self.ngspice.run(deck, [name for name, _ in self.quantities])

    def at_a_point(self, deck):
        """`deck` with its operating point alone when its analysis is a small-signal one."""
        return deck.with_analysis(".op") if self.kind in (".ac", ".noise") else deck


class TransientCheck:
    """The golden of a transient against a run at a step ten times finer."""

    NAME = "transient"
    REFINEMENT = 10.0

    def judge(self, case):
        """The verdict on `case`."""
        if case.kind != ".tran":
            return Verdict("n/a", note=f"a {case.kind} deck has no time step")
        words = case.deck.analysis()
        uic = words[-1].lower() == "uic"
        numbers = [Deck.number(word) for word in words[1:len(words) - uic]]
        step, stop = numbers[0], numbers[1]
        start = numbers[2] if len(numbers) > 2 else 0.0
        written = numbers[3] if len(numbers) > 3 else min(step, (stop - start) / 50.0)
        finest = min(written, step / 10.0) / self.REFINEMENT
        card = f".tran {step!r} {stop!r} {start!r} {finest!r}" + (" uic" if uic else "")
        fine = case.run(case.deck.with_analysis(card))
        times, fine_times = case.answer.scale(), fine.scale()
        if not len(times) or not len(fine_times) or fine_times[-1] < stop * (1 - 1e-9):
            return Verdict("fail", math.inf, f"the run at a step of {finest:g} s does not end")
        worst, where = 0.0, ""
        for name, contract in case.quantities:
            excess = case.contract.excess(contract, case.answer.vector(name), numpy.interp(times, fine_times, fine.vector(name)))
            if excess.max() > worst:
                worst, where = float(excess.max()), f"{name} at {times[excess.argmax()]:g} s against a step of {finest:g} s"
        return Verdict("pass" if worst <= 1.0 else "fail", worst, where)


class SolutionCheck:
    """The golden against a run that solves each point to tighter tolerances; of a transient, whose tolerances its deck states, against
    a run that starts from an operating point Newton's own iterations solve. ngspice's last resort, the pseudo-transient operating
    point, stops before a floating body has settled, and source stepping leaves gmin from every node to ground (cktop.c 643)."""

    NAME = "solution"
    # ngspice ends some decks only at the looser of these: the first that ends counts. The iteration limits keep Newton's own iterations
    # going at a tight tolerance: at the default 50 of a sweep ngspice falls back to source stepping, which leaves its own error
    TOLERANCES = tuple(f"reltol={relative} abstol={current} vntol={voltage} itl1=5000 itl2=500"
                       for relative, current, voltage in (("1e-8", "1e-15", "1e-11"), ("1e-6", "1e-15", "1e-9"), ("1e-6", "1e-12", "1e-9"), ("1e-5", "1e-12", "1e-8")))

    def judge(self, case):
        """The verdict on `case`."""
        points = case.answer.scale()
        if case.kind == ".tran":
            return self.judge_start(case, points)
        for tolerances in self.TOLERANCES:
            tight = case.run(case.deck.with_options(tolerances))
            if len(points) and len(tight.scale()) == len(points):
                break
        else:
            return Verdict("n/a", note="ngspice ends the deck at no tighter tolerance")
        worst, where = 0.0, ""
        for name, contract in case.quantities:
            excess = case.contract.excess(contract, case.answer.vector(name), tight.vector(name))
            if not excess.max() <= worst:
                at = int(excess.argmax())
                worst, where = float(excess.max()), f"{name} at {points[at] if len(excess) == len(points) else points[-1]:g} with {tolerances}"
        return Verdict("pass" if worst <= 1.0 else "fail", worst, where)

    @staticmethod
    def judge_start(case, times):
        """The verdict on a transient's start."""
        if case.deck.analysis()[-1].lower() == "uic":
            return Verdict("n/a", note="a transient with uic has no operating point")
        other = case.run(case.deck.with_options("itl1=5000"))
        if not len(times) or not len(other.scale()) or other.scale()[-1] < times[-1] * (1 - 1e-9):
            return Verdict("fail", math.inf, "the run from an operating point of Newton's own does not end")
        worst, where = 0.0, ""
        for name, contract in case.quantities:
            excess = case.contract.excess(contract, case.answer.vector(name), numpy.interp(times, other.scale(), other.vector(name)))
            if excess.max() > worst:
                worst, where = float(excess.max()), f"{name} at {times[excess.argmax()]:g} s from an operating point of Newton's own"
        return Verdict("pass" if worst <= 1.0 else "fail", worst, where)


class ConservationCheck:
    """The terminal currents of each device add up to zero. The matrix solves Kirchhoff's law of the meters to its rounding alone, at any
    tolerance of Newton's method, so a sum is either rounding or a current the model stamps on one row only. The two are told apart by
    moving the meters by tenths of a millivolt: rounding is another number each time, a lost current is nearly the same."""

    NAME = "conservation"
    COPIES = 8
    STEP = 1e-4
    # A: 5e-11 at 10 V on the series conductances of HiSIM_HV (1e-17 on the devices at ground), 2e-10 at a step of 3 fs, where the
    # conductance of a charge is largest; a sum past this is a current
    ROUNDING = 1e-9
    SCATTER = 3.0  # rounding to one side is spread evenly from 0: its mean is 1.7 of its deviations
    LOOSE = "reltol=1e-4 abstol=1e-12 vntol=1e-6"

    def judge(self, case):
        """The verdict on `case`."""
        deck, devices = case.at_a_point(case.deck).with_sensors()
        answer = case.run(deck)
        if not answer.plots:  # the sum holds at any tolerance, so a ring that ends only at a loose one is measured there
            deck = deck.with_options(self.LOOSE)
            answer = case.run(deck)
        if not answer.plots:
            return Verdict("fail", math.inf, "the deck with its current meters does not solve")
        worst, where, worst_vectors, largest = 0.0, "", [], 0.0
        relative, absolute = case.contract.bounds["DC_CURRENT"]
        for name, inside, sensors in devices:
            instances = self.instances(answer.plots[0][0], name, inside, sensors)
            if not instances:
                return Verdict("fail", math.inf, f"no meter of {name} is in the answer")
            for instance, vectors in instances:
                currents = numpy.array([answer.vector(vector) for vector in vectors])
                total = currents.sum(axis=0)
                excess = numpy.abs(total) / (absolute + relative * numpy.abs(currents).min(axis=0))
                largest = max(largest, float(numpy.abs(total).max()))
                if excess.max() > worst:
                    at = int(excess.argmax())
                    worst, worst_vectors = float(excess.max()), vectors
                    where = f"{instance}: the sum is {total[at]:.4g} A at {answer.scale()[at]:g} (largest terminal current {numpy.abs(currents[:, at]).max():.4g} A)"
                    point, bound = answer.scale()[at], absolute + relative * numpy.abs(currents[:, at]).min()
        if worst <= 1.0:
            return Verdict("pass", worst, where)
        sums = self.moved_sums(case, deck, worst_vectors, point)
        mean, spread = numpy.mean(sums), numpy.std(sums)
        if largest <= self.ROUNDING and len(sums) == self.COPIES and abs(mean) <= bound + self.SCATTER * spread:
            return Verdict("explained", worst, f"{where}; the rounding of the matrix: with the meters moved by 0.1 mV and more it is {mean:.2g} A on average, spread {spread:.2g} A")
        return Verdict("fail", worst, where)

    def moved_sums(self, case, deck, vectors, point):
        """The sum of the meters `vectors` at `point` in copies of `deck` whose meters hold up to a millivolt."""
        sums = []
        for copy in range(1, self.COPIES + 1):
            places = itertools.count(1)
            moved = Deck(deck.model, [re.sub(r" DC 0$", f" DC {self.STEP * (copy * next(places) % 11):g}", line) if line.startswith("vsense") else line for line in deck.lines])
            answer = case.run(moved)
            if len(answer.scale()):
                sums.append(float(numpy.interp(point, answer.scale(), sum(answer.vector(vector) for vector in vectors)) if case.kind == ".tran"
                                  else sum(answer.vector(vector) for vector in vectors)[numpy.abs(answer.scale() - point).argmin()]))
        return sums

    @staticmethod
    def instances(names, name, inside, sensors):
        """The vectors of the meters of each placement of a device: one at the top, one per instance path in a subcircuit."""
        if not inside:
            return [(name, [f"i({sensor})" for sensor, _, _ in sensors])] if f"i({sensors[0][0]})" in names else []
        first = sensors[0][0]
        paths = [found[1] for vector in names if (found := re.fullmatch(rf"i\(v\.(.+)\.{re.escape(first)}\)", vector))]
        return [(f"{path}.{name}", [f"i(v.{path}.{sensor})" for sensor, _, _ in sensors]) for path in paths]


class PolarityCheck:
    """The deck against its mirror of the other polarity."""

    NAME = "polarity"

    def judge(self, case):
        """The verdict on `case`."""
        mirror = case.run(case.deck.mirrored())
        times, mirror_times = case.answer.scale(), mirror.scale()
        if not len(mirror_times) or (case.kind == ".tran" and mirror_times[-1] < times[-1] * (1 - 1e-9)) or (case.kind != ".tran" and len(times) != len(mirror_times)):
            return Verdict("fail", math.inf, "the mirror does not solve")
        heat = {f"v({node.lower()})" for node in case.deck.temperature_nodes()}
        worst, where = 0.0, ""
        for name, contract in case.quantities:
            own, other = case.answer.vector(name), mirror.vector(name)
            if name.startswith("@"):  # a reported value has the frame of the model or of the circuit, by name
                own, other = numpy.abs(own), numpy.abs(other)
            elif case.kind in (".op", ".dc", ".tran") and name.lower() not in heat:
                other = -other
            if case.kind == ".tran":
                other = numpy.interp(times, mirror_times, other)
            excess = case.contract.excess(contract, own, other)
            if not excess.max() <= worst:
                at = int(excess.argmax())
                worst, where = float(excess.max()), f"{name} {own[at]:.6g} against {other[at]:.6g} at {times[at]:g}"
        return Verdict("pass" if worst <= 1.0 else "fail", worst, where)


class HeatingCheck:
    """The temperature rise over the dissipated power, over a sweep and in both polarities."""

    NAME = "heating"

    def judge(self, case):
        """The verdict on `case`."""
        if case.kind == ".tran":
            return Verdict("n/a", note="a transient: the thermal capacitance keeps the rise from the power")
        deck, devices = case.at_a_point(case.deck).with_sensors()
        if len(devices) != 1 or devices[0][1]:
            return Verdict("n/a", note="more than one device: the deck compares a circuit, not a temperature")
        own = self.ratios(case, deck, devices[0])
        if isinstance(own, str):
            return Verdict("n/a", note=own)
        # a sweep holds its own constant; one point has only its mirror to be held against
        mirror = self.ratios(case, case.at_a_point(case.deck.mirrored()).with_sensors()[0], devices[0])
        ratios = own if len(own) > 2 or isinstance(mirror, str) else numpy.concatenate([own, mirror])
        relative, _ = case.contract.bounds["DC_CURRENT"]
        middle = float(numpy.median(ratios))
        excess = numpy.abs(ratios - middle) / (relative * numpy.maximum(numpy.abs(ratios), abs(middle)))
        other = mirror if isinstance(mirror, str) else f"{mirror.min():.6g} to {mirror.max():.6g}"
        return Verdict("pass" if excess.max() <= 1.0 else "fail", float(excess.max()), f"{own.min():.6g} to {own.max():.6g} K/W, the mirror {other}")

    def ratios(self, case, deck, device):
        """The temperature rise over the power at every point with a rise the contract sees, or why there is none."""
        rise, power = self.reading(case, deck, device)
        if rise is None:
            return "the device has no temperature node"
        relative, absolute = case.contract.bounds["DC_VOLTAGE"]
        hot = numpy.abs(rise) > absolute / relative
        return numpy.abs(rise[hot]) / power[hot] if hot.any() else f"no self-heating: the largest rise is {numpy.abs(rise).max():.3g} K"

    @staticmethod
    def reading(case, deck, device):
        """The temperature rise and the drain power of the one device of a deck with meters."""
        name, _, sensors = device
        # where the series resistances heat nothing, the potentials are those behind them, if the device has such nodes
        nodes = {role: node.lower() for _, node, role in sensors}
        inner = {"d": f"{name}#drain", "s": f"{name}#source"}
        heat = [node.lower() for node in deck.temperature_nodes()] + [f"{name}#temp", f"{name}#tnode", f"{name}#tout"]
        drain = next(sensor for sensor, _, role in sensors if role == "d")
        places = nodes if deck.model.outer_power else inner
        answer = case.ngspice.run(deck, saved=" ".join([f"v({node})" for node in (nodes["d"], nodes["s"]) if node != "0"] + list(inner.values()) + heat + [f"i({drain})"]))
        rise = next((vector for node in heat if (vector := answer.vector(node)) is not None), None)
        if rise is None:
            return None, None
        potential = {role: next((vector for node in (places[role], nodes[role]) if (vector := answer.vector(node)) is not None), 0.0) for role in "ds"}
        return rise, numpy.abs(answer.vector(f"i({drain})") * (potential["d"] - potential["s"]))


class Audit:
    """The checks over the cases of the matrices, and the report."""

    CHECKS = (TransientCheck(), SolutionCheck(), ConservationCheck(), PolarityCheck(), HeatingCheck())
    STATUSES = ("pass", "explained", "fail", "n/a")

    def __init__(self, matrices, prefix, checks, margin):
        self.matrices, self.prefix, self.margin = matrices, prefix, margin
        self.checks = [check for check in self.CHECKS if not checks or check.NAME in checks]
        self.contract = Contract(CONTRACT.read_text())
        self.totals = {}
        self.used = set()

    @staticmethod
    def on_disk():
        """The matrices of the SOI and HiSIM families."""
        return [f"{family}/{matrix.name}" for family in ("soi", "hisim") for matrix in sorted((MATRICES / family).iterdir()) if matrix.is_dir()]

    @staticmethod
    def cases(matrix):
        """The cases of a matrix with their cells."""
        found = {}
        for cell in tomllib.loads((MATRICES / matrix / "matrix.toml").read_text())["cell"]:
            if "case" in cell:
                found.setdefault(cell["case"], []).append(cell)
        return found

    def judge(self, matrix, name, cells, ngspice):
        """The verdict of every check on one case."""
        case = Case(matrix, name, cells, ngspice, self.contract)
        verdicts = []
        for check in self.checks:
            verdict = check.judge(case)
            row = next((row for row in EXPLANATIONS if row.covers(check.NAME, matrix, name, verdict.excess)), None) if verdict.status == "fail" else None
            left = check.judge(Case(matrix, name, cells, ngspice, self.contract, row.without, row.options)) if row and (row.without or row.options) else None
            if left and left.status == "fail":
                verdict = Verdict("fail", verdict.excess, f"{verdict.note}; not only {row.cause}: without it {left.excess:.3g} bounds, {left.note}")
            elif row:
                self.used.add(row)
                verdict = Verdict("explained", verdict.excess, f"{verdict.note}; {row.cause}")
            verdicts.append((check.NAME, verdict))
        return matrix, name, verdicts

    def run(self):
        """Runs the audit; the number of failures."""
        with tempfile.TemporaryDirectory(prefix="golden-audit-") as directory, ThreadPoolExecutor(PARALLEL) as pool:
            ngspice = Ngspice(directory)
            work = [(matrix, name, cells) for matrix in self.matrices for name, cells in self.cases(matrix).items() if name.startswith(self.prefix)]
            for matrix, name, verdicts in pool.map(lambda item: self.judge(*item, ngspice), work):
                for check, verdict in verdicts:
                    counts = self.totals.setdefault((matrix, check), dict.fromkeys(self.STATUSES, 0))
                    counts[verdict.status] += 1
                    if verdict.status != "pass" or verdict.excess > self.margin:
                        print(f"{verdict.status:9} {check:12} {matrix}/{name}: {f'{verdict.excess:.3g} bounds; ' if verdict.excess else ''}{verdict.note}", flush=True)
        return self.report()

    def report(self):
        """The totals per matrix and check, and the rows of `EXPLANATIONS` no deck needed, among those whose matrices all ran."""
        print(f"\n{'matrix':28} {'check':13}" + "".join(f"{status:>10}" for status in self.STATUSES))
        for (matrix, check), counts in self.totals.items():
            print(f"{matrix:28} {check:13}" + "".join(f"{counts[status]:10}" for status in self.STATUSES))
        names = {check.NAME for check in self.checks}
        idle = [row for row in EXPLANATIONS if row not in self.used and row.check in names and {name for name in self.on_disk() if re.fullmatch(row.matrix, name)} <= set(self.matrices)] if not self.prefix else []
        for row in idle:
            print(f"explains nothing: {row.check} {row.matrix} {row.case}")
        return sum(counts["fail"] for counts in self.totals.values()) + len(idle)


class CommandLine:
    """The arguments of the tool."""

    @staticmethod
    def parse():
        """The matrices, the case prefix, the checks and the margin."""
        parser = argparse.ArgumentParser(description="Audits the ngspice goldens of the SOI and HiSIM matrices.")
        parser.add_argument("matrices", nargs="*", default=["soi", "hisim"])
        parser.add_argument("--case", default="")
        parser.add_argument("--check", action="append", choices=[check.NAME for check in Audit.CHECKS])
        parser.add_argument("--margins", type=float, default=math.inf)
        given = parser.parse_args()
        matrices = [f"{family.name}/{matrix.name}" for name in given.matrices for family in [MATRICES / name.split("/")[0]]
                    for matrix in sorted(family.iterdir()) if name in (family.name, f"{family.name}/{matrix.name}")]
        return Audit(matrices, given.case, given.check, given.margins)


if __name__ == "__main__":
    sys.exit(1 if CommandLine.parse().run() else 0)
