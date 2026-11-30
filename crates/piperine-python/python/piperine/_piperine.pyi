"""Type information for the private native extension."""

from os import PathLike
from typing import Any

__version__: str

class _FailureMap:
    """The native mapping from a failure description to a typed Python exception."""

    @staticmethod
    def map(parts: dict[str, Any]) -> Any: ...
    @staticmethod
    def map_all(parts: list[dict[str, Any]]) -> list[Any]: ...
    @staticmethod
    def backend(message: str) -> Any: ...

class _Checked:
    """What a passing check covered."""

    @property
    def package(self) -> str: ...
    @property
    def crates(self) -> int: ...
    @property
    def runs(self) -> int: ...
    @property
    def typed(self) -> bool: ...

class _Project:
    """The native project mirror."""

    @staticmethod
    def open(path: str | PathLike[str]) -> _Project: ...
    @property
    def name(self) -> str: ...
    @property
    def directory(self) -> str: ...
    @property
    def runs(self) -> list[str]: ...
    def check(self) -> _Checked: ...
