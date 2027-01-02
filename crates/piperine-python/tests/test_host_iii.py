"""A session in pieces: waits, force and release, reads, continuation, an analysis at the last instant, sinks and interrupts.

The calls, their values and their codes are the Rust host's (HIII-18). Analog values are held to closed forms under the
relative and absolute tolerances of ``ToleranceContract::TRAN_VOLTAGE`` (1e-3 and 1e-6); discrete values are exact.
"""

from __future__ import annotations

import _thread
import math
import threading
from collections.abc import Callable
from pathlib import Path

import pytest

import piperine

from conftest import write_project
from test_host_actions import action_session

RC_SOURCE = """
pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
pub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c > 0.0; }
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }
module Top() {
    signal a: Electrical;
    signal r#out: Electrical = 0.0;
    let v1 = Vsource(a, gnd);
    let r1 = Resistor(a, r#out) { r: 1k };
    let c1 = Capacitor(r#out, gnd) { c: 1u };
}
"""

RC_RUN = """
[run.main]
analysis = "transient"
top = "Top"
stop = 3e-3
max_step = 1e-5
print = ["out"]
"""

FILTER_SOURCE = """
pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
pub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c > 0.0; }
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }
module Top(a: Electrical) {
    signal r#out: Electrical = 0.0;
    let r1 = Resistor(a, r#out) { r: 1k };
    let c1 = Capacitor(r#out, gnd) { c: 1u };
}
"""

#: The time constant of both circuits, in seconds.
TAU = 1e-3


def voltage(value: float) -> object:
    """``value`` within ``ToleranceContract::TRAN_VOLTAGE``."""
    return pytest.approx(value, rel=1e-3, abs=1e-6)


def rc_session(tmp_path: Path, **keywords: object) -> piperine.Session:
    """A session of the RC step, 1 kOhm and 1 uF from 1 V."""
    package = write_project(tmp_path, "rc_pieces", RC_RUN, {"src/lib.msl": RC_SOURCE})
    return piperine.Project.open(package).session("main", **keywords)


def clocked(tmp_path: Path) -> piperine.Session:
    """The counter of the action fixture with rising edges of ``clk`` at 100 ns and 300 ns."""
    session = action_session(tmp_path)
    session.drive("clk", False)
    for time, level in [(1e-7, True), (2e-7, False), (3e-7, True), (4e-7, False)]:
        session.drive("clk", level, time)
    return session


class Watch:
    """A sink that keeps what it sees."""

    def __init__(self) -> None:
        self.rows: list[tuple[object, ...]] = []
        self.records: list[piperine.Record] = []
        self.steps: list[piperine.Progress] = []

    def row(self, values: tuple[object, ...]) -> None:
        self.rows.append(values)

    def record(self, record: piperine.Record) -> None:
        self.records.append(record)

    def progress(self, progress: piperine.Progress) -> None:
        self.steps.append(progress)


def test_a_crossing_stops_where_the_rust_host_stops(tmp_path: Path) -> None:
    session = rc_session(tmp_path)
    assert session.state == piperine.SessionState("ready", None)
    stop = session.run_until(piperine.Wait.cross("v(out)", 0.5, "rising"))
    assert (stop.reason, stop.index, stop.record) == ("wait", 0, None)
    # the closed form is tau ln 2; the tolerance of 0.5 V over the slope there, 500 V/s, is about 1 us
    assert stop.at.time == pytest.approx(TAU * math.log(2.0), abs=1.002e-6)
    assert stop.at.microstep >= 0
    assert session.state == piperine.SessionState("suspended", stop.at)
    assert session.read("out") == voltage(0.5)


