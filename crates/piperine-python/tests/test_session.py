"""Selecting a run and opening a session.

A package selects its named run, or its sole run when no name is given; zero or several runs
without a name, and an unknown name, raise ``NoRunError`` naming the runs. A lone file has no run
table, so it needs an ``analysis``. Every keyword is a request override validated before a run:
an unknown key or a bad value is ``RequestError`` with ``P0010``; ``backend`` is no key.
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
    table = session.run()
    assert table.columns[0] == "time", "the `step` run is the transient"
    assert table.row_count == 6, "stop 5 us printed every 1 us"
    assert project.session("op").run().columns != table.columns, "the `op` run is another analysis"


def test_a_compiled_design_opens_two_sessions(repository: Path) -> None:
    design = piperine.Project.open(repository / "examples" / "rc").compile("step")
    assert isinstance(design, piperine.CompiledDesign)
    assert design.top == "Step"
    assert design.built.kind in ("compiled", "cached")
    first, second = (design.session().run() for _ in range(2))
    assert first.columns == second.columns
    assert first.row_count == second.row_count == 6
    for name in first.columns:
        assert list(first[name]) == list(second[name]), name
    # the keywords of a session go over the request of the build: three rows to 2 us
    assert design.session(stop=2e-6).run().row_count == 3
    with pytest.raises(piperine.Failure) as refused:
        design.session(top="Other")
    assert refused.value.code == "P0010"
    assert "`top`" in str(refused.value)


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
    assert alias.top == direct.top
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


def test_the_backend_keyword_is_an_unknown_keyword(repository: Path) -> None:
    """The host has one way to run: `backend` is no key, for a path and for a project, before anything is read."""
    project = piperine.Project.open(repository / "examples" / "rc")
    with pytest.raises(piperine.RequestError) as on_project:
        project.session("op", backend="rust")
    assert on_project.value.code == "P0010" and "backend" in on_project.value.message
    with pytest.raises(piperine.RequestError) as on_path:
        piperine.Session(repository / "examples" / "rc", run="op", backend="rust")
    assert on_path.value.code == "P0010" and "backend" in on_path.value.message


def test_a_bad_keyword_value_is_request_error_p0010(repository: Path) -> None:
    project = piperine.Project.open(repository / "examples" / "rc")
    with pytest.raises(piperine.RequestError) as raised:
        project.session("step", stop="not a number")
    assert raised.value.code == "P0010"
    assert "stop" in raised.value.message


@pytest.mark.parametrize("key", ["reltol", "abstol", "vntol", "trtol", "resolution", "temp", "stop", "max_step", "print_step"])
def test_an_infinite_option_is_request_error_p0010(repository: Path, key: str) -> None:
    """Part VIII §23.1: an option that is a number greater than 0 is finite too; the refusal names the key."""
    project = piperine.Project.open(repository / "examples" / "rc")
    with pytest.raises(piperine.RequestError) as raised:
        project.session("step", **{key: float("inf")})
    assert raised.value.code == "P0010" and f"`{key}`" in raised.value.message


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




LIVE_DEFAULTS = """module R(a: Electrical) { r: f64 = 2.0; g: f64 = 1.0 / r; }
analog for R { i(a, gnd) +> v(a, gnd) * g; }
module Watch(a: Electrical) { level: f64 = 0.5; twice: f64 = 2.0 * level; }
digital for Watch { on settle() { require("follows", twice == 2.0 * level); } }
module Top() {
    k: f64 = 4.0;
    signal x: Electrical;
    let u = R(x) { r: k };
    let w = Watch(x);
}
analog for Top { i(x, gnd) +> -1.0; }
"""


PARTS_OF_A_DEFAULT = """struct P { a: f64, b: f64 }
module R(a: Electrical) { r: f64 = 2.0; p: P = P { a: r, b: 2.0 * r }; g: f64 = p.a + 10.0 * p.b; }
analog for R { i(a, gnd) +> v(a, gnd) * g; }
module Top() { signal x: Electrical; let u = R(x); }
analog for Top { i(x, gnd) +> -1.0; }
"""


def test_a_default_follows_the_params_it_reads(tmp_path: Path) -> None:
    file = tmp_path / "live.msl"
    file.write_text(LIVE_DEFAULTS)
    asked = {"analysis": "op", "top": "Top", "print": ["x"]}
    project = piperine.Project.open(file)

    def opened(*writes: tuple[str, float]) -> tuple[list[float], dict[str, object]]:
        """The output of a new session after ``writes``, and what its metadata lists for each param."""
        session = project.session(**asked)
        for path, value in writes:
            session.set(path, value)
        params = {param.path: (param.value, param.origin, param.structure) for param in session.metadata().params}
        return list(session.run()["value"]), params

    assert opened()[0] == [pytest.approx(4.0)]
    volts, params = opened(("k", 8.0))
    assert volts == [pytest.approx(8.0)]
    assert params["Top.u.g"] == (0.125, "default", "free")
    # a value the host gives is kept when what the default reads moves
    volts, params = opened(("u.g", 0.5), ("k", 100.0))
    assert volts == [pytest.approx(2.0)]
    assert params["Top.u.g"] == (0.5, "host", "free")
    swept = project.sweep(axes=[piperine.Axis.linear("Top.k", 2.0, 6.0, 2.0)], **asked)
    assert list(swept["value"]) == [pytest.approx(value) for value in (2.0, 4.0, 6.0)]
    levels = {"Top.w.level": piperine.uniform(lo=1.0, hi=4.0)}
    report = project.monte_carlo(draws=3, seed=3, vary=levels, **asked)
    assert [draw.requires for draw in report.draws] == [{"follows": True}] * 3
    # a part given with the param its default reads is that part alone, in either order: `p.b` follows `r = 5.5`
    parts = tmp_path / "parts.msl"
    parts.write_text(PARTS_OF_A_DEFAULT)
    for writes in ([("Top.u.r", 5.5), ("Top.u.p.a", 7.0)], [("Top.u.p.a", 7.0), ("Top.u.r", 5.5)]):
        session = piperine.Project.open(parts).session(**asked)
        for path, value in writes:
            session.set(path, value)
        assert list(session.run()["value"]) == [pytest.approx(1.0 / 117.0)], writes
