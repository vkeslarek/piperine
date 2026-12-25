//! Scope: the printer's names of generic instances (D8) and of a hand-written `Repr`, and the one walk that spells a front-end name: IR built by hand with instance names (`swap::<u8>`, `Pair<u8>`) is compiled with the
//! runtime by `rustc` and run; nested argument lists spell apart.
#![cfg(unix)]

use piperine_ir_fixtures::digital;
use piperine_ir_fixtures::devices;
use piperine_ir_fixtures::single_body;
use crate::probe;
use piperine_parity::mixed_design;

use single_body::Alone;
use devices::{Devices, ExpressionBuilder};
use digital::{DigitalExpressionBuilder, ValueAliases};
use piperine_ir::{FunctionName, Addend, Branch, BranchKind, BodyId, BodyNode, BodySpec, InstanceSpec, NodeRef, NodeRole, Operator, QuantityRole, Statement, Terminal};
use piperine_transpile::Transpiler;
use std::sync::Arc;
use piperine_ir::{Derives, Expression, TypeFieldsForm, BuildFunctionSpec, GenericInstance, Ir, IrBuilder, Local, IrOrigin, ReprForm, TypeData, IrTypeId, ModelTypeKind, ValueType, TypeVariantData};
use piperine_transpile::print::{PrintFacts, TypeItems, ExpressionPrinter, Text};
use probe::Probe;
use piperine_parity::compile_cache::CompileCache;

const FILE: &str = "generics.msl";

/// The instances of this file, built by hand from the MSL each one transcribes.
struct Instances;

impl Instances {
    fn origin(line: u32) -> IrOrigin {
        IrOrigin { file: FILE.into(), line, column: 1 }
    }

    /// `struct <name> { <fields> }`, the instance `item<arguments>` of a generic struct.
    fn pair(b: &mut IrBuilder, item: &str, arguments: &[&str], fields: Vec<(String, ValueType)>) -> IrTypeId {
        let instance = GenericInstance { item: item.into(), arguments: arguments.iter().map(|a| a.to_string()).collect() };
        let derives = Derives { clone: true, copy: true, partial_eq: true, ..Derives::default() };
        let kind = ModelTypeKind::Struct { form: TypeFieldsForm::Tuple, fields };
        b.type_data(TypeData { name: instance.type_name(), path: format!("m::{}", instance.type_name()), origin: Self::origin(1), kind, derives, instance: Some(instance), repr: Default::default() })
    }

    /// `fn <name>(x: <ty>) -> <ty> { x }`, the instance `swap::<argument>`.
    fn identity(b: &mut IrBuilder, argument: &str, ty: ValueType, line: u32) {
        let instance = GenericInstance { item: "swap".into(), arguments: vec![argument.into()] };
        let param = Local { name: "x".into(), value_type: ty.clone(), mutable: false };
        let body = DigitalExpressionBuilder::new(b, FILE, line, 5).local(0, ty.clone());
        let function = b.function(BuildFunctionSpec { name: instance.name(), origin: Self::origin(line), params: vec![param.clone()], return_type: ty, locals: vec![param], body });
        b.mark_instance(function, instance);
    }

    /// The design: `swap::<u8>`, `swap::<Pair<u8>>`, and the three structs `Pair<u8>`,
    /// `Pair<Pair<u8>, u8>` and `Pair<Pair<u8, u8>>` (the last two differ only in their nesting).
    fn design() -> Ir {
        let mut b = IrBuilder::new();
        let inner = Self::pair(&mut b, "Pair", &["u8"], vec![("0".into(), ValueAliases::unsigned(8))]);
        Self::pair(&mut b, "Pair", &["Pair<u8>", "u8"], vec![("0".into(), ValueType::Struct(inner)), ("1".into(), ValueAliases::unsigned(8))]);
        Self::pair(&mut b, "Pair", &["Pair<u8, u8>"], vec![("0".into(), ValueAliases::unsigned(8)), ("1".into(), ValueAliases::unsigned(8))]);
        Self::identity(&mut b, "u8", ValueAliases::unsigned(8), 10);
        Self::identity(&mut b, "Pair<u8>", ValueType::Struct(inner), 12);
        Alone::finish(b)
    }
}

