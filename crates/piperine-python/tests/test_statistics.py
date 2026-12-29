"""``Outcome.statistics``: how a transient's steps were spent (Rust ``RunOutcome::statistics``).

The counts are the Rust host's: ``None`` before the run and for any analysis but a transient.
"""

from __future__ import annotations

import dataclasses
from pathlib import Path

import piperine


def test_statistics_are_none_before_the_run_and_after_an_operating_point(repository: Path) -> None:
    """A transient's counts do not exist before it runs; an operating point never has them."""
    project = piperine.Project.open(repository / "examples" / "rc")
    with project.session("step") as session:
        assert session.outcome.statistics is None
    with project.session("op") as session:
        session.run()
        assert session.outcome.statistics is None


def test_a_transient_reports_its_steps_and_their_causes(repository: Path) -> None:
    """The RC step takes at least the five printed intervals; a rejection is truncation or Newton."""
    with piperine.Project.open(repository / "examples" / "rc").session("step") as session:
        session.run()
        outcome = session.outcome
    assert isinstance(outcome, piperine.Outcome)
    assert outcome.noise is None and len(outcome.fourier) == 0
    statistics = outcome.statistics
    assert isinstance(statistics, piperine.TransientStatistics)
    assert statistics.steps.accepted >= 5
    assert statistics.analog.steps_accepted == statistics.steps.accepted
    assert statistics.analog.newton_iterations >= statistics.analog.steps_accepted
    assert statistics.analog.steps_rejected == statistics.analog.rejected_truncation + statistics.analog.rejected_newton
    for counts in (statistics.steps, statistics.analog):
        assert all(isinstance(value, int) and value >= 0 for value in dataclasses.asdict(counts).values())
