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
    if (device.key, table, row.ngspice) in DECLARATIONS:
        return (name,) + DECLARATIONS[(device.key, table, row.ngspice)]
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
        if row.typ == "real vector" or row.ngspice in EXCLUDED_NAMES:
            skipped.append(row)
            continue
        name, declaration, given, where = declare(device, row, table)
        unit = unit_of(device.key, row)
        if unit is None:
            unit = "—"
        meaning = meaning_of(row)
        override = ROW_OVERRIDES.get((device.key, table, row.ngspice), ROW_OVERRIDES.get((device.key, row.ngspice), {}))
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
        if any(r.typ == "real vector" for r in rows):
            icnames = ", ".join(f"`{row.msl}`" for row in device.instance if row.msl.startswith("icv"))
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
    if key == "vdmos":
        return PORTS["jfet"]
    if key.startswith("mos"):
        return PORTS["mos"]
    return PORTS["bjt"] if key in ("bjt", "vbic") else PORTS["jfet"]


def render(name, notes):
    """The text of the page `name`."""
    page = PAGES[name]
    devices = parse(page["source"])
    chosen = [devices[key] for key in page["devices"]]
    out = [f"# Interface page: {page['title']} (`{page['namespace']}`)", "",
           f"The page of the family `{page['title']}`: one section per module, one row per param. Written by {page['task']} from design 3, `interface-review.md`, `models/{page['source']}.md` and `models/parameters.tsv`, and the ngspice-47 setup, temperature and parameter files of each device, by `tools/interface.py` (the rules it applies are the list under \"Decisions taken\"). Columns as in `passive.md`: *Param* is the MSL name, *ngspice* the ngspice name, *Unit* is `—` for a pure number.", ""]
    for device in chosen:
        text, skipped = section(device, MODULES[device.key], ports_of(device.key), INTROS[device.key])
        out.extend(text)
        out.extend(EXTRA_SECTIONS.get(device.key, []))
        if device.key == "vdmos":
            out.extend(["## `VdmosSelfHeating(d, g, s, tj, tcase)`", "",
                        "The same params as `Vdmos` (the table above, row for row); the module exists because a carrier port is never optional (design 3.1 rule 4). It computes the temperature from `device_kelvin(...) + potential(tj)` and gives the dissipated power to `tj`; `rthjc`, `rthca`, `cthj`, `rth_ext`, `derating` are the thermal network of the model and are read by this module only.", ""])
    if name == "bipolar":
        out.extend(hicum2_sections())
    listed = exclusions(chosen)
    if name == "bipolar":
        listed[-1:-1] = HICUM2_EXCLUSIONS
    out.extend(listed)
    out.append("## Decisions taken")
    out.append("")
    icnames = ", ".join(f"`{row.msl}`" for row in chosen[0].instance if row.msl.startswith("icv"))
    common = [note.replace("{example}", EXAMPLE[name]).replace("{icnames}", icnames) for note in COMMON]
    for index, note in enumerate(common + notes + (HICUM2_NOTES if name == "bipolar" else []), 1):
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


# ---------------------------------------------------------------------------------------------------------------------
# VBIC (T109): the sections `Vbic(c, b, e, s)` and `VbicSelfHeating(c, b, e, s, dt)` of the page `bipolar`. Everything the
# generic rules above do not state for VBIC is here: the units of the VBIC 1.2 reference manual (C. McAndrew et al., "VBIC95,
# the vertical bipolar inter-company model", IEEE JSSC 31(10), 1996, and the VBIC 1.2 parameter list), the declarations the
# setup's given flags decide, the renamed model `dtemp`, the rows that ngspice accepts and never reads, and the decisions.
# ---------------------------------------------------------------------------------------------------------------------

# the declarations decided from the setup and temperature files rather than the map's classification: `(device, table,
# ngspice name)` to `(type and default, given-ness, where)`
DECLARATIONS = {}

# the sections a device adds after its own (its self-heating module)
EXTRA_SECTIONS = {}

