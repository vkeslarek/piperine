"""How a session's design was built.

``Built`` reports whether the design was compiled now or found in the cache, and the generated
source.
"""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class Built:
    """How a session's design was built: ``compiled`` or ``cached``."""

    kind: str
    source: Path | None

    @classmethod
    def _from_native(cls, built: tuple[str, object | None]) -> Built:
        """Wrap the native ``(kind, source)`` pair."""
        kind, source = built
        return cls(kind, Path(source) if source is not None else None)


__all__ = ["Built"]
