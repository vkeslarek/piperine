//! Handles (part I §3.1.5): a function parameter of a nature type, and `self` of an
//! `impl` on a nature, stands for the carrier the caller passes. A handle is read (a discrete one gives its
//! value), probed (`v(a)`, `temp(self)`), passed on to another function and has carrier methods called on it
//! (`a.prev()`); it is never handed back as a value (`E0112`, §3 rule 7) or stored (`E0133`, `handles` rules below). A closure may capture one (§1.5.14), and does not
//! carry it out of the call.
//!
//! The type of a handle is the type of the carrier: `CheckedType::Node` for a continuous nature, `CheckedType::Carrier` for a
//! discrete one. [`Types::handle`](crate::types::Types::handle) says which parameters are handles.

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::evaluation::StructureUse;
use crate::msl::Span;
use crate::pom::{DeclarationId, DeclarationKind, FnData, BodyExpressionId, BodyExpressionKind, BodyPatternKind, BodyStatementId, Design, PatternId, PomResolution, BodyStatementKind};

use super::ModuleTyping;
use crate::types::check::TypeCheckContext;
use crate::types::GenericBound;
use crate::types::{Callee, CheckedType, Length};

/// The expressions and statements of each declaration, in the order of the design's arenas, found by one walk of them: the
/// uses of a function's handles are read from its own, not from every node of the design.
#[derive(Debug, Default)]
pub(in crate::types) struct OwnedNodes {
    expressions: BTreeMap<DeclarationId, Vec<BodyExpressionId>>,
    statements: BTreeMap<DeclarationId, Vec<BodyStatementId>>,
}

impl OwnedNodes {
    /// The nodes of `design` by owner.
    fn of(design: &Design) -> Self {
        let mut owned = OwnedNodes::default();
        for expression in (0..design.expression_count() as u32).map(BodyExpressionId) {
            owned.expressions.entry(design.expression_node(expression).owner).or_default().push(expression);
        }
        for statement in (0..design.statement_count() as u32).map(BodyStatementId) {
            owned.statements.entry(design.statement_node(statement).owner).or_default().push(statement);
        }
        owned
    }

    /// The expressions `owner` holds.
    fn expressions(&self, owner: DeclarationId) -> &[BodyExpressionId] {
        self.expressions.get(&owner).map_or(&[], Vec::as_slice)
    }

    /// The statements `owner` holds.
    fn statements(&self, owner: DeclarationId) -> &[BodyStatementId] {
        self.statements.get(&owner).map_or(&[], Vec::as_slice)
    }
}

impl ModuleTyping<'_, '_> {
    /// What a read of a handle of type `ty` is: the value of a discrete carrier, the values of an array of them, the node itself.
    pub(in crate::types) fn handle_read_type(ty: &CheckedType) -> CheckedType {
        ty.read_value()
    }

    /// Whether a parameter of type `ty` is a handle: the type is a node or a carrier of a nature.
    pub(in crate::types) fn is_handle_type(ty: &CheckedType) -> bool {
        matches!(ty, CheckedType::Node(_) | CheckedType::Carrier { .. })
    }

    /// Whether `ty` is a type parameter bound by `Nature`: what a function generic over a nature takes (`fn f<N: Nature>(a: N)`).
    pub(in crate::types) fn is_nature_parameter(&mut self, ty: &CheckedType) -> bool {
        matches!(ty, CheckedType::Param(param) if self.generics().bounds_of(*param).contains(&GenericBound::Nature))
    }

    /// Records the parameter `param` of type `ty` as a handle when `ty` is one: a node or a carrier of a nature, a type
    /// parameter bound by `Nature`, or an array of them, which is hardware as each of its elements is (§3 rule 7, §5.1.3).
    pub(in crate::types) fn note_handle(&mut self, param: DeclarationId, ty: &CheckedType) {
        if ty.is_carrier_element() || self.takes_reference(ty.innermost()) || self.is_bundle_type(ty) {
            self.state.result.handles.insert(param);
        }
    }

    /// The type of the argument `expr` for a parameter generic over a nature, or for an array of carriers: the carrier or the
    /// array it names (a discrete one is the carrier, not the value it reads, so the call's nature is inferred from it), else the
    /// type it reads as.
    pub(in crate::types) fn infer_carrier(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        let read = self.expressions().infer(expr)?;
        match self.reference_given(expr) {
            Some(carrier) if matches!(carrier.innermost(), CheckedType::Carrier { .. }) => {
                self.state.result.expressions[expr.index()] = Some(Self::handle_read_type(&carrier));
                Some(carrier)
            }
            _ => Some(read),
        }
    }