#[test]
fn instance_names_compile_and_nested_arguments_spell_apart() {
    // GN-02 AC 1, D8: a function instance prints under the marks `_g`, `_c`, `_e` (lowercased, with `_k` and the places of the
    // capitals it had: `Text::spelled`) and a type instance in upper camel case (`PairGu8E`); two instances whose
    // arguments nest differently are two Rust items, and the functions run
    let ir = Instances::design();
    let mut texts = TypeItems::new(&ir).items(&PrintFacts::of(&ir)).unwrap_or_else(|e| panic!("{e}"));
    texts.extend(ir.functions().map(|f| ExpressionPrinter::function(&ir, f.id()).unwrap_or_else(|e| panic!("{e}"))));
    let text = texts.join("\n");
    for name in ["PairGu8E", "PairGPairGu8ECu8E", "PairGPairGu8Cu8EE", "swap_gu8_e", "swap_gpair_gu8_e_e_k6"] {
        assert!(text.contains(name), "the text names `{name}`:\n{text}");
    }
    let main = "\
fn main() {
    let inner = PairGu8E(runtime::UnsignedInteger::<8>::new(3));
    let outer = PairGPairGu8ECu8E(inner, runtime::UnsignedInteger::<8>::new(4));
    let flat = PairGPairGu8Cu8EE(runtime::UnsignedInteger::<8>::new(5), runtime::UnsignedInteger::<8>::new(6));
    println!(\"{} {} {}\", swap_gu8_e(runtime::UnsignedInteger::<8>::new(9)).get(), swap_gpair_gu8_e_e_k6(inner).0.get(), outer.1.get() + flat.1.get());
}
";
    let out = Probe::run(&texts, main);
    assert_eq!(out.trim(), "9 3 10");
}

/// A one-hot enum whose `Repr` is written by hand (§2), built from the MSL it transcribes.
struct OneHot;

impl OneHot {
    /// The design for
    ///
    /// ```text
    /// #[derive(Clone, Copy, PartialEq)] enum OneHot { S0, S1, S2, S3 }
    /// impl Repr for OneHot {
    ///     const WIDTH: u32 = 4;
    ///     fn encode(self) -> [bool; 4] { [self is S0, self is S1, self is S2, self is S3] }
    ///     fn decode(l: [bool; 4]) -> Option<OneHot> { if l[0] { Some(S0) } else if l[1] { Some(S1) } else if l[2] { Some(S2) } else if l[3] { Some(S3) } else { None } }
    /// }
    /// ```
    fn design() -> Ir {
        let mut b = IrBuilder::new();
        let variants = (0..4).map(|n| TypeVariantData { name: format!("S{n}"), discriminant: n, form: TypeFieldsForm::Unit, fields: vec![] }).collect();
        let derives = Derives { clone: true, copy: true, partial_eq: true, ..Derives::default() };
        let one_hot = b.type_data(TypeData {
            name: "OneHot".into(),
            path: "m::OneHot".into(),
            origin: Instances::origin(1),
            kind: ModelTypeKind::Enum { tag_levels: 2, variants },
            derives,
            instance: None,
            repr: ReprForm::Derived,
        });
        let (value, levels) = (ValueType::Enum(one_hot), ValueType::Array(Box::new(ValueType::Bool), 4));
        // `Option<OneHot>`, the enum `std` declares (H.4, C148), the result of `decode`; `Some` is its variant 1
        let option_variants = vec![
            TypeVariantData { name: "None".into(), discriminant: 0, form: TypeFieldsForm::Unit, fields: vec![] },
            TypeVariantData { name: "Some".into(), discriminant: 1, form: TypeFieldsForm::Tuple, fields: vec![("0".into(), value.clone())] },
        ];
        let option_id = b.type_data(TypeData {
            name: "OptionOneHot".into(),
            path: "m::OptionOneHot".into(),
            origin: Instances::origin(1),
            kind: ModelTypeKind::Enum { tag_levels: 1, variants: option_variants },
            derives: Derives { clone: true, copy: true, ..Derives::default() },
            instance: None,
            repr: ReprForm::Derived,
        });
        let option = ValueType::Enum(option_id);
        let tests: Vec<_> = (0..4)
            .map(|k| {
                let x = DigitalExpressionBuilder::new(&mut b, FILE, 3, 5).local(0, value.clone());
                b.expression(Expression::IsVariant { expression: x, variant: k }, ValueType::Bool, Instances::origin(3))
            })
            .collect();
        let written = b.expression(Expression::Array(tests), levels.clone(), Instances::origin(3));
        let x = Local { name: "x".into(), value_type: value.clone(), mutable: false };
        let encode = b.function(BuildFunctionSpec { name: "onehot_encode".into(), origin: Instances::origin(3), params: vec![x.clone()], return_type: levels.clone(), locals: vec![x], body: written });
        let none = b.expression(Expression::VariantOf { value_type: option_id, variant: 0, fields: vec![] }, option.clone(), Instances::origin(7));
        let mut chain = none;
        for k in (0..4).rev() {
            let l = DigitalExpressionBuilder::new(&mut b, FILE, 6, 5).local(0, levels.clone());
            let index = DigitalExpressionBuilder::new(&mut b, FILE, 6, 8).integer(i128::from(k), ValueAliases::unsigned(8));
            let level = b.expression(Expression::Index { expression: l, index }, ValueType::Bool, Instances::origin(6));
            let payload = b.expression(Expression::VariantOf { value_type: one_hot, variant: k, fields: vec![] }, value.clone(), Instances::origin(6));
            let some = b.expression(Expression::VariantOf { value_type: option_id, variant: 1, fields: vec![payload] }, option.clone(), Instances::origin(6));
            chain = DigitalExpressionBuilder::new(&mut b, FILE, 6, 20).if_(level, some, chain, option.clone());
        }
        let l = Local { name: "l".into(), value_type: levels.clone(), mutable: false };
        let decode = b.function(BuildFunctionSpec { name: "onehot_decode".into(), origin: Instances::origin(6), params: vec![l.clone()], return_type: option, locals: vec![l], body: chain });
        b.set_repr(one_hot, ReprForm::HandWritten { width: 4, encode, decode, present: 1 });
        Alone::finish(b)
    }
}

