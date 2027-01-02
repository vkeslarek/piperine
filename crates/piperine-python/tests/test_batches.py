"""Batches from Python: a sweep, a Monte Carlo run and an optimization over the fixtures the Rust tests of the batches use.

The drawn values are those of ``reference/draws.py`` of the feature ``sweeps-montecarlo-optimization``
(seed 7, the labels of the divider's two resistances), and the yield is the count of that script's
formula over them. A batch is stopped by a token, by ``KeyboardInterrupt`` and by any exception of ``on_point``.
"""

from __future__ import annotations

import signal
import time
from collections.abc import Callable
from pathlib import Path

import pytest

import piperine
from conftest import write_project

FIXTURES = Path("crates") / "piperine-api" / "tests" / "fixtures"

#: Draw 0 of the divider at seed 7 with 1 % normal resistances (``reference/draws.py``).
FIRST_DRAW = {"Divider.r1.r": 1010.3443952659143, "Divider.r2.r": 1009.1005797490086}


class Bench:
    """The three fixtures, each with the request keywords that run it."""

    #: A transient of a thousand million steps: hours of work, and at most ``max_steps`` of it if nothing stops it.
    ENDLESS = {"top": "Divider", "analysis": "transient", "stop": 1.0, "max_step": 1e-9, "print_step": 1e-2, "max_steps": 100_000_000}
    DIVIDER = {"top": "Divider", "analysis": "transient", "stop": 2e-6}
    FAMILY = {"top": "Rc", "analysis": "ac", "from": 1e3, "to": 1e5, "per_decade": 2, "print": ["out"]}
    SIZE_RC = {"top": "SizeRc", "analysis": "transient", "stop": 2e-6}

    @staticmethod
    def yield_search(repository: Path, tmp_path: Path) -> Path:
        """A package whose run ``centre`` searches ``vth`` for the largest yield of 40 draws."""
        run = (
            '[run.centre]\ntop = "Centre"\nanalysis = "transient"\nstop = 2e-6\n'
            'mc = { draws = 40, seed = 11 }\nvary = [{ param = "cmp.offset", dist = "normal", sigma = 0.01 }]\n'
            'optimize = { vary = ["vth"], objective = "yield", max_iterations = 1 }\n'
        )
        source = (repository / FIXTURES / "batch_centre.msl").read_text()
        return write_project(tmp_path, "centre", run, {"src/lib.msl": source})

    @staticmethod
    def open(repository: Path, name: str) -> piperine.Project:
        """The lone file of the fixture ``name``."""
        return piperine.Project.open(repository / FIXTURES / f"batch_{name}.msl")

    @staticmethod
    def drawn(repository: Path, **arguments: object) -> piperine.MonteCarloReport:
        """A Monte Carlo run of the divider with both resistances drawn at 1 %, at seed 7."""
        given = {"draws": 20, "seed": 7, "vary": {"Resistor::r": piperine.normal(rel=0.01, per="instance")}}
        given.update(arguments)
        return Bench.open(repository, "divider").monte_carlo(**given, **Bench.DIVIDER)


class Interrupt:
    """A timer of the process whose signal raises ``KeyboardInterrupt``, as ``SIGINT`` does."""

    @staticmethod
    def after(seconds: float, call: Callable[[], object]) -> float:
        """Run ``call``, which the timer interrupts after ``seconds``; how long it took to raise."""
        previous = signal.signal(signal.SIGALRM, signal.default_int_handler)
        started = time.monotonic()
        signal.setitimer(signal.ITIMER_REAL, seconds)
        try:
            with pytest.raises(KeyboardInterrupt):
                call()
        finally:
            signal.setitimer(signal.ITIMER_REAL, 0.0)
            signal.signal(signal.SIGALRM, previous)
        return time.monotonic() - started


def test_the_three_loops_return_what_rust_returns(repository: Path) -> None:
    family = Bench.open(repository, "family")
    table = family.sweep(axes=[piperine.Axis.values("r1.r", [1e3, 2e3, 4e3])], jobs=4, **Bench.FAMILY)
    assert table.columns[0] == "Rc.r1.r"
    swept = table["Rc.r1.r"].tolist()
    assert len(swept) % 3 == 0 and swept
    per_point = len(swept) // 3
    assert swept == [1e3] * per_point + [2e3] * per_point + [4e3] * per_point

    report = Bench.open(repository, "divider").monte_carlo(
        draws=20, seed=7, vary={"Resistor::r": piperine.normal(rel=0.01, per="instance")}, **Bench.DIVIDER
    )
    assert report.draws[0].values == FIRST_DRAW
    assert report.yield_share == 14 / 20

    best = Bench.open(repository, "size_rc").optimize(
        vary=["r", "c"], objectives=["bw_margin"], constraints=["area_margin"], **Bench.SIZE_RC
    )
    assert best.stopped == "converged"
    assert set(best.best) == {"SizeRc.r", "SizeRc.c"}
    assert best.margins["area_margin"] >= 0.0


