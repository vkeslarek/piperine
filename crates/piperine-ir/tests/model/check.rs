//! Scope: `Ir::check`. Each test corrupts the JSON of a serialized fixture and reads the
//! entry that names the broken item and its origin: ids out of range, wrong instance arity,
//! misplaced or duplicated `limit`/`ac_stim` sites and contributions, wrong types in analog
//! positions, duplicated paths, live defaults that read more than the params before them. A built IR checks clean; a lone top instance prints and checks.

use super::model::Library;
use piperine_ir_fixtures::devices;
use piperine_ir_fixtures::live_defaults::LiveDefaults;
use piperine_ir_fixtures::live_starts::LiveStarts;

use devices::{Devices, ExpressionBuilder};
use piperine_ir::{
    Addend, BinaryOp, Broken, BodySpec, Branch, BranchKind, Expression, ExpressionId, ValueExtrapolation, IrReal, TableControl, TableDegree, FunctionId, BuildFunctionSpec, Ir,
    IrBuilder, Local, NodeRole, Operator, IrOrigin, QuantityRole, Statement, StatementId, Terminal, ValueType,
};
use serde_json::{Value, json};

/// The IR every test starts from: the five devices, `Everything`, and the divider.
struct Corpus;

impl Corpus {

    fn value() -> Value {
        serde_json::to_value(Library::ir()).expect("serialize")
    }
}

/// A two-port body `Shape(p, n)` alone as the design, contributing one direct addend to the
/// flow of `(p, n)`; `value` returns the statements before the contribution and the addend.
struct Shape;

impl Shape {
    /// `table_model(v(p, n), samples, "1CC")` and its slope as the addends of one contribution (§22.2.15).
    pub fn table_ir(samples: &[(f64, f64)]) -> Ir {
        Shape::ir(0, |b| {
            let x = Shape::expression_builder(b).probe(Terminal::Node(0), Terminal::Node(1));
            let table: Vec<(IrReal, IrReal)> = samples.iter().map(|(a, v)| (IrReal::new(*a), IrReal::new(*v))).collect();
            let control = TableControl { degree: TableDegree::Linear, low: ValueExtrapolation::Constant, high: ValueExtrapolation::Constant };
            let value = b.expression(Expression::Table { abscissa: x, table: table.clone(), control }, ValueType::F64, Shape::origin());
            let (again, last) = (ExpressionBuilder::copy(b, x), ExpressionBuilder::copy(b, x));
            let slope = b.expression(Expression::TableSlope { abscissa: again, table: table.clone(), control }, ValueType::F64, Shape::origin());
            let curvature = b.expression(Expression::TableDerivative { abscissa: last, order: 2, table, control }, ValueType::F64, Shape::origin());
            let sum = Shape::expression_builder(b).binary(BinaryOp::Add, value, slope);
            let sum = Shape::expression_builder(b).binary(BinaryOp::Add, sum, curvature);
            (vec![], sum)
        })
    }

    const FILE: &'static str = "shape.msl";

    fn origin() -> IrOrigin {
        IrOrigin { file: Self::FILE.into(), line: 1, column: 1 }
    }

    fn expression_builder(b: &mut IrBuilder) -> ExpressionBuilder<'_> {
        ExpressionBuilder::new(b, Self::FILE, 2, 3)
    }

    fn ir(locals: usize, value: impl FnOnce(&mut IrBuilder) -> (Vec<StatementId>, ExpressionId)) -> Ir {
        let mut b = IrBuilder::new();
        let el = Devices::electrical(&mut b);
        let (mut statements, value) = value(&mut b);
        statements.push(b.statement(Statement::Contribute {
            branch: 0,
            quantity: QuantityRole::Flow,
            addends: vec![Addend { operator: Operator::Direct, negated: false, value }],
        }));
        let port = |name: &str| piperine_ir::BodyNode { name: name.into(), nature: el, role: NodeRole::Port, initial_value: None, origin: Self::origin() };
        let body = b.body(BodySpec {
            name: "Shape".into(),
            origin: Self::origin(),
            params: vec![],
            nodes: vec![port("p"), port("n")],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
            limits: vec![],
            stimuli: vec![],
            locals: (0..locals).map(|i| Local { name: format!("x{i}"), value_type: ValueType::F64, mutable: false }).collect(),
            analog: Some(statements),
            children: vec![],
        });
        let top = Devices::alone(&mut b, body, "Shape", 1, vec![]);
        b.finish(top)
    }

    /// `v(p, n) + 1.0 + ... + 1.0`, `terms` constants, left-associated: nested `terms` deep.
    fn deep_sum(terms: usize) -> Ir {
        Shape::ir(0, |b| {
            let mut e = Shape::expression_builder(b);
            let mut acc = e.probe(Terminal::Node(0), Terminal::Node(1));
            for _ in 0..terms {
                let one = e.real(1.0);
                acc = e.binary(BinaryOp::Add, acc, one);
            }
            (vec![], acc)
        })
    }

    /// `acc = acc + acc`, `doublings` times on one id: 2^doublings paths through 41 expressions.
    fn shared_sum(doublings: usize) -> Ir {
        Shape::ir(0, |b| {
            let mut e = Shape::expression_builder(b);
            let mut acc = e.probe(Terminal::Node(0), Terminal::Node(1));
            for _ in 0..doublings {
                acc = e.binary(BinaryOp::Add, acc, acc);
            }
            (vec![], acc)
        })
    }

    /// A one-parameter function `name` whose body calls `callee` with its parameter.
    fn caller(b: &mut IrBuilder, name: &str, callee: FunctionId) -> FunctionId {
        let mut e = ExpressionBuilder::new(b, Self::FILE, 9, 1);
        let x = e.local(0);
        let body = e.call(callee, vec![x]);
        let x = Local { name: "x".into(), value_type: ValueType::F64, mutable: false };
        b.function(BuildFunctionSpec {
            name: name.into(),
            origin: IrOrigin { file: Self::FILE.into(), line: 9, column: 1 },
            params: vec![x.clone()],
            return_type: ValueType::F64,
            locals: vec![x],
            body,
        })
    }
}

