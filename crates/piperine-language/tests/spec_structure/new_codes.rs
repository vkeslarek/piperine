//! Scope: each code `spec-closure` adds is raised from a source (CODE-01 AC 2), and the feature leaves no code of the specification
//! that it owns and does not raise.

use std::path::Path;

use piperine_language::types::Types;
use piperine_language_fixtures::elaboration::SourceElaboration;

/// A code and a source that raises it.
struct NewCode {
    /// The code.
    code: &'static str,
    /// A design whose top is `Top`.
    source: &'static str,
}

impl NewCode {
    /// The new codes the front end raises, each with a source.
    const RAISED: [NewCode; 8] = [
        NewCode { code: "E0106", source: "fn grow<const N: usize>() -> usize { grow::<{ N + 1 }>() }\nmodule Top() { } analog for Top { let n = grow::<1>(); }" },
        NewCode {
            code: "E0164",
            source: "struct S { a: f64 }\ntrait First { fn f(self) -> u8; }\ntrait Second { fn f(self) -> f64; }\n\
                     impl First for S { fn f(self) -> u8 { 1 } }\nimpl Second for S { fn f(self) -> f64 { self.a } }\n\
                     module Top() { } analog for Top { let s = S { a: 2.0 }; let a = s.f(); }",
        },
        NewCode { code: "E0189", source: "trait Tr { fn f(self) -> f64; } fn g(x: Tr) -> f64 { 1.0 } module Top() { } analog for Top { let y = g(1.0); }" },
        NewCode { code: "E0231", source: "module Top() { signal code: Bit<u8> = 200 where code <= 168; }" },
        NewCode {
            code: "E0459",
            source: "fn sq(y: f64) -> f64 { y * y }\nfn cube(y: f64) -> f64 { y * y * y }\nmodule M(a: Electrical, o: Electrical) { }\n\
                     analog for M { let f = if v(a, gnd) > 0.0 { sq } else { cube }; v(o, gnd) +> ddx(f(v(a, gnd)), v(a, gnd)); }\n\
                     module Top() { signal a: Electrical; signal o: Electrical; let m = M(a, o); }",
        },
        NewCode { code: "E0607", source: "module Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { emit(\"a-b\", x: 1.0); } }" },
        NewCode { code: "W0101", source: "module Top() { } analog for Top { let n: u8 = 7; let same = n as u8; }" },
        NewCode { code: "W0301", source: "module Child(in gate: Bit = false) { }\nmodule Top(in s: Bit = true) { let c = Child(s); }" },
    ];

    /// The one new code a run raises, and the test that raises it from a source: this crate runs nothing.
    const RAISED_BY_A_RUN: (&'static str, &'static str) = ("W0501", "crates/piperine-parity/tests/source_values/fixes.rs");

    /// The codes the check and the elaboration of the source give, its warnings among them.
    fn found(&self) -> Vec<String> {
        let design = SourceElaboration::design(self.source);
        match Types::check(&design, "Top") {
            Err(diagnostics) => SourceElaboration::codes(&diagnostics),
            Ok(types) if !types.warnings().is_empty() => SourceElaboration::codes(types.warnings()),
            Ok(_) => SourceElaboration::run(self.source, "Top").map_or_else(|diagnostics| SourceElaboration::codes(&diagnostics), |_| Vec::new()),
        }
    }
}

#[test]
fn code01_ac2_raise_new_code_source_test_e0106_e0164() {
    for new in &NewCode::RAISED {
        let found = new.found();
        assert!(found.iter().any(|code| code == new.code), "{}: {found:?}\n{}", new.code, new.source);
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (code, test) = NewCode::RAISED_BY_A_RUN;
    let text = std::fs::read_to_string(root.join(test)).unwrap_or_else(|error| panic!("{test}: {error}"));
    assert!(text.contains(&format!("Warning {{ code: \"{code}\"")), "{test} no longer asserts the warning {code}");
    // no code of the specification is left to this feature
    let owners = std::fs::read_to_string(root.join("crates/piperine-language/tests/support/code_owners.tsv")).unwrap_or_else(|error| panic!("{error}"));
    let left: Vec<&str> = owners.lines().filter(|line| line.split('\t').nth(1) == Some("spec-closure")).collect();
    assert!(left.is_empty(), "codes `spec-closure` owns and nothing raises: {left:?}");
}
