//! Scope: modules, nodes and placements of `piperine_language::elaboration`: the body of a
//! module (its params and nodes, ports first, natures lowered once with their tolerances), the
//! node table and the instance tree. Placement of children joins later.



use piperine_ir::HistoryOperator;
use piperine_language_fixtures::elaboration::SourceElaboration;
#[test]
fn an_empty_module_is_an_empty_body() {
    let ir = SourceElaboration::ir("module Top() { }", "Top");
    let body = ir.bodies().next().expect("one body");
    assert_eq!(body.name(), "Top");
    assert!(body.params().is_empty() && body.nodes().is_empty() && body.branches().is_empty());
    assert!(body.limits().is_empty() && body.stimuli().is_empty() && body.locals().is_empty());
    assert!(body.analog().is_none(), "no analog block, none lowered");
    assert!(body.children().is_empty());
    let top = ir.top();
    assert!(top.children().next().is_none() && top.bindings().is_empty() && top.params().is_empty());
    assert_eq!(ir.nodes().count(), 0);
}

#[test]
fn a_node_initial_value_that_reads_a_param_is_folded_per_variant() {
    // AS-15 AC 2 (it was `P0001` before `analog-structure` T34): the param is a key of the body, so the
    // variant `Top~p=1.0` holds the value of `p` as the node's initial value; it is not structural, since no initial value makes a
    // param so (§8.1.2, decision of 2026-12-24)
    let ir = SourceElaboration::ir("module Top() { p: f64 = 1.0; signal n: Electrical = p; }", "Top");
    let top = ir.bodies().find(|b| b.name() == "Top~p=1.0").expect("the variant of p = 1.0");
    assert_eq!(top.nodes().iter().map(|n| n.initial_value).collect::<Vec<_>>(), [Some(piperine_ir::IrReal::new(1.0))], "n starts at the value of p");
    assert!(!top.params()[0].is_structural(), "an initial value makes no param structural");
    assert_eq!(top.initial_params(), ["p"], "the initial value took the value of p");
}

#[test]
fn electrical_is_lowered_once_with_its_tolerances() {
    let ir = SourceElaboration::ir("module Top() { signal a: Electrical; signal b: Electrical; }", "Top");
    assert_eq!(ir.natures().count(), 1, "one nature however many signals use it");
    let text = ir.print_structural();
    assert!(text.contains("nature Electrical\n  potential Voltage v \"V\" abstol 1e-6\n  flow Current i \"A\" abstol 1e-12\n"), "{text}");
}

#[test]
fn a_raw_signal_name_is_a_node_without_the_prefix() {
    let ir = SourceElaboration::ir("module Top() { signal r#out: Electrical = 0.5; }", "Top");
    let node = ir.node_at("Top.out").expect("the node `out`");
    assert_eq!(node.initial_value().map(|v| v.get()), Some(0.5));
    let body = ir.bodies().next().expect("one body");
    assert_eq!(body.nodes()[0].name, "out");
}

const LEAF: &str = "module Leaf(p: Electrical, q: Electrical) { signal inner: Electrical; }\n";

/// The paths of the instances of an IR.
struct InstancePaths;

impl InstancePaths {
    /// The paths of the instances, in table order.
    fn instance_paths(ir: &piperine_ir::Ir) -> Vec<String> {
        ir.instances().map(|i| i.path().to_string()).collect()
    }
}

#[test]
fn one_body_per_module_one_instance_per_placement() {
    let src = format!("{LEAF}module Mid(p: Electrical) {{ let x = Leaf {{ }}(p, gnd); }}\nmodule Top() {{ signal s: Electrical; let a = Leaf {{ }}(s, gnd); let m = Mid {{ }}(s); }}");
    let ir = SourceElaboration::ir(&src, "Top");
    assert_eq!(ir.bodies().count(), 3, "Top, Leaf and Mid: one body per module");
    assert_eq!(InstancePaths::instance_paths(&ir).len(), 4, "Top, Top.a, Top.m and Top.m.x: one instance per placement");
    assert_eq!(ir.instance_at("Top.a").unwrap().body().id(), ir.instance_at("Top.m.x").unwrap().body().id(), "a module under two parents is one body");
}

#[test]
fn a_module_under_two_parents_is_one_body() {
    let src = format!("{LEAF}module Left() {{ signal s: Electrical; let x = Leaf {{ }}(s, gnd); }}\nmodule Right() {{ signal s: Electrical; let x = Leaf {{ }}(s, gnd); }}\nmodule Top() {{ let l = Left {{ }}(); let r = Right {{ }}(); }}");
    let ir = SourceElaboration::ir(&src, "Top");
    assert_eq!(ir.bodies().filter(|b| b.name() == "Leaf").count(), 1);
    assert_eq!(ir.instances().filter(|i| i.body().name() == "Leaf").count(), 2);
}

