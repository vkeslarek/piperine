//! References (part I §3.1.5, §3.1.6, P2.8): the one path of every name that stands for a carrier or a node, or for a bundle.
//!
//! A reference reads its value where the expected type is not its reference type, and stays a reference where the position names
//! one: a `let`, a parameter or a result written with a nature or bundle type, a parameter bounded by a trait implemented for a
//! nature and not for its value, a connection, the receiver of a carrier method or of a `self` of the nature, and the target of a
//! commit.
//!
//! A bundle (part II §7 rule 13): in `impl Diff { fn vd(self) -> f64 }` `self` is a read-only reference to the bundle the caller
//! names. Its type is the bundle's `struct` ([`CheckedType::Struct`], the one place a bundle is named as a type: it is no value),
//! and a field of it (`self.p`) is the carrier or node the field declares, read through the reference: read, probed and passed on,
//! never written (`E0133`, §3.1.5).

use std::collections::BTreeMap;

use crate::pom::{BlockNode, BodyStatementKind, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, LanguageItem, PathId, PomResolution, BodyTypeId, BodyTypeKind};

use super::ExpressionTyping;
use crate::types::module::ModuleTyping;
use crate::types::{CheckedType, GenericBound};

/// The deepest chain of references followed to the carriers it names (`let s = r;`, a function returning its argument).
const DEEPEST_REFERENCE: usize = 32;

impl ExpressionTyping<'_, '_> {
    /// Types `expr` as a reference of the carrier type `expected` when it names one: a port, a signal, a handle, an element of
    /// an array of carriers, a bound reference or a call that returns one. The expression then has the type a read of it gives,
    /// and whoever asked keeps the reference. `false` when `expr` names no reference, which the plain check then judges.
    pub(in crate::types) fn reference_stands(&mut self, expr: BodyExpressionId, expected: &CheckedType) -> bool {
        let CheckedType::Carrier { value, .. } = expected else { return false };
        let node = self.state.design.expression_node(expr).clone();
        let found = match &node.kind {
            BodyExpressionKind::Parenthesized(inner) => {
                if !self.reference_stands(*inner, expected) {
                    return false;
                }
                Some(expected.clone())
            }
            BodyExpressionKind::Path(_) | BodyExpressionKind::Field { .. } => self.modules().carrier_named(expr).filter(|found| found == expected),
            BodyExpressionKind::Index { .. } => {
                let found = self.modules().carrier_named(expr).filter(|found| found == expected);
                if found.is_some() {
                    self.infer(expr);
                }
                found
            }
            BodyExpressionKind::Call { .. } => {
                let read = self.infer(expr);
                match self.state.values.reference_calls.get(&expr) {
                    Some(found) if found == expected => Some(expected.clone()),
                    // the call is typed: a mismatch is reported here, as the plain check would
                    _ => {
                        let file = self.file_of_expression(expr);
                        self.report_found_mismatch(expr, file, node.span, read, expected, "E0180");
                        return true;
                    }
                }
            }
            _ => return false,
        };
        if found.is_none() {
            return false;
        }
        self.state.result.expressions[expr.index()] = Some((**value).clone());
        true
    }

    /// The type a call of a function that returns a reference has where it stands: the value a read of it gives. The reference
    /// type is kept for the positions that name one ([`ExpressionTyping::reference_stands`], [`ModuleTyping::carrier_named`]).
    pub(super) fn read_of_returned_reference(&mut self, expr: BodyExpressionId, returned: CheckedType) -> CheckedType {
        match &returned {
            CheckedType::Carrier { value, .. } => {
                let read = (**value).clone();
                self.state.values.reference_calls.insert(expr, returned);
                read
            }
            _ => returned,
        }
    }
}

impl ModuleTyping<'_, '_> {
    /// Records the `let` binding `binding`, written with the type `ty`, as a reference when `ty` is the type of one: it stands
    /// for what it was bound to, reads its value and is the target of the commits written through it.
    pub(in crate::types) fn note_reference_binding(&mut self, binding: DeclarationId, ty: &CheckedType) {
        if Self::is_handle_type(ty) {
            self.state.result.handles.insert(binding);
        }
    }

    /// The bound reference the name `expr` is, when it is one.
    pub(in crate::types) fn reference_binding_named(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        self.handle_named(expr).filter(|decl| self.is_binding(*decl))
    }

