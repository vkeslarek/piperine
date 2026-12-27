#!/usr/bin/env python3
"""Writes the public terminal-list modules of the SOI and HiSIM_HV devices of `std::spice` (interface pages `soi.md` and
`hisim.md`, decision 8): each list of terminals ngspice accepts is a module (design 3.1 rule 4), the equations are written
once in the private `<Device>Device` module, and each public module declares the same params (copied here from the
private module's block, so the two cannot drift) and places the private module with the terminals it lacks as its own
internal nodes.

    python3 tools/variants.py            # every device below, in place, between the markers of its file
    python3 tools/variants.py --check    # exits 1 when a file is not what this tool writes
    python3 tools/variants.py soi/soi3.msl   # only the files named (paths below `std/spice/`)

The text it writes follows the marker line `MARKER` to the end of the file. Above the marker it rewrites one line more: the
params of the placement `let vbsusr_load = <Device>Device { ... }(...)` of a private module that places itself for its
evaluation at `vbsusr` (BSIMSOI and B3SOIPD), which binds every param of the module to the placer's own. The repository test
`crates/piperine-repository-guards/tests/documentation/spice.rs` (module `variants`) runs `--check`.
"""
import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
# the width past which the formatter of the language breaks a list (`msl/print.rs`)
WIDTH = 80
# the `std/spice` directory it reads; `VARIANTS_STD` names another (the repository test checks a changed copy with it)
STD = Path(os.environ.get("VARIANTS_STD", ROOT / "crates/piperine-language/std/spice"))

MARKER = "// The terminal lists of the device, each a module (written by `.specs/features/spice-models/tools/variants.py`; do not edit)."

SOI_STRUCTURAL = {"body", "thermal_port", "vbsusr_evaluation"}
HV_STRUCTURAL = {"cosubnode", "substrate_port", "thermal_port"}
SOI3_STRUCTURAL = {"body_port", "thermal_port"}

# per variant: name suffix, the port list, what the private module is connected to, its structural bindings, its signals,
# the sentence of its `///`, and extra `where`s by param
SOI_VARIANTS = [
    ("", "d, g, s, e", "d, g, s, e, gnd, body, temperature", "body: SoiBody::Floating, thermal_port: false", ["body: Electrical", "temperature: Thermal"],
     "four terminals (ngspice's four-node form): the body floats as an internal node, and the temperature node, when self-heating makes one, is internal.", {}),
    ("BodyContact", "d, g, s, e, p", "d, g, s, e, p, body, temperature", "body: SoiBody::Contact, thermal_port: false", ["body: Electrical", "temperature: Thermal"],
     "five terminals: the body contact `p`; the body is the contact when `rbody` and `rbsh` are zero, else an internal node behind the body resistance.", {}),
    ("BodyNode", "d, g, s, e, p, b", "d, g, s, e, p, b, temperature", "body: SoiBody::Node, thermal_port: false", ["temperature: Thermal"],
     "six terminals: the body contact `p` and the body `b`, joined by the body resistance.", {}),
    ("SelfHeating", "d, g, s, e, t", "d, g, s, e, gnd, body, t", "body: SoiBody::Floating, thermal_port: true", ["body: Electrical"],
     "four terminals and the temperature node `t` (ngspice's `tnodeout`): the body floats.", {}),
    ("BodyContactSelfHeating", "d, g, s, e, p, t", "d, g, s, e, p, body, t", "body: SoiBody::Contact, thermal_port: true", ["body: Electrical"],
     "five terminals and the temperature node `t` (ngspice's `tnodeout`).", {}),
    ("BodyNodeSelfHeating", "d, g, s, e, p, b, t", "d, g, s, e, p, b, t", "body: SoiBody::Node, thermal_port: true", [],
     "six terminals and the temperature node `t` (ngspice's `tnodeout`).", {}),
]

