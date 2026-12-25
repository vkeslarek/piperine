//! Scope: modules with a result in `piperine_language::elaboration` for msl-digital: a
//! placement of one is hoisted into the body that places it (part III §8.3.12, Appendix C.1.1),
//! its carriers, drives, events and reactions named under the placement, its result read in
//! place with its value inputs substituted; `at`, `now()` and `is_static()` as their IR
//! nodes. The modules are the buck's (`examples/buck/src`) and the stdlib's `transition`,
//! `above` and `init` as written.



use piperine_ir::{Body, CarrierRole, ValueEnvironment, EventSource, Expression, ExpressionId, Ir, Statement, ValueType};
use piperine_language_fixtures::arena_paths::ArenaPaths;
use piperine_language_fixtures::buck::BuckSource;
use piperine_language_fixtures::elaboration::SourceElaboration;

/// Reads the carriers, reactions and expressions of a body of an elaborated IR that holds a module with a result.
struct ResultReading;

impl ResultReading {
    fn body<'a>(ir: &'a Ir, name: &str) -> Body<'a> {
        ir.bodies().find(|b| b.name() == name).unwrap_or_else(|| panic!("no body `{name}` in:\n{}", ir.print_structural()))
    }

    fn carrier_names(body: &Body) -> Vec<String> {
        body.carriers().iter().map(|c| c.name.clone()).collect()
    }

    fn index_of(body: &Body, name: &str) -> u32 {
        body.carriers().iter().position(|c| c.name == name).unwrap_or_else(|| panic!("no carrier `{name}`")) as u32
    }

    /// Every expression reachable from `root` through operands and the statements of blocks.
    fn reach(ir: &Ir, root: ExpressionId) -> Vec<ExpressionId> {
        let mut out = Vec::new();
        let mut stack = vec![root];
        while let Some(e) = stack.pop() {
            out.push(e);
            match ir.expression(e) {
                Expression::Unary { expression: expr, .. } | Expression::Cast { expression: expr, .. } => stack.push(*expr),
                Expression::Binary { left: lhs, right: rhs, .. } => stack.extend([*lhs, *rhs]),
                Expression::If { condition: cond, then, otherwise } => stack.extend([*cond, *then, *otherwise]),
                Expression::Method { receiver, arguments: args, .. } => stack.extend(std::iter::once(*receiver).chain(args.iter().copied())),
                Expression::Call { arguments: args, .. } | Expression::Math { arguments: args, .. } => stack.extend(args.iter().copied()),
                Expression::Block { statements: stmts, value } => {
                    for s in stmts {
                        stack.extend(ir.statement(*s).operands());
                    }
                    stack.extend(value.iter().copied());
                }
                _ => {}
            }
        }
        out
    }

    /// Every expression a reaction's statements reach.
    fn reaction_expressions(ir: &Ir, body: &Body, k: usize) -> Vec<ExpressionId> {
        body.reactions()[k].statements.iter().flat_map(|s| ir.statement(*s).operands()).flat_map(|e| ResultReading::reach(ir, e)).collect()
    }

    /// Every expression the `analog` block reaches.
    fn analog_expressions(ir: &Ir, body: &Body) -> Vec<ExpressionId> {
        body.analog().unwrap_or_default().iter().flat_map(|s| ir.statement(*s).operands()).flat_map(|e| ResultReading::reach(ir, e)).collect()
    }

    fn power_switch_children_are_empty(ir: &Ir) -> bool {
        ResultReading::body(ir, "PowerSwitch").children().is_empty()
    }
}

/// The source texts of designs that place a module with a result.
struct ResultSources;

impl ResultSources {
    /// `PowerSwitch` of examples/buck/src/power.msl, with its `analog` block and `body_diode`, placed
    /// by a `Top` once per name of `names`.
    fn power_switch(names: &[&str]) -> String {
        let lets: Vec<String> = names.iter().map(|n| format!("let {n} = PowerSwitch(d, s, g);")).collect();
        format!(
            "{}\n{}\nmodule Top() {{ signal d: Electrical; signal s: Electrical; signal g: Bit = false; {} }}",
            BuckSource::item("power.msl", "fn body_diode"),
            BuckSource::module_with_analog("power.msl", "PowerSwitch"),
            lets.join(" ")
        )
    }

    /// One `Option`-carrying param of a module with a result, placed by `Top` at its default (part III §3.2.10 with §8.3.12).
    fn option_param_module(declaration: &str, read: &str, given: &str) -> String {
        format!("module Inner(x: f64) -> f64 {{ {declaration} x * {read} }}\nmodule Top() {{ signal y: Bit<f64>; let b = Inner(1.0){given}; y = b; }}")
    }
}

/// The stdlib `A2D` (std/convert.msl), placed by a `Top`.
const A2D: &str = "module Top() { signal a: Electrical; signal d: Bit; let x = A2D(a, d); }";

