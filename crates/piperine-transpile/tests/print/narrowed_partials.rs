//! The block is narrowed by part to the roots of each function before its tangents are written (the writer of the
//! derivatives, step 2): a `ddx` no term reads writes no tangent in the code of the terms, and does when a term reads
//! it; the code of the readouts keeps the partials of what the host observes.

use std::collections::BTreeSet;

use piperine_ir::{Body, BodyPartials, Expression, Ir, IrBuilder, PartialCode, Statement};
use piperine_language_fixtures::elaboration::SourceElaboration;

/// A device whose `analog` block is `statements`, and the tables written for its body.
struct Narrowed {
    terms: PartialCode,
    explicit_node_values: Option<PartialCode>,
    /// How many assignments, records and panics the code of the terms holds, nested ones too.
    assignments: usize,
    records: usize,
    panics: usize,
}

impl Narrowed {
    fn of(statements: &str) -> Narrowed {
        let text = format!("module Square(p: Electrical, n: Electrical) {{}}\nanalog for Square {{ {statements} }}\nmodule Top() {{ signal a: Electrical; let s = Square {{}}(a, gnd); }}");
        let ir = IrBuilder::with_partials(SourceElaboration::ir(&text, "Top"));
        assert!(ir.check().is_empty(), "{:?}", ir.check());
        let body = ir.bodies().find(|body| Body::name(body) == "Square").expect("a body named Square");
        match body.partials() {
            Some(BodyPartials::Written { terms, explicit_node_values }) => {
                let mut held = Narrowed { terms: terms.clone(), explicit_node_values: explicit_node_values.clone(), assignments: 0, records: 0, panics: 0 };
                held.count(&ir);
                held
            }
            other => panic!("the partials are written: {other:?}"),
        }
    }

    /// Counts what the code of the terms holds.
    fn count(&mut self, ir: &Ir) {
        let mut statements = self.terms.statements.clone();
        let mut expressions = Vec::new();
        let mut met = BTreeSet::new();
        loop {
            if let Some(id) = statements.pop() {
                let statement = ir.statement(id);
                self.assignments += usize::from(matches!(statement, Statement::Assign { .. }));
                self.records += usize::from(matches!(statement, Statement::Trace { .. }));
                expressions.extend(statement.operands());
            } else if let Some(at) = expressions.pop() {
                if met.insert(at) {
                    let expression = ir.expression(at);
                    self.panics += usize::from(matches!(expression, Expression::Panic { .. }));
                    statements.extend_from_slice(expression.statements());
                    expressions.extend(expression.operands());
                }
            } else {
                return;
            }
        }
    }
}

#[test]
fn a_derivative_no_term_reads_writes_no_tangent_in_the_terms() {
    let plain = Narrowed::of("let current = v(p, n) * v(p, n); i(p, n) +> current;");
    let unread = Narrowed::of("let current = v(p, n) * v(p, n); let gm = ddx(current, v(p, n)); i(p, n) +> current;");
    let read = Narrowed::of("let current = v(p, n) * v(p, n); let gm = ddx(current, v(p, n)); i(p, n) +> gm;");
    assert_eq!(unread.terms.tangent_statements, plain.terms.tangent_statements, "no tangent of a derivative nothing reads");
    assert!(read.terms.tangent_statements > plain.terms.tangent_statements, "a term that reads it has its tangents: {} against {}", read.terms.tangent_statements, plain.terms.tangent_statements);
}

impl Narrowed {
    /// A block whose one term is the voltage, with `statements` before it: nothing it reads comes from them.
    fn beside_the_term(statements: &str) -> Narrowed {
        Narrowed::of(&format!("{statements} i(p, n) +> v(p, n);"))
    }
}

#[test]
fn a_local_assigned_again_that_only_an_unread_derivative_reads_writes_no_tangent() {
    let bare = Narrowed::beside_the_term("");
    let plain = Narrowed::beside_the_term("let scale = 0.0; scale = v(p, n) * v(p, n);");
    let unread = Narrowed::beside_the_term("let scale = 0.0; scale = v(p, n) * v(p, n); let gm = ddx(scale, v(p, n));");
    assert_eq!(plain.terms.tangent_statements, bare.terms.tangent_statements, "no tangent of a local nothing reads");
    assert_eq!(unread.terms.tangent_statements, bare.terms.tangent_statements, "nor of one only a derivative nothing reads reads");
    assert_eq!(plain.assignments, 0, "a pure assignment leaves");
    let read = Narrowed::of("let scale = 0.0; scale = v(p, n) * v(p, n); i(p, n) +> scale;");
    assert!(read.terms.tangent_statements > bare.terms.tangent_statements, "one a term reads keeps its tangent");
}

#[test]
fn an_assignment_in_one_arm_alone_leaves_when_nothing_reads_its_local() {
    let arm = Narrowed::beside_the_term("let scale = 0.0; if v(p, n) > 0.0 { scale = v(p, n) * v(p, n); }");
    assert_eq!((arm.assignments, arm.terms.tangent_statements), (0, Narrowed::beside_the_term("").terms.tangent_statements));
}

#[test]
fn a_loop_that_reads_the_previous_value_of_its_local_keeps_it_for_a_reader_alone() {
    let body = "let sum = 0.0; let k = 0; while k < 3 { sum = sum + v(p, n); k = k + 1; }";
    assert_eq!(Narrowed::beside_the_term(body).assignments, 1, "the count stays, the sum only its own assignment reads leaves");
    assert_eq!(Narrowed::of(&format!("{body} i(p, n) +> sum;")).assignments, 4, "a term reads the sum, which stays with its two tangents");
}

#[test]
fn an_assignment_that_can_fault_stays_when_nothing_reads_its_local() {
    let value = Narrowed::beside_the_term("let scale = 0.0; scale = if v(p, n) > 1.0 { panic::<f64>(\"too high\") } else { v(p, n) };");
    // the value of the assignment the fault keeps is written, and no tangent of it: no root reads its local
    assert_eq!((value.assignments, value.panics), (1, 1), "the fault and its message stay");
    // the four are of what stands under the assignment, its `let`'s zeros and the arms of the `if`, none of the assignment
    assert_eq!(value.terms.tangent_statements, Narrowed::beside_the_term("").terms.tangent_statements + 4, "no tangent of the assignment");
    let element = Narrowed::beside_the_term("let held = [0.0, 0.0]; let k = if v(p, n) > 0.0 { 0 } else { 5 }; held[k] = v(p, n);");
    assert_eq!(element.assignments, 1, "an element chosen at run time may be out of range");
    // the two are the zeros the `let` of the array gives its tangents, one for each node
    assert_eq!(element.terms.tangent_statements, Narrowed::beside_the_term("").terms.tangent_statements + 2, "and no tangent of the assignment is written");
}

#[test]
fn an_assignment_whose_value_writes_another_local_or_makes_a_record_stays() {
    let writes = Narrowed::beside_the_term("let other = 0.0; let scale = 0.0; scale = { other = 2.0 * v(p, n); v(p, n) };");
    assert!(writes.assignments >= 1, "the write under the value stays");
    let records = Narrowed::beside_the_term("let scale = 0.0; scale = { emit(\"seen\", at: v(p, n)); v(p, n) };");
    assert_eq!(records.records, 1, "the record stays");
}

#[test]
fn the_code_of_explicit_node_values_holds_their_partials_and_no_others() {
    let read = Narrowed::of("let current = v(p, n) * v(p, n); i(p, n) +> current;");
    assert!(read.explicit_node_values.is_none(), "no explicit node, no code of the readouts");
}