#[test]
fn instances_come_in_pre_order() {
    let src = format!("{LEAF}module Mid() {{ signal s: Electrical; let x = Leaf {{ }}(s, gnd); let y = Leaf {{ }}(s, gnd); }}\nmodule Top() {{ let a = Mid {{ }}(); let b = Mid {{ }}(); }}");
    let ir = SourceElaboration::ir(&src, "Top");
    assert_eq!(InstancePaths::instance_paths(&ir), ["Top", "Top.a", "Top.a.x", "Top.a.y", "Top.b", "Top.b.x", "Top.b.y"]);
    // Children, too, in source order.
    assert_eq!(ir.top().children().map(|c| c.name().to_string()).collect::<Vec<_>>(), ["a", "b"]);
}

#[test]
fn paths_start_at_the_top_module() {
    let src = format!("{LEAF}module Top() {{ signal r#out: Electrical; let l = Leaf {{ }}(r#out, gnd); }}");
    let ir = SourceElaboration::ir(&src, "Top");
    let mut nodes: Vec<&str> = ir.nodes().map(|n| n.path()).collect();
    nodes.sort_unstable();
    assert_eq!(nodes, ["Top.l.inner", "Top.out"], "a node is its instance's path and its name without `r#`");
    assert_eq!(ir.node_at("Top.l.inner").unwrap().declared_by().path(), "Top.l");
}

#[test]
fn signals_are_nodes_and_ports_bind_the_parents() {
    let src = format!("{LEAF}module Top() {{ signal s: Electrical; let l = Leaf {{ }}(s, gnd); }}");
    let ir = SourceElaboration::ir(&src, "Top");
    let leaf = ir.instance_at("Top.l").unwrap();
    assert_eq!(leaf.node(0).map(|n| n.path().to_string()), Some("Top.s".to_string()), "port `p` is the parent's `s`, not a node of its own");
    assert_eq!(leaf.binding(1), Some(piperine_ir::NodeRef::Ground), "port `q` is ground");
    assert_eq!(leaf.node(2).map(|n| n.path().to_string()), Some("Top.l.inner".to_string()), "the signal after the ports is the instance's own node");
    assert_eq!(ir.nodes().count(), 2, "a port is never a node of the table");
}

#[test]
fn a_childs_own_signal_is_own_in_the_authored_child_and_real_in_the_instance_table() {
    // S4 closed by `analog-structure` T35 (AS-16; it was `gnd` padding, ELAB-03's M1 amendment): the
    // authored view names the child's own node `own2`; the instance table carries the real node.
    let src = format!("{LEAF}module Top() {{ signal s: Electrical; let l = Leaf {{ }}(s, gnd); }}");
    let ir = SourceElaboration::ir(&src, "Top");
    let child = &ir.top().body().children()[0];
    assert_eq!(child.nodes.len(), 3, "one slot per node of the child's body");
    assert_eq!(child.nodes[2], piperine_ir::Terminal::Own(2), "the own signal is the child's own node");
    assert_eq!(ir.instance_at("Top.l").unwrap().node(2).map(|n| n.path().to_string()), Some("Top.l.inner".to_string()));
}

#[test]
fn a_node_initial_value_is_recorded_on_body_and_design() {
    let ir = SourceElaboration::ir("module Top() { signal n: Electrical = 0.75; }", "Top");
    assert_eq!(ir.bodies().next().unwrap().nodes()[0].initial_value.map(|v| v.get()), Some(0.75));
    assert_eq!(ir.node_at("Top.n").unwrap().initial_value().map(|v| v.get()), Some(0.75));
}

#[test]
fn an_unnamed_placement_is_module_hash_index() {
    let src = format!("{LEAF}module Top() {{ signal s: Electrical; let a = {{ Leaf {{ }}(s, gnd) }}; let named = Leaf {{ }}(s, gnd); let b = {{ Leaf {{ }}(s, gnd) }}; }}");
    let ir = SourceElaboration::ir(&src, "Top");
    assert_eq!(InstancePaths::instance_paths(&ir), ["Top", "Top.Leaf#[0]", "Top.named", "Top.Leaf#[1]"].map(String::from), "k counts the placements with no `let` of that name as written (§21 rule 3)");
}

