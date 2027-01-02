"""Sessions: selecting a run and opening it over the Rust host's settings.

``Session(path, ...)`` is the documented shorthand for ``Project.open(path).session(...)``. Every
keyword is a request override validated by the Rust host; ``time_resolution`` is the convenience
alias of ``resolution`` and passing both is refused. ``run`` runs to the end; ``run_until`` runs a transient in pieces
(:mod:`piperine.control`), ``continue_to`` moves the stop of a finished one and ``analyze_here`` runs an analysis at its
last instant. ``close`` releases the Rust session once.

Any thread may call a session; one call is in flight at a time, and a second one gets a ``HostError``. A native build or
run releases the GIL while it works, so other Python threads execute. No user callback runs inside a solver iteration: a ``sink`` is
called on the calling thread while the run waits for it. A run ends where it is when the :class:`piperine.CancelToken`
given as ``cancel=`` is cancelled by another thread. Python handles signals on its main thread only: there
``KeyboardInterrupt`` (any exception of a signal handler) stops a run the same way and leaves a transient suspended, or
ready when it was still in its operating point, to go on with the next call. It stops that session alone: the token given as ``cancel=`` is never touched. A call another thread makes does not see Ctrl-C and just runs, so give it a token. A build is not
stopped: the exception follows it.
"""

from __future__ import annotations

import warnings
from collections.abc import Iterable, Mapping
from dataclasses import dataclass
from os import PathLike
from types import MappingProxyType

from . import _piperine
from .built import Built
from .control import NOW, START, Instant, SessionState, Stop, Wait, _Arguments
from .fourier import FourierTable
from .gradients import Gradients
from .metadata import Metadata
from .record import Record
from .source import NodeSource
from .table import Table
from .verdict import Verdict


@dataclass(frozen=True)
class StepCounts:
    """The protocol's count of a transient: ``accepted`` steps, ``instants_run``, steps ``retaken`` toward a crossing and ``zero_width_solves``."""

    accepted: int
    instants_run: int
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
class FastReport:
    """What a fast transient did not check (Rust ``FastReport``): the fast ``step``, the ``untested_steps`` among all
    ``steps`` and the share of the run's time they cover, the step bounds raised, the time points closer than the step, and
    the ``pulses`` shorter than the step with the ``first_pulse`` (time, node). ``warning`` says them; ``None`` does not say
    that the run is right: an oscillation of four or five steps a period loses its size and leaves no pulse."""

    step: float
    untested_steps: int
    steps: int
    untested_time: float
    raised_bounds: int
    close_points: int
    closest: float
    pulses: int
    first_pulse: tuple[float, str] | None
    warning: str | None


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
    """What a run gives beside its table: ``noise`` of a noise run, ``fourier`` by signal, ``statistics`` of a transient,
    ``gradients`` of a run with the key ``gradients`` and ``fast`` of a fast transient."""

    noise: NoiseReport | None
    fourier: Mapping[str, FourierTable]
    statistics: TransientStatistics | None
    gradients: Gradients | None
    fast: FastReport | None

    @classmethod
    def _from_native(cls, sections: tuple[object, ...]) -> Outcome:
        """The outcome of the native ``(noise, tables, counts, gradients, fast)`` of a session or of a point of a batch."""
        report, tables, counts, derivatives, unchecked = sections
        noise = NoiseReport._from_native(report) if report is not None else None
        statistics = TransientStatistics(StepCounts(**counts[0]), AnalogCounts(**counts[1])) if counts is not None else None
        fourier = {table.signal: table for table in map(FourierTable._from_native, tables)}
        gradients = None if derivatives is None else Gradients._from_native(derivatives)
        fast = None if unchecked is None else FastReport(*unchecked)
        return cls(noise, MappingProxyType(fourier), statistics, gradients, fast)