#[test]
fn a_placement_is_hoisted_under_its_name() {
    // DIG-10 AC 1, C90: `let gate = transition(..)` in `PowerSwitch` puts `transition`'s `in x`
    // and its five signals in `PowerSwitch`'s body as `gate.<item>`, ports first, as signals.
    let ir = SourceElaboration::ir(&ResultSources::power_switch(&["p"]), "Top");
    let ps = ResultReading::body(&ir, "PowerSwitch");
    let hoisted: Vec<String> = ResultReading::carrier_names(&ps).into_iter().filter(|n| n.starts_with("gate.")).collect();
    assert_eq!(hoisted, ["gate.x", "gate.xd", "gate.y0", "gate.y1", "gate.t0", "gate.dt"]);
    assert!(ps.carriers().iter().filter(|c| c.name.starts_with("gate.")).all(|c| c.role == CarrierRole::Signal && c.value_type == ValueType::F64));
    let init = |n: &str| ps.carriers()[ResultReading::index_of(&ps, n) as usize].initial_value;
    assert_eq!((init("gate.t0"), init("gate.dt"), init("gate.y0")), (Some(piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(0.0))), Some(piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(0.0))), Some(piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(0.0)))), "`t0`, `dt` and `y0` start at 0.0 as `transition` writes");
    // A placement with no `let` of its own is `<module>#[<k>]`, `k` its position as written among the
    // anonymous ones of that name; one inside a hoisted module nests under it: `A2D`'s two `above` heads and the
    // `init` each places.
    let ir = SourceElaboration::ir(A2D, "Top");
    let a2d = ResultReading::body(&ir, "A2D");
    assert_eq!(ResultReading::carrier_names(&a2d), ["d", "above#[0].init#[0].up", "above#[1].init#[0].up"]);
    // A module that places itself through results is `E0341`, at the placement.
    let src = "module r(x: f64) -> f64 { let z = q(x); x }\nmodule q(x: f64) -> f64 { let w = r(x); x }\nmodule M(a: Electrical) { let y = r(1.0); }\nanalog for M { i(a) +> y; }\nmodule Top() { signal n: Electrical; let m = M(n); }";
    let err = SourceElaboration::run(src, "Top").expect_err("r places q places r");
    assert_eq!(SourceElaboration::codes(&err), ["E0341"]);
    let span = err[0].diagnostic.span();
    assert_eq!(&src[span.start..span.end], "r(x)");
}

#[test]
fn value_inputs_are_substituted_at_each_read() {
    // DIG-10 AC 2, C91: a read of `gate` in `PowerSwitch`'s `analog` block is `transition`'s
    // result with `x` the hoisted carrier `gate.x`; `tr` and `tf` are the caller's `tsw`, read in
    // the caller's frame (§8.3.8): a read of `PowerSwitch`'s own param.
    let ir = SourceElaboration::ir(&ResultSources::power_switch(&["p"]), "Top");
    let ps = ResultReading::body(&ir, "PowerSwitch");
    let x = ResultReading::index_of(&ps, "gate.x");
    let analog = ResultReading::analog_expressions(&ir, &ps);
    assert!(analog.iter().any(|e| ir.expression(*e) == &Expression::Carrier(x)), "`x` reads `gate.x`");
    assert!(analog.iter().any(|e| ir.expression(*e) == &Expression::Environment(ValueEnvironment::Time)) && analog.iter().any(|e| ir.expression(*e) == &Expression::Environment(ValueEnvironment::Static)), "the result reads `now()` and `is_static()`");
    let tsw = ps.params().iter().position(|p| p.name == "tsw").expect("tsw") as u32;
    // `dt <- if to > y { tr.unwrap_or(0.0) } else if to < y { tf.unwrap_or(0.0) } else { 0.0 }`.
    let dt = ResultReading::index_of(&ps, "gate.dt");
    let commits_of_dt: Vec<ExpressionId> = ps.reactions().iter().enumerate().flat_map(|(k, _)| ResultReading::reaction_expressions(&ir, &ps, k)).filter(|e| matches!(ir.expression(*e), Expression::Block { .. })).flat_map(|b| {
        let Expression::Block { statements: stmts, .. } = ir.expression(b) else { return Vec::new() };
        stmts.iter().filter_map(|s| match ir.statement(*s) {
            Statement::Commit { carrier, value, .. } if *carrier == dt => Some(*value),
            _ => None,
        }).collect()
    }).collect();
    assert!(!commits_of_dt.is_empty(), "the edge reaction commits `dt`");
    let params_read: Vec<u32> = commits_of_dt.iter().flat_map(|v| ResultReading::reach(&ir, *v)).filter_map(|e| if let Expression::Param(p) = ir.expression(e) { Some(*p) } else { None }).collect();
    assert_eq!(params_read, [tsw, tsw], "`tr` and `tf` are the caller's `tsw`");
    // An operand that is a node, read in the callee's reaction: the test `above` makes of the start, `potential(a) > 0.0`, is of the
    // node the caller gives, `rising` and `falling` of `A2D` (§13 rule 12: a threshold is a signal first), which the block defines over
    // `A2D`'s own params; the head split per disjunct is one reaction under `fired(..)` (FIX-13). Re-pinned: no reader outside the
    // solve names `rising` or `falling`, so neither is an unknown; the block binds what each is contributed, which every solve
    // evaluates (§10 rule 10), and the reaction tests that value. The thresholds, the signs and the edges are those of before.
    let ir = SourceElaboration::ir(A2D, "Top");
    let text = ir.print_structural();
    assert!(text.contains("let rising = ((probe(a, gnd) - vth) - (hyst / 2.0))") && text.contains("(fired(E1) && (((probe(a, gnd) - vth) - (hyst / 2.0)) > 0.0))) { d <- true }"), "{text}");
    assert!(text.contains("let falling = ((vth - (hyst / 2.0)) - probe(a, gnd))") && text.contains("(fired(E3) && (((vth - (hyst / 2.0)) - probe(a, gnd)) > 0.0))) { d <- false }"), "{text}");
}