def test_an_optimization_along_the_gradients_meets_its_constraint(repository: Path) -> None:
    best = Bench.open(repository, "size_rc").optimize(
        vary=["r", "c"], objectives=["bw_margin"], constraints=["area_margin"], method="gradient", **Bench.SIZE_RC
    )
    assert set(best.best) == {"SizeRc.r", "SizeRc.c"}
    assert best.margins["area_margin"] >= 0.0
    assert best.candidates <= 40  # GRD-15: a gradient search of two params takes tens of runs, not hundreds


def test_a_gradient_search_with_no_slope_at_its_start_says_flat(repository: Path) -> None:
    best = Bench.open(repository, "level").optimize(
        vary=["x"], objectives=["rise"], method="gradient", top="Level", analysis="transient", stop=2e-6
    )
    assert (best.stopped, best.candidates) == ("flat", 1)


def test_a_monte_carlo_of_a_design_with_no_check_has_no_yield(repository: Path) -> None:
    asked = {"draws": 8, "seed": 7, "vary": {"x": piperine.uniform(lo=0.0, hi=1.0)}, "top": "Blind"}
    report = Bench.open(repository, "blind").monte_carlo(analysis="transient", stop=2e-6, **asked)
    assert (len(report.draws), report.yield_share, report.passed) == (8, None, False)


def test_the_draws_that_reached_no_check_are_counted(repository: Path) -> None:
    asked = {"draws": 8, "seed": 7, "vary": {"x": piperine.uniform(lo=0.0, hi=1.0)}, "top": "Gated"}
    with pytest.warns(UserWarning, match="no check was reached in 8 draws"):
        report = Bench.open(repository, "gated").monte_carlo(analysis="transient", stop=5e-7, **asked)
    assert (report.draws_with_no_check, report.yield_share, report.passed) == (8, 1.0, True)


def test_a_share_of_a_value_of_zero_is_refused(repository: Path) -> None:
    vary = {"x": piperine.normal(rel=0.1)}
    with pytest.raises(piperine.HostError, match="which is 0, so every draw would be 0"):
        Bench.open(repository, "gated").monte_carlo(
            draws=2, vary=vary, params={"x": 0.0}, top="Gated", analysis="transient", stop=2e-6
        )


def test_the_axes_are_linear_listed_and_logarithmic(repository: Path) -> None:
    points: list[tuple[int, dict[str, object], object]] = []
    table = Bench.open(repository, "family").sweep(
        axes=[piperine.Axis.linear("r1.r", 1e3, 2e3, 1e3), piperine.Axis.log("c1.c", 1e-9, 1e-7, 3)],
        on_point=lambda index, values, outcome: points.append((index, values, outcome)),
        **Bench.FAMILY,
    )
    assert [index for index, _, _ in points] == list(range(6))
    assert [values["Rc.r1.r"] for _, values, _ in points] == [1e3] * 3 + [2e3] * 3
    assert points[0][1]["Rc.c1.c"] == 1e-9 and points[2][1]["Rc.c1.c"] == 1e-7, "both ends of a log axis are exact"
    assert all(isinstance(outcome, piperine.PointResult) for _, _, outcome in points)
    assert sum(len(outcome.table) for _, _, outcome in points) == len(table)
    listed = Bench.open(repository, "family").sweep(axes=[piperine.Axis.values("r1.r", [1e3])], **Bench.FAMILY)
    assert set(listed["Rc.r1.r"].tolist()) == {1e3}


def test_a_draw_carries_its_judgement(repository: Path) -> None:
    report = Bench.drawn(repository, constraints=["vout_margin"])
    assert isinstance(report, piperine.MonteCarloReport)
    first = report.draws[0]
    alone = Bench.open(repository, "divider").session(params=first.values, **Bench.DIVIDER)
    alone.run()
    assert isinstance(first, piperine.Draw)
    assert first.index == 0 and first.values == FIRST_DRAW
    assert first.targets == dict(alone.verdict().targets), "a draw is its request run alone, bit for bit"
    assert first.requires == {"vout_window": True}
    assert first.fatal is False and first.failure is None
    assert len(report.draws) == 20
    assert report.yield_share == 14 / 20
    assert report.passed is False, "six draws miss the window"
    table = report.table()
    assert len(table) == 20
    assert table["Divider.r1.r"].tolist()[0] == FIRST_DRAW["Divider.r1.r"]


