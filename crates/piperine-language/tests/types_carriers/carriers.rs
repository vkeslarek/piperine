//! Discrete carriers and definitions of `piperine_language::types`: the type of a `signal` and of a port of `Bit<T>`, what a carrier may hold
//! (`E0112`), initial values (`E0210`),
//! and the history read `prev`, and a catalogue method applied to a carrier. Sources are written over the embedded
//! standard library, the buck's own enums read as written.


use piperine_language::pom::{DeclarationId, DeclarationKind, Design, BodyExpressionId, BodyExpressionKind, Reflect};
use piperine_language::types::{Builtin, CalleeMethod, CheckedType, Types};
use piperine_language_fixtures::buck::BuckSource;
use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::elaboration::SourceElaboration;

/// Lookups in a checked design of carriers: a declaration by kind and the method calls the checker reached.
struct CarrierLookup;

impl CarrierLookup {
    /// The declaration named `name` of one of the `kinds` (`port`, `signal`, `binding`).
    fn declaration(design: &Design, name: &str, kind: &str) -> DeclarationId {
        design
            .declarations()
            .into_iter()
            .find(|d| {
                d.name() == Some(name)
                    && match (d.kind(), kind) {
                        (DeclarationKind::Port(_), "port") | (DeclarationKind::Signal(_), "signal") | (DeclarationKind::Binding(_), "binding") | (DeclarationKind::Nature(_), "nature") => true,
                        (DeclarationKind::Enum(_), "enum") => true,
                        _ => false,
                    }
            })
            .unwrap_or_else(|| panic!("no {kind} `{name}`"))
            .id()
    }

    /// Every method call named `name` of the reachable set, in source order.
    fn method_calls(design: &Design, types: &Types, name: &str) -> Vec<BodyExpressionId> {
        (0..design.expression_count()).map(|i| BodyExpressionId(i as u32)).filter(|e| types.value_type(*e).is_some() && matches!(&design.expression_node(*e).kind, BodyExpressionKind::MethodCall { method, .. } if method.text == name)).collect()
    }
}

/// The buck's `Controller` and `PowerStage` over stub children.
struct BuckPlacementStubs;

impl BuckPlacementStubs {
    /// The buck's `Controller` and `PowerStage` over children that keep only what the placement reads:
    /// their ports, copied from the buck, and the params the parents set.
    fn source() -> String {
        let header = |file: &str, name: &str| {
            let text = BuckSource::item(file, &format!("pub module {name}("));
            let end = text.find("{").expect("a body");
            // the stub has no definition to drive its `out` ports, so each one carries a value of its own (§3.3.4)
            let valued = |line: &str| match line.trim_start().strip_prefix("out ").and_then(|port| port.split_once(": ")) {
                Some((_, ty)) if !ty.contains('=') => {
                    let initial = if ty.trim_end_matches(',') == "Bit" { "false" } else { "0" };
                    format!("{} = {initial},", line.trim_end().trim_end_matches(','))
                }
                _ => line.to_string(),
            };
            text[..end].trim_end().lines().map(valued).collect::<Vec<_>>().join("\n")
        };
        let mut stubs = String::new();
        for (file, name, params) in [
            ("control.msl", "SetpointReg", ""),
            ("control.msl", "RefRamp", ""),
            ("control.msl", "Pid", ""),
            ("supervisor.msl", "Supervisor", ""),
            ("dpwm.msl", "Dpwm", ""),
            ("power.msl", "GateDriver", "tpd: f64 = 10n;"),
            ("power.msl", "PowerSwitch", "ron: f64 = 20m;"),
            ("power.msl", "Inductor", "l: f64; dcr: f64 = 0.0;"),
            ("power.msl", "CurrentSense", ""),
            ("power.msl", "Capacitor", "c: f64; esr: f64 = 1m;"),
        ] {
            stubs += &format!("{} {{ {params} }}\n", header(file, name).trim_start_matches("pub "));
        }
        format!(
            "{}\n{}\n{}\n{}\n{stubs}{}\n{}",
            BuckSource::spec(),
            BuckSource::item("supervisor.msl", "pub enum Mode"),
            BuckSource::item("supervisor.msl", "pub enum Fault"),
            BuckSource::item("control.msl", "pub fn target_codes"),
            BuckSource::item("top.msl", "pub module Controller("),
            BuckSource::item("power.msl", "pub module PowerStage(")
        )
    }
}

