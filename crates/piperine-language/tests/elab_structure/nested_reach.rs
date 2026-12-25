//! Scope: `inst.name` through children of children at any depth, at elaboration (feature `nested-reach`, part III §8.2.8, §8.4.8):
//! the node, the carrier and the `let` over the solve of a cell three and four levels below the reader are reached by name, through
//! templates and in generation, in any text order, and a cycle of node connections through such a reach binds each port.


use piperine_ir::Ir;
use piperine_language::elaboration::{Elaborator, StructuralOverrides};
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::nested_reach::{MIXED_LETS, MODELS, READS};

/// The source text of a top that reads a node reached below one of its placements.
struct ReachingTop;

impl ReachingTop {
    /// The top that reads `reach` below the placement `placement`, with `reads` as its `analog` block.
    fn top(placement: &str, reads: &str) -> String {
        format!("module Top() {{ signal a: Electrical; signal o: Electrical; {placement} }}\nanalog for Top {{ potential(a) +> 1.0; {reads} }}\n")
    }

    /// Holds that `Top` reads the node at `reach` as the node of the design at that path, and that `ir` is well formed.
    fn binds(ir: &Ir, reach: &str) {
        assert_eq!(ir.check(), vec![], "{ir}");
        let reader = ir.instance_at("Top").expect("the top");
        let at = reader.body().nodes().iter().position(|node| node.name == reach).unwrap_or_else(|| panic!("`Top` reaches `{reach}`: {ir}"));
        assert_eq!(reader.node(at).expect("a bound node").path(), format!("Top.{reach}"));
    }
}

#[test]
fn a_node_is_reached_three_and_four_levels_below_the_reader() {
    // §8.2.8: `R.sn` names the storage node of the cell `R` places, whatever the depth of the chain: the reader's reached node
    // takes the name of the path and is the cell's own node, one node with every reached node on the way
    for (placement, reach, form) in READS {
        let ir = SourceElaboration::ir(&format!("{MODELS}{}", ReachingTop::top(placement, &format!("potential(o) +> v({reach}.sn);"))), "Top");
        let reader = ir.instance_at("Top").expect("the top");
        let at = reader.body().nodes().iter().position(|node| node.name == format!("{reach}.sn")).unwrap_or_else(|| panic!("{form}: `Top` reaches `{reach}.sn`"));
        assert_eq!(reader.node(at).expect("a bound node").path(), format!("Top.{reach}.sn"), "{form}");
        assert!(ir.instance_at(&format!("Top.{reach}")).is_some(), "{form}: the cell is placed at the path the read names");
    }
}

#[test]
fn a_param_and_a_let_over_the_params_read_the_value_the_placement_gives_three_and_four_levels_below() {
    // §8.2.8: `R.k` is the param of the cell the placement writes (`1.0 + j` in generation: 2.0 for `cells[1]`), and `R.twice` the
    // `let` over it: the reader lowers the value of the placement, not the module's default 1.0, for each (§8.2.25)
    for (placement, reach, k, form) in [
        ("let p = Level3(a);", "p.mid.c0", 1.0, "3 by name, the default"),
        ("let p = Block { cell: Cell { k: 3.0 } }(a);", "p.bank.c0", 3.0, "3 through templates"),
        ("let p = Wing { cell: Cell { k: 4.0 } }(a);", "p.block.bank.c0", 4.0, "4 through templates"),
        ("let p = GWing::<_>(a) { cell: Cell { k: 6.0 } };", "p.block.bank.c0", 6.0, "4 through generic templates"),
        ("let p = Grid { cell: Cell { k: 5.0 } }(a);", "p.row.cells[1]", 5.0, "3 through a template in generation"),
        ("let p = GPlane::<_>(a) { cell: Cell { k: 7.0 } };", "p.grid.row.cells[1]", 7.0, "4 through generic templates in generation"),
        ("let p = Tower(a);", "p.rows.cells[1]", 2.0, "3 by name in generation, `1.0 + j`"),
        ("let p = Tall(a);", "p.tower.rows.cells[1]", 2.0, "4 by name in generation, `1.0 + j`"),
    ] {
        let printed = |item: &str| SourceElaboration::ir(&format!("{MODELS}{}", ReachingTop::top(placement, &format!("potential(o) +> {reach}.{item};"))), "Top").print_structural();
        // the top's own drive `potential(a) +> 1.0` prints `direct 1.0` once: the read adds one more only at `k = 1.0`
        let own = usize::from(k == 1.0);
        assert_eq!(printed("k").matches(&format!("direct {k:?}")).count(), own + 1, "{form}: `{reach}.k` lowers to {k:?}: {}", printed("k"));
        assert!(printed("twice").contains(&format!("direct ({k:?} * 2.0)")), "{form}: `{reach}.twice` lowers to `{k:?} * 2.0`: {}", printed("twice"));
    }
}

#[test]
fn a_let_over_the_solve_reaches_the_node_it_reads_three_and_four_levels_below_the_reader() {
    // §8.2.8, §8.2.25 (GAPS L81): `R.vs` is `v(sn)` evaluated in the reader's context, so the reader reaches the cell's `sn`
    // though it names only `vs`
    for (placement, reach, form) in READS {
        let ir = SourceElaboration::ir(&format!("{MODELS}{}", ReachingTop::top(placement, &format!("potential(o) +> {reach}.vs;"))), "Top");
        let reader = ir.instance_at("Top").expect("the top");
        let at = reader.body().nodes().iter().position(|node| node.name == format!("{reach}.sn")).unwrap_or_else(|| panic!("{form}: `Top` reaches `{reach}.sn` for `vs`"));
        assert_eq!(reader.node(at).expect("a bound node").path(), format!("Top.{reach}.sn"), "{form}");
    }
}