    /// Whether `decl` is a name a pattern binds (a `let`), no parameter of a function.
    pub(in crate::types) fn is_binding(&self, decl: DeclarationId) -> bool {
        matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Binding(_))
    }

    /// The places, each naming one carrier, the reference bound to `binding` may stand for: the arms of the choice it was bound
    /// to. `None` when a part of it names no carrier that is known where it is written.
    pub(in crate::types) fn referenced_places(&mut self, binding: DeclarationId) -> Option<Vec<BodyExpressionId>> {
        let initializer = self.state.values.let_value(binding)?;
        let mut places = Vec::new();
        self.collect_places(initializer, &mut BTreeMap::new(), 0, &mut places).then_some(places)
    }

    /// Adds to `places` the carriers `expr` may name, `arguments` giving each parameter of the functions followed the expression
    /// the call wrote for it. `false` when a part of `expr` names no carrier.
    fn collect_places(&mut self, expr: BodyExpressionId, arguments: &mut BTreeMap<DeclarationId, BodyExpressionId>, depth: usize, places: &mut Vec<BodyExpressionId>) -> bool {
        if depth > DEEPEST_REFERENCE {
            return false;
        }
        match self.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Parenthesized(inner) => self.collect_places(inner, arguments, depth + 1, places),
            BodyExpressionKind::Path(path) => {
                let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(path).segments.last().map(|segment| segment.resolution) else { return false };
                if let Some(argument) = arguments.get(&decl).copied() {
                    return self.collect_places(argument, arguments, depth + 1, places);
                }
                if self.state.result.handles.contains(&decl) && self.is_binding(decl) {
                    return match self.state.values.let_value(decl) {
                        Some(initializer) => self.collect_places(initializer, arguments, depth + 1, places),
                        None => false,
                    };
                }
                self.collect_carrier(expr, places)
            }
            BodyExpressionKind::Index { .. } | BodyExpressionKind::Field { .. } => self.collect_carrier(expr, places),
            BodyExpressionKind::If { then, else_: Some(else_), .. } => self.collect_block(&then, arguments, depth, places) && self.collect_places(else_, arguments, depth + 1, places),
            BodyExpressionKind::Match { arms, .. } => arms.iter().all(|arm| self.collect_places(arm.body, arguments, depth + 1, places)),
            BodyExpressionKind::Block(block) => self.collect_block(&block, arguments, depth, places),
            BodyExpressionKind::Call { callee, arguments: written, .. } => self.collect_returned(callee, &written.iter().map(|argument| argument.value).collect::<Vec<_>>(), arguments, depth, places),
            _ => false,
        }
    }

    /// Adds `expr` to `places` when it names one carrier.
    fn collect_carrier(&mut self, expr: BodyExpressionId, places: &mut Vec<BodyExpressionId>) -> bool {
        let named = matches!(self.carrier_named(expr), Some(CheckedType::Carrier { .. }));
        if named {
            places.push(expr);
        }
        named
    }

    /// The places the value of the block `block` may name: those of its final expression.
    fn collect_block(&mut self, block: &BlockNode, arguments: &mut BTreeMap<DeclarationId, BodyExpressionId>, depth: usize, places: &mut Vec<BodyExpressionId>) -> bool {
        match block.statements.last().map(|statement| self.state.design.statement_node(*statement).kind.clone()) {
            Some(BodyStatementKind::Expression { expression, semi: false }) => self.collect_places(expression, arguments, depth + 1, places),
            _ => false,
        }
    }

    /// The places a call of the function `callee` names with the arguments `written` may give: those of the final expression of
    /// its body, each parameter standing for its argument.
    fn collect_returned(&mut self, callee: BodyExpressionId, written: &[BodyExpressionId], arguments: &mut BTreeMap<DeclarationId, BodyExpressionId>, depth: usize, places: &mut Vec<BodyExpressionId>) -> bool {
        let BodyExpressionKind::Path(path) = self.state.design.expression_node(callee).kind else { return false };
        let Some(PomResolution::Declaration(function)) = self.state.design.path_node(path).segments.last().map(|segment| segment.resolution) else { return false };
        let data = self.state.design.declaration_data(function).clone();
        let DeclarationKind::Fn(written_fn) = &data.kind else { return false };
        let Some(body) = written_fn.body.clone() else { return false };
        let parameters: Vec<DeclarationId> = data.children.iter().copied().filter(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::FnParam(_))).collect();
        if parameters.len() != written.len() {
            return false;
        }
        arguments.extend(parameters.into_iter().zip(written.iter().copied()));
        self.collect_block(&body, arguments, depth, places)
    }

    /// Whether a parameter of type `ty` takes a reference and not the value it reads (§3.1.6): a parameter of a nature, or a type
    /// parameter bounded by a trait implemented for a nature and not for its value.
    pub(in crate::types) fn takes_reference(&mut self, ty: &CheckedType) -> bool {
        if self.is_nature_parameter(ty) {
            return true;
        }
        let CheckedType::Param(parameter) = ty else { return false };
        let bounds = self.generics().bounds_of(*parameter).to_vec();
        bounds.iter().any(|bound| matches!(bound, GenericBound::Trait { declaration, .. } if self.only_natures_implement(*declaration, 0)))
    }

    /// Whether the trait `declaration` is one of a nature's capabilities: `Nature`, `Changes`, `Shared`, `Conserved`, a trait with
    /// one of them as supertrait, or a trait every `impl` of which is written for a nature.
    fn only_natures_implement(&self, declaration: DeclarationId, depth: usize) -> bool {
        if depth > DEEPEST_REFERENCE {
            return false;
        }
        let items = self.state.design.language_items();
        let capability = |item| items.declaration(item).and_then(|function| self.state.design.declaration_data(function).parent);
        if items.declaration(LanguageItem::NatureBound) == Some(declaration)
            || [LanguageItem::ChangesChanged, LanguageItem::SharedOthers, LanguageItem::ConservedInflow].into_iter().any(|item| capability(item) == Some(declaration))
        {
            return true;
        }
        let DeclarationKind::Trait(written) = &self.state.design.declaration_data(declaration).kind else { return false };
        let reached = |path: PathId| match self.state.design.path_node(path).segments.last().map(|segment| segment.resolution) {
            Some(PomResolution::Declaration(found)) => Some(found),
            _ => None,
        };
        if written.supertraits.iter().filter_map(|path| reached(*path)).any(|supertrait| self.only_natures_implement(supertrait, depth + 1)) {
            return true;
        }
        let mut implemented = false;
        for index in 0..self.state.design.declaration_count() as u32 {
            let DeclarationKind::Impl(data) = &self.state.design.declaration_data(DeclarationId(index)).kind else { continue };
            if data.trait_.and_then(reached) != Some(declaration) {
                continue;
            }
            let BodyTypeKind::Path(path) = &self.state.design.type_node(data.self_value_type).kind else { return false };
            if !reached(*path).is_some_and(|subject| matches!(self.state.design.declaration_data(subject).kind, DeclarationKind::Nature(_))) {
                return false;
            }
            implemented = true;
        }
        implemented
    }

    /// The type of the bundle a type written as `Stream<u8>` or `flip Stream` names: its `struct`, with the arguments it is
    /// written with; of an array of bundles the array of it. `None` after a diagnostic.
    pub(in crate::types) fn bundle_type(&mut self, ty: BodyTypeId) -> Option<CheckedType> {
        let node = self.state.design.type_node(ty).clone();
        match node.kind {
            BodyTypeKind::Flip(inner) => self.bundle_type(inner),
            // an array of bundles (`[flip Stream<T>; N]`): the array of the element's bundle type, its length as any array's
            BodyTypeKind::Array { element: elem, len } => {
                let element = self.bundle_type(elem)?;
                let file = self.state.design.declaration_data(node.owner).file;
                let length = self.expressions().array_length(file, node.span, len)?;
                Some(CheckedType::Array(Box::new(element), length))
            }
            _ => {
                let outer = std::mem::replace(&mut self.state.modules.naming_bundle, true);
                let lowered = self.expressions().lower_type(ty);
                self.state.modules.naming_bundle = outer;
                lowered
            }
        }
    }

    /// Whether `ty` is the type of a bundle handle: the `struct` of a bundle.
    pub(in crate::types) fn is_bundle_type(&self, ty: &CheckedType) -> bool {
        matches!(ty, CheckedType::Struct(nominal) if matches!(&self.state.design.declaration_data(nominal.declaration).kind, DeclarationKind::Struct(data) if data.bundle == Some(true)))
    }

    /// The bundle a name stands for, as a receiver or the base of a field: a bundle port or signal of the module, a handle `self`,
    /// a nested bundle field of either, an element of an array of bundles. `None` for any other expression.
    pub(in crate::types) fn bundle_named_type(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        match self.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Parenthesized(inner) => self.bundle_named_type(inner),
            BodyExpressionKind::Path(path) => {
                let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(path).segments.last().map(|segment| segment.resolution) else { return None };
                if self.state.design.is_bundle_owner(decl) || self.state.design.is_bundle_group(decl) {
                    return self.declared_bundle_type(decl);
                }
                self.handle_type(decl).filter(|ty| self.is_bundle_type(ty))
            }
            // a nested group, or an element of an array of bundles (`lanes[k]`): the bundle type of the element
            BodyExpressionKind::Field { .. } | BodyExpressionKind::Index { .. } if let Some(place) = self.state.design.bundle_named(expr) => {
                self.element_indexes(&place);
                self.declared_bundle_type(place.declaration)?.element_at(place.elements.len())
            }
            BodyExpressionKind::Field { .. } if self.state.design.bundle_field(expr).is_some() => None,
            BodyExpressionKind::Field { .. } => match self.bundle_handle_field(expr) {
                Some((_, ty)) if self.is_bundle_type(&ty) => Some(ty),
                _ => None,
            },
            _ => None,
        }
    }

    /// The bundle type a port, signal or group `decl` is declared with.
    fn declared_bundle_type(&mut self, decl: DeclarationId) -> Option<CheckedType> {
        let ty = match &self.state.design.declaration_data(decl).kind {
            DeclarationKind::Port(port) => port.value_type,
            DeclarationKind::Signal(signal) => signal.value_type,
            _ => return None,
        };
        self.bundle_type(ty)
    }

    /// The field `expr` (`self.valid`, `self.inner.x`) of a bundle handle, and its type: the carrier or node the field
    /// declares with the arguments of the handle's type substituted, or a bundle type for a nested bundle. `None` when `expr`
    /// is no field of a bundle handle, or after a diagnostic.
    pub(in crate::types) fn bundle_handle_field(&mut self, expr: BodyExpressionId) -> Option<(DeclarationId, CheckedType)> {
        let BodyExpressionKind::Field { expression: receiver, name, .. } = self.state.design.expression_node(expr).kind.clone() else { return None };
        let Some(CheckedType::Struct(nominal)) = self.bundle_named_type(receiver).filter(|ty| self.is_bundle_type(ty)) else { return None };
        let field = self.state.design.declaration_data(nominal.declaration).children.iter().copied().find(|child| self.state.design.declaration_data(*child).name.as_ref().is_some_and(|n| n.text == name.text))?;
        let DeclarationKind::Field(written) = self.state.design.declaration_data(field).kind.clone() else { return None };
        let substitution = self.generics().nominal_substitution(&nominal);
        let ty = if self.state.design.bundle_struct_of_type(written.value_type).is_some() { self.bundle_type(written.value_type)? } else { self.carriers().port_type(written.value_type)? };
        Some((field, substitution.apply(&ty)))
    }

    /// The handle `self` a field chain `self.inner.x` starts at, when it starts at a bundle handle.
    pub(in crate::types) fn bundle_handle_root(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        match self.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Parenthesized(inner) => self.bundle_handle_root(inner),
            BodyExpressionKind::Field { expression: receiver, .. } => self.bundle_handle_root(receiver),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(path).segments.last().map(|segment| segment.resolution) {
                Some(PomResolution::Declaration(decl)) if self.handle_type(decl).is_some_and(|ty| self.is_bundle_type(&ty)) => Some(decl),
                _ => None,
            },
            _ => None,
        }
    }

    /// The text of the field chain `expr` (`self.inner.x`), for a diagnostic.
    pub(in crate::types) fn field_chain_text(&self, expr: BodyExpressionId) -> String {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.field_chain_text(*inner),
            BodyExpressionKind::Field { expression: receiver, name, .. } => format!("{}.{}", self.field_chain_text(*receiver), name.text),
            BodyExpressionKind::Path(path) => self.state.design.path_node(*path).segments.last().map(|segment| segment.name.text.clone()).unwrap_or_default(),
            _ => String::new(),
        }
    }
}
