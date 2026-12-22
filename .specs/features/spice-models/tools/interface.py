#!/usr/bin/env python3
"""Writes the interface page of a family of `std::spice` from the model map (`models/<family>.md`) and the rules of
design section 3. It decides nothing the rules leave open by itself: every such point is a row of `DECISIONS` below, with
its reason, and is printed in the page under "Decisions taken".

    python3 tools/interface.py jfet            # interface/jfet.md (Jfet, Jfet2)
    python3 tools/interface.py mesfet          # interface/mesfet.md
    python3 tools/interface.py bipolar         # interface/bipolar.md
    python3 tools/interface.py mosfet          # interface/mosfet.md

A param's declaration follows design 3.3 and 3.4: a real with a constant default is `f64 = default`; a real whose
default ngspice computes, or whose "given" flag the setup reads, is `Option<f64>` (the model task narrows it to `f64`
where the read changes no value, and says so in its notes); an integer that selects is `i32`; a flag is `bool`; the
vectors `ic` are the scalar params that already exist (design 3.9, `ic-vector`).
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# The unit of each ngspice name, `-` for a pure number. A name that two devices use for different quantities has a
# `device.name` entry first.
UNITS = """
a:- abet:- acbar:V acgam:1/V ad:m^2 af:- afn:- ag:- ahc:- ai:- alpha:- area:- areab:- areac:- as:m^2 astar:A/(m^2~K^2)
b:- beta:A/V^2 betatce:%/K bex:- bf:- bfn:- br:- bv:V
c10:- cbd:F cbs:F cds:F cf:F cgd:F cgs:F cgbo:F/m cgdo:F/m cgso:F/m cgdmax:F cgdmin:F cj:F/m^2 cjsw:F/m cjo:F cjc:F cje:F cjs:F
ck1:- ck2:- cm1:- cm2:- cm3:- cas:F cn:- ctc:1/K cte:1/K cts:1/K cth:J/K cthj:J/K
d:m d1:m d2:m del:m delf:- delfo:- delta:- deltad:m derating:W/K dt:K du:m
eg:eV eta:- eta1:- eta2:- epsi:F/m ebbe:- ea:eV
fc:- fcrbi:- fgds:- flo:- fgeo:- favl:1/m
gamma:V^0.5 gamma1:V^0.5 gamm:- gatemod:- gdsnoi:- ggr:S
hfeta:- hfe1:- hfe2:- hfg1:- hfg2:- hfgam:-
ibc:A ibd:A ibe:A ibv:A ic_max:A ib_max:A id_max:A idr_max:A ikf:A ikp:A ikr:A irb:A is:A isc:A iscs:A ise:A isp:A iss:A itf:A itss:A isrr:-
js:A/m^2 js1d:A/m^2 js1s:A/m^2 js2d:A/m^2 js2s:A/m^2
kappa:1/V kc:- kf:- kp:A/V^2 klambda:- kmu:- knmax:- ks:- ksubthres:- kv:- kvto:-
l:m lambda:1/V lambda0:1/V lambda1:1/V^2 lambdahf:1/V ld:m lfg1:- lfg2:- lfgam:-
m:- m1d:- m1s:- m2d:- m2s:- mc:- me:- mj:- mjsw:- ms:- msc:- msf:- mt1:- mt2:- mtriode:- mu:cm^2/(V~s) mu1:cm^2/(V~s) mu2:cm^2/(V~s) mv1:- mvst:- mxi:-
n:- nbv:- nc:- nd:1/m^3 ndelta:1/m^2 ndu:1/m^3 ne:- neff:- nf:- nfp:- nfs:1/(cm^2~V) nkf:- nlev:- nmax:1/m^2 nr:- nrd:- nrs:- ns:- nss:1/cm^2 nsub:1/cm^3 nv:- nvth:-
p:- pb:V pc:V pd:m pe:V phi:V phib:J phib1:J/K ps:m pd_max:W ptf:deg
q:- qco:C qtf:- quasimod:-
rb:Ω rbm:Ω rc:Ω rco:Ω rd:Ω rds:Ω re:Ω rf:Ω rg:Ω rgd:Ω rgs:Ω ri:Ω rq:- rs:Ω rsh:Ω/□ rtc1:1/K rtc2:1/K^2 rth:K/W rth0:K/W rthca:K/W rthjc:K/W rth_ext:K/W
sigma:- sigma0:- subs:- subshift:V
t0:s talpha:K taud:s taug:s tc:- tcv:V/K tcvth:V/K td:K te_max:K teta0:1/K teta1:1/K^2 tf:s th:m theta:1/V tlambda:1/K tmu:- tnf:- tnom:°C
tpg:- tr:s trb1:1/K trb2:1/K^2 trc1:1/K trc2:1/K^2 trd1:1/K trd2:1/K^2 tre1:1/K tre2:1/K^2 trg1:1/K trg2:1/K^2 trm1:1/K trm2:1/K^2 trs1:1/K trs2:1/K^2
ts:K tsf:s tt:s tvto:V/K tk:K tox:m
u0:cm^2/(V~s) ucrit:V/cm uexp:- vaf:V var:V vbc_max:V vbd:V vbe_max:V vbefwd:V vbcfwd:V vbi:V vce_max:V vds_max:V vgd_max:V vgdr_max:V vgs_max:V vgsr_max:V vsub_max:V vsubfwd:V
vj:V vjc:V vje:V vjs:V vlim:V/m vmax:m/s vo:V vp:V vpt:V vq:V vrt:V vs:m/s vsg:V vsigma:V vsigmat:V vst:V vt0:V vt1:V vt2:V vto:V vtf:V vtotc:V/K
w:m wd:m wsp:- xc:- xcjc:- xchi:- xd:m xi:- xj:m xl:m xtb:- xtf:- xti:- xtm0:- xtm1:- xtm2:- xw:m
z:- zeta:- zs:- temp:°C dtemp:K ic-vds:V ic-vgs:V icvds:V icvgs:V icvbs:V icvbe:V icvce:V ver:- di:m a1:- a2:- vg:V input_delta:-
"""

# the units that differ by device
DEVICE_UNITS = {
    "mos1.tcv": "-", "bjt.tf": "s", "bjt.td": "s", "mes.alpha": "1/V", "mesa.alpha": "1/V", "hfet1.p": "-", "jfet.b": "-", "jfet2.xi": "-",
    "jfet.vtotc": "V/K", "jfet2.vtotc": "V/K", "jfet.tcv": "V/K", "bjt.vo": "V", "bjt.vq": "V", "bjt.ptf": "deg", "mesa.td": "K", "mesa.ts": "K",
    # the mobility of the MESA and HFET devices is in SI (`hfettemp.c` 80: `GCHI0 = CHARGE * W * TMU / L`), and the temperature
    # coefficients follow from `TMU = MU - KMU * dT` and the like
    "mesa.mu": "m^2/(V s)", "hfet1.mu": "m^2/(V s)", "hfet2.mu": "m^2/(V s)",
    "hfet1.kmu": "m^2/(V s K)", "hfet2.kmu": "m^2/(V s K)", "hfet1.kvto": "V/K", "hfet2.kvto": "V/K",
    "hfet1.klambda": "1/(V K)", "hfet2.klambda": "1/(V K)",
}


NGSPICE = Path("/var/tmp/ngspice-47-src/src/spicelib/devices")

# the setup file, the model-parameter file, the parameter table, the field prefix of the devices whose setup sets defaults
SETUP_FILES = {
    "mes": ("mes/messetup.c", "mes/mesmpar.c", "mes/mes.c", "MES"),
    "mesa": ("mesa/mesasetup.c", "mesa/mesamparam.c", "mesa/mesa.c", "MESA"),
    "hfet1": ("hfet1/hfetsetup.c", "hfet1/hfetmpar.c", "hfet1/hfet.c", "HFETA"),
    "hfet2": ("hfet2/hfet2setup.c", "hfet2/hfet2mpar.c", "hfet2/hfet2.c", "HFET2"),
}

# the parameters whose card the setup never defaults: ngspice zero-allocates the model, so a card without them reads 0
ZERO_ALLOCATED = {("hfet1", "gatemod"), ("hfet1", "rg")}


def setup_defaults(key):
    """The default the setup file of device `key` gives each model parameter, as written in C: `{ngspice name: text}`; a
    default that depends on the polarity is `a for Nhfet, b for Phfet`."""
    if key not in SETUP_FILES:
        return {}
    setup, mpar, table = (NGSPICE / name for name in SETUP_FILES[key][:3])
    prefix = SETUP_FILES[key][3]
    constants = {}
    for match in re.finditer(r'\bIOP\w*\(\s*"(\w+)"\s*,\s*(\w+)', table.read_text()):
        constants[match.group(2)] = match.group(1)
    fields = {}
    for match in re.finditer(r"case\s+(\w+)\s*:\s*(?:\n\s*)?(?:/\*.*?\*/\s*)?[^;]*?\b" + prefix + r"(\w+?)Given\s*=", mpar.read_text()):
        fields.setdefault(match.group(2).lower(), match.group(1))
    text = setup.read_text()
    marks = list(re.finditer(r"if\s*\(\s*!\s*model->" + prefix + r"(\w+?)Given\s*\)", text))
    found = {}
    for index, mark in enumerate(marks):
        end = marks[index + 1].start() if index + 1 < len(marks) else text.find("loop through all the instances", mark.end())
        chunk = text[mark.end():end if end > 0 else len(text)]
        if "for (here" in chunk or "for(here" in chunk:
            chunk = chunk.split("for (here")[0].split("for(here")[0]
        values = [value.strip() for value in re.findall(r"=\s*([^;=]+);", chunk)]
        name = constants.get(fields.get(mark.group(1).lower(), ""))
        if not values or name is None:
            continue
        found[name] = values[0] if len(values) == 1 or not re.search(r"NHFET", chunk) else f"{values[0]} for Nhfet, {values[1]} for Phfet"
    return found


class Row:
    """One row of a table of `models/<family>.md`."""

    def __init__(self, msl, ngspice, typ, default, given, meaning):
        self.msl, self.ngspice, self.typ, self.default, self.given, self.meaning = msl, ngspice, typ, default.strip("`"), given, meaning


class Device:
    """One `## ` section of `models/<family>.md`."""

    def __init__(self, key, title):
        self.key, self.title = key, title
        self.instance, self.model, self.header, self.keywords, self.aliases = [], [], {}, [], []


def parse(family):
    """The devices of `models/<family>.md`."""
    devices, device, table = {}, None, None
    for line in (ROOT / "models" / f"{family}.md").read_text().split("\n"):
        heading = re.match(r"^## `([^`]+)`: (.*)$", line)
        if heading:
            device = Device(heading.group(1), heading.group(2))
            devices[device.key] = device
            continue
        if device is None:
            continue
        if line.startswith("**Instance parameters"):
            table = device.instance
        elif line.startswith("**Model parameters"):
            table = device.model
        elif line.startswith("Type keywords"):
            device.keywords = re.findall(r"`([^`]+)`", line.split(":", 1)[1])
        elif line.startswith("Aliases ngspice accepts"):
            device.aliases = re.findall(r"`([^`]+)`", line.split(":", 1)[1])
        header = re.match(r"^\| ([A-Za-z ]+) \| (.+) \|$", line)
        if header and table is None:
            device.header[header.group(1).strip()] = header.group(2).strip()
        row = re.match(r"^\| `([^`]+)` \| `([^`]+)` \| ([^|]+) \| ([^|]*) \| ([^|]+) \| ([^|]*) \|$", line)
        if row and table is not None and row.group(1) != "MSL name":
            table.append(Row(*[group.strip() for group in row.groups()]))
    return devices


def units():
    """The table of units by ngspice name."""
    table = {}
    for item in UNITS.split():
        name, unit = item.split(":", 1)
        table[name] = "—" if unit == "-" else unit.replace("~", " ")
    return table


UNIT_TABLE = units()


def unit_of(device, row):
    """The unit of a row: the device's own entry, then the table of names, then the words of the meaning."""
    name = row.ngspice
    if f"{device}.{name}" in DEVICE_UNITS:
        unit = DEVICE_UNITS[f"{device}.{name}"]
        return "—" if unit == "-" else unit
    if device in COMPACT_FAMILIES:
        return compact_unit(device, row)
    if name in UNIT_TABLE:
        return UNIT_TABLE[name]
    meaning = row.meaning.lower()
    for words, unit in (("coefficient", "—"), ("exponent", "—"), ("temperature", "K"), ("voltage", "V"), ("potential", "V"), ("current", "A"), ("resistance", "Ω"), ("capacitance", "F"), ("time", "s"), ("length", "m"), ("width", "m")):
        if words in meaning:
            return unit
    return None


