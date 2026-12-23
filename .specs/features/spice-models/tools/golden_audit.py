#!/usr/bin/env python3
"""Audits the ngspice goldens of the device matrices: each `.cir` of a matrix is run again in a form whose answer is
known without the library, so a deck whose golden a right module would not reproduce is found before the build.

    python3 -I tools/golden_audit.py                       # every matrix on disk the tool has a model for
    python3 -I tools/golden_audit.py soi/soi3 hisim        # the matrices named, or all of a family
    python3 -I tools/golden_audit.py soi/soi3 --case ac_   # the cases whose name begins with a match
    python3 -I tools/golden_audit.py --margins 0.5         # lists also the decks past half of a bound

Ten checks, one verdict each per deck:

- `transient`     the compared voltages against a run whose largest step is ten times finer than the deck's and the twin's cap (a
                  tenth of the print step, `TransientComparison::options`), at the print points, under the cell's contract
                  (design 6.1): a golden a finer step moves is a property of ngspice's step, not of the model;
- `solution`      the compared quantities of the other decks against a run at tighter Newton tolerances, and those of a transient
                  against a run at tighter tolerances than its deck states, from an operating point Newton's own iterations solve;
- `sweep`         every point of a `.dc` sweep against an operating point solved at that bias alone (specification 14.15.5);
- `conservation`  the terminal currents of each device, read by 0 V sources put in series with every electrical terminal, sum
                  to zero within the absolute floor of `DC_CURRENT` and its relative bound of the smallest of them; the operating
                  point of an `.ac` or `.noise` deck is run as `.op`. A sum above it is measured where the cell compares: a
                  rounding of the matrix by the same circuit with its ground at a node where the rounding is gone (of a transient, by a
                  run of other steps), a lost current by a source of its size at each terminal;
- `polarity`      the deck against its own mirror (the other polarity, every source, sweep and signed param with its sign turned, the
                  params whose default differs by polarity written out): the currents and voltages turn sign, the small-signal
                  voltages and the noise stay. It does not compare a matrix's nmos and pmos decks with each other: their cards differ;
- `heating`       the temperature rise over the power that heats is one constant over a sweep, and the same in the mirror;
- `magnitude`     no source carries more current than a device of these sizes can;
- `instances`     a deck of several devices against one with a card of its own for each, and against each device alone where sources hold it;
- `digit`         the values of the sources moved by some 1e-14 of themselves: a golden that moves by half a bound holds ngspice's arithmetic;
- `fallback`      an operating point ngspice reached by source stepping, as its log says, against one reached without.

An eleventh runs only when it is named, `--check params`: each param a cell names in its condition, taken off the deck, has to move what the
cell compares by its contract. A param that rests on purpose has a row of `AT_REST`, or stands in the list `at rest here (…)` that ends the condition: the
deck then has to be the same without it, and another cell of the family has to hold it.

The verdicts: `pass`; `n/a`, with the reason; `fail`; `small`, a deviation measured to move every compared quantity by less than its contract, the
size printed (half of it, `Contract.ROOM`, where the golden itself is off, so the twin keeps room; the same half holds for a transient's steps); `model`, a property of the model of which neither side is wrong and which the
library restates; `mirror`, a defect of ngspice in a device of the mirror's polarity and not of the deck's, the wrong side named; `unseen`,
a defect of the deck's own device that reaches nothing the cell compares. The last three need a row of `EXPLANATIONS`, which names the C line,
the wrong side, the largest deviation it covers and the params that switch the cause off: the deck is run without it and the check has to
pass, so the row hides no second cause. A row that explains no deck is an error, so the table cannot outlive its cause. The bounds are read from
`crates/piperine-parity/src/contract.rs`: no tolerance is written here. ngspice is `NGSPICE` or the one on `PATH`; three runs
at a time, each under `nice` and a time limit of `TIME_LIMIT` seconds. Exits 1 when a deck fails.
"""
import argparse
import collections
import dataclasses
import functools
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

ROOT = Path(os.environ.get("AUDIT_ROOT") or Path(__file__).resolve().parents[4])
MATRICES = ROOT / "crates/piperine-parity/tests/spice"
CONTRACT = ROOT / "crates/piperine-parity/src/contract.rs"
TIME_LIMIT = 300
PARALLEL = int(os.environ.get("AUDIT_PARALLEL") or 3)


class Contract:
    """The bounds of `contract.rs`, read from its text: `|a - b| <= abstol + reltol max(|a|, |b|)`."""

    ROOM = 0.5  # bounds: a golden off by more than half of the contract leaves the twin no room of its own

    def __init__(self, text):
        found = re.findall(r"pub const (\w+): Self = Self \{\s*reltol: ([\d.e-]+),\s*abstol: ([\d.e-]+)", text)
        self.bounds = {name: (float(relative), float(absolute)) for name, relative, absolute in found}

    def excess(self, name, wanted, actual):
        """The difference over the bound at each point: above 1 the contract tells the two apart. A small-signal value is held as the
        walker holds it: its magnitude under the cell's contract, and its phase under `AC_PHASE` where the magnitude clears the floor."""
        if numpy.iscomplexobj(wanted) or numpy.iscomplexobj(actual):
            turn = numpy.abs(numpy.angle(wanted * numpy.conj(actual))) / self.bounds["AC_PHASE"][1]
            return numpy.maximum(self.excess(name, numpy.abs(wanted), numpy.abs(actual)), numpy.where(numpy.abs(wanted) > self.bounds["AC_MAGNITUDE"][1], turn, 0.0))
        relative, absolute = self.bounds[name]
        return numpy.abs(wanted - actual) / (absolute + relative * numpy.maximum(numpy.abs(wanted), numpy.abs(actual)))


@dataclasses.dataclass(frozen=True)
class Model:
    """What the audit needs of an ngspice model: the roles of the nodes of a device line (`T` the temperature node, `-` a node the
    model never reads, `=` a word that is no node), the params that carry the sign of the polarity, and the params whose default differs by polarity (nmos, pmos).
    `dopings` are the defaults of nch and nsub of a model whose back flat band and substrate threshold take the sign of the
    polarity where the other voltages of the frame do not: `Substrate` writes the params that turn them. `outer_power` says the power is that between the terminals, the series
    resistances included, and not that behind them."""

    nodes: str
    signed: tuple = ()
    defaults: dict = dataclasses.field(default_factory=dict)
    signed_instance: tuple = ()
    dopings: tuple = ()
    outer_power: bool = False
    # the letter of the device lines; `carded` when they name a `.model`; `delays` for a line, whose terminal currents
    # add up to zero only at rest; `all_power` when every terminal's power heats the device; `one_polarity` why it has no mirror;
    # `absolute` when the temperature node holds the temperature in degrees Celsius and not the rise;
    # `gap` when the threshold moves with the silicon gap by one sign in both polarities: `GateGap` writes the threshold that turns it
    letter: str = "m"
    carded: bool = True
    delays: bool = False
    # s: the least step the model tells from none; txl and cpl keep their time in whole picoseconds (txlload.c 55-58, cplload.c 64-67)
    least_step: float = 0.0
    all_power: bool = False
    one_polarity: str = ""
    absolute: bool = False
    gap: bool = False
    # a model with a temperature node of its own and no terminal for it
    heats: bool = False
    # params left out of the deck and of its mirror, since ngspice solves no device of the other polarity with them
    unmirrored: tuple = ()
    # A: what no device of the matrix can carry
    largest: float = 10.0


BINNED_THRESHOLD = ("vth0", "vtho", "lvth0", "wvth0", "pvth0")
# b3soi*ld.c compares the back-gate voltage of the circuit's frame with vsdfb and vsdth; nsub above 0 is a substrate doped as the
# body, in both polarities
SUBSTRATE = ("vsdfb", "lvsdfb", "wvsdfb", "pvsdfb", "vsdth", "lvsdth", "wvsdth", "pvsdth")
# b3soi*set.c, the same lines in the three
B3SOI = dict(signed=BINNED_THRESHOLD + SUBSTRATE, defaults={"u0": (0.067, 0.025), "noia": (1e20, 9.9e18), "noib": (5e4, 2.4e3), "noic": (-1.4e-12, 1.4e-12)}, dopings=(1.7e17, 6e16))
HISIM_HV_NODES = "dgsbXT"
KINDS = {"nmos": "pmos", "nsoi": "psoi", "npn": "pnp", "njf": "pjf", "nmf": "pmf", "nhfet": "phfet"}
KINDS |= {second: first for first, second in KINDS.items()}
# b4temp.c 1760-1796: the shifts of the threshold by stress and by the well's edge are added to the signed vth0
BSIM4_THRESHOLD = ("kvth0", "kvth0we", "lkvth0we", "wkvth0we", "pkvth0we")
BSIM4_TUNNEL = {"u0": (0.067, 0.025), "aigc": (1.36e-2, 9.80e-3), "bigc": (1.71e-3, 7.59e-4), "cigc": (0.075, 0.03), "noia": (6.25e41, 6.188e40), "noib": (3.125e26, 1.5e25)}
MODELS = {
    # b4soiset.c 105, 297, 313, 336, 344, 738-748, 1906-1916
    "bsim4_soi": Model("dgsepbT", BINNED_THRESHOLD + SUBSTRATE + ("vddeot", "kvth0"), {
        "u0": (0.067, 0.025), "vddeot": (1.5, -1.5), "eu": (1.67, 1.0), "ucs": (1.67, 1.0),
        "aigc": (0.43, 0.31), "bigc": (0.054, 0.024), "cigc": (0.075, 0.03), "aigsd": (0.43, 0.31), "bigsd": (0.054, 0.024), "cigsd": (0.075, 0.03),
        "noia": (6.25e41, 6.188e40), "noib": (3.125e26, 1.5e25),
    }, ("delvto",), (1.7e17, 6e16)),
    "bsim3_soi_pd": Model("dgsebTp", **B3SOI),
    "bsim3_soi_fd": Model("dgsep--", heats=True, **B3SOI),
    "bsim3_soi_dd": Model("dgsep--", heats=True, **B3SOI),
    # soi3temp.c 151-285: the flat bands and the threshold carry the sign, and the fixed charge is one of its own sign in both polarities
    "soi3": Model("dgsebT", ("vto", "vt0", "vfbf", "vfbb", "vtex", "nqff", "nqfb"), outer_power=True),
    # diosoc and its kin: a device of one polarity
    "diode": Model("acT", letter="d", all_power=True, one_polarity="a diode has one polarity"),
    "uniform_rc": Model("abc", letter="u", one_polarity="a distributed line has one polarity"),
    "resistor": Model("ab", letter="r", carded=False, one_polarity="a passive has one polarity"),
    "capacitor": Model("ab", letter="c", carded=False, one_polarity="a passive has one polarity"),
    "inductor": Model("ab", letter="l", carded=False, one_polarity="a passive has one polarity"),
    # decks of sources and of circuits of several devices: no device under test
    "circuit": Model("", letter="!", carded=False, one_polarity="a circuit of sources and passives has one polarity"),
    "behavioral": Model("ab", letter="b", carded=False, one_polarity="a behavioral source, whose expression has no mirror"),
    "switch_voltage": Model("abcd", letter="s", one_polarity="a switch closes on one sign of its control"),
    "switch_current": Model("ab=", letter="w", one_polarity="a switch closes on one sign of its control"),
    "lossless": Model("abcd", letter="t", carded=False, delays=True, one_polarity="a line has one polarity"),
    "lossy": Model("abcd", letter="o", delays=True, one_polarity="a line has one polarity"),
    "single_lossy": Model("abcd", letter="y", delays=True, least_step=1e-12, one_polarity="a line has one polarity"),
    "coupled": Model("a" * 18, letter="p", delays=True, least_step=1e-12, one_polarity="a line has one polarity"),
    # bjtsetup.c 42: a lateral pnp
    "bipolar": Model("cbes", (), {"subs": (1, -1)}, letter="q"),
    "vbic": Model("cbesT", letter="q", all_power=True, unmirrored=("td",)),  # ledger VBIC-2
    "hicum2": Model("cbesT", letter="q", all_power=True, one_polarity="ngspice solves no pnp: it turns the junction voltages twice (ledger HICUM-1)"),
    "jfet": Model("dgs", letter="j"),
    "mesfet": Model("dgs", letter="z"),
    "mesa": Model("dgs", letter="z", one_polarity="mesasetup.c 31: mesa has the n-channel device alone"),
    # hfettemp.c 52, hfet2temp.c 53 and the defaults of hfetsetup.c 37-86, hfet2setup.c 44-101
    "hfet": Model("dgs", ("vto", "vt0"), {"eta": (1.28, 1.4), "mu": (0.4, 0.03), "vs": (1.5e5, 0.8e5)}, letter="z"),
    # mos*temp.c: the threshold and, where nsub makes it, the fixed charge
    "mosfet": Model("dgsb", ("vto", "vt0", "nss", "delvto"), gap=True),
    # vdmosset.c 35: 15 + 5 type
    "vdmos": Model("dgsTT", ("vto", "vth0", "tcvth", "vtotc"), {"kp": (20.0, 10.0)}, all_power=True, absolute=True, largest=200.0),
    "bsim1": Model("dgsb", signed_instance=("vds", "vgs", "vbs")),
    # b3set.c 160, 174, 872-888, the same in v0, v1 and v32
    "bsim3": Model("dgsb", BINNED_THRESHOLD, {"u0": (0.067, 0.025), "noia": (1e20, 9.9e18), "noib": (5e4, 2.4e3), "noic": (-1.4e-12, 1.4e-12)}, ("delvto",)),
    # b4v5set.c 284-396, 1556-1568; b4set.c 224, 354-582, 2178-2190, the same in v6 and v7
    "bsim4_v5": Model("dgsb", BINNED_THRESHOLD + BSIM4_THRESHOLD, {"eu": (1.67, 1.0)} | BSIM4_TUNNEL | {"aigsd": (1.36e-2, 9.80e-3), "bigsd": (1.71e-3, 7.59e-4), "cigsd": (0.075, 0.03)}, ("delvto",)),
    "bsim4": Model("dgsb", BINNED_THRESHOLD + BSIM4_THRESHOLD + ("vddeot",), {"eu": (1.67, 1.0), "ucs": (1.67, 1.0), "vddeot": (1.5, -1.5)} | BSIM4_TUNNEL | {
        "aigs": (1.36e-2, 9.80e-3), "aigd": (1.36e-2, 9.80e-3), "bigs": (1.71e-3, 7.59e-4), "bigd": (1.71e-3, 7.59e-4), "cigs": (0.075, 0.03), "cigd": (0.075, 0.03)}, ("delvto",)),
    # hsm2set.c 269, 295, 481; hsm2eval.c 1164
    "hisim2": Model("dgsb-", ("vgsmin",), {"mueph1": (25.0e3, 9.0e3), "bb": (2.0, 1.0), "vgsmin": (-5.0, 5.0)}),
    # hsmhvset.c 203, 227; hsmhv2set.c 295, 319, 637; hsmhvld.c 1385-1407: with powrat 1, the default, the power is that of vdse
    "hisim_hv1": Model(HISIM_HV_NODES, (), {"mueph1": (25.0e3, 9.0e3), "bb": (2.0, 1.0)}, outer_power=True),
    "hisim_hv2": Model(HISIM_HV_NODES, ("vgsmin",), {"mueph1": (20.0e3, 9.0e3), "bb": (2.0, 1.0), "vgsmin": (-100.0, 100.0)}, outer_power=True),
}
# the matrices that share a model, or hold decks of more than one: the model is then the one whose device lines the deck has, or that
# of the version its card writes
SHARED = {"linear": ("circuit",), "independent": ("circuit",), "statistics": ("circuit",), "waveform": ("circuit",), "analyses": ("circuit",), "divider": ("circuit",), "coupled": ("coupled",),
          "currents": ("diode", "bipolar"), "diodes": ("diode",), "characteristics": ("bipolar",), "charges": ("bipolar",), "jfet2": ("jfet",), "hfet1": ("hfet",), "hfet2": ("hfet",),
          "gate_charging": ("mosfet",), "mos1": ("mosfet",), "mos2": ("mosfet",), "mos3": ("mosfet",), "mos6": ("mosfet",), "mos9": ("mosfet",), "switches": ("switch_voltage", "switch_current"),
          "bsim2": ("bsim1",), "bsim3_v0": ("bsim3",), "bsim3_v1": ("bsim3",), "bsim3_v32": ("bsim3",), "bsim4_v6": ("bsim4",), "bsim4_v7": ("bsim4",)}


