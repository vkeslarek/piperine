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
            "// Copyright 1985 - 2018, Regents of the University of California and others. Modified BSD licence; see `std/spice/NOTICE`.\n\n"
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
            found = module.count(old)
            if found != count:
                raise SystemExit(f"{self.name}: {found} occurrences, not {count}, of:\n{old}")
            module = module.replace(old, new)
        Path(path).write_text(self.header(source.names) + module)


def version_seven():
    """BSIM4.7.0 against BSIM4.8.3: the differences of `bsim4v7/` and `bsim4/`."""
    version = Version("Bsim4V7", "bsim4v7", "4.7.0", "b4v7",
                      ["b4v7.c", "b4v7acld.c", "b4v7ask.c", "b4v7check.c", "b4v7geo.c", "b4v7ld.c", "b4v7mpar.c", "b4v7noi.c",
                       "b4v7set.c", "b4v7soachk.c", "b4v7temp.c", "bsim4v7def.h"])
    names(version, "Bsim4V7")
    # b4v7.c: no mult_i, mult_q, mult_fn, no ketac and its binning, no gidlclamp, no idovvds (b4v7.c 30-1000)
    version.remove_params(["mult_i", "mult_q", "mult_fn", "ketac", "lketac", "wketac", "pketac", "gidlclamp", "idovvds"])
    # b4v7set.c 233: fgidl defaults to 0; b4v7set.c leaves lk1, lk2, wk1, ... at the zero of the allocation
    version.declare("fgidl", "f64 = 0.0")
    for name in ["lk1", "lk2", "wk1", "wk2", "pk1", "pk2"]:
        version.declare(name, "Option<f64>")
    # b4v7check.c has neither the fatal check of tempeot nor those of rbps0 ... rbsby0 (b4check.c 140, 380-412)
    version.declare("tempeot", "f64 = 300.15")
    version.declare("rbsby0", "Option<f64>")
    # b4v7set.c 24-26: mobmod 0 to 3, any other value 0
    version.edit("let mobility_model = if mobmod >= 0 && mobmod <= 6 { mobmod } else { 0 };",
                 "// BSIM4.7.0: mobmod 0 to 3, any other value 0 (b4v7set.c 24-26)\n"
                 "    let mobility_model = if mobmod >= 0 && mobmod <= 3 { mobmod } else { 0 };\n"
                 "    // BSIM4.7.0: rgeomod 0 and 1 of the model, any other value 1 (b4v7set.c 62-66); the instance takes the model's\n"
                 "    let resistance_geometry = if rgeomod == 0 || rgeomod == 1 { rgeomod } else { 1 };")
    multipliers(version)
    # b4v7set.c 978: cf left out follows epsrox and toxe of the card, before any material model or oxide defaulting
    version.edit("let card_cf = cf.unwrap_or(2.0 * oxide_permittivity * EPS0 / BSIM4_PI * (1.0 + 0.4e-6 / toxe_used).ln());",
                 "// BSIM4.7.0: cf left out from epsrox and toxe of the card as given (b4v7set.c 978)\n"
                 "    let card_cf = cf.unwrap_or(2.0 * epsrox * EPS0 / BSIM4_PI * (1.0 + 0.4e-6 / toxe.unwrap_or(30.0e-10)).ln());")
    version.edit("let size_k1 = binned(k1.unwrap_or(0.53), lk1, wk1, pk1, dimensions);",
                 "let size_k1 = binned(k1.unwrap_or(0.53), lk1.unwrap_or(0.0), wk1.unwrap_or(0.0), pk1.unwrap_or(0.0), dimensions);")
    version.edit("let size_k2 = binned(k2.unwrap_or(-0.0186), lk2, wk2, pk2, dimensions);",
                 "let size_k2 = binned(k2.unwrap_or(-0.0186), lk2.unwrap_or(0.0), wk2.unwrap_or(0.0), pk2.unwrap_or(0.0), dimensions);")
    no_ketac(version, "b4v7ld.c 1008-1011, 2174, 2257, 2560, 2767")
    # b4v7temp.c 1267: the size-dependent tvoffcv is never binned, so the zero of its allocation scales voffcv
    version.edit("let size_tvoffcv = binned(tvoffcv, ltvoffcv, wtvoffcv, ptvoffcv, dimensions);",
                 "// BSIM4.7.0 never bins tvoffcv: the size-dependent value is the zero of its allocation (b4v7temp.c 1267)\n"
                 "    let size_tvoffcv = 0.0;")
    # b4v7temp.c 890-902: the body resistances as exp(log(x0) + ...), with no check of a non-positive x0
    body_resistance_logarithms(version)
    # b4v7temp.c 644-646: dlcig and dlcigd are not clamped at zero
    version.edit("let card_dlcig = dlcig.unwrap_or(lint).max(0.0);", "let card_dlcig = dlcig.unwrap_or(lint);")
    version.edit("let card_dlcigd = dlcigd.unwrap_or(if dlcig.is_some() { dlcig.unwrap() } else { lint }).max(0.0);",
                 "let card_dlcigd = dlcigd.unwrap_or(if dlcig.is_some() { dlcig.unwrap() } else { lint });")
    # b4v7set.c 1197, 1230: the node of a diffusion resistance from layout is tested with nf m fingers
    version.edit("let source_geometry_resistance = diffusion_resistance(nf, geomod, rgeomod, min, w, rsh, spacing, true);",
                 "// BSIM4.7.0 tests the layout resistance of the node with nf m fingers (b4v7set.c 1197, 1230)\n"
                 "    let source_geometry_resistance = diffusion_resistance(nf * multiplier, geomod, resistance_geometry, min, w, rsh, spacing, true);")
    version.edit("let drain_geometry_resistance = diffusion_resistance(nf, geomod, rgeomod, min, w, rsh, spacing, false);",
                 "let drain_geometry_resistance = diffusion_resistance(nf * multiplier, geomod, resistance_geometry, min, w, rsh, spacing, false);")
    resistance_geometry(version)
    no_mobility_four_to_six(version, "b4v7ld.c 1014-1069")
    # b4v7ld.c 1553: the noise floor of Ids/Vds is 1e-9
    version.edit("let ids_over_vds = (if ids_per_vdseff <= idovvds { idovvds } else { ids_per_vdseff }) * nf;",
                 "// BSIM4.7.0: the floor of Ids/Vds is 1e-9 (b4v7ld.c 1553)\n"
                 "    let ids_over_vds = (if ids_per_vdseff <= 1.0e-9 { 1.0e-9 } else { ids_per_vdseff }) * nf;")
    # b4v7ld.c 1740, 1778: no clamp of the body term of GIDL and GISL
    version.edit("let body_term = (vbd - size_fgidl).min(gidlclamp);", "let body_term = vbd - size_fgidl;")
    version.edit("let body_term = (vbs - size_fgisl).min(gidlclamp);", "let body_term = vbs - size_fgisl;")
    # b4v7ld.c 1873, 2048, 2094: the gate currents scale with Vgs_eff and Vbseff, not the terminal voltages
    effective_gate_voltages(version, "b4v7ld.c 1873, 2048, 2094")
    noise_clamps(version, True, "b4v7check.c 403-425")
    # b4v7noi.c 189-210: ctnoi is not bounded, and sigrat has no guard
    version.edit("let ctnoi_raw = if gamma_raw * delta_raw > 0.0 { epsilon / (gamma_raw * delta_raw).sqrt() * (2.5316 * npart_c) } else { 1.0 };\n"
                 "        let ctnoi = ctnoi_raw.min(1.0).max(0.0);",
                 "// BSIM4.7.0: ctnoi unbounded (b4v7noi.c 199)\n"
                 "        let ctnoi = epsilon / (gamma_raw * delta_raw).sqrt() * (2.5316 * npart_c);")
    version.edit("let sigrat = if gamma > 0.0 && delta > 0.0 { channel_capacitance / noise_gd0 * (delta / gamma).sqrt() } else { 0.0 };",
                 "let sigrat = channel_capacitance / noise_gd0 * (delta / gamma).sqrt();")
    return version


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


