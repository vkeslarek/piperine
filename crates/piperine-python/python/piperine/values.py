"""The values a cell or a record field can hold beyond Python's own scalars.

``ABSENT`` is the distinct singleton of an absent table cell; ``Some`` keeps the tag of an MSL
``Option`` apart from a plain value, so ``None``, ``Some(None)`` and ``ABSENT`` stay distinct;
``ExactFloat`` is the immutable exact binary128 value, carrying its format and bits rather than
going through a platform-dependent ``longdouble``.
"""

from __future__ import annotations

from dataclasses import dataclass


class _Absent:
    """The absent cell: no value of its own, which is not an unknown one."""

    __slots__ = ()

    def __repr__(self) -> str:
        return "ABSENT"

    def __str__(self) -> str:
        return "ABSENT"


ABSENT = _Absent()


@dataclass(frozen=True)
class Some:
    """An MSL ``Option`` holding a value; ``Some(None)`` is distinct from ``None``."""

    value: object

    def __str__(self) -> str:
        return f"Some({self.value!r})"


@dataclass(frozen=True)
class ExactFloat:
    """An exact ``f16``, ``f32`` or ``f128`` value: its format and IEEE 754 bit pattern."""

    format: str
    bits: int

    def __str__(self) -> str:
        return f"{self.format}:0x{self.bits:032x}"


__all__ = ["ABSENT", "ExactFloat", "Some"]
