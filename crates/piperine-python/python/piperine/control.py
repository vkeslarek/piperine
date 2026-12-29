"""Running a session in pieces: what it waits for, where a call ended, where the session is and when an action acts.

``session.run_until(waits, stop, sink)`` runs a transient to the first :class:`Wait` that fires or to a stop and
suspends it there; the host reads (``read``), acts (``set``, ``drive``, ``force``, ``release``) and calls again.
``at=`` says when an action acts: :data:`START` (before the run), :data:`NOW` (before the run, else the microstep after
the instant the session is at) or a time in seconds.

A ``sink`` is any object with one or more of ``columns(names)``, ``row(values)``, ``record(record)`` and
``progress(progress)``. ``columns`` is told once, before the first row; every analysis hands its rows. It only
observes: it runs on the calling thread while the run waits, a call it makes on the session is refused, and an exception
it raises ends the run there and is raised by the call.
"""

from __future__ import annotations

from collections.abc import Callable, Iterable
from dataclasses import dataclass

from .record import Record


class _At:
    """A time an action names by word."""

    __slots__ = ("_word",)

    def __init__(self, word: str) -> None:
        self._word = word

    def __repr__(self) -> str:
        return self._word.upper()


START = _At("start")
NOW = _At("now")


@dataclass(frozen=True)
class Instant:
    """An instant of a run: a ``time`` in seconds and the last ``microstep`` run there."""

    time: float
    microstep: int


@dataclass(frozen=True)
class SessionState:
    """Where a session is: ``kind`` is ``"ready"``, ``"suspended"``, ``"finished"`` or ``"failed"``, and ``at`` the
    instant of a suspended or finished one."""

    kind: str
    at: Instant | None


@dataclass(frozen=True)
class Stop:
    """Where a ``run_until`` ended: ``at`` the instant and ``reason``, ``"wait"``, ``"stop"``, ``"finish"`` or
    ``"cancelled"``. ``index`` is the place of the wait that fired, ``record`` the record it waited for or the ``finish``
    record of the model."""

    at: Instant
    reason: str
    index: int | None
    record: Record | None


@dataclass(frozen=True)
class Progress:
    """How far a transient got at an accepted step: ``at``, the run's ``stop`` in seconds and the ``steps`` so far."""

    at: Instant
    stop: float
    steps: int


class Wait:
    """One thing ``run_until`` waits for. A carrier is named by its path, in full or relative to the top."""

    __slots__ = ("_parts",)

    def __init__(self, kind: str, name: str = "", value: object = None, number: float = 0.0, direction: str = "either") -> None:
        self._parts = (kind, name, value, float(number), direction)

    @classmethod
    def change(cls, path: str) -> Wait:
        """The carrier changes; its initial value at time 0 is a change."""
        return cls("change", path)

    @classmethod
    def rise(cls, path: str) -> Wait:
        """The bit goes from false to true."""
        return cls("rise", path)

    @classmethod
    def fall(cls, path: str) -> Wait:
        """The bit goes from true to false."""
        return cls("fall", path)

    @classmethod
    def equals(cls, path: str, value: object) -> Wait:
        """The carrier changes to ``value``; one that already holds it does not fire."""
        return cls("equals", path, value=value)

    @classmethod
    def record(cls, stream: str) -> Wait:
        """A record is written to ``stream``, by any instance."""
        return cls("record", stream)

    @classmethod
    def time(cls, time: float) -> Wait:
        """The time ``time`` comes, in seconds."""
        return cls("time", number=time)

    @classmethod
    def cross(cls, probe: str, level: float, direction: str = "either") -> Wait:
        """The potential ``probe``, ``v(<node>)`` or ``v(<node>, <node>)``, crosses ``level`` ``"rising"``, ``"falling"``
        or ``"either"``."""
        return cls("cross", probe, number=level, direction=direction)

    def __eq__(self, other: object) -> bool:
        return isinstance(other, Wait) and self._parts == other._parts

    def __hash__(self) -> int:
        return hash(self._parts)

    def __repr__(self) -> str:
        kind, name, value, number, direction = self._parts
        arguments = {
            "equals": (name, value),
            "time": (number,),
            "cross": (name, number, direction),
        }.get(kind, (name,))
        return f"Wait.{kind}({', '.join(map(repr, arguments))})"


class _Arguments:
    """What the native session takes for the values of this module."""

    @staticmethod
    def at(at: object) -> object:
        """``START``, ``NOW`` or a number of seconds."""
        if isinstance(at, _At):
            return at._word
        if isinstance(at, (str, bool)):
            raise TypeError("at= takes piperine.START, piperine.NOW or a number of seconds")
        return float(at)

    @staticmethod
    def waits(waits: Wait | Iterable[Wait]) -> list[tuple[object, ...]]:
        """The waits in order; one ``Wait`` is a list of one."""
        given = [waits] if isinstance(waits, Wait) else list(waits)
        if not all(isinstance(wait, Wait) for wait in given):
            raise TypeError("run_until() waits for piperine.Wait values")
        return [wait._parts for wait in given]

    @staticmethod
    def sink(sink: object) -> tuple[Callable[..., None] | None, ...]:
        """The callables ``(row, record, progress, columns)`` the native session calls for ``sink``."""
        if sink is None:
            return (None, None, None, None)
        row = getattr(sink, "row", None)
        record = getattr(sink, "record", None)
        progress = getattr(sink, "progress", None)
        columns = getattr(sink, "columns", None)
        if row is None and record is None and progress is None and columns is None:
            raise TypeError("a sink has a row, record, progress or columns method")

        def recorded(native: object) -> None:
            record(Record._from_native(native))

        def progressed(time: float, microstep: int, stop: float, steps: int) -> None:
            progress(Progress(Instant(time, microstep), stop, steps))

        return (row, recorded if record is not None else None, progressed if progress is not None else None, columns)


__all__ = ["NOW", "START", "Instant", "Progress", "SessionState", "Stop", "Wait"]
