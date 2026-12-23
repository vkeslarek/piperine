"""The Python host of the Piperine simulator.

The native extension is :mod:`piperine._piperine`; this package is the typed facade over it.
"""

from . import _piperine
from .batch import Axis, Distribution, Draw, MonteCarloReport, OptimizeReport, PointResult, SweptReport, normal, uniform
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
from .metadata import AliasInfo, Metadata, ParamInfo, PortInfo, StreamInfo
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
    "Axis",
    "BackendError",
    "Built",
    "CancelToken",
    "CancelledError",
    "Checked",
    "CompiledDesign",
    "Diagnostic",
    "DiagnosticsError",
    "Distribution",
    "Draw",
    "ExactFloat",
    "Failure",
    "HostError",
    "InfeasibleError",
    "IoError",
    "Metadata",
    "MonteCarloReport",
    "NoRunError",
    "NodeSource",
    "NoiseReport",
    "OptimizeReport",
    "Outcome",
    "PackageError",
    "ParamInfo",
    "PointResult",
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
    "SweptReport",
    "Table",
    "Verdict",
    "__version__",
    "normal",
    "uniform",
]

__version__ = _piperine.__version__