def test_every_wait_of_a_discrete_run_fires_where_its_carrier_does(tmp_path: Path) -> None:
    session = clocked(tmp_path)
    first = session.run_until([piperine.Wait.fall("clk"), piperine.Wait.rise("clk")])
    assert (first.reason, first.index, first.at.time) == ("wait", 1, pytest.approx(1e-7, abs=1e-12))
    fallen = session.run_until(piperine.Wait.fall("clk"))
    assert fallen.at.time == pytest.approx(2e-7, abs=1e-12)
    second = session.run_until(piperine.Wait.equals("count", 2))
    assert second.at.time == pytest.approx(3e-7, abs=1e-12)
    changed = session.run_until(piperine.Wait.change("clk"))
    assert changed.at.time == pytest.approx(4e-7, abs=1e-12)
    timed = session.run_until(piperine.Wait.time(1e-6))
    assert (timed.reason, timed.at.time) == ("wait", pytest.approx(1e-6, abs=1e-12))
    assert session.run_until(stop=1.5e-6).reason == "stop"

    other = clocked(tmp_path / "records")
    heard = other.run_until(piperine.Wait.record("edge"))
    assert heard.reason == "wait" and heard.record is not None
    assert heard.record.stream == "edge"
    assert heard.at.time == pytest.approx(1e-7, abs=1e-12)


def test_force_release_and_read(tmp_path: Path) -> None:
    session = clocked(tmp_path)
    session.run_until(stop=5e-7)
    assert session.read("count") == 2
    session.force("count", 40)
    session.run_until(stop=6e-7)
    assert session.read("count") == 40
    session.release("count")
    session.run_until(stop=7e-7)
    assert session.read("count") == 2, "a release gives the carrier what its drives last gave"
    kinds = [record.field("kind") for record in session.records if record.stream == "sim"]
    assert kinds == ["force", "release"]
    with pytest.raises(piperine.HostError) as raised:
        session.release("count")
    assert raised.value.code == "P0010"


def test_a_forced_node_holds_its_voltage_and_lets_go(tmp_path: Path) -> None:
    session = rc_session(tmp_path)
    session.forceable("out")
    session.force("out", 0.0, 1e-3)
    session.release("out", 2e-3)
    table = session.run()
    for time, value in zip(table["time"].tolist(), table["Top.out"].tolist()):
        if 1.05e-3 < time < 2e-3 - 1e-9:
            assert value == pytest.approx(0.0, abs=1e-6), f"forced at {time:e} s"
        elif time > 2.05e-3:
            assert value == voltage(1.0 - math.exp(-(time - 2e-3) / TAU)), f"released, at {time:e} s"


def test_continue_and_analyze_here(tmp_path: Path) -> None:
    package = write_project(tmp_path, "filter", RC_RUN, {"src/lib.msl": FILTER_SOURCE})
    session = piperine.Project.open(package).session("main")
    session.source("a", piperine.NodeSource(1.0).with_ac(1.0, 0.0))
    with pytest.raises(piperine.HostError) as raised:
        session.continue_to(4e-3)
    assert raised.value.code == "P0012"
    session.run()
    assert session.state.kind == "finished"
    assert session.state.at is not None and session.state.at.time == pytest.approx(3e-3, abs=1e-12)
    session.continue_to(4e-3)
    table = session.run()
    assert table["time"][-1] == pytest.approx(4e-3, abs=1e-12)
    assert table["Top.out"][-1] == voltage(1.0 - math.exp(-4e-3 / TAU))
    assert len(session.table()) == len(table)
    corner = 1.0 / (2.0 * math.pi * TAU)
    before = session.records
    response = session.analyze_here("ac", ["out"], points=2, **{"from": corner, "to": 10.0 * corner})
    assert response.columns == ("freq", "mag(Top.out)", "phase(Top.out)")
    assert response.records == [] and session.records == before, "the run's records are the run's"
    assert response["mag(Top.out)"][0] == pytest.approx(1.0 / math.sqrt(2.0), rel=1e-3)
    assert session.table()["time"][-1] == pytest.approx(4e-3, abs=1e-12), "the transient stays as it was"
    with pytest.raises(piperine.RequestError) as refused:
        session.analyze_here("op", reltol=1e-6)
    assert refused.value.code == "P0010" and "reltol" in refused.value.message