def noise_clamps(version, correlated, lines):
    """The check of the setup sets a negative noise partition parameter to zero under paramchk 1."""
    version.edit("    let npart_beta = rnoia * (1.0 + overdrive_velocity * tnoia * leff);\n"
                 "    let npart_theta_raw = rnoib * (1.0 + overdrive_velocity * tnoib * leff);",
                 f"    // the check sets a negative partition parameter of tnoimod 1 and 2 to zero under paramchk 1 ({lines})\n"
                 "    let noise_partition_checked = paramchk == 1 && (thermal_model == 1 || thermal_model == 2);\n"
                 "    let card_tnoia = if noise_partition_checked { tnoia.max(0.0) } else { tnoia };\n"
                 "    let card_tnoib = if noise_partition_checked { tnoib.max(0.0) } else { tnoib };\n"
                 "    let card_rnoia = if noise_partition_checked { rnoia.max(0.0) } else { rnoia };\n"
                 "    let card_rnoib = if noise_partition_checked { rnoib.max(0.0) } else { rnoib };\n"
                 "    let npart_beta = card_rnoia * (1.0 + overdrive_velocity * card_tnoia * leff);\n"
                 "    let npart_theta_raw = card_rnoib * (1.0 + overdrive_velocity * card_tnoib * leff);")
    if correlated:
        version.edit("let npart_c = rnoic * (1.0 + overdrive_velocity * tnoic * leff);",
                     "let correlation_checked = paramchk == 1 && thermal_model == 2;\n"
                     "        let card_tnoic = if correlation_checked { tnoic.max(0.0) } else { tnoic };\n"
                     "        let card_rnoic = if correlation_checked { rnoic.max(0.0) } else { rnoic };\n"
                     "        let npart_c = card_rnoic * (1.0 + overdrive_velocity * card_tnoic * leff);")


if __name__ == "__main__":
    directory = Path(sys.argv[1])
    source = Source(directory)
    builders = {"bsim4_v7.msl": version_seven}
    for file, builder in builders.items():
        if len(sys.argv) > 2 and file not in sys.argv[2:]:
            continue
        builder().write(source, directory / file)
        print(file)
