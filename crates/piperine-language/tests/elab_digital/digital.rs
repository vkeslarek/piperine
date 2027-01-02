//! Scope: structure of `piperine_language::elaboration` for msl-digital: discrete carriers as the
//! carriers of their body, the design's nets and the carrier bindings of each placement, drives,
//! events and heads, reactions and commits, child params over the parent's params, and the
//! invariants of elaboration over the buck. Expected values are read off the `.msl` and
//! `docs/spec/` (part II §5, part IV §12 and §13), never off the elaborator.



use piperine_ir::{Body, CarrierRole, TypeConstant, Ir, ValueType};
use piperine_language_fixtures::arena_paths::ArenaPaths;
use piperine_language_fixtures::buck::BuckSource;
use piperine_language_fixtures::elaboration::SourceElaboration;


/// Reading the elaborated IR of a test.
struct Read<'a> {
    ir: &'a Ir,
}

impl<'a> Read<'a> {
    fn body(&self, name: &str) -> Body<'a> {
        self.ir.bodies().find(|b| b.name() == name).unwrap_or_else(|| panic!("no body `{name}` in:\n{}", self.ir.print_structural()))
    }

    /// The name, role, type and initial value of each carrier of `body`, in order.
    fn carriers(&self, body: &str) -> Vec<(String, CarrierRole, ValueType, Option<TypeConstant>)> {
        self.body(body).carriers().iter().map(|c| (c.name.clone(), c.role.clone(), c.value_type.clone(), c.initial_value)).collect()
    }

    /// The paths of the nets an instance binds, in its body's carrier order.
    fn nets_of(&self, instance: &str) -> Vec<String> {
        let at = self.ir.instance_at(instance).unwrap_or_else(|| panic!("no instance `{instance}`"));
        (0..at.nets().len()).map(|i| at.net(i).map(|n| n.path().to_string()).unwrap_or_default()).collect()
    }

    fn net_paths(&self) -> Vec<String> {
        self.ir.nets().map(|n| n.path().to_string()).collect()
    }
}

/// The declarations of buck modules as written in `examples/buck/src`, ports and body items.
struct BuckDeclarations;

impl BuckDeclarations {
    /// The declaration of the buck module `name` of `file`: its ports and its body items as written (a port that no
    /// body item drives would need an initial value of its own, §3.3.4).
    fn ports_of(file: &str, name: &str) -> String {
        BuckSource::item(file, &format!("pub module {name}("))
    }

    /// The buck's `Controller` (examples/buck/src/top.msl) as written, over the buck's own constants,
    /// enums and `target_codes`, its children declared with the buck's ports and no body.
    fn controller() -> String {
        let children = [("control.msl", "SetpointReg"), ("control.msl", "RefRamp"), ("control.msl", "Pid"), ("supervisor.msl", "Supervisor"), ("dpwm.msl", "Dpwm")].map(|(file, name)| BuckDeclarations::ports_of(file, name));
        format!(
            "{}\n{}\n{}\n{}\n{}\n{}",
            BuckSource::spec(),
            BuckSource::item("supervisor.msl", "pub enum Mode"),
            BuckSource::item("supervisor.msl", "pub enum Fault"),
            BuckSource::item("control.msl", "pub fn target_codes"),
            children.join("\n"),
            BuckSource::item("top.msl", "pub module Controller("),
        )
    }
}

/// Slices the structural print of a body: the body alone and one of its reactions.
struct ReactionPrint;

impl ReactionPrint {
    /// The structural print of `body` alone: its header and the lines under it.
    fn body_text(ir: &Ir, body: &str) -> String {
        let text = ir.print_structural();
        let head = format!("body {body}\n");
        let start = text.find(&head).unwrap_or_else(|| panic!("no `{head}` in:\n{text}"));
        let rest = &text[start..];
        let end = rest[1..].find("\nbody ").or_else(|| rest[1..].find("\nfn ")).or_else(|| rest[1..].find("\ninstance ")).map_or(rest.len(), |at| at + 2);
        rest[..end].to_string()
    }

    /// The lines of the reaction `R<k>` of a body print: its header, its locals and its statements.
    fn reaction_text(body: &str, k: usize) -> String {
        let head = format!("  reaction R{k} on");
        let start = body.find(&head).unwrap_or_else(|| panic!("no `{head}` in:\n{body}"));
        let rest = &body[start..];
        let end = rest[1..].find("\n  reaction ").or_else(|| rest[1..].find("\nbody ")).map_or(rest.len(), |at| at + 2);
        rest[..end].trim_end().to_string()
    }
}

/// Evaluates a lowered event guard over the previous and present value of a carrier.
struct GuardEvaluation;

impl GuardEvaluation {
    /// A known or unknown `bool`: `None` is unknown (§3.3).
    /// The value of a lowered event guard over the previous and the present value of the carrier
    /// `c` it reads. Any other form is a failure of the test, never a guess.
    fn guard_value(ir: &Ir, e: piperine_ir::ExpressionId, c: u32, prev: bool, cur: bool) -> bool {
        use piperine_ir::{BinaryOp, Expression, UnaryOp};
        let value = |e| GuardEvaluation::guard_value(ir, e, c, prev, cur);
        match ir.expression(e) {
            Expression::Bool(b) => *b,
            Expression::Carrier(k) if *k == c => cur,
            Expression::Previous(k) if *k == c => prev,
            Expression::Unary { operator: UnaryOp::Not, expression: expr } => !value(*expr),
            Expression::Binary { operator: BinaryOp::And, left: lhs, right: rhs } => value(*lhs) && value(*rhs),
            Expression::Binary { operator: BinaryOp::Or, left: lhs, right: rhs } => value(*lhs) || value(*rhs),
            other => panic!("a form an edge guard does not hold: {other:?}"),
        }
    }
}

/// The source text of a module with edge-triggered digital behavior, placed by `Top`.
struct EdgeSource;

impl EdgeSource {
    /// A module `M` with a node, two carriers in and one out, placed by `Top`, and `digital` as its
    /// `digital` block.
    fn edges(digital: &str) -> String {
        format!("module M(a: Electrical, in c: Bit, in d: Bit<u8>, out q: Bit = false) {{ }}\ndigital for M {{ {digital} }}\nmodule Top() {{ signal n: Electrical; signal c: Bit = false; signal d: Bit<u8> = 0; signal q: Bit; let m = M(n, c, d, q); }}")
    }

    /// The design of [`Self::edges`] whose module `M` holds `v(a) - 0.5` on the signal `over`.
    fn edges_over_half(digital: &str) -> String {
        Self::edges(digital).replace("q: Bit = false) { }\n", "q: Bit = false) { signal over: Tracked; }\nanalog for M { potential(over) +> v(a) - 0.5; }\n")
    }
}

/// The designs and tops the invariant tests run over.
struct InvariantCases;

impl InvariantCases {
    /// Every design and top of the invariants: the buck's tops over one loaded package, then the
    /// stdlib's.
    fn invariant_cases() -> Vec<(String, piperine_language::pom::Design, String)> {
        let mut cases: Vec<(String, piperine_language::pom::Design, String)> = BUCK_TOPS.iter().map(|t| (format!("buck {t}"), BuckSource::library_design(), t.to_string())).collect();
        cases.extend(STD_TOPS.iter().map(|(name, src)| (format!("std {name}"), SourceElaboration::design(src), "Top".to_string())));
        cases
    }
}

#[test]
fn carriers_follow_ports_then_signals() {
    // DIG-09 AC 1, C75: `RefRamp` (examples/buck/src/control.msl) as written, its ports in
    // declaration order, `reference` with its initial value 0.
    let ir = SourceElaboration::ir(&BuckDeclarations::ports_of("control.msl", "RefRamp"), "RefRamp");
    let read = Read { ir: &ir };
    use CarrierRole::{In, Out, Signal};
    assert_eq!(
        read.carriers("RefRamp"),
        vec![
            ("tick".to_string(), In, ValueType::Bool, None),
            ("run".to_string(), In, ValueType::Bool, None),
            ("target".to_string(), In, ValueType::UnsignedInteger(10), None),
            ("reference".to_string(), Out, ValueType::UnsignedInteger(10), Some(TypeConstant::Integer(0))),
            ("at_target".to_string(), Out, ValueType::Bool, None),
        ]
    );
    // `Pid` whole: its five ports, then its three signals, each folded initial value of the
    // carried type (`integ: Bit<i32> = 0`, `e_prev: Bit<i16> = 0`).
    let ir = SourceElaboration::ir(&BuckSource::item(BuckSource::INTEGER_CONTROL, "pub module Pid("), "Pid");
    let read = Read { ir: &ir };
    assert_eq!(
        read.carriers("Pid"),
        vec![
            ("tick".to_string(), In, ValueType::Bool, None),
            ("run".to_string(), In, ValueType::Bool, None),
            ("reference".to_string(), In, ValueType::UnsignedInteger(10), None),
            ("meas".to_string(), In, ValueType::UnsignedInteger(10), None),
            ("duty".to_string(), Out, ValueType::UnsignedInteger(12), Some(TypeConstant::Integer(0))),
            ("integ".to_string(), Signal, ValueType::Integer(32), Some(TypeConstant::Integer(0))),
            ("deriv".to_string(), Signal, ValueType::Integer(32), Some(TypeConstant::Integer(0))),
            ("e_prev".to_string(), Signal, ValueType::Integer(16), Some(TypeConstant::Integer(0))),
        ]
    );
    // A node port among carrier ports stays a node: `Adc(ain: Electrical, in sample: Bit, ..)`
    // has one node and three carriers; a carrier is never a node and a node never a carrier.
    let src = format!("{}\nmodule Top() {{ signal a: Electrical; signal s: Bit = false; signal c: Bit<u10>; signal d: Bit; let adc = Adc(a, s, c, d); }}", BuckDeclarations::ports_of("sense.msl", "Adc"));
    let ir = SourceElaboration::ir(&src, "Top");
    let read = Read { ir: &ir };
    let adc = read.body("Adc");
    assert_eq!(adc.nodes().iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["ain"]);
    assert_eq!(adc.carriers().iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["sample", "code", "done"]);
    assert_eq!(read.carriers("Adc")[1].3, Some(TypeConstant::Integer(0)), "`out code: Bit<u10> = 0`");
    assert_eq!(read.carriers("Adc")[2].3, Some(TypeConstant::Bool(false)), "`out done: Bit = false`");
    // An initial value is folded (§5.2.3): over `const`s and operators, an enum variant as a composite
    // constant of the variant (the enum is an IR enum since composite-values T48, `Mode::Hold` is variant 2).
    let src = "const K: u8 = 2 + 3;\n#[derive(Repr, PartialEq)]\nenum Mode { Off, On, Hold }\nmodule Top() { signal k: Bit<u8> = K * 2; signal m: Bit<Mode> = Mode::Hold; signal x: Bit<f64> = 0.5 * 3.0; }";
    let ir = SourceElaboration::ir(src, "Top");
    let read = Read { ir: &ir };
    let carriers = read.carriers("Top");
    assert_eq!(carriers.iter().map(|c| c.2.clone()).collect::<Vec<_>>(), [ValueType::UnsignedInteger(8), ValueType::Enum(piperine_ir::IrTypeId(0)), ValueType::F64]);
    assert_eq!(carriers[0].3, Some(TypeConstant::Integer(10)));
    assert!(matches!(carriers[1].3, Some(TypeConstant::Aggregate(id)) if ir.aggregate(id).variant == Some(2)), "`Mode::Hold` is the variant 2: {:?}", carriers[1].3);
    assert_eq!(carriers[2].3, Some(TypeConstant::Real(piperine_ir::IrReal::new(1.5))));
    // One that reads a param is folded per body variant (AS-15 AC 1; it was `P0001` before `analog-structure`
    // T34): the param is structural and the variant `Top~r=1.0` holds the value of `r`.
    let ir = SourceElaboration::ir("module Top() { r: f64 = 1.0; signal x: Bit<f64> = r; }", "Top");
    let read = Read { ir: &ir };
    assert_eq!(read.carriers("Top~r=1.0").iter().map(|c| c.3).collect::<Vec<_>>(), [Some(TypeConstant::Real(piperine_ir::IrReal::new(1.0)))], "x starts at the value of r");
}

