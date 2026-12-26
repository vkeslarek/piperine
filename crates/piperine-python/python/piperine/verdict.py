"""Verdicts: the Rust `Verdict` of a completed run, with its checks, failures, fatal, targets and covers."""

from __future__ import annotations

from dataclasses import dataclass

from . import _piperine
from .record import Record


@dataclass(frozen=True)
class Verdict:
    """The outcome of a completed run; ``checks`` and ``failed`` are of its ``checks`` records that carry a ``pass``, a
    ``require`` among them; a target's margin and a cover's hits are no checks and never fail a run.

    ``targets`` pairs the full path of each target, its instance's and its name (``Top.mon.gain``), with its last margin."""

    passed: bool
    checks: int
    failed: tuple[Record, ...]
    fatal: Record | None
    targets: tuple[tuple[str, float], ...]
    covers: tuple[tuple[str, int], ...]

    @classmethod
    def _from_native(cls, native: _piperine._Verdict) -> Verdict:
        """Wrap the native mirror of one completed run's verdict."""
        fatal = native.fatal
        return cls(
            native.passed,
            native.checks,
            tuple(Record._from_native(record) for record in native.failed),
            Record._from_native(fatal) if fatal is not None else None,
            tuple(native.targets),
            tuple(native.covers),
        )


__all__ = ["Verdict"]
