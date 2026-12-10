"""Selecting a run and opening a session.

A package selects its named run, or its sole run when no name is given; zero or several runs
without a name, and an unknown name, raise ``NoRunError`` naming the runs. A lone file has no run
table, so it needs an ``analysis``. Every keyword is a request override validated before a run:
an unknown key or a bad value is ``RequestError`` with ``P0010``. The backend keyword, the
environment, the run table and the default are read in that order.
"""

from __future__ import annotations

from pathlib import Path

import pytest

import piperine

from conftest import write_project

SOURCE = """pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
module Top() {
    signal x: Electrical;
    let v1 = Vsource(x, gnd);
}
"""


def test_a_named_run_is_selected(repository: Path) -> None:
    project = piperine.Project.open(repository / "examples" / "rc")
    session = project.session("step")
    assert isinstance(session, piperine.Session)
    assert session.top == "Step"
    assert session.backend == "rust"
    table = session.run()
    assert table.columns[0] == "time", "the `step` run is the transient"
    assert table.row_count == 6, "stop 5 us printed every 1 us"
    assert project.session("op").run().columns != table.columns, "the `op` run is another analysis"


def test_the_sole_run_is_selected_without_a_name(tmp_path: Path) -> None:
    package = write_project(tmp_path, "sole", '[run.op]\nanalysis = "op"\n', {"src/lib.msl": SOURCE})
    session = piperine.Project.open(package).session()
    assert session.top == "Top"


def test_no_name_with_several_runs_is_no_run_error(repository: Path) -> None:
    project = piperine.Project.open(repository / "examples" / "rc")
    with pytest.raises(piperine.NoRunError) as raised:
        project.session()
    assert "op" in raised.value.message and "step" in raised.value.message
    assert raised.value.code is None


def test_an_unknown_run_name_is_no_run_error(repository: Path) -> None:
    project = piperine.Project.open(repository / "examples" / "rc")
    with pytest.raises(piperine.NoRunError) as raised:
        project.session("missing")
    assert "missing" in raised.value.message
    assert "op" in raised.value.message and "step" in raised.value.message


def test_a_lone_file_needs_an_analysis(repository: Path) -> None:
    bench = repository / "examples" / "rc" / "benches" / "step.msl"
    with pytest.raises(piperine.RequestError) as raised:
        piperine.Session(bench)
    assert raised.value.code == "P0010"
    assert "analysis" in raised.value.message
    session = piperine.Session(bench, analysis="op")
    assert session.top == "Step"


def test_session_path_is_the_project_session_alias(repository: Path) -> None:
    project = piperine.Project.open(repository / "examples" / "rc")
    alias = piperine.Session(repository / "examples" / "rc", run="step")
    direct = project.session("step")
    assert (alias.top, alias.backend) == (direct.top, direct.backend)
    alias_table, direct_table = alias.run(), direct.run()
    assert alias_table.columns == direct_table.columns and alias_table.columns[0] == "time"
    assert alias_table.row_count == direct_table.row_count == 6
    assert piperine.Session(repository / "examples" / "rc", run="op").run().columns != alias_table.columns


def test_an_unknown_keyword_is_request_error_p0010(repository: Path) -> None:
    project = piperine.Project.open(repository / "examples" / "rc")
    with pytest.raises(piperine.RequestError) as raised:
        project.session("op", bogus=1)
    assert raised.value.code == "P0010"
    assert "bogus" in raised.value.message


def test_a_bad_keyword_value_is_request_error_p0010(repository: Path) -> None:
    project = piperine.Project.open(repository / "examples" / "rc")
    with pytest.raises(piperine.RequestError) as raised:
        project.session("step", stop="not a number")
    assert raised.value.code == "P0010"
    assert "stop" in raised.value.message


def test_time_resolution_is_the_resolution_alias(repository: Path) -> None:
    project = piperine.Project.open(repository / "examples" / "rc")
    aliased = project.session("step", time_resolution=1e-7).run()
    named = project.session("step", resolution=1e-7).run()
    default = project.session("step").run()
    assert aliased.columns == named.columns
    for column in named.columns:
        assert aliased[column].tolist() == named[column].tolist(), column
    assert any(aliased[column].tolist() != default[column].tolist() for column in default.columns), "the value is the resolution, not dropped"
    with pytest.raises(piperine.RequestError) as raised:
        project.session("step", resolution=1e-6, time_resolution=1e-7)
    assert raised.value.code == "P0010"
    assert "time_resolution" in raised.value.message and "resolution" in raised.value.message


def test_a_table_file_and_a_record_file_are_written_as_the_run_goes(repository: Path, tmp_path: Path) -> None:
    """The two host keywords name files the run writes as it goes: the table as CSV and the records as JSON Lines.

    A run that wrote its rows returns a table with its columns and no row; the file holds them, header first.
    """
    project = piperine.Project.open(repository / "examples" / "rc")
    expected = project.session("step").run()
    table_file, record_file = tmp_path / "step.csv", tmp_path / "step.jsonl"
    table = project.session("step", table_file=table_file, record_file=record_file).run()
    assert table.columns == expected.columns
    assert table.row_count == 0, "the rows went to the file"
    lines = table_file.read_text().splitlines()
    assert tuple(lines[0].split(",")) == expected.columns
    assert len(lines) - 1 == expected.row_count
    assert record_file.exists()


def test_the_backend_keyword_then_environment_then_key_then_rust(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    keyed = write_project(tmp_path, "keyed", '[run.op]\nanalysis = "op"\nbackend = "interp"\n', {"src/lib.msl": SOURCE})
    project = piperine.Project.open(keyed)
    assert project.session().backend == "interp"
    monkeypatch.setenv("PIPERINE_BACKEND", "rust")
    assert project.session().backend == "rust"
    assert project.session(backend="interp").backend == "interp"
    plain = write_project(tmp_path, "plain", '[run.op]\nanalysis = "op"\n', {"src/lib.msl": SOURCE})
    monkeypatch.delenv("PIPERINE_BACKEND")
    assert piperine.Project.open(plain).session().backend == "rust"


def test_a_bad_backend_keyword_and_a_bad_environment_value_are_p0010(repository: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    project = piperine.Project.open(repository / "examples" / "rc")
    with pytest.raises(piperine.RequestError) as raised:
        project.session("op", backend="other")
    assert raised.value.code == "P0010"
    assert "other" in raised.value.message
    monkeypatch.setenv("PIPERINE_BACKEND", "other")
    with pytest.raises(piperine.HostError) as raised:
        project.session("op")
    assert raised.value.code == "P0010"
    assert "other" in raised.value.message
