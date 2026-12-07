"""Node sources: DC, an AC stimulus, piecewise-linear corners and their refusals.

A top's node port has no driver inside the design, so the host gives it a ``NodeSource``: the
DC value, an optional AC magnitude and phase, and the corners of a piecewise-linear waveform.
A run that starts with an undriven node port is ``E0810``; there is no implicit voltage source.
"""

from __future__ import annotations

from pathlib import Path

import pytest

import piperine

from conftest import write_project

SOURCE = """
pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Top(a: Electrical, in en: Bit = false) { let r1 = Resistor(a, gnd) { r: 1k }; }
"""

OP_RUN = """
[run.main]
analysis = "op"
top = "Top"
print = ["a"]
"""

TRANSIENT_RUN = """
[run.main]
analysis = "transient"
top = "Top"
stop = 8e-6
max_step = 3e-7
print_step = 1e-6
print = ["a"]
"""

AC_RUN = """
[run.main]
analysis = "ac"
top = "Top"
from = 1e3
to = 1e5
points = 2
print = ["a"]
"""


def signal_value(table: piperine.Table, signal: str) -> object:
    """The value row named ``signal`` of an operating point table."""
    return dict(zip(table["signal"].tolist(), table["value"].tolist()))[signal]


def waveform_at(corners: list[tuple[float, float]], time: float) -> float:
    """The piecewise-linear value at ``time``, held before the first and after the last corner."""
    first, last = corners[0], corners[-1]
    if time <= first[0]:
        return first[1]
    for (time0, value0), (time1, value1) in zip(corners, corners[1:]):
        if time <= time1:
            return value0 + (value1 - value0) * (time - time0) / (time1 - time0)
    return last[1]


def test_a_dc_source_sets_the_operating_point(tmp_path: Path) -> None:
    package = write_project(tmp_path, "dc_source", OP_RUN, {"src/lib.msl": SOURCE})
    session = piperine.Project.open(package).session("main")
    source = piperine.NodeSource(1.5)
    assert (source.dc, source.ac, source.corners) == (1.5, None, ())
    session.source("a", source)
    assert signal_value(session.run(), "Top.a") == pytest.approx(1.5, abs=1e-9)

    session = piperine.Project.open(package).session("main")
    session.source("Top.a", piperine.NodeSource(1.5))
    session.source("a", piperine.NodeSource(-2.0))
    assert signal_value(session.run(), "Top.a") == pytest.approx(-2.0, abs=1e-9), "a later call replaces the earlier one"


def test_an_ac_source_sets_the_stimulus(tmp_path: Path) -> None:
    package = write_project(tmp_path, "ac_source", AC_RUN, {"src/lib.msl": SOURCE})
    session = piperine.Project.open(package).session("main")
    source = piperine.NodeSource(0.0).with_ac(1.0, 0.0)
    assert source.ac == (1.0, 0.0)
    session.source("a", source)
    table = session.run()
    assert table.columns == ("freq", "mag(Top.a)", "phase(Top.a)")
    assert table["freq"].tolist() == [1e3, 1e5]
    assert table["mag(Top.a)"].tolist() == pytest.approx([1.0, 1.0], abs=1e-9)
    assert table["phase(Top.a)"].tolist() == pytest.approx([0.0, 0.0], abs=1e-9)


def test_a_pwl_source_lands_on_every_corner(tmp_path: Path) -> None:
    corners = [(0.0, 0.0), (2e-6, 1.0), (5e-6, 1.0), (6e-6, 0.25)]
    package = write_project(tmp_path, "pwl_source", TRANSIENT_RUN, {"src/lib.msl": SOURCE})
    session = piperine.Project.open(package).session("main")
    source = piperine.NodeSource(0.0).with_corners(corners)
    assert source.corners == tuple(corners)
    session.source("a", source)
    table = session.run()
    assert table.columns == ("time", "Top.a")
    assert len(table) >= 9
    for time, value in zip(table["time"].tolist(), table["Top.a"].tolist()):
        assert value == pytest.approx(waveform_at(corners, time), abs=1e-6), f"v(a) at {time:e} s"
    for time, wanted in corners:
        row = next(index for index, found in enumerate(table["time"].tolist()) if abs(found - time) < 1e-12)
        assert table["Top.a"][row] == pytest.approx(wanted, abs=1e-6), f"the corner at {time:e} s"


