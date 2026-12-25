//! Scope: the initial value of a carrier elaborated (part II §5.1.5): an expression of stage at most `param`, so a `match`
//! over an enum param starts the carrier at the arm the param selects; and, for each drive, what it starts at with no initial value
//! written and which module may write one (part II §5.2.3 to §5.2.6, part III §8.2.21). Each test states the rule it proves.

use piperine_ir::{IrReal, TypeConstant};
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::refusals::ElaborationRefusals;

/// The values the carrier `name` of the bodies of `Top` starts at.
struct InitialReading;

impl InitialReading {
    /// Elaborating `Top` of `src` is refused with the one code `code`, whose message holds each of `named`.
    fn refused(src: &str, code: &str, named: &[&str]) {
        let found = ElaborationRefusals::of(src);
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), [code], "{src}\n{found:?}");
        for text in named {
            assert!(found[0].1.contains(text), "`{text}` is named: {}", found[0].1);
        }
    }

    /// The initial value of the carrier `name` in each body variant of `Top`, in body order.
    fn starts(src: &str, name: &str) -> Vec<Option<TypeConstant>> {
        let ir = SourceElaboration::ir(src, "Top");
        ir.bodies().filter(|b| b.name() == "Top" || b.name().starts_with("Top~")).flat_map(|b| b.carriers().iter().filter(|c| c.name == name).map(|c| c.initial_value).collect::<Vec<_>>()).collect()
    }
}

#[test]
fn sm09_ac1_initial_value_carrier_match_over_enum_param() {
    // SM-09 AC 1: the carrier starts at the value of the arm the enum param selects
    let arms = [("Pick::Low", 1.5), ("Pick::Mid", 2.5), ("Pick::High", 3.5)];
    for (variant, wanted) in arms {
        let src = format!("#[derive(Repr, PartialEq)]\nenum Pick {{ Low, Mid, High }}\nmodule Top() {{ which: Pick = {variant}; signal x: Bit<f64> = match which {{ Pick::Low => 1.5, Pick::Mid => 2.5, Pick::High => 3.5 }}; }}");
        assert_eq!(InitialReading::starts(&src, "x"), [Some(TypeConstant::Real(IrReal::new(wanted)))], "{variant}");
    }
}

#[test]
fn own02_ac1_drive_has_no_initial_value_start_default() {
    // §5.2.12: a drive with no initial value starts at the `Default` of what it is driven with: a commit, a definition with a
    // delay, an `out` port, and a drive of a resolved carrier, whose type is `Driven` (`Driven::Z`), not the `Driven` it reads
    let src = "module Src(out o: Bit<u8?>, in clk: Bit) { }\ndigital for Src { on clk.rise() { o <- Some(1); } }\n\
               nature Pad; impl Discrete<bool> for Pad {}\nimpl Resolve<Driven, bool> for Pad { fn resolve<const N: usize>(d: [Driven; N]) -> bool { false } }\n\
               module Top(in clk: Bit = false) { signal o: Bit<u8?>; let s = Src(o, clk); signal c: Bit<u8?>; signal d: Bit<u8?>; d = o after 1n; signal p: Pad; }\n\
               digital for Top { on clk.rise() { c <- Some(2); p <- Driven::strong(true); } }";
    let ir = SourceElaboration::ir(src, "Top");
    let none = |body: &str, name: &str| {
        let body = ir.bodies().find(|found| found.name() == body).unwrap_or_else(|| panic!("no body `{body}`"));
        match body.carriers().iter().find(|carrier| carrier.name == name).and_then(|carrier| carrier.initial_value) {
            Some(TypeConstant::Aggregate(id)) => (ir.aggregate(id).variant, ir.aggregate(id).parts.len()),
            other => panic!("`{name}` starts at a value of its type, found {other:?}"),
        }
    };
    // `None` is the first variant of `Option` and holds nothing
    for (body, name) in [("Src", "o"), ("Top", "c"), ("Top", "d")] {
        assert_eq!(none(body, name), (Some(0), 0), "{body}.{name}");
    }
    assert!(InitialReading::starts(src, "p")[0].is_some(), "the drive of `p` starts at `Driven::default()`");
    // a type with no `Default` leaves the drive without a value
    for (body, name) in [("signal s: Bit<u8>; } digital for Top { on clk.rise() { s <- 1; } ", "`s`"), ("signal s: Bit<u8>; signal x: Bit<u8> = 0; s = x after 1n; ", "`s`")] {
        InitialReading::refused(&format!("module Top(in clk: Bit = false) {{ {body} }}"), "E0187", &[name, "`Default`"]);
    }
}

#[test]
fn own02_ac2_carrier_driven_undelayed_definition_need_no_initial() {
    // §3.3.4: the definition gives the value from (0, 0) on, so a `u8` needs none; one beside it is `E0338` (§8.2.21)
    assert_eq!(InitialReading::starts("module Top(in x: Bit<u8>) { signal s: Bit<u8>; s = x + 1; }", "s"), [None]);
    InitialReading::refused("module Top(in x: Bit<u8>) { signal s: Bit<u8> = 4; s = x + 1; }", "E0338", &["`s`"]);
    // after a delay the initial value holds until the first commit
    assert_eq!(InitialReading::starts("module Top(in x: Bit<u8>) { signal s: Bit<u8> = 4; s = x + 1 after 1n; }", "s"), [Some(TypeConstant::Integer(4))]);
}