#[test]
fn carriers_of_bit_are_typed_by_their_value() {
    // DIG-04 AC 1: a `signal`, an `in` port and an `out` port of `Bit<T>` for `T` a `bool`, an
    // integer type, `f64` or a unit enum; `Bit` alone is `Bit<bool>` (part II §4 rule 12).
    let src = format!(
        "{}\nmodule Top(in a: Bit, in b: Bit<u9>, out c: Bit<i16> = 0, out d: Bit<f64> = 0.0, out e: Bit<Mode> = Mode::Off) {{\n    signal f: Bit<bool> = false;\n    signal g: Bit<Mode> = Mode::Off;\n    signal h: Bit<u3> = 5;\n    signal k: Bit<f64> = 0.0;\n}}",
        BuckSource::item("supervisor.msl", "pub enum Mode")
    );
    let design = CheckedSource::standard_design_of(&src);
    let types = CheckedSource::checked(&design, &src);
    let bit = CarrierLookup::declaration(&design, "Bit", "nature");
    let mode = CarrierLookup::declaration(&design, "Mode", "enum");
    let carrier = |name: &str, kind: &str, value: CheckedType| (types.carrier(CarrierLookup::declaration(&design, name, kind)).cloned(), Some(CheckedType::Carrier { nature: bit, value: Box::new(value) }));
    for (got, want) in [
        carrier("a", "port", CheckedType::Bool),
        carrier("b", "port", CheckedType::UnsignedInteger(9)),
        carrier("c", "port", CheckedType::Integer(16)),
        carrier("d", "port", CheckedType::F64),
        carrier("e", "port", CheckedType::enumeration(mode)),
        carrier("f", "signal", CheckedType::Bool),
        carrier("g", "signal", CheckedType::enumeration(mode)),
        carrier("h", "signal", CheckedType::UnsignedInteger(3)),
        carrier("k", "signal", CheckedType::F64),
    ] {
        assert_eq!(got, want);
    }
    assert_eq!(types.carrier(CarrierLookup::declaration(&design, "b", "port")).map(|t| t.name(&design)).as_deref(), Some("Bit<u9>"));
}

