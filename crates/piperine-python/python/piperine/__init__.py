"""The Python host of the Piperine simulator.

The native extension is :mod:`piperine._piperine`; this package is the typed facade over it.
"""

from . import _piperine
from .built import Built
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
from .metadata import AliasInfo, ItemInfo, Metadata, ParamInfo, PortInfo, SiteInfo, StreamInfo
from .project import Checked, Project
from .record import Record
from .session import AnalogCounts, NoiseReport, Session, StepCounts, TransientStatistics
from .source import NodeSource
from .table import Table
from .values import ABSENT, ExactFloat, Some
from .verdict import Verdict

__all__ = [
    "ABSENT",
    "AliasInfo",
    "AnalogCounts",
    "BackendError",
    "Built",
    "Checked",
    "Diagnostic",
    "DiagnosticsError",
    "ExactFloat",
    "Failure",
    "HostError",
    "IoError",
    "ItemInfo",
    "Metadata",
    "NoRunError",
    "NodeSource",
    "NoiseReport",
    "PackageError",
    "ParamInfo",
    "PortInfo",
    "Project",
    "Record",
    "RequestError",
    "Session",
    "SiteInfo",
    "StepCounts",
    "TransientStatistics",
    "Some",
    "SolverError",
    "StreamInfo",
    "Table",
    "Verdict",
    "__version__",
]

__version__ = _piperine.__version__
