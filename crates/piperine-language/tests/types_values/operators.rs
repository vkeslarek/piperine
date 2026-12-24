//! The checker's side of the operator traits (Appendix H.10): `&`, `|`, `^`, `!`, `<<`, `>>`,
//! `==` and `!=` on a struct are the function of the one `impl` of their trait for the two operand types and take
//! its `Out`; no `impl` is `E0180`; two `impl`s for one type and one `Rhs` are `E0187`; arithmetic, ordering and
//! control refuse a four-state value (`E0180`). The operator mechanics use `Quad`, a four-state struct written in the test; the
//! refusals of control, `analog`, arithmetic and `derive` are asked of `Quad` and of the library's own `Logic<4>`.


use piperine_language::pom::{DeclarationKind, Reflect};
use piperine_language::types::{Callee, CheckedType, Types};
use piperine_language_fixtures::checked::CheckedSource;

/// A four-state value of four levels as two planes, with the operators of H.10 written as the library writes
/// them: `&` of two `Quad`, `&` of a `Quad` and a `u4`, `!`, `<<`, and `==` that gives a `Quad`.
const QUAD: &str = "
#[derive(Repr)] struct Quad { binary: u4, value: u4 }
impl BitAnd for Quad { fn bitand(self, r: Quad) -> Quad { Quad { binary: self.binary & r.binary, value: self.value & r.value } } }
impl BitAnd<u4, Quad> for Quad { fn bitand(self, r: u4) -> Quad { Quad { binary: self.binary, value: self.value & r } } }
impl BitOr for Quad { fn bitor(self, r: Quad) -> Quad { Quad { binary: self.binary | r.binary, value: self.value | r.value } } }
impl BitXor for Quad { fn bitxor(self, r: Quad) -> Quad { Quad { binary: self.binary & r.binary, value: self.value ^ r.value } } }
impl Not for Quad { fn not(self) -> Quad { Quad { binary: self.binary, value: !self.value } } }
impl Shl for Quad { fn shl(self, k: usize) -> Quad { Quad { binary: self.binary << k, value: self.value << k } } }
impl PartialEq<Quad, Quad> for Quad {
    fn eq(self, r: Quad) -> Quad { Quad { binary: self.binary & r.binary, value: !(self.value ^ r.value) } }
    fn ne(self, r: Quad) -> Quad { !self.eq(r) }
}
fn quad() -> Quad { Quad { binary: 15, value: 5 } }
";

/// A four-state value the checker's refusals are asked of: the test-local `Quad` (the operator mechanics, over an empty
/// standard library) and the library's own `Logic<4>` (over the embedded one), so a refusal holds for both.
struct Subject {
    /// The type as the author writes it, and as a diagnostic names it between backquotes.
    written: &'static str,
    /// The items a source with this value needs before `Top`.
    items: &'static str,
    /// An expression of the value, of four levels.
    value: &'static str,
    /// Whether the source is checked over the embedded standard library.
    library: bool,
}

impl Subject {
    /// The test-local four-state struct.
    const STAND_IN: Subject = Subject { written: "Quad", items: QUAD, value: "quad()", library: false };

    /// The four-state value of `std/logic.msl`.
    const LIBRARY: Subject = Subject { written: "Logic<4>", items: "", value: "Logic::from(5u4)", library: true };

    /// Both subjects.
    const BOTH: [Subject; 2] = [Subject::STAND_IN, Subject::LIBRARY];

    /// The source of `items` and the analog block `body` of `Top`, where `q` is the value.
    fn source(&self, items: &str, body: &str) -> String {
        CheckedSource::source(&format!("{}\n{items}", self.items), &format!("let q = {}; {body}", self.value))
    }

    /// The checker's answer to `items` and `body`, as `(code, message)`.
    fn outcome(&self, items: &str, body: &str) -> Vec<(String, String)> {
        let source = self.source(items, body);
        if self.library {
            Types::check(&CheckedSource::standard_design_of(&source), "Top").err().unwrap_or_default().iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect()
        } else {
            CheckedSource::outcome(&source)
        }
    }

    /// The source of `body` is refused with one diagnostic of `code` whose message holds every word of `words`.
    fn assert_refused(&self, items: &str, body: &str, code: &str, words: &[&str]) {
        Verdict::assert_one(&self.outcome(items, body), body, code, words);
    }

    /// The diagnostics of the whole-model check of the sources after the stand-in and `items`, as `(code, message)`.
    fn model_outcome(items: &str) -> Vec<(String, String)> {
        let design = CheckedSource::design_of(&format!("{QUAD}\n{items}"));
        Types::check_model(&design).err().unwrap_or_default().iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect()
    }

    /// The type of the `let` binding `name` of `body` over the stand-in, which must check clean.
    fn local_type(body: &str, name: &str) -> CheckedType {
        CheckedSource::local_type(&CheckedSource::source(QUAD, body), name)
    }

    /// The type, written as the author writes it, of the `let` binding `name` of `body` in a module checked over the library.
    fn library_local_type(body: &str, name: &str) -> String {
        let src = CheckedSource::source("", body);
        let design = CheckedSource::standard_design_of(&src);
        let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}\n{src}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>()));
        let binding = CheckedSource::declaration(&design, name, |kind| matches!(kind, DeclarationKind::Binding(_)));
        types.local(binding).unwrap_or_else(|| panic!("`{name}` has no type")).source_name(&design)
    }
}

