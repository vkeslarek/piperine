#!/usr/bin/env python3
"""The parity matrix of `Bsim4` (T123), generated from one table.

The table is the interface page `interface/bsim.md` (each param with its ngspice name, type and default) and
`binned.json` (the binned params and their length, width and area coefficients). Each cell of the matrix is a
`.cir`/`.msl` pair written from the same card, so both sides carry the same values; `matrix.toml` lists the cells.

The cells: each selector at each value; the geometry grid; the gate current; the transient and AC NQS; the stress and
well-proximity terms; a binned card; three temperatures and a `tnom` other than 27 C; the CMC QA decks of ngspice's
`tests/bsim4` (their card and their tests, one bias of each `biasList`); and the coverage cells of `coverage/<version>.json`,
each an operating condition that moves with the params it names: without any one of them its answer is off by more than the
contract. The params that no answer of a solve reads are set together in `coverage_at_rest`.

Usage: python3 matrix.py <interface page> <binned.json> <ngspice tests/bsim4 dir> <output dir>
"""

import json
import re
import sys
from pathlib import Path

INSTANCE = {
    "l", "w", "m", "nf", "sa", "sb", "sd", "sca", "scb", "scc", "sc", "min", "ad", "as", "pd", "ps", "nrd", "nrs",
    "off", "rbdb", "rbsb", "rbpb", "rbps", "rbpd", "delvto", "mulu0", "xgw", "ngcon", "wnflag", "dtemp", "trnqsmod",
    "acnqsmod", "rbodymod", "rgatemod", "geomod", "rgeomod", "mult_i", "mult_q", "mult_fn", "icvgs", "icvds", "icvbs",
}

SELECTORS = {
    "min": [0, 1], "wnflag": [0, 1], "trnqsmod": [0, 1], "acnqsmod": [0, 1], "rbodymod": [0, 1, 2],
    "rgatemod": [0, 1, 2, 3], "geomod": list(range(11)), "rgeomod": [0, 1], "cvchargemod": [0, 1], "capmod": [0, 1, 2],
    "diomod": [0, 1, 2], "rdsmod": [0, 1], "mobmod": list(range(7)), "permod": [0, 1], "fnoimod": [0, 1],
    "tnoimod": [0, 1, 2], "mtrlmod": [0, 1], "mtrlcompatmod": [0, 1], "igcmod": [0, 1, 2], "igbmod": [0, 1],
    "tempmod": [0, 1, 2, 3], "gidlmod": [0, 1], "paramchk": [0, 1], "binunit": [0, 1],
}

# the analysis each selector's cells run under: the one where the selector acts
SELECTOR_ANALYSIS = {"capmod": "ac", "cvchargemod": "ac", "acnqsmod": "ac", "trnqsmod": "tran", "fnoimod": "noise", "tnoimod": "noise"}

# the deck each selector's cells run on: one where ngspice's answer moves with the selector (review sm-e finding 7). Each
# entry is a list of variants: a suffix of the case, the card added to the selector, and the cell's other settings
LAYOUT = {"l": "1e-7", "w": "4e-6", "nf": "4.0", "rsh": "50.0", "dmcg": "1e-7", "dmci": "2e-7", "dmdg": "5e-8", "rgeomod": "1",
          "jss": "1e-2", "jsws": "1e-8", "jswgs": "1e-8"}
FORWARD = {"body": 0.6, "quantities": (["i(v1)", "i(v3)"], "DC_CURRENT")}
SELECTOR_DECKS = {
    "min": [("", dict(LAYOUT), FORWARD)],
    # dmdg far from dmcg and dmci, so a merged end differs from a shared or isolated one
    "geomod": [("", {**LAYOUT, "nf": "3.0", "dmdg": "2e-6", "dmcg": "1e-8", "dmci": "2e-7"}, {**FORWARD, "body": 0.7, "choices": list(range(9))}),
               ("wide", dict(LAYOUT), {**FORWARD, "choices": [9, 10]})],
    "rgeomod": [("", {**LAYOUT, "nf": "3.0"}, FORWARD)],
    "permod": [("", {**LAYOUT, "nf": "3.0", "ps": "1e-5", "pd": "1.2e-5"}, FORWARD)],
    "diomod": [("forward", {"jss": "1e-2", "ijthsfwd": "1e-6", "ijthdfwd": "1e-6", "as_": "1e-11", "ad": "1e-11"}, {"body": 0.8, "quantities": (["i(v3)"], "DC_CURRENT"), "choices": [0, 1]}),
               ("breakdown", {"bvs": "2.0", "bvd": "2.0", "xjbvs": "1.0", "xjbvd": "1.0", "ijthsrev": "1e-6", "ijthdrev": "1e-6", "as_": "1e-11", "ad": "1e-11"},
                {"body": -2.6, "quantities": (["i(v3)"], "DC_CURRENT")})],
    "rgatemod": [("", {"rshg": "50.0", "xgw": "1e-7", "ngcon": "1.0"}, {"analysis": "ac", "frequency": "dec 2 1Meg 100G"})],
    "rbodymod": [("", {"rbdb": "500.0", "rbsb": "500.0", "rbpb": "500.0", "rbps": "500.0", "rbpd": "500.0", "as_": "1e-11", "ad": "1e-11"},
                  {"analysis": "ac", "frequency": "dec 2 1Meg 100G"})],
    "tempmod": [("", {"ua1": "0.01", "at": "1e-3", "prt": "50.0", "dvtp0": "1e-7", "igcmod": "1", "toxe": "1.5e-9", "l": "1e-7", "w": "1e-6"},
                 {"temperature": "85", "quantities": (["i(v1)", "i(v2)"], "DC_CURRENT")})],
    "paramchk": [("", {"a2": "0.005", "a1": "0.1"}, {})],
    "binunit": [("", {"lmin": "5e-7", "lmax": "2e-5", "wmin": "5e-7", "wmax": "2e-5", "lvth0": "0.01", "wvth0": "0.02", "pvth0": "0.001",
                      "lu0": "0.001", "wu0": "0.002"}, {})],
    # uc of the size the mobmod 0, 2, 4 forms read (m/V^2) and a body bias, so uc enters each form apart; ud 10 keeps mobmod 3
    # on, the coulomb ud of mobmod 6 needs 1e17 (b4ld.c 1456-1565): measured apart by 2.7e-3 or more
    "mobmod": [("", {"uc": "2e-10", "eu": "1.0", "ud": "10.0"}, {"body": -1.0, "choices": [0, 1, 2, 3, 4, 5]}),
               ("coulomb", {"uc": "2e-10", "eu": "1.0", "ud": "1e17"}, {"body": -1.0, "choices": [2, 6]})],
    "gidlmod": [("", {"agidl": "1e-6", "bgidl": "1e9", "egidl": "0.2", "toxe": "1.2e-9", "rgidl": "1.0", "kgidl": "0.1", "fgidl": "0.5"},
                 {"drain": 1.5, "gate": -0.5, "quantities": (["i(v3)"], "DC_CURRENT")})],
    # a source and drain resistance of their own (rsh times the squares): without one ngspice resets the conductance to 1e3
    "rdsmod": [("", {"rsh": "10.0", "nrs": "1.0", "nrd": "1.0", "rsw": "2000.0", "rdw": "2000.0"}, {"body": -1.0})],
    "tnoimod": [("", {"rsh": "10.0", "nrs": "1.0", "nrd": "1.0"}, {})],
    "cvchargemod": [("", {"minvcv": "2.0", "voffcvl": "1e-8"}, {"analysis": "ac", "gate": 0.3, "frequency": "dec 2 1Meg 100G"})],
    # two binned cards: w / nf = 2u falls in card.1, w = 4u in card.2 (wnflag chooses the bin, inpgmod.c 281-300)
    "wnflag": [("", {"nf": "2.0", "w": "4e-6", "l": "1e-6"},
                {"bins": [{"lmin": "1e-7", "lmax": "1e-5", "wmin": "1e-6", "wmax": "3e-6", "vth0": "0.5"},
                          {"lmin": "1e-7", "lmax": "1e-5", "wmin": "3e-6", "wmax": "1e-5", "vth0": "0.4"}]})],
}

