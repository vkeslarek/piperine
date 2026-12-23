#!/usr/bin/env python3
"""The earlier BSIM4 versions (T124, T125), written from `bsim4.msl` and the differences of ngspice's directories.

`Bsim4V7` (BSIM4.7.0, `bsim4v7/`), `Bsim4V6` (BSIM4.6.5, `bsim4v6/`) and `Bsim4V5` (BSIM4.5.0, `bsim4v5/`) are the
module `Bsim4` (BSIM4.8.3, `bsim4/`) with the changes the C files of each directory make against `bsim4/`. Each change
is one edit below, with the lines of ngspice-47 it follows; an edit that does not find its text exactly once stops the
script, so a change to `bsim4.msl` cannot slip past it. The helpers of `bsim4.msl` (its constants, functions and
structures) are shared, imported by each version; only the module, its param block and its behaviour are written.

Usage: python3 versions.py <directory of bsim4.msl>
"""

import re
import sys
from pathlib import Path

NGSPICE = "src/spicelib/devices"


class Source:
    """`bsim4.msl` split in its helpers and its module."""

    def __init__(self, directory):
        text = (Path(directory) / "bsim4.msl").read_text()
        start = text.index("pub module Bsim4(")
        self.helpers = text[:start]
        self.module = text[start:]
        self.names = re.findall(r"^pub (?:const|fn|struct) (\w+)", self.helpers, flags=re.M)


class Version:
    """One earlier version: its name, directory, header and edits."""

    def __init__(self, name, directory, release, prefix, files):
        self.name = name
        self.directory = directory
        self.release = release
        self.prefix = prefix
        self.files = files
        self.edits = []
        self.removed = []
        self.declarations = {}

    def edit(self, old, new, count=1):
        """Replaces `old` by `new`, which must occur `count` times."""
        self.edits.append((old, new, count))

    def cut(self, start, end, new=""):
        """Replaces the text from `start` up to and with `end` by `new`; each must occur once."""
        self.edits.append(("CUT", (start, end, new), 1))

    def remove_params(self, names):
        """Takes the params `names` out of the param block."""
        self.removed += names

    def declare(self, name, declaration):
        """Gives the param `name` the declaration `declaration` (its type, default and check)."""
        self.declarations[name] = declaration

    def header(self, source_names):
        base = ["b4.c", "b4acld.c", "b4ask.c", "b4check.c", "b4geo.c", "b4ld.c", "b4mpar.c", "b4noi.c", "b4set.c", "b4soachk.c",
                "b4temp.c", "bsim4def.h"]
        derived = ", ".join([f"{NGSPICE}/bsim4/{file}" for file in base] + [f"{NGSPICE}/{self.directory}/{file}" for file in self.files])
        self.derived = derived
        imports = ", ".join(source_names)
        return (
            f"// Derived from ngspice-47: {derived}.\n"
            "// Copyright 2004 - 2006 Regents of the University of California, and (c) 2025 University of California. BSIM4 terms of use and Educational Community License, Version 2.0; see `std/spice/NOTICE`.\n\n"
            f"//! The BSIM4 transistor of ngspice in its version {self.release} (`M`, level 14 and 54 with `version={self.release[:3]}`,\n"
            f"//! `{self.directory}/`): the module `Bsim4` of `bsim4.msl` (BSIM4.8.3) with the changes the C files of `{self.directory}/`\n"
            "//! make against those of `bsim4/`, each marked where it is made. The helpers are those of `bsim4.msl`.\n\n"
            "use std::spice::constants::{BOLTZMANN, CHARGE, VT0};\n"
            "use std::spice::mosfet::MosfetPolarity;\n"
            "use std::spice::temperature::device_kelvin;\n"
            f"use std::spice::bsim::bsim4::{{{imports}}};\n\n"
            f"/// A BSIM4 transistor of version {self.release} with drain `d`, gate `g`, source `s` and bulk `b` (ngspice level 14 and 54,\n"
            f"/// `version={self.release[:3]}`). The internal nodes are those of `Bsim4`, each a short when ngspice does not create it.\n"
            f"/// From ngspice-47 `{derived}`; see `std/spice/NOTICE`.\n"
        )

    def params(self, module):
        start = module.index("{") + 1
        end = module.index("\n\n    /// The drain behind the drain resistance")
        block = module[start:end]
        entries = re.split(r"\n(?=    ///)", block)
        kept = []
        for entry in entries:
            match = re.search(r"^    (\w+): ", entry, flags=re.M)
            name = match.group(1) if match else None
            if name in self.removed:
                continue
            if name in self.declarations:
                entry = re.sub(r"^(    \w+: ).*;$", lambda found: found.group(1) + self.declarations[name] + ";", entry, flags=re.M)
            kept.append(entry)
        return module[:start] + "\n".join(kept) + module[end:]

    def write(self, source, path):
        module = self.params(source.module)
        for old, new, count in self.edits:
            if old == "CUT":
                start, end, replacement = new
                if module.count(start) != 1:
                    raise SystemExit(f"{self.name}: the start of a cut occurs {module.count(start)} times:\n{start}")
                begin = module.index(start)
                if module.count(end, begin) < 1:
                    raise SystemExit(f"{self.name}: the end of a cut is not after its start:\n{end}")
                finish = module.index(end, begin) + len(end)
                module = module[:begin] + replacement + module[finish:]
                continue
            found = module.count(old)
            if found != count:
                raise SystemExit(f"{self.name}: {found} occurrences, not {count}, of:\n{old}")
            module = module.replace(old, new)
        Path(path).write_text(self.header(source.names) + module)