/// Who runs an operator, as the checker records it for the lowering.
struct OperatorCallee;

impl OperatorCallee {
    /// The callee recorded for the operation written `operation` in `source`, which must check clean.
    fn of(source: &str, operation: &str) -> Option<Callee> {
        let design = CheckedSource::design_of(source);
        let types = CheckedSource::checked(&design, source);
        let found = CheckedSource::expressions_reading(&design, &types, source, operation);
        types.callee(*found.first().unwrap_or_else(|| panic!("no operation `{operation}` in {source}")))
    }
}

/// What a checker's answer is held to.
struct Verdict;

impl Verdict {
    /// `found` holds one diagnostic of `code` whose message holds every word of `words`.
    fn assert_one(found: &[(String, String)], what: &str, code: &str, words: &[&str]) {
        assert_eq!(found.len(), 1, "one diagnostic for `{what}`, got {found:?}");
        assert_eq!(found[0].0, code, "`{what}`: {found:?}");
        for word in words {
            assert!(found[0].1.contains(word), "`{what}`: `{}` does not name `{word}`", found[0].1);
        }
    }
}

#[test]
fn an_operator_on_a_struct_is_its_impl_function_and_takes_its_out() {
    // H.10 rule 1: `&`, `|`, `^`, `!`, `<<` give the `Quad` the `impl` returns; `==` and `!=` give the `Out` the `impl`
    // names, a `Quad` here, not a `bool`
    let body = "let q = quad(); let a = q & q; let b = q | q; let c = q ^ q; let d = !q; let e = q << 1; let f = q == q; let g = q != q;";
    let wanted = Subject::local_type(body, "q");
    assert!(matches!(wanted, CheckedType::Struct(_)), "`quad()` is a struct: {wanted:?}");
    for name in ["a", "b", "c", "d", "e", "f", "g"] {
        assert_eq!(Subject::local_type(body, name), wanted, "`{name}` is the `Out` of its `impl`, a `Quad`");
    }
}

#[test]
fn the_right_operand_picks_the_impl() {
    // H.10 rule 1: two `impl BitAnd` for `Quad` differ by `Rhs`; `q & q` and `q & 3` each take the one whose `Rhs` they have
    CheckedSource::assert_clean(&CheckedSource::source(QUAD, "let q = quad(); let a = q & q; let b = q & 3_u4;"));
}

#[test]
fn float_remainder_checks() {
    // SM-16, §1.5.22: `%` of two `f64` is typed `f64` and is no refusal, between literals, locals and calls alike
    let body = "let a = 7.5 % 2.0; let x: f64 = 9.0; let b = x % a; let c = (x + 1.0) % (a - 0.5);";
    for name in ["a", "b", "c"] {
        assert_eq!(CheckedSource::local_types("", body, &[name]), [CheckedType::F64], "`{name}` is an `f64`");
    }
    // and in every width, an operand a literal or a typed local: the result has the operands' type
    for (width, ty) in [("f16", CheckedType::F16), ("f32", CheckedType::F32), ("f64", CheckedType::F64), ("f128", CheckedType::F128)] {
        let body = format!("let x: {width} = 9.5; let y: {width} = 2.0; let a = x % y; let b = x % 2.0; let c = 7.5 % y;");
        for name in ["a", "b", "c"] {
            assert_eq!(CheckedSource::local_types("", &body, &[name]), [ty.clone()], "`{name}` is an `{width}`");
        }
    }
    CheckedSource::assert_clean(&CheckedSource::source("fn rest(a: f64, b: f64) -> f64 { a % b }", "let r = rest(7.5, 2.0);"));
    // an `f64` against an integer, or a float of another width, is a mismatch, `E0180`, and no refusal by name
    let (_, found) = CheckedSource::body_diagnostics("", "let x: f64 = 1.0; let m = x % 2_u4;");
    assert_eq!(CheckedSource::codes(&found), ["E0180"]);
    let (_, found) = CheckedSource::body_diagnostics("", "let x: f32 = 1.0; let y: f64 = 2.0; let m = x % y;");
    assert_eq!(CheckedSource::codes(&found), ["E0180"]);
    let (_, found) = CheckedSource::body_diagnostics("", "let m = true % false;");
    // re-pinned from two: the operator takes no `bool`, which is one mistake however many operands show it (§1.5)
    assert_eq!(CheckedSource::codes(&found), ["E0180"]);
}

