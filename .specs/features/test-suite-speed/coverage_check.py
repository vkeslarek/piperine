#!/usr/bin/env python3
"""The coverage ledger check of test-suite-speed (`Run coverage`).

Every `#[test]` of the repository at the base commit that the working tree no longer defines under the
same file and name must have a row in `coverage.tsv` (`old<TAB>fate<TAB>new<TAB>note`). Fails on a test
with no row, on a row with an unknown fate, on a holding row whose new test no source defines, on an
`obsolete` row with no reason, and on a row whose old test the base commit does not define.
"""
import re
import subprocess
import sys
from pathlib import Path

FEATURE = Path(__file__).resolve().parent
ROOT = FEATURE.parents[2]
BASE = "8d1e3b9ae"
TREES = ("crates", "tests", "src")
HOLDING_FATES = ("renamed", "moved", "merged", "replaced", "on-demand")
OBSOLETE = "obsolete: "
TEST_PATTERN = re.compile(r"#\[test\]\s*(?:#\[[^\n]*\]\s*)*(?:pub )?fn (\w+)")


class CoverageLedger:
    """Reads `coverage.tsv` and judges it against the base commit and the working tree."""

    def __init__(self):
        """Loads the rows of the ledger, header and comments excluded."""
        lines = (FEATURE / "coverage.tsv").read_text().splitlines()[1:]
        self.rows = [(line.split("\t") + ["", "", "", ""])[:4] for line in lines if line.strip() and not line.startswith("#")]

    def git(self, *arguments):
        """Runs git in the repository root and returns its standard output."""
        return subprocess.run(["git", *arguments], cwd=ROOT, capture_output=True, text=True, check=True).stdout

    def tests_of(self, path, source):
        """The `file::name` of every `#[test]` of `source`."""
        return {f"{path}::{name}" for name in TEST_PATTERN.findall(source)}

    def base_tests(self):
        """Every `#[test]` of the repository at the base commit."""
        found = set()
        paths = [path for path in self.git("ls-tree", "-r", "--name-only", BASE, *TREES).splitlines() if path.endswith(".rs")]
        blobs = subprocess.run(["git", "cat-file", "--batch"], cwd=ROOT, input="".join(f"{BASE}:{path}\n" for path in paths).encode(), capture_output=True, check=True).stdout
        offset = 0
        for path in paths:
            end = blobs.index(b"\n", offset)
            size = int(blobs[offset:end].split()[-1])
            found |= self.tests_of(path, blobs[end + 1:end + 1 + size].decode("utf-8", "replace"))
            offset = end + 1 + size + 1
        return found

    def head_tests(self):
        """Every `#[test]` of the working tree."""
        found = set()
        for path in self.git("ls-files", *TREES).splitlines():
            file = ROOT / path
            if path.endswith(".rs") and file.is_file():
                found |= self.tests_of(path, file.read_text(errors="replace"))
        return found

    def problems(self):
        """Every failure of the ledger, one text each."""
        found = []
        base, head = self.base_tests(), self.head_tests()
        rows = {old: (fate, new) for old, fate, new, _ in self.rows}
        for old, (fate, new) in rows.items():
            if old not in base:
                found.append(f"{old}: the base commit defines no such test")
            if fate in HOLDING_FATES:
                if new not in head:
                    found.append(f"{old}: {fate} but no source defines {new!r}")
            elif not (fate.startswith(OBSOLETE) and fate[len(OBSOLETE):].strip()):
                found.append(f"{old}: fate is empty or unknown ({fate!r})")
        for test in sorted(base - head):
            if test not in rows:
                found.append(f"{test}: left the tree with no row")
        return found


def main():
    """Prints the problems and exits 1, or exits 0 when the ledger is complete."""
    found = CoverageLedger().problems()
    for problem in found:
        print(problem, file=sys.stderr)
    sys.exit(1 if found else 0)


if __name__ == "__main__":
    main()