def number(text):
    """An MSL float literal for ngspice's default text, or None when the text is an expression."""
    text = text.strip()
    if re.fullmatch(r"[-+]?(\d+\.?\d*|\.\d+)([eE][-+]?\d+)?", text):
        value = float(text)
        shown = repr(value)
        return shown.replace("e+", "e") if "e" in shown else shown
    return None


# a name read as a selector or a count: an integer in ngspice
SELECTORS = {"nlev", "tlev", "tlevc", "quasimod", "tpg", "gatemod", "level", "qbm", "tunode", "cfbe", "flcomp", "flcono", "flnqs", "flsh", "selft", "subs"}

# ngspice names that are no param: the module, the flag of the thermal module, the read-only type
EXCLUDED_NAMES = {"level", "version", "vers", "vref", "thermal", "type", "vdmos"}

# the param names ngspice has that the library renames (design 3.2 rule 2)
RENAMES = {("mos6", "ps"): "ps_sat", ("mesa", "m"): "m_knee", ("hfet1", "m"): "m_knee", ("hfet2", "m"): "m_knee", ("vdmos", "m"): "mj", ("mos1", "as"): "as_", ("mos2", "as"): "as_", ("mos3", "as"): "as_",
           ("mos6", "as"): "as_", ("mos9", "as"): "as_", ("vdmos", "as"): "as_"}

# the polarity enum and keywords of each device (spec, `22.13` rule 9)
POLARITY = {
    "jfet": ("JfetPolarity", ["Njf", "Pjf"]), "jfet2": ("JfetPolarity", ["Njf", "Pjf"]), "mes": ("MesfetPolarity", ["Nmf", "Pmf"]), "mesa": ("MesfetPolarity", ["Nmf", "Pmf"]),
    "hfet1": ("HfetPolarity", ["Nhfet", "Phfet"]), "hfet2": ("HfetPolarity", ["Nhfet", "Phfet"]), "bjt": ("BjtPolarity", ["Npn", "Pnp"]),
    "mos1": ("MosfetPolarity", ["Nmos", "Pmos"]), "mos2": ("MosfetPolarity", ["Nmos", "Pmos"]), "mos3": ("MosfetPolarity", ["Nmos", "Pmos"]),
    "mos6": ("MosfetPolarity", ["Nmos", "Pmos"]), "mos9": ("MosfetPolarity", ["Nmos", "Pmos"]), "vdmos": ("VdmosPolarity", ["Vdmosn", "Vdmosp"]),
}


SETUP_DEFAULTS = {key: setup_defaults(key) for key in SETUP_FILES}


def setup_default(device, row, table):
    """The default the setup file of the device gives a model param, as written in C, or None."""
    if table != "model" or device.key not in SETUP_DEFAULTS:
        return None
    defaults = SETUP_DEFAULTS[device.key]
    for name in (row.ngspice, "vto" if row.ngspice == "vt0" else row.ngspice):
        if name in defaults:
            return defaults[name]
    return None


def declare_from_setup(device, row, table, name):
    """The declaration of a model param whose default the setup file of the device sets (a row of a device the setup
    defaults), or None when the row is not one: the setup's constant is the default (design 3.4 rule 1); a default that
    depends on the polarity or on the run stays an `Option`, with the setup's text in the given-ness."""
    text = setup_default(device, row, table)
    if (device.key, row.ngspice) == ("hfet1", "rg") and text is None and row.given != "default":
        return name, "`f64 = 0.0`", "default (the setup does not set it: ngspice zero-allocates the model and reads `rg != 0`, `hfettemp.c` 36, `hfetsetup.c` 295; a card without it is 0)", "none"
    if (device.key, row.ngspice) in ZERO_ALLOCATED and text is None and row.given != "default":
        return name, "`i32 = 0`", "default (the setup does not set it: ngspice zero-allocates the model, `hfetload.c` 275 reads `gatemod == 0`; there is no error for a card without it)", "none"
    if text is None or row.given == "default":
        return None
    product = re.fullmatch(r"([\d.eE+-]+)\*([\d.eE+-]+)", text)
    if product:
        text = f"{float(product.group(1))} * {product.group(2)}"
    file = SETUP_FILES[device.key][0].split("/")[-1]
    shown = number(text) or (text if product else None)
    if shown is not None and row.typ == "integer":
        return name, f"`i32 = {int(float(shown))}`", f"default (set by `{file}`)", "none"
    if shown is not None:
        return name, f"`f64 = {shown}`", f"default (set by `{file}`)", "none"
    return name, "`Option<f64>`", f"computed (`{file}`: `{text}`)", "none"


def declare(device, row, table):
    """The `(type and default, given-ness, where)` of a row, and the name the param takes."""
    name = RENAMES.get((device.key, row.ngspice), row.msl) if table == "model" or row.ngspice in ("as", "ps") else row.msl
    if row.ngspice == "as" and table == "instance":
        name = "as_"
    from_setup = declare_from_setup(device, row, table, name)
    if from_setup is not None:
        return from_setup
    ngspice, typ, default = row.ngspice, row.typ, row.default
    note = {"default": "default", "computed default": "computed", "given-ness read": "option", "unresolved": "option", "flag": "flag"}[row.given]
    if typ == "flag":
        return name, "`bool = false`", "flag", "none"
    if ngspice == "temp":
        return name, "`Option<f64>`", "option", "none"
    if ngspice == "dtemp":
        return name, "`f64 = 0.0`", "default", "none"
    if ngspice == "tnom":
        return name, "`f64 = 27.0`", "computed (ngspice: the run's nominal temperature, design 3.4 rule 6)", "none"
    if ngspice == "m" and table == "instance":
        return name, "`Option<f64>`", "option", "none"
    if device.key == "bjt" and ngspice == "subs":
        return name, "`Option<i32>`", "computed (1 for `Npn`, -1 for `Pnp`; any other value is replaced by it, as `bjtsetup.c` does)", "none"
    if typ == "integer":
        shown = number(default)
        if shown is not None and ngspice in SELECTORS | {"nlev"}:
            return name, f"`i32 = {int(float(shown))}`", "default", "the values the model accepts (the model task writes the range)"
        if shown is not None:
            return name, f"`i32 = {int(float(shown))}`", "default", "none"
        return name, "`i32`, required", "unresolved: required", "none"
    shown = number(default)
    if row.given == "default" and shown is not None:
        return name, f"`f64 = {shown}`", "default", "none"
    return name, "`Option<f64>`", note, "none"


def meaning_of(row):
    """The sentence of a row: ngspice's own description, ended with a full stop."""
    text = row.meaning.strip()
    for wrong, right in (("volrage", "voltage"), ("capactance", "capacitance"), ("moblity", "mobility"), ("Moblity", "Mobility"), ("subtreshold", "subthreshold"), ("Exitivation", "Activation"), ("juntion", "junction")):
        text = text.replace(wrong, right)
    if not text:
        return "No description in ngspice's parameter table; the quantity the load function reads under this name."
    return text[0].upper() + text[1:] + ("" if text.endswith(".") else ".")


# the rows whose unit, meaning or given-ness the generic rules cannot state: what the setup and temperature files do with them
ROW_OVERRIDES = {
    ("bjt", "tlev"): {"unit": "—", "meaning": "Selects the law of the temperature dependence of the currents and the gain (`bjttemp.c` 166-290): 0 and 1 the SPICE law, `is` by `exp(factlog)` (the energy gap and `xti`), the gain by `(T/tnom)^xtb` at 0 and by `1 + xtb ΔT` at 1; 3 the power laws `is^(1 + tis1 ΔT + tis2 ΔT²)` (and `tise`, `tisc`, `tiss` for the leakage and substrate currents); the gain by its own `tbf1`, `tbf2`, `tbr1`, `tbr2` when one is given. 2 selects no current law (the gain factor is unset, ngspice reads an unset variable): the module accepts 0, 1 and 3."},
    ("bjt", "tlevc"): {"unit": "—", "meaning": "Selects the law of the temperature dependence of the junction capacitances and potentials (`bjttemp.c` 260-310): 0 the SPICE law (`pbo`, `gmaold`, `gmanew` of the band-gap factor), 1 the linear laws `cje (1 + cte ΔT)`, `vje - tvje ΔT` (likewise `ctc`, `tvjc`, `cts`, `tvjs`); any other value leaves the capacitances and potentials at their values at `tnom`."},
    ("bjt", "quasimod"): {"unit": "—", "meaning": "Selects whether the quasi-saturation parameters follow the temperature (`bjttemp.c` 216): 1 gives `rco` (by `cn`), `vo` (by `d`) and `gamma` (by `xti` and the gap `vg`) their temperature laws; any other value keeps them at their values at `tnom`. Its table text in ngspice is a copy of `tlev`'s; it does not enable the quasi-saturation set (`rco` given does)."},
    ("bjt", "rco"): {"given": "option: given enables the quasi-saturation set (`bjtload.c` 507 reads `BJTintCollResistGiven`); a value under 0.01 is clamped to 0.01 (`bjtsetup.c` 163), so a card without `rco` has no quasi-saturation and the internal collector resistance of 0.01 Ω"},
    ("mos1", "kp"): {"given": "computed: from `u0` (600 left out) and `tox` as `u0 cox 1e-4` only when `tox` is given and non-zero (`mos1temp.c` 61-70); otherwise 2e-5"},
    ("mos2", "kp"): {"given": "computed: `tox` is 1e-7 left out (`mos2temp.c` 62), so `u0 cox 1e-4` always (`u0` 600 left out)"},
    ("mos3", "kp"): {"given": "computed: `tox` is 1e-7 left out (`mos3set.c` 133), so `u0 cox 1e-4` always (`u0` 600 left out)"},
    ("mos9", "kp"): {"given": "computed: `tox` is 1e-7 left out (`mos9set.c` 133), so `u0 cox 1e-4` always (`u0` 600 left out)"},
    ("mos6", "kc"): {"given": "computed: `0.5 u0 cox 1e-4` (`u0` 600 left out) only when `tox` is given and non-zero (`mos6temp.c` 60-70); otherwise 5e-5. Level 6 has no `kp`"},
}


def table_of(device, rows, table, extra=()):
    """The markdown lines of the table of a module's params."""
    lines = ["| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |", "| --- | --- | --- | --- | --- | --- | --- |"]
    skipped = []
    for row in rows:
        if row.typ == "real vector" or row.ngspice in EXCLUDED_NAMES or (device.key, row.ngspice) in EXCLUDED_ROWS:
            skipped.append(row)
            continue
        name, declaration, given, where = DECLARATION_OVERRIDES.get((device.key, row.ngspice), declare(device, row, table))
        shared = next((other for other in device.model if other.ngspice == row.ngspice), None) if table == "instance" else None
        if "required" in declaration and shared is not None and (device.key, row.ngspice) not in DECLARATION_OVERRIDES:
            name, declaration, given, where = declare(device, shared, "model")
            given = f"{given} (the instance value overrides the model's, one param: design 3.2 rule 3)"
        unit = unit_of(device.key, row)
        if unit is None:
            unit = "—"
        meaning = meaning_of(row)
        override = ROW_OVERRIDES.get((device.key, row.ngspice), {})
        unit, meaning, given = override.get("unit", unit), override.get("meaning", meaning), override.get("given", given)
        lines.append(f"| `{name}` | `{row.ngspice}` | {declaration} | {unit} | {meaning} | {given} | {where} |")
    return lines, skipped