VBIC_UNITS = {
    "area": "-", "icvbe": "V", "icvce": "V", "temp": "°C", "dtemp": "K", "m": "-", "selft": "-", "tnom": "°C",
    "rcx": "Ω", "rci": "Ω", "vo": "V", "gamm": "-", "hrcf": "-", "rbx": "Ω", "rbi": "Ω", "re": "Ω", "rs": "Ω", "rbp": "Ω",
    "is": "A", "nf": "-", "nr": "-", "fc": "-", "cbeo": "F", "cje": "F", "pe": "V", "me": "-", "aje": "-", "cbco": "F",
    "cjc": "F", "qco": "C", "cjep": "F", "pc": "V", "mc": "-", "ajc": "-", "cjcp": "F", "ps": "V", "ms": "-", "ajs": "-",
    "ibei": "A", "wbe": "-", "nei": "-", "iben": "A", "nen": "-", "ibci": "A", "nci": "-", "ibcn": "A", "ncn": "-",
    "avc1": "1/V", "avc2": "V", "isp": "A", "wsp": "-", "nfp": "-", "ibeip": "A", "ibenp": "A", "ibcip": "A", "ncip": "-",
    "ibcnp": "A", "ncnp": "-", "vef": "V", "ver": "V", "ikf": "A", "ikr": "A", "ikp": "A", "tf": "s", "qtf": "-", "xtf": "-",
    "vtf": "V", "itf": "A", "tr": "s", "td": "s", "kfn": "-", "afn": "-", "bfn": "-", "xre": "-", "xrbi": "-", "xrci": "-",
    "xrs": "-", "xvo": "-", "ea": "eV", "eaie": "eV", "eaic": "eV", "eais": "eV", "eane": "eV", "eanc": "eV", "eans": "eV",
    "xis": "-", "xii": "-", "xin": "-", "tnf": "1/K", "tavc": "1/K", "rth": "K/W", "cth": "J/K", "vrt": "V", "art": "-",
    "ccso": "F", "qbm": "-", "nkf": "-", "xikf": "-", "xrcx": "-", "xrbx": "-", "xrbp": "-", "isrr": "-", "xisr": "-",
    "dear": "eV", "eap": "eV", "vbbe": "V", "nbbe": "-", "ibbe": "A", "tvbbe1": "1/K", "tvbbe2": "1/K^2", "tnbbe": "1/K",
    "ebbe": "-", "vbe_max": "V", "vbc_max": "V", "vce_max": "V", "vsub_max": "V", "vbefwd": "V", "vbcfwd": "V", "vsubfwd": "V",
}
DEVICE_UNITS.update({f"vbic.{name}": unit for name, unit in VBIC_UNITS.items()})

# the model's `dtemp` (the "locale temperature difference" added to the device temperature of the temperature mapping only)
# is not the instance's `dtemp` (added to the run's temperature): two meanings, two params
RENAMES[("vbic", "dtemp")] = "dtemp_model"

DECLARATIONS.update({
    ("vbic", "model", "selft"): ("`Option<i32>`", "option: left out, self-heating is on when `rth` is above zero; given, it is on only when it is 1 and `rth` is above zero (`vbicsetup.c` 471-481); any other value turns it off, ngspice refuses none", "none"),
    ("vbic", "model", "td"): ("`f64 = 0.0`", "default: ngspice reads its given flag only as `given && td > 0` (`vbicsetup.c` 485), which is `td > 0` since the default is 0; above zero the excess-phase nodes `xf1`, `xf2` exist", "none"),
    ("vbic", "model", "rth"): ("`f64 = 0.0`", "default: ngspice reads its given flag only as `given && rth > 0` (`vbicsetup.c` 471-481), which is `rth > 0`; the flag also raises `cth` to 1e-12 (`vbicsetup.c` 482-483), which only a self-heating device reads", "none"),
    ("vbic", "instance", "dtemp"): ("`f64 = 0.0`", "default (ngspice adds it to the instance temperature even when `temp` is given, `vbictemp.c` 39-41: the module adds it on top of `device_kelvin(temp, dtemp)` when `temp` is given)", "none"),
    ("vbic", "model", "tnom"): ("`f64 = 27.0`", "default: `vbicsetup.c` 41-43 sets 27 degrees Celsius when it is left out, not the run's nominal temperature", "none"),
    ("vbic", "model", "dtemp"): ("`f64 = 0.0`", "default (renamed: the instance has its own `dtemp`, design 3.2 rule 3 does not merge two meanings)", "none"),
})