def before_eight(version, mobility_models):
    """The changes 4.8 made that every earlier version lacks: each edit cites the file of the version it follows."""
    # the reported qinv is scaled by m before 4.8 (b4v7ask.c 225-227, b4v6ask.c 222-224, b4v5ask.c 220-222)
    version.edit("let qinv = if thermal_model == 0 { inversion_charge } else { 0.0 };",
                 "let qinv = if thermal_model == 0 { multiplier * inversion_charge } else { 0.0 };")
    # the base nsd and ngate are read in 1/m^3 only above 1.000001e24 before 4.8; their bins keep 1e23 (b4v7mpar.c 286, 292,
    # b4v6mpar.c 277, 283, b4v5mpar.c 205, 211)
    version.edit("doping_per_cubic_centimetre(nsd, 1.0e23)", "doping_per_cubic_centimetre(nsd, 1.000001e24)")
    version.edit("doping_per_cubic_centimetre(ngate, 1.0e23)", "doping_per_cubic_centimetre(ngate, 1.000001e24)", 2)
    version.edit("    /// S/D doping concentration [1/cm^3]; a value above 1e23 is in 1/m^3 and read times 1e-6.",
                 "    /// S/D doping concentration [1/cm^3]; a value above 1.000001e24 is in 1/m^3 and read times 1e-6.")
    version.edit("    /// Poly-gate doping concentration [1/cm^3]; a value above 1e23 is in 1/m^3 and read times 1e-6.",
                 "    /// Poly-gate doping concentration [1/cm^3]; a value above 1.000001e24 is in 1/m^3 and read times 1e-6.")
    prefix = version.prefix
    # no mult_i, mult_q, mult_fn, no ketac and its binning, no gidlclamp, no idovvds (the param table of the version)
    version.remove_params(["mult_i", "mult_q", "mult_fn", "ketac", "lketac", "wketac", "pketac", "gidlclamp", "idovvds"])
    # lk1, lk2, wk1, ... are left at the zero of the allocation when not given; no fatal check of tempeot nor of rbps0 ...
    # rbsby0 (b4check.c 140, 380-412 are 4.8's)
    for name in ["lk1", "lk2", "wk1", "wk2", "pk1", "pk2"]:
        version.declare(name, "Option<f64>")
    version.declare("tempeot", "f64 = 300.15")
    version.declare("rbsby0", "Option<f64>")
    version.edit("let mobility_model = if mobmod >= 0 && mobmod <= 6 { mobmod } else { 0 };",
                 f"// mobmod 0 to {mobility_models}, any other value 0 ({prefix}set.c)\n"
                 f"    let mobility_model = if mobmod >= 0 && mobmod <= {mobility_models} {{ mobmod }} else {{ 0 }};\n"
                 f"    // rgeomod is the instance's: a value other than 0 and 1 takes the model's, 0 by default ({prefix}set.c, the\n"
                 "    // instance block: b4v7set.c 2285-2291, b4v6set.c 2134-2140, b4v5set.c 1780-1786)\n"
                 "    let resistance_geometry = if rgeomod == 0 || rgeomod == 1 { rgeomod } else { 0 };")
    multipliers(version)
    version.edit("let card_cf = cf.unwrap_or(2.0 * oxide_permittivity * EPS0 / BSIM4_PI * (1.0 + 0.4e-6 / toxe_used).ln());",
                 f"// cf left out from epsrox and toxe of the card as given ({prefix}set.c)\n"
                 "    let card_cf = cf.unwrap_or(2.0 * epsrox * EPS0 / BSIM4_PI * (1.0 + 0.4e-6 / toxe.unwrap_or(30.0e-10)).ln());")
    version.edit("let size_k1 = binned(k1.unwrap_or(0.53), lk1, wk1, pk1, dimensions);",
                 "let size_k1 = binned(k1.unwrap_or(0.53), lk1.unwrap_or(0.0), wk1.unwrap_or(0.0), pk1.unwrap_or(0.0), dimensions);")
    version.edit("let size_k2 = binned(k2.unwrap_or(-0.0186), lk2, wk2, pk2, dimensions);",
                 "let size_k2 = binned(k2.unwrap_or(-0.0186), lk2.unwrap_or(0.0), wk2.unwrap_or(0.0), pk2.unwrap_or(0.0), dimensions);")
    no_ketac(version, f"{prefix}ld.c")
    body_resistance_logarithms(version)
    # dlcig and dlcigd are not clamped at zero (4.8's b4temp.c 668-673)
    version.edit("let card_dlcig = dlcig.unwrap_or(lint).max(0.0);", "let card_dlcig = dlcig.unwrap_or(lint);")
    version.edit("let card_dlcigd = dlcigd.unwrap_or(if dlcig.is_some() { dlcig.unwrap() } else { lint }).max(0.0);",
                 "let card_dlcigd = dlcigd.unwrap_or(if dlcig.is_some() { dlcig.unwrap() } else { lint });")
    version.edit("let source_geometry_resistance = diffusion_resistance(nf, geomod, rgeomod, min, w, rsh, spacing, true);",
                 f"// the layout resistance of the node is tested with nf m fingers ({prefix}set.c)\n"
                 "    let source_geometry_resistance = diffusion_resistance(nf * multiplier, geomod, resistance_geometry, min, w, rsh, spacing, true);")
    version.edit("let drain_geometry_resistance = diffusion_resistance(nf, geomod, rgeomod, min, w, rsh, spacing, false);",
                 "let drain_geometry_resistance = diffusion_resistance(nf * multiplier, geomod, resistance_geometry, min, w, rsh, spacing, false);")
    resistance_geometry(version)
    no_mobility_four_to_six(version, f"{prefix}ld.c")
    version.edit("let ids_over_vds = (if ids_per_vdseff <= idovvds { idovvds } else { ids_per_vdseff }) * nf;",
                 f"// the floor of Ids/Vds is 1e-9 ({prefix}ld.c)\n"
                 "    let ids_over_vds = (if ids_per_vdseff <= 1.0e-9 { 1.0e-9 } else { ids_per_vdseff }) * nf;")
    version.edit("let body_term = (vbd - size_fgidl).min(gidlclamp);", "let body_term = vbd - size_fgidl;")
    version.edit("let body_term = (vbs - size_fgisl).min(gidlclamp);", "let body_term = vbs - size_fgisl;")
    effective_gate_voltages(version, f"{prefix}ld.c")


