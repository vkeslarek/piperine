//! The stage of every expression (Part I §3, P4): the one ordered list `const` < `param` < `analysis` < `discrete` < `solve`
//! < `continuous` < `linearized`, the inference that gives each typed expression the latest stage of its parts and of what
//! it names or calls, and the chain from an expression to what sets its stage. Each task of the stage appends its own tests.

use piperine_language::pom::{Design, StandardLibrary};
use piperine_language::types::{PlacementClass, Stage, StageContract, StageLink, Types, POSITIONS};
use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::pom::PomSource;
use piperine_language_fixtures::spec_tables::SpecTables;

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

    /// The design of `src` over the embedded library whose `core.msl` reads `to` where it reads `from`.
    fn design_edited(from: &str, to: &str, src: &str) -> Design {
        let mut builder = Design::builder();
        for path in StandardLibrary::paths() {
            let text = StandardLibrary::file(path).expect("an embedded file").to_string();
            let text = if path == "std/core.msl" { assert!(text.contains(from), "core.msl holds no `{from}`"); text.replacen(from, to, 1) } else { text };
            builder = builder.std_source(path.trim_start_matches("std/"), text);
        }
        let design = builder.source("top.msl", src).build();
        assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
        design
    }

    /// The declaration of the one function, module or trait method `name` of `std`.
    fn std_item(design: &Design, name: &str) -> piperine_language::pom::DeclarationId {
        let found: Vec<_> = (0..design.declaration_count())
            .map(|index| piperine_language::pom::DeclarationId(index as u32))
            .filter(|declaration| design.is_declared_in_std(*declaration) && design.declaration_data(*declaration).name.as_ref().is_some_and(|written| written.text == name))
            .filter(|declaration| matches!(design.declaration_data(*declaration).kind, piperine_language::pom::DeclarationKind::Fn(_) | piperine_language::pom::DeclarationKind::Module(_)))
            .collect();
        assert!(!found.is_empty(), "std declares no `{name}`");
        // a method of the same name (`LogicArray::at`) is not the item a bare name reads
        let is_method = |declaration: &piperine_language::pom::DeclarationId| design.declaration_data(*declaration).parent.is_some_and(|owner| matches!(design.declaration_data(owner).kind, piperine_language::pom::DeclarationKind::Impl(_)));
        found.iter().copied().find(|declaration| !is_method(declaration)).unwrap_or(found[0])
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

    /// The chain of the effect of `expr` as names: each function read through, then `name at `text`` for the call of `emit`.
    fn emit_chain_names(design: &Design, types: &Types, src: &str, expr: piperine_language::pom::BodyExpressionId) -> Vec<String> {
        let name = |declaration: piperine_language::pom::DeclarationId| design.declaration_data(declaration).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        types
            .emit_chain(expr)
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
    // every stage comes from `std`'s declarations (T209): nothing is marked here
    let marks: [(&str, &str); 0] = [];
    let src = "const K: f64 = 2.0;\n\
        fn scaled(x: f64) -> f64 { x * K }\n\
        fn warm(x: f64) -> f64 { let kelvin = temperature().unwrap_or(300.0); x * kelvin }\n\
        module Top(a: Electrical) { p: f64 = 1.0; }\n\
        analog for Top {\n\
        let c = 1.0 + K;\n\
        let q = scaled(p) + c;\n\
        let t = warm(1.0);\n\
        let s = last_accepted(a, gnd).unwrap_or(0.0);\n\
        let d = ddt(a, gnd);\n\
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
    assert_eq!(stage("last_accepted(a, gnd).unwrap_or(0.0)"), Some(Stage::Solve));
    assert_eq!(stage("ddt(a, gnd)"), Some(Stage::Continuous), "the declared stage");
    assert_eq!(stage("ac_stim(1.0, None) * q"), Some(Stage::Linearized), "the latest of `linearized` and `param`");
    // the sum of all of them has the latest stage of its parts
    assert_eq!(stage("c + t + s + d + l"), Some(Stage::Linearized));
    assert_eq!(stage("c + t"), Some(Stage::Analysis));
    // the list is ordered, and the latest of two stages is the later one
    assert!(Stage::Const < Stage::Param && Stage::Param < Stage::Analysis && Stage::Analysis < Stage::Discrete);
    assert!(Stage::Discrete < Stage::Solve && Stage::Solve < Stage::Continuous && Stage::Continuous < Stage::Linearized);
    assert_eq!(Stage::Param.latest(Stage::Analysis), Stage::Analysis);
    assert_eq!(Stage::Solve.latest(Stage::Discrete), Stage::Solve);
    // a function named as a value is a function value, as a closure is: it carries the stage its call would have, given to a
    // function that calls it or bound by a `let` and called (the 5a verification, B1: it was `const`)
    let src = "fn apply<F: Fn() -> f64>(f: F) -> f64 { f() }\nmodule Top(a: Electrical) { }\n\
        analog for Top { let x = apply(now); let y = apply(|| now()); let g = now; let z = g(); v(a, gnd) +> x + y + z; }\n";
    let design = StagedSource::design(&marks, src);
    let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}", CheckedSource::messages(&found)));
    let stage = |text: &str| StagedSource::stage_of(&design, &types, src, text);
    assert_eq!(stage("apply(now)"), Some(Stage::Solve), "a function value given to a call");
    assert_eq!(stage("apply(|| now())"), Some(Stage::Solve), "the closure that calls it, the same");
    assert_eq!(stage("g()"), Some(Stage::Solve), "a function value bound by a `let` and called");
    // a call of an item that declares its result stage has the later of that stage and of each input with no `#[stage]`
    // limit, the receiver of a method included (B2 of the 5a verification: the index read the solve and was dropped); an
    // input with a limit is judged against it and not folded: `last_accepted(..)` stays `solve` (above)
    let src = "module Top(in lines: [Bit; 4]) { }\ndigital for Top { on settle() { let k = (now() > 1.0) as u8; let c = lines[k].changed(); let d = lines[0].changed(); } }\n";
    let design = StagedSource::design(&marks, src);
    let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}", CheckedSource::messages(&found)));
    let stage = |text: &str| StagedSource::stage_of(&design, &types, src, text);
    assert_eq!(stage("lines[k].changed()"), Some(Stage::Solve), "the receiver is an input");
    assert_eq!(stage("lines[0].changed()"), Some(Stage::Discrete), "the declared stage where the receiver is earlier");
}

