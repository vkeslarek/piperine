"""Metadata and the pre-elaboration params of a session.

``session.metadata()`` is the Rust ``Metadata``: every param in instance and declaration order
with its exact value, ``where`` text and structural flag, the top's ports with direction and type,
and every record stream with its fields and types. ``params`` bind before
elaboration; an integer no ``float`` holds exactly keeps its digits, and a text keeps its spelling.
A malformed value is the Rust ``E0802`` with no runnable session.
"""

from __future__ import annotations

from pathlib import Path

import pytest

import piperine

from conftest import write_project

META_SOURCE = """
pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
module Counter(in clk: Bit, out q: Bit<u8> = 0) { limit: f64 = 9.0 where limit > 0.0; wide: bool = true; }
digital for Counter { on clk.rise() { q <- q + 1; emit("tick", n: q); } }
module Top() {
    signal vin: Electrical;
    signal mid: Electrical;
    signal clk: Bit = false;
    signal q: Bit<u8>;
    let v1 = Vsource(vin, gnd) { dc: 10.0 };
    let r1 = Resistor(vin, mid) { r: 1k };
    let r2 = Resistor(mid, gnd) { r: 3k };
    let c = Counter(clk, q) { limit: 7.0 };
}
"""

META_RUN = """
[run.main]
analysis = "op"
top = "Top"
print = ["mid"]
"""

STRUCTURAL_SOURCE = """
#[derive(Repr, PartialEq)]
enum Mode { Short, Open }
module Supply(o: Electrical) { signal s: Electrical; let v1 = Level(s); let r1 = Resistor(s, o) { r: 1k }; }
module Level(p: Electrical) { volts: f64 = 1.0; }
analog for Level { v(p, gnd) +> volts; }
module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Sw(a: Electrical) { md: Mode = Mode::Short; }
analog for Sw { match md { Mode::Short => { v(a, gnd) +> 0.25; } Mode::Open => {} } }
module Top() { signal a: Electrical; let sup = Supply(a); let m = Sw(a); }
"""

STRUCTURAL_RUN = """
[run.main]
analysis = "op"
top = "Top"
print = ["a"]
"""

WIDE_SOURCE = """
module Top() { n: u8 = 1; big: u64 = 0; wide: Int<100> = 0; signal a: Electrical; }
analog for Top { v(a, gnd) +> 0.0; }
"""

WIDE_RUN = """
[run.main]
analysis = "op"
top = "Top"
"""

PAST_TWO_POW_53 = 9007199254740993
MAX_SIGNED_100_BIT = 633825300114114700748351602687


ALIAS_SOURCE = """
pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; tc: f64 = 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
alias Base = Resistor { tc: 1m };
alias Kilo = Base { r: 1k };
alias Unused = Resistor { r: 5.0 };
module Top() {
    signal vin: Electrical;
    signal mid: Electrical;
    let v1 = Vsource(vin, gnd) { dc: 10.0 };
    let r1 = Kilo(vin, mid);
    let r2 = Kilo(mid, gnd) { r: 3k };
    for k in 0..2 { pub let cell = Base(mid, gnd) { r: 1G }; }
}
"""

ITEM_SOURCE = """
module Cell(a: Electrical) { pub signal sn: Electrical; signal hid: Electrical; pub let gain = 2.0; let secret = 3.0; }
analog for Cell { v(sn, gnd) +> 1.0; v(hid, gnd) +> 4.0; i(a, gnd) +> v(a, gnd) * 1m; }
module Count(in clk: Bit) { pub signal n: Bit<u8> = 3; signal m: Bit<u8> = 4; }
digital for Count { on clk.rise() { n <- n + 1; emit("tick", n: n, note: "up"); } }
module Top() { signal a: Electrical; signal clk: Bit = false; pub let c = Cell(a); let d = Count(clk); }
"""


@pytest.fixture(scope="module")
def meta_package(tmp_path_factory: pytest.TempPathFactory) -> Path:
    """The metadata fixture package."""
    return write_project(tmp_path_factory.mktemp("metadata"), "metadata", META_RUN, {"src/lib.msl": META_SOURCE})


def signal_value(table: piperine.Table, signal: str) -> object:
    """The value row named ``signal`` of an operating point table."""
    rows = list(zip(table["signal"].tolist(), table["value"].tolist()))
    return dict(rows)[signal]


