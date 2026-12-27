//! The values of an `analog` body that read params alone (`PreparedValues`, `.specs/features/spec-closure/params-once.md`): which
//! expressions are stored, which statements are left out, the steps that compute them and the faults they hold, by what the
//! code reads and not by how it is written.

use piperine_abi::raw::aspect;
use piperine_ir::{Body, Expression, Ir, Statement, ValueType};
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_plan::{BodyPlan, PlanMode, PlanTarget, PreparedCode, PreparedTest, PreparedValues};

/// The device `D` the tests plan, whose block is the text of the test.
struct PreparedSource {
    /// The elaborated design.
    ir: Ir,
}

impl PreparedSource {
    /// The items the blocks use.
    const ITEMS: &'static str = "use std::core::panic;
struct Line { time: f64, gain: f64 }
fn setup(r: f64) -> Line { Line { time: r.sqrt(), gain: 1.0 / r } }
fn both(line: Line, x: f64) -> f64 { line.time * x + line.gain }
fn warmed(r: f64) -> f64 { r * temperature().unwrap_or(300.0) }
fn root(r: f64) -> f64? { if r > 0.0 { Some(r.sqrt()) } else { None } }
enum Mode { Idle, Fixed(f64), Scaled(f64, f64) }
fn mode(r: f64) -> Mode { if r > 9.0 { Mode::Scaled(r, 2.0) } else if r > 0.0 { Mode::Fixed(r) } else { Mode::Idle } }
fn aged(r: f64) -> f64 { r * now() }
fn paths(n: u32) -> f64 { if n < 2 { 1.0 } else { paths(n - 1) + paths(n - 2) } }
fn summed(n: u32) -> f64 { let sum = 0.0; for k in 0..n { sum += (k as f64).sqrt(); } sum }
fn through(r: f64) -> f64 { summed(r as u32) * 2.0 }
";

    /// The design whose device `D(p)`, of the params `r` and `l`, has the block `block`.
    fn new(block: &str) -> PreparedSource {
        let source = format!("{}pub module D(p: Electrical) {{ r: f64 = 4.0; l: f64 = 2.0; }}\nanalog for D {{\n{block}\n}}\nmodule Top() {{ signal a: Electrical; let d = D(a); }}\n", Self::ITEMS);
        PreparedSource { ir: SourceElaboration::ir(&source, "Top") }
    }

    /// The body `D`.
    fn body(&self) -> Body<'_> {
        self.ir.bodies().find(|body| body.name() == "D").expect("the body D")
    }

    /// The plan of `D`.
    fn plan(&self) -> BodyPlan {
        BodyPlan::build(self.body()).expect("D plans")
    }

    /// The names of the locals the steps of `values` bind or write, by step, and `value` for a step that computes a value.
    fn steps(&self, values: &PreparedValues) -> Vec<String> {
        let name = |local: &u32| self.body().locals()[*local as usize].name.clone();
        values
            .steps()
            .iter()
            .map(|step| match step.code {
                PreparedCode::Item(_) => "value".to_string(),
                PreparedCode::Statement(_) | PreparedCode::Same { .. } => step.given.iter().map(name).collect::<Vec<_>>().join(" "),
            })
            .collect()
    }

    /// How many statements of the block itself the functions of the device still run.
    fn kept(&self, values: &PreparedValues) -> usize {
        self.body().analog().expect("an analog block").iter().filter(|statement| values.omitted(**statement).is_none()).count()
    }

    /// Asserts that the device prepares nothing.
    fn assert_none(block: &str) {
        let source = PreparedSource::new(block);
        let plan = source.plan();
        assert!(plan.prepared().is_empty(), "{block}: {:?}", plan.prepared());
        assert_eq!(source.kept(plan.prepared()), source.body().analog().expect("an analog block").len(), "{block}");
    }
}

