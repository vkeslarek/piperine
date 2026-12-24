//! [`FlowWalk`]: one walk of the code of a body that finds what each value it writes follows ([`BodyFlow`]).
//!
//! It answers what `Body::dependencies` does not: a value *reads* a param of a condition as it reads one it is multiplied by,
//! and only the second has a derivative. A local holds the join of every value it was ever given, so an assignment never takes
//! a read away; a loop is walked until no local grows; a function is walked once per set of arguments, and
//! a closure over the arguments of all its calls (`callables`). What a `limit` gives is
//! held where it is read, so there it is one more unknown, and its input is a value of its own.

use std::collections::{HashMap, HashSet};

use piperine_ir::{Addend, Body, CommitTarget, ConvolutionSite, DelaySite, DispatchArm, EmitField, EventSource, Expression, ExpressionId, FunctionId, Ir, Operator, Statement, StatementId, Terminal, ValueEnvironment, ValueType};

use super::body::{BodyFlow, MovingRead, RoundedValue};
use super::callables::{Callable, CallableTable};
use super::flow::{CarriedKind, ReadFlow, SourceBits};
use super::kinds::{HeldFloats, TypeKinds};

/// The number of each read of a body: its params, its carriers, the time, by carrier the reads of it that are no pin of its own, the
/// nodes, then a flow and the output of any site as one.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct SourceTable {
    /// How many params the body has.
    params: usize,
    /// How many carriers it has.
    carriers: usize,
    /// How many nodes it has.
    nodes: usize,
}

impl SourceTable {
    /// The number of `read`.
    pub(super) fn index(self, read: MovingRead) -> usize {
        match read {
            MovingRead::Param(param) => param as usize,
            MovingRead::Carrier(carrier) => self.params + carrier as usize,
            MovingRead::Time => self.params + self.carriers,
        }
    }

    /// The number of the reads of the carrier `carrier` that are no pin of its own: an element of an array, what `others()` resolves to.
    /// No partial is against one.
    pub(super) fn element(self, carrier: u32) -> usize {
        self.params + self.carriers + 1 + carrier as usize
    }

    /// The number of the potential of the node `node`.
    pub(super) fn node(self, node: u32) -> usize {
        self.params + 2 * self.carriers + 1 + node as usize
    }

    /// The number of a flow and of the output of any site.
    pub(super) fn site(self) -> usize {
        self.node(self.nodes as u32)
    }

    /// The least number of a probe: every read from here on is a potential, a flow or the output of a site.
    fn probes(self) -> usize {
        self.node(0)
    }
}

/// The locals of one owner (a block, a function, the code of a site) and what leaves its code.
#[derive(Debug, Default)]
struct FlowScope {
    /// What each local follows so far.
    locals: Vec<ReadFlow>,
    /// The reads that decide whether the code being walked runs.
    conditions: SourceBits,
    /// The conditions under which a `break`, a `continue` or a `return` left the code so far.
    exits: SourceBits,
    /// What the `break`s of the loop being walked carry.
    broken: ReadFlow,
    /// What the `return`s of the function, the closure or the arm being walked carry.
    returned: ReadFlow,
}

impl FlowScope {
    /// A scope of `locals` locals, none given a value.
    fn new(locals: usize) -> FlowScope {
        FlowScope { locals: vec![ReadFlow::default(); locals], ..FlowScope::default() }
    }
}

/// A function and what each of its arguments follows.
type CallKey = (FunctionId, Vec<ReadFlow>);

/// The walk of one body.
pub(super) struct FlowWalk<'ir> {
    ir: &'ir Ir,
    /// The body walked.
    body: Body<'ir>,
    kinds: TypeKinds<'ir>,
    /// What was found so far.
    found: BodyFlow,
    /// The owner being walked.
    scope: FlowScope,
    /// Whether a local or an exit grew since the pass of the innermost loop began.
    grew: bool,
    /// What each call gives.
    returns: HashMap<CallKey, ReadFlow>,
    /// The calls being walked.
    open: HashSet<CallKey>,
    /// Whether the walk read the result of a call it is still inside of.
    recursed: bool,
    /// The function values met, in this walk of the body and in those before it.
    callables: CallableTable<'ir>,
    /// The reaction being walked, with its commits and records in the order of its statements.
    reaction: (u32, Vec<StatementId>),
}

