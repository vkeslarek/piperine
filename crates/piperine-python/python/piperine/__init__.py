"""The Python host of the Piperine simulator.

The native extension is :mod:`piperine._piperine`; this package is the typed facade over it.
"""

from . import _piperine
from .errors import (
    BackendError,
    Diagnostic,
    DiagnosticsError,
    Failure,
    HostError,
    IoError,
    NoRunError,
    PackageError,
    RequestError,
    SolverError,
)
from .project import Checked, Project
from .session import Session

__all__ = [
    "BackendError",
    "Checked",
    "Diagnostic",
    "DiagnosticsError",
    "Failure",
    "HostError",
    "IoError",
    "NoRunError",
    "PackageError",
    "Project",
    "RequestError",
    "Session",
    "SolverError",
    "__version__",
]

__version__ = _piperine.__version__