def version_seven():
    """BSIM4.7.0 against BSIM4.8.3: the differences of `bsim4v7/` and `bsim4/`."""
    version = Version("Bsim4V7", "bsim4v7", "4.7.0", "b4v7",
                      ["b4v7.c", "b4v7acld.c", "b4v7ask.c", "b4v7check.c", "b4v7geo.c", "b4v7ld.c", "b4v7mpar.c", "b4v7noi.c",
                       "b4v7set.c", "b4v7soachk.c", "b4v7temp.c", "bsim4v7def.h"])
    names(version, "Bsim4V7")
    before_eight(version, 3)
    # b4v7set.c 233: fgidl defaults to 0
    version.declare("fgidl", "f64 = 0.0")
    # b4v7temp.c 1267: the size-dependent tvoffcv is never binned, so the zero of its allocation scales voffcv
    version.edit("let size_tvoffcv = binned(tvoffcv, ltvoffcv, wtvoffcv, ptvoffcv, dimensions);",
                 "// BSIM4.7.0 never bins tvoffcv: the size-dependent value is the zero of its allocation (b4v7temp.c 1267)\n"
                 "    let size_tvoffcv = 0.0;")
    check_corrections(version, "b4v7check.c 666-784", "true", "thermal_model == 1 || thermal_model == 2", "thermal_model == 2")
    size_corrections(version, "b4v7check.c", "336-345", "492-497", "498-504", "506-511", "513-533")
    version.edit("(b4mpar.c 283-300 and the bins)", "(b4v7mpar.c 279-294 and the bins)")
    # b4v7ask.c 321-324: the NQS conductance is reported scaled by m
    version.edit("let gtau = if transient_nqs != 0 || ac_nqs != 0 { relaxation_conductance } else { 0.0 };",
                 "let gtau = if transient_nqs != 0 || ac_nqs != 0 { multiplier * relaxation_conductance } else { 0.0 };")
    # b4v7noi.c 189-210: ctnoi is not bounded, and sigrat has no guard
    version.edit("let ctnoi_raw = if gamma_raw * delta_raw > 0.0 { epsilon / (gamma_raw * delta_raw).sqrt() * (2.5316 * npart_c) } else { 1.0 };\n"
                 "        let ctnoi = ctnoi_raw.min(1.0).max(0.0);",
                 "// BSIM4.7.0: ctnoi unbounded (b4v7noi.c 199)\n"
                 "        let ctnoi = epsilon / (gamma_raw * delta_raw).sqrt() * (2.5316 * npart_c);")
    version.edit("let sigrat = if gamma > 0.0 && delta > 0.0 { channel_capacitance / noise_gd0 * (delta / gamma).sqrt() } else { 0.0 };",
                 "let sigrat = channel_capacitance / noise_gd0 * (delta / gamma).sqrt();")
    return version


def version_six():
    """BSIM4.6.5 against BSIM4.7.0: the differences of `bsim4v6/` and `bsim4v7/`, after those of 4.8."""
    version = Version("Bsim4V6", "bsim4v6", "4.6.5", "b4v6",
                      ["b4v6.c", "b4v6acld.c", "b4v6ask.c", "b4v6check.c", "b4v6geo.c", "b4v6ld.c", "b4v6mpar.c", "b4v6noi.c",
                       "b4v6set.c", "b4v6soachk.c", "b4v6temp.c", "bsim4v6def.h"])
    names(version, "Bsim4V6")
    before_eight(version, 3)
    before_seven(version)
    # b4v6set.c 175-176: mtrlmod is taken as given, any value other than 0 the material model
    version.edit("let material_model = if mtrlmod == 0 || mtrlmod == 1 { mtrlmod } else { 0 };",
                 "// mtrlmod is taken as given, any value other than 0 the material model (b4v6set.c 175-176)\n"
                 "    let material_model = mtrlmod;")
    check_corrections(version, "b4v6check.c 664-765", "false", "thermal_model == 1", None)
    size_corrections(version, "b4v6check.c", "335-344", "491-496", "497-503", "505-510", "512-532")
    version.edit("(b4mpar.c 283-300 and the bins)", "(b4v6mpar.c 270-285 and the bins)")
    return version


