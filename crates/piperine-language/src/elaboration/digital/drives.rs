//! Drives (part II §5.2, part III §8.2.9): each definition `place = expr [after d];` of a module
//! is one `Drive` of its body, with its `after` when written. An expression given
//! at an `in` carrier port of a placement is an anonymous definition: a signal carrier of the
//! parent named `<instance>.<port>`, its drive, and the child's port bound to it.

use super::DigitalLowering;
use piperine_ir::{Carrier, CarrierRole, Drive, ExpressionId as LoweredExpr};

use super::drive_overlaps::{DriveSite, DriveWay, ElementReach};
use super::element_commits::PlaceTarget;
use crate::elaboration::structure::generation::Iteration;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::refusal::forms::DigitalForm;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, BodyStatementKind, PomResolution};

impl DigitalLowering<'_, '_, '_> {
    /// The definitions of the module of the active frame, in source order, as drives of the body; read in `scope`. A definition written in
    /// generation is one drive per iteration that elaborates it, its loop variables the iteration's constants (§8.2.23).
    pub(in crate::elaboration) fn lower_definitions(&mut self, body: &mut ElaboratorScope) {
        let items: Vec<(DeclarationId, Iteration)> = self.state.structure.generated.unrolled().to_vec();
        for (child, iteration) in items {
            let data = self.state.design.declaration_data(child).clone();
            let DeclarationKind::Definition(definition) = &data.kind else { continue };
            let mut iteration_scope = ElaboratorScope::sub_scope(body);
            for (variable, value) in &iteration.values {
                iteration_scope.values.unrolled.bind(*variable, piperine_ir::TypeConstant::Integer(*value));
            }
            iteration_scope.digital.ordinals = iteration.ordinals.clone();
            let scope = &iteration_scope;
            let mut place_scope = ElaboratorScope::sub_scope(scope);
            let Some(target) = self.place_target(&mut place_scope, definition.place) else { continue };
            // a definition names a constant element: each element is its own drive (`element_commits.rs`)
            if target.element.is_some() && target.constant.is_none() {
                self.not_folded(scope, self.state.design.expression_node(definition.place).span, "the element of a definition");
                continue;
            }
            if target.element.is_some() && definition.after.is_some() {
                self.elaboration.refuse(scope.values.file, self.state.design.expression_node(definition.place).span, DigitalForm::DelayedDefinitionOfElementOfArrayOf);
                continue;
            }
            let origin = self.state.locator.declaration(child);
            self.record_drive_site(&target, DriveWay::Definition, scope.values.file, self.state.design.expression_node(definition.place).span);
            iteration_scope.values.locals = std::mem::take(&mut body.values.locals);
            let lowered = self.lower_drive_value(&mut iteration_scope, definition.value, definition.after);
            body.values.locals = std::mem::take(&mut iteration_scope.values.locals);
            if let Some((value, after)) = lowered {
                self.state.digital.structure.drives.push(Drive { carrier: target.carrier, value, after, origin, element: target.constant, path: target.path });
            }
        }
    }

    /// Records where the definition or commit of `target` is written (`drive_overlaps.rs`): a part that indexes into the
    /// element's value is left to the checker.
    pub(super) fn record_drive_site(&mut self, target: &PlaceTarget, way: DriveWay, file: crate::pom::FileId, span: crate::msl::Span) {
        let Some(fields) = DriveSite::fields_of(&target.path) else { return };
        let reach = ElementReach::of_element(target.element.is_some(), target.constant);
        self.state.digital.structure.drive_sites.push(DriveSite { carrier: target.carrier, reach, fields, way, file, span });
    }

    /// The carrier of the body a definition or a commit writes. `None` after a diagnostic (the
    /// checker refuses every other target first).
    pub(super) fn drive_target(&mut self, scope: &ElaboratorScope, place: BodyExpressionId) -> Option<u32> {
        let node = self.state.design.expression_node(place).clone();
        if let BodyExpressionKind::Path(path) = &node.kind
            && let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution)
            && let Some(index) = self.state.structure.frames.get(scope.values.frame).and_then(|f| f.carriers.get(&decl))
        {
            return Some(*index);
        }
        // a field of a bundle port or signal is the carrier its leaf stands for (§7 rule 12)
        if let Some(leaf) = self.structure().bundle_leaf(scope, place)
            && let Some(index) = self.state.structure.frames.get(scope.values.frame).and_then(|f| f.carriers.get(&leaf.declaration))
        {
            return Some(*index);
        }
        self.refuse(scope.values.file, node.span, DigitalForm::TargetThatIsNotCarrierOfThis);
        None
    }

    /// Whether the source of `expression` holds a `let` statement or a loop.
    fn binds_locals(&self, expression: BodyExpressionId) -> bool {
        let walk = crate::pom::BodyWalk::new(self.state.design);
        let mut expressions = vec![expression];
        walk.descendants_depth_first(expression, &mut expressions);
        let binds = |block: &crate::pom::BlockNode| block.statements.iter().any(|statement| matches!(self.state.design.statement_node(*statement).kind, BodyStatementKind::Let { .. }));
        expressions.iter().any(|expression| match &self.state.design.expression_node(*expression).kind {
            BodyExpressionKind::Loop { .. } | BodyExpressionKind::While { .. } | BodyExpressionKind::For { .. } => true,
            BodyExpressionKind::Block(block) => binds(block),
            BodyExpressionKind::If { then, .. } => binds(then),
            _ => false,
        })
    }

    /// The value and the delay of a drive, each lowered in a scope of its own. A drive is an expression of the body, so
    /// the `let`s and loops written in it bind locals of the body's table, in the block that holds them.
    pub(in crate::elaboration) fn lower_drive_value(&mut self, scope: &mut ElaboratorScope, value: BodyExpressionId, after: Option<BodyExpressionId>) -> Option<(LoweredExpr, Option<LoweredExpr>)> {
        let mut sub = ElaboratorScope::sub_scope(scope);
        sub.values.position = crate::types::PositionRow::numbered(12);
        // only a `let` or a loop written in the drive binds: without one, a name a pattern binds reads its scrutinee where it
        // is read, and the drive holds no local
        sub.digital.no_locals = !self.binds_locals(value) && !after.is_some_and(|after| self.binds_locals(after));
        sub.values.locals = std::mem::take(&mut scope.values.locals);
        let origin = self.expression_origin(value);
        let lowered = self.values().lower_from_root(&mut sub, origin, |values, sub| values.lower_expression(sub, value));
        let delay = match after {
            Some(after) => {
                let origin = self.expression_origin(after);
                Some(self.values().lower_from_root(&mut sub, origin, |values, sub| values.lower_expression(sub, after)))
            }
            None => None,
        };
        scope.values.locals = std::mem::take(&mut sub.values.locals);
        if lowered.is_none() && self.state.diagnostics.is_empty() {
            let span = self.state.design.expression_node(value).span;
            self.refuse_silent_failure(scope.values.file, span, DigitalForm::DriveValue);
        }
        let delay = match delay {
            Some(d) => Some(d?),
            None => None,
        };
        Some((lowered?, delay))
    }

    /// An expression at the `in` carrier port `port` of the placement named `instance`: the
    /// signal carrier `<instance>.<port>` of the parent and its undelayed drive. The carrier's
    /// index, or `None` after a diagnostic.
    pub(in crate::elaboration) fn anonymous_definition(&mut self, scope: &mut ElaboratorScope, instance: &str, port: DeclarationId, value: BodyExpressionId) -> Option<u32> {
        let ty = self.carried_type(port)?;
        let port_name = self.state.design.declaration_data(port).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let origin = self.expression_origin(value);
        let (lowered, _) = self.lower_drive_value(scope, value, None)?;
        let name = format!("{}{instance}.{port_name}", self.state.structure.frames[scope.values.frame].prefix);
        let carrier = self.add_carrier(Carrier { name, value_type: ty, role: CarrierRole::Signal, initial_value: None, origin: origin.clone(), count: None });
        self.state.digital.structure.drives.push(Drive { carrier, value: lowered, after: None, origin, element: None, path: vec![] });
        Some(carrier)
    }
}