/// Edits of the serialized form.
struct Json;

impl Json {
    /// The variant name of an externally tagged enum value.
    fn variant(kind: &Value) -> &str {
        match kind {
            Value::String(s) => s,
            Value::Object(o) => o.keys().next().map_or("", String::as_str),
            _ => "",
        }
    }

    /// Indexes of the expressions of this variant, in arena order.
    fn expressions(ir: &Value, variant: &str) -> Vec<usize> {
        ir["expressions"]
            .as_array()
            .expect("expressions")
            .iter()
            .enumerate()
            .filter(|(_, e)| Json::variant(&e["kind"]) == variant)
            .map(|(i, _)| i)
            .collect()
    }

    fn set_kind(ir: &mut Value, expression: usize, kind: Value) {
        ir["expressions"][expression]["kind"] = kind;
    }

    fn value_type(ir: &mut Value, expression: usize, value_type: &str) {
        ir["expressions"][expression]["value_type"] = json!(value_type);
    }

    fn broken(ir: Value) -> Vec<Broken> {
        let ir: Ir = serde_json::from_value(ir).expect("still an Ir");
        ir.check()
    }

    fn body_index(ir: &Value, name: &str) -> usize {
        ir["bodies"].as_array().expect("bodies").iter().position(|b| b["name"] == name).expect("body")
    }

    fn instance_index(ir: &Value, path: &str) -> usize {
        ir["instances"].as_array().expect("instances").iter().position(|b| b["path"] == path).expect("instance")
    }

    /// The id a unary-field variant holds: `{"Variant": {"field": id}}`.
    fn field(ir: &Value, expression: usize, variant: &str, field: &str) -> usize {
        ir["expressions"][expression]["kind"][variant][field].as_u64().expect("an id") as usize
    }
}

/// The entries of `broken` that mention `text` in their item or reason.
struct Entries;

impl Entries {
    fn with<'a>(broken: &'a [Broken], text: &str) -> Vec<&'a Broken> {
        broken.iter().filter(|b| b.item.contains(text) || b.what.contains(text)).collect()
    }
}

#[test]
fn a_built_ir_checks_clean() {
    assert_eq!(Library::ir().check(), Vec::<Broken>::new());
    for (make, name, line, params) in [
        (Devices::resistor as fn(&mut IrBuilder) -> _, "resistor", 5, vec![1000.0]),
        (Devices::capacitor, "capacitor", 11, vec![1e-12]),
        (Devices::voltage_source, "vsource", 17, vec![10.0, 0.0]),
        (Devices::current_source, "isource", 24, vec![1e-3, 0.0]),
        (Devices::diode, "diode", 31, vec![1e-14, 1.0, 0.0]),
    ] {
        let mut b = IrBuilder::new();
        let body = make(&mut b);
        let top = Devices::alone(&mut b, body, name, line, params);
        assert_eq!(b.finish(top).check(), Vec::<Broken>::new(), "{name}");
    }
    // An expression nested deeper than any fixed bound is not a cycle.
    for terms in [300, 10_000] {
        assert_eq!(Shape::deep_sum(terms).check(), Vec::<Broken>::new(), "a sum of {terms} terms");
    }
    // An expression id shared by both operands, 40 times over, is checked once per id: each is named once, for its second parent.
    let started = std::time::Instant::now();
    let shared = Shape::shared_sum(40).check();
    assert_eq!((shared.len(), Entries::with(&shared, "has two parents").len()), (40, 40), "{shared:?}");
    assert!(started.elapsed() < std::time::Duration::from_secs(5), "took {:?}", started.elapsed());
}