def version_five():
    """BSIM4.5.0 against BSIM4.6.5: the differences of `bsim4v5/` and `bsim4v6/`, after those of 4.7 and 4.8."""
    version = Version("Bsim4V5", "bsim4v5", "4.5.0", "b4v5",
                      ["b4v5.c", "b4v5acld.c", "b4v5ask.c", "b4v5check.c", "b4v5geo.c", "b4v5ld.c", "b4v5mpar.c", "b4v5noi.c",
                       "b4v5set.c", "b4v5soachk.c", "b4v5temp.c", "bsim4v5def.h"])
    names(version, "Bsim4V5")
    before_eight(version, 2)
    before_seven(version)
    absent = ["cvchargemod", "mtrlmod", "eot", "vddeot", "tempeot", "leffeot", "weffeot", "ados", "bdos", "phig", "epsrgate", "easub",
              "epsrsub", "ni0sub", "bg0sub", "tbgasub", "tbgbsub", "ucs", "ucste", "minvcv", "voffcvl", "dlcigd", "agisl", "bgisl",
              "cgisl", "egisl", "aigs", "bigs", "cigs", "aigd", "bigd", "cigd", "jtweff", "njtsd", "njtsswd", "njtsswgd", "tnjtsd",
              "tnjtsswd", "tnjtsswgd"]
    binned_absent = ["ucste", "minvcv", "agisl", "bgisl", "cgisl", "egisl", "aigs", "bigs", "cigs", "aigd", "bigd", "cigd", "ucs"]
    version.remove_params(absent + [prefix + name for name in binned_absent for prefix in "lwp"])
    # b4v5set.c 155: ud defaults to 1e14
    version.declare("ud", "f64 = 1.0e14")
    # the params 4.6 added, at the values with which the code of 4.6 is that of 4.5.0: no material model, no cvchargemod,
    # no mobmod 3, GISL with the GIDL params, one gate-to-diffusion tunnelling for source and drain, the drain trap-assisted
    # tunnelling with the source's params, no jtweff, ados and bdos 1 (b4v5set.c, b4v5temp.c, b4v5ld.c)
    version.edit("analog for Bsim4V5 {\n",
                 "analog for Bsim4V5 {\n"
                 "    // ---- BSIM4.5.0 has none of the params 4.6 added: the code below, that of 4.6, reads as 4.5.0's with these values (no\n"
                 "    // material model, no cvchargemod, no mobmod 3, the GISL of the GIDL params, one gate-to-diffusion tunnelling for both\n"
                 "    // diffusions, the drain trap-assisted tunnelling of the source's params, no jtweff, ados and bdos 1: b4v5set.c,\n"
                 "    // b4v5temp.c, b4v5ld.c)\n"
                 "    let mtrlmod = 0;\n"
                 "    let cvchargemod = 0;\n"
                 "    let eot: Option<f64> = None;\n"
                 "    let vddeot: Option<f64> = None;\n"
                 "    let tempeot = 300.15;\n"
                 "    let leffeot = 1.0;\n"
                 "    let weffeot = 10.0;\n"
                 "    let ados = 1.0;\n"
                 "    let bdos = 1.0;\n"
                 "    let phig: Option<f64> = None;\n"
                 "    let epsrgate = 11.7;\n"
                 "    let easub = 4.05;\n"
                 "    let epsrsub = 11.7;\n"
                 "    let ni0sub = 1.45e10;\n"
                 "    let bg0sub = 1.16;\n"
                 "    let tbgasub = 7.02e-4;\n"
                 "    let tbgbsub = 1108.0;\n"
                 "    let ucs: Option<f64> = None;\n"
                 "    let ucste = -4.775e-3;\n"
                 "    let minvcv = 0.0;\n"
                 "    let voffcvl = 0.0;\n"
                 "    let dlcigd: Option<f64> = None;\n"
                 "    let agisl: Option<f64> = None;\n"
                 "    let bgisl: Option<f64> = None;\n"
                 "    let cgisl: Option<f64> = None;\n"
                 "    let egisl: Option<f64> = None;\n"
                 "    let lagisl: Option<f64> = None;\n"
                 "    let lbgisl: Option<f64> = None;\n"
                 "    let lcgisl: Option<f64> = None;\n"
                 "    let legisl: Option<f64> = None;\n"
                 "    let wagisl: Option<f64> = None;\n"
                 "    let wbgisl: Option<f64> = None;\n"
                 "    let wcgisl: Option<f64> = None;\n"
                 "    let wegisl: Option<f64> = None;\n"
                 "    let pagisl: Option<f64> = None;\n"
                 "    let pbgisl: Option<f64> = None;\n"
                 "    let pcgisl: Option<f64> = None;\n"
                 "    let pegisl: Option<f64> = None;\n"
                 "    let aigs: Option<f64> = None;\n"
                 "    let bigs: Option<f64> = None;\n"
                 "    let cigs: Option<f64> = None;\n"
                 "    let aigd: Option<f64> = None;\n"
                 "    let bigd: Option<f64> = None;\n"
                 "    let cigd: Option<f64> = None;\n"
                 "    let jtweff = 0.0;\n"
                 "    let njtsd: Option<f64> = None;\n"
                 "    let njtsswd: Option<f64> = None;\n"
                 "    let njtsswgd: Option<f64> = None;\n"
                 "    let tnjtsd: Option<f64> = None;\n"
                 "    let tnjtsswd: Option<f64> = None;\n"
                 "    let tnjtsswgd: Option<f64> = None;\n")
    # the binned terms of the absent params, read only where the split of aigs .. cigd applies (never: no aigs is given)
    for name in ["aigs", "bigs", "cigs", "aigd", "bigd", "cigd"]:
        for prefix in "lwp":
            version.edit(f"if split_{name[:2]}{name[2]} {{ {prefix}{name} }} else", f"if split_{name[:2]}{name[2]} {{ {prefix}{name[:3]}sd }} else")
    version.edit("let size_ucs = binned(ucs.unwrap_or(if is_nmos { 1.67 } else { 1.0 }), lucs, wucs, pucs, dimensions);",
                 "let size_ucs = binned(ucs.unwrap_or(if is_nmos { 1.67 } else { 1.0 }), 0.0, 0.0, 0.0, dimensions);")
    version.edit("let size_ucste = binned(ucste, lucste, wucste, pucste, dimensions);", "let size_ucste = binned(ucste, 0.0, 0.0, 0.0, dimensions);")
    version.edit("let size_minvcv = binned(minvcv, lminvcv, wminvcv, pminvcv, dimensions);", "let size_minvcv = binned(minvcv, 0.0, 0.0, 0.0, dimensions);")
    version.edit("let material_model = if mtrlmod == 0 || mtrlmod == 1 { mtrlmod } else { 0 };", "let material_model = 0;")
    version.edit("oxide_thicknesses(toxe, toxp, dtox, toxm, eot, epsrox, mtrlmod, 0), sa, sb",
                 "oxide_thicknesses(toxe, toxp, dtox, toxm, None, epsrox, 0, 0), sa, sb")
    version.edit("igcmod, igbmod, mtrlmod, tnom, ni0sub, bg0sub, tbgasub, tbgbsub, epsrox,",
                 "igcmod, igbmod, mtrlmod: 0, tnom, ni0sub: 1.45e10, bg0sub: 1.16, tbgasub: 7.02e-4, tbgbsub: 1108.0, epsrox,")
    # b4v5set.c 97-99: tempmod 0 to 2
    version.edit("let temperature_model = if tempmod >= 0 && tempmod <= 3 { tempmod } else { 0 };",
                 "// tempmod 0 to 2, any other value 0 (b4v5set.c 97-99)\n"
                 "    let temperature_model = if tempmod >= 0 && tempmod <= 2 { tempmod } else { 0 };")
    # b4v5temp.c 140: the sidewall capacitances are not clamped at zero
    version.edit("let card_cjsws = cjsws.max(0.0);", "let card_cjsws = cjsws;")
    version.edit("let card_cjswd = cjswd.unwrap_or(cjsws).max(0.0);", "let card_cjswd = cjswd.unwrap_or(cjsws);")
    # b4v5temp.c 199-230: a non-positive knee current is 0.1, breakdown coefficient 1, breakdown voltage 10
    version.edit("    let card_ijthsfwd = ijthsfwd.max(0.0);\n"
                 "    let card_ijthsrev = ijthsrev.max(0.0);\n"
                 "    let card_ijthdfwd = ijthdfwd.unwrap_or(ijthsfwd).max(0.0);\n"
                 "    let card_ijthdrev = ijthdrev.unwrap_or(ijthsrev).max(0.0);\n",
                 "    // a non-positive knee current is 0.1, a refused breakdown coefficient 1, a non-positive breakdown voltage 10\n"
                 "    // (b4v5temp.c 199-230)\n"
                 "    let card_ijthsfwd = if ijthsfwd <= 0.0 { 0.1 } else { ijthsfwd };\n"
                 "    let card_ijthsrev = if ijthsrev <= 0.0 { 0.1 } else { ijthsrev };\n"
                 "    let card_ijthdfwd = if ijthdfwd.unwrap_or(ijthsfwd) <= 0.0 { 0.1 } else { ijthdfwd.unwrap_or(ijthsfwd) };\n"
                 "    let card_ijthdrev = if ijthdrev.unwrap_or(ijthsrev) <= 0.0 { 0.1 } else { ijthdrev.unwrap_or(ijthsrev) };\n")
    version.edit("|| (raw_xjbvd < 0.0 && diode_model == 0) { 0.0 } else { raw_xjbvd };", "|| (raw_xjbvd < 0.0 && diode_model == 0) { 1.0 } else { raw_xjbvd };")
    version.edit("|| (xjbvs < 0.0 && diode_model == 0) { 0.0 } else { xjbvs };", "|| (xjbvs < 0.0 && diode_model == 0) { 1.0 } else { xjbvs };")
    version.edit("let card_bvd = bvd.unwrap_or(bvs).max(0.0);", "let card_bvd = if bvd.unwrap_or(bvs) <= 0.0 { 10.0 } else { bvd.unwrap_or(bvs) };")
    version.edit("let card_bvs = bvs.max(0.0);", "let card_bvs = if bvs <= 0.0 { 10.0 } else { bvs };")
    # b4v5temp.c 538: litl without the permittivity ratio
    version.edit("        (3.0 * 3.9 / oxide_permittivity * size_xj * toxe_used).sqrt()",
                 "        // without the permittivity ratio (b4v5temp.c 538)\n        (3.0 * size_xj * toxe_used).sqrt()")
    # b4v5temp.c 713-722: the well-proximity terms are not clamped at zero
    version.edit("sca_t.max(0.0) + web * scb_t.max(0.0) + wec * scc_t.max(0.0)", "sca_t + web * scb_t + wec * scc_t")
    # b4v5temp.c 815-825: the given perimeters and the areas are taken as they are
    version.cut("    let source_perimeter = (if ps.is_some() {", "    .max(0.0);\n    let drain_perimeter",
                "    // the given perimeters are taken as they are (b4v5temp.c 815-825)\n"
                "    let source_perimeter = if ps.is_some() {\n"
                "        if perimeter_model == 0 { given_perimeter_source } else { given_perimeter_source - weff_cj * nf }\n"
                "    } else {\n"
                "        layout.source_perimeter\n"
                "    };\n"
                "    let drain_perimeter")
    version.cut("    let drain_perimeter = (if pd.is_some() {", "    .max(0.0);\n",
                "    let drain_perimeter = if pd.is_some() {\n"
                "        if perimeter_model == 0 { given_perimeter_drain } else { given_perimeter_drain - weff_cj * nf }\n"
                "    } else {\n"
                "        layout.drain_perimeter\n"
                "    };\n")
    # b4v5temp.c 872, 913: with no area and no perimeter the saturation current is 1e-14
    version.edit("    let source_saturation = if source_area <= 0.0 && source_perimeter <= 0.0 {\n        0.0",
                 "    // with no area and no perimeter the saturation current is 1e-14 (b4v5temp.c 872, 913)\n"
                 "    let source_saturation = if source_area <= 0.0 && source_perimeter <= 0.0 {\n        1.0e-14")
    version.edit("    let drain_saturation = if drain_area <= 0.0 && drain_perimeter <= 0.0 {\n        0.0",
                 "    let drain_saturation = if drain_area <= 0.0 && drain_perimeter <= 0.0 {\n        1.0e-14")
    # b4v5ld.c 932: the conductance of the bias-dependent resistance without nf
    version.edit("let grdsw = if resistance_model == 1 || rds <= 0.0 { 0.0 } else { 1.0 / rds * nf };",
                 "// without nf (b4v5ld.c 932)\n    let grdsw = if resistance_model == 1 || rds <= 0.0 { 0.0 } else { 1.0 / rds };")
    # b4v5ld.c 982-1014: the mobility of mobmod 0 to 2, its Coulomb term ud / (field / ...)^2 vth^2
    version.cut("    // the mobility of each mobmod: 0 to 3", "    };\n    let denominator",
                "    // the mobility of mobmod 0 to 2 with the Coulomb term of 4.5 (b4v5ld.c 982-1014)\n"
                "    let degradation = match mobility_model {\n"
                "        0 => {\n"
                "            let field = (vgsteff + vth + vth) / toxe_used;\n"
                "            field * (ua_t + uc_t * vbseff + ub_t * field) + ud_t / field / field * vth * vth\n"
                "        },\n"
                "        1 => {\n"
                "            let field = (vgsteff + vth + vth) / toxe_used;\n"
                "            field * (ua_t + ub_t * field) * (1.0 + uc_t * vbseff) + ud_t / field / field * vth * vth\n"
                "        },\n"
                "        _ => {\n"
                "            let field = (vgsteff + vtfbphi1) / toxe_used;\n"
                "            let coulomb_field = field / toxe_used;\n"
                "            ((size_eu_t * field.ln()).exp()) * (ua_t + uc_t * vbseff) + ud_t / coulomb_field / coulomb_field * vth * vth\n"
                "        },\n"
                "    };\n    let denominator")
    # b4v5ld.c 1728: the channel-length modulation reads the Esat of 1428, not the one the lambda block rescales (4.6.4 set
    # Esat = EsatL / Leff after it, b4v6ld.c 1694)
    version.edit("fp * pvag_term * (1.0 + rds * idl) * (leff + vdsat / esat_effective) / (size_pclm * litl)",
                 "fp * pvag_term * (1.0 + rds * idl) * (leff + vdsat / esat) / (size_pclm * litl)")
    # b4v5ld.c 1354: the substrate-current term of pscbe2 > 0 alone
    version.edit("let vascbe = if size_pscbe2 > 0.0 && size_pscbe1 >= 0.0 {", "let vascbe = if size_pscbe2 > 0.0 {")
    # b4v5noi.c 93-110: npart_theta unbounded, the source and drain resistances divided by the induced term, and the gate
    # resistance of rgatemod 2 as that of rgatemod 1
    version.edit("let npart_theta = if thermal_model == 1 { npart_theta_raw.min(0.9).min(0.9 * npart_beta) } else { npart_theta_raw };",
                 "// npart_theta unbounded (b4v5noi.c 93)\n    let npart_theta = npart_theta_raw;")
    version.edit("noise_source_base * (1.0 + npart_theta * npart_theta * noise_source_base / ids_over_vds)",
                 "noise_source_base / (1.0 + npart_theta * npart_theta * noise_source_base / ids_over_vds)")
    version.edit("noise_drain_base * (1.0 + npart_theta * npart_theta * noise_drain_base / ids_over_vds)",
                 "noise_drain_base / (1.0 + npart_theta * npart_theta * noise_drain_base / ids_over_vds)")
    version.cut("    } else if gate_model == 2 {\n        let reflection", "/ reflection, \"rg\");\n",
                "")
    version.edit("    if gate_model == 1 {\n        i(gate, g) +> white_noise(thermal_density * grgeltd * current_multiplier, \"rg\");",
                 "    // rgatemod 2 as rgatemod 1 (b4v5noi.c 107-110)\n"
                 "    if gate_model == 1 || gate_model == 2 {\n        i(gate, g) +> white_noise(thermal_density * grgeltd * current_multiplier, \"rg\");")
    check_corrections(version, "b4v5check.c 658-743", "false", "thermal_model == 1", None)
    size_corrections(version, "b4v5check.c", "329-338", "485-490", "491-497", "499-504", "506-526")
    version.edit("(b4mpar.c 283-300 and the bins)", "(b4v5mpar.c 198-213 and the bins)")
    # b4v5ask.c 191-192: the NQS conductance is reported scaled by m
    version.edit("let gtau = if transient_nqs != 0 || ac_nqs != 0 { relaxation_conductance } else { 0.0 };",
                 "let gtau = if transient_nqs != 0 || ac_nqs != 0 { multiplier * relaxation_conductance } else { 0.0 };")
    return version