#[test]
fn an_omitted_option_input_reads_as_none() {
    // DIG-10 AC 3, C92, re-pinned by T250 (C148): `transition(x)` leaves `td`, `tr`, `tf` out, so `td` is `None` and the delay of
    // `xd = x after td.unwrap_or(0.0)` is the call of the `std` method on that `None`, the `omitted()` of `Option`'s `Omittable`
    // impl (§3.2.2): value code is lowered as written (`Evaluator::residual`), and the `Option` pair that folded its known flag
    // is gone.
    let src = "module Top(in g: Bit) { let y = transition(if g { 1.0 } else { 0.0 }); }";
    let printed = ArenaPaths::named(&SourceElaboration::ir(src, "Top").print_structural());
    let unwrap_or = "\"std::option::Option<T>.unwrap_or::<f64>\"";
    assert!(printed.contains(&format!("drive y.xd = y.x after {unwrap_or}(\"std::option::Option<T>.std::traits::Omittable.omitted::<f64>\"(), 0.0)")), "{printed}");
    // Given, an `f64` for `Option<f64>` is `Some` of it, the `lift` of its `Lift` impl (§3.2.3): the method reads the value given.
    let src = "module Top(in g: Bit) { let y = transition(if g { 1.0 } else { 0.0 }, 2n); }";
    let printed = ArenaPaths::named(&SourceElaboration::ir(src, "Top").print_structural());
    assert!(printed.contains(&format!("drive y.xd = y.x after {unwrap_or}(\"std::option::Option<T>.std::traits::Lift.lift::<T>::<f64>\"(2e-9), 0.0)")), "{printed}");
}

#[test]
fn two_placements_are_two_sets_of_carriers() {
    // DIG-10 AC 4, C93: `Load` (power.msl) places `transition` twice: `k_step.*` and `k_inject.*`.
    let src = format!("{}\nmodule Top() {{ signal p: Electrical; signal step: Bit = false; signal inject: Bit = false; let l = Load(p, step, inject); }}", BuckSource::module_with_analog("power.msl", "Load"));
    let ir = SourceElaboration::ir(&src, "Top");
    let load = ResultReading::body(&ir, "Load");
    let names = ResultReading::carrier_names(&load);
    for set in ["k_step", "k_inject"] {
        let items: Vec<&str> = names.iter().filter_map(|n| n.strip_prefix(&format!("{set}."))).collect();
        assert_eq!(items, ["x", "xd", "y0", "y1", "t0", "dt"], "{set}");
    }
    assert_eq!(load.reactions().len(), 6, "three reactions per placement");
    assert_eq!(load.drives().len(), 4, "the drives of `x` and `xd` per placement");
}

#[test]
fn a_result_module_gets_no_body_and_no_instance() {
    // DIG-10 AC 5, C94.
    let ir = SourceElaboration::ir(&ResultSources::power_switch(&["p"]), "Top");
    assert!(ir.bodies().all(|b| b.name() != "transition"), "no body for `transition`");
    assert_eq!(ir.instances().map(|i| i.path().to_string()).collect::<Vec<_>>(), ["Top", "Top.p"], "no instance for `gate`");
    assert!(ResultReading::power_switch_children_are_empty(&ir));
    let ir = SourceElaboration::ir(A2D, "Top");
    assert!(ir.bodies().all(|b| b.name() != "above" && b.name() != "init"));
    assert_eq!(ir.instances().count(), 2);
}

#[test]
fn an_expression_at_a_discrete_input_drives_the_hoisted_carrier() {
    // DIG-10 AC 6, C95: `transition(if g { 1.0 } else { 0.0 }, ..)` is a drive of `gate.x`
    // by that expression, undelayed.
    let ir = SourceElaboration::ir(&ResultSources::power_switch(&["p"]), "Top");
    let ps = ResultReading::body(&ir, "PowerSwitch");
    let (x, g) = (ResultReading::index_of(&ps, "gate.x"), ResultReading::index_of(&ps, "g"));
    let drives: Vec<_> = ps.drives().iter().filter(|d| d.carrier == x).collect();
    assert_eq!(drives.len(), 1);
    assert_eq!(drives[0].after, None);
    let Expression::If { condition: cond, then, otherwise } = ir.expression(drives[0].value) else { panic!("the `if`: {:?}", ir.expression(drives[0].value)) };
    assert_eq!(ir.expression(*cond), &Expression::Carrier(g), "`g` is read directly");
    assert_eq!((ir.expression(*then), ir.expression(*otherwise)), (&Expression::Real(piperine_ir::IrReal::new(1.0)), &Expression::Real(piperine_ir::IrReal::new(0.0))));
    // `xd = x after td.unwrap_or(0.0)` is the callee's own definition, with `td` the caller's `0.0`.
    let xd = ResultReading::index_of(&ps, "gate.xd");
    let drive = ps.drives().iter().find(|d| d.carrier == xd).expect("the drive of `gate.xd`");
    assert_eq!(ir.expression(drive.value), &Expression::Carrier(x));
}