#[test]
fn an_operator_no_operand_of_which_it_takes_is_one_e0180() {
    // §1.5: the operator takes no operand of the type, one mistake; the operation has no type, so the place it stands in adds none
    for (items, body, at) in [
        // re-pinned (T559): the missing `impl` is the operator's, so the operation is where it is said and not its first operand
        ("", "let s = \"a\" + \"b\";", "\"a\" + \"b\""),
        ("", "let s: bool = \"a\" + \"b\";", "\"a\" + \"b\""),
        ("fn turned(a: f64) -> f64 { !a }", "let x = turned(1.0);", "!a"),
        ("fn turned(a: str) -> str { -a }", "let x = turned(\"b\");", "-a"),
    ] {
        let (src, found) = CheckedSource::body_diagnostics(items, body);
        assert_eq!(CheckedSource::codes(&found), ["E0180"], "{items} {body}: {found:?}");
        assert_eq!(CheckedSource::snippet(&src, &found[0]), at, "{items} {body}");
    }
    // an operation of `f64`s where an integer or another float is wanted is of the wrong type once, however long it is, and the
    // operand that is of a third type is another mistake
    let values = "let a: f64 = 1.0; let b: f64 = 2.0; let k = 3u8;";
    for (body, at) in [
        ("let x: u8 = a + b;", vec!["a"]),
        ("let x: u8 = (a + b) * a - 2.0;", vec!["a"]),
        ("let x: f32 = a * b;", vec!["a"]),
        ("let x: u8 = a + 1;", vec!["a"]),
        ("let x: u8 = k + b;", vec!["b"]),
        ("let x: u8 = a + true;", vec!["a", "true"]),
    ] {
        let (src, found) = CheckedSource::body_diagnostics("", &format!("{values} {body}"));
        assert_eq!(found.iter().map(|found| CheckedSource::snippet(&src, found)).collect::<Vec<_>>(), at, "{body}: {found:?}");
        assert!(CheckedSource::codes(&found).iter().all(|code| code == "E0180" || code == "E0210"), "{body}: {found:?}");
    }
    // two mistakes are still two: the second operand has its own
    let (_, found) = CheckedSource::body_diagnostics("", "let s = \"a\" + (1.0 + true);");
    assert_eq!(CheckedSource::codes(&found), ["E0180", "E0180"], "{found:?}");
}

#[test]
fn every_operator_is_the_call_of_its_impl() {
    // T559, H.10 rule 1: the `impl`s of the left operand's type say who runs an operator, whatever kind of type it is: an `impl` with a
    // body is recorded as the call, a bound as the call through it, and what the engine runs (an intrinsic `impl`, a derive) has none
    let written = "struct Mass { grams: f64 }\nfn mass() -> Mass { Mass { grams: 1.0 } }\n\
                   impl Add for Mass { fn add(self, r: Mass) -> Mass { Mass { grams: self.grams + r.grams } } }\n\
                   impl Neg for Mass { fn neg(self) -> Mass { Mass { grams: 0.0 - self.grams } } }\n\
                   impl PartialEq for Mass { fn eq(self, r: Mass) -> bool { self.grams == r.grams } fn ne(self, r: Mass) -> bool { self.grams != r.grams } }\n\
                   enum Gate { Open, Shut }\nimpl Not for Gate { fn not(self) -> Gate { Gate::Shut } }\n";
    for (body, operation) in [
        ("let m = mass(); let n = m + m;", "m + m"),
        ("let m = mass(); let n = -m;", "-m"),
        ("let m = mass(); let n = m == m;", "m == m"),
        ("let g = Gate::Open; let h = !g;", "!g"),
    ] {
        let callee = OperatorCallee::of(&CheckedSource::source(written, body), operation);
        assert!(matches!(callee, Some(Callee::Method(_))), "`{operation}` is the call of a written `impl`: {callee:?}");
    }
    for (function, operation) in [("fn f<T: Add>(a: T, b: T) -> T { a + b }", "a + b"), ("fn f<T: PartialEq>(a: T, b: T) -> bool { a == b }", "a == b"), ("fn f<T: PartialOrd>(a: T, b: T) -> bool { a < b }", "a < b")] {
        let callee = OperatorCallee::of(&CheckedSource::source(function, "let x = f(1u8, 2u8);"), operation);
        assert!(matches!(callee, Some(Callee::Bound { .. })), "`{operation}` is the call through the bound: {callee:?}");
    }
    let derived = "#[derive(PartialEq, PartialOrd)] struct Point { x: u8 }\nfn point() -> Point { Point { x: 1 } }";
    for (body, operation) in [
        ("let a = 1.5; let x = a + a;", "a + a"),
        ("let a = 3u8; let x = a & a;", "a & a"),
        ("let a = 3u8; let x = a << 1;", "a << 1"),
        ("let a = 3u8; let x = -a;", "-a"),
        ("let a = true; let x = !a;", "!a"),
        ("let a = \"a\"; let x = a < a;", "a < a"),
        ("let a = Some(1u8); let x = a == a;", "a == a"),
        ("let a = (1u8, true); let x = a == a;", "a == a"),
        ("let a = [1u8, 2u8]; let x = a < a;", "a < a"),
        ("let a = point(); let x = a < a;", "a < a"),
    ] {
        assert_eq!(OperatorCallee::of(&CheckedSource::source(derived, body), operation), None, "`{operation}` of `{body}` is run by the engine");
    }
}

