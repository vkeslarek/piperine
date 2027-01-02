//! Function values held by a param (§8.1.19, §8.4): a param `f: F` with `F: Fn(A) -> R` holds a closure or a function. Which one it is
//! is fixed at elaboration, so the value is interned beside the templates (`templates.rs`) and the param holds its number: it selects
//! the body variant, and each call of the param in that body runs the function it names (`value/callable_params.rs`).
//!
//! What a closure captured is of two kinds. A value known where the closure is bound is part of the function value. A value over the
//! placer's params that stay settable is the closure's environment: each is a param of the instance after its own and those of the instances above it,
//! given by the placement as an expression over the placer's params, so a host `set` of a captured param recomputes it as it does any
//! other param value (§8.1.23).

use std::collections::BTreeMap;

use piperine_ir::{BodyParam, ChildValue, Expression, ExpressionId as LoweredExpr, TypeConstant, ValueType};

use super::StructureLowering;
use super::multipliers::{Multiplier, MultiplierSource};
use crate::elaboration::constants::{Bindings, ConstTree};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, DeclarationId, DeclarationKind, PatternId};
use crate::types::Substitution;

/// What a call of a function value runs.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::elaboration) enum CallableBody {
    /// A closure: where it is written, the patterns of its parameters and its body.
    Closure {
        /// The closure expression.
        site: BodyExpressionId,
        /// The pattern of each parameter.
        parameters: Vec<PatternId>,
        /// The body.
        body: BodyExpressionId,
    },
    /// A function named as a value.
    Function {
        /// The function.
        function: DeclarationId,
        /// Where the name of a generic function is written: the check recorded its instance there. `None` for one that is not generic.
        site: Option<BodyExpressionId>,
    },
}

/// The name of one captured value of an environment: the name the closure reads, and the function values it is reached through when a
/// function value the closure captured is the one that reads it, outermost first.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::elaboration) struct EnvironmentKey {
    /// The names that hold the function values around it.
    holders: Vec<DeclarationId>,
    /// The name read.
    name: DeclarationId,
}

impl EnvironmentKey {
    /// The name `name` a closure reads itself.
    pub(in crate::elaboration) fn direct(name: DeclarationId) -> Self {
        EnvironmentKey { holders: Vec::new(), name }
    }

    /// This name, read by the function value `holder` holds.
    pub(in crate::elaboration) fn held_by(&self, holder: DeclarationId) -> Self {
        EnvironmentKey { holders: std::iter::once(holder).chain(self.holders.iter().copied()).collect(), name: self.name }
    }

    /// The outermost holder and this name as the function value it holds reads it; `None` for a name read directly.
    pub(in crate::elaboration) fn split(&self) -> Option<(DeclarationId, EnvironmentKey)> {
        let (holder, rest) = self.holders.split_first()?;
        Some((*holder, EnvironmentKey { holders: rest.to_vec(), name: self.name }))
    }
}

/// Where the placement that binds a function value reads one captured value.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::elaboration) enum EnvironmentSource {
    /// The name itself, read in the module that writes the closure.
    Written,
    /// The environment of the param the placer passes on (`f: f`): the value under this name there.
    Passed(EnvironmentKey),
}

/// One captured value that is not fixed at elaboration.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::elaboration) struct EnvironmentEntry {
    /// The name it is read under.
    pub(in crate::elaboration) key: EnvironmentKey,
    /// A read of the name, as the closure writes it.
    pub(in crate::elaboration) read: BodyExpressionId,
    /// The generic arguments the read stands under.
    pub(in crate::elaboration) substitution: Substitution,
    /// Where the placement reads it.
    pub(in crate::elaboration) source: EnvironmentSource,
}

/// A function value a param holds.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::elaboration) struct CallableValue {
    /// What a call of it runs.
    pub(in crate::elaboration) body: CallableBody,
    /// The generic arguments the body stands under.
    pub(in crate::elaboration) substitution: Substitution,
    /// The captured names whose value is known here, each with its value taken apart and a read of it.
    pub(in crate::elaboration) fixed: Vec<(DeclarationId, ConstTree, BodyExpressionId)>,
    /// The captured names that hold a function value, each with its number.
    pub(in crate::elaboration) callables: Vec<(DeclarationId, TypeConstant)>,
    /// The captured values over params that stay settable.
    pub(in crate::elaboration) environment: Vec<EnvironmentEntry>,
}

