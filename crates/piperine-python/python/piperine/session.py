"""Sessions: selecting a run and opening it over the Rust host's settings.

``Session(path, ...)`` is the documented shorthand for ``Project.open(path).session(...)``. Every
keyword is a request override validated by the Rust host; ``time_resolution`` is the convenience
alias of ``resolution`` and passing both is refused. A session is one-shot: ``run`` arrives with
the typed results, and ``close`` releases the Rust session once.

A native build or run releases the GIL while it works, so other Python threads execute. No user
callback enters a solver iteration. A run ends inside its analysis when the :class:`piperine.CancelToken`
given as ``cancel=`` is cancelled by another thread, and on the main thread ``KeyboardInterrupt`` (any
exception of a signal handler) stops it the same way. A build is not stopped: the exception follows it.
"""

from __future__ import annotations

from collections.abc import Mapping
from dataclasses import dataclass
from os import PathLike
from types import MappingProxyType

from . import _piperine
from .built import Built
from .fourier import FourierTable
from .metadata import Metadata
from .record import Record
from .source import NodeSource
from .table import Table
from .verdict import Verdict


@dataclass(frozen=True)
class StepCounts:
    """The protocol's count of a transient: ``accepted`` steps, ``instants`` run, steps ``retaken`` toward a crossing and ``zero_width_solves``."""

    accepted: int
    instants: int
    retaken: int
    zero_width_solves: int


@dataclass(frozen=True)
class AnalogCounts:
    """The analog side's count of a transient: Newton iterations, accepted and rejected attempts, the causes of a rejection and the jump steps."""

    newton_iterations: int
    steps_accepted: int
    steps_rejected: int
    rejected_truncation: int
    rejected_newton: int
    jump_steps: int
    jump_retakes: int
    steps_at_max_step: int


@dataclass(frozen=True)
class TransientStatistics:
    """How a transient's steps were spent: the protocol's ``steps`` and the analog side's ``analog``."""

    steps: StepCounts
    analog: AnalogCounts


@dataclass(frozen=True)
class NoiseReport:
    """The report of a noise run: densities, band totals, groups and unit, beside its table."""

    frequencies: tuple[float, ...]
    output: tuple[float, ...]
    input: tuple[float, ...] | None
    output_total: float
    input_total: float | None
    groups: tuple[tuple[str, tuple[float, ...]], ...]
    unit: str

    @classmethod
    def _from_native(cls, native: _piperine._NoiseReport) -> NoiseReport:
        """Wrap the native mirror of one noise report."""
        return cls(
            tuple(native.frequencies),
            tuple(native.output),
            tuple(native.input) if native.input is not None else None,
            native.output_total,
            native.input_total,
            tuple((name, tuple(values)) for name, values in native.groups),
            native.unit,
        )


@dataclass(frozen=True)
class Outcome:
    """What a run gives beside its table: ``noise`` of a noise run, ``fourier`` by signal, ``statistics`` of a transient."""

    noise: NoiseReport | None
    fourier: Mapping[str, FourierTable]
    statistics: TransientStatistics | None

    @classmethod
    def _from_native(cls, sections: tuple[object, ...]) -> Outcome:
        """The outcome of the native ``(noise, tables, counts)`` of a session or of a point of a batch."""
        report, tables, counts = sections
        noise = NoiseReport._from_native(report) if report is not None else None
        statistics = TransientStatistics(StepCounts(**counts[0]), AnalogCounts(**counts[1])) if counts is not None else None
        fourier = {table.signal: table for table in map(FourierTable._from_native, tables)}
        return cls(noise, MappingProxyType(fourier), statistics)


class Session:
    """An open Rust session, selected from a project or a lone file."""

    def __init__(self, path: str | PathLike[str], run: str | None = None, **overrides: object) -> None:
        self._native = _piperine._Project.open(path).session(run, overrides)

    @classmethod
    def _from_native(cls, native: _piperine._Session) -> Session:
        """Wrap the session a project already opened."""
        session = cls.__new__(cls)
        session._native = native
        return session

    @property
    def top(self) -> str:
        """The top module's name."""
        return self._native.top

    @property
    def built(self) -> Built:
        """How the design was built and the generated source, when there is one."""
        return Built._from_native(self._native.built)

    @property
    def closed(self) -> bool:
        """Whether ``close`` has released the Rust session."""
        return self._native.closed

    @property
    def records(self) -> list[Record]:
        """The records the run delivered, in delivery order; a snapshot never consumes them."""
        return [Record._from_native(record) for record in self._native.records]

    @property
    def outcome(self) -> Outcome:
        """What the run gives beside its table; before it, and for an analysis that has no such report, a section is empty."""
        return Outcome._from_native(self._native.outcome)

    def metadata(self) -> Metadata:
        """What the design declares: params, the top's ports and every record stream."""
        return Metadata._from_native(self._native.metadata())

    def source(self, port: str, source: NodeSource) -> None:
        """Give the node port ``port`` the ``source`` before the run; a later call replaces it."""
        if not isinstance(source, NodeSource):
            raise TypeError("source() needs a piperine.NodeSource")
        self._native.source(port, source._to_native())

    def source_at(self, port: str, value: float, at: float) -> None:
        """Change the node port ``port`` to ``value`` at time ``at``; the port must have a source."""
        self._native.source_at(port, value, at)

    def drive(self, port: str, value: object, at: float) -> None:
        """Drive the discrete ``in`` port ``port`` with ``value`` at time ``at``."""
        self._native.drive(port, value, at)

    def drive_pattern(self, port: str, pattern: str, at: float) -> None:
        """Drive the ``Logic<N>`` input ``port`` with the four-state ``pattern`` at time ``at``."""
        self._native.drive_pattern(port, pattern, at)

    def set_at(self, path: str, value: float, at: float) -> None:
        """Set the param ``path`` to ``value`` at time ``at``."""
        self._native.set_at(path, value, at)

    def set_text(self, path: str, text: str) -> None:
        """Set the param ``path`` to ``text``, read as its type reads it, before the run."""
        self._native.set_text(path, text)

    def subscribe(self, streams: object) -> None:
        """Narrow the session's record streams to ``streams`` before the run."""
        self._native.subscribe(list(streams))

    def run(self) -> Table:
        """Run the selected analysis once and return its typed table."""
        return Table(self._native.run())

    def verdict(self) -> Verdict:
        """The verdict of the completed run; before one, a ``HostError``."""
        return Verdict._from_native(self._native.verdict())

    def close(self) -> None:
        """Release the Rust session once; a second close is a no-op."""
        self._native.close()

    def __enter__(self) -> Session:
        return self

    def __exit__(self, exc_type: object, exc: object, traceback: object) -> bool:
        self.close()
        return False

    def __repr__(self) -> str:
        return f"Session(top={self.top!r}, closed={self.closed})"