#[test]
fn every_signal_carrier_is_a_design_net() {
    // DIG-09 AC 4, C78: one net per signal carrier of each instance, named by its path; a carrier
    // port is no net of its own, it is bound to the parent's net it is connected to.
    let src = "module Leaf(in i: Bit, out o: Bit<u8> = 0) { signal own: Bit = true; }\n\
               module Top() { signal a: Bit = false; signal b1: Bit<u8>; signal b2: Bit<u8>; let x = Leaf(a, b1); let y = Leaf(a, b2); }";
    let ir = SourceElaboration::ir(src, "Top");
    let read = Read { ir: &ir };
    assert_eq!(read.net_paths(), ["Top.a", "Top.b1", "Top.b2", "Top.x.own", "Top.y.own"]);
    assert_eq!(read.nets_of("Top"), ["Top.a", "Top.b1", "Top.b2"]);
    assert_eq!(read.nets_of("Top.x"), ["Top.a", "Top.b1", "Top.x.own"], "`i` on `a`, `o` on `b1`, then its own signal");
    assert_eq!(read.nets_of("Top.y"), ["Top.a", "Top.b2", "Top.y.own"]);
    for net in ir.nets() {
        let declarer = net.declared_by().path().to_string();
        let expected = net.path().rsplit_once('.').map(|(head, _)| head.to_string()).unwrap_or_default();
        assert_eq!(declarer, expected, "a net is declared by the instance whose signal it is: {}", net.path());
    }
    // Two levels: a carrier handed down twice stays one net.
    let src = "module Leaf(in i: Bit) { }\nmodule Mid(in m: Bit) { let l = Leaf(m); }\nmodule Top() { signal a: Bit = false; let k = Mid(a); }";
    let ir = SourceElaboration::ir(src, "Top");
    let read = Read { ir: &ir };
    assert_eq!(read.net_paths(), ["Top.a"]);
    assert_eq!(read.nets_of("Top.k.l"), ["Top.a"]);
}

#[test]
fn a_top_with_discrete_ports_gets_one_net_per_port() {
    // DIG-09 AC 5, C79: the host drives a top-level port (§5.2.3); each is a net `<Top>.<port>`.
    let ir = SourceElaboration::ir("module Top(in en: Bit, out pgood: Bit = false) { signal s: Bit = false; }", "Top");
    let read = Read { ir: &ir };
    assert_eq!(read.net_paths(), ["Top.en", "Top.pgood", "Top.s"]);
    assert_eq!(read.nets_of("Top"), ["Top.en", "Top.pgood", "Top.s"]);
    assert!(ir.nets().all(|n| n.declared_by().path() == "Top"));
    // A value type in the list of a top with no result is `E0324` at its type (CALL-06 AC 1); the host drives carriers only.
    let src = "module Top(in en: Bit, p: f64) { }";
    let err = SourceElaboration::run(src, "Top").expect_err("a value type in the list of the top");
    assert_eq!(SourceElaboration::codes(&err), ["E0324"]);
    assert!(err[0].diagnostic.message.contains("`p`"), "{}", err[0].diagnostic.message);
    let span = err[0].diagnostic.span();
    assert_eq!(&src[span.start..span.end], "f64");
}

#[test]
fn a_carrier_with_no_value_and_no_drive_is_kept() {
    // Edge case 2, C164: `signal en: Bit = false;` with no drive is allowed and holds its initial value in every
    // analysis (§5.2.8): one carrier and one net, both with that value.
    let ir = SourceElaboration::ir("module Top() { signal en: Bit = false; }", "Top");
    let read = Read { ir: &ir };
    assert_eq!(read.carriers("Top"), vec![("en".to_string(), CarrierRole::Signal, ValueType::Bool, Some(TypeConstant::Bool(false)))]);
    assert!(read.body("Top").drives().is_empty());
    let net = ir.net_at("Top.en").expect("the net of `en`");
    assert_eq!(net.initial_value(), Some(TypeConstant::Bool(false)));
}

#[test]
fn a_placement_records_its_carrier_bindings() {
    // C171: the authored `Child` shows what a placement connects at each carrier port of the
    // child's body, in port order: the parent's carriers (nodes stay terminals).
    let src = "module Leaf(p: Electrical, in i: Bit, out o: Bit<u8> = 0) { }\nmodule Plain(p: Electrical) { }\n\
               module Top() { signal n: Electrical; signal a: Bit = false; signal b: Bit<u8>; let x = Leaf(n, a, b); let q = Plain(n); }";
    let ir = SourceElaboration::ir(src, "Top");
    let read = Read { ir: &ir };
    let top = read.body("Top");
    let (a, b) = (top.carriers().iter().position(|c| c.name == "a"), top.carriers().iter().position(|c| c.name == "b"));
    assert_eq!(top.child_carriers(0), [a.map(|i| i as u32), b.map(|i| i as u32)]);
    assert!(top.child_carriers(1).is_empty(), "a child with no carrier port binds none");
    assert_eq!(top.children()[0].nodes, [piperine_ir::Terminal::Node(0)], "the node port stays a terminal");
    assert!(ir.print_structural().contains("carriers (a, b)"), "{}", ir.print_structural());
}

#[test]
fn a_net_takes_the_initial_value_of_its_declaring_carrier() {
    // C172 (ir-rust F-B2): a net's init is the folded initial value of the carrier that declares
    // it; a carrier handed to a child's `out` port has none. A child's `out` port with an initial value does not give the parent's
    // net one: the child's own carrier holds it (§5.2.6).
    let src = "module Leaf(out o: Bit = true) { }\n\
               module Top(out q: Bit<u4> = 3) { signal x: Bit = false; signal y: Bit<u8> = 0; signal s: Bit; let l = Leaf(s); }";
    let ir = SourceElaboration::ir(src, "Top");
    let init = |path: &str| ir.net_at(path).unwrap_or_else(|| panic!("no net `{path}`")).initial_value();
    assert_eq!(init("Top.q"), Some(TypeConstant::Integer(3)));
    assert_eq!(init("Top.x"), Some(TypeConstant::Bool(false)));
    assert_eq!(init("Top.y"), Some(TypeConstant::Integer(0)));
    assert_eq!(init("Top.s"), None);
    let read = Read { ir: &ir };
    assert_eq!(read.carriers("Leaf")[0].3, Some(TypeConstant::Bool(true)), "the driver's carrier keeps its own initial value");
}

#[test]
fn a_definition_is_a_drive() {
    // DIG-09 AC 2, C76: `GateDriver` (examples/buck/src/power.msl): `hs_gate = (hs_cmd & !ls_cmd)
    // after tpd;` is one drive of `hs_gate` with its `after`, and so is `ls_gate`, in source order.
    let ir = SourceElaboration::ir(&BuckSource::item("power.msl", "pub module GateDriver("), "GateDriver");
    let read = Read { ir: &ir };
    let body = read.body("GateDriver");
    let carrier = |name: &str| body.carriers().iter().position(|c| c.name == name).map(|i| i as u32);
    assert_eq!(body.drives().len(), 2);
    assert_eq!(Some(body.drives()[0].carrier), carrier("hs_gate"));
    assert_eq!(Some(body.drives()[1].carrier), carrier("ls_gate"));
    for drive in body.drives() {
        let after = drive.after.expect("each definition has its `after`");
        assert_eq!(ir.expression(after), &piperine_ir::Expression::Param(0), "`after tpd` reads the param `tpd`");
    }
    let text = ReactionPrint::body_text(&ir, "GateDriver");
    assert!(text.contains("  drive hs_gate = (hs_cmd & (!ls_cmd)) after tpd\n  drive ls_gate = (ls_cmd & (!hs_cmd)) after tpd\n"), "{text}");
    // An undelayed definition has no `after`: `RefRamp`'s `at_target = reference == target;`, a
    // comparison of two carrier reads.
    let ir = SourceElaboration::ir(&BuckSource::item("control.msl", "pub module RefRamp("), "RefRamp");
    let read = Read { ir: &ir };
    let body = read.body("RefRamp");
    assert_eq!(body.drives().len(), 1);
    assert_eq!(body.drives()[0].after, None);
    assert_eq!(ir.expression_type(body.drives()[0].value), &ValueType::Bool);
    assert!(ReactionPrint::body_text(&ir, "RefRamp").contains("  drive at_target = (reference == target)\n"));
}