#[test]
fn a_module_that_places_itself_is_e0341() {
    let src = "module Loop() { let again = Loop { }(); }\nmodule Top() { let l = Loop { }(); }";
    let err = SourceElaboration::run(src, "Top").expect_err("recursion never ends");
    assert_eq!(SourceElaboration::codes(&err), ["E0341"]);
    assert!(err[0].diagnostic.message.contains("Loop"), "{}", err[0].diagnostic.message);
}

#[test]
fn an_operator_of_a_child_that_places_itself_is_e0341_once() {
    // the parent reads the result through the operators in it, which never end
    let src = "module endless(b: f64) -> f64 { 1.0 + endless(b) }\nmodule Child() { pub let r = 1.0 + endless(1.0); }\nmodule Top() { signal n: Bit<u8> = 0; let child = Child(); }\ndigital for Top { on init() { if child.r > 0.0 { n <- 1; } } }";
    let err = SourceElaboration::run(src, "Top").expect_err("the operator never ends");
    assert_eq!(SourceElaboration::codes(&err), ["E0341"]);
}

#[test]
fn a_child_keeps_the_node_its_parent_reaches_through_a_value() {
    // the explicit node of `scaled` is its expression alone in the child, unless a reader of the child's value reaches it; the parent
    // binds the child's own and has none of that name
    let source = |read: &str| {
        format!(
            "module scaled(a: Electrical) -> f64 {{ signal held: Tracked; potential(held) + 1.0 }}\nanalog for scaled {{ potential(held) +> 3.0 * v(a); }}\n\
             module Child(x: Electrical) {{ pub let r = 0.5 + scaled(x); }}\n\
             module Top() {{ signal x: Electrical; signal n: Bit<u8> = 0; let child = Child(x); }}\n\
             digital for Top {{ on at(1n) {{ if {read} > 0.0 {{ n <- 1; }} }} }}\n"
        )
    };
    let held = |read: &str| {
        let ir = SourceElaboration::ir(&source(read), "Top");
        SourceElaboration::node_paths(&ir, "Top.child").into_iter().filter(|path| path.ends_with(".held")).collect::<Vec<_>>()
    };
    assert!(held("v(x)").is_empty(), "nothing reads the value: no node");
    assert_eq!(held("child.r"), ["Top.child.scaled#[0].held"]);
}

#[test]
fn a_module_that_places_itself_through_another_is_e0341() {
    let src = "module A() { let b = B { }(); }\nmodule B() { let a = A { }(); }\nmodule Top() { let a = A { }(); }";
    let err = SourceElaboration::run(src, "Top").expect_err("A -> B -> A never ends");
    assert_eq!(SourceElaboration::codes(&err), ["E0341"]);
    assert!(err[0].diagnostic.message.contains("Top.a.b.a"), "{}", err[0].diagnostic.message);
    assert!(err[0].diagnostic.message.contains('A'), "{}", err[0].diagnostic.message);
}

#[test]
fn an_unconnected_node_stays_in_the_table() {
    let ir = SourceElaboration::ir("module Top() { signal floating: Electrical; }", "Top");
    assert!(ir.node_at("Top.floating").is_some(), "a floating node is the solver's to report (E0503)");
}

/// A cell with a required-free param `cs`, a placement of it through the param `cell` of `Top`,
/// and a parent that may bind it.
const CELL: &str = "module Cell(a: Electrical) { cs: f64 = 1.0; }\nanalog for Cell { i(a, gnd) +> v(a, gnd) * cs; }\n";

/// The instances of an elaborated design, read by path.
struct Placed;

impl Placed {
    /// The value of the first param of the instance at `path`.
    fn first_param(ir: &piperine_ir::Ir, path: &str) -> piperine_ir::TypeConstant {
        *ir.instance_at(path).unwrap_or_else(|| panic!("no instance {path}")).param(0).expect("the instance has a param")
    }
}

#[test]
fn a_placement_through_a_module_param_places_its_template() {
    // PI-04 AC 1, §8.4.9: `cell(x)` with `cell: Cell = Cell { cs: 30.0 }` places a `Cell` with `cs`
    // 30, the instance `Cell(x) { cs: 30.0 }` places
    let through = SourceElaboration::ir(&format!("{CELL}module Top() {{ cell: Cell = Cell {{ cs: 30.0 }}; signal x: Electrical; let c1 = cell(x); }}"), "Top");
    let direct = SourceElaboration::ir(&format!("{CELL}module Top() {{ signal x: Electrical; let c1 = Cell(x) {{ cs: 30.0 }}; }}"), "Top");
    assert_eq!(Placed::first_param(&through, "Top.c1"), piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(30.0)));
    assert_eq!(Placed::first_param(&through, "Top.c1"), Placed::first_param(&direct, "Top.c1"));
    assert_eq!(through.instance_at("Top.c1").map(|i| i.body().name().to_string()), direct.instance_at("Top.c1").map(|i| i.body().name().to_string()));
}