#[test]
fn a_carrier_is_reached_three_and_four_levels_below_the_reader() {
    // §8.2.8 (GAPS L81): `R.q` names the carrier of the cell `R` places: the reader's reached carrier is bound to the cell's net
    for (placement, reach, form) in READS {
        let ir = SourceElaboration::ir(&format!("{MODELS}{}", ReachingTop::top(placement, &format!("potential(o) +> {reach}.q;"))), "Top");
        let reader = ir.instance_at("Top").expect("the top");
        let at = reader.body().carriers().iter().position(|carrier| carrier.name == format!("{reach}.q")).unwrap_or_else(|| panic!("{form}: `Top` reaches `{reach}.q`"));
        assert_eq!(reader.net(at).expect("a bound net").path(), format!("Top.{reach}.q"), "{form}");
    }
}

#[test]
fn a_reach_is_the_same_wherever_the_models_and_the_top_are_written() {
    // §8.2: the items of a design appear in any order: the top written before the models it places binds the same nodes and nets
    for (placement, reach, form) in READS {
        let reads = format!("potential(o) +> v({reach}.sn) + {reach}.vs + {reach}.q + {reach}.twice;");
        let forward = SourceElaboration::ir(&format!("{MODELS}{}", ReachingTop::top(placement, &reads)), "Top");
        let reverse = SourceElaboration::ir(&format!("{}{MODELS}", ReachingTop::top(placement, &reads)), "Top");
        let names = |ir: &Ir| {
            let reader = ir.instance_at("Top").expect("the top");
            let nodes: Vec<String> = reader.body().nodes().iter().enumerate().map(|(at, node)| format!("{}={}", node.name, reader.node(at).map_or_else(String::new, |n| n.path().to_string()))).collect();
            let nets: Vec<String> = reader.body().carriers().iter().enumerate().map(|(at, carrier)| format!("{}={}", carrier.name, reader.net(at).map_or_else(String::new, |n| n.path().to_string()))).collect();
            (nodes, nets)
        };
        assert_eq!(names(&forward), names(&reverse), "{form}");
    }
}

#[test]
fn a_cycle_of_node_connections_three_and_four_levels_deep_binds_each_port() {
    // §8.2.14, §8.3.5 (GAPS L82): a cross pair and a self-connection through `p.mid.c0.sn`, `p.top.mid.c0.sn` and the same through
    // templates and a generation bind each wrapper's port to the cell node it names; the reverse text order binds the same
    for (pair, own, path, reach) in [
        ("let p = Level3(q.mid.c0.sn); let q = Level3(p.mid.c0.sn);", "let p = Level3(p.mid.c0.sn);", "mid.c0", "mid.c0.sn"),
        ("let p = Level4(q.top.mid.c0.sn); let q = Level4(p.top.mid.c0.sn);", "let p = Level4(p.top.mid.c0.sn);", "top.mid.c0", "top.mid.c0.sn"),
        ("let p = Block { cell: Cell { } }(q.bank.c0.sn); let q = Block { cell: Cell { } }(p.bank.c0.sn);", "let p = Block { cell: Cell { } }(p.bank.c0.sn);", "bank.c0", "bank.c0.sn"),
        ("let p = Wing { cell: Cell { } }(q.block.bank.c0.sn); let q = Wing { cell: Cell { } }(p.block.bank.c0.sn);", "let p = Wing { cell: Cell { } }(p.block.bank.c0.sn);", "block.bank.c0", "block.bank.c0.sn"),
        ("let p = GBlock::<_>(q.bank.c0.sn) { cell: Cell { } }; let q = GBlock::<_>(p.bank.c0.sn) { cell: Cell { } };", "let p = GBlock::<_>(p.bank.c0.sn) { cell: Cell { } };", "bank.c0", "bank.c0.sn"),
        ("let p = GWing::<_>(q.block.bank.c0.sn) { cell: Cell { } }; let q = GWing::<_>(p.block.bank.c0.sn) { cell: Cell { } };", "let p = GWing::<_>(p.block.bank.c0.sn) { cell: Cell { } };", "block.bank.c0", "block.bank.c0.sn"),
        ("let p = GPlane::<_>(q.grid.row.cells[1].sn) { cell: Cell { } }; let q = GPlane::<_>(p.grid.row.cells[1].sn) { cell: Cell { } };", "let p = GPlane::<_>(p.grid.row.cells[1].sn) { cell: Cell { } };", "grid.row.cells[1]", "grid.row.cells[1].sn"),
        ("let p = Grid { cell: Cell { } }(q.row.cells[1].sn); let q = Grid { cell: Cell { } }(p.row.cells[1].sn);", "let p = Grid { cell: Cell { } }(p.row.cells[1].sn);", "row.cells[1]", "row.cells[1].sn"),
        ("let p = Plane { cell: Cell { } }(q.grid.row.cells[1].sn); let q = Plane { cell: Cell { } }(p.grid.row.cells[1].sn);", "let p = Plane { cell: Cell { } }(p.grid.row.cells[1].sn);", "grid.row.cells[1]", "grid.row.cells[1].sn"),
    ] {
        for text in [format!("{MODELS}module Top() {{ {pair} }}"), format!("module Top() {{ {pair} }}{MODELS}")] {
            let ir = SourceElaboration::ir(&text, "Top");
            assert_eq!(SourceElaboration::node_paths(&ir, &format!("Top.p.{path}")), [format!("Top.q.{reach}"), format!("Top.p.{reach}")], "{pair}");
            assert_eq!(SourceElaboration::node_paths(&ir, &format!("Top.q.{path}")), [format!("Top.p.{reach}"), format!("Top.q.{reach}")], "{pair}");
        }
        let ir = SourceElaboration::ir(&format!("{MODELS}module Top() {{ {own} }}"), "Top");
        assert_eq!(SourceElaboration::node_paths(&ir, &format!("Top.p.{path}")), [format!("Top.p.{reach}"), format!("Top.p.{reach}")], "{own}");
    }
}