# values for params whose default is zero or computed, where a generic nudge would mean nothing
CHOSEN = {
    "sa": "1e-6", "sb": "1.2e-6", "sd": "2.2e-7", "sca": "5.0", "scb": "0.01", "scc": "0.0001", "sc": "1e-6",
    "ad": "1e-11", "as_": "1.2e-11", "pd": "1.2e-5", "ps": "1.3e-5", "nrd": "2.0", "nrs": "3.0", "m": "2.0",
    "mult_fn": "0.5", "icvgs": "0.6", "icvds": "0.5", "icvbs": "-0.1", "dtemp": "5.0", "delvto": "0.01",
    "xgw": "1e-7", "k1": "0.55", "k2": "-0.02", "cgso": "2e-10", "cgdo": "2.1e-10", "noia": "6.5e41", "noib": "3.3e26",
    "aigsd": "0.0137", "bigsd": "0.0018", "cigsd": "0.08", "njtsd": "21.0", "njtsswd": "21.0", "njtsswgd": "21.0",
    "tnjtsd": "0.01", "tnjtsswd": "0.01", "tnjtsswgd": "0.01", "dlcigd": "2e-8", "gamma1": "0.5", "gamma2": "0.4",
    "vbx": "-1.0", "lambda": "0.2", "tpb": "0.001", "tcj": "0.0005", "tpbsw": "0.001", "tcjsw": "0.0003",
    "tpbswg": "0.001", "tcjswg": "0.0003", "xpart": "0.5", "wpemod": "1.0", "dtox": "2.5e-10", "lint": "1e-8",
    "wint": "1e-8", "xl": "1e-8", "xw": "1e-8", "dwg": "1e-9", "dwb": "1e-9", "vfbsdoff": "0.01",
    "vgb_max": "10.0", "vbs_max": "10.0", "vgsr_max": "10.0", "vgdr_max": "10.0", "vgbr_max": "10.0",
    "vbsr_max": "10.0", "vbdr_max": "10.0",
    # the length and width dependences are lengths to a power: a value of their order keeps leff and weff positive
    "ll": "1e-14", "lw": "1e-14", "wl": "1e-14", "ww": "1e-14", "llc": "1e-14", "lwc": "1e-14", "wlc": "1e-14",
    "wwc": "1e-14", "a2": "0.9", "ku0": "1e-5", "lwl": "1e-20", "wwl": "1e-20", "lwlc": "1e-20", "wwlc": "1e-20",
    # values the check or the setup would replace otherwise (review sm-e finding 20): a2 above 1 is made 1 (b4check.c), an
    # ngate below 1e18 1/cm^3 warns, ngcon is 1 or 2, and toxe = toxp + dtox on the coverage deck (toxe 1.5e-9), else dtox is
    # ignored (b4temp.c 129-131; ngspice's parser reads 1.4e-9 + 1e-10 as unequal, 1.25e-9 + 2.5e-10 as equal); cgsl and cgdl
    # small enough that the cgso and cgdo derived from dlc stay positive (b4v7check.c 650-658)
    "la2": "-0.009", "wa2": "-0.009", "pa2": "-0.009", "lngate": "2e20", "wngate": "2e20", "pngate": "2e20", "ngcon": "2.0",
    "toxp": "1.25e-9", "cgsl": "1e-11", "cgdl": "1e-11",
}

# the internal ngspice fields the page names as computed defaults, by the param that sets them
FIELDS = {
    "SbulkJctBotGradingCoeff": "mjs", "SsidewallJctPotential": "pbsws", "SbulkJctSideGradingCoeff": "mjsws",
    "SunitLengthSidewallJctCap": "cjsws", "SjctSatCurDensity": "jss", "SjctSidewallSatCurDensity": "jsws",
    "SjctGateSidewallSatCurDensity": "jswgs", "SbulkJctPotential": "pbs", "SjctEmissionCoeff": "njs",
    "SjctTempExponent": "xtis", "SGatesidewallJctPotential": "pbswgs", "SbulkJctGateSideGradingCoeff": "mjswgs",
    "SunitAreaJctCap": "cjs", "SunitLengthGateSidewallJctCap": "cjswgs", "Lint": "lint", "Wint": "wint", "Ll": "ll",
    "Lw": "lw", "Lwl": "lwl", "Wl": "wl", "Ww": "ww", "Wwl": "wwl", "mult_i": "mult_i",
}


