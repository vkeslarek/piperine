//! The references a module's items stand for (part I §3.1.5, §3.1.6, P2.8): the `let`s bound to one, the carriers such a
//! name may stand for, and the parameters that are references by their bounds or are bundles.

use std::collections::BTreeMap;
use std::rc::Rc;

use super::ModuleTyping;
use crate::pom::{BlockNode, BodyPatternKind, BodyStatementId, BodyStatementKind, BodyWalk, DeclarationId, DeclarationKind, Design, BodyExpressionId, BodyExpressionKind, LanguageItem, PathId, PomResolution, BodyTypeId, BodyTypeKind};
use crate::types::{Callee, CheckedType, GenericBound, Nominal};

/// What the parameters of a function stand for in one call of it: each the expression the call gave it, read where the call is
/// written.
#[derive(Default)]
pub(super) struct CallArguments {
    /// The argument of each parameter and the arguments of the call it is written in.
    given: BTreeMap<DeclarationId, (BodyExpressionId, Rc<CallArguments>)>,
}

impl ModuleTyping<'_, '_> {
    /// Records the `let` binding `binding`, written with the type `ty`, as a reference when `ty` is the type of one: it stands
    /// for what it was bound to, reads its value and is the target of the commits written through it.
    pub(in crate::types) fn note_reference_binding(&mut self, binding: DeclarationId, ty: &CheckedType) {
        if ty.is_carrier_element() || self.is_bundle_type(ty) {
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

    /// The places, each naming one carrier, one array of them or an array of them written in place, the reference bound to `binding`
    /// may stand for: the arms of the choice it was bound to. `None` when a part of it names no carrier that is known where it is written.
    pub(in crate::types) fn referenced_places(&mut self, binding: DeclarationId) -> Option<Vec<BodyExpressionId>> {
        let initializer = self.reference_initializer(binding)?;
        self.named_places(initializer)
    }

    /// Adds to `places` the carriers `expr`, written in the function called with `arguments`, may name. `false` when a part of
    /// `expr` names no carrier.
    pub(super) fn collect_places(&mut self, expr: BodyExpressionId, arguments: &Rc<CallArguments>, depth: usize, places: &mut Vec<BodyExpressionId>) -> bool {
        if depth > Design::DEEPEST_REFERENCE {
            return false;
        }
        match self.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Path(path) => {
                let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(path).segments.last().map(|segment| segment.resolution) else { return false };
                if let Some((argument, caller)) = arguments.given.get(&decl) {
                    return self.collect_places(*argument, caller, depth + 1, places);
                }
                if self.is_binding(decl) {
                    return match self.reference_initializer(decl) {
                        Some(initializer) => self.collect_places(initializer, arguments, depth + 1, places),
                        None => false,
                    };
                }
                self.collect_carrier(expr, places)
            }
            BodyExpressionKind::Index { .. } | BodyExpressionKind::Field { .. } => self.collect_carrier(expr, places),
            BodyExpressionKind::If { then, else_: Some(else_), .. } => self.collect_block(&then, arguments, depth, places) && self.collect_places(else_, arguments, depth + 1, places),
            BodyExpressionKind::Block(block) => self.collect_block(&block, arguments, depth, places),
            BodyExpressionKind::Call { callee, .. } => match self.state.design.expression_node(callee).kind {
                BodyExpressionKind::Path(path) => {
                    let named = self.state.design.path_node(path).segments.last().map(|segment| segment.resolution);
                    self.collect_returned(expr, named, arguments, depth, places)
                }
                _ => false,
            },
            BodyExpressionKind::MethodCall { .. } => match self.state.result.callee(expr) {
                Some(Callee::Method(function)) => self.collect_returned(expr, Some(PomResolution::Declaration(function)), arguments, depth, places),
                _ => false,
            },
            // an array of carriers written in place: a commit names one of its elements, or writes each
            BodyExpressionKind::Array(_) | BodyExpressionKind::ArrayRepeat { .. } if self.is_array_of_references(expr) => {
                places.push(expr);
                true
            }
            // the value a `return` leaves with is one of the places of the function it leaves (`collect_returned`)
            BodyExpressionKind::Return(_) => true,
            _ => {
                let sources = BodyWalk::new(self.state.design).value_sources(expr);
                if sources.is_empty() {
                    return self.state.result.value_type(expr) == Some(&CheckedType::Never);
                }
                sources.into_iter().all(|source| self.collect_places(source, arguments, depth + 1, places))
            }
        }
    }

    /// Whether the array `expr`, written in place, is one of discrete carriers and not of the values they read (§3.1.6).
    fn is_array_of_references(&self, expr: BodyExpressionId) -> bool {
        self.state.result.value_type(expr).is_some_and(|ty| ty.is_carrier_element() && matches!(ty.innermost(), CheckedType::Carrier { .. }))
    }

    /// The carriers `expr`, written where a reference is wanted, may name. `None` when a part of it names no carrier that is known where it
    /// is written.
    pub(in crate::types) fn named_places(&mut self, expr: BodyExpressionId) -> Option<Vec<BodyExpressionId>> {
        let mut places = Vec::new();
        self.collect_places(expr, &Rc::default(), 0, &mut places).then_some(places)
    }

    /// The value the `let` `binding` was written with: the one recorded where it was checked, or the one its statement writes, in a
    /// function not checked yet.
    pub(super) fn reference_initializer(&self, binding: DeclarationId) -> Option<BodyExpressionId> {
        let design = self.state.design;
        let body = design.declaration_data(binding).parent.and_then(|parent| match &design.declaration_data(parent).kind {
            DeclarationKind::Let(data) if matches!(design.pattern_node(data.pattern).kind, BodyPatternKind::Identifier { .. }) => Some(data.value),
            _ => None,
        });
        self.state.values.let_value(binding).or(body).or_else(|| {
            (0..design.statement_count() as u32).find_map(|index| match &design.statement_node(BodyStatementId(index)).kind {
                BodyStatementKind::Let { pattern, initial_value: Some(initial), .. } if matches!(&design.pattern_node(*pattern).kind, BodyPatternKind::Identifier { binding: named, sub: None, .. } if *named == binding) => Some(*initial),
                _ => None,
            })
        })
    }

    /// Adds `expr` to `places` when it names one carrier, one array of carriers or one bundle.
    fn collect_carrier(&mut self, expr: BodyExpressionId, places: &mut Vec<BodyExpressionId>) -> bool {
        let named = self.carrier_named(expr).is_some_and(|found| found.is_carrier_element() && matches!(found.innermost(), CheckedType::Carrier { .. })) || self.gives_a_bundle(expr);
        if named {
            places.push(expr);
        }
        named
    }

    /// The places the value of the block `block` may name: those of its final expression.
    fn collect_block(&mut self, block: &BlockNode, arguments: &Rc<CallArguments>, depth: usize, places: &mut Vec<BodyExpressionId>) -> bool {
        match block.statements.last().map(|statement| self.state.design.statement_node(*statement).kind.clone()) {
            Some(BodyStatementKind::Expression { expression, semi: false }) => self.collect_places(expression, arguments, depth + 1, places),
            // a block left by its last statement gives no value
            Some(BodyStatementKind::Expression { expression, semi: true }) => matches!(self.state.design.expression_node(expression).kind, BodyExpressionKind::Return(_)),
            _ => false,
        }
    }

    /// The places the call `call` of the function `named`, written in a function called with `arguments`, may give: those of the
    /// final expression of its body and of each `return` in it.
    fn collect_returned(&mut self, call: BodyExpressionId, named: Option<PomResolution>, arguments: &Rc<CallArguments>, depth: usize, places: &mut Vec<BodyExpressionId>) -> bool {
        let Some(PomResolution::Declaration(function)) = named else { return false };
        let data = self.state.design.declaration_data(function).clone();
        let DeclarationKind::Fn(written) = &data.kind else { return false };
        let Some(body) = written.body.clone() else { return false };
        let parameters = data.children.iter().copied().filter(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::FnParam(_)));
        let slots = self.call_slots(call);
        let given = parameters.zip(slots).filter_map(|(parameter, slot)| slot.map(|argument| (parameter, (argument, Rc::clone(arguments))))).collect();
        let inside = Rc::new(CallArguments { given });
        self.returned_values(&body).into_iter().all(|value| self.collect_places(value, &inside, depth + 1, places)) && self.collect_block(&body, &inside, depth, places)
    }