def test_a_sink_sees_the_rows_records_and_progress_of_the_run(tmp_path: Path) -> None:
    session = rc_session(tmp_path)
    watch = Watch()
    table = session.run(watch)
    assert [row[0] for row in watch.rows] == table["time"].tolist()
    assert [row[1] for row in watch.rows] == table["Top.out"].tolist()
    steps = [progress.steps for progress in watch.steps]
    assert steps == sorted(steps) and len(steps) > 100
    assert all(progress.stop == pytest.approx(3e-3, abs=1e-12) for progress in watch.steps)
    assert watch.steps[-1].at.time == pytest.approx(3e-3, abs=1e-12)

    counter = clocked(tmp_path / "records")
    seen = Watch()
    counter.run_until(stop=5e-7, sink=seen)
    assert seen.records == counter.records and seen.records
    with pytest.raises(TypeError):
        counter.run_until(stop=6e-7, sink=object())


def test_an_interrupt_leaves_a_run_that_goes_on(tmp_path: Path) -> None:
    token = piperine.CancelToken()
    session = rc_session(tmp_path, cancel=token)

    class Interrupting:
        calls = 0

        def progress(self, progress: piperine.Progress) -> None:
            self.calls += 1
            if self.calls == 20:
                _thread.interrupt_main()

    with pytest.raises(KeyboardInterrupt):
        session.run_until(sink=Interrupting())
    assert session.state.kind == "suspended"
    assert not token.cancelled, "an interrupt never touches the caller's token"
    assert session.run_until().reason == "stop"
    assert session.table()["Top.out"][-1] == voltage(1.0 - math.exp(-3e-3 / TAU))


def test_a_sink_is_handed_every_row_of_every_analysis(tmp_path: Path) -> None:
    # LF-L8: the columns and rows of an analysis without a transient, and of a transient interrupted and gone on with
    session = rc_session(tmp_path)

    class Rows:
        def __init__(self) -> None:
            self.names: list[tuple[str, ...]] = []
            self.rows: list[tuple[object, ...]] = []
            self.interrupted = False

        def columns(self, names: tuple[str, ...]) -> None:
            self.names.append(names)

        def row(self, values: tuple[object, ...]) -> None:
            self.rows.append(values)

        def progress(self, progress: piperine.Progress) -> None:
            if progress.steps >= 20 and not self.interrupted:
                self.interrupted = True
                _thread.interrupt_main()

    whole = Rows()
    with pytest.raises(KeyboardInterrupt):
        session.run_until(sink=whole)
    assert session.state.kind == "suspended"
    assert len(session.table()) == len(whole.rows), "the table of the suspended session is what the sink was handed"
    session.run(sink=whole)
    table = session.table()
    assert len(whole.rows) == len(table)
    assert [row[0] for row in whole.rows] == list(table["time"])
    assert set(whole.names) == {tuple(table.columns)}

    swept = Rows()
    swept.interrupted = True
    run = '[run.main]\nanalysis = "ac"\ntop = "Top"\nfrom = 10.0\nto = 1000.0\npoints = 3\nprint = ["out"]\n'
    package = write_project(tmp_path, "rc_swept", run, {"src/lib.msl": RC_SOURCE})
    analysis = piperine.Project.open(package).session("main")
    ac = analysis.run(sink=swept)
    assert swept.names == [tuple(ac.columns)]
    assert [row[0] for row in swept.rows] == list(ac[ac.columns[0]]) and len(ac) > 0


def test_a_cancel_is_a_stop_the_run_goes_on_from_after_a_reset(tmp_path: Path) -> None:
    token = piperine.CancelToken()
    session = rc_session(tmp_path, cancel=token)
    token.cancel()
    assert session.run_until().reason == "cancelled"
    assert session.state.kind == "ready", "no solve began: the session is as if never run"
    assert len(session.table()) == 0
    token.reset()
    assert not token.cancelled
    assert session.run_until().reason == "stop"
    assert session.state.kind == "finished"