ROW_OVERRIDES.update({
    ("vbic", "model", "dtemp"): {"meaning": "Locale temperature difference: added to the device temperature of the temperature mapping of the model (`vbictemp.c` 176, `vbicload.c` 132), not to the thermal voltage of the limiting nor to the temperature of the thermal noise."},
    ("vbic", "ebbe"): {"meaning": "`exp(-vbbe / (nbbe vt))`: accepted, and replaced by the value ngspice computes at the device temperature (`vbictemp.c` 338-339, `vbicload.c` `EBBEatT`); the value given is read by nothing."},
    ("vbic", "vbcfwd"): {"meaning": "Maximum forward voltage of the B-C junction: accepted and read by nothing; the operating-region check of `vbicsoachk.c` (96-121) compares the B-C voltage with `vbefwd`."},
    ("vbic", "vbefwd"): {"meaning": "Maximum forward voltage of the B-E junction: the bound of the operating-region record, for the B-E and, as ngspice does (`vbicsoachk.c` 91-123), the B-C voltage."},
    ("vbic", "qbm"): {"meaning": "Selects the normalized base charge: below 0.5 VBIC's `qb = (q1 + (q1^(1/nkf) + 4 q2)^nkf) / 2`, else the SGP form `qb = q1 (1 + (1 + 4 q2)^nkf) / 2` (`vbicload.c`)."},
    ("vbic", "wbe"): {"meaning": "Portion of `ibei` from `Vbei`, `1 - wbe` from `Vbex`: 1 puts the whole B-E current on the intrinsic base, 0 on the extrinsic base."},
    ("vbic", "selft"): {"meaning": "Self-heating switch: 0 off, 1 on (with `rth` above zero); read by `VbicSelfHeating` only, `Vbic` has no thermal node."},
    ("vbic", "rth"): {"meaning": "Thermal resistance from the thermal node to the ambient; above zero it enables self-heating in `VbicSelfHeating` (`Vbic` has no thermal node, as ngspice's four-terminal instance ties it to ground)."},
    ("vbic", "cth"): {"meaning": "Thermal capacitance of the thermal node; raised to 1e-12 when `rth` is given (`vbicsetup.c` 482-483). Read by `VbicSelfHeating` only."},
    ("vbic", "td"): {"meaning": "Forward excess-phase delay time: above zero, the transport current passes the second-order network of the nodes `xf1`, `xf2` (`vbicload.c` 702-748)."},
})

INTROS["vbic"] = ("ngspice: element `Q`, `.model ... npn|pnp level=4` (or `level=9`) (`vbic/`). VBIC 1.2 with self-heating and excess "
                  "phase: the transport current with the Early effect through the depletion charges and the high-injection "
                  "roll-off, the base currents of the intrinsic and extrinsic base, the parasitic substrate transistor, weak "
                  "avalanche, the Kull quasi-saturation of the epitaxial collector, the B-E breakdown, the depletion charges with "
                  "the smoothing `aje`, `ajc`, `ajs` and the reach-through `vrt`, `art`. Ports `c, b, e, s` (the substrate is a "
                  "port, design 3.1 rule 5); `VbicSelfHeating` below adds the thermal port `dt`. Internal nodes: `collector` "
                  "(`rcx` not zero), `base` (`rbx` not zero), `emitter` (`re` not zero), `substrate` (`rs` not zero), and always "
                  "`collector_intrinsic`, `base_parasitic`, `base_intrinsic` (ngspice's `collCI`, `baseBP`, `baseBI`), and the "
                  "excess-phase nodes `xf1`, `xf2` when `td` is above zero.")
