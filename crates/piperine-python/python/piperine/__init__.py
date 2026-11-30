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
from .record import Record
from .session import Session
from .table import Table
from .values import ABSENT, ExactFloat, Some
from .verdict import Verdict

__all__ = [
    "ABSENT",
    "BackendError",
    "Checked",
    "Diagnostic",
    "DiagnosticsError",
    "ExactFloat",
    "Failure",
    "HostError",
    "IoError",
    "NoRunError",
    "PackageError",
    "Project",
    "Record",
    "RequestError",
    "Session",
    "Some",
    "SolverError",
    "Table",
    "Verdict",
    "__version__",
]

__version__ = _piperine.__version__