#[test]
fn a_let_of_a_call_is_computed_once_and_leaves_the_block() {
    let source = PreparedSource::new("let g = (-r).exp(); i(p) +> g * v(p);");
    let plan = source.plan();
    let values = plan.prepared();
    assert_eq!(source.steps(values), ["g", "value"]);
    assert_eq!(values.items().len(), 1);
    assert_eq!(*source.ir.expression_type(values.items()[0].expression), ValueType::F64);
    assert_eq!((values.items()[0].offset, values.items()[0].width, values.items()[0].slot), (0, 8, None));
    assert_eq!((values.size(), values.can_fault()), (8, false));
    assert_eq!(source.kept(values), 1, "the contribution alone stays");
}

#[test]
fn the_largest_constant_part_of_a_mixed_expression_is_stored() {
    let source = PreparedSource::new("i(p) +> v(p) * (r.sqrt() / l);");
    let plan = source.plan();
    let values = plan.prepared();
    assert_eq!(source.steps(values), ["value"]);
    let stored = source.ir.expression(values.items()[0].expression);
    assert!(matches!(stored, Expression::Binary { operator: piperine_ir::BinaryOp::Div, .. }), "the quotient, not its root: {stored:?}");
    assert!(values.item(values.items()[0].expression).is_some(), "the expression reads its own item");
}

#[test]
fn a_local_a_loop_writes_is_prepared_with_the_loop() {
    let source = PreparedSource::new("let s = 0.0; for k in 0..4 { s += r * (k as f64); } i(p) +> s * v(p);");
    let plan = source.plan();
    let values = plan.prepared();
    assert_eq!(source.steps(values), ["s", "s", "value"]);
    assert_eq!(source.kept(values), 1);
    let loops = &values.steps()[1];
    assert_eq!((loops.written.len(), loops.slot), (1, Some(0)), "a loop may pass its bound, so it holds a slot");
    assert_eq!(values.items()[0].slot, Some(1), "and so does the value read from what it writes");
    assert_eq!(values.size(), 9, "the value, then the byte of the faults");
}

#[test]
fn a_local_read_between_two_writes_is_two_values() {
    let source = PreparedSource::new("let s = r.sqrt(); i(p) +> s * v(p); s = s * l; i(p) +> s * v(p) * v(p); i(p) +> s;");
    let plan = source.plan();
    let values = plan.prepared();
    assert_eq!(source.steps(values), ["s", "value", "s", "value"], "the third read is the second's value");
    assert_eq!(values.items().iter().map(|item| item.offset).collect::<Vec<_>>(), [0, 8]);
}

#[test]
fn a_write_in_an_arm_a_loop_or_an_argument_parts_the_reads_around_it() {
    // each write is one step between the read before it and the read after it, wherever in its statement it stands
    for write in ["if r > 1.0 { s = s * l; }", "for k in 0..3 { s = s * l; }"] {
        let source = PreparedSource::new(&format!("let s = r.sqrt(); i(p) +> s * v(p); {write} i(p) +> s * v(p) * v(p);"));
        assert_eq!(source.steps(source.plan().prepared()), ["s", "value", "s", "value"], "{write}");
    }
    let source = PreparedSource::new("let s = r.sqrt(); i(p) +> s * v(p); let t = warmed({ s = s * l; s }); i(p) +> s * v(p) + t;");
    let steps = source.steps(source.plan().prepared());
    assert_eq!((&steps[..2], steps.iter().filter(|step| *step == "value").count()), (&["s".to_string(), "value".to_string()][..], 3), "s before the call, s after it and t: {steps:?}");
}

#[test]
fn one_operation_stays_in_the_block() {
    PreparedSource::assert_none("i(p) +> v(p) / r;");
    PreparedSource::assert_none("let half = r / 2.0; i(p) +> half * v(p);");
}

#[test]
fn the_temperature_and_the_analysis_stand_while_the_params_do_and_the_time_does_not() {
    for constant in ["temperature().unwrap_or(300.0) * r", "warmed(r)", "if analysis(Analysis::Ac) { r / 25.0 } else { r / 100.0 }"] {
        let source = PreparedSource::new(&format!("let g = {constant}; i(p) +> g * v(p);"));
        assert_eq!(source.plan().prepared().items().len(), 1, "{constant}");
        assert_eq!(source.kept(source.plan().prepared()), 1, "{constant}");
    }
    for varying in ["now() * r", "aged(r)", "v(p) * r * r", "if is_static() { r.sqrt() * v(p) } else { v(p) }"] {
        let source = PreparedSource::new(&format!("let g = {varying}; i(p) +> g;"));
        let values = source.plan().prepared().clone();
        assert!(source.steps(&values).iter().all(|step| step == "value"), "{varying}: g is no constant: {values:?}");
        assert_eq!(source.kept(&values), 2, "{varying}: its let stays");
    }
}

