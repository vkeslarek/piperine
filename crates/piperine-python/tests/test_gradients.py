"""The gradients of a session: ``session.outcome.gradients`` holds numbers, or a ``piperine.NoGradient`` with its code.

The designs are those of the gradient package, whose headers derive the expected numbers. The relative bound is that of
``ToleranceContract::GRADIENT``, 1e-4 with no absolute part.
"""

from __future__ import annotations

from pathlib import Path

import pytest

import piperine


class Bench:
    """Opens the runs of the gradient package."""

    @staticmethod
    def open(repository: Path, run: str, **overrides: object) -> piperine.Session:
        """A session of the run ``run`` with the keyword overrides."""
        return piperine.Project.open(repository / "tests" / "e2e" / "gradients").session(run, **overrides)


def test_the_outcome_holds_numbers_and_no_gradient(repository: Path) -> None:
    # v(mid) = dc r2 / (r1 + r2), so d/dr1 = -dc r2 / (r1 + r2)^2 = -3000 / 4000^2 = -1.875e-4
    slope = pytest.approx(-1.875e-4, rel=1e-4, abs=0.0)
    param = "GradientDivider.r1.r"
    divider = Bench.open(repository, "divider", gradients=[param])
    table = divider.run()
    gradients = divider.outcome.gradients
    assert isinstance(gradients, piperine.Gradients)
    assert len(gradients) == len(gradients.entries) == 1
    (entry,) = gradients
    assert isinstance(entry, piperine.Gradient)
    assert (entry.stream, entry.instance, entry.field, entry.param) == ("ratio", "GradientDivider", "value", param)
    assert entry.time == 0.0
    assert entry.value == slope
    (column,) = gradients.signal_columns
    assert table[column][0] == slope

    # the parabola passes its threshold by 100 uV: sqrt(eps / a) = 1 us is within ttol = 2 us, so the crossing grazes
    grazing = Bench.open(
        repository,
        "parabola",
        gradients=["GradientParabola.vth"],
        params={"GradientParabola.vth": 0.9999, "GradientParabola.ttol": 2e-6},
    )
    grazing.run()
    # the record of the crossing, and at 90 us that of the carrier it writes
    missing, seen = grazing.outcome.gradients
    assert (missing.stream, missing.field) == ("edge", "t")
    assert (seen.stream, seen.field, seen.value) == ("seen", "value", missing.value)
    assert isinstance(missing.value, piperine.NoGradient)
    assert missing.value.code == "E0807"
    assert "E0807" in missing.value.message
    assert missing.value.cross
    # t* = t0 - sqrt(eps / a) = 49 us, located within ttol
    assert missing.value.time == pytest.approx(49e-6, abs=2e-6)
    assert missing.value.event is None and missing.value.what is None


def test_a_dc_gradient_carries_its_point(repository: Path) -> None:
    param = "GradientDivider.r1.r"
    keys = {"from": 1e3, "to": 3e3, "step": 2e3}
    session = Bench.open(repository, "divider", analysis="dc", sweep="GradientDivider.r2.r", gradients=[param], **keys)
    session.run()
    first, second = session.outcome.gradients
    assert (first.time, second.time) == (None, None)
    assert [entry.point for entry in (first, second)] == [("GradientDivider.r2.r", 1e3), ("GradientDivider.r2.r", 3e3)]
    # -dc r2 / (r1 + r2)^2 at r1 = 1k: -1000 / 2000^2 = -2.5e-4 and -3000 / 4000^2 = -1.875e-4
    assert first.value == pytest.approx(-2.5e-4, rel=1e-4, abs=0.0)
    assert second.value == pytest.approx(-1.875e-4, rel=1e-4, abs=0.0)


def test_a_request_with_no_gradient_is_refused(repository: Path) -> None:
    param = "GradientDivider.r1.r"
    with pytest.raises(piperine.Failure) as raised:
        Bench.open(repository, "divider", gradients=[param], exclude_gradients=[param]).run()
    assert raised.value.code == "E0809" and "r1.r" in raised.value.message
    # an `ac` signal has no gradient, and the key belongs to no such analysis
    with pytest.raises(piperine.Failure) as raised:
        Bench.open(repository, "divider", analysis="ac", gradients=[param], per_decade=1, **{"from": 1e3, "to": 1e4})
    assert raised.value.code == "P0010" and "gradients" in raised.value.message


def test_metadata_says_which_params_have_a_gradient(repository: Path) -> None:
    session = Bench.open(repository, "divider", exclude_gradients=["GradientDivider.r1.r"])
    gradient = {param.path: param.gradient for param in session.metadata().params}
    assert gradient["GradientDivider.r1.r"] == "excluded"
    assert gradient["GradientDivider.r2.r"] == "yes"


def test_a_run_without_gradients_has_none(repository: Path) -> None:
    session = Bench.open(repository, "divider")
    table = session.run()
    assert session.outcome.gradients is None
    assert not any(column.startswith("d(") for column in table.columns)