def test_metadata_keeps_parameter_order_where_text_and_structural_flags(meta_package: Path) -> None:
    session = piperine.Project.open(meta_package).session("main", params={"Top.r1.r": 2000.0})
    metadata = session.metadata()
    assert isinstance(metadata, piperine.Metadata)
    assert [param.path for param in metadata.params] == [
        "Top.v1.dc",
        "Top.r1.r",
        "Top.r2.r",
        "Top.c.limit",
        "Top.c.wide",
    ]
    r1 = metadata.params[1]
    assert isinstance(r1, piperine.ParamInfo)
    assert (r1.name, r1.value_type, r1.value, r1.check, r1.structural) == ("r", "f64", 2000.0, "r > 0.0", False)
    assert metadata.params[0].check is None, "a param with no `where` has none"
    assert metadata.params[3].value == 7.0, "the placement's value, not the declaration's default"
    assert metadata.params[4].value is True


def test_a_bool_is_no_number_for_a_real_param(meta_package: Path) -> None:
    """PYH-16.2 (F10): `params` reads a Python `bool` as the text `true`, so a real param refuses it as `--param name=true` does."""
    project = piperine.Project.open(meta_package)
    with pytest.raises(piperine.HostError) as raised:
        project.session("main", params={"Top.r1.r": True})
    assert raised.value.code == "E0802"
    assert raised.value.message == "`Top.r1.r` refuses the value `true`: it is not a number"
    assert str(raised.value) == "error: E0802: `Top.r1.r` refuses the value `true`: it is not a number\n", "the CLI's own report"


def test_a_structural_param_text_selects_its_shape_before_elaboration(tmp_path: Path) -> None:
    package = write_project(tmp_path, "structural", STRUCTURAL_RUN, {"src/lib.msl": STRUCTURAL_SOURCE})
    project = piperine.Project.open(package)
    default = project.session("main")
    default_metadata = default.metadata()
    mode = next(param for param in default_metadata.params if param.path == "Top.m.md")
    assert (mode.value, mode.value_type, mode.structural) == ("Short", "Mode", True)
    assert signal_value(default.run(), "Top.a") == 0.25

    opened = project.session("main", params={"m.md": "Open"})
    metadata = opened.metadata()
    mode = next(param for param in metadata.params if param.path == "Top.m.md")
    assert (mode.value, mode.structural) == ("Open", True), "the text keeps its spelling and the param is structural"
    assert signal_value(opened.run(), "Top.a") == 1.0, "the structural bind selected the Open branch before elaboration"


def test_an_exact_integer_and_a_wide_integer_keep_their_digits(tmp_path: Path) -> None:
    package = write_project(tmp_path, "wide", WIDE_RUN, {"src/lib.msl": WIDE_SOURCE})
    session = piperine.Project.open(package).session(
        "main",
        params={"Top.big": PAST_TWO_POW_53, "Top.wide": MAX_SIGNED_100_BIT, "Top.n": "0x06"},
    )
    values = {param.path: param.value for param in session.metadata().params}
    assert values["Top.big"] == PAST_TWO_POW_53 and type(values["Top.big"]) is int
    assert values["Top.big"] != float(PAST_TWO_POW_53)
    assert values["Top.wide"] == MAX_SIGNED_100_BIT and type(values["Top.wide"]) is int
    assert values["Top.n"] == 6 and type(values["Top.n"]) is int, "text is read by the param's type, not through `float`"


def test_an_out_of_range_param_text_is_the_rust_e0802(tmp_path: Path) -> None:
    package = write_project(tmp_path, "refused", WIDE_RUN, {"src/lib.msl": WIDE_SOURCE})
    with pytest.raises(piperine.HostError) as raised:
        piperine.Project.open(package).session("main", params={"Top.n": "256"})
    assert raised.value.code == "E0802"
    assert "Top.n" in raised.value.message and "256" in raised.value.message
    with pytest.raises(piperine.HostError) as raised:
        piperine.Project.open(package).session("main", params={"Top.wide": str(MAX_SIGNED_100_BIT + 1)})
    assert raised.value.code == "E0802"
    assert "Top.wide" in raised.value.message


def test_metadata_lists_ports_and_streams(meta_package: Path) -> None:
    top = piperine.Project.open(meta_package).session("main").metadata()
    assert top.ports == ()
    assert [(stream.path, stream.fields) for stream in top.streams] == [("Top.c.tick", (("n", "u8"),))]
    counter = piperine.Project.open(meta_package).session("main", top="Counter", print=["clk"]).metadata()
    # A port is listed with its type as the source writes it (user, 2026-12-25), not by the carried value.
    assert [(port.name, port.direction, port.value_type) for port in counter.ports] == [("clk", "in", "Bit"), ("q", "out", "Bit<u8>")]
    assert [(stream.path, stream.fields) for stream in counter.streams] == [("Counter.tick", (("n", "u8"),))]


