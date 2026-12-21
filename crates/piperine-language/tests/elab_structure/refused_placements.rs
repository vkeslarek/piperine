//! Scope: the forms the type checker accepts (or refuses on its own) and M1 elaboration does not
//! lower: each is `P0001` naming the form, at the span of the form, with no `Ir`.
//! One negative source per row of the table in `elab/unlowered.rs`.


use piperine_language::elaboration::Elaborator;
use piperine_language_fixtures::elaboration::SourceElaboration;

/// One negative source: the form's name as the message must say it, and the text the span covers.
struct Row {
    form: &'static str,
    source: &'static str,
    names: &'static str,
    at: &'static str,
}

impl Row {
    fn check(&self) {
        let err = SourceElaboration::run(self.source, "Top").expect_err(self.form);
        assert_eq!(SourceElaboration::codes(&err), ["P0001"], "{}: {:?}", self.form, err.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        let message = &err[0].diagnostic.message;
        assert!(message.contains(self.names), "{}: `{message}` does not name `{}`", self.form, self.names);
        let span = err[0].diagnostic.primary.0;
        assert_eq!(&self.source[span.start..span.end], self.at, "{}", self.form);
    }
}

#[test]
fn a_site_or_contribution_under_if_is_p0001() {
    // analog-structure T16 and T21 lifted every refusal this test asserted: a contribution under an
    // `if` or in a nested block (T16), a `limit` or `ac_stim` under an `if` or on the right of `&&` or
    // `||` (T21). Kept under its name; each form lowers, a guarded `limit` carrying its `enabled`
    // (AS-06 AC 1), and a `limit` or `ac_stim` that is not guarded carries none.
    for (form, body, enabled) in [
        ("limit under if", "let x = if v(p) > 0.0 { limit(v(p), |a, b| a) } else { 0.0 };", true),
        ("limit right of &&", "let c = v(p) > 0.0 && limit(v(p), |a, b| a) > 0.0;", true),
        ("limit right of ||", "let c = v(p) > 0.0 || limit(v(p), |a, b| a) > 0.0;", true),
        ("ac_stim under if", "let x = if v(p) > 0.0 { ac_stim(1.0) } else { 0.0 };", false),
        ("ac_stim right of &&", "let c = v(p) > 0.0 && ac_stim(1.0) > 0.0;", false),
        ("ac_stim right of ||", "let c = v(p) > 0.0 || ac_stim(1.0) > 0.0;", false),
    ] {
        let src = format!("module M(p: Electrical, n: Electrical) {{ }}\nanalog for M {{ {body} }}\nmodule Top() {{ signal s: Electrical; let m = M {{ }}(s, gnd); }}");
        let ir = SourceElaboration::ir(&src, "Top");
        let m = ir.bodies().find(|b| b.name() == "M").expect("the body M");
        assert_eq!(m.limits().iter().all(|site| site.enabled.is_some()) && !m.limits().is_empty(), enabled, "{form}");
        assert_eq!(m.limits().len() + m.stimuli().len(), 1, "{form}: one site");
    }
}

#[test]
fn ddt_off_the_top_of_a_flow_contribution_is_p0001() {
    // analog-structure T20 lifted both refusals this test asserted (a `ddt` that is not a whole
    // addend, a `ddt` with a tolerance): each is a derivative site now (AS-07), one per call, its
    // rate read as `Expr::Derivative`. Kept under its name; it asserts the lowering.
    for (form, body) in [
        ("ddt in a product", "i(p, n) +> 2.0 * ddt(v(p, n));"),
        ("ddt in a product of a potential contribution", "v(p, n) +> 2.0 * ddt(v(p));"),
        ("ddt bound to a name", "let q = ddt(v(p)); i(p, n) +> q;"),
        ("ddt with a tolerance", "i(p, n) +> ddt(v(p), 1e-6);"),
    ] {
        let ir = SourceElaboration::ir(DdtSource::of(body), "Top");
        let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
        assert_eq!(body.derivatives().len(), 1, "{form}: one site");
    }
}

/// A source with `body` as the analog block of a two-node device.
struct DdtSource;

impl DdtSource {
    fn of(body: &str) -> &'static str {
        // Leaked: a test-only literal of 'static lifetime for the `Row` table.
        Box::leak(format!("module M(p: Electrical, n: Electrical) {{ }}\nanalog for M {{ {body} }}\nmodule Top() {{ signal s: Electrical; let m = M {{ }}(s, gnd); }}").into_boxed_str())
    }
}

