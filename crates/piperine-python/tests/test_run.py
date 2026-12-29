"""Running once: typed tables, delivered records, partial records and the one-shot refusal.

A run returns the Rust table and leaves the records in delivery order. A failed analysis keeps the
records already delivered and returns no table; a second run is the Rust refusal, not a rebuild or
replay. The manifest's CSV, records and plot destinations describe the CLI and create no files
from Python.
"""

from __future__ import annotations

import math
from pathlib import Path

import numpy as np
import pytest

import piperine

from conftest import write_project

RECORDS_SOURCE = r"""
#[derive(Repr, PartialEq)]
struct Pair { a: u8, b: bool }
#[derive(Repr, PartialEq)]
enum Mode { Idle, Regulate }
#[derive(Repr, PartialEq)]
enum Tx { Idle, Data { n: u3 } }
module First() {
    zero: f64 = 0.0;
    f16v: f16 = 1.5;
    f32v: f32 = 0.1;
    f128v: f128 = 0.1;
    big: u64 = 9007199254740993;
    wide: Int<100> = -123456789012345678901234567;
    opt: Option<f64> = Some(0.5);
}
digital for First {
    on at(1u) {
        emit("first", t: 1.0, f16v: f16v, f32v: f32v, f128v: f128v,
             big: big, wide: wide, nan: zero / zero, text: "hi",
             pair: Pair { a: 7, b: true }, mode: Mode::Regulate,
             tx: Tx::Data { n: 5 }, opt: opt);
    }
}
module Second() {}
digital for Second { on at(2u) { emit("second", t: 2.0); } }
module Top() { let a = First(); let b = Second(); }
"""

RECORDS_RUN = """
[run.main]
analysis = "transient"
stop = 3e-6
max_step = 1e-7
top = "Top"
"""

PLAIN_SOURCE = """
pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Top() {
    signal a: Electrical;
    let v1 = Vsource(a, gnd);
    let r1 = Resistor(a, gnd) { r: 1k };
}
"""

OUTPUT_RUN = """
[run.main]
analysis = "transient"
stop = 1e-6
max_step = 1e-7
top = "Top"
csv = "out.csv"
records = "out.records"
plot = "out.svg"
"""

F128_ZERO_POINT_ONE = 0x3FFB999999999999999999999999999A
WIDE_NEGATIVE = -123456789012345678901234567
PAST_TWO_POW_53 = 9007199254740993


@pytest.fixture(scope="module")
def records_run(tmp_path_factory: pytest.TempPathFactory) -> tuple[piperine.Session, piperine.Table]:
    """The records fixture run, its session still open for the one-shot check."""
    package = write_project(tmp_path_factory.mktemp("records"), "records", RECORDS_RUN, {"src/lib.msl": RECORDS_SOURCE})
    session = piperine.Project.open(package).session("main")
    table = session.run()
    return session, table


def test_a_dc_record_carries_its_point(tmp_path: Path) -> None:
    source = (
        "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 0.0; }\nanalog for Vsource { v(p, n) +> dc; }\n"
        "pub module Load(p: Electrical, n: Electrical) { r: f64 = 1.0; }\nanalog for Load { i(p, n) +> v(p, n) / r; }\n"
        "digital for Load { on settle() { emit(\"seen\", v: v(p, n)); } }\n"
        "pub module Top() { signal a: Electrical; let v1 = Vsource(a, gnd); let load = Load(a, gnd); }\n"
    )
    run = '[run.main]\nanalysis = "dc"\nsweep = "v1.dc"\nfrom = 0.0\nto = 1.0\nstep = 0.5\ntop = "Top"\nprint = ["a"]\n'
    session = piperine.Project.open(write_project(tmp_path, "swept", run, {"src/lib.msl": source})).session("main")
    session.run()
    assert [record.time for record in session.records] == [None, None, None]
    assert [record.point for record in session.records] == [("Top.v1.dc", 0.0), ("Top.v1.dc", 0.5), ("Top.v1.dc", 1.0)]


def test_records_keep_delivery_order_and_source_fields(records_run: tuple[piperine.Session, piperine.Table]) -> None:
    session, table = records_run
    assert table.columns == ("time",)
    first, second = session.records
    assert [record.stream for record in session.records] == ["first", "second"]
    assert [record.instance for record in session.records] == ["Top.a", "Top.b"]
    assert [record.analysis for record in session.records] == ["transient", "transient"]
    assert first.iteration is None and second.iteration is None
    assert abs(first.time - 1e-6) <= 1e-15
    assert abs(second.time - 2e-6) <= 1e-15
    assert [record.microstep for record in session.records] == [0, 0]
    assert [name for name, _ in first.fields] == [
        "t", "f16v", "f32v", "f128v", "big", "wide", "nan", "text", "pair", "mode", "tx", "opt"
    ]


