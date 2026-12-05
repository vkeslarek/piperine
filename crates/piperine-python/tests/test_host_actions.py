"""The host actions Rust already has: drive, drive_pattern, set_at, set_text, subscribe.

Each action calls the current Rust session method and keeps its validation, event order and
refusal; a refused action changes nothing. Sources and source_at are covered with the node
sources. ``force``, ``release``, waits, reads at an instant and ``run_until`` do not exist.
"""

from __future__ import annotations

from pathlib import Path

import pytest

import piperine

from conftest import write_project

ACTION_SOURCE = """
pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
module Counter(in clk: Bit, in level: Bit<u8>, out count: Bit<u8> = 0) {}
digital for Counter {
    on clk.rise() {
        count <- count + 1;
        emit("edge", t: now(), count: count, level: level);
        emit("tick", n: count);
    }
}
module Top(in clk: Bit = false, in level: Bit<u8> = 0, out count: Bit<u8>) {
    signal a: Electrical;
    signal armed: Bit = false;
    let v1 = Vsource(a, gnd) { dc: 1.0 };
    let r1 = Resistor(a, gnd) { r: 1k };
    let ctr = Counter(clk, level, count);
}
"""

ACTION_RUN = """
[run.main]
analysis = "transient"
top = "Top"
stop = 2e-6
max_step = 1e-7
print = ["clk"]
"""

PATTERN_SOURCE = """
module Top(in a: Bit<Logic<4>> = logic("0000"), in byte: Bit<u8> = 0) {
    signal q: Bit<Logic<4>>;
    q = a;
}
"""

PATTERN_RUN = """
[run.main]
analysis = "op"
top = "Top"
print = ["a", "q"]
"""

TEXT_SOURCE = """
module Top() {
    pat: Logic<4> = logic("10xz");
    signal held: Bit<Logic<4>>;
    held = pat;
}
"""

TEXT_RUN = """
[run.main]
analysis = "op"
top = "Top"
print = ["held"]
"""


def signal_value(table: piperine.Table, signal: str) -> object:
    """The value row named ``signal`` of an operating point table."""
    return dict(zip(table["signal"].tolist(), table["value"].tolist()))[signal]


def action_session(tmp_path: Path, run: str = ACTION_RUN, source: str = ACTION_SOURCE) -> piperine.Session:
    """A session of the action fixture."""
    package = write_project(tmp_path, "actions", run, {"src/lib.msl": source})
    return piperine.Project.open(package).session("main")


def test_a_drive_and_a_set_at_at_zero_mix_before_the_analysis(tmp_path: Path) -> None:
    run = ACTION_RUN.replace('analysis = "transient"', 'analysis = "op"').replace("stop = 2e-6\n", "").replace("max_step = 1e-7\n", "").replace('print = ["clk"]', 'print = ["clk", "level", "a"]')
    session = action_session(tmp_path, run)
    session.drive("clk", True, 0.0)
    session.drive("Top.level", 5, 0.0)
    session.set_at("v1.dc", 2.0, 0.0)
    table = session.run()
    assert signal_value(table, "Top.clk") is True
    assert signal_value(table, "Top.level") == 5
    assert signal_value(table, "Top.a") == pytest.approx(2.0, abs=1e-9)


def test_a_later_drive_fires_the_reaction_at_its_time(tmp_path: Path) -> None:
    session = action_session(tmp_path)
    session.drive("clk", False, 0.0)
    session.drive("level", 7, 0.0)
    session.drive("clk", True, 1e-6)
    session.run()
    edges = [record for record in session.records if record.stream == "edge"]
    assert len(edges) == 1
    edge = edges[0]
    assert edge.time == pytest.approx(1e-6, abs=1e-12)
    assert edge.field("level") == 7
    assert edge.field("count") == 0, "the record reads `count` before its non-blocking assignment"


def test_a_timed_set_applies_after_the_step_to_its_time(tmp_path: Path) -> None:
    run = ACTION_RUN.replace("stop = 2e-6", "stop = 1e-6").replace("max_step = 1e-7", "max_step = 1e-7\nprint_step = 5e-7").replace('print = ["clk"]', 'print = ["a"]')
    session = action_session(tmp_path, run)
    session.set_at("v1.dc", 2.0, 5e-7)
    table = session.run()
    assert table["time"].tolist() == pytest.approx([0.0, 5e-7, 1e-6], abs=1e-15)
    assert table["Top.a"].tolist()[0:2] == pytest.approx([1.0, 1.0], abs=1e-9)
    assert table["Top.a"].tolist()[2] == pytest.approx(2.0, abs=1e-6)