class Session:
    """An open Rust session, selected from a project or a lone file."""

    # whether `warnings` has had the pulses of this session's fast run
    _warned_of_pulses = False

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
        """The records the run delivered (``run`` and ``run_until``), in delivery order; a snapshot never consumes them. Those
        of ``analyze_here`` are on its table, ``Table.records``."""
        return [Record._from_native(record) for record in self._native.records]

    @property
    def outcome(self) -> Outcome:
        """What the run gives beside its table; before it, and for an analysis that has no such report, a section is empty."""
        return Outcome._from_native(self._native.outcome)

    def metadata(self) -> Metadata:
        """What the design declares: params, the top's ports and every record stream."""
        return Metadata._from_native(self._native.metadata())

    @property
    def state(self) -> SessionState:
        """Where the session is: ready, suspended, finished or failed."""
        kind, at = self._native.state()
        return SessionState(kind, None if at is None else Instant(*at))

    def source(self, port: str, source: NodeSource) -> None:
        """Give the node port ``port`` the ``source`` before the run; a later call replaces it."""
        if not isinstance(source, NodeSource):
            raise TypeError("source() needs a piperine.NodeSource")
        self._native.source(port, source._to_native())

    def set(self, path: str, value: object, at: object = START) -> None:
        """Set the param ``path`` to ``value`` at ``at``; a ``str`` is read as the param's type reads it, ``None`` is an ``Option``'s ``none``."""
        self._native.set(path, value, _Arguments.at(at))

    def drive(self, port: str, value: object, at: object = START) -> None:
        """Drive the discrete ``in`` port or the sourced node port ``port`` with ``value`` at ``at``; a ``str`` is
        read as the port's type reads it: a variant's name, a four-state pattern."""
        self._native.drive(port, value, _Arguments.at(at))

    def forceable(self, node: str) -> None:
        """Let the host force the node ``node`` later; said before the run."""
        self._native.forceable(node)

    def force(self, path: str, value: object, at: object = NOW) -> None:
        """Hold the carrier or forceable node ``path`` at ``value`` from ``at`` until it is released."""
        self._native.force(path, value, _Arguments.at(at))

    def release(self, path: str, at: object = NOW) -> None:
        """Release the force on ``path`` at ``at``: it takes the value its drives give."""
        self._native.release(path, _Arguments.at(at))

    def read(self, path: str) -> object:
        """The value of ``path``, any entry a run prints, at the instant the session is at."""
        return self._native.read(path)

    def subscribe(self, streams: object) -> None:
        """Narrow the session's record streams to ``streams`` before the run."""
        self._native.subscribe(list(streams))

    def run(self, sink: object = None) -> Table:
        """Run the selected analysis to its end, a suspended transient from where it is, and return its typed table."""
        table = Table(self._native.run(_Arguments.sink(sink)))
        self._warn_of_run()
        return table

    def run_until(self, waits: Wait | Iterable[Wait] = (), stop: float | None = None, sink: object = None) -> Stop:
        """Run the transient until the first of ``waits`` fires or to ``stop`` (the run's own when ``None``) and suspend
        it there."""
        time, microstep, reason, index, record = self._native.run_until(_Arguments.waits(waits), stop, _Arguments.sink(sink))
        self._warn_of_run()
        return Stop(Instant(time, microstep), reason, index, None if record is None else Record._from_native(record))

    def _warn_of_run(self) -> None:
        """Gives ``warnings`` the warnings of the Fourier tables of the run, and, once a session, the text of a fast run
        whose points show pulses shorter than its fast step."""
        for *_, warning in self._native.outcome[1]:
            if warning is not None:
                warnings.warn(warning, stacklevel=3)
        fast = None if self._warned_of_pulses else self.outcome.fast
        if fast is not None and fast.warning is not None:
            self._warned_of_pulses = True
            warnings.warn(fast.warning, stacklevel=3)

    def continue_to(self, stop: float) -> None:
        """Move the stop of a finished transient to the later time ``stop``; nothing runs until the next run."""
        self._native.continue_to(stop)

    def analyze_here(self, analysis: str, print: Iterable[str] | None = None, sink: object = None, **keys: object) -> Table:
        """Run ``analysis`` (``"op"``, ``"dc"``, ``"ac"`` or ``"noise"``) with its run keys from the state a finished
        transient reached; the transient stays as it was, and the records of the analysis are on the table it returns.
        ``print`` names what it prints; without it, the entries of the run's ``print`` that the analysis can give."""
        table, records = self._native.analyze_here(
            {"analysis": analysis, **keys}, list(print or ()), _Arguments.sink(sink)
        )
        return Table(table, tuple(Record._from_native(record) for record in records))

    def table(self) -> Table:
        """The rows so far, with the columns of the table ``run`` gives."""
        return Table(self._native.table())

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
