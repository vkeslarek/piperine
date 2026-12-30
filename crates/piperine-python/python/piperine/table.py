"""Typed result tables: named columns, read-only NumPy snapshots and typed Python values.

A homogeneous numeric column is one contiguous NumPy array of the matching dtype, its bits
preserved; every other column is an object array of typed values. The table owns its snapshot,
so it and its arrays stay valid after the session closes.
"""

from __future__ import annotations

import csv
from os import PathLike
from pathlib import Path

import numpy as np

from . import _piperine
from .errors import IoError
from .record import Record
from .values import ABSENT, ExactFloat

_DTYPES = {
    "f64": np.dtype("<f8"),
    "f32": np.dtype("<f4"),
    "f16": np.dtype("<f2"),
    "bool": np.dtype("?"),
    "i64": np.dtype("<i8"),
    "u64": np.dtype("<u8"),
}


class Table:
    """The result of one analysis: columns in order and typed cells in row order."""

    def __init__(self, native: _piperine._Table, records: tuple[Record, ...] = ()) -> None:
        self._native = native
        self._records = records

    @property
    def records(self) -> list[Record]:
        """The records of the analysis of this table when ``Session.analyze_here`` gave it; empty for every other
        table, whose run keeps them in ``Session.records``."""
        return list(self._records)

    @classmethod
    def _snapshot(cls, kind: str, payload: object) -> np.ndarray:
        """The read-only NumPy snapshot of one column of ``kind``."""
        dtype = _DTYPES.get(kind)
        if dtype is not None:
            array = np.frombuffer(payload, dtype=dtype).copy()
        else:
            values = payload
            array = np.empty(len(values), dtype=object)
            for index, value in enumerate(values):
                array[index] = value
        array.setflags(write=False)
        return array

    @property
    def columns(self) -> tuple[str, ...]:
        """The column names, in order."""
        return tuple(self._native.columns)

    @property
    def fast_step(self) -> float | None:
        """The fast step of the fast run whose table this is, in seconds; ``None`` for any other."""
        return self._native.fast_step

    @property
    def row_count(self) -> int:
        """The number of rows."""
        return self._native.row_count

    def __len__(self) -> int:
        return self._native.row_count

    def __getitem__(self, name: str) -> np.ndarray:
        """The one column named ``name``; a missing or ambiguous name is a ``KeyError``."""
        columns = self.columns
        matches = [index for index, column in enumerate(columns) if column == name]
        if len(matches) != 1:
            reason = "missing" if not matches else "ambiguous"
            raise KeyError(f"{reason} column {name!r}: the columns are {list(columns)!r}")
        return self.column(matches[0])

    def column(self, index: int) -> np.ndarray:
        """The column at ``index``, addressed by position; a negative index counts from the last column."""
        count = len(self.columns)
        if not -count <= index < count:
            raise IndexError(f"column index {index} is out of range: the table has {count} columns")
        index %= count
        kind, payload = self._native.column(index)
        return Table._snapshot(kind, payload)

    def _cell(self, row: int, column: int) -> object:
        """The typed cell at ``row``, ``column``."""
        return self._native.cell(row, column)

    def _kind(self, index: int) -> str:
        """The native column kind at ``index``."""
        return self._native.kind(index)

    def _expanded(self) -> Table:
        """The table with each composite column replaced by one column per leaf."""
        return Table(self._native.expanded(True))

    @staticmethod
    def _csv_text(value: object) -> str:
        """One typed cell as Python's CSV text: exact, without narrowing, and ``ABSENT`` empty."""
        if value is ABSENT:
            return ""
        if isinstance(value, bool):
            return "true" if value else "false"
        if isinstance(value, ExactFloat):
            return str(value)
        if isinstance(value, np.floating):
            return repr(float(value))
        if isinstance(value, np.integer):
            return str(int(value))
        if isinstance(value, (int, float)):
            return repr(value) if isinstance(value, float) else str(value)
        if isinstance(value, str):
            return value
        raise ValueError(f"the cell {value!r} has no CSV text")

    def to_csv(self, path: str | PathLike[str]) -> None:
        """Write the table as Python-side CSV: no rerun, no CLI byte-parity claim."""
        target = Path(path)
        table = self._expanded()
        try:
            with target.open("w", encoding="utf-8", newline="") as handle:
                writer = csv.writer(handle)
                writer.writerow(table.columns)
                for row in range(len(table)):
                    writer.writerow([Table._csv_text(table._cell(row, column)) for column in range(len(table.columns))])
        except OSError as error:
            raise IoError.for_path(target, error) from error

    def to_pandas(self):
        """The table as a pandas ``DataFrame``, preserving columns, order and exact objects."""
        try:
            import pandas
        except ImportError as error:
            raise ImportError("to_pandas() needs the `pandas` package: install pandas") from error
        names = list(self.columns)
        if not names:
            return pandas.DataFrame()
        series = []
        for index, name in enumerate(names):
            array = self.column(index)
            series.append(pandas.Series(array, name=name, dtype=object) if array.dtype == object else pandas.Series(array, name=name))
        return pandas.concat(series, axis=1)

    def to_polars(self):
        """The table as a Polars ``DataFrame``; duplicate names are refused, never renamed or lost."""
        try:
            import polars
        except ImportError as error:
            raise ImportError("to_polars() needs the `polars` package: install polars") from error
        names = list(self.columns)
        duplicated = sorted({name for name in names if names.count(name) > 1})
        if duplicated:
            raise ValueError(f"to_polars() cannot represent duplicate column names {duplicated!r} losslessly")
        series = []
        for index, name in enumerate(names):
            array = self.column(index)
            if array.dtype == object:
                series.append(polars.Series(name, array.tolist(), dtype=polars.Object))
            else:
                series.append(polars.Series(name, array))
        return polars.DataFrame(series)

    def plot(self):
        """Plot the numeric columns with Matplotlib: the first is x, the rest are labelled series."""
        try:
            import matplotlib.pyplot as pyplot
        except ImportError as error:
            raise ImportError("table.plot() needs the `piperine[plot]` extra: install matplotlib") from error
        numeric = [index for index in range(len(self.columns)) if self._kind(index) in ("f64", "f32", "f16", "i64", "u64")]
        if len(numeric) < 2:
            raise ValueError(f"table.plot() needs two numeric columns, found {len(numeric)} in {list(self.columns)!r}")
        names = self.columns
        x_values = np.asarray(self.column(numeric[0]), dtype=np.float64)
        _, axes = pyplot.subplots()
        for index in numeric[1:]:
            axes.plot(x_values, np.asarray(self.column(index), dtype=np.float64), label=names[index])
        axes.set_xlabel(names[numeric[0]])
        axes.legend()
        return axes

    def __repr__(self) -> str:
        return f"Table(columns={list(self.columns)!r}, rows={len(self)})"


__all__ = ["Table"]