def test_drive_pattern_drives_a_four_state_port(tmp_path: Path) -> None:
    package = write_project(tmp_path, "pattern", PATTERN_RUN, {"src/lib.msl": PATTERN_SOURCE})
    session = piperine.Project.open(package).session("main")
    session.drive_pattern("a", "10xz", 0.0)
    table = session.run()
    assert signal_value(table, "Top.a") == "10xz"
    assert signal_value(table, "Top.q") == "10xz"

    session = piperine.Project.open(package).session("main")
    with pytest.raises(piperine.HostError) as raised:
        session.drive_pattern("a", "10xq", 0.0)
    assert raised.value.code == "E0702"
    with pytest.raises(piperine.HostError) as raised:
        session.drive_pattern("a", "10x", 0.0)
    assert raised.value.code == "E0702"
    with pytest.raises(piperine.HostError) as raised:
        session.drive_pattern("byte", "1010", 0.0)
    assert raised.value.code == "E0802"
    with pytest.raises(piperine.HostError) as raised:
        session.drive_pattern("q", "1010", 0.0)
    assert raised.value.code == "E0804"
    with pytest.raises(piperine.HostError) as raised:
        session.drive_pattern("nothing", "1010", 0.0)
    assert raised.value.code == "E0801"
    assert signal_value(session.run(), "Top.a") == "0000", "every refused pattern changed nothing"


def test_set_text_writes_a_logic_param(tmp_path: Path) -> None:
    package = write_project(tmp_path, "text", TEXT_RUN, {"src/lib.msl": TEXT_SOURCE})
    session = piperine.Project.open(package).session("main")
    session.set_text("Top.pat", "01zx")
    assert signal_value(session.run(), "Top.held") == "01zx"

    session = piperine.Project.open(package).session("main")
    with pytest.raises(piperine.HostError) as raised:
        session.set_text("Top.pat", "01zq")
    assert raised.value.code == "E0702"
    with pytest.raises(piperine.HostError) as raised:
        session.set_text("Top.nowhere", "01zx")
    assert raised.value.code == "E0801"
    assert signal_value(session.run(), "Top.held") == "10xz", "the refused writes changed nothing"


def test_every_drive_and_set_refusal_is_the_rust_code(tmp_path: Path) -> None:
    session = action_session(tmp_path)
    for port in ["count", "Top.a", "armed"]:
        with pytest.raises(piperine.HostError) as raised:
            session.drive(port, True, 0.0)
        assert raised.value.code == "E0804", port
    with pytest.raises(piperine.HostError) as raised:
        session.drive("nothing", True, 0.0)
    assert raised.value.code == "E0801"
    for port, value in [("clk", 1.0), ("clk", 1), ("level", 300), ("level", True)]:
        with pytest.raises(piperine.HostError) as raised:
            session.drive(port, value, 0.0)
        assert raised.value.code == "E0802", (port, value)
    with pytest.raises(piperine.HostError) as raised:
        session.drive("clk", True, -1e-9)
    assert raised.value.code == "E0806"
    with pytest.raises(piperine.HostError) as raised:
        session.drive("clk", True, 5e-6)
    assert raised.value.code == "E0806" and "stop" in raised.value.message
    with pytest.raises(piperine.HostError) as raised:
        session.set_at("r1.nothing", 1.0, 0.0)
    assert raised.value.code == "E0801"
    with pytest.raises(piperine.HostError) as raised:
        session.set_at("r1.r", -1.0, 5e-7)
    assert raised.value.code == "E0802"
    with pytest.raises(piperine.HostError) as raised:
        session.set_at("v1.dc", 2.0, -1e-9)
    assert raised.value.code == "E0806"
    with pytest.raises(piperine.HostError) as raised:
        session.set_at("v1.dc", 2.0, 5e-6)
    assert raised.value.code == "E0806" and "stop" in raised.value.message
    session.drive("clk", False, 0.0)
    session.drive("level", 7, 0.0)
    session.drive("clk", True, 1e-6)
    session.run()
    streams = [record.stream for record in session.records]
    assert streams == ["edge", "tick"], "one rise after the refusals: the refused actions scheduled nothing"
    edge = session.records[0]
    assert (edge.field("count"), edge.field("level")) == (0, 7)  # reads see the past: `count` is updated after the emit
    assert edge.field("t") == pytest.approx(1e-6, abs=1e-12)
    assert session.records[1].field("n") == 0


def test_subscribe_narrows_the_streams(tmp_path: Path) -> None:
    def clocked(session: piperine.Session) -> None:
        session.drive("clk", False, 0.0)
        session.drive("level", 1, 0.0)
        session.drive("clk", True, 1e-6)

    package = write_project(tmp_path, "actions", ACTION_RUN, {"src/lib.msl": ACTION_SOURCE})

    def opened() -> piperine.Session:
        return piperine.Project.open(package).session("main")

    all_streams = opened()
    clocked(all_streams)
    all_streams.run()
    assert sorted(record.stream for record in all_streams.records) == ["edge", "tick"]

    narrowed = opened()
    clocked(narrowed)
    narrowed.subscribe(["tick"])
    narrowed.run()
    assert [record.stream for record in narrowed.records] == ["tick"]

    refused = opened()
    with pytest.raises(piperine.HostError) as raised:
        refused.subscribe(["nothing"])
    assert raised.value.code == "E0801"
    refused.run()
    after = opened()
    after.run()
    with pytest.raises(piperine.HostError) as raised:
        after.subscribe(["tick"])
    assert raised.value.code == "E0805"


def test_force_release_waits_read_and_run_until_are_absent() -> None:
    absent = ["force", "release", "wait", "wait_until", "read", "probe", "read_at", "run_until"]
    for name in absent:
        assert not hasattr(piperine.Session, name), f"Session.{name} is a host-iii capability"
        assert not hasattr(piperine._piperine._Session, name), f"_Session.{name} is a host-iii capability"
