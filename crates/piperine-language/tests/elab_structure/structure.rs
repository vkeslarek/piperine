//! The IR each `analog-structure` form lowers to, and its refusals: contributions under control
//! flow and the kind they give a branch, then, as the feature's tasks land,
//! key params and body variants, derivative sites and guarded sites. Every source is a few lines
//! of MSL elaborated over the real standard library; every expectation is the spec rule cited
//! at its assertion (`docs/spec/part_iv_behavior.md` §11).


use piperine_ir::{BranchKind, Ir, QuantityRole, HistoryOperator};
use piperine_language_fixtures::elaboration::SourceElaboration;

/// A source of one device `M(p, n, in en: Bit)` with `analog` as its `analog` block, placed in `Top`.
struct Device;

impl Device {
    /// The source text of the device and its top.
    fn source(analog: &str) -> String {
        format!("module M(p: Electrical, n: Electrical, in en: Bit) {{ k: f64 = 1.0; }}\nanalog for M {{ {analog} }}\nmodule Top() {{ signal s: Electrical; signal e: Bit = false; let m = M {{ }}(s, gnd, e); }}")
    }

    /// The IR of `analog`, which must elaborate.
    fn ir(analog: &str) -> Ir {
        SourceElaboration::ir(&Device::source(analog), "Top")
    }

    /// The kinds of the branches of the body `M`, in branch order.
    fn kinds(ir: &Ir) -> Vec<BranchKind> {
        let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
        body.branches().iter().map(|b| b.kind).collect()
    }
}

#[test]
fn a_contribution_in_a_nested_block_lowers_as_at_the_top() {
    // AS-01 AC 3: a contribution in a plain block nested in the `analog` block lowers as if it were
    // written at the block's top level: the same branch, quantity and addends, no enclosing condition.
    let top = Device::ir("i(p, n) +> v(p, n) / 1k;");
    for nested in ["{ i(p, n) +> v(p, n) / 1k; }", "{ { i(p, n) +> v(p, n) / 1k; } }", "let x = { i(p, n) +> v(p, n) / 1k; 2.0 };"] {
        let ir = Device::ir(nested);
        let (want, got) = (top.bodies().find(|b| b.name() == "M").expect("M").contributions(), ir.bodies().find(|b| b.name() == "M").expect("M").contributions());
        assert_eq!(got.len(), 1, "{nested}");
        assert_eq!((got[0].branch, got[0].quantity, got[0].addends.len()), (want[0].branch, want[0].quantity, want[0].addends.len()), "{nested}");
        assert!(got[0].conditions.is_empty(), "{nested}: a plain block is no condition");
        assert_eq!(Device::kinds(&ir), [BranchKind::Flow], "{nested}");
    }
}

#[test]
fn a_contribution_in_a_closure_is_refused_at_parse() {
    // AS-01 AC 6 (Appendix B.2 rule 3): a contribution in the body of a closure stays refused at parse,
    // before elaboration: the design carries the diagnostic.
    let source = Device::source("let f = |x: f64| { i(p, n) +> x; };");
    let design = SourceElaboration::design(&source);
    let [found] = design.diagnostics() else { panic!("one refusal, found {:?}", design.diagnostics()) };
    assert_eq!(found.diagnostic.code, "E0404", "the parse refusal of a contribution in a closure");
    assert!(found.diagnostic.message.contains("closure"), "{}", found.diagnostic.message);
    let span = found.diagnostic.primary.0;
    assert_eq!(&source[span.start as usize..span.end as usize], "i(p, n) +> x;", "the span is the contribution inside the closure");
}

#[test]
fn a_selector_on_a_carrier_or_the_environment_keeps_the_flow_unknown() {
    // AS-02 AC 6 (§11 rule 3): a branch whose potential contribution a discrete carrier or the
    // environment of the solve selects keeps its flow unknown in every solve: it is a switch
    // branch (its private flow pin and equation row stay for the life of the instance). A
    // potential contribution under no condition is a potential branch; a flow-only branch has no
    // unknown whatever selects it.
    for (selector, kinds) in [
        ("if en { v(p, n) +> 1.0; }", [BranchKind::Switch]),
        ("if now() > 1u { v(p, n) +> 1.0; }", [BranchKind::Switch]),
        ("if is_static() { v(p, n) +> 1.0; } else { i(p, n) +> 2.0; }", [BranchKind::Switch]),
        ("v(p, n) +> 1.0;", [BranchKind::Potential]),
        ("if en { i(p, n) +> 1.0; }", [BranchKind::Flow]),
    ] {
        let ir = Device::ir(selector);
        assert_eq!(Device::kinds(&ir), kinds, "{selector}");
    }
    // The contributions keep their place: under the arm of the condition, not at the top.
    let ir = Device::ir("if en { v(p, n) +> 1.0; } else { i(p, n) +> 2.0; }");
    let body = ir.bodies().find(|b| b.name() == "M").expect("M");
    let found: Vec<(QuantityRole, bool)> = body.contributions().iter().map(|c| (c.quantity, c.conditions[0].holds)).collect();
    assert_eq!(found, [(QuantityRole::Potential, true), (QuantityRole::Flow, false)]);
}

#[test]
fn a_contribution_to_a_branch_from_a_node_to_itself_under_an_if_is_e0241() {
    // §11 rule 10: the two nodes differ, under an `if` as at the top.
    let src = Device::source("if v(p) > 0.0 { i(p, p) +> 1.0; }");
    let err = SourceElaboration::run(&src, "Top").expect_err("a branch (p, p)");
    assert_eq!(SourceElaboration::codes(&err), ["E0241"]);
    let span = err[0].diagnostic.primary.0;
    assert_eq!(&src[span.start..span.end], "i(p, p)");
}

/// Reads the bodies, contributions and children of an elaborated IR.
struct StructureReading;

impl StructureReading {
    /// The names of the bodies of `ir`, in id order.
    fn body_names(ir: &Ir) -> Vec<String> {
        ir.bodies().map(|b| b.name().to_string()).collect()
    }

    /// The body of `ir` named `name`.
    fn body<'a>(ir: &'a Ir, name: &str) -> piperine_ir::Body<'a> {
        ir.bodies().find(|b| b.name() == name).unwrap_or_else(|| panic!("no body {name} among {:?}", StructureReading::body_names(ir)))
    }

    /// The rows of the contributions of body `M`: (quantity, operators of the addends, negations).
    fn rows(ir: &Ir) -> Vec<(QuantityRole, Vec<(piperine_ir::Operator, bool)>)> {
        StructureReading::body(ir, "M").contributions().iter().map(|c| (c.quantity, c.addends.iter().map(|a| (a.operator, a.negated)).collect())).collect()
    }

    /// The node slots of the authored child `name` of the body `body`.
    fn child_slots(ir: &Ir, body: &str, name: &str) -> Vec<piperine_ir::Terminal> {
        let body = ir.bodies().find(|b| b.name() == body).expect("the body");
        body.children().iter().find(|c| c.name == name).expect("the child").nodes.clone()
    }
}

/// The source texts of designs whose devices short nodes or hold charge.
struct StructureSources;

impl StructureSources {
    /// A source whose module `Short(a, b, c)` writes `analog`, placed between `s` and `t` (and a third
    /// node `u` for `c`), in `Top`.
    fn shorted(analog: &str, ends: &str) -> String {
        format!("module Short(a: Electrical, b: Electrical, c: Electrical) {{ k: f64 = 1.0; }}\nanalog for Short {{ {analog} }}\nmodule Top() {{ signal s: Electrical; signal t: Electrical; signal u: Electrical; let m = Short {{ }}({ends}); }}")
    }

    /// A device `M(p, n, in clk: Bit, out r: Bit<f64>)` with `items` in its body and `analog` as its `analog` block.
    fn charge_device(items: &str, analog: &str, digital: &str) -> String {
        format!("module M(p: Electrical, n: Electrical, in clk: Bit, out r: Bit<f64> = 0.0) {{ c: f64 = 1p; {items} }}\nanalog for M {{ {analog} }}\ndigital for M {{ {digital} }}\nmodule Top() {{ signal s: Electrical; signal ck: Bit = false; signal r: Bit<f64>; let m = M {{ }}(s, gnd, ck, r); }}")
    }
}