#[test]
fn a_carried_type_without_repr_is_e0112() {
    // DIG-04 AC 2 (part I §2): a carried type without `Repr` is `E0112`, at the type: `str`,
    // an `Option` of one, an enum that does not derive `Repr`, and a module. `Option<u8>` is
    // carried since composite-values T46 (`composite_carriers_type_check`). `()` left the list with NAME-08 AC 2 (T194): it has a
    // `Repr` of width 0 (H.8 rule 7), so it is a carried type (NAME-08 AC 3, T195).
    for (items, carried) in [
        ("", "str"),
        ("", "Option<str>"),
        ("#[derive(PartialEq)]\nenum Plain { A, B }", "Plain"),
        ("", "Event"),
    ] {
        let src = format!("{items}\nmodule Top() {{ signal s: Bit<{carried}>; }}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        let want = if carried == "Event" { "E0441" } else { "E0112" };
        assert_eq!(CheckedSource::codes(&d), [want], "{carried}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), carried);
    }
}

#[test]
fn a_carrier_read_has_its_value_type() {
    // DIG-04 AC 3: a read of a `Bit<u9>` has the type `u9`, through a module-body `let`, as the
    // argument of a function and as an operand. A read in a definition, a guard and a reaction
    // is asserted by the tasks that first type those positions (T10, T12, T13).
    let src = "fn plus(a: u9, b: u9) -> u9 { a + b }\nmodule Top(in count: Bit<u9>, in en: Bit) {\n    let next = count + 1;\n    let via_fn = plus(count, 2);\n    let flag = !en;\n}";
    let design = CheckedSource::standard_design_of(src);
    let types = CheckedSource::checked(&design, src);
    let got: Vec<Option<&CheckedType>> = ["next", "via_fn", "flag"].iter().map(|n| types.local(CarrierLookup::declaration(&design, n, "binding"))).collect();
    assert_eq!(got, [Some(&CheckedType::UnsignedInteger(9)), Some(&CheckedType::UnsignedInteger(9)), Some(&CheckedType::Bool)]);
    // The read of the carrier itself, in the file of `Top`: the check types expressions of `std` too.
    let file = |owner| design.declaration_data(owner).file;
    let top = file(CarrierLookup::declaration(&design, "next", "binding"));
    let counts: Vec<_> = (0..design.expression_count()).map(|i| BodyExpressionId(i as u32)).filter(|e| file(design.expression_node(*e).owner) == top && types.value_type(*e).is_some() && matches!(&design.expression_node(*e).kind, BodyExpressionKind::Path(_)) && src[design.expression_node(*e).span.range()] == *"count").collect();
    assert!(counts.len() >= 2 && counts.iter().all(|e| types.value_type(*e) == Some(&CheckedType::UnsignedInteger(9))), "{counts:?}");
}

#[test]
fn an_initial_value_of_the_wrong_kind_is_e0210() {
    // DIG-04 AC 5 (part II §5.1.5, §8.1.7): the initial value of a carrier has the carried type,
    // and reads no carrier and no probe; the same for a node, whose initial value is an `f64`,
    // and for the initial value of an `out` port.
    for (src, at) in [
        ("module Top() { signal s: Bit<u8> = true; }", "true"),
        ("module Top() { signal s: Bit<f64> = 1; }", "1"),
        ("module Top(in a: Bit<u8>) { signal s: Bit<u8> = a; }", "a"),
        ("module Top(p: Electrical) { signal s: Bit<f64> = v(p); }", "v(p)"),
        ("module Top(out q: Bit<u8> = 1.5) { }", "1.5"),
        ("module Top() { signal n: Electrical = true; }", "true"),
        ("module Top(p: Electrical) { signal n: Electrical = v(p); }", "v(p)"),
    ] {
        let d = CheckedSource::standard_expected_diagnostics(src);
        assert_eq!(CheckedSource::codes(&d), ["E0210"], "{src}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(src, &d[0]), at, "{src}");
    }
    // Initial values of the right kind, `Unknown` aside, type-check.
    let src = "module Top(out q: Bit<u8> = 7) { k: f64 = 2.0; signal s: Bit<f64> = k * 2.0; signal t: Bit<u9> = 511; }";
    CheckedSource::checked(&CheckedSource::standard_design_of(src), src);
}

#[test]
fn a_catalogue_method_on_a_carrier_is_typed_on_its_value() {
    // DIG-02 AC 1: `d.min(SETPOINT_MAX)` on a `Bit<u8>` carrier is a `u8` (the `SetpointReg` of the buck).
    let src = "const SETPOINT_MAX: u8 = 168;\nmodule Top(in data: Bit<u8>) {\n    let direct = data.min(SETPOINT_MAX);\n}";
    let design = CheckedSource::standard_design_of(src);
    let types = CheckedSource::checked(&design, src);
    assert_eq!(types.local(CarrierLookup::declaration(&design, "direct", "binding")), Some(&CheckedType::UnsignedInteger(8)));
    let mins = CarrierLookup::method_calls(&design, &types, "min");
    assert_eq!(mins.iter().map(|e| types.method(*e)).collect::<Vec<_>>(), [Some(CalleeMethod::Min)]);
    // DIG-02 AC 2: a method with no row names the method and the value type (`E0161`, Appendix H
    // rule 1, now that the integer catalogue is complete).
    let src = "module Top(in oc_count: Bit<u4>) { let n = oc_count.reverse_bits(); }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!(CheckedSource::codes(&d), ["E0161"]);
    assert!(d[0].diagnostic.message.contains("reverse_bits") && d[0].diagnostic.message.contains("u4"), "{}", d[0].diagnostic.message);
}

#[test]
fn a_single_variant_enum_is_carried() {
    // Edge case 3, NAME-08 AC 3 (T195): a single-variant enum has a tag of zero levels (part I §2 rule 5), a type of width 0, which
    // restricts nothing: it is carried like a two-variant enum (it was `P0001`).
    let src = "#[derive(Repr, PartialEq)]\nenum One { A }\nmodule Top() { signal s: Bit<One> = One::A; }";
    CheckedSource::checked(&CheckedSource::standard_design_of(src), src);
    // and so is one of two variants.
    let src = "#[derive(Repr, PartialEq)]\nenum Two { A, B }\nmodule Top() { signal s: Bit<Two> = Two::A; }";
    CheckedSource::checked(&CheckedSource::standard_design_of(src), src);
}

#[test]
fn prev_is_typed_on_a_carrier() {
    // DIG-04 AC 17 (§5.3): `c.prev()` has the carrier's value type; a node has no `prev()`.
    let src = "module Top(in c: Bit<u9>, in g: Bit) { let a = c.prev(); let b = g.prev(); }";
    let design = CheckedSource::standard_design_of(src);
    let types = CheckedSource::checked(&design, src);
    assert_eq!([types.local(CarrierLookup::declaration(&design, "a", "binding")), types.local(CarrierLookup::declaration(&design, "b", "binding"))], [Some(&CheckedType::UnsignedInteger(9)), Some(&CheckedType::Bool)]);
    assert_eq!(CarrierLookup::method_calls(&design, &types, "prev").iter().map(|e| types.builtin(*e)).collect::<Vec<_>>(), [Some(Builtin::Prev), Some(Builtin::Prev)]);
    let src = "module Top(p: Electrical) { let a = p.prev(); }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!(CheckedSource::codes(&d), ["E0230"]);
    assert_eq!(CheckedSource::snippet(src, &d[0]), "p.prev()");
}

#[test]
fn a_definition_of_another_type_is_e0337() {
    // DIG-04 AC 6 (§8.2.19): the expression of a definition has the value type of its target. The
    // read of a carrier in a definition has its value type (DIG-04 AC 3).
    let src = "module Top(in x: Bit<u8>, out y: Bit<u10>, out z: Bit<u8>, out b: Bit) { z = x; b = true; y = x; }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!(CheckedSource::codes(&d), ["E0337"]);
    assert_eq!(CheckedSource::snippet(src, &d[0]), "x");
    assert!(d[0].diagnostic.message.contains("u10") && d[0].diagnostic.message.contains("u8"), "{}", d[0].diagnostic.message);
    let src = "module Top(out b: Bit<u9>) { b = true; }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(src, &d[0])), (vec!["E0337".to_string()], "true"));
    // A literal takes the type of the carrier it defines; a read takes the carried type.
    let src = "module Top(in x: Bit<u8>, out y: Bit<u10>, out w: Bit<f64>) { y = (x as u10) + 1; w = 2.5; }";
    let design = CheckedSource::standard_design_of(src);
    let types = CheckedSource::checked(&design, src);
    assert!(CheckedSource::expressions_reading(&design, &types, src, "x").iter().all(|e| types.value_type(*e) == Some(&CheckedType::UnsignedInteger(8))));
    assert_eq!(types.value_type(CheckedSource::expressions_reading(&design, &types, src, "1")[0]), Some(&CheckedType::UnsignedInteger(10)));
}

#[test]
fn a_continuous_definition_is_e0336() {
    // DIG-04 AC 7 (§8.2.5): a definition, and its delay, reads no probe, `now()`, `freq()`,
    // `gmin()`, `source_scale()` and `is_static()`, directly or through a `let` or a function.
    let items = "fn pass(x: f64) -> f64 { x }\nfn clock() -> f64 { now() }\n";
    for (body, at) in [
        ("s = v(p) > 0.5;", "v(p) > 0.5"),
        ("b = is_static();", "is_static()"),
        ("f = now();", "now()"),
        ("f = gmin();", "gmin()"),
        ("f = source_scale();", "source_scale()"),
        ("let k = v(p); s = k > 0.5;", "k > 0.5"),
        ("let k = v(p) + 1.0; let m = k * 2.0; f = m;", "m"),
        ("f = pass(now());", "pass(now())"),
        ("f = clock();", "clock()"),
        ("s = x after now();", "now()"),
        ("s = x after v(p);", "v(p)"),
    ] {
        // an undelayed definition gives its carrier the value (`E0338` forbids another); a carrier no definition
        // drives, or a delayed one drives, holds a value of its own (§3.3.4)
        let initial = |name: &str, value: &str| if body.contains(&format!("{name} = ")) && !body.contains(" after ") { String::new() } else { format!(" = {value}") };
        let src = format!("{items}module Top(p: Electrical, in x: Bit, out s: Bit{}, out b: Bit{}, out f: Bit<f64>{}) {{ {body} }}", initial("s", "false"), initial("b", "false"), initial("f", "0.0"));
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0336"], "{body}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{body}");
    }
    // The environment that is constant during an analysis is discrete: `temperature()` may be read.
    let src = "module Top(out f: Bit<f64>, in x: Bit<f64>) { f = temperature().unwrap_or(1.0) + x; }";
    let design = CheckedSource::standard_design_of(src);
    let types = CheckedSource::checked(&design, src);
    assert!(CheckedSource::expressions_reading(&design, &types, src, "temperature().unwrap_or(1.0) + x").iter().all(|e| !types.stage(*e).is_some_and(piperine_language::types::Stage::reads_the_solve)));
    // a value is continuous when its stage reads the solve: the probe and what reads it are, a literal is not.
    let src = "module Top(p: Electrical) { let k = v(p) * 2.0; let n = 3.0; }";
    let design = CheckedSource::standard_design_of(src);
    let types = CheckedSource::checked(&design, src);
    let cont = |text: &str| CheckedSource::expressions_reading(&design, &types, src, text).iter().map(|e| types.stage(*e).is_some_and(piperine_language::types::Stage::reads_the_solve)).collect::<Vec<_>>();
    assert_eq!(cont("v(p) * 2.0"), [true]);
    assert_eq!(cont("3.0"), [false]);
}

#[test]
fn a_target_the_module_may_not_drive_is_e0222() {
    // DIG-04 AC 8 (§8.2.10): a definition of an `in` port, of a carrier of a child, of a node, of
    // a param or of a `let` name is `E0222`, at the target.
    let items = "module Child() { pub signal q: Bit = false; }\n";
    for (header, body, at) in [
        ("in a: Bit, out q: Bit = false", "a = q;", "a"),
        ("in a: Bit, out q: Bit = false", "let c = Child(); c.q = true;", "c.q"),
        ("in a: Bit, out q: Bit = false", "signal n: Electrical; n = 1.0;", "n"),
        ("in a: Bit, out q: Bit = false", "k: f64 = 1.0; k = 2.0;", "k"),
        ("in a: Bit, out q: Bit = false", "let m = a; m = q;", "m"),
    ] {
        let src = format!("{items}module Top({header}) {{ {body} }}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0222"], "{body}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{body}");
    }
    // An `out` port and a signal of the module are its own to drive.
    let src = "module Top(in a: Bit, out q: Bit) { signal s: Bit; s = a; q = s; }";
    CheckedSource::checked(&CheckedSource::standard_design_of(src), src);
}

#[test]
fn two_definitions_of_one_carrier_are_e0335() {
    // DIG-04 AC 9 (§8.2.20): two definitions that share a level. The second is the error.
    let src = "module Top(in a: Bit, in b: Bit, out q: Bit) { q = a; q = b; }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!(CheckedSource::codes(&d), ["E0335"]);
    assert_eq!(CheckedSource::snippet(src, &d[0]), "q");
    assert_eq!(d[0].diagnostic.span().start, src.rfind("q = b").unwrap());
    // Two carriers are two drives.
    let src = "module Top(in a: Bit, out q: Bit, out r: Bit) { q = a; r = a; }";
    CheckedSource::checked(&CheckedSource::standard_design_of(src), src);
}

#[test]
fn an_initial_value_under_an_undelayed_definition_is_e0338() {
    // DIG-04 AC 13 (§8.2.21): `out y: Bit = false` with `y = a & b;`; a delayed definition may
    // have an initial value (`out q: Bit = false` with `q = !(r | qn) after tpd;`).
    let src = "module Top(in a: Bit, in b: Bit, out y: Bit = false) { y = a & b; }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!(CheckedSource::codes(&d), ["E0338"]);
    assert_eq!(CheckedSource::snippet(src, &d[0]), "y");
    let src = "module Top(in a: Bit, out y: Bit) { signal s: Bit = true; s = a; y = s; }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(src, &d[0])), (vec!["E0338".to_string()], "s"));
    let src = "module Top(in a: Bit, in b: Bit, out q: Bit = false) { tpd: f64 = 1n; q = !(a | b) after tpd; }";
    CheckedSource::checked(&CheckedSource::standard_design_of(src), src);
}

#[test]
fn a_loop_of_definitions_is_e0339() {
    // DIG-04 AC 16 (§8.2.3): undelayed definitions that depend on each other, directly or through
    // a `let`, are a loop through one-driver carriers: one `E0339` per loop. An `after`, or a chain
    // with no cycle, is none.
    for (body, undriven) in [("a = !b; b = !a;", ""), ("let n = !b; a = n; b = !a;", ""), ("a = !a;", " = false")] {
        // the signal no definition drives holds a value of its own
        let src = format!("module Top() {{ signal a: Bit; signal b: Bit{undriven}; {body} }}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0339"], "{body}");
        assert_eq!(d[0].diagnostic.span().start, src.find("a =").unwrap(), "{body}: reported at the first definition of the loop");
    }
    let src = "module Top(in x: Bit) { signal a: Bit = false; signal b: Bit; a = !b after 1n; b = !a; }";
    CheckedSource::checked(&CheckedSource::standard_design_of(src), src);
    let src = "module Top(in x: Bit) { signal a: Bit; signal b: Bit; a = !x; b = !a; }";
    CheckedSource::checked(&CheckedSource::standard_design_of(src), src);
}

#[test]
fn a_loop_of_definitions_is_reported_beside_an_initial_value() {
    // digital~ce04e7a4 of the Book (chapter 7, part III §8.2.3): the latch with initial values and
    // no `after` is two `E0338` and the loop, `E0339`, at the first definition
    let src = "module Top(in s: Bit, in r: Bit, out q: Bit = false, out qn: Bit = true) { q = !(r | qn); qn = !(s | q); }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!(CheckedSource::codes(&d), ["E0338", "E0339", "E0338"], "{:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
}

#[test]
fn a_continuous_expression_at_an_in_port_is_e0316() {
    // DIG-04 AC 7 (§8.1.12): an expression at an `in` port is an anonymous definition and must be
    // discrete: a probe, `now()` and `is_static()`, directly or through a `let`, are `E0316`
    // at the argument. A discrete expression is the positive case: `Controller` of the buck hands
    // `target_codes(setpoint)` to the ramp.
    let items = "module Child(in a: Bit<f64>) { }\n";
    for (body, at) in [
        ("let c = Child(v(p));", "v(p)"),
        ("let c = Child(now());", "now()"),
        ("let c = Child(if is_static() { 1.0 } else { 0.0 });", "if is_static() { 1.0 } else { 0.0 }"),
        ("let k = v(p) * 2.0; let c = Child(k);", "k"),
    ] {
        let src = format!("{items}module Top(p: Electrical) {{ {body} }}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0316"], "{body}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{body}");
    }
    let src = format!("{items}module Top(in x: Bit<f64>) {{ let c = Child(2.0 * x + 1.0); let d = Child(x); }}");
    CheckedSource::assert_standard_top_clean(&src, "Top");
    CheckedSource::assert_standard_top_clean(&BuckPlacementStubs::source(), "Controller");
}

#[test]
fn a_second_drive_is_e0220() {
    // DIG-04 AC 11 (§5.2.1, §5.2.6): a carrier at two `out` ports, or at one while its module
    // drives it by a definition, has a second drive; the error is at the second connection.
    let items = "module Source(out q: Bit = false) { }\n";
    let src = format!("{items}module Top() {{ signal s: Bit; let a = Source(s); let b = Source(s); }}");
    let d = CheckedSource::standard_expected_diagnostics(&src);
    assert_eq!(CheckedSource::codes(&d), ["E0220"]);
    assert_eq!(d[0].diagnostic.span().start, src.rfind("s)").unwrap());
    let src = format!("{items}module Top(in x: Bit) {{ signal s: Bit; s = x; let a = Source(s); }}");
    let d = CheckedSource::standard_expected_diagnostics(&src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(&src, &d[0])), (vec!["E0220".to_string()], "s"));
    // An `out` port of the parent handed down is the instance's drive; the parent defines nothing.
    let src = format!("{items}module Top(out q: Bit) {{ let a = Source(q); }}");
    CheckedSource::assert_standard_top_clean(&src, "Top");
}

