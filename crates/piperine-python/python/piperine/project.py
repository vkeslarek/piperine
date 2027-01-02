"""Projects: opening a package or a lone file, checking it and compiling its design.

The native class is the private mirror of ``Project``; this module is its Python facade. A
single check failure is raised as its mapped :class:`piperine.Failure`; several are raised as a
Python :class:`ExceptionGroup`, preserving their order and individual codes.
"""

from __future__ import annotations

from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass, field
from os import PathLike
from pathlib import Path

from . import _piperine
from .batch import Axis, Distribution, MonteCarloReport, OptimizeReport, SweptReport, _PointCallback
from .built import Built
from .table import Table


@dataclass(frozen=True)
class Checked:
    """What a passing check covered: the package, its crates and runs, and whether it was typed."""

    package: str
    crates: int
    runs: int
    typed: bool
    warnings: tuple[str, ...]
    project: Project = field(compare=False, repr=False)
    """The project that was checked, holding the designs the check read: a run of it reads no file of them again."""


class CompiledDesign:
    """A design elaborated, compiled and loaded once, which opens as many sessions as it is asked."""

    def __init__(self, native: _piperine._CompiledDesign) -> None:
        self._native = native

    @property
    def top(self) -> str:
        """The top module's name."""
        return self._native.top

    @property
    def built(self) -> Built:
        """How the design was built and the generated source."""
        return Built._from_native(self._native.built)

    def session(self, **overrides: object):
        """Open a session on this design: the request it was built from, with the keyword overrides over it.

        Nothing is elaborated or compiled, so the keywords cannot change ``bench``, ``top``, ``print`` or a
        structural param: that is another design, refused with ``P0010``.
        """
        from .session import Session

        return Session._from_native(self._native.session(overrides))

    def __repr__(self) -> str:
        return f"CompiledDesign(top={self.top!r})"


class Project:
    """An opened package, or a lone ``.msl`` file, ready to select a run from."""

    def __init__(self, native: _piperine._Project) -> None:
        self._native = native

    @classmethod
    def open(cls, path: str | PathLike[str]) -> Project:
        """Open the package at ``path``, or the lone ``.msl`` file ``path`` names."""
        return cls(_piperine._Project.open(path))

    @property
    def name(self) -> str:
        """The package's name; a lone file's stem."""
        return self._native.name

    @property
    def directory(self) -> Path:
        """The package directory; a lone file's directory when it has no package."""
        return Path(self._native.directory)

    @property
    def runs(self) -> list[str]:
        """The manifest's run names in source order; empty for a lone file."""
        return list(self._native.runs)

    def check(self) -> Checked:
        """Check every stage before the design is built; raise one failure or an ``ExceptionGroup``."""
        checked = self._native.check()
        return Checked(checked.package, checked.crates, checked.runs, checked.typed, tuple(checked.warnings), Project(checked.project))

    def compile(self, run: str | None = None, **overrides: object) -> CompiledDesign:
        """Build the design of ``run`` (or the sole package run) once, with the keyword overrides over the request."""
        return CompiledDesign(self._native.compile(run, overrides))

    def session(self, run: str | None = None, **overrides: object):
        """Select ``run`` (or the sole package run) and open it with the keyword overrides."""
        from .session import Session

        return Session._from_native(self._native.session(run, overrides))

    def sweep(
        self,
        run: str | None = None,
        axes: Sequence[Axis] | None = None,
        jobs: int | None = None,
        on_point: Callable[[int, dict[str, object], object], object] | None = None,
        **overrides: object,
    ) -> Table:
        """The one table of a sweep of ``run`` over the product of ``axes``, the last moving fastest.

        A point that did not run adds no row; ``on_point`` sees it with its failure.
        """
        given = None if axes is None else [Project._axis(axis) for axis in axes]
        arguments = Project._arguments(axes=given, jobs=jobs)
        return Table(self._native.sweep(run, arguments, Project._callback(on_point), overrides))

    def monte_carlo(
        self,
        run: str | None = None,
        draws: int | None = None,
        seed: int | None = None,
        vary: Mapping[str, Distribution] | None = None,
        constraints: Sequence[str] | None = None,
        axes: Sequence[Axis] | None = None,
        jobs: int | None = None,
        on_point: Callable[[int, dict[str, object], object], object] | None = None,
        **overrides: object,
    ) -> MonteCarloReport | list[SweptReport]:
        """A Monte Carlo run of ``run``: ``draws`` points, each with every param of ``vary`` drawn from ``seed``.

        Over ``axes``, or the run's ``sweeps`` key, it runs at every point of the grid with the same seed and gives one
        :class:`SweptReport` for each, in order. A point that fails has its exception as its ``report``: it is not raised.
        """
        given = None if vary is None else [(param, Project._distribution(value)) for param, value in vary.items()]
        names = None if constraints is None else list(constraints)
        grid = None if axes is None else [Project._axis(axis) for axis in axes]
        arguments = Project._arguments(draws=draws, seed=seed, vary=given, constraints=names, axes=grid, jobs=jobs)
        native = self._native.monte_carlo(run, arguments, Project._callback(on_point), overrides)
        return [SweptReport._from_native(point) for point in native] if isinstance(native, list) else MonteCarloReport(native)

    def optimize(
        self,
        run: str | None = None,
        vary: Sequence[str] | None = None,
        objectives: Sequence[str] | None = None,
        constraints: Sequence[str] | None = None,
        combine: str | None = None,
        method: str | None = None,
        objective: str | None = None,
        max_iterations: int | None = None,
        jobs: int | None = None,
        on_point: Callable[[int, dict[str, object], object], object] | None = None,
        **overrides: object,
    ) -> OptimizeReport:
        """Search the params of ``vary`` for the largest margins of ``objectives`` while no constraint is missed."""
        arguments = Project._arguments(
            vary=None if vary is None else list(vary),
            objectives=None if objectives is None else list(objectives),
            constraints=None if constraints is None else list(constraints),
            combine=combine,
            method=method,
            objective=objective,
            max_iterations=max_iterations,
            jobs=jobs,
        )
        return OptimizeReport._from_native(self._native.optimize(run, arguments, Project._callback(on_point), overrides))

    @staticmethod
    def _arguments(**given: object) -> dict[str, object]:
        """The arguments of a batch that were given."""
        return {name: value for name, value in given.items() if value is not None}

    @staticmethod
    def _callback(on_point: Callable[[int, dict[str, object], object], object] | None) -> _PointCallback | None:
        """What the native call hands each point to."""
        return None if on_point is None else _PointCallback(on_point)

    @staticmethod
    def _axis(axis: object) -> tuple[object, ...]:
        """The tuple the native call reads of ``axis``."""
        if not isinstance(axis, Axis):
            raise TypeError("axes holds piperine.Axis values")
        return axis._native

    @staticmethod
    def _distribution(distribution: object) -> tuple[object, ...]:
        """The tuple the native call reads of ``distribution``."""
        if not isinstance(distribution, Distribution):
            raise TypeError("vary maps a param to piperine.normal or piperine.uniform")
        return distribution._native()

    def __repr__(self) -> str:
        return f"Project(name={self.name!r}, runs={self.runs!r})"