class Param:
    """One param of the page: its MSL name, ngspice name, type and default text."""

    def __init__(self, cells):
        self.name = cells[0].strip("`")
        self.ngspice = cells[1].strip("`").split("`")[0]
        self.kind = cells[2].strip("`")
        self.unit = cells[3]
        self.givenness = cells[5]
        self.instance = self.ngspice in INSTANCE

    def type_name(self):
        return self.kind.split("=")[0].strip()

    def default(self):
        return self.kind.split("=", 1)[1].strip() if "=" in self.kind else None


class Page:
    """The params of `Bsim4` the interface page lists."""

    def __init__(self, path):
        text = Path(path).read_text()
        start = text.index("<!-- bsim4 sections: begin")
        self.params = []
        for line in text[start:].split("\n"):
            if line.startswith("| `"):
                self.params.append(Param([cell.strip() for cell in line.strip().strip("|").split("|")]))
            elif self.params and line.startswith("#"):
                break
        self.by_name = {param.name: param for param in self.params}
        self.by_ngspice = {param.ngspice.lower(): param for param in self.params}


class Values:
    """The probe value of each param: a value other than its default that keeps the device in a sane region."""

    def __init__(self, page, binned):
        self.page = page
        self.coefficient_of = {}
        for base, _, names in binned:
            for prefix, name in zip("lwp", names[1:]):
                self.coefficient_of[name] = base
        self.cache = {}

    @staticmethod
    def number(text):
        return float(text.replace("_", ""))

    @staticmethod
    def literal(value):
        """`value` as both sides read it: six significant digits, a decimal point or an exponent always written."""
        text = "{:.6g}".format(float(value))
        if "e" in text:
            mantissa, exponent = text.split("e")
            text = f"{mantissa}e{int(exponent)}"
        elif "." not in text and "inf" not in text and "nan" not in text:
            text += ".0"
        return text

    def nudged(self, text):
        value = self.number(text)
        return self.literal(value * 1.05) if value != 0.0 else None

    def computed(self, param):
        givenness = param.givenness
        match = re.search(r"left out, `([^`]*)`", givenness)
        if not match:
            return None
        expression = match.group(1)
        typed = re.match(r"\(BSIM4type == NMOS\) \? ([-0-9.eE+]+) : ([-0-9.eE+]+)", expression)
        if typed:
            return self.nudged(typed.group(1))
        mobility = re.match(r"\(\(?BSIM4mobMod == \d\)?\) \? ([-0-9.eE+]+) : ([-0-9.eE+]+)", expression)
        if mobility:
            return self.nudged(mobility.group(2))
        field = re.fullmatch(r"BSIM4(\w+)", expression)
        if field:
            source = FIELDS.get(field.group(1), field.group(1).lower())
            if source in self.page.by_name and source != param.name:
                value = self.value(self.page.by_name[source])
                return self.literal(self.number(value) * 1.1) if value is not None else None
            return None
        try:
            return self.nudged(expression) or None
        except ValueError:
            return None

    def zero_default(self, param):
        base = self.coefficient_of.get(param.name)
        if base is not None and base in self.page.by_name:
            base_value = self.value(self.page.by_name[base])
            magnitude = abs(self.number(base_value)) if base_value is not None else 0.0
            return self.literal(0.1 * magnitude) if magnitude > 0.0 else "0.001"
        if param.unit.strip() == "m":
            return "1e-8"
        return "0.01"

    def value(self, param):
        if param.name in self.cache:
            return self.cache[param.name]
        self.cache[param.name] = None
        kind = param.type_name()
        if param.name in CHOSEN:
            value = CHOSEN[param.name]
        elif kind == "f64":
            value = self.nudged(param.default()) or self.zero_default(param)
        elif kind.startswith("Option"):
            value = self.computed(param) or self.zero_default(param)
        else:
            value = None
        self.cache[param.name] = value
        return value

    def msl(self, param, value):
        kind = param.type_name()
        if kind == "bool":
            return "true"
        if kind == "i32":
            return str(value)
        text = value if ("." in value or "e" in value) else value + ".0"
        return f"Some({text})" if kind.startswith("Option") else text


class Cell:
    """One twin: its circuit, its card and its analysis."""

    def __init__(self, case, condition, analysis, card=None, polarity="nmos", temperature=None):
        self.case = case
        self.condition = condition
        self.analysis = analysis
        self.card = dict(card or {})
        self.polarity = polarity
        self.temperature = temperature
        self.drain = 1.0
        self.gate = 1.0
        self.body = 0.0
        self.sweep = None
        self.frequency = "dec 10 1k 10Meg"
        self.quantities = None
        self.contract = None
        self.gate_resistor = None
        # the drain, gate and body voltages the nodes start a transient from, in the polarity of an n-channel device
        self.initial = None
        # a set of binned cards `card.1`, `card.2`, ...: the model entries of each bin beside the card's own
        self.bins = None

    def tolerances(self):
        """The options of ngspice's own solution: tight enough that its tolerance is a small part of the contract."""
        return ".options reltol=1e-6 abstol=1e-12 vntol=1e-9 trtol=1" if self.analysis == "tran" else ".options reltol=1e-6 abstol=1e-15 vntol=1e-9 itl1=5000 itl2=500"

    def sign(self):
        return 1.0 if self.polarity == "nmos" else -1.0


