"""``fast=True`` or ``fast=<seconds>`` and ``Outcome.fast`` (Rust ``RunOutcome::fast``)."""

from __future__ import annotations

from pathlib import Path

import pytest

import piperine

DESIGN = """module Clock(out q: Bit = false) { high: f64 = 100n; }
digital for Clock { on q.changed() { q <- !q after if q { high } else { 50u - high }; } }
module Drive(in d: Bit, y: Electrical) { let ramp = transition(if d { 5.0 } else { 0.0 }, 0.0, 1n, 1n); }
analog for Drive { i(y) +> (v(y) - ramp) / 50.0; }
module Top() { signal o: Electrical; signal q: Bit; let c = Clock(q); let d = Drive(q, o); }
"""


def test_a_fast_run_says_its_step_and_warns_of_the_pulses_shorter_than_it(tmp_path: Path) -> None:
    bench = tmp_path / "pulse.msl"
    bench.write_text(DESIGN)
    keywords = {"top": "Top", "analysis": "transient", "stop": 500e-6, "print": ["o"]}
    with piperine.Session(bench, fast=True, **keywords) as session:
        with pytest.warns(UserWarning, match="shorter than the fast step, first at .* on Top.o"):
            table = session.run()
        report = session.outcome.fast
    assert table.fast_step == 500e-9
    assert report is not None and report.step == 500e-9 and report.pulses >= 9
    assert report.warning is not None and report.first_pulse is not None and report.first_pulse[1] == "Top.o"
    assert 0 < report.untested_steps <= report.steps and 0 < report.untested_time <= 1 and report.raised_bounds == 0
    assert report.close_points > 0 and report.closest == pytest.approx(1e-9, rel=1e-3)  # the ramp of an edge
    with piperine.Session(bench, fast=1e-9, **keywords) as session:
        session.run()
        assert session.outcome.fast is not None
        assert (session.outcome.fast.step, session.outcome.fast.pulses, session.outcome.fast.warning) == (1e-9, 0, None)
    with piperine.Session(bench, **keywords) as session:
        session.run()
        assert session.outcome.fast is None


def test_a_session_and_a_batch_warn_once(tmp_path: Path, recwarn: pytest.WarningsRecorder) -> None:
    (tmp_path / "src").mkdir()
    (tmp_path / "src" / "lib.msl").write_text(DESIGN.replace("module Top", "pub module Top"))
    run = 'analysis = "transient"\nstop = 200e-6\nprint = ["o"]\n'
    manifest = f'[package]\nname = "pulsed"\nversion = "0.1.0"\n\n[run.quick]\n{run}fast_step = 1e-6\n\n[run.slow]\n{run}fast = false\n'
    (tmp_path / "Piperine.toml").write_text(manifest)
    project = piperine.Project.open(tmp_path)
    with project.session("slow", fast=1e-6) as session:  # the keyword goes over the table's `fast = false`
        session.run_until(stop=120e-6)
        session.run()
    assert [str(told.message) for told in recwarn] == ["2 pulses shorter than the fast step, first at 5.000000e-5 on Top.o"]
    recwarn.clear()
    table = project.sweep("quick", axes=[piperine.Axis.values("c.high", [10e-6, 100e-9])])
    assert table.fast_step == 1e-6
    assert [str(told.message).split(":")[0] for told in recwarn] == ["1 point shows pulses shorter than the fast step; point 1"]
    with project.session("quick", fast=False) as session:  # and over its fast step
        session.run()
        assert session.outcome.fast is None
