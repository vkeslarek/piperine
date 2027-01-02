"""Batches: a sweep over several axes, a Monte Carlo run and an optimization over one compiled design.

``Project.sweep``, ``Project.monte_carlo`` and ``Project.optimize`` take the run's name, the arguments of
the batch (each ``None`` leaves the run table's key), ``jobs``, ``on_point`` and the request keywords of
``Session``. ``on_point(index, values, outcome)`` is called on the calling thread, in the order of the
points: ``values`` maps each param the point sets to its value, ``outcome`` is a :class:`PointResult` or
the :class:`piperine.Failure` of a point that did not run. ``KeyboardInterrupt``, or any exception of
``on_point``, cancels the batch: a running point stops inside its analysis and the exception is raised. A
``cancel=`` token the caller cancels raises :class:`piperine.CancelledError`.
"""

from __future__ import annotations

from collections.abc import Callable, Sequence
from dataclasses import dataclass

from . import _piperine
from .errors import Failure
from .record import Record
from .session import Outcome
from .table import Table
from .verdict import Verdict


class Axis:
    """One axis of a sweep: a param, by its path, and the values it takes in order."""

    def __init__(self, native: tuple[object, ...]) -> None:
        self._native = native

    @classmethod
    def linear(cls, param: str, from_: float, to: float, step: float) -> Axis:
        """``from_ + k * step`` while not past ``to``, as a ``dc`` run steps."""
        return cls(("linear", param, from_, to, step))

    @classmethod
    def values(cls, param: str, values: Sequence[object]) -> Axis:
        """The values given, of any kind the param's type reads."""
        return cls(("values", param, list(values)))

    @classmethod
    def log(cls, param: str, from_: float, to: float, points: int) -> Axis:
        """``points`` values from ``from_`` to ``to``, each the same ratio over the one before."""
        return cls(("log", param, from_, to, points))

    def __repr__(self) -> str:
        return f"Axis{self._native!r}"


@dataclass(frozen=True)
class Distribution:
    """The distribution of a drawn param, and whether the instances of a ``Module::param`` are drawn apart."""

    kind: str
    rel: float | None = None
    sigma: float | None = None
    lo: float | None = None
    hi: float | None = None
    per: str | None = None

    @staticmethod
    def normal(rel: float | None = None, sigma: float | None = None, per: str | None = None) -> Distribution:
        """A normal distribution around the param's value, its deviation ``sigma`` or the share ``rel`` of the value."""
        return Distribution("normal", rel=rel, sigma=sigma, per=per)

    @staticmethod
    def uniform(
        lo: float | None = None,
        hi: float | None = None,
        rel: float | None = None,
        sigma: float | None = None,
        per: str | None = None,
    ) -> Distribution:
        """Uniform from ``lo`` to ``hi``, or around the param's value by ``sigma`` or by the share ``rel`` of it."""
        return Distribution("uniform", rel=rel, sigma=sigma, lo=lo, hi=hi, per=per)

    def _native(self) -> tuple[object, ...]:
        """The tuple the native call reads."""
        return (self.kind, self.rel, self.sigma, self.lo, self.hi, self.per)


normal = Distribution.normal
uniform = Distribution.uniform


@dataclass(frozen=True)
class PointResult:
    """What one point of a batch gives: its run's table, what it gave beside it, its verdict and its records in order.

    ``yield_share`` is the yield of a candidate of a yield optimization, whose table is that of its draws, and ``None`` for
    any other point."""

    table: Table
    outcome: Outcome
    verdict: Verdict
    records: tuple[Record, ...]
    yield_share: float | None
    draws_with_no_check: int

    @classmethod
    def _from_native(cls, native: _piperine._PointResult) -> PointResult:
        """Wrap the native mirror of one point."""
        records = tuple(Record._from_native(record) for record in native.records)
        return cls(Table(native.table), Outcome._from_native(native.outcome), Verdict._from_native(native.verdict), records, native.yield_share, native.draws_with_no_check)


