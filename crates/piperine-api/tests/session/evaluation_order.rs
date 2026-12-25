//! What a run evaluates and in what order: the initializer of a `let` runs where it is written, read or not, so an exit or a
//! fault in it happens (§1.7.11); `place op= value` evaluates each index once, before `value` (§1.5.12); the receiver of an
//! intrinsic method runs before its arguments (§1.5.18); and `decode` gives back every variant `encode` laid out (§2).

use piperine_api::{Failure, Project, RecordField, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// A transient of 2 ns over a design written in a file of its own.
pub struct Evaluated;

impl Evaluated {
    /// The `x` that closes a statement's records.
    const MARK: i128 = 999;

    /// The table of `source`, top `Top`, printing `print`, and every record of the run.
    fn run(source: &str, print: &[String]) -> (Result<Table, Failure>, Kept) {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("evaluation_order.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{source}: {f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), print: print.to_vec(), stop: Some(2e-9), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{source}: {f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{source}: {f}"));
        let mut kept = Kept::default();
        let table = session.run(&mut kept);
        (table, kept)
    }

    /// Asserts that each signal of `expected` ends at its integer.
    fn assert_signals(source: &str, expected: &[(&str, i128)]) {
        let print: Vec<String> = expected.iter().map(|(name, _)| (*name).to_string()).collect();
        let table = Self::run(source, &print).0.unwrap_or_else(|f| panic!("{source}: {f}"));
        let last = table.rows.last().expect("a row");
        let found: Vec<(&str, TableCell)> = expected.iter().zip(&last[last.len() - expected.len()..]).map(|((name, _), cell)| (*name, cell.clone())).collect();
        let wanted: Vec<(&str, TableCell)> = expected.iter().map(|(name, value)| (*name, TableCell::Integer(*value))).collect();
        assert_eq!(found, wanted, "{source}");
    }

    /// The `x` of each record of stream `t`, one list per statement closed by the record `MARK`. The records of one stream
    /// keep their order (part VI §19 rule 8); those of two streams have none between them, so the mark is in the stream.
    fn orders(source: &str) -> Vec<Vec<i128>> {
        let (table, kept) = Self::run(source, &[]);
        table.unwrap_or_else(|f| panic!("{source}: {f}"));
        let mut orders = vec![Vec::new()];
        for record in kept.0.iter().filter(|record| record.stream.rsplit('.').next() == Some("t")) {
            match record.fields.iter().find(|(name, _)| name == "x") {
                Some((_, RecordField::Integer(Self::MARK))) => orders.push(Vec::new()),
                Some((_, RecordField::Integer(value))) => orders.last_mut().expect("one list").push(*value),
                other => panic!("an integer `x`, found {other:?}"),
            }
        }
        orders.pop();
        orders
    }
}

/// Each closure leaves before its tail `2`, in an initializer whose name nothing reads: it gives 1. A loop left that way
/// keeps the count it had.
#[test]
fn an_unread_let_of_a_definition_that_leaves_still_leaves() {
    let source = "fn d3(x: u8) -> Option<u8> { if x > 5 { None } else { Some(x) } }
struct P { a: u8 }
module Top() {
    signal c: Bit = true; signal o: Bit<Option<u8>> = None; signal n: Bit<u8> = 9;
    signal a: Bit<u8>; signal b: Bit<u8>; signal d: Bit<u8>; signal e: Bit<u8>; signal g: Bit<u8>; signal h: Bit<u8>;
    signal i: Bit<u8>; signal j: Bit<u8>; signal k: Bit<u8>; signal l: Bit<u8>;
    a = { let f = || -> Option<u8> { let x = o?; Some(2) }; f().unwrap_or(1) };
    b = { let f = || -> Option<u8> { let x = o?; Some(if c { 2 } else { x }) }; f().unwrap_or(1) };
    d = { let f = |q: u8| -> u8 { let x = if q > 5 { return 1; } else { 3u8 }; 2 }; f(n) };
    e = { let f = |q: u8| -> Option<u8> { let x = d3(q)?; Some(2) }; f(n).unwrap_or(1) };
    g = { let f = |q: u8| -> u8 { let P { a } = if q > 5 { return 1; } else { P { a: 3 } }; 2 }; f(n) };
    h = { let f = |q: u8| -> u8 { let x = match q { 9 => { return 1; }, _ => 4u8 }; 2 }; f(n) };
    i = { let f = || -> Option<u8> { let r = 0u8..o?; Some(2) }; f().unwrap_or(1) };
    j = { let f = |q: u8| -> u8 { let (x, y) = (if q > 5 { return 1; } else { 3u8 }, 4u8); 2 }; f(n) };
    k = { let r = 1u8; for at in 0..4 { let x = if at == 2 { break; } else { 3u8 }; r += 1; } r };
    l = { let f = |q: u8| -> u8 { let x = { let y = if q > 5 { return 1; } else { 3u8 }; y }; 2 }; f(n) };
}
";
    Evaluated::assert_signals(source, &[("a", 1), ("b", 1), ("d", 1), ("e", 1), ("g", 1), ("h", 1), ("i", 1), ("j", 1), ("k", 3), ("l", 1)]);
}