HV_VARIANTS = [
    # `cosubnode` is the module's constant: ngspice reads it only to name the fifth node (`hsmhvset.c` 923-942), which the
    # terminal list already names, so each variant binds it to the value its list needs (with four nodes no value changes
    # anything; 0 is ngspice's default)
    ("", "d, g, s, b", "d, g, s, b, substrate, temperature", "cosubnode: 0, substrate_port: false, thermal_port: false", ["substrate: Electrical", "temperature: Thermal"],
     "four terminals: no substrate node; with `coselfheat` above 0 the temperature node is internal.", {}),
    ("Substrate", "d, g, s, b, sub", "d, g, s, b, sub, temperature", "cosubnode: 1, substrate_port: true, thermal_port: false", ["temperature: Thermal"],
     "five terminals (ngspice's five nodes with `cosubnode` 1): the substrate `sub`.", {}),
    ("SelfHeating", "d, g, s, b, t", "d, g, s, b, substrate, t", "cosubnode: 0, substrate_port: false, thermal_port: true", ["substrate: Electrical"],
     "five terminals (ngspice's five nodes with `cosubnode` 0): the fifth is the temperature node `t`.", {}),
    ("SubstrateSelfHeating", "d, g, s, b, sub, t", "d, g, s, b, sub, t", "cosubnode: 1, substrate_port: true, thermal_port: true", [],
     "six terminals (ngspice's six nodes, which need `cosubnode` 1): the substrate `sub` and the temperature node `t`.", {}),
]

def with_sentences(variants, sentences):
    """`variants` with the `///` sentence of each list replaced by `sentences[suffix]`."""
    return [(suffix, ports, connections, bindings, signals, sentences.get(suffix, sentence), wheres)
            for suffix, ports, connections, bindings, signals, sentence, wheres in variants]


# B3SOIPD binds its fifth, sixth and seventh node to the body, the temperature node and the contact (`b3soipddef.h` 40-42),
# so ngspice-47 reaches the contact only in the seven-node list
PD_VARIANTS = with_sentences(SOI_VARIANTS, {
    "BodyContact": "five terminals: the body contact `p`; the body is the contact when `rbody` and `rbsh` are zero, else an internal node behind the body resistance. ngspice-47's list is `d g s e b t p` (`b3soipddef.h` 40-42), the body and temperature nodes on nets of their own; the ideal tie has no ngspice-47 list.",
    "BodyNode": "six terminals: the body contact `p` and the body `b`, joined by the body resistance. ngspice-47's list is `d g s e b t p`, the temperature node on a net of its own.",
    "SelfHeating": "four terminals and the temperature node `t`: the body floats. ngspice-47's list is `d g s e b t`, the fifth node on a net of its own (`b3soipddef.h` 40-42).",
    "BodyContactSelfHeating": "five terminals and the temperature node `t`. ngspice-47's list is `d g s e b t p`, the body node on a net of its own.",
    "BodyNodeSelfHeating": "six terminals and the temperature node `t`. ngspice-47's list is `d g s e b t p`.",
})

# B3SOIFD and B3SOIDD read only their fifth node (`b3soifdset.c` 1008-1025) and keep their temperature node inside
FD_DD_VARIANTS = with_sentences(SOI_VARIANTS, {
    "BodyContact": "five terminals: the body contact `p`, ngspice's fifth node; the body is the contact when `rbody` and `rbsh` are zero, else an internal node behind the body resistance.",
    "BodyNode": "six terminals: the body contact `p` and the body `b`; ngspice never connects a sixth node, so `b` takes no contribution and the device is the five-terminal one.",
    "SelfHeating": "four terminals and the temperature node `t`: the body floats; ngspice keeps its temperature node inside, so `t` matches ngspice when nothing else is connected to it.",
    "BodyContactSelfHeating": "five terminals and the temperature node `t`; ngspice keeps its temperature node inside, so `t` matches ngspice when nothing else is connected to it.",
    "BodyNodeSelfHeating": "six terminals and the temperature node `t`; ngspice connects neither a sixth node nor an outside temperature node.",
})

SOI3_VARIANTS = [
    ("", "d, gf, s, gb", "d, gf, s, gb, body, temperature", "body_port: false, thermal_port: false", ["body: Electrical", "temperature: Thermal"],
     "four terminals: the body floats as an internal node and the thermal network ends in an internal temperature node.", {}),
    ("Body", "d, gf, s, gb, b", "d, gf, s, gb, b, temperature", "body_port: true, thermal_port: false", ["temperature: Thermal"],
     "five terminals: the body `b`; the thermal network ends in an internal temperature node.", {}),
    ("BodySelfHeating", "d, gf, s, gb, b, t", "d, gf, s, gb, b, t", "body_port: true, thermal_port: true", [],
     "six terminals (the one list ngspice-47 runs: with four or five nodes its matrix setup asserts on the node -1): the body `b` and the temperature node `t`.", {}),
]