    /// The type of `expr`, an array written in place of references of one type (`[b, c]`, `[b; 2]`). `None` for any other expression.
    pub(in crate::types) fn written_references(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        let written = self.state.design.inside_parentheses(expr);
        if !matches!(self.state.design.expression_node(written).kind, BodyExpressionKind::Array(_) | BodyExpressionKind::ArrayRepeat { .. }) {
            return None;
        }
        self.expressions().infer(written)?;
        self.reference_given(written)
    }

    /// The type of the reference `expr`, already typed, stands for: the one it names, an array written in place of references of one
    /// type (`[b, c]`, `[b; 2]`), or the one type of the references a block or a choice may give. `None` when a part of it names none.
    fn reference_given(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        if let Some(named) = self.carrier_named(expr) {
            return Some(named);
        }
        let design = self.state.design;
        match &design.expression_node(expr).kind {
            BodyExpressionKind::Array(items) => {
                let element = self.one_reference(items)?;
                Some(CheckedType::Array(Box::new(element), Length::Fixed(u64::try_from(items.len()).ok()?)))
            }
            BodyExpressionKind::ArrayRepeat { element, .. } => {
                let element = self.reference_given(*element)?;
                let Some(CheckedType::Array(_, length)) = &self.state.result.expressions[expr.index()] else { return None };
                Some(CheckedType::Array(Box::new(element), length.clone()))
            }
            _ => {
                let mut sources = crate::pom::BodyWalk::new(design).value_sources(expr);
                sources.retain(|source| self.state.result.value_type(*source) != Some(&CheckedType::Never));
                self.one_reference(&sources)
            }
        }
    }

    /// The type each of `expressions` stands for a reference of ([`Self::reference_given`]), when it is one type.
    fn one_reference(&mut self, expressions: &[BodyExpressionId]) -> Option<CheckedType> {
        let (first, rest) = expressions.split_first()?;
        let given = self.reference_given(*first)?;
        rest.iter().all(|expr| self.reference_given(*expr).as_ref() == Some(&given)).then_some(given)
    }