/// A fault in a step of a definition fails the run `E0105` though nothing reads what the step computes.
#[test]
fn an_unread_step_of_a_definition_that_faults_fails_the_run() {
    let steps = [
        "{ let x = o.unwrap(); 2 }",
        "{ let _ = o.unwrap(); 2 }",
        "{ let x = 1u8 / z; 2 }",
        "{ let x = arr[z as usize + 2]; 2 }",
        "{ let (x, y) = (o.unwrap(), 1u8); y }",
        "{ let f = |q: Option<u8>| -> u8 { let x = q.unwrap(); 2 }; f(o) }",
        "{ let f = |q: u8| -> u8 { 2 }; f(o.unwrap()) }",
        "match o.unwrap() { _ => 2u8 }",
    ];
    for step in steps {
        let source = format!("module Top() {{ signal o: Bit<Option<u8>> = None; signal z: Bit<u8> = 0; signal arr: Bit<[u8; 2]> = [1, 2]; signal a: Bit<u8>;\n    a = {step};\n}}\n");
        let failure = Evaluated::run(&source, &["a".to_string()]).0.expect_err(step);
        assert!(matches!(failure, Failure::Host { code: "E0105", .. }), "{step}: {failure}");
    }
}

/// A step a definition never uses reads what it reads and the design still builds: an assignment under a condition, and under
/// `prev()`, to a name nothing returns.
#[test]
fn a_dead_step_of_a_definition_builds() {
    let source = "module Top() { signal s: Bit = true; signal a: Bit<u8> = 3; signal d: Bit<u8>; signal e: Bit<u8>;
    d = { let x = 1u8; if s { x = 2; } a };
    e = { let x = 1u8; if s.prev() { x = 2; } a };
}
";
    Evaluated::assert_signals(source, &[("d", 3), ("e", 3)]);
}

/// A chain of `let`s, three reads a link, is computed once a link.
#[test]
fn a_chain_of_lets_in_a_definition_is_linear() {
    let links: String = (1..=24).map(|at| format!("let a{at} = a{p} * a{p} + a{p}; ", p = at - 1)).collect();
    let source = format!("fn f(x: u8) -> u8 {{ let a0 = x; {links}a24 }}\nmodule Top() {{ signal x: Bit<u8> = 3; signal d: Bit<u8>; signal c: Bit<u8>;\n    d = {{ let a0 = x; {links}a24 }};\n    c = if d == f(x) {{ 1 }} else {{ 2 }};\n}}\n");
    Evaluated::assert_signals(&source, &[("c", 1)]);
}

/// The value of an `at` leaves by `?` as a body does: the closure gives `None`, so the event fires at 1.5 ns and not at 1 ns.
#[test]
fn a_let_in_the_argument_of_an_event_leaves() {
    let source = "module Top() { signal o: Bit<Option<u8>> = None; signal n: Bit<u8> = 0; signal seen: Bit<u8> = 9; }
digital for Top {
    on at({ let f = || -> Option<f64> { let x = o?; Some(1n) }; f().unwrap_or(1.5n) }) { n <- 1; }
    on at(1.2n) { seen <- n; }
}
";
    Evaluated::assert_signals(source, &[("seen", 0), ("n", 1)]);
}