class Family:
    """Which model a deck of a matrix is about."""

    @staticmethod
    def name(matrix):
        """The matrix without its directory and without the mark of the smoke matrices."""
        return matrix.split("/")[1].removeprefix("smoke_")

    @staticmethod
    def known(matrix):
        """Whether the audit has a model for the matrix."""
        return Family.name(matrix) in MODELS | SHARED or matrix == "bsim/smoke"

    @staticmethod
    def model(matrix, path):
        """The model of the deck at `path`."""
        name, text = Family.name(matrix), path.read_text()
        if matrix == "bsim/smoke":
            return MODELS["bsim4_v5" if re.search(r"(?i)version=4\.5", text) else "bsim4"]
        choices = [MODELS[choice] for choice in SHARED.get(name, (name,))]
        return next((choice for choice in choices if re.search(rf"(?im)^{choice.letter}", text)), choices[0])


@dataclasses.dataclass(frozen=True)
class Explanation:
    """A deviation the C explains: the check, the matrix and case patterns, the largest excess it covers, the cause, and the card
    params that switch the cause off. The tool runs the deck with those params too: the check then has to pass, so a second
    cause cannot hide behind the row (`options` are ngspice options that do the same). A row with neither is a cause no param switches, held by its limit alone.

    `wrong` says whom the cause makes wrong. `""` is nobody: a property of the model that the library restates, `where` its lines.
    `"p"` or `"n"` is a defect of ngspice in the devices of that polarity, `"both"` in all: the row then covers a deck of the other
    polarity alone, whose mirror is the wrong side; a deck of a wrong device fails, unless what the cell compares is measured to stay under its contract."""

    check: str
    matrix: str
    case: str
    limit: float
    cause: str
    without: tuple = ()
    options: str = ""
    wrong: str = ""
    where: str = ""

    def covers(self, check, matrix, case, excess):
        """Whether this row explains the deviation `excess` of the case."""
        return check == self.check and re.fullmatch(self.matrix, matrix) and re.fullmatch(self.case, case) and excess <= self.limit

    def is_of_the_deck(self, deck):
        """Whether the row is a defect that a device of the deck itself has."""
        return self.wrong == "both" or bool(self.wrong) and self.wrong in deck.polarities()