def section(device, module, ports, intro, extra_rows=()):
    """The text of one module's section."""
    shown = ", ".join(port.split(":")[0] for port in ports.split(", "))
    out = [f"## `{module}({shown})`", "", intro, ""]
    keyword = POLARITY.get(device.key)
    rows_text, skipped = table_of(device, device.instance, "instance")
    model_text, skipped_model = table_of(device, device.model, "model")
    seen = {line.split("|")[1] for line in rows_text[2:]}
    body = rows_text + [line for line in model_text[2:] if line.split("|")[1] not in seen]
    if keyword:
        enum, variants = keyword
        body.insert(2, f"| `polarity` | {', '.join(f'`{k}`' for k in device.keywords)} | `{enum} = {enum}::{variants[0]}` | — | The type keyword of the model card: {', '.join(f'`{k}`' for k in device.keywords)}. | default (ngspice has no default: the card names one) | none |")
    if device.key == "mesa":
        body.insert(3, "| `level` | `level` | `MesaLevel = MesaLevel::Level2` | — | The MESA level: 2, 3 or 4, one table for the three. | default (ngspice: 2) | none |")
    body.extend(extra_rows)
    out.extend(body)
    out.append("")
    return out, skipped + skipped_model


EXCLUSIONS = {
    "ic-vector": "`ic` (the vector of initial conditions)",
    "level-version": "`level`, `version`, `vers`, `vref`",
    "model-keyword": "the keyword that names the device",
    "type-keyword": "the type keywords",
    "thermal-flag": "`thermal`",
}


def exclusions(devices):
    """The section of the ngspice parameters with no param, for `devices`."""
    out = ["## Ngspice parameters with no param", "", "| ngspice | Device | Row of design section 3.9 |", "| --- | --- | --- |"]
    for device in devices:
        rows = device.instance + device.model
        if any(r.typ == "real vector" for r in rows) and device.key not in IC_VECTORS:
            icnames = ", ".join(f"`{row.msl}`" for row in device.instance if row.msl.startswith("icv")) or ", ".join(f"`{name}`" for name, _ in IC_SCALARS.get(device.key, ()))
            out.append(f"| `ic` (the vector of initial conditions) | {device.key} | `ic-vector`: the scalar params {icnames} |")
        names = {r.ngspice for r in rows}
        if device.key == "mesa":
            names.discard("level")
        if names & {"level", "version", "vers", "vref"}:
            out.append(f"| {', '.join('`%s`' % n for n in sorted(names & {'level', 'version', 'vers', 'vref'}))} | {device.key} | `level-version`: the module |")
        if device.keywords:
            out.append(f"| {', '.join('`%s`' % k for k in device.keywords)} | {device.key} | `type-keyword`: the param `polarity` |")
        if "thermal" in names:
            out.append(f"| `thermal` | {device.key} | `thermal-flag`: the `...SelfHeating` module |")
        out.append(f"| `sens_*` | {device.key} | `sens` |")
    out.extend(compact_exclusions(devices))
    out.append("")
    return out


INTROS = {
    "jfet": "ngspice: element `J`, `.model ... njf|pjf`, level 1 (`jfet/`). Shichman-Hodges channel with the gate junction as two diodes; `rd` and `rs` above zero give the internal drain and source nodes (design 5.1).",
    "jfet2": "ngspice: element `J`, `.model ... njf|pjf level=2` (`jfet2/`). The Parker-Skellern model: the charge-control equations of the short-channel device with the thermal and drain-feedback relaxations; its parameter table differs from `Jfet`'s (design 3.1 rule 1).",
    "mes": "ngspice: element `Z`, `.model ... nmf|pmf level=1` (`mes/`). The Statz GaAs MESFET: the saturation voltage parameter `alpha`, the doping tail `b`, the gate junction as a diode; `rd` and `rs` above zero give the internal nodes.",
    "mesa": "ngspice: element `Z`, `.model ... nmf|pmf level=2|3|4` (`mesa/`). The Ytterdal MESA model: one table for the three levels, so `level` is the enum param `MesaLevel` (design 3.1 rule 2); its nodes: the primes of drain, source and gate and the two gate-junction nodes.",
    "hfet1": "ngspice: element `Z`, `.model ... nhfet|phfet level=5` (`hfet1/`). The Cappy HFET with the dual-junction gate: `m1d`, `m2d`, `m1s`, `m2s` are the exponents of the gate-drain and gate-source junctions.",
    "hfet2": "ngspice: element `Z`, `.model ... nhfet|phfet level=6` (`hfet2/`). The HFET with a charge-control channel of its own; its parameter table is not `Hfet1`'s.",
    "bjt": "ngspice: element `Q`, `.model ... npn|pnp`, level 1 (`bjt/`). The Gummel-Poon model with the extensions of ngspice (`nkf`, the quasi-saturation set `rco`, `vo`, `gamma`, `qco`, the temperature coefficients). The substrate is a port (`s`, design 3.1 rule 5); `rc`, `re`, `rb` above zero give the internal collector, emitter and base nodes, and the substrate junction hangs from the collector or from the base by `subs`.",
    "vdmos": "ngspice: element `M`, `.model ... vdmos|vdmosn|vdmosp` (`vdmos/`). The power MOSFET on the level-1 channel with the body diode, the gate-drain and drain-source capacitances and the quasi-saturation of the drift region. Ports `d, g, s`; `VdmosSelfHeating` below adds the thermal ports `tj, tcase`.",
    "mos1": "ngspice: element `M`, `.model ... nmos|pmos level=1` (`mos1/`). Shichman-Hodges with the Meyer gate capacitances; `rd`, `rs` (or `rsh` with `nrd`, `nrs`) give the internal drain and source nodes.",
    "mos2": "ngspice: element `M`, `level=2` (`mos2/`). The Grove-Frohman model with the saturation voltage from the solution of a quartic, the narrow-channel and short-channel corrections, and the Meyer capacitances.",
    "mos3": "ngspice: element `M`, `level=3` (`mos3/`). The semi-empirical short-channel model: `eta`, `theta`, `kappa`, `delta` and the Meyer capacitances.",
    "mos6": "ngspice: element `M`, `level=6` (`mos6/`). The N-th power law model; ngspice has no noise and no AC entry for it (design 5.2: the library has AC by construction and no noise).",
    "mos9": "ngspice: element `M`, `level=9` (`mos9/`). The modified level-3 model with the Meyer capacitances.",
}

PORTS = {"jfet": "d: Electrical, g: Electrical, s: Electrical", "bjt": "c: Electrical, b: Electrical, e: Electrical, s: Electrical", "mos": "d: Electrical, g: Electrical, s: Electrical, b: Electrical"}
MODULES = {"vdmos": "Vdmos", "jfet": "Jfet", "jfet2": "Jfet2", "mes": "Mesfet", "mesa": "Mesa", "hfet1": "Hfet1", "hfet2": "Hfet2", "bjt": "Bjt", "mos1": "Mos1", "mos2": "Mos2", "mos3": "Mos3", "mos6": "Mos6", "mos9": "Mos9"}

PAGES = {
    "jfet": {"title": "jfet", "namespace": "std::spice::jfet", "devices": ["jfet", "jfet2"], "source": "jfet", "task": "T55"},
    "mesfet": {"title": "mesfet", "namespace": "std::spice::mesfet", "devices": ["mes", "mesa", "hfet1", "hfet2"], "source": "mesfet", "task": "T55"},
    "bipolar": {"title": "bipolar", "namespace": "std::spice::bipolar", "devices": ["bjt"], "source": "bipolar", "task": "T62"},
    "mosfet": {"title": "mosfet", "namespace": "std::spice::mosfet", "devices": ["mos1", "mos2", "mos3", "mos6", "mos9", "vdmos"], "source": "mosfet", "task": "T67"},
}


def ports_of(key):
    """The ports of a module of the device `key`."""
    if key in COMPACT_PORTS:
        return COMPACT_PORTS[key]
    if key == "vdmos":
        return PORTS["jfet"]
    if key.startswith("mos"):
        return PORTS["mos"]
    return PORTS["bjt"] if key == "bjt" else PORTS["jfet"]


def render(name, notes):
    """The text of the page `name`."""
    page = PAGES[name]
    devices = parse(page["source"])
    chosen = [devices[key] for key in page["devices"]]
    out = [f"# Interface page: {page['title']} (`{page['namespace']}`)", "",
           f"The page of the family `{page['title']}`: one section per module, one row per param. Written by {page['task']} from design 3, `interface-review.md`, `models/{page['source']}.md` and `models/parameters.tsv`, and the ngspice-47 setup, temperature and parameter files of each device, by `tools/interface.py` (the rules it applies are the list under \"Decisions taken\"). Columns as in `passive.md`: *Param* is the MSL name, *ngspice* the ngspice name, *Unit* is `—` for a pure number.", ""]
    for device in chosen:
        text, skipped = section(device, MODULES[device.key], ports_of(device.key), INTROS[device.key], STRUCTURAL_ROWS.get(device.key, ()))
        out.extend(text)
        out.extend(variant_sections(device.key))
        if device.key == "vdmos":
            out.extend(["## `VdmosSelfHeating(d, g, s, tj, tcase)`", "",
                        "The same params as `Vdmos` (the table above, row for row); the module exists because a carrier port is never optional (design 3.1 rule 4). It computes the temperature from `device_kelvin(...) + potential(tj)` and gives the dissipated power to `tj`; `rthjc`, `rthca`, `cthj`, `rth_ext`, `derating` are the thermal network of the model and are read by this module only.", ""])
    out.extend(exclusions(chosen))
    out.append("## Decisions taken")
    out.append("")
    icnames = ", ".join(f"`{row.msl}`" for row in chosen[0].instance if row.msl.startswith("icv")) or ", ".join(f"`{name}`" for name, _ in IC_SCALARS.get(chosen[-1].key, ()))
    common = [note.replace("{example}", EXAMPLE[name]).replace("{icnames}", icnames) for note in COMMON]
    if any(device.key in IC_VECTORS for device in chosen):
        vectors = ", ".join(f"`{device.key}`" for device in chosen if device.key in IC_VECTORS)
        note = f"**`ic`** of {vectors} is the param `ic: Option<[f64; N]>` under ngspice's own name, its elements in ngspice's order (ngspice's table has no scalar initial condition for them; design 3.9 `ic-vector`, ruling 2026-12-22): given, each branch is held at its element in the operating point of a transient (section 16 H7)."
        common = [note if c.startswith("**`ic` and its vectors**") and not icnames else c for c in common]
        if icnames:
            common.append(note)
    for index, note in enumerate(common + notes, 1):
        out.append(f"{index}. {note}")
    out.append("")
    return "\n".join(out)


# the example of rule 1 each family gives, from its own setup and temperature files
EXAMPLE = {
    "jfet": "ngspice's `xti` of the JFET adds a `pow` term only when it is given, so its default of 3 is not a default",
    "mesfet": "the `phib` of `Mesa` and `Hfet1` is `0.5 q` by the setup, and `tf` is the temperature of the run, so neither is a constant",
    "bipolar": "ngspice's `rco` enables the quasi-saturation set only when it is given (`bjtload.c` 507), and `subs` is replaced by the polarity's default, so neither is a constant",
    "mosfet": "ngspice's `kp` is computed from `u0` and `tox` when it is not given, so its default of 2e-5 is not a default",
}