#[test]
fn a_hand_written_repr_round_trips_and_none_is_returned_to_the_caller() {
    // GN-05: a one-hot type carries 4 levels, level k being bit k of the pin; a `decode` that gives
    // `None` is returned by `try_from_levels` (§2 rule 9 as MD-78 amends it); `from_levels` and the
    // pin's `decode`, which cannot fail, give the type's default, as an enum does for a bad tag
    let ir = OneHot::design();
    let mut texts = TypeItems::new(&ir).items(&PrintFacts::of(&ir)).unwrap_or_else(|e| panic!("{e}"));
    texts.extend(ir.functions().map(|f| ExpressionPrinter::function(&ir, f.id()).unwrap_or_else(|e| panic!("{e}"))));
    let main = "\
fn main() {
    use runtime::pin::{Carried, LevelWords};
    for (name, value) in [(\"S0\", OneHot::S0), (\"S1\", OneHot::S1), (\"S2\", OneHot::S2), (\"S3\", OneHot::S3)] {
        let pin = value.pin();
        let back = OneHot::from_pin(&pin);
        println!(\"{name} width {} levels {} pin {} word {} back {}\", OneHot::WIDTH, OneHot::LEVELS, pin[0], value.to_levels().low(), back == value);
    }
    let none = OneHot::try_from_levels(&LevelWords::of(0, 4));
    println!(\"none {}\", none.is_none());
    println!(\"default {}\", OneHot::from_levels(&LevelWords::of(0, 4)) == OneHot::S0);
    println!(\"lowest {}\", OneHot::try_from_levels(&LevelWords::of(0b1100, 4)) == Some(OneHot::S2));
}
";
    let out = Probe::run(&texts, main);
    let expected = [
        "S0 width 1 levels 4 pin 1 word 1 back true",
        "S1 width 1 levels 4 pin 2 word 2 back true",
        "S2 width 1 levels 4 pin 4 word 4 back true",
        "S3 width 1 levels 4 pin 8 word 8 back true",
        "none true",
        "default true",
        "lowest true",
    ];
    assert_eq!(out.lines().collect::<Vec<_>>(), expected);
}

/// Bodies that lower instances of generic modules, built by hand from the MSL each one transcribes.
struct ModuleInstances;

impl ModuleInstances {
    /// `module Load(p) { }` with `i(p) +> v(p)`, as the body `name`, an instance of `item` at `arguments`.
    fn body(b: &mut IrBuilder, name: &str, item: &str, arguments: &[&str]) -> BodyId {
        let nature = Devices::electrical(b);
        let value = ExpressionBuilder::new(b, FILE, 2, 5).probe(Terminal::Node(0), Terminal::Ground);
        let stmt = b.statement(Statement::Contribute { branch: 0, quantity: QuantityRole::Flow, addends: vec![Addend { operator: Operator::Direct, negated: false, value }] });
        let body = b.body(BodySpec {
            name: name.into(),
            origin: Instances::origin(1),
            params: vec![],
            nodes: vec![BodyNode { name: "p".into(), nature, role: NodeRole::Port, initial_value: None, origin: Instances::origin(1) }],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Ground, kind: BranchKind::Flow }],
            limits: vec![],
            stimuli: vec![],
            locals: vec![],
            analog: Some(vec![stmt]),
            children: vec![],
        });
        b.mark_body_instance(body, GenericInstance { item: item.into(), arguments: arguments.iter().map(|a| a.to_string()).collect() }).expect("a body this builder handed out");
        body
    }

    /// The design of `Ladder::<3>` and the two key variants of `idt::<State>`, the first placed as the top.
    fn design() -> Ir {
        let mut b = IrBuilder::new();
        let ladder = Self::body(&mut b, "Ladder::<3>", "Ladder", &["3"]);
        Self::body(&mut b, "idt::<State>~r=1k", "idt", &["State"]);
        Self::body(&mut b, "idt::<State>~r=2k", "idt", &["State"]);
        let top = b.instance(InstanceSpec { path: "L".into(), name: "L".into(), body: ladder, parent: None, nodes: vec![NodeRef::Ground], params: vec![], origin: Instances::origin(1) });
        b.finish(top)
    }
}

#[test]
fn module_instance_names_compile_and_list_in_the_library() {
    // GN-15 AC 2: a body named for an instance of a generic module (`Ladder::<3>`, `idt::<State>~r=1k`) prints as Rust that
    // compiles with no warning, two instances never share a spelling, and the library lists each by its MSL name
    let ir = ModuleInstances::design();
    assert_eq!(ir.check(), vec![], "{ir}");
    let settings = CompileCache::shared().settings();
    let compiled = Transpiler::new(Arc::new(ir)).unwrap_or_else(|e| panic!("{e}")).compile(&settings).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(compiled.report().warnings, "", "rustc has nothing to say of the generated source");
    assert_eq!(compiled.loaded().names(), vec!["Ladder::<3>", "idt::<State>~r=1k", "idt::<State>~r=2k"]);
}

/// A compiled body that reads the run's temperature by the two reads `temperature()` is built of.
struct RunTemperature;

impl RunTemperature {
    /// The run's temperature in kelvin, set by the run in the second drive.
    const KELVIN: f64 = 350.0;

    /// `module Reads(out given: Bit<f64>, out kelvin: Bit<f64>) {}` with
    /// `given = if temperature_given { 1.0 } else { 0.0 }; kelvin = temperature;` as drives.
    fn body(b: &mut IrBuilder) -> BodyId {
        let file = "temperature.msl";
        let body = b.body(digital::Buck::spec("Reads", file, 1));
        for (i, name) in ["given", "kelvin"].into_iter().enumerate() {
            b.carrier(body, digital::Buck::carrier(name, ValueType::F64, piperine_ir::CarrierRole::Out, None, file, 1, 20 + 10 * i as u32)).expect("a body this builder handed out");
        }
        let at = digital::Buck::origin(file, 2, 1);
        let flag = b.expression(Expression::Environment(piperine_ir::ValueEnvironment::TemperatureGiven), ValueType::Bool, at.clone());
        let (one, zero) = (b.expression(Expression::Real(1.0.into()), ValueType::F64, at.clone()), b.expression(Expression::Real(0.0.into()), ValueType::F64, at.clone()));
        let given = b.expression(Expression::If { condition: flag, then: one, otherwise: zero }, ValueType::F64, at.clone());
        let kelvin = b.expression(Expression::Environment(piperine_ir::ValueEnvironment::Temperature), ValueType::F64, at.clone());
        for (carrier, value) in [(0, given), (1, kelvin)] {
            b.drive(body, piperine_ir::Drive { carrier, value, after: None, origin: at.clone(), element: None, path: vec![] }).expect("a body this builder handed out");
        }
        body
    }

    /// The last value of nets `given` and `kelvin` after a run in the session `context`.
    fn run(context: piperine_solver::prelude::AnalysisContext) -> [f64; 2] {
        let mut w = piperine_ir_fixtures::mixed_design::TopDesign::new();
        let body = Self::body(&mut w.builder);
        w.place("reads", body, vec![], &[("given", ValueType::F64), ("kelvin", ValueType::F64)]);
        let (seen, _) = mixed_design::BuiltDesign::new(w.finish()).run_in(context, 2e-9, 1e-9);
        let last = |name: &str| {
            let bytes = seen.series(name).last().unwrap_or_else(|| panic!("net {name} has a value")).1.clone();
            f64::from_le_bytes(bytes[..8].try_into().expect("eight bytes"))
        };
        [last("given"), last("kelvin")]
    }
}

#[test]
fn a_device_reads_whether_the_run_set_its_temperature() {
    // GN-24 AC 1, GN-25 AC 1: the device's `TEMPERATURE_GIVEN` pin is 0 and `TEMPERATURE` holds the session's
    // 300.15 K when the run sets none, and 1 and the run's kelvin when it sets one
    let unset = RunTemperature::run(piperine_solver::prelude::AnalysisContext::default());
    assert_eq!(unset, [0.0, 300.15], "no `temp`: not given, the solver's default");
    let mut context = piperine_solver::prelude::AnalysisContext::default();
    context.tolerances.set_temperature(RunTemperature::KELVIN);
    assert_eq!(RunTemperature::run(context), [1.0, RunTemperature::KELVIN], "`temp` set: given, the run's kelvin");
}

/// The spelling `Text::spelled_cased` gave before it walked a name once: one replacement of the whole name per mark,
/// in the order the marks were spelled. The one walk is held to it.
struct ChainedSpelling;

impl ChainedSpelling {
    /// `name` spelled one mark at a time, then any other character that is not a Rust identifier's by its code point.
    fn of(name: &str) -> String {
        let marks = [(" -> ", "_r"), ("module `", "_n"), ("`", ""), ("::<", "_g"), ("<", "_g"), (", ", "_c"), (">", "_e"), ("~", "_v"), (".", "_d"), ("$", "_s"), ("#[", "_s"), ("=", "_q"), (",", "_c"), ("-", "_m"), ("+", "_p"), ("; ", "_l"), ("(", "_t"), (")", "_z"), ("[", "_i"), ("]", "_j")];
        let spelled = marks.iter().fold(name.to_string(), |name, (mark, spelling)| name.replace(mark, spelling));
        spelled.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c.to_string() } else { format!("_u{:x}", c as u32) }).collect()
    }

    /// Names of every kind the front end makes: plain, variants, hoisted items, placements, generic instances at
    /// tuples, arrays and modules, resolvers and array elements.
    fn names() -> Vec<&'static str> {
        vec![
            "counter",
            "StartedBench~v0=0.6",
            "rev3~1",
            "gate.x",
            "require.pass",
            "above#[0].init#[0].up",
            "match$0",
            "swap::<f64>",
            "widen::<3, u8>",
            "Pair<f64>",
            "Pair<Pair<u8>>",
            "swap::<(u8, bool)>",
            "fill::<[u8; 4]>",
            "DiffPair::<module `Square`>~fet=0",
            "Sw~short=1,gain=-0.5",
            "Total<f64>$resolve~2+others0",
            "bl[2]",
            "g[1][0]",
            "ünicode~1",
            "apply::<fn(f64) -> f64>",
        ]
    }
}

