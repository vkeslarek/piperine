//! `AnalogPrinter::limit`: the function of a `limit` site (§18, ABI §6.2), the rules of the
//! `limit` site, one function per site.
//!
//! Two Rust functions. `<site>_limit_block<R: RuntimeReal>` is the slice of the block the site's input
//! `x`, its function `f` and its seed reach, returning `x`, `f` as a `move` closure over `R` and
//! the seed. `<site>_limit` runs it twice: over `RealDual<N>`, for `PROPOSED` (`x`) and its partials;
//! over plain `f64`, for `f` and the seed. Then the three rules: `old` is `LAST`; it is the seed
//! (or `x` with no seed) when nothing is held (`AGE` 0) or, in an equilibrium solve, when what is
//! held comes from the last accepted solution (`STATIC` and `AGE` 1); and a `LIMITED` that starts
//! from the seed and falls below it is raised to the seed. `LIMITED = f(x, old)`, with `x` the
//! value of `PROPOSED`. The values of `RealDual` arithmetic are the `f64` operations themselves, so
//! the two runs agree on every value they share.
//!
//! A `limit` under a condition has the site's `enabled` (§14.7.4): a third
//! block, `<site>_limit_enabled_block`, evaluates it over `f64`, and when it is false the limiter
//! does not run: `PROPOSED = LIMITED = LAST` and every partial is 0, so the solver's veto sees no
//! gap and the held value stays (ABI §6.2, a `limit` not evaluated).

use piperine_ir::{Expression, ExpressionId};
use piperine_plan::{PlanMode, PlanSource, PlanTarget};

use crate::print::frame::FrameAccess;
use crate::TranspileError;
use crate::print::analog::read_tangent::{ReadTangent, TangentCall};
use crate::print::site::Guard;
use crate::print::{AnalogPrinter, Text, ExpressionPrinter};

/// Where a `limit` site sits: its top-level statement and its three arguments.
struct LimitSite {
    statement: usize,
    input: ExpressionId,
    function: ExpressionId,
    seed: Option<ExpressionId>,
}

impl<'a> AnalogPrinter<'a> {
    /// The lines of a `limit` that does not run: both writes take `last`, every partial is 0, and
    /// the function returns.
    fn disabled_limit(&self, f: &piperine_plan::FunctionPlan, last: &str, names: &[String]) -> Result<Vec<String>, TranspileError> {
        let mut lines = Vec::new();
        for (j, w) in f.writes.iter().enumerate() {
            match w {
                PlanTarget::Proposed(_) | PlanTarget::Limited(_) => lines.push(FrameAccess::write(j, last)),
                other => return Err(self.unsupported(&format!("the write {other:?} of a disabled limit"))),
            }
        }
        for (p, (w, slot)) in f.partials.iter().enumerate() {
            lines.push(format!("// partial {p}: d {} / d {}, 0 for a limit that did not run", self.write_name(f.writes[*w]), names[*slot]));
            lines.push(FrameAccess::partial(p, "0.0"));
        }
        for (p, partial) in (f.partials.len()..).zip(&f.read_partials) {
            lines.push(format!("// partial {p}: d {} / d {}, 0 for a limit that did not run", self.write_name(f.writes[partial.write]), names[partial.read]));
            lines.push(FrameAccess::partial(p, "0.0"));
        }
        lines.push("return Ok(());".to_string());
        Ok(lines)
    }

    /// The site of `limit` `k`: the first top-level statement that holds it.
    fn limit_site(&self, k: u32) -> Option<LimitSite> {
        let block = self.body.analog().unwrap_or(&[]);
        for (stmt, id) in block.iter().enumerate() {
            let mut exprs = self.ir.statement(*id).operands();
            while let Some(e) = exprs.pop() {
                match self.ir.expression(e) {
                    Expression::Limit { site, unlimited: x, limiter: f, seed } if *site == k => return Some(LimitSite { statement: stmt, input: *x, function: *f, seed: *seed }),
                    other => ExpressionPrinter::children(self.ir, other, &mut exprs),
                }
            }
        }
        None
    }

