//! Compound values of `piperine_language::types`: unit
//! enums and their variants (part I §2 rule 5), `Option`, tuple `let`s, `match` and `if let`.
//! The positive cases are the buck's own enums and the stdlib's `Severity`, read as written.


use piperine_language::pom::{DeclarationId, DeclarationKind, Design, BodyExpressionId, BodyExpressionKind, Reflect};
use piperine_language::types::{CalleeMethod, CheckedType};
use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::buck::BuckSource;

/// Declarations of a checked design looked up by name: an enum or a binding.
struct NamedDeclaration;

impl NamedDeclaration {
    /// The enum (`enum_`) or the binding named `name`.
    fn declaration(design: &Design, name: &str, enum_: bool) -> DeclarationId {
        design
            .declarations()
            .into_iter()
            .find(|d| d.name() == Some(name) && (if enum_ { matches!(d.kind(), DeclarationKind::Enum(_)) } else { matches!(d.kind(), DeclarationKind::Binding(_)) }))
            .unwrap_or_else(|| panic!("no `{name}`"))
            .id()
    }
}

/// The buck's supervisor items as the sources of the compound-value tests.
struct SupervisorItems;

impl SupervisorItems {
    /// `Mode` and `Fault` of the buck, and the supervisor's `match` and the setpoint register's
    /// `if let` written as functions over values (`supervisor.msl`, `control.msl`).
    fn source() -> String {
        format!(
            "{}\n{}\nconst SETPOINT_MAX: u8 = 168;\n\
             fn next_mode(m: Mode, retry: u11, fault_now: Option<Fault>, at_target: bool) -> Mode {{\n\
                 match m {{\n\
                     Mode::Off => Mode::SoftStart,\n\
                     Mode::Hiccup => if retry == 0 {{ Mode::SoftStart }} else {{ Mode::Hiccup }},\n\
                     Mode::SoftStart | Mode::Regulate => {{\n\
                         if let Some(f) = fault_now {{ Mode::Hiccup }} else if m == Mode::SoftStart && at_target {{ Mode::Regulate }} else {{ m }}\n\
                     }}\n\
                 }}\n\
             }}\n\
             fn setpoint_next(data: Option<u8>, code: u8) -> u8 {{ if let Some(d) = data {{ d.min(SETPOINT_MAX) }} else {{ code }} }}",
            BuckSource::item("supervisor.msl", "pub enum Mode"),
            BuckSource::item("supervisor.msl", "pub enum Fault"),
        )
    }
}

#[test]
fn unit_enums_and_their_variants_are_typed() {
    // DIG-03 AC 1: an enum of unit variants deriving `Repr`, its variant paths, and `==`/`!=`
    // when it derives `PartialEq` (part I §2 rule 5). `Mode` and `Fault` as the buck writes them.
    let items = format!("{}\n{}", BuckSource::item("supervisor.msl", "pub enum Mode"), BuckSource::item("supervisor.msl", "pub enum Fault"));
    let body = "let m = Mode::Regulate; let f = Fault::Clear; let same = m == Mode::Off; let other = f != Fault::OverVoltage;";
    let src = CheckedSource::source(&items, body);
    let design = CheckedSource::design_of(&src);
    let types = CheckedSource::checked(&design, &src);
    let (mode, fault) = (NamedDeclaration::declaration(&design, "Mode", true), NamedDeclaration::declaration(&design, "Fault", true));
    let got: Vec<CheckedType> = ["m", "f", "same", "other"].iter().map(|n| types.local(NamedDeclaration::declaration(&design, n, false)).cloned().expect("typed")).collect();
    assert_eq!(got, [CheckedType::enumeration(mode), CheckedType::enumeration(fault), CheckedType::Bool, CheckedType::Bool]);
    assert_eq!(CheckedType::enumeration(mode).name(&design), "Mode");

    // `Severity` of the stdlib, through the prelude.
    let src = "module Top() { }\nanalog for Top { let s = Severity::Warning; let w = s == Severity::Error; }";
    let design = CheckedSource::standard_design_of(src);
    let types = CheckedSource::checked(&design, src);
    let severity = design.declarations().into_iter().find(|d| d.name() == Some("Severity") && matches!(d.kind(), DeclarationKind::Enum(_))).expect("std Severity").id();
    assert_eq!(types.local(NamedDeclaration::declaration(&design, "s", false)), Some(&CheckedType::enumeration(severity)));
    assert_eq!(types.local(NamedDeclaration::declaration(&design, "w", false)), Some(&CheckedType::Bool));

    // Two enums do not compare, and one without `PartialEq` does not compare at all.
    let (src, d) = CheckedSource::body_diagnostics(&items, "let x = Mode::Off == Fault::Clear;");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "Fault::Clear");
    let (_, d) = CheckedSource::body_diagnostics("#[derive(Repr)]\nenum E { A, B }", "let x = E::A == E::B;");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert!(d[0].diagnostic.message.contains("PartialEq"), "{}", d[0].diagnostic.message);
}