#[test]
fn the_stage_chain_names_each_value_read_through() {
    // P4.3: the chain from an expression to what sets its stage, for the message of a position: `t` is read through the
    // `let t`, the function `warm` and its `let kelvin`, down to the call of `temperature()`
    let marks: [(&str, &str); 0] = [];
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

/// The sources of the classification of `std`'s own intrinsics (the intrinsics of std, one by one).
struct IntrinsicStages;

impl IntrinsicStages {
    /// The nature of the sources below: a potential and a flow.
    const HEAD: &'static str = "nature E; impl Potential<Voltage> for E { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; } impl Flow<Current> for E { const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }\n\
        nature Total; impl Discrete<f64> for Total {}\n\
        impl Resolve<f64> for Total { fn resolve<const N: usize>(d: [f64; N]) -> f64 { d.iter().sum() } }\n";

    /// Each expression of the source below with the stage the declarations of `std` give it.
    const EXPECTED: [(&'static str, Stage); 25] = [
        ("temperature()", Stage::Analysis),
        ("simparam(\"k\")", Stage::Analysis),
        ("analysis(Analysis::Dc)", Stage::Analysis),
        ("multiplicity()", Stage::Analysis),
        ("s.prev()", Stage::Discrete),
        ("s.changed()", Stage::Discrete),
        ("settle()", Stage::Discrete),
        ("now()", Stage::Solve),
        ("freq()", Stage::Solve),
        ("gmin()", Stage::Solve),
        ("source_scale()", Stage::Solve),
        ("is_static()", Stage::Solve),
        ("last_accepted(a, b).unwrap_or(0.0)", Stage::Solve),
        ("v(a, b)", Stage::Continuous),
        ("i(a, b)", Stage::Continuous),
        ("a.inflow()", Stage::Continuous),
        ("ddt(a, b)", Stage::Continuous),
        ("delay(a, 1m, None, b: b)", Stage::Continuous),
        ("limit(a, |new, old| new, None, b: b)", Stage::Continuous),
        ("noise(1e-18, None)", Stage::Continuous),
        ("convolve(a, |lag| lag, 1.0, |f| (f, f), None, None, b: b)", Stage::Continuous),
        ("ddx(p, v(a, b))", Stage::Linearized),
        ("ac_stim(1.0, None)", Stage::Linearized),
        ("s.others()", Stage::Discrete),
        ("s", Stage::Discrete),
    ];

    /// The module under test: the analog reads in its `analog` block, the discrete ones in its `digital` block.
    fn source() -> String {
        format!(
            "{}module Top(a: E, b: E, s: Total) {{ p: f64 = 1.0; }}\n\
             analog for Top {{ let t = temperature(); let k = simparam(\"k\"); let d = analysis(Analysis::Dc); let m = multiplicity(); \
             let n = now(); let f = freq(); let g = gmin(); let c = source_scale(); let q = is_static(); \
             let l = last_accepted(a, b).unwrap_or(0.0); let r = v(a, b); let u = i(a, b); let w = a.inflow(); \
             let x = ddt(a, b); let y = delay(a, 1m, None, b: b); let z = limit(a, |new, old| new, None, b: b); let o = noise(1e-18, None); \
             let h = convolve(a, |lag| lag, 1.0, |f| (f, f), None, None, b: b); let e = ddx(p, v(a, b)); let j = ac_stim(1.0, None); bound_step(1n); }}\n\
             digital for Top {{ on settle() {{ let x = s.prev(); let c = s.changed(); let o = s.others(); let a = s; }} }}",
            Self::HEAD
        )
    }
}

#[test]
fn stage01_ac2_classify_temperature_simparam_analysis_multiplicity_analysis_read() {
    // the stage of each intrinsic is the `#[stage]` of its declaration in `std`, with nothing marked here.
    let src = IntrinsicStages::source();
    let marks: [(&str, &str); 0] = [];
    let design = StagedSource::design(&marks, &src);
    let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}", CheckedSource::messages(&found)));
    for (text, expected) in IntrinsicStages::EXPECTED {
        let found = CheckedSource::expressions_reading(&design, &types, &src, text);
        assert!(!found.is_empty(), "no expression reads `{text}`");
        assert!(found.iter().all(|expr| types.stage(*expr) == Some(expected)), "`{text}` is of stage {expected:?}, not {:?}", found.iter().map(|expr| types.stage(*expr)).collect::<Vec<_>>());
    }
}

#[test]
fn stage04_ac1_read_stage_intrinsic_s_result_latest_stage() {
    // the stage of a result and the limit of each parameter are what `#[stage]` writes on the declaration, read by the contract
    let src = IntrinsicStages::source();
    let marks: [(&str, &str); 0] = [];
    let design = StagedSource::design(&marks, &src);
    let contract = |name: &str| StageContract::of(&design, StagedSource::std_item(&design, name));
    assert_eq!(contract("ddt").result(), Some(Stage::Continuous));
    assert_eq!(contract("now").result(), Some(Stage::Solve));
    assert_eq!(contract("ddx").result(), Some(Stage::Linearized));
    // a parameter's `#[stage]` is its limit and never the stage of the result
    let convolve = StagedSource::std_item(&design, "convolve");
    let steady = design.declaration_data(convolve).children.iter().copied().find(|child| design.declaration_data(*child).name.as_ref().is_some_and(|name| name.text == "steady")).expect("convolve takes `steady`");
    assert_eq!(contract("convolve").limit(steady), Some(Stage::Analysis));
    assert_eq!(contract("convolve").result(), Some(Stage::Continuous));
    let cross = StagedSource::std_item(&design, "cross");
    let limits: Vec<Option<Stage>> = design.declaration_data(cross).children.iter().map(|child| contract("cross").limit(*child)).collect();
    assert!(limits.contains(&Some(Stage::Param)), "`ttol` and `etol` are limited to `param`: {limits:?}");
    assert_eq!(contract("cross").result(), Some(Stage::Continuous), "`cross` reads the solve (§13 rule 22)");
    let at = StagedSource::std_item(&design, "at");
    let limits: Vec<Option<Stage>> = design.declaration_data(at).children.iter().map(|child| contract("at").limit(*child)).collect();
    assert_eq!(limits, [Some(Stage::Discrete)], "the time of an `at` is discrete");
    assert_eq!(contract("at").result(), None, "a limit on a parameter does not stage the result");
}

#[test]
fn stage04_ac2_stage_left_out_intrinsic_item_result_have() {
    // `at` writes no stage on the item: its result has the latest stage of its arguments
    let src = "nature E; impl Potential<Voltage> for E { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; }\n\
        module Top(a: E) { p: f64 = 1.0; let e = at(p); let f = at(1.0); }\n";
    let marks: [(&str, &str); 0] = [];
    let design = StagedSource::design(&marks, src);
    let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}", CheckedSource::messages(&found)));
    assert_eq!(StagedSource::stage_of(&design, &types, src, "at(p)"), Some(Stage::Param));
    assert_eq!(StagedSource::stage_of(&design, &types, src, "at(1.0)"), Some(Stage::Const));
}

