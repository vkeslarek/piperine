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
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, PomResolution};

impl DigitalLowering<'_, '_, '_> {
    /// The definitions of the module of the active frame, in source order, as drives of the body; read in `scope`. A definition written in
    /// generation is one drive per iteration that elaborates it, its loop variables the iteration's constants (§8.2.23). One that names a
    /// field is a drive of that field until `compose_field_definitions` makes the fields' one drive of the whole value.
    pub(in crate::elaboration) fn lower_definitions(&mut self, scope: &ElaboratorScope) {
        let items: Vec<(DeclarationId, Iteration)> = self.state.structure.generated.unrolled().to_vec();
        for (child, iteration) in items {
            let data = self.state.design.declaration_data(child).clone();
            let DeclarationKind::Definition(definition) = &data.kind else { continue };
            let mut iteration_scope = ElaboratorScope::sub_scope(scope);
            for (variable, value) in &iteration.values {
                iteration_scope.values.unrolled.bind(*variable, piperine_ir::TypeConstant::Integer(*value));
            }
            iteration_scope.digital.ordinals = iteration.ordinals.clone();
            let scope = &iteration_scope;
            if self.is_empty_place(scope, definition.place) {
                continue;
            }
            let mut place_scope = ElaboratorScope::sub_scope(scope);
            let Some(target) = self.place_target(&mut place_scope, definition.place) else { continue };
            // a definition names a constant element: each element is its own drive (`element_commits.rs`)
            if target.element.is_some() && target.constant.is_none() {
                self.not_folded(scope, self.state.design.expression_node(definition.place).span, "the element of a definition");
                continue;
            }
            if target.path.iter().any(|step| matches!(step, piperine_ir::Projection::Index(index) if self.constant_index(*index).is_none())) {
                self.not_folded(scope, self.state.design.expression_node(definition.place).span, "the element of a definition");
                continue;
            }
            let origin = self.state.locator.declaration(child);
            self.record_drive_site(&target, DriveWay::Definition, scope.values.file, self.state.design.expression_node(definition.place).span);
            let Some((value, after)) = self.lower_drive_value(scope, definition.value, definition.after) else { continue };
            match &target.run {
                Some(run) => self.define_run(&target, run, (value, after), &origin),
                None => {
                    let (carrier, element) = target.placed(target.constant);
                    self.state.digital.structure.drives.push(Drive { carrier, value, after, origin, element, path: target.path });
                }
            }
        }
    }

    /// The fields and the constant elements `path` names, up to an index only the run knows.
    fn named_levels(&self, path: &[piperine_ir::Projection]) -> Vec<u32> {
        path.iter()
            .map_while(|step| match step {
                piperine_ir::Projection::Field(field) => Some(*field),
                piperine_ir::Projection::Index(index) => self.constant_index(*index).and_then(|at| u32::try_from(at).ok()),
            })
            .collect()
    }

    /// Records where the definition or commit of `target` is written (`drive_overlaps.rs`).
    pub(super) fn record_drive_site(&mut self, target: &PlaceTarget, way: DriveWay, file: crate::pom::FileId, span: crate::msl::Span) {
        let fields = self.named_levels(&target.path);
        // each element of an array of resolved carriers is a carrier of its own
        if target.separate.is_some() {
            let reach = ElementReach::of_element(false, None);
            self.state.digital.structure.drive_sites.extend(target.written_carriers().map(|carrier| DriveSite { carrier, reach, fields: fields.clone(), way, file, span }));
            return;
        }
        let reach = match (&target.run, target.constant) {
            (Some(run), Some(first)) => ElementReach::Run(first, first + run.count()),
            (Some(_), None) => ElementReach::Decided,
            (None, constant) => ElementReach::of_element(target.element.is_some(), constant),
        };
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

    /// The value and the delay of a drive, each lowered in a scope of its own: a drive has no
    /// local (the IR's `Drive` holds expressions only), so a `match` reads its scrutinee at each
    /// test and a `let` inside one is `P0001`.
    pub(in crate::elaboration) fn lower_drive_value(&mut self, scope: &ElaboratorScope, value: BodyExpressionId, after: Option<BodyExpressionId>) -> Option<(LoweredExpr, Option<LoweredExpr>)> {
        let mut sub = ElaboratorScope::sub_scope(scope);
        sub.values.position = crate::types::PositionRow::numbered(12);
        sub.digital.no_locals = true;
        let origin = self.expression_origin(value);
        let lowered = self.values().lower_rooted(&mut sub, origin, |values, sub| values.lower_expression(sub, value));
        let delay = match after {
            Some(after) => {
                let origin = self.expression_origin(after);
                Some(self.values().lower_rooted(&mut sub, origin, |values, sub| values.lower_expression(sub, after)))
            }
            None => None,
        };
        if !sub.values.locals.is_empty() {
            let span = self.state.design.expression_node(value).span;
            self.refuse(scope.values.file, span, DigitalForm::LetInsideDefinition);
            return None;
        }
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
    pub(in crate::elaboration) fn anonymous_definition(&mut self, scope: &ElaboratorScope, instance: &str, port: DeclarationId, value: BodyExpressionId) -> Option<u32> {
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