#[test]
fn an_enum_that_derives_no_repr_is_a_value() {
    // DIG-03 AC 2 as amended by composite-values CV-11 (part I section 1.3 and 2: every enum is a value type): an enum
    // that does not derive `Repr` is built and compared like any other, and only a carrier of it needs the `Repr`
    // (`a_carried_type_without_repr_is_e0112`); a payload, an explicit discriminant and `#[repr]` are accepted since
    // composite-values T41.
    let src = CheckedSource::source("#[derive(PartialEq)]\nenum E { A, B }", "let x = E::B; let y = x == E::A;");
    let design = CheckedSource::design_of(&src);
    CheckedSource::checked(&design, &src);
}

#[test]
fn option_values_and_their_methods_are_typed() {
    // DIG-03 AC 3: `Option<T>`, `Some(e)`, `None` and `is_some`, `is_none`, `unwrap_or`
    // (Appendix H). `None` takes the type its position expects: an annotation, the other arm of
    // an `if`, a parameter.
    let items = BuckSource::item("supervisor.msl", "pub enum Fault");
    let body = "let a = Some(2.5); let b: Option<u8> = None; let c: Option<u8> = Some(7); \
                let f = if true { Some(Fault::OverCurrent) } else if false { Some(Fault::OverVoltage) } else { None }; \
                let g = if true { None } else { Some(1.0) }; \
                let s = a.is_some(); let n = f.is_none(); let u = b.unwrap_or(3); let v = a.unwrap_or(0.0);";
    let src = CheckedSource::source(&items, body);
    let design = CheckedSource::design_of(&src);
    let types = CheckedSource::checked(&design, &src);
    let fault = NamedDeclaration::declaration(&design, "Fault", true);
    let opt = |t: CheckedType| CheckedSource::optional_in(&design, t);
    let got: Vec<CheckedType> = ["a", "b", "c", "f", "g", "s", "n", "u", "v"].iter().map(|n| types.local(NamedDeclaration::declaration(&design, n, false)).cloned().expect("typed")).collect();
    assert_eq!(got, [opt(CheckedType::F64), opt(CheckedType::UnsignedInteger(8)), opt(CheckedType::UnsignedInteger(8)), opt(CheckedType::enumeration(fault)), opt(CheckedType::F64), CheckedType::Bool, CheckedType::Bool, CheckedType::UnsignedInteger(8), CheckedType::F64]);
    assert_eq!(opt(CheckedType::UnsignedInteger(8)).name(&design), "Option<u8>");

    // `None` with nothing to take a type from is `E0181` (§1.4.4: its type is fixed by no position, T175; it was `E0180`), and
    // `unwrap_or` of another type is a mismatch.
    let (src, d) = CheckedSource::body_diagnostics("", "let x = None;");
    assert_eq!(CheckedSource::codes(&d), ["E0181"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "None");
    let (src, d) = CheckedSource::body_diagnostics("", "let o: Option<u8> = Some(1); let x = o.unwrap_or(1.0);");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "1.0");
    // A method `Option` has no row for is named with the type (`E0161`, Appendix H rule 1: the
    // `Option` catalogue is complete since `unwrap` is a row).
    let (_, d) = CheckedSource::body_diagnostics("", "let o: Option<u8> = Some(1); let x = o.flatten();");
    assert_eq!(CheckedSource::codes(&d), ["E0161"]);
    assert!(d[0].diagnostic.message.contains("flatten") && d[0].diagnostic.message.contains("Option<u8>"), "{}", d[0].diagnostic.message);
}

