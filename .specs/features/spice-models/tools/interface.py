#!/usr/bin/env python3
"""Writes the interface page of a family of `std::spice` from the model map (`models/<family>.md`) and the rules of
design section 3. It decides nothing the rules leave open by itself: every such point is a row of `DECISIONS` below, with
its reason, and is printed in the page under "Decisions taken".

    python3 tools/interface.py jfet            # interface/jfet.md (Jfet, Jfet2)
    python3 tools/interface.py mesfet          # interface/mesfet.md
    python3 tools/interface.py bipolar         # interface/bipolar.md
    python3 tools/interface.py mosfet          # interface/mosfet.md
    python3 tools/interface.py soi             # interface/soi.md, and `hisim` interface/hisim.md
    python3 tools/interface.py bsim3           # interface/bsim.md, the sections of Bsim3 and its variants (T100)
    python3 tools/interface.py --check         # exits 1 when a page above is not what this tool writes
    python3 tools/interface.py --refresh-defaults   # models/setup_defaults.tsv from the ngspice source

A page is never edited by hand: what the rules cannot state of a row is a cell of `tools/interface_rows.tsv`. The repository
test `crates/piperine-repository-guards/tests/documentation/spice.rs` (module `interface_tool`) runs `--check`.

A param's declaration follows design 3.3 and 3.4: a real with a constant default is `f64 = default`; a real whose
default ngspice computes, or whose "given" flag the setup reads, is `Option<f64>` (the model task narrows it to `f64`
where the read changes no value, and says so in its notes); an integer that selects is `i32`; a flag is `bool`; the
vectors `ic` are the scalar params that already exist (design 3.9, `ic-vector`).
"""
import os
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


# where `--refresh-defaults` reads ngspice's C from; the pages themselves need no source: they read `models/setup_defaults.tsv`
NGSPICE = Path(os.environ.get("NGSPICE_DEVICES", "/var/tmp/ngspice-47-src/src/spicelib/devices"))
SETUP_DEFAULTS_FILE = ROOT / "models" / "setup_defaults.tsv"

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


def refresh_defaults():
    """Writes `models/setup_defaults.tsv` from the C files of the ngspice source."""
    lines = ["device\tngspice\tdefault"]
    for key in SETUP_FILES:
        lines.extend(f"{key}\t{name}\t{' '.join(text.split())}" for name, text in setup_defaults(key).items())
    SETUP_DEFAULTS_FILE.write_text("\n".join(lines) + "\n")


def read_defaults():
    """The defaults `models/setup_defaults.tsv` holds: `{device: {ngspice name: text}}`."""
    found = {key: {} for key in SETUP_FILES}
    if SETUP_DEFAULTS_FILE.exists():
        for line in SETUP_DEFAULTS_FILE.read_text().splitlines()[1:]:
            key, name, text = line.split("\t")
            found[key][name] = text
    return found


SETUP_DEFAULTS = read_defaults()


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
    name = RENAMES.get((device.key, row.ngspice), row.msl) if table == "model" or row.ngspice == "as" else row.msl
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


# the cells the model tasks and their reviews settled by reading the C that uses the param, where the generic rules cannot: a
# unit, a meaning, a default, a `where`. `interface_rows.tsv` holds one cell a line, under the device, the table and the
# ngspice name of its row
CELLS_FILE = Path(__file__).resolve().parent / "interface_rows.tsv"
CELL_COLUMNS = ("param", "ngspice", "declaration", "unit", "meaning", "given", "where")


def read_cells():
    """The cells of `interface_rows.tsv`: `{(device, table, ngspice name): {column: text}}`."""
    found = {}
    for number, line in enumerate(CELLS_FILE.read_text().splitlines()[1:], 2):
        device, table, name, column, text = line.split("\t")
        cells = found.setdefault((device, table, name), {})
        if column not in CELL_COLUMNS or column in cells:
            raise SystemExit(f"interface_rows.tsv:{number}: `{column}` is no column, or a second cell of one row")
        cells[column] = text
    return found


ROW_CELLS = read_cells()
CELLS_USED = set()


def table_of(device, rows, table, extra=()):
    """The markdown lines of the table of a module's params."""
    lines = ["| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |", "| --- | --- | --- | --- | --- | --- | --- |"]
    skipped = []
    for row in rows:
        if row.typ == "real vector" or row.ngspice in EXCLUDED_NAMES or (device.key, row.ngspice) in EXCLUDED_ROWS or row.ngspice in REFUSED_NAMES.get(device.key, ()):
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
        override = ROW_OVERRIDES.get((device.key, table, row.ngspice), ROW_OVERRIDES.get((device.key, row.ngspice), {}))
        unit, meaning, given = override.get("unit", unit), override.get("meaning", meaning), override.get("given", given)
        row_cells = dict(zip(CELL_COLUMNS, (f"`{name}`", f"`{row.ngspice}`", declaration, unit, meaning, given, where)))
        settled = ROW_CELLS.get((device.key, table, row.ngspice), {})
        CELLS_USED.update((device.key, table, row.ngspice, column) for column in settled if row_cells[column] != settled[column])
        row_cells.update(settled)
        lines.append("| " + " | ".join(row_cells[column] for column in CELL_COLUMNS) + " |")
    return lines, skipped


# the row of `polarity` of a device whose ngspice chooses a type when the card names none
POLARITY_ROWS = {
    "vdmos": "| `polarity` | `vdmosn`, `vdmosp`, `vdmos` (also `nchan`, `pchan`, rewritten by `inpcom.c` 8661-8682) | `VdmosPolarity = VdmosPolarity::Vdmosn` | — | The type keyword of the model card: `vdmosn` (or `vdmos`), `vdmosp`. | default: ngspice takes the n-type when the card names none (`vdmosset.c` 31-32) | none |",
}

# the type keywords as the list of names with no param shows them, where ngspice rewrites others to them
KEYWORDS_SHOWN = {"vdmos": "`vdmosn`, `vdmosp`, `vdmos` (and `nchan`, `pchan`, rewritten by `inpcom.c` 8661-8682)"}

# the names ngspice's table lists and its parameter function refuses, so the module has no param
REFUSED_NAMES = {"mos3": ("xd", "alpha", "input_delta"), "mos9": ("xd", "alpha", "input_delta")}


def section(device, module, ports, intro, extra_rows=()):
    """The text of one module's section."""
    shown = ", ".join(port.split(":")[0] for port in ports.split(", "))
    out = [f"## `{module}({shown})`", "", intro, ""]
    keyword = POLARITY.get(device.key)
    rows_text, skipped = table_of(device, device.instance, "instance")
    model_text, skipped_model = table_of(device, device.model, "model")
    seen = {line.split("|")[1] for line in rows_text[2:]}
    body = rows_text + [line for line in model_text[2:] if line.split("|")[1] not in seen]
    if device.key in POLARITY_ROWS:
        body.insert(2, POLARITY_ROWS[device.key])
    elif keyword:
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
            shown = KEYWORDS_SHOWN.get(device.key, ", ".join(f"`{word}`" for word in device.keywords))
            out.append(f"| {shown} | {device.key} | `type-keyword`: the param `polarity` |")
        if "thermal" in names:
            out.append(f"| `thermal` | {device.key} | `thermal-flag`: the `...SelfHeating` module |")
        out.append(f"| `sens_*` | {device.key} | `sens` |")
        if device.key in REFUSED_NAMES:
            names = ", ".join(f"`{name}`" for name in REFUSED_NAMES[device.key])
            out.append(f"| {names} | {device.key} | `refused-by-ngspice`: `{device.key}.c` lists them, `{device.key}mpar.c` has no case, so a card that sets one fails |")
    out.extend(compact_exclusions(devices))
    out.append("")
    return out