#[test]
fn an_initial_value_without_the_drive_is_e0223() {
    // DIG-04 AC 12 (§5.2.6): `signal up: Bit = false;` connected to an `out` port: the instance
    // holds the drive, so the declaring module may give no initial value. The initial value is
    // the `out` port's own (`out up: Bit = false`).
    let items = "module Source(out q: Bit = false) { }\n";
    let src = format!("{items}module Top() {{ signal up: Bit = false; let a = Source(up); }}");
    let d = CheckedSource::standard_expected_diagnostics(&src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(&src, &d[0])), (vec!["E0223".to_string()], "up"));
    let src = format!("{items}module Top(out q: Bit = true) {{ let a = Source(q); }}");
    let d = CheckedSource::standard_expected_diagnostics(&src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(&src, &d[0])), (vec!["E0223".to_string()], "q"));
    let src = format!("{items}module Top() {{ signal up: Bit; let a = Source(up); }}");
    CheckedSource::assert_standard_top_clean(&src, "Top");
}

#[test]
fn an_out_port_takes_only_a_carrier_the_parent_hands_over() {
    // DIG-04 AC 14 (§8.1.11): an expression at an `out` port, and an `in` port of the parent, are
    // `E0314`. A signal of the parent and an `out` port of the parent are the carriers it hands
    // over: `PowerStage` of the buck hands its own signals to `GateDriver`.
    let items = "module Source(out q: Bit = false) { }\n";
    for (header, body, at) in [
        ("in x: Bit", "let a = Source(!x);", "!x"),
        ("in x: Bit", "let a = Source(true);", "true"),
        ("in x: Bit", "let a = Source(x);", "x"),
    ] {
        let src = format!("{items}module Top({header}) {{ {body} }}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0314"], "{body}");
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{body}");
    }
    CheckedSource::assert_standard_top_clean(&BuckPlacementStubs::source(), "PowerStage");
}