class Raising:
    """A sink that calls ``act`` at its step ``at`` and then raises."""

    def __init__(self, act: Callable[[], None], at: int = 20) -> None:
        self.act = act
        self.at = at
        self.calls = 0

    def progress(self, progress: piperine.Progress) -> None:
        self.calls += 1
        if self.calls == self.at:
            self.act()
            raise ValueError("the sink's own")


def test_a_sink_exception_loses_no_cancel_of_the_token(tmp_path: Path) -> None:
    token = piperine.CancelToken()
    session = rc_session(tmp_path, cancel=token)
    with pytest.raises(ValueError, match="the sink's own"):
        session.run_until(sink=Raising(token.cancel))
    assert token.cancelled, "the caller's cancel stays the caller's"
    assert session.run_until().reason == "cancelled"
    token.reset()
    assert session.run_until().reason == "stop"
    assert session.table()["Top.out"][-1] == voltage(1.0 - math.exp(-3e-3 / TAU))


def test_a_sink_exception_stops_its_session_alone(tmp_path: Path) -> None:
    token = piperine.CancelToken()
    stopped = rc_session(tmp_path / "stopped", cancel=token)
    other = rc_session(tmp_path / "other", cancel=token)
    seen: list[bool] = []
    reasons: list[str] = []

    class Looking:
        def progress(self, progress: piperine.Progress) -> None:
            seen.append(token.cancelled)

    worker = threading.Thread(target=lambda: reasons.append(other.run_until(sink=Looking()).reason))
    worker.start()
    # each piece ends in an exception while the other session runs, until one of the two is at its end
    while worker.is_alive() and stopped.state.kind != "finished":
        try:
            stopped.run_until(sink=Raising(lambda: None, at=2))
        except ValueError:
            assert not token.cancelled
    worker.join()
    assert reasons == ["stop"], "the other session ran to its stop"
    assert seen and not any(seen), "no interrupt is ever seen on the shared token"


def test_a_sink_exception_on_another_thread_leaves_a_run_that_goes_on(tmp_path: Path) -> None:
    session = rc_session(tmp_path)
    raised: list[BaseException] = []

    def run() -> None:
        try:
            session.run_until(sink=Raising(lambda: None))
        except ValueError as error:
            raised.append(error)

    worker = threading.Thread(target=run)
    worker.start()
    worker.join()
    assert [str(error) for error in raised] == ["the sink's own"]
    assert session.state.kind == "suspended"
    assert session.run_until().reason == "stop"
    assert session.table()["Top.out"][-1] == voltage(1.0 - math.exp(-3e-3 / TAU))


def test_a_sink_that_calls_the_session_is_refused(tmp_path: Path) -> None:
    session = rc_session(tmp_path)

    class Reentrant:
        def progress(self, progress: piperine.Progress) -> None:
            session.read("out")

    with pytest.raises(piperine.HostError) as raised:
        session.run_until(sink=Reentrant())
    assert "sink must not call the session" in raised.value.message
    assert session.run_until().reason == "stop", "the exception left a run that goes on"


def test_the_times_an_action_names() -> None:
    assert (repr(piperine.START), repr(piperine.NOW)) == ("START", "NOW")
    assert piperine.Wait.time(1.0) == piperine.Wait.time(1)


def test_a_cancelled_operating_point_leaves_a_session_that_runs(tmp_path: Path) -> None:
    token = piperine.CancelToken()
    package = write_project(tmp_path, "rc_point", '[run.main]\nanalysis = "op"\ntop = "Top"\nprint = ["out"]\n', {"src/lib.msl": RC_SOURCE})
    session = piperine.Project.open(package).session("main", cancel=token)
    token.cancel()
    with pytest.raises(piperine.CancelledError):
        session.run()
    token.reset()
    assert len(session.run()) > 0
