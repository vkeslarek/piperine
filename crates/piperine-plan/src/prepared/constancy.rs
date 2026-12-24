//! [`Constancy`]: what of a body's `analog` code is constant between two changes of its params. The decision is by what the code
//! reads, followed through the `let`s it names and the functions it calls: a param, the temperature, the kind of the analysis and
//! a session parameter are constant; a potential, a flow, a carrier, a site, the time and the frequency are not. In a build with
//! gradients a param the build differentiates against is not either.
//!
//! A mutable local is constant as a whole or not at all: its `let` and every statement of the same list that writes it are. A loop
//! over a range whose code is constant gives constants, although each of its passes has a value of its variable.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{Body, Expression, ExpressionId, FunctionId, Ir, Statement, StatementId, ValueEnvironment};

use crate::plan::{BodyPlan, PlanSource};

/// What a piece of code reaches outside itself.
#[derive(Clone, Debug, Default)]
pub(super) struct CodeReach {
    /// Whether it holds a form whose value may change while the params stand, or an effect beyond its locals.
    varies: bool,
    /// Whether it holds a `break` or a `continue` of a loop around it.
    exits: bool,
    /// Whether it holds a `return` of the code around it.
    returns: bool,
    /// The locals it reads or writes that are bound outside it.
    pub(super) free: BTreeSet<u32>,
    /// The locals bound outside it that it writes.
    pub(super) written: BTreeSet<u32>,
    /// The local it binds, for a `let`.
    pub(super) binds: Option<u32>,
    /// The params, the session parameters and the `GLOBAL` pins it reads.
    pub(super) sources: BTreeSet<PlanSource>,
}

impl CodeReach {
    /// Adds what `part`, run as a part of this code, reaches.
    fn add(&mut self, part: &CodeReach) {
        self.varies |= part.varies;
        self.exits |= part.exits;
        self.returns |= part.returns;
        self.free.extend(&part.free);
        self.written.extend(&part.written);
        self.sources.extend(&part.sources);
    }

    /// Takes `locals`, bound by this code, out of what it reaches.
    fn close_over(&mut self, locals: impl IntoIterator<Item = u32>) {
        for local in locals {
            self.free.remove(&local);
            self.written.remove(&local);
        }
    }

    /// Every local the code reads, writes or binds.
    pub(super) fn touched(&self) -> Vec<u32> {
        self.free.iter().chain(&self.written).copied().chain(self.binds).collect()
    }

    /// Whether the code is constant when the locals `constant` are.
    fn holds(&self, constant: &BTreeSet<u32>) -> bool {
        self.holds_over(|local| constant.contains(&local))
    }

    /// Whether the code is constant when the locals `is_constant` tells are.
    fn holds_over(&self, is_constant: impl Fn(u32) -> bool) -> bool {
        !self.varies && !self.exits && !self.returns && self.touched().into_iter().all(is_constant)
    }
}

/// Where a local is bound, among the statements that run where they stand.
#[derive(Clone, Debug)]
struct Binding {
    /// Its `let`.
    statement: StatementId,
    /// The statements of the same list that write it, in source order.
    writers: Vec<StatementId>,
}

/// The constant locals, statements and expressions of one body.
#[derive(Debug)]
pub(super) struct Constancy<'ir> {
    ir: &'ir Ir,
    /// The params that are not constant: those a build with gradients differentiates against.
    moving: BTreeSet<u32>,
    /// The statements of the `analog` block, then those of the observation.
    block: Vec<StatementId>,
    /// The expressions evaluated outside the block: the inputs of the sites, then the observables.
    inputs: Vec<ExpressionId>,
    /// What each expression reaches.
    expressions: BTreeMap<ExpressionId, CodeReach>,
    /// What each statement reaches.
    statements: BTreeMap<StatementId, CodeReach>,
    /// Every `let` of each local, those inside a closure included.
    lets: BTreeMap<u32, BTreeSet<StatementId>>,
    /// The binding of each local bound where statements run where they stand.
    bindings: BTreeMap<u32, Binding>,
    /// The locals whose value is constant.
    constant: BTreeSet<u32>,
    /// The locals whose value constants give for each pass of a loop over a range: its variable, and what its body binds from it. None
    /// is a constant, as each pass has its own; the loop that gives them may be.
    of_a_pass: BTreeSet<u32>,
    /// The lists of statements that run where they stand (`lists_of`).
    lists: Vec<Vec<StatementId>>,
}