def test_a_timed_source_change_is_a_jump(tmp_path: Path) -> None:
    jump = 2e-6
    run = TRANSIENT_RUN.replace("stop = 8e-6", "stop = 4e-6").replace("max_step = 3e-7", "max_step = 1e-8").replace("print_step = 1e-6", "print_step = 1e-8")
    package = write_project(tmp_path, "jump_source", run, {"src/lib.msl": SOURCE})
    session = piperine.Project.open(package).session("main")
    session.source("a", piperine.NodeSource(1.0))
    session.source_at("a", 3.0, jump)
    table = session.run()
    before = [(time, value) for time, value in zip(table["time"].tolist(), table["Top.a"].tolist()) if time < jump - 1e-9]
    after = [(time, value) for time, value in zip(table["time"].tolist(), table["Top.a"].tolist()) if time > jump + 1e-9]
    assert len(before) > 100 and len(after) > 100
    assert all(value == pytest.approx(1.0, abs=1e-6) for _, value in before)
    assert all(value == pytest.approx(3.0, abs=1e-6) for _, value in after)


def test_an_undriven_node_port_is_e0810_and_there_is_no_implicit_source(tmp_path: Path) -> None:
    package = write_project(tmp_path, "missing_source", OP_RUN, {"src/lib.msl": SOURCE})
    session = piperine.Project.open(package).session("main")
    with pytest.raises(piperine.HostError) as raised:
        session.run()
    assert raised.value.code == "E0810"
    assert "`a`" in raised.value.message
    session.source("a", piperine.NodeSource(1.0))
    assert signal_value(session.run(), "Top.a") == pytest.approx(1.0, abs=1e-9), "the refusal consumed nothing"

    transient = write_project(tmp_path, "timed_without_source", TRANSIENT_RUN, {"src/lib.msl": SOURCE})
    session = piperine.Project.open(transient).session("main")
    session.source_at("a", 2.0, 1e-6)
    with pytest.raises(piperine.HostError) as raised:
        session.run()
    assert raised.value.code == "E0810", "source_at alone is no source"


def test_source_refusals_leave_the_session_as_it_was(tmp_path: Path) -> None:
    package = write_project(tmp_path, "refused_source", OP_RUN, {"src/lib.msl": SOURCE})
    session = piperine.Project.open(package).session("main")
    with pytest.raises(piperine.HostError) as raised:
        session.source("nowhere", piperine.NodeSource(1.0))
    assert raised.value.code == "E0801"
    with pytest.raises(piperine.HostError) as raised:
        session.source("en", piperine.NodeSource(1.0))
    assert raised.value.code == "E0804"
    with pytest.raises(piperine.HostError) as raised:
        session.source("a", piperine.NodeSource(float("inf")))
    assert raised.value.code == "E0802"
    backwards = piperine.NodeSource(0.0).with_corners([(1e-6, 0.0), (1e-6, 1.0)])
    with pytest.raises(piperine.HostError) as raised:
        session.source("a", backwards)
    assert raised.value.code == "E0802"
    corners = piperine.NodeSource(0.0).with_corners([(0.0, 0.0), (1e-6, 1.0)])
    with pytest.raises(piperine.HostError) as raised:
        session.source("a", corners)
    assert raised.value.code == "P0010", "corners need a transient to land on"
    with pytest.raises(piperine.HostError) as raised:
        session.source_at("a", 3.0, -1.0)
    assert raised.value.code == "E0806"
    with pytest.raises(piperine.HostError) as raised:
        session.run()
    assert raised.value.code == "E0810", "every refusal left the port undriven"