impl Device {
    /// What elaboration says of `analog` as the body of `Device`: the codes, and the text the first
    /// diagnostic's span covers.
    fn refusal(analog: &str) -> (Vec<String>, String, String) {
        let src = Device::source(analog);
        let err = SourceElaboration::run(&src, "Top").expect_err("the selector rule refuses it");
        let span = err[0].diagnostic.primary.0;
        (SourceElaboration::codes(&err), src[span.start..span.end].to_string(), err[0].diagnostic.message.clone())
    }
}

#[test]
fn a_probe_in_the_selector_of_a_potential_capable_branch_is_e0414() {
    // AS-02 AC 1 (§11 rule 3): a probe selecting a contribution to a branch that has a potential
    // contribution is E0414, naming the branch and the probe, at the selected contribution: on the
    // potential side, on the flow side of the same branch (the G.58 resolution), and through a
    // local the condition reads.
    for analog in [
        "if v(p) > 0.5 { v(p, n) +> 1.0; }",
        "v(p, n) +> 1.0; if v(p) > 0.5 { i(p, n) +> 1.0; }",
        "let hot = v(p) > 0.5; if hot { v(p, n) +> 1.0; }",
        "if en { v(p, n) +> 1.0; } else if v(p) > 0.5 { i(p, n) +> 1.0; }",
    ] {
        let (codes, at, message) = Device::refusal(analog);
        assert_eq!(codes, ["E0414"], "{analog}");
        assert!(at.trim_end_matches(';').ends_with("+> 1.0"), "{analog}: at the contribution, got `{at}`");
        assert!(message.contains("(p, n)") && message.contains("the probe of (p, gnd)"), "{analog}: {message}");
    }
}

#[test]
fn a_probe_reaches_a_selector_through_what_the_block_assigns_and_aggregates() {
    // §11 rule 3: the selector reads the probe through an assigned local, an assignment a probe decides, a part of a tuple, an
    // element, the variant a probe chose and a loop a probe ends
    for analog in [
        "let b = 0.0; if v(p) > 0.5 { b = 1.0; } if b > 0.5 { v(p, n) +> 1.0; }",
        "let b = 0.0; b += v(p); if b > 0.5 { v(p, n) +> 1.0; }",
        "let t = (v(p) > 0.5, 1.0); if t.0 { v(p, n) +> 1.0; }",
        "let t = (0.0, 1.0); t.0 = v(p); if t.0 > 0.5 { v(p, n) +> 1.0; }",
        "let a = [0.0, v(p)]; if a[1] > 0.5 { v(p, n) +> 1.0; }",
        "let o = if v(p) > 0.5 { Some(1.0) } else { None }; if let Some(x) = o { v(p, n) +> 1.0; }",
        "let b = 0.0; while b < v(p) { b += 1.0; } if b > 2.5 { v(p, n) +> 1.0; }",
    ] {
        let (codes, _, message) = Device::refusal(analog);
        assert_eq!(codes, ["E0414"], "{analog}");
        assert!(message.contains("(p, n)") && message.contains("the probe of (p, gnd)"), "{analog}: {message}");
    }
    // a value beside the probe, one the block assigned since and one it assigns later read none: a switch branch
    for analog in [
        "let t = (v(p), now() > 1u); if t.1 { v(p, n) +> 1.0; }",
        "let b = v(p); b = now(); if b > 1u { v(p, n) +> 1.0; }",
        "let b = now(); if b > 1u { v(p, n) +> 1.0; } b = v(p);",
    ] {
        assert_eq!(Device::kinds(&Device::ir(analog)), [BranchKind::Switch], "{analog}");
    }
}

#[test]
fn a_probe_selecting_between_flow_contributions_is_accepted() {
    // §11 rule 3 binds a branch that has a potential contribution: a probe may choose between the
    // flow contributions of a branch that has none, and between the expressions of a potential
    // contribution (§11 rule 5: an `if` on a probe chooses between expressions, never kinds).
    for analog in [
        "if v(p) > 0.5 { i(p, n) +> v(p, n) / 1k; } else { i(p, n) +> v(p, n) / 2k; }",
        "v(p, n) +> if v(p) > 0.5 { 1.0 } else { 2.0 };",
    ] {
        let ir = Device::ir(analog);
        assert!(Device::kinds(&ir).len() == 1, "{analog}");
    }
}

/// A switch `Sw(a, b)` whose kind its param `short` fixes: the params-only selector of §11 rule 3.
const SWITCH: &str = "module Sw(a: Electrical, b: Electrical) { short: f64 = 1.0; }\nanalog for Sw { if short > 0.5 { v(a, b) +> 1.0; } else { i(a, b) +> 0.0; } }\n";

#[test]
fn params_only_selectors_fix_the_kind_and_mark_the_params_structural() {
    // AS-02 AC 3 (§11 rule 3, §8.1.2): every selector depends on `short` only, so the kind is fixed
    // at elaboration (`short` = 1 selects the potential arm: `Potential`, `short` = 0 the flow arm:
    // `Flow`), `short` is structural, and the body is the variant of its value.
    for (short, kind) in [(1.0, BranchKind::Potential), (0.0, BranchKind::Flow)] {
        let src = format!("{SWITCH}module Top() {{ signal s: Electrical; let m = Sw {{ short: {short:?} }}(s, gnd); }}");
        let ir = SourceElaboration::ir(&src, "Top");
        let variant = ir.bodies().find(|b| b.name().starts_with("Sw~short=")).expect("a body of the variant");
        assert_eq!(variant.branches().iter().map(|b| b.kind).collect::<Vec<_>>(), [kind], "short = {short}");
        assert!(variant.params()[0].is_structural(), "`short` is structural");
        assert_eq!(variant.contributions().len(), 1, "only the selected arm is lowered");
        assert!(variant.contributions()[0].conditions.is_empty(), "the folded condition is no condition");
    }
}

#[test]
fn a_match_on_a_param_picks_its_arm_and_makes_the_param_structural() {
    // AS-02 AC 3 (§11 rule 3: the selector is the conjunction of the conditions of the `if` AND
    // `match` arms): a `match` on a param fixes the kind like an `if`, the param is structural and
    // only the selected arm is lowered. `true` selects the potential arm, `false` the flow arm.
    let mode = "module Sw(a: Electrical, b: Electrical) { mode: bool = true; }\nanalog for Sw { match mode { true => { v(a, b) +> 1.0; } _ => { i(a, b) +> 0.0; } } }\n";
    for (value, kind) in [(true, BranchKind::Potential), (false, BranchKind::Flow)] {
        let src = format!("{mode}module Top() {{ signal s: Electrical; let m = Sw {{ mode: {value} }}(s, gnd); }}");
        let ir = SourceElaboration::ir(&src, "Top");
        let variant = ir.bodies().find(|b| b.name().starts_with("Sw~mode=")).expect("a body of the variant");
        assert_eq!(variant.branches().iter().map(|b| b.kind).collect::<Vec<_>>(), [kind], "mode = {value}");
        assert!(variant.params()[0].is_structural(), "`mode` is structural");
        assert_eq!(variant.contributions().len(), 1, "only the selected arm is lowered");
        assert!(variant.contributions()[0].conditions.is_empty(), "the folded match is no condition");
    }
}

#[test]
fn a_match_on_a_probe_stays_a_run_time_selector() {
    // §11 rule 3 / rule 5: a `match` on a probe chooses between the flow contributions of a branch
    // with no potential contribution at run time; nothing folds and both arms are lowered under
    // their conditions.
    let ir = Device::ir("match v(p) > 0.5 { true => { i(p, n) +> 1.0; } _ => { i(p, n) +> 2.0; } }");
    let body = ir.bodies().find(|b| b.name() == "M").expect("M");
    assert_eq!(body.contributions().len(), 2, "both arms are lowered");
    assert!(body.contributions().iter().all(|c| !c.conditions.is_empty()), "each arm sits under its condition");
}