# the internal nodes of the load that are terminals of the private module, so that its evaluation at `vbsusr` (a placement
# of the module on the same nodes) reads them: each public module declares them as its own nodes, with these `///` lines
B4SOI_INTERNAL = [
    ("drain", "The drain behind the drain diffusion resistance `rsh nrd` and, with `rdsmod` 1, the bias-dependent drain resistance (ngspice: the node `drain`, `dNodePrime`)."),
    ("source", "The source behind the source diffusion resistance `rsh nrs` and, with `rdsmod` 1, the bias-dependent source resistance (ngspice: the node `source`, `sNodePrime`)."),
    ("gate", "The internal gate of the gate resistance network, `rgatemod` 1 to 3 (ngspice: the node `gate`, `gNode`)."),
    ("midgate", "The middle gate of the gate resistance network, `rgatemod` 3 (ngspice: the node `midgate`, `gNodeMid`)."),
    ("dbody", "The drain side of the body resistance network, `rbodymod` 1 (ngspice: the node `dbody`, `dbNode`)."),
    ("sbody", "The source side of the body resistance network, `rbodymod` 1 (ngspice: the node `sbody`, `sbNode`)."),
]
PD_INTERNAL = [
    ("drain", "The drain behind the drain resistance `rsh nrd` (ngspice: the node `drain`)."),
    ("source", "The source behind the source resistance `rsh nrs` (ngspice: the node `source`)."),
]

DEVICES = [
    ("soi/soi3.msl", "Soi3", SOI3_STRUCTURAL, SOI3_VARIANTS, []),
    ("soi/bsim3_soi_pd.msl", "Bsim3SoiPd", SOI_STRUCTURAL, PD_VARIANTS, PD_INTERNAL),
    ("soi/bsim3_soi_fd.msl", "Bsim3SoiFd", SOI_STRUCTURAL, FD_DD_VARIANTS, []),
    ("soi/bsim3_soi_dd.msl", "Bsim3SoiDd", SOI_STRUCTURAL, FD_DD_VARIANTS, []),
    ("soi/bsim4_soi.msl", "Bsim4Soi", SOI_STRUCTURAL, SOI_VARIANTS, B4SOI_INTERNAL),
    ("hisim/hisim_hv1.msl", "HisimHv1", HV_STRUCTURAL, HV_VARIANTS, []),
    ("hisim/hisim_hv2.msl", "HisimHv2", HV_STRUCTURAL, HV_VARIANTS, []),
]

PORT_TYPES = {"t": "Thermal"}


class Param:
    """One param of the private module: its `///` lines, its declaration line and its name."""

    def __init__(self, docs, line):
        self.docs, self.line = docs, line
        self.name = line.split(":", 1)[0].strip()

    def text(self, extra_where):
        """The param as the public module declares it, with an added `where` when the variant asks one."""
        line = self.line
        if extra_where:
            fixed = re.fullmatch(rf"{re.escape(self.name)} == (\S+)", extra_where)
            if fixed:
                # a variant that fixes the param's value also makes it the default, so a placement may leave it out
                line = re.sub(r"^(\s*\w+\s*:\s*[^=;]+?=\s*)([^;]+?)(\s+where\b|\s*;)", lambda m: m.group(1) + fixed.group(1) + m.group(3), line, count=1)
            body = line.rstrip().rstrip(";")
            line = f"{body} && {extra_where};" if " where " in body else f"{body} where {extra_where};"
        return "\n".join(self.docs + [line])