COMMON = [
    "**A real whose default is a constant and whose given-ness the setup does not read is `f64 = default`** (design 3.4 rule 1). **A real whose \"given\" flag the setup reads, whose default ngspice computes, or that has no default is `Option<f64>`** (rules 2 to 4): {example}; the model task narrows an `Option` to `f64` where the read changes no value, and writes that in its notes.",
    "**Selectors and counts are `i32`**, with the range the model accepts written by the model task as a `where` (design 3.3); flags are `bool`.",
    "**`polarity`** is the enum of ngspice's type keywords, default the first (the n-type); ngspice has no default, the model card always names one (spec 22.13 rule 9).",
    "**`tnom`** is `f64 = 27.0` degrees Celsius, ngspice's built-in nominal temperature (design 3.4 rule 6); `temp` and `dtemp` are as in the passive page (design 3.7 rule 1); `m` is `Option<f64>`, left out `multiplicity()`, else 1 (rule 4).",
    "**`ic` and its vectors** are the scalar params {icnames} of the table: given, the branch is held at the value in the operating point of a transient (section 16 H7).",
    "**The `where` column is `none` where ngspice's setup and temperature functions return no error for the parameter**; the model task adds the `where`s of the errors it finds when it reads the setup (design 3.5 rule 1) and lists them in its notes.",
    "**Units** come from ngspice's manual and the load function: where ngspice's parameter table gives no description, the row says so and the unit is the one the quantity has in the equation that reads it.",
]


FAMILY_NOTES = {
    "jfet": [
        "**`Jfet2` is a module of its own** (design 3.1 rule 1: `level=2` selects another table). The Parker-Skellern equations are `Jfet2`'s; its params `hfe1`, `hfe2`, `hfg1`, `hfg2`, `lfg1`, `lfg2`, `acgam` have no description in ngspice's table and are the coefficients of `jfet2load.c` that the model task names.",
        "**`vtotc`, `betatce` and `xti` are `Option<f64>`**: `jfettemp.c` reads their given-ness (`vtotc` given selects `vto + vtotc ΔT` over `vto - tcv ΔT`; `betatce` given selects `beta 1.01^(betatce ΔT)` over `beta (T / tnom)^bex`; `xti` given adds the `pow` term).",
    ],
    "bipolar": [
        "**`subs` is `Option<i32>`**: left out it is 1 (vertical) for an `npn` and -1 (lateral) for a `pnp`; any other value is replaced by that default, as `bjtsetup.c` does (design 3.5 rule 2).",
        "**`areab` and `areac`** are `Option<f64>`, left out the emitter `area`.",
        "**The quasi-saturation set `rco`, `vo`, `gamma`, `qco`, `vg`, `cn`, `d`** is part of this module; ngspice enables it when `rco` is given (`bjtload.c` 507 reads `BJTintCollResistGiven`; `bjtsetup.c` 163 raises a value under 0.01 to 0.01), so `rco` is an `Option<f64>` and a card that gives it, even as 0, has the set.",
        "**`tlev` and `tlevc` carry the laws of the temperature equations as `i32`** with no unit: `tlev` 0, 1 and 3 select the laws of the currents and the gain, `tlevc` 0 and 1 those of the junction capacitances and potentials (the table of the rows `tlev`, `tlevc`); `quasimod` selects whether the quasi-saturation set follows the temperature.",
    ],
    "mesfet": [
        "**`area` is an instance param** as in the JFET; ngspice's alias `m` of `area` for the MESFET is not a param (design 3.2 rule 1).",
        "**`Mesa` carries `level` as the enum `MesaLevel`** (levels 2, 3, 4 share one table, design 3.1 rule 2); the params of level-specific equations are `Option` or defaulted as the map says and the model task lists, per level, which it reads.",
        "**`m` of `Mesa`, `Hfet1`, `Hfet2` is the model's knee exponent and is `m_knee`**; the instance `m` is the multiplier (design 3.2 rule 2).",
        "**`Hfet1` and `Hfet2` are modules of their own**: ngspice's levels 5 and 6 have different tables. `Hfet1`'s `gatemod` is an `i32` selector, 0 when the card does not give it (ngspice zero-allocates the model and `hfetload.c` 275 tests `gatemod == 0`).",
        "**The defaults the setup sets** (`messetup.c`, `mesasetup.c`, `hfetsetup.c`, `hfet2setup.c`) are read from the C files by the tool (`setup_defaults`): a constant is the param's default and the param is `f64 = value` (design 3.4 rule 1; the table lists each, e.g. `klambda`, `kmu`, `kvto`, `kappa` 0, `eta1` 2, `d2` 0.2 µm); a default that depends on the polarity (`vt0` 0.15 or -0.15, `eta` 1.28 or 1.4, `mu`, `vs` of `Hfet1` and `Hfet2`) or on the run (`tf` the temperature of the run, `tlambda` and `teta0` the sentinel `DBL_MAX` that `mesatemp.c` replaces, `phib` 0.5 q) keeps the `Option<f64>` and the table's given-ness column states the setup's text.",
    ],
    "mosfet": [
        "**`Vdmos` has the model `m` renamed `mj`** (the body-diode grading) and keeps the instance `m` as the multiplier; its `vdmos`, `vdmosn`, `vdmosp` keywords are the enum `VdmosPolarity`.",
        "**Which of `vto`, `kp`, `gamma`, `phi` is computed when left out**, per level (`mos*temp.c`, `mos*set.c`); each is `Option<f64>` and the body computes it in ngspice's order. `Mos1`: only when `tox` is given and non-zero (`mos1temp.c` 61): then `kp = u0 cox 1e-4` (`u0` 600 left out) and, when `nsub` is given and above 1.45e16 cm^-3, `phi` from `nsub`, `gamma` from `nsub` and `cox`, `vto` from `phi`, `gamma`, `nss`, `tpg`; with `tox` left out or 0 none is computed and `kp` is 2e-5. `Mos6`: the same, but its transconductance is `kc = 0.5 u0 cox 1e-4` (default 5e-5), and it has no `kp`. `Mos2`, `Mos3`, `Mos9`: `tox` is 1e-7 left out (`mos2temp.c` 62, `mos3set.c` 133, `mos9set.c` 133), so `kp` is always computed from `u0` (600 left out) and `phi`, `gamma`, `vto` from `nsub` when it is given (above 1.45e16 cm^-3, `ni` at the temperature in `Mos3`).",
        "**The model's `ps` of level 6 is `ps_sat`** and the instance `ps` is the source perimeter (design 3.2 rule 2); `as` is `as_`.",
        "**`l` and `w` are `Option<f64>`**: left out they are ngspice's built-in `defl` and `defw` (100 µm), written in the body (design 3.4 rule 6); `ad` and `as_` are `Option<f64>`, left out 0.",
        "**The Meyer capacitances and the bulk junctions** are shared functions of the family (T68); `mjsw` and `cjsw` follow the table.",
    ],
}


# ---- the compact families: `soi` (T128) and `hisim` (T137) ----

# the devices whose units come from the tables below and the binning rule, not from the generic table of names
COMPACT_FAMILIES = {"bsim3soi_fd": "soi", "bsim3soi_dd": "soi", "bsim3soi_pd": "soi", "bsimsoi": "soi", "soi3": "soi", "hisim2": "hisim", "hisimhv1": "hisim", "hisimhv2": "hisim"}