#[test]
fn an_operator_no_impl_gives_is_one_e0180_at_the_operation() {
    // T559, H.10 rule 1: one diagnostic, at the operation, that names the type and the trait it lacks, for every kind of type and every
    // operator, and where a number is wanted of it as well
    let items = "enum Mode { Low, High }\nstruct Plain { a: u4 }\nfn sq(x: f64) -> f64 { x * x }";
    for (operation, found, lacks) in [
        ("true + false", "`bool`", "`Add`"),
        ("\"a\" - \"b\"", "`str`", "`Sub`"),
        ("(1u8, 2u8) * (1u8, 2u8)", "`(u8, u8)`", "`Mul`"),
        ("[1u8, 2u8] + [1u8, 2u8]", "`[u8; 2]`", "`Add`"),
        ("Some(1u8) + Some(2u8)", "`Option<u8>`", "`Add`"),
        ("Mode::Low + Mode::High", "`Mode`", "`Add`"),
        ("-true", "`bool`", "`Neg`"),
        ("-(1u8, 2u8)", "`(u8, u8)`", "`Neg`"),
        ("!\"a\"", "`str`", "`Not`"),
        ("1.0f64 & 2.0f64", "`f64`", "`BitAnd`"),
        ("1.0f32 | 2.0f32", "`f32`", "`BitOr`"),
        ("1.0f64 << 2", "`f64`", "`Shl`"),
        ("(1u8, 2u8) >> 1", "`(u8, u8)`", "`Shr`"),
        ("true < false", "`bool`", "`PartialOrd`"),
        ("Mode::Low < Mode::High", "`Mode`", "`PartialOrd`"),
        ("(1u8, true) < (1u8, true)", "`(u8, bool)`", "`PartialOrd`"),
        ("Mode::Low == Mode::High", "`Mode`", "`PartialEq`"),
        ("Plain { a: 1 } != Plain { a: 1 }", "`Plain`", "`PartialEq`"),
        ("sq == sq", "`fn(f64) -> f64`", "`PartialEq`"),
        ("1u8 && true", "`u8`", "`LogicalAnd`"),
        ("(1u8, 2u8) || true", "`(u8, u8)`", "`LogicalOr`"),
    ] {
        for body in [format!("let x = {operation};"), format!("let x: u8 = {operation};")] {
            let (src, given) = CheckedSource::body_diagnostics(items, &body);
            assert_eq!(CheckedSource::codes(&given), ["E0180"], "{body}: {given:?}");
            assert_eq!(CheckedSource::snippet(&src, &given[0]), operation, "{body}");
            let message = &given[0].diagnostic.message;
            assert!(message.contains(&format!("{found} has no {lacks}")), "{body}: {message}");
        }
    }
    // the operator has an `impl` and the right operand is of another type: that operand is the mistake
    for (operation, at) in [("1u8 + 2u16", "2u16"), ("1u8 & true", "true"), ("\"a\" < 1u8", "1u8"), ("1u8 << 1.0", "1.0")] {
        let (src, given) = CheckedSource::body_diagnostics("", &format!("let x = {operation};"));
        assert_eq!(CheckedSource::codes(&given), ["E0180"], "{operation}: {given:?}");
        assert_eq!(CheckedSource::snippet(&src, &given[0]), at, "{operation}");
    }
}

#[test]
fn an_operator_without_an_impl_is_e0180() {
    // H.10 rule 1: `Quad` has no `Shr`, no `BitAnd<bool>`: the operator is `E0180` naming the type and the trait
    Subject::STAND_IN.assert_refused("", "let a = q >> 1;", "E0180", &["`Quad`", "Shr"]);
    Subject::STAND_IN.assert_refused("", "let a = q & true;", "E0180", &["BitAnd", "`Quad`", "`bool`"]);
    Subject::STAND_IN.assert_refused("struct Plain { a: u4 }", "let p = Plain { a: 1_u4 }; let b = p & p;", "E0180", &["`Plain`", "BitAnd"]);
}

#[test]
fn two_impls_for_one_type_and_one_right_operand_are_e0187() {
    // H.10 rule 2: a second `impl BitAnd for Quad` with the same `Rhs` is `E0187`
    Verdict::assert_one(&Subject::model_outcome("impl BitAnd for Quad { fn bitand(self, r: Quad) -> Quad { r } }"), "a second `impl BitAnd for Quad`", "E0187", &["BitAnd", "Quad"]);
}

#[test]
fn control_refuses_a_logic_and_an_option() {
    // EU-03 AC 1 (§3.3.5, C8): a four-state value, the test-local one and the library's `Logic<4>` alike, or an `Option`
    // as a condition, a guard or a short-circuit operand is `E0180` naming the type and `bool`
    for subject in Subject::BOTH {
        let named = format!("`{}`", subject.written);
        subject.assert_refused("", "if q { }", "E0180", &[&named, "`bool`"]);
        subject.assert_refused("", "while q { break; }", "E0180", &[&named, "`bool`"]);
        // re-pinned by T181: `&&` on a struct is the call of its `LogicalAnd`, so the `E0180` names the missing trait
        subject.assert_refused("", "let a = q && true;", "E0180", &[&named, "LogicalAnd"]);
        subject.assert_refused("", "let a = true || q;", "E0180", &[&named, "`bool`"]);
    }
    Subject::STAND_IN.assert_refused("", "let o: Option<u4> = None; if o { }", "E0180", &["`Option<u4>`", "`bool`"]);
    // `Option` is an ordinary enum (T188): `&&` on it is the call of its `LogicalAnd`, so the `E0180` names the missing trait
    Subject::STAND_IN.assert_refused("", "let o: Option<u4> = None; let a = o && true;", "E0180", &["`Option<u4>`", "LogicalAnd"]);
}

