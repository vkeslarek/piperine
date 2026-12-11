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
}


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


def declare(device, row, table):
    """The `(type and default, given-ness, where)` of a row, and the name the param takes."""
    name = RENAMES.get((device.key, row.ngspice), row.msl) if table == "model" or row.ngspice in ("as", "ps") else row.msl
    if row.ngspice == "as" and table == "instance":
        name = "as_"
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
        lines.append(f"| `{name}` | `{row.ngspice}` | {declaration} | {unit} | {meaning_of(row)} | {given} | {where} |")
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
            out.append(f"| `ic` (the vector of initial conditions) | {device.key} | `ic-vector`: the scalar params `icvds`, `icvgs`, ... |")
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
    return PORTS["bjt"] if key == "bjt" else PORTS["jfet"]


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
        if device.key == "vdmos":
            out.extend(["## `VdmosSelfHeating(d, g, s, tj, tcase)`", "",
                        "The same params as `Vdmos` (the table above, row for row); the module exists because a carrier port is never optional (design 3.1 rule 4). It computes the temperature from `device_kelvin(...) + potential(tj)` and gives the dissipated power to `tj`; `rthjc`, `rthca`, `cthj`, `rth_ext`, `derating` are the thermal network of the model and are read by this module only.", ""])
    out.extend(exclusions(chosen))
    out.append("## Decisions taken")
    out.append("")
    for index, note in enumerate(COMMON + notes, 1):
        out.append(f"{index}. {note}")
    out.append("")
    return "\n".join(out)


COMMON = [
    "**A real whose default is a constant and whose given-ness the setup does not read is `f64 = default`** (design 3.4 rule 1). **A real whose \"given\" flag the setup reads, whose default ngspice computes, or that has no default is `Option<f64>`** (rules 2 to 4): ngspice's `xti` of the JFET, for instance, adds a `pow` term only when it is given, so its default of 3 is not a default; the model task narrows an `Option` to `f64` where the read changes no value, and writes that in its notes.",
    "**Selectors and counts are `i32`**, with the range the model accepts written by the model task as a `where` (design 3.3); flags are `bool`.",
    "**`polarity`** is the enum of ngspice's type keywords, default the first (the n-type); ngspice has no default, the model card always names one (spec 22.13 rule 9).",
    "**`tnom`** is `f64 = 27.0` degrees Celsius, ngspice's built-in nominal temperature (design 3.4 rule 6); `temp` and `dtemp` are as in the passive page (design 3.7 rule 1); `m` is `Option<f64>`, left out `multiplicity()`, else 1 (rule 4).",
    "**`ic` and its vectors** are the scalar params `icvds`, `icvgs`, ... of the table: given, the branch is held at the value in the operating point of a transient (section 16 H7).",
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
        "**The quasi-saturation set `rco`, `vo`, `gamma`, `qco`, `vg`, `cn`, `d`** is part of this module; ngspice enables it by `rco` above zero.",
    ],
    "mesfet": [
        "**`area` is an instance param** as in the JFET; ngspice's alias `m` of `area` for the MESFET is not a param (design 3.2 rule 1).",
        "**`Mesa` carries `level` as the enum `MesaLevel`** (levels 2, 3, 4 share one table, design 3.1 rule 2); the params of level-specific equations are `Option` or defaulted as the map says and the model task lists, per level, which it reads.",
        "**`m` of `Mesa`, `Hfet1`, `Hfet2` is the model's knee exponent and is `m_knee`**; the instance `m` is the multiplier (design 3.2 rule 2).",
        "**`Hfet1` and `Hfet2` are modules of their own**: ngspice's levels 5 and 6 have different tables. `Hfet1`'s `gatemod` is an `i32` selector.",
    ],
    "mosfet": [
        "**`Vdmos` has the model `m` renamed `mj`** (the body-diode grading) and keeps the instance `m` as the multiplier; its `vdmos`, `vdmosn`, `vdmosp` keywords are the enum `VdmosPolarity`.",
        "**Which of `vto`, `kp`, `gamma`, `phi` is computed when left out**, per level (`mos*temp.c`, `mos*setup.c`): `phi` from `nsub` (and `tox`), `gamma` from `nsub` and `tox`, `kp` from `u0` and `tox`, `vto` from `nsub`, `tox`, `nss`, `tpg`; each is `Option<f64>` and the body computes it in ngspice's order.",
        "**The model's `ps` of level 6 is `ps_sat`** and the instance `ps` is the source perimeter (design 3.2 rule 2); `as` is `as_`.",
        "**`l` and `w` are `Option<f64>`**: left out they are ngspice's built-in `defl` and `defw` (100 µm), written in the body (design 3.4 rule 6); `ad` and `as_` are `Option<f64>`, left out 0.",
        "**The Meyer capacitances and the bulk junctions** are shared functions of the family (T68); `mjsw` and `cjsw` follow the table.",
    ],
}


if __name__ == "__main__":
    which = sys.argv[1]
    (ROOT / "interface" / f"{which}.md").write_text(render(which, FAMILY_NOTES.get(which, [])))
