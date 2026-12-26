"""The seven historical twins: the Python typed tables are the Rust host's typed tables, value for value.

The requests are the twins' own commands (``piperine-cli/tests/twins.rs``). The oracle is
``twins_typed/<twin>.typed``, written by the Rust host from its typed ``Table`` at full precision (a real as
the shortest text that reads back to the same bits) and held to the Rust host by
``crates/piperine-api/tests/host/twins.rs``. The comparison is exact: the same solver gives the same bits, and the
reverse-bias currents of ``diode_rev`` (about 1e-12 A) leave no room for a tolerance. Records are counted too.
The CLI's six-digit text is the Rust host's rendering, not the oracle (MD-89).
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


ORACLES = Path(__file__).with_name("twins_typed")


def oracle(name: str) -> tuple[list[str], list[list[str]], int]:
    """The Rust host's columns, rows and record count of a twin, from its ``.typed`` file."""
    lines = (ORACLES / f"{name}.typed").read_text().splitlines()
    kind, count = lines[-1].split("\t")
    assert kind == "records"
    return lines[0].split("\t"), [line.split("\t") for line in lines[1:-1]], int(count)


@pytest.mark.parametrize(("name", "overrides"), TWINS, ids=[name for name, _ in TWINS])
def test_a_twin_matches_the_rust_host_values(repository: Path, name: str, overrides: dict[str, object]) -> None:
    columns, rows, record_count = oracle(name)
    session = piperine.Session(repository / "tests" / "e2e" / "twins" / f"{name}.msl", **overrides)
    table = session.run()
    assert list(table.columns) == columns
    assert len(table) == len(rows)
    assert len(session.records) == record_count
    for column, title in enumerate(columns):
        values = table[title].tolist()
        wanted = [row[column] for row in rows]
        if title == "signal":
            assert values == wanted
            continue
        for row, (got, text) in enumerate(zip(values, wanted)):
            assert got == float(text), f"{name}: {title} row {row}: {got!r} is not the Rust host's {text}"


def test_the_oracle_resolves_the_reverse_currents_a_loose_tolerance_would_hide() -> None:
    """``diode_rev`` currents are about 1e-12 A: a Python value of 1.5e-12 is not the Rust host's 1.0099999999989898e-12.
    At -1 V the closed form is IS + gmin * 1 V = 1e-14 + 1e-12 A, which is 1.01e-12."""
    _, rows, _ = oracle("diode_rev")
    assert float(rows[0][1]) == 1.0099999999989898e-12
    assert float(rows[0][1]) != 1.5e-12
    assert float(rows[1][1]) != 1.2e-12