#[test]
fn a_local_written_under_a_potential_is_no_constant() {
    let source = PreparedSource::new("let w = r.sqrt(); if v(p) > 1.0 { w = 2.0; } i(p) +> w * v(p);");
    let plan = source.plan();
    let values = plan.prepared();
    assert_eq!(source.steps(values), ["value"], "the root its let starts from is stored, the local is not");
    assert_eq!(source.kept(values), 3);
}

#[test]
fn a_field_read_twice_is_one_value_and_a_struct_passed_whole_is_stored_whole() {
    let source = PreparedSource::new("let line = setup(r); i(p) +> line.gain * v(p) + line.gain + line.time;");
    let plan = source.plan();
    let values = plan.prepared();
    assert_eq!(source.steps(values), ["line", "value", "value"]);
    let whole = PreparedSource::new("let line = setup(r); i(p) +> both(line, v(p));");
    let plan = whole.plan();
    let values = plan.prepared();
    assert_eq!(values.items().iter().map(|item| item.width).collect::<Vec<_>>(), [16]);
    assert!(matches!(whole.ir.expression_type(values.items()[0].expression), ValueType::Struct(_)));
}

#[test]
fn a_function_value_stays_in_the_block_with_what_it_captures() {
    let source = PreparedSource::new("let root = r.sqrt(); let f = |x: f64| x * root; i(p) +> f(v(p)) + root;");
    let plan = source.plan();
    let values = plan.prepared();
    assert_eq!(source.kept(values), 3, "the closure and the local it captures stay: {values:?}");
    let root = source.body().analog().expect("a block")[0];
    let Statement::Let { initial_value, .. } = source.ir.statement(root) else { panic!("the first statement binds root") };
    assert!(values.item(*initial_value).is_some(), "and the value of the captured local is stored");
}

#[test]
fn a_statement_that_faults_keeps_its_place_and_marks_what_reads_it() {
    let source = PreparedSource::new("let g = if r < 0.0 { panic(\"r is negative\") } else { r.sqrt() }; let h = g * 2.0; i(p) +> h * v(p);");
    let plan = source.plan();
    let values = plan.prepared();
    assert_eq!(source.steps(values), ["g", "h", "value"]);
    assert_eq!(values.steps().iter().map(|step| step.slot).collect::<Vec<_>>(), [Some(0), Some(1), Some(2)]);
    assert_eq!(values.steps().iter().map(|step| step.attempted.len()).collect::<Vec<_>>(), [0, 1, 1]);
    let block = source.body().analog().expect("a block");
    assert_eq!(values.omitted(block[0]), Some(Some(0)), "the panic is raised where its let stood");
    assert_eq!(values.omitted(block[1]), Some(None), "a product raises nothing of its own");
    assert_eq!(values.omitted(block[2]), None);
    assert_eq!(values.size(), 9);
}