#[test]
fn two_instances_with_different_key_values_get_two_bodies() {
    // One body per distinct value of the key params: two values, two bodies, in request order after
    // every unkeyed body; the same value twice shares one body.
    let src = format!("{SWITCH}module Top() {{ signal s: Electrical; signal t: Electrical; signal u: Electrical;\n let a = Sw {{ short: 1.0 }}(s, gnd); let b = Sw {{ short: 0.0 }}(t, gnd); let c = Sw {{ short: 1.0 }}(u, gnd); }}");
    let ir = SourceElaboration::ir(&src, "Top");
    let names = StructureReading::body_names(&ir);
    assert_eq!(names.iter().filter(|n| n.starts_with("Sw~short=")).count(), 2, "{names:?}");
    assert_eq!(names[0], "Top", "the unkeyed body keeps its id: {names:?}");
    let kinds: Vec<BranchKind> = names.iter().filter(|n| n.starts_with("Sw~")).map(|n| StructureReading::body(&ir, n).branches()[0].kind).collect();
    assert_eq!(kinds, [BranchKind::Potential, BranchKind::Flow]);
    let bodies_of: Vec<&str> = ["Top.a", "Top.b", "Top.c"].iter().map(|p| ir.instance_at(p).expect("an instance").body().name()).collect();
    assert_eq!(bodies_of[0], bodies_of[2]);
    assert_ne!(bodies_of[0], bodies_of[1]);
}

#[test]
fn a_parent_param_feeding_a_key_param_is_a_key() {
    // A param read by the value a placement gives a key param of its child is a key of the same
    // class: `Pair.gate` feeds `Sw.short`, so `gate` is structural and `Pair` has a body per value.
    let src = format!("{SWITCH}module Pair(a: Electrical, b: Electrical) {{ gate: f64 = 1.0; other: f64 = 3.0; let sw = Sw {{ short: gate }}(a, b); }}\nmodule Top() {{ signal s: Electrical; let p = Pair {{ gate: 0.0 }}(s, gnd); }}\n");
    let ir = SourceElaboration::ir(&src, "Top");
    let pair = ir.bodies().find(|b| b.name().starts_with("Pair~")).expect("a keyed Pair");
    let structural: Vec<(&str, bool)> = pair.params().iter().map(|p| (p.name.as_str(), p.is_structural())).collect();
    assert_eq!(structural, [("gate", true), ("other", false)]);
    assert!(pair.name().contains("gate=") && !pair.name().contains("other"), "{}", pair.name());
    assert!(StructureReading::body_names(&ir).iter().any(|n| n.starts_with("Sw~short=")));
}

#[test]
fn a_design_without_key_params_keeps_its_body_ids() {
    // No key param: every body is lowered in first-reach order and keeps its plain name, as before
    // the variants existed.
    let ir = Device::ir("i(p, n) +> v(p, n) / 1k;");
    assert_eq!(StructureReading::body_names(&ir), ["Top", "M"]);
    assert!(ir.bodies().all(|b| b.params().iter().all(|p| !p.is_structural())));
}

#[test]
fn a_fixed_zero_potential_branch_merges_its_nodes() {
    // AS-02 AC 4 (§11 rule 3): `v(a, b) +> 0.0` is a fixed potential branch of the constant zero
    // with no flow read: its nodes merge, so the bound circuit has one node fewer than with
    // `v(a, b) +> 1.0`. A param selector that folds to the zero contribution merges too.
    let merged = SourceElaboration::ir(&StructureSources::shorted("v(a, b) +> 0.0;", "s, t, u"), "Top");
    let driven = SourceElaboration::ir(&StructureSources::shorted("v(a, b) +> 1.0;", "s, t, u"), "Top");
    assert_eq!(merged.nodes().count() + 1, driven.nodes().count());
    let body = StructureReading::body(&merged, "Short");
    assert_eq!(body.merges().len(), 1);
    assert!(body.branches().is_empty(), "the merged branch is no branch");
    let folded = SourceElaboration::ir(&StructureSources::shorted("if k > 0.5 { v(a, b) +> 0.0; } else { v(a, b) +> 1.0; }", "s, t, u"), "Top");
    assert_eq!(folded.nodes().count() + 1, driven.nodes().count(), "the folded arm is the zero");
}

#[test]
fn params_only_selectors_enabling_both_kinds_are_e0415() {
    // §11 rule 2: the selectors depend on `k` only and both are true for `k` = 1, so a potential and
    // a flow contribution are enabled together: E0415 at elaboration, naming the branch.
    let src = StructureSources::shorted("if k > 0.5 { v(a, b) +> 1.0; } if k > 0.5 { i(a, b) +> 1.0; }", "s, t, u");
    let err = SourceElaboration::run(&src, "Top").expect_err("both kinds enabled");
    assert_eq!(SourceElaboration::codes(&err), ["E0415"]);
    assert!(err[0].diagnostic.message.contains("(a, b)"), "{}", err[0].diagnostic.message);
    // With `k` = 0 neither is enabled in the variant: no contribution, no error.
    let none = src.replace("let m = Short { }", "let m = Short { k: 0.0 }");
    SourceElaboration::ir(&none, "Top");
}

#[test]
fn a_zero_potential_branch_whose_flow_is_read_is_not_merged() {
    // §11 rule 3, last bullet: a probed short keeps its flow unknown like any potential source: `i(c)`
    // is driven by the flow of `(a, b)`, so the branch stays and the nodes do not merge.
    let ir = SourceElaboration::ir(&StructureSources::shorted("v(a, b) +> 0.0; i(c, gnd) +> i(a, b);", "s, t, u"), "Top");
    assert!(StructureReading::body(&ir, "Short").merges().is_empty());
    assert_eq!(StructureReading::body(&ir, "Short").branches().len(), 2);
    assert_eq!(ir.nodes().count(), 3);
}

#[test]
fn a_merge_with_ground_binds_the_node_to_ground() {
    // `Short(s, gnd, u)`: merging a node with ground removes the node and binds the instance's port
    // to ground.
    let ir = SourceElaboration::ir(&StructureSources::shorted("v(a, b) +> 0.0;", "s, gnd, u"), "Top");
    assert_eq!(ir.nodes().count(), 2, "`s` is gone, `t` and `u` are left");
    assert!(ir.node_at("Top.s").is_none());
    assert!(ir.is_ground_alias("Top.s"), "the name the author wrote still says what it became: ground");
    assert_eq!(ir.instance_at("Top.m").expect("m").binding(0), Some(piperine_ir::NodeRef::Ground));
}

#[test]
fn a_merged_node_keeps_its_authored_path_as_an_alias_of_its_survivor() {
    // F3 (the navigability rule): `v(a, b) +> 0.0` joins `s` and `t`; both names the author wrote
    // still resolve, to the one node that stands for them.
    let ir = SourceElaboration::ir(&StructureSources::shorted("v(a, b) +> 0.0;", "s, t, u"), "Top");
    let (s, t) = (ir.node_at("Top.s").expect("`s` survives"), ir.node_at("Top.t").expect("`t` is an alias of it"));
    assert_eq!(s.id(), t.id());
    assert!(!ir.is_ground_alias("Top.t"));
    assert_eq!(ir.nodes().count(), 2, "the arena holds `s` and `u` only");
}