#[test]
fn multiplicity_or_dtemp_at_a_placement_is_e0320() {
    // ELAB-06 AC 3: `m` and `dtemp` in a placement are `E0320` at the field.
    for field in ["m: 2.0", "dtemp: 5.0"] {
        let src = format!("module R(p: Electrical, n: Electrical) {{ r: f64 = 1.0; }}\nmodule Top() {{ signal s: Electrical; let r = R {{ r: 1.0, {field} }}(s, gnd); }}");
        let design = SourceElaboration::design(&src);
        let err = Elaborator::new(&design).run("Top").expect_err(field);
        assert_eq!(SourceElaboration::codes(&err), ["E0320"], "{field}");
        let span = err[0].diagnostic.primary.0;
        assert_eq!(&src[span.start..span.end], field.split(':').next().unwrap_or(field), "{field}");
    }
    for row in [
        Row {
            form: "extern module",
            source: "#[link(\"x.osdi\", model = \"x\")]\nextern \"osdi\" module X(a: Electrical) { }\nmodule Top() { signal s: Electrical; let x = X(s); }",
            // re-pinned by mcu-cosim T3: the refusal names the ABI string, since `"cosim"` runs and `"osdi"` alone is refused (EXT-10)
            names: "`extern \"osdi\" module`",
            // The type checker (`types/`) reports it, at the declaration of the module, not at the
            // placement; ELAB-06 AC 3 asks for the placement (reported as a spec gap).
            at: "#[link(\"x.osdi\", model = \"x\")]\nextern \"osdi\" module X(a: Electrical) { }",
        },
    ] {
        row.check();
    }
}

#[test]
fn a_for_loop_in_a_digital_block_lowers() {
    // Replaces `a_for_loop_in_a_digital_block_is_p0001` (composite-values T20, CV-02 AC 1): a
    // `for` over a range lowers in a reaction, as the IR's own `for`.
    let src = "module Top(in clk: Bit, out q: Bit<u8> = 0) { }\ndigital for Top { on clk.rise() { let s = 0u8; for k in 0..3u8 { s += k; } q <- s; } }";
    let ir = SourceElaboration::ir(src, "Top");
    assert!(ir.print_structural().contains("for k in 0u8..3u8"), "{}", ir.print_structural());
}

#[test]
fn a_diagnostic_means_no_ir() {
    // Two refusals in one design: still `Err`, every diagnostic a `P0001`, never a partial `Ir`.
    // two generic functions named as values (still refused by name; a bundle runs since resolved-nets-bundles)
    let src = "fn g<T>(x: T) -> T { x }\nfn k<T>(x: T) -> T { x }\nmodule Top() { }\nanalog for Top { let h = g; let j = k; }";
    let err = SourceElaboration::run(src, "Top").expect_err("refused");
    assert!(err.len() >= 2, "{:?}", SourceElaboration::codes(&err));
    assert!(SourceElaboration::codes(&err).iter().all(|c| c == "P0001"));
}

#[test]
fn a_site_on_the_left_of_a_short_circuit_still_lowers() {
    // The left operand always runs, so a site there is unconditional (ELAB-06, AC 1).
    for op in ["&&", "||"] {
        let src = format!("module M(p: Electrical, n: Electrical) {{ }}\nanalog for M {{ let c = limit(v(p), |a, b| a) > 0.0 {op} v(p) > 0.0; let d = ac_stim(1.0) > 0.0 {op} v(p) > 0.0; }}\nmodule Top() {{ signal s: Electrical; let m = M {{ }}(s, gnd); }}");
        let ir = SourceElaboration::ir(&src, "Top");
        let text = ir.to_string();
        assert!(text.contains("limit L0") && text.contains("stim"), "{op}: {text}");
    }
}

#[test]
fn a_contribution_in_the_analog_blocks_own_list_still_lowers() {
    let src = "module M(p: Electrical, n: Electrical) { }\nanalog for M { i(p, n) +> 1.0; }\nmodule Top() { signal s: Electrical; let m = M { }(s, gnd); }";
    SourceElaboration::run(src, "Top").expect("a top-level contribution lowers");
}

