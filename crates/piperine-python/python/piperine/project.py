"""Projects: opening a package or a lone file and checking it.

The native class is the private mirror of ``ApiProject``; this module is its Python facade. A
single check failure is raised as its mapped :class:`piperine.Failure`; several are raised as a
Python :class:`ExceptionGroup`, preserving their order and individual codes.
"""

from __future__ import annotations

from dataclasses import dataclass
from os import PathLike
from pathlib import Path

from . import _piperine


@dataclass(frozen=True)
class Checked:
    """What a passing check covered: the package, its crates and runs, and whether it was typed."""

    package: str
    crates: int
    runs: int
    typed: bool
    warnings: tuple[str, ...]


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
        return Checked(checked.package, checked.crates, checked.runs, checked.typed, tuple(checked.warnings))

    def session(self, run: str | None = None, **overrides: object):
        """Select ``run`` (or the sole package run) and open it with the keyword overrides."""
        from .session import Session

        return Session._from_native(self._native.session(run, overrides))

    def __repr__(self) -> str:
        return f"Project(name={self.name!r}, runs={self.runs!r})"