MODULES["vbic"] = "Vbic"
POLARITY["vbic"] = ("BjtPolarity", ["Npn", "Pnp"])

EXTRA_SECTIONS["vbic"] = [
    "## `VbicSelfHeating(c, b, e, s, dt)`", "",
    "The same params as `Vbic` (the table above, row for row); the module exists because a carrier port is never optional "
    "(design 3.1 rule 4). It is ngspice's five-terminal instance: the thermal node `dt` (a `Thermal` port, its potential the "
    "rise above the device temperature) receives the dissipated power and carries the thermal resistance `rth` and the "
    "capacitance `cth` to the ambient (`gnd`), both scaled by `area` and `m` as ngspice scales them. The model equations read "
    "the device temperature plus the rise, limited by `limitlog` with ngspice's tolerance of 100 K. Self-heating is on when "
    "`rth` is above zero and `selft` is left out or 1 (`vbicsetup.c` 471-481); off, the module contributes nothing to `dt` and "
    "reads no rise, as ngspice's instance does with its fifth node.", "",
]

FAMILY_NOTES["bipolar"] = FAMILY_NOTES["bipolar"] + [
    "**`Vbic` and `VbicSelfHeating` are ngspice's four- and five-terminal VBIC** (design 3.1 rule 4). ngspice ties a missing "
    "thermal node to ground (`inp2q.c` 80-82), so its four-terminal instance reads a rise of zero whatever `rth` is: `Vbic` "
    "has no thermal port and reads none, and `rth`, `cth`, `selft` are params of both modules (they are ngspice's model "
    "params), inert in `Vbic`. `level=4` and `level=9` both select this table; neither is a param.",
    "**`selft` is `Option<i32>`, `td` and `rth` are `f64 = 0.0`**: the setup reads the given flags of `td` and `rth` only "
    "together with `> 0` (`vbicsetup.c` 471-489), so a default of 0 gives the same results; `selft` changes the result when "
    "given (any value but 1 turns self-heating off) and when left out (on), so it stays an `Option`. ngspice refuses no value "
    "of any VBIC param: there is no `where`.",
    "**The model's `dtemp` is the param `dtemp_model`**: the model and the instance both have a `dtemp`, with two meanings "
    "(the instance's is added to the run's temperature, the model's only to the device temperature of the temperature mapping, "
    "`vbictemp.c` 176 and `vbicload.c` 132), so design 3.2 rule 3 does not merge them and the module needs two names. This "
    "adds a row to the closed rename table of design 3.2 rule 2 and spec 22.13 rule 6, which the user approves.",
    "**The instance temperature is ngspice's**: `vbictemp.c` 39-41 adds the instance `dtemp` to `temp` when both are given, "
    "where `device_kelvin(temp, dtemp)` ignores `dtemp`; the module calls `device_kelvin` and adds `dtemp` when `temp` is "
    "given (spec 22.13 rule 10 is kept: the call is there, and the sum is ngspice's).",
    "**`ebbe` and `vbcfwd` are params that nothing reads**: ngspice accepts both and replaces `ebbe` by its own value "
    "(`vbictemp.c` 338-339), and its operating-region check reads `vbefwd` for the B-C voltage too (`vbicsoachk.c` 91-123). "
    "They are params because ngspice accepts them (design 3.9 is closed); their `///` says they are not read.",
    "**`vers` and `vref`** (the VBIC revision, 1.2, and a reference version) are read by no equation of `vbic/`: they are "
    "the `level-version` row of design 3.9.",
    "**Units** are those of the VBIC 1.2 parameter list (`gamm`, `hrcf`, `qtf`, `wbe`, `wsp`, `art`, `qbm`, the `x...` "
    "exponents and the noise coefficients are pure numbers; `avc1` is 1/V and `avc2` V; `tnf`, `tavc`, `tnbbe`, `tvbbe1` are "
    "1/K and `tvbbe2` 1/K^2; the activation energies are eV).",
    "**The reported quantities** of `vbicask.c` are named `let`s of the `analog` block (design 3.8): `vbe`, `vbc`, `ic`, `ib`, "
    "`ie`, `p`, `beta`, `gm`, `go`, `gpi`, `gmu`, `gx`, `cbe`, `cbex`, `cbc`, `cbcx`, `cbep`, `cbcp`, `qbe`, `qbc`; the substrate "
    "current `is` collides with the param `is` (spec 21 rule 5: a `let` of a param's name is not listed), so it is `is_`, "
    "the trailing `_` of a keyword (spec 22.13 rule 6). `power` and `betad` are ngspice aliases of `p` and `beta`.",
    "**The safe-operating-area check** (`vbicsoachk.c`) is an `on settle()` reaction: a record per exceeded limit (`vbe_max`, "
    "`vbc_max`, `vce_max`, `vsub_max`), one when the substrate junction is forward biased beyond `vsubfwd`, and the "
    "operating-region record (off, saturation, forward, reverse) that ngspice prints only under `.option soacheck=2`: here it "
    "is a stream of its own, which a host reads by subscribing to it.",
]

