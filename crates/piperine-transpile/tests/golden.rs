//! The design as one Rust source (the edge cases 1, 2 and 4; checks C2, C3, C6, C10, C100, C101, C103): the five M1 bodies, each the
//! design alone, print as the pinned files of `tests/golden/`, their decoded table files as `<name>.tables.txt` (`PIPERINE_UPDATE_GOLDEN=1` rewrites them); a second transpilation gives the
//! same bytes; every module, function and function arm sits under a comment with its
//! IR path and `file:line:col`, and every shape entry of the table file carries its `file:line:col`; each IR function is a generic `fn` and each running body a `mod`
//! with a `DeviceImplementation` impl; a keyword name is raw in Rust and unchanged as an ABI name; a design
//! with nothing to run has no module, builds a library of 0 modules and gives a circuit with no
//! device, and a body with no `analog` block no `terms` function; and two sizes of a series, `chain` printed with fusion
//! off and four series with their fused units, print sources whose line counts differ by at most 16 lines.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use piperine_ir::{
    Addend, BodyId, BodyNode, BodySpec, Branch, BranchKind, InstanceSpec, Ir, IrBuilder, NodeRole, Operator,
    IrOrigin, BodyParam, QuantityRole, Statement, Terminal, ValueType,
};
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_parity::digital_cases::{BenchCases, CompileSeries};
use piperine_parity::table_listing::TableListing;
use piperine_transpile::Transpiler;
use piperine_transpile::print::{ExpressionPrinter, LibraryPrinter, Text};

use piperine_ir_fixtures::devices;
use piperine_ir_fixtures::circuits;

use circuits::HandCircuits;
use devices::{Devices, ExpressionBuilder};
use piperine_parity::compile_cache::CompileCache;

/// The designs the golden tests print: the five M1 bodies and a body whose names are Rust keywords.
struct GoldenDesigns;

impl GoldenDesigns {
    /// The five M1 bodies, each alone as its design, at the values the parity twins give them, with
    /// the name of its golden file.
    fn core() -> Vec<(&'static str, Ir)> {
        let alone = |build: fn(&mut IrBuilder) -> BodyId, name: &str, params: Vec<f64>| {
            let mut b = IrBuilder::new();
            let body = build(&mut b);
            let top = Devices::alone(&mut b, body, name, 1, params);
            b.finish(top)
        };
        vec![
            ("resistor", alone(Devices::resistor, "R", vec![1000.0])),
            ("capacitor", alone(Devices::capacitor, "C", vec![1e-9])),
            ("vsource", alone(Devices::voltage_source, "V", vec![0.0, 0.0])),
            ("isource", alone(Devices::current_source, "I", vec![0.0, 0.0])),
            ("diode", alone(Devices::diode, "D", vec![1e-14, 1.0, 0.0])),
        ]
    }

    /// `Loop(fn, in) { type: f64 }` with `i(fn, in) +> v(fn, in) / type`: a body, two nodes and a
    /// param whose MSL names are Rust keywords.
    fn keywords() -> Ir {
        let mut b = IrBuilder::new();
        let el = Devices::electrical(&mut b);
        let mut e = ExpressionBuilder::new(&mut b, "loop.msl", 3, 20);
        let v = e.probe(Terminal::Node(0), Terminal::Node(1));
        let r = e.param(0);
        let value = e.binary(piperine_ir::BinaryOp::Div, v, r);
        let stmt = b.statement(Statement::Contribute {
            branch: 0,
            quantity: QuantityRole::Flow,
            addends: vec![Addend { operator: Operator::Direct, negated: false, value }],
        });
        let at = |line: u32, col: u32| IrOrigin { file: "loop.msl".into(), line, column: col };
        let port = |name: &str, col| BodyNode { name: name.into(), nature: el, role: NodeRole::Port, initial_value: None, origin: at(1, col) };
        let body = b.body(BodySpec {
            name: "loop".into(),
            origin: at(1, 1),
            params: vec![BodyParam {
                name: "type".into(),
                value_type: ValueType::F64,
                default: Some(piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(1.0))),
                check: None,
                check_label: None,
                structure: Default::default(),
                source: Default::default(),
                origin: at(2, 5),
            }],
            nodes: vec![port("fn", 12), port("in", 28)],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
            limits: vec![],
            stimuli: vec![],
            locals: vec![],
            analog: Some(vec![stmt]),
            children: vec![],
        });
        let top = Devices::alone(&mut b, body, "L", 1, vec![1.0]);
        b.finish(top)
    }
}