class MobilityMultiplier:
    """The `mulu0` an ngspice deck is given so that it computes what the library asserts (deviation BSIM4-1): ngspice-47's
    `b4temp.c` 1763 sets `u0temp` from the size value times `mulu0`, dropping the stress factor (1681) and the well-proximity
    factor (1755); the library keeps both, so the deck carries their product with `mulu0`."""

    def __init__(self, page):
        self.page = page

    def number(self, card, name):
        if name in card:
            return float(card[name])
        default = self.page.by_name[name].default() if name in self.page.by_name else None
        return float(default) if default not in (None, "") else 0.0

    def stress(self, card, kelvin, nominal):
        """`(1 + rho) / (1 + rho_ref)` of `b4temp.c` 1575-1601, 1656-1681, or 1 where the stress does not apply."""
        sa, sb, nf = self.number(card, "sa"), self.number(card, "sb"), self.number(card, "nf")
        sd = float(card["sd"]) if "sd" in card else 2.0 * self.number(card, "dmcg")
        if not (sa > 0.0 and sb > 0.0 and (nf == 1.0 or (nf > 1.0 and sd > 0.0))):
            return 1.0
        length, width = self.number(card, "l"), self.number(card, "w")
        drawn_length = length
        new_length = length + self.number(card, "xl")
        new_width = width / nf + self.number(card, "xw") + max(self.number(card, "wlod"), 0.0)
        t0 = new_length ** self.number(card, "llodku0")
        t1 = new_width ** self.number(card, "wlodku0")
        size_ku0 = 1.0 + self.number(card, "lku0") / t0 + self.number(card, "wku0") / t1 + self.number(card, "pku0") / (t0 * t1)
        ku0temp = size_ku0 * (1.0 + self.number(card, "tku0") * (kelvin / nominal - 1.0)) + 1.0e-9
        ku0 = self.number(card, "ku0")
        inverse_reference = 1.0 / (self.number(card, "saref") + 0.5 * drawn_length) + 1.0 / (self.number(card, "sbref") + 0.5 * drawn_length)
        inverse = 0.0
        for finger in range(int(nf)):
            inverse += 1.0 / nf / (sa + 0.5 * drawn_length + finger * (sd + drawn_length))
            inverse += 1.0 / nf / (sb + 0.5 * drawn_length + finger * (sd + drawn_length))
        rho = ku0 / ku0temp * inverse
        rho_reference = ku0 / ku0temp * inverse_reference
        return (1.0 + rho) / (1.0 + rho_reference)

    def proximity(self, card):
        """`1 + ku0we sceff` of `b4temp.c` 1704-1755, or 1 without `wpemod` or without a `ku0we`."""
        ku0we = self.sized_ku0we(card)
        if self.number(card, "wpemod") == 0.0 or ku0we == 0.0:
            return 1.0
        width = self.number(card, "w") / self.number(card, "nf")
        if "sca" in card or "scb" in card or "scc" in card:
            sca, scb, scc = self.number(card, "sca"), self.number(card, "scb"), self.number(card, "scc")
        elif "sc" in card and float(card["sc"]) > 0.0:
            raise ValueError("sc without sca, scb, scc under wpemod: the multiplier is not written for it")
        else:
            sca = scb = scc = 0.0
        sceff = max(sca, 0.0) + self.number(card, "web") * max(scb, 0.0) + self.number(card, "wec") * max(scc, 0.0)
        return max(1.0 + ku0we * sceff, 0.0)

    def sized_ku0we(self, card):
        """`ku0we` with its length, width and area terms (`b4temp.c` 1171-1174) of a card whose lengths have no offset."""
        terms = [self.number(card, name) for name in ("lku0we", "wku0we", "pku0we")]
        if any(terms) and any(self.number(card, name) != 0.0 for name in ("lint", "wint", "xl", "xw", "ll", "lw", "lwl", "wl", "ww", "wwl")):
            raise ValueError("a binned ku0we with an offset of the length or the width: the multiplier is not written for it")
        inverse_length, inverse_width = 1.0e-6 / self.number(card, "l"), 1.0e-6 * self.number(card, "nf") / self.number(card, "w")
        return self.number(card, "ku0we") + terms[0] * inverse_length + terms[1] * inverse_width + terms[2] * inverse_length * inverse_width

    def of(self, cell):
        """The `mulu0` of the cell's deck, or `None` when it is the card's own."""
        celsius = float(cell.temperature) if cell.temperature is not None else 27.0
        kelvin, nominal = celsius + 273.15, self.number(cell.card, "tnom") + 273.15
        factor = self.stress(cell.card, kelvin, nominal) * self.proximity(cell.card)
        if factor == 1.0:
            return None
        return "{:.12g}".format(factor * self.number(cell.card, "mulu0"))


