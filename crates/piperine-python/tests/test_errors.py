"""Every Rust ``Failure`` variant arrives as its typed Python exception, from a real failing operation.

Each case runs the operation that fails in the Rust host (a missing manifest key, an unknown run, a
refused keyword, a missing compiler, a solver budget, a write to a missing directory) and holds the
exception class, stage, code and text. The report fixture is the byte-for-byte output of
``piperine check`` for the one-error project, so ``str(error)`` is held to the CLI's own report.
"""

from __future__ import annotations

from pathlib import Path

import pytest

import piperine

from conftest import write_project


def package_failure(tmp_path: Path) -> piperine.Failure:
    """A manifest with no package name: the Rust package error E0171."""
    (tmp_path / "pkg").mkdir()
    (tmp_path / "pkg" / "Piperine.toml").write_text('[package]\nversion = "0.1.0"\n')
    with pytest.raises(piperine.Failure) as caught:
        piperine.Project.open(tmp_path / "pkg")
    return caught.value


def type_failure(repository: Path) -> piperine.Failure:
    """The CLI's one-error project: a type error found by the checker."""
    project = piperine.Project.open(repository / "crates" / "piperine-cli" / "tests" / "projects" / "type_error")
    with pytest.raises(piperine.Failure) as caught:
        project.check()
    return caught.value


def request_failure(repository: Path) -> piperine.Failure:
    """An unknown request key: `P0010`."""
    with pytest.raises(piperine.Failure) as caught:
        piperine.Project.open(repository / "examples" / "rc").session("step", bogus=1)
    return caught.value


def no_run_failure(repository: Path) -> piperine.Failure:
    """A run name the manifest does not hold."""
    with pytest.raises(piperine.Failure) as caught:
        piperine.Project.open(repository / "examples" / "rc").session("nope")
    return caught.value


def host_failure(tmp_path: Path) -> piperine.Failure:
    """Two modules without ports and no `top`: `P0011`."""
    (tmp_path / "lone").mkdir()
    lone = tmp_path / "lone" / "m.msl"
    lone.write_text("module A() { signal a: Electrical; }\nmodule B() { signal b: Electrical; }\n")
    with pytest.raises(piperine.Failure) as caught:
        piperine.Project.open(lone).session(None, analysis="op")
    return caught.value


def backend_failure(repository: Path, monkeypatch: pytest.MonkeyPatch) -> piperine.Failure:
    """A compiler that does not exist."""
    with monkeypatch.context() as patch:
        patch.setenv("PIPERINE_RUSTC", "/no/such/rustc")
        with pytest.raises(piperine.Failure) as caught:
            piperine.Project.open(repository / "examples" / "rc").session("step")
    return caught.value


def solver_failure(repository: Path) -> piperine.Failure:
    """A transient whose step budget is two attempts."""
    with piperine.Project.open(repository / "examples" / "rc").session("step", max_steps=2) as session:
        with pytest.raises(piperine.Failure) as caught:
            session.run()
    return caught.value


def io_failure(repository: Path) -> piperine.Failure:
    """A CSV written under a directory that does not exist."""
    with piperine.Project.open(repository / "examples" / "rc").session("step") as session:
        table = session.run()
    with pytest.raises(piperine.Failure) as caught:
        table.to_csv("/no/such/directory/step.csv")
    return caught.value


def test_every_failure_variant_has_its_exception(repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    cases = [
        (package_failure(tmp_path), piperine.PackageError, "package", "E0171"),
        (type_failure(repository), piperine.DiagnosticsError, "typeck", "E0180"),
        (request_failure(repository), piperine.RequestError, "host", "P0010"),
        (no_run_failure(repository), piperine.NoRunError, "request", None),
        (host_failure(tmp_path), piperine.HostError, "host", "P0011"),
        (backend_failure(repository, monkeypatch), piperine.BackendError, "backend", None),
        (solver_failure(repository), piperine.SolverError, "solver", None),
        (io_failure(repository), piperine.IoError, "io", None),
    ]
    for error, expected, stage, code in cases:
        assert type(error) is expected, (expected, error)
        assert isinstance(error, piperine.Failure)
        assert error.stage == stage, (expected, error.stage)
        assert error.code == code, (expected, error.code)
        assert str(error) == error.report, (expected, str(error))


def test_a_cancelled_run_raises_cancelled_error(repository: Path) -> None:
    token = piperine.CancelToken()
    assert not token.cancelled
    with piperine.Project.open(repository / "examples" / "rc").session("step", cancel=token) as session:
        token.cancel()
        with pytest.raises(piperine.CancelledError) as caught:
            session.run()
    assert token.cancelled
    assert (caught.value.stage, caught.value.code) == ("cancelled", None)
    assert str(caught.value) == "error: the run was cancelled\n"
    with pytest.raises(piperine.RequestError) as refused:
        piperine.Project.open(repository / "examples" / "rc").session("step", cancel=True)
    assert "CancelToken" in str(refused.value)


def test_the_batch_failures_are_typed_failures() -> None:
    # the mapping of each variant is held by the unit tests of `failure.rs`; here the classes are failures that keep their code
    structure = piperine.StructureError("the design for sections = 3 did not build", report="report\n", stage="elaborate", code="E0317")
    infeasible = piperine.InfeasibleError("no candidate meets every constraint", report="report\n", stage="optimize")
    for error, code in ((structure, "E0317"), (infeasible, None)):
        assert isinstance(error, piperine.Failure)
        assert (error.code, str(error)) == (code, "report\n")


def test_the_cli_report_is_the_exception_text(repository: Path) -> None:
    # The same single failure `piperine check` reports for `type_error`; `str(error)` is that
    # uncoloured report, not a second rendering.
    report = (Path(__file__).parent / "fixtures" / "type_error.report").read_text()
    error = type_failure(repository)
    assert str(error) == report
    assert error.report == report


def test_the_library_prints_nothing(repository: Path, capsys: pytest.CaptureFixture[str]) -> None:
    request_failure(repository)
    captured = capsys.readouterr()
    assert captured.out == ""
    assert captured.err == ""


def test_a_diagnostics_error_carries_the_structured_diagnostics_in_order(repository: Path, tmp_path: Path) -> None:
    """PYH-06.1, PYH-06.2: the code, place and excerpt of every diagnostic, in source order."""
    single = type_failure(repository).diagnostics
    assert [(each.code, each.file, each.line, each.column, each.excerpt) for each in single] == [("E0180", "lib.msl", 2, 18, "    flag: bool = 1.5;")]
    package = write_project(
        tmp_path,
        "two_type_errors",
        '[run.main]\nanalysis = "op"\n',
        {"src/lib.msl": "module Top() {\n    flag: bool = 1.5;\n    other: bool = 2.5;\n}\n"},
    )
    with pytest.raises(piperine.DiagnosticsError) as caught:
        piperine.Project.open(package).check()
    found = caught.value.diagnostics
    assert [(each.code, each.file, each.line, each.column, each.excerpt) for each in found] == [
        ("E0180", "lib.msl", 2, 18, "    flag: bool = 1.5;"),
        ("E0180", "lib.msl", 3, 19, "    other: bool = 2.5;"),
    ]
    assert caught.value.code == "E0180", "of several diagnostics the code is the first one's"