/// A design transpiled to its source text.
struct PrintedSource;

impl PrintedSource {
    fn source(ir: Ir) -> String {
        let t = Transpiler::new(Arc::new(ir)).unwrap_or_else(|e| panic!("{e}"));
        t.source().unwrap_or_else(|e| panic!("{e}"))
    }

    /// The table file of the design, decoded by `TableListing`.
    fn tables(ir: Ir) -> String {
        let t = Transpiler::new(Arc::new(ir)).unwrap_or_else(|e| panic!("{e}"));
        let printed = t.printed().unwrap_or_else(|e| panic!("{e}"));
        TableListing::text(&printed.tables).unwrap_or_else(|fault| panic!("{}", fault.message))
    }
}

/// The path of a pinned golden file.
struct GoldenFile;

impl GoldenFile {
    fn golden(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(format!("{name}.rs"))
    }

    /// The path of the pinned listing of a design's table file.
    fn tables(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(format!("{name}.tables.txt"))
    }
}

/// One line of a printed source, read for its origin comment or the item it opens.
struct PrintedLine;

impl PrintedLine {
    /// Whether `line` is `// <path> @ <file>:<line>:<col>`, the path not empty.
    fn locates(line: &str) -> bool {
        let Some(body) = line.trim_start().strip_prefix("// ") else { return false };
        let Some((path, origin)) = body.rsplit_once(" @ ") else { return false };
        let mut parts = origin.rsplitn(3, ':');
        let (col, row, file) = (parts.next(), parts.next(), parts.next());
        !path.trim().is_empty()
            && file.is_some_and(|f| !f.is_empty())
            && row.is_some_and(|r| r.parse::<u32>().is_ok())
            && col.is_some_and(|c| c.parse::<u32>().is_ok())
    }

    /// Whether `line` is `/// MSL <path>, …, written at <file>:<line>:<col>.`, the doc line that locates a source type: the
    /// type and the impls of the traits it derives (its `Carried` bytes and levels, its `Default`) are that one item.
    fn locates_type(line: &str) -> bool {
        let Some(body) = line.trim_start().strip_prefix("/// MSL `") else { return false };
        let Some((_, origin)) = body.rsplit_once(" written at ") else { return false };
        PrintedLine::locates(&format!("// {} @ {}", body, origin.trim_end_matches('.')))
    }

    /// The name of the source type a top-level `pub enum` or `pub struct` line declares, without its generic arguments.
    fn type_name(line: &str) -> Option<&str> {
        let rest = line.strip_prefix("pub enum ").or_else(|| line.strip_prefix("pub struct "))?;
        rest.split(['<', ' ', '(', ';', '{']).next().filter(|name| !name.is_empty())
    }

    /// The source type a top-level `impl … for <type>` line implements a trait for, among `types`.
    fn implemented_type<'t>(line: &str, types: &'t BTreeSet<String>) -> Option<&'t String> {
        let (_, target) = line.strip_prefix("impl")?.rsplit_once(" for ")?;
        let name = target.split(['<', ' ', '{']).next()?;
        types.get(name)
    }

    /// The kind of item a line opens, if it opens one the golden spec names.
    fn is_shape_entry(line: &str) -> bool {
        ["  continuous pin ", "  event pin ", "  term ", "  limit ", "  small-signal source ", "  crossing ", "  operating-point variable ", "  trace ", "  function ", "  reaction "]
            .iter()
            .any(|table| line.starts_with(table))
    }

    /// The kind of item `line` of a printed source opens.
    fn item(line: &str) -> Option<&'static str> {
        let t = line.trim_start();
        if t.starts_with("pub mod ") || t.starts_with("mod ") {
            Some("mod")
        } else if t.starts_with("fn ") || t.starts_with("pub fn ") || t.starts_with("pub extern \"C\" fn ") {
            Some("fn")
        } else if t.split_once(" => Self::").is_some_and(|(k, _)| k.parse::<u32>().is_ok()) {
            Some("function arm")
        } else {
            None
        }
    }
}