#[test]
fn a_value_input_of_a_module_without_a_result_is_e0324() {
    // analog-structure T27 (AS-08 AC 1), amended by SM-11 (D-20) and re-pinned by CALL-06 AC 1: a module with no result lists
    // carriers only, so `Amp(x: f64, p)`, whose value input `x` once kept an instance of its own with `x` a param of its body,
    // is `E0324` at the type of `x` and no instance is made. The value returns as a param (`Amp(s) { x: 1.0 }`) or as the operand
    // of a module with a result.
    let src = "module Amp(x: f64, p: Electrical) { }\nanalog for Amp { v(p) +> x; }\nmodule Top() { signal s: Electrical; let a = Amp(1.0, s); }";
    let err = SourceElaboration::run(src, "Top").expect_err("a value type in the list of a module with no result");
    assert_eq!(SourceElaboration::codes(&err), ["E0324"]);
    let span = err[0].diagnostic.span();
    assert_eq!(&src[span.start..span.end], "f64");
    let param = "module Amp(p: Electrical) { x: f64; }\nanalog for Amp { v(p) +> x; }\nmodule Top() { signal s: Electrical; let a = Amp { x: 1.0 }(s); }";
    let ir = SourceElaboration::ir(param, "Top");
    let instance = ir.instance_at("Top.a").expect("the instance Top.a");
    assert_eq!(instance.params(), [piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(1.0))]);
}

#[test]
fn a_contribution_under_control_flow_lowers_where_it_was_written() {
    // analog-structure T16 (AS-01 AC 1, AC 3): a contribution under an `if` or in a plain block
    // nested in the `analog` block lowers, in place, as a `Contribute` inside the arm or the
    // block; the old refusals of these three forms were rows of `a_site_or_contribution_under_if_is_p0001`.
    for (form, body) in [
        ("contribution under if", "if v(p) > 0.0 { i(p, n) +> 1.0; }"),
        ("contribution in a bare block", "{ i(p, n) +> 1.0; }"),
        ("contribution in a let block", "let x = { i(p, n) +> 1.0; 2.0 };"),
    ] {
        let src = format!("module M(p: Electrical, n: Electrical) {{ }}\nanalog for M {{ {body} }}\nmodule Top() {{ signal s: Electrical; let m = M {{ }}(s, gnd); }}");
        let ir = SourceElaboration::ir(&src, "Top");
        let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
        assert_eq!(body.contributions().len(), 1, "{form}");
    }
}

#[test]
fn a_match_arm_guard_lowers() {
    // Replaces `a_match_arm_guard_the_checker_accepts_is_refused_by_name_until_it_is_lowered`
    // (composite-values T22, CV-04 AC 1): the arm is taken when its pattern matches and its guard
    // holds, so the guard is part of the arm's test.
    let src = "module Top(in clk: Bit, out q: Bit<u8> = 0) { }\ndigital for Top { on clk.rise() { let n = 3u8; q <- match n { 3 if n > 2 => 1u8, _ => 0u8 }; } }";
    let ir = SourceElaboration::ir(src, "Top");
    assert!(ir.print_structural().contains("n > 2"), "{}", ir.print_structural());
}

#[test]
fn an_option_arm_with_a_block_body_is_refused_once() {
    // CV round 2 (a): an arm of a `match` over an `Option` that yields an `Option` and whose body is a block of more
    // than its value is lowered in two halves, `is` and `val`; the refusal is one finding, reported once.
    let src = "fn f(o: Option<u8>) -> Option<u8> { match o { Some(v) => { let w = v + 1; Some(w) } None => None } }\nmodule Top() { signal clk: Bit = false; signal y: Bit<u8> = 0; }\ndigital for Top { on clk.rise() { y <- match f(Some(1u8)) { Some(v) => v, None => 0 }; } }";
    let found = SourceElaboration::run(src, "Top").expect_err("the arm is refused");
    let refusals: Vec<&str> = found.iter().map(|d| d.diagnostic.message.as_str()).filter(|m| m.contains("this form of an `Option` value")).collect();
    assert_eq!(refusals.len(), 1, "{:?}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
}

#[test]
fn a_plain_module_placed_inside_an_analog_block_is_p0001_by_name() {
    // §8.3.4 and §10 rule 9 allow it as an anonymous instance; the instance tree holds the placements of a module body only, so
    // the placement, as a statement or bound by a `let`, is refused by name (GAPS.md L95, owner spec-closure T310)
    let statement = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n\
        pub module Placer(p: Electrical) { }\nanalog for Placer { Resistor { r: 1k }(p, gnd); }\nmodule Top() { signal a: Electrical; let x = Placer(a); }\n";
    let bound = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n\
        pub module Placer(p: Electrical) { }\nanalog for Placer { let r1 = Resistor { r: 1k }(p, gnd); }\nmodule Top() { signal a: Electrical; let x = Placer(a); }\n";
    for source in [statement, bound] {
        Row { form: "a plain module placed inside an analog block", source, names: "a placement inside a behavior block of a module with neither a result nor a value input", at: "Resistor { r: 1k }(p, gnd)" }.check();
    }
}