#[test]
fn a_carrier_of_another_value_type_is_e0251() {
    // DIG-04 AC 15 (§6.1.3, §8.1.10): a `Bit<u8>` carrier connected to a `Bit<u10>` port is `E0251`,
    // at an `in` and at an `out` port; a node and a carrier never connect (`E0250`, §6.1); an
    // expression of another type at an `in` port is a definition of the wrong type (`E0337`).
    let items = "module Wide(in a: Bit<u10>, out q: Bit<u10> = 0) { }\n";
    for (body, at, initial) in [("let c = Wide(narrow, wide);", "narrow", ""), ("let c = Wide(wide, narrow);", "narrow", " = 0")] {
        // `wide` handed to the `out` port has the instance's drive; read at the `in` port it needs a value of its own
        let src = format!("{items}module Top(in narrow: Bit<u8>) {{ signal wide: Bit<u10>{initial}; {body} }}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0251"], "{body}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{body}");
        assert!(d[0].diagnostic.message.contains("u8") && d[0].diagnostic.message.contains("u10"), "{}", d[0].diagnostic.message);
    }
    let src = format!("{items}module Top(in narrow: Bit<u8>, p: Electrical) {{ signal wide: Bit<u10>; let c = Wide(p, wide); }}");
    let d = CheckedSource::standard_expected_diagnostics(&src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(&src, &d[0])), (vec!["E0250".to_string()], "p"));
    let src = format!("module Node(p: Electrical) {{ }}\nmodule Top(in b: Bit) {{ let c = Node(b); }}");
    let d = CheckedSource::standard_expected_diagnostics(&src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(&src, &d[0])), (vec!["E0250".to_string()], "b"));
    let src = format!("{items}module Top(in narrow: Bit<u8>) {{ signal wide: Bit<u10>; let c = Wide(true, wide); }}");
    let d = CheckedSource::standard_expected_diagnostics(&src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(&src, &d[0])), (vec!["E0337".to_string()], "true"));
    // The same type connects, a literal takes the type of the port it is connected to.
    let src = format!("{items}module Top() {{ signal w: Bit<u10>; signal v: Bit<u10>; let c = Wide(5, w); let d = Wide(w, v); }}");
    CheckedSource::assert_standard_top_clean(&src, "Top");
}