#[test]
fn a_missing_or_private_item_is_e0343_three_and_four_levels_below_the_reader() {
    // §8.2.8: an item the cell lacks is `E0161` (re-pinned from `E0343` by GEN-02 AC 2) and one it keeps private `E0343` at any
    // depth, from the checker where the path names modules and at elaboration where a template does, never a silent reach
    for (placement, reach, form) in READS {
        for (item, wanted) in [("missing", "E0161"), ("hidden", "E0343")] {
            let src = format!("{MODELS}{}", ReachingTop::top(placement, &format!("potential(o) +> {reach}.{item};")));
            let design = SourceElaboration::design(&src);
            let mut codes: Vec<String> = design.diagnostics().iter().map(|d| d.diagnostic.code.to_string()).collect();
            if codes.is_empty() {
                codes = SourceElaboration::codes(&SourceElaboration::run(&src, "Top").expect_err("out of reach"));
            }
            assert!(codes.iter().all(|code| code == wanted) && !codes.is_empty(), "{form}: {item}: {codes:?}");
        }
    }
}

#[test]
fn a_drive_of_a_resolved_carrier_of_a_cell_three_levels_down_is_held_beside_the_cells_own() {
    // §5.2.2, §8.2.8: `p.mid.c0.line = false` holds a drive of the cell's resolved net: the net's resolver takes two drives, the
    // top's (`Top#0`) and the cell's own (`Top.p.mid.c0#0`)
    let src = "nature AndWire; impl Discrete<bool> for AndWire {}\nimpl Resolve<bool> for AndWire { fn resolve<const N: usize>(d: [bool; N]) -> bool { d.iter().fold(true, |acc, x| acc && x) } }\n\
               module Pin() { pub signal line: AndWire; line = true; }\nmodule Level2() { pub let c0 = Pin(); }\nmodule Level3() { pub let mid = Level2(); }\n\
               module Top() { let p = Level3(); p.mid.c0.line = false; }";
    let printed = SourceElaboration::ir(src, "Top").print_structural();
    let net = printed.lines().find(|line| line.starts_with("net Top.p.mid.c0.line:")).expect("the cell's net");
    assert!(net.contains("resolved by Top.p.mid.c0.line$resolve of bool drives (Top.p.mid.c0.line$drive0, Top.p.mid.c0.line$drive1)"), "{net}");
    assert!(net.contains("held by (Top#0, Top.p.mid.c0#0)"), "{net}");
}

#[test]
fn a_reach_refused_for_its_cause_reports_that_cause_once() {
    // §8.2.8 (closes GAPS L94): a module that declares nodes in generation is read through as any other: the reached node is found by
    // its name in the child's body, wherever the generated nodes put it. What a read is refused for is said once: an element the
    // generation never made is one `E0342` (§8.2.23)
    let models = format!(
        "{MODELS}module GenMid(a: Electrical) {{ for j in 0..2 {{ pub signal s: Electrical; }} pub let mid = Level2(a); }}\n\
         module GenCell(a: Electrical) {{ for j in 0..2 {{ pub signal s: Electrical; }} pub let c0 = Cell(a); }}\n"
    );
    for (placement, reach) in [("let p = GenMid(a);", "p.mid.c0.sn"), ("let p = GenCell(a);", "p.c0.sn"), ("let p = GenCell(a);", "p.s[1]")] {
        let ir = SourceElaboration::ir(&format!("{models}{}", ReachingTop::top(placement, &format!("potential(o) +> v({reach});"))), "Top");
        ReachingTop::binds(&ir, reach);
    }
    let found = SourceElaboration::run(&format!("{models}{}", ReachingTop::top("let p = GenCell(a);", "potential(o) +> v(p.s[2]);")), "Top").expect_err("no third element");
    assert_eq!(SourceElaboration::codes(&found), ["E0342"], "{found:?}");
}