#[test]
fn a_body_let_of_ddt_read_as_an_addend_gives_the_inline_rows() {
    // AS-07 AC 3 (§8.2.25): a body `let` that binds the `ddt` of a signal and is read only as an addend is its
    // expression at the read: the same rows as the inline form, a `Ddt` addend and no site.
    let inline = SourceElaboration::ir(&StructureSources::charge_device("signal q: Charge;", "charge(q) +> c * v(p, n); i(p, n) +> ddt(q) + v(p, n) / 1k;", ""), "Top");
    let through = SourceElaboration::ir(&StructureSources::charge_device("signal q: Charge; let rate = ddt(q);", "charge(q) +> c * v(p, n); i(p, n) +> rate + v(p, n) / 1k;", ""), "Top");
    assert_eq!(StructureReading::rows(&through), StructureReading::rows(&inline));
    assert!(StructureReading::body(&through, "M").history_sites().of(HistoryOperator::Derivative).is_empty() && StructureReading::body(&inline, "M").history_sites().of(HistoryOperator::Derivative).is_empty());
    assert_eq!(StructureReading::rows(&inline)[0].1, [(piperine_ir::Operator::Ddt, false), (piperine_ir::Operator::Direct, false)]);
    // Read anywhere else (here also as a factor) it is a site, and the contribution reads its rate.
    let site = SourceElaboration::ir(&StructureSources::charge_device("signal q: Charge; let rate = ddt(q);", "charge(q) +> c * v(p, n); i(p, n) +> 2.0 * rate;", ""), "Top");
    assert_eq!(StructureReading::body(&site, "M").history_sites().of(HistoryOperator::Derivative).len(), 1);
    assert_eq!(StructureReading::rows(&site)[0].1, [(piperine_ir::Operator::Direct, false)]);
}

#[test]
fn a_ddt_read_in_analog_and_in_an_event_is_one_site() {
    // AS-07 AC 4 (§8.3.3): `let dv = ddt(p)` read in the `analog` block and in a reaction is one
    // instance: one derivative site whose rate both reads name.
    let src = StructureSources::charge_device("let dv = ddt(p);", "i(p, n) +> 2.0 * dv;", "on clk.rise() { r <- dv; }");
    let ir = SourceElaboration::ir(&src, "Top");
    assert_eq!(StructureReading::body(&ir, "M").history_sites().of(HistoryOperator::Derivative).len(), 1);
}

#[test]
fn a_ddt_feedback_through_its_own_result_is_e0353() {
    // §8.3.6: a result that depends directly on its input makes `let y = Twice(y)` a cycle with no
    // unknown: E0353 naming `y`, before elaboration (the name is kept, older ledgers cite it).
    let design = SourceElaboration::design("module Twice(x: f64) -> f64 { 2.0 * x }\nmodule Top() { let y = Twice(y); }");
    let found = piperine_language::types::Types::check(&design, "Top").expect_err("a feedback");
    assert_eq!(SourceElaboration::codes(&found), ["E0353"]);
}

#[test]
fn a_limit_in_a_closure_is_a_site_of_the_body() {
    // §14.7.6: `limit` places nothing, so a closure and a `fn` may call it; the call is expanded where it stands, one site of the
    // body for each call, and a closure called twice limits twice.
    let sites = |statements: &str| {
        let ir = SourceElaboration::ir(&Device::source(statements), "Top");
        StructureReading::body(&ir, "M").limits().iter().map(|site| site.enabled.is_some()).collect::<Vec<bool>>()
    };
    assert_eq!(sites("let bounded = || limit(p, |n, o| n, b: n); i(p, n) +> bounded();"), [false]);
    assert_eq!(sites("let bounded = || limit(p, |n, o| n, b: n); i(p, n) +> bounded() + 2.0 * bounded();"), [false, false]);
    assert_eq!(sites("let bounded = || limit(p, |n, o| n, b: n); if v(p, n) > 0.0 { i(p, n) +> bounded(); }"), [true]);
}

#[test]
fn an_override_of_a_key_param_lowers_its_variant() {
    // AS-15 AC 1 (design mechanism 4): the host's before-run binding `Top.m.short = 0` of the key
    // param `short` selects the variant of that value at that instance, whatever its default: the body
    // is `Sw~short=0.0` with a flow branch and the instance holds 0. A binding of a param that is no key
    // is ignored by the elaborator, and a relative path names the same instance.
    use piperine_language::elaboration::{Elaborator, StructuralOverrides};
    let src = format!("{SWITCH}module Top() {{ signal s: Electrical; let m = Sw {{ }}(s, gnd); }}");
    let design = SourceElaboration::design(&src);
    for entry in ["Top.m.short", "m.short"] {
        let ir = Elaborator::new(&design).run_with("Top", &StructuralOverrides::new(&[(entry.to_string(), 0.0)])).expect("elaborates");
        let m = ir.instance_at("Top.m").expect("m");
        assert_eq!(m.body().name(), "Sw~short=0.0", "{entry}");
        assert_eq!(m.body().branches()[0].kind, BranchKind::Flow, "{entry}");
        assert_eq!(m.param(0), Some(&piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(0.0))), "{entry}");
    }
    let plain = Elaborator::new(&design).run_with("Top", &StructuralOverrides::new(&[("Top.m.nothing".to_string(), 0.0)])).expect("elaborates");
    assert_eq!(plain.instance_at("Top.m").expect("m").body().name(), "Sw~short=1.0", "the default variant: the binding names no key param");
    assert_eq!(StructureReading::body_names(&Elaborator::new(&design).run("Top").expect("elaborates")), StructureReading::body_names(&plain));
}

/// A module whose key params are composite: `Mid` places one `Cell` for each of `law.parts[1]`, their `g` twice `law.k`, and one more when
/// `extra` holds a value.
struct KeyLeaves;

impl KeyLeaves {
    const SOURCE: &'static str = "#[derive(Repr)]\nstruct Law { k: f64, parts: [i8; 2] }\n\
        module Cell(a: Electrical, b: Electrical) { g: f64 = 1.0; }\n\
        module Mid(a: Electrical, b: Electrical) {\n    law: Law = Law { k: 1.0, parts: [7, 1] };\n    extra: Option<f64>;\n    twice: f64 = 2.0 * law.k;\n    \
        for n in 0..(if extra.is_some() { 1 } else { 0 }) { let more = Cell(a, b); }\n    \
        for n in 0..(law.parts[1] as usize) { let cell = Cell(a, b) { g: twice }; }\n}\n\
        module Top() { signal s: Electrical; let m = Mid(s, gnd); }\n";

    /// The IR of the design with the numbers `numbers` and then the texts `texts` bound before the run, or the codes and messages.
    fn elaborated(numbers: &[(&str, f64)], texts: &[(&str, &str)]) -> Result<Ir, Vec<(String, String)>> {
        use piperine_language::elaboration::{Elaborator, StructuralOverrides};
        let numbers: Vec<(String, f64)> = numbers.iter().map(|(entry, value)| (entry.to_string(), *value)).collect();
        let texts: Vec<(String, String)> = texts.iter().map(|(entry, text)| (entry.to_string(), text.to_string())).collect();
        let design = SourceElaboration::design(KeyLeaves::SOURCE);
        let elaborated = Elaborator::new(&design).run_with("Top", &StructuralOverrides::new(&numbers).with_values(&texts));
        elaborated.map_err(|found| found.iter().map(|diagnostic| (diagnostic.diagnostic.code.to_string(), diagnostic.diagnostic.message.clone())).collect())
    }

    /// The `g` of each `Cell` placed, in placement order.
    fn cells(numbers: &[(&str, f64)], texts: &[(&str, &str)]) -> Vec<piperine_ir::TypeConstant> {
        let ir = KeyLeaves::elaborated(numbers, texts).unwrap_or_else(|found| panic!("{numbers:?} {texts:?}: {found:?}"));
        ir.instances().filter(|instance| instance.body().name().starts_with("Cell")).map(|instance| *instance.param(0).expect("g")).collect()
    }
}

#[test]
fn a_leaf_of_a_key_param_is_bound_before_the_body_is_selected() {
    // §23.1 rules 2 and 3: a host value of a param that selects the body is an elaboration input, one leaf of it as the whole. The
    // `for` reads `law.parts[1]` and the default of `twice` reads `law.k`; the other leaves keep what the source gave.
    let cells = |count: usize, g: f64| vec![piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(g)); count];
    assert_eq!(KeyLeaves::cells(&[], &[]), cells(1, 2.0), "as written");
    for entry in ["Top.m.law.parts[1]", "m.law.parts[1]"] {
        assert_eq!(KeyLeaves::cells(&[(entry, 3.0)], &[]), cells(3, 2.0), "{entry}, a number");
        assert_eq!(KeyLeaves::cells(&[], &[(entry, "3")]), cells(3, 2.0), "{entry}, a text");
    }
    assert_eq!(KeyLeaves::cells(&[("Top.m.law.k", 4.0)], &[]), cells(1, 8.0), "a default reads the leaf");
    assert_eq!(KeyLeaves::cells(&[("Top.m.law.k", 4.0)], &[("Top.m.law.parts[1]", "2")]), cells(2, 8.0), "two leaves");
    assert_eq!(KeyLeaves::cells(&[("Top.m.law.parts[1]", 2.0), ("Top.m.law.parts[1]", 3.0)], &[]), cells(3, 2.0), "the last value of a leaf is the one");
    assert_eq!(KeyLeaves::cells(&[("Top.m.law.parts[0]", 3.0)], &[]), cells(1, 2.0), "an element the structure does not read");
}