#[test]
fn own02_ac4_initial_value_given_module_does_not_hold() {
    // §5.2.6: the child whose `out` port the carrier is handed to holds the drive, so the declaring module gives no initial
    // value, whether the child gives one too or not; a module that hands its own `out` port on is the same
    let child = "module Src(out o: Bit<u8> = 1) { }\nmodule Late(out o: Bit<u8>, in x: Bit<u8>) { o = x; }\n";
    InitialReading::refused(&format!("{child}module Top() {{ signal s: Bit<u8> = 4; let c = Src(s); }}"), "E0223", &["`s`"]);
    InitialReading::refused(&format!("{child}module Top(in x: Bit<u8>) {{ signal s: Bit<u8> = 4; let c = Late(s, x); }}"), "E0223", &["`s`"]);
    InitialReading::refused(&format!("{child}module Top(out q: Bit<u8> = 4) {{ let c = Src(q); }}"), "E0223", &["`q`"]);
    // the child's own is what its drive starts at
    let ir = SourceElaboration::ir(&format!("{child}module Top() {{ signal s: Bit<u8>; let c = Src(s); }}"), "Top");
    let source = ir.bodies().find(|body| body.name() == "Src").expect("the child's body");
    assert_eq!(source.carriers()[0].initial_value, Some(TypeConstant::Integer(1)));
}

#[test]
fn a_connected_in_port_takes_the_connection() {
    // §8.1.7: the instance's port is the parent's net, which starts at the parent's value; the port's own is the top's alone
    let ir = SourceElaboration::ir("module Leaf(in a: Bit<u8> = 9) { }\nmodule Top(in b: Bit<u8> = 3) { signal s: Bit<u8> = 5; let leaf = Leaf(s); }", "Top");
    let leaf = ir.instance_at("Top.leaf").expect("the instance");
    assert_eq!(leaf.net(0).map(|net| (net.path().to_string(), net.initial_value())), Some(("Top.s".to_string(), Some(TypeConstant::Integer(5)))));
    assert_eq!(leaf.body().carriers()[0].initial_value, None);
    assert_eq!(ir.top().body().carriers()[0].initial_value, Some(TypeConstant::Integer(3)));
}

#[test]
fn a_logic_pattern_is_judged_and_read_the_same_in_a_const_and_in_a_body() {
    // §22.1.4 rule 2: `1x0z` is binary 0b1010 and value 0b1001, whether the literal, a named `const` or a generic function gives
    // it; a pattern whose text or whose `N` only the elaboration knows is held to the same rule (`E0702`)
    let items = "const WORD: str = \"1x0z\";\nconst NAMED: Logic<4> = logic(WORD);\nfn four<const N: usize>() -> Logic<N> { logic(\"1x0z\") }\nconst GENERIC: Logic<4> = four::<4>();\n";
    for value in ["logic(\"1x0z\")", "logic(WORD)", "NAMED", "GENERIC"] {
        let src = format!("{items}module Top() {{ signal held: Bit<Logic<4>> = {value}; }}");
        let ir = SourceElaboration::ir(&src, "Top");
        let start = ir.bodies().filter(|body| body.name() == "Top").flat_map(|body| body.carriers()).find(|carrier| carrier.name == "held").and_then(|carrier| carrier.initial_value);
        let Some(TypeConstant::Aggregate(planes)) = start else { panic!("{value} is a constant struct: {start:?}") };
        assert_eq!(ir.aggregate(planes).parts, [TypeConstant::Integer(0b1010), TypeConstant::Integer(0b1001)], "{value}");
    }
    // the same pattern in a body gives the same planes
    let ir = SourceElaboration::ir("module Top() { signal held: Bit<Logic<4>>; }\ndigital for Top { on at(1n) { held <- logic(\"1x0z\"); } }", "Top");
    assert!(ir.to_string().contains("10u4") && ir.to_string().contains("9u4"), "{ir}");

    for (items, value, named) in [
        ("const WORD: str = \"1q0z\";\nconst NAMED: Logic<4> = logic(WORD);", "NAMED", "holds `q`"),
        ("const WORD: str = \"1x0\";\nconst NAMED: Logic<4> = logic(WORD);", "NAMED", "3 characters"),
        ("fn four<const N: usize>() -> Logic<N> { logic(\"1x0\") }\nconst GENERIC: Logic<4> = four::<4>();", "GENERIC", "3 characters"),
    ] {
        InitialReading::refused(&format!("{items}\nmodule Top() {{ signal held: Bit<Logic<4>> = {value}; }}"), "E0702", &[named]);
    }
}

/// Which carriers of a design hold an initial value.
struct HeldInitialValue;