    /// The handle parameter `expr` names, through parentheses.
    pub(in crate::types) fn handle_named(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.handle_named(*inner),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                Some(PomResolution::Declaration(decl)) if self.state.result.handles.contains(&decl) => Some(decl),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether the handle `decl` is a node (a continuous carrier): a read of it is the node itself, which no value holds.
    /// A discrete carrier's read is its value (§3.1.6), so using it as a value is no handle kept.
    fn is_node_handle(&self, decl: DeclarationId) -> bool {
        !self.state.result.locals.get(&decl).is_some_and(|ty| matches!(ty.innermost(), CheckedType::Carrier { .. }))
    }

    /// The expression of a handle that `expr` evaluates to: the handle's own path, or the one a source of its value
    /// is (§3.1.5: storing a handle through a value position is storing it).
    pub(super) fn handle_held(&self, expr: BodyExpressionId) -> Option<BodyExpressionId> {
        self.handles_held(expr).into_iter().next()
    }

    /// Every expression of a handle that `expr` may evaluate to ([`Self::handle_held`]), in the order written.
    fn handles_held(&self, expr: BodyExpressionId) -> Vec<BodyExpressionId> {
        if self.handle_named(expr).is_some_and(|decl| self.is_node_handle(decl)) {
            return vec![expr];
        }
        crate::pom::BodyWalk::new(self.state.design).value_sources(expr).into_iter().flat_map(|source| self.handles_held(source)).collect()
    }

    /// `E0112` for each handle the body of `function` hands back, by its tail or a `return`, where its result `ret` is of a type with
    /// `Repr`: a reference is no value of one (§3 rule 7, P2.9). Whether `ret` is such a type.
    fn check_handles_handed_back(&mut self, function: DeclarationId, ret: Option<&CheckedType>) -> bool {
        let Some(ret) = ret.filter(|ret| self.trait_typing().has_repr(ret)) else { return false };
        let DeclarationKind::Fn(FnData { body: Some(body), .. }) = &self.state.design.declaration_data(function).kind else { return true };
        let values: Vec<BodyExpressionId> = self.returned_values(body).into_iter().chain(self.state.design.block_tail(body)).collect();
        let held: Vec<BodyExpressionId> = values.into_iter().flat_map(|value| self.handles_held(value)).collect();
        let file = self.state.design.declaration_data(function).file;
        for expr in held {
            let name = self.handle_named(expr).and_then(|decl| self.state.design.declaration_data(decl).name.as_ref().map(|name| name.text.clone())).unwrap_or_default();
            let message = format!("the reference `{name}` is handed back as a value of `{}`: a reference is read, probed and passed on, never carried (§3 rule 7)", ret.source_name(self.state.design));
            let span = self.state.design.expression_node(expr).span;
            self.coded(file, "E0112", span, message, "a reference where a value is");
        }
        true
    }

    /// What a read of the handle `decl` is: the value of a discrete carrier (§3.1.6), the array of the values of an array of them
    /// (§5.1.3), the node itself for a continuous one. `None` when `decl` is not a handle.
    pub(in crate::types) fn handle_read(&self, decl: DeclarationId) -> Option<CheckedType> {
        if !self.state.result.handles.contains(&decl) {
            return None;
        }
        self.state.result.locals.get(&decl).map(Self::handle_read_type)
    }

    /// The carrier type of the handle `decl`, for the carrier methods and the arguments that pass it on.
    pub(in crate::types) fn handle_type(&self, decl: DeclarationId) -> Option<CheckedType> {
        self.state.result.handles.contains(&decl).then(|| self.state.result.locals.get(&decl).cloned()).flatten()
    }

    /// An argument for a parameter of a nature type: the carrier it names (a port, a signal or a handle of the
    /// same nature and value) is passed on as it is (§3.1.5); anything else is the plain mismatch.
    pub(in crate::types) fn handle_argument(&mut self, expr: BodyExpressionId, expected: &CheckedType) {
        // what a literal beside it fixed stands for its type (`f(4, b)` with `x: T, a: Bit<T>`, §1.4.4)
        let expected = &self.state.literals.resolved(expected);
        let passed = match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Path(_) | BodyExpressionKind::Parenthesized(_) | BodyExpressionKind::Index { .. } => self.carrier_named(expr),
            _ => None,
        };
        match passed {
            // the argument is read as the value the carrier holds; the elaborator binds the carrier itself (`digital/references.rs`)
            Some(found) if self.generics().compatible(expr, &found, expected) => {
                // an element `x[k]`: its base and its index are typed like any read
                if matches!(self.state.design.expression_node(expr).kind, BodyExpressionKind::Index { .. }) {
                    self.expressions().infer(expr);
                }
                self.state.result.expressions[expr.index()] = Some(Self::handle_read_type(&found));
            }
            _ => self.expressions().check(expr, expected),
        }
    }

