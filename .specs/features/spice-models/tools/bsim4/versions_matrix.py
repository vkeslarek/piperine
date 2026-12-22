#!/usr/bin/env python3
"""The parity matrices of the earlier BSIM4 versions (T126), generated from one table per version.

Each version's params are those of its module (`bsim4_v7.msl`, `bsim4_v6.msl`, `bsim4_v5.msl`, each param with its type
and default), named for ngspice by the interface page `interface/bsim.md`. The cells are those of `matrix.py` that the
version has: each selector at each value the version takes, the geometry grid, the gate current, the transient and AC
NQS, stress and well proximity, a binned card, three temperatures and a `tnom` other than 27 C, a DC sweep and a noise
run of each polarity, and coverage cells that move every other param off its default. The card carries `version=`, so
ngspice runs the C files of that version.

Usage: python3 versions_matrix.py <interface page> <binned.json> <std/spice/bsim dir> <output dir of the bsim matrices>
"""

import json
import re
import sys
from pathlib import Path

from matrix import Cell, Matrix, Page, Param, SELECTORS, Values, Writer

# the cells of `matrix.py` that hold a branch of 4.8 alone: the versions hold the instance `rgeomod` to 0 or 1
BSIM4_ONLY = {"shared_end_open"}

# each version: its module, the file it lives in, the `version=` of the card and the values of the selectors it takes
VERSIONS = {
    "bsim4_v7": ("Bsim4V7", "bsim4_v7.msl", "4.7", {"mobmod": [0, 1, 2, 3], "tnoimod": [0, 1, 2], "tempmod": [0, 1, 2, 3]}),
    "bsim4_v6": ("Bsim4V6", "bsim4_v6.msl", "4.6", {"mobmod": [0, 1, 2, 3], "tnoimod": [0, 1], "tempmod": [0, 1, 2, 3]}),
    "bsim4_v5": ("Bsim4V5", "bsim4_v5.msl", "4.5", {"mobmod": [0, 1, 2], "tnoimod": [0, 1], "tempmod": [0, 1, 2]}),
}


class VersionPage:
    """The params of one version's module: the page's rows, with the type and default the module gives each."""

    def __init__(self, page, module_file, module):
        text = Path(module_file).read_text()
        block = text[text.index(f"pub module {module}("):]
        block = block[:block.index("\n}\n")]
        self.params = []
        for line in block.split("\n")[1:]:
            stripped = line.strip()
            if not stripped or stripped.startswith("//") or stripped.startswith("signal "):
                continue
            match = re.match(r"(\w+): ([^=;]+?)(?: = ([^;]+?))?(?: where .*)?;$", stripped)
            if match is None:
                raise ValueError(f"{module}: a param line not read: {stripped}")
            name, kind, default = match.group(1), match.group(2).strip(), match.group(3)
            source = page.by_name.get(name)
            if source is None:
                raise ValueError(f"{module}: the param {name} is not on the page of Bsim4")
            param = Param.__new__(Param)
            param.__dict__.update(source.__dict__)
            param.kind = f"{kind} = {default.strip()}" if default else kind
            self.params.append(param)
        self.by_name = {param.name: param for param in self.params}
        self.by_ngspice = {param.ngspice.lower(): param for param in self.params}


class VersionWriter(Writer):
    """The writer of `matrix.py`, for a module of an earlier version: the card carries `version=`."""

    def __init__(self, page, values, directory, module, release):
        super().__init__(page, values, directory)
        self.module = module
        self.release = release

    def entries(self, cell):
        """The entries of `matrix.py`, with `icvds`, `icvgs`, `icvbs` as the vector `ic` of the instance line: the versions'
        parsers know only the vector (`b4v7.c` 68, `b4v6.c` 66, `b4v5.c` 60), in the order DS, GS, BS."""
        instance, model, msl = super().entries(cell)
        scalars = {entry.split("=")[0]: entry.split("=")[1] for entry in instance if entry.split("=")[0] in ("icvds", "icvgs", "icvbs")}
        if scalars:
            instance = [entry for entry in instance if entry.split("=")[0] not in scalars]
            instance.append("ic=" + ",".join(scalars[name] for name in ("icvds", "icvgs", "icvbs")))
        return instance, model, msl

    def netlist(self, cell, instance, model):
        text = super().netlist(cell, instance, model)
        return re.sub(rf"(\.model card(?:\.\d+)? {cell.polarity} \(level=14)", rf"\1 version={self.release}", text)

    def model(self, cell, msl):
        text = super().model(cell, msl)
        text = text.replace("use std::spice::bsim::{Bsim4, MosfetPolarity};", f"use std::spice::bsim::{{{self.module}, MosfetPolarity}};")
        text = text.replace("-> Bsim4 {", f"-> {self.module} {{").replace(" = Bsim4 { ", f" = {self.module} {{ ")
        return text.replace("    let m1 = Bsim4 {", f"    let m1 = {self.module} {{")

    def write(self, cells):
        super().write(cells)
        toml = self.directory / "matrix.toml"
        text = toml.read_text()
        text = text.replace("# The parity matrix of the BSIM4 transistor (T123): the library's Bsim4 against ngspice-47's level 14.",
                            f"# The parity matrix of the BSIM4 transistor of version {self.release} (T126): the library's {self.module} against\n"
                            f"# ngspice-47's level 14 with version={self.release}.")
        text = text.replace("matrix.py from one card", "versions_matrix.py from one card")
        toml.write_text(text)
        for path in self.directory.iterdir():
            if path.suffix in (".cir", ".msl"):
                path.write_text(path.read_text().replace("matrix.py from one card", "versions_matrix.py from one card"))