# the unit of each base name of the SOI devices, from the BSIM3SOI 2.x and BSIMSOI 4.4 manuals and the load functions
# (`~` is a space); a binned name `l<base>`, `w<base>`, `p<base>` takes the unit of the base times m, m, m^2
SOI_UNITS = """
a0:- a1:1/V a2:- ab:m^2 abjtii:- abp:- acde:m/V ad:m^2 adice0:- ados:- aebcp:m^2 aely:V/m af:- agbcp:m^2 agbcp2:m^2 agbcpd:m^2
agidl:1/Ω agisl:1/Ω ags:1/V ahli:- ahlid:- aigbcp2:(F~s^2/g)^0.5/m aigc:(F~s^2/g)^0.5/m aigsd:(F~s^2/g)^0.5/m aii:1/V
alpha0:m/V alpha1:1/V alphagb1:1/V alphagb2:1/V as:m^2 asd:- at:m/s b0:m b1:m bdos:- beta0:V beta1:- beta2:V betabjt:- betaexp:-
betagb1:1/V^2 betagb2:1/V^2 bf:- bg0sub:eV bgidl:V/m bgisl:V/m bigbcp2:(F~s^2/g)^0.5/(m~V) bigc:(F~s^2/g)^0.5/(m~V) bigsd:(F~s^2/g)^0.5/(m~V)
bii:V binunit:- bjtoff:- capmod:- cbd:F cbjtii:m^2/V cbs:F cdsbs:- cdsc:F/m^2 cdscb:F/(V~m^2) cdscd:F/(V~m^2) cf:F/m cfrcoeff:-
cgbbo:F/m cgbdo:F/m cgbso:F/m cgdl:F/m cgdo:F/m cgeo:F/m cgfbo:F/m cgfdo:F/m cgfso:F/m cgidl:V^3 cgisl:V^3 cgsl:F/m cgso:F/m
chibeta:1/K chid:- chid1:- chifb:V/K chiphi:V/K cigbcp2:1/V cigc:1/V cigsd:1/V cii:- cit:F/m^2 cj:F/m^2 cjswg:F/m cjswgd:F/m
ckappa:V clc:m cle:- csdesw:F/m csdmin:F/m^2 csf:- ct:J/K ct1:J/K ct2:J/K ct3:J/K ct4:J/K cta:J/(K~m^2) cth0:J/K ddmod:-
debug:- delp:V delta:V delta0:- deltal:- deltavox:V deltaw:- delvt:V delvto:V dii:V dk2b:1/m dlbg:m dlc:m dlcb:m dlcig:m drout:-
dsi:kg/m^3 dsub:- dtoxcv:m dvbd0:- dvbd1:- dvt:- dvt0:- dvt0w:1/m dvt1:- dvt1w:1/m dvt2:1/V dvt2w:1/V dvtp0:m dvtp1:1/V dvtp2:m^dvtp3
dvtp3:- dvtp4:1/V dwb:m/V^0.5 dwbc:m dwc:m dwg:m/V easub:eV ebg:eV ebjtii:1/V edl:m ef:- egidl:V egisl:V em:V/m eot:m epsrgate:-
epsrox:- epsrsub:- esatii:V/m eta:- eta0:- etab:1/V etad:- etad1:- etsi:m eu:- fbjtii:- fbody:- fc:- fdmod:- fgidl:V fgisl:V
fmin:m fnoimod:- fprout:V/m^0.5 frbody:- gamma:V^0.5 gamma1:V^0.5 gamma2:V^0.5 gammab:V^0.5 gbmin:S gidlmod:- icvbs:V icvds:V
icvgbs:V icvgfs:V icves:V icvps:V icvgs:V idbjt:A/m^2 iddif:A/m^2 idrec:A/m^2 idtun:A/m^2 igcmod:- igmod:- iiimod:- is:A is1:A
isbjt:A/m^2 isdif:A/m^2 isrec:A/m^2 istun:A/m^2 js:A/m^2 js1:A/m^2 k:- k1:V^0.5 k1b:- k1w1:m k1w2:m k2:- k2b:- k3:- k3b:1/V kb1:-
kb3:- kbjt1:m/V keta:1/V ketas:V kf:- kgidl:V kgisl:V kox:W/(m~K) kp:A/V^2 kt1:V kt1l:V~m kt2:- ku0:m kvsat:m kvth0:V~m l:m
lambda:1/V lbjt0:m ld:m ldif0:- leffeot:m lii:- lint:m ll:m^lln llc:m^lln lln:- llodku0:- llodvth:- lm:m lm1:- lm2:- ln:m
lodeta0:- lodk2:- lpe0:m lpeb:m lw:m^lwn lwc:m^lwn lwl:m^(lwn+lln) lwlc:m^(lwn+lln) lwn:- lx:m m:- mbjtii:- mexp:- minv:-
minvcv:- mj:- mjswg:- mjswgd:- mobmod:- moin:- moinfd:- mtrlmod:- mxc:- nbc:- nbjt:- nch:1/cm^3 ndif:- ndiode:- ndioded:- nf:-
nfactor:- ngate:1/cm^3 ngcon:- ngidl:V ni0sub:1/cm^3 nigc:- nlev:- nlx:m noff:- nofffd:- noia:- noib:- noic:- noif:- noimod:-
nplus:1/cm^3 nqfb:1/cm^2 nqff:1/cm^2 nrb:- nrd:- nrecf0:- nrecf0d:- nrecr0:- nrecr0d:- nrs:- nsd:1/cm^3 nseg:- nssb:1/cm^2
nssf:1/cm^2 nsub:1/cm^3 ntnoi:- ntox:- ntrecf:- ntrecr:- ntun:- ntund:- off:- pahli:- pahlid:- paramchk:- pb:V pbswg:V pbswgd:V
pclm:- pd:m pdbcp:m pdiblc1:- pdiblc2:- pdiblcb:1/V pdits:1/V pditsd:1/V pditsl:1/m phi:V phig:eV pigcd:- poxedge:- prt:Ω~μm
prwb:1/V^0.5 prwg:1/V ps:m psbcp:m pvag:- rbdb:Ω rbody:Ω/□ rbodymod:- rbsb:Ω rbsh:Ω/□ rd:Ω rdsmod:- rdsw:Ω~μm rdw:Ω~μm
rdwmin:Ω~μm rgatemod:- rgidl:1/V rgisl:1/V rhalo:Ω/□ rnoia:- rnoib:- rs:Ω rsh:Ω/□ rshg:Ω/□ rsw:Ω~μm rswmin:Ω~μm rt:K/W
rt1:K/W rt2:K/W rt3:K/W rt4:K/W rta:K~m^2/W rth0:K~m/W sa:m saref:m sb:m sbref:m sd:m shmod:- shsi:J/(kg~K) sigma:- sii0:1/V
sii1:1/V sii2:- siid:1/V soimod:- steta0:m stk2:m tauexp:- tauf:s taur:s tb:m tbgasub:eV/K tbgbsub:K tbox:m tcjswg:1/K tcjswgd:1/K
temp:°C tempeot:°C theta:1/V tii:- tku0:- tnodeout:- tnoia:- tnoib:- tnoimod:- tnom:°C tob:m tof:m tox:m toxm:m toxp:m toxqm:m
toxref:m tpbswg:V/K tpbswgd:V/K tpg:- tsi:m tt:s tvbci:- u0:m^2/(V~s) ua:m/V ua1:m/(V~K) ub:(m/V)^2 ub1:(m/V)^2/K uc:1/V
uc1:1/(V~K) ucs:- ucste:1/K ud:- ud1:- ute:- vabjt:V vbci:V vbd_max:V vbdr_max:V vbm:V vbs0fd:V vbs0pd:V vbs_max:V vbsa:V vbsr_max:V
vbsusr:V vbx:V vddeot:V vdex:V vds_max:V vdsatii0:V vecb:V version:- vevb:V vfb:V vfbb:V vfbf:V vgb1:V vgb2:V vgb_max:V vgbr_max:V
vgd_max:V vgdr_max:V vgs_max:V vgsr_max:V vgstcvmod:- voff:V voffcv:V vofffd:V voxh:V vp:V vrec0:V vrec0d:V vsat:m/s vsce:V vsdfb:V
vsdth:V vtex:V vth0:V vto:V vtun0:V vtun0d:V w:m w0:m w0flk:m weffeot:m wint:m wl:m^wln wlc:m^wln wln:- wlod:m wlodku0:- wlodvth:-
wminv:m wminvcv:m wr:- wth0:m ww:m^wwn wwc:m^wwn wwl:m^(wwn+wln) wwlc:m^(wwn+wln) wwn:- xbjt:- xdif:- xdifd:- xgl:m xgw:m xj:m
lwr:m wwr:m pwr:m^2 xpart:- xrcrg1:- xrcrg2:- xrec:- xrecd:- xt:m xtun:- xtund:-
"""

# the unit of each name of the HiSIM devices whose ngspice description carries none, from the HiSIM2 2.8 and HiSIM_HV
# manuals and the equations that read the name; a description with a `[unit]` gives its own
HISIM_UNITS = """
ad:m^2 as:m^2 bs1:A~m/V^2 bs2:V byptol:- cit:F/(cm^2) cjsw:F/m cjswd:F/m cjswgd:F/m cjswgs:F/m cjsws:F/m
coadov:- coddlt:- codep:- codfm:- coerrrep:- coflick:- cogidl:- coign:- coiigs:- coiprv:- coisti:- coisub:- coldrift:- conqs:- coovlp:- coovlps:- copprv:- coqovsm:- coqy:- corbnet:- cordrift:- corecip:- corg:- corsrd:- coselfheat:- cosubnode:- cosym:- cotemp:- cothrml:-
cth0:J/K cvdsover:- ddltict:- ddltmax:- ddltslp:1/μm ddrift:m depeta:- depleak:- depleakl:- depleaklp:- depvtmp:1/K dtemp:K eg0:eV falph:- fn1:- fn2:- fn3:- fvbs:- gbmin:S gdl:- gdld:μm gdlp:-
ibpc1:Ω ibpc1l:- ibpc1lp:- ibpc2:1/V info:- isbreak:A kappa:- l:m lbinn:- ldrift:m level:- ll:- lld:m lln:- lmax:m lmin:m lover:m lpext:m mj:- mjsw:- mjswg:- mphdfm:- muecb0lp:- muecb1lp:-
mueph1:cm^2/(V~s) muephl:- muephl2:- muephs:- muephw:- muephw2:- muepld:μm mueplp:- mueplp2:- muepsp:- muepwd:μm muepwp:- muepwp2:- mueslp:- muesrl:- muesrw:- muesti1:- muesti2:- muesti3:- mueswp:-
ndepm:1/m^3 ndepml:- ndepmlp:- nf:- nfalp:cm~s nftrp:1/(eV~cm^3) ngcon:- ninvdl:- ninvdlp:- njsw:- noise:- nover:1/cm^3 novers:1/cm^3 npext:1/cm^3 npextw:- npextwp:- npextwpe:- nrd:- nrs:- nsubcmax:1/cm^3 nsubcw:- nsubcw2:- nsubcwp:- nsubcwp2:- nsubcwpe:-
nsubp0:1/cm^3 nsubpfac:- nsubpl:μm nsubpsti1:- nsubpsti2:m nsubpsti3:- nsubpw:- nsubpwp:- nsubpwpe:- nsubsub:1/cm^3 nsubwp:- off:- ovmag:V ovslp:- pd:m powrat:- prattemp1:1/K prattemp2:1/K^2 ps:m pt2:1/V pt4:1/V^2 pt4p:- ptl:1/V ptlp:- ptp:-
qdftvd:- qovsm:- qyrat:- rbdb:Ω rbpb:Ω rbpd:Ω rbps:Ω rbsb:Ω rd20:- rd21:- rd22:1/V rd22d:- rd23:- rd23l:- rd23lp:- rd23s:- rd23sp:- rd24:1/V rd25:- rd26:- rdict1:- rdict2:- rdov11:- rdov12:- rdov13:- rdrbb:- rdrbbtmp:1/K
rdrcar:m rdrcx:- rdrdjunc:m rdrdl1:m rdrdl2:- rdrmue:cm^2/(V~s) rdrmuel:- rdrmuelp:- rdrmuetmp:- rdrqover:- rdrvmax:cm/s rdrvmaxl:- rdrvmaxlp:- rdrvmaxw:- rdrvmaxwp:- rdrvtmp:m/(s~K) rds:Ω~m rdslp1:- rdslp2:- rdsp:- rdtemp1:1/K rdtemp2:1/K^2
rdvb:1/V rdvd:1/V rdvdl:- rdvdlp:- rdvds:- rdvdsp:- rdvdsub:- rdvdtemp1:1/K rdvdtemp2:1/K^2 rdvg11:V rdvg12:- rdvsub:- rshg:Ω/□ rth0:K~m/W rth0nf:- rth0r:- rth0w:- rth0wp:- rthtemp1:1/K rthtemp2:1/K^2 rwell:Ω sca:- scb:- scc:- scp21:V scp22:V^-1/4
show:- slg:m slgl:- slglp:- sub1l:- sub1lp:- sub2l:- svbs:- svbsl:- svbslp:- svds:- svgs:- svgsl:- svgslp:- svgsw:- svgswp:- tcjbd:1/K tcjbdsw:1/K tcjbdswg:1/K tcjbs:1/K tcjbssw:1/K tcjbsswg:1/K tndep:m vbd_max:V vbdr_max:V vbisub:V vbs_max:V vbsr_max:V vds_max:V version:-
vfbover:V vgb_max:V vgbr_max:V vgd_max:V vgdr_max:V vgs_max:V vgsr_max:V vthsti:V vtmp:V w:m wbinn:- wcisbkd:- wcisbks:- web:m wec:m wjs0d:- wjs0s:- wjs0swd:- wjs0sws:- wl:- wl1:- wl1p:- wl2:- wl2p:- wld:m wln:- wmax:m wmin:m wnjd:- wnjs:- wnsubcsti1:- wnsubcsti2:- wnsubcsti3:- wvdiffjd:- wvdiffjs:- wvth0:V~μm xgl:m xgw:m xwdld:m
loverld:m cvbk:- depmue0:cm^2/(V~s) depmue1:- depmueback0:cm^2/(V~s) depmueback1:- depvmax:cm/s depvdsef1:- depvdsef2:- depmueph0:- depmueph1:- depbb:- depmuetmp:-
"""

# the SOI3 names whose unit is not the BSIM one: STAG's mobility is in cm^2/(V s) (`soi3temp.c` reads `u0 * 1e-4`), its
# `lambda` a length per volt (`soi3load.c` 1524-1536: `ld = lambda Vmx`, `Y = 1 + ld / EffectiveLength`)
DEVICE_UNITS.update({"soi3.u0": "cm^2/(V s)", "soi3.lambda": "m/V", "soi3.rt": "K/W", "soi3.ct": "J/K", "soi3.vfbf": "V", "soi3.vfbb": "V", "soi3.nsub": "1/cm^3", "soi3.tb": "m", "soi3.tof": "m", "soi3.tob": "m"})


def unit_table(text):
    """A table `{name: unit}` of `name:unit` words, `-` a pure number and `~` a space."""
    table = {}
    for item in text.split():
        name, unit = item.split(":", 1)
        table[name] = "—" if unit == "-" else unit.replace("~", " ")
    return table


COMPACT_UNITS = {"soi": unit_table(SOI_UNITS), "hisim": unit_table(HISIM_UNITS)}


DEVICE_ROWS = {}


def device_rows(key):
    """The rows of the device `key` by ngspice name, read once from its family's map."""
    if key not in DEVICE_ROWS:
        for device in parse(COMPACT_FAMILIES[key]).values():
            DEVICE_ROWS[device.key] = {row.ngspice: row for row in device.instance + device.model}
    return DEVICE_ROWS[key]


