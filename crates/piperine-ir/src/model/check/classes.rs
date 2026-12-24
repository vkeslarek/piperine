//! The class check: what each class of position may read and write. A body writes only the carriers
//! it may (never an `in` port or a reached carrier), a carrier has a drive or commits, never both, a
//! reaction waits on events of its body, a `cross` and an `at` watch a real, a tolerance is a constant
//! or a param expression, what a delay or a convolution fixes once per analysis reads no input, a commit and an emit sit in a reaction, a drive, an event guard or an `at`
//! argument reads no input, a placement's param value reads only the parent's params, and a live
//! default only the params before its own.

use std::collections::{BTreeSet, HashSet};

use super::ClassCheck;
use crate::ids::{ExpressionId, StatementId};
use crate::model::{BodyData, CarrierRole, EmitField, ValueEnvironment, Event, EventSource, Expression, IrOrigin, LiveDefault, Statement, ValueType};

/// Which element of its carrier a write names, as far as the IR says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ElementWritten {
    /// The whole carrier (or its only value).
    Whole,
    /// One element, known.
    Constant(u64),
    /// An element chosen at run time: any of them.
    Dynamic,
}

impl ElementWritten {
    /// Whether two writes of one carrier can reach one element.
    fn overlaps(self, other: ElementWritten) -> bool {
        match (self, other) {
            (ElementWritten::Constant(a), ElementWritten::Constant(b)) => a == b,
            _ => true,
        }
    }
}