#[test]
fn an_out_of_range_id_is_named() {
    // A call to function 99.
    let mut v = Corpus::value();
    let call = Json::expressions(&v, "Call")[0];
    v["expressions"][call]["kind"]["Call"]["function"] = json!(99);
    let broken = Json::broken(v);
    let hits = Entries::with(&broken, "function id 99");
    assert_eq!(hits.len(), 1, "{broken:?}");
    assert_eq!(hits[0].item, format!("expr {call}"));
    assert_ne!(hits[0].origin.line, 0, "the entry carries the expression's origin");

    // An instance whose body is 77.
    let mut v = Corpus::value();
    let r1 = Json::instance_index(&v, "Divider.r1");
    v["instances"][r1]["body"] = json!(77);
    let broken = Json::broken(v);
    let hits = Entries::with(&broken, "body id 77");
    assert_eq!(hits.len(), 1, "{broken:?}");
    assert_eq!(hits[0].item, "instance Divider.r1");

    // A statement id of a body's analog block.
    let mut v = Corpus::value();
    let resistor = Json::body_index(&v, "Resistor");
    v["bodies"][resistor]["analog"][0] = json!(500);
    let broken = Json::broken(v);
    let hits = Entries::with(&broken, "stmt id 500");
    assert_eq!(hits.len(), 1, "{broken:?}");
    assert_eq!(hits[0].item, "body Resistor");

    // A nature id of a node of the design, and a parent id of an instance.
    let mut v = Corpus::value();
    v["nodes"][0]["nature"] = json!(9);
    v["instances"][r1]["parent"] = json!(40);
    let broken = Json::broken(v);
    assert_eq!(Entries::with(&broken, "nature id 9").len(), 1, "{broken:?}");
    assert!(!Entries::with(&broken, "instance id 40").is_empty(), "{broken:?}");
}

#[test]
fn an_instance_with_wrong_arity_is_named() {
    let mut v = Corpus::value();
    let r1 = Json::instance_index(&v, "Divider.r1");
    v["instances"][r1]["nodes"].as_array_mut().expect("nodes").pop();
    let broken = Json::broken(v);
    let hits = Entries::with(&broken, "binds 1 nodes");
    assert_eq!(hits.len(), 1, "{broken:?}");
    assert_eq!(hits[0].item, "instance Divider.r1");

    let mut v = Corpus::value();
    let r2 = Json::instance_index(&v, "Divider.r2");
    v["instances"][r2]["params"].as_array_mut().expect("params").push(json!({"Bool": true}));
    let broken = Json::broken(v);
    let hits = Entries::with(&broken, "binds 2 params");
    assert_eq!(hits.len(), 1, "{broken:?}");
    assert_eq!(hits[0].item, "instance Divider.r2");
}

/// A value used twice is a local: one `ac_stim` node under two parent expressions is one site, and is refused for its second parent.
#[test]
fn a_result_read_by_two_expressions_has_two_parents() {
    let clean = Json::broken(Corpus::value());
    assert_eq!(clean, Vec::new(), "the corpus itself checks clean");
    let mut v = Corpus::value();
    let stimulus = Json::expressions(&v, "Stimulus")[0];
    let reals = Json::expressions(&v, "Real");
    // a second parent of the one `ac_stim` node: a negation of it stands where a real did
    Json::set_kind(&mut v, reals[0], json!({"Unary": {"operator": "Neg", "expression": stimulus}}));
    let broken = Json::broken(v);
    assert_eq!(broken.len(), 1, "{broken:?}");
    assert_eq!(broken[0].what, format!("expression {stimulus} has two parents: a value used twice is a local"));
}

#[test]
fn a_misplaced_or_duplicated_site_is_named() {
    // Two distinct nodes claim one site: the first real of `Everything` becomes a second `ac_stim` of site 0.
    let mut v = Corpus::value();
    let reals = Json::expressions(&v, "Real");
    Json::set_kind(&mut v, reals[0], json!({"Stimulus": {"site": 0, "magnitude": reals[1], "phase": null}}));
    let broken = Json::broken(v);
    let hits = Entries::with(&broken, "ac_stim site 0 is claimed by 2 distinct expressions");
    assert_eq!(hits.len(), 1, "{broken:?}");
    assert_eq!(hits[0].item, "body Everything");

    // A site under an `if`.
    let mut v = Corpus::value();
    let reals = Json::expressions(&v, "Real");
    let iff = Json::expressions(&v, "If")[0];
    let then = Json::field(&v, iff, "If", "then");
    Json::set_kind(&mut v, then, json!({"Stimulus": {"site": 0, "magnitude": reals[1], "phase": null}}));
    let broken = Json::broken(v);
    // An `ac_stim` under an `if` is placed correctly (analog-structure, AS-06): the entry this test
    // used to read is gone. What remains is the second node of site 0.
    assert_eq!(Entries::with(&broken, "under an `if`").len(), 0, "{broken:?}");
    assert_eq!(Entries::with(&broken, "ac_stim site 0 is claimed by 2 distinct expressions").len(), 1, "{broken:?}");

    // A site in a closure.
    let mut v = Corpus::value();
    let reals = Json::expressions(&v, "Real");
    let closure = Json::expressions(&v, "Closure")[0];
    let body = Json::field(&v, closure, "Closure", "body");
    Json::set_kind(&mut v, body, json!({"Stimulus": {"site": 0, "magnitude": reals[1], "phase": null}}));
    let broken = Json::broken(v);
    assert_eq!(Entries::with(&broken, "inside a closure").len(), 1, "{broken:?}");

    // A site in a function.
    let mut v = Corpus::value();
    let reals = Json::expressions(&v, "Real");
    let function = v["functions"].as_array().expect("functions").iter().position(|f| f["name"] == "identity").expect("identity");
    let body = v["functions"][function]["body"].as_u64().expect("body") as usize;
    Json::set_kind(&mut v, body, json!({"Stimulus": {"site": 0, "magnitude": reals[1], "phase": null}}));
    let broken = Json::broken(v);
    let hits = Entries::with(&broken, "outside the analog block");
    assert_eq!(hits.len(), 1, "{broken:?}");
    assert_eq!(hits[0].item, "function identity");

    // A contribution under an `if`: the `then` arm becomes a block holding the contribution.
    let mut v = Corpus::value();
    let iff = Json::expressions(&v, "If")[0];
    let then = Json::field(&v, iff, "If", "then");
    // The capacitor's contribution does not contain the `if`, so no cycle is made.
    let capacitor = Json::body_index(&v, "Capacitor");
    let contribution = v["bodies"][capacitor]["analog"][0].as_u64().expect("statement");
    Json::set_kind(&mut v, then, json!({"Block": {"statements": [contribution], "value": null}}));
    let broken = Json::broken(v);
    // A contribution under an `if` is placed correctly (analog-structure, mechanism 1): the one
    // placement entry this test used to read is gone. What remains is the contribution's own
    // fault here, the capacitor's flow addend on a branch of another kind.
    assert_eq!(Entries::with(&broken, "contribution outside").len(), 0, "{broken:?}");
    assert_eq!(Entries::with(&broken, "does not match the kind of branch 0").len(), 1, "{broken:?}");
}