#[test]
fn a_tuple_let_names_each_component() {
    // DIG-03 AC 7: `let (a, b) = (x, y);` names each component, in a function, an `analog` block
    // and a module body. `in_window` as the buck writes it.
    let items = format!("{}\nfn swap(a: u8, b: u8) -> u8 {{ let (x, y) = (b, a); x - y }}", BuckSource::item("supervisor.msl", "pub fn in_window"));
    let body = "let w = in_window(130, 128); let s = swap(1, 2); let (p, q) = (1.5, true);";
    let src = CheckedSource::source(&items, body);
    let design = CheckedSource::design_of(&src);
    let types = CheckedSource::checked(&design, &src);
    let got: Vec<CheckedType> = ["w", "s", "p", "q", "m", "r", "x", "y"].iter().map(|n| types.local(NamedDeclaration::declaration(&design, n, false)).cloned().expect("typed")).collect();
    assert_eq!(got, [CheckedType::Bool, CheckedType::UnsignedInteger(8), CheckedType::F64, CheckedType::Bool, CheckedType::UnsignedInteger(11), CheckedType::UnsignedInteger(11), CheckedType::UnsignedInteger(8), CheckedType::UnsignedInteger(8)]);

    let src = "module Top() { let (a, b) = (2.0, 3.0); }";
    let design = CheckedSource::design_of(src);
    let types = CheckedSource::checked(&design, src);
    assert_eq!([types.local(NamedDeclaration::declaration(&design, "a", false)), types.local(NamedDeclaration::declaration(&design, "b", false))], [Some(&CheckedType::F64), Some(&CheckedType::F64)]);

    // A tuple is a value anywhere (§1.2.4, composite-values T40): bound whole, destructured from a
    // variable, and a type that is not a tuple is a plain mismatch; a count that differs is a
    // mismatch at the pattern.
    for body in ["let t = (1.0, 2.0);", "let x = (1.0, 2.0); let (a, b) = x;"] {
        let src = CheckedSource::source("", body);
        CheckedSource::checked(&CheckedSource::design_of(&src), &src);
    }
    let (src, d) = CheckedSource::body_diagnostics("", "let t: (f64, f64) = 1.0;");
    assert_eq!(CheckedSource::codes(&d), ["E0180"], "{src}");
    let (src, d) = CheckedSource::body_diagnostics("", "let (a, b) = (1.0, 2.0, 3.0);");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "(a, b)");
}

#[test]
fn a_value_for_an_option_parameter_is_some_of_it() {
    // DIG-06 AC 8 (§3.2.3): an argument of type `T` for a parameter of type `Option<T>` is read
    // as `Some` of it; an `Option<T>`, `Some(..)` and `None` are passed as they are.
    let items = "fn pick(td: Option<f64>) -> f64 { td.unwrap_or(0.0) }\nfn count(n: Option<u8>) -> u8 { n.unwrap_or(1) }";
    let body = "let x = 2.0; let o: Option<f64> = None; let a = pick(x); let b = pick(o); let c = pick(None); let d = pick(Some(1.0)); let e = count(5);";
    let src = CheckedSource::source(items, body);
    let design = CheckedSource::design_of(&src);
    let types = CheckedSource::checked(&design, &src);
    let calls: Vec<_> = (0..design.expression_count())
        .map(|i| piperine_language::pom::BodyExpressionId(i as u32))
        .filter(|e| matches!(&design.expression_node(*e).kind, piperine_language::pom::BodyExpressionKind::Call { .. }) && types.callee(*e).is_some())
        .collect();
    let argument = |call: piperine_language::pom::BodyExpressionId| match &design.expression_node(call).kind {
        piperine_language::pom::BodyExpressionKind::Call { arguments: args, .. } => args[0].value,
        _ => unreachable!("a call"),
    };
    let read_as_some: Vec<(String, bool)> = calls.iter().map(|c| (src[design.expression_node(argument(*c)).span.range()].to_string(), types.implicit_some(argument(*c)))).collect();
    let expected: Vec<(String, bool)> = [("x", true), ("o", false), ("None", false), ("Some(1.0)", false), ("5", true)].iter().map(|(t, s)| (t.to_string(), *s)).collect();
    assert_eq!(read_as_some, expected);
    assert_eq!(types.value_type(argument(calls[4])), Some(&CheckedType::UnsignedInteger(8)), "the literal takes the payload's type");

    // A value of another type is a mismatch naming the parameter's type.
    let (src, d) = CheckedSource::body_diagnostics(items, "let a = pick(true);");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "true");
    assert!(d[0].diagnostic.message.contains("Option<f64>"), "{}", d[0].diagnostic.message);
}