#[test]
fn a_read_through_an_instance_of_a_module_with_a_result_reaches_the_child_it_places() {
    // §8.3, §8.2.8: `HW` has a result, so its code joins the body of `Top`, and the module it places is an instance under it: `Top`
    // reads the node `sn` of its cell as it reads one of its own children's
    let source = format!("{MODELS}module HW(x: f64) -> f64 {{ signal n: Electrical; pub let w = Level2(n); x }}\n{}", ReachingTop::top("let h = HW(1.0);", "potential(o) +> v(h.w.c0.sn);"));
    let ir = SourceElaboration::run(&source, "Top").unwrap_or_else(|found| panic!("{:?}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>()));
    assert_eq!(ir.check(), vec![], "{ir}");
    assert!(ir.instance_at("Top.h.w.c0").is_some(), "the cell is an instance under `h`: {ir}");
    let top = ir.instance_at("Top").expect("the top");
    assert!(top.body().nodes().iter().any(|node| node.name == "h.w.c0.sn"), "`Top` reaches the node: {ir}");
}

#[test]
fn a_let_over_the_solve_three_and_four_levels_below_the_reader_is_elaborated_in_one_pass() {
    // §8.2.25 (verification finding 7): `R.vs` is `v(sn)` read in the reader's context, so the node `sn` it names is a demand of
    // each hop, known from the text before the first pass; so are the names a `let` reads through another `let` of its module
    // (`vs2 = vs + v(a)`: the node `sn` through `vs`, and the port `a`). A form whose hops the text names takes one pass, never one
    // for each level
    let models = MODELS.replace("pub let vs = v(sn);", "pub let vs = v(sn); pub let vs2 = vs + v(a);");
    for (placement, reach, form) in READS.iter().filter(|(placement, _, _)| !placement.contains("::<_>")) {
        for item in ["vs", "vs2"] {
            let design = SourceElaboration::design(&format!("{models}{}", ReachingTop::top(placement, &format!("potential(o) +> {reach}.{item};"))));
            let (result, statistics) = Elaborator::new(&design).run_with_statistics("Top", &StructuralOverrides::none());
            let ir = result.unwrap_or_else(|d| panic!("{form}: {item}: {d:?}"));
            let reader = ir.instance_at("Top").expect("the top");
            assert!(reader.body().nodes().iter().any(|node| node.name == format!("{reach}.sn")), "{form}: {item}: `Top` reaches `{reach}.sn`");
            assert_eq!(statistics.passes, 1, "{form}: `{reach}.{item}` is elaborated in one pass");
        }
    }
}

#[test]
fn every_read_whose_hops_the_text_names_is_elaborated_in_one_pass() {
    // verification finding 8: the demands of a read through children of children are known from the text before the first pass
    // (`reach_seed.rs`), so every item of the cell (a node, a `let` over the solve, a carrier, a param, a `let` over the params) is
    // one pass in every form, by name, through templates, a template placed through a template and in generation, and so is a
    // cycle of node connections. The one rerun left is the documented fallback: a `let` of a cell placed through a type parameter
    // (`GBank<C>`'s `cell(a)`), whose module the text does not name, so the names that `let` reads are found by running, one pass
    // for each level below the reader
    let elaborate = |src: &str| {
        let design = SourceElaboration::design(src);
        let (result, statistics) = Elaborator::new(&design).run_with_statistics("Top", &StructuralOverrides::none());
        assert!(result.is_ok(), "{src}: {:?}", result.err());
        statistics.passes
    };
    for (placement, reach, form) in READS {
        let through_type_parameter = placement.contains("::<_>");
        let depth = if form.starts_with('4') { 4 } else { 3 };
        for (item, read) in [("sn", format!("v({reach}.sn)")), ("vs", format!("{reach}.vs")), ("q", format!("{reach}.q")), ("k", format!("{reach}.k")), ("twice", format!("{reach}.twice"))] {
            let expected = if through_type_parameter && item == "vs" { depth } else { 1 };
            let passes = elaborate(&format!("{MODELS}{}", ReachingTop::top(placement, &format!("potential(o) +> {read};"))));
            assert_eq!(passes, expected, "{form}: `{read}`");
        }
    }
    for cycle in [
        "let p = Level3(q.mid.c0.sn); let q = Level3(p.mid.c0.sn);",
        "let p = Level4(p.top.mid.c0.sn);",
        "let p = Holder { make: Bank { cell: Cell { } } }(q.b.c0.sn); let q = Holder { make: Bank { cell: Cell { } } }(p.b.c0.sn);",
        "let p = Plane { cell: Cell { } }(q.grid.row.cells[1].sn); let q = Plane { cell: Cell { } }(p.grid.row.cells[1].sn);",
        "let p = Tall(q.tower.rows.cells[1].sn); let q = Tall(p.tower.rows.cells[1].sn);",
        "let p = GPlane::<_>(q.grid.row.cells[1].sn) { cell: Cell { } }; let q = GPlane::<_>(p.grid.row.cells[1].sn) { cell: Cell { } };",
    ] {
        assert_eq!(elaborate(&format!("{MODELS}module Top() {{ {cycle} }}")), 1, "{cycle}");
    }
}


#[test]
fn a_refusal_of_another_cause_hides_no_refusal_of_a_read() {
    // verification finding 9: two reads refused for two causes say both, and neither hides the other: an element that a module's
    // generation never made (`E0342`), and an item that the module a template gives lacks (`E0161`), three and four levels down
    let models = format!("{MODELS}module GenCell(a: Electrical) {{ for j in 0..2 {{ pub signal s: Electrical; }} pub let c0 = Cell(a); }}\n");
    for (placement, reads) in [
        ("let g = GenCell(a); let r = GBlock::<_>(a) { cell: Cell { } };", "v(g.s[2]) + v(r.bank.c0.none)"),
        ("let g = GenCell(a); let r = GWing::<_>(a) { cell: Cell { } };", "v(g.s[2]) + v(r.block.bank.c0.none)"),
    ] {
        let found = SourceElaboration::run(&format!("{models}{}", ReachingTop::top(placement, &format!("potential(o) +> {reads};"))), "Top").expect_err("both reads are refused");
        assert_eq!(SourceElaboration::codes(&found), ["E0342", "E0161"], "{reads}: {found:?}");
    }
}

/// Modules with a result placed by a child of the top: one with a node of its own, one that places a child, one with a port the child
/// holds at ground.
const OPERATORS: &str = "module HN(x: f64) -> f64 { pub signal n: Electrical; x }\n\
module HW(x: f64) -> f64 { signal n: Electrical; pub let w = Level2(n); x }\n\
module HP(p: Electrical) -> f64 { v(p) }\n\
module MidH(a: Electrical) { pub let h = HN(2.5); }\nmodule TopH(a: Electrical) { pub let m = MidH(a); }\n\
module MidW(a: Electrical) { pub let h = HW(1.0); }\nmodule MidP(a: Electrical) { pub let h = HP(gnd); }\n\
module MidG(a: Electrical) { for j in 0..2 { pub let h = HN(2.5); pub let c = Cell(a); } }\n";

#[test]
fn gen02_ac1_path_b_i_c_goes_through_named() {
    // GEN-02 AC 1 (C299, closes GAPS L96), §8.2.8: a path goes through named and generated instances, operators among them, to any
    // `pub` item; the reader's slot is the item itself
    let models = format!("{MODELS}{OPERATORS}");
    for (placement, reach) in [
        ("let r = MidH(a);", "r.h.n"),
        ("let r = TopH(a);", "r.m.h.n"),
        ("let r = MidW(a);", "r.h.w.c0.sn"),
        ("let r = MidG(a);", "r.h[1].n"),
        ("let r = MidG(a);", "r.c[1].sn"),
        // another placement is connected to the node, whatever the order of the two
        ("let c = Cell(r.h.n); let r = MidH(a);", "r.h.n"),
    ] {
        let ir = SourceElaboration::ir(&format!("{models}{}", ReachingTop::top(placement, &format!("potential(o) +> v({reach});"))), "Top");
        ReachingTop::binds(&ir, reach);
    }
    // the port of an operator is the node its placement connects: here ground, which the reader's slot is merged with
    let ir = SourceElaboration::ir(&format!("{models}{}", ReachingTop::top("let r = MidP(a);", "potential(o) +> v(r.h.p);")), "Top");
    assert_eq!(ir.check(), vec![], "{ir}");
    // the result of the operator is read by its name
    let printed = SourceElaboration::ir(&format!("{models}{}", ReachingTop::top("let r = MidH(a);", "potential(o) +> r.h;")), "Top").print_structural();
    assert!(printed.contains("direct 2.5"), "{printed}");
}

/// An operator whose result is a struct: `b` is a field of it and a `pub` item too, `scaled` an item alone.
struct NamedResult;

impl NamedResult {
    /// The IR of a `Top` that contributes `g.name`, `g` being the operator.
    fn read(name: &str) -> String {
        let source = format!("#[derive(Repr)] struct Pair {{ a: f64, b: f64 }}\nmodule G(x: f64) -> Pair {{ k: f64 = 3.0; pub let b = k * 7.5; pub let scaled = k * 2.25; Pair {{ a: x, b: k + 100.25 }} }}\n{}", ReachingTop::top("let g = G(1.0);", &format!("potential(o) +> g.{name};")));
        let ir = SourceElaboration::ir(&source, "Top");
        assert_eq!(ir.check(), vec![], "{ir}");
        ir.print_structural()
    }
}

#[test]
fn a_member_of_the_result_hides_the_pub_item_of_its_name() {
    // §8.2.8 (question 31): the name reads the result, 3.0 + 100.25, and not the item, 3.0 * 7.5
    let printed = NamedResult::read("b");
    assert!(printed.contains("100.25") && !printed.contains("7.5"), "{printed}");
}

#[test]
fn a_member_of_the_result_is_read_whatever_the_module_declares() {
    // §8.2.14: the member reads the result, 104.25, with no item of its name (`a`), an item that is not `pub` (`b`), an item of
    // another type (`c`), and of a type a generic parameter stands for or of a tuple
    let top = |module: &str, placed: &str, read: &str| format!("#[derive(Repr)] struct Three {{ a: f64, b: f64, c: f64 }}\n{module}\n{}", ReachingTop::top(&format!("let g = {placed};"), &format!("potential(o) +> g.{read};")));
    let items = "let b = 7.5; pub let c = 7u8;";
    for (module, placed, read) in [
        (format!("module G(x: f64) -> Three {{ {items} Three {{ a: 104.25, b: x, c: x }} }}"), "G(1.0)", "a"),
        (format!("module G(x: f64) -> Three {{ {items} Three {{ a: x, b: 104.25, c: x }} }}"), "G(1.0)", "b"),
        (format!("module G(x: f64) -> Three {{ {items} Three {{ a: x, b: x, c: 104.25 }} }}"), "G(1.0)", "c"),
        (format!("module G<T: Repr>(x: T) -> T {{ {items} x }}"), "G(Three { a: 104.25, b: 1.0, c: 1.0 })", "a"),
        (format!("module G<T: Repr>(x: T) -> T {{ {items} x }}"), "G(Three { a: 1.0, b: 104.25, c: 1.0 })", "b"),
        (format!("module G<T: Repr>(x: T) -> T {{ {items} x }}"), "G(Three { a: 1.0, b: 1.0, c: 104.25 })", "c"),
        ("module G(x: f64) -> (f64, f64) { (x, 104.25) }".to_string(), "G(1.0)", "1"),
    ] {
        let source = top(&module, placed, read);
        let ir = SourceElaboration::ir(&source, "Top");
        assert_eq!(ir.check(), vec![], "{source}\n{ir}");
        assert!(ir.print_structural().contains("104.25"), "{source}\n{ir}");
    }
}

#[test]
fn a_name_the_result_does_not_have_is_the_pub_item() {
    // §8.2.8 (question 31): `Pair` has no `scaled`, so it is the item of the module, 3.0 * 2.25
    let printed = NamedResult::read("scaled");
    assert!(printed.contains("2.25") && !printed.contains("7.5"), "{printed}");
}

#[test]
fn gen02_ac2_path_names_item_not_pub_report_e0343() {
    // GEN-02 AC 2 (C300), §8.2.8: an item that is not `pub` is E0343, a name of no item E0161, by name and through an operator (a probe
    // of a node that is not `pub` is §6 rule 7's E0244)
    let models = format!("{MODELS}{OPERATORS}module HQ(x: f64) -> f64 {{ signal hidden: Electrical; x }}\nmodule MidQ(a: Electrical) {{ signal own: Electrical; pub let h = HQ(1.0); let c = Cell(a); }}\n");
    for (read, code) in [("r.own", "E0343"), ("r.h.hidden", "E0343"), ("r.c.sn", "E0343"), ("r.none", "E0161"), ("r.h.none", "E0161")] {
        // the names the text says are resolved before anything is elaborated
        let design = SourceElaboration::design(&format!("{models}{}", ReachingTop::top(&format!("let r = MidQ(a); let c = Cell({read});"), "")));
        assert_eq!(SourceElaboration::codes(design.diagnostics()), [code], "{read}");
    }
}

#[test]
fn a_let_over_the_solve_and_a_param_reads_the_value_the_placement_gives_one_three_and_four_levels_below() {
    // §8.2.25 (verification finding 10): a `let` of the cell that reads a param and the solve (`deep = k * vs`, `gated = if k > 0.5
    // { vs } else { 0.0 }`, `gi = g * v(sn)`) is lowered in the reader's context with each param at the value the placement gives,
    // else the default (`g = 0.5`), never refused: one level below (`p`), three and four by name, through templates and in
    // generation, and through a type parameter. A form whose hops the text names takes one pass (C25: the type parameter, one pass
    // for each level below the reader)
    let models = MODELS.replace("pub let vs = v(sn);", MIXED_LETS);
    for (placement, reach, k, g, passes) in [
        ("let p = Cell(a) { k: 2.0, g: 3.0 };", "p", 2.0, 3.0, 1),
        ("let p = Level3(a);", "p.mid.c0", 1.0, 0.5, 1),
        ("let p = Level4(a);", "p.top.mid.c0", 1.0, 0.5, 1),
        ("let p = Block { cell: Cell { k: 3.0, g: 2.0 } }(a);", "p.bank.c0", 3.0, 2.0, 1),
        ("let p = Wing { cell: Cell { k: 4.0, g: 3.0 } }(a);", "p.block.bank.c0", 4.0, 3.0, 1),
        ("let p = Grid { cell: Cell { k: 0.25 } }(a);", "p.row.cells[1]", 0.25, 0.5, 1),
        ("let p = Tower(a);", "p.rows.cells[1]", 2.0, 0.5, 1),
        ("let p = Tall(a);", "p.tower.rows.cells[1]", 2.0, 0.5, 1),
        ("let p = GPlane::<_>(a) { cell: Cell { k: 7.0, g: 1.5 } };", "p.grid.row.cells[1]", 7.0, 1.5, 4),
    ] {
        for (item, lowered) in [("deep", format!("({k:?} * probe(")), ("gated", format!("if ({k:?} > 0.5) {{ probe(")), ("gi", format!("({g:?} * probe("))] {
            let design = SourceElaboration::design(&format!("{models}{}", ReachingTop::top(placement, &format!("potential(o) +> {reach}.{item};"))));
            let (result, statistics) = Elaborator::new(&design).run_with_statistics("Top", &StructuralOverrides::none());
            let printed = result.unwrap_or_else(|d| panic!("{reach}.{item}: {d:?}")).print_structural();
            let read = printed.lines().find(|line| line.contains("b1.potential +> direct")).unwrap_or_else(|| panic!("{reach}.{item}: the read of `o`: {printed}"));
            assert!(read.contains(&lowered) && read.contains(&format!("{reach}.sn")), "{reach}.{item} lowers `{lowered}` over the cell's node: {read}");
            assert_eq!(statistics.passes, passes, "{reach}.{item}");
        }
    }
}

#[test]
fn a_given_value_over_a_param_of_the_reader_is_read_in_place_one_and_three_levels_below() {
    // §8.2.25 (verification finding 11): a placement that gives a param a value over a param of the reader that is not a key
    // (`Cell(a) { k: m * 2.0 }`, the reader's `m` a param the host may set) keeps its reach: `v(R.sn)` and `R.vs` read the cell's
    // node, and `R.deep` (`k * vs`) reads `k` as the reader's own expression, lowered where the value is written: one level below,
    // three by name with `m` handed down through each wrapper's param, and three in generation. One pass each
    let models = format!(
        "{}module RL2(a: Electrical) {{ g2: f64 = 1.0; pub let c0 = Cell(a) {{ k: g2 * 2.0 }}; }}\nmodule RL3(a: Electrical) {{ m3: f64 = 1.0; pub let mid = RL2(a) {{ g2: m3 }}; }}\n\
         module RRows(a: Electrical) {{ m3: f64 = 1.0; for j in 0..2 {{ pub let cells = Cell(a) {{ k: m3 * 2.0 }}; }} }}\nmodule RTower(a: Electrical) {{ m4: f64 = 1.0; pub let rows = RRows(a) {{ m3: m4 * 0.5 }}; }}\n",
        MODELS.replace("pub let vs = v(sn);", MIXED_LETS)
    );
    for (placement, reach, k) in [
        ("let c = Cell(a) { k: m * 2.0 };", "c", "(m * 2.0)"),
        ("let p = RL3(a) { m3: m };", "p.mid.c0", "(m * 2.0)"),
        ("let p = RTower(a) { m4: m };", "p.rows.cells[1]", "((m * 0.5) * 2.0)"),
    ] {
        for (read, lowered) in [(format!("v({reach}.sn)"), "probe(".to_string()), (format!("{reach}.vs"), "probe(".to_string()), (format!("{reach}.deep"), format!("({k} * probe("))] {
            let src = format!("{models}module Top() {{ m: f64 = 1.5; signal a: Electrical; signal o: Electrical; {placement} }}\nanalog for Top {{ potential(a) +> 1.0; potential(o) +> {read}; }}\n");
            let design = SourceElaboration::design(&src);
            let (result, statistics) = Elaborator::new(&design).run_with_statistics("Top", &StructuralOverrides::none());
            let printed = result.unwrap_or_else(|d| panic!("`{read}` under `{placement}`: {d:?}")).print_structural();
            let line = printed.lines().find(|line| line.contains("b1.potential +> direct")).unwrap_or_else(|| panic!("{read}: the read of `o`: {printed}"));
            assert!(line.contains(&lowered) && line.contains(&format!("{reach}.sn")), "`{read}` lowers `{lowered}` over the cell's node: {line}");
            assert_eq!(statistics.passes, 1, "{read}");
        }
    }
}

#[test]
fn a_placement_with_a_false_where_or_a_missing_param_is_reported_once_through_a_reach() {
    // §8.1.16 (verification finding 12): a false `where` (`E0317`) or a required param left out (`E0319`) is the placement's own
    // diagnostic, reported once: the reach frame that reads the child (one level and three levels below) reports nothing again
    let models = "module W(a: Electrical) { r: f64 = 1.0 where r > 0.0; pub signal sn: Electrical; }\nanalog for W { i(a, sn) +> v(a, sn) * r; }\n\
                  module WR(a: Electrical) { r: f64; pub signal sn: Electrical; }\nanalog for WR { i(a, sn) +> v(a, sn) * r; }\n\
                  module WL2(a: Electrical) { pub let c0 = W(a) { r: -1.0 }; }\nmodule WL3(a: Electrical) { pub let mid = WL2(a); }\n\
                  module WRL2(a: Electrical) { pub let c0 = WR(a); }\nmodule WRL3(a: Electrical) { pub let mid = WRL2(a); }\n";
    for (placement, read, code) in [
        ("let p = W(a) { r: -1.0 };", "v(p.sn)", "E0317"),
        ("let p = WL3(a);", "v(p.mid.c0.sn)", "E0317"),
        ("let p = WR(a);", "v(p.sn)", "E0319"),
        ("let p = WRL3(a);", "v(p.mid.c0.sn)", "E0319"),
    ] {
        let found = SourceElaboration::run(&format!("{models}{}", ReachingTop::top(placement, &format!("potential(o) +> {read};"))), "Top").expect_err("the placement is refused");
        assert_eq!(SourceElaboration::codes(&found), [code], "`{read}` under `{placement}`: {:?}", found.iter().map(|d| d.diagnostic.message.clone()).collect::<Vec<_>>());
    }
}

#[test]
fn a_placement_in_generation_reads_a_param_of_its_module_and_the_loop_variable() {
    // §8.2.23, §8.1.16: a param value written in generation over a param of the module that holds it (not a key) and the loop
    // variable (`k: m3 + (j as f64)`) is each instance's own constant: the module's param at the value its placement gives
    // (`m3 = m4 * 0.5`, `m4 = m = 1.5`) and the iteration's `j`. A read three levels below the reader of the cell's node, `vs` and
    // `deep = k * vs` reads that same `k` in place, the loop variable of its iteration included
    let models = format!(
        "{}module GRows(a: Electrical) {{ m3: f64 = 1.0; for j in 0..2 {{ pub let cells = Cell(a) {{ k: m3 + (j as f64) }}; }} }}\n\
         module GTower(a: Electrical) {{ m4: f64 = 1.0; pub let rows = GRows(a) {{ m3: m4 * 0.5 }}; }}\n",
        MODELS.replace("pub let vs = v(sn);", MIXED_LETS)
    );
    let top = |read: &str| format!("{models}module Top() {{ m: f64 = 1.5; signal a: Electrical; signal o: Electrical; let p = GTower(a) {{ m4: m }}; }}\nanalog for Top {{ potential(a) +> 1.0; potential(o) +> {read}; }}\n");
    let ir = SourceElaboration::ir(&top("1.0"), "Top");
    for (iteration, k) in [(0, 1.5 * 0.5), (1, 1.5 * 0.5 + 1.0)] {
        let cell = ir.instance_at(&format!("Top.p.rows.cells[{iteration}]")).unwrap_or_else(|| panic!("cells[{iteration}] is placed"));
        assert_eq!(cell.param(0), Some(&piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(k))), "cells[{iteration}].k is m3 + j");
    }
    for (read, lowered) in [("v(p.rows.cells[1].sn)", "probe("), ("p.rows.cells[1].vs", "probe("), ("p.rows.cells[1].deep", "(((m * 0.5) + (1i32 as f64)) * probe(")] {
        let printed = SourceElaboration::ir(&top(read), "Top").print_structural();
        let line = printed.lines().find(|line| line.contains("b1.potential +> direct")).unwrap_or_else(|| panic!("{read}: the read of `o`: {printed}"));
        assert!(line.contains(lowered) && line.contains("p.rows.cells[1].sn"), "`{read}` lowers `{lowered}` over the cell's node: {line}");
    }
}

#[test]
fn a_param_in_generation_over_a_param_and_the_loop_variable_reads_through_three_levels() {
    // §8.2.8, §8.2.23: `R.k` and `R.twice` of a cell whose `k` the placement gives over a param of its module and the loop
    // variable (`k: m3 + (j as f64)`): the loop variable is a constant of the iteration, and `m3` is `m4 * 0.5` with `m4` the reader's
    // own `m`. No position here needs a constant, so none of them is structural (§8.1.2): the reader reads each iteration's `k` over
    // `m` in place, and a host write of `m` reaches it
    let models = format!(
        "{MODELS}module GRows(a: Electrical) {{ m3: f64 = 1.0; for j in 0..2 {{ pub let cells = Cell(a) {{ k: m3 + (j as f64) }}; }} }}\n\
         module GTower(a: Electrical) {{ m4: f64 = 1.0; pub let rows = GRows(a) {{ m3: m4 * 0.5 }}; }}\n"
    );
    for (read, lowered) in [("p.rows.cells[1].k", "direct ((m * 0.5) + (1i32 as f64))"), ("p.rows.cells[1].twice", "direct (((m * 0.5) + (1i32 as f64)) * 2.0)"), ("p.rows.cells[0].k", "direct ((m * 0.5) + (0i32 as f64))"), ("p.rows.cells[0].twice", "direct (((m * 0.5) + (0i32 as f64)) * 2.0)")] {
        let src = format!("{models}module Top() {{ m: f64 = 1.5; signal a: Electrical; signal o: Electrical; let p = GTower(a) {{ m4: m }}; }}\nanalog for Top {{ potential(a) +> 1.0; potential(o) +> {read}; }}\n");
        let printed = SourceElaboration::ir(&src, "Top").print_structural();
        let line = printed.lines().find(|line| line.contains("b1.potential +> direct")).unwrap_or_else(|| panic!("{read}: the read of `o`: {printed}"));
        assert!(line.ends_with(lowered), "`{read}` lowers `{lowered}`: {line}");
    }
}

/// A module that places two cells in generation, each `k` over a param of the module and the loop variable, and reads `read` of
/// them one level below in its own `analog` block; the top places it at `m = 0.25`.
const OWN_GENERATED: &str = "module Cell(a: Electrical) { pub k: f64 = 1.0; pub signal sn: Electrical; }\nanalog for Cell { i(a, sn) +> v(a, sn) * k; }\n\
                             module Ac(a: Electrical, o: Electrical) { m: f64 = 0.5; for j in 0..2 { pub let c = Cell(a) { k: m + (j as f64) }; } }\n\
                             analog for Ac { potential(o) +> READ; }\n\
                             module Top() { signal a: Electrical; signal o: Electrical; let p = Ac(a, o) { m: 0.25 }; }\nanalog for Top { potential(a) +> 1.0; }\n";

#[test]
fn a_body_reads_the_param_of_its_own_generated_child_over_a_param_and_the_loop_variable() {
    // §8.2.8, §8.2.23 (verification finding 13): `c[1].k` with `k: m + (j as f64)` is the iteration's value, the loop variable bound
    // as it is for a child of a child (C35). `m` is a param of the reader that no position needing a constant reads, so it is not
    // structural (§8.1.2): `k` is read over it in place
    for (read, lowered) in [("c[1].k", "direct (m + (1i32 as f64))"), ("c[0].k", "direct (m + (0i32 as f64))")] {
        let printed = SourceElaboration::ir(&OWN_GENERATED.replace("READ", read), "Top").print_structural();
        assert!(printed.lines().any(|line| line.trim() == format!("b0.potential +> {lowered}")), "`{read}` lowers `{lowered}`: {printed}");
    }
}

#[test]
fn a_condition_over_the_param_of_an_own_generated_child_reads_the_iterations_value() {
    // §8.2.23 (verification finding 13): the same read under an `if` reads the iteration's `k` over `m` in place, never `E0321`
    for (read, lowered) in [
        ("if c[1].k > 1.0 { v(c[1].sn) } else { 0.0 }", "direct if ((m + (1i32 as f64)) > 1.0) { probe(\"c[1].sn\", gnd) } else { 0.0 }"),
        ("if c[0].k > 1.0 { v(c[0].sn) } else { 0.0 }", "direct if ((m + (0i32 as f64)) > 1.0) { probe(\"c[0].sn\", gnd) } else { 0.0 }"),
    ] {
        let printed = SourceElaboration::ir(&OWN_GENERATED.replace("READ", read), "Top").print_structural();
        assert!(printed.lines().any(|line| line.trim() == format!("b0.potential +> {lowered}")), "`{read}` lowers `{lowered}`: {printed}");
    }
}