    /// The argument of each parameter of the function `call` calls, in order: the binding recorded where the call was checked, or
    /// the arguments as written.
    fn call_slots(&self, call: BodyExpressionId) -> Vec<Option<BodyExpressionId>> {
        if let Some(bound) = self.state.result.binding(call) {
            return bound.to_vec();
        }
        match &self.state.design.expression_node(call).kind {
            BodyExpressionKind::Call { arguments, .. } => arguments.iter().map(|argument| Some(argument.value)).collect(),
            BodyExpressionKind::MethodCall { receiver, arguments, .. } => std::iter::once(*receiver).chain(arguments.iter().map(|argument| argument.value)).map(Some).collect(),
            _ => Vec::new(),
        }
    }

    /// The value of each `return` of `body` that leaves the function: one inside a closure leaves the closure.
    pub(super) fn returned_values(&self, body: &BlockNode) -> Vec<BodyExpressionId> {
        let walk = BodyWalk::new(self.state.design);
        let (mut open, mut found) = (walk.block_expressions(body), Vec::new());
        while let Some(at) = open.pop() {
            let kind = &self.state.design.expression_node(at).kind;
            match kind {
                BodyExpressionKind::Closure { .. } => continue,
                BodyExpressionKind::Return(Some(value)) => found.push(*value),
                _ => {}
            }
            open.extend(walk.expression_children(kind));
        }
        found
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
        if depth > Design::DEEPEST_REFERENCE {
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
                let length = self.expressions().array_length(file, len)?;
                Some(CheckedType::Array(Box::new(element), length))
            }
            _ => {
                let outer = self.state.modules.replace_naming_bundle(true);
                let lowered = self.expressions().lower_type(ty);
                self.state.modules.replace_naming_bundle(outer);
                lowered
            }
        }
    }

    /// Whether `ty` is the type of a bundle handle: the `struct` of a bundle.
    pub(in crate::types) fn is_bundle_type(&self, ty: &CheckedType) -> bool {
        matches!(ty, CheckedType::Struct(nominal) if self.state.design.is_bundle_struct(nominal.declaration))
    }

    /// The bundle a name stands for, as a receiver or the base of a field: a bundle port or signal of the module, a handle `self`,
    /// a name bound to one, a nested bundle field of either, an element of an array of bundles, or what a call or a choice gives.
    /// `None` for any other expression.
    pub(in crate::types) fn bundle_named_type(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        match self.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Parenthesized(inner) => self.bundle_named_type(inner),
            BodyExpressionKind::Path(path) => {
                let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(path).segments.last().map(|segment| segment.resolution) else { return None };
                if self.state.design.is_bundle_owner(decl) || self.state.design.is_bundle_group(decl) {
                    return self.declared_bundle_type(decl);
                }
                self.type_module_let_read(decl);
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
            BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. } | BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::Loop { .. } | BodyExpressionKind::Block(_) => self.given_bundle_type(expr),
            _ => None,
        }
    }

    /// The bundle type a port, signal or group `decl` is declared with.
    pub(super) fn declared_bundle_type(&mut self, decl: DeclarationId) -> Option<CheckedType> {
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
        self.bundle_field(&nominal, &name.text)
    }

    /// The field `name` of the bundle `nominal`, and its type with the arguments of `nominal` substituted: the carrier or node the field
    /// declares, or a bundle type for a nested bundle. `None` when it has none, or after a diagnostic.
    pub(in crate::types) fn bundle_field(&mut self, nominal: &Nominal, name: &str) -> Option<(DeclarationId, CheckedType)> {
        let field = self.state.design.declaration_data(nominal.declaration).children.iter().copied().find(|child| self.state.design.declaration_data(*child).name.as_ref().is_some_and(|written| written.text == name))?;
        let DeclarationKind::Field(written) = self.state.design.declaration_data(field).kind.clone() else { return None };
        let substitution = self.generics().nominal_substitution(nominal);
        let ty = if self.state.design.bundle_struct_of_type(written.value_type).is_some() { self.bundle_type(written.value_type)? } else { self.carriers().port_type(written.value_type)? };
        Some((field, substitution.apply(&ty)))
    }

    /// The handle `self` a field chain `self.inner.x` starts at, when it starts at a bundle handle.
    pub(in crate::types) fn bundle_handle_root(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        match self.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Parenthesized(inner) => self.bundle_handle_root(inner),
            BodyExpressionKind::Field { expression: receiver, .. } | BodyExpressionKind::Index { expression: receiver, .. } => self.bundle_handle_root(receiver),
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
            BodyExpressionKind::Index { expression: base, .. } => format!("{}[..]", self.field_chain_text(*base)),
            BodyExpressionKind::Path(path) => self.state.design.path_node(*path).segments.last().map(|segment| segment.name.text.clone()).unwrap_or_default(),
            _ => String::new(),
        }
    }
}