def binned_base(row):
    """The base name of a binning row (`Length dependence of vth0` is `lvth0`), and its kind `l`, `w` or `p`; else None."""
    match = re.match(r"(Length|Width|Cross-term|X-term) dependence", row.meaning)
    if match is None or len(row.ngspice) < 2 or row.ngspice[0] not in "lwp":
        return None
    return row.ngspice[1:], row.ngspice[0]


def scaled(unit, factor):
    """`unit` times `factor` (`m`, `m^2`, `µm^lbinn`), written so the product reads unambiguously."""
    if unit == "—":
        return factor
    if "/" in unit or " " in unit:
        return f"({unit}) {factor}"
    return f"{unit} {factor}"


def compact_unit(device, row):
    """The unit of a row of an SOI or HiSIM device: the description's own `[unit]`, the family table, or the binning rule
    over the base name; the generic table and the words of the meaning last."""
    family = COMPACT_FAMILIES[device]
    table = COMPACT_UNITS[family]
    bracket = re.search(r"\[([^\]]*)\]", row.meaning)
    if bracket and family == "hisim":
        return bracket.group(1).strip() or "—"
    if row.ngspice in table:
        return table[row.ngspice]
    binned = binned_base(row)
    if binned is not None:
        base, kind = binned
        base_row = device_rows(device).get(base)
        base_unit = compact_unit(device, base_row) if base_row is not None and binned_base(base_row) is None else None
        if base_unit is not None:
            if family == "hisim":
                exponent = {"l": "µm^lbinn", "w": "µm^wbinn", "p": "µm^(lbinn+wbinn)"}[kind]
                return scaled(base_unit, exponent)
            return scaled(base_unit, "m^2" if kind == "p" else "m") + " (µm with `binunit` 1)"
    if row.ngspice in UNIT_TABLE:
        return UNIT_TABLE[row.ngspice]
    return None


POLARITY.update({key: ("MosfetPolarity", ["Nmos", "Pmos"]) for key in ("bsim3soi_fd", "bsim3soi_dd", "bsim3soi_pd", "bsimsoi", "hisim2", "hisimhv1", "hisimhv2")})
POLARITY["soi3"] = ("Soi3Polarity", ["Nsoi", "Psoi"])

# the rows of the SOI and HiSIM devices that are no param, by the device and the ngspice name (the reason is in `exclusions`)
EXCLUDED_ROWS = {("bsim3soi_pd", "tnodeout"), ("bsimsoi", "tnodeout"), ("bsim3soi_pd", "ddmod"), ("hisimhv1", "cosubnode"), ("hisimhv2", "cosubnode")}

# the declarations the generic rules of `declare` cannot state
DECLARATION_OVERRIDES = {
    ("hisim2", "noise"): ("noise", "`i32 = 1`", "default (`hsm2set.c` 130 sets it to 1 whatever the card says: it changes nothing)", "none"),
    ("hisimhv1", "noise"): ("noise", "`i32 = 1`", "default (`hsmhvset.c` 74 sets it to 1 whatever the card says: it changes nothing)", "none"),
    ("hisimhv2", "noise"): ("noise", "`i32 = 1`", "default (`hsmhv2set.c` sets it to 1 whatever the card says: it changes nothing)", "none"),
    ("hisimhv2", "coldrift"): ("coldrift", "`i32 = 1`", "default (`hsmhv2set.c` 183 sets it to 1 whatever the card says and warns when it is given: it changes nothing)", "none"),
    ("hisim2", "show"): ("show", "`i32 = 0`", "default (ngspice zero-allocates the model; `hsm2ld.c` 117 prints the physical values for the values it names: no equation reads it)", "none"),
    ("hisimhv1", "show"): ("show", "`i32 = 0`", "default (ngspice zero-allocates the model; `hsmhvld.c` 56 prints the physical values: no equation reads it)", "none"),
    ("hisimhv2", "show"): ("show", "`i32 = 0`", "default (ngspice zero-allocates the model; `hsmhv2ld.c` 98 prints the physical values: no equation reads it)", "none"),
}

# `Hisim2` follows `hsm2set.c`: a param the setter defaults when not given is `T = default`; one whose given-ness changes an
# equation is an `Option` (ruling 2026-12-22, R4)
for name in ("rbpb", "rbpd", "rbps", "rbdb", "rbsb"):
    DECLARATION_OVERRIDES[("hisim2", name)] = (name, "`f64 = 50.0`", f"default (`hsm2set.c` 445-449 sets the model's 50.0 when not given; the instance value overrides the model's, `hsm2set.c` 854-858, one param: design 3.2 rule 3)", "none")
DECLARATION_OVERRIDES.update({
    ("hisim2", "mphdfm"): ("mphdfm", "`f64 = -0.3`", "default (`hsm2set.c` 454 sets the model's -0.3 when not given; the instance value overrides the model's, `hsm2set.c` 868, one param: design 3.2 rule 3)", "none"),
    ("hisim2", "copprv"): ("copprv", "`i32 = 1`", "default (`hsm2set.c` 149; with `codep` 1 the setup sets it to 0 whether given or not, 524 and 782-785, so its given-ness changes nothing)", "none"),
    ("hisim2", "corecip"): ("corecip", "`i32 = 1`", "default (`hsm2set.c` 166; with `codep` 1 the setup sets it to 0 whether given or not, 523 and 778-781, so its given-ness changes nothing)", "none"),
})
ROW_OVERRIDES.update({
    ("hisim2", "temp"): {"unit": "°C", "meaning": "Instance temperature, in degrees Celsius (spec 22.13 rule 10): ngspice's table says [K], but `hsm2set.c` 1010 adds 273.15 to it; read only when given (`hsm2temp.c` 539-544), else the circuit temperature plus `dtemp`."},
    ("hisim2", "tnom"): {"unit": "°C", "meaning": "Nominal temperature, in degrees Celsius (spec 22.13 rule 10): ngspice's table says [K], but `hsm2set.c` 1246 adds 273.15 to it.", "given": "default (`hsm2set.c` 439 sets 27 when not given, not the run's nominal temperature)"},
    ("hisimhv1", "tnom"): {"unit": "°C", "meaning": "Nominal temperature, in degrees Celsius (spec 22.13 rule 10): ngspice's table says [K], but `hsmhvset.c` 1445 adds 273.15 to it.", "given": "default (`hsmhvset.c` 360 sets 27 when not given, not the run's nominal temperature)"},
    ("hisimhv2", "tnom"): {"unit": "°C", "meaning": "Nominal temperature, in degrees Celsius (spec 22.13 rule 10): ngspice's table says [K], but `hsmhv2set.c` 1723 adds 273.15 to it.", "given": "default (`hsmhv2set.c` 450 sets 27 when not given, not the run's nominal temperature)"},
})

# `Bsim4Soi`: the first-iteration seed of `off` and the out-of-range selectors (b4soild.c 581-631, b4soiset.c)
ROW_OVERRIDES.update({
    ("bsimsoi", "off"): {"given": "flag; the first iteration starts every voltage at 0 instead of the guess vgs = type vth0 + 0.1 (`b4soild.c` 581-631)"},
    ("bsimsoi", "soimod"): {"given": "default (the instance value overrides the model's when it is in range, one param: design 3.2 rule 3; out of range ngspice keeps the model's value for an instance value, `b4soiset.c` 2243-2249, and sets 0 for a model value, 155-160, with the warning \"has been set to its default value: 0\": the module sets 0)"},
    ("bsimsoi", "rgatemod"): {"given": "default (the instance value overrides the model's when it is in range, one param: design 3.2 rule 3; out of range ngspice keeps the model's value for an instance value, `b4soiset.c` 2369-2375, and sets 0 for a model value, 164-170, with the warning \"has been set to its default value: 0\": the module sets 0)"},
    ("bsimsoi", "rbodymod"): {"given": "default (the instance value overrides the model's when it is in range, one param: design 3.2 rule 3; out of range ngspice keeps the model's value for an instance value, `b4soiset.c` 2411-2416, and sets 0 for a model value, 208-213, with the warning \"has been set to its default value: 0\": the module sets 0)"},
})

INTROS.update({
    "bsim3soi_pd": "ngspice: element `M`, `.model ... nmos|pmos level=57` (`bsim3soi_pd/`). BSIM3SOI 2.2.3, partially depleted: the floating or contacted body with its diode, bipolar, recombination, tunnelling, GIDL and impact-ionization currents, the gate tunnelling current, self-heating and the charges of each `capmod`. The equations are written once in the private module `Bsim3SoiPdDevice(d, g, s, e, p, b, t)`; the six terminal lists ngspice accepts are the public modules below.",
    "bsim3soi_fd": "ngspice: element `M`, `.model ... nmos|pmos level=55` (`bsim3soi_fd/`). BSIM3SOI 2.1, fully depleted. The equations are written once in the private module `Bsim3SoiFdDevice(d, g, s, e, p, b, t)`; the six terminal lists are the public modules below.",
    "bsim3soi_dd": "ngspice: element `M`, `.model ... nmos|pmos level=56` (`bsim3soi_dd/`). BSIM3SOI 2.1, dynamically depleted. The equations are written once in the private module `Bsim3SoiDdDevice(d, g, s, e, p, b, t)`; the six terminal lists are the public modules below.",
    "bsimsoi": "ngspice: element `M`, `.model ... nmos|pmos level=10` or `58` (`bsimsoi/`). BSIMSOI 4.4: the partially, dynamically and fully depleted operation by `soimod` (0, 1, 2; 3 chooses one of them from `vbs0pd`, `vbs0fd`), the gate and body resistance networks (`rgatemod`, `rbodymod`), the gate tunnelling currents (`igbmod`, `igcmod`), self-heating, stress (`sa`, `sb`, `sd`) and noise. The equations are written once in the private module `Bsim4SoiDevice(d, g, s, e, p, b, t)`; the six terminal lists are the public modules below.",
    "soi3": "ngspice: element `M`, `.model ... nsoi|psoi level=60` (`soi3/`). STAG, the thick-film SOI model of Southampton: front gate `gf`, back gate `gb`, the body `b`, and the thermal network of up to five stages (`rt`, `ct`, `rt1`..`rt4`, `ct1`..`ct4`) behind the temperature node. The equations are written once in the private module `Soi3Device(d, gf, s, gb, b, t)`; the terminal lists ngspice accepts are the public modules below.",
    "hisim2": "ngspice: element `M`, `.model ... nmos|pmos level=68` (`hisim2/`). HiSIM 2.8.0: the surface potentials solved by ngspice's own iteration, the drain, substrate, GIDL and gate currents, the junctions, the charges with NQS and the noise with induced gate noise; the `co...` selectors switch the parts. Four terminals only.",
    "hisimhv1": "ngspice: element `M`, `.model ... nmos|pmos level=73 version=1.x` (`hisimhv1/`). HiSIM_HV 1: HiSIM with the drift region of an LDMOS (`rd` bias dependent), self-heating (`coselfheat`) and the substrate terminal (`cosubnode`). The equations are written once in the private module `HisimHv1Device(d, g, s, b, sub, t)`; the four terminal lists are the public modules below.",
    "hisimhv2": "ngspice: element `M`, `.model ... nmos|pmos level=73 version=2.x` (`hisimhv2/`). HiSIM_HV 2: version 2 of the high-voltage model, with its own parameter table (the drift-region model `rdrmue`, `rdrvmax`, ..., the symmetric device `cosym`). The equations are written once in the private module `HisimHv2Device(d, g, s, b, sub, t)`; the four terminal lists are the public modules below.",
})

MODULES.update({"bsim3soi_pd": "Bsim3SoiPd", "bsim3soi_fd": "Bsim3SoiFd", "bsim3soi_dd": "Bsim3SoiDd", "bsimsoi": "Bsim4Soi", "soi3": "Soi3", "hisim2": "Hisim2", "hisimhv1": "HisimHv1", "hisimhv2": "HisimHv2"})