#[test]
fn a_cased_name_is_spelled_once() {
    for name in ChainedSpelling::names() {
        let before = Text::characters_walked();
        let spelled = Text::spelled_cased(name);
        assert_eq!(Text::characters_walked() - before, name.chars().count() as u64, "`{name}` is walked once, one character at a time");
        assert_eq!(spelled, ChainedSpelling::of(name), "`{name}` is spelled as one replacement per mark spells it");
    }
}

/// Zero-argument functions of one type named as the front end names the items of its traits, built by hand.
struct TraitItems;

impl TraitItems {
    /// The design of one function `fn <name>() -> f64 { <value> }` for each `(name, value)`.
    fn design(items: &[(String, f64)]) -> Ir {
        let mut b = IrBuilder::new();
        for (k, (name, value)) in items.iter().enumerate() {
            let line = 10 + k as u32;
            let body = DigitalExpressionBuilder::new(&mut b, FILE, line, 5).real(*value);
            b.function(BuildFunctionSpec { name: name.clone(), origin: Instances::origin(line), params: vec![], return_type: ValueType::F64, locals: vec![], body });
        }
        Alone::finish(b)
    }

    /// What the program built from `items` prints: the value each function gives, in order, one a line; the printed Rust
    /// names must be distinct for the program to build.
    fn run(items: &[(String, f64)]) -> Vec<String> {
        let ir = Self::design(items);
        assert_eq!(ir.check(), vec![], "{ir}");
        let texts: Vec<String> = ir.functions().map(|f| ExpressionPrinter::function(&ir, f.id()).unwrap_or_else(|e| panic!("{e}"))).collect();
        let spelled: Vec<String> = items.iter().map(|(name, _)| Text::identifier(name)).collect();
        let distinct: std::collections::BTreeSet<&String> = spelled.iter().collect();
        assert_eq!(distinct.len(), items.len(), "every name prints as its own Rust name: {spelled:?}");
        let calls: String = spelled.iter().map(|name| format!("    println!(\"{{}}\", {name}::<f64>());\n")).collect();
        let out = Probe::run(&texts, &format!("fn main() {{\n{calls}}}\n"));
        out.lines().map(str::to_string).collect()
    }
}