#[test]
fn a_probe_on_a_childs_private_node_is_e0244() {
    // §6 rule 7 (`E0244`): a probe or a contribution naming a node of a child that is not `pub`
    // cannot reach it. The same node under `pub`, and a port of the child, are accepted.
    let child = "module Child(p: Electrical) { signal hidden: Electrical; }\n";
    for (body, at) in [("i(x) +> v(c.hidden);", "hidden"), ("i(c.hidden) +> 1.0;", "hidden"), ("i(x) +> v(c.hidden, gnd);", "hidden")] {
        let src = format!("{child}module Step() {{ signal x: Electrical; let c = Child(x); }}\nanalog for Step {{ {body} }}");
        let design = Design::builder().source("top.msl", &src).build();
        assert_eq!(CheckedSource::codes(design.diagnostics()), ["E0244"], "{body}");
        assert_eq!(CheckedSource::snippet(&src, &design.diagnostics()[0]), at, "{body}");
        assert!(design.diagnostics()[0].diagnostic.message.contains("`hidden`"), "{}", design.diagnostics()[0].diagnostic.message);
    }
    for (child, body) in [("module Child(p: Electrical) { pub signal hidden: Electrical; }\n", "i(x) +> v(c.hidden);"), (child, "i(x) +> v(c.p);")] {
        let src = format!("{child}module Step() {{ signal x: Electrical; let c = Child(x); }}\nanalog for Step {{ {body} }}");
        assert!(CheckedSource::standard_design_of(&src).diagnostics().is_empty(), "{body}");
    }
}

/// A nature declared with no body has the kind its impls give (§4 rule 2).
struct CapabilityNatures;

impl CapabilityNatures {
    /// The codes of the diagnostics a design written over the prelude gives, in order.
    fn codes(src: &str) -> Vec<String> {
        let design = Design::builder().source("top.msl", src).build();
        design.diagnostics().iter().map(|diagnostic| diagnostic.diagnostic.code.to_string()).collect()
    }
}