#[test]
fn a_payload_read_out_of_its_test_holds_a_slot_and_one_read_under_it_does_not() {
    // the arm is taken by the functions, so the computation reads the payload whichever variant the value is
    for block in [
        "match root(r) { Some(x) => { i(p) +> v(p) / (x * l); } None => { i(p) +> v(p); } }",
        "match mode(r) { Mode::Idle => { i(p) +> v(p); } Mode::Fixed(g) => { i(p) +> v(p) * (g * l); } Mode::Scaled(g, k) => { i(p) +> v(p) * (g * k * l); } }",
        "if let Some(t) = temperature() { i(p) +> v(p) * (t / 300.0 * r); }",
        "let o = root(r); if o.is_some() { i(p) +> v(p) * (o.unwrap() * l); }",
        "let w = [1.0, 2.0]; if r < 2.0 { i(p) +> v(p) * (w[r as usize] * l); }",
        "let n = r as i32; if n != 0 { i(p) +> v(p) * ((12 / n) as f64 * l); }",
    ] {
        let source = PreparedSource::new(block);
        let plan = source.plan();
        let values = plan.prepared();
        // the test itself, a `bool`, may be stored too and cannot fault
        let numbers: Vec<_> = values.items().iter().filter(|item| *source.ir.expression_type(item.expression) == ValueType::F64).collect();
        assert!(!numbers.is_empty() && numbers.iter().all(|item| item.slot.is_some()), "{block}: {values:?}");
    }
    // the test is in the code that is computed: nothing can fault
    for constant in [
        "root(r).unwrap_or(1.0) * l",
        "match root(r) { None => 1.0, Some(x) => x * l }",
        "match mode(r) { Mode::Idle => 0.0, Mode::Fixed(g) => g * l, Mode::Scaled(g, k) => g * k }",
        "match mode(r) { Mode::Scaled(g, k) if g > k => g * k, Mode::Fixed(g) => g * l, _ => 1.0 }",
    ] {
        let source = PreparedSource::new(&format!("let g = {constant}; i(p) +> g * v(p);"));
        let plan = source.plan();
        assert_eq!((plan.prepared().items().len(), plan.prepared().can_fault()), (1, false), "{constant}: {:?}", plan.prepared());
    }
}

#[test]
fn a_long_step_under_a_constant_test_carries_the_test() {
    // the test is a stored `bool`, item 0, and the recursion, the loop and the call that reaches one run where it is as the source has it
    for (block, outcome) in [
        ("if r <= 20.0 { i(p) +> v(p) * paths(r as u32); } else { i(p) +> v(p); }", true),
        ("if r > 20.0 { i(p) +> v(p); } else { i(p) +> v(p) * summed(r as u32); }", false),
        ("if r <= 20.0 { i(p) +> v(p) * through(r); }", true),
    ] {
        let source = PreparedSource::new(block);
        let plan = source.plan();
        let values = plan.prepared();
        assert_eq!(source.steps(values), ["value", "value"], "{block}");
        assert_eq!(*source.ir.expression_type(values.items()[0].expression), ValueType::Bool, "{block}");
        let (test, long) = (&values.steps()[0], &values.steps()[1]);
        assert_eq!((test.slot, test.tests.len(), test.waits), (None, 0, false), "{block}");
        assert_eq!((long.slot, long.tests.as_slice(), long.waits), (Some(0), &[PreparedTest { item: 0, outcome }][..], true), "{block}");
        assert_eq!(values.size(), 10, "a byte, eight and the mark: {block}");
    }
}

#[test]
fn long_code_stays_in_the_function_where_no_constant_decides_that_it_runs() {
    // a test of a potential, a loop the functions run, and an element read before it that may be past its end
    PreparedSource::assert_none("if v(p) > 10.0 { i(p) +> v(p) * paths(r as u32); }");
    PreparedSource::assert_none("if v(p) > 10.0 { let g = through(r); i(p) +> v(p) * g; }");
    PreparedSource::assert_none("i(p) +> if v(p) > 10.0 && summed(r as u32) > 1.0 { 1.0 } else { 0.0 };");
    PreparedSource::assert_none("let t = 0.0; for k in 0..2 { t += v(p) * summed(r as u32); } i(p) +> t;");
    PreparedSource::assert_none("let w = [1.0, 2.0]; i(p) +> w[v(p) as usize]; i(p) +> v(p) * paths(r as u32);");
    // straight-line code is computed ahead there, a fault of it held
    let source = PreparedSource::new("if v(p) > 10.0 { let g = if r < 0.0 { panic(\"r is negative\") } else { r.sqrt() }; i(p) +> g * v(p); }");
    let plan = source.plan();
    assert_eq!(source.steps(plan.prepared()), ["g", "value"]);
    assert!(plan.prepared().steps().iter().all(|step| step.tests.is_empty() && !step.stops && !step.waits && step.slot.is_some()), "{:?}", plan.prepared());
}