#[test]
fn name07_ac7_two_traits_give_one_type_function_same() {
    // NAME-07 AC 7 (CD-18): `impl A for Cell { fn get }` and `impl B for Cell { fn get }` are two IR functions, named by their
    // trait, and both compile and run their own body
    let items = [(FunctionName::of("Cell", Some("m::A"), "get", ""), 1.5), (FunctionName::of("Cell", Some("m::B"), "get", ""), 2.5)];
    assert_eq!(TraitItems::run(&items), ["1.5", "2.5"]);
    // an inherent `get` beside them is a third
    let with_inherent = [items[0].clone(), items[1].clone(), (FunctionName::of("Cell", None, "get", ""), 3.5)];
    assert_eq!(TraitItems::run(&with_inherent), ["1.5", "2.5", "3.5"]);
}

#[test]
fn trait_items_of_one_name_print_distinct_rust_names() {
    // T533: two traits with one item name on a type, and two traits of one name in two modules, the items a function and a
    // constant (a function of no argument) alike, print distinct Rust names, each running its own item; the trait arguments of
    // two `impl`s of one trait still tell them apart
    let items = [
        (FunctionName::of("Cell", Some("m1::T"), "get", ""), 1.0),
        (FunctionName::of("Cell", Some("m2::T"), "get", ""), 2.0),
        (FunctionName::of("Cell", Some("m1::T"), "K", ""), 10.0),
        (FunctionName::of("Cell", Some("m2::T"), "K", ""), 20.0),
        (FunctionName::of("Cell", Some("m1::A"), "K", ""), 30.0),
        (FunctionName::of("Cell", Some("m1::A"), "get", "::<f64>"), 40.0),
        (FunctionName::of("Cell", Some("m1::A"), "get", "::<u8>"), 50.0),
    ];
    assert_eq!(TraitItems::run(&items), ["1", "2", "10", "20", "30", "40", "50"]);
}