#[test]
fn stage04_ac3_not_derive_any_rule_namespace_std_core() {
    // `now` is declared in `std::core::solve`; written `#[stage(param)]` it is a `param` and places as a constant, so the
    // namespace carries no rule
    let src = "module Top() { }\nanalog for Top { let n = now(); }\n";
    let from = "#[stage(solve)]\n    pub extern \"intrinsic\" fn now()";
    let to = "#[stage(param)]\n    pub extern \"intrinsic\" fn now()";
    let design = StagedSource::design_edited(from, to, src);
    let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}", CheckedSource::messages(&found)));
    assert_eq!(StagedSource::stage_of(&design, &types, src, "now()"), Some(Stage::Param));
    assert_eq!(StageContract::of(&design, StagedSource::std_item(&design, "now")).placement(), PlacementClass::Constant);
    // the same declaration at `solve` reads the solve, in the same namespace
    let design = StagedSource::design(&[], src);
    assert_eq!(StageContract::of(&design, StagedSource::std_item(&design, "now")).placement(), PlacementClass::Solve);
    // a module whose result reads the solve is a `Structure` one, whatever its namespace; `ddt` is a function, so it reads as a probe does
    assert_eq!(StageContract::of(&design, StagedSource::std_item(&design, "noise")).placement(), PlacementClass::Structure);
    assert_eq!(StageContract::of(&design, StagedSource::std_item(&design, "ddt")).placement(), PlacementClass::Solve);
    assert_eq!(StageContract::of(&design, StagedSource::std_item(&design, "bound_step")).placement(), PlacementClass::Analog);
}