#[test]
fn what_a_function_of_a_site_evaluates_is_no_code_of_the_block() {
    // an `ac_stim` is evaluated in a small-signal sweep, a step at an accepted solution, a limiter and its seed where the `limit`
    // has no past: long code in one stays there, and the fault of one does not stop the long step the block runs after it
    for site in ["i(p) +> ac_stim(GIVEN);", "bound_step(GIVEN);", "i(p) +> limit(p, |new, old| new, GIVEN);"] {
        PreparedSource::assert_none(&site.replace("GIVEN", "paths(r as u32)"));
        let block = format!("{} i(p) +> v(p) * paths(l as u32);", site.replace("GIVEN", "(12 / (r as i32)) as f64 * 2.0"));
        let source = PreparedSource::new(&block);
        let plan = source.plan();
        let steps = plan.prepared().steps();
        assert_eq!(steps.iter().map(|step| (step.slot.is_some(), step.stops, step.waits)).collect::<Vec<_>>(), [(true, false, false), (true, false, true)], "{block}");
    }
}

#[test]
fn a_statement_that_faults_stops_the_long_step_after_it() {
    let source = PreparedSource::new("if r > 64.0 { panic(\"r is too large\"); } let g = paths(r as u32); i(p) +> g * v(p);");
    let plan = source.plan();
    let values = plan.prepared();
    assert_eq!(source.steps(values), ["", "g", "value"]);
    assert_eq!(values.steps().iter().map(|step| (step.stops, step.waits)).collect::<Vec<_>>(), [(true, false), (false, true), (false, false)]);
    let short = PreparedSource::new("if r > 64.0 { panic(\"r is too large\"); } let g = r.sqrt(); i(p) +> g * v(p);");
    assert!(short.plan().prepared().steps().iter().all(|step| !step.stops && !step.waits), "nothing waits for the fault");
}

#[test]
fn a_value_written_again_is_computed_once() {
    // the elaborator writes a module `let` again at each read by a placed filter: two `let`s of one form are one computation
    let source = PreparedSource::new("let g = through(r); let h = through(r); i(p) +> g * v(p); i(p) +> h * v(p) * v(p);");
    let plan = source.plan();
    let steps = plan.prepared().steps();
    assert_eq!(steps.iter().filter(|step| matches!(step.code, PreparedCode::Statement(_))).count(), 1, "{steps:?}");
    assert_eq!(source.kept(plan.prepared()), 2, "both `let`s leave the block");
    // another argument is another value
    let other = PreparedSource::new("let g = through(r); let h = through(l); i(p) +> g * v(p); i(p) +> h * v(p) * v(p);");
    assert_eq!(other.plan().prepared().steps().iter().filter(|step| matches!(step.code, PreparedCode::Statement(_))).count(), 2);
}

#[test]
fn an_index_within_its_array_keeps_no_long_code_in_the_function() {
    // each index lies within its array, a loop variable too, so the run reaches the setup after them; past the end it may not
    for block in ["let w = [1.0, 2.0]; for k in 0..2 { i(p) +> w[k] * v(p); } let g = paths(r as u32); i(p) +> g * v(p);", "let w = [v(p), 2.0]; for k in 0..2 { w[k] += v(p); } let g = paths(r as u32); i(p) +> w[1] * g;"] {
        let source = PreparedSource::new(block);
        assert!(source.steps(source.plan().prepared()).contains(&"g".to_string()), "{block}");
    }
    let past = PreparedSource::new("let w = [v(p), 2.0]; for k in 0..3 { w[k] += v(p); } let g = paths(r as u32); i(p) +> w[1] * g;");
    assert!(!past.steps(past.plan().prepared()).contains(&"g".to_string()));
}

/// The names a plan's shape gives its functions and what they read.
struct PreparedShape;

impl PreparedShape {
    /// The names of the discrete pins whose value function `name` of `plan` reads, in read order.
    fn pins(plan: &BodyPlan, name: &str) -> Vec<String> {
        let shape = plan.shape();
        let function = shape.functions.iter().find(|function| function.name.as_str() == name).unwrap_or_else(|| panic!("no function `{name}`"));
        function.reads.iter().filter(|read| read.aspect == aspect::DISCRETE_PIN_VALUE).map(|read| shape.discrete_pins.get(read.index as usize).expect("the pin").name.as_str().to_string()).collect()
    }

