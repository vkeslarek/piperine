#!/usr/bin/env python3
"""The coverage ledger check of interpreter-removal (`Run coverage`).

Fails on a row with an empty fate, on a `moved` or `kept-compiled` row whose new test no
source file defines, and on a `#[test]` of the interpreter crate at the base commit with no row.
"""
import re
import subprocess
import sys
from pathlib import Path

FEATURE = Path(__file__).resolve().parent
ROOT = FEATURE.parents[2]
BASE = "a8d764f45"
CRATE = "crates/piperine-interpreter"
FATES = ("moved", "kept-compiled", "removed: only subject", "removed: differential")
HOLDING_FATES = ("moved", "kept-compiled")
TEST_PATTERN = re.compile(r"#\[test\]\s*(?:#\[[^\n]*\]\s*)*(?:pub )?fn (\w+)")


class CoverageLedger:
    """Reads `coverage.tsv` and judges it against the sources."""

    def __init__(self):
        """Loads the rows of the ledger, header excluded."""
        lines = (FEATURE / "coverage.tsv").read_text().splitlines()[1:]
        self.rows = [(line.split("\t") + ["", "", "", ""])[:4] for line in lines if line.strip()]

    def git(self, *arguments):
        """Runs git in the repository root and returns its standard output."""
        return subprocess.run(["git", *arguments], cwd=ROOT, capture_output=True, text=True, check=True).stdout

    def base_tests(self):
        """The `file::name` of every `#[test]` of the interpreter crate at the base commit."""
        names = []
        for path in self.git("ls-tree", "-r", "--name-only", BASE, CRATE).splitlines():
            if path.endswith(".rs"):
                source = self.git("show", f"{BASE}:{path}")
                names += [f"{path}::{name}" for name in TEST_PATTERN.findall(source)]
        return names

    def defines(self, new):
        """True when the file named by `new` defines the test named by `new`: a Rust `fn` or a Python `def`."""
        path, _, name = new.partition("::")
        file = ROOT / path
        return file.is_file() and re.search(rf"(fn|def) {re.escape(name)}\b", file.read_text()) is not None

    def problems(self):
        """Every failure of the ledger, one text each."""
        found = []
        old_names = {row[0] for row in self.rows}
        for old, fate, new, _ in self.rows:
            if fate not in FATES:
                found.append(f"{old}: fate is empty or unknown ({fate!r})")
            elif fate in HOLDING_FATES and not self.defines(new):
                found.append(f"{old}: {fate} but no source defines {new!r}")
        for test in self.base_tests():
            if test not in old_names:
                found.append(f"{test}: a test of the interpreter crate with no row")
        return found


def main():
    """Prints the problems and exits 1, or exits 0 when the ledger is complete."""
    found = CoverageLedger().problems()
    for problem in found:
        print(problem, file=sys.stderr)
    sys.exit(1 if found else 0)


if __name__ == "__main__":
    main()