#[test]
fn the_standard_library_digital_to_analog_gives_transition_the_level_of_its_input() {
    // msl-digital T66, as part VII 22.4.1 writes `D2A` since explicit-unknowns T23 (replaces
    // `the_stdlib_d2a_reads_its_match_scrutinee_at_each_test`, which held `match d.known() { Some(true) => 1.0,
    // Some(false) => 0.0, None => 0.5 }`): `transition` gets `if d { 1.0 } else { 0.0 }` at its discrete input, a
    // drive of `ramp.x` (DIG-10 AC 6). A drive has no local, and `d` is read once, by the `if`.
    let ir = SourceElaboration::ir("module Top() { signal d: Bit = false; signal a: Electrical; signal vdd: Electrical; let x = D2A(d, a, vdd); }", "Top");
    let d2a = ResultReading::body(&ir, "D2A");
    let (x, d) = (ResultReading::index_of(&d2a, "ramp.x"), ResultReading::index_of(&d2a, "d"));
    let drive = d2a.drives().iter().find(|v| v.carrier == x).expect("the drive of `ramp.x`");
    let reached = ResultReading::reach(&ir, drive.value);
    assert!(!reached.iter().any(|e| matches!(ir.expression(*e), Expression::Local(_) | Expression::Block { .. })), "no local in a drive");
    assert_eq!(reached.iter().filter(|e| ir.expression(**e) == &Expression::Carrier(d)).count(), 1, "`d` is read once");
    let text = ir.print_structural();
    assert!(text.contains("drive ramp.x = if d { 1.0 } else { 0.0 }"), "{text}");
    // A binding inside `Some` is a local of the drives' table, as any pattern's binding in a definition is: T250 (C148) deleted
    // the refusal `a binding inside \`Some\` in a definition` with the `Option` pair.
    let src = "module M(in d: Bit, a: Electrical) { let r = transition(match Some(d) { Some(b) => if b { 1.0 } else { 0.0 }, None => 0.5 }, 0.0, 1n, 1n); }\n\
               analog for M { i(a) +> v(a) * r; }\n\
               module Top() { signal d: Bit = false; signal a: Electrical; let m = M(d, a); }";
    let ir = SourceElaboration::run(src, "Top").unwrap_or_else(|diagnostics| panic!("a binding in a drive lowers: {:?}", SourceElaboration::codes(&diagnostics)));
    assert_eq!(ir.check(), vec![]);
    let m = ResultReading::body(&ir, "M");
    let x = ResultReading::index_of(&m, "r.x");
    assert!(m.drives().iter().any(|v| v.carrier == x), "the drive of `r.x`");
    let bound = m.drive_locals().iter().map(|local| local.name.as_str()).collect::<Vec<_>>();
    assert_eq!(bound, ["b", "match$0"], "the subject is held once and `b` is a local of the drives, as in a body:\n{}", ir.print_structural());
}

#[test]
fn at_now_and_static_lower_to_their_nodes() {
    // DIG-10 AC 7, C96: `on at(t0 + dt) && dt > 0.0` is an `At` event over `gate.t0 + gate.dt`;
    // `now()` and `is_static()` are the time and static reads, wherever they stand.
    let ir = SourceElaboration::ir(&ResultSources::power_switch(&["p"]), "Top");
    let ps = ResultReading::body(&ir, "PowerSwitch");
    let (t0, dt) = (ResultReading::index_of(&ps, "gate.t0"), ResultReading::index_of(&ps, "gate.dt"));
    let at: Vec<_> = ps.events().iter().filter_map(|e| if let EventSource::At(t) = &e.source { Some((*t, e.guard)) } else { None }).collect();
    assert_eq!(at.len(), 1, "one timer");
    let Expression::Binary { left: lhs, right: rhs, .. } = ir.expression(at[0].0) else { panic!("t0 + dt") };
    assert_eq!((ir.expression(*lhs), ir.expression(*rhs)), (&Expression::Carrier(t0), &Expression::Carrier(dt)));
    assert!(at[0].1.is_some(), "`dt > 0.0` guards it");
    // The edge reaction commits `t0 <- now()`; the two others run under `if static()` and
    // `if !static()` (their guards read the analysis).
    let reads: Vec<&Expression> = (0..ps.reactions().len()).flat_map(|k| ResultReading::reaction_expressions(&ir, &ps, k)).map(|e| ir.expression(e)).collect();
    assert!(reads.contains(&&Expression::Environment(ValueEnvironment::Time)) && reads.contains(&&Expression::Environment(ValueEnvironment::Static)));
    let text = ir.print_structural();
    assert!(text.contains("if static() { gate.y0 <- gate.x; gate.y1 <- gate.x }"), "{text}");
    assert!(text.contains("if (!static()) {"), "{text}");
    assert!(text.contains("gate.t0 <- time()"), "{text}");
}