/// The rule the names of a body's locals follow, as the printer applied it before it counted the names once: each local compared with every
/// other local of its owner, and with the names it must not hide.
struct PairwiseNames;

impl PairwiseNames {
    /// The names of `locals`: `Text::identifier` of the MSL name, or `<name>_<index>_` when another local prints the
    /// same or `reserved` holds it.
    fn names(locals: &[piperine_ir::Local], reserved: &BTreeSet<String>) -> Vec<String> {
        let printed: Vec<String> = locals.iter().map(|local| Text::identifier(&local.name)).collect();
        (0..locals.len())
            .map(|i| {
                let shared = printed.iter().filter(|other| **other == printed[i]).count() > 1;
                if shared || reserved.contains(&printed[i]) { Text::generated(&format!("{}_{i}", locals[i].name)) } else { printed[i].clone() }
            })
            .collect()
    }

    /// The names a local of `body` must not print as: its params, nodes and carriers, as the printer spells them.
    fn reserved(body: &piperine_ir::Body<'_>) -> BTreeSet<String> {
        let params = body.params().iter().map(|param| Text::identifier(&param.name));
        let nodes = body.nodes().iter().map(|node| Text::identifier(&node.name));
        params.chain(nodes).chain(body.carriers().iter().map(|carrier| Text::identifier(&carrier.name))).collect()
    }

    /// 10 000 locals: a name of its own, a name every seventh shares, a param's name, a keyword and a name that differs
    /// from another only where the printer spells both the same.
    fn many() -> (Vec<piperine_ir::Local>, BTreeSet<String>) {
        let name = |i: usize| match i % 11 {
            0 => "shared".to_string(),
            3 => "p".to_string(),
            5 => "type".to_string(),
            7 if i % 7 == 0 => "x".to_string(),
            _ => format!("v{i}"),
        };
        let locals = (0..10_000).map(|i| piperine_ir::Local { name: name(i), value_type: ValueType::F64, mutable: false }).collect();
        (locals, ["p", "n", "r#type"].into_iter().map(str::to_string).collect())
    }
}

#[test]
fn the_names_of_the_locals_are_what_the_pairwise_rule_gives() {
    // FS-P7 AC 12 (T45): the names of one count are the pairwise rule's, for every body of the goldens and for a body of
    // 10 000 locals with shared and reserved names
    let mut bodies = 0;
    for (name, ir) in GoldenDesigns::core() {
        for body in ir.bodies() {
            let reserved = PairwiseNames::reserved(&body);
            assert_eq!(ExpressionPrinter::names(body.locals(), &reserved), PairwiseNames::names(body.locals(), &reserved), "{name}: body {}", body.name());
            bodies += 1;
        }
    }
    assert!(bodies >= 5, "every body of the goldens: {bodies}");
    let (locals, reserved) = PairwiseNames::many();
    let names = ExpressionPrinter::names(&locals, &reserved);
    assert_eq!(names, PairwiseNames::names(&locals, &reserved));
    assert!(names.contains(&"shared_0_".to_string()) && names.contains(&"v1".to_string()), "a shared name is generated, an own name kept");
}

#[test]
fn the_five_core_bodies_print_as_the_golden_files() {
    for (name, ir) in GoldenDesigns::core() {
        let (path, tables_path) = (GoldenFile::golden(name), GoldenFile::tables(name));
        if std::env::var_os("PIPERINE_UPDATE_GOLDEN").is_some() {
            std::fs::write(&path, PrintedSource::source(ir.clone())).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            std::fs::write(&tables_path, PrintedSource::tables(ir.clone())).unwrap_or_else(|e| panic!("{}: {e}", tables_path.display()));
        }
        let pinned = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(PrintedSource::source(ir.clone()), pinned, "{name}: the source differs from {}", path.display());
        let pinned = std::fs::read_to_string(&tables_path).unwrap_or_else(|e| panic!("{}: {e}", tables_path.display()));
        assert_eq!(PrintedSource::tables(ir), pinned, "{name}: the decoded tables differ from {}", tables_path.display());
    }
}