class Writer:
    """Writes the `.cir` and `.msl` of each cell and the `matrix.toml`."""

    MARK = "generated by .specs/features/spice-models/tools/bsim4/matrix.py from one card; do not edit"

    def __init__(self, page, values, directory):
        self.page = page
        self.values = values
        self.directory = Path(directory)

    @staticmethod
    def volts(value):
        return Values.literal(value)

    @staticmethod
    def camel(case):
        return "".join(part.capitalize() for part in case.split("_"))

    def entries(self, cell):
        instance, model, msl = [], [], []
        for name, value in cell.card.items():
            param = self.page.by_name[name]
            kind = param.type_name()
            if kind == "f64" or kind.startswith("Option"):
                value = Values.literal(value)
            if kind == "bool":
                instance.append(param.ngspice)
            else:
                (instance if param.instance else model).append(f"{param.ngspice}={value}")
            msl.append(f"{name}: {self.values.msl(param, value)}")
        multiplier = MobilityMultiplier(self.page).of(cell) if "mulu0" in self.page.by_name else None
        if multiplier is not None:
            instance = [entry for entry in instance if not entry.startswith("mulu0=")] + [f"mulu0={multiplier}"]
        return instance, model, msl

    def netlist(self, cell, instance, model):
        sign = cell.sign()
        lines = [f"* {cell.case}: {cell.condition} ({self.MARK})"]
        if any(entry.startswith("mulu0=") for entry in instance) and MobilityMultiplier(self.page).of(cell) is not None:
            lines.append("* mulu0 carries the stress and well-proximity mobility factors the library keeps (deviations.md, BSIM4-1)")
        if cell.temperature is not None:
            lines.append(f".options temp={cell.temperature}")
        drain_node = "d"
        if cell.sweep is not None:
            lines.append(f"V1 d 0 DC {self.volts(sign * cell.drain)}")
        else:
            lines.append(f"V1 vdd 0 DC {self.volts(sign * cell.drain)}")
        ac = " AC 1" if cell.analysis in ("ac", "noise") else ""
        gate_node = "gin" if cell.gate_resistor else "g"
        if cell.initial:
            return "\n".join(lines + self.released(cell, instance, model)) + "\n"
        if cell.analysis == "tran":
            # the gate pulsed from 0 V: the NQS charge lags the step (no uic: the run starts from its operating point)
            lines.append(f"V2 {gate_node} 0 PULSE(0 {self.volts(sign * cell.gate)} 0.5n 1n 1n 8n 20n)")
        else:
            lines.append(f"V2 {gate_node} 0 DC {self.volts(sign * cell.gate)}{ac}")
        lines.append(f"V3 b 0 DC {self.volts(sign * cell.body)}")
        if cell.sweep is None:
            lines.append("R1 vdd d 1k")
        if cell.gate_resistor:
            lines.append(f"R2 gin g {cell.gate_resistor}")
        lines.append(f"M1 {drain_node} g 0 b card {' '.join(instance)}".rstrip())
        for name, bin_model in self.cards(cell, model):
            lines.append(f".model {name} {cell.polarity} (level=14")
            for start in range(0, len(bin_model), 6):
                lines.append("+ " + " ".join(bin_model[start:start + 6]))
            lines.append("+ )")
        lines.append(cell.tolerances())
        if cell.analysis == "op":
            lines.append(".op")
        elif cell.analysis == "dc":
            start, stop, step = cell.sweep
            lines.append(f".dc V1 {self.volts(sign * start)} {self.volts(sign * stop)} {self.volts(sign * step)}")
        elif cell.analysis == "ac":
            lines.append(f".ac {cell.frequency}")
        elif cell.analysis == "noise":
            lines.append(f".noise v(d) V2 {cell.frequency}")
        elif cell.analysis == "tran":
            lines.append(".tran 0.1n 20n 0 100p")
        lines.append(".end")
        return "\n".join(lines) + "\n"

    def released(self, cell, instance, model):
        """The rest of the deck of a transient from given node voltages (`uic`, with the same voltages by `.ic`): the gate and the body
        behind 100 kOhm, the drain behind 10 kOhm, 1 pF on each node."""
        sign = cell.sign()
        lines = [f"V2 gin 0 DC {self.volts(sign * cell.gate)}", f"V3 bin 0 DC {self.volts(sign * cell.body)}", "R1 vdd d 10k", "R2 gin g 100k", "R3 bin b 100k"]
        lines += [f"C{index} {node} 0 1e-12" for index, node in enumerate("dgb", 1)]
        lines.append(f"M1 d g 0 b card {' '.join(instance)}")
        lines += [f".model card {cell.polarity} (level=14", "+ " + " ".join(model), "+ )", cell.tolerances()]
        lines.append(".ic " + " ".join(f"v({node})={self.volts(sign * value)}" for node, value in zip("dgb", cell.initial)))
        return lines + [".options interp", ".tran 1n 200n 0 0.1n uic", ".end"]

    def released_model(self, cell, polarity, msl):
        """The twin of `released`."""
        sign = cell.sign()
        lines = [f"//! Twin of `{cell.case}.cir`: {cell.condition} ({self.MARK}).", "mod devices;", "use devices::*;",
                 "use std::spice::bsim::{Bsim4, MosfetPolarity};", "", f"module {self.camel(cell.case)}() {{"]
        lines += [f"    signal {node}: Electrical;" for node in ("vdd", "d", "gin", "g", "bin", "b")]
        lines += [f"    let v1 = Source {{ dc: {self.volts(sign * cell.drain)} }}(vdd, gnd);", f"    let v2 = Source {{ dc: {self.volts(sign * cell.gate)} }}(gin, gnd);",
                  f"    let v3 = Source {{ dc: {self.volts(sign * cell.body)} }}(bin, gnd);", "    let r1 = Resistor { r: 10000.0 }(vdd, d);",
                  "    let r2 = Resistor { r: 100000.0 }(gin, g);", "    let r3 = Resistor { r: 100000.0 }(bin, b);"]
        lines += [f"    let c{index} = Capacitor {{ c: 1e-12 }}({node}, gnd);" for index, node in enumerate("dgb", 1)]
        lines += ["    let m1 = Bsim4 {", f"        polarity: MosfetPolarity::{polarity},"] + [f"        {entry}," for entry in msl] + ["    }(d, g, gnd, b);", "}"]
        return "\n".join(lines) + "\n"

    def model(self, cell, msl):
        sign = cell.sign()
        polarity = "Nmos" if cell.polarity == "nmos" else "Pmos"
        if cell.initial:
            return self.released_model(cell, polarity, msl)
        lines = [f"//! Twin of `{cell.case}.cir`: {cell.condition} ({self.MARK}).", "mod devices;", "use devices::*;",
                 "use std::spice::bsim::{Bsim4, MosfetPolarity};", "", f"module {self.camel(cell.case)}() {{"]
        if cell.analysis == "tran":
            lines.insert(4, "use std::spice::source::{VoltageSource, pulse};")
        nodes = ["d", "g", "b"] if cell.sweep is not None else ["vdd", "d", "g", "b"]
        if cell.gate_resistor:
            nodes.append("gin")
        for node in nodes:
            lines.append(f"    signal {node}: Electrical;")
        gate_node = "gin" if cell.gate_resistor else "g"
        ac = ", ac: 1.0" if cell.analysis in ("ac", "noise") else ""
        drain_target = "d" if cell.sweep is not None else "vdd"
        lines.append(f"    let v1 = Source {{ dc: {self.volts(sign * cell.drain)} }}({drain_target}, gnd);")
        if cell.analysis == "tran":
            lines.append(f"    let v2 = VoltageSource({gate_node}, gnd) {{ waveform: pulse {{ v1: 0.0, v2: {self.volts(sign * cell.gate)}, td: 0.5e-9, "
                         "tr: 1e-9, tf: 1e-9, pw: Some(8e-9), per: Some(20e-9) } };")
        else:
            lines.append(f"    let v2 = Source {{ dc: {self.volts(sign * cell.gate)}{ac} }}({gate_node}, gnd);")
        lines.append(f"    let v3 = Source {{ dc: {self.volts(sign * cell.body)} }}(b, gnd);")
        if cell.sweep is None:
            resistor = "NoisyResistor" if cell.analysis == "noise" else "Resistor"
            lines.append(f"    let r1 = {resistor} {{ r: 1000.0 }}(vdd, d);")
        if cell.gate_resistor:
            lines.append(f"    let r2 = Resistor {{ r: {Values.literal(float(cell.gate_resistor.replace('Meg', 'e6').replace('k', 'e3')))} }}(gin, g);")
        if cell.bins:
            card = cell.card
            lines.append(f"    let m1 = binned_card({Values.literal(card['w'])}, {Values.literal(card['nf'])}, {card['wnflag']})(d, g, gnd, b);")
            lines.append("}")
            return "\n".join(lines[:5] + self.bin_function(cell, polarity, msl) + lines[5:]) + "\n"
        lines.append("    let m1 = Bsim4 {")
        lines.append(f"        polarity: MosfetPolarity::{polarity},")
        for entry in msl:
            lines.append(f"        {entry},")
        lines.append("    }(d, g, gnd, b);")
        lines.append("}")
        return "\n".join(lines) + "\n"

    def cards(self, cell, model):
        """The model cards of the deck: `card`, or `card.1`, `card.2`, ... with the entries of each bin."""
        if not cell.bins:
            return [("card", model)]
        return [(f"card.{index + 1}", model + [f"{name}={value}" for name, value in bin_card.items()])
                for index, bin_card in enumerate(cell.bins)]

    def bin_function(self, cell, polarity, msl):
        """The cards of the bins as aliases and the binning function of the twin (design 3.6 rules 1 and 4): the bin whose width
        range holds `w / nf` when `wnflag` is not 0, else `w`, as ngspice's `inpgmod.c` 281-300 chooses among `card.1`,
        `card.2`; the function binds its arguments on the alias it chooses."""
        placed = ("w", "nf", "l", "wnflag")
        lines = []
        for index, bin_card in enumerate(cell.bins):
            entries = [f"polarity: MosfetPolarity::{polarity}"] + [entry for entry in msl if entry.split(":")[0] not in placed]
            entries += [f"{name}: {Values.literal(value)}" for name, value in bin_card.items()]
            lines.append(f"/// The card `card.{index + 1}` of the deck.")
            lines.append(f"alias Card{index + 1} = Bsim4 {{ " + ", ".join(entries) + " };")
        lines += ["", "/// The bins `card.1` and `card.2` of the deck, chosen by `w / nf` when `wnflag` is not 0, else by `w` (ngspice-47",
                  "/// `inpgmod.c` 281-300).", "fn binned_card(w: f64, nf: f64, wnflag: i32) -> Bsim4 {",
                  "    let width = if wnflag != 0 { w / nf } else { w };"]
        length = Values.literal(cell.card["l"])
        first = cell.bins[0]
        lines.append(f"    if width >= {Values.literal(first['wmin'])} && width < {Values.literal(first['wmax'])} {{ Card1 {{ w, nf, l: {length}, wnflag }} }}")
        lines.append(f"    else {{ Card2 {{ w, nf, l: {length}, wnflag }} }}")
        lines += ["}", ""]
        return lines

    def quantities(self, cell):
        if cell.quantities is not None:
            return cell.quantities, cell.contract
        return {
            "op": (["v(d)"], "DC_VOLTAGE"),
            "dc": (["i(v1)"], "DC_CURRENT"),
            "ac": (["v(d)"], "AC_MAGNITUDE"),
            "noise": (["onoise", "onoise_total"], "NOISE"),
            "tran": (["v(d)"], "TRAN_VOLTAGE"),
        }[cell.analysis]

    def write(self, cells):
        self.directory.mkdir(parents=True, exist_ok=True)
        toml = ["# The parity matrix of the BSIM4 transistor (T123): the library's Bsim4 against ngspice-47's level 14.",
                f"# {self.MARK}.", ""]
        for cell in cells:
            instance, model, msl = self.entries(cell)
            (self.directory / f"{cell.case}.cir").write_text(self.netlist(cell, instance, model))
            (self.directory / f"{cell.case}.msl").write_text(self.model(cell, msl))
            quantities, contract = self.quantities(cell)
            toml += ["[[cell]]", f"condition = \"{cell.condition}\"", f"analysis = \"{cell.analysis}\"",
                     f"case = \"{cell.case}\"", "quantities = [" + ", ".join(f"\"{q}\"" for q in quantities) + "]",
                     f"contract = \"{contract}\"", ""]
        (self.directory / "matrix.toml").write_text("\n".join(toml))
        devices = ["//! The twins' own sources and resistors: the library's `Resistor` and `VoltageSource` are not placed here until",
                   "//! their phase closes.", "/// An ideal resistor.", "pub module Resistor(p: Electrical, n: Electrical) {",
                   "    r: f64 where r > 0.0;", "}", "analog for Resistor { i(p, n) +> v(p, n) / r; }", "",
                   "/// An ideal capacitor.", "pub module Capacitor(p: Electrical, n: Electrical) {",
                   "    c: f64 where c > 0.0;", "    /// The stored charge.", "    signal q: Charge;", "}", "analog for Capacitor {",
                   "    charge(q) +> c * v(p, n);", "    i(p, n) +> ddt(q);", "}", "",
                   "/// A resistor with its thermal noise: a white current of density `4 k T / r` beside its conductance.",
                   "pub module NoisyResistor(p: Electrical, n: Electrical) {", "    r: f64 where r > 0.0;", "}",
                   "analog for NoisyResistor {",
                   "    i(p, n) +> v(p, n) / r + white_noise(4.0 * BOLTZMANN_CONSTANT * temperature().unwrap_or(AMBIENT_TEMPERATURE) / r, \"thermal\");",
                   "}", "", "/// An independent voltage source: a DC value scaled by source stepping, plus a small-signal stimulus.",
                   "pub module Source(p: Electrical, n: Electrical) {", "    dc: f64 = 0.0;", "    ac: f64 = 0.0;", "}",
                   "analog for Source { v(p, n) +> dc * source_scale() + ac_stim(ac); }", ""]
        (self.directory / "devices.msl").write_text("\n".join(devices))


