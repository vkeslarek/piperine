"""CSV export with Python's ``csv``, over the typed table.

Python-side presentation only: the export expands composites and keeps absence, but it makes no
claim to match the CLI's CSV bytes (MD-89). A write failure is ``IoError`` naming the path; the
export never reruns the analysis.
"""

from __future__ import annotations

import csv
import math
from pathlib import Path

import numpy as np
import pytest

import piperine

from conftest import write_project
from test_table import TYPED_RUN, TYPED_SOURCE

EXPECTED_HEADER = (
    "time",
    "Top.f16v",
    "Top.f32v",
    "Top.f128v",
    "Top.big",
    "Top.wide",
    "Top.nan",
    "Top.mode",
    "Top.pair.a",
    "Top.pair.b",
    "Top.opt.some",
    "Top.opt.value",
    "Top.nested.some",
    "Top.nested.value.some",
    "Top.tx",
    "Top.tx.Data.n",
    "Top.text",
)


@pytest.fixture(scope="module")
def csv_table(tmp_path_factory: pytest.TempPathFactory) -> piperine.Table:
    """The typed fixture run, detached from its closed session."""
    package = write_project(tmp_path_factory.mktemp("csv"), "csv", TYPED_RUN, {"src/lib.msl": TYPED_SOURCE})
    session = piperine.Project.open(package).session("main", params={"Top.nan": float("nan")})
    table = session.run()
    session.close()
    return table


def parse_cell(text: str, cell: object) -> object:
    """The typed cell a CSV text denotes, read from the original cell's kind."""
    if cell is piperine.ABSENT:
        assert text == ""
        return piperine.ABSENT
    if isinstance(cell, bool):
        assert text in ("true", "false")
        return text == "true"
    if isinstance(cell, piperine.ExactFloat):
        format_name, bits = text.split(":", 1)
        return piperine.ExactFloat(format_name, int(bits, 16))
    if isinstance(cell, np.floating):
        return type(cell)(float(text))
    if isinstance(cell, float):
        return float(text)
    if isinstance(cell, int):
        return int(text)
    if isinstance(cell, str):
        return text
    raise AssertionError(f"no CSV spelling is known for {cell!r}")


def same_cell(parsed: object, cell: object) -> bool:
    """Whether the parsed cell is the original typed cell, NaN included."""
    if isinstance(cell, float) and math.isnan(cell):
        return isinstance(parsed, float) and math.isnan(parsed)
    return parsed == cell


def test_csv_expands_composites_keeps_types_and_never_reruns(
    csv_table: piperine.Table, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def refused(*args: object, **kwargs: object) -> None:
        raise AssertionError("to_csv must not run the session")

    monkeypatch.setattr(piperine.Session, "run", refused)
    first = tmp_path / "first.csv"
    second = tmp_path / "second.csv"
    csv_table.to_csv(first)
    csv_table.to_csv(second)
    assert first.read_bytes() == second.read_bytes()

    with first.open(newline="", encoding="utf-8") as handle:
        rows = list(csv.reader(handle))
    assert tuple(rows[0]) == EXPECTED_HEADER
    assert len(rows) == 3
    expanded = csv_table._expanded()
    assert tuple(expanded.columns) == EXPECTED_HEADER
    for row_index, row in enumerate(rows[1:]):
        assert len(row) == len(EXPECTED_HEADER)
        for column_index, text in enumerate(row):
            cell = expanded._cell(row_index, column_index)
            assert same_cell(parse_cell(text, cell), cell), (row_index, EXPECTED_HEADER[column_index], text, cell)

    first_row = rows[1]
    assert first_row[2] == "0.10000000149011612"
    assert first_row[3] == "f128:0x3ffb999999999999999999999999999a"
    assert first_row[5] == "-123456789012345678901234567"
    assert first_row[8] == "7" and first_row[9] == "true"
    assert first_row[10] == "false"
    assert first_row[11] == ""
    assert first_row[12] == "true" and first_row[13] == "false"
    assert first_row[14] == "Idle"
    assert first_row[15] == ""
    assert first_row[16] == "1010"
    # The typed values are the parity oracle; this text is Python's presentation and is not
    # required to match the CLI's six-digit scientific CSV bytes (MD-89).
    assert first_row[2] != "1.000000e-1"
    assert first_row[3] != "1.000000e-1"


def test_a_write_failure_is_io_error_naming_the_path(csv_table: piperine.Table, tmp_path: Path) -> None:
    missing = tmp_path / "missing" / "out.csv"
    with pytest.raises(piperine.IoError) as raised:
        csv_table.to_csv(missing)
    assert raised.value.stage == "io"
    assert raised.value.code is None
    assert str(missing) in raised.value.message
    assert str(missing) in str(raised.value)