#[test]
fn stage02_ac1_track_one_effect_through_calls_expression_emits() {
    // STAGE-02 AC 1: an expression emits when it calls `emit`, directly or through a function, a method or a closure.
    let src = "fn note(x: f64) -> f64 { emit(\"t\", v: x); x }\n\
        fn through(x: f64) -> f64 { note(x) }\n\
        fn quiet(x: f64) -> f64 { x + 1.0 }\n\
        module Top(a: Electrical) { }\n\
        analog for Top {\n\
        let loud = |x: f64| { emit(\"c\", v: x); x };\n\
        let soft = |x: f64| x;\n\
        let n = note(1.0);\n\
        let t = through(2.0) + 3.0;\n\
        let q = quiet(4.0);\n\
        let l = loud(5.0);\n\
        let s = soft(6.0);\n\
        }\n";
    let design = StagedSource::design(&[], src);
    let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}", CheckedSource::messages(&found)));
    let emits = |text: &str| {
        let found = CheckedSource::expressions_reading(&design, &types, src, text);
        assert_eq!(found.len(), 1, "one expression `{text}`");
        types.expression_emits(found[0])
    };
    assert!(emits("note(1.0)"), "a call of a function whose body writes `emit`");
    assert!(emits("through(2.0)"), "through a function it calls");
    assert!(emits("through(2.0) + 3.0"), "a compound expression emits when a part does");
    assert!(emits("loud(5.0)"), "through a closure it holds");
    assert!(!emits("quiet(4.0)"), "a function that never reaches `emit`");
    assert!(!emits("soft(6.0)"), "a closure that never reaches `emit`");
    assert!(!emits("3.0"), "a literal");
    // the chain: each function read through, then the call of `emit`
    let found = CheckedSource::expressions_reading(&design, &types, src, "through(2.0)");
    let names: Vec<String> = StagedSource::emit_chain_names(&design, &types, src, found[0]);
    assert_eq!(names, ["through", "note", "emit at `emit(\"t\", v: x)`"]);
}

#[test]
fn stage02_ac2_emit_written_reached_through_function_outside_reaction() {
    // STAGE-02 AC 2: `emit` written, or reached through a function, outside a reaction and `analog` is `E0601`, by the one
    // rule, and the message of a call names the chain; in a reaction, in `analog` and in a `fn` it is no error.
    let items = "fn note(x: f64) -> f64 { emit(\"t\", v: x); x }\nfn through(x: f64) -> f64 { note(x) }\n";
    for (src, at, chain) in [
        (format!("{items}module Top() {{ let y = emit(\"s\", f: 1.0); }}"), "emit(\"s\", f: 1.0)", None),
        (format!("{items}module Top() {{ let y = through(1.0); }}"), "through(1.0)", Some("`through` calling `note`")),
        (format!("{items}const C: f64 = note(1.0);\nmodule Top() {{ k: f64 = C; }}"), "note(1.0)", Some("`note`")),
    ] {
        let found = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&found), ["E0601"], "{src}");
        assert_eq!(CheckedSource::snippet(&src, &found[0]), at, "{src}");
        if let Some(chain) = chain {
            assert!(found[0].diagnostic.message.contains(chain), "{}", found[0].diagnostic.message);
        }
    }
    let allowed = format!("{items}module Top(in clk: Bit, a: Electrical) {{ }}\ndigital for Top {{ on clk.rise() {{ through(1.0); emit(\"r\", f: 1.0); }} }}\nanalog for Top {{ note(2.0); }}");
    CheckedSource::assert_standard_top_clean(&allowed, "Top");
}