#[test]
fn analog_refuses_a_bare_logic() {
    // EU-03 AC 3 (§3.3.6, C10): a four-state value, the test-local one and the library's alike, where `analog` needs an
    // `f64` or a `bool` is `E0180`
    for subject in Subject::BOTH {
        let named = format!("`{}`", subject.written);
        subject.assert_refused("", "let a: f64 = q;", "E0180", &[&named, "`f64`"]);
        subject.assert_refused("", "let a: bool = q;", "E0180", &[&named, "`bool`"]);
        subject.assert_refused("fn volts(x: f64) -> f64 { x }", "let a = volts(q);", "E0180", &[&named, "`f64`"]);
    }
}

#[test]
fn arithmetic_and_ordering_refuse_a_logic() {
    // EU-08 AC 7 (H.10 rule 5, C33): `+`, `-`, `*`, `/` and `<`, `<=`, `>`, `>=` have no trait; a four-state value, the
    // test-local one and the library's alike, is `E0180` under each
    for subject in Subject::BOTH {
        for operator in ["+", "-", "*", "/", "<", "<=", ">", ">="] {
            let found = subject.outcome("", &format!("let a = q {operator} q;"));
            assert!(!found.is_empty(), "`q {operator} q` on `{}` is refused", subject.written);
            for (code, message) in &found {
                assert_eq!(code, "E0180", "`q {operator} q` on `{}`: {found:?}", subject.written);
                // re-pinned by T177 (NAME-07 AC 3): an arithmetic operator on a struct is the call of its trait, so the `E0180` names
                // the missing `Add`, `Sub`, `Mul` or `Div` where it named the `f64` the operator took before
                let needs = match operator {
                    "+" => "Add",
                    "-" => "Sub",
                    "*" => "Mul",
                    "/" => "Div",
                    _ => "PartialOrd",
                };
                assert!(message.contains(subject.written) && message.contains(needs), "`q {operator} q`: `{message}` names the type and what the operator needs ({needs})");
            }
        }
    }
}

#[test]
fn deriving_partial_eq_over_a_logic_is_e0187() {
    // EU-09 AC 4 (§22.1.2 rule 5, C37): the derived `==` returns a `bool` and a field whose `==` returns a four-state
    // value, the test-local one or the library's `Logic<4>`, gives none: `E0187` naming the field and its type
    for subject in Subject::BOTH {
        let items = format!("#[derive(PartialEq)] struct Pair {{ first: {}, second: u4 }}", subject.written);
        let named = format!("`{}`", subject.written);
        subject.assert_refused(&items, "let p = Pair { first: q, second: 1_u4 };", "E0187", &["first", &named, "PartialEq"]);
    }
}

#[test]
fn logic_is_compiled_from_the_library_source() {
    // EU-07 AC 1 (C23, §22.1.1): `Logic<N>` is a struct of `std/logic.msl` and no table of the language names it; the
    // operators of H.10 and `From` are its `impl`s, so `Logic::from(5u4) & ..` is a `Logic<4>`, `==` is a `Logic<1>`
    // (`Out`), and `to_bits()` is an `Option<UInt<4>>`
    let design = piperine_language::pom::Design::builder().source("top.msl", "module Top() { }").build();
    assert!(piperine_language::pom::LanguageItem::all().all(|item| item.primitive_type().is_none() || !item.path().contains("Logic")), "no primitive of the language is Logic");
    let logic = design.std_crate().find("logic::Logic").expect("std declares logic::Logic");
    assert!(logic.file().name().ends_with("logic.msl"), "declared in {}", logic.file().name());
    let body = "let a = Logic::from(5u4); let b = a & a; let c = a == a; let d = a.to_bits(); let e = !a; let f = a & 3u4; let g = 3u4 | a;";
    assert_eq!(Subject::library_local_type(body, "a"), "Logic<4>");
    for name in ["b", "e", "f", "g"] {
        assert_eq!(Subject::library_local_type(body, name), "Logic<4>", "`{name}` is the `Out` of its `impl`");
    }
    assert_eq!(Subject::library_local_type(body, "c"), "Logic<1>", "`==` gives a `Logic`, not a `bool` (H.10)");
    assert_eq!(Subject::library_local_type(body, "d"), "Option<u4>");
}

#[test]
fn an_integer_literal_on_the_left_takes_the_width_the_right_operand_gives() {
    // §1.4.9 and H.10 rule 1: `3 & l` is the call `BitAnd::bitand(3, l)` of `impl<const N: usize> BitAnd<Logic<N>, Logic<N>> for UInt<N>`,
    // whose `N` the `Logic<4>` gives, so the literal is a `u4`, written in place or bound by a `let`; the path form is the same call
    for operation in ["3 & l", "3 | l", "3 ^ l", "(3) & l", "BitAnd::bitand(3, l)"] {
        assert_eq!(Subject::library_local_type(&format!("let l = Logic::from(5u4); let k = {operation};"), "k"), "Logic<4>", "{operation}");
    }
    assert_eq!(Subject::library_local_type("let l = Logic::from(5u4); let a = 3; let k = a & l;", "a"), "u4");
    let generic = "fn low<const N: usize>(l: Logic<N>) -> Logic<N> { 1 & l }";
    assert_eq!(Subject::LIBRARY.outcome(generic, "let k = low(q);"), [], "the width is the caller's own `N`");
}