PAGES["bipolar"]["devices"].append("vbic")
# HICUM level 2 (T113): the sections `Hicum2` and `Hicum2SelfHeating` of the page `bipolar`, its rows with no param and
# its decisions. Kept apart from the generic rules above: the units of HICUM's names are its manual's (several names
# mean another quantity in other devices), and the given-ness of each row is the one `hicum2setup.c` and `hicumL2.cpp`
# read. `render` appends these to the page `bipolar` after the sections of its `devices`.

HICUM2_UNITS = """
area:- m:- temp:°C dt:K tnom:°C
c10:A^2~s qp0:C ich:A hf0:- hfe:- hfc:- hjei:- ahjei:- rhjei:- hjci:-
ibeis:A mbei:- ireis:A mrei:- ibeps:A mbep:- ireps:A mrep:- mcf:- tbhrec:s ibcis:A mbci:- ibcxs:A mbcx:-
ibets:A abet:- tunode:- favl:1/V qavl:C kavl:- alfav:1/K alqav:1/K alkav:1/K
rbi0:Ω rbx:Ω fgeo:- fdqr0:- fcrbi:- fqi:- re:Ω rcx:Ω
itss:A msf:- iscs:A msc:- tsf:s rsu:Ω csu:F
cjei0:F vdei:V zei:- ajei:- cjep0:F vdep:V zep:- ajep:- cjci0:F vdci:V zci:- vptci:V cjcx0:F vdcx:V zcx:- vptcx:V
fbcpar:- fbepar:- cjs0:F vds:V zs:- vpts:V cscp0:F vdsp:V zsp:- vptsp:V
t0:s dt0h:s tbvl:s tef0:s gtfe:- thcs:s ahc:- fthc:- rci0:Ω vlim:V vces:V vpt:V aick:- delck:- tr:s vcbar:V icbar:A
acbar:- cbepar:F cbcpar:F alqf:- alit:- flnqs:- kf:A^(1-af) af:- cfbe:- flcono:- kfre:A^(1-afre) afre:- latb:- latl:-
vgb:V alt0:1/K kt0:1/K^2 zetaci:- alvs:1/K alces:1/K zetarbi:- zetarbx:- zetarcx:- zetare:- zetacx:- vge:V vgc:V vgs:V
f1vg:V/K f2vg:V/K zetact:- zetabet:- alb:1/K dvgbe:V zetahjei:- zetavgbe:- flsh:- rth:K/W zetarth:- alrth:1/K cth:J/K
flcomp:- vbe_max:V vbc_max:V vce_max:V
"""

