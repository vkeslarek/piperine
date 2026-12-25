//! `DigitalPrinter::cross`: the function of a `cross` event's `CROSS` watch (design "From an IR function to a Rust function", `cross:<event>`; spec ; ABI §6.4).
//! The function is two Rust functions, as `terms` is. `cross<e>_block<R: RuntimeReal>` is the crossed
//! expression over the reads it uses, in the plan's order; `cross<e>` binds those reads, runs
//! the block over `RealDual<N>` at the iterate (`N` the function's differentiable reads, the
//! continuous pins), writes the watch's value, and writes each partial the plan declares from
//! the dual's tangent. A param is a constant of the dual and a carrier read is passed as it is
//! (a plain `T`, not differentiable, like every read of `terms` that is no pin). The partials a build with gradients declares
//! against a param, a real carrier or the time come from `ReadTangent`, as those of `terms` do.

use piperine_ir::EventSource;
use piperine_plan::PlanMode;

use crate::print::analog::read_tangent::{ReadTangent, TangentCall};
use crate::print::frame::FrameAccess;
use crate::TranspileError;
use crate::print::{DigitalPrinter, Text, ExpressionPrinter};

impl<'a> DigitalPrinter<'a> {
    /// Function `k` of the plan, which runs `PlanMode::Cross`: the watch's value and its partials.
    pub fn cross(&self, k: usize) -> Result<String, TranspileError> {
        let unsupported = |form: String| TranspileError::Unsupported {
            form,
            path: format!("body {}", self.body.name()),
            origin: self.body.origin().clone(),
        };
        let Some(f) = self.plan.functions().get(k) else {
            return Err(unsupported(format!("function {k} as a cross watch")));
        };
        let PlanMode::Cross(e) = f.mode else {
            return Err(unsupported(format!("function {k} as a cross watch")));
        };
        let Some(event) = self.body.events().get(e as usize) else {
            return Err(unsupported(format!("event {e}")));
        };
        let EventSource::Cross { expression: crossed, .. } = event.source else {
            return Err(unsupported(format!("event {e} as a cross watch")));
        };
        // the expression is code over reals: generic, like an `analog` block; the locals it binds are the drives' (`Body::drive_locals`)
        let values = ExpressionPrinter::over(self.names.values.facts.clone(), self.body, self.body_names.clone(), self.body.drive_locals()).with_reads(self.reads.clone()).with_differentiated(self.plan.differentiated_carriers());
        let expr = values.expression(crossed)?;
        let reads: Vec<(usize, _)> =
            f.reads.iter().copied().enumerate().filter(|(_, s)| values.uses(&self.names.read_name(*s))).collect();

        let mut params = Vec::with_capacity(reads.len());
        let mut binds = Vec::with_capacity(reads.len());
        for (i, s) in &reads {
            params.push(format!("{}: {}", self.names.read_name(*s), self.names.block_type(*s)?));
            binds.push(self.names.decode("cx_", &f.reads, *i, *s)?);
        }
        let names: Vec<String> = f.reads.iter().map(|s| self.names.read_name(*s)).collect();
        let write = self.names.write_name(f.writes.first().copied().unwrap_or(piperine_plan::PlanTarget::Watch(e)));
        let name = self.function_name(f);
        let args: Vec<String> = reads
            .iter()
            .map(|(i, s)| {
                if *i < f.slots {
                    format!("RealDual::<{}>::seeded({}, {i})", f.slots, names[*i])
                } else if let Some(lifted) = self.names.lifted(*s, &names[*i], f.slots) {
                    lifted
                } else if self.names.is_plain(*s) {
                    names[*i].clone()
                } else {
                    format!("RealDual::<{}>::constant({})", f.slots, names[*i])
                }
            })
            .collect();

        let tangent = TangentCall { block: format!("{name}_block"), trailing: Vec::new(), fallible: false, binding: "tangent_".to_string(), indexed: false };
        let tangents = ReadTangent::new(&self.names, f, &reads).lines(&tangent)?;
        // with no argument over the dual (a constant, or carriers alone) nothing names the block's number type: the call does, as that
        // of `terms_block` does
        let number_type = if args.iter().any(|argument| argument.starts_with("RealDual::")) { String::new() } else { format!("::<RealDual<{}>>", f.slots) };

        let mut t = Text::new();
        t.comment(&format!("{}.cross {e}: the value the watch crosses zero on", Text::body_label(self.body.name())), &event.origin);
        t.line(&format!("fn {name}_block<R: RuntimeReal>({}) -> R {{", params.join(", ")));
        t.indented(|t| t.line(&expr));
        t.line("}");
        t.line("");
        self.header(&mut t, k, f);
        t.line(&format!("fn {name}(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {{"));
        t.indented(|t| {
            for line in &binds {
                t.line(line);
            }
            t.line("// the evaluation at the iterate");
            t.line(&format!("let at_iterate_ = Self::{name}_block{number_type}({});", args.join(", ")));
            t.line(&format!("// the watch `{write}`: its value"));
            t.line(&FrameAccess::write(0, "at_iterate_.value"));
            for (p, (_, slot)) in f.partials.iter().enumerate() {
                t.line(&format!("// partial {p}: d {write} / d {}", names[*slot]));
                t.line(&FrameAccess::partial(p, &format!("at_iterate_.derivatives[{slot}]")));
            }
            for line in &tangents {
                t.line(line);
            }
            t.line("Ok(())");
        });
        t.line("}");
        let mut text = t.finish();
        text.pop();
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use piperine_plan::{BodyPlan, PlanMode};

    use super::*;
    use piperine_ir_fixtures::single_body::Alone;
    use piperine_ir::{BodyId, CarrierRole, Event, IrBuilder, TypeConstant, ValueType};
    use piperine_ir_fixtures::digital::{Buck, DigitalExpressionBuilder};
    use crate::print::AnalogPrinter;

    #[test]
    fn a_cross_function_prints_its_watch_and_partials() {
        let (ir, body) = Alone::design(Buck::comparator);
        let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
        let printer = DigitalPrinter::new(ir.body(body), &plan);
        let print = |name: &str| {
            let k = plan.shape().functions.iter().position(|f| f.name.as_str() == name).unwrap_or_else(|| panic!("no `{name}`"));
            assert!(matches!(plan.functions()[k].mode, PlanMode::Cross { .. }));
            printer.cross(k).unwrap_or_else(|e| panic!("{e}"))
        };
        // convert.msl:11 `on cross(v(a) - vth - hyst / 2.0)`: the comparator function of ABI §6.4
        // writes the watch `W0` and one partial against each continuous read: here the one node
        // `a` (slot 0, a `RealDual` seeded with its value), the params constants of the dual; the
        // watch takes the value at the iterate, the partial the tangent of slot 0
        let up = "\
// A2D.cross 0: the value the watch crosses zero on @ convert.msl:11:8
fn cross0_block<R: RuntimeReal>(a: R, vth: R, hyst: R) -> R {
    a - vth - hyst / R::constant(2.0)
}

// function 0 `cross:0`: reads a, vth, hyst; writes cross:0 @ convert.msl:11:8
fn cross0(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
    let a = cx_.read::<f64>(ReadPosition::at(0))?;
    let vth = cx_.read::<f64>(ReadPosition::at(1))?;
    let hyst = cx_.read::<f64>(ReadPosition::at(2))?;
    // the evaluation at the iterate
    let at_iterate_ = Self::cross0_block(RealDual::<1>::seeded(a, 0), RealDual::<1>::constant(vth), RealDual::<1>::constant(hyst));
    // the watch `cross:0`: its value
    cx_.write(WritePosition::at(0), &at_iterate_.value)?;
    // partial 0: d cross:0 / d a
    if cx_.wanted(0) {
        cx_.partial(0, at_iterate_.derivatives[0])?;
    }
    Ok(())
}";
        assert_eq!(print("cross:0"), up);
        // convert.msl:12 `on cross(vth - hyst / 2.0 - v(a))`: the second watch, its own function
        // with its own value (`W1` of §11.5 is `-e`)
        let down = "\
// A2D.cross 1: the value the watch crosses zero on @ convert.msl:12:8
fn cross1_block<R: RuntimeReal>(a: R, vth: R, hyst: R) -> R {
    vth - hyst / R::constant(2.0) - a
}

// function 1 `cross:1`: reads a, vth, hyst; writes cross:1 @ convert.msl:12:8
fn cross1(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
    let a = cx_.read::<f64>(ReadPosition::at(0))?;
    let vth = cx_.read::<f64>(ReadPosition::at(1))?;
    let hyst = cx_.read::<f64>(ReadPosition::at(2))?;
    // the evaluation at the iterate
    let at_iterate_ = Self::cross1_block(RealDual::<1>::seeded(a, 0), RealDual::<1>::constant(vth), RealDual::<1>::constant(hyst));
    // the watch `cross:1`: its value
    cx_.write(WritePosition::at(0), &at_iterate_.value)?;
    // partial 0: d cross:1 / d a
    if cx_.wanted(0) {
        cx_.partial(0, at_iterate_.derivatives[0])?;
    }
    Ok(())
}";
        assert_eq!(print("cross:1"), down);
    }

    /// A body with no node, `module Still() { signal d: Bit = false; }`, that crosses a constant and a value of its carrier.
    struct Still;

    impl Still {
        /// The body: `on cross(1.0) {}`, and `on cross(if d { 1.0 } else { -1.0 }) {}`.
        fn body(b: &mut IrBuilder) -> BodyId {
            const FILE: &str = "still.msl";
            let body = b.body(Buck::spec("Still", FILE, 1));
            b.carrier(body, Buck::carrier("d", ValueType::Bool, CarrierRole::Signal, Some(TypeConstant::Bool(false)), FILE, 1, 24)).expect("a body this builder handed out");
            let mut x = DigitalExpressionBuilder::new(b, FILE, 2, 14);
            let constant = x.real(1.0);
            x.at(3, 14);
            let condition = x.carrier(0, ValueType::Bool);
            let (high, low) = (x.real(1.0), x.real(-1.0));
            let chosen = x.if_(condition, high, low, ValueType::F64);
            for (line, expression) in [(2, constant), (3, chosen)] {
                let source = EventSource::Cross { expression, ttol: None, etol: None };
                let event = b.event(body, Event { source, guard: None, origin: Buck::origin(FILE, line, 8) }).expect("a body this builder handed out");
                Buck::reaction(b, body, vec![event], vec![], vec![], FILE, line);
            }
            body
        }
    }

    #[test]
    fn a_cross_no_real_is_read_for_names_its_number_type() {
        // no argument of the block is a `RealDual`, so the call says which number type it is evaluated over
        let (ir, body) = Alone::design(Still::body);
        let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
        let printer = DigitalPrinter::new(ir.body(body), &plan);
        for (name, call) in [("cross:0", "let at_iterate_ = Self::cross0_block::<RealDual<0>>();"), ("cross:1", "let at_iterate_ = Self::cross1_block::<RealDual<0>>(d);")] {
            let k = plan.shape().functions.iter().position(|function| function.name.as_str() == name).unwrap_or_else(|| panic!("no `{name}`"));
            let text = printer.cross(k).unwrap_or_else(|e| panic!("{e}"));
            assert!(text.contains(call), "{text}");
        }
    }

    #[test]
    fn terms_reads_a_carrier_as_a_plain_value() {
        // switch.msl:5 `i(p, n) +> v(p, n) * if g { 1.0 / ron } else { 1.0 / roff }`: the carrier
        // `g` is decoded once from its pin and passed to `terms_block` as it is: no `RealDual`, no
        // partial (RS-12 AC 7). Both partials are the node pins', and the term stays affine in
        // them (a carrier is constant in the node potentials)
        let (ir, body) = Alone::design(Buck::switch);
        let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
        let k = plan.functions().iter().position(|f| f.mode == PlanMode::Terms).expect("a terms function");
        let text = AnalogPrinter::new(ir.body(body), &plan).terms(k).unwrap_or_else(|e| panic!("{e}"));
        let expected = "\
// Switch.analog @ switch.msl:1:1
fn terms_block<R: RuntimeReal>(p: R, n: R, ron: R, roff: R, g: bool) -> [R; 1] {
    // contribution to i(p, n), branch b0 @ switch.msl:5:21
    let b0_flow_ = (p - n) * (if g {
        R::constant(1.0) / ron
    } else {
        R::constant(1.0) / roff
    });
    [b0_flow_]
}

// function 0 `terms`: reads p, n, ron, roff, g; writes b0.flow @ switch.msl:1:1
fn terms(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
    let p = cx_.read::<f64>(ReadPosition::at(0))?;
    let n = cx_.read::<f64>(ReadPosition::at(1))?;
    let ron = cx_.read::<f64>(ReadPosition::at(2))?;
    let roff = cx_.read::<f64>(ReadPosition::at(3))?;
    let g = cx_.with_bytes(ReadPosition::at(4), <bool as runtime::Carried>::from_pin)?;
    // the evaluation with every continuous pin read as 0 (the affine rule)
    let at_zero_ = Self::terms_block(RealDual::<2>::seeded(0.0, 0), RealDual::<2>::seeded(0.0, 1), RealDual::<2>::constant(ron), RealDual::<2>::constant(roff), g);
    // term 0 `b0.flow`: affine, c + Σ g·x from the evaluation at 0, folded from 0.0
    cx_.write(WritePosition::at(0), &(at_zero_[0].value + (0.0 + at_zero_[0].derivatives[0] * p + at_zero_[0].derivatives[1] * n)))?;
    // partial 0: d b0.flow / d p
    if cx_.wanted(0) {
        cx_.partial(0, at_zero_[0].derivatives[0])?;
    }
    // partial 1: d b0.flow / d n
    if cx_.wanted(1) {
        cx_.partial(1, at_zero_[0].derivatives[1])?;
    }
    Ok(())
}";
        assert_eq!(text, expected);
        assert_eq!(plan.functions()[k].slots, 2, "only the two node pins are differentiable reads");
    }
}
