"""What a case holds beyond its own words, and what it names and does not hold: `claims.json`, matrix by matrix, case by case.

`golden_audit.py --check params` reads both lists in the condition: a param of the first has to move what the cell compares by its contract, one of the
second has to move nothing there and to be held by another cell of the family. The lists are measured, so they are kept beside the generators
and not in their tables of cases: together they leave no param a deck gives without a cell that holds it, or a row of `AT_REST` that says why.
"""
import json
from pathlib import Path


class Claims:
    """The two lists of the cases of one matrix."""

    TABLE = Path(__file__).resolve().parent / 'claims.json'

    def __init__(self, matrix):
        self.cases = json.loads(self.TABLE.read_text())[matrix]

    def condition(self, case, text):
        """The condition `text` of `case` with its lists."""
        lists = self.cases.get(case, {})
        held = f'; held as well ({", ".join(lists["held"])})' if lists.get('held') else ''
        rest = f'; at rest here ({", ".join(lists["rest"])})' if lists.get('rest') else ''
        return text + held + rest
