//! Drives (part II §5.2, part III §8.2.9): each definition `place = expr [after d];` of a module
//! is one `Drive` of its body, with its `after` when written. An expression given
//! at an `in` carrier port of a placement is an anonymous definition: a signal carrier of the
//! parent named `<instance>.<port>`, its drive, and the child's port bound to it.

use std::collections::BTreeSet;

use super::DigitalLowering;
use piperine_ir::{Carrier, CarrierRole, Drive, ExpressionId as LoweredExpr, IrOrigin, ValueType};

use super::carrier_arrays::ArrayShape;
use super::drive_overlaps::{DriveSite, DriveWay, ElementReach};
use super::element_commits::PlaceTarget;
use crate::elaboration::structure::bundles::PlacedModule;
use crate::elaboration::structure::generation::Iteration;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Diagnostic;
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
            self.enter_iteration(&mut iteration_scope, &iteration);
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
                // an array takes no `where` (§5.1.11), so only the definition of one carrier is guarded
                None => {
                    let Some(value) = self.guarded_definition(scope, target.carrier, value, &origin) else { continue };
                    let (carrier, element) = target.placed(target.constant);
                    self.state.digital.structure.drives.push(Drive { carrier, value, after, origin, element, path: target.path });
                }
            }
        }
    }

    /// The fields and the constant elements `path` names, up to an index only the run knows.
    pub(super) fn named_levels(&self, path: &[piperine_ir::Projection]) -> Vec<u32> {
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
        self.structure().elaborated_name(scope, place)?;
        // a carrier that did not lower already said why (`E0225`, `E0187`), and its drives add nothing to it
        if self.state.diagnostics.is_empty() {
            let message = "a definition or a commit names a target that is not a carrier of this module (§5.2)";
            self.report(scope.values.file, Diagnostic::new("E0222", message, node.span, "not a carrier of this module"));
        }
        None
    }

    /// The value and the delay of a drive, each lowered in a scope of its own: a `let` is read as the value it holds and a
    /// `match` reads its scrutinee at each test, and what must be bound (the variable and the assigned `let`s of a loop, the
    /// parameter of a closure) takes a local of the drives' table (`Structure::drive_locals`). `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_drive_value(&mut self, scope: &ElaboratorScope, value: BodyExpressionId, after: Option<BodyExpressionId>) -> Option<(LoweredExpr, Option<LoweredExpr>)> {
        loop {
            let first = self.state.digital.structure.drive_locals.len();
            let mut sub = ElaboratorScope::sub_scope(scope);
            sub.values.position = crate::types::PositionRow::numbered(12);
            sub.values.locals = self.state.digital.structure.drive_locals.clone();
            let lowered = self.lower_drive_part(&mut sub, value);
            let delay = after.map(|after| self.lower_drive_part(&mut sub, after));
            if lowered.is_none() {
                self.unexplained("the value of a drive lowered to nothing");
            }
            let (value, after) = match delay {
                Some(delay) => (lowered?, Some(delay?)),
                None => (lowered?, None),
            };
            if sub.values.locals.len() == first {
                return Some((value, after));
            }
            // a placement in the value was hoisted while it was lowered, and its own drives took the indexes this value's locals
            // have: the placement stands now, so the value is lowered again after them
            if self.state.digital.structure.drive_locals.len() == first {
                self.state.digital.structure.drive_locals = sub.values.locals;
                return Some((value, after));
            }
        }
    }

    /// The value or the delay `part` of a drive, lowered in `scope` as a root value of its own. `None` after a diagnostic.
    pub(super) fn lower_drive_part(&mut self, scope: &mut ElaboratorScope, part: BodyExpressionId) -> Option<LoweredExpr> {
        // a loop and an assignment run over their locals; elsewhere a `let` is its source at each read, as in every value that stands alone
        scope.digital.no_locals = !self.runs_over_locals(scope, part);
        scope.values.inline_lets = scope.digital.no_locals;
        self.analog().lower_differentiated_root(scope, |values, scope| values.lower_expression(scope, part))
    }

    /// Whether `expression` holds a loop or an assignment, at any depth, in it or in what a name it reads stands for: a `let` its
    /// source, a value input what the caller gave, a `let` of a child's `analog` block the statements it depends on.
    pub(super) fn runs_over_locals(&mut self, scope: &mut ElaboratorScope, expression: BodyExpressionId) -> bool {
        let mut inside = vec![expression];
        crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(expression, &mut inside);
        let runs = |at: &BodyExpressionId| self.state.design.expression_node(*at).kind.is_loop_or_assignment();
        if inside.iter().any(runs) || self.reads_a_worked_out_analog_let(expression) {
            return true;
        }
        for input in self.state.design.inputs_read_in(expression) {
            let Some(Some(given)) = self.structure().input_of(scope, input) else { continue };
            if self.structure().in_caller(scope, |this, scope| Some(this.digital().runs_over_locals(scope, given))) == Some(true) {
                return true;
            }
        }
        let names: Vec<DeclarationId> = inside.into_iter().filter_map(|at| self.state.design.path_declaration(at)).collect();
        for name in names {
            // out of the map while its source is read: a source that reads a name of the same `let` reads the outer one
            let Some(source) = scope.values.let_sources.remove(&name) else { continue };
            let runs = self.runs_over_locals(scope, source);
            scope.values.let_sources.insert(name, source);
            if runs {
                return true;
            }
        }
        false
    }

    /// Whether a name `expression` reads, followed through the `let`s of module bodies and the results of modules, is a `let` of a child's
    /// `analog` block that a loop or an assignment works out: the reader runs those statements, over locals of its own. The block of any
    /// other source runs over its locals where it is lowered (`ValueLowering::lower_statements`).
    fn reads_a_worked_out_analog_let(&mut self, expression: BodyExpressionId) -> bool {
        let design = self.state.design;
        let mut followed = BTreeSet::new();
        let mut open = vec![(expression, false)];
        while let Some((root, in_block)) = open.pop() {
            let mut inside = vec![root];
            crate::pom::BodyWalk::new(design).descendants_depth_first(root, &mut inside);
            for at in inside {
                if in_block && design.expression_node(at).kind.is_loop_or_assignment() {
                    return true;
                }
                if let Some(named) = self.module_code_named(at).filter(|named| followed.insert(*named)) {
                    let in_block = design.analog_let_block(named).is_some();
                    open.extend(self.module_code_of(named).into_iter().map(|code| (code, in_block)));
                }
            }
        }
        false
    }

    /// The `let` of a module body, or of a child's `analog` block, that `expression` reads, or the module whose result it is.
    fn module_code_named(&self, expression: BodyExpressionId) -> Option<DeclarationId> {
        match (&self.state.design.expression_node(expression).kind, self.state.types.callee(expression)) {
            (BodyExpressionKind::Path(_), _) => self.state.design.path_declaration(expression).filter(|named| self.body_let_source(*named).is_some()),
            (BodyExpressionKind::Field { resolution: PomResolution::Declaration(named), .. }, _) => Some(*named),
            (BodyExpressionKind::Call { .. }, Some(crate::types::Callee::Module(module))) => Some(module),
            _ => None,
        }
    }

    /// The expressions that compute what `named` names: the source of a `let` of a module body, the part of its `analog` block a `let`
    /// of one depends on, the result of a module. None for any other name.
    fn module_code_of(&mut self, named: DeclarationId) -> Vec<BodyExpressionId> {
        let design = self.state.design;
        if let Some(block) = design.analog_let_block(named) {
            return self.state.structure.blocks.slice_of_let(design, block, named).kept_expressions().to_vec();
        }
        match &design.declaration_data(named).kind {
            DeclarationKind::Module(module) => module.result.into_iter().collect(),
            _ => self.body_let_source(named).into_iter().collect(),
        }
    }

    /// An expression at the `in` carrier port `port` of the module `placed`, whose type is read under the generic arguments of the
    /// placement: the signal carrier `<instance>.<port>` of the parent and its undelayed drive. The carrier's
    /// index, or `None` after a diagnostic.
    pub(in crate::elaboration) fn anonymous_definition(&mut self, scope: &mut ElaboratorScope, placed: PlacedModule<'_>, port: DeclarationId, value: BodyExpressionId) -> Option<u32> {
        let ty = self.under_instance(Some(placed.substitution), |digital| digital.carried_type(port))?;
        let port_name = self.state.design.declaration_data(port).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let origin = self.expression_origin(value);
        let (lowered, _) = self.lower_drive_value(scope, value, None)?;
        let name = format!("{}{}.{port_name}", self.state.structure.frames[scope.values.frame].prefix, placed.name);
        let lengths = self.state.types.carrier_array(port).map(|_| self.lengths_over(self.type_of(lowered), &ty));
        let count = lengths.map(|lengths| ArrayShape::dense(lengths).count());
        let carrier = self.add_carrier(Carrier { name, value_type: ty, role: CarrierRole::Signal, initial_value: None, origin: origin.clone(), count });
        self.define_whole(carrier, lowered, origin);
        Some(carrier)
    }

    /// The undelayed definition of the whole of `carrier` by `value`: one drive, or one per element of an array of carriers, which is
    /// defined element by element as `place = expr;` of one is.
    pub(in crate::elaboration) fn define_whole(&mut self, carrier: u32, value: LoweredExpr, origin: IrOrigin) {
        let defined = &self.state.digital.structure.carriers[carrier as usize];
        if defined.count.is_none() {
            self.state.digital.structure.drives.push(Drive { carrier, value, after: None, origin, element: None, path: vec![] });
            return;
        }
        let element = defined.value_type.clone();
        let shape = ArrayShape::dense(self.lengths_over(self.type_of(value), &element));
        self.define_run(&PlaceTarget::of_carrier(carrier), &shape, (value, None), &origin);
    }

    /// The lengths of the array type `array` down to its elements of type `element`, the outermost first.
    fn lengths_over(&self, array: ValueType, element: &ValueType) -> Vec<u64> {
        let mut lengths = Vec::new();
        let mut held = array;
        while held != *element
            && let ValueType::Array(inner, length) = held
        {
            lengths.push(length);
            held = *inner;
        }
        lengths
    }
}