#[test]
fn a_parent_binding_replaces_the_template() {
    // PI-04 AC 2: `Top { cell: Cell { cs: 10.0 } }` replaces the default template
    let src = format!("{CELL}module Top() {{ cell: Cell = Cell {{ cs: 30.0 }}; signal x: Electrical; let c1 = cell(x); }}\nmodule Parent() {{ let t = Top {{ cell: Cell {{ cs: 10.0 }} }}(); }}");
    let ir = SourceElaboration::ir(&src, "Parent");
    assert_eq!(Placed::first_param(&ir, "Parent.t.c1"), piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(10.0)));
    // the same `Top` with its default places the other template: two templates, two bodies
    let both = format!("{CELL}module Top() {{ cell: Cell = Cell {{ cs: 30.0 }}; signal x: Electrical; let c1 = cell(x); }}\nmodule Parent() {{ let t = Top {{ cell: Cell {{ cs: 10.0 }} }}(); let u = Top(); }}");
    let ir = SourceElaboration::ir(&both, "Parent");
    assert_eq!(Placed::first_param(&ir, "Parent.t.c1"), piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(10.0)));
    assert_eq!(Placed::first_param(&ir, "Parent.u.c1"), piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(30.0)));
}

#[test]
fn a_template_leaving_a_required_param_unbound_is_e0319() {
    // PI-04 AC 4, §8.4.2: a template of a module with a required param it does not bind
    let src = "module Cell(a: Electrical) { cs: f64; }\nanalog for Cell { i(a, gnd) +> v(a, gnd) * cs; }\nmodule Top() { cell: Cell = Cell { }; signal x: Electrical; let c1 = cell(x); }";
    let err = SourceElaboration::run(src, "Top").expect_err("the template leaves `cs` unbound");
    assert_eq!(SourceElaboration::codes(&err), ["E0319"]);
    assert!(err[0].diagnostic.message.contains("`cs`"), "{}", err[0].diagnostic.message);
}

#[test]
fn the_pom_keeps_the_placement_through_the_param_and_the_ir_the_module() {
    // PI-04 AC 6, MD-25: the POM shows `cell(x)` as written (the param `cell` and the placement
    // `c1`, no `Cell(..)` placement); the IR holds the concrete instance of `Cell`
    let src = format!("{CELL}module Top() {{ cell: Cell = Cell {{ cs: 30.0 }}; signal x: Electrical; let c1 = cell(x); }}");
    let design = SourceElaboration::design(&src);
    let before = design.dump();
    let ir = piperine_language::elaboration::Elaborator::new(&design).run("Top").unwrap_or_else(|d| panic!("{d:?}"));
    assert_eq!(design.dump(), before, "elaboration leaves the POM as it was");
    assert!(before.contains("Param cell") && before.contains("Binding c1"), "{before}");
    let instance = ir.instance_at("Top.c1").expect("the concrete instance");
    assert!(instance.body().name().starts_with("Cell"), "{}", instance.body().name());
    assert_eq!(ir.top().children().map(|c| c.path().to_string()).collect::<Vec<_>>(), ["Top.c1"]);
}

/// The potentials the analog blocks of a design read, as the design's node paths: every `v(a, b)` of every instance's body,
/// its terminals followed through the instance's bindings to the nodes they are connected to.
struct ProbedNodes;

impl ProbedNodes {
    /// Every probe of `ir`'s analog blocks as `(plus, minus)` design node paths (`gnd` for ground), in instance and statement order.
    fn of(ir: &piperine_ir::Ir) -> Vec<(String, String)> {
        let mut probed = Vec::new();
        for instance in ir.instances() {
            let path = |terminal: &piperine_ir::Terminal| match terminal {
                piperine_ir::Terminal::Node(slot) => instance.node(*slot as usize).map_or_else(|| "gnd".to_string(), |node| node.path().to_string()),
                piperine_ir::Terminal::Ground => "gnd".to_string(),
                other => format!("{other:?}"),
            };
            let mut pending: Vec<piperine_ir::ExpressionId> = instance.body().analog().unwrap_or_default().iter().flat_map(|statement| ir.statement(*statement).operands()).collect();
            while let Some(expression) = pending.pop() {
                match ir.expression(expression) {
                    piperine_ir::Expression::Probe { plus, minus } => probed.push((path(plus), path(minus))),
                    other => pending.extend(other.operands()),
                }
            }
        }
        probed.sort();
        probed
    }
}