/// Every diagnostic code a cell of the position table names, in the order it writes them.
struct CodeWords;

impl CodeWords {
    /// The codes (`E` and four digits) in `cell`.
    fn of(cell: &str) -> Vec<String> {
        let bytes = cell.as_bytes();
        (0..bytes.len().saturating_sub(4))
            .filter(|at| bytes[*at] == b'E' && bytes[at + 1..at + 5].iter().all(u8::is_ascii_digit) && !bytes.get(at + 5).is_some_and(u8::is_ascii_digit))
            .map(|at| cell[at..at + 5].to_string())
            .collect()
    }
}

#[test]
fn the_position_table_is_the_spec_table() {
    // STAGE-03: the rows of B.2.1 are `POSITIONS`, in order, each cell as written: the position (with its dagger), what it
    // admits, whether it emits, whether it places (and the code of a refusal), and the codes of the last cell.
    let appendix = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/spec/appendix_b_grammar.md")).expect("the appendix of the grammar");
    let rows = SpecTables::table_rows(&SpecTables::section(&appendix, "### B.2.1"));
    assert_eq!(rows.len(), POSITIONS.len(), "B.2.1 has {} rows", rows.len());
    for (spec, row) in rows.iter().zip(POSITIONS.iter()) {
        assert_eq!(spec.len(), 6, "row {} has six cells", row.number);
        assert_eq!(spec[0], row.number.to_string(), "the rows are in order");
        assert!(![17, 19].contains(&row.number), "rows 17 and 19 are retired: row 5 holds them");
        assert_eq!(spec[1], row.position_cell(), "row {}: position", row.number);
        assert_eq!(spec[2], row.admits_cell(), "row {}: admits", row.number);
        assert_eq!(spec[3], row.emits_cell(), "row {}: emits", row.number);
        assert_eq!(spec[4], row.places_cell(), "row {}: places", row.number);
        assert_eq!(CodeWords::of(&spec[5]), row.codes, "row {}: the codes of the last cell", row.number);
    }
    // the codes of rows 11 and 5
    assert_eq!(POSITIONS[9].codes, ["E0318", "E0231"], "row 11 names E0318 and E0231");
    assert_eq!(POSITIONS[4].codes, ["E0188", "E0607", "E0510"], "row 5 names one code for a late argument, and one for each other fault of an item");
}

