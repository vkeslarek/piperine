//! A bundle named as a reference (part II §7 rule 9): bound by a `let`, passed, returned and chosen by an `if`, a `match` or a `loop`, as any
//! reference is (§3.1.5). A bundle has no value, so it is named only where the position keeps the reference, and is `E0264`
//! anywhere else; every field of it is read-only through the name (§7 rule 13).

use std::rc::Rc;

use super::ModuleTyping;
use crate::msl::ast::Direction;
use crate::pom::{BlockNode, BodyExpressionId, BodyExpressionKind, BodyStatementKind, BodyWalk, BundlePlace, DeclarationId, DeclarationKind, PomResolution};
use crate::types::CheckedType;

impl ModuleTyping<'_, '_> {
    /// Records that `expr` stands where a bundle is named as a reference: the value of a `let`, an argument or a result whose type
    /// is a bundle, or what a field is read of.
    pub(in crate::types) fn note_bundle_position(&mut self, expr: BodyExpressionId) {
        self.state.modules.bundle_positions.insert(expr);
    }

    /// Records the `let` binding `binding` of type `ty` as a reference when `ty` is a bundle.
    pub(in crate::types) fn note_bundle_binding(&mut self, binding: DeclarationId, ty: &CheckedType) {
        if self.is_bundle_type(ty) {
            self.state.result.handles.insert(binding);
        }
    }

    /// Records that the value of each `break` of the `loop` `expr`, whose body is `body`, stands where a bundle is named, when the loop
    /// does: a `loop` gives what its `break`s do (§1.8.10).
    pub(in crate::types) fn note_bundle_breaks(&mut self, expr: BodyExpressionId, body: &BlockNode) {
        if self.stands_as_bundle_reference(expr) {
            let breaks = BodyWalk::new(self.state.design).breaks_of_loop(body);
            self.state.modules.bundle_positions.extend(breaks);
        }
    }

    /// Whether `expr` gives its value to a position that names a bundle as a reference: it stands there, or is the value of a
    /// block or of an arm of a choice that does.
    pub(in crate::types) fn stands_as_bundle_reference(&self, expr: BodyExpressionId) -> bool {
        let design = self.state.design;
        let mut at = expr;
        loop {
            if self.state.modules.bundle_positions.contains(&at) {
                return true;
            }
            if design.enclosing_statement(at).is_some_and(|statement| !matches!(design.statement_node(statement).kind, BodyStatementKind::Expression { semi: false, .. })) {
                return false;
            }
            let Some(parent) = design.parent_expression(at) else { return false };
            let gives = match &design.expression_node(parent).kind {
                BodyExpressionKind::Parenthesized(_) | BodyExpressionKind::Block(_) => true,
                BodyExpressionKind::If { condition, .. } => *condition != at,
                BodyExpressionKind::Match { arms, .. } => arms.iter().any(|arm| arm.body == at),
                _ => false,
            };
            if !gives {
                return false;
            }
            at = parent;
        }
    }

    /// The type of `expr`, a name, a field or an element that is a bundle: the bundle's where the position names it as a
    /// reference, else `E0264` (§7 rule 9).
    pub(in crate::types) fn bundle_read(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        if self.stands_as_bundle_reference(expr)
            && let Some(bundle) = self.bundle_named_type(expr).filter(|ty| self.is_bundle_type(ty))
        {
            return Some(bundle);
        }
        self.bundle_as_value(expr)
    }