#[test]
fn an_expression_at_an_in_port_is_a_carrier_and_a_drive() {
    // DIG-09 AC 3, C77: `RefRamp(done, run, target_codes(setpoint), ..)` in
    // `Controller` adds the signal carrier `ramp.target` to `Controller` with its drive, and binds
    // the child's port `target` to it (§8.2.9).
    let ir = SourceElaboration::ir(&BuckDeclarations::controller(), "Controller");
    let read = Read { ir: &ir };
    let body = read.body("Controller");
    let at = body.carriers().iter().position(|c| c.name == "ramp.target").expect("the carrier `ramp.target`");
    let carrier = &body.carriers()[at];
    assert_eq!((carrier.role.clone(), &carrier.value_type, carrier.initial_value), (CarrierRole::Signal, &ValueType::UnsignedInteger(10), None), "a signal of `target`'s type, its value is the drive's");
    let drives: Vec<_> = body.drives().iter().filter(|d| d.carrier == at as u32).collect();
    assert_eq!(drives.len(), 1, "one drive of `ramp.target`");
    assert_eq!(drives[0].after, None);
    assert!(ReactionPrint::body_text(&ir, "Controller").contains("  drive ramp.target = target_codes(setpoint)\n"), "{}", ReactionPrint::body_text(&ir, "Controller"));
    let ramp = body.children().iter().position(|c| c.name == "ramp").expect("the child `ramp`");
    let setpoint = body.carriers().iter().position(|c| c.name == "setpoint").map(|i| i as u32);
    let (done, run, reference, at_target) = ["done", "run", "reference", "at_target"].map(|n| body.carriers().iter().position(|c| c.name == n).map(|i| i as u32)).into();
    assert_eq!(body.child_carriers(ramp), [done, run, Some(at as u32), reference, at_target], "the port `target` is bound to `ramp.target`");
    assert!(setpoint.is_some());
    // The carrier is a net of the instance, like any signal.
    assert!(ir.net_at("Controller.ramp.target").is_some());
    // A carrier given as it is binds the port, with no carrier or drive of its own: only one
    // anonymous definition in `Controller`.
    assert_eq!(body.carriers().iter().filter(|c| c.name.contains('.')).count(), 1);
}

#[test]
fn changed_rise_fall_and_cross_lower_to_events() {
    // DIG-09 AC 6, C80. The stdlib's own text (§22.1) is what `rise` and `fall` mean.
    let values = std::fs::read_to_string(format!("{}/std/values.msl", env!("CARGO_MANIFEST_DIR"))).expect("std/values.msl");
    assert!(values.contains("self.changed() && !self.prev() && self"), "the stdlib `rise` is the oracle");
    assert!(values.contains("self.changed() && self.prev() && !self"), "the stdlib `fall` is the oracle");
    let src = EdgeSource::edges_over_half("on c.changed() { q <- true; }\non c.rise() { q <- true; }\non c.fall() { q <- false; }\non cross(over) { q <- true; }\non d.changed() && d.prev() == 3 { q <- true; }");
    let ir = SourceElaboration::ir(&src, "Top");
    let read = Read { ir: &ir };
    let m = read.body("M");
    let c = m.carriers().iter().position(|k| k.name == "c").expect("c") as u32;
    let d = m.carriers().iter().position(|k| k.name == "d").expect("d") as u32;
    use piperine_ir::{EventSource, Expression};
    let events = m.events();
    assert_eq!(events.len(), 5);
    assert_eq!((&events[0].source, events[0].guard), (&EventSource::Changed(c), None), "`changed` is the change, unguarded");
    assert_eq!(events[1].source, EventSource::Changed(c));
    assert_eq!(events[2].source, EventSource::Changed(c));
    // Term by term, the two conditions of each edge (design "From a source form to IR nodes").
    let rise = events[1].guard.expect("a rise has a guard");
    let fall = events[2].guard.expect("a fall has a guard");
    assert_eq!(ir.expression_type(rise), &ValueType::Bool, "the guard is never unknown");
    assert_eq!(ir.expression_type(fall), &ValueType::Bool);
    let text = ir.print_structural();
    assert!(text.contains("guard ((!c.prev()) && c)"), "{text}");
    assert!(text.contains("guard (c.prev() && (!c))"), "{text}");
    // §22.1 (D9): rise on false to true, fall on true to false; neither on any other change.
    let (lo, hi) = (false, true);
    for (prev, cur, rises, falls) in [(lo, hi, true, false), (hi, lo, false, true), (lo, lo, false, false), (hi, hi, false, false)] {
        assert_eq!(GuardEvaluation::guard_value(&ir, rise, c, prev, cur), rises, "rise on {prev:?} -> {cur:?}");
        assert_eq!(GuardEvaluation::guard_value(&ir, fall, c, prev, cur), falls, "fall on {prev:?} -> {cur:?}");
    }
    // `cross(e)` watches `e`.
    let EventSource::Cross { expression: watched, .. } = events[3].source else { panic!("a cross: {:?}", events[3].source) };
    assert!(matches!(ir.expression(watched), Expression::Binary { .. }) && text.contains("cross (probe(a, gnd) - 0.5)"), "{text}");
    // `c.prev()` in a guard and in a reaction body is the previous-value read.
    assert_eq!(events[4].source, EventSource::Changed(d));
    assert!(text.contains("guard (d.prev() == 3u8)"), "{text}");
}

#[test]
fn a_guard_splits_into_its_discrete_and_continuous_parts() {
    // DIG-09 AC 7, C81: `on x.changed() && en && is_static()` keeps `en` on
    // the event and wraps the body in `if static` (ABI §7.2: a probing guard is no discrete
    // function).
    let src = "module M(a: Electrical, in x: Bit, in en: Bit, out q: Bit = false) { }\n\
               digital for M {\n\
                 on x.changed() && en && is_static() { q <- true; }\n\
                 on x.changed() && v(a) > 0.5 && en { q <- false; }\n\
                 on x.changed() && en { q <- true; }\n\
               }\n\
               module Top() { signal n: Electrical; signal x: Bit = false; signal en: Bit = false; signal q: Bit; let m = M(n, x, en, q); }";
    let ir = SourceElaboration::ir(src, "Top");
    let read = Read { ir: &ir };
    let m = read.body("M");
    let en = m.carriers().iter().position(|k| k.name == "en").expect("en") as u32;
    use piperine_ir::{ValueEnvironment, Expression, Statement};
    let guard = m.events()[0].guard.expect("the discrete part stays on the event");
    assert_eq!(ir.expression(guard), &Expression::Carrier(en), "`en` alone");
    let wrapped = |r: usize| {
        let reaction = &m.reactions()[r];
        assert_eq!(reaction.statements.len(), 1, "the body is one `if`");
        let Statement::Expression(whole) = ir.statement(reaction.statements[0]) else { panic!("an `if` statement") };
        let Expression::If { condition: cond, then, .. } = ir.expression(*whole) else { panic!("an `if`") };
        let Expression::Block { statements: stmts, .. } = ir.expression(*then) else { panic!("the body as a block") };
        assert!(matches!(ir.statement(stmts[0]), Statement::Commit { .. }), "the body's commit, under the `if`");
        *cond
    };
    assert_eq!(ir.expression(wrapped(0)), &Expression::Environment(ValueEnvironment::Static), "`is_static()` is the `if`");
    // A probe is continuous wherever it stands among the conjuncts; the discrete ones stay on the
    // event in their order.
    let probe = wrapped(1);
    assert!(matches!(ir.expression(probe), Expression::Binary { .. }) && ir.print_structural().contains("if (probe(a, gnd) > 0.5) {"));
    assert_eq!(ir.expression(m.events()[1].guard.expect("en")), &Expression::Carrier(en), "`en` on the event");
    // A guard that is a carrier is kept as written (ir-rust RS-11 AC 5).
    let carrier_guard = m.events()[2].guard.expect("a guard");
    assert_eq!(ir.expression(carrier_guard), &Expression::Carrier(en));
    assert_eq!(ir.expression_type(carrier_guard), &ValueType::Bool);
    assert!(!matches!(ir.statement(m.reactions()[2].statements[0]), Statement::Expression(_)), "no `if` without a continuous conjunct");
}

#[test]
fn an_or_head_is_one_reaction_or_one_per_disjunct() {
    // DIG-09 AC 8, C82.
    let src = "module M(a: Electrical, in x: Bit, in y: Bit, out q: Bit = false) { }\n\
               digital for M {\n\
                 on x.rise() || y.rise() { q <- true; }\n\
                 on cross(a) || (x.changed() && v(a) > 0.0) { q <- false; }\n\
               }\n\
               module Top() { signal n: Electrical; signal x: Bit = false; signal y: Bit = false; signal q: Bit; let m = M(n, x, y, q); }";
    let ir = SourceElaboration::ir(src, "Top");
    let read = Read { ir: &ir };
    let m = read.body("M");
    let (x, y) = (m.carriers().iter().position(|k| k.name == "x").expect("x") as u32, m.carriers().iter().position(|k| k.name == "y").expect("y") as u32);
    use piperine_ir::{EventSource, Statement};
    // Discrete disjuncts: one reaction listing each event.
    assert_eq!(m.reactions()[0].on, [0, 1]);
    assert_eq!((&m.events()[0].source, &m.events()[1].source), (&EventSource::Changed(x), &EventSource::Changed(y)));
    // A head with a disjunct whose guard probes is one reaction on every disjunct's event, run
    // once per microstep (ABI §8.5), its body under `(fired(e₂) && ..) || (fired(e₃) && v(a) > 0.0)`.
    assert_eq!(m.reactions().len(), 2, "one reaction for the first head, one for the second");
    assert_eq!(m.reactions()[1].on, [2, 3]);
    assert!(matches!(m.events()[2].source, EventSource::Cross { .. }));
    assert_eq!(m.events()[3].source, EventSource::Changed(x));
    assert!(matches!(ir.statement(m.reactions()[1].statements[0]), Statement::Expression(_)), "the body runs under the `fired` guard");
    let text = ir.print_structural();
    assert!(text.contains("fired(E2)") && text.contains("fired(E3)"), "{text}");
}

#[test]
fn a_split_head_over_an_emitting_body_is_one_reaction() {
    // FIX-13 AC 3 (§13): two disjuncts over a body that emits a record are one reaction on both
    // events: it runs once per microstep, so it writes one record when both fire.
    let src = "module M(a: Electrical, in x: Bit, out q: Bit = false) { }\n\
               digital for M { on cross(a) || (x.changed() && v(a) > 0.0) { emit(\"log\", n: 1.0); } }\n\
               module Top() { signal n: Electrical; signal x: Bit = false; signal q: Bit; let m = M(n, x, q); }";
    let ir = SourceElaboration::ir(src, "Top");
    let m = Read { ir: &ir }.body("M");
    assert_eq!(m.reactions().len(), 1, "one reaction for the whole head");
    assert_eq!(m.reactions()[0].on, [0, 1], "on both events");
    let text = ir.print_structural();
    assert!(text.contains("fired(E0)") && text.contains("fired(E1)"), "{text}");
}

