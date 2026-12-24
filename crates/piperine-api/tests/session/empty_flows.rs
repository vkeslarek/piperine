//! The flow of a branch with no potential contribution, read by a module with a result (§11 rules 1 and 4): 0 where the module contributes
//! nothing to it, whether it has an `analog` block or none, and the sum of its contributions where it has some, read in the result,
//! through a `let`, as an argument and by a `ddx`, to which it is a probe like any other (§14.2.3).
#![cfg(unix)]

use piperine_api::{Project, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// Modules that read a flow, each placed by `Top` over two nodes held at 1 V and 3 V.
struct EmptyFlow;

impl EmptyFlow {
    /// `v(b)` of `Top` at the operating point, held at `read`; `declarations` are the modules `read` names through the placements
    /// `placements`.
    fn potential(declarations: &str, placements: &str, read: &str) -> f64 {
        let overrides = RequestOverrides { analysis: Some("op".into()), ..RequestOverrides::default() };
        let (source, table) = Self::table(declarations, placements, read, overrides);
        match table.rows.iter().find(|row| row[0] == TableCell::Text("Top.b".into())).map(|row| &row[1]) {
            Some(TableCell::Real(value)) => *value,
            other => panic!("{source}: a real, found {other:?}"),
        }
    }

    /// The design of [`Self::potential`] and what the run `overrides` of it prints of `v(b)`.
    fn table(declarations: &str, placements: &str, read: &str, overrides: RequestOverrides) -> (String, Table) {
        let source = format!(
            "{declarations}\nmodule Top() {{ signal a: Electrical; signal c: Electrical; signal b: Electrical; {placements} }}\n\
             analog for Top {{ v(a) +> 1.0; v(c) +> 3.0; v(b) +> {read}; }}\n"
        );
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("empty_flows.msl");
        std::fs::write(&file, &source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{source}: {f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), print: vec!["b".into()], ..overrides };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{source}: {f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{source}: {f}"));
        let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{source}: {f}"));
        (source, table)
    }

    /// Asserts that `v(b)` is `wanted` with the module `F` of two nodes, whose body is `body` and whose other items are `rest`, placed as
    /// `f` and read as `read`.
    fn assert_reads(body: &str, rest: &str, read: &str, wanted: f64) {
        let found = Self::potential(&format!("module F(x: Electrical, y: Electrical) -> f64 {{ {body} }}\n{rest}"), "let f = F(a, c);", read);
        assert!((found - wanted).abs() < 1e-9, "`{body}` `{rest}` read as `{read}`: {found}, not {wanted}");
    }
}

#[test]
fn the_flow_of_a_branch_nothing_contributes_to_is_zero_in_a_result() {
    for rest in ["", "analog for F {}", "analog for F { i(x) +> 7.0; }"] {
        // 2 + 0, with no `analog` block, an empty one and one that contributes to another branch
        EmptyFlow::assert_reads("i(y)", rest, "2.0 + f", 2.0);
        EmptyFlow::assert_reads("i(x, y)", rest, "2.0 + f", 2.0);
        // 0 + 1, times 4
        EmptyFlow::assert_reads("let n = i(y); n + 1.0", rest, "4.0 * f", 4.0);
    }
    // read twice, once in each direction: 5 + 0 - 0
    EmptyFlow::assert_reads("5.0 + i(x, y) - i(y, x)", "", "f", 5.0);
}

#[test]
fn the_flow_of_a_branch_nothing_contributes_to_is_zero_where_another_module_reads_it() {
    // an argument: 2 * 0 + 3
    let twice = "module Twice(n: f64) -> f64 { 2.0 * n + 3.0 }\nmodule Outer(p: Electrical) -> f64 { Twice(i(p)) }";
    assert_eq!(EmptyFlow::potential(twice, "let f = Outer(a);", "f"), 3.0);
    // a `let` the module publishes: 6 + 0
    assert_eq!(EmptyFlow::potential("module Meter(p: Electrical) { pub let z = i(p); }", "let m = Meter(a);", "6.0 + m.z"), 6.0);
}

#[test]
fn a_derivative_against_a_flow_nothing_contributes_to_is_that_of_a_probe() {
    // 3 + 2 * 0
    EmptyFlow::assert_reads("ddx(3.0 * i(x) + i(x) * i(x), i(x))", "", "f", 3.0);
    // another such flow is a constant to it, whichever is met first
    EmptyFlow::assert_reads("ddx(5.0 * i(y) + 2.0 * i(x), i(x))", "", "f", 2.0);
    EmptyFlow::assert_reads("ddx(5.0 * i(y) + v(x), i(x))", "", "4.0 + f", 4.0);
    // the other way round
    EmptyFlow::assert_reads("ddx(2.0 * i(x, y), i(y, x))", "", "f", -2.0);
    // through a `let`
    EmptyFlow::assert_reads("let n = 3.0 * i(x); ddx(n, i(x))", "", "f", 3.0);
}

#[test]
fn the_flow_a_module_contributes_is_read_by_its_placer() {
    // v(x) = 1 and v(y) = 3; the placer reads the sum, whichever way round the contribution names the branch
    for (block, wanted) in [
        ("i(x) +> 3.0;", 3.0),
        ("i(gnd, x) +> 3.0;", -3.0),
        ("i(x) +> v(x) / 2.0; i(x) +> v(y);", 3.5),
        ("if v(y) > 2.0 { i(x) +> 4.0; } else { i(x) +> 5.0; }", 4.0),
        ("for k in 0..3 { i(x) +> 1.0 + (k as f64); }", 6.0),
        ("let g = v(y); i(x) +> g; g = 7.0; i(y) +> g;", 3.0),
    ] {
        let rest = format!("analog for F {{ {block} }}");
        EmptyFlow::assert_reads("i(x)", &rest, "f", wanted);
        // 10 + 2 f
        EmptyFlow::assert_reads("let n = i(x); 10.0 + n * 2.0", &rest, "f", 10.0 + 2.0 * wanted);
    }
    // 3 at the first probe, 6 is the partial of the square there
    EmptyFlow::assert_reads("ddx(i(x) * i(x), i(x))", "analog for F { i(x) +> 3.0; }", "f", 6.0);
}

#[test]
fn each_placement_reads_the_flow_it_contributes_itself() {
    // f = 1 + 1 and h = 3 + f: the second placement reads the first, written in either order
    let module = "module F(x: Electrical, n: f64) -> f64 { i(x) }\nanalog for F { i(x) +> v(x) + n; }";
    for placements in ["let f = F(a, 1.0); let h = F(c, f);", "let h = F(c, f); let f = F(a, 1.0);"] {
        assert_eq!(EmptyFlow::potential(module, placements, "f + 10.0 * h"), 52.0, "{placements}");
    }
}

#[test]
fn a_parent_reads_the_flow_a_placed_child_contributes() {
    // §8.2.8: `R` stands at 1 V and draws 2 · v(p) + 1 = 3
    let child = |items: &str| format!("module H(x: f64) -> f64 {{ 3.0 * x }}\nmodule R(p: Electrical) {{ {items} }}\nanalog for R {{ i(p) +> 2.0 * v(p); i(p) +> 1.0; }}");
    let reads = [
        ("pub let z = i(p);", "r.z", 3.0),
        ("pub let z = i(gnd, p);", "5.0 + r.z", 2.0),
        ("let part = i(p); pub let z = part * part;", "r.z + r.z", 18.0),
        ("pub let z = (i(p), 7.0);", "r.z.0 + r.z.1", 10.0),
        ("pub let (x, y) = (i(p), 7.0);", "r.x", 3.0),
        ("pub let h = H(i(p));", "r.h", 9.0),
        ("for k in 0..3 { pub let z = i(p) * (k as f64); }", "r.z[2] - r.z[1]", 3.0),
        ("pub let z = p.inflow();", "r.z", 3.0),
    ];
    for (items, read, wanted) in reads {
        let found = EmptyFlow::potential(&child(items), "let r = R(a);", read);
        assert!((found - wanted).abs() < 1e-9, "{items} {read}: {found}, by hand {wanted}");
    }
    // the flow of a branch the child gives a potential is an unknown of the child: 2 V over the 4 S beside it, entering the source as -8
    let source = "module G(p: Electrical) {}\nanalog for G { i(p) +> 4.0 * v(p); }\nmodule R(p: Electrical) { signal n: Electrical; let load = G(n); pub let z = i(n); }\nanalog for R { v(n) +> 2.0; }";
    let found = EmptyFlow::potential(source, "let r = R(a);", "r.z");
    assert!((found + 8.0).abs() < 1e-9, "{found}, by hand -8");
    // through a child of the child
    let nested = format!("{}\nmodule M(p: Electrical) {{ pub let r = R(p); pub let w = 2.0 * r.z; }}", child("pub let z = i(p);"));
    assert!((EmptyFlow::potential(&nested, "let m = M(a);", "m.w + m.r.z") - 9.0).abs() < 1e-9);
}

#[test]
fn a_reaction_reads_the_flow_a_placed_child_contributes() {
    // the reaction at 1 ns stores 3 + 2 · v(p) = 5: the parent's own branches hold no flow of the child
    let child = "module R(p: Electrical) { pub let z = i(p); }\nanalog for R { i(p) +> 2.0 * v(p); }\ndigital for Top { on at(1.0e-9) { n <- 3.0 + r.z; } }";
    let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(2.0e-9), ..RequestOverrides::default() };
    let (source, table) = EmptyFlow::table(child, "signal n: Bit<f64> = 0.0; let r = R(a);", "n", overrides);
    match table.rows.last().and_then(|row| row.last()) {
        Some(TableCell::Real(value)) => assert!((value - 5.0).abs() < 1e-9, "{source}: {value}, by hand 5"),
        other => panic!("{source}: a real, found {other:?}"),
    }
}
