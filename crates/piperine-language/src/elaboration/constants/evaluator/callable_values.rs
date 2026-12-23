//! Function values as values of a param (§8.1.19, §8.4): the closure or the function an expression folds to, interned as a
//! [`CallableValue`] of what it runs and what it captured, and the way back where a const context calls the param that holds one.
//!
//! What a closure captured is read where it was made. A name whose value folds there is part of the value; one over a param that no
//! binding fixes is left to the run, named in the environment the instance takes as params (`structure/callables.rs`).

use std::collections::BTreeMap;
use std::sync::Arc;

use piperine_ir::TypeConstant;

use super::control::{FnValue, MadeIn};
use super::{Bindings, ConstEval, ConstFault};
use crate::elaboration::structure::callables::{CallableBody, CallableValue, EnvironmentEntry, EnvironmentKey, EnvironmentSource};
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyWalk, DeclarationId, DeclarationKind, PomResolution};
use crate::refusal::forms::ValueForm;
use crate::types::{CheckedType, GenericSignature, Substitution};

impl ConstEval<'_, '_> {
    /// The function value of number `number`; `None` for a number that names none.
    pub(in crate::elaboration) fn callable(&self, number: TypeConstant) -> Option<&CallableValue> {
        self.templates.callable(number)
    }

    /// The number of the function value `expr` is, over `bindings`: a closure, a function's name, or any form that gives one.
    pub(in crate::elaboration) fn callable_value(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let value = self.fold(expr, bindings)?;
        self.callable_constant(expr, value)
    }

    /// The number of the function value `value`, what `expr` folded to: a function value of this evaluator is interned, and what a
    /// param that holds one gave is its number already.
    pub(super) fn callable_constant(&mut self, expr: BodyExpressionId, value: TypeConstant) -> Result<TypeConstant, ConstFault> {
        let callable = match self.held_function(value) {
            Some(FnValue::Named(function)) => CallableValue::new(CallableBody::Function { function, site: None }, Substitution::new()),
            Some(FnValue::Instance { function, site, written }) => CallableValue::new(CallableBody::Function { function, site: Some(site) }, (*written).clone()),
            Some(FnValue::Closure { site, params, body, captured, made }) => {
                let callable = CallableValue::new(CallableBody::Closure { site, parameters: params, body }, made.substitution.clone());
                self.with_captures(callable, (site, body), &captured, &made)?
            }
            None if self.callable(value).is_some() => return Ok(value),
            None => return Err(ConstFault::mistyped(expr, "a param that takes a function")),
        };
        Ok(self.templates.intern_callable(callable))
    }

    /// `callable`, the closure written at `site` with the body `body`, with every name its body reads from around it.
    fn with_captures(&mut self, mut callable: CallableValue, (site, body): (BodyExpressionId, BodyExpressionId), captured: &BTreeMap<DeclarationId, TypeConstant>, made: &MadeIn) -> Result<CallableValue, ConstFault> {
        for (name, read) in self.names_around(site, body) {
            let value = match captured.get(&name) {
                Some(held) => Ok(*held),
                None => self.value_where_made(read, made),
            };
            match value {
                Ok(value) if self.is_callable_param(name) || self.held_function(value).is_some() => {
                    let number = self.callable_constant(read, value)?;
                    if let Some(held) = self.callable(number).cloned() {
                        callable.capture_callable(name, number, &held);
                    }
                }
                // a function value or a text in a part has no constant the body could read (`ConstEval::tree`)
                Ok(value) if self.holds_function(value) => return Err(ConstFault::without_row(read, "this form in a const expression")),
                Ok(value) if self.holds_text(value) => return Err(ConstFault::refused(read, ValueForm::TextValueWithNoConstant)),
                Ok(value) => callable.fixed.push((name, self.export(value), read)),
                Err(ConstFault::UnboundParam { param, .. }) if !self.is_callable_param(param) => {
                    callable.environment.push(EnvironmentEntry { key: EnvironmentKey::direct(name), read, substitution: made.substitution.clone(), source: EnvironmentSource::Written });
                }
                Err(fault) => return Err(fault),
            }
        }
        Ok(callable)
    }

    /// The value of `read`, a name a closure reads from around it, where the closure was made.
    fn value_where_made(&mut self, read: BodyExpressionId, made: &MadeIn) -> Result<TypeConstant, ConstFault> {
        let caller = self.set_substitution(made.substitution.clone());
        let locals = std::mem::take(&mut self.locals);
        let value = self.fold(read, &made.bindings);
        self.locals = locals;
        self.set_substitution(caller);
        value
    }

