"""The seven historical twins: the Python typed tables match the Rust host's golden values.

The requests are the twins' own commands (``piperine-cli/tests/twins.rs``); the oracle is each
twin's ``.stdout``, written by the Rust host. Columns, row count, ordering and every typed value
are compared; the CLI's six-digit text is the Rust host's rendering, not a Python byte target
(MD-89).
"""

from __future__ import annotations

from pathlib import Path

import pytest

import piperine

TWINS = [
    ("divider", {"analysis": "op"}),
    ("isrc_r", {"analysis": "op"}),
    ("diode_series", {"analysis": "op"}),
    (
        "diode_iv",
        {"analysis": "dc", "sweep": "v1.dc", "from": -1.0, "to": 0.8, "step": 0.05, "print": ["i(v1)"]},
    ),
    (
        "diode_rev",
        {"analysis": "dc", "sweep": "v1.dc", "from": -1.0, "to": -20.0, "step": -1.0, "print": ["i(v1)"]},
    ),
    ("ac_rc", {"analysis": "ac", "from": 1e3, "to": 10e6, "per_decade": 10, "print": ["out"]}),
    (
        "tran_rc",
        {"analysis": "transient", "stop": 10e-6, "max_step": 1e-8, "print_step": 1e-7, "print": ["out"]},
    ),
]


def golden(path: Path) -> tuple[list[str], list[list[str]]]:
    """The Rust host's columns and rows of a twin's stdout."""
    lines = [line for line in path.read_text().splitlines() if line.strip()]
    return lines[0].split(), [line.split() for line in lines[1:]]


@pytest.mark.parametrize(("name", "overrides"), TWINS, ids=[name for name, _ in TWINS])
def test_a_twin_matches_the_rust_host_values(repository: Path, name: str, overrides: dict[str, object]) -> None:
    columns, rows = golden(repository / "tests" / "e2e" / "twins" / f"{name}.stdout")
    session = piperine.Session(repository / "tests" / "e2e" / "twins" / f"{name}.msl", **overrides)
    table = session.run()
    assert list(table.columns) == columns
    assert len(table) == len(rows)
    for column, title in enumerate(columns):
        values = table[title].tolist()
        wanted = [row[column] for row in rows]
        if title == "signal":
            assert values == wanted
            continue
        for row, (got, golden_text) in enumerate(zip(values, wanted)):
            assert got == pytest.approx(float(golden_text), rel=2e-5, abs=1e-12), f"{name}: {title} row {row}"
