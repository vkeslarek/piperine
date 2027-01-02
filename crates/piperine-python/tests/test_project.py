"""Opening and checking a package or a lone file.

A package opens at its directory and lists its runs in manifest order; a lone ``.msl`` file
opens as a bench of the package found upward, with no run table. ``check`` raises the mapped
failure for one fault and a Python ``ExceptionGroup`` for several, and never prints.
"""

from __future__ import annotations

from pathlib import Path

import pytest

import piperine

from conftest import write_project


def test_a_package_opens_and_lists_its_runs_in_manifest_order(repository: Path) -> None:
    project = piperine.Project.open(repository / "examples" / "rc")
    assert project.name == "rc"
    assert project.directory == (repository / "examples" / "rc").resolve()
    assert project.runs == ["op", "step"]


def test_a_lone_file_opens_with_no_run_table(repository: Path) -> None:
    project = piperine.Project.open(repository / "examples" / "rc" / "benches" / "step.msl")
    assert project.name == "step"
    assert project.runs == []


def test_a_file_under_the_package_src_is_refused(repository: Path) -> None:
    with pytest.raises(piperine.HostError) as raised:
        piperine.Project.open(repository / "examples" / "rc" / "src" / "lib.msl")
    assert raised.value.code == "P0010"
    assert "not a bench" in str(raised.value)


def test_a_passing_check_reports_what_it_covered(repository: Path) -> None:
    checked = piperine.Project.open(repository / "examples" / "rc").check()
    assert isinstance(checked, piperine.Checked)
    assert checked.package == "rc"
    assert checked.runs == 2
    assert checked.crates >= 1
    assert checked.typed is True
    assert checked.warnings == ()


def test_the_project_of_a_check_runs_the_design_the_check_read(tmp_path: Path) -> None:
    source = "module Top() { signal a: Electrical; }\n"
    package = write_project(tmp_path, "kept", '[run.main]\nanalysis = "op"\n', {"src/lib.msl": source})
    project = piperine.Project.open(package)
    checked = project.check()
    (package / "src" / "lib.msl").write_text("module Top(")
    assert checked.project.session("main") is not None
    with pytest.raises(piperine.DiagnosticsError):
        project.session("main")


def test_one_check_failure_raises_its_mapped_exception(repository: Path) -> None:
    project = piperine.Project.open(repository / "crates" / "piperine-cli" / "tests" / "projects" / "type_error")
    with pytest.raises(piperine.DiagnosticsError) as raised:
        project.check()
    assert raised.value.code == "E0180"
    assert raised.value.stage == "typeck"
    assert "E0180" in str(raised.value)


def test_several_check_failures_are_one_exception_group(tmp_path: Path) -> None:
    """Book claim host~a05cecec: a check that finds faults gives all of them."""
    package = write_project(
        tmp_path,
        "two_faults",
        '[run.main]\nanalysis = "op"\nfoo = 1\nbar = 2\n',
        {"src/lib.msl": "module Top() {}\n"},
    )
    with pytest.raises(ExceptionGroup) as raised:
        piperine.Project.open(package).check()
    failures = raised.value.exceptions
    assert [type(error) for error in failures] == [piperine.RequestError, piperine.RequestError]
    assert [error.code for error in failures] == ["P0010", "P0010"]
    assert [error.stage for error in failures] == ["request", "request"]
    assert [("`foo`" in error.message, "`bar`" in error.message) for error in failures] == [(True, False), (False, True)]


def test_a_check_prints_nothing(repository: Path, capsys: pytest.CaptureFixture[str]) -> None:
    piperine.Project.open(repository / "examples" / "rc").check()
    captured = capsys.readouterr()
    assert captured.out == ""
    assert captured.err == ""