impl CallableValue {
    /// The function value that runs `body` under `substitution` and captured nothing yet.
    pub(in crate::elaboration) fn new(body: CallableBody, substitution: Substitution) -> Self {
        CallableValue { body, substitution, fixed: Vec::new(), callables: Vec::new(), environment: Vec::new() }
    }

    /// Captures under `name` the function value `held` of number `number`, with its environment.
    pub(in crate::elaboration) fn capture_callable(&mut self, name: DeclarationId, number: TypeConstant, held: &CallableValue) {
        self.callables.push((name, number));
        self.environment.extend(held.environment.iter().map(|entry| EnvironmentEntry { key: entry.key.held_by(name), ..entry.clone() }));
    }

    /// This value as the param `holder` that holds it passes it on: what it captured is read in the environment of `holder`.
    pub(in crate::elaboration) fn passed_on(&self, holder: DeclarationId) -> Self {
        let environment = self.environment.iter().map(|entry| EnvironmentEntry { source: EnvironmentSource::Passed(entry.key.held_by(holder)), ..entry.clone() }).collect();
        CallableValue { environment, ..self.clone() }
    }
}

/// What one captured value is in the code being lowered.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::elaboration) enum EnvironmentRead {
    /// The param of the body at this index, of this type.
    Param(u32, ValueType),
    /// A value lowered already: the read of a hoisted module's placer.
    Value(LoweredExpr),
}

/// The captured values the code being lowered may read, by name: those of every function value a param of the body holds, or those of
/// the closure whose body is being lowered.
#[derive(Debug, Clone, Default)]
pub(in crate::elaboration) struct ClosureEnvironment {
    /// What each name is.
    reads: BTreeMap<EnvironmentKey, EnvironmentRead>,
}

impl ClosureEnvironment {
    /// Gives the value under `key`.
    pub(in crate::elaboration) fn insert(&mut self, key: EnvironmentKey, read: EnvironmentRead) {
        self.reads.insert(key, read);
    }

    /// The value under `key`.
    pub(in crate::elaboration) fn get(&self, key: &EnvironmentKey) -> Option<&EnvironmentRead> {
        self.reads.get(key)
    }

    /// The environment of the function value `holder` holds.
    pub(in crate::elaboration) fn of_holder(&self, holder: DeclarationId) -> ClosureEnvironment {
        let reads = self.reads.iter().filter_map(|(key, read)| key.split().filter(|(outer, _)| *outer == holder).map(|(_, inner)| (inner, read.clone()))).collect();
        ClosureEnvironment { reads }
    }
}