# the instance rows that are no param: `hicum2param.c` refuses them (`E_BADPARM`), they are read-only quantities
HICUM2_READ_ONLY = {"tk", "dtsh", "it"}

# the rows whose declaration or given-ness the generic rules cannot state: what `hicum2setup.c`, `hicumL2.cpp` and
# `hicumL2temp.cpp` do with them; `(name, declaration, given-ness, where)`
HICUM2_ROWS = {
    "area": ("area", "`f64 = 1.0`", "default", "none"),
    "dt": ("dtemp", "`f64 = 0.0`", "default (ngspice adds it to the temperature even when `temp` is given, `hicumL2temp.cpp` 131)", "none"),
    "favl": ("favl", "`Option<f64>`", "option: given, even as 0, limits the internal B-C voltage against the avalanche voltage `3 vdci_t` (`hicumL2.cpp` 1759); the avalanche current itself needs `favl > 0` and `cjci0 > 0` (`hicumL2.cpp` 1131); left out, 0", "none"),
    "rbx": ("rbx", "`f64 = 0.0`", "default (ngspice reads `rbxGiven && rbx != 0`, `hicumL2.cpp` 2250, which with the default 0 is `rbx != 0`): non-zero gives the external base node `bp` (`hicum2setup.c` 573); 0 makes `b` and `bp` one node", "none"),
    "re": ("re", "`f64 = 0.0`", "default (ngspice reads `reGiven && re != 0`, `hicumL2.cpp` 2257, which with the default 0 is `re != 0`): non-zero gives the internal emitter node `ei` (`hicum2setup.c` 588); 0 makes `e` and `ei` one node", "none"),
    "rcx": ("rcx", "`f64 = 0.0`", "default (ngspice reads `rcxGiven && rcx != 0`, `hicumL2.cpp` 2243, which with the default 0 is `rcx != 0`): non-zero gives the internal collector node `ci` (`hicum2setup.c` 557); 0 makes `c` and `ci` one node", "none"),
    "rsu": ("rsu", "`f64 = 0.0`", "default (ngspice reads `rsuGiven && rsu != 0`, `hicumL2.cpp` 2264, which with the default 0 is `rsu != 0`): non-zero gives the internal substrate node `si` (`hicum2setup.c` 603); 0 makes `s` and `si` one node", "none"),
    "t0": ("t0", "`f64 = 0.0`", "default (ngspice reads `t0Given && t0 > 0`, `hicum2setup.c` 477, which with the default 0 is `t0 > 0`): above 0, with `alit` or `alqf` above 0 and `flnqs` non-zero or `flcomp` under 2.3, turns on the vertical NQS nodes `xf`, `xf1`, `xf2` (`hicum2setup.c` 646)", "none"),
    "rth": ("rth", "`f64 = 0.0`", "default (ngspice reads `rthGiven && rth > 0`, `hicum2setup.c` 476, which with the default 0 is `rth > 0`; `rthGiven` also raises a `cth` under 1e-12 to 1e-12, `hicum2setup.c` 460, which only the self-heating reads): above 0 with `flsh` 1 or 2 turns on self-heating", "none"),
    "tunode": ("tunode", "`i32 = 1`", "default", "none (ngspice returns no error: 1 puts the tunnelling current on the peripheral junction `bp`-`ei`, 0 on the internal one `bi`-`ei`; any other value computes no tunnelling current, `hicumL2.cpp` 801-840, and stamps that zero on `bi`-`ei`, 2295)"),
    "flnqs": ("flnqs", "`i32 = 0`", "default", "none (ngspice returns no error: non-zero turns on the vertical NQS nodes, with `t0` and `alit` or `alqf`, `hicum2setup.c` 477)"),
    "cfbe": ("cfbe", "`i32 = -1`", "default", "none (ngspice returns no error: -1 puts the flicker noise of the base current on `bi`-`ei`, any other value on `bp`-`ei`, `hicum2noise.c` 185)"),
    "flcono": ("flcono", "`i32 = 0`", "default", "none (ngspice returns no error, and reads it nowhere: ngspice-47 has no correlated noise, Decisions taken)"),
    "flsh": ("flsh", "`i32 = 0`", "default", "none (ngspice returns no error: 1 or 2 turns on self-heating with `rth` given and above 0, `hicum2setup.c` 476; 1 heats with the power of the transfer and avalanche currents, 2 adds the power of the junction currents, of `rbi` and of the series resistances, `hicumL2.cpp` 2113-2140)"),
    "flcomp": ("flcomp", "`f64 = 0.0`", "default (a real in ngspice's table: the version number of the model the card was written for, compared with 2.3 and 2.4)", "none"),
}

