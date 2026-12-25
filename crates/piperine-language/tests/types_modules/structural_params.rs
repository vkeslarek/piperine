//! Structural params by the position table (Part III §8.1.2, Appendix B.2.1): a param read at a row marked † is
//! structural, no other read makes one, and a param that alone selects the kind of a branch with a potential contribution is
//! structural (§11 rule 3).

use piperine_language::pom::DeclarationKind;
use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::elaboration::SourceElaboration;

/// The structural params of a checked source.
struct StructuralSource;

impl StructuralSource {
    /// Whether the param named `name` of `src` (checked over the embedded library, `Top` clean) is structural.
    fn is_structural(src: &str, names: &[&str]) -> Vec<bool> {
        let design = CheckedSource::standard_design_of(src);
        let types = CheckedSource::checked(&design, src);
        names.iter().map(|name| types.is_structural_param(CheckedSource::declaration(&design, name, |kind| matches!(kind, DeclarationKind::Param(_))))).collect()
    }

    /// For each param named in `names` of `src`, whether the checker marks it structural and whether the body of `Top` that
    /// elaboration builds keys it, in that order.
    fn checker_and_keys(src: &str, names: &[&str]) -> (Vec<bool>, Vec<bool>) {
        let checker = Self::is_structural(src, names);
        let ir = SourceElaboration::run(src, "Top").unwrap_or_else(|found| panic!("{found:?}"));
        let body = ir.bodies().find(|body| body.name().starts_with("Top")).expect("a body of Top");
        let keys = names.iter().map(|name| body.params().iter().any(|param| param.name == *name && param.structural)).collect();
        (checker, keys)
    }

    /// The codes elaboration of `Top` in `src` says, none when it elaborates.
    fn elaboration_codes(src: &str) -> Vec<String> {
        SourceElaboration::run(src, "Top").err().unwrap_or_default().iter().map(|found| found.diagnostic.code.to_string()).collect()
    }
}

#[test]
fn stage05_ac1_param_read_position_admits_only_const_row() {
    // STAGE-05 AC 1: a param read at a † row (an array length, the range of a generation `for`) is structural; a param read by the default of a param that chooses no structure, by a body `let`, by an `if` of a reaction body or by nothing is not
    let src = "module Top() {\n\
               lanes: usize = 2; steps: usize = 2; base: usize = 1; follows: usize = base + 1; gain: f64 = 1.0; idle: f64 = 0.5;\n\
               signal rails: [Electrical; lanes];\n\
               for _ in 0..steps { signal each: Electrical; }\n\
               let scaled = gain * 2.0;\n\
               }";
    let found = StructuralSource::is_structural(src, &["lanes", "steps", "base", "follows", "gain", "idle"]);
    // re-pinned by live-param-defaults: `base` was structural because the default of `follows` reads it; `follows` chooses no
    // structure, so its default is recomputed when a host sets `base` (§8.1.16)
    assert_eq!(found, [true, true, false, false, false, false], "lanes and steps are structural; base, follows, gain and idle are read at no † row and by no default elaboration folds");
}

