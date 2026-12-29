"""Typed result tables: columns, NumPy snapshots, exact values and column addressing.

The typed fixture is one transient run whose table carries every row of the value contract: an
integer past ``2**53``, a wide signed integer, exact ``f16``/``f32``/``f128`` bits, text, a named
struct, a payload enum, ``None``, ``Some(None)``, ``ABSENT`` and NaN. A second run with no rows
covers empty, missing and ambiguous columns. All arrays are read-only snapshots that outlive the
closed session.
"""

from __future__ import annotations

from pathlib import Path

import numpy as np
import pytest

import piperine

from conftest import write_project

TYPED_SOURCE = r"""
pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }

#[derive(Repr, PartialEq)]
struct Pair { a: u8, b: bool }
#[derive(Repr, PartialEq)]
enum Mode { Idle, Regulate }
#[derive(Repr, PartialEq)]
enum Tx { Idle, Data { n: u3 } }

module Top() {
    f16v: f16 = 1.5;
    f32v: f32 = 0.1;
    f128v: f128 = 0.1;
    big: u64 = 9007199254740993;
    wide: Int<100> = -123456789012345678901234567;
    nan: f64 = 0.0;
    signal mode: Bit<Mode> = Mode::Regulate;
    signal pair: Bit<Pair> = Pair { a: 7, b: true };
    signal opt: Bit<Option<f64>> = None;
    signal nested: Bit<Option<Option<f64>>> = Some(None);
    signal tx: Bit<Tx> = Tx::Idle;
    signal text: Bit<Logic<4>> = Logic::from(0b1010u4);
    signal x: Electrical;
    let v1 = Vsource(x, gnd);
    let r1 = Resistor(x, gnd) { r: 1k };
}
"""

TYPED_RUN = """
[run.main]
analysis = "transient"
stop = 1e-6
max_step = 1e-7
print_step = 1e-6
print = [
    "Top.f16v", "Top.f32v", "Top.f128v", "Top.big", "Top.wide", "Top.nan",
    "mode", "pair", "opt", "opt.Some.0", "nested", "tx", "tx.Data.n", "text",
]
"""

EMPTY_SOURCE = """
pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Stopper() {}
digital for Stopper { on init() { finish(); } }
module Top() {
    signal a: Electrical;
    let v1 = Vsource(a, gnd);
    let r1 = Resistor(a, gnd) { r: 1k };
    let s = Stopper();
}
"""

EMPTY_RUN = """
[run.main]
analysis = "transient"
stop = 1e-6
from = 5e-7
max_step = 1e-7
print_step = 1e-6
top = "Top"
print = ["a", "a"]
"""

REMAINING_SOURCE = r"""
#[derive(Repr, PartialEq)]
enum Tx { Idle, Data { n: u3 } }
module Top() {
    flag: bool = true;
    maxu: u64 = 0xFFFFFFFFFFFFFFFF;
    signal tup: Bit<(u8, bool)> = (9, true);
    signal arr: Bit<[u8; 3]> = [1, 2, 3];
    signal tx: Bit<Tx> = Tx::Data { n: 5 };
}
"""

REMAINING_RUN = """
[run.main]
analysis = "transient"
stop = 1e-6
max_step = 1e-7
print_step = 1e-6
print = ["Top.flag", "Top.maxu", "tup", "arr", "tx"]
"""

F128_ZERO_POINT_ONE = 0x3FFB999999999999999999999999999A
WIDE_NEGATIVE = -123456789012345678901234567
PAST_TWO_POW_53 = 9007199254740993
MAX_U64 = 18446744073709551615


@pytest.fixture(scope="module")
def typed_table(tmp_path_factory: pytest.TempPathFactory) -> tuple[piperine.Session, piperine.Table]:
    """The typed fixture run, its session closed before the table is returned."""
    package = write_project(tmp_path_factory.mktemp("typed"), "typed", TYPED_RUN, {"src/lib.msl": TYPED_SOURCE})
    session = piperine.Project.open(package).session("main", params={"Top.nan": float("nan")})
    table = session.run()
    session.close()
    assert session.closed
    return session, table


@pytest.fixture(scope="module")
def empty_table(tmp_path_factory: pytest.TempPathFactory) -> piperine.Table:
    """A table with no rows and one duplicate column name."""
    package = write_project(tmp_path_factory.mktemp("empty"), "empty", EMPTY_RUN, {"src/lib.msl": EMPTY_SOURCE})
    session = piperine.Project.open(package).session("main")
    return session.run()


@pytest.fixture(scope="module")
def remaining_table(tmp_path_factory: pytest.TempPathFactory) -> piperine.Table:
    """The value-contract rows the typed fixture does not hold: bool, uint64, tuple, array, payload."""
    package = write_project(tmp_path_factory.mktemp("remaining"), "remaining", REMAINING_RUN, {"src/lib.msl": REMAINING_SOURCE})
    return piperine.Project.open(package).session("main").run()


def test_columns_preserve_names_and_order(typed_table: tuple[piperine.Session, piperine.Table]) -> None:
    _, table = typed_table
    assert table.columns == (
        "time",
        "Top.f16v",
        "Top.f32v",
        "Top.f128v",
        "Top.big",
        "Top.wide",
        "Top.nan",
        "Top.mode",
        "Top.pair",
        "Top.opt",
        "Top.opt.Some.0",
        "Top.nested",
        "Top.tx",
        "Top.tx.Data.n",
        "Top.text",
    )
    assert table.row_count == 2
    assert len(table) == 2