#[test]
fn an_integer_literal_on_the_left_that_does_not_fit_the_width_is_refused_at_the_literal() {
    // §1.4.9: the one `impl` that takes `Logic<4>` makes the literal a `u4`, which does not hold 16: one `E0909`, naming the literal
    for body in ["let k = 16 & q;", "let k = 16 | q;", "let a = 16; let k = a & q;"] {
        Subject::LIBRARY.assert_refused("", body, "E0909", &["`16`", "`u4`"]);
    }
    // an `Int<_>` has no `impl` for a `Logic`
    Subject::LIBRARY.assert_refused("", "let k = 3i4 & q;", "E0180", &[]);
}

/// The products of an integer and a `Gain` that a project writes for the integer types `types`.
struct GainProducts;

impl GainProducts {
    /// `Gain` and an `impl Mul<Gain, _>` for each of `types`, whose result is that type.
    fn items(types: &[&str]) -> String {
        let impls: String = types.iter().map(|ty| format!("impl Mul<Gain, {ty}> for {ty} {{ fn mul(self, r: Gain) -> {ty} {{ self }} }}\n")).collect();
        format!("struct Gain {{ level: u8 }}\n{impls}")
    }

    /// The type of `value * g`, `g` a `Gain`, over the `impl`s for `types`, which must check clean.
    fn product(types: &[&str], value: &str) -> CheckedType {
        CheckedSource::local_type(&CheckedSource::source(&Self::items(types), &format!("let g = Gain {{ level: 2u8 }}; let k = {value} * g;")), "k")
    }

    /// The checker's answer to `value * g` over the `impl`s for `types`, as `(code, message)`.
    fn outcome(types: &[&str], value: &str) -> Vec<(String, String)> {
        CheckedSource::outcome(&CheckedSource::source(&Self::items(types), &format!("let g = Gain {{ level: 2u8 }}; let k = {value} * g;")))
    }
}

#[test]
fn an_integer_literal_on_the_left_is_weighed_by_the_impls_that_take_the_right_operand() {
    // §1.4.9: the one `impl` that takes both operands gives the literal its type; of two, the one whose type holds the value, then the one
    // that takes the default `i32`; two left are `E0181`, and a value the one `impl` does not hold is `E0909` at the literal
    assert_eq!(GainProducts::product(&["u8"], "3"), CheckedType::UnsignedInteger(8));
    assert_eq!(GainProducts::product(&["u8", "u16"], "300"), CheckedType::UnsignedInteger(16));
    assert_eq!(GainProducts::product(&["u8", "i32"], "3"), CheckedType::Integer(32));
    Verdict::assert_one(&GainProducts::outcome(&["u8", "u16"], "3"), "two impls", "E0181", &["`*`", "integer type"]);
    Verdict::assert_one(&GainProducts::outcome(&["u8"], "300"), "a value `u8` does not hold", "E0909", &["`300`", "`u8`"]);
}

#[test]
fn an_associated_call_that_gives_no_const_argument_is_e0181_naming_its_function() {
    // §3.8.7: `Logic::default()` has nothing that gives the `N` of its `impl` when it is an operand of `==` with a
    // `Logic<1>`; the `E0181` names the function and writes the turbofish that would give it, never an empty name
    let found = Subject::LIBRARY.outcome("", "let a = Logic::default() == Logic::from(true);");
    Verdict::assert_one(&found, "Logic::default()", "E0181", &["`N`", "`Logic::default`", "Logic::<..>::default"]);
}

/// An `Option` compared with a bare `None` and made by `Option::<u8>::default()`, each read from a reaction so that it is reached.
struct OptionComparisons;

impl OptionComparisons {
    /// The codes the checker gives a function `f` with the body `body` called from a reaction, over the `Slots` struct.
    fn codes(body: &str) -> Vec<String> {
        let src = format!(
            "#[derive(PartialEq, Default)]\nstruct Slots {{ a: Option<u8> }}\nfn f() -> bool {{ {body} }}\nmodule Rows(in clk: Bit) {{}}\n\
             digital for Rows {{ on clk.rise() {{ let x = f(); }} }}\nmodule Top() {{ signal c: Bit = false; let r = Rows(c); }}\n"
        );
        piperine_language_fixtures::checked::CheckedSource::standard_outcome(&src).into_iter().map(|(code, message)| format!("{code} {message}")).collect()
    }
}

#[test]
fn an_option_is_compared_with_a_bare_none_and_defaulted_by_its_type_arguments() {
    for body in [
        "let a: Option<u8> = None; a == None",
        "let a: Option<u8> = None; Some(3u8) != a",
        "Option::<u8>::default() == None",
        "Slots::default().a == None",
        "Slots::default() == Slots { a: None }",
        "Slots::default().a.unwrap_or(7) == 7",
    ] {
        assert_eq!(OptionComparisons::codes(body), Vec::<String>::new(), "{body}");
    }
}