#[test]
fn a_leaf_of_a_key_param_that_cannot_be_read_is_refused_by_name() {
    // §23.1: a path that names no leaf is `E0801`, a value the leaf's type does not hold is `E0802`, and so is a leaf of the variant an
    // `Option` holds, which has no value of its own while the design is elaborated. None is dropped.
    let wrong = [
        ("Top.m.law.parts[2]", "3", "E0801"),
        ("Top.m.law.lost", "3", "E0801"),
        ("Top.m.law.parts[1]", "1.5", "E0802"),
        ("Top.m.law.parts[1]", "200", "E0802"),
        ("Top.m.law.k", "much", "E0802"),
        ("Top.m.extra.Some.0", "3", "E0802"),
    ];
    for (entry, text, code) in wrong {
        let found = KeyLeaves::elaborated(&[], &[(entry, text)]).err().unwrap_or_else(|| panic!("{entry}={text}: accepted"));
        assert!(found.iter().any(|(given, message)| given == code && message.contains(entry)), "{entry}={text}: {code}, found {found:?}");
    }
}

#[test]
fn the_section_18_diode_type_checks_with_its_option_param() {
    // AS-05 AC 3 and 4 (Q2), params-and-io PI-03 (GAPS L28 closed): the section 18 `Diode` as the spec writes it has
    // `rs: Option<f64>`, an `Option` param, and a `match` over it in `analog`; it type checks and elaborates.
    let src = "module Diode(a: Electrical, k: Electrical) {\n    is: f64 = 1e-14 where is > 0.0;\n    rs: Option<f64>;\n    signal ai: Electrical;\n}\nanalog for Diode {\n    match rs {\n        Some(r) => { i(a, ai) +> v(a, ai) / r; }\n        None    => { v(a, ai) +> 0.0; }\n    }\n    i(ai, k) +> is * (v(ai, k) / vt(300.15)).exp();\n}\nmodule Top() { signal s: Electrical; let d = Diode { rs: Some(100.0) }(s, gnd); }";
    SourceElaboration::ir(src, "Top");
}

#[test]
fn a_payload_enum_param_elaborates() {
    // PI-02, §8.1.15 ("a param's type is a value type"): an enum whose variants carry fields is a param type too (it was `P0001`
    // naming the enum, CV round 2 finding 10, until params-and-io T30); its default and its binding fold to the variant.
    let src = "#[derive(Repr)]\nenum Kind { X(u8), Y }\nmodule Child(o: Electrical) { k: Kind = Kind::Y; }\nmodule Top() { signal s: Electrical; let c = Child(s) { k: Kind::X(3) }; let d = Child(s); }";
    SourceElaboration::ir(src, "Top");
}

/// The `Lag` case: a result that reads its own node, hoisted into each body that places it.
const LAG: &str = "module Lag(x: f64) -> f64 { tau: f64 = 1m; signal y: State; potential(y) }\nanalog for Lag { flow(y) +> tau * ddt(y) + potential(y) - x; }\n";

#[test]
fn two_placements_with_equal_arguments_are_two_instances() {
    // AS-09 AC 3 (§8.3.3): two placements written the same make two instances, each with its own node
    // (`Lag#[0].y` and `Lag#[1].y`) and its own equation, not one memoized by its arguments.
    let src = format!("{LAG}module Top() {{ signal a: Electrical; signal o: Electrical; }}\nanalog for Top {{ v(o) +> Lag(v(a)) + Lag(v(a)); }}");
    let ir = SourceElaboration::ir(&src, "Top");
    let top = StructureReading::body(&ir, "Top");
    let names: Vec<&str> = top.nodes().iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["a", "o", "Lag#[0].y", "Lag#[1].y"], "one node per placement, after the body's own");
    assert_eq!(top.hoisted().iter().map(|h| h.name.as_str()).collect::<Vec<_>>(), ["Lag#[0]", "Lag#[1]"]);
    assert_eq!(top.contributions().len(), 3, "the body's potential and one flow row per instance");
}

/// The sources of the three tests below: `Gate` lists the value input `s` that its selectors read.
struct GateSource;

impl GateSource {
    /// `Gate(a, s: f64)` with the `analog` block `analog`, placed in a `Top` as `Gate(a, {value})`.
    fn placed(analog: &str, value: &str) -> String {
        format!("module Gate(a: Electrical, s: f64) {{}}\nanalog for Gate {{ {analog} }}\nmodule Top() {{ k: f64 = 1.0; signal a: Electrical; signal b: Electrical; let g = Gate(a, {value}); }}")
    }

    /// The single `E0324` that elaborating `src` gives, at the type of `s`.
    fn assert_e0324_at_the_value_input(src: &str) {
        let err = SourceElaboration::run(src, "Top").expect_err("a value type in the list of a module with no result");
        assert_eq!(SourceElaboration::codes(&err), ["E0324"], "{err:?}");
        let span = err[0].diagnostic.span();
        assert_eq!(&src[span.start..span.end], "f64");
        assert!(err[0].diagnostic.message.contains("`s`"), "{}", err[0].diagnostic.message);
    }
}

#[test]
fn a_selector_read_through_a_value_input_of_a_device_is_e0324() {
    // AS-02 AC 2 (§11 rule 3, §8.3.9), re-pinned by CALL-06 AC 1: the selector of `Gate` read its value input `s` and was judged per
    // placement (`E0414` for a probe, the variant of the param's value otherwise). A module with no result lists carriers only, so
    // `Gate(a, s: f64)` is `E0324` at the type of `s` whatever it is given; the variants by value (`Gate~s=`) return with the
    // operand of a module with a result (phase 7).
    let analog = "if s > 0.5 { v(a) +> 1.0; } else { i(a, gnd) +> 0.0; }";
    GateSource::assert_e0324_at_the_value_input(&GateSource::placed(analog, "v(b)"));
    GateSource::assert_e0324_at_the_value_input(&GateSource::placed(analog, "k"));
}

#[test]
fn both_kinds_enabled_through_a_value_input_of_a_device_are_e0324() {
    // AS-02 AC 5 through AC 2, re-pinned by CALL-06 AC 1: the two selectors of `Gate` read `s`, bound to the param `k`, were
    // `E0415` at elaboration; the device that lists `s: f64` is `E0324` first, with `k` = 1 or 0.
    let analog = "if s > 0.5 { v(a) +> 1.0; } if s > 0.5 { i(a, gnd) +> 1m; }";
    let src = GateSource::placed(analog, "k");
    GateSource::assert_e0324_at_the_value_input(&src);
    GateSource::assert_e0324_at_the_value_input(&src.replace("k: f64 = 1.0", "k: f64 = 0.0"));
}

#[test]
fn a_zero_potential_enabled_through_a_value_input_of_a_device_is_e0324() {
    // AS-02 AC 4 through AC 2, re-pinned by CALL-06 AC 1: the zero potential `Gate` held when its value input selected it merged
    // the node with ground in the variant of `Gate` that value selects; a device that lists `s: f64` is `E0324` instead.
    let analog = "if s > 0.5 { v(a) +> 0.0; } else { v(a) +> 1.0; }";
    GateSource::assert_e0324_at_the_value_input(&GateSource::placed(analog, "k"));
}