EXPLANATIONS = [
    Explanation("heating", "hisim/hisim_hv[12]", "[np]mos_(self_heating_(params|power)_room|binned_self_heating|qa_dcsw_she).*", 960.0,
                "powrat splits the power between vds and vdse, by a share that moves with the temperature (hsmhvld.c 1387-1402, hsmhv2ld.c 1532-1547)",
                (("powrat", 1), ("lpowrat", 0), ("wpowrat", 0), ("ppowrat", 0), ("prattemp1", 0), ("prattemp2", 0))),
    Explanation("heating", "hisim/hisim_hv[12]", "[np]mos_self_heating_(params|power)_hot", 960.0,
                "the rise ends at shemax, whose smooth clamp takes from the power (hsmhvld.c 1416-1419, hsmhv2ld.c 1560-1562), and powrat splits the power",
                (("shemax", 1e9), ("powrat", 1), ("lpowrat", 0), ("wpowrat", 0), ("ppowrat", 0), ("prattemp1", 0), ("prattemp2", 0))),
    Explanation("sweep", "hisim/hisim2", "[np]mos_reported_charges_sweep", 1001.0, "ngspice evaluates the reported charges at an operating point and reports 0 in a sweep, which is what the cell asks",
                where="hisim2.msl, the charges under is_operating_point()"),
    Explanation("polarity", "mosfet/mos[12369]", ".*aluminium.*", 1001.0, "tpg 0 is an aluminium gate in both polarities, its work function the 3.2 V of mos*temp.c", (("tpg", 1),)),
    Explanation("polarity", "mesfet/hfet2", ".*", 900.0, "vt1 and vt2 default to the vto of the card, before its sign: a p-channel device has another capacitance (hfet2temp.c 36-39)", (("vt1", 0.7), ("vt2", 0.2))),
    Explanation("heating", "soi/soi3", "reverse_body|self_heating_junctions|(turned_)?parasitic_bipolar", 1000.0, "the drain current holds those of the junctions, the bipolar and the impact ionisation, and the power is the channel's (soi3load.c)",
                (("js", 0), ("js1", 0), ("betabjt", 0), ("alpha0", 0))),
    Explanation("heating", "soi/soi3", "geometry_short_narrow", 3.0, "gmin across the junctions carries some 1e-12 A of a drain current of 1e-9 A, and heats nothing",
                options="gmin=1e-16"),
    Explanation("heating", "hisim/hisim_hv[12]", "nmos_qa_dcsw_nf_rth0w_t27", 3.5, "the rise nears shemax, whose smooth clamp takes from the power (hsmhvld.c 1416-1419, hsmhv2ld.c 1560-1562)", (("shemax", 1e5),)),
    Explanation("polarity", "soi/soi3", "threshold_tpg0", 1001.0, "tpg 0 is an aluminium gate in both polarities, its work function the 3.2 eV of soi3temp.c 156", (("tpg", 1),)),
    Explanation("polarity", "soi/soi3", "reported_flat_bands_doping", 700.0, "the back work function is that of a p substrate in both polarities (soi3temp.c 176)", (("vfbb", -0.5),)),
    Explanation("polarity", "soi/(smoke_)?bsim3_soi_(pd|fd|dd)", ".*self_heating.*|full_card_(ac|noise|output|transfer)|instance_parameters", 400.0,
                "the thermal terms of the load carry no polarity, so a p-channel device solves another circuit (ledger B3SOIFD-5, B3SOIDD-4, B3SOIPD-6)", (("shmod", 0),), wrong="p"),
    Explanation("heating", "soi/(smoke_)?bsim3_soi_(fd|dd)", ".*self_heating.*|full_card_(noise|output|transfer)|instance_parameters", 100.0,
                "the thermal terms of the load carry no polarity, so the current of a p-channel device is not the one that heats it (ledger B3SOIFD-5, B3SOIDD-4)", (("shmod", 0),), wrong="p"),
    Explanation("polarity", "soi/bsim4_soi", "nmos_transient_self_heating", 400.0, "the charge terms of the temperature lack the polarity (ledger B4SOI-6)", (("shmod", 0),), wrong="p"),
    Explanation("polarity", "bipolar/vbic", "(smoke_)?self_heating_.*|noise_self_heating", math.inf, "the thermal row of the load carries no polarity, so a pnp solves another circuit or none (ledger VBIC-3)", (("rth", 0),), wrong="p"),
    Explanation("heating", "bipolar/hicum2", ".*self_heating.*|qa_npn_(cornoise|full_s).*", 230.0, "flsh 1 heats by the transfer current and the avalanche alone, flsh 2 lacks the recombination current of tbhrec, and alrth and zetarth move rth with the rise (hicumL2.cpp 2114-2134)",
                (("flsh", 2), ("alrth", 0), ("zetarth", 0), ("tbhrec", 0))),
    Explanation("polarity", "bsim/bsim4(_v[567])?", "(?!(coverage_)?(mobmod|mtrl|mobility|material)).*", 3000.0, "the tunnelling constants Aechvb and Bechvb are of the carrier (b4temp.c 1372)", (("igcmod", 0), ("igbmod", 0))),
    Explanation("polarity", "bsim/bsim4(_v[567])?", "mobmod_.*|coverage_mobility_.*", 200.0, "vtfbphi1 has a sum of its own per polarity (b4temp.c 1766-1770)", (("mobmod", 0),)),
    Explanation("polarity", "bsim/bsim4(_v[67])?", "mtrl.*|coverage_material.*", 400.0, "the work functions of mtrlmod 1 are measured from the vacuum level (b4temp.c 1441)", (("mtrlmod", 0),)),
    Explanation("conservation", "soi/bsim3_soi_fd", ".*transient.*|initial_conditions|sidewall_.*_alone", 3e8, "the load puts no current in the row of the body: the charge of the body leaves through no terminal (b3soifdld.c 3131-3139)", (("debug", -1),), where="bsim3_soi_fd.msl, the one-node flows of the charges"),
    Explanation("conservation", "soi/bsim3_soi_fd", "coverage_minimum_current_.*", 60.0, "half the least body current is loaded at the drain and half at the source, and none at the body, which has no row (b3soifdld.c 2181, 2193, 3131-3139)",
                tuple((term + name, 0) for name in ("isdif", "isrec") for term in ("", "l", "w", "p")), where="bsim3_soi_fd.msl, the one-node flows of `minimum_isub`"),
    Explanation("polarity", "soi/bsim3_soi_pd", "back_gate_transient_doping", 80.0, "the mirror's nsub, vsdfb and vsdth are those of the base doping, not of its size terms", (("lnsub", 0), ("wnsub", 0), ("pnsub", 0))),
    Explanation("polarity", "soi/bsim3_soi_(fd|dd)|soi/bsim4_soi", "binned_.*|[np]mos_binned_soimod1_full_depletion_params", 42.0,
                "the flat band of the back channel has one sign per polarity (b3soi*temp.c 587, b4soitemp.c 1241); the mirror's nsub undoes that of the base doping, not of its size terms",
                (("lnch", 0), ("wnch", 0), ("pnch", 0), ("lnsub", 0), ("wnsub", 0), ("pnsub", 0))),
    Explanation("polarity", "soi/bsim4_soi", "[np]mos_(binned_)?mobmod4", 155.0, "vtfbphi1 of mobmod 4 has a sum of its own per polarity (b4soitemp.c 2009-2013)", (("mobmod", 1),)),
    Explanation("polarity", "soi/bsim4_soi", "[np]mos_.*gate_(current|body).*", 999.0, "the tunnelling constants agbc2n, bgbc2n and agbc2p, bgbc2p are of the carrier (b4soitemp.c 1340, b4soild.c 5582)", (("igcmod", 0), ("igbmod", 0), ("mtrlmod", 0))),
    Explanation("polarity", "soi/(smoke_)?bsim4_soi", ".*soimod2.*", 45.0, "soimod 2 lowers nch to the doping its film can deplete (b4soiset.c 2192-2205) and the mirror's nsub is that of the nch written", (("nch", 1e17),)),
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


class GateGap:
    """The threshold of the classic MOSFETs over temperature: `.5 (egfet1 - egfet)` is added to it with no polarity (mos*temp.c, `tVbi`), so
    the card of the other polarity is written with the threshold, or the surface charge that makes it, that turns the term."""

    CHARGE, OXIDE = 1.6021918e-19, 3.9 * 8.854214871e-12

    @staticmethod
    def gap(kelvin):
        """`egfet`: the gap of silicon in volts."""
        return 1.16 - 7.02e-4 * kelvin ** 2 / (kelvin + 1108.0)

    @staticmethod
    def shifted(card, params, nominal, kelvin):
        """The params of the mirror before its signed ones turn: the threshold less twice the term."""
        step = GateGap.gap(nominal) - GateGap.gap(kelvin)
        if not step:
            return params
        name = next((name for name in ("vto", "vt0") if name in card), None)
        if not name and "nsub" in card:
            per_volt = GateGap.OXIDE / float(Deck.number(card.get("tox", "1e-7"))) / (1e4 * GateGap.CHARGE)
            return [pair for pair in params if pair[0].lower() != "nss"] + [("nss", repr(Deck.number(card.get("nss", "0")) - step * per_volt))]
        return [pair for pair in params if pair[0].lower() != name] + [(name or "vto", repr(Deck.number(card.get(name, "0")) + step))]


class NoMirror(Exception):
    """Why a deck has no form of the other polarity."""


class Deck:
    """The text of a `.cir` as lines, with the edits a check makes."""

    ANALYSES = (".op", ".dc", ".ac", ".tran", ".noise", ".tf", ".pz", ".sens")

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
            elif line.strip():
                lines.append(line)
        lines = [line if line.startswith("*") else re.sub(r"\s*=\s*", "=", line) for line in lines]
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

    def polarities(self):
        """`n`, `p` or both: the polarities of the devices the deck places."""
        kinds = {line.split()[1].lower(): line.replace("(", " ").split()[2].lower() for line in self.lines if line.lower().startswith(".model")}
        return "".join(sorted({kinds[self.device(line)[2][0].lower()][0] for line in self.lines if self.is_device(line)} & set("np"))) if self.model.carded else ""

    def grounds(self):
        """The nodes a source holds from the ground, each of which could be the ground."""
        return [] if any(line.lower().startswith(".subckt") for line in self.lines) else [line.split()[1] for line in self.lines if line[:1].lower() == "v" and line.split()[2] == "0" and not line.lower().startswith("vsense")]

    def with_ground(self, node):
        """The same circuit with the ground at `node`: the two names change places, but on the elements of a temperature, whose zero is its own."""
        heat, names, lines = {name.lower() for name in self.temperature_nodes()}, {node.lower(): "0", "0": "earth"}, []
        for line in self.lines:
            words = line.split()
            places = [] if line[:1] in ".*+" else range(1, 1 + len(self.device(line)[1])) if self.is_device(line) else (1, 2)
            if not self.is_device(line) and any(words[place].lower() in heat for place in places):
                places = []
            for place in places:
                words[place] = names.get(words[place].lower(), words[place])
            lines.append(" ".join(words))
        return Deck(self.model, lines)

    def multiplier(self):
        """The largest `m` of a device."""
        return max([1.0] + [self.number(word.partition("=")[2]) for line in self.lines if self.is_device(line) for word in line.lower().split() if word.startswith("m=")])

    def is_held(self):
        """Whether a voltage source to ground holds every drain and source: the current of a device moves no bias."""
        held = {"0"} | {line.split()[1].lower() for line in self.lines if line[:1].lower() == "v" and line.split()[2] == "0"}
        return all(node.lower() in held for line in self.lines if self.is_device(line) for node, role in self.device(line)[1] if role in "ds")

    def is_interpolated(self):
        """Whether ngspice is told to give a transient at the print points alone."""
        return any(line.lower().startswith(".options") and "interp" in line.lower().split() for line in self.lines)

    def at_every_step(self):
        """The deck without `interp`: ngspice then gives every step it takes, the waveform itself."""
        kept = [" ".join(word for word in line.split() if word.lower() != "interp") if line.lower().startswith(".options") else line for line in self.lines]
        return Deck(self.model, [line for line in kept if line.lower() != ".options"])

    def cards(self):
        """The `.model` cards: name in lower case, to the dictionary of its params."""
        found = {}
        for line in self.lines:
            if line.lower().startswith(".model"):
                words = line.replace("(", " ").replace(")", " ").split()
                found[words[1].lower()] = {word.partition("=")[0].lower(): word.partition("=")[2] for word in words[3:]}
        return found

    @staticmethod
    def number(text):
        """The value of a SPICE number."""
        scales = {"meg": 1e6, "t": 1e12, "g": 1e9, "k": 1e3, "m": 1e-3, "u": 1e-6, "n": 1e-9, "p": 1e-12, "f": 1e-15}
        found = re.fullmatch(r"([-+]?[\d.]+(?:e[-+]?\d+)?)(meg|[tgkmunpf])?[a-z]*", text.lower())
        return float(found[1]) * scales.get(found[2], 1.0)

    def is_device(self, line):
        """Whether a line places the model under test: a line of its letter that names a card of the deck, if the model has cards."""
        return line[:1].lower() == self.model.letter and (not self.model.carded or any(word.lower() in self.cards() for word in line.split()[2:]))

    def device(self, line):
        """A device line in its parts: name, the nodes with their roles, the words from the model name on."""
        words = line.split()
        if not self.model.carded:
            at = 1 + len(self.model.nodes)
            return words[0], list(zip(words[1:at], self.model.nodes)), words[at:]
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

    def temperature_nodes(self, of=None):
        """The nodes that hold a temperature rise, of the device `of` or of all."""
        return {node for line in self.lines if self.is_device(line) for node, role in self.device(line)[1] if role == "T" and of in (None, line.split()[0].lower())}

    def with_sensors(self):
        """The deck with a 0 V source in series with every electrical terminal of every device, and the devices with the names of
        their sources (as the flat circuit names them, a `*` where a subcircuit's instance goes)."""
        lines, devices, inside = [], [], False
        places = collections.Counter(word.lower() for line in self.lines if line[:1] not in "*." or line.lower().startswith(".subckt") for word in line.split()[1:])
        places["0"] = 2
        for line in self.lines:
            inside = line.lower().startswith(".subckt") or (inside and not line.lower().startswith(".ends"))
            if not self.is_device(line):
                lines.append(line)
                continue
            name, nodes, rest = self.device(line)
            own, words = [], [name]
            for index, (node, role) in enumerate(nodes):
                if role in "T-=" or places[node.lower()] < 2:  # a node of the device's own has no current to meter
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
        return self.option("temp")

    def option(self, name):
        """`temp` or `tnom` of the circuit in kelvin."""
        found = re.search(rf"(?im)^\.options.*\b{name}=(\S+)", "\n".join(self.lines))
        return (self.number(found[1]) if found else 27.0) + 273.15

    def device_temperature(self, card):
        """The temperature in kelvin of the devices that name `card`, which has to be one."""
        found = set()
        for line in self.lines:
            if self.is_device(line) and (rest := self.device(line)[2])[0].lower() == card.lower():
                own = {word.partition("=")[0].lower(): word.partition("=")[2] for word in rest[1:]}
                found.add(Deck.number(own["temp"]) + 273.15 if "temp" in own else self.temperature() + Deck.number(own.get("dtemp", "0")))
        if len(found) > 1:
            raise NoMirror("one card at two temperatures: no one threshold turns the gap of both (mos*temp.c)")
        return found.pop() if found else self.temperature()

    @staticmethod
    def turned(text):
        """A number with its sign turned, in the text's own digits."""
        return "0" if float(re.sub(r"[a-zA-Z]+$", "", text) or 0) == 0 and "e" not in text.lower() else text[1:] if text.startswith("-") else "-" + text.lstrip("+")

    def mirrored(self):
        """The deck of the other polarity: every source, sweep, initial value and signed param with its sign turned."""
        if self.model.one_polarity:
            raise NoMirror(self.model.one_polarity)
        heat = {node.lower() for node in self.temperature_nodes()}
        kept = {line.split()[0].lower() for line in self.lines if line[:1].lower() in "vi" and set(line.lower().split()[1:3]) & heat}
        return Deck(self.model, [self.mirrored_line(line, kept) for line in self.lines])

    def mirrored_line(self, line, kept):
        """One line of the mirror; `kept` names the sources that hold a temperature."""
        lower = line.lower()
        words = line.split()
        if lower.startswith(".model"):
            return self.mirrored_card(line)
        if lower.startswith(".dc"):
            return " ".join(words[:1] + [word if at % 4 == 0 or words[1 + at - at % 4].lower() in kept | {"temp"} else self.turned(word) for at, word in enumerate(words[1:])])
        if lower.startswith((".ic", ".nodeset")):
            heat = {node.lower() for node in self.temperature_nodes()}
            return re.sub(r"(?i)v\((\w+)\)=(\S+)", lambda found: found[0] if found[1].lower() in heat else f"v({found[1]})=" + self.turned(found[2]), line)
        if line[:1].lower() == "b":
            raise NoMirror("a behavioral source, whose expression has no mirror")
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
        line = re.sub(r"(?i)^(\S+ \S+ \S+ )(?=[-+.\d])(\S+)", lambda found: found[1] + self.turned(found[2]), line)
        line = re.sub(r"(?i)\bDC (\S+)", lambda found: "DC " + self.turned(found[1]), line)
        line = re.sub(r"(?i)\b(PULSE|SIN|EXP|SFFM)\s*\(\s*(\S+) (\S+)", lambda found: f"{found[1]}({self.turned(found[2])} {self.turned(found[3])}", line)
        found = re.search(r"(?i)\bPWL\s*\(([^)]*)\)", line)
        if found:
            pairs = found[1].split()
            line = line.replace(found[0], "PWL(" + " ".join(value if at % 2 == 0 else self.turned(value) for at, value in enumerate(pairs)) + ")")
        return line

    def mirrored_card(self, line):
        """A `.model` card: the other type, the signed params turned, the defaults of the deck's polarity written out."""
        words = line.replace("(", " ").replace(")", " ").split()
        kind = words[2].lower()
        negative = kind.startswith("p")
        if kind == "vdmos":
            flags = [word for word in words[3:] if "=" not in word and word.lower() != "pchan"]
            words[3:] = [word for word in words[3:] if "=" in word]
            other, negative = " ".join(["vdmos"] + flags + ([] if "pchan" in line.lower().split() else ["pchan"])), "pchan" in line.lower().split()
        elif kind in KINDS:
            other = KINDS[kind]
        else:
            return line  # the card of a load or a line of the circuit around the device
        params = [word.partition("=")[::2] for word in words[3:]]
        given = {name.lower() for name, _ in params}
        params += [(name, repr(pair[negative])) for name, pair in self.model.defaults.items() if name not in given]
        if self.model.gap:
            card = {name.lower(): value for name, value in params}
            params = GateGap.shifted(card, params, Deck.number(card["tnom"]) + 273.15 if "tnom" in card else self.option("tnom"), self.device_temperature(words[1]))
        if self.model.dopings:
            written = Substrate({name.lower(): value for name, value in params}, self.model.dopings, -1 if negative else 1, self.temperature()).mirror()
            params = [(name, value) for name, value in params if name.lower() not in ("nsub", "asd")] + [(name, repr(value)) for name, value in written.items()]
        return " ".join(words[:2] + [other] + [(f"{name}={self.turned(value) if name.lower() in self.model.signed else value}" if value else name) for name, value in params])


class Answer:
    """The plots of one ngspice run: each a list of vector names and a table of points."""

    # the quantities of a `.tf` cell, by the start of the vector that holds them
    TRANSFER = {"gain": "transfer_function", "output_resistance": "output_impedance_at_"}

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
        if summed := re.fullmatch(r"onoise_sum\((.*)\)", name):  # what the walker compares: the root of the sum of the squares
            return numpy.sqrt(sum(self.vector(part) ** 2 for part in summed[1].split()))
        if source := re.fullmatch(r"onoise_source\((\S+) \S+\)", name):
            return self.vector(source[1])
        if source := re.fullmatch(r"onoise\((\w+)\.(\w+)\)", name):
            return self.vector(f"onoise_{source[1]}_{source[2]}")
        if name in ("poles", "zeros"):
            roots = [table[:, index] for names, table in self.plots for index, held in enumerate(names) if held.strip("v()").startswith(name[:-1] + "(")]
            return numpy.sort_complex(numpy.concatenate(roots)) if roots else None
        if name == "input_resistance":  # `v(vin#input_impedance)`
            return next((table[:, index] for names, table in self.plots for index, held in enumerate(names) if "#input_impedance" in held), None)
        name = name.partition("=")[0]  # a sensitivity: the name in ngspice before that in the twin
        reported = re.match(r"@(\w+)\[(\w+)", name)
        name = f"@{reported[1]}[{reported[2]}]" if reported else self.TRANSFER.get(name, name.lower())
        for names, table in self.plots:
            for spelling in (name, name + "_spectrum", f"v({name})", f"i({name})"):
                found = next((index for index, held in enumerate(names) if held == spelling or (name.endswith("_") and held.strip("vi()").startswith(name))), None)
                if found is not None:
                    return table[:, found]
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

    @staticmethod
    def command(deck):
        """The control block that solves `deck` as the walker does and writes its vectors to `raw`: `.options interp` gives other rows when
        ngspice itself writes the raw file (outitf.c `InterpFileAdd`) than in a plot, which is what the walker reads."""
        words = deck.analysis()
        return [".control", " ".join([words[0][1:]] + words[1:]), "write RAW", ".endc"]

    def run(self, deck, quantities=(), saved="all", limit=TIME_LIMIT):
        """The answer to `deck`: the vectors `saved` names (every node and source, but ngspice leaves the inner drain and source
        nodes out of `all`), and the reported values among `quantities`."""
        text = re.sub(r"(?mi)^\.end$", " ".join([".save", saved, *self.reported(quantities)]) + "\n.end", deck.text())
        if deck.is_interpolated():
            text = "\n".join(line for line in text.split("\n") if line.split()[:1] != deck.analysis()[:1])
            return self.solve(text, self.command(deck), limit)
        return self.solve(text, (), limit)

    @staticmethod
    def reported(quantities):
        """The reported values among `quantities` as `.save` names them."""
        return ["@%s[%s]" % re.match(r"@(\w+)\[(\w+)", name).groups() for name in quantities if name.startswith("@")]

    def points(self, deck, source, values, quantities, limit=TIME_LIMIT):
        """The answer to an operating point at each of `values` of `source`, a plot each."""
        text = "\n".join(line for line in deck.text().split("\n") if line.split()[:1] != deck.analysis()[:1])
        text = re.sub(r"(?mi)^\.end$", " ".join([".save", "all", *self.reported(quantities)]) + "\n.end", text)
        change = "option temp = {}" if source.lower() == "temp" else f"alter {source} = {{}}"
        block = [line for value in values for line in (change.format(repr(float(value))), "op", "write RAW")]
        return self.solve(text, [".control", "set appendwrite", *block, ".endc"], limit)

    def solve(self, text, control, limit):
        """The answer to a deck: ngspice writes the raw file, or the `control` block does."""
        stem = f"deck{next(self.names)}"
        netlist, raw = self.directory / f"{stem}.cir", self.directory / f"{stem}.raw"
        if control:
            text = text.replace("\n.end\n", "\n" + "\n".join(control).replace("RAW", raw.name) + "\n.end\n")
        netlist.write_text(text)
        try:
            done = subprocess.run(["nice", "-n", "19", "timeout", str(limit), self.binary, "-b", *([] if control else ["-r", raw.name]), netlist.name], cwd=self.directory,
                                  capture_output=True, text=True, errors="replace", stdin=subprocess.DEVNULL)
            return Answer.read(raw, done.stdout + done.stderr)
        finally:
            netlist.unlink(missing_ok=True)
            raw.unlink(missing_ok=True)


@dataclasses.dataclass
class Verdict:
    """What a check says of a deck: its status, the largest excess over the bound, and the words of the report. `pass` and `fail` speak for
    themselves; `model` is a property of the model that the library restates; `mirror` a defect of ngspice in the deck's mirror and not in the deck; `small`
    a deviation measured to leave every compared quantity under its contract; `unseen` one of a quantity the cell does not compare."""

    status: str
    excess: float = 0.0
    note: str = ""


class Case:
    """One case of a matrix: its deck, its cells and the answer to the deck as written."""

    def __init__(self, matrix, name, cells, ngspice, contract, without=(), options=""):
        self.matrix, self.name, self.cells = matrix, name, cells
        self.ngspice, self.contract = ngspice, contract
        path = MATRICES / matrix / f"{name}.cir"
        self.deck = Deck.read(Family.model(matrix, path), path).with_params(without).with_options(options)
        self.quantities = [(name, cell["contract"]) for cell in cells for name in cell["quantities"]]
        self.kind = self.deck.analysis()[0].lower()
        self.answer = self.ngspice.run(self.deck, [name for name, _ in self.quantities])

    def run(self, deck, limit=TIME_LIMIT):
        """The answer to `deck`, an edited copy of the case's own, with the case's reported values, at every step of a transient."""
        return self.ngspice.run(deck.at_every_step(), [name for name, _ in self.quantities], limit=limit)

    def covered_by(self, other):
        """Whether the run `other` holds every point of the golden, or its whole time."""
        own, times = self.answer.scale(), other.scale()
        return len(times) > 0 and times[-1] >= own[-1] * (1 - 1e-9) if self.kind == ".tran" else len(times) == len(own)

    def is_random(self):
        """Whether the cell compares the statistics of a random waveform, which another step or another deck draws anew."""
        return any(name.startswith(("statistics(", "spectrum(")) for name, _ in self.quantities)

    def reading(self, answer, name, times=None):
        """The quantity `name` of `answer` as the walker compares it: at `times` for a waveform, the harmonic of the last period for a
        distortion cell, as it is for the others."""
        harmonic = re.fullmatch(r"harmonic\((\d+)\)", name)
        if harmonic:
            return self.harmonic(answer, int(harmonic[1]))
        vector = answer.vector(name)
        return vector if times is None else numpy.interp(times, answer.scale(), vector)

    def harmonic(self, answer, order):
        """The magnitude `HarmonicTable::measure` of harmonics.rs takes: 200 points of the last period."""
        _, fundamental, vector = next(line.split() for line in self.deck.lines if line.lower().startswith(".four"))
        period, times = 1.0 / Deck.number(fundamental), answer.scale()
        samples = numpy.interp(times[-1] - period + period * numpy.arange(200) / 200, times, answer.vector(vector))
        return numpy.array([2.0 * abs(numpy.mean(samples * numpy.exp(-2j * numpy.pi * order * numpy.arange(200) / 200)))])

    @staticmethod
    def place(points, excess):
        """Where the largest of `excess` lies: a point of the sweep, or none for a quantity that has one value."""
        return points[int(excess.argmax())] if len(excess) == len(points) else points[-1]

    def at_a_point(self, deck):
        """`deck` with its operating point alone when its analysis is a small-signal one."""
        return deck.with_analysis(".op") if self.kind in (".ac", ".noise", ".tf", ".pz", ".sens") or (self.kind == ".tran" and deck.model.delays) else deck


class TransientCheck:
    """The golden of a transient against a run at a step ten times finer."""

    NAME = "transient"
    REFINEMENT = 10.0

    def judge(self, case):
        """The verdict on `case`."""
        if case.kind != ".tran":
            return Verdict("n/a", note=f"a {case.kind} deck has no time step")
        fine = self.refined(case.deck)
        stop, finest = (Deck.number(fine.analysis()[place]) for place in (2, 4))
        fine = case.run(fine)
        times, fine_times = case.answer.scale(), fine.scale()
        if not len(times) or times[-1] < stop * (1 - 1e-9):
            return Verdict("fail", math.inf, f"the deck as written ends at {times[-1] if len(times) else 0:g} s and not at {stop:g} s")
        if not len(fine_times) or fine_times[-1] < stop * (1 - 1e-9):
            return Verdict("fail", math.inf, f"the run at a step of {finest:g} s does not end")
        worst, where = 0.0, ""
        for name, contract in case.quantities:
            excess = case.contract.excess(contract, case.reading(case.answer, name), case.reading(fine, name, times))
            if excess.max() > worst:
                worst, where = float(excess.max()), f"{name} at {case.place(times, excess):g} s against a step of {finest:g} s"
        return Verdict("pass" if worst <= Contract.ROOM else "fail", worst, where)

    @classmethod
    def refined(cls, deck):
        """The deck at a step ten times finer than the one it states, or than a tenth of its print step, the twin's."""
        words = deck.analysis()
        uic = words[-1].lower() == "uic"
        numbers = [Deck.number(word) for word in words[1:len(words) - uic]]
        step, stop = numbers[0], numbers[1]
        start = numbers[2] if len(numbers) > 2 else 0.0
        written = numbers[3] if len(numbers) > 3 else min(step, (stop - start) / 50.0)
        finest = max(min(written, step / 10.0) / cls.REFINEMENT, deck.model.least_step)
        return deck.with_analysis(f".tran {step!r} {stop!r} {start!r} {finest!r}" + (" uic" if uic else ""))


class SolutionCheck:
    """The golden against a run that solves each point to tighter tolerances; of a transient, whose tolerances its deck states, against
    a run that starts from an operating point Newton's own iterations solve. ngspice's last resort, the pseudo-transient operating
    point, stops before a floating body has settled, and source stepping leaves gmin from every node to ground (cktop.c 643)."""

    NAME = "solution"
    # ngspice ends some decks only at the looser of these: the first that ends counts. The iteration limits keep Newton's own iterations
    # going at a tight tolerance: at the default 50 of a sweep ngspice falls back to source stepping, which leaves its own error
    POINT_LIMIT = 60  # seconds: past it Newton's iterations or the pseudo-transient go round and end nowhere
    TOLERANCES = tuple(f"reltol={relative} abstol={current} vntol={voltage} itl1=5000 itl2=500"
                       for relative, current, voltage in (("1e-8", "1e-15", "1e-11"), ("1e-6", "1e-15", "1e-9"), ("1e-6", "1e-12", "1e-9"), ("1e-5", "1e-12", "1e-8")))

    def judge(self, case):
        """The verdict on `case`."""
        points = case.answer.scale()
        if case.kind == ".tran":
            return self.judge_start(case, points)
        for tolerances in self.TOLERANCES:
            tight = case.run(case.deck.with_options(tolerances), self.POINT_LIMIT)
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
        # tighter by ten than the deck in every tolerance it states, and from Newton's own iterations: never the deck itself
        own = {name: Deck.number(value) for line in case.deck.lines if line.lower().startswith(".options") for name, _, value in (word.lower().partition("=") for word in line.split()[1:]) if value}
        relative, current, voltage = (own.get(name, default) for name, default in (("reltol", 1e-3), ("abstol", 1e-12), ("vntol", 1e-6)))
        held = own.get("trtol", 7.0)
        tries = [(case.deck, f"reltol={relative / 10:g} abstol={current / 10:g} vntol={voltage / 10:g} itl1=5000 itl4=500"), (case.deck, f"reltol={relative / 10:g} itl1=5000"), (case.deck, f"reltol={relative / 2:g} itl1=5000")]
        tries += [(case.deck, f"trtol={share:g} itl1=5000") for share in (1.0, 0.5) if share < held] + [(TransientCheck.refined(case.deck), "itl1=5000 and steps ten times finer")]
        for deck, options in tries:
            verdict = SolutionCheck.against(case, times, deck, options)
            if verdict:
                break
        else:
            return Verdict("fail", math.inf, "no run from an operating point of Newton's own ends")
        if verdict.status == "fail" and deck is case.deck:
            # its steps are as wide as the deck's and lie elsewhere, so at an edge the line between two of them is off: finer steps decide
            verdict = SolutionCheck.against(case, times, TransientCheck.refined(deck), options + " and steps ten times finer") or verdict
        return verdict

    @staticmethod
    def against(case, times, deck, options):
        """The verdict against a run of `deck` with `options`; none when the run does not end."""
        other = case.run(deck.with_options(options.partition(" and ")[0]))
        if not len(times) or not len(other.scale()) or other.scale()[-1] < times[-1] * (1 - 1e-9):
            return None
        worst, where = 0.0, ""
        for name, contract in case.quantities:
            excess = case.contract.excess(contract, case.reading(case.answer, name), case.reading(other, name, times))
            if excess.max() > worst:
                worst, where = float(excess.max()), f"{name} at {case.place(times, excess):g} s with {options}"
        return Verdict("pass" if worst <= Contract.ROOM else "fail", worst, where)


class SweepCheck:
    """Each point of a `.dc` sweep against an operating point solved at that bias alone: a sweep is a row of operating points (spec 14.15.5),
    and a golden that depends on the points before it is one no twin gives."""

    NAME = "sweep"
    LIMIT = 60  # seconds

    def judge(self, case):
        """The verdict on `case`."""
        if case.kind != ".dc":
            return Verdict("n/a", note=f"a {case.kind} deck has no sweep")
        words, points = case.deck.analysis(), case.answer.scale()
        if len(words) > 5:
            return Verdict("n/a", note="a sweep in a sweep")
        quantities, chosen = [name for name, _ in case.quantities], numpy.arange(len(points))
        answer = case.ngspice.points(case.deck, words[1], points, quantities, self.LIMIT)
        if len(answer.plots) != len(points):  # out of time, or a point without a solution: every tenth says which
            chosen = chosen[::10]
            points = points[chosen]
            answer = case.ngspice.points(case.deck, words[1], points, quantities)
        if len(answer.plots) != len(points):  # a model that does not survive a second analysis in one process: a process for each
            answer = Answer([plot for at in range(len(points)) for plot in case.ngspice.points(case.deck, words[1], points[at:at + 1], quantities).plots], "")
        if len(answer.plots) != len(points):
            return Verdict("fail", math.inf, f"{len(answer.plots)} of the {len(points)} points have an operating point of their own")
        alone = {name: numpy.concatenate([Answer([plot], "").vector(name) for plot in answer.plots]) for name in quantities}
        excess = {name: case.contract.excess(contract, case.answer.vector(name)[chosen], alone[name]) for name, contract in case.quantities}
        # one process keeps a model's inner guess from point to point, and HICUM adds the instance's dt again: those points once more, each in a
        # process of its own
        past = numpy.max(list(excess.values()), axis=0)
        for at in [index for index in numpy.argsort(-past) if past[index] > 1.0]:
            single = case.ngspice.points(case.deck, words[1], points[at:at + 1], quantities)
            for name in quantities if single.plots else ():
                alone[name][at] = single.vector(name)[0]
        worst, where = 0.0, ""
        for name, contract in case.quantities:
            swept = case.answer.vector(name)[chosen]
            excess = case.contract.excess(contract, swept, alone[name])
            if not excess.max() <= worst:
                at = int(excess.argmax())
                worst, where = float(excess.max()), f"{name} {swept[at]:.7g} in the sweep, {alone[name][at]:.7g} alone, at {points[at]:g}; {int((excess > 1).sum())} of {len(points)} points past the bound"
        return Verdict("pass" if worst <= 1.0 else "fail", worst, where)


class MagnitudeCheck:
    """The largest current of the deck: past some amperes per micrometre an exponential has left the device, and the last digit of a
    constant decides the value. Not a tolerance: a limit of what one device can carry, times the devices `m` puts in parallel."""

    NAME = "magnitude"

    def judge(self, case):
        """The verdict on `case`."""
        # the currents of a small-signal run are those of a drive of one volt or one ampere: the bias is what a device carries
        small = case.kind in (".ac", ".noise", ".tf", ".pz", ".sens")
        answer = case.ngspice.run(case.at_a_point(case.deck)) if small else case.answer
        worst, where = 0.0, ""
        for names, table in answer.plots:
            for index, name in enumerate(names):
                if name.startswith("i(") and (largest := float(numpy.abs(table[:, index]).max())) >= worst:
                    worst, where = largest, f"{name} reaches {largest:.3g} A"
        limit = case.deck.model.largest * case.deck.multiplier()
        return Verdict("pass" if worst <= limit else "fail", worst / limit, where)


class ConservationCheck:
    """The terminal currents of each device add up to zero. The matrix solves Kirchhoff's law of the meters to its rounding alone, at any
    tolerance of Newton's method, so a sum is either rounding or a current the model stamps on one row only. The two are told apart by
    moving the meters by tenths of a millivolt: rounding is another number each time, a lost current is nearly the same."""

    NAME = "conservation"
    COPIES = 8
    REGROUND_LIMIT = 20  # seconds: with another ground some decks go round Newton's iterations and end nowhere
    STEP = 1e-4
    # A: 5e-11 at 10 V on the series conductances of HiSIM_HV (1e-17 on the devices at ground), 2e-10 at a step of 3 fs, where the
    # conductance of a charge is largest; a sum past this is a current
    ROUNDING = 1e-9
    SCATTER = 3.0  # rounding to one side is spread evenly from 0: its mean is 1.7 of its deviations
    LOOSE = "reltol=1e-4 abstol=1e-12 vntol=1e-6"

    def judge(self, case):
        """The verdict on `case`."""
        deck, devices = case.at_a_point(case.deck).with_sensors()
        if not any(len(sensors) > 1 for _, _, sensors in devices):
            return Verdict("n/a", note="no device under test with two terminals that carry a current")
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
        # a term that takes a potential from the ground of the deck is gone with the ground at the node it reads, a current the model loses is not
        # rounding is another number at every move of the meters, a lost current nearly the same
        sums = self.moved_sums(case, deck, worst_vectors, point)
        mean, spread = numpy.mean(sums), numpy.std(sums)
        rounding = largest <= self.ROUNDING and len(sums) == self.COPIES and abs(mean) <= bound + self.SCATTER * spread
        kind = f"the rounding of the matrix: with the meters moved by 0.1 mV and more it is {mean:.2g} A on average, spread {spread:.2g} A" if rounding else "a current that leaves through no terminal"
        found = self.regrounded(case, deck, devices, bound) if rounding or case.kind != ".tran" else None
        if not found and rounding and case.kind == ".tran":
            size, touched = self.moved(case, case.run(TransientCheck.refined(case.deck)))
            note = f"{where}; {kind}; it is another number at every step, and a run of other steps, ten times finer, moves what the cell compares by {size:.2g} bounds at most ({touched})"
        elif found:
            size, touched, ground = found
            note = f"{where}; {kind}; with the ground at {ground}, where it is gone, what the cell compares moves by {size:.2g} bounds at most ({touched})"
        else:
            size, touched = self.size(case, devices, largest)
            note = f"{where}; {kind}; put on each terminal in turn it moves what the cell compares by {size:.2g} bounds at most ({touched})"
        # the finer run holds the whole error of the steps as well, so its bound is the contract itself
        return Verdict("small" if size <= Contract.ROOM else "fail", worst, note)

    def regrounded(self, case, deck, devices, bound):
        """How far the compared quantities are from those of the same circuit with its ground named at another terminal, where the rounding of
        the matrix, which follows the potentials, leaves no remainder: the excess, the quantity and the node; nothing where every node leaves one."""
        found = []
        for node in deck.grounds():
            answer = case.run(deck.with_ground(node), self.REGROUND_LIMIT)
            if not len(answer.scale()) or case.kind != ".tran" and len(answer.scale()) != len(case.answer.scale()):
                continue
            sums = [abs(sum(answer.vector(f"i({sensor})") for sensor, _, _ in sensors)).max() for _, inside, sensors in devices if not inside]
            if sums and max(sums) <= bound:
                found.append((*self.moved(case, self.from_earth(answer, node)), node))
        return max(found) if found else None

    @staticmethod
    def from_earth(answer, node):
        """An answer whose ground is at `node`, its potentials taken from the ground of the deck again."""
        names, table = answer.plots[0]
        names, table, earth = list(names), table.copy(), answer.vector("v(earth)")
        for index, name in enumerate(names):
            if name.startswith("v(") and "#" not in name:
                table[:, index] = table[:, index] - earth if index else table[:, index]
        names[names.index("v(earth)")] = f"v({node.lower()})"
        table[:, names.index(f"v({node.lower()})")] = -earth
        return Answer([(names, table)], answer.log)

    def size(self, case, devices, largest):
        """What the remainder does to the compared quantities, in bounds: the deck with a current of its size put into each terminal in turn.
        In a sweep the largest remainder stands for all."""
        worst, touched = 0.0, "nothing"
        for line in range(len(case.deck.lines)):
            if not case.deck.is_device(case.deck.lines[line]):
                continue
            name, nodes, _ = case.deck.device(case.deck.lines[line])
            for node, role in nodes:
                if role in "T-=" or node == "0":
                    continue
                lines = case.deck.lines[:line] + [f"Iremainder 0 {node} DC {largest!r}"] + case.deck.lines[line:]
                answer = case.run(Deck(case.deck.model, lines))
                if len(answer.scale()) == 0:
                    return math.inf, f"no solution with it at {node}"
                excess, quantity = self.moved(case, answer)
                if excess > worst:
                    worst, touched = excess, f"{quantity}, from {role} of {name.lower()}"
        return worst, touched

    @staticmethod
    def moved(case, answer):
        """The largest excess of the compared quantities of `answer` over those of the case, and the quantity."""
        times = case.answer.scale() if case.kind == ".tran" else None
        found = [(float(case.contract.excess(contract, case.reading(case.answer, name), case.reading(answer, name, times)).max()), name) for name, contract in case.quantities]
        return max(found)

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
    OPTIONS = ("", "reltol=1e-5 vntol=1e-8 abstol=1e-13 trtol=7", "reltol=1e-3 vntol=1e-6 abstol=1e-12 trtol=7")  # the deck's own first; a mirror ngspice loses at them is still measured

    def judge(self, case):
        """The verdict on `case`."""
        deck, answer, left = case.deck, case.answer, [name for name in case.deck.model.unmirrored if name in ParamsCheck.given(case.deck)]
        for name in left:
            deck = ParamsCheck.without(deck, name)
        if left:
            answer = case.run(deck)
        try:
            mirrored = deck.mirrored()
        except NoMirror as reason:
            return Verdict("n/a", note=str(reason))
        times = answer.scale()
        for options in self.OPTIONS:
            mirror = case.run(mirrored.with_options(options))
            if self.ends(case, times, mirror.scale()):
                break
        else:
            return Verdict("fail", math.inf, "the mirror does not solve")
        heat = {f"v({node.lower()})" for node in case.deck.temperature_nodes()}
        worst, where = 0.0, ""
        for name, contract in case.quantities:
            own, other = case.reading(answer, name), case.reading(mirror, name, times if case.kind == ".tran" else None)
            if own is None or other is None:
                return Verdict("fail", math.inf, f"the {'deck' if own is None else 'mirror'} gives no {name}")
            if name.startswith("@"):  # a reported value has the frame of the model or of the circuit, by name
                own, other = numpy.abs(own), numpy.abs(other)
            elif case.kind in (".op", ".dc", ".tran") and name.lower() not in heat and not name.startswith("harmonic("):
                other = -other
            excess = case.contract.excess(contract, own, other)
            if not excess.max() <= worst:
                at = int(excess.argmax())
                worst, where = float(excess.max()), f"{name} {own[at]:.6g} against {other[at]:.6g} at {case.place(times, excess):g}"
        return Verdict("pass" if worst <= 1.0 else "fail", worst, where + (f"; the mirror ends only with {options}" if options else "") + (f"; both without {', '.join(left)}" if left else ""))

    @staticmethod
    def ends(case, times, mirror_times):
        """Whether the mirror's run covers the deck's."""
        if case.kind == ".tran":
            return len(mirror_times) > 0 and mirror_times[-1] >= times[-1] * (1 - 1e-9)
        return len(mirror_times) == len(times)


class HeatingCheck:
    """The temperature rise over the dissipated power, over a sweep and in both polarities."""

    NAME = "heating"

    def judge(self, case):
        """The verdict on `case`."""
        if case.kind == ".tran":
            return Verdict("n/a", note="a transient: the thermal capacitance keeps the rise from the power")
        deck, devices = case.at_a_point(case.deck).with_sensors()
        if not deck.temperature_nodes() and "T" not in deck.model.nodes and not deck.model.heats:
            return Verdict("n/a", note="the model has no temperature node")
        if any(inside for _, inside, _ in devices) or len({" ".join(deck.device(line)[2]) for line in deck.lines if deck.is_device(line)}) != 1:
            return Verdict("n/a", note="devices unlike each other: the deck compares a circuit, not a temperature")
        own = self.all_ratios(case, deck, devices)
        if isinstance(own, str):
            return Verdict("n/a", note=own)
        try:
            mirror = self.all_ratios(case, case.at_a_point(case.deck.mirrored()).with_sensors()[0], devices)
        except NoMirror as reason:
            mirror = str(reason)
        ratios = own if isinstance(mirror, str) else numpy.concatenate([own, mirror])
        relative, _ = case.contract.bounds["DC_CURRENT"]
        middle = float(numpy.median(own))
        excess = numpy.abs(ratios - middle) / (relative * numpy.maximum(numpy.abs(ratios), abs(middle)))
        other = mirror if isinstance(mirror, str) else f"{mirror.min():.6g} to {mirror.max():.6g}"
        return Verdict("pass" if excess.max() <= 1.0 else "fail", float(excess.max()), f"{own.min():.6g} to {own.max():.6g} K/W, the mirror {other}")

    def all_ratios(self, case, deck, devices):
        """The ratios of every device, all of one card and one size, or why there is none."""
        found = [self.ratios(case, deck, device) for device in devices]
        held = [ratios for ratios in found if not isinstance(ratios, str)]
        return numpy.concatenate(held) if held else found[0]

    def ratios(self, case, deck, device):
        """The temperature rise over the power at every point with a rise the contract sees, or why there is none."""
        for tolerances in SolutionCheck.TOLERANCES + ("",):  # a contract holds the ratio, so Newton's own error is kept out where ngspice ends
            rise, power = self.reading(case, deck.with_options(tolerances), device)
            if rise is not None and len(rise) == len(case.answer.scale()) or case.kind in (".ac", ".noise") and rise is not None and len(rise):
                break
        if rise is None:
            return "the device has no temperature node"
        relative, absolute = case.contract.bounds["DC_VOLTAGE"]
        hot = numpy.abs(rise) > absolute / relative
        if not len(rise):
            return "the deck does not solve"
        return numpy.abs(rise[hot]) / power[hot] if hot.any() else f"no self-heating: the largest rise is {numpy.abs(rise).max():.3g} K"

    @staticmethod
    def reading(case, deck, device):
        """The temperature rise and the drain power of the one device of a deck with meters."""
        name, _, sensors = device
        if deck.model.all_power:
            return HeatingCheck.whole(case, deck, name, sensors)
        # where the series resistances heat nothing, the potentials are those behind them, if the device has such nodes
        nodes = {role: node.lower() for _, node, role in sensors}
        inner = {"d": f"{name}#drain", "s": f"{name}#source"}
        heat = [node.lower() for node in deck.temperature_nodes(name)] + [f"{name}#temp", f"{name}#tnode", f"{name}#tout"]
        drain = next(sensor for sensor, _, role in sensors if role == "d")
        places = nodes if deck.model.outer_power else inner
        electrical = " ".join([f"v({node})" for node in (nodes["d"], nodes["s"]) if node != "0"] + list(inner.values()) + heat + [f"i({drain})"])
        answer = case.ngspice.run(deck, saved=electrical)
        rise = next((vector for node in heat if (vector := answer.vector(node)) is not None), None)
        if rise is None:  # `v(m1#Temp)`: no `.save` names a node with a capital, and `all` leaves the inner drain and source out
            whole = case.ngspice.run(deck)
            rise = next((vector for node in heat if (vector := whole.vector(node)) is not None), None)
        if rise is None:
            return None, None
        potential = {role: next((vector for node in (places[role], nodes[role]) if (vector := answer.vector(node)) is not None), 0.0) for role in "ds"}
        return rise, numpy.abs(answer.vector(f"i({drain})") * (potential["d"] - potential["s"]))

    @staticmethod
    def whole(case, deck, name, sensors):
        """The temperature rise and the power that enters at every terminal of a device all of whose dissipation heats it."""
        answer = case.ngspice.run(deck, saved="all " + " ".join(f"v({name}#{node})" for node in ("dt", "tj", "temp")))
        heat = [node.lower() for node in deck.temperature_nodes(name)] + [f"{name}#dt", f"{name}#tj", f"{name}#temp", f"{name}#rth"]
        rise = next((vector for node in heat if (vector := answer.vector(node)) is not None), None)
        if rise is None:
            return None, None
        if deck.model.absolute:
            rise = rise - (deck.temperature() - 273.15)
        return rise, abs(sum(answer.vector(f"i({sensor})") * (0.0 if node == "0" else answer.vector(f"v({node.lower()})")) for sensor, node, _ in sensors))


@dataclasses.dataclass(frozen=True)
class AtRest:
    """Params a cell names that move nothing of what it compares, on purpose or by a property of the model: the matrix, case and param patterns, and why."""

    matrix: str
    case: str
    params: str
    cause: str

    def covers(self, matrix, case, name):
        """Whether the row speaks of the param `name` of the case."""
        return bool(re.fullmatch(self.matrix, matrix) and re.fullmatch(self.case, case) and re.fullmatch(self.params, name))


AT_REST = [
    AtRest("bipolar/characteristics", "soa_limits", "rth0", "ngspice only warns of a limit, so the operating point is the one without it, as the condition says"),
    AtRest("diode/currents", "safe_operating_limits", "rth0", "ngspice only warns of a limit, so the operating point is the one without it"),
    AtRest("passive/resistor", "exponential_coefficient", "tc1", "tce replaces it, as the condition says"),
    AtRest("passive/resistor", "safe_operating_area", "bv_max", "a limit the run stays below, as the condition says"),
    AtRest("bipolar/currents", "capacitance_law_outside", "tlevc", "a law ngspice does not have: no charge at an operating point, as the condition says"),
    AtRest("jfet/jfet2", "version", "ver", "ngspice-47 reads it nowhere, as the condition says"),
    AtRest("mesfet/mesfet", "capacitance_pmf", "fc", "ngspice-47 reads it into no current or charge, as the condition says"),
    AtRest("mesfet/mesa", "temperature_nominal", "tvto|rtc1|rtc2", "laws of the difference to the nominal temperature, at that temperature; the cold and hot cells hold them"),
    AtRest("mosfet/mos1", "nmos_fixed", "tox", "tox 0 is no oxide, the same as left out"),
    AtRest("mosfet/mos[139]", "junction_capacitance_given", "cj", "cbd and cbs are given in its place, as the condition says"),
    AtRest("mosfet/mos[139]", "gate_ac_accumulation", "phi", "it says how far below the threshold the gate is, where the capacitance is that of the oxide"),
    AtRest("mosfet/mos[139]", "uic_(mos|ideal_gate)", "ic|rd|rs", "the gate source and the .ic of the drain hold the same voltages: the cell is there for the start beside a gate source, the initial_conditions cells for the values"),
    AtRest("mosfet/mos[1-39]", "noise_nlev(_?4|_minus_?1|_outside)", "kf|af", "unread at that nlev, as the condition says"),
    AtRest("mosfet/mos[39]", "noise_(mos\\d_)?linear", "kf", "0: the deck has no flicker noise, as the condition says"),
    AtRest("mosfet/mos[39]", "channel_ac_zero_drain", "vmax|nfs", "vmax acts at a drain voltage and nfs near the threshold; the condition says they are given, and line900 is what it holds"),
    AtRest("mosfet/mos6", "feedback_nmos", "nvth|ps", "ngspice-47 reads them in no equation, as the condition says"),
    AtRest("mosfet/mos6", "resistances_nmos", "rsh", "rd and rs take precedence over it, as the condition says"),
    AtRest("bipolar/hicum2", "output_hot", "f2vg", "vgb is given at the nominal temperature, and the terms of f2vg cancel in the difference (hicumL2temp.cpp 155-202)"),
    AtRest("bipolar/vbic", "safe_operating_area", "v(be|bc|ce|sub)_max|v(be|bc|sub)fwd", "ngspice only warns of a limit, so the operating point is the one without it, as the condition says"),
    AtRest("bipolar/vbic", "deck_diffamp_op", "td", "an operating point has no delay; the condition says which card may have it"),
    AtRest("bipolar/vbic", "reach_through_sharp", "ajc", "any ajc not above zero is the same sharp law; the smooth one is another cell's"),
    AtRest("bipolar/vbic", "parasitic_gummel", "ibcn", "lowered so that it carries nothing, as the condition says"),
    AtRest("bsim/bsim3(_v[0-9]+)?", "paramchk_on|parameter_check(ing|_replaces)", "a[12]|rdsw", "the check replaces it, by the value of a card without it, as the condition says; the cell without the check holds it"),
    AtRest("bsim/bsim3_v32", "junction_negative_capacitance_v322", "tcj", "this release keeps the capacitance in place whatever tcj is, as the condition says; the cells of the later releases hold the reset"),
    AtRest("bsim/bsim[12]", "initial_conditions", "vds|vgs", "the .ic of the drain and the gate source hold the same voltages: initial_conditions_bulk holds the values"),
    AtRest("bsim/bsim[12]", "gate_ac_accumulation", "vfb", "it says how far below the flat band the gate is, where the capacitance is that of the oxide"),
    AtRest("bsim/bsim2", "gate_ac_partition", "xpart", "a flag no reachable branch reads, as the condition says"),
    AtRest("bsim/bsim4(_v[567])?", "coverage_(stress|proximity).*", "[lwp]?ku0(we)?|tku0|sc[abc]|[lw]lodku0|wlod|kvsat", "ngspice-47 drops the mobility factors of the layout (ledger BSIM4-1), so the deck gives them by its mulu0, which stays when the param is taken off"),
    AtRest("bsim/bsim4_v[567]", "rgeomod_outside", "rsh|dmcg", "the instance rgeomod 3 takes the model's 0, which reads neither; rgeomod 1 would, as the condition says"),
    AtRest("bsim/bsim4(_v[567])?", "coverage_at_rest", ".*", "no equation of an operating point reads them, as the condition says"),
    # what the load, the noise and the size block read of these is no current, charge or density: a flag that prints, a limit ngspice warns of, a value overwritten or read by no line
    AtRest("hisim/.*", ".*", "info|show|coerrrep|[lw]m(in|ax)|v(bd|bdr|bs|bsr|ds|gb|gbr|gd|gdr|gs|gsr)_max",
           "a flag that prints or a limit whose excess ngspice warns of (hsm2set.c 76-92, 1002; hsmhvset.c 1097; hsmhv2set.c 1318; hsm*soachk.c)"),
    AtRest("hisim/.*", ".*", "byptol|coiprv|copprv", "the bypass and the first guess of the surface potential, which the converged value does not keep (hsm2ld.c 68, hsm2eval.c 1265, 1329, hsmhveval.c 1088, hsmhv2eval.c 1155)"),
    AtRest("hisim/.*", ".*", "noise", "set to 1 whatever the card gives (hsm2set.c 130, hsmhvset.c 74, hsmhv2set.c 134)"),
    AtRest("hisim/.*", "[np]mos_instance_flags_op", "ic", "a .op ignores the initial conditions, as the condition says; initial_conditions holds them"),
    AtRest("hisim/hisim_hv[12]", ".*", "rbdb|rbsb|rth0r|dlyov|vbsmin", "not used in this version: rbdb, rbsb (hsmhvset.c 822-823, hsmhv2set.c 459-460), rth0r and dlyov set to 0 (hsmhvset.c 418, 391, hsmhv2set.c 519, 493), vbsmin a comment (hsmhveval.c 433, hsmhv2eval.c 515)"),
    AtRest("hisim/hisim_hv[12]", ".*", "qdftvd|qovsm|rd26|isbreak|rwell", "given a default and read by no line (hsmhvset.c 392, 396, 737; hsmhv2set.c 494, 577-578)"),
    AtRest("hisim/hisim_hv[12]", ".*", "[lwp]falph", "the noise reads the falph of the card and not the binned one (hsmhvnoi.c 144; hsmhvset.c 1186, hsmhv2set.c 1410)"),
    AtRest("hisim/hisim_hv2", ".*", "coldrift|cvbk", "inactivated by this release, with a warning (hsmhv2set.c 183-185, 993-994)"),
    AtRest("hisim/hisim_hv2", ".*", "scp2[12]", "scp22 is reset to 0 (hsmhv2set.c 1563), and scp21 enters by its term alone (hsmhv2eval.c 1856-1862)"),
    AtRest("soi/soi3", ".*", "gammab|nssb", "SOI3cap ignores the back body factor (soi3cap.c 75), and the charge of nssb is read by no line (soi3temp.c 112)"),
    AtRest("soi/bsim4_soi", ".*", "toxp", "overwritten before it is read, by tox - dtoxcv or by the eot iteration (b4soitemp.c 1687, 1912)"),
    AtRest("soi/bsim4_soi", "[np]mos_instance_flags_op", "ic", "a .op ignores the initial conditions, as the condition says"),
    AtRest("soi/bsim3_soi_(fd|dd)", ".*", "[lwp]adice0", "the size block keeps the binned value and the charges read that of the card (b3soifdset.c 1000, b3soifdtemp.c 346; b3soiddset.c 997, b3soiddtemp.c 347)"),
    AtRest("soi/(smoke_)?bsim3_soi_fd", ".*", "[lwp]?(aii|bii|cii|dii|alpha[01]|beta0|agidl|bgidl|ngidl|edl|isbjt|istun|kbjt1|ndiode|ntun)|xbjt|xrec|xtun|nrb|tt|cjswg|mjswg|pbswg",
           "a term of the current or the charge of the body, which the load never puts in the circuit (b3soifdld.c 3131-3139)"),
    AtRest("soi/smoke_bsim3_soi_fd", "[np]mos_body_contact", "rbody|rbsh", "0, as the condition says: the ideal tie, the one ngspice solves (ledger B3SOIFD-8)"),
    AtRest("soi/bsim3_soi_fd", ".*", "[lwp]?abp", "it divides Vbsdio - Vbs0eff, which b3soifdld.c 1090 makes 0 (1119, 1493-1494)"),
    AtRest("soi/bsim3_soi_fd", ".*", "bjtoff|noif", "stored and read by no line; b3soifdnoi.c has no noise of the body current"),
    AtRest("soi/bsim4_soi", "[np]mos_safe_operating_area(_soimod2)?", "v[gdb][sdb]r?_max", "ngspice only warns of a limit, so the operating point is the one without it; the records are held by a test"),
    AtRest("mosfet/vdmos", "safe_operating_area_self_heating", "te_max|rth_ext", "ngspice only warns of a limit, so the operating point is the one without it, as the condition says"),
]


class ParamsCheck:
    """Each param a cell names in its condition, against the same deck without it: at its default the cell has to give another answer,
    or it would pass whatever the module did with the param. A name is a word of the condition, or `word*` for all that begin so. A condition says
    what its deck gives and does not hold in the list `REST` opens: such a param has to move nothing there and to be held by another cell of the family."""

    NAME = "params"
    LIMIT = 60  # seconds
    REST = "at rest here ("
    # in how many matrices without such a param a name has to stand in the text to be a word of it
    WORD_OF = 3

    def __init__(self):
        self.used = set()
        self.named_in, self.held_in, self.rest_in = (collections.defaultdict(set) for _ in range(3))

    def judge(self, case):
        """The verdict on `case`, its size that of the param that moves least."""
        moved, idle, given = {}, {}, self.given(case.deck)
        for cell in case.cells:
            claimed, _, rest = cell["condition"].partition(self.REST)
            resting = self.named(case.deck, rest)
            for name in resting:
                idle.setdefault(name, []).append(self.moves(case, cell, name, given[name]))
            for name in self.named(case.deck, claimed):
                if name not in resting:
                    moved.setdefault(name, []).append(self.moves(case, cell, name, given[name]))
        idle = {name: sizes for name, sizes in idle.items() if name not in moved}
        self.rest_in[case.matrix] |= set(idle)
        if awake := [f"{name}={given[name]} {how or f'moves {size:.3g}'}" for name, sizes in idle.items() for size, how in [max(sizes)] if size >= 1.0 and "selector" not in how]:
            return Verdict("fail", max(max(sizes)[0] for sizes in idle.values()), f"said to rest: {'; '.join(awake)}")
        self.named_in[case.matrix] |= set(moved)
        self.held_in[case.matrix] |= {name for name in {**moved, **idle} if any(row.covers(case.matrix, case.name, name) for row in AT_REST)}
        self.held_in[case.matrix] |= {name for name, sizes in moved.items() if any(size >= 1.0 and "selector" not in how for size, how in sizes)}
        if not moved:
            return Verdict("n/a", note="no cell names a param the deck gives")
        still, rest = {}, []
        for name, sizes in moved.items():
            size, how = max(sizes)  # cells of one deck hold it together: its magnitude and its phase, say
            row = next((row for row in AT_REST if row.covers(case.matrix, case.name, name)), None) if size < 1.0 else None
            if row:
                self.used.add(row)
                rest.append(f"{name}: {row.cause}")
            elif size < 1.0:
                still[name] = f"{name}={given[name]} {how}"
            elif how:
                rest.append(f"{name}={given[name]} {how}")
        least = min(max(sizes)[0] for sizes in moved.values())
        held = sorted(set(moved) - set(still))
        words = [] if not still else [f"held: {', '.join(held)}"] if held else ["no named param is held"]
        return Verdict("fail" if still else "pass", least if still else 0.0, "; ".join([*still.values(), *rest, *words]))

    def moves(self, case, cell, name, value):
        """How far the cell moves without the param, and the words for it; a value that is the default is moved by a fifth, a zero to 1, which shows
        whether what the param enters is held. A deck that does not end without it is held by the end alone."""
        size = self.size(case, cell, case.run(self.without(case.deck, name), limit=self.LIMIT))
        if math.isinf(size):
            return math.inf, "is one ngspice does not end the deck without"
        if size >= 1.0:
            return size, ""
        if not re.match(r"[-+.\d]+(e[-+]?\d+)?[a-z]*$", value.lower()):  # a list, or a word
            return size, f"moves {size:.2g}"
        given = Deck.number(value)
        other = self.size(case, cell, case.run(self.without(case.deck, name, value=repr(given * 1.2 if given else 1.0)), limit=self.LIMIT))
        if other < 1.0 and re.fullmatch(r"-?[0-6]", value):
            return math.inf, f"is a selector, and moves {size:.2g} without it"
        return (other, f"moves {size:.2g} without it and {other:.3g} {'a fifth above' if given else 'at 1'}") if other > size else (size, f"moves {size:.2g}")

    def held(self, matrix):
        """The params the cells of the family of `matrix` hold or a row of `AT_REST` explains, its smoke matrix and its own together."""
        return set().union(*(held for other, held in self.held_in.items() if Family.name(other) == Family.name(matrix)))

    @staticmethod
    def nowhere(checks):
        """The params each matrix names, or says rest, that no cell of its family holds and no row of `AT_REST` explains: two lists of matrices."""
        named, resting = [], []
        for check in checks:
            if isinstance(check, ParamsCheck):
                for found, names_in in ((named, check.named_in), (resting, check.rest_in)):
                    found += [(matrix, sorted(left)) for matrix, names in names_in.items() if (left := names - check.held(matrix))]
        return named, resting

    @staticmethod
    @functools.cache
    def words():
        """The names that are words of the conditions as well: params of one matrix that stand, with no value and in no list, in the text of
        `WORD_OF` others whose decks give no such param. They name a param only where a value or a list follows."""
        given, bare = {}, collections.Counter()
        for path in MATRICES.glob("*/*/matrix.toml"):
            given[path] = {name.lower() for deck in path.parent.rglob("*.cir") for name in re.findall(r"(\w+)=", deck.read_text())}
        params = set().union(*given.values())
        for path, own in given.items():
            text = "\n".join(cell["condition"].lower() for cell in tomllib.loads(path.read_text())["cell"])
            bare.update((set(re.findall(r"(?<![\w.])[a-z][a-z0-9_]*(?![\w*])(?!\s*(?:=|,|\)|-?\d))", text)) & params) - own)
        return frozenset(name for name, matrices in bare.items() if matrices >= ParamsCheck.WORD_OF)

    @staticmethod
    def given(deck):
        """The params the cards and devices of the deck give."""
        lines = [line.replace("(", " ").replace(")", " ") for line in deck.lines if line.lower().startswith(".model") or deck.is_device(line)]
        return {word.partition("=")[0].lower(): word.partition("=")[2] for line in lines for word in line.split() if "=" in word}

    @classmethod
    def named(cls, deck, condition):
        """The given params the condition names."""
        given, text = cls.given(deck), condition.lower()
        text = re.sub(r"(?<=\d) +ps\b", "", text)  # a time, not the perimeter
        found = {word for word in re.findall(r"(?<![\w.])[a-z][a-z0-9_]*(?![\w*])", text)}
        found -= {word for word in found & cls.words() if not re.search(rf"(?<![\w.]){word}\s*(=|,|\))", text)}
        starts = tuple(re.findall(r"(?<![\w.])([a-z][a-z0-9_]*)\*", text))
        return [name for name in given if name in found or starts and name.startswith(starts)]

    @staticmethod
    def without(deck, name, value=None):
        """The deck with the param `name` given nowhere, or with `value` where it is given. An initial condition goes with the `.ic` card, which
        sets the nodes to the same voltages in ngspice; the twin has the params alone. BSIM1 and BSIM2 name theirs `vds`, `vgs`, `vbs`."""
        lines = []
        for line in deck.lines:
            if (name.startswith("ic") or name in ("vds", "vgs", "vbs")) and value is None and re.match(r"(?i)\.ic\s", line):
                continue
            if line.lower().startswith(".model") or deck.is_device(line):
                words = [f"{name}={value}" if value and word.partition("=")[0].lower() == name else word for word in re.sub(r"([()])", r" \1 ", line).split()]
                line = " ".join(word for word in words if value or word.partition("=")[0].lower() != name)
            lines.append(line)
        return Deck(deck.model, lines)

    @staticmethod
    def size(case, cell, other):
        """The largest change of what the cell compares, in its bounds; infinite when the other deck does not end."""
        times, worst = case.answer.scale(), 0.0
        if not len(other.scale()) or (other.scale()[-1] < times[-1] * (1 - 1e-9) if case.kind == ".tran" else len(other.scale()) != len(times)):
            return math.inf
        for name in cell["quantities"]:
            own = case.reading(case.answer, name)
            try:
                changed = case.reading(other, name, times if case.kind == ".tran" else None)
            except TypeError:  # the noise of an element the param makes
                changed = None
            if changed is None:
                return math.inf
            worst = max(worst, float(numpy.max(case.contract.excess(cell["contract"], own, changed))))
        return worst


class InstancesCheck:
    """A deck of several devices against the same deck with a model card of its own for each, and, where every node of a device is held by
    sources, against each device alone. ngspice keeps the values that follow from a size once per card and size, and some it takes
    from the last instance set up (ledger B3SOIPD-2, -3, B3SOIFD-3, B3SOIDD-3): a golden that has them is of the company, not of the device."""

    NAME = "instances"

    def judge(self, case):
        """The verdict on `case`."""
        devices = [line.split()[0].lower() for line in case.deck.lines if case.deck.is_device(line)]
        if not case.deck.model.carded or not devices or len(devices) + sum(line[:1].lower() == "x" for line in case.deck.lines) < 2:
            return Verdict("n/a", note="one device, or none with a card")
        worst, where = self.excess(case, self.carded(case.deck), [name for name, _ in case.quantities], "a card of its own for each device")
        for device in devices:
            own = self.own_quantities(case, device)
            if own:
                size, note = self.excess(case, self.alone(case.deck, device), own, f"{device} alone")
                worst, where = max((worst, where), (size, note))
        return Verdict("pass" if worst <= Contract.ROOM else "fail", worst, where)

    @staticmethod
    def excess(case, deck, names, words):
        """The largest excess of the quantities `names` in `deck`, and where."""
        other, times = case.ngspice.run(deck, [name for name, _ in case.quantities]), case.answer.scale()
        if not case.covered_by(other):
            return math.inf, f"no run to the end with {words}"
        worst, where = 0.0, ""
        for name, contract in case.quantities:
            if name in names:
                excess = case.contract.excess(contract, case.reading(case.answer, name), case.reading(other, name, times if case.kind == ".tran" else None))
                if excess.max() > worst:
                    worst, where = float(excess.max()), f"{name} at {case.place(times, excess):g} with {words}"
        return worst, where

    @staticmethod
    def carded(deck):
        """The deck with a copy of its card for each device; in a subcircuit the copy is inside, so each instance has one."""
        cards = {line.replace("(", " ").split()[1].lower(): line for line in deck.lines if line.lower().startswith(".model")}
        lines, count = [], itertools.count(1)
        for line in deck.lines:
            if deck.is_device(line):
                name, nodes, rest = deck.device(line)
                copy = f"{rest[0]}_own{next(count)}"
                lines.append(re.sub(rf"(?i)^(\.model\s+){re.escape(rest[0])}\b", lambda found: found[1] + copy, cards[rest[0].lower()]))
                line = " ".join([name, *(node for node, _ in nodes), copy, *rest[1:]])
            lines.append(line)
        return Deck(deck.model, lines)

    @staticmethod
    def alone(deck, device):
        """The deck without the other devices."""
        return Deck(deck.model, [line for line in deck.lines if not deck.is_device(line) or line.split()[0].lower() == device])

    @staticmethod
    def own_quantities(case, device):
        """The quantities the device alone decides: what it reports, and the currents of sources to ground on nodes no other element has,
        when a source holds each of its nodes. None when another element shares one."""
        if any(line.lower().startswith(".subckt") for line in case.deck.lines):
            return []
        elements = [line for line in case.deck.lines if line[:1] not in "*.+"]
        place = next(line for line in elements if line.split()[0].lower() == device)
        nodes = {node.lower() for node, role in case.deck.device(place)[1]} - {"0"}
        users = collections.Counter(word.lower() for line in elements for word in set(line.split()[1:7]))
        sources = {line.split()[1].lower(): line.split()[0].lower() for line in elements if line[:1].lower() == "v" and line.split()[2] == "0"}
        if any(node not in sources and users[node] > 1 for node in nodes):
            return []
        own = {f"i({sources[node]})" for node in nodes if node in sources and users[node] == 2} | {f"v({node})" for node in nodes if node not in sources}
        return [name for name, _ in case.quantities if name.lower() in own or name.lower().startswith(f"@{device}[")]


class DigitCheck:
    """The deck with the values of its sources moved by some 1e-14 of themselves: no twin computes a bias, or what follows from one, with
    ngspice's own rounding, so a golden that moves with it holds an arithmetic and no model (a difference of two nearly equal roots)."""

    NAME = "digit"
    SHIFTS = ((3, -7, 5, -2, 9), (-4, 6, -9, 8, -1), (8, 1, -3, -6, 2), (-1, -8, 7, 4, -5))  # 1e-14 of the value, taken in turn

    def judge(self, case):
        """The verdict on `case`."""
        worst, where, times = 0.0, "", case.answer.scale()
        for shifts in self.SHIFTS[:2] if case.kind == ".tran" else self.SHIFTS:
            other = case.ngspice.run(self.shifted(case.deck, shifts), [name for name, _ in case.quantities])
            if not case.covered_by(other):
                return Verdict("fail", math.inf, "no run to the end with the last digits of the sources moved")
            for name, contract in case.quantities:
                excess = case.contract.excess(contract, case.reading(case.answer, name), case.reading(other, name, times if case.kind == ".tran" else None))
                if not excess.max() <= worst:
                    worst, where = float(excess.max()), f"{name} at {case.place(times, excess):g}, {int((excess > Contract.ROOM).sum())} points past half a bound"
        return Verdict("pass" if worst <= Contract.ROOM else "fail", worst, where)

    @staticmethod
    def shifted(deck, shifts):
        """The deck with every level of a source, and the start of a sweep, moved."""
        turn = itertools.cycle(shifts)

        def moved(text):
            """The number `text`, moved; what is none stays."""
            try:
                return repr(Deck.number(text) * (1.0 + next(turn) * 1e-14))
            except TypeError:
                return text

        lines = []
        for line in deck.lines:
            if line[:1].lower() in "vi":
                line = re.sub(r"(?i)\bDC ([^\s()]+)", lambda found: "DC " + moved(found[1]), line)
                line = re.sub(r"(?i)\b(PULSE|SIN|EXP)\s*\(\s*(\S+) ([^\s)]+)", lambda found: f"{found[1]}({moved(found[2])} {moved(found[3])}", line)
            elif line.lower().startswith(".dc"):
                words = line.split()
                for at in range(2, len(words), 4):
                    shift = Deck.number(words[at]) * next(turn) * 1e-14
                    words[at], words[at + 1] = (repr(Deck.number(words[place]) + shift) for place in (at, at + 1))  # both ends, so no point is lost
                line = " ".join(words)
            lines.append(line)
        return Deck(deck.model, lines)


class FallbackCheck:
    """An operating point ngspice reached by stepping its sources, against one it reached without: the stepping leaves a conductance
    `gmin` from every node to ground (cktop.c 643)."""

    NAME = "fallback"
    DONE = "Source stepping completed"
    OPTIONS = ("itl1=100 itl2=50", "itl1=20000 itl2=20000", "reltol=1e-5 vntol=1e-8 itl1=5000 itl2=500", "reltol=1e-4 vntol=1e-7 abstol=1e-13 itl1=500 itl2=100", "reltol=1e-3 vntol=1e-6 abstol=1e-12 itl1=100 itl2=50")

    def judge(self, case):
        """The verdict on `case`."""
        if self.DONE not in case.answer.log:
            return Verdict("pass")
        times = case.answer.scale()
        for options in self.OPTIONS:
            other = case.ngspice.run(case.deck.with_options(options), [name for name, _ in case.quantities], limit=60)
            if self.DONE in other.log or not case.covered_by(other):
                continue
            sizes = [(float(excess.max()), f"{name} at {case.place(times, excess):g}") for name, contract in case.quantities
                     for excess in [case.contract.excess(contract, case.reading(case.answer, name), case.reading(other, name, times if case.kind == ".tran" else None))]]
            worst, where = max(sizes)
            return Verdict("pass" if worst <= 0.1 else "fail", worst, f"solved by source stepping; {where} against a run without it, with {options}")
        return self.swept(case) or self.doubled(case)

    @staticmethod
    def doubled(case):
        """The residue twice over, for a deck nothing else solves: the same conductance once more from every terminal to ground."""
        nodes = sorted({name[2:-1] for names, _ in case.answer.plots for name in names if name.startswith("v(") and not re.search(r"[#.]", name)})
        cards = [f"rresidue{at} {node} 0 1e12" for at, node in enumerate(nodes)]
        other = case.run(Deck(case.deck.model, case.deck.lines[:1] + cards + case.deck.lines[1:]))
        if not case.covered_by(other):
            return Verdict("fail", math.inf, "solved by source stepping, and by nothing else the tool tries")
        times = case.answer.scale()
        worst = max(float(case.contract.excess(contract, case.reading(case.answer, name), case.reading(other, name, times if case.kind == ".tran" else None)).max()) for name, contract in case.quantities)
        return Verdict("pass" if worst <= 0.1 else "fail", worst, "solved by source stepping, and by nothing else the tool tries; against twice its residue at the terminals")

    def swept(self, case):
        """An operating point against the end of a sweep of one source from 0, which needs no stepping; none when each sweep does."""
        for name, _, _, _, level in [line.split()[:5] for line in case.deck.lines if case.kind == ".op" and re.match(r"(?i)v\S+ \S+ 0 dc \S+$", line)]:
            value = Deck.number(level)
            other = case.ngspice.run(case.deck.with_analysis(f".dc {name} 0 {value!r} {value / 20!r}"), [quantity for quantity, _ in case.quantities], limit=60) if value else None
            if other and len(other.scale()) == 21 and self.DONE not in other.log:
                worst = max(float(case.contract.excess(contract, case.reading(case.answer, quantity), case.reading(other, quantity)[-1:]).max()) for quantity, contract in case.quantities)
                return Verdict("pass" if worst <= 0.1 else "fail", worst, f"solved by source stepping; against the end of a sweep of {name} without it")
        return None


class Audit:
    """The checks over the cases of the matrices, and the report."""

    CHECKS = (TransientCheck(), SolutionCheck(), SweepCheck(), ConservationCheck(), PolarityCheck(), HeatingCheck(), MagnitudeCheck(), InstancesCheck(), DigitCheck(), FallbackCheck())
    # run by name alone: some decks a run for each of a hundred params
    ON_REQUEST = (ParamsCheck(),)
    STATUSES = ("pass", "model", "mirror", "small", "unseen", "fail", "n/a")

    def __init__(self, matrices, prefix, checks, margin):
        self.matrices, self.prefix, self.margin = matrices, prefix, margin
        self.checks = [check for check in self.CHECKS + self.ON_REQUEST if (check.NAME in checks if checks else check in self.CHECKS)]
        self.contract = Contract(CONTRACT.read_text())
        self.totals = {}
        self.used = set()

    @staticmethod
    def on_disk():
        """The matrices the audit has a model for."""
        return [name for path in sorted(MATRICES.glob("*/*/matrix.toml")) if Family.known(name := f"{path.parent.parent.name}/{path.parent.name}")]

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
        if not len(case.answer.scale()):
            return matrix, name, [("solution", Verdict("fail", math.inf, "ngspice does not solve the deck as written"))]
        if missing := [quantity for quantity, _ in case.quantities if not case.is_random() and case.reading(case.answer, quantity) is None]:
            return matrix, name, [("solution", Verdict("fail", math.inf, f"ngspice gives no {', '.join(missing)}, which a cell compares"))]
        verdicts = []
        for check in self.checks:
            verdict = Verdict("n/a", note="a random waveform, which another step or deck draws anew") if case.is_random() and check.NAME != "conservation" else check.judge(case)
            row = next((row for row in EXPLANATIONS if row.covers(check.NAME, matrix, name, verdict.excess)), None) if verdict.status == "fail" else None
            if row:
                self.used.add(row)
                verdict = self.explained(row, check, case, verdict)
            verdicts.append((check.NAME, verdict))
        return matrix, name, verdicts

    def explained(self, row, check, case, verdict):
        """The verdict on a deviation the row covers: not a failure only when the deck itself is right, or what it compares is not touched."""
        left = check.judge(Case(case.matrix, case.name, case.cells, case.ngspice, case.contract, row.without, row.options)) if row.without or row.options else None
        if left and left.status == "fail":
            return Verdict("fail", verdict.excess, f"{verdict.note}; not only {row.cause}: without it {left.excess:.3g} bounds, {left.note}")
        if not row.wrong:
            return Verdict("model", verdict.excess, f"{verdict.note}; no side is wrong: {row.cause}" + (f"; restated at {row.where}" if row.where else ""))
        if not row.is_of_the_deck(case.deck):
            return Verdict("mirror", verdict.excess, f"{verdict.note}; the wrong side is the mirror, a {'p' if row.wrong == 'p' else 'n'}-channel device: {row.cause}")
        if check.NAME == "heating" and case.deck.is_held() and all(name.startswith("@") for name, _ in case.quantities):
            return Verdict("unseen", verdict.excess, f"{verdict.note}; the cell compares values the instance reports and sources hold its terminals, so no wrong current reaches it: {row.cause}")
        return Verdict("fail", verdict.excess, f"{verdict.note}; the wrong side is the deck: {row.cause}")

    def run(self):
        """Runs the audit; the number of failures."""
        with tempfile.TemporaryDirectory(prefix="golden-audit-") as directory, ThreadPoolExecutor(PARALLEL) as pool:
            ngspice = Ngspice(directory)
            work = [(matrix, name, cells) for matrix in self.matrices for name, cells in self.cases(matrix).items() if re.match(self.prefix, name)]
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
        idle = [row for row in EXPLANATIONS if row not in self.used and row.check in names and set() < {name for name in self.on_disk() if re.fullmatch(row.matrix, name)} <= set(self.matrices)] if not self.prefix else []
        claimed, resting = ParamsCheck.nowhere(self.checks)
        for matrix, named in claimed:
            print(f"named in {matrix} and held by no cell: {', '.join(named)}")
        for matrix, named in resting:
            print(f"at rest in {matrix} and held by no cell of the family: {', '.join(named)}")
        for row in idle:
            print(f"explains nothing: {row.check} {row.matrix} {row.case}")
        return sum(counts["fail"] for counts in self.totals.values()) + len(idle) + (0 if self.prefix else len(resting))


class CommandLine:
    """The arguments of the tool."""

    @staticmethod
    def parse():
        """The matrices, the case prefix, the checks and the margin."""
        parser = argparse.ArgumentParser(description="Audits the ngspice goldens of the device matrices.")
        parser.add_argument("matrices", nargs="*", default=sorted({name.split("/")[0] for name in Audit.on_disk()}))
        parser.add_argument("--case", default="")
        parser.add_argument("--check", action="append", choices=[check.NAME for check in Audit.CHECKS + Audit.ON_REQUEST])
        parser.add_argument("--margins", type=float, default=math.inf)
        given = parser.parse_args()
        matrices = [matrix for name in given.matrices for matrix in Audit.on_disk() if name in (matrix.split("/")[0], matrix)]
        if not matrices:
            parser.error(f"no matrix of that name under {MATRICES}")
        return Audit(matrices, given.case, given.check, given.margins)


if __name__ == "__main__":
    sys.exit(1 if CommandLine.parse().run() else 0)