#[test]
fn elab05_ac1_give_elaboration_value_latest_stage_selector_values() {
    // ELAB-05 AC 1 (P2.6): an elaboration value has the latest stage of its selector, of the values of its environment and of
    // what each leaf reads, a closure's parameters taken as `const`. Its own stage is what reading it reads (a closure is
    // `const`), and its content stage adds what a call of a function value it holds reads.
    let marks: [(&str, &str); 0] = [];
    let src = "fn heat(x: f64) -> f64 { x * temperature().unwrap_or(300.0) }\nfn chill(x: f64) -> f64 { heat(x) }\n\
        module Top(a: Electrical) { p: f64 = 1.0; }\n\
        analog for Top {\n\
        let own = |x: f64| x * x;\n\
        let captured = |x: f64| x * p;\n\
        let chosen = if p > 1.0 { |y: f64| y } else { |y: f64| y + 2.0 };\n\
        let timed = if now() > 1.0 { |z: f64| z } else { |z: f64| z + 2.0 };\n\
        let k = v(a, gnd);\n\
        let probing = |w: f64| w * k;\n\
        let warming = |u: f64| heat(u);\n\
        let named = chill;\n\
        let held = (|s: f64| s + now(), 1.0);\n\
        let plain = p * 2.0;\n\
        v(a, gnd) +> own(1.0) + captured(1.0) + chosen(1.0) + timed(1.0) + probing(1.0) + warming(1.0) + named(1.0) + plain;\n\
        }\n";
    let design = StagedSource::design(&marks, src);
    let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}", CheckedSource::messages(&found)));
    let one = |text: &str| {
        let found = CheckedSource::expressions_reading(&design, &types, src, text);
        assert_eq!(found.len(), 1, "one expression `{text}`");
        found[0]
    };
    let content = |text: &str| types.content_stage(one(text));
    // the closure's parameters are `const`: a closure over its own parameter alone is `const`
    assert_eq!(content("|x: f64| x * x"), Some(Stage::Const), "its parameters are `const`");
    // the environment: what a closure captures
    assert_eq!(content("|x: f64| x * p"), Some(Stage::Param), "a captured param");
    assert_eq!(types.stage(one("|x: f64| x * p")), Some(Stage::Const), "reading the closure reads nothing: its own stage stays `const`");
    assert_eq!(content("|w: f64| w * k"), Some(Stage::Continuous), "a captured `let` that probes");
    // the selector: the condition that chooses the leaf, with the leaves
    assert_eq!(content("if p > 1.0 { |y: f64| y } else { |y: f64| y + 2.0 }"), Some(Stage::Param), "a param selector over `const` leaves");
    assert_eq!(content("if now() > 1.0 { |z: f64| z } else { |z: f64| z + 2.0 }"), Some(Stage::Solve), "a selector that reads the solve");
    // what each leaf reads, through a function too, and a function named as a value
    assert_eq!(content("|u: f64| heat(u)"), Some(Stage::Analysis), "a leaf that calls a function reading `temperature()`");
    assert_eq!(content("chill"), Some(Stage::Analysis), "a function named as a value");
    assert_eq!(types.stage(one("chill")), Some(Stage::Const), "named, it is not called");
    // an aggregate with a function value as a part, and a value that holds none (its content is its stage)
    assert_eq!(content("(|s: f64| s + now(), 1.0)"), Some(Stage::Solve), "a tuple that holds a closure reading `now()`");
    assert_eq!(content("p * 2.0"), Some(Stage::Param), "no function value: the content stage is the stage");
    // the chain of the content names what is read through, down to the leaf
    assert!(types.stage_chain(one("|u: f64| heat(u)")).is_empty(), "the closure's own stage is `const`, read through nothing");
    let content_chain: Vec<String> = types
        .content_chain(one("|u: f64| heat(u)"))
        .iter()
        .map(|link| match link {
            StageLink::Through(declaration) => design.declaration_data(*declaration).name.as_ref().map_or_else(String::new, |name| name.text.clone()),
            StageLink::Leaf { declaration, .. } => design.declaration_data(*declaration).name.as_ref().map_or_else(String::new, |name| name.text.clone()),
        })
        .collect();
    assert_eq!(content_chain, ["heat", "temperature"], "the leaf through the function its body calls");
}

#[test]
fn a_method_called_through_a_bound_carries_the_effect_of_its_impl() {
    // STAGE-02 (T601): a call through a bound has the effect of the `impl` the instance resolves it to. The same generic
    // function is `E0601` in a module body for an `impl` that emits, clean for one that does not, and clean in a reaction.
    let items = "trait Noter { fn note(self) -> f64; }\n\
        struct N { k: f64 }\nimpl Noter for N { fn note(self) -> f64 { emit(\"trace\", v: 1.0); 1.0 } }\n\
        struct M { k: f64 }\nimpl Noter for M { fn note(self) -> f64 { 1.0 } }\n\
        fn t<T: Noter>(x: T) -> f64 { x.note() }\n";
    let src = format!("{items}module Top() {{ let y = t(N {{ k: 1.0 }}); }}");
    let found = CheckedSource::standard_expected_diagnostics(&src);
    assert_eq!(CheckedSource::codes(&found), ["E0601"], "{src}");
    assert_eq!(CheckedSource::snippet(&src, &found[0]), "t(N { k: 1.0 })");
    assert!(found[0].diagnostic.message.contains("`t` calling `note`"), "{}", found[0].diagnostic.message);
    CheckedSource::assert_standard_top_clean(&format!("{items}module Top() {{ let y = t(M {{ k: 1.0 }}); }}"), "Top");
    CheckedSource::assert_standard_top_clean(&format!("{items}module Top(in clk: Bit) {{ }}\ndigital for Top {{ on clk.rise() {{ t(N {{ k: 1.0 }}); }} }}"), "Top");
}

