"""Responsive native calls: the GIL is released, one operation is in flight, and close refuses.

A native build or run waits with the GIL released, so a second Python thread executes. The Rust
session owns its worker; a second call on the same session while one is in flight is refused with
``HostError``, and a closed session is refused. No user Python callback enters the solver, and no
cancellation is promised: that remains with ``host-iii``.
"""

from __future__ import annotations

import sys
import threading
import time
from pathlib import Path

import pytest

import piperine

from conftest import write_project

SOURCE = """
pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
pub module Capacitor(p: Electrical, n: Electrical) { c: f64 where c > 0.0; }
analog for Capacitor { i(p, n) +> ddt(c * v(p, n)); }
module Top() {
    signal a: Electrical;
    signal b: Electrical;
    let v1 = Vsource(a, gnd);
    let r1 = Resistor(a, b) { r: 1k };
    let c1 = Capacitor(b, gnd) { c: 1n };
}
"""

SLOW_RUN = """
[run.main]
analysis = "transient"
top = "Top"
stop = 100e-6
max_step = 1e-9
print = ["b"]
"""


def slow_session(tmp_path: Path) -> piperine.Session:
    """A session whose transient takes many steps, so another thread has time to run."""
    package = write_project(tmp_path, "slow", SLOW_RUN, {"src/lib.msl": SOURCE})
    return piperine.Project.open(package).session("main")


def test_other_python_threads_run_while_a_native_run_works(tmp_path: Path) -> None:
    session = slow_session(tmp_path)
    switch_interval = sys.getswitchinterval()
    ticks = {"count": 0}
    started = threading.Event()
    stop = threading.Event()

    def work() -> None:
        started.set()
        while not stop.is_set():
            ticks["count"] += 1
            time.sleep(0.001)

    thread = threading.Thread(target=work)
    sys.setswitchinterval(1.0)
    try:
        thread.start()
        assert started.wait(timeout=5)
        time.sleep(0.01)  # let the worker enter its sleep with the GIL released
        before = ticks["count"]
        table = session.run()
        after = ticks["count"]
    finally:
        stop.set()
        thread.join(timeout=10)
        sys.setswitchinterval(switch_interval)
    assert len(table) == 100001
    assert after > before, "the other Python thread ran while the native run held the GIL released"


def test_a_second_in_flight_operation_is_refused(tmp_path: Path) -> None:
    session = slow_session(tmp_path)
    started = threading.Event()
    outcome: list[object] = []

    def first() -> None:
        started.set()
        try:
            outcome.append(session.run())
        except BaseException as error:
            outcome.append(error)

    thread = threading.Thread(target=first)
    thread.start()
    assert started.wait(timeout=5)
    busy: piperine.HostError | None = None
    for _ in range(400):
        try:
            session.metadata()
        except piperine.HostError as error:
            busy = error
            break
        time.sleep(0.005)
    thread.join(timeout=60)
    assert not thread.is_alive()
    assert busy is not None, "the second call was never refused while the first was in flight"
    assert busy.code is None
    assert "in flight" in busy.message
    assert len(outcome) == 1 and isinstance(outcome[0], piperine.Table)


def test_a_closed_session_is_refused(tmp_path: Path) -> None:
    session = slow_session(tmp_path)
    session.close()
    assert session.closed
    session.close()
    with pytest.raises(piperine.HostError) as raised:
        session.run()
    assert raised.value.code is None
    assert "closed" in raised.value.message
    with pytest.raises(piperine.HostError) as raised:
        session.metadata()
    assert raised.value.code is None


def test_no_user_callback_or_cancellation_is_exposed() -> None:
    for name in ("callback", "on_record", "record_sink", "cancel", "interrupt", "run_until"):
        assert not hasattr(piperine.Session, name), f"Session.{name} would be a user callback or a cancellation promise"
        assert not hasattr(piperine._piperine._Session, name), f"_Session.{name} would be a user callback or a cancellation promise"