class Qa:
    """The CMC QA decks of ngspice's `tests/bsim4`: their card and their tests."""

    def __init__(self, page, directory, polarity):
        self.page = page
        self.polarity = polarity
        base = Path(directory) / polarity
        self.card = self.parse_card((base / "parameters" / f"{polarity}Parameters").read_text())
        self.tests = self.parse_tests((base / "qaSpec").read_text())

    def parse_card(self, text):
        card = {}
        for line in text.split("\n"):
            match = re.match(r"\+?\s*(\w+)\s*=\s*\(?\s*([-+0-9.eE]+)\s*\)?", line.strip())
            if match:
                card[match.group(1).lower()] = match.group(2)
        return card

    def parse_tests(self, text):
        tests, current = [], None
        for line in text.split("\n"):
            words = line.split()
            if not words:
                continue
            if words[0] == "test":
                current = {"name": words[1], "model": {}, "instance": {}}
                tests.append(current)
            elif current is None:
                continue
            elif words[0] in ("instanceParameters", "modelParameters"):
                for word in words[1:]:
                    if "=" in word:
                        name, value = word.split("=", 1)
                        current["instance" if words[0] == "instanceParameters" else "model"][name.lower()] = value
            elif words[0] in ("biases", "biasList", "biasSweep", "outputs", "freq", "temperature"):
                current[words[0]] = words[1:]
        return tests

    def msl_card(self, values):
        card = {}
        for ngspice, value in values.items():
            param = self.page.by_ngspice.get(ngspice)
            if param is None or ngspice == "version":
                continue
            kind = param.type_name()
            if kind == "i32":
                card[param.name] = str(int(float(value)))
            elif kind == "bool":
                card[param.name] = "true"
            else:
                card[param.name] = value
        return card

    @staticmethod
    def biases(words):
        found = {}
        for word in words or []:
            match = re.match(r"V\((\w)\)=(.*)", word)
            if match:
                found[match.group(1)] = match.group(2)
        return found

    def cells(self):
        cells = []
        for test in self.tests:
            card = self.msl_card({**self.card, **test["model"], **test["instance"]})
            name = test["name"]
            fixed = self.biases(test.get("biases"))
            listed = self.biases(test.get("biasList"))
            swept = self.biases(test.get("biasSweep"))
            temperatures = test.get("temperature", ["27"])
            case = f"qa_{self.polarity}_{name.lower()}"
            analysis = "dc" if name.startswith("dcSweep") else ("noise" if name.startswith("noise") else "ac")
            cell = Cell(case, f"the CMC QA test `{name}` of ngspice's tests/bsim4/{self.polarity}", analysis, card, self.polarity, None if temperatures[0] == "27" else temperatures[0])
            sign = cell.sign()
            values = {**fixed, **{key: value.split(",")[-1] for key, value in listed.items()}}
            cell.gate = abs(float(values.get("g", "1.2")))
            cell.body = sign * float(values.get("b", "0"))
            cell.drain = abs(float(values.get("d", "1.2")))
            if "d" in swept and analysis == "dc":
                start, stop, step = [abs(float(part)) for part in swept["d"].split(",")]
                cell.sweep = (start, stop, step)
                cell.drain = start
            if analysis in ("ac", "noise") and "freq" in test:
                cell.frequency = " ".join(test["freq"])
            if analysis == "ac":
                cell.gate_resistor = "1Meg"
                cell.quantities, cell.contract = ["v(g)", "v(d)"], "AC_MAGNITUDE"
            cells.append(cell)
        return cells


