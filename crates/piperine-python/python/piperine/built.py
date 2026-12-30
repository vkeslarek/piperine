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
    #: Why the build was linked by the compiler's own linker; ``None`` when the system's linked it or nothing was built.
    own_linker: str | None = None

    @classmethod
    def _from_native(cls, built: tuple[str, object | None, str | None]) -> Built:
        """Wrap the native ``(kind, source, own_linker)`` triple."""
        kind, source, own_linker = built
        return cls(kind, Path(source) if source is not None else None, own_linker)


__all__ = ["Built"]