def before_seven(version):
    """The changes 4.7 made that 4.6 and 4.5 lack: the version's own files are cited."""
    prefix = version.prefix
    version.remove_params(["wnflag", "mtrlcompatmod", "gidlmod", "dvtp2", "dvtp3", "dvtp4", "dvtp5", "tnfactor", "teta0", "tvoffcv",
                           "rgidl", "kgidl", "fgidl", "rgisl", "kgisl", "fgisl", "ldvtp2", "ldvtp3", "ldvtp4", "ldvtp5", "lrgidl", "lkgidl",
                           "lfgidl", "lrgisl", "lkgisl", "lfgisl", "ltnfactor", "lteta0", "ltvoffcv", "wdvtp2", "wdvtp3", "wdvtp4",
                           "wdvtp5", "wrgidl", "wkgidl", "wfgidl", "wrgisl", "wkgisl", "wfgisl", "wtnfactor", "wteta0", "wtvoffcv",
                           "pdvtp2", "pdvtp3", "pdvtp4", "pdvtp5", "prgidl", "pkgidl", "pfgidl", "prgisl", "pkgisl", "pfgisl",
                           "ptnfactor", "pteta0", "ptvoffcv", "tnoic", "rnoic"])
    # tnoimod 0 and 1 only, any other value 0 (set.c)
    version.edit("let thermal_model = if tnoimod >= 0 && tnoimod <= 2 { tnoimod } else { 0 };",
                 f"// tnoimod 0 and 1, any other value 0 ({prefix}set.c)\n"
                 "    let thermal_model = if tnoimod == 0 || tnoimod == 1 { tnoimod } else { 0 };")
    version.edit("let material_compatibility = if mtrlcompatmod == 0 || mtrlcompatmod == 1 { mtrlcompatmod } else { 0 };",
                 "// no mtrlcompatmod before 4.7: the material model is never in its compatibility mode\n"
                 "    let material_compatibility = 0;")
    # the size check reads mtrlmod as the body does: as given before 4.7 (b4v6set.c 175-176), with no mtrlcompatmod
    version.edit("oxide_thicknesses(toxe, toxp, dtox, toxm, eot, epsrox, if mtrlmod == 1 { 1 } else { 0 }, if mtrlcompatmod == 1 { 1 } else { 0 })",
                 "oxide_thicknesses(toxe, toxp, dtox, toxm, eot, epsrox, mtrlmod, 0)")
    version.edit("igcmod, igbmod, mtrlmod: if mtrlmod == 1 { 1 } else { 0 }, tnom", "igcmod, igbmod, mtrlmod, tnom")
    # toxm left out is toxe of the card as the setup found it, not the toxe derived from toxp (temp.c)
    version.edit("let card_toxm = oxide.toxm;",
                 f"// toxm left out is the toxe of the card as the setup found it, never one derived from toxp ({prefix}set.c, {prefix}temp.c)\n"
                 "    let card_toxm = toxm.unwrap_or(toxe.unwrap_or(30.0e-10));")
    # no temperature dependence of nfactor, voffcv and eta0
    version.edit("    let size_tnfactor = binned(tnfactor, ltnfactor, wtnfactor, ptnfactor, dimensions);\n", "")
    version.edit("    let size_teta0 = binned(teta0, lteta0, wteta0, pteta0, dimensions);\n", "")
    version.edit("    let size_tvoffcv = binned(tvoffcv, ltvoffcv, wtvoffcv, ptvoffcv, dimensions);\n", "")
    version.edit("    let nfactor_t = size_nfactor + size_tnfactor * delta_temperature / nominal;\n"
                 "    let voffcv_t = size_voffcv * (1.0 + size_tvoffcv * delta_temperature);\n"
                 "    let eta0_t = size_eta0 + size_teta0 * delta_temperature / nominal;\n",
                 f"    // nfactor, voffcv and eta0 do not depend on the temperature ({prefix}temp.c)\n"
                 "    let nfactor_t = size_nfactor;\n"
                 "    let voffcv_t = size_voffcv;\n"
                 "    let eta0_t = size_eta0;\n")
    # no second DITS shift (dvtp2 to dvtp5)
    for index in range(2, 6):
        version.edit(f"    let size_dvtp{index} = binned(dvtp{index}, ldvtp{index}, wdvtp{index}, pdvtp{index}, dimensions);\n", "")
    version.edit("    let dvtp2factor = size_dvtp5 + size_dvtp2 * guarded_exp(-size_dvtp3 * leff.ln());\n", "")
    version.cut("    let dits_sft2 = if size_dvtp4 == 0.0 || dvtp2factor == 0.0 {", "    let vth = vth_base - dits_sft - dits_sft2;",
                f"    // one DITS shift only ({prefix}ld.c)\n    let vth = vth_base - dits_sft;")
    # the areas are not clamped at zero
    version.edit("let source_area = as_.unwrap_or(layout.source_area).max(0.0);",
                 f"// the areas are not clamped at zero ({prefix}temp.c)\n    let source_area = as_.unwrap_or(layout.source_area);")
    version.edit("let drain_area = ad.unwrap_or(layout.drain_area).max(0.0);", "let drain_area = ad.unwrap_or(layout.drain_area);")
    # the GIDL and GISL of gidlmod 0 only
    version.edit("    let igidl_finger = if gidlmod == 0 {\n", f"    // the GIDL and GISL of gidlmod 0 only ({prefix}ld.c)\n    let igidl_finger = {{\n")
    version.edit("    let igisl_finger = if gidlmod == 0 {\n", "    let igisl_finger = {\n")
    version.cut("    } else {\n        let field = (vds - size_rgidl * vgs_eff_source", "        }\n    };\n    let igisl_finger", "    };\n    let igisl_finger")
    version.cut("    } else {\n        let field = (-vds - size_rgisl * vgd_eff_drain", "        }\n    };\n    let gidl_current", "    };\n    let gidl_current")
    for name in ["rgidl", "kgidl", "fgidl"]:
        version.edit(f"    let size_{name} = binned({name}, l{name}, w{name}, p{name}, dimensions);\n", "")
    version.edit("    let size_rgisl = binned(rgisl.unwrap_or(rgidl), lrgisl.unwrap_or(lrgidl), wrgisl.unwrap_or(wrgidl), prgisl.unwrap_or(prgidl), dimensions);\n", "")
    version.edit("    let size_kgisl = binned(kgisl.unwrap_or(kgidl), lkgisl.unwrap_or(lkgidl), wkgisl.unwrap_or(wkgidl), pkgisl.unwrap_or(pkgidl), dimensions);\n", "")
    version.edit("    let size_fgisl = binned(fgisl.unwrap_or(fgidl), lfgisl.unwrap_or(lfgidl), wfgisl.unwrap_or(wfgidl), pfgisl.unwrap_or(pfgidl), dimensions);\n", "")
    # the default of pigcd reads Bechvb times toxe, Bechvb itself already carrying -toxe (ld.c)
    version.edit("        -bechvb / overdrive / overdrive * (1.0 - 0.5 * vdseff / overdrive)",
                 f"        // Bechvb times toxe, Bechvb already carrying -toxe: the square of toxe ({prefix}ld.c)\n"
                 "        bechvb * toxe_used / overdrive / overdrive * (1.0 - 0.5 * vdseff / overdrive)")
    # no tnoimod 2
    version.cut("    } else {\n        // tnoimod 2:", "            i(gate, drain) +> gate_path;\n        }\n    }\n",
                f"    }}\n")
    version.edit("    } else if thermal_model == 1 {\n        let total", "    } else {\n        let total")