#[test]
fn match_is_typed_over_enums_bools_integers_and_options() {
    // DIG-03 AC 4: `match` over an enum, a `bool`, an integer and an `Option`, with path,
    // literal, `Some(p)`, `None`, or- and wildcard patterns, its arms of one type.
    let items = format!("{}\nconst TWO: u2 = 2;", SupervisorItems::source());
    let body = "let m = next_mode(Mode::Off, 0, None, false); let s = setpoint_next(Some(200), 100); \
                let b = match true { true => 1.0, false => 2.0 }; \
                let k: u2 = 1; let i = match k { 0 => 5, 1 | TWO => 6, _ => 7 }; \
                let o: Option<Fault> = None; let fo = match o { Some(Fault::Clear) => 1, Some(_) => 2, None => 3 }; \
                let g = match o { Some(x) => x, None => Fault::Clear }; \
                let w: u9 = 4; let h = match w { 0 => 9, _ => w };";
    let src = CheckedSource::source(&items, body);
    let design = CheckedSource::design_of(&src);
    let types = CheckedSource::checked(&design, &src);
    let (mode, fault) = (NamedDeclaration::declaration(&design, "Mode", true), NamedDeclaration::declaration(&design, "Fault", true));
    let got: Vec<CheckedType> = ["m", "s", "b", "i", "fo", "g", "h", "x"].iter().map(|n| types.local(NamedDeclaration::declaration(&design, n, false)).cloned().expect("typed")).collect();
    assert_eq!(got, [CheckedType::enumeration(mode), CheckedType::UnsignedInteger(8), CheckedType::F64, CheckedType::Integer(32), CheckedType::Integer(32), CheckedType::enumeration(fault), CheckedType::UnsignedInteger(9), CheckedType::enumeration(fault)]);

    // DIG-01 AC 2, the `match` arm position: a bare literal arm takes the type of the first arm
    // that is not one (`9` is a `u9`, written before `w`).
    let lit = (0..design.expression_count())
        .map(|i| piperine_language::pom::BodyExpressionId(i as u32))
        .find(|e| matches!(&design.expression_node(*e).kind, piperine_language::pom::BodyExpressionKind::Literal(_)) && &src[design.expression_node(*e).span.range()] == "9")
        .expect("the literal 9");
    assert_eq!(types.literal(lit), Some(&CheckedType::UnsignedInteger(9)));

    // §1 rule 14: a name that resolves to a constant is a path pattern and binds nothing; a name
    // that resolves to nothing binds, at any depth (§1.6.2).
    let src = CheckedSource::source("", "let k: u2 = 1; let i = match k { x => 1.0 };");
    CheckedSource::checked(&CheckedSource::design_of(&src), &src);

    // Arms of different types, and a pattern of another type, are mismatches.
    let (src, d) = CheckedSource::body_diagnostics("", "let b = match true { true => 1.0, false => false };");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "false");
    let (src, d) = CheckedSource::body_diagnostics(&SupervisorItems::source(), "let m = Mode::Off; let x = match m { Fault::Clear => 1.0, _ => 2.0 };");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "Fault::Clear");
}

