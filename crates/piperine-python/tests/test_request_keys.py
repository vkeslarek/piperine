"""Request keys that change a run without a column of their own: tolerances, counts, seeds and streams.

Each key is held at the design that reads it (`simparam`), at a closed form (`nodeset` on a bistable
node), or at its observable effect (`streams`, the integration tolerances). A value the Rust request
refuses is `RequestError` with `P0010`. The final test is the gate: every field of the Rust
`RequestOverrides` is a Python keyword or a reviewed command-line-only exception.
"""

from __future__ import annotations

import math
import re
from pathlib import Path

import pytest

import piperine

REPOSITORY = Path(__file__).resolve().parents[3]

READER = """module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Top() { signal o: Electrical; let r = Resistor { r: 1k }(o, gnd); }
analog for Top { v(o, gnd) +> %s; }
"""

BISTABLE = """pub module Source(p: Electrical, n: Electrical) { dc: f64 = 0.0; }
analog for Source { v(p, n) +> dc; }
pub module Cubic(p: Electrical, n: Electrical) {}
analog for Cubic { i(p, n) +> v(p, n) * v(p, n) * v(p, n) - 4.0 * v(p, n); }
module Top() {
    signal s: Electrical;
    signal a: Electrical;
    let v1 = Source(s, gnd);
    let r1 = Resistor(s, a) { r: 1.0 };
    let nl = Cubic(a, gnd);
}
module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
"""


class Reading:
    """Opens the one-resistor bench whose output is a `simparam` read, and the bistable node."""

    @staticmethod
    def read(tmp_path: Path, name: str, **keywords: object) -> float:
        """The volts of `Top.o` when the design reads `simparam(name)` under `keywords`."""
        bench = tmp_path / "reader.msl"
        bench.write_text(READER % f'simparam("{name}").unwrap_or(-1.0)')
        table = piperine.Session(bench, top="Top", analysis="op", print=["o"], **keywords).run()
        return dict(zip(table["signal"].tolist(), table["value"].tolist()))["Top.o"]

    @staticmethod
    def bistable(tmp_path: Path, **keywords: object) -> float:
        """The operating point of node `a`, seeded by `keywords`."""
        bench = tmp_path / "bistable.msl"
        bench.write_text(BISTABLE)
        table = piperine.Session(bench, top="Top", analysis="op", print=["a"], reltol=1e-12, vntol=1e-12, **keywords).run()
        return dict(zip(table["signal"].tolist(), table["value"].tolist()))["Top.a"]


@pytest.mark.parametrize(("key", "value"), [("reltol", 1e-4), ("abstol", 1e-13), ("vntol", 2e-6), ("trtol", 5.0)])
def test_a_tolerance_reaches_the_design(tmp_path: Path, key: str, value: float) -> None:
    assert Reading.read(tmp_path, key, **{key: value}) == value
    assert Reading.read(tmp_path, key) != value, "the default is another number"


def test_a_tolerance_changes_the_transient(repository: Path) -> None:
    project = piperine.Project.open(repository / "examples" / "rc")
    default = project.session("step").run()
    for keywords in ({"reltol": 0.5}, {"abstol": 1e-3}, {"vntol": 1e-1}, {"trtol": 0.01}):
        changed = project.session("step", **keywords).run()
        assert any(changed[column].tolist() != default[column].tolist() for column in default.columns), keywords


def test_simparam_entries_are_read_by_name(tmp_path: Path) -> None:
    assert Reading.read(tmp_path, "vth0") == -1.0
    assert Reading.read(tmp_path, "vth0", simparam={"vth0": 0.7}) == 0.7


def test_a_nodeset_selects_the_operating_point_of_a_bistable_node(tmp_path: Path) -> None:
    root = math.sqrt(3.0)  # a / 1 + a^3 - 4a = 0 away from zero: a^2 = 3
    assert Reading.bistable(tmp_path, nodeset={"Top.a": 1.7}) == pytest.approx(root, abs=1e-6)
    assert Reading.bistable(tmp_path, nodeset={"Top.a": -1.7}) == pytest.approx(-root, abs=1e-6)


