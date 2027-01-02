//! Scope: `Option` in the IR (H.4): the standard library's `enum Option<T> { None, Some(T) }` is an
//! ordinary arena enum, a tag and the payload of `Some`, so `Option<Option<T>>`, a field `Bit<Option<T>>` read as a value and
//! a function with an `Option` parameter used as a value elaborate to well-formed IR with no form of their own.

use piperine_ir::{Expression, Ir, IrTypeId, ModelTypeKind, ParamStructure, TypeFieldsForm, ValueType};
use piperine_language_fixtures::elaboration::SourceElaboration;

/// The design every check reads: the three forms C148 names, in one reaction.
struct OptionDesign;

impl OptionDesign {
    /// `nest` builds an `Option<Option<u8>>` and `score` matches both levels; `get` takes an `Option<u8>` and is used as a
    /// value (`let f = get;`); the carrier `o: Bit<Option<u8>>` is read whole as a value and matched.
    const SOURCE: &'static str = "\
fn nest(n: u8) -> Option<Option<u8>> { if n == 0 { None } else if n == 1 { Some(None) } else { Some(Some(n)) } }
fn score(v: Option<Option<u8>>) -> u8 { match v { None => 1, Some(None) => 2, Some(Some(x)) => x } }
fn get(o: Option<u8>) -> u8 { match o { Some(x) => x, None => 9 } }
module Top(out clk: Bit = false, out o: Bit<Option<u8>> = None) { n: u8 = 7; }
digital for Top {
    on clk.changed() {
        o <- Some(n);
        let r = o;
        let f = get;
        emit(\"r\", v: score(nest(n)), w: match r { Some(x) => x, None => 0 }, x: f(r));
        clk <- !clk after 0.001;
    }
}
";

    /// The elaborated design.
    fn ir() -> Ir {
        SourceElaboration::ir(Self::SOURCE, "Top")
    }

    /// The arena entry of the instance of `std::option::Option` at `argument` (its path `std::option::Option<argument>`).
    fn option_entry(ir: &Ir, argument: &str) -> IrTypeId {
        let path = format!("std::option::Option<{argument}>");
        let at = ir.types().iter().position(|data| data.path == path).unwrap_or_else(|| panic!("no arena entry {path}: {:?}", ir.types().iter().map(|data| &data.path).collect::<Vec<_>>()));
        IrTypeId(at as u32)
    }

    /// The variants of the enum `id` as `(name, discriminant, field types)`.
    fn variants(ir: &Ir, id: IrTypeId) -> Vec<(String, i128, Vec<ValueType>)> {
        let ModelTypeKind::Enum { variants, .. } = &ir.type_data(id).kind else { panic!("{} is no enum", ir.type_data(id).path) };
        variants.iter().map(|variant| (variant.name.clone(), variant.discriminant, variant.fields.iter().map(|(_, ty)| ty.clone()).collect())).collect()
    }

    /// The parameter types of the one function named `name`.
    fn function_params(ir: &Ir, name: &str) -> Vec<ValueType> {
        let found: Vec<_> = ir.functions().filter(|function| function.name() == name).collect();
        assert_eq!(found.len(), 1, "one function `{name}`: {:?}", ir.functions().map(|function| function.name().to_string()).collect::<Vec<_>>());
        found[0].params().iter().map(|param| param.value_type.clone()).collect()
    }
}

#[test]
fn eval01_ac6_represent_option_ir_ordinary_enum_tag_payload() {
    let ir = OptionDesign::ir();
    assert_eq!(ir.check(), vec![], "the design elaborates to a well-formed IR:\n{ir}");
    // `Option<u8>` and `Option<Option<u8>>` are arena enums `{ None, Some(T) }`: a tag, and the payload of `Some`
    let inner = OptionDesign::option_entry(&ir, "u8");
    let outer = OptionDesign::option_entry(&ir, "std::option::Option<u8>");
    assert_eq!(OptionDesign::variants(&ir, inner), vec![("None".to_string(), 0, vec![]), ("Some".to_string(), 1, vec![ValueType::UnsignedInteger(8)])]);
    assert_eq!(OptionDesign::variants(&ir, outer), vec![("None".to_string(), 0, vec![]), ("Some".to_string(), 1, vec![ValueType::Enum(inner)])], "the payload of the outer `Some` is the inner enum");
    let ModelTypeKind::Enum { variants, .. } = &ir.type_data(outer).kind else { panic!("the outer `Option` is an enum") };
    assert_eq!(variants[1].form, TypeFieldsForm::Tuple, "`Some(T)` is a tuple variant");
    // a function with an `Option` parameter takes the one enum value: no flag and payload of its own
    assert_eq!(OptionDesign::function_params(&ir, "score"), vec![ValueType::Enum(outer)]);
    assert_eq!(OptionDesign::function_params(&ir, "get"), vec![ValueType::Enum(inner)]);
    // `let f = get;`: the function is a value, its type `fn(Option<u8>) -> u8`
    let as_value = ir.expressions().zip(ir.expression_types()).any(|(expression, ty)| matches!(expression, Expression::FunctionRef(_)) && *ty == ValueType::Fn(vec![ValueType::Enum(inner)], Box::new(ValueType::UnsignedInteger(8))));
    assert!(as_value, "`get` used as a value has the type `fn(Option<u8>) -> u8`:\n{ir}");
    // the carrier `o: Bit<Option<u8>>` holds the enum, and the reaction reads it whole as a value
    let top = ir.top().body();
    let carrier = top.carriers().iter().find(|carrier| carrier.name == "o").expect("the carrier `o`");
    assert_eq!(carrier.value_type, ValueType::Enum(inner), "a field `Bit<Option<u8>>` carries the enum");
    let read_whole = ir.expressions().zip(ir.expression_types()).any(|(expression, ty)| matches!(expression, Expression::Carrier(_)) && *ty == ValueType::Enum(inner));
    assert!(read_whole, "the carrier is read as one value of the enum:\n{ir}");
    // every `Option` of the design is one of the two entries: no expression or local is typed anything else for it
    let options: Vec<&ValueType> = ir.expression_types().filter(|ty| matches!(ty, ValueType::Enum(id) if ir.type_data(*id).path.starts_with("std::option::Option<"))).collect();
    assert!(options.iter().all(|ty| **ty == ValueType::Enum(inner) || **ty == ValueType::Enum(outer)), "{options:?}");
}

#[test]
fn an_option_of_a_type_without_repr_has_no_repr() {
    // `std`'s `Option` derives `Repr`; a derive of a generic item holds where its parts have the trait (H.8 rule 6), so the
    // instance at a struct with no `Repr` has none and the one at a struct that derives it keeps it
    let source = "\
struct Plain { x: f64 }
#[derive(Repr, PartialEq)]
struct Carried { x: f64 }
fn plain(b: bool) -> Option<Plain> { if b { Some(Plain { x: 0.5 }) } else { None } }
fn carried(b: bool) -> Option<Carried> { if b { Some(Carried { x: 0.5 }) } else { None } }
module Top(out clk: Bit = false) {}
digital for Top {
    on clk.changed() {
        let p = match plain(true) { Some(v) => v.x, None => 0.0 };
        let c = match carried(true) { Some(v) => v.x, None => 0.0 };
        emit(\"r\", p: p, c: c);
        clk <- !clk after 0.001;
    }
}
";
    let ir = SourceElaboration::ir(source, "Top");
    assert_eq!(ir.check(), vec![], "the design elaborates to a well-formed IR:\n{ir}");
    let plain = OptionDesign::option_entry(&ir, "Plain");
    let carried = OptionDesign::option_entry(&ir, "Carried");
    assert!(!ir.type_data(plain).derives.repr, "Option<Plain> has no Repr: {:?}", ir.type_data(plain).derives);
    assert!(ir.type_data(carried).derives.repr, "Option<Carried> keeps Repr: {:?}", ir.type_data(carried).derives);
}

#[test]
fn a_method_of_an_option_param_is_a_structural_selector() {
    // `r.is_some()` runs `std`'s `Option::is_some`, a function whose body reads only its argument: the selector depends on
    // the param only, so `r` is structural (§11 rule 3, §8.1.2) and the instance where `r` is `None` merges `a` and `s`
    let source = "\
module M(a: Electrical, k: Electrical) {
    r: Option<f64> = None;
    signal s: Electrical;
}
analog for M {
    if r.is_some() {
        i(a, s) +> v(a, s) / 3.0;
    } else {
        v(a, s) +> 0.0;
    }
    i(s, k) +> v(s, k) / 10.0;
}
module Top() { signal x: Electrical; let m1 = M { r: Some(3.0) }(x, gnd); let m2 = M { }(x, gnd); }
";
    let ir = SourceElaboration::ir(source, "Top");
    assert_eq!(ir.check(), vec![], "the design elaborates to a well-formed IR:\n{ir}");
    let merges: Vec<usize> = ir.bodies().filter(|body| body.name().starts_with("M~")).map(|body| body.merges().len()).collect();
    assert_eq!(merges.len(), 2, "one body of `M` per value of its structural param:\n{ir}");
    assert!(merges.contains(&0) && merges.contains(&1), "the `None` body merges one branch, the `Some` body none: {merges:?}\n{ir}");
}

/// The bodies of a module `M` whose selectors read a `let` of its `analog` block, by the params that are structural and how many pairs
/// of nodes each merges.
struct SelectorBodies;

impl SelectorBodies {
    /// The structural params of `M` and the merges of each of its bodies, `lets` the `let`s of its `analog` block, `condition` what
    /// selects the kind of the branch, `placements` the instances of `Top`.
    fn of(lets: &str, condition: &str, placements: &[&str]) -> (Vec<String>, Vec<usize>) {
        let placed: String = placements.iter().enumerate().map(|(at, params)| format!("    let m{at} = M {{ {params} }}(x, gnd);\n")).collect();
        let source = format!(
            "\
struct Card {{ area: f64, rate: f64, series: Option<f64> }}
fn recovers(card: Card) -> bool {{ card.rate != 0.0 && has_series(card) }}
fn has_series(card: Card) -> bool {{ card.series.is_some() }}
module M(a: Electrical, k: Electrical) {{
    area: f64 = 1.0;
    rate: f64 = 0.0;
    r: Option<f64> = None;
    signal s: Electrical;
    let card = Card {{ area: area * 2.0, rate: rate, series: r }};
}}
analog for M {{
    {lets}
    if {condition} {{
        i(a, s) +> v(a, s) / 3.0;
    }} else {{
        v(a, s) +> 0.0;
    }}
    i(s, k) +> area * v(s, k) / 10.0;
}}
module Top() {{
    signal x: Electrical;
{placed}}}
"
        );
        let ir = SourceElaboration::ir(&source, "Top");
        assert_eq!(ir.check(), vec![], "the design elaborates to a well-formed IR:\n{ir}");
        let bodies: Vec<_> = ir.bodies().filter(|body| body.name() == "M" || body.name().starts_with("M~")).collect();
        let structural = bodies[0].params().iter().filter(|param| param.is_structural()).map(|param| param.name.clone()).collect();
        let mut merges: Vec<usize> = bodies.iter().map(|body| body.merges().len()).collect();
        merges.sort_unstable();
        (structural, merges)
    }
}

#[test]
fn a_selector_through_a_let_of_the_analog_block_reads_what_the_let_reads() {
    // §11 rule 3: what a selector depends on does not change with the names on the way to it. `given` depends on `r` alone, as
    // `r.is_some()` does, and the instance without `r` merges `a` and `s`
    let written = SelectorBodies::of("", "r.is_some()", &["r: Some(3.0)", ""]);
    assert_eq!(written, (vec!["r".to_string()], vec![0, 1]));
    assert_eq!(SelectorBodies::of("let given = r.is_some();", "given", &["r: Some(3.0)", ""]), written);
    assert_eq!(SelectorBodies::of("let given = r.is_some(); let kept = !given;", "!kept", &["r: Some(3.0)", ""]), written);
    assert_eq!(SelectorBodies::of("let (given, _) = (r.is_some(), v(a, k));", "r.is_some()", &["r: Some(3.0)", ""]), written);
}

#[test]
fn a_selector_that_reads_a_part_of_a_composite_makes_only_that_part_structural() {
    // §8.1.2: only a param the selector depends on is structural. `recovers(card)` reads two fields of `card`, through a second
    // function, and `area`, which a third is written from, stays a param of the run
    let read = vec!["rate".to_string(), "r".to_string()];
    let instances = ["rate: 1.0, r: Some(3.0)", "rate: 1.0"];
    assert_eq!(SelectorBodies::of("", "recovers(card)", &instances), (read.clone(), vec![0, 1]));
    assert_eq!(SelectorBodies::of("let recovery = recovers(card);", "recovery", &instances), (read, vec![0, 1]));
    assert_eq!(SelectorBodies::of("", "card.rate != 0.0", &instances), (vec!["rate".to_string()], vec![0]));
}

#[test]
fn a_selector_through_a_let_that_is_assigned_or_reads_the_run_is_lowered_as_written() {
    // §11 rule 3: a `let` that a statement assigns is no constant of its initializer, and `now()` is constant only during a solve
    let assigned = "let given = r.is_some(); if now() > 1.0 { given = false; }";
    assert_eq!(SelectorBodies::of(assigned, "given", &["r: Some(3.0)", ""]), (Vec::new(), vec![0]));
    // §11 rule 3: with `rate` 0, `p && s` is false whatever the run holds, so `rate` decides it and is structural
    let decided = SelectorBodies::of("let given = rate != 0.0 && now() > 1.0;", "given", &["rate: 1.0", ""]);
    assert_eq!(decided, (vec!["rate".to_string()], vec![0, 1]));
    // §11 rule 3: an operand that reads what a variant carries decides nothing
    let read = SelectorBodies::of("", "r.unwrap_or(0.0) > 1.0 && now() > 1.0", &["r: Some(3.0)", ""]);
    assert_eq!(read, (Vec::new(), vec![0]));
}

#[test]
fn a_selector_that_reads_whether_an_optional_is_given_has_two_bodies() {
    // §8.1.2: `r.is_some()` reads the variant alone, on either side of `&&`, so `r` decides by it: the body of the instances
    // that give it, whatever the value, and that of the one that does not
    let given = ["r: Some(0.2)", "r: Some(0.4)", ""];
    let decided = (vec!["r".to_string()], vec![0, 1]);
    assert_eq!(SelectorBodies::of("", "r.is_some()", &given), decided);
    assert_eq!(SelectorBodies::of("", "r.is_some() && now() > 1.0", &given), decided);
    assert_eq!(SelectorBodies::of("", "now() > 1.0 && r.is_some()", &given), decided);
    assert_eq!(SelectorBodies::of("let given = r.is_some() && now() > 1.0;", "given", &given), decided);
    // two values alone are one body
    assert_eq!(SelectorBodies::of("", "r.is_some() && now() > 1.0", &["r: Some(0.2)", "r: Some(0.4)"]), (vec!["r".to_string()], vec![0]));
}

#[test]
fn a_selector_that_reads_the_value_of_an_optional_has_a_body_for_each_value() {
    // §8.1.2: a read of what `Some` carries, by a method or by the guard of an arm, makes the param structural whole
    let values = ["r: Some(0.5)", "r: Some(2.0)", ""];
    for condition in ["r.unwrap_or(0.0) > 1.0", "r.is_some() && r.unwrap_or(0.0) > 1.0"] {
        let (structural, merges) = SelectorBodies::of("", condition, &values);
        assert_eq!((structural, merges.len()), (vec!["r".to_string()], 3), "{condition}");
    }
    // a guard that reads what the pattern binds is no constant: the selector stays one of the run
    let guarded = "match r { Some(x) if x > 1.0 => true, _ => false }";
    assert_eq!(SelectorBodies::of("", guarded, &values), (Vec::new(), vec![0]), "{guarded}");
}

/// The variant of an enum of the source's own as the key of a body.
struct VariantKeys;

impl VariantKeys {
    /// The bodies of `M`, whose selector matches its param `drive`, placed with `placed`, and how `drive` is structural.
    fn of(placed: &[&str]) -> (usize, ParamStructure) {
        let placements: String = placed.iter().enumerate().map(|(at, drive)| format!("    let m{at} = M {{ drive: {drive} }}(x, gnd);\n")).collect();
        let source = format!(
            "\
enum Drive {{ Off, Fixed(f64) }}
module M(a: Electrical, k: Electrical) {{ drive: Drive = Drive::Off; }}
analog for M {{
    match drive {{
        Drive::Off => {{ i(a, k) +> 0.0; }}
        Drive::Fixed(_) => {{ v(a, k) +> match drive {{ Drive::Fixed(level) => level, Drive::Off => 0.0 }}; }}
    }}
}}
module Top() {{
    signal x: Electrical;
{placements}}}
"
        );
        let ir = SourceElaboration::ir(&source, "Top");
        assert_eq!(ir.check(), vec![], "the design elaborates to a well-formed IR:\n{ir}");
        let bodies: Vec<_> = ir.bodies().filter(|body| body.name() == "M" || body.name().starts_with("M~")).collect();
        (bodies.len(), bodies[0].params()[0].structure)
    }
}

#[test]
fn a_match_on_the_variant_of_an_enum_param_has_a_body_for_each_variant() {
    // §8.1.2: the arms select by the variant; what `Fixed` carries is read by the equation alone and stays a value of the run
    assert_eq!(VariantKeys::of(&["Drive::Off", "Drive::Fixed(1.0)", "Drive::Fixed(2.0)"]), (2, ParamStructure::Variant));
}

#[test]
fn two_devices_that_differ_in_an_initial_condition_share_a_body() {
    // §8.1.2: `Mos1` holds a voltage where `ic` is given and the run solves its operating point: whether it is given selects
    let source = "\
use std::spice::mosfet::Mos1;
module Top() {
    signal a: Electrical;
    signal b: Electrical;
    let m1 = Mos1 { icvds: Some(0.2) }(a, a, gnd, gnd);
    let m2 = Mos1 { icvds: Some(0.4) }(b, b, gnd, gnd);
}
";
    let ir = SourceElaboration::ir(source, "Top");
    let bodies: Vec<String> = ir.bodies().map(|body| body.name().to_string()).filter(|name| name == "Mos1" || name.starts_with("Mos1~")).collect();
    assert_eq!(bodies.len(), 1, "{bodies:?}");
    let with_one_that_gives_none = source.replace("\n}\n", "\n    signal c: Electrical;\n    let m3 = Mos1 {}(c, c, gnd, gnd);\n}\n");
    let ir = SourceElaboration::ir(&with_one_that_gives_none, "Top");
    let bodies: Vec<String> = ir.bodies().map(|body| body.name().to_string()).filter(|name| name == "Mos1" || name.starts_with("Mos1~")).collect();
    assert_eq!(bodies.len(), 2, "{bodies:?}");
}

#[test]
fn a_selector_through_a_function_that_reads_the_environment_is_not_structural() {
    // §11 rule 3: a selector through a call depends on the params only when the function reads nothing but its arguments. A
    // call of `temperature()` reads the environment, in the body itself and in the `impl` of an operator the body runs, so
    // `r` is not structural and `M` has one body
    let through_call = "fn hot(k: f64) -> bool { k + temperature().unwrap_or(300.0) > 310.0 }";
    let through_operator = "\
struct T { x: f64 }
impl Add for T { fn add(self, o: T) -> T { T { x: self.x + o.x + temperature().unwrap_or(0.0) } } }
fn hot(k: f64) -> bool { (T { x: k } + T { x: 1.0 }).x > 320.0 }";
    for items in [through_call, through_operator] {
        let source = format!(
            "{items}
module M(a: Electrical) {{ r: Option<f64> = None; }}
analog for M {{
    if hot(r.unwrap_or(1.0)) {{ v(a) +> 1.0; }} else {{ v(a) +> 0.0; }}
}}
module Top() {{ signal x: Electrical; let m = M {{ r: Some(3.0) }}(x); }}
"
        );
        let ir = SourceElaboration::ir(&source, "Top");
        let params: Vec<bool> = ir.bodies().flat_map(|body| body.params().iter().filter(|param| param.name == "r").map(|param| param.is_structural())).collect();
        assert_eq!(params, [false], "`r` is read through a function that reads the environment:\n{ir}");
    }
}

/// Instances of a module whose selector reads `w` in one arm of a selector that `acm` decides, by whether `w` is structural and
/// how many bodies the module has.
struct ChosenArms;

impl ChosenArms {
    /// The structural params of the bodies of `M` and their number, `lets` the `let`s of the `analog` block, `r` what the
    /// selector compares with zero, `functions` the functions of the module, two instances of different `w` under `acm`.
    fn of(functions: &str, lets: &str, acm: i32) -> (Vec<String>, usize) {
        let source = format!(
            "\
{functions}
module M(a: Electrical, k: Electrical) {{
    acm: i32 = 0;
    rsh: f64 = 1.0;
    w: f64 = 1.0;
    signal s: Electrical;
}}
analog for M {{
    {lets}
    if r != 0.0 {{
        i(a, s) +> v(a, s) / 3.0;
    }} else {{
        v(a, s) +> 0.0;
    }}
    i(s, k) +> w * v(s, k);
}}
module Top() {{
    signal x: Electrical;
    let m0 = M {{ acm: {acm}, w: 1.0 }}(x, gnd);
    let m1 = M {{ acm: {acm}, w: 2.0 }}(x, gnd);
}}
"
        );
        let ir = SourceElaboration::ir(&source, "Top");
        assert_eq!(ir.check(), vec![], "the design elaborates to a well-formed IR:\n{ir}");
        let bodies: Vec<_> = ir.bodies().filter(|body| body.name() == "M" || body.name().starts_with("M~")).collect();
        let structural = bodies[0].params().iter().filter(|param| param.is_structural()).map(|param| param.name.clone()).collect();
        (structural, bodies.len())
    }
}

#[test]
fn of_a_selector_the_params_decide_only_the_chosen_arm_counts() {
    // §11 rule 3: under `acm` 0 the arm that reads `w` is not taken, so `w` fixes nothing and both instances share a body; under
    // `acm` 1 it does. The same through an `if`, a `match` and a function, whose own `let`s count where they are read
    let area = "fn area(acm: i32, rsh: f64, w: f64) -> f64 { let wide = rsh / w; if acm == 0 { rsh } else { wide } }";
    let forms = [
        ("", "let r = if acm == 0 { rsh } else { rsh / w };"),
        ("", "let r = match acm { 0 => rsh, _ => rsh / w };"),
        (area, "let r = area(acm, rsh, w);"),
        (area, "let inner = w; let r = if acm == 0 { rsh } else { area(acm, rsh, inner) };"),
    ];
    let names = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
    for (functions, lets) in forms {
        assert_eq!(ChosenArms::of(functions, lets, 0), (names(&["acm", "rsh"]), 1), "{lets}");
        assert_eq!(ChosenArms::of(functions, lets, 1), (names(&["acm", "rsh", "w"]), 2), "{lets}");
    }
}

#[test]
fn two_bsim3v32_of_different_width_share_one_body_under_acm_0() {
    // the card of `acm` 0 takes its series resistances from the squares, so `w` is no part of a selector; `acm` 2 takes them
    // from the width
    let bodies = |acm: i32| {
        let source = format!(
            "use std::spice::bsim::Bsim3V32;\nmodule Top() {{\n    signal d: Electrical;\n    signal g: Electrical;\n    \
             let m0 = Bsim3V32 {{ acm: {acm}, w: 1e-6, l: 1e-6 }}(d, g, gnd, gnd);\n    \
             let m1 = Bsim3V32 {{ acm: {acm}, w: 2e-6, l: 1e-6 }}(d, g, gnd, gnd);\n}}\n"
        );
        let ir = SourceElaboration::ir(&source, "Top");
        let bodies: Vec<_> = ir.bodies().filter(|body| body.name().starts_with("Bsim3V32")).collect();
        let structural = bodies[0].params().iter().any(|param| param.is_structural() && param.name == "w");
        (bodies.len(), structural)
    };
    assert_eq!(bodies(0), (1, false));
    assert_eq!(bodies(2), (2, true));
}

/// The reactions the bodies of a ladder of one `Resistor` and one `Capacitor` of the library declare.
struct LadderReactions;

impl LadderReactions {
    /// How many, with `params` written on both.
    fn of(params: &str) -> usize {
        let source = format!(
            "\
use std::spice::passive::Resistor;
use std::spice::passive::Capacitor;
module Top() {{
    signal a: Electrical;
    signal b: Electrical;
    let r = Resistor {{ r: 1k{params} }}(a, b);
    let c = Capacitor {{ c: 1e-9{params} }}(b, gnd);
}}
"
        );
        let ir = SourceElaboration::ir(&source, "Top");
        assert_eq!(ir.check(), vec![], "the design elaborates to a well-formed IR:\n{ir}");
        ir.bodies().map(|body| body.reactions().len()).sum()
    }
}

#[test]
fn a_reaction_whose_only_arm_is_decided_false_is_not_declared() {
    // §12.1: without `bv_max` the over-voltage watch of each does nothing, and the body declares no reaction
    assert_eq!(LadderReactions::of(""), 0);
    assert_eq!(LadderReactions::of(", bv_max: Some(5.0)"), 2);
}

/// The reactions of a module whose only one watches `trigger` and does nothing once `limit`, which the instance does not
/// give, has decided its body.
struct EmptyReaction;

impl EmptyReaction {
    /// How many reactions the body of `M` declares.
    fn declared(trigger: &str) -> usize {
        let source = format!(
            "\
module M(a: Electrical) {{ limit: Option<f64>; times: [f64; 2] = [1e-3, 2e-3]; which: u8 = 0; signal s: Bit = false; }}
analog for M {{ i(a, gnd) +> v(a, gnd); }}
digital for M {{ on {trigger} {{ if limit.is_some() {{ emit(\"over\"); }} }} }}
module Top() {{ signal x: Electrical; let m = M {{}}(x); }}
"
        );
        let ir = SourceElaboration::ir(&source, "Top");
        assert_eq!(ir.check(), vec![], "the design elaborates to a well-formed IR:\n{ir}");
        ir.bodies().filter(|body| body.name().starts_with('M')).map(|body| body.reactions().len()).sum()
    }
}

#[test]
fn an_empty_reaction_stays_where_its_trigger_is_a_time_point() {
    // §17.3: a located crossing is a time point; §17.2 rule 2: so is an instant whose guard probes
    assert_eq!(EmptyReaction::declared("cross(a)"), 1);
    assert_eq!(EmptyReaction::declared("settle() && v(a) > 1.0"), 1);
    assert_eq!(EmptyReaction::declared("s.changed() || cross(a)"), 1);
}

#[test]
fn an_empty_reaction_on_a_trigger_that_makes_no_time_point_is_not_declared() {
    for trigger in ["at(1e-3)", "s.changed()", "limit.changed()", "settle()", "settle() && s"] {
        assert_eq!(EmptyReaction::declared(trigger), 0, "{trigger}");
    }
}