    /// The names the body `body` of the closure at `site` reads and does not declare, each with its first read, in the order read.
    fn names_around(&self, site: BodyExpressionId, body: BodyExpressionId) -> Vec<(DeclarationId, BodyExpressionId)> {
        let mut inside = Vec::new();
        BodyWalk::new(self.design).descendants_depth_first(body, &mut inside);
        let around = self.design.expression_node(site);
        let file = self.design.declaration_data(around.owner).file;
        let mut names: Vec<(DeclarationId, BodyExpressionId)> = Vec::new();
        for expr in inside {
            let BodyExpressionKind::Path(path) = &self.design.expression_node(expr).kind else { continue };
            let Some(PomResolution::Declaration(name)) = self.design.path_node(*path).segments.last().map(|segment| segment.resolution) else { continue };
            let declared = self.design.declaration_data(name);
            let read = matches!(declared.kind, DeclarationKind::Param(_) | DeclarationKind::Port(_) | DeclarationKind::Signal(_) | DeclarationKind::Binding(_) | DeclarationKind::FnParam(_));
            let own = declared.file == file && around.span.start <= declared.span.start && declared.span.end <= around.span.end;
            if read && !own && !names.iter().any(|(known, _)| *known == name) {
                names.push((name, expr));
            }
        }
        names
    }

    /// Whether `param` is a param of a type parameter bounded by `Fn(..)`, which holds the number of a function value or of a template, or
    /// of a function type, which holds the number of a function value.
    fn is_callable_param(&self, param: DeclarationId) -> bool {
        let DeclarationKind::Param(declared) = &self.design.declaration_data(param).kind else { return false };
        let bounded = matches!(self.design.type_resolution(declared.value_type), PomResolution::Declaration(parameter) if GenericSignature::is_callable(self.design, parameter));
        bounded || matches!(self.types.written(declared.value_type), Some(CheckedType::Fn(..)))
    }

    /// `value`, what the param `param` is bound to, as a read of it gives it: a function value passed on names the environment of
    /// `param` for what it captured.
    pub(super) fn passed_callable(&mut self, param: DeclarationId, value: TypeConstant) -> TypeConstant {
        if !self.is_callable_param(param) {
            return value;
        }
        match self.callable(value).filter(|callable| !callable.environment.is_empty()).map(|callable| callable.passed_on(param)) {
            Some(passed) => self.templates.intern_callable(passed),
            None => value,
        }
    }

    /// Refuses `value`, what the block of a template gives `param`, when it is a function value over a param nothing fixes: a template
    /// is a value of the elaboration, so what a closure in it captured is fixed with it (§8.4.6).
    pub(in crate::elaboration) fn known_callable(&self, param: DeclarationId, value: TypeConstant) -> Result<(), ConstFault> {
        match self.callable(value).filter(|_| self.is_callable_param(param)).and_then(|callable| callable.environment.first()) {
            Some(entry) => Err(ConstFault::UnboundParam { expression: entry.read, param }),
            None => Ok(()),
        }
    }

    /// The function a call of a param that holds the function value `number` runs in a const context, what it captured bound as it was
    /// where it was made. A value left to the run is unbound, so a read of it is the fault of any param no binding fixes.
    pub(super) fn function_of_callable(&mut self, number: TypeConstant) -> Option<FnValue> {
        let callable = self.callable(number)?.clone();
        let (site, params, body) = match callable.body {
            CallableBody::Function { function, site: None } => return Some(FnValue::Named(function)),
            CallableBody::Function { function, site: Some(site) } => return Some(FnValue::Instance { function, site, written: Arc::new(callable.substitution) }),
            CallableBody::Closure { site, parameters, body } => (site, parameters, body),
        };
        let mut captured = BTreeMap::new();
        let mut bindings = Bindings::new();
        for (name, tree, _) in &callable.fixed {
            let value = self.adopt(tree);
            // a local is read among the locals of the closure, a param or a value input among the bindings (`names.rs`)
            match self.design.declaration_data(*name).kind {
                DeclarationKind::Binding(_) | DeclarationKind::FnParam(_) => {
                    captured.insert(*name, value);
                }
                _ => bindings.bind_composite(*name, value, tree.clone()),
            }
        }
        for (name, held) in &callable.callables {
            if self.is_callable_param(*name) {
                bindings.bind(*name, *held);
            } else if let Some(function) = self.function_of_callable(*held) {
                let value = self.function_constant(function);
                captured.insert(*name, value);
            }
        }
        Some(FnValue::Closure { site, params, body, captured, made: Arc::new(MadeIn { substitution: callable.substitution, bindings }) })
    }
}
