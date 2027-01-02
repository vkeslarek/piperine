"""The Fourier tables of a run, and the same computation over any table.

The values are the Rust host's ``FourierTable`` and ``Harmonic``; a value the Rust host leaves
undefined (no fundamental) is ``float("nan")``. ``Fourier.of`` is the Rust function the run key
``fourier`` itself calls.
"""

from __future__ import annotations

from dataclasses import dataclass

from . import _piperine
from .table import Table


@dataclass(frozen=True)
class Harmonic:
    """One row of a Fourier table: index 0 is the mean, ``k`` the ``k``th harmonic; phases are degrees against a sine."""

    index: int
    frequency: float
    magnitude: float
    phase: float
    normalized_magnitude: float
    normalized_phase: float


@dataclass(frozen=True)
class FourierTable:
    """The harmonics of one signal, with ``thd``, ``hd2`` and ``hd3`` in percent of the fundamental."""

    signal: str
    harmonics: tuple[Harmonic, ...]
    thd: float
    hd2: float
    hd3: float

    @classmethod
    def _from_native(cls, sections: tuple[str, list[tuple[int, float, float, float, float, float]], float, float, float, str | None]) -> FourierTable:
        """Wrap the sections of one native Fourier table."""
        signal, rows, thd, hd2, hd3, _ = sections
        return cls(signal, tuple(Harmonic(*row) for row in rows), thd, hd2, hd3)


class Fourier:
    """The Fourier computation over a table whose first column is the time."""

    @staticmethod
    def of(table: Table, signal: str, fundamental: float, harmonics: int = 9) -> FourierTable:
        """The table of the column ``signal`` over the last period of ``fundamental`` hertz, rows 0 to ``harmonics``."""
        return FourierTable._from_native(_piperine._Fourier.of(table._native, signal, fundamental, harmonics))


__all__ = ["Fourier", "FourierTable", "Harmonic"]