#[test]
fn settle_lowers_to_the_settle_event_source() {
    // §13 rules 10, 14, 17 (unknown-semantics-events UE-03): `settle()` is `EventSource::Settle`,
    // alone, guarded (`settle() && g`) and in a disjunction (`settle() || ev`, one reaction on both).
    use piperine_ir::EventSource;
    let src = "module M(in x: Bit, in en: Bit, out q: Bit = false) { }\ndigital for M {\n on settle() { q <- true; }\n on settle() && en { q <- false; }\n on settle() || x.changed() { q <- true; }\n}";
    let ir = SourceElaboration::ir(src, "M");
    let read = Read { ir: &ir };
    let m = read.body("M");
    let events = m.events();
    assert_eq!(events.len(), 4, "one event per disjunct: {:?}", events.iter().map(|e| &e.source).collect::<Vec<_>>());
    assert_eq!((&events[0].source, events[0].guard), (&EventSource::Settle, None), "`settle` alone is unguarded");
    assert_eq!(events[1].source, EventSource::Settle);
    assert!(events[1].guard.is_some(), "`settle && en` keeps its guard on the event");
    assert_eq!(events[2].source, EventSource::Settle, "a disjunction adds one event per disjunct, in source order");
    assert!(matches!(events[3].source, EventSource::Changed(_)));
    let heads: Vec<Vec<u32>> = m.reactions().iter().map(|r| r.on.clone()).collect();
    assert_eq!(heads, [vec![0], vec![1], vec![2, 3]], "the reaction of a disjunction listens to both events");
}

