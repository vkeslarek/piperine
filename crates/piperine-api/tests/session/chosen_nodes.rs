//! A name of a node the run chooses (Part I §1.4.7, P2.4): `let y = if v(x) > 4.0 { x } else { p };` makes no hardware, and a probe of
//! `y` reads the node the condition chooses at each solve.

use piperine_api::{Project, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The design whose output `o` follows the larger half of a choice between the nodes `x` and `p`.
struct ChosenNode;

impl ChosenNode {
    /// `v(o)` at the operating point with `x` and `p` held at the given volts, where `analog` drives `o` and the body of the module
    /// holds `body`.
    fn output((x, p): (f64, f64), body: &str, analog: &str) -> f64 {
        let source = format!(
            "module Top() {{ signal x: Electrical; signal p: Electrical; signal o: Electrical; {body} }}\n\
             analog for Top {{ v(x) +> {x:.1}; v(p) +> {p:.1}; {analog} }}\n"
        );
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("chosen_nodes.msl");
        std::fs::write(&file, &source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{source}: {f}"));
        let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), print: vec!["o".into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{source}: {f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{source}: {f}"));
        let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{source}: {f}"));
        match &table.rows[0][1] {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}: {source}"),
        }
    }
}

#[test]
fn a_name_of_a_node_chosen_by_the_run_reads_the_node_chosen() {
    // the condition is `v(x) > 4`: with x = 3 V the name is `p`, 5 V; with x = 5 V it is `x`, 5 V, and not `p`, 1 V. Written in the block
    // and in the body of the module
    const CHOICE: &str = "let y = if v(x) > 4.0 { x } else { p };";
    for (held, expected) in [((3.0, 5.0), 5.0), ((5.0, 1.0), 5.0), ((3.0, 7.0), 7.0)] {
        for (body, analog) in [("", format!("{CHOICE} v(o) +> v(y);")), (CHOICE, "v(o) +> v(y);".to_string())] {
            let output = ChosenNode::output(held, body, &analog);
            assert!((output - expected).abs() < 1e-9, "x and p at {held:?}: {expected} V, found {output}");
        }
    }
    // a probe across two nodes: v(y) - v(x) = 5 - 3 = 2 V
    let across = ChosenNode::output((3.0, 5.0), "", &format!("{CHOICE} v(o) +> v(y, x);"));
    assert!((across - 2.0).abs() < 1e-9, "2 V, found {across}");
}