#[test]
fn a_result_module_is_hoisted_once_per_body() {
    // Edge case 4, C166: `PowerSwitch` placed twice is one body with one set of `gate.*`; each
    // instance binds its own nets.
    let ir = SourceElaboration::ir(&ResultSources::power_switch(&["hs", "ls"]), "Top");
    assert_eq!(ir.bodies().filter(|b| b.name() == "PowerSwitch").count(), 1);
    let ps = ResultReading::body(&ir, "PowerSwitch");
    assert_eq!(ResultReading::carrier_names(&ps).iter().filter(|n| n.starts_with("gate.")).count(), 6);
    for inst in ["Top.hs", "Top.ls"] {
        assert!(ir.net_at(&format!("{inst}.gate.x")).is_some(), "{inst}");
    }
}

#[test]
fn a_param_block_binds_the_hoisted_params() {
    // Edge case 5, C167: a param block on a placement of a module with a result binds the
    // hoisted items' params as constants; with none, the defaults.
    let src = "module scaled(x: f64) -> f64 { k: f64 = 2.0 where k > 0.0; k * x }\n\
               module M(a: Electrical) { let y = scaled(1.5) { k: 3.0 }; let z = scaled(1.5); }\nanalog for M { i(a) +> y * v(a) + z; }\n\
               module Top() { signal n: Electrical; let m = M(n); }";
    let ir = SourceElaboration::ir(src, "Top");
    let text = ir.print_structural();
    assert!(text.contains("b0.flow +> direct (((3.0 * 1.5) * probe(a, gnd)) + (2.0 * 1.5))"), "{text}");
    assert!(ResultReading::body(&ir, "M").params().is_empty(), "`k` is no param of the body that hoists it");
    let bad = src.replace("{ k: 3.0 }", "{ k: -1.0 }");
    let err = SourceElaboration::run(&bad, "Top").expect_err("`k > 0.0` is false");
    assert_eq!(SourceElaboration::codes(&err), ["E0317"]);
}

#[test]
fn emit_lowers_to_a_site_with_its_texts() {
    // DIG-11 AC 1, C99: the stdlib's `Never` (std/monitor.msl), `on clk.rise() { require("never",
    // !bad); }`, is one reaction with one site of the stream `checks`: the texts `kind = require`
    // and `name = never` stay on the site, `pass` is the one value field.
    let ir = SourceElaboration::ir("module Top(in clk: Bit, in bad: Bit) { let n = Never(clk, bad); }", "Top");
    let never = ResultReading::body(&ir, "Never");
    assert_eq!(never.reactions().len(), 1);
    assert_eq!(never.streams().len(), 1);
    assert_eq!(never.streams()[0].name, "checks");
    assert_eq!(never.streams()[0].fields.iter().map(|f| (f.name.as_str(), f.value_type.clone())).collect::<Vec<_>>(), [("pass", ValueType::Bool)]);
    let statements = never.reaction_statements(0);
    assert_eq!(statements.len(), 1, "one record per run, no commit");
    let site = never.record_site(0, 0).expect("the site of statement 0");
    assert_eq!(site.stream, "checks");
    assert_eq!(site.texts, [("kind", "require"), ("name", "never")]);
    // `check` written in a reaction: its fields in parameter order, texts and values interleaved.
    let src = "module Top(in clk: Bit, in bad: Bit) { }\ndigital for Top { on clk.rise() { check(\"require\", \"never\", pass: !bad); } }";
    let ir = SourceElaboration::ir(src, "Top");
    let top = ResultReading::body(&ir, "Top");
    let Statement::Emit { stream, fields } = ir.statement(top.reactions()[0].statements[0]) else { panic!("an emit") };
    assert_eq!(*stream, 0);
    use piperine_ir::EmitField;
    assert!(matches!(&fields[..], [EmitField::Text { name: k, text: kt }, EmitField::Text { name: n, text: nt }, EmitField::Value { field: 0, .. }] if (k.as_str(), kt.as_str(), n.as_str(), nt.as_str()) == ("kind", "require", "name", "never")), "{fields:?}");
}

