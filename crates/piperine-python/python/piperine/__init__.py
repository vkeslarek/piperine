"""The Python host of the Piperine simulator.

The native extension is :mod:`piperine._piperine`; this package is the typed facade over it.
"""

from . import _piperine
from .built import Built
from .cancel import CancelToken
from .errors import (
    BackendError,
    CancelledError,
    Diagnostic,
    DiagnosticsError,
    Failure,
    HostError,
    InfeasibleError,
    IoError,
    NoRunError,
    PackageError,
    RequestError,
    SolverError,
    StructureError,
)
from .fourier import Fourier, FourierTable, Harmonic
from .metadata import AliasInfo, Metadata, OperatingPointVariableInfo, ParamInfo, PortInfo, StreamInfo
from .project import Checked, CompiledDesign, Project
from .record import Record
from .session import AnalogCounts, NoiseReport, Outcome, Session, StepCounts, TransientStatistics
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
    "CancelToken",
    "CancelledError",
    "Checked",
    "CompiledDesign",
    "Diagnostic",
    "DiagnosticsError",
    "ExactFloat",
    "Failure",
    "Fourier",
    "FourierTable",
    "Harmonic",
    "HostError",
    "InfeasibleError",
    "IoError",
    "Metadata",
    "NoRunError",
    "OperatingPointVariableInfo",
    "NodeSource",
    "NoiseReport",
    "Outcome",
    "PackageError",
    "ParamInfo",
    "PortInfo",
    "Project",
    "Record",
    "RequestError",
    "Session",
    "StepCounts",
    "TransientStatistics",
    "Some",
    "SolverError",
    "StreamInfo",
    "StructureError",
    "Table",
    "Verdict",
    "__version__",
]

__version__ = _piperine.__version__
