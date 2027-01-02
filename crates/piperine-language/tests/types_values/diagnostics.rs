//! The code a form the specification forbids is refused with (§0.3): the spec's own, never `P0001`.

use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::pom::PomSource;

#[test]
fn diag02_ac2_form_spec_forbids_written_report_spec_s() {
    // DIAG-02 AC 2 (the six forms of CD-81 and those of CD-83): each is one diagnostic with the code of its rule
    for (src, code) in [
        ("module Top() { p: u8 = u8::NOPE; }", "E0161"),
        ("module Top() { } analog for Top { let a = 1.0; let y = a & a; }", "E0180"),
        ("module Top() { } analog for Top { let a = 1.0; let y = a << 2; }", "E0180"),
        ("module Top() { } analog for Top { let b = [0u8; 4]; b[1..3] = [1, 2]; }", "E0183"),
        ("fn f(x: UInt<{0 - 1}>) -> f64 { 1.0 } module Top() { } analog for Top { let y = f(0); }", "E0103"),
        ("fn f(x: UInt<true>) -> f64 { 1.0 } module Top() { } analog for Top { let y = f(0); }", "E0103"),
        ("module Top() { } analog for Top { let a = [1u8, 2u8, 3u8]; let y = match a { [x, .., z, ..] => x, _ => 0 }; }", "E0184"),
        ("module Top() { } analog for Top { let y = gnd.inflow(); }", "E0243"),
        // `R` is placed: a module nothing places is not checked
        ("module R(a: Electrical = 0.0) { } module Top() { signal n: Electrical; let r = R(n); }", "E0311"),
    ] {
        let found = CheckedSource::standard_findings(src);
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), [code], "{src}: {found:?}");
    }
    // a bundle as the value type of a nature is refused with the code of a bundle used as a value
    let design = PomSource::with_core("nature B2;\nimpl Discrete<bool> for B2 {}\nstruct Inner { out a: B2 }\nnature N2;\nimpl Discrete<Inner> for N2 {}\nmodule Top(in p: N2) { }\n");
    let codes = PomSource::codes(&design);
    assert!(codes.iter().any(|code| code == "E0264") && codes.iter().all(|code| code != "P0001"), "{codes:?}");
}

#[test]
fn diag02_ac3_call_names_something_no_function_module_struct() {
    // DIAG-02 AC 3 (§1.5, L83): a call of a declaration that is no function, module, struct, variant or local is `E0180`
    // where it names a value or a type that is no function, `E0161` where it names a namespace or a trait
    for (src, code, name) in [
        ("enum E { A, B } module Top() { } analog for Top { let y = E(1.0); }", "E0180", "`E`"),
        ("mod m { } module Top() { } analog for Top { let y = m(1.0); }", "E0161", "`m`"),
        ("trait Tr { fn f(self) -> f64; } module Top() { } analog for Top { let y = Tr(1.0); }", "E0161", "`Tr`"),
    ] {
        let found = CheckedSource::standard_findings(src);
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), [code], "{src}: {found:?}");
        assert!(found[0].1.contains(name), "{src}: {found:?}");
    }
}

#[test]
fn diag02_ac4_trait_used_type_report_e0189() {
    // DIAG-02 AC 4 (§3.7.10): a trait named where a type stands is `E0189`, a parameter, a result and a field alike
    for src in [
        "trait Tr { fn f(self) -> f64; } fn g(x: Tr) -> f64 { 1.0 } module Top() { } analog for Top { let y = g(1.0); }",
        "trait Tr { fn f(self) -> f64; } fn g() -> Tr { 1.0 } module Top() { } analog for Top { let y = g(); }",
        "trait Tr { fn f(self) -> f64; } struct S { a: Tr } module Top() { } analog for Top { let s = S { a: 1.0 }; }",
    ] {
        let found = CheckedSource::standard_findings(src);
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0189"], "{src}: {found:?}");
        assert!(found[0].1.contains("`Tr`"), "{src}: {found:?}");
    }
}

#[test]
fn diag04_ac2_method_does_not_exist_receiver_str_tuple() {
    // DIAG-04 AC 2 (CD-93): the catalogue of methods is closed (Appendix H rule 1), so a method missing on a `str`, a tuple,
    // `()` or a function pointer is `E0161`
    for body in ["let a = \"abc\".len();", "let a = (1, 2).len();", "let a = ().abs();", "let f = h; let a = f.call(1.0);"] {
        let src = format!("fn h(x: f64) -> f64 {{ x }} module Top() {{ }} analog for Top {{ {body} }}");
        let found = CheckedSource::standard_findings(&src);
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0161"], "{body}: {found:?}");
    }
}

/// The help lines of the diagnostics of a source over the embedded standard library.
struct Helps;

impl Helps {
    /// Those of its parse and resolution, else those of the check of `Top`.
    fn of(src: &str) -> Vec<String> {
        let design = piperine_language::pom::Design::builder().source("top.msl", src).build();
        let mut found = design.diagnostics().to_vec();
        if found.is_empty() {
            found = piperine_language::types::Types::check(&design, "Top").err().unwrap_or_default();
        }
        found.into_iter().map(|found| found.diagnostic.help.unwrap_or_default()).collect()
    }
}

#[test]
fn a_refusal_says_the_closed_set_or_how_it_is_written() {
    const R: &str = "module R(p: Electrical, n: Electrical) { r: f64 = 1.0; }\n";
    for (src, help) in [
        ("module Top() { let r = R(gnd, gnd) { ohms: 1.0 }; }", "its params are `r`"),
        ("module Top() { let r = R(gnd); }", "its ports are `p`, `n`"),
        ("struct Pt { x: f64, y: f64 }\nmodule Top() { p: Pt = Pt { x: 1.0, y: 2.0 }; q: f64 = p.z; }", "its fields are `x`, `y`"),
        ("module Top() { let r = R(gnd, 0); }", "ground is written `gnd`, not `0`"),
        ("module Top() { let r = R(gnd, gnd) { r: 1 }; }", "a literal of `f64` is written with a point or an SI suffix and no quotes: `1.0`, `1k`, `1e-9`"),
        ("module Top() { let r = R(gnd, gnd) { r: 1kohm }; }", "a number takes one SI suffix of T G M k m u n p f a"),
        ("module Top() { R(gnd, gnd) { r: 1.0 }; }", "an instance is placed with a name, `let x1 = Device(..);`"),
    ] {
        let helps = Helps::of(&format!("{R}{src}\n"));
        assert!(helps.iter().any(|found| found.starts_with(help)), "{src}: {helps:?}");
    }
}