def names(version, name):
    """The module's name in its items and its messages."""
    version.edit("pub module Bsim4(", f"pub module {name}(")
    version.edit("analog for Bsim4 {", f"analog for {name} {{")
    version.edit("digital for Bsim4 {", f"digital for {name} {{")
    version.edit('fatal("Bsim4: ', f'fatal("{name}: ', 2)


def multipliers(version):
    """Before 4.8 every current, charge and noise scales by m alone (b4v7ld.c 3664-3833, b4v7noi.c, b4v7ask.c)."""
    version.edit("// every current of the device is scaled by `mult_i m`, every charge by `mult_q m` (b4ld.c 4988-4990)\n"
                 "    let current_multiplier = mult_i * multiplier;\n"
                 "    let charge_multiplier = mult_q * multiplier;",
                 "// every current and every charge of the device is scaled by m (there is no mult_i, mult_q before 4.8)\n"
                 "    let current_multiplier = multiplier;\n"
                 "    let charge_multiplier = multiplier;")
    version.edit("    let card_mult_fn = mult_fn.unwrap_or(mult_i);\n", "")
    version.edit("let flicker_multiplier = card_mult_fn * multiplier;", "let flicker_multiplier = multiplier;")
    version.edit("// ---- the noise sources (b4noi.c), each scaled by mult_i m, the flicker noise by mult_fn m",
                 "// ---- the noise sources (b4noi.c), each scaled by m")
    version.edit("// mult_i m (currents, conductances) or mult_q m (charges, capacitances) as b4ask.c scales it;",
                 f"// m (currents, conductances, charges, capacitances) as {version.prefix}ask.c scales it;")


