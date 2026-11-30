"""Type information for the private native extension."""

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