def test_record_fields_use_the_value_contract(records_run: tuple[piperine.Session, piperine.Table]) -> None:
    session, _ = records_run
    first = session.records[0]
    assert first.field("t") == 1.0
    half = first.field("f16v")
    assert half.dtype == np.dtype("float16")
    assert half.view(np.uint16).item() == 0x3E00
    single = first.field("f32v")
    assert single.dtype == np.dtype("float32")
    assert single.view(np.uint32).item() == 0x3DCCCCCD
    assert first.field("f128v") == piperine.ExactFloat("f128", F128_ZERO_POINT_ONE)
    assert first.field("big") == PAST_TWO_POW_53
    assert first.field("big") > 2**53
    assert first.field("wide") == WIDE_NEGATIVE
    assert type(first.field("wide")) is int
    assert math.isnan(first.field("nan"))
    assert first.field("text") == "hi"
    assert first.field("pair") == {"a": 7, "b": True}
    assert first.field("mode") == "Regulate"
    assert first.field("tx") == {"Data": {"n": 5}}
    assert first.field("opt") == piperine.Some(0.5)
    with pytest.raises(KeyError):
        first.field("missing")


OFF_GRID_RUN = """
[run.main]
analysis = "transient"
stop = 3.3333333333e-8
top = "Top"
print = ["Top.a"]
"""


def test_a_stop_off_the_tick_grid_is_reached_at_its_tick(tmp_path: Path) -> None:
    package = write_project(tmp_path, "off_grid", OFF_GRID_RUN, {"src/lib.msl": PLAIN_SOURCE})
    table = piperine.Project.open(package).session("main").run()
    assert abs(table["time"][-1] - 3.3333333333e-8) <= 0.5e-15


def test_a_record_snapshot_never_consumes_the_records(records_run: tuple[piperine.Session, piperine.Table]) -> None:
    session, _ = records_run
    first = session.records
    second = session.records
    assert [record.stream for record in first] == [record.stream for record in second] == ["first", "second"]
    assert first[0].instance == second[0].instance == "Top.a"
    assert math.isnan(first[0].field("nan")) and math.isnan(second[0].field("nan"))
    assert first[1] == second[1]


def test_a_second_run_is_the_rust_refusal(records_run: tuple[piperine.Session, piperine.Table]) -> None:
    session, _ = records_run
    with pytest.raises(piperine.HostError) as raised:
        session.run()
    assert "already run" in raised.value.message
    assert raised.value.code == "P0012"
    assert [record.stream for record in session.records] == ["first", "second"]


def test_a_failed_run_keeps_the_delivered_prefix_and_returns_no_table(repository: Path) -> None:
    package = repository / "crates" / "piperine-cli" / "tests" / "projects" / "fails_after_emit"
    session = piperine.Project.open(package).session("grow")
    with pytest.raises(piperine.SolverError) as raised:
        session.run()
    assert "transient analysis failed" in raised.value.message
    records = session.records
    assert len(records) == 1
    assert records[0].stream == "trip"
    assert records[0].field("v") == pytest.approx(0.5, abs=1e-3)
    assert session.records == records
    with pytest.raises(piperine.HostError) as refused:
        session.run()
    assert refused.value.code == "P0012" and "transient analysis failed" in refused.value.message
    assert session.records == records


def test_manifest_output_destinations_create_no_files(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    package = write_project(tmp_path, "plain", OUTPUT_RUN, {"src/lib.msl": PLAIN_SOURCE})
    before = {path for path in tmp_path.rglob("*") if path.is_file()}
    session = piperine.Project.open(package).session("main")
    table = session.run()
    assert table.columns == ("time", "Top.a")
    after = {path for path in tmp_path.rglob("*") if path.is_file()}
    assert after == before
    assert not (package / "out.csv").exists()
    assert not (package / "out.records").exists()
    assert not (package / "out.svg").exists()
    captured = capsys.readouterr()
    assert captured.out == ""
    assert captured.err == ""


def test_records_remain_after_close(records_run: tuple[piperine.Session, piperine.Table]) -> None:
    session, _ = records_run
    session.close()
    assert session.closed
    assert [record.stream for record in session.records] == ["first", "second"]
    session.close()
    assert session.closed


def test_a_session_is_a_context_manager(repository: Path) -> None:
    with piperine.Project.open(repository / "examples" / "rc").session("step") as session:
        assert not session.closed
        table = session.run()
    assert session.closed
    assert len(table) > 0