#[test]
fn a_function_that_emits_is_inlined() {
    // DIG-11 AC 2, C102: a reaction calling `require` holds the `emit` itself; no IR function is
    // made for `require` (an IR function is a pure value).
    let src = "module Top(in clk: Bit, in bad: Bit) { }\ndigital for Top { on clk.rise() { require(\"never\", !bad); } }";
    let ir = SourceElaboration::ir(src, "Top");
    assert!(ir.functions().all(|f| f.name() != "require"), "no function `require`");
    let top = ResultReading::body(&ir, "Top");
    let emits: Vec<_> = top.reaction_statements(0).into_iter().filter(|s| matches!(ir.statement(*s), Statement::Emit { .. })).collect();
    assert_eq!(emits.len(), 1);
    assert_eq!(top.record_site(0, 0).map(|s| s.texts), Some(vec![("kind", "require"), ("name", "never")]));
    // `log` from a reaction of the buck's `Supervisor` shape: the stream `log` with the value
    // field `severity` (`Severity::Warning`, variant 1 of the IR enum `Severity`) and the text `msg`.
    let src = "module Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { log(Severity::Warning, \"x\"); } }";
    let ir = SourceElaboration::ir(src, "Top");
    assert!(ir.functions().all(|f| f.name() != "log"));
    let top = ResultReading::body(&ir, "Top");
    assert_eq!(top.streams()[0].name, "log");
    assert_eq!(top.streams()[0].fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["severity"]);
    assert_eq!(top.record_site(0, 0).map(|s| s.texts), Some(vec![("msg", "x")]));
    // The argument is held by a local of the reaction, the emit reads it.
    let stmts: Vec<&Statement> = top.reactions()[0].statements.iter().map(|s| ir.statement(*s)).collect();
    let [Statement::Let { local, initial_value: init }, Statement::Emit { fields, .. }] = stmts[..] else { panic!("the argument, then the emit: {stmts:?}") };
    assert!(matches!(ir.expression(*init), Expression::VariantOf { variant: 1, fields, .. } if fields.is_empty()), "`Severity::Warning`: {:?}", ir.expression(*init));
    let piperine_ir::EmitField::Value { value, .. } = &fields[0] else { panic!("severity first") };
    assert_eq!(ir.expression(*value), &Expression::Local(*local));
}

#[test]
fn a_text_chosen_at_run_time_passed_to_an_inlined_function_is_a_field() {
    // ELAB-06, ELAB-08 AC 2 (§22.9.1 rule 3): `log(sev, msg)` with a text chosen at run time: `msg` is held by a local and is
    // a value field of the stream, the index of its text. Re-pinned from the `P0001` of this program: a text chosen at run
    // time is a legal argument
    let src = "fn note(ok: bool) { log(Severity::Info, if ok { \"up\" } else { \"down\" }); }\nmodule Top(in clk: Bit, in c: Bit) { }\ndigital for Top { on clk.rise() { note(c); } }";
    let ir = SourceElaboration::ir(src, "Top");
    let top = ResultReading::body(&ir, "Top");
    let fields = &top.streams()[0].fields;
    assert_eq!(fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["severity", "msg"]);
    assert_eq!(fields[1].value_type, piperine_ir::ValueType::Text);
    assert!(top.record_site(0, 0).is_some_and(|site| site.texts.is_empty()), "no text is fixed on the site");
    assert!(ir.texts().iter().any(|text| text == "up") && ir.texts().iter().any(|text| text == "down"), "both leaves are in the table: {:?}", ir.texts());
}

#[test]
fn a_value_input_passed_by_name_reads_its_argument() {
    // GN-13, GN-28 (§8.1.9, §8.3.7): `scaled(x, gain: 3.0)` binds the trailing `Option` input `gain` by name, so the
    // result reads it where `scaled(x, 3.0)` does, and an input left out reads `None`
    let items = "module scaled(x: f64, gain: Option<f64>) -> f64 { x * gain.unwrap_or(1.0) }\n";
    let positional = format!("{items}module Top(o: Electrical) {{ }}\nanalog for Top {{ v(o) +> scaled(2.0, 3.0); }}\n");
    let named = format!("{items}module Top(o: Electrical) {{ }}\nanalog for Top {{ v(o) +> scaled(2.0, gain: 3.0); }}\n");
    assert_eq!(SourceElaboration::ir(&named, "Top").print_structural(), SourceElaboration::ir(&positional, "Top").print_structural(), "the same body");
}

/// A module with a result whose params are an array and a tuple of reals, placed by `Top` (part III §8.3.12: a placement binds
/// each param to a constant, a composite one included).
const COMPOSITE_PARAMS: &str = "module Poly(x: f64) -> f64 { c: [f64; 2] = [1.0, 2.0]; t: (f64, f64) = (3.0, 4.0); x * c[1] + t.0 }\nmodule Top() { signal y: Bit<f64> = 0.0; let a = Poly(2.0) { c: [5.0, 7.0] }; let b = Poly(2.0) { }; }\ndigital for Top { on every(1n, 1n) { y <- a + b; } }";

#[test]
fn a_composite_param_of_a_hoisted_placement_is_bound_to_its_constant() {
    // §8.3.12: the placement `a` gives the array `c` its own value, `b` leaves the default; each read of the result folds `c[1]`
    // and `t.0` from its frame's constant: no refusal, and the two placements hold the two arrays' elements
    let ir = SourceElaboration::ir(COMPOSITE_PARAMS, "Top");
    let printed = ir.print_structural();
    for wanted in ["([5.0, 7.0] : [f64; 2])[1i32]", "([1.0, 2.0] : [f64; 2])[1i32]"] {
        assert!(printed.contains(wanted), "the read `c[1]` goes through the placement's own array {wanted}:\n{printed}");
    }
    assert!(printed.contains("((3.0, 4.0) : (f64, f64)).0"), "the tuple default `t.0` is read through its constant:\n{printed}");
}