#[test]
fn a_module_with_a_result_reads_an_array_port_of_nodes() {
    // SM-19, §8.1.10: `twice(nets: [Electrical; 2])` reads `nets[k]` as the node its placer connects at `k`: the nodes written in
    // place (`gnd` among them), the elements of an array signal, and the controls a device passes through `F: Fn([Electrical; V])`
    let law = "module twice(nets: [Electrical; 2]) -> f64 { 2.0 * v(nets[0], nets[1]) }\n";
    let placer = format!("{law}module Top() {{ signal a: Electrical; signal b: Electrical; signal w: [Electrical; 2]; }}\n\
        analog for Top {{ i(a, gnd) +> twice([a, b]); i(b, gnd) +> twice(w); i(w[0], gnd) +> twice([b, gnd]); }}");
    let read = ProbedNodes::of(&SourceElaboration::ir(&placer, "Top"));
    let pair = |plus: &str, minus: &str| (plus.to_string(), minus.to_string());
    assert_eq!(read, vec![pair("Top.a", "Top.b"), pair("Top.b", "gnd"), pair("Top.w[0]", "Top.w[1]")], "each element is the node connected at it");
    let device = format!("{law}module Law<const V: usize, F: Fn([Electrical; V]) -> f64>(p: Electrical, n: Electrical, controls: [Electrical; V]) {{ value: F; }}\n\
        analog<V, F> for Law<V, F> {{ i(p, n) +> value(controls); }}\n\
        module Dev() {{ signal a: Electrical; signal b: Electrical; let x = Law {{ value: twice }}(a, gnd, [b, a]); }}");
    assert_eq!(ProbedNodes::of(&SourceElaboration::ir(&device, "Dev")), vec![pair("Dev.b", "Dev.a")], "the device's controls, in the order it was given them");
    // an element past the end is out of range, as in the placer (§1 rule 11)
    let past = "module twice(nets: [Electrical; 2]) -> f64 { 2.0 * v(nets[0], nets[2]) }\nmodule Top() { signal a: Electrical; signal b: Electrical; }\nanalog for Top { i(a, gnd) +> twice([a, b]); }";
    let refused = SourceElaboration::run(past, "Top").expect_err("`nets[2]` is past the end");
    assert_eq!(SourceElaboration::codes(&refused), ["E0104"]);
}

#[test]
fn a_struct_operand_reads_its_fields_in_the_placed_body() {
    // SM-19, CALL-06 AC 2: the operand of a struct type is bound by the call and its fields are read in the placed body
    let source = "struct Environment { time: f64, hertz: f64 }\n\
        module law(x: f64, environment: Environment) -> f64 { x * environment.time + environment.hertz }\n\
        module Top(p: Electrical) { let a = law(1.0, Environment { time: 2.0, hertz: 3.0 }); }\n\
        analog for Top { v(p) +> a; }";
    let ir = SourceElaboration::ir(source, "Top");
    let text = ir.print_structural();
    assert!(text.contains("b0.potential +> direct ((1.0 * ((Environment(2.0, 3.0) : t0).0 : f64)) + ((Environment(2.0, 3.0) : t0).1 : f64))"), "{text}");
}

#[test]
fn eval07_ac2_nesting_instances_passes_instance_depth_limit_c() {
    // EVAL-07 AC 2, Appendix C.2: a module that places itself at a growing argument nests instances without end; the nesting
    // past the instance depth is `E0341` naming the module, and the depth is the one the evaluation limits hold.
    assert_eq!(piperine_language::evaluation::EvaluationLimits::default().instance_depth, 1024);
    let src = "module Grow<const N: usize>(a: Electrical) { let next = Grow::<{ N + 1 }>(a); }\n\
               module Top() { signal x: Electrical; let g = Grow::<1>(x); }\n";
    let err = SourceElaboration::run(src, "Top").expect_err("the nesting never ends");
    assert_eq!(SourceElaboration::codes(&err), ["E0341"]);
    assert!(err[0].diagnostic.message.contains("Grow") && err[0].diagnostic.message.contains("1024"), "{}", err[0].diagnostic.message);
}

/// The designs that place a resistor in every position a placement is written in (§8.3).
struct PlacedAnywhere;

impl PlacedAnywhere {
    /// The IR of `design` over the module `Resistor`, checked.
    fn ir(design: &str) -> piperine_ir::Ir {
        let source = format!("pub module Resistor(p: Electrical, n: Electrical) {{ r: f64 where r > 0.0; }}\nanalog for Resistor {{ i(p, n) +> v(p, n) / r; }}\n{design}");
        let ir = SourceElaboration::ir(&source, "Top");
        assert_eq!(ir.check(), vec![], "{ir}");
        ir
    }