INTROS = {
    "jfet": "ngspice: element `J`, `.model ... njf|pjf`, level 1 (`jfet/`). Shichman-Hodges channel with the gate junction as two diodes; `rd` and `rs` above zero give the internal drain and source nodes (design 5.1).",
    "jfet2": "ngspice: element `J`, `.model ... njf|pjf level=2` (`jfet2/`). The Parker-Skellern model: the charge-control equations of the short-channel device with the thermal and drain-feedback relaxations; its parameter table differs from `Jfet`'s (design 3.1 rule 1).",
    "mes": "ngspice: element `Z`, `.model ... nmf|pmf level=1` (`mes/`). The Statz GaAs MESFET: the saturation voltage parameter `alpha`, the doping tail `b`, the gate junction as a diode; `rd` and `rs` above zero give the internal nodes.",
    "mesa": "ngspice: element `Z`, `.model ... nmf|pmf level=2|3|4` (`mesa/`). The Ytterdal MESA model: one table for the three levels, so `level` is the enum param `MesaLevel` (design 3.1 rule 2); its nodes: the primes of drain, source and gate and the two gate-junction nodes. Its ports are `d`, `g`, `s` (design 3.2 rule 5); the model's `d` (the depth) would clash with the port `d` (spec §8.2.11), so its param is `d_active` (design 3.2 rule 2; *PARA REVISÃO*).",
    "hfet1": "ngspice: element `Z`, `.model ... nhfet|phfet level=5` (`hfet1/`). The Cappy HFET with the dual-junction gate: `m1d`, `m2d`, `m1s`, `m2s` are the exponents of the gate-drain and gate-source junctions.",
    "hfet2": "ngspice: element `Z`, `.model ... nhfet|phfet level=6` (`hfet2/`). The HFET with a charge-control channel of its own; its parameter table is not `Hfet1`'s.",
    "bjt": "ngspice: element `Q`, `.model ... npn|pnp`, level 1 (`bjt/`). The Gummel-Poon model with the extensions of ngspice (`nkf`, the quasi-saturation set `rco`, `vo`, `gamma`, `qco`, the temperature coefficients). The substrate is a port (`s`, design 3.1 rule 5); `rc`, `re`, `rb` above zero give the internal collector, emitter and base nodes, and the substrate junction hangs from the collector or from the base by `subs`.",
    "vdmos": "ngspice: element `M`, `.model ... vdmos|vdmosn|vdmosp` (`vdmos/`). The power MOSFET on the level-1 channel with the body diode, the gate-drain and drain-source capacitances and the quasi-saturation of the drift region. Ports `d, g, s`; `VdmosSelfHeating` below adds the thermal ports `tj, tcase`.",
    "mos1": "ngspice: element `M`, `.model ... nmos|pmos level=1` (`mos1/`). Shichman-Hodges with the Meyer gate capacitances; `rd`, `rs` (or `rsh` with `nrd`, `nrs`) give the internal drain and source nodes.",
    "mos2": "ngspice: element `M`, `level=2` (`mos2/`). The Grove-Frohman model with the saturation voltage from the solution of a quartic, the narrow-channel and short-channel corrections, and the Meyer capacitances.",
    "mos3": "ngspice: element `M`, `level=3` (`mos3/`). The semi-empirical short-channel model: `eta`, `theta`, `kappa`, `delta` and the Meyer capacitances.",
    "mos6": "ngspice: element `M`, `level=6` (`mos6/`). The N-th power law model; ngspice has no noise and no AC entry for it (`DEVacLoad`, `DEVnoise` are `NULL` in `mos6init.c`). The library has no noise and the AC of the other Meyer levels (`mos1acld.c`): outside a transient the gate charge currents are the Meyer capacitances of the operating point times the rate of their voltage, so the small-signal sweep sees them as linear capacitors.",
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
    return PORTS["bjt"] if key in ("bjt", "vbic") else PORTS["jfet"]


def common_note(name, text):
    """The common decision `text` as the page `name` states it."""
    return next((own for head, own in FAMILY_COMMON.get(name, {}).items() if text.startswith(head)), text)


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
        out.extend(EXTRA_SECTIONS.get(device.key, []))
        out.extend(variant_sections(device.key))
        if device.key == "vdmos":
            out.extend(["## `VdmosSelfHeating(d, g, s, tj, tcase)`", "",
                        "The same params as `Vdmos` (the table above, row for row); the module exists because a carrier port is never optional (design 3.1 rule 4). It computes the temperature from `device_kelvin(...) + potential(tj)` and gives the dissipated power to `tj`; `rthjc`, `rthca`, `cthj`, `rth_ext`, `derating` are the thermal network of the model and are read by this module only.", "",
                        "**The thermal nodes carry the rise over the ambient, ngspice's the absolute temperature.** The potentials of `tj` and `tcase` are the rises of the junction and the case over the ambient, in kelvin, with the thermal reference at the ambient (design 3.7 rule 3). ngspice's thermal nodes carry the absolute temperature in degrees Celsius: its source `VdevTemp` holds the far end of `rthca` at the ambient (`vdmosload.c` 638-643, the instance's `temp`, else the circuit's). A thermal element a netlist places on ngspice's `tj` or `tc` therefore reads and drives the rise here; an element from `tc` to node 0 (as in `examples/vdmos/self-heating.sp`) pins ngspice's case near 0 °C and has no twin in the library's frame (the reason cell of that example in the Vdmos matrix).", ""])
    if name == "bipolar":
        out.extend(hicum2_sections())
    listed = exclusions(chosen)
    if name == "bipolar":
        listed[-1:-1] = HICUM2_EXCLUSIONS
    out.extend(listed)
    out.append("## Decisions taken")
    out.append("")
    icnames = ", ".join(f"`{row.msl}`" for row in chosen[0].instance if row.msl.startswith("icv")) or ", ".join(f"`{name}`" for name, _ in IC_SCALARS.get(chosen[-1].key, ()))
    common = [note.replace("{example}", EXAMPLE[name]).replace("{icnames}", icnames) for note in (common_note(name, text) for text in COMMON)]
    if any(device.key in IC_VECTORS for device in chosen):
        vectors = ", ".join(f"`{device.key}`" for device in chosen if device.key in IC_VECTORS)
        note = f"**`ic`** of {vectors} is the param `ic: [Option<f64>; N]`, each element `None` left out, under ngspice's own name, its elements in ngspice's order (ngspice's table has no scalar initial condition for them; design 3.9 `ic-vector`, ruling 2026-12-22): each given element holds its branch in the operating point of a transient (section 16 H7), so a card that gives a part of the vector is written as it is."
        common = [note if c.startswith("**`ic` and its vectors**") and not icnames else c for c in common]
        if icnames:
            common.append(note)
    for index, note in enumerate(common + notes + (HICUM2_NOTES if name == "bipolar" else []), 1):
        out.append(f"{index}. {note}")
    out.append("")
    return "\n".join(out)


# the example of rule 1 each family gives, from its own setup and temperature files
EXAMPLE = {
    "jfet": "ngspice's `xti` of the JFET adds a `pow` term only when it is given, so its default of 3 is not a default",
    "mesfet": "the `tf` of `Hfet1` is the temperature of the run, so not a constant",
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


# the common decisions a family states in its own words: `{page: {the bold head of the decision: its text}}`
FAMILY_COMMON = {
    "mosfet": {
        "**Selectors and counts are `i32`**": "**Selectors and counts are `i32`** (design 3.3); flags are `bool`. `tpg` and `nlev` have no `where`: ngspice computes with any integer and raises no error for either (ruling 2026-12-22; `mos1temp.c` 84-88; the `switch` on `nlev` of `mos1noi.c` 156 has no `default`).",
        "**`polarity`**": "**`polarity`** is the enum of ngspice's type keywords, default the first (the n-type); for `Mos1` to `Mos9` the model card always names one (`nmos`, `pmos`; spec 22.13 rule 9); `Vdmos` takes the n-type when the card names none (`vdmosset.c` 31-32), as the default does.",
    },
}


FAMILY_NOTES = {
    "jfet": [
        "**`Jfet2` is a module of its own** (design 3.1 rule 1: `level=2` selects another table). The Parker-Skellern equations are `Jfet2`'s; its params `hfe1`, `hfe2`, `hfg1`, `hfg2`, `lfg1`, `lfg2`, `acgam` have no description in ngspice's table (`jfet2parm.h`); their meanings and units are those of `psmodel.h` 70-103 and the equations of `psmodel.c` that read them.",
        "**`vtotc`, `betatce` and `xti` are `Option<f64>`**: `jfettemp.c` reads their given-ness (`vtotc` given selects `vto + vtotc ΔT` over `vto - tcv ΔT`; `betatce` given selects `beta 1.01^(betatce ΔT)` over `beta (T / tnom)^bex`; `xti` given adds the `pow` term).",
    ],
    "bipolar": [
        "**`subs` is `Option<i32>`**: left out it is 1 (vertical) for an `npn` and -1 (lateral) for a `pnp`; any other value is replaced by that default, as `bjtsetup.c` does (design 3.5 rule 2).",
        "**`areab` and `areac`** are `Option<f64>`, left out the emitter `area`.",
        "**The quasi-saturation set `rco`, `vo`, `gamma`, `qco`, `vg`, `cn`, `d`** is part of this module; ngspice enables it when `rco` is given (`bjtload.c` 507 reads `BJTintCollResistGiven`; `bjtsetup.c` 163 raises a value under 0.01 to 0.01), so `rco` is an `Option<f64>` and a card that gives it, even as 0, has the set.",
        "**`tlev` and `tlevc` carry the laws of the temperature equations as `i32`** with no unit: `tlev` 0, 1 and 3 select the laws of the currents and the gain, `tlevc` 0 and 1 those of the junction capacitances and potentials (the table of the rows `tlev`, `tlevc`); `quasimod` selects whether the quasi-saturation set follows the temperature; each accepts any integer, as ngspice does, and the rows say what another value computes.",
    ],
    "mesfet": [
        "**`area` is an instance param** as in the JFET; the `m` of the MESFET is not an alias of `area` but the parallel multiplier, a parameter of its own (`MES_M`, `mesparam.c` 28-30), and is the param `m`. `off` is a flag of `Mesfet`, `Mesa`, `Hfet1` and `Hfet2` (`mesparam.c` 40, `mesaparam.c` 44, `hfetparam.c` 43, `hfet2param.c` 33).",
        "**`Mesa` carries `level` as the enum `MesaLevel`** (levels 2, 3, 4 share one table, design 3.1 rule 2); the params of level-specific equations are `Option` or defaulted as the map says and the model task lists, per level, which it reads.",
        "**`m` of `Mesa`, `Hfet1`, `Hfet2` is the model's knee exponent and is `m_knee`**; the instance `m` is the multiplier (design 3.2 rule 2).",
        "**`Hfet1` and `Hfet2` are modules of their own**: ngspice's levels 5 and 6 have different tables. `Hfet1`'s `gatemod` is an `i32` selector, 0 when the card does not give it (ngspice zero-allocates the model and `hfetload.c` 275 tests `gatemod == 0`).",
        "**The defaults the setup sets** (`messetup.c`, `mesasetup.c`, `hfetsetup.c`, `hfet2setup.c`) are read from the C files into `models/setup_defaults.tsv` (`tools/interface.py --refresh-defaults`): a constant is the param's default and the param is `f64 = value` (design 3.4 rule 1; the table lists each, e.g. `klambda`, `kmu`, `kvto`, `kappa` 0, `eta1` 2); a param whose given-ness the temperature or load function reads keeps the `Option<f64>` though the setup gives it a constant (`eta2` and `d2` of `Hfet1` and `Hfet2`, `hfetload.c` 601, `hfet2load.c` 402); a default that depends on the polarity (`vt0` 0.15 or -0.15, `eta` 1.28 or 1.4, `mu`, `vs` of `Hfet1` and `Hfet2`) or on the run (`tf` the temperature of the run, `tlambda` and `teta0` the sentinel `DBL_MAX` that `mesatemp.c` replaces, `phib` 0.5 q) keeps the `Option<f64>` and the table's given-ness column states the setup's text.",
        "**A temperature a model card gives is in °C wherever ngspice adds 273.15 when it reads it**: `td`, `ts`, `tf`, `tlambda`, `teta0`, `teta1`, `tmu` of `Mesa` (`mesaparam.c` 64, 68; `mesamparam.c` 184-196, 224) and `tf` of `Hfet1` (`hfetmpar.c` 182). A default ngspice writes in kelvin is stated in °C (`tmu` 300.15 K is 27 °C; `teta1` 0 K is -273.15 °C).",
        "**`Mesa`'s ports are `d`, `g`, `s`** (design 3.2 rule 5): the model's `d` (the depth of the device) would clash with the port `d` (spec §8.2.11), so the param is `d_active` (a word, like `m_knee` and `ps_sat`; a trailing `_` is only for a keyword), a row of the rename table of design 3.2 rule 2 and spec §22.13 rule 6 (`d` to `d_active`, MESA; *PARA REVISÃO*, pending user review).",
    ],
    "mosfet": [
        "**`Vdmos` has the model `m` renamed `mj`** (the body-diode grading) and keeps the instance `m` as the multiplier; its `vdmos`, `vdmosn`, `vdmosp` keywords are the enum `VdmosPolarity`.",
        "**Which of `vto`, `kp`, `gamma`, `phi` is computed when left out**, per level (`mos*temp.c`, `mos*set.c`); each is `Option<f64>` and the body computes it in ngspice's order. `Mos1`: only when `tox` is given and non-zero (`mos1temp.c` 61): then `kp = u0 cox 1e-4` (`u0` 600 left out) and, when `nsub` is given and above 1.45e10 cm^-3 (ngspice writes `nsub*1e6 > 1.45e16`, the doping in m^-3; `mos1temp.c` 74), `phi` from `nsub`, `gamma` from `nsub` and `cox`, `vto` from `phi`, `gamma`, `nss`, `tpg`; with `tox` left out or 0 none is computed and `kp` is 2e-5. `Mos6`: the same, but its transconductance is `kc = 0.5 u0 cox 1e-4` (default 5e-5), and it has no `kp`. `Mos2`, `Mos3`, `Mos9`: `tox` is 1e-7 left out (`mos2temp.c` 62, `mos3set.c` 133, `mos9set.c` 133), so `kp` is always computed from `u0` (600 left out) and `phi`, `gamma`, `vto` from `nsub` when it is given (above 1.45e10 cm^-3 in `Mos2`, `mos2temp.c` 74; above the intrinsic density at `tnom`, `1.45e10 cm^-3` scaled by `nifact`, in `Mos3` and `Mos9`, `mos3temp.c` 51-54 and 70, `mos9temp.c` 52-55 and 71). A doping at or below that bound is refused (\"Nsub < Ni\"): the `where` of `nsub` (`Mos1`, `Mos2`, `Mos6`) or of `tnom` (`Mos3`, `Mos9`).",
        "**The model's `ps` of level 6 is `ps_sat`** and the instance `ps` is the source perimeter (design 3.2 rule 2): both are params, two rows of the table; `as` is `as_`.",
        "**`l` and `w` are `Option<f64>`**: left out they are ngspice's built-in `defl` and `defw` (100 µm), written in the body (design 3.4 rule 6); `ad` and `as_` are `Option<f64>`, left out 0.",
        "**The Meyer capacitances and the bulk junctions** are shared functions of the family (T68); `mjsw` and `cjsw` follow the table.",
        "**`xd`, `alpha` and `input_delta` of `Mos3` and `Mos9` have no param** (design 3.9, row `refused-by-ngspice`): `mos3.c` 150-154 and `mos9.c` 151-155 list them, but `mos3mpar.c` and `mos9mpar.c` have no case for them (`default: return(E_BADPARM)`, `mos3mpar.c` 202-203, `mos9mpar.c` 194-195), so a card that sets one fails (`inpgmod.c` 148-150). The depletion factor `alpha` and the width coefficient `xd` are computed from `nsub` in the body, as `mos3temp.c` computes them.",
    ],
}


# ---------------------------------------------------------------------------------------------------------------------
# VBIC (T109): the sections `Vbic(c, b, e, s)` and `VbicSelfHeating(c, b, e, s, tj)` of the page `bipolar`. Everything the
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
    ("vbic", "model", "rcx"): ("`Option<f64>`", "option: given, `vbicmpar.c` 43-49 stores at least 0.01 and `vbicsetup.c` makes the node `collector`; left out, `vbicsetup.c` sets 0 and the branch is a short", "none"),
    ("vbic", "model", "rbx"): ("`Option<f64>`", "option: given, `vbicmpar.c` 69-75 stores at least 0.01 and `vbicsetup.c` makes the node `base`; left out, `vbicsetup.c` sets 0 and the branch is a short", "none"),
    ("vbic", "model", "re"): ("`Option<f64>`", "option: given, `vbicmpar.c` 83-89 stores at least 0.01 and `vbicsetup.c` makes the node `emitter`; left out, `vbicsetup.c` sets 0 and the branch is a short", "none"),
    ("vbic", "model", "rs"): ("`Option<f64>`", "option: given, `vbicmpar.c` 90-96 stores at least 0.01 and `vbicsetup.c` makes the node `substrate`; left out, `vbicsetup.c` sets 0 and the branch is a short", "none"),
    ("vbic", "model", "dtemp"): ("`f64 = 0.0`", "default (renamed: the instance has its own `dtemp`, design 3.2 rule 3 does not merge two meanings)", "none"),
})

