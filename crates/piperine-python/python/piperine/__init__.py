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

__all__ = [
    "BackendError",
    "Diagnostic",
    "DiagnosticsError",
    "Failure",
    "HostError",
    "IoError",
    "NoRunError",
    "PackageError",
    "RequestError",
    "SolverError",
    "__version__",
]

__version__ = _piperine.__version__