HICUM2_INTRO = "ngspice: element `Q`, `.model ... npn|pnp`, level 8 (`hicum2/`). HICUM level 2 (version 2.4.0 of the model): the transfer current of the generalized integral charge-control relation, whose hole charge the model iterates in a loop of its own (`calc_it`, `hicumL2.cpp` 997-1080), the base, avalanche, tunnelling and substrate currents, the depletion and minority charges, the vertical non-quasi-static nodes and the lateral NQS shunt of the base resistance. The substrate is a port (`s`, design 3.1 rule 5). `rcx`, `rbx`, `re`, `rsu` given and non-zero, and `rbi0` non-zero, give the internal nodes `ci`, `bp`, `ei`, `si`, `bi`; `flsh` 1 or 2 with `rth` above 0 gives the internal thermal node `dt` of the temperature rise, which this module keeps inside (ngspice creates it when the instance has no fifth terminal, `hicum2setup.c` 633)."

HICUM2_SELF_HEATING_INTRO = "The same params as `Hicum2` (the table above, row for row); the module exists because a carrier port is never optional (design 3.1 rule 4): it is ngspice's instance with its fifth terminal `temp`. The thermal port `dt` (`Thermal`, as HICUM names its thermal node) carries the temperature rise over the device temperature: the module computes its temperature from `device_kelvin(...) + dtemp + potential(dt)`, gives the dissipated power to `dt` and puts the thermal resistance `rth` and capacitance `cth` between `dt` and the reference. With `flsh` 0, or `rth` left out or 0, ngspice disconnects the terminal (`hicum2setup.c` 641) and the module leaves `dt` without a branch."

HICUM2_EXCLUSIONS = [
    "| `ic` (the vector of initial conditions) | hicum2 | `ic-vector`: the scalar params `icvbe`, `icvce`, `icvcs` |",
    "| `version` | hicum2 | `level-version`: the module |",
    "| `type`, `npn`, `pnp` | hicum2 | `type-keyword`: the param `polarity` |",
    "| `tk`, `dtsh`, `it` | hicum2 | none of the list: ngspice's table marks them settable, but `hicum2param.c` refuses them (`E_BADPARM`); they are read-only quantities and are the operating-point variables `tk`, `dtsh`, `it` (Decisions taken) |",
]