    /// Whether `expr` is a field or an element, at any depth, of the value a discrete carrier holds (`s.a`, `v[1]`,
    /// `lines[k].a`), which `changed()` and `prev()` apply to as to the carrier (§5.1.7).
    pub(in crate::types) fn is_carrier_part(&mut self, expr: BodyExpressionId) -> bool {
        let whole = match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => return self.is_carrier_part(*inner),
            BodyExpressionKind::Field { expression, .. } => *expression,
            BodyExpressionKind::Index { expression, index } if !matches!(self.state.design.expression_node(*index).kind, BodyExpressionKind::Range { .. }) => *expression,
            _ => return false,
        };
        self.carrier_named(expr).is_none() && (matches!(self.carrier_named(whole), Some(CheckedType::Carrier { .. })) || self.is_carrier_part(whole))
    }

    /// The type of the port, signal or handle `expr` names, or of the reference a call returns; `None` for any other
    /// expression.
    pub(in crate::types) fn carrier_named(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        if let BodyExpressionKind::Parenthesized(inner) = self.state.design.expression_node(expr).kind {
            return self.carrier_named(inner);
        }
        if let Some(returned) = self.state.values.reference_calls.get(&expr) {
            return Some(returned.clone());
        }
        match self.carriers().declared_port(expr) {
            Some((_, ty)) => Some(ty),
            None => self.handle_named(expr).and_then(|decl| self.handle_type(decl)),
        }
    }

    /// `E0133` for every use of a handle in `function` that stores it where a value is needed (§3.1.5, D12): a `return` of a
    /// function whose result `ret` is no reference and no value (one that is a value is `E0112`, `check_handles_handed_back`), a struct field or a tuple or array element holding one, an assignment or a commit
    /// writing through one, or a closure that carries it out of the call: one the function returns, and one whose own value it is.
    /// Passing it, returning it as a reference, binding it to a `let` and reading it in a closure called there keep it a reference
    /// (§1.5.14).
    pub(in crate::types) fn check_handle_uses(&mut self, function: DeclarationId, ret: Option<&CheckedType>) {
        let returns_reference = ret.is_some_and(|ret| Self::is_handle_type(ret) || self.is_bundle_type(ret));
        if self.state.result.handles.is_empty() {
            return;
        }
        let returns_value = self.check_handles_handed_back(function, ret);
        let file = self.state.design.declaration_data(function).file;
        let mut found: Vec<(Span, BodyExpressionId, &'static str)> = Vec::new();
        let mut written: Vec<BodyExpressionId> = Vec::new();
        let design = self.state.design;
        let owned = Rc::clone(self.state.modules.owned_nodes.get_or_insert_with(|| Rc::new(OwnedNodes::of(design))));
        for expr in owned.expressions(function).iter().copied() {
            let node = self.state.design.expression_node(expr);
            match &node.kind {
                BodyExpressionKind::Struct { fields, .. } => found.extend(fields.iter().filter(|field| self.handle_held(field.value).is_some()).map(|field| (field.span, field.value, "stored in a struct field"))),
                BodyExpressionKind::Tuple(items) => found.extend(items.iter().filter(|item| self.handle_held(**item).is_some()).map(|item| (self.state.design.expression_node(*item).span, *item, "stored in a tuple element"))),
                BodyExpressionKind::Array(items) => found.extend(items.iter().filter(|item| self.handle_held(**item).is_some()).map(|item| (self.state.design.expression_node(*item).span, *item, "stored in an array element"))),
                BodyExpressionKind::ArrayRepeat { element: elem, .. } if self.handle_held(*elem).is_some() => found.push((self.state.design.expression_node(*elem).span, *elem, "stored in an array element")),
                BodyExpressionKind::Return(Some(value)) if !returns_reference && !returns_value && self.handle_held(*value).is_some() => found.push((self.state.design.expression_node(*value).span, *value, "returned")),
                BodyExpressionKind::Assign { left: lhs, .. } if self.handle_named(*lhs).is_some() => found.push((self.state.design.expression_node(*lhs).span, *lhs, "written through")),
                BodyExpressionKind::Assign { left: lhs, .. } if self.bundle_handle_root(*lhs).is_some() => written.push(*lhs),
                BodyExpressionKind::Closure { body, .. } => {
                    let returned = match &self.state.design.expression_node(*body).kind {
                        BodyExpressionKind::Block(block) => self.returned_values(block),
                        _ => Vec::new(),
                    };
                    found.extend(returned.into_iter().chain([*body]).filter(|value| self.handle_held(*value).is_some()).map(|value| (self.state.design.expression_node(value).span, value, "returned by a closure")));
                }
                _ => {}
            }
        }
        for statement in owned.statements(function).iter().copied() {
            let node = self.state.design.statement_node(statement);
            match &node.kind {
                BodyStatementKind::Commit { place, .. } if self.handle_named(*place).is_some() => found.push((self.state.design.expression_node(*place).span, *place, "written through")),
                BodyStatementKind::Commit { place, .. } if self.bundle_handle_root(*place).is_some() => written.push(*place),
                _ => {}
            }
        }
        found.extend(self.returned_captures(function).into_iter().map(|(value, handle)| (self.state.design.expression_node(value).span, handle, "returned in a closure that captures it")));
        for place in written {
            self.written_through_a_bundle(place);
        }
        for (span, expr, how) in found {
            let expr = self.handle_held(expr).unwrap_or(expr);
            let name = self.handle_named(expr).and_then(|decl| self.state.design.declaration_data(decl).name.as_ref().map(|name| name.text.clone())).unwrap_or_default();
            let message = format!("the handle `{name}` is {how}: a handle is read, probed, passed on and has carrier methods called on it, nothing else (§3.1.5)");
            self.coded(file, "E0133", span, message, "a handle kept past its call");
        }
    }

    /// The values the body of `function` returns that are a closure capturing a node handle, each with an expression that names the
    /// handle in it.
    fn returned_captures(&self, function: DeclarationId) -> Vec<(BodyExpressionId, BodyExpressionId)> {
        let DeclarationKind::Fn(FnData { body: Some(body), .. }) = &self.state.design.declaration_data(function).kind else { return Vec::new() };
        let mut open: Vec<BodyExpressionId> = self.returned_values(body).into_iter().chain(self.state.design.block_tail(body)).collect();
        let mut found = Vec::new();
        while let Some(value) = open.pop() {
            match self.handle_captured(value, 0) {
                Some(handle) => found.push((value, handle)),
                None => open.extend(self.parts_of_value(value)),
            }
        }
        found
    }

    /// The expressions the value of `expr` is one of or is made of: its sources, or the parts of a tuple, an array or a struct.
    fn parts_of_value(&self, expr: BodyExpressionId) -> Vec<BodyExpressionId> {
        let design = self.state.design;
        match &design.expression_node(expr).kind {
            BodyExpressionKind::Tuple(items) | BodyExpressionKind::Array(items) => items.clone(),
            BodyExpressionKind::ArrayRepeat { element, .. } => vec![*element],
            BodyExpressionKind::Struct { fields, .. } => fields.iter().map(|field| field.value).collect(),
            _ => crate::pom::BodyWalk::new(design).value_sources(expr),
        }
    }

    /// The expression that names a node handle in the closure `expr` is, itself or through the `let`s that name it. `None` for any
    /// other expression and for a closure that captures no node.
    fn handle_captured(&self, expr: BodyExpressionId, depth: usize) -> Option<BodyExpressionId> {
        if depth >= Design::DEEPEST_REFERENCE {
            return None;
        }
        let design = self.state.design;
        match &design.expression_node(expr).kind {
            BodyExpressionKind::Closure { body, .. } => {
                let mut inside = Vec::new();
                crate::pom::BodyWalk::new(design).descendants_depth_first(*body, &mut inside);
                inside.into_iter().find_map(|inner| self.handle_through_lets(inner, depth + 1).or_else(|| self.let_value_named(inner).and_then(|value| self.handle_captured(value, depth + 1))))
            }
            BodyExpressionKind::Path(_) => self.handle_captured(self.let_value_named(expr)?, depth + 1),
            _ => None,
        }
    }

    /// The expression of the handle `expr` names, itself or through the `let`s bound to it.
    fn handle_through_lets(&self, expr: BodyExpressionId, depth: usize) -> Option<BodyExpressionId> {
        match self.handle_named(expr) {
            Some(handle) => self.is_node_handle(handle).then_some(expr),
            None if depth < Design::DEEPEST_REFERENCE => self.handle_through_lets(self.let_value_named(expr)?, depth + 1),
            None => None,
        }
    }

    /// The value the `let` that the name `expr` is was written with.
    fn let_value_named(&self, expr: BodyExpressionId) -> Option<BodyExpressionId> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(expr).kind else { return None };
        let PomResolution::Declaration(named) = self.state.design.path_node(*path).segments.last()?.resolution else { return None };
        self.is_binding(named).then(|| self.reference_initializer(named)).flatten()
    }

    /// Records `expr`, of the type `ty`, when it is an `if` or a `match` whose result is a node, or in a module body a bundle: a
    /// choice of hardware, judged once the whole design is typed (`judge_node_choices`), when every assignment is known. It is
    /// typed as what it chooses meanwhile.
    pub(in crate::types) fn record_node_choice(&mut self, expr: BodyExpressionId, ty: Option<&CheckedType>) {
        let chooses_hardware = match ty {
            Some(CheckedType::Node(_) | CheckedType::AnyNode) => true,
            // in code that runs a bundle the run chooses is read field by field, as a reference to a carrier is
            Some(ty) => self.state.values.context() == TypeCheckContext::Module && self.is_bundle_type(ty),
            None => false,
        };
        if chooses_hardware && matches!(self.state.design.expression_node(expr).kind, BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. }) {
            self.state.modules.node_choices.push(expr);
        }
    }

    /// `E0133` for every recorded choice of a node whose value depends on the run (§1.4.7, user decision of 2026-11-24): its
    /// condition, scrutinee or a guard reads a probe, a port, a signal, a core primitive of the run, or a variable whose value
    /// does. A choice over params, constants, generation indexes and `let`s of those is made at elaboration.
    pub(in crate::types) fn judge_node_choices(&mut self) {
        for expr in std::mem::take(&mut self.state.modules.node_choices) {
            let Some((form, read)) = self.run_choice(expr) else { continue };
            // a probe makes no structure: of a node chosen at run time it is the probe of whichever arm is taken (§1.4.7)
            if self.is_probe_choice(expr) {
                self.state.result.probe_choices.insert(expr);
                continue;
            }
            let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
            let used = StructureUse::of(self.state.design, expr).described();
            let chosen = if self.state.result.value_type(expr).is_some_and(|ty| self.is_bundle_type(ty)) { "a bundle" } else { "a node" };
            let message = format!(
                "{form} whose result is {chosen} chooses it by {read}{used}: {chosen} is hardware, chosen at elaboration or named (§1.4.7)"
            );
            self.coded(file, "E0133", span, message, &format!("{chosen} chosen at run time"));
            self.state.modules.chosen_nodes.insert(expr);
        }
    }

    /// Whether the choice `expr`, an `if` with an `else` or a `match`, stands as a node of a probe, itself or as an arm of
    /// another such choice.
    fn is_probe_choice(&self, expr: BodyExpressionId) -> bool {
        let chooses = matches!(&self.state.design.expression_node(expr).kind, BodyExpressionKind::If { else_: Some(_), .. } | BodyExpressionKind::Match { .. });
        chooses && self.stands_in_a_probe(expr, 0)
    }

    /// Whether the value of `expr` is read by a probe or by a function that reads its past and nothing else: it is a node argument of
    /// it, through parentheses, blocks, the arms of choices and the `let`s that name it, `depth` of them so far. A name given to a
    /// function, or by one, is read there.
    fn stands_in_a_probe(&self, expr: BodyExpressionId, depth: usize) -> bool {
        let design = self.state.design;
        match design.enclosing_statement(expr).map(|statement| &design.statement_node(statement).kind) {
            None | Some(BodyStatementKind::Expression { semi: false, .. }) => {}
            Some(BodyStatementKind::Let { pattern, .. }) => return self.name_is_only_probed(*pattern, expr, depth),
            Some(_) => return false,
        }
        let Some(parent) = design.parent_expression(expr) else {
            // a name a function gives is judged where the call of it is lowered, as the choice written there is
            let given = depth > 0 && matches!(design.declaration_data(design.expression_node(expr).owner).kind, DeclarationKind::Fn(_));
            return given || self.body_let_of(expr).is_some_and(|pattern| self.name_is_only_probed(pattern, expr, depth));
        };
        match &design.expression_node(parent).kind {
            BodyExpressionKind::Parenthesized(_) | BodyExpressionKind::Block(_) | BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } => self.stands_in_a_probe(parent, depth),
            BodyExpressionKind::Return(_) => depth > 0,
            BodyExpressionKind::Call { callee, .. } if *callee != expr && !self.is_contributed_to(parent) => match &design.expression_node(*callee).kind {
                BodyExpressionKind::Path(path) => {
                    // a function given a name of the node makes no structure: what it reads is judged where it is lowered, as for the choice
                    // written in the call
                    let named = depth > 0 && matches!(self.state.result.callee(parent), Some(Callee::Function(_)));
                    named || design.path_node(*path).segments.last().is_some_and(|segment| design.probe_role(segment.resolution).is_some()) || design.carrier_arguments(parent).contains(&expr)
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// The pattern of the `let` of a module's body whose value is `value`.
    fn body_let_of(&self, value: BodyExpressionId) -> Option<PatternId> {
        let owner = self.state.design.expression_node(value).owner;
        match &self.state.design.declaration_data(owner).kind {
            DeclarationKind::Let(data) if data.value == value => Some(data.pattern),
            _ => None,
        }
    }

    /// Whether every use of the name `pattern` gives the node `value` chooses is one of a probe: naming a node makes no structure, so
    /// the name is judged where it is read (§1.4.7). A value that assigns a local as it chooses is not followed: the choice is read
    /// where the name is, and the assignment would run there. Nor is a bundle, which is hardware chosen at elaboration (§7 rule 9).
    fn name_is_only_probed(&self, pattern: PatternId, value: BodyExpressionId, depth: usize) -> bool {
        let design = self.state.design;
        let BodyPatternKind::Identifier { binding, sub: None, .. } = design.pattern_node(pattern).kind else { return false };
        if depth >= Design::DEEPEST_REFERENCE || self.state.result.value_type(value).is_some_and(|ty| self.is_bundle_type(ty)) {
            return false;
        }
        let mut within = Vec::new();
        crate::pom::BodyWalk::new(design).descendants_depth_first(value, &mut within);
        if within.iter().any(|part| matches!(design.expression_node(*part).kind, BodyExpressionKind::Assign { .. })) {
            return false;
        }
        (0..design.expression_count() as u32).map(BodyExpressionId).filter(|used| self.names(*used, binding)).all(|used| self.stands_in_a_probe(used, depth + 1))
    }

    /// Whether `expr` is a use of the `let` `binding`: its name, or a read of it through an instance.
    fn names(&self, expr: BodyExpressionId, binding: DeclarationId) -> bool {
        let named = match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Path(path) => self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution),
            BodyExpressionKind::Field { resolution, .. } => Some(*resolution),
            _ => None,
        };
        matches!(named, Some(PomResolution::Declaration(read)) if read == binding)
    }

    /// Whether `call` is the target of a contribution, where a probe names the branch contributed to: structure, not a read.
    fn is_contributed_to(&self, call: BodyExpressionId) -> bool {
        let design = self.state.design;
        design.enclosing_statement(call).is_some_and(|statement| matches!(&design.statement_node(statement).kind, BodyStatementKind::Contribution { left, .. } if *left == call))
    }

    /// `E0133` for an `on` head `head` whose event is a method of an `if` or a `match` of carriers the run chooses: the
    /// head makes structure, so it names one carrier. `true` when reported, and the head is then not typed.
    pub(in crate::types) fn refuse_chosen_event_head(&mut self, head: BodyExpressionId) -> bool {
        let chosen: Vec<(BodyExpressionId, &'static str, String)> = StructureUse::event_receivers(self.state.design, head)
            .into_iter()
            .filter_map(|receiver| self.run_choice(receiver).map(|(form, read)| (receiver, form, read)))
            .collect();
        for (receiver, form, read) in &chosen {
            let (file, span) = (self.file_of_expression(*receiver), self.state.design.expression_node(*receiver).span);
            let message = format!("{form} chooses the carrier of an event by {read}, in the head of an `on`: a carrier is hardware, chosen at elaboration or named (§1.4.7)");
            self.coded(file, "E0133", span, message, "a carrier chosen at run time");
        }
        !chosen.is_empty()
    }

    /// The form of the choice `expr` is (an `if` or a `match`) and what it reads of the run; `None` for any other expression and
    /// for a choice made at elaboration.
    fn run_choice(&self, expr: BodyExpressionId) -> Option<(&'static str, String)> {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::If { condition: cond, .. } => self.run_read(*cond, &mut Vec::new()).map(|read| ("an `if`", read)),
            BodyExpressionKind::Match { scrutinee, arms } => {
                let guards = arms.iter().filter_map(|arm| arm.guard).find_map(|guard| self.run_read(guard, &mut Vec::new()));
                self.run_read(*scrutinee, &mut Vec::new()).or(guards).map(|read| ("a `match`", read))
            }
            _ => None,
        }
    }

    /// What `expr` reads whose value depends on the run: a probe, a port or a signal (`runtime_read`), a core primitive of the
    /// run (`now()`, `temperature()`, §14), or a variable whose value does (`run_variable`); `followed` holds the variables judged
    /// already, each once. `None` for an expression over params, constants, generation indexes and
    /// `let`s of those; the elaborator folds it, and a call that reads the run inside a function is refused there with the same
    /// code.
    pub(super) fn run_read(&self, expr: BodyExpressionId, followed: &mut Vec<DeclarationId>) -> Option<String> {
        if let Some(read) = self.runtime_read(expr) {
            return Some(read);
        }
        let node = self.state.design.expression_node(expr);
        match &node.kind {
            BodyExpressionKind::Call { callee, .. } if let Some(primitive) = self.run_primitive(*callee) => Some(format!("`{primitive}()`")),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(decl)) => self.run_variable(decl, followed).map(|read| {
                    format!("the variable `{}`, whose value depends on the run: it reads {read}", self.state.design.declaration_data(decl).name.as_ref().map_or("", |n| n.text.as_str()))
                }),
                _ => None,
            },
            // the values a template's block binds choose no template: each is judged as a bound value (row 8, `E0321`)
            BodyExpressionKind::Struct { .. } if self.state.result.template_expression(expr).is_some() => self.state.result.template_base(expr).and_then(|base| self.run_variable(base, followed)),
            kind => crate::pom::BodyWalk::new(self.state.design).expression_children(kind).into_iter().find_map(|child| self.run_read(child, followed)),
        }
    }

    /// The name of the core primitive the callee `callee` names (`now`), a value only the run gives (§14).
    fn run_primitive(&self, callee: BodyExpressionId) -> Option<String> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(callee).kind else { return None };
        match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
            Some(PomResolution::Declaration(function)) if self.state.design.is_core_primitive(function) => self.state.design.declaration_data(function).name.as_ref().map(|name| name.text.clone()),
            _ => None,
        }
    }

    /// What makes the value of the variable `decl` depend on the run, `None` when nothing does: a binding
    /// with no initializer known here (a pattern, a loop's variable), an initializer, an assigned value or a condition around an
    /// assignment that reads the run, or an assignment in a closure (coordinator ruling, finding 26: a `let` is a constant when its
    /// initializer, every value assigned to it and every condition around those fold at elaboration). A generation index is no
    /// variable of the run; a chain of `let`s deeper than 64 is taken as the run's.
    fn run_variable(&self, decl: DeclarationId, followed: &mut Vec<DeclarationId>) -> Option<String> {
        match &self.state.design.declaration_data(decl).kind {
            // a parameter holds what each call gives it: the elaborator folds the choice for the call, and one a call leaves to the
            // run is `E0133` there
            DeclarationKind::FnParam(_) => None,
            DeclarationKind::Binding(_) => {
                let parent = self.state.design.declaration_data(decl).parent;
                if parent.is_some_and(|parent| matches!(self.state.design.declaration_data(parent).kind, DeclarationKind::Generation(_))) || followed.contains(&decl) {
                    return None;
                }
                if followed.len() >= 64 {
                    return Some("a chain of `let`s deeper than 64".to_string());
                }
                let body_value = parent.and_then(|parent| match &self.state.design.declaration_data(parent).kind {
                    DeclarationKind::Let(data) => Some(data.value),
                    _ => None,
                });
                let Some(init) = self.state.values.let_value(decl).or(body_value) else {
                    return Some("a value only a pattern or a loop binds".to_string());
                };
                // judged once: a variable met again is being judged or was found to depend on nothing of the run (one that does
                // ends the search), so following it again adds nothing and the judgement ends
                followed.push(decl);
                self.run_read(init, followed).or_else(|| self.state.values.writes_of(decl).iter().find_map(|write| self.write_reads_the_run(decl, *write, followed)))
            }
            _ => None,
        }
    }

    /// What makes the assignment `write` of `decl` depend on the run: an assignment in a closure, the value it writes, or a condition
    /// around it inside the body that declares `decl` (an `if`, a `match`, a loop's condition or range, and every condition inside
    /// a loop around it, which may end the loop early).
    fn write_reads_the_run(&self, decl: DeclarationId, write: crate::types::value::assign::WrittenValue, followed: &mut Vec<DeclarationId>) -> Option<String> {
        if write.in_closure {
            return Some("an assignment inside a closure".to_string());
        }
        if let Some(read) = self.run_read(write.value, followed) {
            return Some(read);
        }
        let conditions = self.state.design.conditions_around_assignment(decl, write.assignment);
        conditions.into_iter().find_map(|condition| self.run_read(condition, followed)).map(|read| format!("{read} in a condition around an assignment"))
    }
}