    /// The type `ty` the call or field `expr` gives, or `E0264` when it is a bundle and `expr` stands where a value is read.
    pub(in crate::types) fn bundle_result(&mut self, expr: BodyExpressionId, ty: CheckedType) -> Option<CheckedType> {
        let gives = matches!(self.state.design.expression_node(expr).kind, BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. } | BodyExpressionKind::Field { .. });
        if !gives || !self.is_bundle_type(&ty) || self.state.design.is_field_base(expr) || self.state.design.is_method_receiver(expr) || self.stands_as_bundle_reference(expr) {
            return Some(ty);
        }
        self.bundle_as_value(expr)
    }

    /// The bundle type the call or the choice `expr`, what a field is read of or a method is called on, gives.
    pub(super) fn given_bundle_type(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        if !self.gives_a_bundle(expr) {
            return None;
        }
        self.note_bundle_position(expr);
        let typed = self.state.result.value_type(expr).cloned();
        typed.or_else(|| self.expressions().infer(expr)).filter(|ty| self.is_bundle_type(ty))
    }

    /// Whether `expr` gives a bundle, read off what it is written with: a name, a field or an element of one, a call of a function
    /// that returns one, a choice an arm of which does, or a `loop` a `break` of which does.
    pub(super) fn gives_a_bundle(&mut self, expr: BodyExpressionId) -> bool {
        match self.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Parenthesized(inner) => self.gives_a_bundle(inner),
            BodyExpressionKind::Path(_) | BodyExpressionKind::Field { .. } | BodyExpressionKind::Index { .. } => self.bundle_named_type(expr).is_some_and(|ty| self.is_bundle_type(&ty)),
            BodyExpressionKind::Block(block) => self.block_gives_a_bundle(&block),
            BodyExpressionKind::If { then, else_: Some(else_), .. } => self.block_gives_a_bundle(&then) || self.gives_a_bundle(else_),
            BodyExpressionKind::Match { arms, .. } => arms.iter().any(|arm| self.gives_a_bundle(arm.body)),
            BodyExpressionKind::Loop { body } => BodyWalk::new(self.state.design).breaks_of_loop(&body).into_iter().any(|given| self.gives_a_bundle(given)),
            BodyExpressionKind::Call { callee, .. } => match &self.state.design.expression_node(callee).kind {
                BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                    Some(PomResolution::Declaration(function)) => self.returns_a_bundle(function),
                    _ => false,
                },
                _ => false,
            },
            BodyExpressionKind::MethodCall { receiver, method, .. } => match self.bundle_named_type(receiver) {
                Some(CheckedType::Struct(nominal)) => self.bundle_function(nominal.declaration, &method.text).is_some_and(|function| self.returns_a_bundle(function)),
                _ => false,
            },
            _ => false,
        }
    }

    /// Whether the value `block` ends with gives a bundle.
    fn block_gives_a_bundle(&mut self, block: &BlockNode) -> bool {
        match block.statements.last().map(|statement| self.state.design.statement_node(*statement).kind.clone()) {
            Some(BodyStatementKind::Expression { expression, semi: false }) => self.gives_a_bundle(expression),
            _ => false,
        }
    }

    /// Whether the function `function` is written with a bundle as its result.
    fn returns_a_bundle(&self, function: DeclarationId) -> bool {
        let design = self.state.design;
        matches!(&design.declaration_data(function).kind, DeclarationKind::Fn(written) if written.return_type.is_some_and(|written| design.bundle_struct_of_type(written).is_some()))
    }

    /// The function `name` an `impl` of the bundle `bundle` declares.
    fn bundle_function(&self, bundle: DeclarationId, name: &str) -> Option<DeclarationId> {
        let design = self.state.design;
        (0..design.declaration_count() as u32).map(DeclarationId).find_map(|written| {
            let data = design.declaration_data(written);
            let DeclarationKind::Impl(implementation) = &data.kind else { return None };
            if design.bundle_struct_of_type(implementation.self_value_type) != Some(bundle) {
                return None;
            }
            data.children.iter().copied().find(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::Fn(_)) && design.declaration_data(*child).name.as_ref().is_some_and(|written| written.text == name))
        })
    }

    /// The name bound to a bundle the field chain `expr` starts at, a module-body `let` written after it typed first.
    pub(in crate::types) fn bound_bundle_root(&mut self, expr: BodyExpressionId) -> Option<DeclarationId> {
        if let Some(root) = self.state.design.bundle_chain_root(expr) {
            self.type_module_let_read(root);
        }
        self.bundle_handle_root(expr)
    }

    /// Whether the field chain `expr` is read of a bundle a name is bound to, or that a call or a choice gives.
    pub(in crate::types) fn is_field_of_a_bundle_reference(&mut self, expr: BodyExpressionId) -> bool {
        if self.bound_bundle_root(expr).is_some() {
            return true;
        }
        let start = self.state.design.bundle_chain_start(expr);
        start != expr && !matches!(self.state.design.expression_node(start).kind, BodyExpressionKind::Path(_)) && self.gives_a_bundle(start)
    }

    /// `E0133`: the field `place` of a bundle is driven through the name the bundle is bound to (§7 rule 13).
    pub(in crate::types) fn written_through_a_bundle(&mut self, place: BodyExpressionId) {
        let (file, span, field) = (self.file_of_expression(place), self.state.design.expression_node(place).span, self.field_chain_text(place));
        let message = format!("the field `{field}` of a bundle handle is written through: every field is read-only through a handle, whatever the view (§7 rule 13)");
        self.coded(file, "E0133", span, message, "a handle written through");
    }

    /// The bundles the argument `arg` of a connection may name: the one it is written as, or that the `let`s, the choices made at
    /// elaboration and the calls it is written with give. `None` when it names no bundle. A connection that hands a drive over
    /// (`drives`) names one bundle, else it is `E0133`, and gives none.
    pub(super) fn connected_bundles(&mut self, arg: BodyExpressionId, drives: bool) -> Option<Vec<BundlePlace>> {
        if let Some(place) = self.state.design.bundle_named(arg) {
            return Some(vec![place]);
        }
        if !self.gives_a_bundle(arg) {
            return None;
        }
        self.note_bundle_position(arg);
        if self.expressions().infer(arg).is_none() {
            return Some(Vec::new());
        }
        let mut named = Vec::new();
        let places = if self.collect_places(arg, &Rc::default(), 0, &mut named) { named.into_iter().map(|place| self.place_through_names(place)).collect::<Option<Vec<BundlePlace>>>() } else { None };
        let why = match &places {
            None => "names no bundle known where it is written",
            Some(places) if drives && places.len() > 1 => "chooses the bundle whose fields the instance drives",
            Some(_) => return places,
        };
        let (file, span) = (self.file_of_expression(arg), self.state.design.expression_node(arg).span);
        self.coded(file, "E0133", span, format!("the connection {why}: a bundle is hardware, and a connection names it (§7 rule 14, §1.4.7)"), "a bundle not named");
        Some(Vec::new())
    }

    /// The bundle `expr` names, through the `let` its chain of fields starts at. `None` for one that names no single bundle.
    fn place_through_names(&mut self, expr: BodyExpressionId) -> Option<BundlePlace> {
        if let Some(place) = self.state.design.bundle_named(expr) {
            return Some(place);
        }
        let root = self.bound_bundle_root(expr).filter(|root| self.is_binding(*root))?;
        let places = self.referenced_places(root)?;
        let [bound] = places.as_slice() else { return None };
        let bound = self.place_through_names(*bound)?;
        self.state.design.bundle_place_through(expr, bound)
    }

    /// Whether a connection to the bundle port `port` hands the instance the drive of a field.
    pub(super) fn drives_a_field(&self, port: DeclarationId) -> bool {
        let design = self.state.design;
        design.bundle_leaves(port).iter().any(|leaf| matches!(&design.declaration_data(leaf.declaration).kind, DeclarationKind::Port(leaf) if leaf.direction == Some(Direction::Out)))
    }
}