    /// The resistance of the resistor at `path`.
    fn resistance(ir: &piperine_ir::Ir, path: &str) -> f64 {
        match ir.instance_at(path).unwrap_or_else(|| panic!("no instance at {path}")).param(0) {
            Some(piperine_ir::TypeConstant::Real(value)) => value.get(),
            other => panic!("the resistance of {path} is a real, found {other:?}"),
        }
    }
}

#[test]
fn call03_ac1_m_conns_block_written_statement_bound_let() {
    // CALL-03 AC 1, §8.3, §8.3.4, §10 rule 9: `M(conns) { block }` is one instance of `M`, with its own path and params, as a
    // statement of a block, bound by a `let` of it, in the body of a module with a result and inside an expression
    let statement = PlacedAnywhere::ir("module Placer(p: Electrical) { }\nanalog for Placer { Resistor { r: 1k }(p, gnd); }\nmodule Top() { signal a: Electrical; let x = Placer(a); }");
    let paths = InstancePaths::instance_paths(&statement);
    assert_eq!(paths.len(), 3, "the resistor is an instance under `x`: {paths:?}");
    assert!(paths[2].starts_with("Top.x.Resistor#"), "{paths:?}");
    assert_eq!(PlacedAnywhere::resistance(&statement, &paths[2]), 1000.0);

    let bound = PlacedAnywhere::ir("module Placer(p: Electrical) { }\nanalog for Placer { let r1 = Resistor { r: 2k }(p, gnd); }\nmodule Top() { signal a: Electrical; let x = Placer(a); }");
    assert_eq!(InstancePaths::instance_paths(&bound), ["Top", "Top.x", "Top.x.r1"]);
    assert_eq!(PlacedAnywhere::resistance(&bound, "Top.x.r1"), 2000.0);

    // the placer has a result: it is an instance (an operator of the body of `Top`), and the resistor one under it
    let under = PlacedAnywhere::ir("module Meter(p: Electrical) -> f64 { let r1 = Resistor { r: 1k }(p, gnd); v(p) }\nmodule Top() { signal a: Electrical; let x = Meter(a); }");
    assert_eq!(InstancePaths::instance_paths(&under), ["Top", "Top.x.r1"]);
    assert_eq!(under.operator_at("Top.x").map(|operator| operator.name().to_string()), Some("x".to_string()), "`x` is an instance with a path");

    // an instance of a module with a result inside an expression keeps its path, its params and its branches
    let inside = PlacedAnywhere::ir("module Load(p: Electrical) -> f64 { r: f64 = 1k; v(p) / r }\nanalog for Load { i(p, gnd) +> v(p) / r; }\nmodule Top() { signal a: Electrical; let twice = 2.0 * Load { r: 4k }(a); let l = Load(a); }");
    let top = inside.instance_at("Top").expect("the top");
    let operators: Vec<piperine_ir::OperatorHandle> = inside.operators_of(top).collect();
    assert_eq!(operators.len(), 2, "one instance for each placement");
    assert_eq!(operators[1].path(), "Top.l");
    let held: Vec<Option<piperine_ir::TypeConstant>> = operators.iter().map(|operator| operator.params()[0].value).collect();
    let real = |value: f64| Some(piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(value)));
    assert_eq!(held, [real(4000.0), real(1000.0)]);
    let branches: Vec<Vec<usize>> = operators.iter().map(|operator| operator.branches().iter().map(|(index, _)| *index).collect()).collect();
    assert_eq!(branches, [vec![0], vec![1]], "each instance has the branch it contributes to, though both join `a` to ground");
}

#[test]
fn a_child_of_an_operator_takes_the_params_its_own_instance_gives() {
    // §8.3: the resistor an operator places is an instance under it, and its value reads the operator's params, which the operator's
    // own placement gives over the params of the instance that holds it: 2 (3k) and 2 (5k)
    let ir = PlacedAnywhere::ir(
        "module Meter(p: Electrical) -> f64 { k: f64 = 1k; twice: f64 = k * 2.0; let r1 = Resistor { r: twice }(p, gnd); v(p) }\n\
         module Cell(a: Electrical) { r: f64 = 3k; let x = Meter { k: r }(a); }\nmodule Top() { signal a: Electrical; let c = Cell(a); let d = Cell(a) { r: 5k }; let y = Meter(a); }",
    );
    assert_eq!(PlacedAnywhere::resistance(&ir, "Top.c.x.r1"), 6000.0);
    assert_eq!(PlacedAnywhere::resistance(&ir, "Top.d.x.r1"), 10000.0);
    assert_eq!(PlacedAnywhere::resistance(&ir, "Top.y.r1"), 2000.0, "the default of `k`");
}

