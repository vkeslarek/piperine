"""The selected backend and how a session's design was built.

``Backend`` names the two existing backends exactly as the Rust host does: ``interp`` (the
reference interpreter's supported subset) and ``rust`` (the generated Rust compiled by ``rustc``).
``Built`` reports whether the design was compiled now, found in the cache, or interpreted, and
the generated source when there is one.
"""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from . import _piperine


class Backend(str):
    """A backend name: ``interp`` or ``rust``, validated as the Rust host validates it."""

    INTERPRETER = "interp"
    RUST = "rust"
    ALL = (INTERPRETER, RUST)

    def __new__(cls, name: str) -> Backend:
        if name not in cls.ALL:
            raise ValueError(f"unknown backend {name!r}: the backends are `interp` and `rust`")
        return super().__new__(cls, name)

    @classmethod
    def parse(cls, text: str) -> Backend:
        """The backend ``text`` names; an unknown name is the Rust ``RequestError(P0010)``."""
        return cls(_piperine._Backend.parse(text))

    @property
    def name(self) -> str:
        """The name a user writes."""
        return str(self)


@dataclass(frozen=True)
class Built:
    """How a session's design was built: ``compiled``, ``cached`` or ``interpreted``."""

    kind: str
    source: Path | None

    @classmethod
    def _from_native(cls, built: tuple[str, object | None]) -> Built:
        """Wrap the native ``(kind, source)`` pair."""
        kind, source = built
        return cls(kind, Path(source) if source is not None else None)


__all__ = ["Backend", "Built"]