#[test]
fn a_match_that_is_not_exhaustive_is_e0180() {
    // DIG-03 AC 5: a `match` that does not cover every value of its scrutinee is `E0180`.
    for body in [
        "let m = Mode::Off; let x = match m { Mode::Off => 1.0, Mode::SoftStart => 2.0, Mode::Regulate => 3.0 };",
        "let x = match true { true => 1.0 };",
        "let k: u9 = 1; let x = match k { 0 => 1.0, 1 => 2.0 };",
        "let o: Option<u8> = None; let x = match o { Some(1) => 1.0, None => 2.0 };",
        "let o: Option<u8> = None; let x = match o { Some(v) => 1.0 };",
        // a signed type: `-2` left out of an `i2`
        "let s: i2 = 0; let x = match s { -1 => 1.0, 0 => 2.0, 1 => 3.0 };",
    ] {
        let (src, d) = CheckedSource::body_diagnostics(&SupervisorItems::source(), body);
        assert_eq!(CheckedSource::codes(&d), ["E0184"], "{src}");
        assert!(CheckedSource::snippet(&src, &d[0]).starts_with("match "), "{src}: {}", CheckedSource::snippet(&src, &d[0]));
    }
    // Every value, and only then, passes: all four variants; every value of a `u2` by literals;
    // every value of an `i2` and of an `i3` by literals, the negative ones among them
    // (verification F6).
    let ok = CheckedSource::source(&SupervisorItems::source(), "let m = Mode::Off; let x = match m { Mode::Off => 1.0, Mode::SoftStart => 2.0, Mode::Regulate => 3.0, Mode::Hiccup => 4.0 }; \
                                         let k: u2 = 1; let y = match k { 0 => 1.0, 1 => 2.0, 2 | 3 => 3.0 }; \
                                         let s: i2 = 0; let z = match s { -2 => 1.0, -1 => 2.0, 0 | 1 => 3.0 }; \
                                         let t: i3 = 0; let u = match t { -4 | -3 => 1.0, -2 => 2.0, -1 | 0 => 3.0, 1 | 2 | 3 => 4.0 };");
    CheckedSource::checked(&CheckedSource::design_of(&ok), &ok);
}

#[test]
fn a_nested_pattern_inside_some_covers_its_payload() {
    // msl-digital T66 (DIG-03 AC 4 and 5): `Some(true)` and `Some(false)` together cover the
    // payload of an `Option<bool>` as `Some(_)` does, so with `None` the `match` is exhaustive;
    // a variant inside `Some` covers its enum the same way.
    let ok = CheckedSource::source(&SupervisorItems::source(), "let o: Option<bool> = None; let x = match o { Some(true) => 1.0, Some(false) => 0.0, None => 0.5 }; \
                                         let f: Option<Fault> = None; let y = match f { Some(Fault::Clear) => 1, Some(Fault::OverCurrent) | Some(Fault::OverVoltage) => 2, None => 3 };");
    CheckedSource::checked(&CheckedSource::design_of(&ok), &ok);
    // A payload left out is still a missing value: `E0184` at the `match` (§1.8.6).
    for body in [
        "let o: Option<bool> = None; let x = match o { Some(true) => 1.0, None => 0.5 };",
        "let f: Option<Fault> = None; let y = match f { Some(Fault::Clear) => 1, Some(Fault::OverCurrent) => 2, None => 3 };",
    ] {
        let (src, d) = CheckedSource::body_diagnostics(&SupervisorItems::source(), body);
        assert_eq!(CheckedSource::codes(&d), ["E0184"], "{src}");
        assert!(CheckedSource::snippet(&src, &d[0]).starts_with("match "), "{src}: {}", CheckedSource::snippet(&src, &d[0]));
    }
    // The stdlib `D2A` writes the nested `match` in a module-body `let`: its `None` is the
    // built-in variant, not a name bound by another arm, and the design checks with no
    // diagnostic.
    let src = "module Top() { signal d: Bit = false; signal a: Electrical; signal vdd: Electrical; let x = D2A(d, a, vdd); }";
    let design = CheckedSource::standard_design_of(src);
    CheckedSource::checked(&design, src);
}