def test_metadata_runs_no_analysis_and_the_run_still_works(meta_package: Path) -> None:
    session = piperine.Project.open(meta_package).session("main")
    before = session.metadata()
    assert before.params, "metadata is available before a run"
    table = session.run()
    assert table.columns == ("signal", "value")
    assert signal_value(table, "Top.mid") == pytest.approx(7.5, abs=1e-9)


def test_metadata_lists_the_origin_of_every_param_and_the_aliases_with_their_instances(tmp_path: Path) -> None:
    """SPM-51: each param says where its value came from; each alias lists the instances placed through it."""
    package = write_project(tmp_path, "aliases", META_RUN, {"src/lib.msl": ALIAS_SOURCE})
    session = piperine.Project.open(package).session("main")
    metadata = session.metadata()
    origins = {param.path: param.origin for param in metadata.params}
    assert origins["Top.r1.r"] == "alias Kilo"
    assert origins["Top.r1.tc"] == "alias Base"
    assert origins["Top.r2.r"] == "placement"
    assert origins["Top.v1.dc"] == "placement"
    aliases = {alias.path: alias for alias in metadata.aliases}
    assert all(isinstance(alias, piperine.AliasInfo) for alias in aliases.values())
    assert (aliases["Kilo"].target, aliases["Kilo"].bindings, aliases["Kilo"].instances) == ("Base", (("r", "1k"),), ("Top.r1", "Top.r2"))
    assert (aliases["Base"].target, aliases["Base"].bindings) == ("Resistor", (("tc", "1m"),))
    assert aliases["Base"].instances[:2] == ("Top.r1", "Top.r2") and len(aliases["Base"].instances) == 4
    assert aliases["Unused"].instances == ()
    session.set("r1.r", 2000.0, 0.0)
    assert {param.path: param.origin for param in session.metadata().params}["Top.r1.r"] == "host"


def test_metadata_lists_the_public_items_and_the_sites(tmp_path: Path) -> None:
    """GEN-02: the `pub` items of every instance and every `emit` site are listed (section 21)."""
    package = write_project(tmp_path, "items", WIDE_RUN, {"src/lib.msl": ITEM_SOURCE})
    metadata = piperine.Project.open(package).session("main").metadata()
    assert all(isinstance(item, piperine.ItemInfo) for item in metadata.items)
    assert [(item.path, item.kind, item.value_type) for item in metadata.items] == [
        ("Top.c", "instance", "Cell"),
        ("Top.c.sn", "node", "Electrical"),
        ("Top.c.gain", "let", "f64"),
        ("Top.d.n", "carrier", "Bit<u8>"),
    ]
    assert all(isinstance(site, piperine.SiteInfo) for site in metadata.sites)
    assert [(site.stream, site.fields) for site in metadata.sites] == [("Top.d.tick", (("n", "u8"), ("note", "str")))]


DOCUMENTED_SOURCE = """
/// The resistor.
module Res(a: Electrical, b: Electrical) {
    /// Resistance in ohms.
    r: f64 = 1.0 where r > 0.0;
}
analog for Res { i(a, b) +> v(a, b) / r; }
module Top() {
    /// The output node.
    signal mid: Electrical;
    /// The load.
    let load = Res(mid, gnd);
}
"""

DOCUMENTED_RUN = """
[run.main]
analysis = "op"
top = "Top"
print = ["mid"]
"""


def test_metadata_keeps_doc_comments_and_lists_the_netlist(tmp_path: Path) -> None:
    """§21, A.4 rule 2: each item carries its doc comments as written, and the netlist is listed."""
    package = write_project(tmp_path, "documented", DOCUMENTED_RUN, {"src/lib.msl": DOCUMENTED_SOURCE})
    metadata = piperine.Project.open(package).session("main").metadata()
    param = next(param for param in metadata.params if param.path == "Top.load.r")
    assert (param.default, param.docs) == ("1.0", (" Resistance in ohms.",))
    assert next(node for node in metadata.nodes if node.path == "Top.mid").docs == (" The output node.",)
    assert next(instance for instance in metadata.instances if instance.path == "Top.load") == piperine.InstanceInfo("Top.load", "Res", (" The load.",))
    assert [(branch.plus, branch.minus, branch.kind) for branch in metadata.branches] == [("Top.mid", "gnd", "flow")]
    assert metadata.carriers == ()
    assert metadata.drives == ()
    assert next(item for item in metadata.documentation if item.kind == "Module").docs == (" The resistor.",)