/// The observables table of the body `Everything`, written as the elaborator writes it, with `entries` appended.
struct Observables;

impl Observables {
    /// The IR with `entries` (name, scope, expression) listed on the body `Everything`.
    fn with(entries: &[(&str, &str, usize)]) -> Vec<Broken> {
        let mut v = Corpus::value();
        let body = Json::body_index(&v, "Everything");
        let origin = v["expressions"][0]["origin"].clone();
        v["bodies"][body]["observables"] = json!([]);
        for (name, scope, expression) in entries {
            // an observable holds its own expression: a copy of the one named, when the arena has it
            let arena = v["expressions"].as_array_mut().expect("the arena");
            let place = arena.get(*expression).cloned().map_or(*expression, |own| {
                arena.push(own);
                arena.len() - 1
            });
            let entry = json!({"name": name, "scope": scope, "expression": place, "origin": origin});
            v["bodies"][body]["observables"].as_array_mut().expect("the table").push(entry);
        }
        Json::broken(v)
    }
}

#[test]
fn a_return_inside_a_closure_leaves_the_closure() {
    // §1.5.15: a `return` inside a closure is the closure's own exit, checked against the closure's result type, never the
    // function's: a value of that type checks clean, one of another type is named
    let mut v = Corpus::value();
    let closure = Json::expressions(&v, "Closure")[0];
    let body = Json::field(&v, closure, "Closure", "body");
    assert_eq!(v["expressions"][closure]["value_type"], json!({"Fn": [["F64"], "F64"]}));
    let reals = Json::expressions(&v, "Real");
    Json::set_kind(&mut v, body, json!({"Return": reals[1]}));
    let broken = Json::broken(v.clone());
    assert_eq!(Entries::with(&broken, "return").len(), 0, "{broken:?}");
    // the closure now returns a `bool`: the `f64` its `return` carries is named
    v["expressions"][closure]["value_type"] = json!({"Fn": [["F64"], "Bool"]});
    let broken = Json::broken(v);
    assert_eq!(Entries::with(&broken, "the value of a `return`").len(), 1, "{broken:?}");
}

#[test]
fn the_observables_table_is_checked() {
    let reals = Json::expressions(&Corpus::value(), "Real");
    // a table that is well formed checks clean: a body `let` that is a real
    assert_eq!(Observables::with(&[("gain", "Body", reals[0])]), Vec::new());
    // a name listed twice
    let broken = Observables::with(&[("gain", "Body", reals[0]), ("gain", "Body", reals[1])]);
    assert_eq!(Entries::with(&broken, "observable `gain` is listed twice").len(), 1, "{broken:?}");
    // an expression that is not in the arena
    let broken = Observables::with(&[("gain", "Body", 1_000_000)]);
    assert_eq!(Entries::with(&broken, "expr id 1000000 out of range").len(), 1, "{broken:?}");
    // an `analog` observable that is no read of a local of the body
    let broken = Observables::with(&[("gain", "Analog", reals[0])]);
    assert_eq!(Entries::with(&broken, "an `analog` observable reads a local of the body").len(), 1, "{broken:?}");
}