def test_a_point_carries_its_outcome_verdict_and_records(repository: Path) -> None:
    points: list[piperine.PointResult] = []
    Bench.open(repository, "divider").sweep(
        axes=[piperine.Axis.values("r1.r", [2e3])],
        print=["out"],
        on_point=lambda index, values, outcome: points.append(outcome),
        **Bench.DIVIDER,
    )
    alone = Bench.open(repository, "divider").session(params={"r1.r": 2e3}, print=["out"], **Bench.DIVIDER)
    alone.run()
    (point,) = points
    assert point.yield_share is None, "one run has no yield"
    assert point.verdict == alone.verdict() and point.verdict.targets, "the point is its request run alone"
    assert list(point.records) == alone.records and point.records
    assert point.outcome.statistics == alone.outcome.statistics
    assert point.outcome.statistics is not None and point.outcome.noise is None


def test_a_swept_monte_carlo_run_keeps_a_failed_point_in_its_place(repository: Path) -> None:
    seen: list[tuple[int, dict[str, object]]] = []
    points = Bench.drawn(
        repository,
        draws=3,
        vary={"r2.r": piperine.normal(rel=0.01)},
        axes=[piperine.Axis.values("r1.r", [-1.0, 1e3])],
        on_point=lambda index, values, outcome: seen.append((index, values)),
    )
    assert [type(point) for point in points] == [piperine.SweptReport] * 2
    assert [point.values for point in points] == [{"Divider.r1.r": -1.0}, {"Divider.r1.r": 1e3}]
    failed, ran = points
    assert isinstance(failed.report, piperine.HostError) and failed.report.code == "E0802", "held, not raised"
    assert failed.passed is False
    assert isinstance(ran.report, piperine.MonteCarloReport) and len(ran.report.draws) == 3
    assert ran.passed == ran.report.passed
    assert [index for index, _ in seen] == [3, 4, 5], "the draws are numbered over the whole grid"
    assert set(seen[-1][1]) == {"Divider.r1.r", "Divider.r2.r"}


def test_the_number_of_threads_changes_no_draw(repository: Path) -> None:
    alone, together = Bench.drawn(repository, jobs=1), Bench.drawn(repository, jobs=4)
    assert [draw.values for draw in alone.draws] == [draw.values for draw in together.draws]
    assert alone.yield_share == together.yield_share


def test_a_draw_that_did_not_run_has_its_failure(repository: Path) -> None:
    report = Bench.drawn(repository, draws=3, vary={"r1.r": piperine.uniform(lo=-2.0, hi=-1.0)})
    for draw in report.draws:
        assert isinstance(draw.failure, piperine.HostError) and draw.failure.code == "E0802"
        assert draw.targets == {} and draw.requires == {}
    assert report.yield_share == 0.0 and report.passed is False


def test_a_point_that_did_not_run_adds_no_row(repository: Path) -> None:
    outcomes: list[object] = []
    table = Bench.open(repository, "divider").sweep(
        axes=[piperine.Axis.values("r1.r", [-1.0, 1e3])],
        print=["out"],
        on_point=lambda index, values, outcome: outcomes.append(outcome),
        **Bench.DIVIDER,
    )
    assert isinstance(outcomes[0], piperine.HostError) and outcomes[0].code == "E0802"
    assert isinstance(outcomes[1], piperine.PointResult)
    assert set(table["Divider.r1.r"].tolist()) == {1e3}


def test_an_optimization_reports_its_best(repository: Path) -> None:
    report = Bench.open(repository, "size_rc").optimize(
        vary=["r", "c"],
        objectives=["bw_margin"],
        constraints=["area_margin"],
        combine="worst",
        method="nelder-mead",
        objective="targets",
        max_iterations=1,
        jobs=2,
        **Bench.SIZE_RC,
    )
    assert isinstance(report, piperine.OptimizeReport)
    assert report.stopped == "max_iterations"
    assert set(report.best) == {"SizeRc.r", "SizeRc.c"}
    assert set(report.margins) == {"bw_margin", "area_margin"}
    assert report.candidates >= 3, "the first simplex of two params is three candidates"
    assert (report.failed, report.not_simulated, report.iterations) == (0, 0, 1)
    assert report.at_bounds == [], "one iteration from the middle of the box reaches no bound"