/// Each variant of an enum with fields, those without fields among them, comes back from its own levels, in a constant and
/// in a run.
#[test]
fn decode_gives_back_every_variant_encode_laid_out() {
    let values = ["E::A", "E::B(7)", "E::C { x: 3, y: true }", "E::D"];
    let mut source = String::from("#[derive(Repr, PartialEq)] enum E { A, B(u8), C { x: u8, y: bool }, D }\n#[derive(Repr, PartialEq)] enum U { P, Q, R }\n");
    let all: Vec<&str> = values.iter().copied().chain(["U::Q", "U::R"]).collect();
    let mut body = String::new();
    let mut expected = Vec::new();
    let names: Vec<String> = (0..all.len()).flat_map(|at| [format!("k{at}"), format!("r{at}")]).collect();
    for (at, value) in all.iter().enumerate() {
        let ty = &value[..1];
        source.push_str(&format!("const V{at}: {ty} = {value};\nconst D{at}: Option<{ty}> = {ty}::decode({ty}::encode(V{at}));\nconst K{at}: u8 = if D{at} == Some(V{at}) {{ 1 }} else {{ 2 }};\n"));
        body.push_str(&format!("    signal s{at}: Bit<{ty}> = {value}; signal k{at}: Bit<u8>; signal r{at}: Bit<u8>;\n    k{at} = K{at};\n    r{at} = if {ty}::decode({ty}::encode(s{at})) == Some(V{at}) {{ 1 }} else {{ 2 }};\n"));
    }
    for name in &names {
        expected.push((name.as_str(), 1));
    }
    source.push_str(&format!("module Top() {{\n{body}}}\n"));
    Evaluated::assert_signals(&source, &expected);
}

/// `x[e(1)] += e(2)` runs the index once, then the value: the records are 1, 2; and `r` is the element, 2 + 2.
#[test]
fn a_compound_assignment_runs_an_index_that_records_once() {
    let source = "fn e(x: u16) -> u16 { emit(\"t\", x: x); x }
fn f(q: u16) -> u16 { let x = [1u16, q, 3, 4]; x[e(1) as usize] += e(2); x[1] }
module Top() { signal r: Bit<u16> = 0; signal s: Bit<u16> = 0; }
digital for Top {
    on at(1n) {
        let x = [1u16, 2, 3, 4]; x[e(1) as usize] += e(2); r <- x[1]; emit(\"t\", x: 999u16);
        s <- f(2); emit(\"t\", x: 999u16);
        let y = [[1u16, 2], [3, 4]]; y[e(1) as usize][e(0) as usize] -= e(3); emit(\"t\", x: y[1][0]); emit(\"t\", x: 999u16);
    }
}
";
    assert_eq!(Evaluated::orders(source), [vec![1, 2], vec![1, 2], vec![1, 0, 3, 0]]);
    Evaluated::assert_signals(source, &[("r", 4), ("s", 4)]);
}

/// The receiver of each intrinsic method, then its arguments as written.
#[test]
fn the_receiver_of_an_intrinsic_method_runs_before_its_arguments() {
    let statements = [
        ("let a = (e(2)..e(5)).contains(e(3));", vec![2, 5, 3]),
        ("let a = (e(2)..=e(5)).contains(e(3));", vec![2, 5, 3]),
        ("let r = e(2)..e(5); let a = r.contains(e(3));", vec![2, 5, 3]),
        ("let a = (e(2)..e(5)).is_empty();", vec![2, 5]),
        ("let a = [e(2), e(4)].contains(e(3));", vec![2, 4, 3]),
        ("let a = [e(2), e(4)].get(e(0) as usize);", vec![2, 4, 0]),
        ("let a = [e(2), e(4)].iter().fold(e(1), |s: u16, v: u16| s + v);", vec![2, 4, 1]),
        ("let a = (e(2)..e(4)).fold(e(1), |s: u16, v: u16| s + v);", vec![2, 4, 1]),
        ("let a = e(2).checked_add(e(3));", vec![2, 3]),
        ("let a = e(2).wrapping_add(e(3));", vec![2, 3]),
        ("let a = e(2).min(e(3));", vec![2, 3]),
        ("let a = e(5).clamp(e(2), e(7));", vec![5, 2, 7]),
        ("let a = (e(2) == 2).then_some(e(3));", vec![2, 3]),
    ];
    let body: String = statements.iter().map(|(statement, _)| format!("        {statement} emit(\"t\", x: 999u16);\n")).collect();
    let source = format!("fn e(x: u16) -> u16 {{ emit(\"t\", x: x); x }}\nmodule Top() {{}}\ndigital for Top {{\n    on at(1n) {{\n{body}    }}\n}}\n");
    let found = Evaluated::orders(&source);
    let wanted: Vec<Vec<i128>> = statements.iter().map(|(_, order)| order.clone()).collect();
    assert_eq!(found, wanted, "{source}");
}
