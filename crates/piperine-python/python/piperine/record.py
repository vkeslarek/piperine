"""Records: one ``emit`` the Rust sink delivered, with its typed fields in source order."""

from __future__ import annotations

from dataclasses import dataclass

from . import _piperine


@dataclass(frozen=True)
class Record:
    """One record as the solver delivered it: when, where, its ordered fields and its analysis."""

    #: The simulation time in seconds; ``None`` at a point of a ``dc`` sweep, which ``point`` names.
    time: float | None
    microstep: int
    instance: str
    stream: str
    fields: tuple[tuple[str, object], ...]
    iteration: int | None
    analysis: str | None
    #: The swept param and its value, for a record of a ``dc`` sweep.
    point: tuple[str, float] | None = None

    @classmethod
    def _from_native(cls, native: _piperine._Record) -> Record:
        """Wrap the native mirror of one delivered record."""
        return cls(native.time, native.microstep, native.instance, native.stream, tuple(native.fields), native.iteration, native.analysis, native.point)

    def field(self, name: str) -> object:
        """The value of the field ``name``; a missing field is a ``KeyError`` naming it."""
        for field, value in self.fields:
            if field == name:
                return value
        raise KeyError(name)


__all__ = ["Record"]