def test_an_optimization_of_a_yield_draws_at_every_candidate(repository: Path, tmp_path: Path) -> None:
    package = Bench.yield_search(repository, tmp_path)
    shares: list[float | None] = []
    unreached: list[int] = []

    def keep(index: int, values: dict[str, object], outcome: object) -> None:
        assert isinstance(outcome, piperine.PointResult)
        shares.append(outcome.yield_share)
        unreached.append(outcome.draws_with_no_check)

    report = piperine.Project.open(package).optimize("centre", jobs=2, on_point=keep)
    assert len(shares) == report.candidates and report.margins["yield"] in shares
    assert set(report.best) == {"Centre.vth"}
    assert list(report.margins) == ["yield"] and 0.0 < report.margins["yield"] <= 1.0
    assert report.stopped == "max_iterations"
    # every draw of every candidate reached the check
    assert unreached == [0] * report.candidates and report.draws_with_no_check == 0


def test_a_cancelled_batch_raises_cancelled_error(repository: Path) -> None:
    token = piperine.CancelToken()
    seen: list[int] = []

    def cancel_at_one(index: int, values: dict[str, object], outcome: object) -> None:
        seen.append(index)
        if index == 1:
            token.cancel()

    with pytest.raises(piperine.CancelledError):
        Bench.drawn(repository, jobs=1, on_point=cancel_at_one, cancel=token)
    assert seen == [0, 1]


def test_keyboard_interrupt_cancels_the_batch(repository: Path) -> None:
    token = piperine.CancelToken()
    seen: list[int] = []

    def interrupt_at_two(index: int, values: dict[str, object], outcome: object) -> None:
        seen.append(index)
        if index == 2:
            raise KeyboardInterrupt

    with pytest.raises(KeyboardInterrupt):
        Bench.drawn(repository, jobs=1, on_point=interrupt_at_two, cancel=token)
    assert seen == [0, 1, 2]
    assert token.cancelled, "the batch's token is the one the caller gave"


def test_a_signal_stops_a_point_inside_its_transient(repository: Path) -> None:
    project = Bench.open(repository, "divider")
    axes = [piperine.Axis.values("r1.r", [1e3])]
    project.sweep(axes=axes, **Bench.DIVIDER)  # the design is in the cache: the timer finds the point running
    token = piperine.CancelToken()
    delivered: list[int] = []
    elapsed = Interrupt.after(
        5.0,
        lambda: project.sweep(
            axes=axes, on_point=lambda index, values, outcome: delivered.append(index), cancel=token, **Bench.ENDLESS
        ),
    )
    assert elapsed < 30.0, "the point alone takes minutes"
    assert delivered == [], "the point was stopped, so it is not delivered"
    assert token.cancelled


def test_a_signal_stops_the_run_of_a_session(repository: Path) -> None:
    session = Bench.open(repository, "divider").session(**Bench.ENDLESS)
    elapsed = Interrupt.after(1.0, session.run)
    assert elapsed < 30.0, "the run alone takes minutes"


def test_an_exception_of_on_point_is_raised(repository: Path) -> None:
    def fail(index: int, values: dict[str, object], outcome: object) -> None:
        raise ValueError(f"point {index}")

    with pytest.raises(ValueError, match="point 0"):
        Bench.drawn(repository, jobs=1, on_point=fail)


def test_a_batch_that_cannot_start_is_refused(repository: Path, tmp_path: Path) -> None:
    family = Bench.open(repository, "family")
    with pytest.raises(piperine.RequestError) as raised:
        family.sweep(**Bench.FAMILY)
    assert raised.value.code == "P0010" and "axes" in raised.value.message
    for arguments, named in (
        ({"draws": 0}, "draw"),
        ({"jobs": 0}, "jobs"),
        ({"vary": {"Resistor::r": piperine.normal(rel=0.1, sigma=1.0)}}, "sigma"),
        ({"vary": {"Resistor::r": piperine.uniform(lo=1.0)}}, "lo"),
        ({"vary": {"Resistor::r": piperine.normal(rel=0.1, per="chip")}}, "chip"),
    ):
        with pytest.raises(piperine.RequestError) as raised:
            Bench.drawn(repository, **arguments)
        assert raised.value.code == "P0010" and named in raised.value.message, arguments
    with pytest.raises(piperine.Failure) as raised:
        piperine.Project.open(Bench.yield_search(repository, tmp_path)).optimize("centre", method="gradient")
    assert raised.value.code == "P0010" and "gradient" in raised.value.message
