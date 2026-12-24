//! A read through a parameter is not content (P2.6): a probe or a carrier read whose handle is a parameter of the function or the
//! closure that makes it has the stage of that parameter, so it is `const` where a body is read for its content
//! (`InstanceEnvironments::captured`) and takes the stage of the argument at each call.
//!
//! Read for its content, a call that is given handles is one of two: every handle it is given is a parameter, and an intrinsic
//! that reads them (`ddt`, `a.changed()`) or a probe, `v(a)` of a probe function as `potential(a)` is (§14.1), is `const`, any
//! other function of the source being read for its content in turn; or
//! one of them is a node or a carrier the body captured, and the call reads what it reads in the run. A parameter of the function or
//! of the closure around the value judged is captured too: the value reads the handle its caller passed there.

use std::collections::BTreeSet;

use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyWalk, DeclarationId, DeclarationKind};
use crate::types::CheckedType;

use super::super::{Stage, StageContract};
use super::super::environments::EnvironmentId;
use super::{StageCause, Staged, StageInference};

/// What the handles an expression names are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HandleSource {
    /// Every one is a parameter of the body that reads it.
    Parameters,
    /// One is a node or a carrier the body captured.
    Captured,
}

impl StageInference<'_, '_> {
    /// How many names of handles bound to one another are followed (`let q = p;`), a cycle being cut there.
    const HANDLE_NAMES: usize = 32;

    /// What the call `expr` of `declaration`, its body read in `environment`, carries: read for its content, an intrinsic or a probe
    /// that reads parameters alone carries nothing, and a call given a captured handle reads what it does in the run. A call of a param
    /// (`f(a, b)` of a device that takes a law) reads the handles it is given: which function runs, the placement says.
    pub(super) fn call_of(&mut self, expr: BodyExpressionId, declaration: DeclarationId, environment: EnvironmentId) -> Staged {
        match self.handles_given(expr) {
            Some(HandleSource::Parameters) if self.reads_handles_alone(expr, declaration) => Staged::constant(),
            _ if self.is_module_param(declaration) => self.stage_of_handles(expr).map_or_else(Staged::constant, |stage| Staged::reading(stage, StageCause::Declared(declaration))),
            Some(HandleSource::Captured) => {
                let environment = self.table.environments.as_run(environment);
                self.contract_in(declaration, environment)
            }
            _ => self.contract_in(declaration, environment),
        }
    }

    /// Whether the call `expr` of `declaration` reads the handles it is given and nothing else: an intrinsic that writes its stage, a
    /// probe, or a param of a module. A probe is judged by what it is, not by the body of its function, which the check of a top does
    /// not type.
    fn reads_handles_alone(&self, expr: BodyExpressionId, declaration: DeclarationId) -> bool {
        StageContract::of(self.design, declaration).result().is_some() || self.design.call_is_probe(expr) || self.is_module_param(declaration)
    }

    /// Whether `declaration` is a param of a module.
    fn is_module_param(&self, declaration: DeclarationId) -> bool {
        matches!(self.design.declaration_data(declaration).kind, DeclarationKind::Param(_))
    }

    /// The stage of a read of the handles the call `expr` is given: `continuous` with a node among them, `discrete` with carriers
    /// alone, `None` with no handle.
    fn stage_of_handles(&self, expr: BodyExpressionId) -> Option<Stage> {
        let mut names = Vec::new();
        for operand in self.operands(expr).into_iter().filter(|operand| self.is_handle_operand(*operand)) {
            self.handles_named(operand, &mut names, 0);
        }
        names.into_iter().map(|name| if self.types.carrier(name).is_some_and(|ty| matches!(ty.innermost(), CheckedType::Carrier { .. })) { Stage::Discrete } else { Stage::Continuous }).max()
    }