def no_ketac(version, lines):
    """No ketac: the charges read the Abulk0 of the current."""
    version.edit("    let size_ketac = binned(ketac.unwrap_or(keta), lketac.unwrap_or(lketa), wketac.unwrap_or(wketa), pketac.unwrap_or(pketa), dimensions);\n", "")
    version.edit("let abulk0_charge = if size_ketac != size_keta { abulk0_bounded * bounded_inverse_one_plus(size_ketac * vbseff) } else { abulk0 };",
                 f"// no ketac: the charges read the Abulk0 of the current ({lines})\n"
                 "    let abulk0_charge = abulk0;")


def body_resistance_logarithms(version):
    """The scaled body resistances as `exp(log(x0) + ...)` (b4v7temp.c 890-902)."""
    version.edit("let rbsbx = rbsbx0.unwrap_or(100.0) * scaling_x;",
                 "// BSIM4 before 4.8 writes each scaled resistance as exp(log(x0) + ...): a non-positive x0 gives no number (b4v7temp.c 890-902)\n"
                 "    let rbsbx = (rbsbx0.unwrap_or(100.0).ln() + rbsdbxl * log_length + rbsdbxw * log_width + rbsdbxnf * log_fingers).exp();")
    version.edit("let rbsby = rbsby0.unwrap_or(100.0) * scaling_y;",
                 "let rbsby = (rbsby0.unwrap_or(100.0).ln() + rbsdbyl * log_length + rbsdbyw * log_width + rbsdbynf * log_fingers).exp();")
    version.edit("let rbdbx = rbdbx0.unwrap_or(100.0) * scaling_x;",
                 "let rbdbx = (rbdbx0.unwrap_or(100.0).ln() + rbsdbxl * log_length + rbsdbxw * log_width + rbsdbxnf * log_fingers).exp();")
    version.edit("let rbdby = rbdby0.unwrap_or(100.0) * scaling_y;",
                 "let rbdby = (rbdby0.unwrap_or(100.0).ln() + rbsdbyl * log_length + rbsdbyw * log_width + rbsdbynf * log_fingers).exp();")
    version.edit("let rbpbx = rbpbx0 * (rbpbxl * log_length + rbpbxw * log_width + rbpbxnf * log_fingers).exp();",
                 "let rbpbx = (rbpbx0.ln() + rbpbxl * log_length + rbpbxw * log_width + rbpbxnf * log_fingers).exp();")
    version.edit("let rbpby = rbpby0 * (rbpbyl * log_length + rbpbyw * log_width + rbpbynf * log_fingers).exp();",
                 "let rbpby = (rbpby0.ln() + rbpbyl * log_length + rbpbyw * log_width + rbpbynf * log_fingers).exp();")
    version.edit("rbps0.unwrap_or(50.0) * (rbpsl * log_length + rbpsw * log_width + rbpsnf * log_fingers).exp()",
                 "(rbps0.unwrap_or(50.0).ln() + rbpsl * log_length + rbpsw * log_width + rbpsnf * log_fingers).exp()")
    version.edit("rbpd0.unwrap_or(50.0) * (rbpdl * log_length + rbpdw * log_width + rbpdnf * log_fingers).exp()",
                 "(rbpd0.unwrap_or(50.0).ln() + rbpdl * log_length + rbpdw * log_width + rbpdnf * log_fingers).exp()")
    version.edit("    let scaling_x = (rbsdbxl * log_length + rbsdbxw * log_width + rbsdbxnf * log_fingers).exp();\n"
                 "    let scaling_y = (rbsdbyl * log_length + rbsdbyw * log_width + rbsdbynf * log_fingers).exp();\n", "")