ROW_OVERRIDES.update({
    ("vbic", "model", "dtemp"): {"meaning": "Locale temperature difference: added to the device temperature of the temperature mapping of the model (`vbictemp.c` 176, `vbicload.c` 132), not to the thermal voltage of the limiting nor to the temperature of the thermal noise."},
    ("vbic", "ebbe"): {"meaning": "`exp(-vbbe / (nbbe vt))`: accepted, and replaced by the value ngspice computes at the device temperature (`vbictemp.c` 338-339, `vbicload.c` `EBBEatT`); the value given is read by nothing."},
    ("vbic", "vbcfwd"): {"meaning": "Maximum forward voltage of the B-C junction: accepted and read by nothing; the operating-region check of `vbicsoachk.c` (96-121) compares the B-C voltage with `vbefwd`."},
    ("vbic", "vbefwd"): {"meaning": "Maximum forward voltage of the B-E junction: the bound of the operating-region record, for the B-E and, as ngspice does (`vbicsoachk.c` 91-123), the B-C voltage."},
    ("vbic", "rcx"): {"meaning": "Extrinsic coll resistance: given, stored as at least 0.01 (`vbicmpar.c` 20, 43-49) and the node `collector` exists; left out, 0 and the branch is a short (`vbicsetup.c`)."},
    ("vbic", "off"): {"meaning": "Device initially off: the first Newton iterate of the operating point starts with the junctions at 0 V instead of at their critical voltage (`vbicload.c` 250-268); it changes the path to the operating point, never the answer (spec 22.13 rule 12)."},
    ("vbic", "rci"): {"meaning": "Intrinsic coll resistance: a value below 0.01 is read as 0.01 (`vbicmpar.c` 20, 50-56)."},
    ("vbic", "rbx"): {"meaning": "Extrinsic base resistance: given, stored as at least 0.01 (`vbicmpar.c` 20, 69-75) and the node `base` exists; left out, 0 and the branch is a short (`vbicsetup.c`)."},
    ("vbic", "rbi"): {"meaning": "Intrinsic base resistance: a value below 0.01 is read as 0.01 (`vbicmpar.c` 20, 76-82)."},
    ("vbic", "re"): {"meaning": "Intrinsic emitter resistance: given, stored as at least 0.01 (`vbicmpar.c` 20, 83-89) and the node `emitter` exists; left out, 0 and the branch is a short (`vbicsetup.c`)."},
    ("vbic", "rs"): {"meaning": "Intrinsic substrate resistance: given, stored as at least 0.01 (`vbicmpar.c` 20, 90-96) and the node `substrate` exists; left out, 0 and the branch is a short (`vbicsetup.c`)."},
    ("vbic", "rbp"): {"meaning": "Parasitic base resistance: a value below 0.01 is read as 0.01 (`vbicmpar.c` 20, 97-103)."},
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
                  "port, design 3.1 rule 5); `VbicSelfHeating` below adds the thermal port `tj`. Internal nodes: `collector` "
                  "(`rcx` given), `base` (`rbx` given), `emitter` (`re` given), `substrate` (`rs` given), and always "
                  "`collector_intrinsic`, `base_parasitic`, `base_intrinsic` (ngspice's `collCI`, `baseBP`, `baseBI`), and the "
                  "excess-phase nodes `xf1`, `xf2` when `td` is above zero.")
MODULES["vbic"] = "Vbic"
POLARITY["vbic"] = ("BjtPolarity", ["Npn", "Pnp"])

EXTRA_SECTIONS["vbic"] = [
    "## `VbicSelfHeating(c, b, e, s, tj)`", "",
    "The same params as `Vbic` (the table above, row for row); the module exists because a carrier port is never optional "
    "(design 3.1 rule 4). It is ngspice's five-terminal instance: the thermal node `tj` (a `Thermal` port, its potential the "
    "rise above the device temperature) receives the dissipated power and carries the thermal resistance `rth` and the "
    "capacitance `cth` to the ambient (`gnd`), both scaled by `area` and `m` as ngspice scales them. The model equations read "
    "the device temperature plus the rise, limited by `limitlog` with ngspice's tolerance of 100 K. Self-heating is on when "
    "`rth` is above zero and `selft` is left out or 1 (`vbicsetup.c` 471-481); off, the module contributes nothing to `tj` and "
    "reads no rise, as ngspice's instance does with its fifth node.", "",
]

FAMILY_NOTES["bipolar"] = FAMILY_NOTES["bipolar"] + [
    "**`Vbic` and `VbicSelfHeating` are ngspice's four- and five-terminal VBIC** (design 3.1 rule 4). ngspice ties a missing "
    "thermal node to ground (`inp2q.c` 80-82), so its four-terminal instance reads a rise of zero whatever `rth` is: `Vbic` "
    "has no thermal port and reads none, and `rth`, `cth`, `selft` are params of both modules (they are ngspice's model "
    "params), inert in `Vbic`. `level=4` and `level=9` both select this table; neither is a param. The thermal port of "
    "`VbicSelfHeating` is `tj` (design 3.2 rule 5, the name of a junction-temperature terminal; coordinator ruling "
    "2026-12-22, as `Hicum2SelfHeating`, `DiodeSelfHeating` and `VdmosSelfHeating`): an ngspice element's nodes have no "
    "names, and `dt` is an instance param of HICUM, so the port takes the name the library gives every thermal terminal.",
    "**`selft` is `Option<i32>`, `td` and `rth` are `f64 = 0.0`**: the setup reads the given flags of `td` and `rth` only "
    "together with `> 0` (`vbicsetup.c` 471-489), so a default of 0 gives the same results; `selft` changes the result when "
    "given (any value but 1 turns self-heating off) and when left out (on), so it stays an `Option`. ngspice refuses no value "
    "of any VBIC param: there is no `where`. Its setter replaces seven: a given `rcx`, `rci`, `rbx`, `rbi`, `re`, `rs` or `rbp` "
    "below 0.01, zero and negative values included, is stored as 0.01 (`R_MIN`, `vbicmpar.c` 20, 43-103), and the module "
    "reads each as `value.max(0.01)`. So a given `rcx`, `rbx`, `re`, `rs` always has its node (`vbicsetup.c` tests the stored "
    "value against 0): these four are `Option<f64>`, given the node and the clamped value, left out a short; `rci`, `rbi`, "
    "`rbp` default to 0.1, above the bound, and their nodes always exist.",
    "**The model's `dtemp` is the param `dtemp_model`**: the model and the instance both have a `dtemp`, with two meanings "
    "(the instance's is added to the run's temperature, the model's only to the device temperature of the temperature mapping, "
    "`vbictemp.c` 176 and `vbicload.c` 132), so design 3.2 rule 3 does not merge them and the module needs two names. This "
    "is the row `(vbic, model, dtemp) -> dtemp_model` of the closed rename table of design 3.2 rule 2 and spec 22.13 rule 6 "
    "(coordinator ruling 2026-12-22).",
    "**The instance temperature is ngspice's**: `vbictemp.c` 39-41 adds the instance `dtemp` to `temp` when both are given, "
    "where `device_kelvin(temp, dtemp)` ignores `dtemp`; the module calls `device_kelvin` and adds `dtemp` when `temp` is "
    "given (spec 22.13 rule 10 is kept: the call is there, and the sum is ngspice's).",
    "**`ebbe` and `vbcfwd` are params that nothing reads**: ngspice accepts both and replaces `ebbe` by its own value "
    "(`vbictemp.c` 338-339), and its operating-region check reads `vbefwd` for the B-C voltage too (`vbicsoachk.c` 91-123). "
    "They are params because ngspice accepts them (design 3.9 is closed); their `///` says they are not read. **Coverage** "
    "(coordinator ruling 2 of the second lane-d fix round): every param of `Vbic` and `VbicSelfHeating` is set by name in "
    "some twin, so the ceiling of `bipolar/vbic` in `coverage.tsv`, the count of params no twin sets "
    "(`src/spice/gates.rs`), is 0. Every param but nine also moves a compared answer above its contract (measured with "
    "ngspice-47, the param removed). **The nine inert by effect**, each with its reason and what holds it instead: "
    "`vbe_max`, `vbc_max`, `vce_max`, `vsub_max`, `vbefwd`, `vbcfwd`, `vsubfwd` only write records (`vbicsoachk.c` prints "
    "and changes no vector), so the cell `soa_limits` holds that they change nothing and the test "
    "`the_vbic_writes_a_record_for_each_bound_ngspice_warns_of` holds the records of the twin `safe_operating_area` to the "
    "warnings ngspice-47 prints for it under `.options warn=2`; `ebbe` is replaced, as above; `off` changes the path to the "
    "operating point, never the answer (spec 22.13 rule 12; `vbicload.c` 250-268): the cell `cut_off` sets it where the "
    "circuit has one operating point, and ngspice-47 brings a latch of two npn with `off` on one to the same state as "
    "without it (its source stepping starts from zero). `icvbe` and `icvce` move the answer: the deck "
    "`initial_conditions` has no `.ic` line, so ngspice's `uic` start takes the junction voltages from them "
    "(`vbicload.c` 238-249; `vbicgetic.c` reads the node `.ic` only for a value not given), and removing either moves "
    "the answer by more than 300 times the contract.",
    "**`vers` and `vref`** (the VBIC revision, 1.2, and a reference version) are read by no equation of `vbic/`: they are "
    "the `level-version` row of design 3.9.",
    "**Units** are those of the VBIC 1.2 parameter list (`gamm`, `hrcf`, `qtf`, `wbe`, `wsp`, `art`, `qbm`, the `x...` "
    "exponents and the noise coefficients are pure numbers; `avc1` is 1/V and `avc2` V; `tnf`, `tavc`, `tnbbe`, `tvbbe1` are "
    "1/K and `tvbbe2` 1/K^2; the activation energies are eV).",
    "**The reported quantities** of `vbicask.c` are named `let`s of the `analog` block (design 3.8): `vbe`, `vbc`, `ic`, `ib`, "
    "`ie`, `p`, `beta`, `gm`, `go`, `gpi`, `gmu`, `gx`, `cbe`, `cbex`, `cbc`, `cbcx`, `cbep`, `cbcp`, `qbe`, `qbc`; the substrate "
    "current `is` is `is_` (design 3.8 rule 1): spec 21 rule 5 accepts a `let is` in the `analog` block, but the param `is` "
    "keeps the path `<instance>.is` and the shadowing `let` is not listed, so the host could not read the current under "
    "ngspice's name; the trailing `_` is the one spec 22.13 rule 6 gives a keyword. The rename table of `generate.rs` has no "
    "row for it: it renames card names, and a reported quantity is on no card. `power` and `betad` are ngspice aliases of "
    "`p` and `beta`.",
    "**The safe-operating-area check** (`vbicsoachk.c`) is an `on settle()` reaction in the form of `Capacitor`'s: a record "
    "with the fields `voltage` and `limit` on a stream of its own per exceeded limit (`vbic_base_emitter_over_voltage` for "
    "`vbe_max`, `vbic_base_collector_over_voltage` for `vbc_max`, `vbic_collector_emitter_over_voltage` for `vce_max`, "
    "`vbic_collector_substrate_over_voltage` for `vsub_max`), one on `vbic_substrate_forward_bias` when the substrate "
    "junction is forward biased beyond `vsubfwd`, and the "
    "operating-region record (off, saturation, forward, reverse) that ngspice prints only under `.option soacheck=2`: here it "
    "is a stream of its own, which a host reads by subscribing to it.",
]

PAGES["bipolar"]["devices"].append("vbic")
# HICUM level 2 (T113): the sections `Hicum2` and `Hicum2SelfHeating` of the page `bipolar`, its rows with no param and
# its decisions. Kept apart from the generic rules above: the units of HICUM's names are its manual's (several names
# mean another quantity in other devices), and the given-ness of each row is the one `hicum2setup.c` and `hicumL2.cpp`
# read. `render` appends these to the page `bipolar` after the sections of its `devices`.

HICUM2_UNITS = """
area:- ic:V m:- temp:°C dt:K tnom:°C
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

# the instance rows that are no param: `hicum2param.c` refuses them (`E_BADPARM`), they are read-only quantities, the
# `read-only` row of design 3.9 (ruling 2026-12-22)
HICUM2_READ_ONLY = {"tk", "dtsh", "it"}

# the rows whose declaration or given-ness the generic rules cannot state: what `hicum2setup.c`, `hicumL2.cpp` and
# `hicumL2temp.cpp` do with them; `(name, declaration, given-ness, where)`
HICUM2_ROWS = {
    "area": ("area", "`f64 = 1.0`", "default", "none"),
    "dt": ("dt", "`f64 = 0.0`", "default (ngspice adds it to the temperature even when `temp` is given, `hicumL2temp.cpp` 131)", "none"),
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

# the rows whose meaning ngspice's table does not state as the module reads it: `off` is path-only (spec 22.13 rule 12)
HICUM2_MEANINGS = {
    "off": "Device initially off: a path-only param. It seeds the first Newton iterate with the junctions at 0 V, as ngspice's MODEINITJCT seed and INITFIX test do (`hicumL2.cpp` 1267, 1285, 2749), and changes the path to the operating point, never the answer (spec 22.13 rule 12).",
}

HICUM2_INTRO = "ngspice: element `Q`, `.model ... npn|pnp`, level 8 (`hicum2/`). HICUM level 2 (version 2.4.0 of the model): the transfer current of the generalized integral charge-control relation, whose hole charge the model iterates in a loop of its own (`calc_it`, `hicumL2.cpp` 997-1080), the base, avalanche, tunnelling and substrate currents, the depletion and minority charges, the vertical non-quasi-static nodes and the lateral NQS shunt of the base resistance. The substrate is a port (`s`, design 3.1 rule 5). `rcx`, `rbx`, `re`, `rsu` given and non-zero, and `rbi0` non-zero, give the internal nodes `ci`, `bp`, `ei`, `si`, `bi`; `flsh` 1 or 2 with `rth` above 0 gives the internal thermal node `tj` of the temperature rise, which this module keeps inside (ngspice creates it when the instance has no fifth terminal, `hicum2setup.c` 633; the node is not named `dt`, HICUM's name, because the instance param `dt` has that name)."

HICUM2_SELF_HEATING_INTRO = "The same params as `Hicum2` (the table above, row for row); the module exists because a carrier port is never optional (design 3.1 rule 4): it is ngspice's instance with its fifth terminal `temp`. The thermal port `tj` (`Thermal`) carries the temperature rise over the device temperature: the module computes its temperature from `device_kelvin(...) + dt + potential(tj)`, gives the dissipated power to `tj` and puts the thermal resistance `rth` and capacitance `cth` between `tj` and the reference. With `flsh` 0, or `rth` left out or 0, ngspice disconnects the terminal (`hicum2setup.c` 641) and the module leaves `tj` without a branch."

HICUM2_EXCLUSIONS = [
    "| `version` | hicum2 | `level-version`: the module |",
    "| `type`, `npn`, `pnp` | hicum2 | `type-keyword`: the param `polarity` |",
    "| `tk`, `dtsh`, `it` | hicum2 | `read-only`: ngspice's table marks them settable, but `hicum2param.c` refuses them (`E_BADPARM`); they are the operating-point variables `tk`, `dtsh`, `it` |",
]

HICUM2_NOTES = [
    "**`Hicum2` keeps the thermal node inside; `Hicum2SelfHeating` makes it the port `tj`** (design 3.1 rule 4, 3.2 rule 5). ngspice's names win (ruling 2026-12-22): the instance param is `dt` (`IP(\"dt\", HICUM_DTEMP)`, `hicum2.c`), as ngspice names it, and `temp` stays; ngspice adds `dt` to a given `temp` too (`hicumL2temp.cpp` 129-131), so the module reads `device_kelvin(temp, 0.0) + dt`, not the `device_kelvin(temp, dtemp)` of spec 22.13 rule 10, which names that exception; so the thermal node cannot be `dt`, HICUM's own name for it (`dT`), nor `temp`, ngspice's name of the fifth terminal and of a param. It is `tj`, the name design 3.2 rule 5 gives a junction-temperature terminal, in both modules (a port of `Hicum2SelfHeating`, an internal node of `Hicum2`). Both modules have the same params and share their equations through the functions of `hicum2.msl`.",
    "**HICUM's `ic` is the param `ic: [Option<f64>; 3] = [None, None, None]`** in ngspice's order, the B-E, the C-E and the C-S voltage (`hicum2param.c` 48-63, the fields `HICUMicVBE`, `HICUMicVCE`, `HICUMicVCS`): ngspice's table has only the vector, so the vector is the param (rulings 2026-12-22, and 9 of the lane-d fix round). A card giving k values gives the first k, as ngspice's vector of one, two or three elements does; each given value holds its branch in the operating point of a transient (section 16 H7), node differences with no sign. A value left out holds nothing: the branch takes the operating point, where ngspice takes the node difference of the `.ic` values (`hicum2getic.c` 33-47). ngspice names the third the C-S voltage (`hicum2getic.c` 43-47) but its load uses it as the S-C junction voltage (`hicumL2.cpp` 1255): the module holds `v(si, ci)` at it, as the load does. The reported collector current, ngspice's `ic`, collides with the param and is `ic_` (spec 21 rule 5, as VBIC's `is_`).",
    "**`favl` is the one `Option<f64>` of the model**: `hicumL2.cpp` 1759 limits the B-C voltage when it is given, even as 0. `rbx`, `re`, `rcx`, `rsu`, `t0`, `rth`, which the map lists as given-ness reads, are `f64 = 0.0`: ngspice reads each as `given && value != 0` (or `> 0`), which with the default 0 is the value test alone (decision 1: the read changes no value). The table says where each is read.",
    "**`tunode`, `flnqs`, `cfbe`, `flcono`, `flsh` are `i32`** (`IF_INTEGER` in ngspice's table), **`flcomp` is `f64`** (`IF_REAL`: a version number). ngspice returns no error for any of their values, so none has a `where` (design 3.5 rule 1); the table states what each value does.",
    "**`tk`, `dtsh`, `it` are not params**: ngspice's table writes them `IOPU`, but `HICUMparam` returns `E_BADPARM` for them; they are the device temperature, its rise by self-heating and the transfer current, reported as operating-point variables. They are the row `read-only` of design 3.9 (ruling 2026-12-22).",
    "**`flcono` is a param that changes nothing**: ngspice-47 reads it nowhere (`hicum2noise.c` has no correlated noise); the module keeps it so a card that sets it is accepted, and its noise has no correlation term, as ngspice's.",
    "**A pnp is HICUM's, the type applied once** (ruling 6 of the lane-d fix round, 2026-12-22): the junction voltages are `type` times the node differences and the currents and charges are contributed as `type` times the model's values, so a pnp is the npn of the same card mirrored. ngspice-47 multiplies the junction voltages by `type` a second time (`hicumL2.cpp` 1790-1797) and its pnp solves no circuit, so a pnp has no oracle: its matrix cell is a `reason` and a closed-form test holds the pnp to the mirrored npn (`deviations.md` HICUM-1).",
    "**Coverage by effect** (ruling 10 of the lane-d fix round): every param is set by a twin of `tests/spice/bipolar/hicum2/` in a cell where removing it moves ngspice-47's answer above the cell's contract (measured on scratch decks), `kf`, `af` and `cfbe` through the per-source noise cells. Six are inert by effect, moving no compared output, and each is still set by name in a twin of the directory: `off` (in `area_multiplier`) changes the path to the operating point, never the answer (spec 22.13 rule 12), a path-only param; `flcono` (in `parameter_coverage`) is read by no ngspice file (decision 26); `vbe_max`, `vbc_max`, `vce_max` (in `parameter_coverage`) only print warnings in ngspice (`hicum2soachk.c`), which no contract compares, and the records the module writes past each bound are read by `a_hicum2_past_each_safe_operating_area_bound_writes_its_record_and_one_inside_writes_none` (bench `soa_records.msl`); `polarity` (in `gummel_pnp.msl`, the fixture of the reason cell `gummel_pnp`) has no oracle (`deviations.md` HICUM-1) and is held by the closed form `a_hicum2_pnp_is_the_npn_mirrored`. `Hicum2SelfHeating` shares every equation and is run by `self_heating_port`. The ceiling of `coverage.tsv` is the gate's by-name count, the params no MSL twin of the directory sets: 0 for both modules.",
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
            lines.append(f"| `{name}` | `{row.ngspice}` | {declaration} | {unit} | {HICUM2_MEANINGS.get(row.ngspice, meaning_of(row))} | {given} | {where} |")
            if row.ngspice == "off":
                lines.append("| `ic` | `ic` | `[Option<f64>; 3] = [None, None, None]` | V | Initial conditions in ngspice's order: the B-E, the C-E and the C-S voltage, the third held as the S-C junction voltage (`hicum2param.c` 48-63, `hicumL2.cpp` 1255). | each element an option: a given one holds its branch at its value in the operating point of a transient | none |")
    return lines


def hicum2_sections():
    """The sections `Hicum2(c, b, e, s)` and `Hicum2SelfHeating(c, b, e, s, tj)` of the page `bipolar`."""
    return (["## `Hicum2(c, b, e, s)`", "", HICUM2_INTRO, ""] + hicum2_table() + [""]
            + ["## `Hicum2SelfHeating(c, b, e, s, tj)`", "", HICUM2_SELF_HEATING_INTRO, ""])

# end of the HICUM level 2 block
# ---------------------------------------------------------------------------------------------------------------------


# ======================================================================================================================
# The bsim3 block (T100). The family `bsim` has more than one writer: this block writes the sections of `Bsim3` and of
# what `Bsim3V32`, `Bsim3V1`, `Bsim3V0` change, `python3 tools/interface.py bsim3` (into `interface/bsim.md`). The
# generic rules above serve the small models; BSIM3's 423 model params need their own unit table (the BSIM3v3.3 manual,
# appendix A), the binning rows (`l*`, `w*`, `p*`, by the base each scales) and the `where`s of the fatal checks of
# `b3check.c` and `b3temp.c`. Nothing here changes what the other families print.
# ======================================================================================================================

# The unit of each BSIM3 base name (manual appendix A; `b3set.c` comments). `—` is a pure number.
BSIM3_UNITS = {
    "capmod": "—", "mobmod": "—", "noimod": "—", "nqsmod": "—", "acnqsmod": "—", "acm": "—", "calcacm": "—", "paramchk": "—",
    "binunit": "—", "tox": "m", "toxm": "m", "cdsc": "F/m^2", "cdscb": "F/(V m^2)", "cdscd": "F/(V m^2)", "cit": "F/m^2",
    "nfactor": "—", "xj": "m", "vsat": "m/s", "at": "m/s", "a0": "—", "ags": "1/V", "a1": "1/V", "a2": "—", "keta": "1/V",
    "nsub": "cm^-3", "nch": "cm^-3", "ngate": "cm^-3", "gamma1": "V^0.5", "gamma2": "V^0.5", "vbx": "V", "vbm": "V", "xt": "m",
    "k1": "V^0.5", "kt1": "V", "kt1l": "V m", "kt2": "—", "k2": "—", "k3": "—", "k3b": "1/V", "w0": "m", "nlx": "m", "dvt0": "—",
    "dvt1": "—", "dvt2": "1/V", "dvt0w": "1/m", "dvt1w": "1/m", "dvt2w": "1/V", "drout": "—", "dsub": "—", "vth0": "V",
    "ua": "m/V", "ua1": "m/V", "ub": "(m/V)^2", "ub1": "(m/V)^2", "uc": "m/V^2 (`mobmod` 1, 2), 1/V (`mobmod` 3)",
    "uc1": "m/V^2 (`mobmod` 1, 2), 1/V (`mobmod` 3)", "u0": "m^2/(V s) (a value above 1 is read in cm^2/(V s))", "ute": "—",
    "voff": "V", "tnom": "°C", "cgso": "F/m", "cgdo": "F/m", "cgbo": "F/m", "xpart": "—", "elm": "—", "delta": "V",
    "rsh": "Ω/□", "rdsw": "Ω µm^wr", "prwg": "1/V", "prwb": "V^-0.5", "prt": "Ω µm^wr", "eta0": "—", "etab": "1/V",
    "pclm": "—", "pdiblc1": "—", "pdiblc2": "—", "pdiblcb": "1/V", "pscbe1": "V/m", "pscbe2": "m/V", "pvag": "—",
    "js": "A/m^2", "jsw": "A/m", "pb": "V", "nj": "—", "xti": "—", "mj": "—", "pbsw": "V", "mjsw": "—", "pbswg": "V",
    "mjswg": "—", "cj": "F/m^2", "vfbcv": "V", "vfb": "V", "cjsw": "F/m", "cjswg": "F/m", "tpb": "V/K", "tcj": "1/K",
    "tpbsw": "V/K", "tcjsw": "1/K", "tpbswg": "V/K", "tcjswg": "1/K", "acde": "m/V", "moin": "V^0.5", "noff": "—",
    "voffcv": "V", "lintnoi": "m", "lint": "m", "ll": "m^(1+lln)", "llc": "m^(1+lln)", "lln": "—", "lw": "m^(1+lwn)",
    "lwc": "m^(1+lwn)", "lwn": "—", "lwl": "m^(1+lln+lwn)", "lwlc": "m^(1+lln+lwn)", "lmin": "m", "lmax": "m", "xl": "m",
    "xw": "m", "wr": "—", "wint": "m", "dwg": "m/V", "dwb": "m/V^0.5", "wl": "m^(1+wln)", "wlc": "m^(1+wln)", "wln": "—",
    "ww": "m^(1+wwn)", "wwc": "m^(1+wwn)", "wwn": "—", "wwl": "m^(1+wln+wwn)", "wwlc": "m^(1+wln+wwn)", "wmin": "m",
    "wmax": "m", "b0": "m", "b1": "m", "cgsl": "F/m", "cgdl": "F/m", "ckappa": "V", "cf": "F/m", "clc": "m", "cle": "—",
    "dwc": "m", "dlc": "m", "hdif": "m", "ldif": "m", "ld": "m", "rd": "Ω m", "rs": "Ω m", "rdc": "Ω", "rsc": "Ω",
    "wmlt": "—", "alpha0": "m/V", "alpha1": "1/V", "beta0": "V", "ijth": "A",
    "noia": "1/(eV m^3) s^(1-ef)", "noib": "1/(eV m) s^(1-ef)", "noic": "m/eV s^(1-ef)", "em": "V/m", "ef": "—", "af": "—",
    "kf": "A^(2-af) s^(1-ef) F", "vgs_max": "V", "vgd_max": "V", "vgb_max": "V", "vds_max": "V", "vbs_max": "V",
    "vbd_max": "V", "vgsr_max": "V", "vgdr_max": "V", "vgbr_max": "V", "vbsr_max": "V", "vbdr_max": "V",
    "l": "m", "w": "m", "m": "—", "ad": "m^2", "as": "m^2", "pd": "m", "ps": "m", "nrd": "—", "nrs": "—", "off": "—",
    "geo": "—", "delvto": "V", "mulu0": "—", "icvgs": "V", "icvds": "V", "icvbs": "V",
}

# The `where` of each BSIM3 param that carries one: the selectors' accepted values and the fatal checks of `b3check.c`
# (`Fatal_Flag = 1`) and `b3temp.c` (`ERR_FATAL`), each written on the last param it reads (design 3.5 rule 3). The
# size-dependent checks read the binned value (`binned(...)` of the model file) at the instance's `l` and `w`.
BSIM3_WHERES = {
    "geo": "none (`devsup.c` 309-333: 0 and 2 leave the drain unshared, 0 and 1 the source, any other value shares both)",
    "capmod": "`capmod >= 0 && capmod <= 3` (`b3ld.c` 1255-2240: one branch each; another value reads unset charges)",
    "mobmod": "none (`b3ld.c` 804-822: any value but 1 and 2 runs the third form)",
    "noimod": "`noimod >= 1 && noimod <= 6` (`b3noi.c` 181-218: any other value adds an unset local as the channel noise)",
    "acm": "`acm` one of 0, 1, 2, 3, 11, 12, 13 (`devsup.c` 208, 263, 382: any other value leaves the resistances and saturation currents unset)",
    "calcacm": "none (`devsup.c` 281, 294, 491, 510 test `== 1`)",
    "paramchk": "none (`b3check.c` 234 tests `== 1`)",
    "binunit": "none (`b3temp.c` 240 tests `== 1`)",
    "tox": "`tox > 0.0` (`b3check.c` 61, fatal)",
    "toxm": "given, `> 0.0` (`b3check.c` 67, fatal)",
    "xl": "`leff > 0` (`b3temp.c` 203, fatal) and `lintnoi <= leff / 2` (`b3check.c` 73, fatal)",
    "wwl": "`weff > 0` (`b3temp.c` 211, fatal)",
    "dwc": "`weffCV > 0` (`b3temp.c` 227, fatal)",
    "dlc": "`leffCV > 0` (`b3temp.c` 219, fatal)",
    "ijth": "`ijth >= 0.0` (`b3check.c` 200, fatal)",
    "pnlx": "binned `nlx >= -leff` (`b3check.c` 55, fatal)",
    "pnch": "binned `nch > 0` (`b3check.c` 79, fatal)",
    "pnsub": "binned `nsub > 0` (`b3check.c` 84, fatal)",
    "pngate": "binned `ngate` in `[0, 1e25]` (`b3check.c` 89, 94, fatal)",
    "pxj": "binned `xj > 0` (`b3check.c` 99, fatal)",
    "pdvt1": "binned `dvt1 >= 0` (`b3check.c` 105, fatal)",
    "pdvt1w": "binned `dvt1w >= 0` (`b3check.c` 111, fatal)",
    "pw0": "binned `w0 != -weff` (`b3check.c` 117, fatal)",
    "pdsub": "binned `dsub >= 0` (`b3check.c` 122, fatal)",
    "pb1": "binned `b1 != -weff` (`b3check.c` 126, fatal)",
    "pute": "none: `u0temp > 0` (`b3check.c` 130, fatal) reads the run's temperature, so it is a `fatal` of `on settle()` (decision 10)",
    "pdelta": "binned `delta >= 0` (`b3check.c` 137, fatal)",
    "pat": "none: `vsattemp > 0` (`b3check.c` 142, fatal) reads the run's temperature, so it is a `fatal` of `on settle()` (decision 10)",
    "ppclm": "binned `pclm > 0` (`b3check.c` 149, fatal)",
    "pdrout": "binned `drout >= 0` (`b3check.c` 154, fatal)",
    "pclc": "binned `clc >= 0` (`b3check.c` 207, fatal)",
}

# The declaration and given-ness of the BSIM3 params the generic rules do not state.
BSIM3_DECLARATIONS = {
    "m": ("`Option<f64>`", "option: left out `multiplicity()`, else 1 (design 3.7 rule 4)"),
    "ad": ("`Option<f64>`", "option: left out 0; `acm` 2, 3, 12 (with `calcacm` 1) read the given-ness and compute the area from `hdif`, `wmlt`, `w` (`devsup.c` 280-330)"),
    "as": ("`Option<f64>`", "option: as `ad`, for the source"),
    "pd": ("`Option<f64>`", "option: as `ad`, the perimeter"),
    "ps": ("`Option<f64>`", "option: as `ad`, the source perimeter"),
    "nrd": ("`Option<f64>`", "computed: left out 1 when `acm` is 0, else 0 (`b3set.c` 933); `acm` 2, 3, 12, 13 read the given-ness (`devsup.c` 217)"),
    "nrs": ("`Option<f64>`", "computed: as `nrd` (`b3set.c` 956)"),
    "nqsmod": ("`i32 = 0`", "default: one param for the instance and the model rows (design 3.2 rule 1); a value other than 0 or 1 is replaced by 0, as `b3set.c` 73 and 966 do (a body `let`)"),
    "acnqsmod": ("`i32 = 0`", "default: one param for the instance and the model rows; a value other than 0 or 1 is replaced by 0 (`b3set.c` 79, 973; a body `let`)"),
    "icvgs": ("`Option<f64>`", "option: given, the branch is held at it in the operating point of a transient; left out, the seed of `MODEINITJCT` is 0 (`b3set.c` 946)"),
    "icvds": ("`Option<f64>`", "option: as `icvgs`"),
    "icvbs": ("`Option<f64>`", "option: as `icvgs`"),
    "toxm": ("`Option<f64>`", "computed: left out `tox` (`b3set.c` 88)"),
    "nsub": ("`f64 = 6e16`", "default (`b3temp.c` 640 reads its given-ness only for a warning)"),
    "nch": ("`Option<f64>`", "computed: left out 1.7e17, but when `gamma1` is given the binned value after the check is `3.021e22 (gamma1 cox)^2` (`b3temp.c` 617)"),
    "gamma1": ("`Option<f64>`", "computed: left out `5.753e-12 sqrt(nch) / cox` binned (`b3temp.c` 667), unless `k1` or `k2` is given"),
    "gamma2": ("`Option<f64>`", "computed: left out `5.753e-12 sqrt(nsub) / cox` binned (`b3temp.c` 671)"),
    "vbx": ("`Option<f64>`", "computed: left out `phi - 7.7348e-4 nch xt^2` binned (`b3temp.c` 659), forced negative"),
    "xt": ("`f64 = 1.55e-7`", "default (the given-ness is read only for a warning, `b3temp.c` 644)"),
    "k1": ("`Option<f64>`", "computed: when `k1` and `k2` are both left out, both follow from `gamma1`, `gamma2`, `vbx`, `vbm` (`b3temp.c` 676-683); when only one is given, the other is 0.53 or -0.0186 (`b3temp.c` 628-640)"),
    "k2": ("`Option<f64>`", "computed: as `k1`"),
    "dsub": ("`Option<f64>`", "computed: left out `drout` (`b3set.c` 157)"),
    "vth0": ("`Option<f64>`", "computed: left out `type (vfb + phi + k1 sqrt(phi))` binned (`b3temp.c` 701); the setup's ±0.7 is replaced before any read"),
    "uc": ("`Option<f64>`", "computed: left out -0.0465 when `mobmod` is 3, else -0.0465e-9 (`b3set.c` 170)"),
    "uc1": ("`Option<f64>`", "computed: left out -0.056 when `mobmod` is 3, else -0.056e-9 (`b3set.c` 172)"),
    "u0": ("`Option<f64>`", "computed: left out 0.067 for `Nmos`, 0.025 for `Pmos` (`b3set.c` 174)"),
    "tnom": ("`f64 = 27.0`", "computed (ngspice: the run's nominal temperature, design 3.4 rule 6)"),
    "cgso": ("`Option<f64>`", "computed: left out `dlc cox - cgsl` when `dlc` is given and positive, else `0.6 xj cox` (`b3set.c` 829)"),
    "cgdo": ("`Option<f64>`", "computed: left out `dlc cox - cgdl` when `dlc` is given and positive, else `0.6 xj cox` (`b3set.c` 821)"),
    "cgbo": ("`Option<f64>`", "computed: left out `2 dwc cox` (`b3set.c` 838)"),
    "pbswg": ("`Option<f64>`", "computed: left out `pbsw` (`b3set.c` 859)"),
    "mjswg": ("`Option<f64>`", "computed: left out `mjsw` (`b3set.c` 865)"),
    "cjswg": ("`Option<f64>`", "computed: left out `cjsw` (`b3set.c` 849)"),
    "vfb": ("`Option<f64>`", "computed: left out `type vth0 - phi - k1 sqrt(phi)` binned when `vth0` is given, else -1 (`b3temp.c` 693)"),
    "llc": ("`Option<f64>`", "computed: left out `ll` (`b3set.c` 768)"),
    "lwc": ("`Option<f64>`", "computed: left out `lw` (`b3set.c` 774)"),
    "lwlc": ("`Option<f64>`", "computed: left out `lwl` (`b3set.c` 780)"),
    "wlc": ("`Option<f64>`", "computed: left out `wl` (`b3set.c` 790)"),
    "wwc": ("`Option<f64>`", "computed: left out `ww` (`b3set.c` 796)"),
    "wwlc": ("`Option<f64>`", "computed: left out `wwl` (`b3set.c` 802)"),
    "cf": ("`Option<f64>`", "computed: left out `2 EPSOX / PI log(1 + 0.4e-6 / tox)` (`b3set.c` 818)"),
    "dwc": ("`Option<f64>`", "computed: left out `wint` (`b3set.c` 808)"),
    "dlc": ("`Option<f64>`", "computed: left out `lint` (`b3set.c` 810); its given-ness also selects the default of `cgso` and `cgdo`"),
    "noia": ("`Option<f64>`", "computed: left out 1e20 for `Nmos`, 9.9e18 for `Pmos` (`b3set.c` 871)"),
    "noib": ("`Option<f64>`", "computed: left out 5e4 for `Nmos`, 2.4e3 for `Pmos` (`b3set.c` 877)"),
    "noic": ("`Option<f64>`", "computed: left out -1.4e-12 for `Nmos`, 1.4e-12 for `Pmos` (`b3set.c` 883)"),
    "vgb_max": ("`Option<f64>`", "option: left out `vgs_max` is the bound of `vgb`, given its own (`b3soachk.c` 59)"),
    "vbs_max": ("`Option<f64>`", "option: left out `vbd_max` is the bound of `vbs` (`b3soachk.c` 185)"),
    "vgsr_max": ("`Option<f64>`", "option: given, `vgs` is bounded in each direction by `vgs_max` and `vgsr_max` (`b3soachk.c` 48)"),
    "vgdr_max": ("`Option<f64>`", "option: as `vgsr_max`, for `vgd`"),
    "vgbr_max": ("`Option<f64>`", "option: as `vgsr_max`, for `vgb`"),
    "vbsr_max": ("`Option<f64>`", "option: as `vgsr_max`, for `vbs`"),
    "vbdr_max": ("`Option<f64>`", "option: as `vgsr_max`, for `vbd`"),
}

# The rows of the binned sets: a name `lX`, `wX`, `pX` scales the base `X` by `1/leff`, `1/weff`, `1/(leff weff)`.
BSIM3_BIN_PREFIX = {"Length": ("l", "µm", "Length dependence"), "Width": ("w", "µm", "Width dependence"), "Cross-term": ("p", "µm^2", "Cross-term dependence")}


def bsim3_base_of(row):
    """The base a binned row scales and the kind of its scale, or None when the row is no binned row."""
    match = re.fullmatch(r"(Length|Width|Cross-term) dependence of (\w+)", row.meaning.strip())
    if not match or row.ngspice[1:] != match.group(2) or row.ngspice[0] != BSIM3_BIN_PREFIX[match.group(1)][0]:
        return None
    return match.group(2), match.group(1)


def bsim3_unit(row):
    """The unit of a BSIM3 row: the base's unit for a base, the base's unit times a length for a binned row."""
    binned = bsim3_base_of(row)
    if binned is None:
        return BSIM3_UNITS[row.ngspice]
    base, kind = binned
    unit = BSIM3_UNITS[base]
    scale = BSIM3_BIN_PREFIX[kind][1]
    return f"({unit}) {scale}" if unit != "—" else scale


def bsim3_declaration(row):
    """The `(type and default, given-ness)` of a BSIM3 row."""
    if row.ngspice in BSIM3_DECLARATIONS:
        return BSIM3_DECLARATIONS[row.ngspice]
    if row.typ == "flag":
        return "`bool = false`", "flag"
    if row.typ == "integer":
        return f"`i32 = {int(float(row.default))}`", "default"
    shown = number(row.default)
    if row.given == "default" and shown is not None:
        return f"`f64 = {shown}`", "default"
    if row.given == "unresolved" and row.default in ("—", ""):
        return "`f64 = 0.0`", "default (ngspice zero-allocates the model and the setup sets no value; the binning reads 0)"
    raise ValueError(f"bsim3: no declaration for `{row.ngspice}` ({row.given}, {row.default})")


# The doping params the setter of `b3mpar.c` rescales: a value above the threshold is read in m^-3 and multiplied by 1e-6
# (`b3mpar.c` 135-146, 548-559, 891-902, 1234-1245), each term on its own.
BSIM3_SCALED_DOPING = {"nch": "1e20", "lnch": "1e20", "wnch": "1e20", "pnch": "1e20",
                       "ngate": "1.000001e24", "lngate": "1e23", "wngate": "1e23", "pngate": "1e23"}


# Rows whose term the library computes as the model defines it where ngspice reads a stale value (round-2 ruling 3 of
# the lane-d fixes): the sentence names the deviation of each module.
BSIM3_DEVIATION_NOTES = {
    name: " The library divides `tconst` by `leffCV^3`, as the model defines it (`b3temp.c` 620-621, `b3v32temp.c` 689-690), where ngspice's instance copy divides by a stale `sqrt(1 + nlx/leff)` (deviations BSIM3-3 of `Bsim3`, BSIM3V32-2 of `Bsim3V32`); the closed-form tests `the_bsim3_elmore_constant_is_the_intended_tconst_of_its_sized_elm` and `the_bsim3_v32_relaxation_constant_is_the_intended_tconst` hold the formula."
    for name in ("elm", "lelm", "welm", "pelm")
}


def bsim3_meaning(row):
    """The sentence of a BSIM3 row: ngspice's text, with the binning law of a binned row, the setter's rescaling and the
    deviation the row's term carries."""
    binned = bsim3_base_of(row)
    text = meaning_of(row)
    if binned is not None:
        base, kind = binned
        divisor = {"Length": "`leff`", "Width": "`weff`", "Cross-term": "`leff weff`"}[kind]
        text = f"{text[:-1]}: adds this over {divisor} (in µm when `binunit` is 1, in m when 0) to `{base}` (`b3temp.c` 252-588)."
    if row.ngspice in BSIM3_SCALED_DOPING:
        text += f" A value above {BSIM3_SCALED_DOPING[row.ngspice]} is read in m^-3 and multiplied by 1e-6 before the binning (`b3mpar.c`)."
    return text + BSIM3_DEVIATION_NOTES.get(row.ngspice, "")


# What the table of `Bsim3` adds to ngspice's text of a row: `off` is path-only (spec 22.13 rule 12); the elm terms
# carry their deviation in `BSIM3_DEVIATION_NOTES`
BSIM3_ROW_NOTES = {
    "off": " It seeds the first Newton iterate of an equilibrium solve with every limited voltage at zero (`b3ld.c` 203-215): a path-only param, it changes the path to the operating point and never the answer (spec §22.13 rule 12).",
}


def bsim3_rows(device):
    """The table of `Bsim3`: polarity, the instance rows, the model rows."""
    lines = ["| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |", "| --- | --- | --- | --- | --- | --- | --- |",
             "| `polarity` | `nmos`, `pmos` | `MosfetPolarity = MosfetPolarity::Nmos` | — | The type keyword of the model card: `nmos`, `pmos` (ngspice's `type`, +1 or -1). | default (ngspice has no default: the card names one) | none |"]
    seen = set()
    for rows in (device.instance, device.model):
        for row in rows:
            if row.typ in ("real vector", "string") or row.ngspice in seen:
                continue
            seen.add(row.ngspice)
            declaration, given = bsim3_declaration(row)
            where = BSIM3_WHERES.get(row.ngspice, "none")
            meaning = bsim3_meaning(row) + BSIM3_ROW_NOTES.get(row.ngspice, "")
            lines.append(f"| `{row.msl}` | `{row.ngspice}` | {declaration} | {bsim3_unit(row)} | {meaning} | {given} | {where} |")
    return lines


BSIM3_INTRO = ("ngspice: element `M`, `.model ... nmos|pmos`, level 8 and 49 with `version` 3.3.0 (`bsim3/`, 11 546 lines of C). "
               "The BSIM3v3.3.0 transistor of Berkeley: four ports; internal nodes `drain` and `source` behind the drain and source "
               "resistances (`rsh nrd`, or the ACM resistances when `acm` is not 0) when they are not 0, and `charge` (the NQS charge) "
               "when `nqsmod` is 1. 17 states. Noise sources `rd`, `rs`, `id`, `1overf`. Newton limiting `fetlim`, `limvds`, `pnjlim`. "
               "The size- and temperature-dependent parameters (ngspice's `pParam`) are body `let`s: each base `X` of the 83 binned "
               "sets is `X + lX / leff + wX / weff + pX / (leff weff)` (µm when `binunit` is 1). Reported quantities (`b3ask.c`, 30): "
               "`gmbs`, `gm`, `gds`, `vdsat`, `vth`, `id`, `vbs`, `vgs`, `vds`, `ibd`, `ibs`, `gbd`, `gbs`, `qb`, `cqb`, `qg`, `cqg`, "
               "`qd`, `cqd`, `cgg`, `cgd`, `cgs`, `cdg`, `cdd`, `cds`, `cbg`, `cbd`, `cbs`, `capbd`, `capbs`.")


# The params a variant has and `Bsim3` does not, a row each; `version` of `Bsim3V32` stands with the rows of the map.
BSIM3_VARIANT_OWN_ROWS = {
    "bsim3v32": [
        "| `ic` | `ic` | `[Option<f64>; 3] = [None, None, None]` | V | The initial drain-source, gate-source and bulk-source voltages, ngspice's vector in its order: each given one holds its branch in the operating point of a transient (`b3v32par.c` 99-117). | given-ness read, by element | none |",
        "| `lmlt` | `lmlt` | `f64 = 1.0` | — | Channel length shrink factor: the drawn length is `l lmlt` (`b3v32set.c` 1089-1092). | default | none |",
    ],
    "bsim3v1": [
        "| `ic` | `ic` | `[Option<f64>; 3] = [None, None, None]` | V | The initial drain-source, gate-source and bulk-source voltages, ngspice's vector in its order: each given one holds its branch in the operating point of a transient (`b3v1par.c` 88-106). | given-ness read, by element | none |",
    ],
    "bsim3v0": [
        "| `ic` | `ic` | `[Option<f64>; 3] = [None, None, None]` | V | The initial drain-source, gate-source and bulk-source voltages, ngspice's vector in its order: each given one holds its branch in the operating point of a transient (`b3v0par.c` 82-100). | given-ness read, by element | none |",
    ],
}


def bsim3_difference(devices, key, module, note):
    """The section of a variant of BSIM3: what it changes against `Bsim3`, from the map."""
    device = devices[key]
    base = {row.ngspice for row in devices["bsim3"].instance + devices["bsim3"].model}
    own = {row.ngspice for row in device.instance + device.model}
    text = (ROOT / "models" / "bsim.md").read_text()
    section = text.split(f"## `{key}`:")[1].split("\n## ")[0]
    lacking = sorted(set(re.findall(r"`(\w+)`", "".join(re.findall(r"Parameters of `bsim3` that `" + key + r"` does not have \(\d+\): (.*)", section)))))
    added = sorted(own - base)
    differing = [line for line in section.split("\n") if line.startswith("| `") and line.split("`")[3] not in added]
    status = BSIM3_VARIANT_STATUS.get(key, "Not delivered by this phase's model tasks before `Bsim3`: its own task writes it as `Bsim3` with these changes (design 3.1 rule 1: a `version` selects another table, so another module). Every row of `Bsim3` above holds unless named here.")
    givenness = BSIM3_VARIANT_GIVENNESS.get(key, {})
    differing = [variant_row(line, givenness) for line in differing]
    out = [f"## `{module}(d, g, s, b)`", "", note, "",
           status, "",
           f"- **Params of `Bsim3` it does not have** ({len(lacking)}): {', '.join(f'`{name}`' for name in lacking) or 'none'}.",
           f"- **Params it has and `Bsim3` does not** ({len(added)}): {', '.join(f'`{name}`' for name in added) or 'none'} (its row in `models/bsim.md`).",
           f"- **Shared params whose default differs** ({len(differing)}): the rows below, from `models/bsim.md`.", "",
           "| Param | ngspice | ngspice type | Default in ngspice | Given-ness | Meaning |", "| --- | --- | --- | --- | --- | --- |"]
    if key in BSIM3_VARIANT_MSL_LISTS:
        out[6:8] = BSIM3_VARIANT_MSL_LISTS[key]
    out.extend(BSIM3_VARIANT_ROW_OVERRIDES.get(key, {}).get(line.split("`")[1], line) for line in differing)
    out.append("")
    if key in BSIM3_VARIANT_OWN_ROWS:
        out.extend(["The params it has of its own:", "", "| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |", "| --- | --- | --- | --- | --- | --- | --- |"])
        out.extend(BSIM3_VARIANT_OWN_ROWS[key])
        out.append("")
    details = BSIM3_VARIANT_DETAILS.get(key, [])
    if details:
        out.extend(f"- {line}" for line in details)
        out.append("")
    return out


def variant_row(line, givenness):
    """A row of a variant's table with its given-ness cell replaced where the variant's setup is read (`givenness`)."""
    cells = line.split(" | ")
    name = line.split("`")[3]
    if name in givenness:
        cells[4] = givenness[name]
    return " | ".join(cells)


# The status line of a variant's section once its module is written.
BSIM3_VARIANT_STATUS = {
    "bsim3v1": "Delivered as `Bsim3V1` (`std/spice/bsim/bsim3_v1.msl`, T106): `Bsim3`'s rows with these changes (design 3.1 rule 1: a `version` selects another table, so another module). Every row of `Bsim3` above holds unless named here or in the notes below the table.",
    "bsim3v32": "Delivered as `Bsim3V32` (`std/spice/bsim/bsim3_v32.msl`, T105): `Bsim3`'s rows with these changes (design 3.1 rule 1: a `version` selects another table, so another module; its own releases 3.2 to 3.2.4 share one table, so the enum param `version`). Every row of `Bsim3` above holds unless named here or in the notes below the table.",
    "bsim3v0": "Delivered as `Bsim3V0` (`std/spice/bsim/bsim3_v0.msl`, T106): `Bsim3`'s rows with these changes (design 3.1 rule 1: a `version` selects another table, so another module). Every row of `Bsim3` above holds unless named here or in the notes below the table.",
}

# The given-ness a variant's setup gives a row the map leaves unresolved.
BSIM3_VARIANT_GIVENNESS = {
    "bsim3v1": {name: "left out: `2 w hdif` when `hdif` is given, else 0 (`b3v1set.c` 788-830)" for name in ("ad", "as")}
    | {name: "left out: `2 w + 4 hdif` when `hdif` is given, else 0 (`b3v1set.c` 788-830)" for name in ("pd", "ps")},
}

# What a variant's module does beyond its rows: the reading of its selectors and checks, and its params with no effect.
BSIM3_VARIANT_DETAILS = {
    "bsim3v1": [
        "**`ic`** is `ic: [Option<f64>; 3] = [None, None, None]` (ruling 9 of fix round 1), ngspice's vector in its order (drain-source, gate-source, bulk-source): a card with one, two or three values gives the first one, two or three elements (`b3v1par.c` 88-106); `Bsim3`'s scalars `icvds`, `icvgs`, `icvbs` are not params of `Bsim3V1`, whose table has none. Each given element holds its branch as ngspice's `.ic` line on the same nodes does, not as ngspice's instance `ic`, which under `uic` seeds only the device's terminal voltages and starting charges (ledger BSIM3V1-4, one rule with `Bsim3V0`'s BSIM3V0-3).",
        "**`m`** of 0 is read as 1 (`b3v1set.c` 783-784).",
        "**Selectors** (ruling 8): `nqsmod` is on for any value but 0 (`b3v1set.c` 893, `b3v1ld.c` 1811), `mobmod` takes any value but 1 and 2 as the third field with the `uc`, `uc1` defaults of 3 only for 3 (`b3v1ld.c` 694-718, `b3v1set.c` 145-148), `paramchk` applies only at 1 (`b3v1check.c` 176), `binunit` is metres for any value but 1 (`b3v1temp.c` 181): no `where`. `capmod` keeps `where` 0, 1, 2 and `noimod` `where` 1 to 4, whose other values ngspice reads uninitialised (`b3v1ld.c` 1490, 1649; `b3v1noi.c` 165-186).",
        "**Fatal checks**: those of `b3v1check.c` that read no temperature are `where`s on the last param they read, `u0temp <= 0` among them as the `where` of `pu0` (the binned `u0` must be positive; the factor `(T / tnom)^ute` is); `vsattemp <= 0`, which reads the run's temperature, is a `fatal` in the module's `on settle()` reaction, as in `Bsim3V32`.",
        "**ngspice's own values kept**: the substrate current is the one ngspice converges to, `Isub + Gbb (Vbs - Vbseff)` (`b3v1ld.c` 1131 and the stamps); `gmin` is added twice across each junction (`cbs` and the stamp); the substrate current leaves the source side in the normal mode and the drain side in the reverse mode; the junction capacitance at zero bias is the sum of the three zero-bias capacitances (`b3v1ld.c` 1913-1916). The deviations of ngspice's AC (`b3v1acld.c`) are ledger rows BSIM3V1-1 and BSIM3V1-2 of `deviations.md`.",
        "**`ldvt0w` is its own param** and bins `dvt0w` as `b3v1temp.c` 329-332 read it; ngspice-47's setter stores the value but sets the given-flag of `ldvt0` (`b3v1mpar.c` 525-528), so the setup zeroes it (`b3v1set.c` 270-271) and no card gives it a value (ledger BSIM3V1-3, one rule with `Bsim3V0`'s BSIM3V0-1). The cell `narrow_width_length_dependence` holds it: at one geometry its length term is a constant, which the card adds to its `dvt0w`.",
        "**Params with no effect on any output** (4): `lmin`, `lmax`, `wmin`, `wmax`. The device stores them and never reads them (`b3v1mpar.c`, `b3v1set.c` 670-689 and `b3v1mask.c` only); ngspice's parser reads them to choose among the cards `name.1`, `name.2`, ... of one binned model (`inpgmod.c` 257-337). A library card is one `alias`, so the author chooses the bin by choosing the alias, and no output of a module can depend on the four. They are params (ngspice accepts them) and the matrix's only params inert by effect: `transfer_long_wide` sets the four by name, bracketing the device (0.0 of the contract with and without them), so every param of `Bsim3V1` is set by some twin and the ceiling of `bsim/bsim3_v1` in `coverage.tsv` (the count of params no twin sets by name) is 0. Every other param moves the answer of some cell of `tests/spice/bsim/bsim3_v1/` above its contract (fix rounds 1 and 2, measured with ngspice-47).",
        "**`off` is path-only** (spec §22.13 rule 12, ruling 4 of the lane-d fix round 2): it seeds the first Newton iterate with the device's terminal voltages at 0 V and never changes the answer. ngspice holds an `off` device at zero bias through `MODEINITJCT` and `MODEINITFIX` (`b3v1ld.c` 164-167), which in a circuit with several operating points selects one: the latch cell of the matrix is a `reason` for that. `series_resistance_multiplier` sets `off` where the answer is unique (0.12 of the contract with and without it).",
    ],
}

# The lists of a variant by MSL name where they differ from the ngspice names (review C13): the vector `ic` and the enum
# `version` of `Bsim3V32` are params of the module, and `Bsim3`'s `ic` and `version` are none (`ic-vector`, `level-version`).
BSIM3_VARIANT_MSL_LISTS = {
    "bsim3v32": [
        "- **Params of `Bsim3` it does not have** (5, MSL names): `acnqsmod`, `icvbs`, `icvds`, `icvgs`, `lintnoi`.",
        "- **Params it has and `Bsim3` does not** (3, MSL names): `ic` (`[Option<f64>; 3]`, Decisions taken), `lmlt` (its row in `models/bsim.md`), `version` (`Bsim3V32Version`, Decisions taken).",
    ],
}

# Rows of a variant whose module form differs from ngspice's column (review C13).
BSIM3_VARIANT_ROW_OVERRIDES = {
    "bsim3v32": {
        "version": "| `version` | `version` | string; the module: the enum `Bsim3V32Version` (`V32`, `V322`, `V323`, `V324`) | `copy(\"3.2.4\")`; the module: `Bsim3V32Version::V324` | computed default | parameter for model version |",
    },
}


BSIM3_VARIANT_NOTES = {
    "bsim3v32": "ngspice: level 8 and 49 with `version` 3.2 to 3.2.4 (`bsim3v32/`). The 3.2.x equations: no AC NQS (`acnqsmod`), no `lintnoi` and no `icv*` scalars (its `ic` vector is the param `ic`, Decisions taken); `lmlt`, the channel-length shrink factor, multiplies `l` when it is given (`b3v32set.c` 1089-1092); 17 states and the safe-operating-area check as `Bsim3`. ngspice maps the string `version` to four forms, 3.2, 3.2.2, 3.2.3, 3.2.4 (`b3v32set.c` 86-95), that `b3v32ld.c` 442-922 selects between: one table serves the four, so `version` is the enum param `version: Bsim3V32Version`, default `V324` (design 3.1 rule 2; Decisions taken). Its selectors follow the ruling of 2026-12-22 on `where`s (a `where` only where ngspice refuses a value or would read an unset one): `capmod` 0-3, `noimod` 1-4 and `acm` 0, 1, 2, 3, 11, 12, 13 keep theirs (outside them `b3v32ld.c`, `b3v32noi.c` and `devsup.c` assign no value); `mobmod`, `binunit`, `paramchk` and `calcacm` take any value and run the branch ngspice runs (`mobmod` other than 1 or 2 the third form, with the `uc`/`uc1` defaults of `mobmod` 3 only for 3; `binunit`, `paramchk`, `calcacm` other than 1 as not 1), `geo` other than 0, 1, 2 shares both diffusions (`devsup.c`), `nqsmod` other than 1 is 0; the cell `mobility_model_four` runs `mobmod` 4 and `paramchk` 2. Every param and `off` is set by name by a twin of `tests/spice/bsim/bsim3_v32/`, so the coverage ceiling of `bsim/bsim3_v32` is 0, the gate's count of params no twin sets (round-2 ruling 2 of the lane-d fixes). Each moves the compared answer of some cell beyond the cell's contract (measured with ngspice-47, the cell with and without the value), but these, inert by effect, which the twins `safe_operating_area` and `safe_operating_area_pmos` set where they move nothing (measured 0.0 on `i(vd)`, `i(vb)`): `lmin`, `lmax`, `wmin`, `wmax` (ngspice reads them only to choose among binned cards by size, `inpgmod.c` 257-337, never in the device; the module carries them unread); the 11 safe-operating-area bounds `vgs_max` to `vbdr_max` (no voltage or current moves; they write records in `on settle()`, as `b3v32soachk.c` 36-341 writes warnings, and `the_bsim3_v32_writes_a_record_for_each_bound_ngspice_warns_of` holds the records of the two twins, five cards giving the bounds in each way the C reads them and reaching each of the seventeen `emit` sites of the module's reaction, to the warnings ngspice-47 prints for the same decks under `.options warn=1`); `off`, path-only (spec 22.13 rule 12: it seeds the first Newton iterate, `b3v32ld.c` 208-210, and changes the path, never the answer; the three latch cells, `off`, `off` with a `.nodeset` and `ic` outside a transient, are reasons, since ngspice-47 lands on one of three operating points by its path). `elm` moves the answer only through the intended `tconst` (deviation BSIM3V32-2), whose value the closed form `the_bsim3_v32_relaxation_constant_is_the_intended_tconst` holds to `b3v32temp.c` 689-690.",
    "bsim3v1": "ngspice: level 8 and 49 with `version` 3.1 (`bsim3v1/`). The 3.1 equations, without the 62 params listed: no ACM, no `ijth` diode limiting, no `toxm`, no temperature coefficients of the junction capacitances and potentials (`tcj`, `tpb` and the like), no `voffcv`, `noff`, `acde`, `moin`, no safe-operating-area check (`bsim3v1init.c` 60); `capmod` defaults to 2; 18 states.",
    "bsim3v0": ("ngspice: level 8 and 49 with `version` 3.0 (`bsim3v0/`). The 3.0 equations, without the params listed: as `Bsim3V1`, and also no gate-side junction (`cjswg`, `pbswg`, `mjswg`), no `jsw`, `nj`, `xti`, no `paramchk`, no check file; `capmod` defaults to 1, `vbm` to -5; 18 states. "
                "What the module `Bsim3V0` decides against the rows of `Bsim3`: "
                "(a) **no `where` on a selector** (ruling 8 of the sm-d fix round, 2026-12-22): ngspice maps every value of `capmod` (`== 1`, else the smooth model), `mobmod` (1, 2, else the model of 3), `noimod` (`== 2`, else the SPICE2 noise), `binunit` (`== 1`, else per metre) and `nqsmod` (0, else the charge node) to a branch and reads no unset value (`b3v0ld.c` 623-635, 1053, 1362, 1552, `b3v0noi.c` 142, 164, `b3v0temp.c` 143), so the module maps each value the same way; its one `where` is the four effective-size errors of `b3v0temp.c`. "
                "(b) **no `temp` and no `dtemp`** (decision 12): `b3v0.c` has neither. "
                "(c) **`ic: [Option<f64>; 3] = [None, None, None]`** (decision 13), where `Bsim3` has the scalars `icvds`, `icvgs`, `icvbs`: so `icvbs`, `icvds`, `icvgs` are in the list below, and `ic` is a param here; it holds its branches as ngspice's `.ic` line does, not as ngspice's instance `ic`, which under `uic` seeds only the device's terminal voltages and starting charges (ledger BSIM3V0-3). "
                "(d) **The setter's unit conversions** of `b3v0mpar.c` are body `let`s, each on its own param: `nch` and its `l`, `w`, `p` dependences above 1e20 and `ngate` and its dependences above 1e23 are per cubic metre (times 1e-6); `u0`, `lu0`, `wu0`, `pu0` above 1 are cm²/(V s) (times 1e-4), with `b3v0set.c`'s second division by 1e4 when `u0` is still above 1. "
                "(e) **`ldvt0w`, `ldvt1w`, `ldvt2w` are their own params**, binning `dvt0w`, `dvt1w`, `dvt2w`; ngspice's setter stores `ldvt0w` but sets the given-flag of `ldvt0`, so the setup zeroes it, and writes `ldvt1w` into `ldvt1` and `ldvt2w` into `ldvt2`, which the setup zeroes unless the card gives `ldvt1` (`ldvt2`) too: the value is dropped, or overwrites a `ldvt1` (`ldvt2`) given before it (`b3v0mpar.c` 509-520, `b3v0set.c` 252-263, ledger BSIM3V0-1), so no ngspice card gives them a value by name; the twin `narrow_length_terms` compares them through an ngspice card whose `dvt0w`, `dvt1w`, `dvt2w` carry each term times `Inv_L` (`b3v0temp.c` 291-302), the value one geometry gives it. "
                "(f) **Inert params by effect** (no twin moves a compared answer with them; each is still set by name in some twin, so the coverage ceiling of `bsim/bsim3_v0`, the gate's count of params no twin names, is 0): `lmin`, `lmax`, `wmin`, `wmax`, which ngspice reads only to choose among the binned cards `name.1`, `name.2` of one model (`inpgmod.c` 254-340) while a library card is one `alias`. Every other param moves the answer of some cell of the matrix above its contract (measured with ngspice-47, the cell with and without the value). (g) **`off` is path-only** (spec 22.13 rule 12, ruling 4 of the sm-d fix round 2): it starts the first Newton iterate with the device at 0 V and changes the path, never the answer; `multiplier_off` sets it where the circuit has one operating point, and the latch, whose state among three valid operating points is the solver's path, is a reason cell. (h) **The substrate current is the one ngspice converges to**, `Isub + Gbb (Vbs - Vbseff)` (`b3v0ld.c` 1008 and the stamps of 1811-1844), where in this release `Gbb` is the slope of `Isub` against `Vbseff` (991-999: the factor `dVbseff_dVb` goes on `Gbg`); `substrate_body_clamp` holds the second term near the clamp `vbsc`."),
}


BSIM3_DECISIONS = [
    "**Selectors are `i32`; a selector has a `where` only where ngspice refuses the other values or would read an uninitialised value** (ruling 8 of the lane-d fix round, design 3.5 rule 1; the same rule in all four modules). Where ngspice maps a value to a branch, the module maps it the same way: `mobmod` other than 1 and 2 runs the third form (`b3ld.c` 804-822), `binunit` other than 1 reads metres (`b3temp.c` 240), `paramchk` and `calcacm` other than 1 are off (`b3check.c` 234, `devsup.c` 281), `geo` other than 0 to 2 shares both diffusions (`devsup.c` 309-333), `nqsmod` and `acnqsmod` (decision 2). `capmod` (0-3), `noimod` (1-6) and `acm` (0, 1, 2, 3, 11, 12, 13) keep their `where`: outside the set ngspice reads unset charges (`b3ld.c` 1265-1955 has no final `else`), adds an unset local as the channel noise (`b3noi.c` 181-218) or leaves the resistances and saturation currents unset (`devsup.c` 227, 345).",
    "**`nqsmod` and `acnqsmod` are one param each** for the instance and model rows (design 3.2 rule 1), default 0; a value other than 0 or 1 is replaced by 0, as `b3set.c` does with a warning (design 3.5 rule 2: a body `let`, no `where`). `calcacm` above 0 with `acm` other than 12 is replaced by 0 (`b3check.c` 178), likewise.",
    "**The fatal checks are `where`s on the last param they read** (design 3.5 rules 1, 3, 4): `b3temp.c`'s four effective-size errors and the 21 `Fatal_Flag` checks of `b3check.c` (the `where` column lists each). A check on a binned value reads the binned value at the instance's `l` and `w` through the module's own functions, so it is written on the `p` row of its set, the last row the value reads. A check that reads the device temperature (`u0temp`, `vsattemp` of `b3check.c` 130-145, in each of the four modules) is not a `where`: a param's `where` is stage `param` (Appendix B.2.1 row 9) and `temperature()` is stage `analysis`, so the check is a `fatal(...)` in the module's `digital for ... { on settle() { ... } }` reaction, the one form of the family; a check whose truth does not read the temperature stays a `where`. The warnings of `b3check.c` are not `where`s; the replacements it makes when `paramchk` is 1 (`a2` to 0.01 or 1 with `a1` 0, `rdsw` and `rds0` to 0, `cgdo`, `cgso`, `cgbo` to 0) are body `let`s gated on `paramchk == 1`, as are `b3temp.c`'s clamps of `pb`, `pbsw`, `pbswg` to 0.1.",
    "**The binned sets are plain `f64 = 0.0` params** (`l*`, `w*`, `p*`, 249 rows): ngspice zero-allocates the model and the setup sets each to 0, so 0 is the default and no given-ness is read; their unit is the base's times µm (µm^2 for `p*`) when `binunit` is 1, the manual's convention, and times m (m^2) when 0. `pub` is `pub_` (a keyword, design 3.2 rule 3).",
    "**No `temp` and no `dtemp`** (ruling 2026-12-22, spec 22.13 rule 10 as amended: a device has the temperature params its ngspice model has): the tables of `bsim3`, `bsim3v32`, `bsim3v1` and `bsim3v0` (`b3.c`, `b3v32.c`, `b3v1.c`, `b3v0.c`) have neither, so the four modules have neither and read the device temperature as `device_kelvin(None, 0.0)`, the run's temperature, as ngspice does; `tnom`, which each table has, stays.",
    "**`Bsim3` keeps `icvds`, `icvgs`, `icvbs`; `Bsim3V32`, `Bsim3V1`, `Bsim3V0` take `ic: [Option<f64>; 3] = [None, None, None]`** (ruling 2026-12-22: ngspice's names win; ruling 9 of the sm-d fix round: a card giving k values writes the first k). `b3.c` has the vector `ic` and the scalars `icvgs`, `icvds`, `icvbs`, so `Bsim3`'s `ic` is the row `ic-vector` of design 3.9 and its scalars are params. `b3v32.c`, `b3v1.c`, `b3v0.c` have only the vector (\"Vector of DS,GS,BS initial voltages\"), so the scalar names would be no ngspice name: the param is `ic`, the drain-source, gate-source and bulk-source node differences in that order, and its row in `models/parameters.tsv` is no exclusion (`tools/render.py`, `IC_VECTOR_PARAMS`). The elements seed the first iterate times the polarity (`*ld.c`, `MODEINITJCT`) and hold their branches in the operating point of a transient (§16 H7). ngspice also accepts a vector of one or two elements (`b3v32par.c` 99-117, `b3v1par.c` 88-106, `b3v0par.c` 82-100): those elements are `Some`, the rest `None`, and an element left out seeds 0 and holds nothing.",
    "**`Bsim3V32` has the param `version`** (ruling 2026-12-22), the one exception to the row `level-version` of design 3.9 in this family: ngspice's `bsim3v32` serves the releases 3.2, 3.2.2, 3.2.3 and 3.2.4 from one parameter table (`b3v32.c`) and reads the string `version` as `BSIM3v32intVersion` (`b3v32set.c` 86-95), so by design 3.1 rule 2 (levels or versions that share one table keep the selector as an enum param) it is `version: Bsim3V32Version = Bsim3V32Version::V324`; its row in `models/parameters.tsv` has the MSL name `version`, the type `Bsim3V32Version` and no exclusion (`tools/render.py`, `VERSION_PARAMS`). `level` stays `level-version`, as do the `version` of `bsim3` and `bsim3v1`, whose release is the module.",
    "**`u0` above 1 is read in cm^2/(V s)** and divided by 1e4 (`b3temp.c` 596), on the binned value; the row's unit says so.",
    "**Defaults that depend on the polarity or on `mobmod`** (`vth0`, `u0`, `uc`, `uc1`, `noia`, `noib`, `noic`) are `Option<f64>` and the body computes them in `b3set.c`'s order (design 3.4 rule 2).",
    "**`nch`, `gamma1`, `gamma2`, `vbx`, `k1`, `k2`, `vfb`, `vth0` keep their given-ness**: `b3temp.c` 617-705 chooses its equations by which of them the card gives, so each is `Option<f64>`; `nsub` and `xt` are `f64` because only warnings read their given-ness.",
    "**The safe-operating-area bounds** are the 11 `*_max` params: the four that `b3soachk.c` reads only as values (`vgs_max`, `vgd_max`, `vds_max`, `vbd_max`) are `f64 = 1e99`; the seven whose given-ness selects which bound applies (`vgb_max`, `vbs_max` and the five `*r_max`) are `Option<f64>`. The module writes one record per exceeded bound in `on settle()`, named as ngspice's message names it.",
    "**`acnqsmod` 1 is written for the small-signal sweeps** (`Ac`, and `Noise`, whose transfer ngspice loads from `b3acld.c`): `b3acld.c` 40-125 multiply `gm`, `gds`, `gmbs` and the intrinsic drain and source capacitances by `T2 = 1 / (1 + (omega taunet)^2)` and add their quadrature parts `-x T3`, `T3 = omega taunet T2`, which is the quasi-static flow through `1 / (1 + j omega taunet)`. `Bsim3` relaxes each of the drain and source flows of the channel through a node of its own (`taunet ddt(y) + y = x`, under `analysis(Analysis::Ac) || analysis(Analysis::Noise)`, constant during the analysis, §11.1.1), adds the difference to the quasi-static flows so the operating point is unchanged, and gives the gate what the drain and source do not; the bulk charge, the junctions, the overlaps and the substrate current are not relaxed (`Cggr = -(Cdgr + Csgr + cbgb)`). ngspice's body column of the drain and source rows carries the imaginary `gmbs` part with the opposite sign (`b3acld.c` 383, 386): the module relaxes `gmbs` as `gm` and `gds` are, deviation BSIM3-2 of `deviations.md`, held by a closed-form test.",
    "**The matrix of `Bsim3` sets every param by name and covers it by effect** (ruling 10 of the lane-d fix round; ruling 2 of round 2): every param is written by some twin of `tests/spice/bsim/bsim3/` (`tools/bsim3_twins.py`), so the ceiling of `bsim/bsim3` in `coverage.tsv`, the gate's by-name count, is 0; and every param but the 16 below moves the compared answer of some cell at least twice the cell's contract when taken off the card (measured with ngspice-47 over the whole matrix in fix round 2; the weakest, `ldwb` and `pdwb`, 2.08x). Inert by effect, each still set by a twin: `lmin`, `lmax`, `wmin`, `wmax` (ngspice reads them only to pick one card among binned `.model name.N` cards, `inpgmod.c` 257-340; one module has no such choice; set by `process_terms` and `safe_operating_area`, moving nothing); the 11 safe-operating-area bounds `vgs_max` to `vbdr_max` (they write records of `on settle()`, as `b3soachk.c` writes warnings, and move no compared quantity: the record test `the_bsim3_writes_a_record_for_each_bound_ngspice_warns_of` holds the records of the twins `safe_operating_area`, `safe_operating_area_pmos`, five cards reaching each of the twenty-eight `emit` sites of the module's reaction, to ngspice-47's warnings). `off` is path-only: it seeds the first Newton iterate (`b3ld.c` 203-215) and changes the path to the operating point, never the answer (spec 22.13 rule 12); on the latch of two cross-coupled inverters ngspice-47 lands on q = 1.8 V with `off` on MN1 and on the metastable 0.913 V with `off` on the mirror device, so the latch is a reason row of the matrix, and `off` is set on m2 of the twins `safe_operating_area`, `safe_operating_area_pmos`, where the circuit has one operating point. `elm` and its terms `lelm`, `welm`, `pelm` move the answer only through the intended `tconst` (deviation BSIM3-3: `b3temp.c` 802-803 divide by the stale `sqrt(1 + nlx/leff)` where `leffCV^2` is meant, so the nqsmod and acnqsmod cards write every elm term times that ratio), and the closed-form test `the_bsim3_elmore_constant_is_the_intended_tconst_of_its_sized_elm` holds the library's `elmore_constant` to the formula of 620-621. `polarity` is held by the `Pmos` cells.",
]

# The markers of the bsim3 block in `interface/bsim.md`: the page has one block per writer.
BSIM3_BEGIN = "<!-- bsim3 sections: begin (T100) -->"
BSIM3_END = "<!-- bsim3 sections: end (T100) -->"


def render_bsim3():
    """The text of the bsim3 part of `interface/bsim.md`, its markers included."""
    devices = parse("bsim")
    device = devices["bsim3"]
    out = [BSIM3_BEGIN, "",
           "## `Bsim3(d, g, s, b)`", "", BSIM3_INTRO, ""]
    out.extend(bsim3_rows(device))
    out.append("")
    for key, module in (("bsim3v32", "Bsim3V32"), ("bsim3v1", "Bsim3V1"), ("bsim3v0", "Bsim3V0")):
        out.extend(bsim3_difference(devices, key, module, BSIM3_VARIANT_NOTES[key]))
    out.extend(["## Ngspice parameters of BSIM3 with no param", "", "| ngspice | Device | Row of design section 3.9 |", "| --- | --- | --- |"])
    for key in ("bsim3", "bsim3v32", "bsim3v1", "bsim3v0"):
        if key == "bsim3":
            out.append(f"| `ic` (the vector of initial conditions) | {key} | `ic-vector`: the scalar params `icvds`, `icvgs`, `icvbs` |")
        out.append(f"| `level` | {key} | `level-version`: the module |" if key == "bsim3v32" else f"| `version`, `level` | {key} | `level-version`: the module |")
        out.append(f"| `nmos`, `pmos` | {key} | `type-keyword`: the param `polarity` |")
    out.append("| `vtho`, `lvtho`, `wvtho`, `pvtho` | bsim3 | aliases of `vth0`, `lvth0`, `wvth0`, `pvth0` (design 3.2 rule 1): the Book's translation table |")
    out.extend(["", "## Decisions taken (BSIM3)", ""])
    common = [note.replace("{example}", "ngspice's `vth0` is computed from `vfb`, `phi`, `k1` when it is not given, so its setup default of ±0.7 is not a default").replace("{icnames}", "`icvds`, `icvgs`, `icvbs` (of `Bsim3`; the three variants take the vector as `ic`, decision 13)") for note in COMMON]
    for index, note in enumerate(common + BSIM3_DECISIONS, 1):
        out.append(f"{index}. {note}")
    out.extend(["", BSIM3_END])
    return "\n".join(out)


def write_bsim3():
    """Puts the bsim3 sections between their markers in `interface/bsim.md`; the other writers' sections stay."""
    path = ROOT / "interface" / "bsim.md"
    page = path.read_text()
    before, rest = page.split(BSIM3_BEGIN, 1)
    after = rest.split(BSIM3_END, 1)[1]
    path.write_text(before + render_bsim3() + after)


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
def hv_structural(substrate_where, thermal_where):
    """The structural rows of a HiSIM_HV device, with the `where` its module writes on each terminal flag."""
    return (
        "| `cosubnode` | — | `i32 = 0` | — | ngspice's switch of the fifth node (1 the substrate, 0 the temperature node), bound by the variant module to the value its terminal list needs: 0 for `...` and `...SelfHeating`, 1 for `...Substrate` and `...SubstrateSelfHeating` (a param of the private `...Device` only; ngspice reads it nowhere but in the node assignment, `hsmhvset.c` 923-942, `hsmhv2set.c` 1150-1167, so with four nodes no value changes anything). | structural | none |",
        "| `substrate_port` | — | `bool = false` | — | Whether `sub` is a terminal (the `...Substrate...` variants) or held by the module, bound by the variant module (a param of the private `...Device` only). | structural | " + substrate_where + " |",
        "| `thermal_port` | — | `bool = false` | — | Whether `t` is a terminal (the `...SelfHeating` variants) or the module's own temperature node, bound by the variant module (a param of the private `...Device` only). | structural | " + thermal_where + " |",
    )


STRUCTURAL_ROWS["hisimhv1"] = hv_structural("`!substrate_port \\|\\| cosubnode != 0`", "`!thermal_port \\|\\| (substrate_port && cosubnode != 0) \\|\\| (!substrate_port && cosubnode == 0)`")
STRUCTURAL_ROWS["hisimhv2"] = hv_structural("none", "`(!thermal_port \\|\\| (substrate_port && cosubnode != 0) \\|\\| (!substrate_port && cosubnode == 0)) && (!substrate_port \\|\\| cosubnode != 0 \\|\\| coselfheat <= 0 \\|\\| thermal_port)`")

# the MESA and HFET models have no `tnom` on their card: ngspice reads the circuit's
STRUCTURAL_ROWS["mesa"] = ("| `tnom` | `.options tnom` | `f64 = 27.0` | °C | Nominal temperature: ngspice has no model param and reads the circuit's `tnom` (`mesatemp.c` 60-61, 97, 111-149). | default (the option's built-in value, design 3.4 rule 6) | none |",)
STRUCTURAL_ROWS["hfet1"] = ("| `tnom` | `.options tnom` | `f64 = 27.0` | °C | Nominal temperature: ngspice has no model param and reads the circuit's `tnom` (`hfettemp.c` 71-73). | default (the option's built-in value, design 3.4 rule 6) | none |",)
STRUCTURAL_ROWS["hfet2"] = ("| `tnom` | `.options tnom` | `f64 = 27.0` | °C | Nominal temperature: ngspice has no model param and reads the circuit's `tnom` (`hfet2temp.c` 48). | default (the option's built-in value, design 3.4 rule 6) | none |",)

# the devices whose ngspice table has only the vector `ic` (design 3.9 `ic-vector`, ruling 2026-12-22): the vector is the param
# `ic: [Option<f64>; N]` under its own name, its elements in ngspice's order (the node differences the device's param function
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
    left_out = ", ".join(["None"] * len(pairs))
    card = ("a card of k values gives the k-th element alone, because each case of `b4soipar.c` ends in `break` (deviations.md B4SOI-5)" if key == "bsimsoi"
            else "a card of k values gives the first k elements")
    return (f"| `ic` | `ic` | `[Option<f64>; {len(pairs)}] = [{left_out}]` | V | Initial voltages, in ngspice's order: the {order} node differences. Each given element holds its branch in the operating point of a transient (section 16 H7); one left out holds nothing. In ngspice {card}. | option, element by element | none |",)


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


def write_page(which):
    """Writes the page `which` from the maps, the tables of this file and `interface_rows.tsv`."""
    if which == "bsim3":
        write_bsim3()
        return
    (ROOT / "interface" / f"{which}.md").write_text(render(which, FAMILY_NOTES.get(which, [])))


def page_text(which):
    """The path of the page `which` in the directory checked, and what this tool writes there."""
    if which == "bsim3":
        path = CHECKED / "bsim.md"
        page = path.read_text()
        before, rest = page.split(BSIM3_BEGIN, 1)
        return path, before + render_bsim3() + rest.split(BSIM3_END, 1)[1]
    return CHECKED / f"{which}.md", render(which, FAMILY_NOTES.get(which, []))


# the library the pages describe
LIBRARY = ROOT.parents[2] / "crates" / "piperine-language" / "std" / "spice"
PARAM = re.compile(r"    (\w+): ((?:[^;\[]|\[[^\]]*\])*?)(?: where (.*?))?;?(?:\s*//.*)?$")


def declared_params(family):
    """The params of each module of the family: `{module: {param: (type, default, whether it has a where)}}`."""
    modules = {}
    for path in sorted([*LIBRARY.glob(f"{family}.msl"), *LIBRARY.glob(f"{family}/*.msl")]):
        params = None
        for line in path.read_text().splitlines():
            opened = re.match(r"(?:pub )?module (\w+)", line)
            param = PARAM.match(line)
            if opened:
                params = modules.setdefault(opened[1], {})
            elif line.startswith("}"):
                params = None
            elif params is not None and param:
                params.setdefault(param[1], (*declaration_of(param[2]), param[3] is not None))
    return modules


def declaration_of(text):
    """The type and the default of a declaration, blanks taken out and a number read as its value."""
    typ, _, default = (part.strip() for part in text.partition("="))
    default = re.sub(r"\s", "", default)
    return re.sub(r"\s", "", typ), number(default) or default


def module_faults(path):
    """The rows of a page whose type, default or `where` is not the module's: the module is the truth."""
    faults, params, private = [], None, {}
    modules = declared_params(path.stem)
    for number_of_line, line in enumerate(path.read_text().splitlines(), 1):
        heading = re.match(r"## `(\w+)\(", line)
        if line.startswith("## "):
            params = modules.get(heading[1]) if heading else None
            private = modules.get(f"{heading[1]}Device", {}) if heading else {}
        cells = [cell.strip() for cell in re.split(r"(?<!\\)\|", line)[1:-1]]
        if params is None or len(cells) != len(CELL_COLUMNS) or not cells[0].startswith("`"):
            continue
        name = cells[0].strip("`")
        declared = params.get(name) or private.get(name)
        stated = (*declaration_of(cells[2].removesuffix(", required").strip("`")), not cells[6].startswith("none"))
        if declared != stated:
            faults.append(f"{path.name}:{number_of_line}: `{name}` is {stated} on the page and {declared} in the module (type, default, a `where`)")
    return faults


def check():
    """The faults of the committed pages: a page that is not what this tool writes, named with its first line that differs, a
    row that is not its module's param, and a cell of `interface_rows.tsv` that changes nothing."""
    faults = []
    for which in [*PAGES, "bsim3"]:
        path, wanted = page_text(which)
        lines, expected = path.read_text().split("\n"), wanted.split("\n")
        if lines != expected:
            at = next((index for index, pair in enumerate(zip(lines, expected)) if pair[0] != pair[1]), min(len(lines), len(expected)))
            faults.append(f"{path.name}:{at + 1}: the page is not what `tools/interface.py {which}` writes: state the change in the tool or in `interface_rows.tsv` and run it")
        faults.extend(module_faults(path))
    idle = {(*row, column) for row, cells in ROW_CELLS.items() for column in cells} - CELLS_USED
    faults.extend(f"interface_rows.tsv: the cell {', '.join(cell)} changes nothing" for cell in sorted(idle))
    return faults


# the pages `--check` reads; `INTERFACE_PAGES` names another directory (the repository test checks a changed copy with it)
CHECKED = Path(os.environ.get("INTERFACE_PAGES", ROOT / "interface"))

if __name__ == "__main__":
    which = sys.argv[1]
    if which == "--refresh-defaults":
        refresh_defaults()
    elif which == "--check":
        found = check()
        print("\n".join(found) if found else "every generated interface page is as the tool writes it")
        sys.exit(1 if found else 0)
    else:
        write_page(which)