class VersionMatrix(Matrix):
    """The cells of one version's matrix: those of `matrix.py` the version has, a DC sweep and a noise run."""

    def __init__(self, page, values, selectors):
        super().__init__(page, values, None)
        self.version_selectors = selectors

    def selectors(self):
        cells = []
        for cell in super().selectors():
            if cell.selector not in self.page.by_name:
                continue
            cell.card = {name: value for name, value in cell.card.items() if name in self.page.by_name}
            if cell.choice not in self.version_selectors.get(cell.selector, SELECTORS[cell.selector]):
                continue
            cells.append(cell)
        return cells

    def special(self):
        cells = []
        for cell in super().special():
            if cell.case in BSIM4_ONLY:
                continue
            cell.card = {name: value for name, value in cell.card.items() if name in self.page.by_name}
            cells.append(cell)
        # an instance rgeomod outside 0 and 1 takes the model's value, 0 (b4v7set.c 2285-2291), where rgeomod 1 would differ
        cells.append(Cell("rgeomod_outside", "an instance rgeomod 3, which takes the model's 0, with rsh 50 and dmcg 1e-7", "op",
                          {"rgeomod": "3", "rsh": "50.0", "dmcg": "1e-7"}))
        # before 4.8 the base nsd and ngate are read in 1/m^3 only above 1.000001e24 (b4v7mpar.c 286, 292): 5e23 is 1/cm^3 here,
        # 5e17 under 4.8's 1e23
        cells.append(Cell("doping_nsd_below_old_limit", "nsd = 5e23 on a short channel: 1/cm^3 before 4.8 (limit 1.000001e24)", "op",
                          {"nsd": "5e23", "l": "1e-7", "w": "1e-6"}))
        # ngate is read by vfbsd = Vtm0 ln(ngate / nsd) (b4v7temp.c), which the bias-dependent resistance of rdsmod 1 reads
        # (vgs - vfbsd): the two readings of 1.1e23 differ there by Vtm0 ln(1e6); rsh, nrs, nrd keep the conductance unreset
        ngate = Cell("doping_ngate_below_old_limit", "ngate = 1.1e23 under rdsmod 1 (vfbsd reads it): 1/cm^3 before 4.8 "
                     "(limit 1.000001e24)", "op", {"ngate": "1.1e23", "rdsmod": "1", "rsw": "500.0", "rdw": "500.0", "prwg": "1.0",
                                                    "rsh": "10.0", "nrs": "1.0", "nrd": "1.0", "l": "1e-7", "w": "1e-6"})
        cells.append(ngate)
        return cells

    def cells(self):
        """The cells, each that sets one of `icvds`, `icvgs`, `icvbs` setting all three: the vector `ic` gives them in order."""
        cells = super().cells()
        names = ("icvds", "icvgs", "icvbs")
        for cell in cells:
            if any(name in cell.card for name in names):
                for name in names:
                    cell.card.setdefault(name, self.values.value(self.page.by_name[name]))
        return cells

    def coverage_deck(self):
        """The deck of `matrix.py` with the params the version has, `tnoimod` its last value."""
        deck = {name: value for name, value in super().coverage_deck().items() if name in self.page.by_name}
        deck["tnoimod"] = str(self.version_selectors["tnoimod"][-1])
        return deck

    def qa(self):
        cells = []
        for polarity in ("nmos", "pmos"):
            sweep = Cell(f"dc_sweep_{polarity}", f"a {polarity} with the defaults of the card, the drain swept from 0 V to 1.2 V", "dc",
                         {"l": "1e-6", "w": "1e-5"}, polarity)
            sweep.sweep = (0.0, 1.2, 0.05)
            sweep.drain = 0.0
            cells.append(sweep)
            cells.append(Cell(f"small_signal_{polarity}", f"the small-signal sweep of a {polarity} stage", "ac", {"l": "1e-6", "w": "1e-5"}, polarity))
            noise = Cell(f"noise_{polarity}", f"the output noise of a {polarity} stage, flicker and thermal", "noise",
                         {"l": "1e-6", "w": "1e-5"}, polarity)
            cells.append(noise)
        return cells


if __name__ == "__main__":
    bsim4_page = Page(sys.argv[1])
    binned = json.load(open(sys.argv[2]))
    for directory, (module, file, release, selectors) in VERSIONS.items():
        page = VersionPage(bsim4_page, Path(sys.argv[3]) / file, module)
        values = Values(page, [entry for entry in binned if entry[0] in page.by_name])
        cells = VersionMatrix(page, values, selectors).cells()
        VersionWriter(page, values, Path(sys.argv[4]) / directory, module, release).write(cells)
        print(f"{directory}: {len(cells)} cells")