#[test]
fn an_option_result_of_a_hoisted_module_is_read_as_the_pair_of_its_halves() {
    // §3.2.10 with §8.3.12 (GAPS L89), re-pinned by T250 (C148, renamed from `..._read_as_the_pair_of_its_halves`): a module whose
    // result is an `Option<u8>` read in a reaction (`.is_some()`, `.unwrap_or`) reads its result expression, the carrier of the
    // callee's frame, as the one enum value the `std` methods take
    let src = "module Hold(in x: Bit<Option<u8>>) -> Option<u8> { x }\nmodule Top() {\n  signal x: Bit<Option<u8>> = None;\n  signal some: Bit = false;\n  signal n: Bit<u8> = 0;\n  let h = Hold(x);\n}\ndigital for Top { on at(1n) { some <- h.is_some(); n <- h.unwrap_or(7); } }\n";
    let ir = SourceElaboration::ir(&src, "Top");
    let top = ResultReading::body(&ir, "Top");
    let printed = ir.print_structural();
    let read = ["some <- \"std::option::Option<T>.is_some::<u8>\"(h.x)", "n <- \"std::option::Option<T>.unwrap_or::<u8>\"(h.x, 7u8)"];
    assert!(!ResultReading::reaction_expressions(&ir, &top, 0).is_empty() && read.iter().all(|line| printed.contains(line)), "the reaction reads the result:\n{printed}");
}

#[test]
fn an_option_param_of_a_hoisted_placement_is_bound_to_its_constant() {
    // §3.2.10, §8.3.12: an `Option` param, an array of them, one inside a tuple or a struct, by default and given, binds to its
    // constant; no refusal, no abort. Re-pinned by T250 (C148): the constant is the `Option<f64>` enum's variant, `Some(2.0)` or
    // `None`, where the pair `option(true, 2.0)` / `option(false, 0.0)` was
    let some = |value: &str| format!("(\"Option<f64>\"::Some({value}) : type \"std::option::Option<f64>\")");
    let none = "(\"Option<f64>\"::None() : type \"std::option::Option<f64>\")".to_string();
    let cases = [
        ("c: Option<f64> = Some(2.0);", "c.unwrap_or(5.0)", "", some("2.0")),
        ("c: Option<f64> = Some(2.0);", "c.unwrap_or(5.0)", " { c: Some(3.0) }", some("3.0")),
        ("c: Option<f64> = Some(2.0);", "c.unwrap_or(5.0)", " { c: None }", none.clone()),
        ("c: [Option<f64>; 2] = [Some(1.0), None];", "c[0].unwrap_or(5.0)", "", format!("[{}, {none}]", some("1.0"))),
        ("c: [Option<f64>; 2] = [Some(1.0), None];", "c[0].unwrap_or(5.0)", " { c: [None, Some(2.0)] }", format!("[{none}, {}]", some("2.0"))),
        ("c: (f64, Option<f64>) = (1.0, Some(2.0));", "c.1.unwrap_or(5.0)", "", format!("(1.0, {})", some("2.0"))),
    ];
    for (declaration, read, given, wanted) in cases {
        let printed = ArenaPaths::named(&SourceElaboration::ir(&ResultSources::option_param_module(declaration, read, given), "Top").print_structural());
        assert!(printed.contains(&wanted), "{declaration} {given}: the read goes through {wanted}:\n{printed}");
    }
    let record = "struct P { a: Option<f64>, b: f64 }\nmodule Inner(x: f64) -> f64 { p: P = P { a: Some(1.0), b: 2.0 }; x * p.a.unwrap_or(3.0) + p.b }\nmodule Top() { signal y: Bit<f64>; let b = Inner(1.0); y = b; }";
    assert!(ArenaPaths::named(&SourceElaboration::ir(record, "Top").print_structural()).contains(&some("1.0")));
    let whole = "fn sum(a: [Option<f64>; 2]) -> f64 { a[0].unwrap_or(1.0) + a[1].unwrap_or(2.0) }\nmodule Inner(x: f64) -> f64 { c: [Option<f64>; 2] = [Some(1.0), None]; x * sum(c) }\nmodule Top() { signal y: Bit<f64>; let b = Inner(1.0); y = b; }";
    assert!(ArenaPaths::named(&SourceElaboration::ir(whole, "Top").print_structural()).contains(&format!("sum(([{}", some("1.0"))), "the array is passed whole to the fn");
}