#[test]
fn stage05_ac2_selector_branch_has_potential_contribution_depends_params() {
    // STAGE-05 AC 2 (§11 rule 3, exception 11): the params every selector of a branch with a potential contribution depends on
    // are structural; a param that selects only between flow contributions is not
    let src = |analog: &str| format!("module M(p: Electrical, n: Electrical) {{ kind: f64 = 1.0; free: f64 = 1.0; }}\nanalog for M {{ {analog} }}\nmodule Top() {{ signal s: Electrical; let m = M {{ }}(s, gnd); }}");
    let structural = |analog: &str| {
        let ir = SourceElaboration::run(&src(analog), "Top").unwrap_or_else(|found| panic!("{found:?}"));
        let body = ir.bodies().find(|body| body.name().starts_with("M")).expect("a body of M");
        body.params().iter().filter(|param| param.structural).map(|param| param.name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(structural("if kind > 0.5 { v(p, n) +> 1.0; } else { i(p, n) +> 1.0; }"), ["kind"]);
    assert!(structural("if free > 0.5 { i(p, n) +> 1.0; } else { i(p, n) +> 2.0; }").is_empty(), "between flow contributions of one branch the selector is no structure");
}

#[test]
fn a_param_read_in_a_row_4_condition_a_row_18_site_or_a_discriminant_is_structural() {
    // STAGE-05 (T643): the checker marks a param read at the other † sites of T1 too: the condition of an `if` and the discriminant
    // of a `match` that choose a node (row 4), the condition of one that places an instance (row 4), and the trip count of a
    // loop whose body contributes or places (row 18); a param that decides only a value is no structure
    let src = "module Leaf(a: Electrical) { }\n\
               module Top(p: Electrical, n: Electrical) {\n\
               sel: bool = true; kind: u8 = 1; place: bool = true; trips: usize = 2; idle: f64 = 1.0; value: f64 = 2.0; wide: usize = 2;\n\
               signal a: Electrical; signal b: Electrical; signal c: Electrical;\n\
               let chosen = Leaf(if sel { a } else { b });\n\
               let by_kind = Leaf(match kind { 1 => a, _ => c });\n\
               let maybe = if place { Leaf(a) } else { Leaf(b) };\n\
               let scaled = if idle > 0.5 { value } else { 0.0 };\n\
               }\n\
               analog for Top { for k in 0..trips { v(p, n) +> 1.0; } }";
    let found = StructuralSource::is_structural(src, &["sel", "kind", "place", "trips", "idle", "value"]);
    assert_eq!(found, [true, true, true, true, false, false], "sel, kind, place and trips are read at a row 4 or 18 site; idle and value choose a value only");
}

#[test]
fn a_template_block_held_in_a_let_marks_as_at_the_head() {
    // STAGE-05 (T643, the v5c1 verification): row 8 (the block of a template) carries no †, so a param read in it is not structural,
    // written at the head of a placement or in a template held in a `let` and placed
    let leaf = "module M(a: Electrical) { g: f64 = 1.0; }\n";
    let held = format!("{leaf}module Top(s: Electrical) {{ gain: f64 = 2.0; let t = M {{ g: gain }}; let u = t(s); }}");
    let at_head = format!("{leaf}module Top(s: Electrical) {{ gain: f64 = 2.0; let u = M {{ g: gain }}(s); }}");
    let (held_found, head_found) = (StructuralSource::is_structural(&held, &["gain"]), StructuralSource::is_structural(&at_head, &["gain"]));
    assert_eq!(held_found, head_found, "the same block gives the same answer in a `let` and at the head");
    assert_eq!(held_found, [false], "a template's block is no † row");
}

#[test]
fn the_checker_and_the_key_params_agree_on_what_is_structural() {
    // STAGE-05 (T643, v6a-check finding 2): the keys of a body are the params the checker marks structural, one reader: a trip
    // count that contributes (row 18) and a node choice (row 4) are keys; a value is not, nor is a param that only the default of
    // one that chooses no structure reads (re-pinned by live-param-defaults: `base` was a key, and is recomputed from now on)
    let src = "module Top(p: Electrical, n: Electrical) {\n\
               trips: usize = 2; sel: bool = true; base: usize = 1; follows: usize = base + 1; idle: f64 = 0.5; g: f64 = 1.0;\n\
               signal a: Electrical; signal b: Electrical;\n\
               let scaled = idle * 2.0;\n\
               }\n\
               analog for Top { for k in 0..trips { v(if sel { a } else { b }, n) +> 1.0; } }";
    let names = ["trips", "sel", "base", "follows", "idle", "g"];
    let checker = StructuralSource::is_structural(src, &names);
    let ir = SourceElaboration::run(src, "Top").unwrap_or_else(|found| panic!("{found:?}"));
    let body = ir.bodies().find(|body| body.name().starts_with("Top")).expect("a body of Top");
    let keys: Vec<bool> = names.iter().map(|name| body.params().iter().any(|param| param.name == *name && param.structural)).collect();
    assert_eq!(checker, keys, "the checker and the keys agree");
    assert_eq!(checker, [true, true, false, false, false, false]);
    assert_eq!(StructuralSource::is_structural("module Top() { g: f64 = 1.0; h: f64 = g * 2.0; }", &["g", "h"]), [false, false]);
    // where `follows` is an array length its default is folded, and `base` is a key by both readers
    let length = "module Top() { base: usize = 1; follows: usize = base + 1; signal taps: [Electrical; follows]; }";
    assert_eq!(StructuralSource::checker_and_keys(length, &["base", "follows"]), ([true, true].to_vec(), [true, true].to_vec()), "the checker and the keys agree on a default elaboration folds");
    // v6a-check round 2, R2-3, and round 3: what only the checker reads, each claim on a source of its own so each reaches its
    // assertion. A condition that chooses between placements of a module (row 4) is structural by the checker; with `KeyParams`
    // no longer reading it, the key of `pl` falls away and the first assertion fails
    let placements = "module Leaf(s: Electrical) { }\n\
               module Top(s: Electrical, o: Electrical) {\n\
               pl: bool = true; idle: f64 = 0.5;\n\
               let maybe = if pl { Leaf(s) } else { Leaf(s) };\n\
               }";
    assert_eq!(StructuralSource::checker_and_keys(placements, &["pl", "idle"]), ([true, false].to_vec(), [true, false].to_vec()), "the checker and the keys agree on `pl`");
    // whether the `max` of a `delay` is given is a choice of structure (§8.1.2, row 15 †), read by the evaluator as the params its
    // variant tag depends on (v6a-check round 4, R4-2): `mc`, `pm` and `k` decide it, and are structural; `pv` and `w` only feed
    // the value of a given `max` (the argument of `Some`, a payload a function returns, the function `map` applies), so they stay
    // at row 15 and are not
    let max = "fn mk(b: bool, w: f64) -> Option<f64> { if b { Some(w) } else { None } }\n\
               module Top(s: Electrical, o: Electrical) {\n\
               pm: Option<f64> = Some(1u); mc: bool = true; pv: f64 = 2.0; k: bool = true; w: f64 = 1n; idle: f64 = 0.5;\n\
               }\n\
               analog for Top { v(o) +> delay(s, 1n, if mc { pm } else { None }) + delay(s, 1n, Some(pv * 1n)) + delay(s, 1n, mk(k, w)) + delay(s, 1n, pm.map(|x| x * w)); }";
    let expected = [true, true, false, true, false, false].to_vec();
    assert_eq!(StructuralSource::checker_and_keys(max, &["pm", "mc", "pv", "k", "w", "idle"]), (expected.clone(), expected), "the checker and the keys agree on the `max`");
}

#[test]
fn a_max_that_compares_an_option_whole_is_decided_by_the_param_it_compares() {
    // v6a-check round 5, R5-1 (§8.1.2, row 15 †): a param the probe leaves unknown is never read as a value, so comparing it
    // whole (`==`, `!=`, `>` against `None` or `Some(1u)`) needs it, and it decides whether the `max` is given: structural, and
    // folded per instance. Before, an unknown compared as a composite gave a definite `false`, which settled the tag without it
    let top = |pm: &str, max: &str| format!("module Top(a: Electrical, o: Electrical) {{ pm: Option<f64> = {pm}; }}\nanalog for Top {{ v(o) +> delay(a, v(a) * 1n, {max}); }}");
    let none_first = "if pm == None { None } else { Some(1u) }";
    assert_eq!(StructuralSource::is_structural(&top("None", none_first), &["pm"]), [true], "`pm` decides the `max`");
    assert_eq!(StructuralSource::elaboration_codes(&top("None", none_first)), ["E0452"], "`pm = None` leaves the `max` out, and the `td` reads the run");
    assert_eq!(StructuralSource::elaboration_codes(&top("Some(1u)", none_first)), Vec::<String>::new());
    for max in ["if pm == Some(1u) { Some(1u) } else { None }", "if pm > None { Some(1u) } else { None }", "if pm != None { Some(1u) } else { None }"] {
        assert_eq!(StructuralSource::is_structural(&top("Some(1u)", max), &["pm"]), [true], "{max}");
        assert_eq!(StructuralSource::elaboration_codes(&top("Some(1u)", max)), Vec::<String>::new(), "{max}");
    }
}

#[test]
fn a_value_input_read_below_the_top_of_a_max_stands_for_the_callers_argument() {
    // v6a-check round 5, R5-2 (§8.1.2, the argument map of the placements): a value input read inside the `max` (`m.or(None)`,
    // `if m.is_some() { m } else { None }`) is what its caller gives: elaboration settles the caller's argument in the caller's
    // frame and the probe reads `m` as an `Option` of that tag, and the checker reads the caller's argument, so a param the
    // caller reads to decide it is structural there, and `false` is `E0452`
    let lag = |max: &str| format!("module Lag(x: Electrical, t: f64, m: Option<f64>) -> f64 {{ delay(x, t, {max}) }}");
    let top = |max: &str, k: &str, given: &str| format!("{}\nmodule Top(a: Electrical, o: Electrical) {{ k: bool = {k}; w: f64 = 1n; idle: f64 = 0.5; }}\nanalog for Top {{ v(o) +> Lag(a, v(a) * 1n, {given}); }}", lag(max));
    for max in ["m.or(None)", "if m.is_some() { m } else { None }"] {
        assert_eq!(StructuralSource::elaboration_codes(&top(max, "true", "Some(1u)")), Vec::<String>::new(), "{max}");
        let chosen = "if k { Some(w) } else { None }";
        assert_eq!(StructuralSource::is_structural(&top(max, "true", chosen), &["k", "w", "idle"]), [true, false, false], "{max}");
        assert_eq!(StructuralSource::elaboration_codes(&top(max, "true", chosen)), Vec::<String>::new(), "{max}");
        assert_eq!(StructuralSource::elaboration_codes(&top(max, "false", chosen)), ["E0452"], "{max}");
    }
}

#[test]
fn a_param_read_only_around_an_assignment_to_a_node_choosing_let_is_structural() {
    // T457 S1: which node `if s` names is decided by the value `s` was bound with, by each value assigned to it and by the
    // conditions around the assignment, every condition of a loop that holds it among them
    let src = "module Top() {\n\
               signal n: Electrical; signal a: Electrical; signal b: Electrical;\n\
               sel: bool = false; around: f64 = 1.0; given: bool = true; in_loop: f64 = 1.0; idle: f64 = 0.5;\n\
               let scaled = idle * 2.0;\n\
               }\n\
               analog for Top {\n\
               let s = sel;\n\
               if around > 0.5 { s = given; }\n\
               let other = 0.0; let q = 0;\n\
               while q < 2 { if in_loop > 0.5 { other = 1.0; } if q == 1 { s = !s; } q = q + 1; }\n\
               v(if s { a } else { b }, n) +> 1.0;\n\
               }";
    let expected = [true, true, true, true, false].to_vec();
    assert_eq!(StructuralSource::checker_and_keys(src, &["sel", "around", "given", "in_loop", "idle"]), (expected.clone(), expected));
}

#[test]
fn the_checker_marks_what_chooses_a_bundle_and_what_a_function_giving_a_node_takes() {
    // T457 S1: the choices the elaborator alone used to read (row 4 †)
    let call = "fn pick(a: Electrical, b: Electrical, first: bool) -> Electrical { if first { a } else { b } }\n\
                module Top() { signal n: Electrical; signal a: Electrical; signal b: Electrical; sel: bool = false; idle: f64 = 0.5; let scaled = idle * 2.0; }\n\
                analog for Top { v(pick(a, b, sel), n) +> 1.0; }";
    let bundle = "struct Pair { hot: Electrical, cold: Electrical }\n\
                  module Top() { signal n: Electrical; signal a: Pair; signal b: Pair; sel: bool = false; idle: f64 = 0.5; let scaled = idle * 2.0; }\n\
                  analog for Top { let p = if sel { a } else { b }; v(p.hot, n) +> 1.0; }";
    for src in [call, bundle] {
        assert_eq!(StructuralSource::checker_and_keys(src, &["sel", "idle"]), ([true, false].to_vec(), [true, false].to_vec()), "{src}");
    }
}

#[test]
fn a_template_applied_again_folds_the_params_its_let_reads() {
    // T457 S1: `t { h: other }(s)` reads the template `t` holds, so the params that choose it and those its block binds have a value
    // where the head is folded (it was an internal error, `P0004`)
    let src = "module M(a: Electrical) { g: f64 = 1.0; h: f64 = 1.0; }\n\
               analog for M { i(a) +> h * g * v(a); }\n\
               module Top() { signal s: Electrical; gain: f64 = 2.0; other: f64 = 2.0; sel: bool = true;\n\
               let t = if sel { M { g: gain } } else { M { g: 3.0 } }; let u = t { h: other }(s); }";
    assert_eq!(StructuralSource::elaboration_codes(src), Vec::<String>::new());
    assert_eq!(StructuralSource::is_structural(src, &["sel", "gain"]), [true, false], "the block of a template is no † row");
}

#[test]
fn a_position_that_folds_a_template_makes_what_its_block_reads_structural() {
    // §8.1.2, §8.1.16: the default of a param of module type, of an array of them or of a number read from a template is folded at
    // elaboration, so a param the block of the template reads there is one a later default reads; the condition of a generation that
    // reads an item of a template folds its block too. The block of the head of a placement is row 8 and makes none
    let source = |items: &str| {
        format!(
            "module M(a: Electrical) {{ g: f64 = 1.0; }}\nanalog for M {{ i(a) +> g * v(a); }}\n\
             module P(a: Electrical) {{ pub g: f64 = 1.0; }}\nanalog for P {{ i(a) +> g * v(a); }}\n\
             module Top() {{ signal s: Electrical; gain: f64 = 2.0; {items} }}"
        )
    };
    for (items, structural) in [
        ("cell: M = M { g: gain }; let u = cell(s);", true),
        ("cell: M = M { g: gain };", true),
        ("cells: [M; 2] = [M { g: 1.0 }, M { g: gain * 2.0 }]; let u = cells[1](s);", true),
        ("read: f64 = (M { g: gain }).g; let u = M(s) { g: read };", true),
        ("read: f64 = gain * (M { g: 3.0 }).g; let u = M(s) { g: read };", true),
        ("cell: P = P { }; read: f64 = gain * cell.g; let u = M(s) { g: read };", true),
        ("read: f64 = gain * 2.0; let u = M(s) { g: read };", false),
        ("if (M { g: gain }).g > 1.0 { let u = M(s); }", true),
        ("let t = M { g: gain }; if t.g > 1.0 { let u = M(s); }", true),
        ("cell: M = M { }; let u = cell(s) { g: gain };", false),
        ("let u = (M { g: gain })(s);", false),
    ] {
        let text = source(items);
        assert_eq!(StructuralSource::elaboration_codes(&text), Vec::<String>::new(), "{items}");
        assert_eq!(StructuralSource::is_structural(&text, &["gain"]), [structural], "{items}");
    }
}

#[test]
fn a_param_read_through_a_template_at_a_const_position_is_structural() {
    // §8.1.2, §8.4.8: a param read through an instance at a position that admits only `const` is structural in the module of the
    // instance; the module a template names is each one its param is given. A read at another position makes none
    let source = |items: &str| {
        format!(
            "fn ones<const N: usize>() -> f64 {{ N as f64 }}\n\
             module Cell(a: Electrical) {{ pub n: usize = 1; }}\n\
             module Mid<C: Fn(Electrical)>(x: Electrical) {{ cell: C; let c = cell(x); {items} }}\n\
             module Top() {{ signal x: Electrical; let m = Mid(x) {{ cell: Cell {{ n: 3 }} }}; }}"
        )
    };
    for (items, structural) in [
        ("signal q: [Electrical; c.n];", true),
        ("let k = c.n; signal q: [Electrical; k];", true),
        ("let k = c.n; let j = (k); signal q: [Electrical; { j }];", true),
        ("signal q: [Electrical; { c.n }];", true),
        ("signal q: [Electrical; { c.n + 1 }];", true),
        ("let k = c.n + 1; let j = k; signal q: [Electrical; j];", true),
        ("let k = c.n; signal q: [Electrical; { k + 1 }];", true),
        ("let (k, other) = (c.n, 1usize); signal q: [Electrical; k];", true),
        ("signal q: [Electrical; k]; let k = c.n; signal b: Bit<usize>; b = k;", true),
        ("let k = 1 + c.n; signal q: [Electrical; { k + 1 }];", true),
        ("let k = c.n + 1; signal b: Bit<usize>; b = k;", false),
        ("let k = c.n; let r = [0.0; k];", true),
        ("signal b: Bit<f64>; b = ones::<{ c.n }>();", true),
        ("let k = c.n; let j = k; signal b: Bit<f64>; b = ones::<{ j }>();", true),
        ("let k = c.n + 1; signal b: Bit<f64>; b = ones::<{ k }>();", true),
        ("signal b: Bit<usize>; b = c.n;", false),
    ] {
        let text = source(items);
        assert_eq!(StructuralSource::elaboration_codes(&text), Vec::<String>::new(), "{items}");
        assert_eq!(StructuralSource::is_structural(&text, &["n"]), [structural], "{items}");
    }
}

#[test]
fn a_let_that_names_a_read_through_a_template_is_judged_as_the_read_is() {
    // §12.1.12, §8.4.8, Appendix B.2.1 rows 1 and 2: the `let` names its expression, so a value of the run and a number that counts
    // nothing are refused through it with the code they have in place
    let codes = |items: &str| {
        StructuralSource::elaboration_codes(&format!(
            "fn ones<const N: usize>() -> f64 {{ N as f64 }}\n\
             module Cell(a: Electrical) {{ pub level: f64 = 2.0; pub signal s: Bit<usize>; s = 3; }}\n\
             module Mid<C: Fn(Electrical)>(x: Electrical) {{ cell: C; let c = cell(x); {items} }}\n\
             module Top() {{ signal x: Electrical; let m = Mid(x) {{ cell: Cell }}; }}"
        ))
    };
    for (position, read, code) in [
        ("signal q: [Electrical; COUNT];", "c.s", "E0188"),
        ("signal q: [Electrical; COUNT];", "c.level", "E0188"),
        ("signal b: Bit<UInt<{ COUNT }>>; b = 0;", "c.s", "E0103"),
        ("signal b: Bit<f64>; b = ones::<{ COUNT }>();", "c.s", "E0188"),
    ] {
        for (lets, count) in [(String::new(), read), (format!("let k = {read}; "), "k"), (format!("let k = {read}; let j = k; "), "j")] {
            let items = format!("{lets}{}", position.replace("COUNT", count));
            assert_eq!(codes(&items), [code], "{items}");
        }
    }
}

#[test]
fn a_default_of_a_structural_param_fixes_what_it_reads() {
    // LPD-02 (§8.1.2): the rule closes over a chain, whatever the order of the reads: a default that ends in an array length fixes
    // every param above it, and the same chain that ends in a value fixes none
    let chain = |uses: &str| format!("module Top() {{ a: usize = 1; b: usize = a + 1; c: usize = b + 1; idle: usize = a; {uses} }}");
    let names = ["a", "b", "c", "idle"];
    let length = [true, true, true, false].to_vec();
    assert_eq!(StructuralSource::checker_and_keys(&chain("signal taps: [Electrical; c];"), &names), (length.clone(), length), "`idle` reads `a` and is read by nothing");
    let value = vec![false; 4];
    assert_eq!(StructuralSource::checker_and_keys(&chain("let scaled = c * 2;"), &names), (value.clone(), value));
}

#[test]
fn a_default_of_a_str_param_fixes_what_it_reads() {
    // LPD-02 (§8.1.19): a `str` param is fixed at elaboration, so its default is folded there and `fast` with it; `gain` reads
    // `fast` too and chooses nothing, and `scale`, which only `gain` reads, stays live
    let src = "module Top() { fast: bool = true; scale: f64 = 2.0; label: str = if fast { \"fast\" } else { \"slow\" }; gain: f64 = if fast { scale } else { 1.0 }; }";
    let (checker, keys) = StructuralSource::checker_and_keys(src, &["fast", "scale", "label", "gain"]);
    assert_eq!(checker, [true, false, false, false], "a `str` param is fixed by its type, which marks no param");
    assert_eq!(keys, [true, false, true, false], "the elaborator keys the `str` param itself");
}