#[test]
fn the_standard_library_idt_is_the_generic_module_at_its_default_nature() {
    // AS-05 AC 1 (Q2), generics T71: the stdlib `idt` of section 22.2.8 is generic (`idt<S: Conservative = State>`) and is
    // placed at its default nature: its `signal y: S` is a node of `State` hoisted into the placing body
    let src = "module Top() { signal o: Electrical; }\nanalog for Top { v(o) +> idt(1.0, 0.0); }";
    let ir = SourceElaboration::ir(src, "Top");
    let top = ir.bodies().find(|b| b.name() == "Top").expect("the body Top");
    assert!(top.nodes().iter().any(|node| node.name.contains("idt#[0].y")), "the integral's node is hoisted: {:?}", top.nodes().iter().map(|n| &n.name).collect::<Vec<_>>());
    let state = ir.natures().find(|nature| nature.name() == "State");
    assert!(state.is_some(), "the nature `State` is the node's");
}

#[test]
fn the_water_model_places_idt_and_reads_the_flow_probe() {
    // AS-05 AC 2 (Q2), generics T71: `Water` of Part IV section 13 reads `idt::<Heat>`, an instance of the generic module at
    // a nature the model declares. The generic placement is typed and lowered; `pwr(t)`, the flow of a flow branch read as a
    // value, is the sum of the contributions to it
    let src = "#[derive(Repr, PartialEq)]\nenum Phase { Liquid, Boiling, Vapor }\nstruct Energy; nature Heat; impl Potential<Energy> for Heat { const UNITS: str = \"J\"; const ABSTOL: f64 = 1m; } impl Flow<Power> for Heat { const UNITS: str = \"W\"; const ABSTOL: f64 = 1n; } fn joules<N: Potential<Energy>>(a: N, b: Option<N>) -> f64 { potential(a, b) }\nmodule Water(t: Thermal) {\n    mass: f64 = 1.0;\n    hv: f64 = 2.26M;\n    pub signal phase: Bit<Phase> = Phase::Liquid;\n    let ph = phase;\n    let absorbed = idt::<Heat>(pwr(t), 0.0, reset: ph != Phase::Boiling);\n}\nmodule Top() { signal t: Thermal; let w = Water(t); }";
    SourceElaboration::run(src, "Top").expect("the model elaborates: the flow of `t` is the sum of its contributions, here none");
}

#[test]
fn a_param_value_let_may_read_another_let() {
    // AS-12 AC 2 (§8.1.19): `b` reads `a`, which reads the param `r`: the placement's param value is the
    // chain over `r`, an expression the host's derive plan recomputes (`ChildValue::Expression`), and the
    // instance holds its value for r = 2.0: b = (2.0 * 3.0) + 1.0 = 7.0.
    let src = "module Leaf() { c: f64 = 1.0; }\nmodule Top() { r: f64 = 2.0; let a = r * 3.0; let b = a + 1.0; let leaf = Leaf { c: b }(); }";
    let ir = SourceElaboration::ir(src, "Top");
    let top = ir.bodies().find(|b| b.name() == "Top").expect("the body Top");
    assert!(matches!(top.child_params(0), [(0, piperine_ir::ChildValue::Expression(_))]), "the value is an expression over the param: {:?}", top.child_params(0));
    let leaf = ir.instances().find(|i| i.path() == "Top.leaf").expect("the instance Top.leaf");
    assert_eq!(leaf.params(), [piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(7.0))], "the instance holds the value for r = 2.0");
}

