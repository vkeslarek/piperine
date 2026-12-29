"""DataFrame conversions: exact columns, dtypes and typed objects, or a loud refusal.

pandas and Polars are both installed in the Python lane. The absent-dependency probes patch the
import system, so present and absent paths are both exercised without skipping. Neither conversion
mutates the table.
"""

from __future__ import annotations

import math
import sys

import numpy as np
import pytest

import piperine

from conftest import write_project
from test_table import TYPED_RUN, TYPED_SOURCE

# the optional extras `piperine[pandas]` and `piperine[polars]`: a lane without them skips this module
# instead of failing collection; the gate installs `piperine[all]`, and `test_extras.py` holds that they exist
pd = pytest.importorskip("pandas")
pl = pytest.importorskip("polars")

DUPLICATE_SOURCE = """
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

DUPLICATE_RUN = """
[run.main]
analysis = "transient"
stop = 1e-6
max_step = 1e-7
top = "Top"
print = ["a", "a"]
"""


@pytest.fixture(scope="module")
def typed_table(tmp_path_factory: pytest.TempPathFactory) -> piperine.Table:
    """The typed fixture run, detached from its closed session."""
    package = write_project(tmp_path_factory.mktemp("frames"), "frames", TYPED_RUN, {"src/lib.msl": TYPED_SOURCE})
    session = piperine.Project.open(package).session("main", params={"Top.nan": float("nan")})
    table = session.run()
    session.close()
    return table


@pytest.fixture(scope="module")
def duplicate_table(tmp_path_factory: pytest.TempPathFactory) -> piperine.Table:
    """A table whose two signal columns have the same name."""
    package = write_project(tmp_path_factory.mktemp("duplicate"), "duplicate", DUPLICATE_RUN, {"src/lib.msl": DUPLICATE_SOURCE})
    return piperine.Project.open(package).session("main").run()


def test_pandas_preserves_column_order_dtypes_and_typed_objects(typed_table: piperine.Table) -> None:
    frame = typed_table.to_pandas()
    assert isinstance(frame, pd.DataFrame)
    assert list(frame.columns) == list(typed_table.columns)
    dtypes = {name: frame[name].dtype for name in frame.columns}
    assert dtypes["time"] == np.dtype("float64")
    assert dtypes["Top.f16v"] == np.dtype("float16")
    assert dtypes["Top.f32v"] == np.dtype("float32")
    assert dtypes["Top.f128v"] == np.dtype("object")
    assert dtypes["Top.big"] == np.dtype("int64")
    assert dtypes["Top.wide"] == np.dtype("object")
    assert dtypes["Top.nan"] == np.dtype("float64")
    assert dtypes["Top.mode"] == np.dtype("object")
    assert dtypes["Top.pair"] == np.dtype("object")
    assert dtypes["Top.opt"] == np.dtype("object")
    assert dtypes["Top.opt.Some.0"] == np.dtype("object")
    assert dtypes["Top.nested"] == np.dtype("object")
    assert dtypes["Top.tx"] == np.dtype("object")
    assert dtypes["Top.tx.Data.n"] == np.dtype("object")
    assert dtypes["Top.text"] == np.dtype("object")
    assert frame["Top.f16v"][0] == np.float16(1.5)
    assert frame["Top.f32v"][0] == np.float32(0.1)
    assert frame["Top.f128v"][0] == piperine.ExactFloat("f128", 0x3FFB999999999999999999999999999A)
    assert frame["Top.big"][0] == 9007199254740993
    assert type(frame["Top.wide"][0]) is int
    assert math.isnan(frame["Top.nan"][0])
    assert frame["Top.mode"][0] == "Regulate"
    assert frame["Top.pair"][0] == {"a": 7, "b": True}
    assert frame["Top.opt"][0] is None
    assert frame["Top.opt.Some.0"][0] is piperine.ABSENT
    assert frame["Top.nested"][0] == piperine.Some(None)
    assert frame["Top.tx"][0] == "Idle"
    assert frame["Top.tx.Data.n"][0] is piperine.ABSENT
    assert frame["Top.text"][0] == "1010"


def test_polars_preserves_column_order_dtypes_and_typed_objects(typed_table: piperine.Table) -> None:
    frame = typed_table.to_polars()
    assert isinstance(frame, pl.DataFrame)
    assert frame.columns == list(typed_table.columns)
    schema = dict(frame.schema)
    assert schema["time"] == pl.Float64
    assert schema["Top.f16v"] == pl.Float16
    assert schema["Top.f32v"] == pl.Float32
    assert schema["Top.f128v"] == pl.Object
    assert schema["Top.big"] == pl.Int64
    assert schema["Top.wide"] == pl.Object
    assert schema["Top.nan"] == pl.Float64
    assert schema["Top.mode"] == pl.Object
    assert schema["Top.pair"] == pl.Object
    assert schema["Top.opt"] == pl.Object
    assert schema["Top.opt.Some.0"] == pl.Object
    assert schema["Top.nested"] == pl.Object
    assert schema["Top.tx"] == pl.Object
    assert schema["Top.tx.Data.n"] == pl.Object
    assert schema["Top.text"] == pl.Object
    assert frame["Top.f16v"][0] == np.float16(1.5)
    assert frame["Top.f32v"][0] == np.float32(0.1)
    assert frame["Top.f128v"][0] == piperine.ExactFloat("f128", 0x3FFB999999999999999999999999999A)
    assert frame["Top.big"][0] == 9007199254740993
    assert type(frame["Top.wide"][0]) is int
    assert math.isnan(frame["Top.nan"][0])
    assert frame["Top.pair"][0] == {"a": 7, "b": True}
    assert frame["Top.opt"][0] is None
    assert frame["Top.opt.Some.0"][0] is piperine.ABSENT
    assert frame["Top.nested"][0] == piperine.Some(None)
    assert frame["Top.text"][0] == "1010"


def test_pandas_keeps_duplicate_names_and_polars_refuses_them(duplicate_table: piperine.Table) -> None:
    frame = duplicate_table.to_pandas()
    assert list(frame.columns) == ["time", "Top.a", "Top.a"]
    values = frame.iloc[:, 1].tolist()
    assert values == frame.iloc[:, 2].tolist()
    assert values and all(value == 1.0 for value in values)
    with pytest.raises(ValueError) as raised:
        duplicate_table.to_polars()
    assert "duplicate" in str(raised.value)
    assert "Top.a" in str(raised.value)


def test_a_missing_dataframe_dependency_is_import_error(typed_table: piperine.Table, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setitem(sys.modules, "pandas", None)
    with pytest.raises(ImportError) as pandas_missing:
        typed_table.to_pandas()
    assert "pandas" in str(pandas_missing.value)
    monkeypatch.setitem(sys.modules, "polars", None)
    with pytest.raises(ImportError) as polars_missing:
        typed_table.to_polars()
    assert "polars" in str(polars_missing.value)


def test_neither_conversion_mutates_the_table(typed_table: piperine.Table) -> None:
    before_columns = typed_table.columns
    before_half = typed_table["Top.f16v"].copy()
    before_pair = typed_table["Top.pair"].tolist()
    before_frame = typed_table.to_pandas()
    after_frame = typed_table.to_polars()
    assert typed_table.columns == before_columns
    np.testing.assert_array_equal(typed_table["Top.f16v"], before_half)
    assert typed_table["Top.pair"].tolist() == before_pair
    assert len(before_frame) == len(after_frame) == len(typed_table)
