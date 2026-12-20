//! The stage of every expression (Part I §3, P4): the one ordered list `const` < `param` < `analysis` < `discrete` < `solve`
//! < `continuous` < `linearized`, the inference that gives each typed expression the latest stage of its parts and of what
//! it names or calls, and the chain from an expression to what sets its stage. Each task of the stage appends its own tests.

use piperine_language::pom::{Design, StandardLibrary};
use piperine_language::types::{Stage, StageLink, Types};
use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::pom::PomSource;

/// A source checked over the embedded standard library, some of whose intrinsic items are written with `#[stage(S)]`.
struct StagedSource;

impl StagedSource {
    /// The design of `src` over the embedded library, with `attribute` written in front of the first line of `core.msl`
    /// that holds `line`, unless that item already writes a `#[stage(..)]`.
    fn design(marks: &[(&str, &str)], src: &str) -> Design {
        let mut builder = Design::builder();
        for path in StandardLibrary::paths() {
            let text = StandardLibrary::file(path).expect("an embedded file").to_string();
            let text = if path == "std/core.msl" { marks.iter().fold(text, |text, (line, attribute)| StagedSource::mark(&text, line, attribute)) } else { text };
            builder = builder.std_source(path.trim_start_matches("std/"), text);
        }
        let design = builder.source("top.msl", src).build();
        assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
        design
    }

    /// `text` with `attribute` in front of the line that holds `line`, unless the line before it already writes a stage.
    fn mark(text: &str, line: &str, attribute: &str) -> String {
        let at = text.find(line).unwrap_or_else(|| panic!("core.msl holds no `{line}`"));
        let start = text[..at].rfind('\n').map_or(0, |newline| newline + 1);
        let before = text[..start.saturating_sub(1)].rsplit('\n').next().unwrap_or("");
        if before.trim_start().starts_with("#[stage(") { text.to_string() } else { format!("{}{attribute} {}", &text[..start], &text[start..]) }
    }

    /// The chain of `expr` as names: each declaration read through, then `name at `text`` for the leaf.
    fn chain_names(design: &Design, types: &Types, src: &str, expr: piperine_language::pom::BodyExpressionId) -> Vec<String> {
        let name = |declaration: piperine_language::pom::DeclarationId| design.declaration_data(declaration).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        types
            .stage_chain(expr)
            .iter()
            .map(|link| match link {
                StageLink::Through(declaration) => name(*declaration),
                StageLink::Leaf { expression, declaration } => format!("{} at `{}`", name(*declaration), &src[design.expression_node(*expression).span.range()]),
            })
            .collect()
    }

    /// The stage of the one reached expression of `src` that reads as `text`.
    fn stage_of(design: &Design, types: &Types, src: &str, text: &str) -> Option<Stage> {
        let found = CheckedSource::expressions_reading(design, types, src, text);
        assert_eq!(found.len(), 1, "one expression `{text}`");
        types.stage(found[0])
    }
}

#[test]
fn stage01_ac1_give_expression_stage_list_const_param_analysis() {
    // STAGE-01 AC 1: every expression has a stage on the one list, and a compound expression the latest stage of its parts.
    // `temperature()` and `ddt` are marked here as `std` will declare them (T209); `last_accepted` and `ac_stim` already are.
    let marks = [("pub extern \"intrinsic\" fn temperature(", "#[stage(analysis)]"), ("pub extern \"intrinsic\" module ddt(", "#[stage(continuous)]")];
    let src = "const K: f64 = 2.0;\n\
        fn scaled(x: f64) -> f64 { x * K }\n\
        fn warm(x: f64) -> f64 { let kelvin = temperature().unwrap_or(300.0); x * kelvin }\n\
        module Top(a: Electrical) { p: f64 = 1.0; }\n\
        analog for Top {\n\
        let c = 1.0 + K;\n\
        let q = scaled(p) + c;\n\
        let t = warm(1.0);\n\
        let s = last_accepted(v(a, gnd)).unwrap_or(0.0);\n\
        let d = ddt(q, None);\n\
        let l = ac_stim(1.0, None) * q;\n\
        v(a, gnd) +> c + t + s + d + l;\n\
        }\n";
    let design = StagedSource::design(&marks, src);
    let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}", CheckedSource::messages(&found)));
    let stage = |text: &str| StagedSource::stage_of(&design, &types, src, text);
    // leaves: a literal and a `const` are `const`, a param `param`
    assert_eq!(stage("1.0 + K"), Some(Stage::Const));
    assert_eq!(stage("scaled(p)"), Some(Stage::Param), "a function of `const` body takes the stage of its argument");
    assert_eq!(stage("scaled(p) + c"), Some(Stage::Param), "the latest of `param` and `const`");
    assert_eq!(stage("warm(1.0)"), Some(Stage::Analysis), "a function whose body reads `temperature()`");
    assert_eq!(stage("last_accepted(v(a, gnd)).unwrap_or(0.0)"), Some(Stage::Solve));
    assert_eq!(stage("ddt(q, None)"), Some(Stage::Continuous), "the declared stage, whatever its argument");
    assert_eq!(stage("ac_stim(1.0, None) * q"), Some(Stage::Linearized), "the latest of `linearized` and `param`");
    // the sum of all of them has the latest stage of its parts
    assert_eq!(stage("c + t + s + d + l"), Some(Stage::Linearized));
    assert_eq!(stage("c + t"), Some(Stage::Analysis));
    // the list is ordered, and the latest of two stages is the later one
    assert!(Stage::Const < Stage::Param && Stage::Param < Stage::Analysis && Stage::Analysis < Stage::Discrete);
    assert!(Stage::Discrete < Stage::Solve && Stage::Solve < Stage::Continuous && Stage::Continuous < Stage::Linearized);
    assert_eq!(Stage::Param.latest(Stage::Analysis), Stage::Analysis);
    assert_eq!(Stage::Solve.latest(Stage::Discrete), Stage::Solve);
}

#[test]
fn the_stage_chain_names_each_value_read_through() {
    // P4.3: the chain from an expression to what sets its stage, for the message of a position: `t` is read through the
    // `let t`, the function `warm` and its `let kelvin`, down to the call of `temperature()`
    let marks = [("pub extern \"intrinsic\" fn temperature(", "#[stage(analysis)]")];
    let src = "fn warm(x: f64) -> f64 { let kelvin = temperature().unwrap_or(300.0); x * kelvin }\n\
        module Top(a: Electrical) { p: f64 = 1.0; }\n\
        analog for Top { let t = warm(1.0); let u = t + p; v(a, gnd) +> u; }\n";
    let design = StagedSource::design(&marks, src);
    let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}", CheckedSource::messages(&found)));
    let found = CheckedSource::expressions_reading(&design, &types, src, "t + p");
    assert_eq!(StagedSource::chain_names(&design, &types, src, found[0]), ["t", "warm", "kelvin", "temperature at `temperature()`"]);
    // a `param` read is its own leaf: the chain is the param alone
    let found = CheckedSource::expressions_reading(&design, &types, src, "p");
    assert_eq!(StagedSource::chain_names(&design, &types, src, found[0]), ["p at `p`"]);
    // a `const` expression has no chain
    let found = CheckedSource::expressions_reading(&design, &types, src, "1.0");
    assert_eq!(types.stage(found[0]), Some(Stage::Const));
    assert_eq!(types.stage_chain(found[0]), []);
}
