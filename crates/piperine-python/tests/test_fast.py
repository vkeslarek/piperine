"""``fast=True`` or ``fast=<seconds>`` and ``Outcome.fast`` (Rust ``RunOutcome::fast``)."""

from __future__ import annotations

from pathlib import Path

import pytest

import piperine

DESIGN = """module Clock(out q: Bit = false) {}
digital for Clock { on q.changed() { q <- !q after if q { 100n } else { 49900n }; } }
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
    with piperine.Session(bench, fast=1e-9, **keywords) as session:
        session.run()
        assert session.outcome.fast is not None
        assert (session.outcome.fast.step, session.outcome.fast.pulses, session.outcome.fast.warning) == (1e-9, 0, None)
    with piperine.Session(bench, **keywords) as session:
        session.run()
        assert session.outcome.fast is None