def resistance_geometry(version):
    """`rgeomod` as the setup accepted it."""
    version.edit("|| (rsh > 0.0 && ((nrs.is_some() && nrs.unwrap_or(0.0) > 0.0) || (nrs.is_none() && rgeomod != 0 && source_geometry_resistance > 0.0)));",
                 "|| (rsh > 0.0 && ((nrs.is_some() && nrs.unwrap_or(0.0) > 0.0) || (nrs.is_none() && resistance_geometry != 0 && source_geometry_resistance > 0.0)));")
    version.edit("|| (rsh > 0.0 && ((nrd.is_some() && nrd.unwrap_or(0.0) > 0.0) || (nrd.is_none() && rgeomod != 0 && drain_geometry_resistance > 0.0)));",
                 "|| (rsh > 0.0 && ((nrd.is_some() && nrd.unwrap_or(0.0) > 0.0) || (nrd.is_none() && resistance_geometry != 0 && drain_geometry_resistance > 0.0)));")
    version.edit("    } else if rgeomod > 0 {\n        diffusion_resistance(nf, geomod, rgeomod, min, weff_cj, rsh, spacing, true)",
                 "    } else if resistance_geometry > 0 {\n        diffusion_resistance(nf, geomod, resistance_geometry, min, weff_cj, rsh, spacing, true)")
    version.edit("    } else if rgeomod > 0 {\n        diffusion_resistance(nf, geomod, rgeomod, min, weff_cj, rsh, spacing, false)",
                 "    } else if resistance_geometry > 0 {\n        diffusion_resistance(nf, geomod, resistance_geometry, min, weff_cj, rsh, spacing, false)")


def no_mobility_four_to_six(version, lines):
    """No mobmod 4, 5, 6."""
    version.edit("""        4 => {
            let field = (vgsteff + vtfbphi1 - metal_gate_shift) / toxe_used;
            field * (ua_t + uc_t * vbseff + ub_t * field) + coulomb_vtfbphi1
        },
        5 => {
            let field = (vgsteff + vtfbphi1 - metal_gate_shift) / toxe_used;
            field * (ua_t + ub_t * field) * (1.0 + uc_t * vbseff) + coulomb_vtfbphi1
        },
        6 => ((size_eu_t * ((vgsteff + vtfbphi1) / toxe_used).ln()).exp()) * (ua_t + uc_t * vbseff) + coulomb_vtfbphi1,
""", "")
    version.edit("    let vtfbphi1_smooth = (vtfbphi1 * vtfbphi1 + 0.0001).sqrt();\n", "")
    version.edit("    let coulomb_vtfbphi1 = ud_t * (toxe_used / (vgsteff + 2.0 * vtfbphi1_smooth)) * (toxe_used / (vgsteff + 2.0 * vtfbphi1_smooth)) * vtfbphi1 * vtfbphi1;\n", "")
    version.edit("// the mobility of each mobmod (b4ld.c 1451-1612)", f"// the mobility of each mobmod: 0 to 3 ({lines})")


def effective_gate_voltages(version, lines):
    """The gate currents scale with Vgs_eff and Vbseff."""
    version.edit("aechvb * vgs_mode * auxiliary * tunnel_factor(bechvb, size_aigc, size_bigc, size_cigc, voxdepinv)",
                 f"// before 4.8 the gate currents scale with Vgs_eff and Vbseff ({lines})\n"
                 "        aechvb * vgs_eff * auxiliary * tunnel_factor(bechvb, size_aigc, size_bigc, size_cigc, voxdepinv)")
    version.edit("igb_area * (vgs_mode - vbs_mode) * auxiliary * tunnel_factor(igb_slope, size_aigbacc, size_bigbacc, size_cigbacc, voxacc)",
                 "igb_area * (vgs_eff - vbseff) * auxiliary * tunnel_factor(igb_slope, size_aigbacc, size_bigbacc, size_cigbacc, voxacc)")
    version.edit("igb_area * 0.75610 * (vgs_mode - vbs_mode) * auxiliary",
                 "igb_area * 0.75610 * (vgs_eff - vbseff) * auxiliary")


def size_corrections(version, check, kappa, low, high, prwg, rdsw):
    """The lines of the size-value corrections in the version's check (the same tests as b4check.c)."""
    version.edit("    // the corrections of the size values b4check.c makes and b4ld.c reads: ckappas and ckappad at least 0.02 whatever paramchk\n"
                 "    // (357-365); under paramchk 1 a2 at least 0.01, an a2 above 1 made 1 with a1 0 (517-528), prwg not negative (531-535), a\n"
                 "    // negative rdsw zeroing rds0, rds0 and rdswmin not negative (538-557)\n",
                 f"    // the corrections of the size values {check} makes and the load reads: ckappas and ckappad at least 0.02 whatever\n"
                 f"    // paramchk ({kappa}); under paramchk 1 a2 at least 0.01 ({low}), an a2 above 1 made 1 with a1 0 ({high}), prwg not\n"
                 f"    // negative ({prwg}), a negative rdsw zeroing rds0, rds0 and rdswmin not negative ({rdsw})\n")


def check_corrections(version, lines, emission, partition, correlation):
    """The corrections of the check: before 4.8 made whatever paramchk."""
    version.edit("    let check_corrections = paramchk == 1;\n",
                 f"    // before 4.8 the check makes these corrections whatever paramchk ({lines})\n"
                 "    let check_corrections = true;\n")
    version.edit("    let emission_floor = check_corrections;\n", f"    let emission_floor = {emission};\n")
    version.edit("    let partition_floor = check_corrections && thermal_model == 1;\n", f"    let partition_floor = {partition};\n")
    if correlation is None:
        version.edit("    let checked_tnoic = tnoic;\n    let checked_rnoic = rnoic;\n", "")
    else:
        version.edit("    let checked_tnoic = tnoic;\n    let checked_rnoic = rnoic;\n",
                     f"    let checked_tnoic = if {correlation} && tnoic < 0.0 {{ 0.0 }} else {{ tnoic }};\n"
                     f"    let checked_rnoic = if {correlation} && rnoic < 0.0 {{ 0.0 }} else {{ rnoic }};\n")


if __name__ == "__main__":
    directory = Path(sys.argv[1])
    source = Source(directory)
    builders = {"bsim4_v7.msl": version_seven, "bsim4_v6.msl": version_six, "bsim4_v5.msl": version_five}
    for file, builder in builders.items():
        if len(sys.argv) > 2 and file not in sys.argv[2:]:
            continue
        builder().write(source, directory / file)
        print(file)