impl StructureLowering<'_, '_, '_> {
    /// The captured values the function values bound in `keys` to the params of `module` add to an instance, in the order of its params
    /// and of each closure's captures: the last params of its body.
    fn environment_entries(&self, module: DeclarationId, keys: &Bindings) -> Vec<EnvironmentEntry> {
        let mut entries = Vec::new();
        for param in self.params_of(module) {
            let Some(callable) = keys.get(param).filter(|_| self.is_module_param(param)).and_then(|number| self.state.constants.callable(number)) else { continue };
            entries.extend(callable.environment.iter().map(|entry| EnvironmentEntry { key: entry.key.held_by(param), ..entry.clone() }));
        }
        entries
    }

    /// The index of the first param of an instance of `module` under the instances `multipliers` that is a captured value: its own
    /// params come first, then those it takes from `multipliers` (`multipliers.rs`).
    fn first_environment_param<'m>(&self, module: DeclarationId, multipliers: impl Iterator<Item = &'m Multiplier>) -> u32 {
        (self.params_of(module).len() + multipliers.map(|multiplier| self.handed_params(multiplier.module).len()).sum::<usize>()) as u32
    }

    /// The params of the body of `module` that hold what its function values captured, each named in the environment of `scope`.
    pub(super) fn lower_environment_params(&mut self, scope: &mut ElaboratorScope, module: DeclarationId) -> Vec<BodyParam> {
        let first = self.first_environment_param(module, self.inherited_multipliers().iter());
        let mut specs: Vec<BodyParam> = Vec::new();
        for (index, entry) in (first..).zip(self.environment_entries(module, &scope.values.keys)) {
            let Some(value_type) = self.environment_type(&entry) else { continue };
            let written = self.environment_name(&entry.key);
            // two names written alike in different scopes are two values
            let alike = specs.iter().filter(|spec| spec.name.split('$').next() == Some(written.as_str())).count();
            let name = if alike == 0 { written } else { format!("{written}${alike}") };
            scope.values.environment.insert(entry.key.clone(), EnvironmentRead::Param(index, value_type.clone()));
            specs.push(BodyParam { name, value_type, default: None, check: None, check_label: None, structure: Default::default(), source: piperine_ir::ParamProvenance::Captured, origin: self.state.locator.declaration(entry.key.name) });
        }
        specs
    }

    /// The IR type of the captured value `entry`; `None` after a diagnostic.
    fn environment_type(&mut self, entry: &EnvironmentEntry) -> Option<ValueType> {
        let outer = self.state.constants.set_substitution(entry.substitution.clone());
        let held = self.typed(entry.read);
        let value_type = held.as_ref().and_then(|ty| self.value_type(ty));
        self.state.constants.set_substitution(outer);
        if value_type.is_none() {
            let node = self.state.design.expression_node(entry.read);
            let (file, span) = (self.state.design.declaration_data(node.owner).file, node.span);
            self.refuse_type_with_no_value(file, span, held.as_ref());
        }
        value_type
    }

    /// The name of the param that holds the captured value `key`: the params and names it is reached through, then its own (`f.k`).
    fn environment_name(&self, key: &EnvironmentKey) -> String {
        let names: Vec<&str> = key.holders.iter().chain([&key.name]).map(|name| self.state.design.declaration_data(*name).name.as_ref().map_or("", |written| written.text.as_str())).collect();
        names.join(".")
    }

    /// What the placement `child` of `module` under the instances `multipliers`, its key params bound to `keys`, gives the captured values of the instance: a read of the
    /// placer's params is added to `given` as any other param value is; a value the placer's own instance captured comes back, as the
    /// param it gives, the placer's param and the read. `None` after a diagnostic.
    pub(super) fn lower_given_environment(&mut self, scope: &mut ElaboratorScope, (module, child): (DeclarationId, u32), multipliers: &[(Multiplier, MultiplierSource)], keys: &Bindings, given: &mut Vec<(u32, Option<TypeConstant>, BodyExpressionId)>) -> Option<Vec<(u32, u32, BodyExpressionId)>> {
        let mut passed = Vec::new();
        for (index, entry) in (self.first_environment_param(module, multipliers.iter().map(|(multiplier, _)| multiplier))..).zip(self.environment_entries(module, keys)) {
            match &entry.source {
                EnvironmentSource::Written => given.push(self.lower_given_value(scope, child, (index, entry.read), &Bindings::new().overlaid(&scope.values.unrolled))?),
                EnvironmentSource::Passed(key) => {
                    let Some(EnvironmentRead::Param(own, value_type)) = scope.values.environment.get(key).cloned() else {
                        self.internal_error("a function value passed on has no environment in the instance that passes it");
                        return None;
                    };
                    let origin = self.state.locator.declaration(entry.key.name);
                    let read = self.emit(Expression::Param(own), value_type, origin);
                    self.state.digital.structure.child_params.push((child, index, ChildValue::Expression(read)));
                    passed.push((index, own, entry.read));
                }
            }
        }
        Some(passed)
    }

    /// Adds every param that fixes which function the value `expr` of a callable param is: a condition that chooses one, an argument of
    /// a call that gives one. What a closure written there reads is its environment and fixes nothing (§8.1.19).
    pub(super) fn collect_callable_params(&self, expr: BodyExpressionId, found: &mut Vec<DeclarationId>, followed: &mut Vec<DeclarationId>) {
        let node = self.state.design.expression_node(expr);
        if matches!(node.kind, crate::pom::BodyExpressionKind::Closure { .. }) {
            return;
        }
        if let crate::pom::BodyExpressionKind::Path(path) = &node.kind
            && let Some(crate::pom::PomResolution::Declaration(named)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution)
        {
            match self.state.design.declaration_data(named).kind {
                DeclarationKind::Param(_) => found.push(named),
                DeclarationKind::Binding(_) if !followed.contains(&named) => {
                    followed.push(named);
                    if let Some(value) = self.body_let_value(named) {
                        self.collect_callable_params(value, found, followed);
                    }
                }
                _ => {}
            }
        }
        for child in crate::pom::BodyWalk::new(self.state.design).expression_children(&node.kind) {
            self.collect_callable_params(child, found, followed);
        }
    }
}