impl<'ir> FlowWalk<'ir> {
    /// What each value `body` writes follows.
    pub(super) fn of(body: Body<'ir>) -> BodyFlow {
        let mut walk = FlowWalk::new(body, CallableTable::default());
        loop {
            walk.analog(body);
            walk.digital(body);
            if !walk.callables.again() {
                return walk.found;
            }
            walk = FlowWalk::new(body, walk.callables);
        }
    }

    /// What `expression`, over the params of `body`, follows: the value a placement gives a param of its child.
    pub(super) fn of_expression(body: Body<'ir>, expression: ExpressionId) -> ReadFlow {
        let mut walk = FlowWalk::new(body, CallableTable::default());
        loop {
            walk.scope = FlowScope::new(body.locals().len());
            let value = walk.value(expression);
            if !walk.callables.again() {
                return value;
            }
            walk = FlowWalk::new(body, walk.callables);
        }
    }

    /// A walk of `body` that has found nothing but the function values `callables`.
    fn new(body: Body<'ir>, callables: CallableTable<'ir>) -> FlowWalk<'ir> {
        let branches = body.branches().len();
        let none = |count: usize| vec![ReadFlow::default(); count];
        let found = BodyFlow {
            sources: SourceTable { params: body.params().len(), carriers: body.carriers().len(), nodes: body.nodes().len() },
            flows: none(branches),
            charges: none(branches),
            limits: none(body.limits().len()),
            crossings: none(body.events().len()),
            ..BodyFlow::default()
        };
        FlowWalk { ir: body.ir(), body, kinds: TypeKinds::of(body.ir()), found, scope: FlowScope::default(), grew: false, returns: HashMap::new(), open: HashSet::new(), recursed: false, callables, reaction: (0, Vec::new()) }
    }

    // ---- the roots ----------------------------------------------------------------------------

    /// The `analog` block, then the sites, whose inputs are read where the block ends.
    fn analog(&mut self, body: Body<'ir>) {
        self.scope = FlowScope::new(body.locals().len());
        self.statements(body.analog().unwrap_or(&[]));
        // an early exit is of the block's code, not of what is read after it
        self.scope.exits = SourceBits::default();
        self.found.derivatives = body.derivatives().iter().map(|site| self.site_value(site.state, 0)).collect();
        self.found.delays = body.delays().iter().map(|site| self.site_value(site.input, site.locals.len())).collect();
        self.found.delay_times = body.delays().iter().map(|site| self.delay_time(site)).collect();
        self.found.convolutions = (0u32..).zip(body.convolutions()).map(|(index, site)| self.convolution_input(index, site)).collect();
        self.found.last_accepted = body.last_accepted().iter().map(|site| self.site_value(site.input, 0)).collect();
        for source in body.noise_sources() {
            self.site_value(source.density, 0);
        }
        self.observed(body);
    }

    /// Notes the reads the operating-point variables a host asked for round: a run differences them. They are no value of the circuit, so
    /// what else reaches them is not kept.
    fn observed(&mut self, body: Body<'ir>) {
        let kept = (self.found.written.clone(), self.found.beside_a_probe.clone());
        self.statements(body.observation());
        for (index, observable) in (0u32..).zip(body.observables()).filter(|(_, observable)| observable.observed) {
            let value = self.value(observable.expression);
            self.note_rounded(RoundedValue::Observable(index), &value);
        }
        (self.found.written, self.found.beside_a_probe) = kept;
    }

    /// What the input `root` of a site follows, over the site's own table of `locals` when it has one: a value the body writes.
    fn site_value(&mut self, root: ExpressionId, locals: usize) -> ReadFlow {
        self.site_call(root, locals, &ReadFlow::default())
    }

    /// [`site_value`](Self::site_value) of a `root` that the solver calls with `argument` when it is a function value: the part of a kernel.
    fn site_call(&mut self, root: ExpressionId, locals: usize, argument: &ReadFlow) -> ReadFlow {
        if locals == 0 {
            return self.written_call(root, argument);
        }
        let block = std::mem::replace(&mut self.scope, FlowScope::new(locals));
        let value = self.written_call(root, argument);
        self.scope = block;
        value
    }

    /// What the delay of `site` follows: `min(td, max)`.
    fn delay_time(&mut self, site: &DelaySite) -> ReadFlow {
        let mut value = self.site_value(site.time, site.locals.len());
        if let Some(maximum) = site.maximum {
            value.join(&self.site_value(maximum, site.locals.len()));
        }
        value
    }

    /// What the input of `site`, the convolution `index`, follows. Its kernel is a value the body writes too, whose functions declare no partial (ABI
    /// §7.3, condition 4).
    fn convolution_input(&mut self, index: u32, site: &ConvolutionSite) -> ReadFlow {
        // the lag is from a past sample to the present time, so it moves when an event moves either
        let lag = ReadFlow::read(self.found.sources.index(MovingRead::Time));
        for (root, argument) in [(site.second_integral, lag), (site.steady, ReadFlow::default()), (site.response, ReadFlow::default())] {
            let kernel = self.site_call(root, site.locals.len(), &argument);
            self.note_rounded(RoundedValue::Kernel(index), &kernel);
        }
        self.site_value(site.input, site.locals.len())
    }

    /// The definitions, the events and the reactions, each in a scope of its own.
    fn digital(&mut self, body: Body<'ir>) {
        for (index, drive) in (0u32..).zip(body.drives()) {
            for (root, write) in [(Some(drive.value), RoundedValue::Drive(index)), (drive.after, RoundedValue::DriveAfter(index))] {
                let Some(root) = root else { continue };
                self.scope = FlowScope::new(body.drive_locals().len());
                self.differenced(root, write);
            }
        }
        for (index, event) in (0u32..).zip(body.events()) {
            self.scope = FlowScope::new(body.locals().len());
            match event.source {
                EventSource::Cross { expression, .. } => self.found.crossings[index as usize] = self.written(expression),
                EventSource::At(time) => self.differenced(time, RoundedValue::At(index)),
                EventSource::Changed(_) | EventSource::ParamChanged(_) | EventSource::Settle | EventSource::ElementChanged { .. } => {}
            }
            self.scope = FlowScope::new(body.locals().len());
            if let Some(guard) = event.guard {
                let chosen = self.value(guard).all();
                self.found.written.join(&ReadFlow::chosen_by(chosen));
            }
        }
        for (index, reaction) in (0u32..).zip(body.reactions()) {
            let counted = |id: &StatementId| matches!(self.ir.statement(*id), Statement::Commit { .. } | Statement::Emit { .. });
            self.reaction = (index, body.reaction_statements(index).into_iter().filter(counted).collect());
            self.scope = FlowScope::new(reaction.locals.len());
            self.statements(&reaction.statements);
        }
    }

    // ---- statements ---------------------------------------------------------------------------

    /// What `root` follows, as a value the body writes, under the conditions that hold where it stands.
    fn written(&mut self, root: ExpressionId) -> ReadFlow {
        self.written_call(root, &ReadFlow::default())
    }

    /// [`written`](Self::written) of a `root` that may be a function value, a part of the kernel of a convolution: the solver calls it with
    /// `argument`, a lag or a frequency.
    fn written_call(&mut self, root: ExpressionId, argument: &ReadFlow) -> ReadFlow {
        let mut value = self.value(root);
        if let ValueType::Fn(params, _) = self.ir.expression_type(root) {
            value = self.called(&value, self.ir.expression_type(root), &vec![argument.clone(); params.len()]);
        }
        value.selecting.join(&self.scope.conditions);
        self.found.written.join(&value);
        value
    }

    /// [`written`](Self::written) of a value of `write`, on the digital side: its derivative is the difference of the code that computes
    /// it, so a read it rounds is noted.
    fn differenced(&mut self, root: ExpressionId, write: RoundedValue) {
        let value = self.written(root);
        self.note_rounded(write, &value);
    }

    /// Notes the reads `value`, part of `write`, follows through a cast to a float of another width.
    fn note_rounded(&mut self, write: RoundedValue, value: &ReadFlow) {
        if value.rounded != SourceBits::default() {
            self.found.rounded.entry(write).or_default().join(&value.rounded);
        }
    }

    /// The commit or the record `statement` of the reaction being walked: what it writes, or its `delay`.
    fn commit(&self, statement: StatementId, delay: bool) -> RoundedValue {
        let (reaction, statements) = &self.reaction;
        let position = statements.iter().position(|known| *known == statement).unwrap_or(statements.len());
        RoundedValue::Commit { reaction: *reaction, statement: position as u32, delay }
    }

    /// Adds to what the body writes a choice `index` makes: an element, a field of an array.
    fn choose(&mut self, index: ExpressionId) {
        let chosen = self.value(index).all();
        self.found.written.join(&ReadFlow::chosen_by(chosen));
    }

    /// Gives `local` the value `value`, under the conditions that hold.
    fn bind(&mut self, local: u32, mut value: ReadFlow) {
        value.selecting.join(&self.scope.conditions);
        if let Some(held) = self.scope.locals.get_mut(local as usize) {
            self.grew |= held.join(&value);
        }
    }

    /// Walks `statements` in order.
    fn statements(&mut self, statements: &[StatementId]) {
        for statement in statements {
            self.statement(*statement);
        }
    }

    /// Walks one statement: a write of the body goes to what it writes, any other to a local.
    fn statement(&mut self, statement: StatementId) {
        match self.ir.statement(statement) {
            Statement::Let { local, initial_value } => {
                let value = self.value(*initial_value);
                self.bind(*local, value);
            }
            Statement::Assign { place, value, .. } => {
                let mut value = self.value(*value);
                for index in place.index_operands() {
                    value.selecting.join(&self.value(index).all());
                }
                self.bind(place.local, value);
            }
            Statement::Expression(expression) => {
                self.value(*expression);
            }
            Statement::Contribute { branch, addends, .. } => self.contribute(*branch, addends),
            Statement::Commit { value, after, target, .. } => {
                self.differenced(*value, self.commit(statement, false));
                if let Some(after) = after {
                    self.differenced(*after, self.commit(statement, true));
                }
                for index in target.iter().flat_map(CommitTarget::index_operands) {
                    self.choose(index);
                }
            }
            Statement::Emit { fields, .. } => self.record(Some(self.commit(statement, false)), fields),
            Statement::Trace { fields, .. } => self.record(None, fields),
            // the cap of a step is no value of the circuit
            Statement::BoundStep { .. } => {}
        }
    }

    /// The fields of a record, that of the reaction being walked when `write` names it. A field that is itself a float of another width
    /// has no derivative to be wrong.
    fn record(&mut self, write: Option<RoundedValue>, fields: &[EmitField]) {
        for field in fields {
            let EmitField::Value { value, .. } = field else { continue };
            let flow = self.written(*value);
            let is_real = self.kinds.floats(self.ir.expression_type(*value)).real;
            if let Some(write) = write.filter(|_| is_real) {
                self.note_rounded(write, &flow);
            }
        }
    }

    /// Adds each of `addends` to the sum of `branch` it belongs to.
    fn contribute(&mut self, branch: u32, addends: &[Addend]) {
        for addend in addends {
            let value = self.written(addend.value);
            let sums = match addend.operator {
                Operator::Direct => &mut self.found.flows,
                Operator::Ddt => &mut self.found.charges,
            };
            if let Some(sum) = sums.get_mut(branch as usize) {
                sum.join(&value);
            }
        }
    }

    // ---- expressions --------------------------------------------------------------------------

    /// What the value of `expression` follows.
    fn value(&mut self, expression: ExpressionId) -> ReadFlow {
        let ir = self.ir;
        let (form, value_type) = (ir.expression(expression), ir.expression_type(expression));
        let mut value = match form {
            Expression::FunctionRef(function) => ReadFlow::function_value(self.callables.number(Callable::Function(*function), value_type)),
            Expression::Closure { params, body } => self.closure(params, *body, value_type),
            _ => self.form(form),
        };
        let floats = self.kinds.floats(value_type);
        let kind = floats.kind();
        if !floats.callable {
            value.callables = SourceBits::default();
        }
        if let Expression::LevelCast { .. } = form {
            return value.levels_as(kind);
        }
        if kind == CarriedKind::Discrete {
            self.note_beside_a_probe(&value);
        }
        value.held_as(kind)
    }

    /// Records the reads that stand beside a probe in `value`, which becomes an integer or a logic value here: a comparison of a
    /// potential, a conversion of one.
    fn note_beside_a_probe(&mut self, value: &ReadFlow) {
        let mut beside = value.carried.clone();
        beside.join(&value.lost);
        if beside.holds_from(self.found.sources.probes()) {
            self.found.beside_a_probe.join(&beside);
        }
    }

    /// What every one of `expressions` follows, together.
    fn joined(&mut self, expressions: &[ExpressionId]) -> ReadFlow {
        let mut all = ReadFlow::default();
        for expression in expressions {
            let value = self.value(*expression);
            all.join(&value);
        }
        all
    }

    /// What the form `form` follows, before the type of its value says what of it is kept.
    fn form(&mut self, form: &'ir Expression) -> ReadFlow {
        match form {
            Expression::Local(local) => self.scope.locals.get(*local as usize).cloned().unwrap_or_default(),
            Expression::Param(param) => self.pin_read(MovingRead::Param(*param)),
            Expression::Carrier(carrier) => self.pin_read(MovingRead::Carrier(*carrier)),
            // the value before the last change is on the pin beside the value, and no table of tangents has it
            Expression::ParamPrevious(param) => self.previous_read(MovingRead::Param(*param)),
            Expression::Previous(carrier) => self.previous_read(MovingRead::Carrier(*carrier)),
            Expression::Environment(ValueEnvironment::Time) => ReadFlow::read(self.found.sources.index(MovingRead::Time)),
            Expression::Probe { plus, minus } => self.potential(*plus, *minus),
            Expression::Flow { .. } | Expression::Derivative(_) | Expression::Delay(_) | Expression::Convolution(_) | Expression::LastAccepted(_) => ReadFlow::read(self.found.sources.site()),
            Expression::Limit { site, unlimited, .. } => self.limit(*site, *unlimited),
            // the read of the site is its own input, which is 0 in a solve: the strength is written by a function of its own
            Expression::Stimulus { magnitude, phase, .. } => {
                for root in [Some(*magnitude), *phase].into_iter().flatten() {
                    self.written(root);
                }
                ReadFlow::default()
            }
            Expression::If { condition, then, otherwise } => self.choice(*condition, &[*then, *otherwise]),
            Expression::Index { expression, index } => {
                let value = self.value(*expression);
                self.chosen(value, *index)
            }
            Expression::CarrierElement { carrier, index } => {
                let element = self.element_read(*carrier);
                self.chosen(element, *index)
            }
            Expression::ElementPrevious { carrier, index } => {
                let element = self.element_read(*carrier);
                self.chosen(ReadFlow { lost: element.carried, ..ReadFlow::default() }, *index)
            }
            Expression::ElementChanged { index, .. } => {
                let chosen = self.value(*index).all();
                ReadFlow::chosen_by(chosen)
            }
            Expression::Others(carrier) => self.element_read(*carrier),
            Expression::Resolve { by_count, drives, .. } => self.resolved(by_count, drives),
            Expression::Block { statements, value } => {
                self.statements(statements);
                value.map_or_else(ReadFlow::default, |value| self.value(value))
            }
            Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } => self.repeated(form),
            Expression::Break(value) | Expression::Return(value) => self.leave(form, *value),
            Expression::Continue => self.leave(form, None),
            Expression::Call { function, arguments } => {
                let arguments = arguments.iter().map(|argument| self.value(*argument)).collect();
                self.call(*function, arguments)
            }
            Expression::CallValue { callee, arguments } => {
                let called = self.value(*callee);
                let arguments: Vec<ReadFlow> = arguments.iter().map(|argument| self.value(*argument)).collect();
                self.called(&called, self.ir.expression_type(*callee), &arguments)
            }
            Expression::Dispatch { value, arms } => self.dispatch(*value, arms),
            // the length of an array is of its type, and a `panic` gives no value
            Expression::Length(_) | Expression::Panic { .. } => ReadFlow::default(),
            _ => self.joined(&form.operands()),
        }
    }

    /// `value`, the element of an array the value of `index` chooses.
    fn chosen(&mut self, mut value: ReadFlow, index: ExpressionId) -> ReadFlow {
        value.selecting.join(&self.value(index).all());
        value
    }

    /// The read of a pin of the body: what of its value the pin holds as a float written by its author is lost there.
    fn pin_read(&mut self, read: MovingRead) -> ReadFlow {
        let index = self.found.sources.index(read);
        let mut value = ReadFlow::read(index);
        if self.pin_floats(read).encoded {
            value.lost.join(&SourceBits::one(index));
        }
        value
    }

    /// The potential between `plus` and `minus`: the reads of the nodes at its ends.
    fn potential(&self, plus: Terminal, minus: Terminal) -> ReadFlow {
        let mut value = ReadFlow::default();
        for terminal in [plus, minus] {
            if let Terminal::Node(node) = terminal {
                value.join(&ReadFlow::read(self.found.sources.node(node)));
            }
        }
        value
    }

    /// A read of `carrier` that is of no pin of its own; nothing when it holds no `f64`, for then it does not move.
    fn element_read(&mut self, carrier: u32) -> ReadFlow {
        let moves = self.pin_floats(MovingRead::Carrier(carrier)).real;
        if moves { ReadFlow::read(self.found.sources.element(carrier)) } else { ReadFlow::default() }
    }

    /// What the drives `drives` of a net resolve to: what any of `by_count`, the author's `resolve` for each count of drives, gives for
    /// an array that any of them may be in. Which one runs is told by how many drives there are, which is no real.
    fn resolved(&mut self, by_count: &[FunctionId], drives: &[u32]) -> ReadFlow {
        let mut driven = ReadFlow::default();
        for drive in drives {
            driven.join(&self.pin_read(MovingRead::Carrier(*drive)));
        }
        let mut value = ReadFlow::default();
        for function in by_count {
            value.join(&self.call(*function, vec![driven.clone()]));
        }
        value
    }

    /// The read of the value `read` had before its last change: it may move, and its tangent is not carried.
    fn previous_read(&mut self, read: MovingRead) -> ReadFlow {
        ReadFlow { lost: SourceBits::one(self.found.sources.index(read)), ..ReadFlow::default() }
    }

    /// The floats the pin of `read` holds.
    fn pin_floats(&mut self, read: MovingRead) -> HeldFloats {
        let value_type = match read {
            MovingRead::Param(param) => self.body.params().get(param as usize).map(|param| &param.value_type),
            MovingRead::Carrier(carrier) => self.body.carriers().get(carrier as usize).map(|carrier| &carrier.value_type),
            MovingRead::Time => None,
        };
        value_type.map_or_else(HeldFloats::default, |value_type| self.kinds.floats(value_type))
    }

    /// The read of `limit` site `site` of the input `unlimited`: the site holds its value, which is an unknown of the solve.
    fn limit(&mut self, site: u32, unlimited: ExpressionId) -> ReadFlow {
        let input = self.written(unlimited);
        if let Some(held) = self.found.limits.get_mut(site as usize) {
            held.join(&input);
        }
        ReadFlow::read(self.found.sources.site())
    }

    /// The value one of `arms` gives, chosen by `condition`: each is walked under it.
    fn choice(&mut self, condition: ExpressionId, arms: &[ExpressionId]) -> ReadFlow {
        let chosen = self.value(condition).all();
        let outside = self.scope.conditions.clone();
        self.scope.conditions.join(&chosen);
        let mut value = self.joined(arms);
        self.scope.conditions = outside;
        value.selecting.join(&chosen);
        value
    }

    /// The value the arm of the variant `value` holds gives, the locals of each arm bound to that value.
    fn dispatch(&mut self, value: ExpressionId, arms: &[DispatchArm]) -> ReadFlow {
        let held = self.value(value);
        let chosen = held.all();
        let outside = self.scope.conditions.clone();
        self.scope.conditions.join(&chosen);
        let mut result = ReadFlow::chosen_by(chosen);
        for arm in arms {
            for local in &arm.environment {
                self.bind(*local, held.clone());
            }
            let given = self.inner(arm.body);
            result.join(&given);
        }
        self.scope.conditions = outside;
        result
    }

    /// The value of `body`, code whose `return`s are its own: a closure, the arm of a dispatch.
    fn inner(&mut self, body: ExpressionId) -> ReadFlow {
        let outside = std::mem::take(&mut self.scope.returned);
        let mut value = self.value(body);
        value.join(&std::mem::replace(&mut self.scope.returned, outside));
        value
    }

    /// The closure over `params` with the body `body`, as a value: its body is walked here, where the locals it captures are, over what
    /// its calls give it.
    fn closure(&mut self, params: &[u32], body: ExpressionId, value_type: &'ir ValueType) -> ReadFlow {
        let number = self.callables.number(Callable::Closure(body), value_type);
        let (arguments, conditions) = self.callables.given(number);
        let outside = self.scope.conditions.clone();
        self.scope.conditions.join(&conditions);
        for (param, argument) in params.iter().zip(arguments) {
            self.bind(*param, argument);
        }
        let result = self.inner(body);
        self.scope.conditions = outside;
        self.callables.gives(number, &result);
        ReadFlow::function_value(number)
    }

    /// What a call of `callee`, a value of `value_type`, gives for `arguments`: what any function value it may be gives. What a callee no
    /// function value of the body is does with its arguments is not known, so their derivative is lost in it.
    fn called(&mut self, callee: &ReadFlow, value_type: &ValueType, arguments: &[ReadFlow]) -> ReadFlow {
        let mut result = ReadFlow::chosen_by(callee.all());
        let numbers = self.callables.called(callee, value_type);
        for number in &numbers {
            let given = match self.callables.callable(*number) {
                Callable::Function(function) => self.call(function, arguments.to_vec()),
                Callable::Closure(_) => self.callables.call(*number, arguments, &self.scope.conditions),
            };
            result.join(&given);
        }
        if numbers.is_empty() && self.callables.is_settled() {
            for argument in arguments {
                result.join(&argument.clone().held_as(CarriedKind::OtherFloat));
            }
        }
        result
    }

    // ---- control ------------------------------------------------------------------------------

    /// A `break`, a `continue` or a `return`, with the value it carries: what follows it runs only where it did not.
    fn leave(&mut self, form: &Expression, value: Option<ExpressionId>) -> ReadFlow {
        let mut carried = value.map_or_else(ReadFlow::default, |value| self.value(value));
        carried.selecting.join(&self.scope.conditions);
        match form {
            Expression::Return(_) => self.scope.returned.join(&carried),
            _ => self.scope.broken.join(&carried),
        };
        let conditions = self.scope.conditions.clone();
        self.grew |= self.scope.exits.join(&conditions);
        ReadFlow::default()
    }

    /// The loop `form`: its body is walked until no local grows, and its value is what its `break`s carry.
    fn repeated(&mut self, form: &'ir Expression) -> ReadFlow {
        let outside = (self.scope.conditions.clone(), std::mem::take(&mut self.scope.broken), self.grew);
        let mut grew = false;
        loop {
            self.grew = false;
            self.scope.conditions = outside.0.clone();
            self.pass(form);
            if !self.grew {
                break;
            }
            grew = true;
        }
        self.scope.conditions = outside.0;
        self.grew = outside.2 || grew;
        std::mem::replace(&mut self.scope.broken, outside.1)
    }

    /// One pass over the body of the loop `form`, under what decides how often it runs.
    fn pass(&mut self, form: &'ir Expression) {
        let exits = self.scope.exits.clone();
        self.scope.conditions.join(&exits);
        match form {
            Expression::While { condition, .. } => {
                let chosen = self.value(*condition).all();
                self.scope.conditions.join(&chosen);
            }
            Expression::ForRange { local, low, high, .. } => {
                let range = self.joined(&[*low, *high]);
                self.scope.conditions.join(&range.all());
                self.bind(*local, range);
            }
            _ => {}
        }
        self.statements(form.statements());
    }

    /// What `function` gives for `arguments`, walked once for them. A call of a function inside itself reads what is known of
    /// its result so far, and the outer call walks again until that holds still.
    fn call(&mut self, function: FunctionId, arguments: Vec<ReadFlow>) -> ReadFlow {
        let key = (function, arguments);
        if let Some(known) = self.returns.get(&key) {
            self.recursed |= self.open.contains(&key);
            return known.clone();
        }
        self.returns.insert(key.clone(), ReadFlow::default());
        self.open.insert(key.clone());
        let mut known = ReadFlow::default();
        loop {
            let result = self.function_value(&key);
            if result == known {
                break;
            }
            known = result;
            let recursed = std::mem::take(&mut self.recursed);
            // a result found from a smaller one of this function may be too small itself
            if recursed {
                let open = &self.open;
                self.returns.retain(|walked, _| open.contains(walked));
            }
            self.returns.insert(key.clone(), known.clone());
            if !recursed {
                break;
            }
        }
        self.open.remove(&key);
        self.recursed &= !self.open.is_empty();
        known
    }

    /// The value of the body of the function of `key` over its arguments, in a scope of its own.
    fn function_value(&mut self, (function, arguments): &CallKey) -> ReadFlow {
        let function = self.ir.function(*function);
        let mut callee = FlowScope::new(function.locals().len());
        for (local, argument) in callee.locals.iter_mut().zip(arguments) {
            local.clone_from(argument);
        }
        let caller = (std::mem::replace(&mut self.scope, callee), self.grew);
        let value = self.inner(function.body());
        (self.scope, self.grew) = caller;
        value
    }
}