#[test]
fn if_let_some_binds_the_payload() {
    // DIG-03 AC 6: `if let Some(x) = e` binds `x` to the payload in the first block; the
    // setpoint register's `if let` as `setpoint_next` writes it.
    let src = CheckedSource::source(&SupervisorItems::source(), "let s = setpoint_next(None, 100); let o: Option<f64> = Some(1.5); let y = if let Some(v) = o { v * 2.0 } else { 0.0 };");
    let design = CheckedSource::design_of(&src);
    let types = CheckedSource::checked(&design, &src);
    let got: Vec<CheckedType> = ["s", "y", "v", "d"].iter().map(|n| types.local(NamedDeclaration::declaration(&design, n, false)).cloned().expect("typed")).collect();
    assert_eq!(got, [CheckedType::UnsignedInteger(8), CheckedType::F64, CheckedType::F64, CheckedType::UnsignedInteger(8)]);

    // The value must be an `Option`; the pattern must be `Some(p)`.
    let (src, d) = CheckedSource::body_diagnostics("", "let x = 1.0; let y = if let Some(v) = x { v } else { 0.0 };");
    assert_eq!(CheckedSource::codes(&d)[0], "E0180", "{src}");
    // a `Some(v)` pattern over a value that is no option is the mismatch of the pattern, as for any variant (NAME-13)
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "Some(v)");
    // `if let` takes any refutable pattern (§1.8.2): `None` is one.
    let src = CheckedSource::source("", "let o: Option<f64> = None; let y = if let None = o { 1.0 } else { 0.0 };");
    CheckedSource::checked(&CheckedSource::design_of(&src), &src);
}

#[test]
fn every_option_and_bool_row_types_with_a_closure_or_value() {
    // CAT-03 (Appendix H.3 and H.4): the rows, each with its signature. A closure takes the
    // payload as its parameter and its body's type is the result's.
    // the second field of each row is the intrinsic row the call is, `None` for a method `std/option.msl` writes in MSL, whose
    // call is the method of the project it resolves to (re-pinned by T250, C148: `Option`'s methods are ordinary ones, and only
    // `unwrap` and `expect` are `extern "intrinsic"`); the fourth says whether the result is the optional of the type
    let rows: [(&str, Option<CalleeMethod>, CheckedType, bool); 12] = [
        ("o.unwrap()", Some(CalleeMethod::Unwrap), CheckedType::UnsignedInteger(8), false),
        ("o.expect(\"it is there\")", Some(CalleeMethod::Expect), CheckedType::UnsignedInteger(8), false),
        ("o.unwrap_or(4)", None, CheckedType::UnsignedInteger(8), false),
        ("o.unwrap_or_else(|| 4)", None, CheckedType::UnsignedInteger(8), false),
        ("o.map(|x| x + 1)", None, CheckedType::UnsignedInteger(8), true),
        ("o.map(|x| 2.5)", None, CheckedType::F64, true),
        ("o.and_then(|x| if x > 1 { Some(2.5) } else { None })", None, CheckedType::F64, true),
        ("o.or(p)", None, CheckedType::UnsignedInteger(8), true),
        ("o.is_some()", None, CheckedType::Bool, false),
        ("o.is_none()", None, CheckedType::Bool, false),
        ("c.then(|| 2.5)", Some(CalleeMethod::Then), CheckedType::F64, true),
        // An unsuffixed integer literal with no position to take a type from is an `i32`.
        ("c.then_some(7)", Some(CalleeMethod::ThenSome), CheckedType::Integer(32), true),
    ];
    let lets: String = rows.iter().enumerate().map(|(i, (call, ..))| format!("let r{i} = {call}; ")).collect();
    let src = CheckedSource::source("", &format!("let o: Option<u8> = Some(3); let p: Option<u8> = None; let c = 2.0 > 1.0; {lets}"));
    let design = CheckedSource::design_of(&src);
    let types = CheckedSource::checked(&design, &src);
    for (i, (call, method, ty, wrapped)) in rows.iter().enumerate() {
        let wanted = if *wrapped { CheckedSource::optional_in(&design, ty.clone()) } else { ty.clone() };
        assert_eq!(types.local(NamedDeclaration::declaration(&design, &format!("r{i}"), false)), Some(&wanted), "{call}");
        let at = (0..design.expression_count()).map(|e| BodyExpressionId(e as u32)).find(|e| matches!(design.expression_node(*e).kind, BodyExpressionKind::MethodCall { .. }) && src[design.expression_node(*e).span.range()] == **call).unwrap_or_else(|| panic!("{call}"));
        assert_eq!(types.method(at), *method, "{call}");
        if method.is_none() {
            // the call is of the method of `impl<T> Option<T>` named as the call names it
            let Some(piperine_language::types::Callee::Method(function)) = types.callee(at) else { panic!("{call}: {:?}", types.callee(at)) };
            let name = design.declaration_data(function).name.as_ref().map(|name| name.text.clone()).unwrap_or_default();
            assert!(call.starts_with(&format!("o.{name}(")), "{call} calls `{name}`");
        }
    }
    // The closure of `map` has the payload as its parameter: `x` is a `u8`, so `x + 2.5` is a
    // mismatch; the body of `and_then` must be an `Option`.
    let (src, d) = CheckedSource::body_diagnostics("", "let o: Option<u8> = Some(3); let r = o.map(|x| x + 2.5);");
    assert_eq!(CheckedSource::codes(&d), ["E0180"], "{src}");
    let (src, d) = CheckedSource::body_diagnostics("", "let o: Option<u8> = Some(3); let r = o.and_then(|x| x);");
    assert_eq!(CheckedSource::codes(&d), ["E0180"], "{src}");
    // A default that is not the payload's type is a mismatch.
    let (src, d) = CheckedSource::body_diagnostics("", "let o: Option<u8> = Some(3); let r = o.unwrap_or_else(|| 2.5);");
    assert_eq!(CheckedSource::codes(&d), ["E0180"], "{src}");
}