    /// The names of the functions of `plan`.
    fn functions(plan: &BodyPlan) -> Vec<String> {
        plan.shape().functions.iter().map(|function| function.name.as_str().to_string()).collect()
    }
}

#[test]
fn a_function_of_the_params_writes_the_values_to_a_private_pin_the_terms_read() {
    let source = PreparedSource::new("let g = (-r).exp(); i(p) +> g * v(p) * l;");
    let plan = source.plan();
    assert_eq!(PreparedShape::functions(&plan), ["terms", "prepared:values"]);
    let pin = plan.shape().discrete_pins.iter().last().expect("the pin");
    assert_eq!((pin.name.as_str(), pin.layout.size, pin.layout.align), ("prepared:values", 8, 1));
    assert_eq!(PreparedShape::pins(&plan, "prepared:values"), ["r"]);
    assert_eq!(PreparedShape::pins(&plan, "terms"), ["r", "l", "prepared:values"], "the block keeps the reads it depends on");
    let last = plan.functions().last().expect("a function");
    assert_eq!((last.mode, last.writes.as_slice()), (PlanMode::Prepared, &[PlanTarget::Prepared][..]));
    assert!(last.partials.is_empty(), "no partial: Newton never evaluates it");
}

#[test]
fn a_function_that_may_find_a_fault_reads_what_the_values_are_computed_from() {
    // the terms read `v` alone where `g` is not reached; the fault of `g` is computed again from `r`, so `r` is read
    let source = PreparedSource::new("let g = if r < 0.0 { panic(\"r is negative\") } else { r.sqrt() }; i(p) +> v(p) * l; i(p) +> g;");
    let plan = source.plan();
    assert!(plan.prepared().can_fault());
    assert_eq!(PreparedShape::pins(&plan, "terms"), ["r", "l", "prepared:values"]);
    assert_eq!(PreparedShape::pins(&plan, "prepared:values"), ["r"]);
    assert_eq!(plan.shape().discrete_pins.iter().last().expect("the pin").layout.size, 9, "the value and the byte of the faults");
}

#[test]
fn a_body_with_nothing_to_store_has_no_function_and_no_pin() {
    let source = PreparedSource::new("i(p) +> v(p) / r;");
    let plan = source.plan();
    assert_eq!(PreparedShape::functions(&plan), ["terms"]);
    assert!(plan.shape().discrete_pins.iter().all(|pin| pin.name.as_str() != "prepared:values"));
}

#[test]
fn a_value_a_let_binds_inside_a_larger_constant_is_the_one_computed_outside_it() {
    // a module's `let` of a `let` that can fault is written again in each arm that reads it: inside a larger constant it is the
    // value computed for the read outside it
    let source = "fn table(g: [f64; 4]) -> [f64; 4] { let t = [0.0; 4]; for i in 0..4 { t[i] = g[i] * 2.0; } t }
        module Sites(p: Electrical) { r: f64 = 2.0; let base = [r; 4]; let built = table(base); }
        analog for Sites { for k in 0..2 {
            i(p) +> (if analysis(Analysis::Transient) { built[k] } else { 1.0 }) * v(p);
            i(p) +> (if analysis(Analysis::Transient) { 0.0 } else { built[k] }) * ddt(p);
        } }
        module Top() { signal a: Electrical; let d = Sites(a); }";
    let ir = SourceElaboration::ir(source, "Top");
    let body = ir.bodies().find(|body| body.name() == "Sites").expect("the body Sites");
    let plan = BodyPlan::build(body).expect("Sites plans");
    let bound: Vec<_> = plan.prepared().items().iter().filter(|item| matches!(ir.expression(item.expression), Expression::If { otherwise, .. } | Expression::If { then: otherwise, .. } if matches!(ir.expression(*otherwise), Expression::Block { statements, .. } if !statements.is_empty()))).collect();
    assert!(bound.is_empty(), "a choice that binds a value is stored whole: {bound:?}");
}