#[test]
fn a_wrong_type_in_an_analog_position_is_named() {
    // A probe typed `bool`: both the probe and the operator that reads it are named.
    let mut v = Corpus::value();
    let probe = Json::expressions(&v, "Probe").into_iter().find(|&i| v["expressions"][i]["origin"]["file"] == "devices.msl").expect("a device probe");
    let line = v["expressions"][probe]["origin"]["line"].as_u64().expect("line");
    Json::value_type(&mut v, probe, "Bool");
    let broken = Json::broken(v);
    let hits: Vec<&Broken> = broken.iter().filter(|b| b.origin.line as u64 == line && &*b.origin.file == "devices.msl").collect();
    assert!(!hits.is_empty(), "{broken:?}");
    assert!(hits.iter().any(|b| b.what.contains("must be f64, found bool")), "{hits:?}");

    // An addend that is not `f64`: the potential contribution of `Vsource`.
    let mut v = Corpus::value();
    let vsource = Json::body_index(&v, "Vsource");
    let statement = v["bodies"][vsource]["analog"][0].as_u64().expect("statement") as usize;
    let value = v["statements"][statement]["Contribute"]["addends"][0]["value"].as_u64().expect("value") as usize;
    Json::value_type(&mut v, value, "Bool");
    let broken = Json::broken(v);
    let hits = Entries::with(&broken, "must be f64, found bool");
    assert!(hits.iter().any(|b| b.item == "body Vsource" && &*b.origin.file == "devices.msl" && b.origin.line == 21), "{broken:?}");

    // The input of a `limit` that is not `f64`.
    let mut v = Corpus::value();
    let limit = Json::expressions(&v, "Limit").into_iter().find(|&i| v["expressions"][i]["origin"]["file"] == "devices.msl").expect("the diode limit");
    let x = Json::field(&v, limit, "Limit", "unlimited");
    Json::value_type(&mut v, x, "Bool");
    let broken = Json::broken(v);
    let hits = Entries::with(&broken, "input of a `limit`");
    assert_eq!(hits.len(), 1, "{broken:?}");
    assert_eq!(hits[0].origin, IrOrigin { file: "devices.msl".into(), line: 39, column: 28 });
}

#[test]
fn a_top_alone_prints_and_checks() {
    let mut b = IrBuilder::new();
    let body = b.body(BodySpec {
        name: "Top".into(),
        origin: IrOrigin { file: "top.msl".into(), line: 1, column: 1 },
        params: vec![],
        nodes: vec![],
        branches: vec![],
        limits: vec![],
        stimuli: vec![],
        locals: vec![],
        analog: None,
        children: vec![],
    });
    let top = b.instance(piperine_ir::InstanceSpec {
        path: "Top".into(),
        name: "Top".into(),
        body,
        parent: None,
        nodes: vec![],
        params: vec![],
        origin: IrOrigin { file: "top.msl".into(), line: 1, column: 1 },
    });
    let ir = b.finish(top);
    assert!(ir.to_string().contains("instance Top: Top"));
    assert_eq!(ir.check(), Vec::<Broken>::new());
}

/// The instances whose parent does not list them, read from the JSON of an IR by a scan of each parent's children.
struct Family;

impl Family {
    /// The paths of the instances whose parent (an id in range) does not hold them among its children, in stored order.
    fn unlisted(ir: &Value) -> Vec<String> {
        let instances = ir["instances"].as_array().expect("instances");
        let mut paths = Vec::new();
        for (at, instance) in instances.iter().enumerate() {
            let Some(parent) = instance["parent"].as_u64().and_then(|p| instances.get(p as usize)) else { continue };
            let children = parent["children"].as_array().expect("children");
            if !children.iter().any(|child| child.as_u64() == Some(at as u64)) {
                paths.push(instance["path"].as_str().expect("path").to_string());
            }
        }
        paths
    }
}

#[test]
fn an_instance_its_parent_does_not_list_is_named_as_the_scan_names_it() {
    let clean = Corpus::value();
    let count = clean["instances"].as_array().expect("instances").len();
    let mut corruptions: Vec<Value> = Vec::new();
    for at in 0..count {
        // the instance's parent forgets it
        let mut v = clean.clone();
        if let Some(parent) = v["instances"][at]["parent"].as_u64() {
            v["instances"][parent as usize]["children"].as_array_mut().expect("children").retain(|child| child.as_u64() != Some(at as u64));
            corruptions.push(v);
        }
        // every instance lists it as well: only its own parent's listing counts
        let mut v = clean.clone();
        for other in 0..count {
            v["instances"][other]["children"].as_array_mut().expect("children").push(json!(at));
        }
        corruptions.push(v);
    }
    // every list emptied but the top's
    let mut v = clean.clone();
    for other in 0..count {
        if !v["instances"][other]["parent"].is_null() {
            v["instances"][other]["children"] = json!([]);
        }
    }
    corruptions.push(v);
    assert!(corruptions.iter().any(|v| !Family::unlisted(v).is_empty()), "a corruption the family check names");
    for v in corruptions {
        let expected: Vec<String> = Family::unlisted(&v).into_iter().map(|path| format!("instance {path}")).collect();
        let broken = Json::broken(v);
        let named: Vec<String> = broken.iter().filter(|b| b.what.contains("does not list it as a child")).map(|b| b.item.clone()).collect();
        assert_eq!(named, expected, "{broken:?}");
    }
}

