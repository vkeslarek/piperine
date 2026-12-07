"""The API test matrix: every bound operation names a real installed-package pytest test.

``api_cases.tsv`` uses the same ``rust_item``/``python_member`` keys as ``host_surface.tsv`` and
adds the test and the outcome it asserts. A bound operation with no row, a row whose test does not
exist, and a stale row each fail. The matrix covers every analysis, host action, typed result,
metadata and presentation path; the seven-twin typed-value comparison is registered here.
"""

from __future__ import annotations

import ast
import dataclasses
from pathlib import Path

import piperine
import piperine._piperine as native

from test_host_surface import HostSurface


CASES = Path(__file__).with_name("api_cases.tsv")


@dataclasses.dataclass(frozen=True)
class ApiCase:
    """One matrix row: a bound pair, the test that proves it and the asserted outcome."""

    rust_item: str
    python_member: str
    test: str
    outcome: str


class ApiMatrix:
    """One evaluation of the matrix against the surface table and the advertised tests."""

    def __init__(self, cases: list[ApiCase], bound: set[tuple[str, str]], tests: set[str], uses: dict[str, set[str]] | None = None) -> None:
        self.cases = cases
        self.bound = bound
        self.tests = tests
        self.uses = uses

    @classmethod
    def read_cases(cls, path: Path = CASES) -> list[ApiCase]:
        """The checked-in matrix rows; comments and blank lines are skipped."""
        cases = []
        for line in path.read_text().splitlines():
            if not line.strip() or line.startswith("#"):
                continue
            parts = line.split("\t")
            assert len(parts) == 4, f"a matrix row has four fields: {line!r}"
            cases.append(ApiCase(*parts))
        return cases

    @staticmethod
    def bound_pairs() -> set[tuple[str, str]]:
        """The pairs ``host_surface.tsv`` marks bound."""
        return {(row.rust_item, row.python_member) for row in HostSurface.read_table() if row.kind == "bound"}

    @staticmethod
    def advertised_tests() -> set[str]:
        """Every pytest test function declared by the installed test suite."""
        found = set()
        for path in sorted(Path(__file__).parent.glob("test_*.py")):
            tree = ast.parse(path.read_text(), filename=str(path))
            for node in ast.walk(tree):
                if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)) and node.name.startswith("test_"):
                    found.add(node.name)
        return found

    @staticmethod
    def names_used() -> dict[str, set[str]]:
        """For every test, the attribute, name and syntax markers it reaches, through the helper functions of its module."""
        found = {}
        for path in sorted(Path(__file__).parent.glob("test_*.py")):
            tree = ast.parse(path.read_text(), filename=str(path))
            functions = {node.name: node for node in tree.body if isinstance(node, ast.FunctionDef)}
            for node in functions.values():
                if node.name.startswith("test_"):
                    found[node.name] = ApiMatrix._reach(node, functions, set())
        return found

    @staticmethod
    def _reach(function: ast.FunctionDef, functions: dict[str, ast.FunctionDef], seen: set[str]) -> set[str]:
        """The markers of `function` and of the module functions it calls."""
        seen.add(function.name)
        markers: set[str] = set()
        for node in ast.walk(function):
            if isinstance(node, ast.Attribute):
                markers.add(node.attr)
            elif isinstance(node, ast.Name):
                markers.add(node.id)
            elif isinstance(node, ast.With):
                markers.add("<with>")
            elif isinstance(node, ast.Subscript):
                markers.add("<subscript>")
            elif isinstance(node, ast.keyword) and node.arg:
                markers.add(node.arg)
            elif isinstance(node, ast.Constant) and isinstance(node.value, str):
                markers.add(node.value)
        for name in sorted(markers & functions.keys() - seen):
            markers |= ApiMatrix._reach(functions[name], functions, seen)
        return markers

    #: The syntax that stands for a member the source never spells.
    SYNTAX = {"__enter__": "<with>", "__exit__": "<with>", "__getitem__": "<subscript>", "__len__": "len", "__init__": None}

    #: A member only another bound member calls, and the member whose call the test must reach.
    THROUGH = {"IoError.for_path": "to_csv"}

    def calls_member(self, case: ApiCase) -> bool:
        """Whether the test of `case` reaches the Python member it names (a class, through its name or one of its bound members)."""
        markers = (self.uses or {}).get(case.test, set())
        if "." not in case.python_member:
            members = {row.python_member.split(".")[1] for row in HostSurface.read_table() if row.kind == "bound" and row.python_member.startswith(case.python_member + ".")}
            return bool(markers & (members | {case.python_member}))
        member = case.python_member.split(".")[-1]
        wanted = self.THROUGH.get(case.python_member, self.SYNTAX.get(member, member))
        if wanted is None:
            return case.python_member.split(".")[0] in markers or "Session" in markers or "open" in markers
        return wanted in markers

    @classmethod
    def installed(cls) -> ApiMatrix:
        """The matrix over the checked-in rows and the installed test suite."""
        return cls(cls.read_cases(), cls.bound_pairs(), cls.advertised_tests(), cls.names_used())

    def problems(self) -> list[str]:
        """Every missing, stale, nameless or unadvertised case, in a stable order."""
        problems = []
        pairs = {(case.rust_item, case.python_member) for case in self.cases}
        for case in self.cases:
            pair = (case.rust_item, case.python_member)
            if pair not in self.bound:
                problems.append(f"stale matrix row: `{case.rust_item}` -> `{case.python_member}` is not bound")
            if not case.outcome.strip():
                problems.append(f"matrix test `{case.test}` for `{case.rust_item}` names no outcome")
            if case.test not in self.tests:
                problems.append(f"matrix test `{case.test}` for `{case.rust_item}` does not exist")
            elif self.uses is not None and not self.calls_member(case):
                problems.append(f"matrix test `{case.test}` never calls `{case.python_member}` (the row for `{case.rust_item}`)")
        for pair in sorted(self.bound - pairs):
            problems.append(f"bound operation `{pair[0]}` -> `{pair[1]}` has no matrix row")
        return problems


