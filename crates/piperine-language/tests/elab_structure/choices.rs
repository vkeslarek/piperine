//! A `const` choice over structure elaborates one arm (P3.7, §8.3.14): the arm it takes; the others are checked, and make
//! no instance and no history. A condition later than `const` at the statement level of a body or of a `digital` block is `E0340`.

use piperine_ir::{Ir, IrReal, TypeConstant};
use piperine_language_fixtures::elaboration::SourceElaboration;

/// Sources whose body chooses by a constant what is placed.
struct ChosenArm;

impl ChosenArm {
    /// The modules and the constants the sources name.
    const ITEMS: &str = "const MODE: u8 = 1;\nconst PICK: Option<u8> = Some(3);\n\
        const LEVEL: Option<f64> = Some(2.5);\nconst ABSENT: Option<f64> = None;\n\
        module Leaf(p: Electrical) { g: f64 = 1.0; }\nanalog for Leaf { i(p, gnd) +> g * v(p, gnd); }\n\
        module Gain(x: f64) -> f64 { signal y: State; potential(y) }\nanalog for Gain { flow(y) +> potential(y) - x * 2.0; }\n";

    /// The design whose `Top` holds `body`, elaborated.
    fn ir(body: &str) -> Ir {
        SourceElaboration::ir(&format!("{}module Top() {{ signal a: Electrical; signal b: Electrical; {body} }}", Self::ITEMS), "Top")
    }

    /// The nodes of `Top` that an instance placed in `body` connects, in order.
    fn connected(body: &str) -> Vec<String> {
        let ir = Self::ir(body);
        ["Top.a", "Top.b"].into_iter().filter(|path| !ir.node_at(path).expect("a node of Top").instances().is_empty()).map(str::to_string).collect()
    }

    /// The value the param `g` of each `Leaf` that `body` places takes, in order.
    fn conductances(body: &str) -> Vec<TypeConstant> {
        let ir = Self::ir(body);
        ir.instances().filter(|instance| instance.body().name().starts_with("Leaf")).flat_map(|instance| instance.params().to_vec()).collect()
    }

    /// The codes of `source`, which must be refused.
    fn codes(source: &str) -> Vec<String> {
        let design = SourceElaboration::design(source);
        match design.diagnostics() {
            [] => SourceElaboration::codes(&SourceElaboration::run(source, "Top").expect_err("a refused source")),
            refused => SourceElaboration::codes(refused),
        }
    }
}

#[test]
fn eval06_ac1_match_whose_arm_makes_structure_has_const() {
    // EVAL-06 AC 1: the arm a constant takes is the one that places, for an `if` and for a `match`, a guard and a pattern that
    // tests a part of the value included
    assert_eq!(ChosenArm::connected("let m = if MODE > 0 { Leaf(a) } else { Leaf(b) };"), ["Top.a"]);
    assert_eq!(ChosenArm::connected("let m = match MODE { 0 => Leaf(a), _ => Leaf(b) };"), ["Top.b"]);
    assert_eq!(ChosenArm::connected("let m = match MODE { 1 if MODE > 4 => Leaf(a), _ => Leaf(b) };"), ["Top.b"]);
    assert_eq!(ChosenArm::connected("let m = match PICK { None => Leaf(a), Some(3) => Leaf(b), Some(_) => Leaf(a) };"), ["Top.b"]);
    // an arm that is not taken is checked all the same
    let source = format!("{}module Top() {{ signal a: Electrical; let m = if MODE > 0 {{ Leaf(a) }} else {{ Leaf(nowhere) }}; }}", ChosenArm::ITEMS);
    assert_eq!(ChosenArm::codes(&source), ["E0161"]);
}

#[test]
fn eval06_ac2_let_y_n_2_ddt_x_else() {
    // EVAL-06 AC 2: at `N = 1` the design holds no `idt`, nor any history; at `N = 3` it holds one
    let placed = |module: &str, placement: &str| SourceElaboration::ir(&format!("{}{module}\nmodule Top() {{ signal a: Electrical; let m = {placement}; }}", ChosenArm::ITEMS), "Top");
    let operators = |ir: &Ir| ir.instance_at("Top.m").expect("the instance").body().hoisted().len();
    for (history, count) in [("ddt(p, gnd)", 0), ("idt(v(p, gnd))", 1), ("Gain(v(p, gnd))", 1)] {
        let module = format!("module M<const N: usize>(p: Electrical) {{ let y = if N > 2 {{ {history} }} else {{ 0.0 }}; }}\nanalog<N> for M<N> {{ i(p, gnd) +> y; }}");
        let module = |arguments: &str| placed(&module, &format!("M::<{arguments}>(a)"));
        let bare = module("1");
        assert_eq!(operators(&bare), 0, "{history}: {bare}");
        assert!(!bare.to_string().contains("rate("), "{history}: {bare}");
        assert_eq!(SourceElaboration::node_paths(&bare, "Top.m"), ["Top.a"], "{history} makes no node: {bare}");
        assert_eq!(operators(&module("3")), count, "{history}");
    }
    // the value of a param is later than `const`: every arm exists, and the param stays settable
    let settable = placed("module M(p: Electrical) { n: usize = 1; let y = if n > 2 { idt(v(p, gnd)) } else { 0.0 }; }\nanalog for M { i(p, gnd) +> y; }", "M(a)");
    assert_eq!(operators(&settable), 1, "{settable}");
    assert!(!settable.instance_at("Top.m").expect("the instance").body().params()[0].is_structural(), "{settable}");
}

