"""The node source a top's node port takes before a run.

A source is the Rust ``NodeSource``: a DC value, an optional AC magnitude and phase in radians,
and the corners of a piecewise-linear waveform. A run that starts with an undriven node port is
refused; there is no implicit voltage source.
"""

from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass, replace

from . import _piperine


@dataclass(frozen=True)
class NodeSource:
    """A potential source between one node port and ground: DC, AC and PWL corners."""

    dc: float
    ac: tuple[float, float] | None = None
    corners: tuple[tuple[float, float], ...] = ()

    def with_ac(self, magnitude: float, phase: float) -> NodeSource:
        """The same source with the AC stimulus ``magnitude`` at ``phase`` radians."""
        return replace(self, ac=(magnitude, phase))

    def with_corners(self, corners: Iterable[tuple[float, float]]) -> NodeSource:
        """The same source with the piecewise-linear waveform through ``corners``."""
        return replace(self, corners=tuple(tuple(corner) for corner in corners))

    def _to_native(self) -> _piperine._NodeSource:
        """The native mirror of this source."""
        return _piperine._NodeSource(self.dc, self.ac, list(self.corners))

    @classmethod
    def _from_native(cls, native: _piperine._NodeSource) -> NodeSource:
        """Wrap the native mirror of one source."""
        return cls(native.dc, native.ac, tuple(native.corners))


__all__ = ["NodeSource"]