#[cfg(test)]
mod tests {
    use super::OwnedNodes;
    use crate::pom::{BodyExpressionId, DeclarationId, DeclarationKind, Design};

    #[test]
    fn a_function_reads_only_the_expressions_it_holds() {
        // the handle uses of a function are read from this list: `x`, and `x`, `1.0` and their sum, whatever else the design holds
        let design = Design::builder().source("top.msl", "fn one_node(x: f64) -> f64 { x }\nfn three_nodes(x: f64) -> f64 { x + 1.0 }\n").build();
        let owned = OwnedNodes::of(&design);
        let function = |name: &str| {
            (0..design.declaration_count() as u32)
                .map(DeclarationId)
                .find(|decl| matches!(design.declaration_data(*decl).kind, DeclarationKind::Fn(_)) && design.declaration_data(*decl).name.as_ref().is_some_and(|n| n.text == name))
                .expect("the function")
        };
        assert_eq!(owned.expressions(function("one_node")).len(), 1);
        assert_eq!(owned.expressions(function("three_nodes")).len(), 3);
        // every expression of the design stands in one list, that of its owner, in the order of the arena
        let all: usize = (0..design.declaration_count() as u32).map(|index| owned.expressions(DeclarationId(index)).len()).sum();
        assert_eq!(all, design.expression_count());
        let ids: Vec<BodyExpressionId> = owned.expressions(function("three_nodes")).to_vec();
        assert!(ids.windows(2).all(|pair| pair[0].0 < pair[1].0), "{ids:?}");
    }
}