#[test]
fn functions_of_one_name_in_two_owners_print_distinct_rust_names() {
    // T548: the owner part of a function name is the full path of its type with the generic arguments, so `a::S` and `b::S`, the
    // instances `kk::<a::S>` and `kk::<b::S>`, and two generic inherent impls both called at `u8` (`W<T>.get::<u8>`, `U<T>.get::<u8>`)
    // are six functions that print as six Rust names and each run their own body
    let items = [
        (FunctionName::of("a::S", Some("crate::K"), "k", ""), 1.0),
        (FunctionName::of("b::S", Some("crate::K"), "k", ""), 2.0),
        ("kk::<a::S>".to_string(), 3.0),
        ("kk::<b::S>".to_string(), 4.0),
        (format!("{}::<u8>", FunctionName::of("W<T>", None, "get", "")), 5.0),
        (format!("{}::<u8>", FunctionName::of("U<T>", None, "get", "")), 6.0),
    ];
    assert_eq!(TraitItems::run(&items), ["1", "2", "3", "4", "5", "6"]);
}

#[test]
fn functions_whose_names_differ_only_in_letter_case_print_distinct_rust_names() {
    // T893: MSL names are case-sensitive, so `a::Gain` beside `a::gain`, and one function at `Mode` and at `mode`, are legal; the
    // Rust items are snake case, and each still runs its own body
    let items = [("a.Gain", 1.0), ("a.gain", 2.0), ("a.GAIN", 3.0), ("pick::<Mode>", 4.0), ("pick::<mode>", 5.0)].map(|(name, value)| (name.to_string(), value));
    assert_eq!(TraitItems::run(&items), ["1", "2", "3", "4", "5"]);
}