@pytest.mark.parametrize("key", ["maxrounds", "maxmicro"])
def test_a_round_count_is_a_positive_whole_number(repository: Path, key: str) -> None:
    project = piperine.Project.open(repository / "examples" / "rc")
    assert project.session("op", **{key: 30}).run().columns == ("signal", "value")
    with pytest.raises(piperine.RequestError) as raised:
        project.session("op", **{key: 0})
    assert raised.value.code == "P0010" and f"`{key}`" in raised.value.message
    with pytest.raises(piperine.RequestError) as raised:
        project.session("op", **{key: "many"})
    assert raised.value.code == "P0010" and key in raised.value.message


def test_streams_replace_the_streams_the_run_records(repository: Path) -> None:
    project = piperine.Project.open(repository / "examples" / "rc")
    both = project.session("step")
    both.run()
    # the streams one instance writes in one microstep come in the order written (§19 rules 3 and 8): `step` emits
    # `trip` before it requires
    assert [record.stream for record in both.records] == ["trip", "checks"]
    only = project.session("step", streams=["trip"])
    only.run()
    assert [record.stream for record in only.records] == ["trip"]
    with pytest.raises(piperine.HostError) as raised:
        project.session("step", streams=["nosuch"])
    assert raised.value.code == "E0801"


def test_a_batch_flag_makes_a_request_one_session_does_not_run(repository: Path) -> None:
    """The batch flags are keywords as the command line's flags are; a session refuses the batch they ask."""
    project = piperine.Project.open(repository / "examples" / "rc")
    for keywords in ({"sweeps": ["r.r=1e3,2e3"]}, {"mc": "draws=2", "vary": ["r.r=normal,rel=0.1"]}):
        with pytest.raises(piperine.HostError) as raised:
            project.session("op", **keywords).run()
        assert raised.value.code == "P0010" and "batch" in raised.value.message, keywords


class RequestKeys:
    """The keys of the Rust request and the ones the Python host takes."""

    #: Rust fields the Python host does not take as keywords, and why.
    COMMAND_LINE_ONLY = {"csv", "records", "plot", "raw", "raw_format", "all_checks"}
    #: A field the Python host spells differently.
    SPELLING = {"with_respect_to": "wrt", "fast_step": "fast"}
    #: The keywords that are no field of `RequestOverrides`: the alias of `resolution`
    #: and the token, a field of `RequestOptions`.
    HOST_ONLY = {"time_resolution", "cancel"}

    @staticmethod
    def rust_fields() -> set[str]:
        """The public fields of `RequestOverrides`."""
        text = (REPOSITORY / "crates" / "piperine-api" / "src" / "request" / "overrides.rs").read_text()
        body = text.split("pub struct RequestOverrides {", 1)[1].split("\n}\n", 1)[0]
        return set(re.findall(r"^\s*pub (\w+):", body, re.MULTILINE))

    @staticmethod
    def python_keys() -> set[str]:
        """The keys the host names when it refuses an unknown one."""
        with pytest.raises(piperine.RequestError) as raised:
            piperine.Project.open(REPOSITORY / "examples" / "rc").session("op", no_such_key=1)
        return set(raised.value.message.split("the keys are ", 1)[1].split(", "))


def test_every_rust_request_key_is_a_python_keyword_or_a_reviewed_exception() -> None:
    """PYH-16.3: a new field of `RequestOverrides` fails here until Python binds it or the exception is reviewed."""
    expected = {RequestKeys.SPELLING.get(field, field) for field in RequestKeys.rust_fields() - RequestKeys.COMMAND_LINE_ONLY}
    keys = RequestKeys.python_keys()
    assert keys - RequestKeys.HOST_ONLY == expected, (keys ^ expected)
    for key in RequestKeys.COMMAND_LINE_ONLY:
        with pytest.raises(piperine.RequestError) as raised:
            piperine.Project.open(REPOSITORY / "examples" / "rc").session("op", **{key: "x"})
        assert raised.value.code == "P0010", key