def test_each_value_contract_row_has_its_exact_value_and_dtype(typed_table: tuple[piperine.Session, piperine.Table]) -> None:
    _, table = typed_table

    time = table["time"]
    assert time.dtype == np.dtype("float64")
    assert time.tolist() == [0.0, 1e-6]

    half = table["Top.f16v"]
    assert half.dtype == np.dtype("float16")
    assert half.view(np.uint16).tolist() == [0x3E00, 0x3E00]

    single = table["Top.f32v"]
    assert single.dtype == np.dtype("float32")
    assert single.view(np.uint32).tolist() == [0x3DCCCCCD, 0x3DCCCCCD]

    quad = table["Top.f128v"]
    assert quad.dtype == np.dtype("object")
    assert quad.tolist() == [piperine.ExactFloat("f128", F128_ZERO_POINT_ONE)] * 2
    with pytest.raises(AttributeError):
        quad[0].bits = 0

    past = table["Top.big"]
    assert past.dtype == np.dtype("int64")
    assert past.tolist() == [PAST_TWO_POW_53, PAST_TWO_POW_53]
    assert past[0] > 2**53

    wide = table["Top.wide"]
    assert wide.dtype == np.dtype("object")
    assert wide.tolist() == [WIDE_NEGATIVE, WIDE_NEGATIVE]
    assert all(type(value) is int for value in wide)

    nan = table["Top.nan"]
    assert nan.dtype == np.dtype("float64")
    assert np.isnan(nan).all()

    mode = table["Top.mode"]
    assert mode.dtype == np.dtype("object")
    assert mode.tolist() == ["Regulate", "Regulate"]

    pair = table["Top.pair"]
    assert pair.dtype == np.dtype("object")
    assert pair.tolist() == [{"a": 7, "b": True}, {"a": 7, "b": True}]
    assert all(type(value) is dict for value in pair)

    option = table["Top.opt"]
    assert option.dtype == np.dtype("object")
    assert option.tolist() == [None, None]

    absent = table["Top.opt.Some.0"]
    assert absent.dtype == np.dtype("object")
    assert absent.tolist() == [piperine.ABSENT, piperine.ABSENT]

    nested = table["Top.nested"]
    assert nested.dtype == np.dtype("object")
    assert nested.tolist() == [piperine.Some(None), piperine.Some(None)]
    assert nested[0] is not None and nested[0].value is None

    payload = table["Top.tx"]
    assert payload.dtype == np.dtype("object")
    assert payload.tolist() == ["Idle", "Idle"]

    absent_payload = table["Top.tx.Data.n"]
    assert absent_payload.tolist() == [piperine.ABSENT, piperine.ABSENT]

    text = table["Top.text"]
    assert text.dtype == np.dtype("object")
    assert text.tolist() == ["1010", "1010"]


def test_the_remaining_value_contract_rows_have_their_exact_dtype(remaining_table: piperine.Table) -> None:
    flag = remaining_table["Top.flag"]
    assert flag.dtype == np.dtype("bool")
    assert flag.tolist() == [True, True]

    maximum = remaining_table["Top.maxu"]
    assert maximum.dtype == np.dtype("uint64")
    assert maximum.tolist() == [MAX_U64, MAX_U64]
    assert maximum[0] > 2**63

    tup = remaining_table["Top.tup"]
    assert tup.dtype == np.dtype("object")
    assert tup.tolist() == [(9, True), (9, True)]
    assert all(type(value) is tuple for value in tup)

    arr = remaining_table["Top.arr"]
    assert arr.dtype == np.dtype("object")
    assert arr.tolist() == [(1, 2, 3), (1, 2, 3)]
    assert all(type(value) is tuple for value in arr)

    payload = remaining_table["Top.tx"]
    assert payload.dtype == np.dtype("object")
    assert payload.tolist() == [{"Data": {"n": 5}}, {"Data": {"n": 5}}]


def test_arrays_are_read_only_snapshots(typed_table: tuple[piperine.Session, piperine.Table]) -> None:
    _, table = typed_table
    for name in table.columns:
        array = table[name]
        assert not array.flags.writeable, name
        with pytest.raises(ValueError):
            array[0] = array[0]


def test_the_table_and_its_arrays_outlive_close(typed_table: tuple[piperine.Session, piperine.Table]) -> None:
    session, table = typed_table
    assert session.closed
    before = table["Top.f16v"].tolist()
    assert before == [1.5, 1.5]
    assert len(table) == 2
    with pytest.raises(piperine.HostError) as raised:
        session.run()
    assert raised.value.code is None


def test_empty_missing_and_ambiguous_columns(empty_table: piperine.Table) -> None:
    assert empty_table.columns == ("time", "Top.a", "Top.a")
    assert len(empty_table) == 0
    for index in range(len(empty_table.columns)):
        empty = empty_table.column(index)
        assert empty.dtype == np.dtype("object")
        assert empty.tolist() == []
        assert not empty.flags.writeable
    with pytest.raises(KeyError) as missing:
        empty_table["Top.nope"]
    assert "missing" in str(missing.value)
    with pytest.raises(KeyError) as ambiguous:
        empty_table["Top.a"]
    assert "ambiguous" in str(ambiguous.value)
    with pytest.raises(IndexError):
        empty_table.column(99)