impl<'ir> Constancy<'ir> {
    /// What of `body` is constant while its params stand, the params `moving` aside.
    pub(super) fn of(body: Body<'ir>, moving: &BTreeSet<u32>) -> Constancy<'ir> {
        // the observation runs for the observables a host reads alone
        let observation: &[StatementId] = if BodyPlan::carried_observables(body).is_empty() { &[] } else { body.observation() };
        let block = body.analog().unwrap_or(&[]).iter().chain(observation).copied().collect();
        let mut constancy = Constancy {
            ir: body.ir(),
            moving: moving.clone(),
            block,
            inputs: Self::inputs_of(body),
            expressions: BTreeMap::new(),
            statements: BTreeMap::new(),
            lets: BTreeMap::new(),
            bindings: BTreeMap::new(),
            constant: BTreeSet::new(),
            of_a_pass: BTreeSet::new(),
            lists: Vec::new(),
        };
        for statement in constancy.block.clone() {
            constancy.reach_statement(statement);
        }
        for input in constancy.inputs.clone() {
            constancy.reach(input);
        }
        constancy.lists = constancy.lists_of();
        constancy.bind();
        constancy.settle();
        constancy
    }

    /// Takes `statements` for code that is not constant: the functions run them where they stand, so no value read of a local one of
    /// them binds or writes is constant either.
    pub(super) fn leave(&mut self, statements: &[StatementId]) {
        for statement in statements {
            let reach = &self.statements[statement];
            for local in reach.written.iter().copied().chain(reach.binds) {
                self.constant.remove(&local);
            }
        }
        self.shrink();
    }

    /// The expressions a function of the body evaluates outside the statements of its block. A site with locals of its own is left
    /// as it is: its expressions name another table.
    fn inputs_of(body: Body<'_>) -> Vec<ExpressionId> {
        let mut inputs: Vec<ExpressionId> = body.derivatives().iter().map(|site| site.state).collect();
        inputs.extend(body.delays().iter().filter(|site| site.locals.is_empty()).flat_map(|site| [site.input, site.time].into_iter().chain(site.maximum)));
        inputs.extend(body.convolutions().iter().filter(|site| site.locals.is_empty()).flat_map(|site| [site.input, site.second_integral, site.steady, site.response]));
        inputs.extend(body.last_accepted().iter().map(|site| site.input));
        inputs.extend(body.noise_sources().iter().map(|source| source.density));
        inputs.extend([body.limits(), body.stimuli()].into_iter().flatten().filter_map(|site| site.enabled));
        inputs.extend(BodyPlan::carried_observables(body).into_iter().map(|k| body.observables()[k as usize].expression));
        inputs
    }

    /// The statements of the block, then those of the observation.
    pub(super) fn block(&self) -> &[StatementId] {
        &self.block
    }

    /// The expressions evaluated where the block ends.
    pub(super) fn inputs(&self) -> &[ExpressionId] {
        &self.inputs
    }

    /// What `e` reaches.
    pub(super) fn expression(&self, e: ExpressionId) -> &CodeReach {
        &self.expressions[&e]
    }

    /// What `statement` reaches.
    pub(super) fn statement(&self, statement: StatementId) -> &CodeReach {
        &self.statements[&statement]
    }

    /// Whether `statement` is constant, with every local it binds or writes.
    pub(super) fn is_constant_statement(&self, statement: StatementId) -> bool {
        self.statement(statement).holds(&self.constant)
    }

    /// Whether `e` is a constant value: it reads constants alone and writes no local bound outside it.
    pub(super) fn is_constant_value(&self, e: ExpressionId) -> bool {
        let reach = self.expression(e);
        reach.written.is_empty() && reach.holds(&self.constant)
    }

    /// The statements that give the constant `local` its value: its `let`, then each that writes it. None for any other local.
    pub(super) fn definers(&self, local: u32) -> Vec<StatementId> {
        if !self.constant.contains(&local) {
            return Vec::new();
        }
        self.bindings.get(&local).map_or_else(Vec::new, |binding| std::iter::once(binding.statement).chain(binding.writers.iter().copied()).collect())
    }

    /// The statements that write the constant `local` after its `let`.
    pub(super) fn writers(&self, local: u32) -> &[StatementId] {
        self.bindings.get(&local).map_or(&[], |binding| &binding.writers)
    }

    /// Records what `statement` and everything under it reach.
    fn reach_statement(&mut self, statement: StatementId) {
        if self.statements.contains_key(&statement) {
            return;
        }
        let ir = self.ir;
        let kind = ir.statement(statement);
        let mut reach = CodeReach { varies: !matches!(kind, Statement::Let { .. } | Statement::Assign { .. } | Statement::Expression(_)), ..CodeReach::default() };
        for operand in kind.operands() {
            self.reach(operand);
            reach.add(&self.expressions[&operand]);
        }
        match kind {
            Statement::Let { local, .. } => {
                reach.binds = Some(*local);
                self.lets.entry(*local).or_default().insert(statement);
            }
            Statement::Assign { place, .. } => {
                reach.free.insert(place.local);
                reach.written.insert(place.local);
            }
            _ => {}
        }
        self.statements.insert(statement, reach);
    }

    /// Records what `e` and everything under it reach.
    fn reach(&mut self, e: ExpressionId) {
        if self.expressions.contains_key(&e) {
            return;
        }
        let ir = self.ir;
        let kind = ir.expression(e);
        let mut reach = self.own_reach(kind);
        for operand in kind.operands() {
            self.reach(operand);
            reach.add(&self.expressions[&operand]);
        }
        for statement in kind.statements() {
            self.reach_statement(*statement);
            reach.add(&self.statements[statement]);
        }
        reach.close_over(kind.statements().iter().filter_map(|statement| self.statements[statement].binds));
        match kind {
            Expression::Loop { .. } | Expression::While { .. } => reach.exits = false,
            Expression::ForRange { local, .. } => {
                reach.exits = false;
                reach.close_over([*local]);
            }
            Expression::Closure { params, .. } => {
                reach.close_over(params.iter().copied());
                (reach.exits, reach.returns) = (false, false);
                // a closure takes a copy of what it captures: a write of it is no write of the local
                reach.varies |= !reach.written.is_empty();
            }
            Expression::Dispatch { arms, .. } => reach.close_over(arms.iter().flat_map(|arm| arm.environment.iter().copied())),
            _ => {}
        }
        self.expressions.insert(e, reach);
    }

    /// What the form `kind` reaches by itself, its operands and statements aside. A form not named here is taken to vary.
    fn own_reach(&self, kind: &Expression) -> CodeReach {
        let mut reach = CodeReach::default();
        match kind {
            Expression::Local(local) => {
                reach.free.insert(*local);
            }
            Expression::Param(param) => {
                reach.sources.insert(PlanSource::Param(*param));
                reach.varies = self.moving.contains(param);
            }
            Expression::SessionParameter { parameter, .. } => {
                reach.sources.insert(PlanSource::SessionParameter(*parameter));
            }
            Expression::Environment(environment) => Self::read_environment(&mut reach, *environment),
            Expression::Call { function, .. } | Expression::FunctionRef(function) => {
                for environment in FunctionEnvironment::reads(self.ir, *function) {
                    Self::read_environment(&mut reach, environment);
                }
            }
            Expression::Break(_) | Expression::Continue => reach.exits = true,
            Expression::Return(_) => reach.returns = true,
            Expression::Real(_) | Expression::Bool(_) | Expression::Unit | Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) => {}
            Expression::Unary { .. } | Expression::Binary { .. } | Expression::Same { .. } | Expression::Cast { .. } | Expression::LevelCast { .. } | Expression::Math { .. } | Expression::Method { .. } => {}
            Expression::If { .. } | Expression::Block { .. } | Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } | Expression::Closure { .. } | Expression::CallValue { .. } => {}
            Expression::Tuple(_) | Expression::Array(_) | Expression::ArrayRepeat { .. } | Expression::StructOf { .. } | Expression::VariantOf { .. } | Expression::Field { .. } | Expression::Index { .. } | Expression::Length(_) => {}
            Expression::IsVariant { .. } | Expression::VariantField { .. } | Expression::Unwrap { .. } | Expression::Panic { .. } | Expression::Table { .. } | Expression::TableSlope { .. } | Expression::TableDerivative { .. } => {}
            _ => reach.varies = true,
        }
        reach
    }

    /// Adds a read of `environment` to `reach`: the temperature and the kind of the analysis stand while the params do.
    fn read_environment(reach: &mut CodeReach, environment: ValueEnvironment) {
        match environment {
            ValueEnvironment::Temperature => reach.sources.insert(PlanSource::Temperature),
            ValueEnvironment::TemperatureGiven => reach.sources.insert(PlanSource::TemperatureGiven),
            ValueEnvironment::Analysis(kind) => reach.sources.insert(PlanSource::Analysis(kind)),
            ValueEnvironment::Time | ValueEnvironment::Static | ValueEnvironment::Frequency | ValueEnvironment::Gmin | ValueEnvironment::SourceScale => {
                reach.varies = true;
                false
            }
        };
    }

    /// The lists of statements that run where they stand, the block first: none of a closure, nor of an arm of a dispatch, which is
    /// one.
    fn lists_of(&self) -> Vec<Vec<StatementId>> {
        let mut lists = vec![self.block.clone()];
        let mut open: Vec<ExpressionId> = self.block.iter().flat_map(|statement| self.ir.statement(*statement).operands()).chain(self.inputs.iter().copied()).collect();
        let mut seen = BTreeSet::new();
        while let Some(e) = open.pop() {
            if !seen.insert(e) {
                continue;
            }
            let kind = self.ir.expression(e);
            match kind {
                Expression::Closure { .. } => continue,
                Expression::Dispatch { value, .. } => open.push(*value),
                _ => open.extend(kind.operands()),
            }
            if !kind.statements().is_empty() {
                open.extend(kind.statements().iter().flat_map(|statement| self.ir.statement(*statement).operands()));
                lists.push(kind.statements().to_vec());
            }
        }
        lists
    }

    /// Records the binding of each local a statement of `lists` binds. A local bound by more than one `let` has none: which value a
    /// read of it takes is by where it stands.
    fn bind(&mut self) {
        for list in &self.lists {
            for (index, statement) in list.iter().enumerate() {
                let Some(local) = self.statements[statement].binds else { continue };
                if self.lets.get(&local).is_some_and(|lets| lets.len() > 1) {
                    continue;
                }
                let writers = list[index + 1..].iter().copied().filter(|later| self.statements[later].written.contains(&local)).collect();
                self.bindings.insert(local, Binding { statement: *statement, writers });
            }
        }
    }

    /// Finds the constant locals: every bound local at first, less each that code which is not constant binds or writes.
    fn settle(&mut self) {
        self.of_a_pass = self.locals_of_a_pass();
        self.constant = self.bindings.keys().copied().filter(|local| !self.of_a_pass.contains(local)).collect();
        // the value of a block writes after its statements: no statement of the list holds that write
        for e in self.expressions.keys() {
            if let Expression::Block { value: Some(value), .. } = self.ir.expression(*e) {
                for local in &self.expressions[value].written {
                    self.constant.remove(local);
                }
            }
        }
        // nor does one hold a write an input makes: it runs where its function evaluates the input
        for input in &self.inputs {
            for local in &self.expressions[input].written {
                self.constant.remove(local);
            }
        }
        self.shrink();
    }

    /// The variables of the loops over a range, and the locals bound in the body of one that a statement gives a value read from them.
    fn locals_of_a_pass(&self) -> BTreeSet<u32> {
        let mut found = BTreeSet::new();
        let mut inside = BTreeSet::new();
        for e in self.expressions.keys() {
            if let Expression::ForRange { local, body, .. } = self.ir.expression(*e) {
                found.insert(*local);
                self.bound_under(body, &mut inside);
            }
        }
        loop {
            let before = found.len();
            for reach in self.lists.iter().flatten().map(|statement| &self.statements[statement]) {
                if reach.free.iter().any(|local| found.contains(local)) {
                    found.extend(reach.written.iter().copied().chain(reach.binds).filter(|local| inside.contains(local)));
                }
            }
            if found.len() == before {
                return found;
            }
        }
    }

    /// Adds to `bound` the locals the statements of `list`, and those under them, bind.
    fn bound_under(&self, list: &[StatementId], bound: &mut BTreeSet<u32>) {
        let mut open = list.to_vec();
        let mut expressions = Vec::new();
        while let Some(statement) = open.pop() {
            bound.extend(self.statements[&statement].binds);
            expressions.extend(self.ir.statement(statement).operands());
            while let Some(e) = expressions.pop() {
                let kind = self.ir.expression(e);
                expressions.extend(kind.operands());
                open.extend(kind.statements());
            }
        }
    }

    /// Takes out each constant local that code which is not constant binds or writes, until none is taken out. The body of a loop
    /// reads what each pass gives; whether the loop around it is constant is by the loop itself, a statement of its own list.
    fn shrink(&mut self) {
        loop {
            let before = self.constant.len() + self.of_a_pass.len();
            for statement in self.lists.iter().flatten() {
                let reach = &self.statements[statement];
                if !reach.holds_over(|local| self.constant.contains(&local) || self.of_a_pass.contains(&local)) {
                    for local in reach.written.iter().copied().chain(reach.binds) {
                        self.constant.remove(&local);
                        self.of_a_pass.remove(&local);
                    }
                }
            }
            if self.constant.len() + self.of_a_pass.len() == before {
                return;
            }
        }
    }
}

/// What a function reads of the environment.
struct FunctionEnvironment;

impl FunctionEnvironment {
    /// The environment reads of `function`, its own and those of every function it calls or names.
    fn reads(ir: &Ir, function: FunctionId) -> BTreeSet<ValueEnvironment> {
        let (mut reads, mut seen, mut read) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        let mut functions = vec![function];
        while let Some(function) = functions.pop() {
            if !seen.insert(function) {
                continue;
            }
            let mut open = vec![ir.function(function).body()];
            while let Some(e) = open.pop() {
                if !read.insert(e) {
                    continue;
                }
                let kind = ir.expression(e);
                match kind {
                    Expression::Environment(environment) => {
                        reads.insert(*environment);
                    }
                    Expression::Call { function, .. } | Expression::FunctionRef(function) => functions.push(*function),
                    _ => {}
                }
                open.extend(kind.operands());
                open.extend(kind.statements().iter().flat_map(|statement| ir.statement(*statement).operands()));
            }
        }
        reads
    }
}