#[test]
fn an_event_read_as_a_bool_in_a_body_lowers_to_fired() {
    // §13 rule 2 (UE-01 AC 1, design D7): an event read as a `bool` in a reaction body is
    // `fired(k)`. `x.changed()` is the head's own event 0, reused; `x.rise()` is a new event 1
    // appended to the body's events and to no reaction's `on`. It replaces
    // `a_head_the_ir_cannot_hold_is_p0001`, which pinned the `P0001` this read used to meet.
    use piperine_ir::{EventSource, Expression, Statement};
    let src = "module M(in x: Bit, out q: Bit = false) { }\ndigital for M { on x.changed() { if x.rise() { q <- true; } if x.changed() { q <- false; } } }";
    let ir = SourceElaboration::ir(src, "M");
    let read = Read { ir: &ir };
    let m = read.body("M");
    let events = m.events();
    assert_eq!(events.len(), 2, "the head's event and the one `rise` appended: {:?}", events.iter().map(|e| &e.source).collect::<Vec<_>>());
    assert!(matches!(events[0].source, EventSource::Changed(_)) && events[0].guard.is_none(), "the head's `changed`");
    assert!(matches!(events[1].source, EventSource::Changed(_)) && events[1].guard.is_some(), "`rise` is `changed` with its edge guard");
    assert_eq!(m.reactions()[0].on, [0], "the appended event is in no head");
    let fired: Vec<u32> = m.reactions()[0]
        .statements
        .iter()
        .filter_map(|s| match ir.statement(*s) {
            Statement::Expression(e) => match ir.expression(*e) {
                Expression::If { condition: cond, .. } => match ir.expression(*cond) {
                    Expression::Fired(k) => Some(*k),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(fired, [1, 0], "`if x.rise()` reads event 1, `if x.changed()` reuses the head's event 0");
}

#[test]
fn a_reaction_body_lowers_in_source_order() {
    // DIG-09 AC 10, C84: `Adc`'s reaction (examples/buck/src/sense.msl) is one `let` holding a
    // probe of `ain`, then three commits each with its `after`, in source order.
    let src = format!("{}\nmodule Top() {{ signal a: Electrical; signal s: Bit = false; signal c: Bit<u10>; signal d: Bit; let adc = Adc(a, s, c, d); }}", BuckSource::module_with_digital("sense.msl", "Adc"));
    let ir = SourceElaboration::ir(&src, "Top");
    let read = Read { ir: &ir };
    let adc = read.body("Adc");
    use piperine_ir::{Expression, Statement};
    let reaction = &adc.reactions()[0];
    let carrier = |name: &str| adc.carriers().iter().position(|c| c.name == name).expect(name) as u32;
    let kinds: Vec<_> = reaction.statements.iter().map(|s| ir.statement(*s).clone()).collect();
    let Statement::Let { initial_value: init, .. } = &kinds[0] else { panic!("first the `let q`: {kinds:?}") };
    let probes = |e: piperine_ir::ExpressionId| {
        let mut stack = vec![e];
        let mut found = false;
        while let Some(x) = stack.pop() {
            match ir.expression(x) {
                Expression::Probe { plus, .. } => found |= *plus == piperine_ir::Terminal::Node(0),
                Expression::Cast { expression: expr, .. } => stack.push(*expr),
                Expression::Method { receiver, arguments: args, .. } => stack.extend(std::iter::once(*receiver).chain(args.iter().copied())),
                Expression::Binary { left: lhs, right: rhs, .. } => stack.extend([*lhs, *rhs]),
                _ => {}
            }
        }
        found
    };
    assert!(probes(*init), "the `let` probes `ain`");
    let commits: Vec<(u32, bool)> = kinds[1..].iter().map(|s| match s {
        Statement::Commit { carrier, after, .. } => (*carrier, after.is_some()),
        other => panic!("a commit: {other:?}"),
    }).collect();
    assert_eq!(commits, [(carrier("code"), true), (carrier("done"), true), (carrier("done"), true)], "code, then done twice, each `after`");
    assert!(ReactionPrint::reaction_text(&ReactionPrint::body_text(&ir, "Adc"), 0).ends_with("    code <- q after tconv\n    done <- true after tconv\n    done <- false after (tconv + tstrobe)"));

    // `Pid` (control.msl), statement by statement: the hand transcription of `ir-rust` T29. Its one listed difference,
    // `DUTY_MAX as i32` folded to `2880i32` (DIG-08 AC 2), is gone: a reaction asks no known value, so the cast of the
    // constant is lowered as written, `(2880u12 as i32)` as the transcription has it (P3.3, EVAL-03 AC 4).
    let src = format!("{}\n{}", BuckSource::spec(), BuckSource::module_with_digital(BuckSource::INTEGER_CONTROL, "Pid"));
    let ir = SourceElaboration::ir(&src, "Pid");
    // `Pid` reads `run`, `reference` and `meas` directly (explicit-unknowns T24, T31): the fixture, the earlier
    // transcription, is read without its flag (`golden`) and joins `windup` with `&&` and `||`
    let expected = ReactionPrint::reaction_text(&BuckSource::golden("pid"), 0)
        .replace("(((u > u_max) & (e > 0i16)) | ((u < 0i32) & (e < 0i16)))", "(((u > u_max) && (e > 0i16)) || ((u < 0i32) && (e < 0i16)))");
    assert_eq!(ReactionPrint::reaction_text(&ReactionPrint::body_text(&ir, "Pid"), 0), expected);

    // `Dpwm`'s reaction (dpwm.msl), statement by statement against the same transcription; the
    // `Never` monitor beside it is a placement, not part of the reaction (its `require` is
    // inlined from T34 on), so it is left out here.
    let text = BuckSource::module_with_digital("dpwm.msl", "Dpwm");
    let lines: Vec<&str> = text.lines().collect();
    let at = lines.iter().position(|l| l.contains("let no_shoot_through")).expect("the `Never` placement of `Dpwm`");
    // The placement and the doc comment above it.
    let dpwm: String = lines.iter().enumerate().filter(|(k, _)| *k != at && !(*k + 1 == at && lines[*k].trim_start().starts_with("///"))).map(|(_, l)| *l).collect::<Vec<_>>().join("\n");
    let src = format!("{}\n{}\n{}\n{dpwm}", BuckSource::spec(), BuckSource::item("dpwm.msl", "fn rev3"), BuckSource::item("dpwm.msl", "fn dithered_width"));
    let ir = SourceElaboration::ir(&src, "Dpwm");
    // `Dpwm` reads `run`, `duty`, `oc` and `sink_oc` directly (explicit-unknowns T24, T31): the fixture is read without
    // its flag, and its `&` and `|` over values that may be unknown are `&&` and `||` over plain ones
    let expected = ReactionPrint::reaction_text(&BuckSource::golden("dpwm"), 0)
        .replace("\"dithered_width~01\"(duty, (frame + 1u3))", "dithered_width(duty, (frame + 1u3))")
        .replace("((!wrap) & (hs_cut | (hs & oc)))", "((!wrap) && (hs_cut || (hs && oc)))")
        .replace("((!wrap) & (ls_cut | (ls & sink_oc)))", "((!wrap) && (ls_cut || (ls && sink_oc)))")
        .replace("((enabled & (!hs_trip)) & (next < w))", "((enabled && (!hs_trip)) && (next < w))")
        .replace("(hs & (!hs_next))", "(hs && (!hs_next))")
        .replace("((((enabled & (!hs_next)) & (!ls_trip)) & (next >= (off_at + 4u9))) & (next < 396u9))", "((((enabled && (!hs_next)) && (!ls_trip)) && (next >= (off_at + 4u9))) && (next < 396u9))")
        // a reaction asks no known value: `N_PERIOD - 1` and `N_PERIOD - DEAD_COUNTS` are lowered as written over the
        // constants' values (P3.3)
        .replace("(count == 399u9)", "(count == (400u9 - 1u9))")
        .replace("(next < 396u9)", "(next < (400u9 - 4u9))");
    assert_eq!(ReactionPrint::reaction_text(&ReactionPrint::body_text(&ir, "Dpwm"), 0), expected);
}

#[test]
fn a_module_with_only_a_digital_block_has_no_analog_statements() {
    // Edge case 1, C163: `Osc` (dpwm.msl) has a `digital` block and no `analog` block.
    let ir = SourceElaboration::ir(&BuckSource::module_with_digital("dpwm.msl", "Osc"), "Osc");
    let read = Read { ir: &ir };
    let osc = read.body("Osc");
    assert!(osc.analog().is_none(), "no analog statements");
    assert!(osc.branches().is_empty() && osc.nodes().is_empty());
    assert_eq!(osc.reactions().len(), 1);
    assert!(!ReactionPrint::body_text(&ir, "Osc").contains("analog"));
}

#[test]
fn a_child_param_reads_the_parents_value() {
    // DIG-09 AC 11, C85: `Divider` (examples/buck/src/sense.msl) places `Resistor { r: r_top }`;
    // two `Divider`s with different values give their `Resistor` instances those values, the
    // constant of each instance in the flat table.
    let src = format!(
        "{}\n{}\nmodule Top() {{ signal a: Electrical; signal b: Electrical; signal c: Electrical; let d1 = Divider(a, b) {{ r_top: 30k, r_bot: 10k }}; let d2 = Divider(a, c) {{ r_top: 90k, r_bot: 20k }}; }}",
        BuckSource::item("power.msl", "pub module Resistor("),
        BuckSource::item("sense.msl", "pub module Divider(")
    );
    let ir = SourceElaboration::ir(&src, "Top");
    let r = |path: &str| ir.instance_at(path).unwrap_or_else(|| panic!("no `{path}`")).param(0).copied();
    use piperine_ir::{ChildValue, Expression, IrReal};
    assert_eq!(r("Top.d1.upper"), Some(TypeConstant::Real(IrReal::new(30e3))));
    assert_eq!(r("Top.d1.lower"), Some(TypeConstant::Real(IrReal::new(10e3))));
    assert_eq!(r("Top.d2.upper"), Some(TypeConstant::Real(IrReal::new(90e3))));
    assert_eq!(r("Top.d2.lower"), Some(TypeConstant::Real(IrReal::new(20e3))));
    // The authored child shows the expression (the IR half is C86): one body for `Divider`,
    // whatever values its instances take.
    let read = Read { ir: &ir };
    let divider = read.body("Divider");
    let [(param, ChildValue::Expression(value))] = divider.child_params(0) else { panic!("`r: r_top` as an expression: {:?}", divider.child_params(0)) };
    assert_eq!((*param, ir.expression(*value)), (0, &Expression::Param(0)), "`r` reads `r_top`, the first param of `Divider`");
    assert!(divider.children()[0].params.is_empty(), "no constant for a value that reads the parent");
    // A false `where` of the child is `E0317` at the placement in the parent, naming the instance.
    let src = format!(
        "{}\nmodule Shifted(top: Electrical, mid: Electrical) {{ r_top: f64 where r_top > 0.0; let upper = Resistor(top, mid) {{ r: r_top - 1.0 }}; }}\nmodule Top() {{ signal a: Electrical; signal b: Electrical; let ok = Shifted(a, b) {{ r_top: 2.0 }}; let bad = Shifted(a, b) {{ r_top: 0.5 }}; }}",
        BuckSource::item("power.msl", "pub module Resistor(")
    );
    let err = SourceElaboration::run(&src, "Top").expect_err("`r = -0.5` breaks the `where` of `Resistor`");
    assert_eq!(SourceElaboration::codes(&err), ["E0317"]);
    let span = err[0].diagnostic.span();
    assert_eq!(&src[span.start..span.end], "r_top - 1.0");
    assert!(err[0].diagnostic.message.contains("Top.bad.upper"), "{}", err[0].diagnostic.message);
    // The field-init shorthand of `Buck`'s `PowerStage { l, dcr, .. }` is `{ l: l, dcr: dcr }`.
    let src = "module Ind(p: Electrical, n: Electrical) { l: f64 where l > 0.0; dcr: f64 = 0.0; }\n\
               module Top() { l: f64 = 4.7u; dcr: f64 = 15m; signal a: Electrical; let ind = Ind(a, gnd) { l, dcr }; }";
    let ir = SourceElaboration::ir(src, "Top");
    let ind = ir.instance_at("Top.ind").expect("Top.ind");
    assert_eq!(ind.params(), [TypeConstant::Real(IrReal::new(4.7e-6)), TypeConstant::Real(IrReal::new(15e-3))]);
    let read = Read { ir: &ir };
    let top = read.body("Top");
    let given: Vec<(u32, &Expression)> = top.child_params(0).iter().map(|(p, v)| match v {
        ChildValue::Expression(e) => (*p, ir.expression(*e)),
        ChildValue::Const(c) => panic!("a constant {c}"),
    }).collect();
    assert_eq!(given, [(0, &Expression::Param(0)), (1, &Expression::Param(1))]);
}

/// The modules of `examples/buck/src` that may be a top (their ports are discrete), each one top
/// at a time; every other buck module is reached below `Buck`.
const BUCK_TOPS: &[&str] = &["Osc", "SetpointReg", "RefRamp", "Pid", "GateDriver", "Dpwm", "Supervisor", "Controller", "Buck"];

/// The modules of `std/{convert,monitor}.msl` that elaborate, each placed by a `Top` of its own.
/// (`D2A` matches with a binding, `AckWithin` has a `u32` param, `Bidir` a resolved carrier, the
/// other monitors are generic: each still `P0001`.)
const STD_TOPS: &[(&str, &str)] = &[
    ("A2D", "module Top() { signal a: Electrical; signal d: Bit; let x = A2D(a, d); }"),
    ("Never", "module Top() { signal c: Bit = false; signal b: Bit = false; let x = Never(c, b); }"),
];

#[test]
fn elaborating_twice_gives_the_same_print() {
    // DIG-09 AC 12, C87: two elaborations of one design, and of the design loaded twice, print
    // equal, origins included.
    for (case, design, top) in InvariantCases::invariant_cases() {
        let run = |d: &piperine_language::pom::Design| piperine_language::elaboration::Elaborator::new(d).run(&top).unwrap_or_else(|e| panic!("{case}: {:?}", SourceElaboration::codes(&e)));
        let (first, second) = (run(&design), run(&design));
        assert_eq!(first.print_structural(), second.print_structural(), "{case}");
        assert_eq!(first.to_string(), second.to_string(), "{case}");
    }
    let (a, b) = (BuckSource::library_design(), BuckSource::library_design());
    let run = |d: &piperine_language::pom::Design| piperine_language::elaboration::Elaborator::new(d).run("Buck").unwrap_or_else(|e| panic!("{:?}", SourceElaboration::codes(&e)));
    assert_eq!(run(&a).to_string(), run(&b).to_string(), "the buck loaded twice");
}

#[test]
fn the_design_is_not_written() {
    // DIG-09 AC 13, C88: `Design::dump()` is equal before and after elaboration, the POM's
    // placements of hoisted modules (`let gate = transition(..)`) included.
    for (case, design, top) in InvariantCases::invariant_cases() {
        let before = design.dump();
        let diagnostics = design.diagnostics().to_vec();
        piperine_language::elaboration::Elaborator::new(&design).run(&top).unwrap_or_else(|e| panic!("{case}: {:?}", SourceElaboration::codes(&e)));
        assert_eq!(design.dump(), before, "{case}");
        assert_eq!(design.diagnostics(), diagnostics.as_slice(), "{case}");
    }
}

#[test]
fn every_ir_passes_check() {
    // DIG-09 AC 14, C89: every `Ir` returned has an empty `check()`.
    for (case, design, top) in InvariantCases::invariant_cases() {
        let ir = piperine_language::elaboration::Elaborator::new(&design).run(&top).unwrap_or_else(|e| panic!("{case}: {:?}", SourceElaboration::codes(&e)));
        assert!(ir.check().is_empty(), "{case}: {:?}", ir.check());
    }
}

#[test]
fn the_core_goldens_are_unchanged() {
    // DIG-07 AC 2, C62: the seven M1 twins of `tests/e2e/twins/` elaborate to the text pinned in
    // `tests/fixtures/elab/*.txt`, which this feature never edits. `diode_rev` came after the
    // other six were pinned: its fixture is its print at the feature's base (`9aa03fe8`, the
    // `ir-rust` merge), added by the fix round (verification F10).
    let twins = [("divider", "Divider"), ("diode_iv", "DiodeIv"), ("diode_series", "DiodeSeries"), ("ac_rc", "AcRc"), ("tran_rc", "TranRc"), ("isrc_r", "IsrcR"), ("diode_rev", "DiodeRev")];
    let fixtures = std::fs::read_dir(format!("{}/tests/fixtures/elab", env!("CARGO_MANIFEST_DIR"))).expect("the fixtures").filter_map(|e| e.ok()).filter(|e| e.path().extension().is_some_and(|x| x == "txt") && e.path().file_stem().is_some_and(|s| s != "buck")).count();
    assert_eq!(fixtures, twins.len(), "one fixture per pinned twin (`buck.txt` is the pin of the whole buck, `elab_buck`)");
    let twin = |file: &str| {
        let path: std::path::PathBuf = [env!("CARGO_MANIFEST_DIR"), "..", "..", "tests", "e2e", "twins", &format!("{file}.msl")].iter().collect();
        piperine_language::pom::Design::builder().root_file(path).build()
    };
    for (file, top) in twins {
        let ir = piperine_language::elaboration::Elaborator::new(&twin(file)).run(top).unwrap_or_else(|e| panic!("{file}: {:?}", SourceElaboration::codes(&e)));
        let golden = std::fs::read_to_string(format!("{}/tests/fixtures/elab/{file}.txt", env!("CARGO_MANIFEST_DIR"))).expect("the fixture");
        assert_eq!(ir.print_structural(), golden, "{file}");
        assert!(ir.check().is_empty(), "{file}");
    }
}

#[test]
fn cross_tolerances_lower_to_the_event() {
    // FIX-12 AC 1 and 2: `cross(a, ttol: 1p)`, `cross(a, etol: 1u)`, `cross(a, gnd, 1p, 1u)` and a param
    // tolerance lower onto the event; a tolerance left out stays absent (the solver's default).
    let src = "module M(a: Electrical, out q: Bit = false) { signal over: Tracked; tt: f64 = 2p; }\n\
               analog for M { potential(over) +> v(a) - 0.5; }\n\
               digital for M {\n\
                 on cross(over) { q <- true; }\n\
                 on cross(over, ttol: 1p) { q <- true; }\n\
                 on cross(over, etol: 1u) { q <- true; }\n\
                 on cross(over, gnd, 1p, 1u) { q <- true; }\n\
                 on cross(over, gnd, tt, None) { q <- true; }\n\
               }\n\
               module Top() { signal n: Electrical; signal q: Bit; let m = M(n, q); }";
    let ir = SourceElaboration::ir(src, "Top");
    let m = Read { ir: &ir }.body("M");
    use piperine_ir::{EventSource, Expression, IrReal};
    let tolerances: Vec<(Option<&Expression>, Option<&Expression>)> = m
        .events()
        .iter()
        .map(|e| match e.source {
            EventSource::Cross { ttol, etol, .. } => (ttol.map(|t| ir.expression(t)), etol.map(|t| ir.expression(t))),
            ref other => panic!("a cross: {other:?}"),
        })
        .collect();
    let (p, u) = (Expression::Real(IrReal::new(1e-12)), Expression::Real(IrReal::new(1e-6)));
    assert_eq!(tolerances[0], (None, None), "left out: no tolerance");
    assert_eq!(tolerances[1], (Some(&p), None), "named ttol");
    assert_eq!(tolerances[2], (None, Some(&u)), "named etol");
    assert_eq!(tolerances[3], (Some(&p), Some(&u)), "both, by position after `b`");
    assert!(matches!(tolerances[4], (Some(Expression::Param(_)), None)), "a param, with None: {:?}", tolerances[4]);
}

#[test]
fn a_cross_with_no_etol_takes_the_abstol_of_the_nature_it_crosses() {
    // CORE-05 AC 1 (§17.3 rule 2, §4 rule 5): the default `etol` is the `ABSTOL` of the nature of the quantity crossed, whatever
    // the natures its defining expression reads: of an explicit node, of a port, of a node a generic module or function takes,
    // and of the other end where the first is `gnd`. A nature that keeps the default 1 uV leaves it to the session, and an
    // `etol` written stands.
    let src = "pub struct Level;\n\
               pub nature Coarse;\n\
               impl Potential<Level> for Coarse { const ABSTOL: f64 = 10m; }\n\
               module Watch<N: Continuous>(a: N) -> Event { cross(a) }\n\
               fn risen<N: Continuous>(a: N) -> Event { cross(a) }\n\
               module M(a: Electrical, c: Coarse, out q: Bit = false) { signal over: Coarse; }\n\
               analog for M { potential(over) +> v(a) - 0.5; }\n\
               digital for M {\n\
                 on cross(over) { q <- true; }\n\
                 on cross(c, gnd, None, None) { q <- true; }\n\
                 on cross(gnd, c) { q <- true; }\n\
                 on Watch(over) { q <- true; }\n\
                 on risen(over) { q <- true; }\n\
                 on cross(over, etol: 1u) { q <- true; }\n\
                 on cross(a) { q <- true; }\n\
               }\n\
               module Top() { signal n: Electrical; signal c: Coarse; signal q: Bit; let m = M(n, c, q); }\n\
               analog for Top { potential(c) +> 1.0; }";
    let ir = SourceElaboration::ir(src, "Top");
    use piperine_ir::{EventSource, Expression};
    let tolerances: Vec<Option<f64>> = Read { ir: &ir }
        .body("M")
        .events()
        .iter()
        .map(|event| match event.source {
            EventSource::Cross { ttol: None, etol, .. } => etol.map(|etol| match ir.expression(etol) {
                Expression::Real(real) => real.get(),
                other => panic!("a constant: {other:?}"),
            }),
            ref other => panic!("a cross with no ttol: {other:?}"),
        })
        .collect();
    let coarse = Some(10e-3);
    assert_eq!(tolerances, [coarse, coarse, coarse, coarse, coarse, Some(1e-6), None]);
}

#[test]
fn a_cross_tolerance_that_is_not_constant_is_p0001() {
    // FIX-12 AC 4, re-pinned by T228 (D-3, row 5 of T1; the name is kept, older ledgers cite it): a tolerance that reads a carrier or a probe is later than `param` and
    // is `E0188` at the checker, the code of every staged argument (row 5 of T1), no longer the `P0001` of the form refusal; a block with a local of a constant is stage `const`,
    // which row 5 admits: it was `P0001` and is accepted now, the design elaborating with the block's value as the event's
    // `ttol` (asserted below; nothing refuses the `let` inside the tolerance)
    for tolerance in ["v(a)", "c"] {
        let src = format!(
            "module M(a: Electrical, in c: Bit<f64>, out q: Bit = false) {{ signal over: Tracked; }}\n\
             analog for M {{ potential(over) +> v(a) - 0.5; }}\n\
             digital for M {{ on cross(over, ttol: {tolerance}) {{ q <- true; }} }}\n\
             module Top() {{ signal n: Electrical; signal c: Bit<f64> = 0.0; signal q: Bit; let m = M(n, c, q); }}"
        );
        let err = SourceElaboration::run(&src, "Top").expect_err(tolerance);
        assert_eq!(SourceElaboration::codes(&err), ["E0188"], "{tolerance}");
        assert!(err[0].diagnostic.message.contains("the argument of the parameter `ttol` admits at most `param`"), "{tolerance}: {}", err[0].diagnostic.message);
    }
    let block = "module M(a: Electrical, out q: Bit = false) { signal over: Tracked; }\n\
                 analog for M { potential(over) +> v(a) - 0.5; }\n\
                 digital for M { on cross(over, ttol: { let t = 1p; t }) { q <- true; } }\n\
                 module Top() { signal n: Electrical; signal q: Bit; let m = M(n, q); }";
    let ir = SourceElaboration::ir(block, "Top");
    use piperine_ir::{EventSource, Expression, IrReal};
    let events = Read { ir: &ir }.body("M").events();
    assert_eq!(events.len(), 1, "one event: {events:?}");
    match events[0].source {
        EventSource::Cross { ttol, etol, .. } => {
            // the `let` of a value is a local, as in a body: the block binds `t` and gives it
            let Some(Expression::Block { statements, value: Some(value) }) = ttol.map(|t| ir.expression(t)) else { panic!("a block: {ttol:?}") };
            let [statement] = statements.as_slice() else { panic!("one `let`: {statements:?}") };
            let piperine_ir::Statement::Let { local, initial_value: bound } = ir.statement(*statement) else { panic!("a `let`") };
            assert_eq!(ir.expression(*bound), &Expression::Real(IrReal::new(1e-12)), "the `let` binds the constant");
            assert_eq!(ir.expression(*value), &Expression::Local(*local), "the block's value is the ttol");
            assert_eq!(etol, None, "no etol");
        }
        ref other => panic!("a cross: {other:?}"),
    }
}

#[test]
fn an_event_function_call_lowers_to_its_body_event() {
    // §13 rule 7, design D14 (UE-04 AC 1, 2): a call of `fn handshake(req, ack) -> Event { req.rise() && ack }` is inlined
    // where it stands, so a reaction headed by it elaborates to the very body of one headed by `req.rise() && ack`; in a
    // module result and a nested function it is the same event, and an `||` of two calls is two events of one reaction
    let function = "fn handshake(req: Bit, ack: Bit) -> Event { req.rise() && ack }\n";
    let module = "module M(in req: Bit, in ack: Bit, out q: Bit = false) { }\n";
    let by_function = SourceElaboration::ir(&format!("{function}{module}digital for M {{ on handshake(req, ack) {{ q <- true; }} }}"), "M");
    let by_hand = SourceElaboration::ir(&format!("{module}digital for M {{ on req.rise() && ack {{ q <- true; }} }}"), "M");
    assert_eq!(Read { ir: &by_function }.body("M").events().len(), 1, "one event: the body's");
    assert_eq!(by_function.print_structural(), by_hand.print_structural(), "the call is the event its body writes");
    // the function's parameters are the call's arguments, not the names of the function: swapped arguments swap the event
    let swapped = SourceElaboration::ir(&format!("{function}{module}digital for M {{ on handshake(ack, req) {{ q <- true; }} }}"), "M");
    let swapped_by_hand = SourceElaboration::ir(&format!("{module}digital for M {{ on ack.rise() && req {{ q <- true; }} }}"), "M");
    assert_eq!(swapped.print_structural(), swapped_by_hand.print_structural(), "ack rises with req high");
    // a function that calls another: the outer guard applies to the inner event
    let nested = format!("{function}fn gated(req: Bit, ack: Bit, en: Bit) -> Event {{ handshake(req, ack) && en }}\nmodule N(in req: Bit, in ack: Bit, in en: Bit, out q: Bit = false) {{ }}\n");
    let by_nesting = SourceElaboration::ir(&format!("{nested}digital for N {{ on gated(req, ack, en) {{ q <- true; }} }}"), "N");
    let nested_by_hand = SourceElaboration::ir(&format!("module N(in req: Bit, in ack: Bit, in en: Bit, out q: Bit = false) {{ }}\ndigital for N {{ on req.rise() && ack && en {{ q <- true; }} }}"), "N");
    assert_eq!(by_nesting.print_structural(), nested_by_hand.print_structural(), "the nested call is its body's event under the outer guard");
    // a module-body `let`: the same event where it is named
    let named = SourceElaboration::ir(&format!("{function}module L(in req: Bit, in ack: Bit, out q: Bit = false) {{ let ready = handshake(req, ack); }}\ndigital for L {{ on ready {{ q <- true; }} }}"), "L");
    let named_by_hand = SourceElaboration::ir("module L(in req: Bit, in ack: Bit, out q: Bit = false) { }\ndigital for L { on req.rise() && ack { q <- true; } }", "L");
    assert_eq!(named.print_structural(), named_by_hand.print_structural(), "a body let of the call is the call's event");
    // read in a guard and in a body: the event its body writes, read as a `bool` there (§13 rules 2 and 9)
    let guarded = SourceElaboration::ir(&format!("{function}module G(in req: Bit, in ack: Bit, in en: Bit, out q: Bit = false) {{ }}\ndigital for G {{ on en.rise() && handshake(req, ack) {{ q <- true; }} }}"), "G");
    // `en.rise()` heads it and the call's event (`req` rising, guarded by `ack`) is appended for the guard to read as `fired`
    assert_eq!(Read { ir: &guarded }.body("G").events().len(), 2, "a guard that reads the call appends its event");
    let read = SourceElaboration::ir(&format!("{function}module R(in req: Bit, in ack: Bit, out q: Bit = false) {{ }}\ndigital for R {{ on req.rise() || ack.rise() {{ q <- handshake(req, ack); }} }}"), "R");
    // the head's two events and the one the body's read appends (the call's event, guarded by `ack`): `fired` of the third
    assert_eq!(Read { ir: &read }.body("R").events().len(), 3, "a body that reads the call appends its event");
}

/// The reaction of `module M(clk, en, q)` on a head, over functions written before it.
pub(super) struct Head;

impl Head {
    /// The module the reaction is of.
    const MODULE: &'static str = "module M(in clk: Bit, in en: Bit, out q: Bit = false) { }\n";

    /// The source of `module M` reacting on `head`, with `functions` written before it.
    pub(super) fn source(functions: &str, head: &str) -> String {
        format!("{functions}{}digital for M {{ on {head} {{ q <- true; }} }}", Head::MODULE)
    }

    /// The elaborated IR of `module M` reacting on `head`, with `functions` written before it.
    pub(super) fn reaction(functions: &str, head: &str) -> String {
        SourceElaboration::ir(&Head::source(functions, head), "M").print_structural()
    }

    /// The reaction on `head`, with the guard of its event `E<k>` written as `guards[k]`: a choice between events reads its
    /// condition before the test of the event it leads to (§1.8.3), an order no head writes.
    pub(super) fn guarded_by(head: &str, guards: &[&str]) -> String {
        let written = |line: &str| {
            let event = line.trim_start().strip_prefix("event E").and_then(|rest| rest.split_once(' ')).and_then(|(k, _)| k.parse::<usize>().ok());
            match (event, line.split_once(" guard ")) {
                (Some(k), Some((fired, _))) => format!("{fired} guard {}\n", guards[k]),
                _ => format!("{line}\n"),
            }
        };
        Head::reaction("", head).lines().map(written).collect()
    }

    /// The reaction on the rise of `clk` where `en` holds and on its fall where it does not, each chosen by `en`.
    pub(super) fn chosen_by_enable() -> String {
        Head::guarded_by("(clk.rise() && en) || (clk.fall() && !en)", &["((en && (!clk.prev())) && clk)", "(((!en) && clk.prev()) && (!clk))"])
    }

    /// The diagnostics the elaboration of `module M` reacting on `head` is refused with.
    fn refusal(functions: &str, head: &str) -> Vec<piperine_language::pom::DesignDiagnostic> {
        SourceElaboration::run(&Head::source(functions, head), "M").expect_err("the event function is refused")
    }
}

#[test]
fn an_event_function_binds_its_arguments_as_a_call_does() {
    // §3.2.2 to §3.2.4 and §3.2.9 with §13 rule 7 (UE-04 AC 1): `a` and `b` are optional, so `edge(clk, b: Some(false))`
    // leaves `a` out (`unwrap_or(true)`), binds `b`, and fires on every rise; a named argument takes its place whatever
    // its position, and a value written for an `Option` parameter is the `Some` of it
    let function = "fn edge(c: Bit, a: Option<bool>, b: Option<bool>) -> Event { c.rise() && a.unwrap_or(true) && b.unwrap_or(false) }\n";
    // re-pinned by T250 (C148): `unwrap_or(d)` is the call of the `std` method on the `Option<bool>` enum; a value given is its
    // `Some`, and a left-out argument is the `omitted()` of its `Omittable` impl (§3.2.2), the `None` (the pair this compared to,
    // `if flag { payload } else { d }`, is gone)
    let unwrapped = |given: Option<bool>, default: bool| match given {
        Some(value) => format!("\"std::option::Option<T>.unwrap_or::<bool>\"((\"Option<bool>\"::Some({value}) : type \"std::option::Option<bool>\"), {default})"),
        None => format!("\"std::option::Option<T>.unwrap_or::<bool>\"(\"std::option::Option<T>.std::traits::Omittable.omitted::<bool>\"(), {default})"),
    };
    let guard = |a: Option<bool>, b: Option<bool>| format!("event E0 changed clk guard ((((!clk.prev()) && clk) && {}) && {})\n  reaction R0 on (E0)\n    q <- true\n", unwrapped(a, true), unwrapped(b, false));
    let holds = |head: &str, a: Option<bool>, b: Option<bool>| {
        let printed = ArenaPaths::named(&Head::reaction(function, head));
        assert!(printed.contains(&guard(a, b)), "{head}: {}\nin:\n{printed}", guard(a, b));
    };
    holds("edge(clk, b: Some(true))", None, Some(true));
    holds("edge(clk)", None, None);
    holds("edge(clk, Some(false))", Some(false), None);
    holds("edge(clk, b: Some(true), a: Some(false))", Some(false), Some(true));
    assert_ne!(Head::reaction(function, "edge(clk, b: Some(true))"), Head::reaction(function, "edge(clk, a: Some(true))"), "`a` and `b` are not interchanged");
}

#[test]
fn an_event_function_body_may_hold_lets_before_its_event() {
    // §3 rules 6 and 15 with §13: a `let` of the body names a value of the call's arguments and the event reads it
    let function = "fn armed(c: Bit, e: Bit) -> Event { let ready = e; c.rise() && ready }\n";
    assert_eq!(Head::reaction(function, "armed(clk, en)"), Head::reaction("", "clk.rise() && en"));
    assert_eq!(Head::reaction(function, "armed(en, clk)"), Head::reaction("", "en.rise() && clk"), "the let reads the argument of this call");
}

#[test]
fn an_event_function_may_recurse_while_its_decisions_fold() {
    // §3 rule 12: `any(clk, 2)` unrolls to three rise events of one reaction (`n` = 2, 1, 0), the decision `n <= 0` folding
    // in each call; the same recursion without its end is `E0126` naming the function
    let function = "fn any(c: Bit, n: i32) -> Event { if n <= 0 { c.rise() } else { c.rise() || any(c, n - 1) } }\n";
    assert_eq!(Head::reaction(function, "any(clk, 2)"), Head::reaction("", "clk.rise() || clk.rise() || clk.rise()"));
    let endless = format!("fn any(c: Bit) -> Event {{ c.rise() || any(c) }}\nmodule M(in clk: Bit, out q: Bit = false) {{ }}\ndigital for M {{ on any(clk) {{ q <- true; }} }}");
    let refused = SourceElaboration::run(&endless, "M").expect_err("a recursion that never ends");
    assert_eq!(SourceElaboration::codes(&refused), ["E0126"]);
    assert!(refused[0].diagnostic.message.contains("`any`"), "{}", refused[0].diagnostic.message);
}

#[test]
fn an_event_method_runs_the_function_its_impl_gives() {
    // §3.7.8 with §13 rule 7: a trait function that ends in `;` and returns `Event` is the body its `impl` gives for the
    // receiver's type, called as a method, by a path and through a bound
    let functions = "trait Armed { fn fires(self, c: Bit) -> Event; }\nimpl Armed for bool { fn fires(self, c: Bit) -> Event { c.rise() && self } }\nfn through<T: Armed>(a: T, c: Bit) -> Event { a.fires(c) }\n";
    let by_hand = Head::reaction("", "clk.rise() && en");
    assert_eq!(Head::reaction(functions, "en.fires(clk)"), by_hand, "as a method");
    assert_eq!(Head::reaction(functions, "Armed::fires(en, clk)"), by_hand, "by a path");
    assert_eq!(Head::reaction(functions, "through(en, clk)"), by_hand, "through a bound");
}

#[test]
fn a_generic_event_function_runs_for_the_nature_it_is_called_at() {
    // §3.8 with §13 rule 7 (UE-04 AC 1): `crossed<N>` is the `cross` of the potential of its argument, whose nature each
    // call instantiates: the same function is the electrical crossing for an `Electrical` node and the thermal one for a
    // `Thermal` node
    let function = "fn crossed<N: Continuous>(a: N) -> Event { cross(a) }\n";
    let design = |head: &str| {
        let module = "module M(a: Electrical, t: Thermal, out q: Bit = false) { }\n";
        let top = "module Top() { signal n: Electrical; signal h: Thermal; signal q: Bit; let m = M(n, h, q); }";
        SourceElaboration::ir(&format!("{function}{module}digital for M {{ on {head} {{ q <- true; }} }}\n{top}"), "Top").print_structural()
    };
    assert_eq!(design("crossed(a)"), design("cross(a)"), "an electrical node");
    assert_eq!(design("crossed(t)"), design("cross(t)"), "a thermal node");
    assert_ne!(design("crossed(a)"), design("crossed(t)"), "two instances of one function");
}

#[test]
fn an_event_function_as_the_result_of_a_module_is_its_event_in_the_module_frame() {
    // §13 (UE-04 AC 1): `module Ready(..) -> Event { handshake(c, e) }` placed in a head is the event of its body, over the
    // module's own ports (`Ready#[0].c`, `Ready#[0].e`)
    let functions = "fn handshake(c: Bit, e: Bit) -> Event { c.rise() && e }\nmodule Ready(in c: Bit, in e: Bit) -> Event { handshake(c, e) }\n";
    let printed = Head::reaction(functions, "Ready(clk, en)");
    assert!(printed.contains("event E0 changed Ready#[0].c guard (((!Ready#[0].c.prev()) && Ready#[0].c) && Ready#[0].e)"), "{printed}");
}

#[test]
fn an_event_function_chooses_between_events_by_a_value_decided_at_the_instant() {
    // §13 rules 1 and 7 with §3 rules 6 and 15: an `if` whose condition reads a carrier chooses between events, each
    // branch's event guarded by the choice, `(c && e1) || (!c && e2)`; a `let` reassigned in a `for` over constant bounds
    // is read by the choice; a `match` over the carrier is one arm per disjunct
    let by_if = "fn pick(c: Bit, s: Bit) -> Event { if s { c.rise() } else { c.fall() } }\n";
    assert_eq!(Head::reaction(by_if, "pick(clk, en)"), Head::chosen_by_enable());
    assert_ne!(Head::reaction(by_if, "pick(clk, en)"), Head::reaction(by_if, "pick(en, clk)"), "the choice reads the argument of the call");
    let chain = "fn tier(c: Bit, a: Bit, b: Bit) -> Event { if a { c.rise() } else if b { c.fall() } else { c.changed() } }\n";
    let guards = ["((en && (!clk.prev())) && clk)", "((((!en) && en) && clk.prev()) && (!clk))", "((!en) && (!en))"];
    let nested = Head::guarded_by("(clk.rise() && en) || ((clk.fall() && en) && !en) || (clk.changed() && !en && !en)", &guards);
    assert_eq!(Head::reaction(chain, "tier(clk, en, en)"), nested, "an `else if` nests the choice");
    let counted = "fn counted(c: Bit, s: Bit) -> Event { let n = 0; for i in 0..3 { n += 1; } if s && n == 3 { c.rise() } else { c.fall() } }\n";
    let found = SourceElaboration::ir(&Head::source(counted, "counted(clk, en)"), "M");
    assert_eq!(Read { ir: &found }.body("M").events().len(), 2, "a `let` built by a `for` and read by the choice: both branches are events");
    let matched = "fn chosen(c: Bit, s: Bit) -> Event { match s { true => c.rise(), false => c.fall() } }\n";
    assert_eq!(Head::reaction(matched, "chosen(clk, en)"), Head::chosen_by_enable(), "one event per arm of a `match` over a carrier, guarded by the arm");
}

#[test]
fn an_event_function_that_emits_or_loops_without_end_is_refused_by_name() {
    // §3 rule 5 with §19 rule 10: a `fn` that calls `emit` is callable only in a reaction or `analog`, and an event
    // function is called in an event position, so the checker refuses it with `E0601`, the effect *emits* (Appendix B.2.1; re-pinned by
    // spec-closure T211, it was `E0122`), before elaboration
    let emitting = "fn noisy(c: Bit) -> Event { emit(\"x\", a: 1); c.rise() }\n";
    let refused = Head::refusal(emitting, "noisy(clk)");
    assert_eq!(SourceElaboration::codes(&refused), ["E0601"], "{refused:?}");
    // §11 rule 12: a loop that gives the event has a constant trip count; this one goes on for as long as the run says
    let endless = "fn spin(c: Bit, s: bool) -> Event { loop { if s { return c.rise(); } } }\n";
    let refused = Head::refusal(endless, "spin(clk, en)");
    assert_eq!(SourceElaboration::codes(&refused), ["E0416"], "{refused:?}");
}

#[test]
fn a_model_may_write_its_own_rise_on_its_own_nature() {
    // §3.3.7 with §22.1 (CC-11, S14): `rise` is a method of `std` written in MSL like any other, so a nature of the model
    // that declares its own is read by its own body, and the edge of a `Bit` is the one `std/values.msl` writes
    let own = "nature Pulse; impl Discrete<bool> for Pulse {}\nimpl Pulse { fn rise(self) -> Event { self.changed() && self } }\nmodule M(in p: Pulse, out q: Bit = false) { }\ndigital for M { on p.rise() { q <- true; } }";
    let written = "nature Pulse; impl Discrete<bool> for Pulse {}\nmodule M(in p: Pulse, out q: Bit = false) { }\ndigital for M { on p.changed() && p { q <- true; } }";
    assert_eq!(SourceElaboration::ir(own, "M").print_structural(), SourceElaboration::ir(written, "M").print_structural());
}

#[test]
fn a_carrier_method_called_by_its_path_lowers_as_the_method_call_does() {
    // §3.1.3: `Changes::changed(c)` and `Changes::prev(c)` are the event and the previous value `c.changed()` and `c.prev()` are
    let by_method = SourceElaboration::ir(&EdgeSource::edges("on c.changed() { q <- c.prev(); }"), "Top").print_structural();
    let by_path = SourceElaboration::ir(&EdgeSource::edges("on Changes::changed(c) { q <- Changes::prev(c); }"), "Top").print_structural();
    assert_eq!(by_path, by_method);
}

#[test]
fn an_event_passed_as_self_to_a_method_runs_the_method_of_its_impl() {
    // §3.7.8 with C64: an `Event`'s own ranks come before those of the `bool` it reads as, so with `impl Tr for Event` and
    // `impl Low for bool` both giving `g`, `c.rise().g()` calls `Event`'s; the event passed as `self` in a reaction body is whether
    // it fired (§13 rule 2), a `bool`
    let source = "trait Tr { fn g(self) -> bool; }\n\
                  impl Tr for Event { fn g(self) -> bool { false } }\n\
                  trait Low { fn g(self) -> bool; }\n\
                  impl Low for bool { fn g(self) -> bool { true } }\n\
                  module Top() { signal c: Bit = false; signal d: Bit = false; }\n\
                  digital for Top { on c.changed() { d <- c.rise().g(); } }\n";
    let ir = SourceElaboration::ir(source, "Top");
    let called: Vec<_> = ir.functions().filter(|function| function.name().ends_with(".g")).collect();
    let [method] = called.as_slice() else { panic!("one `g` is called: {}", ir.print_structural()) };
    assert!(method.name().contains("Event"), "the `g` of `impl Tr for Event`: {}", method.name());
    assert_eq!(method.params().iter().map(|parameter| parameter.value_type.clone()).collect::<Vec<_>>(), [ValueType::Bool]);
}

#[test]
fn name11_ac3_e1_e2_written_two_event_values_give() {
    // NAME-11 AC 3, C90: `e1 || e2` of two `Event`s is an event that fires when either fires, and the one reaction on it is one
    // reaction (it runs once in a microstep that both fire in)
    let src = EdgeSource::edges("on c.changed() || d.changed() { q <- true; }");
    let ir = SourceElaboration::ir(&src, "Top");
    let read = Read { ir: &ir };
    let m = read.body("M");
    let c = m.carriers().iter().position(|k| k.name == "c").expect("c") as u32;
    let d = m.carriers().iter().position(|k| k.name == "d").expect("d") as u32;
    use piperine_ir::EventSource;
    let sources: Vec<EventSource> = m.events().iter().map(|event| event.source.clone()).collect();
    assert_eq!(sources, vec![EventSource::Changed(c), EventSource::Changed(d)], "either event fires it");
    assert_eq!(m.reactions().len(), 1, "one reaction, however many of the two fire in the microstep");
    assert!(m.events().iter().all(|event| event.guard.is_none()), "no guard: an event alone decides");
}

#[test]
fn name11_ac4_e_c_written_e_event_c_bool() {
    // NAME-11 AC 4, C91: `e && c` with `e: Event` and `c: bool` is an event that fires when `e` fires and `c`, read in that microstep,
    // holds: `c` is the guard of the event of `e`
    let src = EdgeSource::edges("on c.changed() && d == 3 { q <- true; }");
    let ir = SourceElaboration::ir(&src, "Top");
    let read = Read { ir: &ir };
    let m = read.body("M");
    let c = m.carriers().iter().position(|k| k.name == "c").expect("c") as u32;
    use piperine_ir::EventSource;
    assert_eq!(m.events().len(), 1);
    assert_eq!(m.events()[0].source, EventSource::Changed(c));
    let guard = m.events()[0].guard.expect("the `bool` is the guard");
    assert_eq!(ir.expression_type(guard), &ValueType::Bool);
    let text = ir.print_structural();
    assert!(text.contains("guard (d == 3u8)"), "{text}");
}

#[test]
fn edge12_guard_reads_rise_b_changed_event_fire() {
    // edge case 12, C388: `on c.rise() && !d.changed()` fires when `c` rises in a microstep in which `d` did not change: `!d.changed()`
    // is the `bool` "the event of `d` did not fire in this microstep", a guard of the event of `c`
    let src = EdgeSource::edges("on c.rise() && !d.changed() { q <- true; }");
    let ir = SourceElaboration::ir(&src, "Top");
    let read = Read { ir: &ir };
    let m = read.body("M");
    let c = m.carriers().iter().position(|k| k.name == "c").expect("c") as u32;
    let d = m.carriers().iter().position(|k| k.name == "d").expect("d") as u32;
    use piperine_ir::EventSource;
    let sources: Vec<EventSource> = m.events().iter().map(|event| event.source.clone()).collect();
    assert_eq!(sources, vec![EventSource::Changed(d), EventSource::Changed(c)], "the event `!d.changed()` reads is the one of `d`");
    assert_eq!(m.reactions().len(), 1, "one reaction, on the event of `c` alone");
    let guard = m.events()[1].guard.expect("the guard of the event of `c`");
    assert_eq!(ir.expression_type(guard), &ValueType::Bool);
    let text = ir.print_structural();
    assert!(text.contains("guard (((!c.prev()) && c) && (!fired(E0)))"), "{text}");
}

#[test]
fn two_fitting_resolver_impls_are_e0181() {
    // §5.2.15: the `impl Resolve` is chosen by the driven type `X`; a module that only reads a resolved carrier sees `V` and
    // has no `X` of its own (`resolved` with no type), and the net's `X` is its drivers'. A net nobody drives takes the nature's
    // only `impl`, else its `impl Resolve<V>`; two with none of them `Resolve<V>` leave the choice open, `E0181` naming the
    // carrier, never the first `impl` written
    let flag = "impl Resolve<bool, u8> for Counted { fn resolve<const N: usize>(d: [bool; N]) -> u8 { 1 } }\n";
    let signed = "impl Resolve<i8, u8> for Counted { fn resolve<const N: usize>(d: [i8; N]) -> u8 { 2 } }\n";
    for (first, second) in [(flag, signed), (signed, flag)] {
        let source = format!("nature Counted; impl Discrete<u8> for Counted {{}}\n{first}{second}module Reader(c: Counted) {{ }}\nmodule Top() {{ signal n: Counted; let r = Reader(n); }}");
        let refused = SourceElaboration::run(&source, "Top").expect_err("two impls fit an undriven net");
        assert_eq!(SourceElaboration::codes(&refused), ["E0181"], "{source}: {refused:?}");
        let message = &refused[0].diagnostic.message;
        assert!(message.contains("`n`") && message.contains("Counted"), "{message}");
    }
    // a drive in another module picks the `impl` of the whole net: the declaring module, which only reads `n`, has no `X`
    for (first, second) in [(flag, signed), (signed, flag)] {
        let source = format!("nature Counted; impl Discrete<u8> for Counted {{}}\n{first}{second}module Flag(c: Counted) {{ c = true; }}\nmodule Top() {{ signal n: Counted; let f = Flag(n); }}");
        let ir = SourceElaboration::ir(&source, "Top");
        let text = ir.print_structural();
        assert!(text.contains("carrier n: u8 resolved\n") && text.contains("carrier c: u8 resolved bool"), "{text}");
        let resolution = ir.nets().find(|net| net.path() == "Top.n").and_then(|net| net.resolution()).unwrap_or_else(|| panic!("`Top.n` is resolved:\n{text}"));
        assert_eq!(resolution.driven, ValueType::Bool, "the net is driven with `Flag`'s `bool`");
    }
    // the nature's only `impl` still resolves the net nobody drives
    let one = "nature Single; impl Discrete<u8> for Single {}\n\
               impl Resolve<bool, u8> for Single { fn resolve<const N: usize>(d: [bool; N]) -> u8 { 1 } }\n\
               module Reader(c: Single) { }\nmodule Top() { signal n: Single; let r = Reader(n); }";
    let ir = SourceElaboration::ir(one, "Top");
    let text = ir.print_structural();
    assert!(text.contains("carrier n: u8 resolved\n"), "{text}");
    let resolution = ir.nets().find(|net| net.path() == "Top.n").and_then(|net| net.resolution()).unwrap_or_else(|| panic!("`Top.n` is resolved:\n{text}"));
    assert_eq!(resolution.driven, ValueType::Bool, "the only `impl` gives the net its `X`");
}

#[test]
fn a_guard_with_a_match_runs() {
    let source = "module Top(in clk: Bit, in sel: Bit<u8>, out q: Bit = false) { }\n\
        digital for Top { on clk.rise() && match sel { 0u8 => false, _ => true } { q <- true; } }\n";
    SourceElaboration::ir(source, "Top");
}