#[test]
fn the_golden_bodies_print_the_same_split_and_unsplit() {
    // FS-24 (spec A13): under the bound a block is one function; the five goldens print the same at the default bound
    // as with no bound at all (and as their pinned files, by `the_five_core_bodies_print_as_the_golden_files`)
    for (name, ir) in GoldenDesigns::core() {
        let bounded = Transpiler::new(Arc::new(ir.clone())).expect("checked").source().expect("source");
        let unbounded = Transpiler::new(Arc::new(ir)).expect("checked").with_block_bound(usize::MAX).source().expect("source");
        assert_eq!(bounded, unbounded, "{name}: the default bound splits nothing");
        assert!(!bounded.contains("fn terms_block_0"), "{name}: no run");
    }
}

#[test]
fn transpiling_twice_gives_the_same_bytes() {
    for (name, ir) in GoldenDesigns::core() {
        let once = Transpiler::new(Arc::new(ir.clone())).expect("checked");
        let first = once.source().expect("source");
        assert_eq!(once.source().expect("source"), first, "{name}: one transpiler, two calls");
        let again = Transpiler::new(Arc::new(ir)).expect("checked");
        assert_eq!(again.source().expect("source").as_bytes(), first.as_bytes(), "{name}: two transpilers");
    }
}

#[test]
fn every_item_sits_under_its_path_and_origin() {
    for (name, ir) in GoldenDesigns::core() {
        let text = PrintedSource::source(ir);
        let lines: Vec<&str> = text.lines().collect();
        let mut seen = std::collections::BTreeMap::new();
        // the source types a `/// MSL` doc line locates (T250: the `Option<f64>` the diode reaches), and whether the line
        // is inside one of their trait impls, whose methods are members of that located item
        let mut types = BTreeSet::new();
        let mut in_type_impl = false;
        for (i, line) in lines.iter().enumerate() {
            if let Some(type_name) = PrintedLine::type_name(line) {
                let doc = lines[..i].iter().rev().find(|l| !l.starts_with("#["));
                assert!(doc.is_some_and(|l| PrintedLine::locates_type(l)), "{name}: the type on line {} has no `/// MSL path, written at file:line:col` above it: {line}", i + 1);
                types.insert(type_name.to_string());
            }
            if PrintedLine::implemented_type(line, &types).is_some() {
                in_type_impl = true;
            } else if *line == "}" {
                in_type_impl = false;
            }
            let Some(kind) = PrintedLine::item(line) else { continue };
            if in_type_impl && kind == "fn" {
                continue;
            }
            *seen.entry(kind).or_insert(0) += 1;
            // an attribute sits between an item and its comment
            let mut above = i.checked_sub(1).map(|j| lines[j]);
            if above.is_some_and(|l| l.trim_start().starts_with("#[")) {
                above = i.checked_sub(2).map(|j| lines[j]);
            }
            assert!(above.is_some_and(PrintedLine::locates), "{name}: the {kind} on line {} has no `// path @ file:line:col` above it: {line}", i + 1);
        }
        // every kind occurs in each design
        for kind in ["mod", "fn", "function arm"] {
            assert!(seen.get(kind).copied().unwrap_or(0) > 0, "{name}: no {kind} found");
        }
    }
}

#[test]
fn every_shape_entry_of_the_table_has_its_origin() {
    for (name, ir) in GoldenDesigns::core() {
        let listing = PrintedSource::tables(ir);
        let entries: Vec<&str> = listing.lines().filter(|line| PrintedLine::is_shape_entry(line)).collect();
        assert!(!entries.is_empty(), "{name}: no shape entry");
        for entry in entries {
            let origin = entry.split_once("origin: \"").and_then(|(_, rest)| rest.split_once('"')).map_or("", |(origin, _)| origin);
            assert!(PrintedLine::locates(&format!("// entry @ {origin}")), "{name}: no `file:line:col` in {entry}");
        }
    }
}