#[test]
fn a_placement_in_an_unrolled_loop_is_one_instance_for_each_iteration() {
    // §8.3.4, §11 rule 12: the loop of the `analog` block is unrolled, and each copy of its body places its own resistor, its value
    // read under that iteration's variable
    let ir = PlacedAnywhere::ir("module Placer(p: Electrical) { }\nanalog for Placer { for k in 0..2 { let r1 = Resistor { r: 1k * (k as f64 + 1.0) }(p, gnd); } }\nmodule Top() { signal a: Electrical; let x = Placer(a); }");
    assert_eq!(InstancePaths::instance_paths(&ir), ["Top", "Top.x", "Top.x.r1[0]", "Top.x.r1[1]"]);
    assert_eq!((PlacedAnywhere::resistance(&ir, "Top.x.r1[0]"), PlacedAnywhere::resistance(&ir, "Top.x.r1[1]")), (1000.0, 2000.0));
}

/// Operators and the bodies that place them (§8.3.1): `Twice` reads its operand and nothing else, `Lag` keeps a node of its own, `Track`
/// integrates its operand, `Rate` takes its rate, and `Gate` selects its contribution by its operand.
const OPERATORS: &str = "module Twice(x: f64) -> f64 { k: f64 = 2.0; k * x }\n\
    module Lag(x: f64) -> f64 { tau: f64 = 1m; signal y: State; potential(y) }\nanalog for Lag { flow(y) +> tau * ddt(y) + potential(y) - x; }\n\
    module Track(x: f64) -> f64 { let s = idt(x, 0.0); s }\n\
    module Rate(x: f64) -> f64 { signal held: Tracked; 2.0 * ddt(held) }\nanalog for Rate { potential(held) +> x; }\n\
    module Gate(a: Electrical, s: f64) -> f64 { v(a) }\nanalog for Gate { if s > 0.5 { v(a) +> 1.0; } else { i(a, gnd) +> 0.0; } }\n";

/// A body that places the operators above.
struct OperandSource;

impl OperandSource {
    /// `Top` with the body `items` and the `analog` block `analog`, over the nodes `a`, `b` and `o` and the param `k` = 3.
    fn design(items: &str, analog: &str) -> String {
        format!("{OPERATORS}module Top() {{ k: f64 = 3.0; signal a: Electrical; signal b: Electrical; signal o: Electrical; {items} }}\nanalog for Top {{ {analog} }}")
    }

    /// The names of the operators of the body of `Top`, sorted.
    fn operators(ir: &piperine_ir::Ir) -> Vec<String> {
        let mut names: Vec<String> = ir.operators_of(ir.top()).map(|operator| operator.name().to_string()).collect();
        names.sort();
        names
    }

    /// The nodes of the body of `Top` that its operators own, sorted.
    fn owned_nodes(ir: &piperine_ir::Ir) -> Vec<String> {
        let mut names: Vec<String> = ir.top().body().nodes().iter().map(|node| node.name.clone()).filter(|name| name.contains('.')).collect();
        names.sort();
        names
    }

    /// The codes that elaborating `design` gives.
    fn codes(design: &str) -> Vec<String> {
        SourceElaboration::codes(&SourceElaboration::run(design, "Top").expect_err("the design is refused"))
    }
}

#[test]
fn call04_ac1_instance_has_value_input_read_argument_expression() {
    // CALL-04 AC 1, §8.3.1, §8.3.8: the instance reads the placer's expression, over the placer's names: the `k` of the argument is the
    // param of `Top`, the `k` of the body of `Twice` its own
    let text = SourceElaboration::ir(&OperandSource::design("", "i(o, gnd) +> Twice(k * v(a));"), "Top").print_structural();
    assert!(text.contains("(2.0 * (k * probe(a, gnd)))"), "{text}");
    // a flow probe is an operand like any other
    let text = SourceElaboration::ir(&OperandSource::design("", "v(b) +> 1.0; i(o, gnd) +> Twice(i(b));"), "Top").print_structural();
    assert!(text.contains("(2.0 * flow(b0))"), "{text}");
}

#[test]
fn call04_ac2_placer_reads_result_instance_several_times_read() {
    // CALL-04 AC 2, §8.3.2, §8.3.3: `y` read three times, in two contributions, is one instance: one node and one equation
    let ir = SourceElaboration::ir(&OperandSource::design("let y = Lag(v(a));", "i(o, gnd) +> y * y; i(b, gnd) +> y;"), "Top");
    assert_eq!(OperandSource::operators(&ir), ["y"]);
    assert_eq!(OperandSource::owned_nodes(&ir), ["y.y"]);
    assert_eq!(ir.top().body().contributions().len(), 3, "the two contributions of `Top` and the one equation of the instance");
}

