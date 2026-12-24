"""Typed failures of the Piperine host.

Every Rust ``Failure`` is raised as one of these exceptions. The exception keeps the Rust stage,
message and supplied code, the structured diagnostics in their order, and the uncoloured report
the command line writes for the same failure. ``str(error)`` is that report; the library never
prints it itself.
"""

from __future__ import annotations

from dataclasses import dataclass


@dataclass(frozen=True)
class Diagnostic:
    """One source diagnostic: its code, message and, when it has one, its source position."""

    code: str
    message: str
    file: str | None = None
    line: int | None = None
    column: int | None = None
    excerpt: str | None = None


class Failure(Exception):
    """The base of every failure a Piperine host raises."""

    def __init__(
        self,
        message: str,
        *,
        report: str,
        stage: str,
        code: str | None = None,
        diagnostics: tuple[Diagnostic, ...] | list[Diagnostic] = (),
    ) -> None:
        super().__init__(message)
        self.message = message
        self.report = report
        self.stage = stage
        self.code = code
        self.diagnostics: tuple[Diagnostic, ...] = tuple(diagnostics)

    def __str__(self) -> str:
        return self.report


class PackageError(Failure):
    """The package or a dependency broke a manifest rule, or could not be located."""


class DiagnosticsError(Failure):
    """A language stage (parse, resolve, typeck, elaborate) reported diagnostics."""


class RequestError(Failure):
    """A run request is malformed, or names no run it could choose."""


class NoRunError(Failure):
    """The named run does not exist, or a run must be named and none can be chosen."""


class HostError(Failure):
    """A host error with a code and no source span."""


class BackendError(Failure):
    """The compiler refused the design or could not build it."""


class SolverError(Failure):
    """An analysis failed in the solver."""


class IoError(Failure):
    """A file could not be read or written."""

    @classmethod
    def for_path(cls, path: object, error: OSError) -> IoError:
        """The ``IoError`` of a write that failed for ``path``, naming the path and the cause."""
        message = f"{path}: {error}"
        return cls(message, report=f"error: {message}\n", stage="io")


class CancelledError(Failure):
    """The run was cancelled through its ``CancelToken``."""


class StructureError(Failure):
    """The design of some points of a batch did not build; the code and the diagnostics are the cause's."""


class InfeasibleError(Failure):
    """An optimization ended with no candidate that meets every constraint, or a candidate's margin is not finite."""


__all__ = [
    "BackendError",
    "CancelledError",
    "Diagnostic",
    "DiagnosticsError",
    "Failure",
    "HostError",
    "InfeasibleError",
    "IoError",
    "NoRunError",
    "PackageError",
    "RequestError",
    "SolverError",
    "StructureError",
]