COMPACT_PORTS = {
    **{key: "d: Electrical, g: Electrical, s: Electrical, e: Electrical" for key in ("bsim3soi_pd", "bsim3soi_fd", "bsim3soi_dd", "bsimsoi")},
    "soi3": "d: Electrical, gf: Electrical, s: Electrical, gb: Electrical",
    "hisim2": PORTS["mos"], "hisimhv1": PORTS["mos"], "hisimhv2": PORTS["mos"],
}

# the params of the private device modules that the public variants bind: a row each, so the page has one per param
SOI_STRUCTURAL = (
    "| `body` | — | `SoiBody = SoiBody::Floating` | — | How the body is reached, bound by the variant module: `Floating` (four terminals, `bodyMod` 0), `Contact` (the contact `p`; `bodyMod` 2 with `rbody` and `rbsh` zero, else 1), `Node` (`p` and `b` both terminals, `bodyMod` 1). A param of the private `...Device` module only. | structural | none |",
    "| `thermal_port` | — | `bool = false` | — | Whether `t` is a terminal (the `...SelfHeating` variants) or the module's own temperature node, bound by the variant module. A param of the private `...Device` module only. | structural | none |",
)
STRUCTURAL_ROWS = {key: SOI_STRUCTURAL for key in ("bsim3soi_pd", "bsim3soi_fd", "bsim3soi_dd", "bsimsoi")}
# BSIMSOI and B3SOIPD place their private module a second time, on the same nodes, for the evaluation at `vbsusr`
VBSUSR_EVALUATION = "| `vbsusr_evaluation` | — | `bool = false` | — | Whether the placement is the evaluation of the device at vbs = `vbsusr` that ngspice makes with every other voltage of the operating point: the load after an operating point, whose values it reports, and the first load of a transient, whose charges are the first step's history (`b4soild.c` 506-575, `b3soipdld.c` 305-348). Bound only by the private module's own placement `vbsusr_load`, made when `vbsusr` is given; that placement contributes nothing. A param of the private `...Device` module only. | structural | none |"
for key in ("bsim3soi_pd", "bsimsoi"):
    STRUCTURAL_ROWS[key] = SOI_STRUCTURAL + (VBSUSR_EVALUATION,)
STRUCTURAL_ROWS["soi3"] = (
    "| `body_port` | — | `bool = false` | — | Whether the body `b` is a terminal, bound by the variant module (a param of the private `Soi3Device` only); the terminal lists are those the model task reads from `soi3set.c`. | structural | none |",
    "| `thermal_port` | — | `bool = false` | — | Whether the temperature node `t` is a terminal or the module's own node, bound by the variant module (a param of the private `Soi3Device` only). | structural | none |",
)
HV_STRUCTURAL = (
    "| `cosubnode` | — | `i32 = 0` | — | ngspice's switch of the fifth node (1 the substrate, 0 the temperature node), bound by the variant module to the value its terminal list needs: 0 for `...` and `...SelfHeating`, 1 for `...Substrate` and `...SubstrateSelfHeating` (a param of the private `...Device` only; ngspice reads it nowhere but in the node assignment, `hsmhvset.c` 923-942, `hsmhv2set.c` 1150-1167, so with four nodes no value changes anything). | structural | none |",
    "| `substrate_port` | — | `bool = false` | — | Whether `sub` is a terminal (the `...Substrate...` variants) or held by the module, bound by the variant module (a param of the private `...Device` only). | structural | none |",
    "| `thermal_port` | — | `bool = false` | — | Whether `t` is a terminal (the `...SelfHeating` variants) or the module's own temperature node, bound by the variant module (a param of the private `...Device` only). | structural | none |",
)
STRUCTURAL_ROWS["hisimhv1"] = HV_STRUCTURAL
STRUCTURAL_ROWS["hisimhv2"] = HV_STRUCTURAL

# the devices whose ngspice table has only the vector `ic` (design 3.9 `ic-vector`, ruling 2026-12-22): the vector is the param
# `ic: Option<[f64; N]>` under its own name, its elements in ngspice's order (the node differences the device's param function
# stores, element by element)
SOI_IC = ("D-S", "G-S", "B-S", "E-S", "P-S")
HISIM_IC = ("D-S", "G-S", "B-S")
IC_VECTORS = {**{key: SOI_IC for key in ("bsim3soi_pd", "bsim3soi_fd", "bsim3soi_dd", "bsimsoi")}, **{key: HISIM_IC for key in ("hisim2", "hisimhv1", "hisimhv2")}}
# the scalar names a device's `ic` vector has none of: kept for the pages of other families, which name scalars
IC_SCALARS = {}


def ic_rows(key):
    """The row of the param `ic`, the vector of the device's initial voltages."""
    pairs = IC_VECTORS[key]
    order = ", ".join(pairs)
    return (f"| `ic` | `ic` | `Option<[f64; {len(pairs)}]>` | V | Initial voltages, in ngspice's order: the {order} node differences; given, each branch is held at its element in the operating point of a transient (section 16 H7). ngspice also accepts fewer elements; the param takes all {len(pairs)}. | option | none |",)


for key in IC_VECTORS:
    STRUCTURAL_ROWS[key] = ic_rows(key) + STRUCTURAL_ROWS.get(key, ())


def soi_variants(module):
    """The six public modules of a BSIMSOI device: the terminal lists of `inp2m.c` and `b4soiset.c`."""
    rows = [
        (module, "d, g, s, e", "four nodes: the body floats (`Floating`), `t` is the module's own temperature node"),
        (f"{module}BodyContact", "d, g, s, e, p", "five nodes: the body contact `p` (`Contact`)"),
        (f"{module}BodyNode", "d, g, s, e, p, b", "six nodes: the contact `p` and the body `b` (`Node`)"),
        (f"{module}SelfHeating", "d, g, s, e, t", "four nodes and the temperature node (`tnodeout`): the body floats"),
        (f"{module}BodyContactSelfHeating", "d, g, s, e, p, t", "five nodes and the temperature node"),
        (f"{module}BodyNodeSelfHeating", "d, g, s, e, p, b, t", "six nodes and the temperature node"),
    ]
    return rows


VARIANTS = {key: soi_variants(MODULES[key]) for key in ("bsim3soi_pd", "bsim3soi_fd", "bsim3soi_dd", "bsimsoi")}
# B3SOIPD binds the fifth, sixth and seventh node to the body, the temperature node and the contact (`b3soipddef.h` 40-42,
# `inp2m.c` 150-154; `b3soipdset.c` 1175-1251 floats the body when the contact is not given)
VARIANTS["bsim3soi_pd"] = [
    ("Bsim3SoiPd", "d, g, s, e", "four nodes `d g s e`: the body floats (`Floating`), `t` is the module's own temperature node"),
    ("Bsim3SoiPdBodyContact", "d, g, s, e, p", "seven nodes `d g s e b t p` (`b3soipddef.h` 40-42: the fifth node is the body, the sixth the temperature node, the seventh the contact), `b` and `t` on nets of their own: the body contact `p` (`Contact`). The ideal tie (`rbody` and `rbsh` zero) has no ngspice-47 list: with the seventh node the sixth is given, and `b3soipdset.c` 1200-1205 takes `rbody` as 1"),
    ("Bsim3SoiPdBodyNode", "d, g, s, e, p, b", "seven nodes `d g s e b t p`, `t` on a net of its own: the contact `p` and the body `b` (`Node`)"),
    ("Bsim3SoiPdSelfHeating", "d, g, s, e, t", "six nodes `d g s e b t`, `b` on a net of its own: with no seventh node the body floats, and the sixth is the temperature node"),
    ("Bsim3SoiPdBodyContactSelfHeating", "d, g, s, e, p, t", "seven nodes `d g s e b t p`, `b` on a net of its own"),
    ("Bsim3SoiPdBodyNodeSelfHeating", "d, g, s, e, p, b, t", "seven nodes `d g s e b t p`"),
]
# B3SOIFD and B3SOIDD read only the fifth node, the body or the contact by `rbody` and `rbsh` (`b3soifdset.c` 1008-1025,
# `b3soiddset.c` 1004-1027), and keep their temperature node inside
for key in ("bsim3soi_fd", "bsim3soi_dd"):
    VARIANTS[key] = [
        (MODULES[key], "d, g, s, e", "four nodes `d g s e`: the body floats (`Floating`), `t` is the module's own temperature node"),
        (f"{MODULES[key]}BodyContact", "d, g, s, e, p", "five nodes `d g s e p`: the fifth is the body itself with `rbody` and `rbsh` zero, else the contact `p` with the body behind the body resistance (`Contact`)"),
        (f"{MODULES[key]}BodyNode", "d, g, s, e, p, b", "six nodes `d g s e p b`: ngspice never connects the sixth node, so `b` takes no contribution (`Node`)"),
        (f"{MODULES[key]}SelfHeating", "d, g, s, e, t", "four nodes `d g s e`: ngspice keeps the temperature node inside and connects no outside node to it, so `t` matches ngspice when nothing else is connected to it"),
        (f"{MODULES[key]}BodyContactSelfHeating", "d, g, s, e, p, t", "five nodes `d g s e p`; `t` as in the four-node list"),
        (f"{MODULES[key]}BodyNodeSelfHeating", "d, g, s, e, p, b, t", "six nodes `d g s e p b`; `t` as in the four-node list"),
    ]
VARIANTS["soi3"] = [
    ("Soi3", "d, gf, s, gb", "four nodes: the body floats; the thermal network ends in the module's own temperature node"),
    ("Soi3Body", "d, gf, s, gb, b", "five nodes: the body `b` a terminal"),
    ("Soi3BodySelfHeating", "d, gf, s, gb, b, t", "six nodes: the body and the temperature node `t`; the one list ngspice-47 runs (with four or five nodes `soi3set.c` passes the node -1 to the matrix and ngspice asserts)"),
]
for key in ("hisimhv1", "hisimhv2"):
    VARIANTS[key] = [
        (MODULES[key], "d, g, s, b", "four nodes: no substrate node; with `coselfheat` above 0 the temperature node is the module's own"),
        (f"{MODULES[key]}Substrate", "d, g, s, b, sub", "five nodes with `cosubnode` 1: the substrate `sub` (the module binds `cosubnode` 1)"),
        (f"{MODULES[key]}SelfHeating", "d, g, s, b, t", "five nodes with `cosubnode` 0: the fifth is the temperature node `t` (the module binds `cosubnode` 0)"),
        (f"{MODULES[key]}SubstrateSelfHeating", "d, g, s, b, sub, t", "six nodes (`cosubnode` 1, else ngspice stops): the substrate and the temperature node (the module binds `cosubnode` 1)"),
    ]


# a paragraph under a device's table of terminal lists: what ngspice does with a node list the table does not name
VARIANT_NOTES = {
    "hisimhv1": "An ngspice instance whose fifth node is ground (`0`) is not `HisimHv1SelfHeating` with `t` on `gnd`, which holds the temperature rise at 0: `hsmhvset.c` 939-942 switches the fifth node to the temperature node only when its number is above 0, so ground stays the substrate node, and with `coselfheat` above 0 lines 947-951 make an internal temperature node. ngspice then takes the substrate bias as 0, not as the voltage of ground against the source (`hsmhvld.c` 402, 1654-1657 read the node only when its number is above 0), so its twin is `HisimHv1Substrate` with `sub` on the source's node; `sub` on `gnd` is that twin only when the source is on ground (measured in ngspice-47: the first gives the same drain current with every terminal lifted 3 V, the second differs there by 1.7 times the contract; HSM-7 of deviations.md).",
    "hisimhv2": "An ngspice instance whose fifth node is ground (`0`) is not `HisimHv2SelfHeating` with `t` on `gnd`, which holds the temperature rise at 0: `hsmhv2set.c` 1167-1168 switch the fifth node to the temperature node, and with `coselfheat` above 0 lines 1171-1175 make an internal one when its number is not above 0. Its twin is `HisimHv2` with four nodes (measured in ngspice-47: the same drain current; with self-heating it differs from the rise held at 0). With `cosubnode` 1 it is the substrate node, and as for HiSIM_HV 1 ngspice takes its bias as 0 (`hsmhv2ld.c` 426-430, 448): its twin is `HisimHv2Substrate` with `sub` on the source's node (HSM-7 of deviations.md).",
}