HICUM2_NOTES = [
    "**`Hicum2` keeps the thermal node inside; `Hicum2SelfHeating` makes it the port `dt`** (design 3.1 rule 4, 3.2 rule 5: HICUM names its thermal node `dT`, ngspice's terminal is `temp`). Both modules have the same params and share their equations through the functions of `hicum2.msl`. ngspice's instance param `dt` is the param `dtemp` (spec 22.13 rule 10), which also leaves the name `dt` to the thermal port.",
    "**HICUM's `ic` vector is the scalar params `icvbe`, `icvce`, `icvcs`**, named after ngspice's fields `HICUMicVBE`, `HICUMicVCE`, `HICUMicVCS` (`hicum2param.c` 48-63): given, the branch is held at the value in the operating point of a transient (section 16 H7). ngspice's table has no scalar names for them.",
    "**`favl` is the one `Option<f64>` of the model**: `hicumL2.cpp` 1759 limits the B-C voltage when it is given, even as 0. `rbx`, `re`, `rcx`, `rsu`, `t0`, `rth`, which the map lists as given-ness reads, are `f64 = 0.0`: ngspice reads each as `given && value != 0` (or `> 0`), which with the default 0 is the value test alone (decision 1: the read changes no value). The table says where each is read.",
    "**`tunode`, `flnqs`, `cfbe`, `flcono`, `flsh` are `i32`** (`IF_INTEGER` in ngspice's table), **`flcomp` is `f64`** (`IF_REAL`: a version number). ngspice returns no error for any of their values, so none has a `where` (design 3.5 rule 1); the table states what each value does.",
    "**`tk`, `dtsh`, `it` are not params**: ngspice's table writes them `IOPU`, but `HICUMparam` returns `E_BADPARM` for them; they are the device temperature, its rise by self-heating and the transfer current, reported as operating-point variables. Design 3.9 has no row for a settable-looking name that is read-only; the row of the table above says so.",
    "**`flcono` is a param that changes nothing**: ngspice-47 reads it nowhere (`hicum2noise.c` has no correlated noise); the module keeps it so a card that sets it is accepted, and its noise has no correlation term, as ngspice's.",
    "**The units are HICUM's manual's**: `c10` is A²s, `qp0` and `qavl` are charges, `favl` is 1/V, `vlim` is a voltage; the generic table of the tool gives other units to these names for other devices.",
]


def hicum2_table():
    """The table of the params of `Hicum2`, from the section `hicum2` of `models/bipolar.md`."""
    device = parse("bipolar")["hicum2"]
    units_of = dict(entry.split(":", 1) for entry in HICUM2_UNITS.split())
    lines = ["| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |", "| --- | --- | --- | --- | --- | --- | --- |",
             "| `polarity` | `npn`, `pnp` | `BjtPolarity = BjtPolarity::Npn` | — | The type keyword of the model card: `npn`, `pnp` (ngspice's `type`). | default (ngspice: an unknown type is `npn`, `hicum2setup.c` 38) | none |"]
    seen = set()
    for table, rows in (("instance", device.instance), ("model", device.model)):
        for row in rows:
            if row.typ in ("real vector", "string") or row.ngspice in HICUM2_READ_ONLY or row.ngspice in seen:
                continue
            seen.add(row.ngspice)
            if row.ngspice in HICUM2_ROWS:
                name, declaration, given, where = HICUM2_ROWS[row.ngspice]
            else:
                name, declaration, given, where = declare(device, row, table)
            unit = units_of.get(row.ngspice, "-").replace("~", " ")
            unit = "—" if unit == "-" else unit
            lines.append(f"| `{name}` | `{row.ngspice}` | {declaration} | {unit} | {meaning_of(row)} | {given} | {where} |")
            if row.ngspice == "off":
                for field, text in (("icvbe", "Initial B-E voltage"), ("icvce", "Initial C-E voltage"), ("icvcs", "Initial C-S voltage")):
                    lines.append(f"| `{field}` | `ic` | `Option<f64>` | V | {text} (an element of ngspice's `ic` vector). | option | none |")
    return lines


def hicum2_sections():
    """The sections `Hicum2(c, b, e, s)` and `Hicum2SelfHeating(c, b, e, s, dt)` of the page `bipolar`."""
    return (["## `Hicum2(c, b, e, s)`", "", HICUM2_INTRO, ""] + hicum2_table() + [""]
            + ["## `Hicum2SelfHeating(c, b, e, s, dt)`", "", HICUM2_SELF_HEATING_INTRO, ""])

# end of the HICUM level 2 block
# ---------------------------------------------------------------------------------------------------------------------


if __name__ == "__main__":
    which = sys.argv[1]
    (ROOT / "interface" / f"{which}.md").write_text(render(which, FAMILY_NOTES.get(which, [])))