#[test]
fn name16_ac2_nature_implements_both_neither_two_e0201() {
    let quantities = "struct Volts; struct Amps;\n";
    let valid = format!("{quantities}nature A;\nimpl Potential<Volts> for A {{}}\nnature B;\nimpl Potential<Volts> for B {{}}\nimpl Flow<Amps> for B {{}}\nnature C<T: Repr>;\nimpl<T: Repr> Discrete<T> for C<T> {{}}\n");
    assert_eq!(CapabilityNatures::codes(&valid), Vec::<String>::new(), "a discrete, a signal-flow and a conservative nature are valid");
    let design = Design::builder().source("top.msl", &valid).build();
    let kind = |name: &str| design.nature(name).expect("the nature").kind();
    use piperine_language::pom::NatureKind;
    assert_eq!((kind("A"), kind("B"), kind("C")), (NatureKind::SignalFlow, NatureKind::Conservative, NatureKind::Discrete));
    let invalid = [
        ("both", "nature N;\nimpl Potential<Volts> for N {}\nimpl Discrete<bool> for N {}\n"),
        ("neither", "nature N;\n"),
        ("two potentials", "nature N;\nimpl Potential<Volts> for N {}\nimpl Potential<Amps> for N {}\n"),
        ("two discretes", "nature N;\nimpl Discrete<bool> for N {}\nimpl Discrete<u8> for N {}\n"),
        ("flow alone", "nature N;\nimpl Flow<Amps> for N {}\n"),
        ("two flows", "nature N;\nimpl Potential<Volts> for N {}\nimpl Flow<Volts> for N {}\nimpl Flow<Amps> for N {}\n"),
    ];
    for (label, body) in invalid {
        assert_eq!(CapabilityNatures::codes(&format!("{quantities}{body}")), ["E0201"], "{label}");
    }
}

#[test]
fn name15_ac2_v_written_nature_without_potential_voltage_e0187() {
    // NAME-15 AC 2 (C409): `v(a)` on a node whose nature does not implement `Potential<Voltage>` is `E0187`, at a use and in a
    // generic definition alike; a nature that implements it, a user's own voltage nature included, reads clean
    let own = "struct Volts; nature Rail; impl Potential<Volts> for Rail { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; }\n";
    for (nature, clean) in [("Electrical", true), ("VSignal", true), ("Thermal", false), ("Rail", false)] {
        let src = format!("{own}module Top() {{ signal a: {nature}; signal o: Electrical; }}\nanalog for Top {{ v(o) +> v(a); }}");
        let codes: Vec<String> = CheckedSource::standard_findings(&src).into_iter().map(|(code, _)| code).collect();
        assert_eq!(codes, if clean { Vec::<String>::new() } else { vec!["E0187".to_string()] }, "{nature}");
    }
    let generic = "module Hold<N: Nature>(a: N, o: Electrical) { }\nanalog<N> for Hold<N> { v(o) +> v(a); }\nmodule Top() { signal a: Electrical; signal o: Electrical; let h = Hold(a, o); }";
    let codes: Vec<String> = CheckedSource::standard_findings(generic).into_iter().map(|(code, _)| code).collect();
    assert_eq!(codes, ["E0187"], "a generic definition");
}

/// A project nature of two `impl Resolve`s, one taking `bool`, one `u8`, and a module driving it with each.
const SEVERAL_RESOLVES: &str = "nature Counted; impl Discrete<u8> for Counted {}\nimpl Resolve<bool, u8> for Counted { fn resolve<const N: usize>(d: [bool; N]) -> u8 { 0 } }\nimpl Resolve<u8> for Counted { fn resolve<const N: usize>(d: [u8; N]) -> u8 { 0 } }\nmodule Flag(c: Counted) { c = true; }\nmodule Byte(c: Counted) { c = 7u8; }\n";

#[test]
fn name04_ac5_nature_has_several_impl_resolve_x_v() {
    // NAME-04 AC 5 (C57): with several `impl Resolve<X, V>` a drive picks the impl by the type it drives (each of the two
    // modules checks clean and records its own pick), two driven types on one carrier are `E0225`, and a bare literal that
    // several impls accept is `E0181`
    let separate = format!("{SEVERAL_RESOLVES}module Top() {{ signal n: Counted; signal m: Counted; let a = Flag(n); let b = Byte(m); }}");
    let design = Design::builder().source("top.msl", &separate).build();
    let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("a drive of one type per net is clean: {found:?}"));
    let picks: Vec<DeclarationId> = (0..design.expression_count()).filter_map(|index| types.drive_impl(BodyExpressionId(index as u32))).collect();
    assert_eq!(picks.len(), 2, "each drive picked an impl");
    assert_ne!(picks[0], picks[1], "the `bool` drive and the `u8` drive picked two impls");
    let clash = format!("{SEVERAL_RESOLVES}module Top() {{ signal n: Counted; let a = Flag(n); let b = Byte(n); }}");
    let diagnostics = SourceElaboration::run(&clash, "Top").expect_err("two driven types on one carrier");
    assert_eq!(SourceElaboration::codes(&diagnostics), ["E0225"]);
    let wide = "nature Wide; impl Discrete<u8> for Wide {}\nimpl Resolve<u8> for Wide { fn resolve<const N: usize>(d: [u8; N]) -> u8 { 0 } }\nimpl Resolve<u16, u8> for Wide { fn resolve<const N: usize>(d: [u16; N]) -> u8 { 0 } }\nmodule Top(c: Wide) { c = 1; }\n";
    let codes: Vec<String> = CheckedSource::standard_findings(wide).into_iter().map(|(code, _)| code).collect();
    assert_eq!(codes, ["E0181"], "a literal two impls accept");
}