#[test]
fn a_param_value_let_that_reads_a_probe_is_e0321() {
    // AS-12 AC 3 (§8.1.19): a `let` used as a param value that reads a probe, a carrier or the environment
    // has no value at elaboration: the code of row 8 of T1 at the use. Re-pinned: the judge says it at the value with the chain that
    // sets its stage, and not with the words of the old check (`the `let` `p``, `a probe`): a probe, a carrier and an instance are
    // `E0321`, and the `analysis`-stage read `temperature()` is `E0323`.
    for (let_, code, reads) in [("let p = v(a);", "E0321", "`potential`"), ("let p = temperature().unwrap_or(1.0);", "E0323", "`temperature`"), ("let p = k;", "E0321", "`k`"), ("let p = Lag(1.0);", "E0321", "`Lag`")] {
        let lag = "module Lag(x: f64) -> f64 { signal y: State; potential(y) }\nanalog for Lag { flow(y) +> ddt(y) + potential(y) - x; }\n";
        let src = format!("{lag}module Leaf() {{ c: f64 = 1.0; }}\nmodule Mid(a: Electrical) {{ signal k: Bit<f64> = 0.0; {let_} let leaf = Leaf {{ c: p }}(); }}\nmodule Top() {{ signal a: Electrical; let m = Mid(a); }}");
        let err = SourceElaboration::run(&src, "Top").expect_err("the value has no constant");
        assert_eq!(SourceElaboration::codes(&err), [code], "{let_}: {:?}", err.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        let message = &err[0].diagnostic.message;
        assert!(message.contains("a bound param value admits at most `param`") && message.contains("row 8"), "{let_}: the position: {message}");
        assert!(message.contains(reads), "{let_}: it says what the value reads ({reads}): {message}");
    }
}

#[test]
fn a_childs_own_signal_is_bound_to_own_in_the_authored_child() {
    // AS-16 AC 1 (S4, Q1): `Leaf` has the port `a` (slot 0, the parent's `s`) and its own `signal x`
    // (slot 1): the authored child names its own node `own1`, never ground.
    let ir = SourceElaboration::ir("module Leaf(a: Electrical) { signal x: Electrical; }\nmodule Top() { signal s: Electrical; let leaf = Leaf(s); }", "Top");
    assert_eq!(StructureReading::child_slots(&ir, "Top", "leaf"), [piperine_ir::Terminal::Node(0), piperine_ir::Terminal::Own(1)]);
    // A node the child's body gains from a hoisted placement is its own too: the slot after the signal.
    let ir = SourceElaboration::ir("module Gate() { x: f64 = 1.0; signal y: Electrical; }\nanalog for Gate { v(y) +> x; }\nmodule Leaf(a: Electrical) { signal x: Electrical; let g = Gate(); }\nmodule Top() { signal s: Electrical; let leaf = Leaf(s); }", "Top");
    let slots = StructureReading::child_slots(&ir, "Top", "leaf");
    assert_eq!(slots[0], piperine_ir::Terminal::Node(0));
    assert!(slots[1..].iter().enumerate().all(|(i, t)| *t == piperine_ir::Terminal::Own(i as u32 + 1)), "every slot after the port is own: {slots:?}");
}

#[test]
fn a_node_a_child_reaches_into_a_grandchild_is_named_own_too() {
    // AS-16 AC 1 (S4): `Mid` loads the `pub` node `g.x` of its child `Leaf` (a reached node, slot 1
    // of `Mid`'s body after the port): the authored `mid` names it `own1`, never ground, and the IR
    // still passes the check.
    let src = "module Leaf(a: Electrical) { pub signal x: Electrical; }\nanalog for Leaf { v(x) +> v(a); }\nmodule Mid(a: Electrical) { let g = Leaf(a); }\nanalog for Mid { i(g.x, gnd) +> v(g.x) / 1k; }\nmodule Top() { signal s: Electrical; let mid = Mid(s); }";
    let ir = SourceElaboration::ir(src, "Top");
    assert_eq!(StructureReading::child_slots(&ir, "Top", "mid"), [piperine_ir::Terminal::Node(0), piperine_ir::Terminal::Own(1)]);
    assert_eq!(ir.check(), vec![], "the check passes");
}

#[test]
fn a_design_with_own_terminals_passes_check() {
    // AS-16 AC 2 and 3: the IR of a design whose child has an own signal passes `Ir::check`, and its
    // printed text shows the own node by name where it showed ground.
    let ir = SourceElaboration::ir("module Leaf(a: Electrical) { signal x: Electrical; }\nmodule Top() { signal s: Electrical; let leaf = Leaf(s); }", "Top");
    assert_eq!(ir.check(), vec![], "the check passes");
    let text = ir.to_string();
    assert!(text.contains("child leaf: Leaf  nodes (s, own:x)"), "{text}");
}

#[test]
fn an_array_of_nodes_written_in_place_fills_an_array_port() {
    // SM-19, §8.1.10: `Pair([a, b])` connects element 0 of the port to `a` and element 1 to `b`, as the array signal `[a, b]` would
    let pair = "module Pair(c: [Electrical; 2]) { }\n";
    let written = SourceElaboration::ir(&format!("{pair}module Top() {{ signal a: Electrical; signal b: Electrical; let p = Pair([a, b]); }}"), "Top");
    let slots = StructureReading::child_slots(&written, "Top", "p");
    assert_eq!(slots.len(), 2, "one slot per element: {slots:?}");
    assert_ne!(slots[0], slots[1], "the two elements are two nodes");
    use piperine_ir::Terminal::Node;
    assert_eq!(slots, vec![Node(0), Node(1)], "`a` then `b`, in order");
    let ground = SourceElaboration::ir(&format!("{pair}module Top() {{ signal a: Electrical; let p = Pair([a, gnd]); }}"), "Top");
    assert_eq!(StructureReading::child_slots(&ground, "Top", "p")[1], piperine_ir::Terminal::Ground, "`gnd` is an element");
}

/// C174: a recursion whose body makes structure (it is inlined where it stands, taking a handle) and whose
/// depth is read from a probe is `E0126` naming the function.
#[test]
fn eval07_ac4_recursion_s_body_makes_structure_depth_not() {
    let items = "fn again(x: Electrical, n: u8) -> f64 { if n == 0 { v(x) } else { again(x, n - 1) } }";
    let src = format!("{items}\nmodule Top() {{ signal o: Electrical; signal a: Electrical; }}\nanalog for Top {{ v(o) +> again(a, v(a) as u8); }}\n");
    let found = SourceElaboration::run(&src, "Top").expect_err("a recursion that makes structure to an unknown depth");
    assert!(found.iter().any(|d| d.diagnostic.code == "E0126" && d.diagnostic.message.contains("`again`")), "{:?}", found.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect::<Vec<_>>());
}

/// The sources of the unrolling rule.
struct LoopSource;

impl LoopSource {
    /// `Top` with an output node `o`, the discrete carrier `n` and `analog` as its `analog` block, a module `Gain` with a result
    /// declared before it.
    fn analog(analog: &str) -> String {
        format!("module Gain(x: f64) -> f64 {{ x * 2.0 }}\nmodule Top() {{ signal o: Electrical; signal n: Bit<u8> = 2; }}\nanalog for Top {{ {analog} }}")
    }

    /// The diagnostic codes of `src`, which `Top` must refuse.
    fn codes(src: &str) -> Vec<String> {
        SourceElaboration::codes(&SourceElaboration::run(src, "Top").expect_err("a loop that adds structure with no `const` trip count"))
    }
}

#[test]
fn elab04_ac1_trip_count_loop_whose_body_places_contributes() {
    // ELAB-04 AC 1: a trip count later than `const` is `E0416` where the body contributes or places, `E0340` in generation
    let contributes = LoopSource::analog("for k in 0..(v(o) as u8) { i(o) +> 1.0; }");
    assert_eq!(LoopSource::codes(&contributes), ["E0416"]);
    let places = LoopSource::analog("let s = 0.0; for k in 0..n { s = s + Gain(v(o)); } i(o) +> s;");
    assert_eq!(LoopSource::codes(&places), ["E0416"]);
    let site = LoopSource::analog("let s = 0.0; for k in 0..n { s = s + ddt(o); } i(o) +> s;");
    assert_eq!(LoopSource::codes(&site), ["E0416"]);
    let generation = "module Top() { signal n: Bit<u8> = 2; for k in 0..n { signal each: Electrical; } }";
    assert_eq!(LoopSource::codes(generation), ["E0340"]);
}

#[test]
fn elab04_ac2_trip_count_such_loop_reads_param_elaborate() {
    // ELAB-04 AC 2: a trip count that reads a param elaborates, one copy per iteration, and the param is structural
    let top = "module Top() { signal s: Electrical; let m = M { trips: 3 }(s); }";
    for analog in ["for k in 0..trips { i(o) +> 1.0; }", "let s = 0.0; for k in 0..trips { s = s + ddt(o); } i(o) +> s;"] {
        let src = format!("module M(o: Electrical) {{ trips: u8 = 2; }}\nanalog for M {{ {analog} }}\n{top}");
        let ir = SourceElaboration::ir(&src, "Top");
        let body = ir.bodies().find(|body| body.name().starts_with("M")).expect("a body of M");
        assert!(body.params()[0].is_structural(), "{analog}: `trips` is structural");
        assert!(!ir.print_structural().contains("for k in"), "{analog}: the loop is unrolled\n{}", ir.print_structural());
    }
    // one contribution per iteration, and one site per iteration
    let src = format!("module M(o: Electrical) {{ trips: u8 = 2; }}\nanalog for M {{ for k in 0..trips {{ i(o) +> 1.0; }} }}\n{top}");
    assert_eq!(SourceElaboration::ir(&src, "Top").print_structural().matches(" +> ").count(), 3);
}

#[test]
fn elab04_ac3_loop_s_body_places_nothing_contributes_nothing() {
    // ELAB-04 AC 3: a loop whose body places nothing, contributes nothing and declares no item is a run-time loop, whatever
    // its bounds: a param bound stays settable, and a bound a carrier or a probe gives is accepted
    for bound in ["trips", "n", "(v(o) as u8)"] {
        let src = format!("module M(o: Electrical) {{ trips: u8 = 2; signal n: Bit<u8> = 2; }}\nanalog for M {{ let s = 0.0; for k in 0..{bound} {{ s = s + v(o); }} i(o) +> s; }}\nmodule Top() {{ signal s: Electrical; let m = M {{ }}(s); }}");
        let ir = SourceElaboration::ir(&src, "Top");
        let body = ir.bodies().find(|body| body.name().starts_with("M")).expect("a body of M");
        assert!(!body.params()[0].is_structural(), "{bound}: `trips` stays settable");
        assert!(ir.print_structural().contains("for k in"), "{bound}: the loop stays\n{}", ir.print_structural());
    }
}

/// Sources whose `analog` block or body chooses, by a condition, what is placed.
struct ChosenPlacement;

impl ChosenPlacement {
    /// The names of the placements hoisted into `Top`, whose `analog` block is `analog`.
    fn hoisted(analog: &str) -> Vec<String> {
        let src = format!(
            "const WIDE: bool = true;\nconst NARROW: bool = false;\nconst MODE: u8 = 1;\nmodule Gain(x: f64) -> f64 {{ signal y: State; potential(y) }}\nanalog for Gain {{ flow(y) +> potential(y) - x * 2.0; }}\nmodule Top() {{ signal o: Electrical; signal a: Electrical; }}\nanalog for Top {{ {analog} }}"
        );
        let ir = SourceElaboration::ir(&src, "Top");
        let top = ir.bodies().find(|body| body.name() == "Top").expect("the body Top");
        top.hoisted().iter().map(|hoisted| hoisted.name.clone()).collect()
    }
}

#[test]
fn eval03_ac2_condition_match_whose_arm_makes_structure_has() {
    // EVAL-03 AC 2, §8.3.14: a `const` condition of an `if` or a `match` whose arm makes structure is reduced, and the arm it
    // does not take places nothing; a later condition reduces nothing and every arm exists
    assert_eq!(ChosenPlacement::hoisted("let y = if WIDE { Gain(v(a)) } else { Gain(v(o)) }; v(o) +> y;"), ["Gain#[0]"]);
    assert_eq!(ChosenPlacement::hoisted("let y = if NARROW { Gain(v(a)) } else { Gain(v(o)) }; v(o) +> y;"), ["Gain#[1]"]);
    assert_eq!(ChosenPlacement::hoisted("let y = match MODE { 0 => Gain(v(a)), _ => Gain(v(o)) }; v(o) +> y;"), ["Gain#[1]"]);
    assert_eq!(ChosenPlacement::hoisted("let y = if v(a) > 0.0 { Gain(v(a)) } else { Gain(v(o)) }; v(o) +> y;"), ["Gain#[0]", "Gain#[1]"]);
    // a module placed in the body of `Top`: one child, of the arm the constant takes
    let src = "const WIDE: bool = true;\nmodule Leaf(p: Electrical) {}\nmodule Top() { signal a: Electrical; signal b: Electrical; let m = if WIDE { Leaf(a) } else { Leaf(b) }; }";
    let ir = SourceElaboration::ir(src, "Top");
    let top = ir.bodies().find(|body| body.name() == "Top").expect("the body Top");
    assert_eq!(top.children().len(), 1, "{}", ir.print_structural());
}

#[test]
fn a_param_feeds_a_key_param_through_any_expression() {
    // T896 (fault F5; §8.1.2, §8.1.19): the value given to a param that fixes structure is any expression over params, and every param
    // it reads is structural whatever form reads it: a `let`, a chain of them, a pattern, an `if`, a `match`, a block, a call.
    // `count` is 3 each time, so `Lump` places itself down to index 3 and no further
    let lump = "module Lump(p: Electrical) { index: u32; count: u32; if index < count { let rest = Lump(p) { index: index + 1, count: count }; } }\n\
                analog for Lump { i(p) +> v(p); }\n\
                fn same(x: u32) -> u32 { x }\n";
    let forms = [
        ("let lumps = n;", "lumps", "n"),
        ("let given = n; let lumps = given;", "lumps", "n"),
        ("let (lumps, other) = (n, 1.0);", "lumps", "n"),
        ("", "if k < 2.0 { 3 } else { 5 }", "k"),
        ("let chosen = if k < 2.0 { 3u32 } else { 5u32 };", "chosen", "k"),
        ("", "match n { 3 => 3, _ => 5 }", "n"),
        ("", "{ let held = n; held }", "n"),
        ("let lumps = n;", "same(lumps)", "n"),
    ];
    for (lets, count, read) in forms {
        let source = format!("{lump}module M(p: Electrical) {{ n: u32 = 3; k: f64 = 1.5; {lets} let first = Lump(p) {{ index: 1, count: {count} }}; }}\nmodule Top() {{ signal p: Electrical; let d = M(p); }}\n");
        let ir = SourceElaboration::ir(&source, "Top");
        assert_eq!(ir.check(), vec![], "{ir}");
        assert!(ir.instance_at("Top.d.first.rest.rest").is_some(), "`{lets}` `{count}` places the third");
        assert!(ir.instance_at("Top.d.first.rest.rest.rest").is_none(), "`{lets}` `{count}` places no fourth");
        let body = ir.instance_at("Top.d").expect("Top.d").body();
        let structural: Vec<&str> = body.params().iter().filter(|param| param.is_structural()).map(|param| param.name.as_str()).collect();
        assert_eq!(structural, [read], "`{lets}` `{count}`");
    }

    // the same in a generic module, whose instance is one body for each value of the param (§8.1.2, §8.2.7)
    let source = format!("{lump}module M<const N: u32>(p: Electrical) {{ n: u32 = N; deep: bool = true; let lumps = n; if deep {{ let first = Lump(p) {{ index: 1, count: lumps }}; }} }}\nmodule Top() {{ signal p: Electrical; let d = M::<3>(p); let flat = M::<3>(p) {{ deep: false }}; }}\n");
    let ir = SourceElaboration::ir(&source, "Top");
    assert_eq!(ir.check(), vec![], "{ir}");
    assert!(ir.instance_at("Top.d.first.rest.rest").is_some() && ir.instance_at("Top.d.first.rest.rest.rest").is_none(), "three deep");
    assert!(ir.instance_at("Top.flat").is_some() && ir.instance_at("Top.flat.first").is_none(), "`deep: false` places none");
}

#[test]
fn a_selector_that_reads_params_through_a_let_fixes_the_kind() {
    // T896 (§11 rule 3): a selector over a body `let` of params, or an `if` over them, depends on params only, so it fixes the kind
    // of the branch as the param itself does: 1.0 selects the potential arm, 0.0 the flow arm
    for (body, selector) in [("let closed = short > 0.5;", "closed"), ("", "if short > 0.5 { true } else { false }")] {
        for (short, kind) in [(1.0, BranchKind::Potential), (0.0, BranchKind::Flow)] {
            let source = format!("module Sw(a: Electrical, b: Electrical) {{ short: f64 = 1.0; {body} }}\nanalog for Sw {{ if ({selector}) {{ v(a, b) +> 1.0; }} else {{ i(a, b) +> 0.0; }} }}\nmodule Top() {{ signal s: Electrical; let m = Sw {{ short: {short:?} }}(s, gnd); }}");
            let ir = SourceElaboration::ir(&source, "Top");
            let variant = ir.bodies().find(|b| b.name().starts_with("Sw~short=")).expect("a body of the variant");
            assert_eq!(variant.branches().iter().map(|b| b.kind).collect::<Vec<_>>(), [kind], "`{selector}` with short = {short}");
            assert!(variant.params()[0].is_structural(), "`short` is structural");
        }
    }
}

#[test]
fn an_unrolled_loop_over_a_range_wider_than_64_bits_names_its_count_past_the_bound() {
    // §1 rule 11: 2^30 iterations are more than 2^24, whatever the type of the bounds
    for (range, count) in [("0u128..(1u128 << 30)", "1073741824"), ("0u128..=(1u128 << 30)", "1073741825"), ("0..(1 << 30)", "1073741824")] {
        let (codes, _, message) = Device::refusal(&format!("for k in {range} {{ i(p, n) +> 0.0; }}"));
        assert_eq!(codes, ["E0104"], "{range}");
        assert!(message.contains(count), "{range}: {message}");
    }
}

/// Modules whose key params have defaults: each selects the kind of a branch, so a value a host gives one is an elaboration input.
const HOST_KEYS: &str = "module Count(a: Electrical, b: Electrical) { n: u8 = 1; }\nanalog for Count { if n > 0 { v(a, b) +> 1.0; } else { i(a, b) +> 0.0; } }\n\
    module Flag(a: Electrical, b: Electrical) { closed: bool = false; }\nanalog for Flag { if closed { v(a, b) +> 0.0; } else { i(a, b) +> 0.0; } }\n\
    module Held(a: Electrical, b: Electrical) { drop: Option<f64> = None; }\nanalog for Held { if drop.is_some() { v(a, b) +> 1.0; } else { i(a, b) +> 0.0; } }\n\
    module Top() { signal s: Electrical; let c = Count(s, gnd); let f = Flag(s, gnd); let h = Held(s, gnd); }\n";

#[test]
fn a_number_a_host_gives_a_key_param_is_read_by_the_params_type_whatever_its_default() {
    // §8.1.17, §23.1: the type of the param reads what the host gives, never its default's: 2.5 is no `u8` and 2 is no `bool`, and a
    // number of an `Option<f64>` is the value `Some` of it
    use piperine_language::elaboration::{Elaborator, StructuralOverrides};
    let design = SourceElaboration::design(HOST_KEYS);
    for (entry, value) in [("Top.c.n", 2.5), ("Top.f.closed", 2.0)] {
        let refused = Elaborator::new(&design).run_with("Top", &StructuralOverrides::new(&[(entry.to_string(), value)])).expect_err(entry);
        assert!(refused.iter().any(|found| found.diagnostic.code.as_ref() == "E0802"), "{entry}: {refused:?}");
    }
    let ir = Elaborator::new(&design).run_with("Top", &StructuralOverrides::new(&[("Top.h.drop".to_string(), 3.0)])).expect("elaborates");
    let held = ir.instance_at("Top.h").expect("h");
    assert_eq!(held.body().branches()[0].kind, BranchKind::Potential, "the variant of a value that is present");
    match held.param(0) {
        Some(piperine_ir::TypeConstant::Aggregate(id)) => assert_eq!(ir.aggregate(*id).parts, vec![piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(3.0))]),
        other => panic!("an `Option`, found {other:?}"),
    }
}