impl ClassCheck<'_> {
    /// Runs the class rules of every body, then of every function.
    pub(super) fn run(&mut self) {
        let ir = self.reader.ir;
        for body in &ir.bodies {
            self.writes(body);
            self.ambient_reads(body);
            let item = format!("body {}", body.name);
            for (k, reaction) in body.reactions.iter().enumerate() {
                for &e in &reaction.on {
                    if e as usize >= body.events.len() {
                        self.findings.report(format!("{item} reaction {k}"), reaction.origin.clone(), format!("waits on event {e}, out of range ({} events)", body.events.len()));
                    }
                }
            }
            for (k, event) in body.events.iter().enumerate() {
                self.event_source(&format!("{item} event {k}"), body, event);
            }
            self.derivative_tolerances(&item, body);
            self.analysis_inputs(&item, body);
            self.writes_outside_reactions(&item, body);
        }
        for function in &ir.functions {
            let (_, statements) = self.reach(&[], &[function.body]);
            self.report_writes(&format!("function {}", function.name), &statements);
        }
    }

    /// The source of an event named `item`: a `cross` watches an `f64` with `f64` tolerances that
    /// read no input, a `changed` of a param names a param of `body`, an `at` waits for an `f64` time
    /// and reads no probe.
    fn event_source(&mut self, item: &str, body: &BodyData, event: &Event) {
        if let EventSource::Cross { expression: e, ttol, etol } = event.source {
            if let Some(value_type) = self.reader.type_of(e).filter(|t| **t != ValueType::F64) {
                self.findings.report(item.to_string(), event.origin.clone(), format!("a `cross` watches a real, found {value_type}"));
            }
            for (name, tol) in [("ttol", ttol), ("etol", etol)] {
                let Some(tol) = tol else { continue };
                if let Some(value_type) = self.reader.type_of(tol).filter(|t| **t != ValueType::F64) {
                    self.findings.report(item.to_string(), event.origin.clone(), format!("the `{name}` of a `cross` is an `f64`, found {value_type}"));
                }
                self.constant_reads(item, tol, &format!("the `{name}` of a `cross` reads an input: it is a constant or a param expression"));
            }
        }
        if let EventSource::ParamChanged(p) = event.source {
            if p as usize >= body.params.len() {
                self.findings.report(item.to_string(), event.origin.clone(), format!("`changed` of param {p}, out of range ({} params)", body.params.len()));
            }
        }
        if let EventSource::At(e) = event.source {
            if let Some(value_type) = self.reader.type_of(e).filter(|t| **t != ValueType::F64) {
                self.findings.report(item.to_string(), event.origin.clone(), format!("an `at` waits for a time, an `f64`, found {value_type}"));
            }
            for read in self.reach_calls(&[e]) {
                if matches!(self.reader.ir.expressions.get(read.index()).map(|d| &d.kind), Some(Expression::Probe { .. })) {
                    let at = self.reader.expression_origin(read);
                    self.findings.report(item.to_string(), at, "an `at` argument reads a probe: a discrete function reads no input (ABI §7.1)".to_string());
                }
            }
        }
    }

    /// The `abstol` of a derivative site is a constant or a param expression, as the tolerances of a
    /// `cross` are.
    fn derivative_tolerances(&mut self, item: &str, body: &BodyData) {
        for (k, site) in body.derivatives.iter().enumerate() {
            let Some(abstol) = site.abstol else { continue };
            self.constant_reads(&format!("{item} derivative {k}"), abstol, "the `abstol` of a derivative site reads an input: it is a constant or a param expression");
        }
    }

    /// What a delay and a convolution fix once per analysis reads no input (§14.6.2, §14.14): the `time` of a delay with no
    /// `maximum` and its `maximum`, the `steady`, kernel functions and tolerances of a convolution.
    fn analysis_inputs(&mut self, item: &str, body: &BodyData) {
        for (k, site) in body.delays.iter().enumerate() {
            let (root, name) = match site.maximum {
                Some(maximum) => (maximum, "maximum"),
                None => (site.time, "time"),
            };
            self.constant_reads(&format!("{item} delay {k}"), root, &format!("the `{name}` of a delay site reads an input: it is fixed once per analysis"));
        }
        for (k, site) in body.convolutions.iter().enumerate() {
            for root in [site.steady, site.second_integral, site.response].into_iter().chain(site.relative_tolerance).chain(site.absolute_tolerance) {
                self.constant_reads(&format!("{item} convolution {k}"), root, "an input of a convolution site fixed once per analysis reads an input");
            }
        }
    }

    /// Reports `what`, against `item`, at each probe, carrier, `time()` or `freq()` the value of
    /// `root` reads: a value that must be a constant or a param expression.
    fn constant_reads(&mut self, item: &str, root: ExpressionId, what: &str) {
        for read in self.reach_calls(&[root]) {
            if matches!(self.reader.ir.expressions.get(read.index()).map(|d| &d.kind), Some(Expression::Probe { .. } | Expression::Carrier(_) | Expression::Environment(ValueEnvironment::Time | ValueEnvironment::Frequency))) {
                let at = self.reader.expression_origin(read);
                self.findings.report(item.to_string(), at, what.to_string());
            }
        }
    }

    /// A commit or an emit anywhere in `body` but in a reaction: the analog block, a `where`, a
    /// drive, an event.
    fn writes_outside_reactions(&mut self, item: &str, body: &BodyData) {
        let mut roots: Vec<ExpressionId> = body.params.iter().filter_map(|p| p.check).collect();
        roots.extend(body.derivatives.iter().flat_map(|d| [d.state].into_iter().chain(d.abstol)));
        roots.extend(body.noise_sources.iter().map(|n| n.density));
        roots.extend(body.last_accepted.iter().map(|site| site.input));
        roots.extend(body.delays.iter().flat_map(|d| [d.input, d.time].into_iter().chain(d.maximum)));
        roots.extend(body.convolutions.iter().flat_map(|c| [c.input, c.second_integral, c.steady, c.response].into_iter().chain(c.relative_tolerance).chain(c.absolute_tolerance)));
        roots.extend(body.drives.iter().flat_map(|d| [d.value].into_iter().chain(d.after)));
        roots.extend(body.events.iter().flat_map(|e| {
            let cross = match e.source {
                EventSource::Cross { expression: x, ttol, etol } => [Some(x), ttol, etol],
                EventSource::At(x) => [Some(x), None, None],
                EventSource::Changed(_) | EventSource::ParamChanged(_) | EventSource::Settle | EventSource::ElementChanged { .. } => [None; 3],
            };
            cross.into_iter().flatten().chain(e.guard)
        }));
        let (_, statements) = self.reach(body.analog.as_deref().unwrap_or(&[]), &roots);
        self.report_writes(item, &statements);
    }

    /// Reports, against `item`, each commit and then each emit among `statements`: they sit outside a
    /// reaction.
    fn report_writes(&mut self, item: &str, statements: &[StatementId]) {
        let ir = self.reader.ir;
        for (s, _) in self.commits(statements) {
            let origin = self.reader.statement_origin(&ir.statements[s.index()]);
            self.findings.report(item.to_string(), origin, "a commit outside a reaction".to_string());
        }
        for s in self.emits(statements) {
            let origin = self.reader.statement_origin(&ir.statements[s.index()]);
            self.findings.report(item.to_string(), origin, "an emit outside a reaction".to_string());
        }
    }

    /// Who writes each carrier: an `in` port is written by its driver outside, never by the body;
    /// any other carrier has drives or commits, never both.
    fn writes(&mut self, body: &BodyData) {
        let item = format!("body {}", body.name);
        let input = |c: u32| body.carriers.get(c as usize).filter(|c| c.role == CarrierRole::In);
        let reached = |c: u32| body.carriers.get(c as usize).filter(|c| c.role == CarrierRole::Reached);
        for drive in &body.drives {
            if let Some(c) = input(drive.carrier) {
                self.findings.report(format!("{item} drive {}", c.name), drive.origin.clone(), format!("drives the `in` port {}: an input is written outside the body", c.name));
            }
            if let Some(c) = reached(drive.carrier) {
                self.findings.report(format!("{item} drive {}", c.name), drive.origin.clone(), format!("drives the reached carrier {}: a child's carrier is read only", c.name));
            }
        }
        let mut committed: Vec<(u32, ElementWritten)> = Vec::new();
        for (k, reaction) in body.reactions.iter().enumerate() {
            let (_, statements) = self.reach(&reaction.statements, &[]);
            for (s, carrier) in self.commits(&statements) {
                let statement = &self.reader.ir.statements[s.index()];
                committed.push((carrier, self.element_written(statement)));
                if let Some(c) = input(carrier) {
                    let origin = self.reader.statement_origin(statement);
                    self.findings.report(format!("{item} reaction {k}"), origin, format!("commits to the `in` port {}: an input is written outside the body", c.name));
                }
                if let Some(c) = reached(carrier) {
                    let origin = self.reader.statement_origin(statement);
                    self.findings.report(format!("{item} reaction {k}"), origin, format!("commits to the reached carrier {}: a child's carrier is read only", c.name));
                }
            }
        }
        // a definition and a commit of one carrier, or of one element of an array carrier (CV-25 AC 3: two elements
        // are two carriers), never both; a commit whose element is not constant may reach any element
        let mut clashing: BTreeSet<u32> = BTreeSet::new();
        for drive in &body.drives {
            let written = drive.element.map_or(ElementWritten::Whole, ElementWritten::Constant);
            if committed.iter().any(|(carrier, other)| *carrier == drive.carrier && written.overlaps(*other)) {
                clashing.insert(drive.carrier);
            }
        }
        for c in clashing {
            if let Some(carrier) = body.carriers.get(c as usize) {
                self.findings.report(format!("{item} carrier {}", carrier.name), carrier.origin.clone(), format!("carrier {} has both a drive and a commit", carrier.name));
            }
        }
    }

    /// The element of its carrier a commit writes.
    fn element_written(&self, statement: &Statement) -> ElementWritten {
        let Statement::Commit { target, .. } = statement else { return ElementWritten::Whole };
        match target.as_ref().and_then(|t| t.element) {
            None => ElementWritten::Whole,
            Some(index) => match self.reader.ir.expressions.get(index.index()).map(|d| &d.kind) {
                Some(Expression::Integer(n)) if *n >= 0 => ElementWritten::Constant(*n as u64),
                _ => ElementWritten::Dynamic,
            },
        }
    }

    /// ABI §7.1: no discrete function reads an input, so `time()` and `static()` are read by
    /// `analog` and by reactions, never by a drive, an event guard or an `at` argument.
    fn ambient_reads(&mut self, body: &BodyData) {
        let item = format!("body {}", body.name);
        let mut positions: Vec<(String, IrOrigin, ExpressionId)> = Vec::new();
        for drive in &body.drives {
            let name = body.carriers.get(drive.carrier as usize).map_or("<bad carrier>", |c| c.name.as_str());
            for e in [drive.value].into_iter().chain(drive.after) {
                positions.push((format!("{item} drive {name}"), drive.origin.clone(), e));
            }
        }
        for (k, event) in body.events.iter().enumerate() {
            let at = match event.source {
                EventSource::At(e) => Some(e),
                EventSource::Changed(_) | EventSource::Cross { .. } | EventSource::ParamChanged(_) | EventSource::Settle | EventSource::ElementChanged { .. } => None,
            };
            for e in event.guard.into_iter().chain(at) {
                positions.push((format!("{item} event {k}"), event.origin.clone(), e));
            }
        }
        for (position, origin, root) in positions {
            for e in self.reach_calls(&[root]) {
                if let Some(Expression::Environment(environment @ (ValueEnvironment::Time | ValueEnvironment::Static | ValueEnvironment::Frequency))) = self.reader.ir.expressions.get(e.index()).map(|d| &d.kind) {
                    let what = match environment {
                        ValueEnvironment::Time => "time()",
                        ValueEnvironment::Frequency => "freq()",
                        _ => "static()",
                    };
                    let at = self.reader.ir.expressions.get(e.index()).map_or_else(|| origin.clone(), |d| d.origin.clone());
                    self.findings.report(position.clone(), at, format!("reads {what}: a drive, an event guard and an `at` argument read no input (ABI §7.1)"));
                }
            }
        }
    }

    /// A param value of a placement reads only params of the parent: no node, carrier, local,
    /// environment, site, flow or previous value, directly or through a function it calls.
    pub(super) fn parent_reads(&mut self, item: &str, root: ExpressionId) {
        let direct = self.direct_reads(root);
        for e in self.reach_calls(&[root]) {
            let Some(data) = self.reader.ir.expressions.get(e.index()) else { continue };
            if let Some(what) = Self::beyond_params(&data.kind, direct.contains(&e)) {
                self.findings.report(item.to_string(), data.origin.clone(), format!("the value of a child param reads {what}: only the parent's params may be read"));
            }
        }
    }

    /// A live default of `body` reads only params before its own, directly or through a function it calls: the host
    /// recomputes it from the params of the instance alone (§8.1.16).
    pub(super) fn default_reads(&mut self, item: &str, body: &BodyData, default: &LiveDefault) {
        let direct = self.direct_reads(default.expression);
        for e in self.reach_calls(&[default.expression]) {
            let Some(data) = self.reader.ir.expressions.get(e.index()) else { continue };
            let what = match &data.kind {
                Expression::Param(read) if direct.contains(&e) && *read >= default.param => {
                    body.params.get(*read as usize).map(|param| format!("param {}, which is not declared before it", param.name))
                }
                kind => Self::beyond_params(kind, direct.contains(&e)).or_else(|| Self::of_a_solve(kind)).map(str::to_string),
            };
            if let Some(what) = what {
                self.findings.report(item.to_string(), data.origin.clone(), format!("a live default reads {what}: only the params before its own may be read"));
            }
        }
    }

    /// The expressions `root` holds, those of the functions it calls left out.
    fn direct_reads(&self, root: ExpressionId) -> BTreeSet<ExpressionId> {
        self.reach(&[], &[root]).0.into_iter().collect()
    }

    /// What `kind` reads that is no param; `direct` when it stands in the value itself, not in a function it calls.
    fn beyond_params(kind: &Expression, direct: bool) -> Option<&'static str> {
        match kind {
            Expression::Probe { .. } => Some("a probe"),
            Expression::Environment(_) => Some("an environment read"),
            Expression::Carrier(_) | Expression::Previous(_) => Some("a carrier"),
            Expression::Flow { .. } => Some("a branch flow"),
            Expression::Limit { .. } | Expression::Stimulus { .. } => Some("a `limit` or `ac_stim` site"),
            Expression::Local(_) | Expression::Block { .. } | Expression::Closure { .. } if direct => Some("a local, a block or a closure"),
            _ => None,
        }
    }

    /// What `kind` reads of a run: an element or the resolution of a carrier, a site of the `analog` block, a session
    /// parameter, the previous value of a param, an event.
    fn of_a_solve(kind: &Expression) -> Option<&'static str> {
        match kind {
            Expression::CarrierElement { .. } | Expression::ElementPrevious { .. } | Expression::ElementChanged { .. } | Expression::Others(_) | Expression::Resolve { .. } => Some("a carrier"),
            Expression::Derivative(_) | Expression::Delay(_) | Expression::Convolution(_) | Expression::LastAccepted(_) | Expression::Noise(_) => Some("a site of the `analog` block"),
            Expression::SessionParameter { .. } => Some("a session parameter"),
            Expression::ParamPrevious(_) => Some("the previous value of a param"),
            Expression::Fired(_) => Some("an event"),
            _ => None,
        }
    }

    // ---- what code reaches ---------------------------------------------------------------------

    /// The commits among `statements`, with the carrier each writes.
    fn commits(&self, statements: &[StatementId]) -> Vec<(StatementId, u32)> {
        statements
            .iter()
            .filter_map(|s| match self.reader.ir.statements.get(s.index()) {
                Some(Statement::Commit { carrier, .. }) => Some((*s, *carrier)),
                _ => None,
            })
            .collect()
    }

    /// The emits among `statements`.
    fn emits(&self, statements: &[StatementId]) -> Vec<StatementId> {
        statements.iter().copied().filter(|s| matches!(self.reader.ir.statements.get(s.index()), Some(Statement::Emit { .. }))).collect()
    }

    /// The expressions and statements reachable from `statements` and `expressions`, through operands and
    /// blocks, each once. Ids out of range are skipped (the reference check names them).
    fn reach(&self, statements: &[StatementId], expressions: &[ExpressionId]) -> (Vec<ExpressionId>, Vec<StatementId>) {
        let ir = self.reader.ir;
        let (mut seen_e, mut seen_s) = (HashSet::new(), HashSet::new());
        let (mut out_e, mut out_s) = (Vec::new(), Vec::new());
        let mut stack_e: Vec<ExpressionId> = expressions.to_vec();
        let mut stack_s: Vec<StatementId> = statements.to_vec();
        loop {
            if let Some(s) = stack_s.pop() {
                let Some(statement) = ir.statements.get(s.index()) else { continue };
                if !seen_s.insert(s) {
                    continue;
                }
                out_s.push(s);
                match statement {
                    Statement::Let { initial_value, .. } => stack_e.push(*initial_value),
                    Statement::Expression(e) => stack_e.push(*e),
                    Statement::Assign { value, .. } => stack_e.push(*value),
                    Statement::Contribute { addends, .. } => stack_e.extend(addends.iter().map(|a| a.value)),
                    Statement::Commit { value, after, target, .. } => stack_e.extend([*value].into_iter().chain(*after).chain(target.iter().flat_map(crate::model::CommitTarget::index_operands))),
                    Statement::BoundStep { value, when, .. } => stack_e.extend([*value].into_iter().chain(*when)),
                    Statement::Emit { fields, .. } | Statement::Trace { fields, .. } => stack_e.extend(fields.iter().filter_map(|f| match f {
                        EmitField::Value { value, .. } => Some(*value),
                        EmitField::Text { .. } => None,
                    })),
                }
                continue;
            }
            let Some(e) = stack_e.pop() else { break };
            let Some(data) = ir.expressions.get(e.index()) else { continue };
            if !seen_e.insert(e) {
                continue;
            }
            out_e.push(e);
            match &data.kind {
                Expression::Real(_) | Expression::Bool(_) | Expression::Unit | Expression::Local(_) | Expression::Param(_) | Expression::Probe { .. } | Expression::Environment(_) => {}
                Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) | Expression::Carrier(_) | Expression::Flow { .. } | Expression::Previous(_) | Expression::Fired(_) | Expression::Derivative(_) | Expression::Delay(_) | Expression::Convolution(_) | Expression::LastAccepted(_) | Expression::Noise(_) | Expression::ParamPrevious(_) | Expression::Others(_) | Expression::Resolve { .. } => {}
                Expression::Unary { expression, .. } | Expression::Cast { expression, .. } => stack_e.push(*expression),
                Expression::Binary { left: lhs, right: rhs, .. } => stack_e.extend([*lhs, *rhs]),
                Expression::Same { first: a, second: b } => stack_e.extend([*a, *b]),
                Expression::LevelCast { expression, .. } => stack_e.push(*expression),
                Expression::If { condition: cond, then, otherwise } => stack_e.extend([*cond, *then, *otherwise]),
                Expression::Block { statements, value } => {
                    stack_s.extend(statements);
                    stack_e.extend(value);
                }
                Expression::Call { arguments: args, .. } | Expression::Math { arguments: args, .. } => stack_e.extend(args),
                Expression::Method { receiver, arguments: args, .. } => stack_e.extend([*receiver].into_iter().chain(args.iter().copied())),
                Expression::Closure { body, .. } => stack_e.push(*body),
                Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } | Expression::Break(_) | Expression::Continue | Expression::Return(_) | Expression::FunctionRef(_) | Expression::CallValue { .. } | Expression::Dispatch { .. } | Expression::Tuple(_) | Expression::Array(_) | Expression::ArrayRepeat { .. } | Expression::StructOf { .. } | Expression::VariantOf { .. } | Expression::Field { .. } | Expression::Index { .. } | Expression::Length(_) | Expression::IsVariant { .. } | Expression::VariantField { .. } | Expression::Unwrap { .. } | Expression::Ddx { .. } | Expression::Panic { .. } | Expression::Default(_) | Expression::Table { .. } | Expression::TableSlope { .. } | Expression::TableDerivative { .. } | Expression::CarrierElement { .. } | Expression::ElementPrevious { .. } | Expression::ElementChanged { .. } => {
                    stack_s.extend(data.kind.statements());
                    stack_e.extend(data.kind.operands());
                }
                Expression::Limit { unlimited: x, limiter: f, seed, .. } => stack_e.extend([*x, *f].into_iter().chain(*seed)),
                Expression::Stimulus { magnitude: mag, phase, .. } => stack_e.extend([*mag].into_iter().chain(*phase)),
                Expression::SessionParameter { .. } => {}
            }
        }
        (out_e, out_s)
    }

    /// `reach`, followed into the body of every function an expression calls: what a value
    /// computed from `expressions` evaluates.
    fn reach_calls(&self, expressions: &[ExpressionId]) -> BTreeSet<ExpressionId> {
        let ir = self.reader.ir;
        let mut out = BTreeSet::new();
        let mut called = BTreeSet::new();
        let mut roots = expressions.to_vec();
        while !roots.is_empty() {
            let (found, _) = self.reach(&[], &roots);
            roots.clear();
            for e in found {
                if let Some(Expression::Call { function, .. } | Expression::FunctionRef(function)) = ir.expressions.get(e.index()).map(|d| &d.kind)
                    && called.insert(*function)
                    && let Some(f) = ir.functions.get(function.index())
                {
                    roots.push(f.body);
                }
                out.insert(e);
            }
        }
        out
    }
}