#[test]
fn a_name_the_taken_arm_binds_is_its_constant() {
    // P3.7: the arm a constant takes places the instance, and a name its pattern binds holds the part of the constant it matched
    let level = [TypeConstant::Real(IrReal::new(2.5))];
    let one = [TypeConstant::Real(IrReal::new(1.0))];
    let bound = "let m = match LEVEL { Some(level) => Leaf(a) { g: level }, None => Leaf(b) };";
    assert_eq!((ChosenArm::connected(bound), ChosenArm::conductances(bound)), (vec!["Top.a".to_string()], level.to_vec()));
    let bound = "let m = if let Some(level) = LEVEL { Leaf(a) { g: level } } else { Leaf(b) };";
    assert_eq!((ChosenArm::connected(bound), ChosenArm::conductances(bound)), (vec!["Top.a".to_string()], level.to_vec()));
    let absent = "let m = if let Some(level) = ABSENT { Leaf(a) { g: level } } else { Leaf(b) };";
    assert_eq!((ChosenArm::connected(absent), ChosenArm::conductances(absent)), (vec!["Top.b".to_string()], one.to_vec()));
    // a guard and a choice inside the arm read the name
    let nested = "let m = match PICK { Some(n) if n > 5 => Leaf(a), Some(n) => if n > 2 { Leaf(b) } else { Leaf(a) }, None => Leaf(a) };";
    assert_eq!(ChosenArm::connected(nested), ["Top.b"]);
}

#[test]
fn an_operator_of_the_taken_arm_reads_the_name_it_binds() {
    // P3.7: the operand of an operator placed in the arm reads the constant, and the other arm places none
    let operators = |level: &str| {
        let module = format!("module M(p: Electrical) {{ let y = if let Some(k) = {level} {{ idt(k * v(p, gnd)) }} else {{ 0.0 }}; }}\nanalog for M {{ i(p, gnd) +> y; }}");
        let ir = SourceElaboration::ir(&format!("{}{module}\nmodule Top() {{ signal a: Electrical; let m = M(a); }}", ChosenArm::ITEMS), "Top");
        let held = ir.instance_at("Top.m").expect("the instance").body().hoisted().len();
        (held, ir.to_string().contains("2.5"))
    };
    assert_eq!(operators("LEVEL"), (1, true));
    assert_eq!(operators("ABSENT"), (0, false));
}

#[test]
fn an_operator_may_place_itself_until_its_arguments_end_it() {
    // CALL-03 AC 2: a recursion its const argument ends is one, for an operator as for an instance with a body of its own (§8.2.7)
    let source = |module: &str, placed: &str| format!("{module}\nmodule Load(p: Electrical) {{ let y = {placed}(v(p, gnd)); }}\nanalog for Load {{ i(p, gnd) +> y; }}\nmodule Top() {{ signal a: Electrical; let c = Load(a); }}");
    let ends = source("module Sum<const N: usize>(x: f64) -> f64 { if N > 0 { Sum::<{N - 1}>(x) + x } else { x } }", "Sum::<3>");
    let ir = SourceElaboration::ir(&ends, "Top");
    assert_eq!(ir.instance_at("Top.c").expect("the instance").body().hoisted().len(), 4, "one each for 3, 2, 1 and 0: {ir}");
    // one that nothing ends is `E0341`, once
    for (module, placed) in [("module Same(x: f64) -> f64 { Same(x) }", "Same"), ("module Up<const N: usize>(x: f64) -> f64 { Up::<{N + 1}>(x) + Up::<{N + 1}>(x) }", "Up::<0>")] {
        assert_eq!(ChosenArm::codes(&source(module, placed)), ["E0341"], "{module}");
    }
}

#[test]
fn eval06_ac3_condition_range_statement_level_module_body_digital() {
    // EVAL-06 AC 3: `if` and `for` at the statement level of a module body and of a `digital` block
    let body = |items: &str| format!("module Top() {{ signal n: Bit<u8> = 2; signal s: Bit = false; {items} }}");
    let digital = |items: &str| format!("module Top() {{ signal n: Bit<u8> = 2; signal s: Bit = false; }}\ndigital for Top {{ {items} }}");
    for source in [body("if s { signal each: Electrical; }"), body("for k in 0..n { signal each: Electrical; }"), digital("if s { on n.changed() { } }"), digital("for k in 0..n { on s.rise() { } }")] {
        assert_eq!(ChosenArm::codes(&source), ["E0340"], "{source}");
    }
}