#[test]
fn the_result_of_a_call_through_a_bound_holds_its_function_value() {
    // STAGE-02 (T601, the stage twin): the function value a method through a bound returns is the `impl`'s, so a call of it
    // reads what that function reads.
    let items = "fn early() -> f64 { 1.0 }\nfn later() -> f64 { now() }\n\
        trait Mk { fn mk(self) -> fn() -> f64; }\n\
        struct L { k: f64 }\nimpl Mk for L { fn mk(self) -> fn() -> f64 { later } }\n\
        struct E { k: f64 }\nimpl Mk for E { fn mk(self) -> fn() -> f64 { early } }\n\
        fn t<T: Mk>(x: T) -> f64 { x.mk()() }\n";
    let src = format!("{items}const K: f64 = t(L {{ k: 1.0 }});\nmodule Top() {{ let q = K; }}");
    let found = CheckedSource::standard_expected_diagnostics(&src);
    assert_eq!(CheckedSource::codes(&found), ["E0188"], "{src}");
    let message = &found[0].diagnostic.message;
    assert!(message.contains("`t` then `mk` then `later`"), "{message}");
    CheckedSource::assert_standard_top_clean(&format!("{items}const K: f64 = t(E {{ k: 1.0 }});\nmodule Top() {{ let q = K; }}"), "Top");
}

/// Locals that reassign each other in a ring, every one in a component with every other.
struct ReassignedLocals;

impl ReassignedLocals {
    /// `count` locals `a0..`, each `x * (i + 1)` with `x` a node's potential, then each reassigned from its two neighbours
    /// under the `if` that `branches` writes around the statement `a{i} = a{i} + a{next};` and its `else`.
    fn source(count: usize, branches: impl Fn(usize, String, String) -> String) -> String {
        let mut body = "let x = v(p);\n".to_string();
        (0..count).for_each(|at| body.push_str(&format!("let a{at} = x * {}.0;\n", at + 1)));
        for at in 0..count {
            let grows = format!("a{at} = a{at} + a{};", (at + 1) % count);
            let scales = format!("a{at} = a{at} * a{};", (at + 2) % count);
            body.push_str(&branches(at, grows, scales));
        }
        format!("module Top(p: Electrical) {{ k: i32 = 1; }}\nanalog for Top {{\n{body}i(p) +> a0 * 1e-6;\n}}\n")
    }

    /// The work of checking the ring of `count` locals, once its contribution reads the node's stage.
    fn decisions(count: usize, branches: impl Fn(usize, String, String) -> String) -> u64 {
        let src = Self::source(count, branches);
        let design = CheckedSource::standard_design_of(&src);
        let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}", CheckedSource::messages(&found)));
        for text in ["a0 * 1e-6", "x * 1.0"] {
            assert_eq!(StagedSource::stage_of(&design, &types, &src, text), Some(Stage::Continuous), "`{text}` of {count} locals");
        }
        types.stage_decisions()
    }
}

#[test]
fn stage_of_locals_that_assign_each_other_again_is_linear_work() {
    // T758: the stage of a ring of reassigned locals is one least fixed point, reached in work linear in the source. A walk
    // that decides a part again on every path through the ring is exponential: four times the locals would be far past
    // five times the decisions.
    // The 5 is derived, not measured: each local adds the same source, and each part of it is decided once and again only
    // as often as a value it reads rises, at most the height of the order of stages. So the work of `n` locals is `c * n + d`
    // with `d >= 0` for the fixed part of the source, and decisions(40) / decisions(10) is at most 4; 5 is the margin.
    let flat = |at: usize, grows: String, scales: String| format!("if x > {at}.0 {{ {grows} }} else {{ {scales} }}\n");
    let nested = |at: usize, grows: String, scales: String| format!("if x > {at}.0 {{ match k {{ 0 => {{ {grows} }} _ => {{ if x < 1.0 {{ {scales} }} }} }} }}\n");
    let (few, many) = (ReassignedLocals::decisions(10, flat), ReassignedLocals::decisions(40, flat));
    assert!(many <= 5 * few, "10 locals take {few} decisions, 40 take {many}");
    let (few, many) = (ReassignedLocals::decisions(10, nested), ReassignedLocals::decisions(40, nested));
    assert!(many <= 5 * few, "10 nested locals take {few} decisions, 40 take {many}");
}