#: The design of the Rust host's metadata documentation test (`tests/session/metadata.rs`).
NETLIST_SOURCE = """
/// The resistor.
module Res(
/// First end.
a: Electrical,
b: Electrical,
) {
/// Resistance in ohms.
r: f64 = 1.0 where r > 0.0;
}
analog for Res {
/// The current through it.
let through = v(a, b) / r;
i(a, b) +> through;
}
module Src(a: Electrical) { dc: f64 = 1.0; }
analog for Src { v(a) +> dc; }
/// A copy of the input.
module Copy(in x: Bit, out y: Bit) {
/// Follows the input.
y = x;
}
/// What watches the copy.
digital for Copy {
/// Each rise.
on x.rise() { }
}
/// The load.
alias Load = Res { r: 2.0 };
module Top() {
/// The output node.
signal mid: Electrical;
/// The clock.
signal clk: Bit = false;
signal copied: Bit;
/// The source,
#[doc = "of one volt."]
let s = Src(mid);
/// The load resistor.
pub let load = Load(mid, gnd);
/// Twice the node.
pub let twice = 2.0 * v(mid);
let c = Copy(clk, copied);
}
"""


def test_metadata_carries_the_docs_and_paths_of_every_netlist_item(tmp_path: Path) -> None:
    """§21, A.4 rule 2: nodes, carriers, definitions, aliases, variables and documented items by their paths."""
    package = write_project(tmp_path, "netlist", DOCUMENTED_RUN, {"src/lib.msl": NETLIST_SOURCE})
    metadata = piperine.Project.open(package).session("main").metadata()
    param = next(param for param in metadata.params if param.path == "Top.load.r")
    assert (param.default, param.settable) == ("1.0", True)
    assert [(node.path, node.nature, node.docs) for node in metadata.nodes] == [("Top.mid", "Electrical", (" The output node.",))]
    carrier = next(carrier for carrier in metadata.carriers if carrier.path == "Top.clk")
    assert (carrier.value_type, carrier.docs) == ("Bit", (" The clock.",))
    drive = next(drive for drive in metadata.drives if drive.path == "Top.c.y")
    assert drive.docs == (" Follows the input.",)
    assert next(variable for variable in metadata.operating_point_variables if variable.path == "Top.twice").docs == (" Twice the node.",)
    assert next(item for item in metadata.items if item.path == "Top.twice").docs == (" Twice the node.",)
    assert next(alias for alias in metadata.aliases if alias.path == "Load").docs == (" The load.",)
    assert sorted((branch.instance, branch.plus, branch.minus, branch.kind) for branch in metadata.branches) == [
        ("Top.load", "Top.mid", "gnd", "flow"),
        ("Top.s", "Top.mid", "gnd", "potential"),
    ]
    assert [(instance.path, instance.module) for instance in metadata.instances] == [("Top", "Top"), ("Top.s", "Src"), ("Top.load", "Res"), ("Top.c", "Copy")]
    behavior = next(item for item in metadata.documentation if item.kind == "Behavior")
    assert (behavior.name, behavior.file, behavior.line, behavior.docs) == ("digital for Copy", "lib.msl", 23, (" What watches the copy.",))
    assert [doc for item in metadata.documentation if item.kind == "Port" for doc in item.docs] == [" First end."]


def test_each_let_is_documented_under_its_own_name(tmp_path: Path) -> None:
    """§21 rule 5, A.4 rule 2: a named `let` is listed under the name it binds, one of an `analog` block included."""
    package = write_project(tmp_path, "lets", DOCUMENTED_RUN, {"src/lib.msl": NETLIST_SOURCE})
    metadata = piperine.Project.open(package).session("main").metadata()
    assert [(item.name, item.docs[0]) for item in metadata.documentation if item.kind == "Let"] == [
        ("analog for Res.through", " The current through it."),
        ("Top.s", " The source,"),
        ("Top.load", " The load resistor."),
        ("Top.twice", " Twice the node."),
    ]
    through = next(variable for variable in metadata.operating_point_variables if variable.path == "Top.load.through")
    assert through.docs == (" The current through it.",)