/// A value type with every arithmetic operator trait of H.10 written the way a model writes them.
const ARITHMETIC: &str = "
#[derive(Repr)] struct Amount { value: f64 }
impl PartialEq for Amount { fn eq(self, r: Amount) -> bool { self.value == r.value } fn ne(self, r: Amount) -> bool { self.value != r.value } }
fn amount(value: f64) -> Amount { Amount { value: value } }
impl Add for Amount { fn add(self, r: Amount) -> Amount { Amount { value: self.value + r.value } } }
impl Sub for Amount { fn sub(self, r: Amount) -> Amount { Amount { value: self.value - r.value } } }
impl Mul<f64, Amount> for Amount { fn mul(self, r: f64) -> Amount { Amount { value: self.value * r } } }
impl Div<f64, Amount> for Amount { fn div(self, r: f64) -> Amount { Amount { value: self.value / r } } }
impl Rem<f64, Amount> for Amount { fn rem(self, r: f64) -> Amount { Amount { value: self.value % r } } }
impl Neg for Amount { fn neg(self) -> Amount { Amount { value: 0.0 - self.value } } }
impl PartialOrd for Amount {
    fn lt(self, r: Amount) -> bool { self.value < r.value }
    fn le(self, r: Amount) -> bool { self.value <= r.value }
    fn gt(self, r: Amount) -> bool { self.value > r.value }
    fn ge(self, r: Amount) -> bool { self.value >= r.value }
}
";

#[test]
fn name07_ac1_declare_add_sub_mul_div_rem_neg() {
    // NAME-07 AC 1 (T177): `+`, `-`, `*`, `/`, `%` and `-a` on a struct are the function of the one `impl` of `Add`, `Sub`,
    // `Mul`, `Div`, `Rem` and `Neg` for the operand types and give its `Out`; `<`, `<=`, `>`, `>=` are the `PartialOrd` functions
    let body = "let a = amount(1.0); let b = amount(2.0); let sum = a + b; let difference = a - b; let scaled = a * 2.0; let quotient = a / 2.0; let remainder = a % 2.0; let negated = -a; let below = a < b; let at_most = a <= b; let above = a > b; let at_least = a >= b;";
    let source = CheckedSource::source(ARITHMETIC, body);
    CheckedSource::assert_clean(&source);
    let wanted = CheckedSource::local_type(&source, "a");
    assert!(matches!(wanted, CheckedType::Struct(_)), "`amount(1.0)` is a struct: {wanted:?}");
    for name in ["sum", "difference", "scaled", "quotient", "remainder", "negated"] {
        assert_eq!(CheckedSource::local_type(&source, name), wanted, "`{name}` is the `Out` of its `impl`, an `Amount`");
    }
    for name in ["below", "at_most", "above", "at_least"] {
        assert_eq!(CheckedSource::local_type(&source, name), CheckedType::Bool, "`{name}` is the `bool` of `PartialOrd`");
    }
    // a type parameter takes the operator from its bound: the call of the bound's function, the one `a.add(b)` makes
    let generic = "fn add_twice<T: Add>(a: T, b: T) -> T { a + b }\nfn negate_it<T: Neg>(a: T) -> T { -a }\nfn is_below<T: PartialOrd>(a: T, b: T) -> bool { a < b }\n";
    CheckedSource::assert_clean(&CheckedSource::source(&format!("{ARITHMETIC}{generic}"), "let sum = add_twice(amount(1.0), amount(2.0)); let negated = negate_it(amount(1.0));"));
}

#[test]
fn name07_ac3_operator_applied_operands_no_impl_report_e0180() {
    let model = |items: &str| Types::check_model(&CheckedSource::design_of(&CheckedSource::source(items, "let x = 1.0;"))).err().unwrap_or_default().iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect::<Vec<_>>();
    // NAME-07 AC 3 (T177, H.10 rule 1): no `impl` for the operands is `E0180` naming the trait, and in a generic body the
    // missing bound; a right operand no `impl` takes is `E0180` naming it
    let plain = "struct Plain { a: u4 }\nfn plain() -> Plain { Plain { a: 1_u4 } }\n";
    for (operator, body, trait_name) in [("+", "plain() + plain()", "Add"), ("-", "plain() - plain()", "Sub"), ("*", "plain() * plain()", "Mul"), ("/", "plain() / plain()", "Div"), ("%", "plain() % plain()", "Rem"), ("-a", "-plain()", "Neg")] {
        let found = CheckedSource::outcome(&CheckedSource::source(plain, &format!("let x = {body};")));
        Verdict::assert_one(&found, operator, "E0180", &["`Plain`", trait_name]);
    }
    let found = CheckedSource::outcome(&CheckedSource::source(ARITHMETIC, "let x = amount(1.0) * true;"));
    Verdict::assert_one(&found, "an `Amount` times a `bool`", "E0180", &["`bool`"]);
    // re-pinned (T559): an ordering with no `PartialOrd` is refused as every other operator is, once and by the trait it lacks
    let found = CheckedSource::outcome(&CheckedSource::source(plain, "let x = plain() < plain();"));
    Verdict::assert_one(&found, "an order on a struct with no `PartialOrd`", "E0180", &["`Plain`", "PartialOrd"]);
    // a type parameter without the bound: the message names the bound to write
    let unbounded = "fn twice<T>(a: T, b: T) -> T { a + b }\n";
    let found = model(unbounded);
    Verdict::assert_one(&found, "`a + b` on an unbounded `T`", "E0180", &["`T`", "add `T: Add`"]);
    // a bound of another trait is no bound of `Add`
    let other = "fn twice<T: Neg>(a: T, b: T) -> T { a + b }\n";
    let found = model(other);
    Verdict::assert_one(&found, "`a + b` on a `T: Neg`", "E0180", &["`T`", "add `T: Add`"]);
}

