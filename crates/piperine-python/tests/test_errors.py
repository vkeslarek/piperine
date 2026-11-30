"""Every Rust ``Failure`` variant arrives as its typed Python exception.

The native mapping is exercised through ``piperine._piperine._FailureMap``; the exception classes
and the report text are the facade's. The report fixture is the byte-for-byte output of
``piperine check`` for the one-error project, so ``str(error)`` is held to the CLI's own report.
"""

from __future__ import annotations

from pathlib import Path

import pytest

import piperine
from piperine import _piperine


CASES = [
    ("PackageError", "package", "E0170"),
    ("DiagnosticsError", "typeck", "E0180"),
    ("RequestError", "request", "P0010"),
    ("NoRunError", "request", None),
    ("HostError", "host", "P0011"),
    ("BackendError", "backend", None),
    ("SolverError", "solver", None),
    ("IoError", "io", None),
]


def description(
    exception: str,
    stage: str,
    code: str | None,
    *,
    message: str | None = None,
    report: str | None = None,
    diagnostics: list[dict[str, object]] | None = None,
) -> dict[str, object]:
    message = message if message is not None else f"the {stage} failure"
    report = report if report is not None else f"error: {message}\n"
    return {
        "exception": exception,
        "stage": stage,
        "message": message,
        "report": report,
        "code": code,
        "diagnostics": diagnostics or [],
    }


@pytest.mark.parametrize(("exception", "stage", "code"), CASES)
def test_every_failure_variant_has_its_exception(exception: str, stage: str, code: str | None) -> None:
    mapped = _piperine._FailureMap.map(description(exception, stage, code))
    expected = getattr(piperine, exception)
    assert isinstance(mapped, expected)
    assert isinstance(mapped, piperine.Failure)
    assert mapped.stage == stage
    assert mapped.code == code
    assert mapped.message == f"the {stage} failure"
    assert str(mapped) == f"error: the {stage} failure\n"


def test_the_cli_report_is_the_exception_text() -> None:
    # The same single failure `piperine check` reports for `type_error`; `str(error)` is that
    # uncoloured report, not a second rendering.
    report = (Path(__file__).parent / "fixtures" / "type_error.report").read_text()
    mapped = _piperine._FailureMap.map(
        description("DiagnosticsError", "typeck", "E0180", message="typeck failed with 1 diagnostic(s)", report=report)
    )
    assert str(mapped) == report
    assert mapped.report == report


def test_codes_and_diagnostic_order_survive() -> None:
    diagnostics = [
        {"code": "E0170", "message": "first", "file": "Piperine.toml", "line": 2, "column": 1, "excerpt": "name = 1"},
        {"code": "E0171", "message": "second", "file": "Piperine.toml", "line": 3, "column": 4, "excerpt": "version = 1"},
    ]
    mapped = _piperine._FailureMap.map(description("PackageError", "package", None, diagnostics=diagnostics))
    assert mapped.code is None, "more than one diagnostic leaves no single code"
    assert [diagnostic.code for diagnostic in mapped.diagnostics] == ["E0170", "E0171"]
    assert [diagnostic.message for diagnostic in mapped.diagnostics] == ["first", "second"]
    assert mapped.diagnostics[0].file == "Piperine.toml"
    assert mapped.diagnostics[1].line == 3 and mapped.diagnostics[1].column == 4


def test_a_failure_list_keeps_its_order_and_individual_codes() -> None:
    failures = _piperine._FailureMap.map_all(
        [
            description("HostError", "host", "P0011", message="no top"),
            description("RequestError", "request", "P0010", message="bad key"),
            description("BackendError", "backend", None, message="no compiler"),
        ]
    )
    assert [type(error).__name__ for error in failures] == ["HostError", "RequestError", "BackendError"]
    assert [error.code for error in failures] == ["P0011", "P0010", None]
    assert [str(error) for error in failures] == ["error: no top\n", "error: bad key\n", "error: no compiler\n"]


def test_a_real_backend_failure_uses_the_host_mapping() -> None:
    mapped = _piperine._FailureMap.backend("the compiled backend needs `rustc`")
    assert isinstance(mapped, piperine.BackendError)
    assert mapped.stage == "backend"
    assert mapped.message == "the compiled backend needs `rustc`"
    assert mapped.code is None
    assert str(mapped) == "error: the compiled backend needs `rustc`\n"


def test_the_library_prints_nothing(capsys: pytest.CaptureFixture[str]) -> None:
    _piperine._FailureMap.map(description("RequestError", "request", "P0010"))
    captured = capsys.readouterr()
    assert captured.out == ""
    assert captured.err == ""