#[test]
fn each_function_is_a_generic_fn_and_each_body_a_device_mod() {
    let (_, diode) = GoldenDesigns::core().into_iter().find(|(n, _)| *n == "diode").expect("the diode");
    let text = PrintedSource::source(diode.clone());
    // the three IR functions the diode reaches (std/analog.msl's vt and pnjlim, and std/option.msl's `unwrap_or` at `f64`,
    // T250), generic over Real, each under the Rust spelling of its name
    let fns: Vec<&str> = text.lines().filter(|l| l.starts_with("fn ")).collect();
    assert_eq!(fns.len(), diode.functions().count(), "{fns:?}");
    for f in diode.functions() {
        let prefix = format!("fn {}<R: RuntimeReal>(", Text::identifier(f.name()));
        assert!(fns.iter().any(|l| l.starts_with(&prefix)), "no `{prefix}…` in {fns:?}");
    }
    // one module per running body, each with its type and its DeviceImplementation impl
    let mods: Vec<&str> = text.lines().filter(|l| l.starts_with("pub mod ") && l.ends_with('{')).collect();
    assert_eq!(mods, ["pub mod diode {"]);
    assert!(text.contains("    pub struct Diode;\n") && text.contains("    impl DeviceImplementation for Diode {\n"), "{text}");

    // a design of several bodies: one mod each, in body order, each registered by its MSL name
    let text = PrintedSource::source(HandCircuits::diode());
    let mods: Vec<&str> = text.lines().filter(|l| l.starts_with("pub mod ") && l.ends_with('{')).collect();
    assert_eq!(mods, ["pub mod vsource {", "pub mod resistor {", "pub mod diode {"]);
    for (module, ty, abi) in [("vsource", "Vsource", "Vsource"), ("resistor", "Resistor", "Resistor"), ("diode", "Diode", "Diode")] {
        assert!(text.contains(&format!("impl DeviceImplementation for {ty} {{")), "{ty}");
        assert!(text.contains(&format!("Thunk::<{module}::{ty}>::implemented({abi:?}),")), "{ty}");
    }
}

#[test]
fn a_keyword_identifier_is_raw_and_the_abi_name_is_not() {
    let text = PrintedSource::source(GoldenDesigns::keywords());
    // in Rust: raw identifiers (RS-02 AC 2)
    assert!(text.contains("pub mod r#loop {"), "{text}");
    // its one term is affine, so the block printed is that of its constant and slopes
    assert!(text.contains("fn terms_affine_block<R: RuntimeReal>(r#fn: R, r#in: R, r#type: R) -> "), "{text}");
    assert!(text.contains("let b0_flow_ = (r#fn - r#in) / r#type;"), "{text}");
    // in the ABI: the MSL names as written (edge case 4)
    // the param `type` is a discrete pin, a row of the table file, with the layout `F64` (8 bytes, one leaf 11, `f64`)
    let tables = PrintedSource::tables(GoldenDesigns::keywords());
    assert!(tables.contains("pin 0 `type` @ loop.msl:2:5 unit `` layout 8/8 [v leaf 11 at 0 x1] linkage Parameter flags 0"), "{tables}");
    for (at, name) in ["fn", "in"].into_iter().enumerate() {
        let row = format!("continuous pin {at}: ContinuousPinSpecification {{ name: {name:?}, origin: \"loop.msl:1:");
        assert!(tables.contains(&row), "{tables}");
        assert!(tables.contains(&format!("linkage: Linkage {{ kind: Port, port_position: {at},")), "{tables}");
    }
    assert!(text.contains("Thunk::<r#loop::Loop>::implemented(\"loop\"),"), "{text}");
}

#[test]
fn a_design_with_nothing_to_run_has_no_module() {
    // A top with no `analog` block, no held node and no child (edge case 1): a library of 0
    // modules.
    let mut b = IrBuilder::new();
    let body = b.body(BodySpec {
        name: "Empty".into(),
        origin: IrOrigin { file: "empty.msl".into(), line: 1, column: 1 },
        params: vec![],
        nodes: vec![],
        branches: vec![],
        limits: vec![],
        stimuli: vec![],
        locals: vec![],
        analog: None,
        children: vec![],
    });
    let top = b.instance(InstanceSpec {
        path: "Empty".into(),
        name: "Empty".into(),
        body,
        parent: None,
        nodes: vec![],
        params: vec![],
        origin: IrOrigin { file: "empty.msl".into(), line: 1, column: 1 },
    });
    let ir = b.finish(top);
    let text = PrintedSource::source(ir.clone());
    let mods: Vec<&str> = text.lines().filter(|l| l.trim_start().starts_with("pub mod ")).collect();
    assert_eq!(mods, Vec::<&str>::new(), "{text}");
    assert!(text.contains("\nextern crate piperine_runtime as runtime;\n"), "{text}");
    assert!(!text.contains("impl Device"), "{text}");
    assert!(text.contains("static MODULES: OnceLock<[RawDeviceType; 0]> = OnceLock::new();"), "{text}");
    assert!(text.contains("let modules = MODULES.get_or_init(|| []);"), "{text}");

    // verification F8: the library is built and loads with 0 modules, and the circuit made from
    // it binds no device
    let settings = CompileCache::shared().settings();
    let compiled = Transpiler::new(Arc::new(ir)).and_then(|t| t.compile(&settings)).unwrap_or_else(|e| panic!("{e}"));
    assert!(compiled.loaded().file().is_file(), "a library is built");
    assert_eq!(compiled.loaded().names(), Vec::<&str>::new(), "0 modules");
    let circuit = compiled.circuit().unwrap_or_else(|e| panic!("circuit: {e}"));
    let bound = circuit.bound();
    assert_eq!(bound.names.instances, Vec::<String>::new(), "a circuit with zero devices");
}