#[test]
fn name07_ac8_two_impls_one_operator_differ_only_out() {
    // NAME-07 AC 8 (T177): two `impl`s of one operator trait for one type and one `Rhs` that differ only in `Out` are one
    // operator with two results: H.10 rule 2 and §3.7.6 hold that at most one `impl` exists for a `Rhs`, so the pair is `E0187`
    // at the second, where a program could never say which result `a * b` has (the spec's own rule decides the pair, see the
    // decision log); the operator is typed through the first and is never given the second silently
    let items = "struct Money { value: f64 }\nfn money() -> Money { Money { value: 1.0 } }\nimpl Mul<f64, Money> for Money { fn mul(self, r: f64) -> Money { self } }\nimpl Mul<f64, f64> for Money { fn mul(self, r: f64) -> f64 { 7.0 } }\n";
    let found = CheckedSource::outcome(&CheckedSource::source(items, "let x = 1.0;"));
    Verdict::assert_one(&found, "two `impl Mul<f64, _> for Money`", "E0187", &["Mul", "Money"]);
    // a use of the pair is never typed through the first: it is `E0181` beside the `E0187`
    let used = CheckedSource::outcome(&CheckedSource::source(items, "let x = money() * 2.0;"));
    assert!(used.iter().any(|(code, _)| code == "E0181"), "`money() * 2.0` with two impls taking it is E0181: {used:?}");
    // two `impl`s that differ in `Rhs` are two operators: each right operand picks its own
    let by_rhs = "struct Money { value: f64 }\nfn money() -> Money { Money { value: 1.0 } }\nimpl Mul<f64, Money> for Money { fn mul(self, r: f64) -> Money { self } }\nimpl Mul<Money, f64> for Money { fn mul(self, r: Money) -> f64 { 7.0 } }\n";
    let source = CheckedSource::source(by_rhs, "let scaled = money() * 2.0; let dot = money() * money();");
    assert!(matches!(CheckedSource::local_type(&source, "scaled"), CheckedType::Struct(_)));
    assert_eq!(CheckedSource::local_type(&source, "dot"), CheckedType::F64);
}

#[test]
fn edge13_user_nature_implements_add_b_written_two() {
    // edge case 13 (NAME-07, D-10): `a + b` on two carriers of a nature that implements `Add` is `Add::add(a, b)`: the nature's
    // `impl` first, so it types as `a.add(b)` does and not as the two values added
    let nature = "nature Mine;\nimpl Potential<Voltage> for Mine {}\nimpl Add<Mine, f64> for Mine { fn add(self, r: Mine) -> f64 { 100.0 } }\n";
    let module = |sum: &str| format!("{nature}module Top() {{ signal a: Mine; signal b: Mine; signal c: Electrical; }}\nanalog for Top {{ v(a) +> 1.0; v(b) +> 2.0; v(c) +> {sum}; }}\n");
    assert_eq!(CheckedSource::standard_findings(&module("a.add(b)")), []);
    assert_eq!(CheckedSource::standard_findings(&module("a + b")), []);
    // the nature's `Out` is an `f64`, so a `Mine` is no result of the sum
    let found = CheckedSource::standard_findings(&module("a + b").replace("v(c) +> a + b", "v(c) +> (a + b) + a"));
    assert!(found.iter().any(|(code, _)| code == "E0180"), "an `f64` plus a node of `Mine` has no `Add`: {found:?}");
}

#[test]
fn name07_ac6_applied_two_bool_two_option_bool_values() {
    // NAME-07 AC 6 (T178, H.8 rule 3): `<`, `<=`, `>`, `>=` on two `bool` or two `Option<bool>` is `E0180` naming `PartialOrd`: `bool`
    // has no order, and an `Option<bool>` is ordered only when its payload is
    for operator in ["<", "<=", ">", ">="] {
        let found = CheckedSource::outcome(&CheckedSource::source("", &format!("let a = true {operator} false;")));
        Verdict::assert_one(&found, operator, "E0180", &["`bool`", "PartialOrd"]);
        let items = format!("fn order(a: bool?, b: bool?) -> bool {{ a {operator} b }}");
        let found = Types::check_model(&CheckedSource::design_of(&CheckedSource::source(&items, "let a = 1.0;"))).err().unwrap_or_default().iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect::<Vec<_>>();
        assert!(!found.is_empty() && found.iter().all(|(code, message)| code == "E0180" && message.contains("PartialOrd")), "`Option<bool> {operator}`: {found:?}");
    }
    // `str` is ordered and gives a `bool`; an `Option<u8>` is ordered as its payload is
    let source = CheckedSource::source("fn named(a: str, b: str) -> bool { a < b }\nfn counted(a: u8?, b: u8?) -> bool { a < b }", "let first = \"a\" < \"b\";");
    assert_eq!(CheckedSource::local_type(&source, "first"), CheckedType::Bool);
}

#[test]
fn a_long_chain_of_operators_types_each_operand_once() {
    // a sum of numbers is the built-in operator: the left operand of each `+` is typed once, whichever side the chain nests on, so
    // a chain of a hundred and twenty operands is typed in time linear in its length (typing an operand twice doubles per level)
    let left = vec!["x"; 120].join(" + ");
    let right = format!("{}{}", "x + (".repeat(119), format!("x{}", ")".repeat(119)));
    for sum in [left, right] {
        let items = format!("fn total(x: f64) -> f64 {{ {sum} }}\n");
        CheckedSource::assert_clean(&CheckedSource::source(&items, "let t = total(1.0);"));
    }
}