    /// `<site>_limit_block` and `<site>_limit`, for function `k` of the plan, which runs
    /// `PlanMode::Limit`.
    pub fn limit(&self, k: usize) -> Result<String, TranspileError> {
        let Some((f, site_index)) = self.plan.functions().get(k).and_then(|f| match f.mode {
            PlanMode::Limit(s) => Some((f, s)),
            _ => None,
        }) else {
            return Err(self.unsupported(&format!("function {k} as a limit function")));
        };
        let Some(site) = self.limit_site(site_index) else {
            return Err(self.unsupported(&format!("limit site {site_index}, found in no statement")));
        };
        if !matches!(self.ir.expression(site.function), Expression::Closure { .. } | Expression::FunctionRef(_)) {
            return Err(TranspileError::Unsupported {
                form: "a `limit` function that is neither a closure nor a named function".into(),
                path: format!("body {} e{}", self.body.name(), site.function.index()),
                origin: self.ir.expression_origin(site.function).clone(),
            });
        }
        let name = self.body.limits().get(site_index as usize).map_or_else(|| format!("site{site_index}"), |s| s.name.clone());
        let mode = PlanMode::Limit(site_index);
        let args: Vec<ExpressionId> = [site.input, site.function].into_iter().chain(site.seed).collect();
        let slice = self.slice_of(mode, &args, site.statement);
        // The block's reads, in the plan's order: its dependency set without LAST, AGE, STATIC.
        let reads: Vec<(usize, PlanSource)> =
            f.reads.iter().copied().enumerate().filter(|(_, s)| slice.sources.contains(s)).collect();
        let names: Vec<String> = f.reads.iter().map(|s| self.read_name(*s)).collect();
        let at = |s: PlanSource| f.reads.iter().position(|r| *r == s);
        let (Some(last), Some(age), Some(is_static)) =
            (at(PlanSource::LimitLast(site_index)), at(PlanSource::LimitAge(site_index)), at(PlanSource::Static))
        else {
            return Err(self.unsupported(&format!("limit {name}, whose function does not read LAST, AGE and STATIC")));
        };

        let mut t = Text::new();
        // <site>_limit_block
        let params = self.block_params(&reads)?;
        let site_origin = self.body.limits().get(site_index as usize).map_or_else(|| self.body.origin(), |s| &s.origin);
        let returns = if site.seed.is_some() { "(R, impl Fn(R, R) -> R, R)" } else { "(R, impl Fn(R, R) -> R)" };
        t.comment(&format!("{}.analog, `limit` site `{name}`: its input, its function and its seed", Text::body_label(self.body.name())), site_origin);
        t.line(&format!("fn {name}_limit_block<R: RuntimeReal>({}) -> {returns} {{", params));
        let mut lines = self.slice_lines(mode, &slice)?;
        let mut tuple = vec![self.values.expression(site.input)?, self.values.limiter(site.function)?];
        if let Some(seed) = site.seed {
            tuple.push(self.values.expression(seed)?);
        }
        lines.push(format!("({})", tuple.join(", ")));
        t.indented(|t| {
            for l in &lines {
                t.line(l);
            }
        });
        t.line("}");
        t.line("");

        // <site>_limit_enabled_block, when the site is read under a condition
        let enabled = self.body.limits().get(site_index as usize).and_then(|s| s.enabled);
        let guard = enabled.map(|condition| Guard { function: f, mode, statement: site.statement, condition });
        let enabled_reads = match &guard {
            Some(guard) => self.guard_block(&mut t, &format!("{name}_limit_enabled"), site_origin, guard)?,
            None => Vec::new(),
        };

        // <site>_limit
        let writes: Vec<String> = f.writes.iter().map(|w| self.write_name(*w)).collect();
        t.line(&format!(
            "// function {k} `limit:{name}`: reads {}; writes {} @ {}",
            names.join(", "),
            writes.join(", "),
            self.function_origin(k)
        ));
        t.line(&format!("fn {name}_limit(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {{"));
        let mut body = Vec::new();
        // every read either block uses, in the plan's order
        let mut bound: Vec<(usize, PlanSource)> = reads.iter().chain(&enabled_reads).copied().collect();
        bound.sort_by_key(|(i, _)| *i);
        bound.dedup_by_key(|(i, _)| *i);
        body.extend(self.bind_reads(f, &bound)?);
        let (last, age, is_static) = (&names[last], &names[age], &names[is_static]);
        body.push(format!("let {last} = {};", FrameAccess::real("cx_", at(PlanSource::LimitLast(site_index)).unwrap_or_default())));
        body.push(format!("let {age} = {};", FrameAccess::byte("cx_", at(PlanSource::LimitAge(site_index)).unwrap_or_default())));
        body.push(format!("let {is_static} = {};", FrameAccess::flag("cx_", at(PlanSource::Static).unwrap_or_default())));
        if enabled.is_some() {
            let args: Vec<String> = enabled_reads.iter().map(|(i, _)| names[*i].clone()).collect();
            body.push("// §14.7.4: a `limit` whose condition does not hold does not run: PROPOSED = LIMITED = LAST".to_string());
            body.push(format!("if !Self::{name}_limit_enabled_block::<f64>({}) {{", args.join(", ")));
            body.extend(self.disabled_limit(f, last, &names)?.into_iter().map(|line| format!("    {line}")));
            body.push("}".to_string());
        }
        let dual: Vec<String> = reads
            .iter()
            .map(|(i, s)| {
                if *i < f.slots {
                    format!("RealDual::<{}>::seeded({}, {i})", f.slots, names[*i])
                } else if let Some(lifted) = self.lifted(*s, &names[*i], f.slots) {
                    lifted
                } else if self.is_plain(*s) {
                    names[*i].clone()
                } else {
                    format!("RealDual::<{}>::constant({})", f.slots, names[*i])
                }
            })
            .collect();
        let plain: Vec<String> = reads.iter().map(|(i, _)| names[*i].clone()).collect();
        body.push("// PROPOSED: the input x and its partials, at the iterate".to_string());
        let ignored = if site.seed.is_some() { ", _, _" } else { ", _" };
        // A block that reads no real has no argument to infer `R` from: it is named (text of the
        // twins unchanged, which always have one).
        let (dual_type, plain_type) = if reads.iter().all(|(_, s)| self.is_plain(*s)) { (format!("::<RealDual<{}>>", f.slots), "::<f64>".to_string()) } else { (String::new(), String::new()) };
        body.push(format!("let (proposed_{ignored}) = Self::{name}_limit_block{dual_type}({});", dual.join(", ")));
        body.push("// the function and the seed, over plain f64".to_string());
        if site.seed.is_some() {
            body.push(format!("let (_, f_, seed_) = Self::{name}_limit_block{plain_type}({});", plain.join(", ")));
        } else {
            body.push(format!("let (_, f_) = Self::{name}_limit_block{plain_type}({});", plain.join(", ")));
        }
        body.push(
            "// rule `the seed start`: nothing held (AGE 0), or in an equilibrium solve a value held from the last accepted solution (STATIC, AGE 1)"
                .to_string(),
        );
        body.push(format!("let from_seed_ = {age} == 0 || ({is_static} && {age} == 1);"));
        let start = if site.seed.is_some() { "seed_" } else { "proposed_.value" };
        body.push(format!("// rule `old`: LAST, or where the seed starts the {}", if site.seed.is_some() { "seed" } else { "input x (no seed)" }));
        body.push(format!("let old_ = if from_seed_ {{ {start} }} else {{ {last} }};"));
        body.push("let limited_ = f_(proposed_.value, old_);".to_string());
        if site.seed.is_some() {
            body.push("// rule `the seed kept`: starting from the seed, a limited value below it is raised to it".to_string());
            body.push("let limited_ = if from_seed_ && limited_ < seed_ { seed_ } else { limited_ };".to_string());
        } else {
            body.push("// rule `the seed kept`: there is no seed, so nothing is raised".to_string());
        }
        for (j, w) in f.writes.iter().enumerate() {
            match w {
                PlanTarget::Proposed(_) => body.push(FrameAccess::write(j, "proposed_.value")),
                PlanTarget::Limited(_) => body.push(FrameAccess::write(j, "limited_")),
                other => return Err(self.unsupported(&format!("the write {other:?} of limit {name}"))),
            }
        }
        for (p, (w, slot)) in f.partials.iter().enumerate() {
            body.push(format!("// partial {p}: d {} / d {}", writes[*w], names[*slot]));
            body.push(FrameAccess::partial(p, &format!("proposed_.derivatives[{slot}]")));
        }
        let call = TangentCall { block: format!("{name}_limit_block"), trailing: Vec::new(), fallible: false, binding: format!("(tangent_{ignored})"), indexed: false };
        body.extend(ReadTangent::new(self, f, &reads).lines(&call)?);
        body.push("Ok(())".to_string());
        t.indented(|t| {
            for l in &body {
                t.line(l);
            }
        });
        t.line("}");
        let mut text = t.finish();
        text.pop();
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use piperine_ir::{
        Addend, BodyId, BodyNode, BodySpec, Branch, BranchKind, Ir, IrBuilder, Local, NodeRole, Operator, IrOrigin,
        QuantityRole, AnalogSite, Statement, Terminal, ValueType,
    };
    use piperine_plan::{BodyPlan, PlanMode};

    use piperine_ir_fixtures::devices::{Devices, ExpressionBuilder};
    use crate::print::AnalogPrinter;

    /// The text of the function of a body whose mode is picked.
    struct LimitPrint;

    impl LimitPrint {
        fn printed(ir: &Ir, body: BodyId, mode: fn(PlanMode) -> bool) -> String {
            let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
            let k = plan.functions().iter().position(|f| mode(f.mode)).expect("the function");
            let printer = AnalogPrinter::new(ir.body(body), &plan);
            match plan.functions()[k].mode {
                PlanMode::Limit(_) => printer.limit(k),
                _ => printer.terms(k),
            }
            .unwrap_or_else(|e| panic!("{e}"))
        }
    }

    /// The `Hold` body whose limit the tests print.
    struct HoldBody;

    impl HoldBody {
        /// `Hold(p, n)`: `i(p, n) +> limit(p, |new, old| old, b: n)`, with no seed (the limit
        /// fixture `hold.msl`).
        fn hold() -> (Ir, BodyId) {
            let mut b = IrBuilder::new();
            let el = Devices::electrical(&mut b);
            let mut e = ExpressionBuilder::new(&mut b, "hold.msl", 3, 30);
            let x = e.probe(Terminal::Node(0), Terminal::Node(1));
            let old = e.local(1);
            let f = e.closure(vec![0, 1], old);
            let limited = e.limit(0, x, f, None);
            let contribute = b.statement(Statement::Contribute {
                branch: 0,
                quantity: QuantityRole::Flow,
                addends: vec![Addend { operator: Operator::Direct, negated: false, value: limited }],
            });
            let at = |line: u32| IrOrigin { file: "hold.msl".into(), line, column: 1 };
            let port = |name: &str| BodyNode { name: name.into(), nature: el, role: NodeRole::Port, initial_value: None, origin: at(1) };
            let local = |name: &str| Local { name: name.into(), value_type: ValueType::F64, mutable: false };
            let body = b.body(BodySpec {
                name: "Hold".into(),
                origin: at(1),
                params: vec![],
                nodes: vec![port("p"), port("n")],
                branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
                limits: vec![AnalogSite { name: "y".into(), origin: at(3), enabled: None }],
                stimuli: vec![],
                locals: vec![local("new"), local("old")],
                analog: Some(vec![contribute]),
                children: vec![],
            });
            let top = Devices::alone(&mut b, body, "H", 1, vec![]);
            (b.finish(top), body)
        }
    }

    #[test]
    fn a_limit_function_reads_last_age_and_static() {
        let mut b = IrBuilder::new();
        let d = Devices::diode(&mut b);
        let top = Devices::alone(&mut b, d, "D", 1, vec![1e-14, 1.0, 0.0]);
        let ir = b.finish(top);
        // re-pinned by T250 (C148): `temperature()` is the `Option<f64>` enum and `unwrap_or` the call of its `std` method
        // devices.msl:37-39: `let vd = limit(a, |new, old| pnjlim(new, old, nvt, vcrit), vcrit, b: k);`
        // The site reads its dependency set (a, k: slots 0 and 1; is, n, temperature_ through
        // nvt and vcrit, and the pin they are prepared in), then LAST, AGE and STATIC (ABI §6.2). The closure keeps the
        // `let`s it captures, each the read of its prepared value. `PROPOSED` is v(a, k) with its
        // partials; `LIMITED` is pnjlim(x, old) over plain f64, old by the rules of §18.
        let diode = "\
// Diode.analog, `limit` site `vd`: its input, its function and its seed @ devices.msl:39:17
fn vd_limit_block<R: RuntimeReal>(a: R, k: R, prepared_: &runtime::PreparedPin<16>) -> (R, impl Fn(R, R) -> R, R) {
    let nvt = R::constant(prepared_.at::<f64>(8));
    let vcrit = R::constant(prepared_.at::<f64>(0));
    (a - k, move |new, old| pnjlim(new, old, nvt, vcrit), R::constant(prepared_.at::<f64>(0)))
}

// function 0 `limit:vd`: reads a, k, is, n, temperature_, temperature_given_, prepared_, vd_last_, vd_age_, is_static_; writes vd.PROPOSED, vd.LIMITED @ devices.msl:39:17
fn vd_limit(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
    let a = cx_.read::<f64>(ReadPosition::at(0))?;
    let k = cx_.read::<f64>(ReadPosition::at(1))?;
    let prepared_pin_ = cx_.with_bytes(ReadPosition::at(6), runtime::PreparedPin::<16>::of)?;
    let prepared_ = &prepared_pin_;
    let vd_last_ = cx_.read::<f64>(ReadPosition::at(7))?;
    let vd_age_ = cx_.read::<u8>(ReadPosition::at(8))?;
    let is_static_ = cx_.read::<u8>(ReadPosition::at(9))? != 0;
    // PROPOSED: the input x and its partials, at the iterate
    let (proposed_, _, _) = Self::vd_limit_block(RealDual::<2>::seeded(a, 0), RealDual::<2>::seeded(k, 1), prepared_);
    // the function and the seed, over plain f64
    let (_, f_, seed_) = Self::vd_limit_block(a, k, prepared_);
    // rule `the seed start`: nothing held (AGE 0), or in an equilibrium solve a value held from the last accepted solution (STATIC, AGE 1)
    let from_seed_ = vd_age_ == 0 || (is_static_ && vd_age_ == 1);
    // rule `old`: LAST, or where the seed starts the seed
    let old_ = if from_seed_ { seed_ } else { vd_last_ };
    let limited_ = f_(proposed_.value, old_);
    // rule `the seed kept`: starting from the seed, a limited value below it is raised to it
    let limited_ = if from_seed_ && limited_ < seed_ { seed_ } else { limited_ };
    cx_.write(WritePosition::at(0), &proposed_.value)?;
    cx_.write(WritePosition::at(1), &limited_)?;
    // partial 0: d vd.PROPOSED / d a
    if cx_.wanted(0) {
        cx_.partial(0, proposed_.derivatives[0])?;
    }
    // partial 1: d vd.PROPOSED / d k
    if cx_.wanted(1) {
        cx_.partial(1, proposed_.derivatives[1])?;
    }
    Ok(())
}";
        assert_eq!(LimitPrint::printed(&ir, d, |m| matches!(m, PlanMode::Limit(_))), diode);

        // With no seed, `old` starts from the input x and nothing is raised; the closure ignores
        // `new`, which prints as `_` (an MSL name could spell `_new`).
        let (ir, body) = HoldBody::hold();
        let text = LimitPrint::printed(&ir, body, |m| matches!(m, PlanMode::Limit(_)));
        assert!(text.contains("fn y_limit_block<R: RuntimeReal>(p: R, n: R) -> (R, impl Fn(R, R) -> R) {"), "{text}");
        assert!(text.contains("    (p - n, move |_, old| old)\n"), "{text}");
        assert!(text.contains("let old_ = if from_seed_ { proposed_.value } else { y_last_ };"), "{text}");
        assert!(text.contains("let y_last_ = cx_.read::<f64>(ReadPosition::at(2))?;\n    let y_age_ = cx_.read::<u8>(ReadPosition::at(3))?;\n    let is_static_ = cx_.read::<u8>(ReadPosition::at(4))? != 0;"), "{text}");
        assert!(!text.contains("limited_ < seed_"), "{text}");
        for rule in ["rule `old`", "rule `the seed start`", "rule `the seed kept`"] {
            assert!(text.contains(rule), "{rule}: {text}");
        }
    }

    #[test]
    fn the_terms_function_reads_the_limit_value_only() {
        let mut b = IrBuilder::new();
        let d = Devices::diode(&mut b);
        let top = Devices::alone(&mut b, d, "D", 1, vec![1e-14, 1.0, 0.0]);
        let ir = b.finish(top);
        // §18 rule 3, ABI §6.2: the terms read the site's held value `vd_limit_`, never its input
        // v(a, k), its function or its seed; those are the limit function's
        let terms = LimitPrint::printed(&ir, d, |m| m == PlanMode::Terms);
        assert!(terms.contains("let vd = vd_limit_;"), "{terms}");
        assert!(terms.contains("let vd_limit_ = cx_.read::<f64>(ReadPosition::at(0))?;"), "{terms}");
        for absent in ["a - k", "cx_.read::<f64>(ReadPosition::at(7))?", "pnjlim", "vcrit", "LAST", "_last", "_age", "is_static_"] {
            assert!(!terms.contains(absent), "`{absent}` in the terms function:\n{terms}");
        }
        let limit = LimitPrint::printed(&ir, d, |m| matches!(m, PlanMode::Limit(_)));
        assert!(limit.contains("pnjlim(new, old, nvt, vcrit)") && limit.contains("(a - k, "), "{limit}");

        // the seedless `Hold`: its terms are the held value alone
        let (ir, body) = HoldBody::hold();
        let terms = LimitPrint::printed(&ir, body, |m| m == PlanMode::Terms);
        assert!(terms.contains("fn terms_block<R: RuntimeReal>(y_limit_: R) -> [R; 1] {"), "{terms}");
        assert!(terms.contains("let b0_flow_ = y_limit_;"), "{terms}");
    }
}