#[test]
fn a_duplicated_path_is_named() {
    let mut v = Corpus::value();
    let r2 = Json::instance_index(&v, "Divider.r2");
    v["instances"][r2]["path"] = json!("Divider.r1");
    let broken = Json::broken(v);
    let hits = Entries::with(&broken, "2 instances share the path Divider.r1");
    assert_eq!(hits.len(), 1, "{broken:?}");
    assert_eq!(hits[0].item, "instance Divider.r1");

    let mut v = Corpus::value();
    v["nodes"][1]["path"] = json!("Divider.vin");
    let broken = Json::broken(v);
    let hits = Entries::with(&broken, "2 nodes share the path Divider.vin");
    assert_eq!(hits.len(), 1, "{broken:?}");
    assert_eq!(hits[0].item, "node Divider.vin");
}

#[test]
fn a_cyclic_expression_is_named_without_hanging() {
    // An operator that reads itself on both sides: 2^256 paths unless the walk stops at the first.
    let mut v = Corpus::value();
    let binary = Json::expressions(&v, "Binary")[0];
    v["expressions"][binary]["kind"]["Binary"]["left"] = json!(binary);
    v["expressions"][binary]["kind"]["Binary"]["right"] = json!(binary);
    let broken = Json::broken(v);
    let hits = Entries::with(&broken, "a cycle");
    assert_eq!(hits.len(), 1, "{broken:?}");
    assert!(hits[0].what.contains(&format!("expr {binary}")), "{hits:?}");
}

#[test]
fn a_recursive_call_or_an_unbound_local_is_named() {
    // `fn f(x) = f(x)`, called from the addend: `f` is function 0 and calls itself, which makes no structure, so it is no
    // finding (§3 rule 12).
    let ir = Shape::ir(0, |b| {
        let f = Shape::caller(b, "f", FunctionId(0));
        let mut e = Shape::expression_builder(b);
        let v = e.probe(Terminal::Node(0), Terminal::Node(1));
        (vec![], e.call(f, vec![v]))
    });
    assert_eq!(ir.check(), vec![]);

    // `g` calls `h`, `h` calls `g`: a residual recursion too.
    let ir = Shape::ir(0, |b| {
        let g = Shape::caller(b, "g", FunctionId(1));
        Shape::caller(b, "h", FunctionId(0));
        let mut e = Shape::expression_builder(b);
        let v = e.probe(Terminal::Node(0), Terminal::Node(1));
        (vec![], e.call(g, vec![v]))
    });
    assert_eq!(ir.check(), vec![]);

    // A statement reads local 0, whose `let` comes after it.
    let ir = Shape::ir(1, |b| {
        let mut e = Shape::expression_builder(b);
        let x = e.local(0);
        e.at(5, 7);
        let one = e.real(1.0);
        let addend = e.real(0.0);
        let read = b.statement(Statement::Expression(x));
        let late = b.statement(Statement::Let { local: 0, initial_value: one });
        (vec![read, late], addend)
    });
    let broken = ir.check();
    let hits = Entries::with(&broken, "read before its `let`");
    assert_eq!(hits.len(), 1, "{broken:?}");
    assert_eq!(hits[0].item, "body Shape");
    assert_eq!(hits[0].origin, IrOrigin { file: "shape.msl".into(), line: 2, column: 3 });

    // A `let` that follows its read in the same block is still late; one before it is not.
    let ir = Shape::ir(1, |b| {
        let mut e = Shape::expression_builder(b);
        let one = e.real(1.0);
        let x = e.local(0);
        let early = b.statement(Statement::Let { local: 0, initial_value: one });
        (vec![early], x)
    });
    assert_eq!(ir.check(), Vec::<Broken>::new());
    // Scope, not evaluation order: `if true { { let x0 = 1.0; x0 } } else { x0 }`. The `let`
    // ends with its block, so the read in the `else` arm (at 7:9) is unbound; the read inside
    // the block is not.
    let ir = Shape::ir(1, |b| {
        let mut e = Shape::expression_builder(b);
        let cond = e.boolean(true);
        let one = e.real(1.0);
        let inner = e.local(0);
        e.at(7, 9);
        let outer = e.local(0);
        let bind = b.statement(Statement::Let { local: 0, initial_value: one });
        let mut e = Shape::expression_builder(b);
        let block = e.block(vec![bind], Some(inner), ValueType::F64);
        (vec![], e.if_f64(cond, block, outer))
    });
    let broken = ir.check();
    let hits = Entries::with(&broken, "read before its `let`");
    assert_eq!(hits.len(), 1, "{broken:?}");
    assert_eq!(hits[0].origin, IrOrigin { file: "shape.msl".into(), line: 7, column: 9 });
    // The dependency walk reads locals by the same scope: it refuses the read, never answers
    // from the other arm's binding.
    let walked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        ir.body(piperine_ir::BodyId(0)).dependencies(piperine_ir::DependencyTarget::Flow(0))
    }));
    assert!(walked.is_err(), "the dependency walk answered {walked:?}");

    // A closure parameter ends with the closure: `|x0| x0;` then an addend reading `x0` (at 8:4).
    let ir = Shape::ir(1, |b| {
        let mut e = Shape::expression_builder(b);
        let inside = e.local(0);
        let closure = e.closure(vec![0], inside);
        e.at(8, 4);
        let after = e.local(0);
        let statement = b.statement(Statement::Expression(closure));
        (vec![statement], after)
    });
    let broken = ir.check();
    let hits = Entries::with(&broken, "read before its `let`");
    assert_eq!(hits.len(), 1, "{broken:?}");
    assert_eq!(hits[0].origin, IrOrigin { file: "shape.msl".into(), line: 8, column: 4 });
}