impl HeldInitialValue {
    /// Whether the carrier `carrier` of the body `body` of `src` holds an initial value.
    fn of(src: &str, body: &str, carrier: &str) -> bool {
        let ir = SourceElaboration::ir(src, "Top");
        let held = ir.bodies().find(|b| b.name() == body).unwrap_or_else(|| panic!("no body `{body}`"));
        held.carriers().iter().find(|c| c.name == carrier).unwrap_or_else(|| panic!("no carrier `{carrier}`")).initial_value.is_some()
    }
}

#[test]
fn the_default_of_a_type_stands_only_where_the_module_holds_the_drive() {
    // §5.2.3, §5.2.6: `s` and the `d` of `Relay` are handed to the `out` port of an instance, which gives the first commit;
    // the `in` port reads what its connection gives. `own` is driven by no one, so its `None` stands (§5.2.8)
    let src = "module Source(out d: Bit<Option<u8>> = Some(1)) { }
module Relay(out d: Bit<Option<u8>>) { let s = Source(d); }
module Read(in d: Bit<Option<u8>>) { }
module Top() { signal s: Bit<Option<u8>>; signal own: Bit<Option<u8>>; let a = Relay(s); let b = Read(s); }";
    for (body, carrier, held) in [("Source", "d", true), ("Relay", "d", false), ("Read", "d", false), ("Top", "s", false), ("Top", "own", true)] {
        assert_eq!(HeldInitialValue::of(src, body, carrier), held, "`{carrier}` of `{body}`");
    }
}

#[test]
fn the_default_of_an_array_stands_while_an_element_is_the_modules() {
    // §5.2.6: an array is judged per element: `part` keeps the default for its second element, `whole` has none left
    let src = "module Source(out d: Bit<Option<u8>> = Some(1)) { }
module Top() {
    signal part: [Bit<Option<u8>>; 2];
    signal whole: [Bit<Option<u8>>; 2];
    let a = Source(part[0]);
    let b = Source(whole[0]);
    let c = Source(whole[1]);
}";
    assert!(HeldInitialValue::of(src, "Top", "part"));
    assert!(!HeldInitialValue::of(src, "Top", "whole"));
}

#[test]
fn the_out_port_of_a_placement_with_a_result_gives_its_written_value() {
    // §5.2.6: `level` is placed in the body of `Top`, and its `out` port is `s` itself: `Some(1)` comes before the `None` of the
    // type, and a port that writes no value leaves the `None`
    let starts = |port: &str| {
        let src = format!("module level(out d: Bit<Option<u8>>{port}, x: f64) -> f64 {{ x }}\nmodule Top() {{ signal s: Bit<Option<u8>>; let y = level(s, 1.0); }}");
        let ir = SourceElaboration::ir(&src, "Top");
        let top = ir.bodies().find(|body| body.name() == "Top").expect("the body of `Top`");
        let start = top.carriers().iter().find(|carrier| carrier.name == "s").expect("the carrier `s`").initial_value;
        let Some(TypeConstant::Aggregate(id)) = start else { panic!("`s` starts at an `Option`: {start:?}") };
        ir.aggregate(id).parts.to_vec()
    };
    assert_eq!(starts(" = Some(1)"), [TypeConstant::Integer(1)]);
    assert_eq!(starts(""), []);
}

#[test]
fn a_carrier_starts_at_the_default_of_the_impl_chosen_for_its_type() {
    // §5.2.12, H.8 rule 4: the parameters of the `impl` are what the type gives them by the header of the `impl`, not the type's
    // arguments by position: `Tag<1, 2>` under `impl<X, Y> Default for Tag<Y, X>` has `Y = 1` and `X = 2`, and `Tag<7, 3>` under
    // `impl<X> Default for Tag<7, X>` has `X = 3`
    for (header, ty, value, wanted) in [
        ("impl<const X: u32, const Y: u32> Default for Tag<Y, X>", "Tag<1, 2>", "X * 100 + Y", 201u32),
        ("impl<const X: u32> Default for Tag<7, X>", "Tag<7, 3>", "X", 3),
    ] {
        let target = header.rsplit("for ").next().expect("a target");
        let src = format!(
            "#[derive(Repr)]\nstruct Tag<const A: u32, const B: u32> {{ v: u32 }}\n{header} {{ fn default() -> {target} {{ Tag {{ v: {value} }} }} }}\n\
             module Top(in clk: Bit = false) {{ signal c: Bit<{ty}>; }}\ndigital for Top {{ on clk.rise() {{ c <- Tag {{ v: 0 }}; }} }}"
        );
        let ir = SourceElaboration::ir(&src, "Top");
        let body = ir.bodies().find(|body| body.name() == "Top").expect("a body of Top");
        let Some(TypeConstant::Aggregate(id)) = body.carriers().iter().find(|carrier| carrier.name == "c").and_then(|carrier| carrier.initial_value) else {
            panic!("`c` starts at a value of its type:\n{}", ir.print_structural());
        };
        assert_eq!(ir.aggregate(id).parts.iter().map(ToString::to_string).collect::<Vec<_>>(), [wanted.to_string()], "{header}");
    }
}
