"""The gradients of a run with the key ``gradients``: the derivative of each real field of each record with respect to each
param asked, as the Rust host's ``Gradients``.

A derivative that does not exist is a :class:`NoGradient` in the place of the number, never 0 or NaN.
"""

from __future__ import annotations

from collections.abc import Iterator
from dataclasses import dataclass


@dataclass(frozen=True)
class NoGradient:
    """Why a derivative does not exist: ``code`` is ``E0807`` (a grazing crossing, named by ``cross`` and ``time``), ``E0808``
    (``event`` appears, disappears or changes its order, or whether it does cannot be told) or ``P0010`` (the run does not carry the
    derivative: of ``what``, of ``what`` through a cast to another float, or, with no name, for the reason ``message`` gives)."""

    code: str
    message: str
    cross: str | None
    time: float | None
    event: str | None
    what: str | None


@dataclass(frozen=True)
class Gradient:
    """The derivative of one ``field`` of one record, of ``stream``, ``instance`` and ``time``, with respect to ``param``. At a
    point of a ``dc`` sweep ``time`` is ``None`` and ``point`` is the swept param and its value."""

    stream: str
    instance: str
    time: float | None
    field: str
    param: str
    value: float | NoGradient
    point: tuple[str, float] | None = None


@dataclass(frozen=True)
class Gradients:
    """The derivatives of a run: ``entries`` in the order the run gives its records, then the fields, then the params asked, and
    ``signal_columns``, the names of the ``d(<signal>)/d(<param>)`` columns of its table. Iterating gives the entries."""

    entries: tuple[Gradient, ...]
    signal_columns: tuple[str, ...]

    def __iter__(self) -> Iterator[Gradient]:
        return iter(self.entries)

    def __len__(self) -> int:
        return len(self.entries)

    @classmethod
    def _from_native(cls, sections: tuple[object, ...]) -> Gradients:
        """The gradients of the native ``(entries, signal_columns)``."""
        entries, columns = sections
        return cls(
            tuple(
                Gradient(stream, instance, time, field, param, value if reason is None else NoGradient(*reason), point)
                for stream, instance, time, point, field, param, value, reason in entries
            ),
            tuple(columns),
        )


__all__ = ["Gradient", "Gradients", "NoGradient"]