#[test]
fn a_body_without_analog_prints_no_terms_function() {
    // `RcHeld` holds `out` at 0 V and has no `analog` block (edge case 2): it runs, with its
    // shape and no function
    let text = PrintedSource::source(HandCircuits::rc_held());
    let start = text.find("pub mod rc_held {").expect("RcHeld has a module");
    let held = &text[start..];
    let end = held.find("\n}\n").map_or(held.len(), |e| e + 3);
    let held = &held[..end];
    assert!(!held.contains("fn terms"), "{held}");
    assert!(!held.contains(" => Self::"), "{held}");
    assert!(held.contains("impl DeviceImplementation for RcHeld {"), "{held}");
    assert!(held.contains("fn evaluate(&self, function: FunctionIndex, _cx: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {"), "{held}");
    let tables = PrintedSource::tables(HandCircuits::rc_held());
    assert!(tables.contains("continuous pin 1: ContinuousPinSpecification { name: \"out\""), "{tables}");
    // the bodies that have one keep their terms function
    assert_eq!(text.matches("fn terms(cx_: &mut FunctionFrameLens<'_>)").count(), 3, "Vsource, Resistor, Capacitor");
}

// FS-P4 AC 1 (check C24 of front-end-scaling): the line count of a design's source does not depend on its count of
// instances. `chain` at 100 and at 1 000 printed with fusion off, and `flops`, `pipeline` and `chain` at 100 and 1 000 and
// `grid` at 1 000 and 10 000 printed as the transpiler prints them, with their fused units: the sources of two sizes
// differ by at most 16 lines.
#[test]
fn the_source_of_two_sizes_differs_by_at_most_sixteen_lines() {
    let transpiler = |name: &str| {
        let case = BenchCases::named(name).or_else(|| CompileSeries::named(name)).unwrap_or_else(|| panic!("no case {name}"));
        Transpiler::new(Arc::new(SourceElaboration::ir(&case.source, case.top))).unwrap_or_else(|e| panic!("{name}: {e}"))
    };
    let unfused = |name: &str| {
        let transpiler = transpiler(name);
        LibraryPrinter::design(transpiler.ir(), transpiler.plans(), None).unwrap_or_else(|e| panic!("{name}: {e}")).lines().count()
    };
    let (small, large) = (unfused("chain100"), unfused("chain1000"));
    assert!(small.abs_diff(large) <= 16, "chain, fusion off: {small} lines at 100, {large} lines at 1 000");
    let fused = |name: &str| {
        let transpiler = transpiler(name);
        assert!(!transpiler.fusion().domains.is_empty(), "{name}: a fused unit");
        transpiler.source().unwrap_or_else(|e| panic!("{name}: {e}")).lines().count()
    };
    for (series, (smaller, larger)) in [("flops", (100, 1_000)), ("pipeline", (100, 1_000)), ("chain", (100, 1_000)), ("grid", (1_000, 10_000))] {
        let (small, large) = (fused(&format!("{series}{smaller}")), fused(&format!("{series}{larger}")));
        assert!(small.abs_diff(large) <= 16, "{series}, fused: {small} lines at {smaller}, {large} lines at {larger}");
    }
}