/// Two natures of one design, joined at a port, whose codes the check gives.
struct NatureConnection;

impl NatureConnection {
    /// The codes of the check of a module `Top` that places `Sink(<port>)` on a signal of the nature `signal`, over `items`.
    fn codes(items: &str, port: &str, signal: &str) -> Vec<String> {
        let src = format!("{items}\nmodule Sink({port}) {{ }}\nmodule Top() {{ signal s: {signal}; let k = Sink(s); }}");
        CheckedSource::standard_findings(&src).into_iter().map(|(code, _)| code).collect()
    }
}

#[test]
fn name16_ac3_two_continuous_natures_one_q_connect() {
    // NAME-16 AC 3 (C414): two continuous natures that implement `Potential<Q>` for one `Q` (and `Flow<Q>` for one `Q` where
    // both implement it) connect, in either direction; one that differs in `Q` or has a `Flow` the other lacks does not
    let items = "struct Volts; struct Amps;\nnature A; impl Potential<Volts> for A {}\nnature B; impl Potential<Volts> for B {}\nnature C; impl Potential<Volts> for C {} impl Flow<Amps> for C {}\nnature D; impl Potential<Volts> for D {} impl Flow<Amps> for D {}\nnature E; impl Potential<Amps> for E {}\n";
    assert_eq!(NatureConnection::codes(items, "p: A", "B"), Vec::<String>::new(), "one `Q`, no flow");
    assert_eq!(NatureConnection::codes(items, "p: B", "A"), Vec::<String>::new(), "either way");
    assert_eq!(NatureConnection::codes(items, "p: C", "D"), Vec::<String>::new(), "one `Q` of each of potential and flow");
    assert_eq!(NatureConnection::codes(items, "p: A", "C"), Vec::<String>::new(), "a flow only one of them has does not tell them apart");
    assert_eq!(NatureConnection::codes(items, "p: A", "E"), ["E0251"], "two `Q` of `Potential`");
}

#[test]
fn exc01_ac3_connect_discrete_natures_name_continuous_natures_quantity() {
    // EXC-01 AC 3 (C313, with the row of the compat ledger for two quantities declared apart): two discrete natures connect only
    // when they are one nature, two continuous ones by the quantity `Q` of their impls, and two quantities declared apart are
    // two types whatever their spelling, so their natures do not connect
    let discrete = "nature Wire; impl Discrete<bool> for Wire {}\nnature Lead; impl Discrete<bool> for Lead {}\n";
    assert_eq!(NatureConnection::codes(discrete, "in p: Wire", "Wire = false"), Vec::<String>::new(), "one nature");
    assert_eq!(NatureConnection::codes(discrete, "in p: Wire", "Lead = false"), ["E0251"], "two discrete natures of one value type are two types");
    let apart = "mod left { pub struct Volts; }\nmod right { pub struct Volts; }\nnature P; impl Potential<left::Volts> for P {}\nnature Q; impl Potential<right::Volts> for Q {}\nnature R; impl Potential<left::Volts> for R {}\n";
    assert_eq!(NatureConnection::codes(apart, "p: P", "Q"), ["E0251"], "two quantities declared apart, spelt alike");
    assert_eq!(NatureConnection::codes(apart, "p: P", "R"), Vec::<String>::new(), "one declared quantity");
    assert_eq!(NatureConnection::codes("", "p: Electrical", "VSignal"), Vec::<String>::new(), "`std`'s `VSignal` meets `Electrical` by `Voltage`");
    assert_eq!(NatureConnection::codes("", "p: Electrical", "Thermal"), ["E0251"], "another quantity");
}

#[test]
fn elab08_ac1_elaboration_value_carried_type_carrier_committed_payload() {
    // ELAB-08 AC 1: an elaboration value as a carried type, committed, or as the payload of a carried value is `E0112`
    // (`E0441` for an `Event`)
    for (source, want) in [
        ("module Top() { signal s: Bit<str>; }", "E0112"),
        ("module Top() { signal s: Bit<fn(f64) -> f64>; }", "E0112"),
        ("module Top() { signal s: Bit<Event>; }", "E0441"),
        ("module Top() { signal s: Bit<Option<str>>; }", "E0112"),
        ("module Top() { signal s: Bit<(u8, str)>; }", "E0112"),
        ("module Top(in c: Bit) { signal s: Bit<u8> = 0; }\ndigital for Top { on c.rise() { s <- \"up\"; } }", "E0112"),
        ("module Top(in c: Bit) { signal s: Bit<u8> = 0; }\ndigital for Top { on c.rise() { s <- 0..4; } }", "E0112"),
        ("module Top(in c: Bit) { signal s: Bit<u8> = 0; }\ndigital for Top { on c.rise() { s <- |x: u8| x; } }", "E0112"),
    ] {
        let diagnostics = CheckedSource::standard_expected_diagnostics(source);
        assert_eq!(CheckedSource::codes(&diagnostics), [want], "{source}: {:?}", diagnostics.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    }
}