#[test]
fn a_table_expression_is_built_checked_and_printed() {
    // PI-10 AC 8 (T40): `Table`, `TableSlope` and `TableDerivative` build, check clean, print with their control string and samples, and a table whose
    // abscissae do not strictly increase is a broken item.
    let ir = Shape::table_ir(&[(0.0, 0.0), (1.0, 2.0), (2.0, 3.0)]);
    assert_eq!(ir.check(), vec![], "a table of increasing abscissae checks clean");
    let printed = ir.print_structural();
    assert!(printed.contains("table(") && printed.contains("table_slope(") && printed.contains("table_derivative2(") && printed.contains("\"1CC\"") && printed.contains("[(0.0, 0.0), (1.0, 2.0), (2.0, 3.0)]"), "{printed}");
    for bad in [&[(0.0, 0.0), (0.0, 1.0)][..], &[(0.0, 0.0), (2.0, 1.0), (1.0, 3.0)], &[(0.0, 0.0)]] {
        let broken = Shape::table_ir(bad).check();
        assert!(broken.iter().any(|entry| entry.what.contains("strictly increasing")), "{bad:?}: {broken:?}");
    }
}

#[test]
fn an_expression_with_two_parents_is_refused() {
    // `x + x` over one read of `x`: a value used twice is a local, and each read of it an expression of its own
    let sum = |shared: bool| {
        Shape::ir(1, |b| {
            let probe = Shape::expression_builder(b).probe(Terminal::Node(0), Terminal::Node(1));
            let bind = b.statement(Statement::Let { local: 0, initial_value: probe });
            let left = Shape::expression_builder(b).local(0);
            let right = if shared { left } else { Shape::expression_builder(b).local(0) };
            (vec![bind], Shape::expression_builder(b).binary(BinaryOp::Add, left, right))
        })
    };
    assert_eq!(sum(false).check(), vec![]);
    let broken = sum(true).check();
    assert_eq!(broken.len(), 1, "{broken:?}");
    assert!(broken[0].what.contains("has two parents: a value used twice is a local"), "{}", broken[0].what);
    // a statement of the block written twice stands in two places
    let twice = Shape::ir(1, |b| {
        let probe = Shape::expression_builder(b).probe(Terminal::Node(0), Terminal::Node(1));
        let bind = b.statement(Statement::Let { local: 0, initial_value: probe });
        (vec![bind, bind], Shape::expression_builder(b).local(0))
    });
    assert!(twice.check().iter().any(|found| found.what.contains("stands in two places")), "{:?}", twice.check());
}

/// Edits of `LiveDefaults`: the body `R` whose defaults `g = 1.0 / r` and `g2 = 2.0 * g` its one instance holds.
struct LiveEdits;

impl LiveEdits {
    /// The findings of the fixture after `edit`.
    fn broken(edit: impl FnOnce(&mut Value)) -> Vec<Broken> {
        let mut v = serde_json::to_value(LiveDefaults::ir()).expect("serialize");
        edit(&mut v);
        Json::broken(v)
    }

    /// The findings once the read of `r` in the default of `g` is `kind`.
    fn reading(kind: Value) -> Vec<Broken> {
        LiveEdits::broken(|v| {
            let read = Json::expressions(v, "Param")[0];
            Json::set_kind(v, read, kind);
        })
    }

    /// Asserts that one of `broken` is `what`, of `item`.
    fn named(broken: &[Broken], item: &str, what: &str) {
        assert!(broken.iter().any(|entry| entry.item == item && entry.what == what), "{item}: {what}\n{broken:#?}");
    }
}

#[test]
fn a_live_default_of_no_param_is_named() {
    let broken = LiveEdits::broken(|v| v["bodies"][0]["live_defaults"][1]["param"] = json!(7));
    LiveEdits::named(&broken, "body R", "live default of param 7, out of range (3 params)");
    LiveEdits::named(&broken, "instance R", "holds the default of param g2, of which body R has no live default");
}

#[test]
fn a_param_with_two_live_defaults_is_named() {
    let broken = LiveEdits::broken(|v| v["bodies"][0]["live_defaults"][0]["param"] = json!(2));
    LiveEdits::named(&broken, "body R", "param g2 has two live defaults");
}

#[test]
fn a_structural_param_with_a_live_default_is_named() {
    let broken = LiveEdits::broken(|v| v["bodies"][0]["params"][1]["structural"] = json!(true));
    assert_eq!(broken.len(), 1, "{broken:#?}");
    LiveEdits::named(&broken, "body R", "param g is structural and has a live default");
}

#[test]
fn a_live_default_out_of_the_arena_is_named() {
    let broken = LiveEdits::broken(|v| v["bodies"][0]["live_defaults"][1]["expression"] = json!(99));
    LiveEdits::named(&broken, "body R", "expr id 99 out of range (6 exprs)");
}