class _PointCallback:
    """The host's ``on_point`` with each native result wrapped as a :class:`PointResult`."""

    def __init__(self, callback: Callable[[int, dict[str, object], object], object]) -> None:
        self._callback = callback

    def __call__(self, index: int, values: dict[str, object], outcome: object) -> None:
        if not isinstance(outcome, Failure):
            outcome = PointResult._from_native(outcome)
        self._callback(index, values, outcome)


@dataclass(frozen=True)
class Draw:
    """One draw of a Monte Carlo run: the values drawn, what its run judged, or why it did not run.

    ``targets`` maps the full path of each target, its instance's and its name, to its last margin."""

    index: int
    values: dict[str, float]
    targets: dict[str, float]
    requires: dict[str, bool]
    fatal: bool
    failure: Failure | None

    @classmethod
    def _from_native(cls, native: _piperine._Draw) -> Draw:
        """Wrap the native mirror of one draw."""
        return cls(native.index, dict(native.values), dict(native.targets), dict(native.requires), native.fatal, native.failure)


class MonteCarloReport:
    """What a Monte Carlo run gives: every draw, the yield and the report as a table."""

    def __init__(self, native: _piperine._MonteCarloReport) -> None:
        self._native = native
        self._draws = tuple(Draw._from_native(draw) for draw in native.draws)

    @property
    def draws(self) -> tuple[Draw, ...]:
        """Every draw, in order."""
        return self._draws

    @property
    def yield_share(self) -> float | None:
        """The draws that passed over all of them, from 0 to 1; ``None`` when nothing was judged: the designs the batch
        ran hold no ``require``, ``fatal`` or failed ``finish``, and ``constraints`` names nothing."""
        return self._native.yield_share

    @property
    def draws_with_no_check(self) -> int:
        """How many draws ran and reached no check. They count as passing."""
        return self._native.draws_with_no_check

    @property
    def passed(self) -> bool:
        """Whether the run was judged, and every draw ran with no failing ``require`` and no ``fatal``."""
        return self._native.passed

    def table(self) -> Table:
        """The draw, each varied param, each target by its full path and each ``require``; absent cells where a draw failed."""
        return Table(self._native.table())

    def __repr__(self) -> str:
        return f"MonteCarloReport(draws={len(self.draws)}, yield_share={self.yield_share})"


@dataclass(frozen=True)
class SweptReport:
    """The Monte Carlo run at one point of a sweep: the point's values, and its report or the failure it has in its place."""

    values: dict[str, object]
    report: MonteCarloReport | Failure

    @property
    def passed(self) -> bool:
        """Whether the point has a report and it passed."""
        return isinstance(self.report, MonteCarloReport) and self.report.passed

    @classmethod
    def _from_native(cls, native: tuple[dict[str, object], object]) -> SweptReport:
        """Wrap the native ``(values, report)`` of one point; its failure is the exception itself."""
        values, report = native
        return cls(values, report if isinstance(report, Failure) else MonteCarloReport(report))


@dataclass(frozen=True)
class OptimizeReport:
    """What an optimization gives: the best candidate and its margins, the params it leaves on a bound of their ``where``,
    the candidates simulated, those of them that failed, those a ``where`` refused, the iterations of the search and why it
    ended: ``converged``, ``flat`` (no feasible candidate changed the objective) or ``max_iterations``; and, in a yield
    search, how many draws of the best candidate reached no check."""

    best: dict[str, float]
    margins: dict[str, float]
    at_bounds: list[str]
    candidates: int
    failed: int
    not_simulated: int
    iterations: int
    stopped: str
    draws_with_no_check: int

    @classmethod
    def _from_native(cls, native: _piperine._OptimizeReport) -> OptimizeReport:
        """Wrap the native mirror of one optimization report."""
        return cls(
            dict(native.best),
            dict(native.margins),
            list(native.at_bounds),
            native.candidates,
            native.failed,
            native.not_simulated,
            native.iterations,
            native.stopped,
            native.draws_with_no_check,
        )


__all__ = ["Axis", "Distribution", "Draw", "MonteCarloReport", "OptimizeReport", "PointResult", "SweptReport", "normal", "uniform"]