# the structural rows a device's variant modules bind, as the sentence above their table names them
STRUCTURAL_NAMES = {key: "`cosubnode`, `substrate_port`, `thermal_port`" for key in ("hisimhv1", "hisimhv2")}


def variant_sections(key):
    """The sections of the public variant modules of a device: every param of its table, row for row."""
    if key not in VARIANTS:
        return []
    out = [f"### The terminal lists of `{MODULES[key]}`", "",
           f"Each list of terminals ngspice accepts is a module (design 3.1 rule 4). Every module below has the params of the table above, row for row, except the structural rows ({STRUCTURAL_NAMES.get(key, '`body`, `body_port`, `substrate_port`, `thermal_port`')}), which it binds; it places the private device module with the terminals it lacks as its own internal nodes. `t` is of the nature `Thermal`; the others are `Electrical`.", "",
           "| Module | Terminals | ngspice's node list |", "| --- | --- | --- |"]
    for module, ports, meaning in VARIANTS[key]:
        out.append(f"| `{module}` | `{ports}` | {meaning} |")
    out.append("")
    if key in VARIANT_NOTES:
        out += [VARIANT_NOTES[key], ""]
    return out


def compact_exclusions(devices):
    """The rows of the exclusions of the SOI and HiSIM devices that the generic list does not give."""
    out = []
    for device in devices:
        names = {row.ngspice for row in device.instance + device.model}
        if "tnodeout" in names:
            out.append(f"| `tnodeout` | {device.key} | `thermal-flag`: the `...SelfHeating` modules: the flag says the last node is the temperature node, which is the variant module's port `t` |")
        if (device.key, "ddmod") in EXCLUDED_ROWS:
            out.append(f"| `ddmod` | {device.key} | `table-only`: not settable: the table of `b3soipd.c` 148 names it but `b3soipdmpar.c` has no case for it, so ngspice refuses it on a card |")
        if device.key in ("hisimhv1", "hisimhv2"):
            out.append(f"| `version` (the string `1.x` or `2.x`) | {device.key} | `level-version`: the module (`HisimHv1` or `HisimHv2`) |")
        if (device.key, "cosubnode") in EXCLUDED_ROWS:
            out.append(f"| `cosubnode` | {device.key} | `node-switch`: the terminal list: it only says whether a fifth node is the substrate or the temperature node, which the module's ports name, so each public module binds it in its placement of the private module (0 with four nodes or `t` fifth, 1 with `sub`) and has no param of the name |")
    return out


PAGES.update({
    "soi": {"title": "soi", "namespace": "std::spice::soi", "devices": ["soi3", "bsim3soi_pd", "bsim3soi_fd", "bsim3soi_dd", "bsimsoi"], "source": "soi", "task": "T128"},
    "hisim": {"title": "hisim", "namespace": "std::spice::hisim", "devices": ["hisim2", "hisimhv1", "hisimhv2"], "source": "hisim", "task": "T137"},
})

EXAMPLE.update({
    "soi": "BSIMSOI's `vth0` is 0.7 V or -0.7 V by the polarity, and its `k1`, `k2`, `vbx`, `gamma1` are computed from the doping when left out (`b4soitemp.c`), so none is a constant",
    "hisim": "HiSIM_HV's `ldrift` is `ldrift1 + ldrift2` when left out (`hsmhv2set.c` 183), and `corg`, `corbnet` given change the node list, so none is a constant",
})


FAMILY_NOTES.update({
    "soi": [
        "**The terminal lists are modules, and the equations are written once** (T128, 2026-12-22). ngspice accepts four to seven nodes on a BSIMSOI instance (`inp2m.c` `model_numnodes`) and reads their number to set `bodyMod` (`b4soiset.c` 2262-2366, `b3soipdset.c` 1171-1262): four nodes float the body, five tie it through the contact `p` (ideally when `rbody` and `rbsh` are zero), six make the body `b` a terminal too, and `tnodeout` makes the last node the temperature node. A carrier port is never optional (spec 8.1.8), so each list is a public module (six per BSIMSOI device, the table under each section). The equations are written once, in a private module per device with every terminal (`...Device(d, g, s, e, p, b, t)`; BSIMSOI and B3SOIPD add the internal nodes of their load, `drain`, `source` and, for BSIMSOI, `gate`, `midgate`, `dbody`, `sbody`, which the public module declares), which takes the structural params `body: SoiBody` and `thermal_port: bool`; each public module declares the device's params (the rows of the table, generated from the private module's block by `tools/variants.py`, so the two cannot drift) and places the private module with the terminals it lacks as internal nodes. Sharing by functions alone (design 3.1 rule 4) cannot share an `analog` block with `ddt`, `limit` and noise; placing the one module is the form that does.",
        "**`SoiBody`** is the enum of `std::spice::soi::terminals` (`Floating`, `Contact`, `Node`): ngspice's `bodyMod` as the node count sets it. With BSIMSOI's `soimod` 2 (ideal full depletion) ngspice removes the body (`bNode = pNode = 0`): the module grounds its internal body and leaves the terminals `p` and `b` without contribution.",
        "**The temperature node** exists when ngspice creates it: BSIMSOI with `shmod` 1 and `rth0` not zero, BSIM3SOI likewise with its `shmod`; `Soi3` always has its thermal network. A module without the terminal `t` keeps the node as its own; with the terminal and no self-heating, the terminal gets no contribution.",
        "**`polarity`** of the BSIM SOI models is `MosfetPolarity` of `std::spice::mosfet` (the keywords `nmos`, `pmos`); `Soi3`'s is `Soi3Polarity` (`nsoi`, `psoi`).",
        "**Units of the binned params** (`l<name>`, `w<name>`, `p<name>`): the unit of `<name>` times m (m^2 for `p`), and times µm (µm^2) when `binunit` is 1, ngspice's default for the BSIMSOI models (`b4soitemp.c` 328-336). The units of the other rows come from the BSIM3SOI 2.x and BSIMSOI 4.4 manuals and, where a manual gives none, from the equation that reads the name; `u0` above 1 is read in cm^2/(V s), as `b4soitemp.c` converts it.",
        "**The temperature params are those of the ngspice model** (spec §22.13 rule 10, read model by model; note 4 above is the passive page's): `Soi3` has `temp` and `tnom` and no `dtemp` (`soi3.c` 54, 188), and ignores `temp` while it heats itself (`rt` not zero, `soi3temp.c`); `Bsim3SoiPd`, `Bsim3SoiFd` and `Bsim3SoiDd` have `tnom` only (`b3soipd.c` 126, `b3soifd.c` 108, `b3soidd.c` 108: ngspice refuses `temp` on the instance, measured on B3SOIPD) and run at the run's temperature, `device_kelvin(None, 0.0)`; `Bsim4Soi` likewise has `tnom` only.",
        "**`vtho` is not a name**: the parameter tables of `b3soipd.c` 116, `b3soifd.c` 98 and `b3soidd.c` 98 list it as ngspice's redundant spelling of `vth0` (`IOPR`), and a redundant entry is not a name (design §3.2 rule 1): `Bsim3SoiPd`, `Bsim3SoiFd` and `Bsim3SoiDd` take `vth0`.",
        "**`ddmod` of `Bsim3SoiPd` is not a param**: the parameter table of `b3soipd.c` names it but `b3soipdmpar.c` has no case for it, so a card that sets it is refused by ngspice itself.",
        "**Selectors** (`capmod`, `mobmod`, `soimod`, `rgatemod`, `rbodymod`, `igbmod`, `igcmod`, `shmod`, `fnoimod`, `tnoimod`, `binunit`, `paramchk`, ...) are `i32` with ngspice's default; the BSIMSOI setups replace a value out of range by the default and warn (`b4soiset.c` 155-212), so they take no `where` and the module makes the same replacement (design 3.5 rule 2). `paramchk`, `debug` and the like change no equation and are params all the same (every settable parameter is one).",
        "**`vbsusr` is a second placement of the private module** (spice-models fix round sm-f r2, 2026-12-22). With `vbsusr` given, ngspice evaluates BSIMSOI and B3SOIPD a second time at vbs = `vbsusr`, every other voltage that of the operating point, the internal nodes included: the load after an operating point, whose values it reports (`dcop.c` 87, 113), and the first iteration of a transient, whose charges become the first step's history (`b4soild.c` 545-575, 9797-9815; `b3soipdld.c` 327-348, 3779-3790). The private module places itself once more under a generation `if` on whether `vbsusr` is given (`vbsusr_load`, with the structural param `vbsusr_evaluation`), on its own nodes, its body on a node held at the source plus `vbsusr`; that placement contributes nothing. The device reads its charges as the arguments of its `ddt`s at the operating point (`is_static()`) and reports its values at an operating point (`is_operating_point()`, SC28), through `vbsusr_load.analog.<name>` (SC29). The internal nodes are therefore terminals of the private module, so that the two placements share them.",
    ],
    "hisim": [
        "**The terminal lists of HiSIM_HV are modules, and the equations are written once** (T137, 2026-12-22). ngspice accepts four to six nodes (`inp2m.c`): with five, the fifth is the substrate when `cosubnode` is 1 and the temperature node when it is 0; six need `cosubnode` 1 (`hsmhvset.c` 920-955, `hsmhv2set.c` 1145-1176). Each list is a public module (`HisimHv1`, `HisimHv1Substrate`, `HisimHv1SelfHeating`, `HisimHv1SubstrateSelfHeating`, and the same for `HisimHv2`); the equations are in a private module per device (`...Device(d, g, s, b, sub, t)`) with the structural params `substrate_port` and `thermal_port`, placed by each public module, whose params are generated from the private block by `tools/variants.py`. `cosubnode` is no param of a public module: ngspice reads it only to name the fifth node, which the terminal list already names, so each public module binds the one value its list allows (a structural param of the private module, like `substrate_port`); with four nodes ngspice changes nothing for either value (measured: identical outputs with 0 and 1).",
        "**`Hisim2` has four terminals only** and is one public module.",
        "**`noise` is `i32 = 1` and `show` is `i32 = 0`**: ngspice overwrites `noise` to 1 in the setup whatever the card gives, and `show` only prints; both are params because the card may set them.",
        "**The `co...` selectors** are `i32` with ngspice's default; the HiSIM setups warn on a value out of range and continue, so they take no `where`.",
        "**Units of the binned params** (`l<name>`, `w<name>`, `p<name>`): the unit of `<name>` times µm^`lbinn` (µm^`wbinn`, µm^(`lbinn`+`wbinn`) for `p`): HiSIM divides by `Lbin = LG^lbinn` with `LG` the gate length in µm (`hsm2set.c` 71-73, 1020-1022). A description that carries its unit in brackets gives it; the units of the rows with no description in ngspice's table are taken from the HiSIM2 2.8 and HiSIM_HV manuals and the equations that read them.",
    ],
})


if __name__ == "__main__":
    which = sys.argv[1]
    (ROOT / "interface" / f"{which}.md").write_text(render(which, FAMILY_NOTES.get(which, [])))