#[test]
fn call04_ac3_feedback_through_instance_has_result_depends_input() {
    // CALL-04 AC 3, §8.3.5: a cycle in which every result depends on its operand directly has no unknown, `E0353`; one through a node
    // of an instance is an equation, whatever the value of the `let` holds beside the instance
    for cycle in ["let y = Twice(y);", "let y = 1.0 + Twice(y);", "let y = Twice(Twice(y) + 1.0);"] {
        assert_eq!(OperandSource::codes(&OperandSource::design(cycle, "i(o, gnd) +> y;")), ["E0353"], "{cycle}");
    }
    for equation in ["let y = Lag(y + v(a));", "let y = 2.0 * Lag(y + v(a));", "let y = Twice(Lag(y));"] {
        let ir = SourceElaboration::ir(&OperandSource::design(equation, "i(o, gnd) +> y;"), "Top");
        assert!(ir.check().is_empty(), "{equation}: {ir}");
    }
    // the value reads itself as an `f64`, so a value of another type is `E0180`
    assert_eq!(OperandSource::codes(&OperandSource::design("let y = Lag(y) > 1.0;", "")), ["E0180"]);
}

#[test]
fn call07_ac1_operator_placed_operand_elaborated_placer() {
    // CALL-07 AC 1, §8.3.1: a placement inside an operand is an instance of the placer, beside the one it is an operand of
    let ir = SourceElaboration::ir(&OperandSource::design("let inner = Lag(v(a)); let y = Lag(inner);", "i(o, gnd) +> y;"), "Top");
    assert_eq!(OperandSource::owned_nodes(&ir), ["inner.y", "y.y"]);
    let written = SourceElaboration::ir(&OperandSource::design("let y = Lag(Lag(v(a)));", "i(o, gnd) +> y;"), "Top");
    let operators = OperandSource::operators(&written);
    assert_eq!(operators.len(), 2, "{operators:?}");
    assert!(operators.iter().all(|name| !name.contains('.')), "both are instances of `Top`: {operators:?}");
    assert_eq!(written.top().body().contributions().len(), ir.top().body().contributions().len());
}

#[test]
fn call07_ac3_operator_body_places_ddt_idt_operand_history() {
    // CALL-07 AC 3, §8.3.13: the history an operator keeps of its operand is its own, one per instance, under its path, whatever the
    // number of reads
    let ir = SourceElaboration::ir(&OperandSource::design("let p = Track(v(a)); let q = Track(v(a));", "i(o, gnd) +> p * p + q;"), "Top");
    assert_eq!(OperandSource::operators(&ir), ["p", "p.s", "q", "q.s"]);
    assert_eq!(OperandSource::owned_nodes(&ir), ["p.s.y", "q.s.y"]);
    let ir = SourceElaboration::ir(&OperandSource::design("let p = Rate(v(a)); let q = Rate(v(a));", "i(o, gnd) +> p * p + q;"), "Top");
    assert_eq!(ir.top().body().history_sites().of(HistoryOperator::Derivative).len(), 2, "one rate for each instance: {ir}");
}

#[test]
fn an_operand_read_by_a_selector_is_judged_per_placement() {
    // AS-02 AC 2, §11 rule 3, §8.3.9: the selector of `Gate` reads its operand, so each placement judges it: a probe selects a potential
    // contribution, `E0414` at each of the two contributions it selects; a param of the placer fixes the kind, one variant of `Top` for each value
    assert_eq!(OperandSource::codes(&OperandSource::design("let g = Gate(a, v(b));", "")), ["E0414", "E0414"]);
    let design = SourceElaboration::design(&OperandSource::design("let g = Gate(a, k);", ""));
    for (value, kind) in [(3.0, piperine_ir::BranchKind::Potential), (0.0, piperine_ir::BranchKind::Flow)] {
        let bound = piperine_language::elaboration::StructuralOverrides::new(&[("Top.k".to_string(), value)]);
        let ir = piperine_language::elaboration::Elaborator::new(&design).run_with("Top", &bound).unwrap_or_else(|found| panic!("{:?}", SourceElaboration::codes(&found)));
        let kinds: Vec<piperine_ir::BranchKind> = ir.top().body().branches().iter().map(|branch| branch.kind).collect();
        assert_eq!(kinds, [kind], "k = {value}: {ir}");
    }
}