    /// The values the call `expr` is given, its receiver first; none for an expression that is no call.
    fn operands(&self, expr: BodyExpressionId) -> Vec<BodyExpressionId> {
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Call { arguments, .. } => arguments.iter().map(|argument| argument.value).collect(),
            BodyExpressionKind::MethodCall { receiver, arguments, .. } => std::iter::once(*receiver).chain(arguments.iter().map(|argument| argument.value)).collect(),
            _ => Vec::new(),
        }
    }

    /// Whether `part` is the name of a function that the call of kind `kind` calls, in a body read for its content: what the call
    /// reads is decided by the handles it is given (`call_of`), never by what the function would read in the run.
    pub(super) fn names_what_the_call_reads(&self, kind: &BodyExpressionKind, part: BodyExpressionId) -> bool {
        matches!(kind, BodyExpressionKind::Call { callee, .. } if *callee == part)
            && self.table.environments.captured(self.current).is_some()
            && self.named(part).is_some_and(|name| matches!(self.design.declaration_data(name).kind, DeclarationKind::Fn(_)))
    }

    /// Whether `expr` is a call that is given a captured handle, met while a body is read for its content.
    pub(super) fn gives_a_captured_handle(&self, expr: BodyExpressionId) -> bool {
        self.handles_given(expr) == Some(HandleSource::Captured)
    }

    /// The stage of `expr` as a call of the body it stands in runs it.
    pub(super) fn staged_as_run(&mut self, expr: BodyExpressionId) -> Staged {
        let environment = self.table.environments.as_run(self.current);
        let outer = std::mem::replace(&mut self.current, environment);
        let staged = self.staged(expr);
        self.current = outer;
        staged
    }

    /// What the handles the call `expr` is given are, its receiver included; `None` where the body is not read for its content, and
    /// for an expression that is no call or is given no handle.
    fn handles_given(&self, expr: BodyExpressionId) -> Option<HandleSource> {
        let captured = self.table.environments.captured(self.current)?;
        let mut names = Vec::new();
        for operand in self.operands(expr).into_iter().filter(|operand| self.is_handle_operand(*operand)) {
            self.handles_named(operand, &mut names, 0);
        }
        if names.is_empty() {
            return None;
        }
        let is_parameter = |name: &DeclarationId| !captured.contains(name) && !self.is_declared_carrier(*name);
        Some(if names.iter().all(is_parameter) { HandleSource::Parameters } else { HandleSource::Captured })
    }

    /// The parameters that are handles the value `expr` names, itself or through the `let`s it reads, and that neither declares: those
    /// of the function or of the closure around it.
    pub(super) fn captured_parameters(&self, expr: BodyExpressionId) -> BTreeSet<DeclarationId> {
        let mut roots = vec![expr];
        let mut parameters = BTreeSet::new();
        let mut followed = BTreeSet::new();
        let mut at = 0;
        while let Some(root) = roots.get(at).copied() {
            at += 1;
            let mut inside = Vec::new();
            BodyWalk::new(self.design).descendants_depth_first(root, &mut inside);
            for name in inside.into_iter().filter_map(|part| self.named(part)) {
                match self.bindings.value_of(name) {
                    Some(value) if followed.insert(name) => roots.push(value),
                    Some(_) => {}
                    None if self.is_handle_name(name) && !self.is_declared_carrier(name) => {
                        parameters.insert(name);
                    }
                    None => {}
                }
            }
        }
        parameters.retain(|name| !roots.iter().any(|root| self.declares(*root, *name)));
        parameters
    }

    /// Whether the parameter `name` is declared inside the expression `root`: a parameter of a closure written there.
    fn declares(&self, root: BodyExpressionId, name: DeclarationId) -> bool {
        let (root, name) = (self.design.expression_node(root), self.design.declaration_data(name));
        self.design.declaration_data(root.owner).file == name.file && root.span.start <= name.span.start && name.span.end <= root.span.end
    }

    /// Whether `name` is a port or a signal: a node or a carrier of a module, no parameter.
    fn is_declared_carrier(&self, name: DeclarationId) -> bool {
        matches!(self.design.declaration_data(name).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_))
    }

    /// Whether the operand `expr` of a call is a handle: a node, an array of them, or the name of a carrier, whose own type is that of
    /// the value it reads.
    fn is_handle_operand(&self, expr: BodyExpressionId) -> bool {
        if self.types.value_type(expr).is_some_and(|ty| matches!(ty.innermost(), CheckedType::Node(_) | CheckedType::AnyNode | CheckedType::Carrier { .. })) {
            return true;
        }
        let mut at = expr;
        while let BodyExpressionKind::Parenthesized(inner) = self.design.expression_node(at).kind {
            at = inner;
        }
        self.named(at).is_some_and(|name| self.types.carrier(name).is_some() || self.types.handle(name))
    }

    /// Whether `name` stands for a node or a carrier: a port, a signal, or a parameter or a `let` the check recorded as a handle.
    fn is_handle_name(&self, name: DeclarationId) -> bool {
        self.is_declared_carrier(name) || self.types.handle(name) || self.types.local(name).is_some_and(|ty| matches!(ty.innermost(), CheckedType::Node(_) | CheckedType::AnyNode))
    }

    /// Adds to `found` the port, the signal or the parameter each handle in the operand `expr` stands for, a `let` of one followed
    /// to what it was bound to.
    fn handles_named(&self, expr: BodyExpressionId, found: &mut Vec<DeclarationId>, depth: usize) {
        let mut inside = Vec::new();
        BodyWalk::new(self.design).descendants_depth_first(expr, &mut inside);
        for part in inside {
            let Some(name) = self.named(part).filter(|name| self.is_handle_name(*name)) else { continue };
            match self.bindings.value_of(name).filter(|_| depth < Self::HANDLE_NAMES) {
                Some(value) => self.handles_named(value, found, depth + 1),
                None => found.push(name),
            }
        }
    }
}
