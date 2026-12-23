"""Projects: opening a package or a lone file, checking it and compiling its design.

The native class is the private mirror of ``Project``; this module is its Python facade. A
single check failure is raised as its mapped :class:`piperine.Failure`; several are raised as a
Python :class:`ExceptionGroup`, preserving their order and individual codes.
"""

from __future__ import annotations

from dataclasses import dataclass
from os import PathLike
from pathlib import Path

from . import _piperine
from .built import Built


@dataclass(frozen=True)
class Checked:
    """What a passing check covered: the package, its crates and runs, and whether it was typed."""

    package: str
    crates: int
    runs: int
    typed: bool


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
        return Checked(checked.package, checked.crates, checked.runs, checked.typed)

    def compile(self, run: str | None = None, **overrides: object) -> CompiledDesign:
        """Build the design of ``run`` (or the sole package run) once, with the keyword overrides over the request."""
        return CompiledDesign(self._native.compile(run, overrides))

    def session(self, run: str | None = None, **overrides: object):
        """Select ``run`` (or the sole package run) and open it with the keyword overrides."""
        from .session import Session

        return Session._from_native(self._native.session(run, overrides))

    def __repr__(self) -> str:
        return f"Project(name={self.name!r}, runs={self.runs!r})"