#[test]
fn a_module_with_a_result_placed_through_a_callable_bound_param_takes_the_templates_params() {
    // §8.4.4, §8.3.12: `s(5.0)` with `s: C` and `C: Fn(f64) -> f64` places the module of the template the param holds, a module with a
    // result, at that template's params: `5.0 * 9.0` for the placement that gives `r` 9, `5.0 * 2.0` for the one that gives 2
    let src = |r: f64| format!("module Scale(x: f64) -> f64 {{ r: f64 = 1.0; x * r }}\nmodule Mid<C: Fn(f64) -> f64>(in u: Bit<f64>) {{ s: C; signal y: Bit<f64> = 0.0; let a = s(5.0); }}\ndigital<C> for Mid<C> {{ on at(1n) {{ y <- a; }} }}\nmodule Top() {{ signal u: Bit<f64> = 0.0; let m = Mid {{ s: Scale {{ r: {r:?} }} }}(u); }}");
    for r in [9.0, 2.0] {
        let printed = SourceElaboration::ir(&src(r), "Top").print_structural();
        assert!(printed.contains(&format!("y <- (5.0 * {r:?})")), "the result is read at the template's `r`:\n{printed}");
    }
}

#[test]
fn a_callable_bound_param_of_a_hoisted_module_places_its_template() {
    // §8.4.4, §8.3.12 one level down: `Outer<C: Fn(f64) -> f64>` has a result itself, so its frame holds `s`; `s(x)` places `Scale` at
    // the template's `r` as its result, through a `let`, in its generation, in a reaction of a hoisted module with a value input, and
    // through a second generic module the caller's `t: D` is forwarded to (`D` satisfies `C`'s `Fn(f64) -> f64` by its own bound)
    let scale = "module Scale(x: f64) -> f64 { r: f64 = 1.0; x * r }\n";
    let (x, r) = (1.0, 7.0);
    let product = format!("({x:?} * {r:?})");
    let cases = [
        ("module Outer<C: Fn(f64) -> f64>(x: f64) -> f64 { s: C; s(x) }\nmodule Top() { signal y: Bit<f64>; let a = Outer(1.0) { s: Scale { r: 7.0 } }; y = a; }", format!("drive y = {product}")),
        ("module Outer<C: Fn(f64) -> f64>(x: f64) -> f64 { s: C; let v = s(x); v }\nmodule Top() { signal y: Bit<f64>; let a = Outer(1.0) { s: Scale { r: 7.0 } }; y = a; }", format!("drive y = {product}")),
        ("module Outer<C: Fn(f64) -> f64>(x: f64) -> f64 { s: C; signal z: [Bit<f64>; 2]; for k in 0..2 { let v = s(x); z[k] = v; } x }\nmodule Top() { signal y: Bit<f64>; let a = Outer(1.0) { s: Scale { r: 7.0 } }; y = a; }", format!("drive a.z[1] = {product}")),
        ("module Inner<C: Fn(f64) -> f64>(x: f64) -> f64 { s: C; s(x) }\nmodule Outer<D: Fn(f64) -> f64>(x: f64) -> f64 { t: D; Inner(x) { s: t } }\nmodule Top() { signal y: Bit<f64>; let a = Outer(1.0) { t: Scale { r: 7.0 } }; y = a; }", format!("drive y = {product}")),
        ("module Outer<C: Fn(f64) -> f64>(in u: Bit<f64>) { s: C; signal y: Bit<f64> = 0.0; }\ndigital<C> for Outer<C> { on u.changed() { y <- s(1.0); } }\nmodule Top() { signal u: Bit<f64> = 0.0; let a = Outer(u) { s: Scale { r: 7.0 } }; }", format!("y <- {product}")),
    ];
    for (source, wanted) in cases {
        let printed = SourceElaboration::ir(&format!("{scale}{source}"), "Top").print_structural();
        assert!(printed.contains(&wanted), "{source}: wants `{wanted}` in\n{printed}");
    }
    // a forwarded parameter whose own bound is another `Fn` does not satisfy `C`'s: `E0187` naming both
    let mismatch = format!("{scale}module Add(a: f64, b: f64) -> f64 {{ a + b }}\nmodule Inner<C: Fn(f64) -> f64>(x: f64) -> f64 {{ s: C; s(x) }}\nmodule Outer<D: Fn(f64, f64) -> f64>(x: f64) -> f64 {{ t: D; Inner(x) {{ s: t }} }}\nmodule Top() {{ signal y: Bit<f64>; let a = Outer(1.0) {{ t: Add {{ }} }}; y = a; }}");
    let refused = SourceElaboration::run(&mismatch, "Top").expect_err("a forwarded bound of two inputs");
    assert_eq!(SourceElaboration::codes(&refused), ["E0187"]);
    assert!(refused[0].diagnostic.message.contains("`D` does not satisfy the bound `Fn` of `C`"), "{}", refused[0].diagnostic.message);
}

#[test]
fn eval05_ac6_result_limit_read_reaction_give_x_unlimited() {
    // §14.7.5: a reaction reads the value limited, never a limited one, so it holds no limiting site
    let source = "module Top(in clk: Bit, a: Electrical) { signal seen: Bit = false; let held = limit(a, |n, o| o); }\n\
        analog for Top { i(a) +> held * 1.0e-3; }\n\
        digital for Top { on clk.rise() { seen <- held > 0.5; } }\n";
    let ir = SourceElaboration::ir(source, "Top");
    let printed = ir.print_structural();
    let reaction = printed.split("reaction").nth(1).unwrap_or_else(|| panic!("no reaction:\n{printed}"));
    assert!(!reaction.contains("limit"), "{printed}");
}
