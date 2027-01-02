"""A number given to an ``Option<f64>`` param is ``Some(number)`` and ``None`` is ``none``.

The doors of a Python host: the ``params`` keyword, ``set`` before a run and on a live one, and
the values of a sweep's axis, and the centre a Monte Carlo run draws around. A source of ``dc.unwrap_or(1.0)`` volts shows what the param holds.
"""

from __future__ import annotations

from pathlib import Path

import pytest

import piperine

from conftest import write_project

SOURCE = """
pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
pub module Source(p: Electrical, n: Electrical) { dc: Option<f64>; }
analog for Source { v(p, n) +> dc.unwrap_or(1.0); }
module Top() {
    signal a: Electrical;
    let v1 = Source(a, gnd);
    let r1 = Resistor(a, gnd) { r: 1k };
}
digital for Top {
    on settle() { require("solved", true); }
}
"""

RUNS = """
[run.main]
analysis = "op"
top = "Top"
print = ["a"]

[run.live]
analysis = "transient"
top = "Top"
stop = 1e-6
max_step = 5e-8
print_step = 1e-7
print = ["a"]
"""


def opened(tmp_path: Path) -> piperine.Project:
    """The project of the option fixture."""
    return piperine.Project.open(write_project(tmp_path, "options", RUNS, {"src/lib.msl": SOURCE}))


def volts(table: piperine.Table) -> float:
    """The potential of ``a`` in an operating point table."""
    return dict(zip(table["signal"].tolist(), table["value"].tolist()))["Top.a"]


@pytest.mark.parametrize(("value", "wanted"), [(2.5, 2.5), (3, 3.0), (None, 1.0), ("Some(2.5)", 2.5)])
def test_a_param_and_a_set_take_the_value_of_the_option(tmp_path: Path, value: object, wanted: float) -> None:
    project = opened(tmp_path)
    keyword = project.session("main", params={"v1.dc": value}).run()
    assert volts(keyword) == pytest.approx(wanted, abs=1e-9)
    session = project.session("main")
    session.set("v1.dc", value)
    assert volts(session.run()) == pytest.approx(wanted, abs=1e-9)


def test_a_set_of_a_live_run_takes_a_number_and_none(tmp_path: Path) -> None:
    session = opened(tmp_path).session("live")
    session.set("v1.dc", 2.0, 5e-7)
    session.set("v1.dc", None, 8e-7)
    table = session.run()
    at = dict(zip([round(time / 1e-7) for time in table["time"].tolist()], table["Top.a"].tolist()))
    assert at[2] == pytest.approx(1.0, abs=1e-9)
    assert at[7] == pytest.approx(2.0, abs=1e-9)
    assert at[10] == pytest.approx(1.0, abs=1e-9)


def test_a_sweep_takes_numbers_and_none(tmp_path: Path) -> None:
    table = opened(tmp_path).sweep("main", axes=[piperine.Axis.values("v1.dc", [None, 2.0, 3])])
    measured = [value for signal, value in zip(table["signal"].tolist(), table["value"].tolist()) if signal == "Top.a"]
    assert measured == pytest.approx([1.0, 2.0, 3.0], abs=1e-9)


def test_a_draw_is_centred_on_the_value_of_the_option(tmp_path: Path) -> None:
    project = opened(tmp_path)
    vary = {"v1.dc": piperine.normal(sigma=0.0)}
    report = project.monte_carlo("main", draws=2, seed=1, vary=vary, params={"v1.dc": 2.0})
    assert [draw.values for draw in report.draws] == [{"Top.v1.dc": 2.0}] * 2
    with pytest.raises(piperine.Failure, match="has no value to draw around"):
        project.monte_carlo("main", draws=2, seed=1, vary=vary)