class DeviceFile:
    """A file of one device: its source above the marker and the params of its private module."""

    def __init__(self, path, module):
        self.path, self.module = path, module
        text = path.read_text()
        self.head = text.split("\n" + MARKER)[0].rstrip("\n")

    def params(self, structural):
        """The params of `<module>Device`, in order, without the structural ones."""
        lines = self.head.split("\n")
        start = next(index for index, line in enumerate(lines) if re.match(rf"^\s*module {self.module}Device\(", line))
        depth, docs, found = 0, [], []
        declaration = []
        for line in lines[start:]:
            stripped = line.strip()
            if declaration:
                # the next line of a param written over several: the declaration ends at its `;`
                declaration.append(line)
                if stripped.endswith(";"):
                    found[-1].line = "\n".join(declaration)
                    declaration = []
                continue
            if depth == 1:
                if stripped.startswith("///"):
                    docs.append(line)
                elif re.match(r"^[a-z_][a-z0-9_]*\s*:", stripped) and not stripped.startswith("signal"):
                    param = Param(docs, line)
                    if param.name in structural:
                        assert stripped.split("//")[0].rstrip().endswith(";"), f"the structural param {param.name} is one line"
                    else:
                        found.append(param)
                        declaration = [] if stripped.split("//")[0].rstrip().endswith(";") else [line]
                    docs = []
                elif stripped:
                    docs = []
            opened = depth > 0
            depth += line.count("{") - line.count("}")
            if opened and depth <= 0:
                break
        return found

    def derived_from(self):
        """The ngspice files the file's header names (its first line), for the sentence of each module's `///`."""
        first = self.head.split("\n", 1)[0]
        return first.removeprefix("// Derived from ngspice-47: ").removesuffix(".")

    def variants(self, structural, variants, internal):
        """The text below the marker."""
        params = self.params(structural)
        names = ", ".join(param.name for param in params)
        out = [MARKER]
        for suffix, ports, connections, bindings, signals, sentence, wheres in variants:
            name = self.module + suffix
            typed = ", ".join(f"{port}: {PORT_TYPES.get(port, 'Electrical')}" for port in ports.split(", "))
            out.append("")
            out.append(f"/// `{self.module}` with {sentence} The equations are `{self.module}Device`'s.")
            out.append(f"/// From ngspice-47 `{self.derived_from()}`; see `std/spice/NOTICE`.")
            out.append(header(name, typed.split(", ")))
            for param in params:
                out.append(param.text(wheres.get(param.name)))
            for signal in signals:
                signal_name = signal.split(":")[0]
                out.append(f"    /// The {'body' if signal_name == 'body' else signal_name} node the device module holds as ngspice holds the node this list lacks.")
                out.append(f"    signal {signal};")
            for node, doc in internal:
                out.append(f"    /// {doc}")
                out.append(f"    signal {node}: Electrical;")
            connected = ", ".join([connections] + [node for node, _ in internal])
            out.append(instance(f"    let device = {self.module}Device", f"{names}, {bindings}", f"({connected});"))
            out.append("}")
        return "\n".join(out) + "\n"

    def head_written(self, structural):
        """The text above the marker, with the params of the placement `vbsusr_load` (the module placed on its own nodes
        for its evaluation at `vbsusr`) bound to the placer's own: every param, `vbsusr_evaluation` true, and the
        structural `body` and `thermal_port`."""
        names = ", ".join(param.name for param in self.params(structural))
        pattern = re.compile(rf"^(    let vbsusr_load = {self.module}Device) \{{[^{{}}]*\}}(\([^;]*\);)$", re.M)
        return pattern.sub(lambda match: instance(match.group(1), f"{names}, vbsusr_evaluation: true, body, thermal_port", match.group(2)), self.head)

    def written(self, structural, variants, internal):
        """The whole file as this tool writes it."""
        return self.head_written(structural) + "\n\n" + self.variants(structural, variants, internal)


def header(name, ports):
    """The first line(s) of a module, as the formatter writes them: a port per line once the list passes its width."""
    listed = ", ".join(ports)
    if len(f"({listed})") <= WIDTH:
        return f"pub module {name}({listed}) {{"
    lines = "".join(f"    {port},\n" for port in ports)
    return f"pub module {name}(\n{lines}) {{"


def instance(opening, bindings, closing):
    """A placement of a module body, as the formatter writes it: a binding per line once the braces pass its width."""
    braces = f"{{ {bindings} }}"
    if len(braces) <= WIDTH:
        return f"{opening} {braces}{closing}"
    lines = "".join(f"        {binding},\n" for binding in bindings.split(", "))
    return f"{opening} {{\n{lines}    }}{closing}"


def main(check, only=()):
    """Writes (or checks) every device file that exists, or the files `only` names (paths below `std/spice/`)."""
    stale = []
    for relative, module, structural, variants, internal in DEVICES:
        path = STD / relative
        if not path.exists() or (only and relative not in only):
            continue
        device = DeviceFile(path, module)
        text = device.written(structural, variants, internal)
        if check:
            if path.read_text() != text:
                stale.append(relative)
        else:
            path.write_text(text)
    if stale:
        print("not as written by variants.py:", ", ".join(stale))
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main("--check" in sys.argv, [argument for argument in sys.argv[1:] if not argument.startswith("--")]))