#[test]
fn stage_of_a_cycle_rises_when_it_is_decided_again() {
    // T758: in a ring one read is decided while the value it reads is still open, as `const`; it rises to `param` when the
    // ring closes, and the chain of each read ends at the param, never turning on itself
    let src = "module Top() { p: f64 = 1.0; }\nanalog for Top { let a = 0.0; let b = 0.0; a = b + 0.0; b = a * 2.0; b = p + 1.0; }\n";
    let design = CheckedSource::standard_design_of(src);
    let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}", CheckedSource::messages(&found)));
    for (text, chain) in [("b + 0.0", &["b", "p at `p`"][..]), ("a * 2.0", &["a", "b", "p at `p`"][..])] {
        let found = CheckedSource::expressions_reading(&design, &types, src, text);
        assert_eq!(found.len(), 1, "one expression `{text}`");
        assert_eq!(types.stage(found[0]), Some(Stage::Param), "{text}");
        assert_eq!(StagedSource::chain_names(&design, &types, src, found[0]), chain, "{text}");
    }
}

#[test]
fn stage_of_an_optional_value_passed_down_a_chain_of_lets_is_read_once() {
    // T758: the `max` of a `delay` is read by its value through `a0` to `a40`, each naming the one before in both branches:
    // read once per name the check ends, read once per path it takes 2^40 reads. The `max` is left out, so `td` is checked
    // at its own position and the check is clean
    let chain: String = (1..=40).map(|at| format!("let a{at} = if c {{ a{} }} else {{ a{} }}; ", at - 1, at - 1)).collect();
    let src = format!("module Top(p: Electrical) {{ c: bool = true; }}\nanalog for Top {{ let a0: f64? = None; {chain}i(p) +> delay(p, 1n, a40); }}\n");
    CheckedSource::assert_standard_top_clean(&src, "Top");
}

#[test]
fn a_panic_takes_the_type_written_or_expected() {
    // §1 rule 11: `T` of `panic<T>` is what `::<..>` writes, else what the position expects; a `let` with neither has
    // nothing to take it from
    let module = |body: &str| format!("module Top(p: Electrical) {{ }}\nanalog for Top {{ {body} i(p) +> v(p); }}");
    CheckedSource::assert_standard_top_clean(&module("let a = panic::<f64>(\"m\"); let b: f64 = panic(\"m\"); let c = 1.0 + panic(\"m\"); if v(p) > 0.0 { panic(\"m\"); }"), "Top");
    for (body, code) in [("let x = panic(\"m\");", "E0181"), ("let x: i32 = panic::<f64>(\"m\");", "E0180")] {
        let found = CheckedSource::standard_outcome(&module(body));
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), [code], "{body}: {found:?}");
    }
}

#[test]
fn a_generic_function_passed_as_a_value_carries_its_instance_and_a_blanket_impl_its_bounds() {
    // STAGE-02: `t` named as a value is its instance at `N`, so calling it emits; a blanket `impl` whose bound the
    // receiver does not meet is no candidate of a call through a bound
    let items = "trait Loud {}\ntrait Noter { fn note(self) -> f64; }\nimpl<T: Loud> Noter for T { fn note(self) -> f64 { emit(\"trace\", v: 1.0); 1.0 } }\n\
                 struct N {}\nimpl Noter for N { fn note(self) -> f64 { 2.0 } }\nstruct L {}\nimpl Loud for L {}\n\
                 fn t<T: Noter>(x: T) -> f64 { x.note() }\nfn apply(f: fn(L) -> f64) -> f64 { f(L {}) }\n";
    CheckedSource::assert_standard_top_clean(&format!("{items}module Top() {{ let y = t(N {{}}); }}"), "Top");
    for body in ["let y = t(L {});", "let y = apply(t);"] {
        let found = CheckedSource::standard_outcome(&format!("{items}module Top() {{ {body} }}"));
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0601"], "{body}: {found:?}");
    }
}

#[test]
fn a_blanket_impl_under_a_std_trait_bound_is_a_candidate_only_for_a_type_that_meets_it() {
    // STAGE-02: `N` derives no `PartialEq`, so the blanket `impl` is none of its candidates and the program is legal;
    // `P` derives it, and the call through the bound runs the blanket's `emit`
    let items = "trait Noter { fn note(self) -> f64; }\nimpl<T: PartialEq> Noter for T { fn note(self) -> f64 { emit(\"trace\", v: 1.0); 1.0 } }\n\
                 struct N {}\nimpl Noter for N { fn note(self) -> f64 { 2.0 } }\n#[derive(Repr, PartialEq)]\nstruct P {}\n\
                 fn t<T: Noter>(x: T) -> f64 { x.note() }\n";
    CheckedSource::assert_standard_top_clean(&format!("{items}module Top() {{ let y = t(N {{}}); }}"), "Top");
    let found = CheckedSource::standard_outcome(&format!("{items}module Top() {{ let y = t(P {{}}); }}"));
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0601"], "{found:?}");
}