#[test]
fn expect_is_typed_from_its_declared_signature() {
    // §3 rule 10: `expect(self, msg: str)` is typed as the declaration writes it. A text that is no `str` is the ordinary
    // `E0180` mismatch on `msg`; a `str` that is not a literal (a `str` param) checks, and the elaborator reads its text
    // where it knows it.
    let (src, d) = CheckedSource::body_diagnostics("", "let r = Some(1.0).expect(3);");
    assert_eq!(CheckedSource::codes(&d), ["E0180"], "{src}");
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "3");
    assert!(d[0].diagnostic.message.contains("str"), "{}", d[0].diagnostic.message);
    let src = CheckedSource::source("fn h(o: Option<u8>, s: str) -> u8 { o.expect(s) }", "let r = h(Some(3), \"msg\");");
    assert_eq!(CheckedSource::codes(&CheckedSource::diagnostics(&src)), Vec::<String>::new(), "{src}");
}

#[test]
fn a_carrier_method_on_a_local_value_is_e0161_like_rise() {
    // Appendix H rule 1: a method no `impl` gives the type of a value is `E0161`, and `changed`, `prev`, `others` and
    // `inflow` are methods of what a receiver is declared as, not of a value's type (B.1), so on a local `f64` they are
    // as absent as `rise` (which is `std`'s) is.
    for method in ["changed()", "prev()", "others()", "inflow()", "rise()", "fall()"] {
        let (src, d) = CheckedSource::body_diagnostics("", &format!("let x = 1.0; let r = x.{method};"));
        assert_eq!(CheckedSource::codes(&d), ["E0161"], "x.{method}: {src}");
        assert!(d[0].diagnostic.message.contains(&format!("no method `{}`", method.trim_end_matches("()"))), "{}", d[0].diagnostic.message);
    }
}

#[test]
fn a_method_missing_from_bool_and_option_is_e0161() {
    // CAT-03 AC 9: the catalogues of `bool` and `Option` are complete; a miss names the method
    // and the receiver type.
    for (body, name, ty) in [
        ("let o: Option<u8> = Some(3); let r = o.flatten();", "flatten", "Option<u8>"),
        ("let o: Option<u8> = Some(3); let r = o.take();", "take", "Option<u8>"),
        // `not` is the function of `impl Not for bool` (§1.5.2, H.10): a method `bool` lacks is `toggle`
        ("let c = 1.0 > 0.0; let r = c.toggle();", "toggle", "`bool`"),
        ("let c = 1.0 > 0.0; let r = c.then_none();", "then_none", "`bool`"),
    ] {
        let (src, d) = CheckedSource::body_diagnostics("", body);
        assert_eq!(CheckedSource::codes(&d), ["E0161"], "{src}");
        let message = &d[0].diagnostic.message;
        assert!(message.contains(name) && message.contains(ty), "{message}");
        assert_eq!(CheckedSource::snippet(&src, &d[0]), name);
    }
}