def test_every_bound_operation_has_a_matrix_row_and_a_real_test() -> None:
    assert ApiMatrix.installed().problems() == []


def test_removing_a_row_or_a_test_fails_the_matrix() -> None:
    cases = ApiMatrix.read_cases()
    removed = [case for case in cases if not (case.rust_item == "Session::run" and case.python_member == "Session.run")]
    broken = ApiMatrix(removed, ApiMatrix.bound_pairs(), ApiMatrix.advertised_tests())
    assert any("Session.run" in problem and "no matrix row" in problem for problem in broken.problems())

    tests = ApiMatrix.advertised_tests() - {"test_a_drive_and_a_set_at_at_zero_mix_before_the_analysis"}
    missing_test = ApiMatrix(cases, ApiMatrix.bound_pairs(), tests)
    assert any("test_a_drive_and_a_set_at_at_zero_mix_before_the_analysis" in problem and "does not exist" in problem for problem in missing_test.problems())


def test_a_stale_row_and_an_uncovered_bound_operation_fail() -> None:
    cases = ApiMatrix.read_cases()
    stale = cases + [ApiCase("Session::removed", "Session.removed", "test_a_drive_and_a_set_at_at_zero_mix_before_the_analysis", "gone")]
    assert any("stale matrix row" in problem for problem in ApiMatrix(stale, ApiMatrix.bound_pairs(), ApiMatrix.advertised_tests()).problems())

    extra = ApiMatrix.bound_pairs() | {("Session::future_operation", "Session.future")}
    uncovered = ApiMatrix(cases, extra, ApiMatrix.advertised_tests())
    assert any("Session::future_operation" in problem and "no matrix row" in problem for problem in uncovered.problems())


def test_a_row_whose_test_does_not_call_the_member_fails_the_matrix() -> None:
    cases = ApiMatrix.read_cases()
    wrong = [ApiCase("Session::run", "Session.run", "test_the_facade_reports_the_workspace_version", "wrong test")]
    matrix = ApiMatrix(cases + wrong, ApiMatrix.bound_pairs(), ApiMatrix.advertised_tests(), ApiMatrix.names_used())
    assert any("never calls `Session.run`" in problem for problem in matrix.problems())


def test_the_matrix_uses_the_surface_keys_and_registers_the_seven_twins() -> None:
    matrix = ApiMatrix.installed()
    assert matrix.problems() == []
    assert {(case.rust_item, case.python_member) for case in matrix.cases} <= matrix.bound
    assert any(case.test == "test_a_twin_matches_the_rust_host_values" for case in matrix.cases)
    assert any(case.test == "test_built_reports_the_compiled_source" for case in matrix.cases)


def test_the_matrix_runs_from_the_installed_package() -> None:
    assert native.__file__.endswith((".so", ".pyd"))
    assert Path(piperine.__file__).name == "__init__.py"
    assert Path(piperine.__file__).parent.name == "piperine"