#[test]
fn a_live_default_of_another_type_is_named() {
    let broken = LiveEdits::broken(|v| {
        let default = v["bodies"][0]["live_defaults"][1]["expression"].as_u64().expect("an id") as usize;
        Json::set_kind(v, default, json!({"Bool": true}));
        Json::value_type(v, default, "Bool");
    });
    LiveEdits::named(&broken, "body R default of param g2", "expression must be f64, found bool");
}

#[test]
fn a_live_default_that_reads_a_param_not_before_it_is_named() {
    for (read, name) in [(1, "g"), (2, "g2")] {
        let broken = LiveEdits::reading(json!({"Param": read}));
        assert_eq!(broken.len(), 1, "{broken:#?}");
        LiveEdits::named(&broken, "body R default of param g", &format!("a live default reads param {name}, which is not declared before it: only the params before its own may be read"));
    }
}

#[test]
fn a_live_default_that_reads_more_than_params_is_named() {
    // §8.1.16: the host recomputes a default from the params of the instance alone
    for (kind, what) in [
        (json!({"Carrier": 0}), "a carrier"),
        (json!({"CarrierElement": {"carrier": 0, "index": 0}}), "a carrier"),
        (json!({"Probe": {"plus": "Ground", "minus": "Ground"}}), "a probe"),
        (json!({"Local": 0}), "a local, a block or a closure"),
        (json!({"Flow": {"branch": 0}}), "a branch flow"),
        (json!({"Environment": "Time"}), "an environment read"),
        (json!({"Derivative": 0}), "a site of the `analog` block"),
        (json!({"ParamPrevious": 0}), "the previous value of a param"),
    ] {
        let broken = LiveEdits::reading(kind);
        LiveEdits::named(&broken, "body R default of param g", &format!("a live default reads {what}: only the params before its own may be read"));
    }
}

#[test]
fn a_live_default_is_one_place_of_its_expression() {
    // an expression has one parent: the default of `g2` is not that of `g` over again
    let broken = LiveEdits::broken(|v| v["bodies"][0]["live_defaults"][1]["expression"] = v["bodies"][0]["live_defaults"][0]["expression"].clone());
    assert_eq!(Entries::with(&broken, "has two parents").len(), 1, "{broken:#?}");
}

#[test]
fn an_instance_that_holds_a_default_its_body_does_not_recompute_is_named() {
    let broken = LiveEdits::broken(|v| v["instances"][0]["live_defaults"] = json!([0, 1]));
    assert_eq!(broken.len(), 1, "{broken:#?}");
    LiveEdits::named(&broken, "instance R", "holds the default of param r, of which body R has no live default");
    let broken = LiveEdits::broken(|v| v["instances"][0]["live_defaults"] = json!([1, 9]));
    LiveEdits::named(&broken, "instance R", "holds the default of param 9, of which body R has no live default");
}

#[test]
fn an_instance_that_lists_its_defaults_out_of_order_or_twice_is_named() {
    for (listed, what) in [([2, 1], "lists the default of param g after that of param g2"), ([1, 1], "lists the default of param g after that of param g")] {
        let broken = LiveEdits::broken(|v| v["instances"][0]["live_defaults"] = json!(listed));
        assert_eq!(broken.len(), 1, "{broken:#?}");
        LiveEdits::named(&broken, "instance R", &format!("{what}: they are held in ascending order, each once"));
    }
}

/// Edits of `LiveStarts`: the body `Holder` (body 0), whose carriers `held` and `tripled` start at its params 0 and 1.
struct StartEdits;

impl StartEdits {
    /// The findings of the fixture after `edit` of its body.
    fn broken(edit: impl FnOnce(&mut Value)) -> Vec<Broken> {
        let mut v = serde_json::to_value(LiveStarts::ir()).expect("serialize");
        edit(&mut v["bodies"][0]);
        Json::broken(v)
    }
}

#[test]
fn a_live_start_out_of_range_is_named() {
    let broken = StartEdits::broken(|body| body["live_starts"][0]["param"] = json!(9));
    LiveEdits::named(&broken, "body Holder", "carrier held starts at param 9, out of range (2 params)");
    let broken = StartEdits::broken(|body| body["live_starts"][0]["item"] = json!({"Node": 0}));
    LiveEdits::named(&broken, "body Holder", "the start of Node(0) is out of range (2 carriers, 0 nodes)");
}

#[test]
fn an_item_with_two_initial_values_is_named() {
    // twice live, and live beside a constant
    let broken = StartEdits::broken(|body| body["live_starts"][1]["item"] = json!({"Carrier": 0}));
    LiveEdits::named(&broken, "body Holder", "carrier held has two initial values");
    let broken = StartEdits::broken(|body| body["carriers"][0]["initial_value"] = json!({"Real": 1.0_f64.to_bits()}));
    LiveEdits::named(&broken, "body Holder", "carrier held has two initial values");
}

#[test]
fn a_live_start_of_another_type_is_named() {
    let broken = StartEdits::broken(|body| body["carriers"][0]["value_type"] = json!("Bool"));
    LiveEdits::named(&broken, "body Holder carrier held", "carrier held starts at param seed, of type f64, and is of type bool");
}