class Matrix:
    """The cells of the matrix."""

    def __init__(self, page, values, qa_directory, version="bsim4"):
        self.page = page
        self.values = values
        self.qa_directory = qa_directory
        self.version = version

    def probe(self, *names):
        return {name: self.values.value(self.page.by_name[name]) for name in names}

    def selectors(self):
        cells = []
        for name, choices in SELECTORS.items():
            for suffix, deck, settings in SELECTOR_DECKS.get(name, [("", {}, {})]):
                for choice in settings.get("choices", choices):
                    card = {**deck, name: str(choice)}
                    if name == "mtrlcompatmod":
                        card["mtrlmod"] = "1"
                    if name in ("igcmod", "igbmod"):
                        card["toxe"] = "1.2e-9"
                    analysis = settings.get("analysis", SELECTOR_ANALYSIS.get(name, "op"))
                    case = f"{name}_{suffix}_{choice}" if suffix else f"{name}_{choice}"
                    condition = f"{name} = {choice}" + (f", {suffix}" if suffix else "") + (" on a deck where it acts" if deck else "")
                    cell = Cell(case, condition, analysis, card, temperature=settings.get("temperature"))
                    cell.selector, cell.choice = name, choice
                    for attribute in ("body", "gate", "drain", "frequency", "bins"):
                        if attribute in settings:
                            setattr(cell, attribute, settings[attribute])
                    if "quantities" in settings:
                        cell.quantities, cell.contract = settings["quantities"]
                    if name in ("igcmod", "igbmod"):
                        cell.quantities, cell.contract = ["i(v2)", "i(v3)"], "DC_CURRENT"
                    cells.append(cell)
        return cells

    def geometry(self):
        cells = []
        for length in ("1e-7", "1e-6", "1e-5"):
            for width in ("5e-7", "1e-5"):
                cells.append(Cell(f"geometry_l{length.replace('-', 'm')}_w{width.replace('-', 'm')}", f"l = {length}, w = {width}", "op", {"l": length, "w": width}))
        cells.append(Cell("geometry_fingers", "four fingers, l = 1e-6, w = 1e-5", "op", {"l": "1e-6", "w": "1e-5", "nf": "4.0"}))
        cells.append(Cell("geometry_fingers_pmos", "a pmos of four fingers", "op", {"l": "1e-6", "w": "1e-5", "nf": "4.0"}, "pmos"))
        return cells

    def special(self):
        cells = []
        gate = Cell("gate_current", "the gate tunnelling of igcmod 1 and igbmod 1 through a thin oxide, with GIDL", "op",
                    {"igcmod": "1", "igbmod": "1", "toxe": "1.2e-9", "agidl": "1e-9", "bgidl": "2.3e9"})
        gate.quantities, gate.contract = ["i(v2)", "i(v3)"], "DC_CURRENT"
        cells.append(gate)
        cells.append(Cell("nqs_ac", "acnqsmod 1: the small-signal lag of the channel", "ac", {"acnqsmod": "1"}))
        stress = self.probe("sa", "sb", "sd", "saref", "sbref", "wlod", "ku0", "kvsat", "kvth0", "tku0", "llodku0",
                            "wlodku0", "llodvth", "wlodvth", "lku0", "wku0", "pku0", "lkvth0", "wkvth0", "pkvth0", "stk2",
                            "lodk2", "steta0", "lodeta0")
        stress["nf"] = "2.0"
        cells.append(Cell("stress", "the stress terms of sa, sb and, between two fingers, sd", "op", stress))
        proximity = self.probe("sca", "scb", "scc", "sc", "web", "wec", "kvth0we", "k2we", "ku0we", "scref")
        proximity["wpemod"] = "1.0"
        cells.append(Cell("well_proximity", "the well-proximity terms of wpemod 1", "op", proximity))
        binned = {"lmin": "5e-7", "lmax": "2e-6", "wmin": "5e-6", "wmax": "2e-5", "lvth0": "0.01", "wvth0": "0.02",
                  "pvth0": "0.001", "lu0": "0.001", "wu0": "0.002", "pu0": "0.0001", "lk1": "0.01", "wk1": "0.02"}
        cells.append(Cell("binned_card", "a binned card: length, width and area terms inside the bin", "op", binned))
        for polarity, sign in (("nmos", 1.0), ("pmos", -1.0)):
            values = (0.5, 0.8, -0.4)
            held = {name: Values.literal(sign * value) for name, value in zip(("icvds", "icvgs", "icvbs"), values)}
            cell = Cell(f"initial_conditions_{polarity}", "a transient from node voltages that are not the operating point: the instance ic (icvds, icvgs, icvbs) holds the drain, the gate and the "
                        "body in the operating point of the transient (uic, with the same node voltages by .ic), released through 10 kOhm and 100 kOhm into 1 pF on each node", "tran",
                        {"l": "1e-6", "w": "1e-5", **held}, polarity)
            cell.initial = values
            cell.quantities, cell.contract = ["v(d)", "v(g)", "v(b)"], "TRAN_VOLTAGE"
            cells.append(cell)
        cells.append(Cell("multiplier", "two transistors in parallel by m = 2", "op", {"m": "2.0", "l": "1e-7", "w": "1e-6"}))
        # a shared end of dmcg 0 under rgeomod 3: ngspice divides by zero and the source diffusion opens (b4geo.c 354-359)
        cells.append(Cell("shared_end_open", "geomod 3, rgeomod 3, rsh 50 and dmcg 0: the shared ends open", "op",
                          {"geomod": "3", "rgeomod": "3", "rsh": "50.0"}))
        # a geomod outside 0 to 10: ngspice warns and leaves the areas, perimeters and resistances zero (b4geo.c 150-151)
        outside = Cell("geomod_outside", "geomod 11 on the forward-biased layout of the geomod cells: no junction areas", "op",
                       {**LAYOUT, "nf": "3.0", "geomod": "11"})
        outside.body = FORWARD["body"]
        outside.quantities, outside.contract = FORWARD["quantities"]
        cells.append(outside)
        # a negative geomod: the areas and the end resistance are zero, the interior resistance stays (b4geo.c 165-180)
        negative = Cell("geomod_negative", "geomod -1 with nf 4, rsh 200 and dmcg 2e-7: the interior resistance alone", "op",
                        {**LAYOUT, "nf": "4.0", "rsh": "200.0", "dmcg": "2e-7", "geomod": "-1"})
        negative.quantities, negative.contract = ["i(v1)"], "DC_CURRENT"
        cells.append(negative)
        # the doping given in 1/m^3, which the model setter reads times 1e-6 (b4mpar.c 283-300)
        cells.append(Cell("doping_ndep_per_cubic_metre", "ndep = 2e23, given in 1/m^3: read as 2e17 1/cm^3", "op", {"ndep": "2e23"}))
        cells.append(Cell("doping_nsd_per_cubic_metre", "nsd = 3e26, given in 1/m^3: read as 3e20 1/cm^3, on a short channel", "op", {"nsd": "3e26", "l": "1e-7", "w": "1e-6"}))
        cells.append(Cell("doping_ngate_per_cubic_metre", "ngate = 5e25, given in 1/m^3: read as 5e19 1/cm^3, the poly depletion on", "op", {"ngate": "5e25"}))
        for temperature in ("-40", "27", "125"):
            label = temperature.replace("-", "minus")
            cells.append(Cell(f"temperature_{label}", f"the run at {temperature} C", "op", {"tnom": "27.0"}, temperature=temperature))
        cells.append(Cell("tnom_50", "a card extracted at tnom = 50 C, run at 27 C", "op", {"tnom": "50.0"}))
        cells.append(Cell("tnom_50_pmos", "a pmos card extracted at tnom = 50 C, run at 85 C", "op", {"tnom": "50.0"}, "pmos", "85"))
        return cells

    def qa(self):
        cells = []
        for polarity in ("nmos", "pmos"):
            cells += Qa(self.page, self.qa_directory, polarity).cells()
        for polarity in ("nmos", "pmos"):
            for temperature in ("-50", "150"):
                base = [cell for cell in Qa(self.page, self.qa_directory, polarity).cells() if cell.case.endswith("dcsweep_lw1")][0]
                base.case = f"{base.case}_{temperature.replace('-', 'minus')}"
                base.condition = f"{base.condition}, at {temperature} C"
                base.temperature = temperature
                cells.append(base)
        return cells

    def coverage(self):
        """The cells of the version's coverage table, and the one that sets the params no table entry names and no other cell sets."""
        cells = []
        for entry in json.loads((Path(__file__).parent / "coverage" / f"{self.version}.json").read_text()):
            condition = f"{entry['text']}: {', '.join(entry['held'])}"
            cell = Cell(entry["case"], condition, entry["analysis"], {**entry["card"], **entry["held"]})
            for attribute, value in entry["settings"].items():
                setattr(cell, attribute, value)
            cells.append(cell)
        return cells

    def at_rest(self, covered):
        """The cell of the params that move no answer of a solve, or no cell where there is none."""
        card = {}
        for param in self.page.params:
            if param.name in covered or param.name == "polarity" or param.type_name() == "i32":
                continue
            value = "true" if param.type_name() == "bool" else self.values.value(param)
            if value is not None:
                card[param.name] = value
        return [Cell("coverage_at_rest", f"params that move no answer of a solve: {', '.join(card)}", "op", card)] if card else []

    @staticmethod
    def moves(param, value):
        """Whether `value` sets `param` to something other than its default."""
        default = param.default()
        if default is None:
            return True
        try:
            return float(default) != float(value)
        except ValueError:
            return default != value

    def cells(self):
        cells = self.selectors() + self.geometry() + self.special() + self.qa() + self.coverage()
        covered = set()
        for cell in cells:
            for name, value in cell.card.items():
                if self.moves(self.page.by_name[name], value):
                    covered.add(name)
        return cells + self.at_rest(covered)


if __name__ == "__main__":
    page = Page(sys.argv[1])
    values = Values(page, json.load(open(sys.argv[2])))
    cells = Matrix(page, values, sys.argv[3]).cells()
    Writer(page, values, sys.argv[4]).write(cells)
    print(f"{len(cells)} cells")
