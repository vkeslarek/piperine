//! Arrays of resolved carriers (§5.1.8, §5.2.1): each element is a net of its own that combines the drives of every module that
//! names it, so the body holds one resolved carrier for each element, `pads[0]`, `pads[1]`, one after the other, and no array
//! carrier. A form that names a constant element is a form of that carrier; a read at an element the run chooses is an index
//! into the array of the reads, a commit there is a commit of the carrier the index is (`E0105` past the end); a whole array or
//! a sub-array is each of its elements, and an argument at a child's port binds each to the carrier of the child's element.

use std::collections::BTreeSet;
use std::ops::Range;

use super::DigitalLowering;
use piperine_ir::{BinaryOp, Carrier, CarrierRole, CommitTarget, EventSource, Expression, ExpressionId as LoweredExpr, IrOrigin, Statement, StatementId as LoweredStmt, TypeConstant, ValueType};

use super::carrier_arrays::ArrayShape;
use super::element_commits::PlaceTarget;
use super::signal_where::SignalCommit;
use super::elements::{ArrayBase, DigitalElementPart, ElementRef};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::structure::reach::demands::ReachedKind;
use crate::elaboration::structure::reach::slots::ReachedSlot;
use crate::msl::Span;
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, PomResolution};
use crate::types::ResolveImpl;

/// Consecutive resolved carriers an argument gives a port: the elements of an array, a sub-array, or one element.
#[derive(Clone, Debug)]
pub(in crate::elaboration) struct SeparateRun {
    /// The first carrier.
    pub(in crate::elaboration) first: u32,
    /// The levels the elements have at the port; none for one element.
    pub(in crate::elaboration) shape: ArrayShape,
}

impl SeparateRun {
    /// The carriers, one per element.
    pub(in crate::elaboration) fn carriers(&self) -> Range<u32> {
        self.first..self.first + self.shape.count() as u32
    }
}

impl DigitalLowering<'_, '_, '_> {
    /// Whether the port or signal `decl` is an array of carriers that combine their drives in this instance.
    pub(in crate::elaboration) fn is_resolved_array(&self, decl: DeclarationId) -> bool {
        self.state.constants.typed_carrier_array(decl).is_some_and(|array| self.state.types.resolved_nature(&array).is_some())
    }

    /// Lowers the array of resolved carriers `decl` of the frame `frame` to one carrier per element, each named by its element.
    /// `None` after a diagnostic.
    pub(super) fn lower_resolved_array(&mut self, frame: usize, decl: DeclarationId) -> Option<()> {
        // the carriers of a port of a hoisted module are the caller's (`hoist.rs`)
        if self.state.structure.frames[frame].resolved_arrays.contains_key(&decl) {
            return Some(());
        }
        let nature = self.resolved_nature(decl).ok()??;
        let shape = self.carrier_array_shape(decl, frame)?.0;
        let drive = self.drive_type(decl, nature)?;
        let starts = self.resolved_element_starts((frame, decl), &shape, drive.as_ref())?;
        let whole = self.lower_resolved_carrier(frame, decl, nature, None)?;
        let is_port = frame == 0 && matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Port(_));
        let first = self.state.digital.structure.carriers.len() as u32;
        for (at, start) in (0..shape.count()).zip(starts) {
            let element = Carrier { name: format!("{}{}", whole.name, shape.subscripts(at)), initial_value: start, ..whole.clone() };
            let carrier = self.add_carrier(element);
            self.record_resolved_carrier(carrier, decl, nature);
            self.state.digital.structure.port_carriers += usize::from(is_port);
        }
        self.state.structure.frames[frame].resolved_arrays.insert(decl, (first, shape));
        Some(())
    }

    /// What each element of the array of resolved carriers `decl` starts at when the body drives it: its own part of the
    /// declared initial value (§5.2.3), else the `Default` of the drive type (§5.2.12). `None` after a diagnostic.
    fn resolved_element_starts(&mut self, (frame, decl): (usize, DeclarationId), shape: &ArrayShape, drive: Option<&(ResolveImpl, ValueType)>) -> Option<Vec<Option<TypeConstant>>> {
        let count = shape.count() as usize;
        let init = self.declared_start(decl);
        let Some((chosen, driven)) = drive else {
            if init.is_some() {
                self.internal_error("an initial value of an array of resolved carriers picked no `impl Resolve`");
                return None;
            }
            return Some(vec![None; count]);
        };
        let Some(expr) = init else {
            let start = self.default_constant(&chosen.driven, driven);
            return Some(vec![start; count]);
        };
        let value = match self.state.structure.generated.of(decl).is_some() {
            true => self.generated_array_initial_value(decl, expr, shape, driven)?,
            false => self.array_initial_value(expr, shape, driven, frame)?,
        };
        let every = ValueType::Array(Box::new(driven.clone()), shape.count());
        Some(match value {
            TypeConstant::Aggregate(id) if self.state.builder.aggregate_at(id).value_type == every => self.state.builder.aggregate_at(id).parts.iter().copied().map(Some).collect(),
            one => vec![Some(one); count],
        })
    }

    /// The initial value the declaration of the port or signal `decl` writes.
    pub(super) fn declared_start(&self, decl: DeclarationId) -> Option<BodyExpressionId> {
        match &self.state.design.declaration_data(decl).kind {
            DeclarationKind::Port(port) => port.default,
            DeclarationKind::Signal(signal) => signal.initial_value,
            _ => None,
        }
    }

    /// Takes the drive from every resolved carrier that the body never writes and gives no initial value, an element of an array
    /// among them: a module holds a drive of the carriers it writes, not of the others (§5.2.1). Run once the body is lowered.
    pub(in crate::elaboration) fn release_idle_drives(&mut self) {
        let structure = &mut self.state.digital.structure;
        let driven: BTreeSet<u32> = structure.drives.iter().map(|drive| drive.carrier).chain(structure.committed.iter().copied()).collect();
        let reached: BTreeSet<u32> = structure
            .reaches
            .iter()
            .filter(|reach| reach.kind == ReachedKind::Carrier)
            .map(|reach| reach.slot)
            .collect();
        let carriers = &mut structure.carriers;
        structure.resolved_carriers.retain_mut(|of| {
            if driven.contains(&of.carrier) || !(of.may_be_idle || reached.contains(&of.carrier)) {
                return true;
            }
            let carrier = &mut carriers[of.carrier as usize];
            of.implementation = None;
            carrier.initial_value = None;
            if reached.contains(&of.carrier) {
                carrier.role = CarrierRole::Reached;
                return false;
            }
            if let CarrierRole::Resolved { driven, .. } = &mut carrier.role {
                *driven = None;
            }
            true
        });
    }

    /// The array of resolved carriers `decl` of the frame `frame`: where its carriers are, and its shape. The elements of one of a
    /// placed child are made carriers of the body that stand for the child's the first time. `None` for any other declaration, and
    /// for an array of no element.
    pub(in crate::elaboration) fn separate_array(&mut self, frame: usize, decl: DeclarationId) -> Option<(ArrayBase, ArrayShape)> {
        if let Some((first, shape)) = self.state.structure.frames.get(frame)?.resolved_arrays.get(&decl) {
            return Some((ArrayBase { carrier: *first, separate: Some(shape.count()) }, shape.clone()));
        }
        if !self.state.structure.frames[frame].is_reached() || self.state.structure.frames[frame].empty_arrays.contains(&decl) {
            return None;
        }
        let (child, below) = self.structure().place_in_child(frame)?;
        // the child's own types are under its own generic arguments
        let outer = self.elaboration.state.constants.set_substitution(self.state.structure.frames[frame].substitution.clone());
        let held = if self.is_resolved_array(decl) { self.carrier_array_shape(decl, frame) } else { None };
        self.state.constants.set_substitution(outer);
        let (shape, value_type) = held?;
        if shape.count() == 0 {
            // an array of no carrier is no carrier of the child's body (§1.2.3)
            self.state.structure.frames[frame].empty_arrays.insert(decl);
            return None;
        }
        self.structure().ask_for_item(frame, decl);
        let declared = self.state.design.declaration_data(decl).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let prefix = self.state.structure.frames[frame].prefix.clone();
        let first = self.state.digital.structure.carriers.len() as u32;
        for at in 0..shape.count() {
            let element = format!("{declared}{}", shape.subscripts(at));
            let carrier = self.add_carrier(Carrier { name: format!("{prefix}{element}"), value_type: value_type.clone(), role: CarrierRole::Reached, initial_value: None, origin: self.state.locator.declaration(decl), count: None });
            self.state.digital.structure.reaches.push(ReachedSlot { child, kind: ReachedKind::Carrier, slot: carrier, name: format!("{below}{element}") });
        }
        self.state.structure.frames[frame].resolved_arrays.insert(decl, (first, shape.clone()));
        Some((ArrayBase { carrier: first, separate: Some(shape.count()) }, shape))
    }

    /// The frame and the declaration of the array of resolved carriers of a placed child that `expr` names (`c0.pads`).
    pub(super) fn reached_resolved_array(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<(usize, DeclarationId)> {
        let BodyExpressionKind::Field { resolution: PomResolution::Declaration(item), .. } = &self.state.design.expression_node(expr).kind else { return None };
        let is_carrier = matches!(self.state.design.declaration_data(*item).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_));
        if !is_carrier || self.state.types.carrier_array(*item).is_none() {
            return None;
        }
        let (frame, item) = self.structure().reached_item(scope, expr)?;
        // whether the nature combines its drives is the instance's: a parameter of the module says it of no nature yet
        let outer = self.elaboration.state.constants.set_substitution(self.state.structure.frames[frame].substitution.clone());
        let resolved = self.is_resolved_array(item);
        self.state.constants.set_substitution(outer);
        resolved.then_some((frame, item))
    }

    /// The array of resolved carriers a place writes through its root expression `root`: one of this module, or of a placed child,
    /// whose carriers become drives of the child's nets. The outer `None` after a diagnostic.
    pub(super) fn written_resolved_array(&mut self, scope: &ElaboratorScope, root: BodyExpressionId) -> Option<Option<(ArrayBase, ArrayShape)>> {
        if let Some((frame, item)) = self.reached_resolved_array(scope, root) {
            let Some((base, shape)) = self.separate_array(frame, item) else { return Some(None) };
            if self.state.structure.frames[frame].is_reached() {
                for carrier in base.carrier..base.carrier + shape.count() as u32 {
                    self.structure().make_drivable(frame, carrier, item)?;
                }
            }
            return Some(Some((base, shape)));
        }
        let Some(declaration) = self.root_declaration(scope, root) else { return Some(None) };
        Some(self.separate_array(scope.values.frame, declaration))
    }

    /// The carriers the argument `argument` gives an array port of resolved carriers or a port of one: those of an array of this
    /// module, of a sub-array or of an element. The outer `None` when it names no array of resolved carriers, `Some(None)` after
    /// a diagnostic.
    pub(in crate::elaboration) fn separate_argument(&mut self, scope: &ElaboratorScope, argument: BodyExpressionId) -> Option<Option<SeparateRun>> {
        let mut at = self.state.design.inside_parentheses(argument);
        let mut indexes = Vec::new();
        while let BodyExpressionKind::Index { expression: inner, index } = self.state.design.expression_node(at).kind.clone() {
            indexes.push(index);
            at = self.state.design.inside_parentheses(inner);
        }
        if self.names_a_range(&indexes) {
            return None;
        }
        indexes.reverse();
        if let Some(place) = self.structure().bundle_leaf(scope, at) {
            indexes.splice(0..0, place.elements);
            return self.separate_run(scope, place.declaration, &indexes, self.state.design.expression_node(argument).span);
        }
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(at).kind else { return None };
        let Some(PomResolution::Declaration(declaration)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) else { return None };
        let array = self.separate_array(scope.values.frame, declaration)?;
        let generated = self.generated_carrier_levels(scope, at);
        Some(self.run_of(scope, array, (&generated, &indexes), self.state.design.expression_node(argument).span))
    }

    /// The carriers of the elements `indexes` name, after the levels generation fixes, of the array of resolved carriers `declaration` of this module, as
    /// [`separate_argument`](Self::separate_argument) gives them for the argument at `span`.
    pub(in crate::elaboration) fn separate_run(&mut self, scope: &ElaboratorScope, declaration: DeclarationId, indexes: &[BodyExpressionId], span: Span) -> Option<Option<SeparateRun>> {
        let array = self.separate_array(scope.values.frame, declaration)?;
        let generated = self.iteration_levels(scope, declaration);
        Some(self.run_of(scope, array, (&generated, indexes), span))
    }

    /// The carriers the levels generation fixes and then the written indexes, `(fixed, indexes)`, name of the array of resolved
    /// carriers at `base` of shape `shape`. `None` after a diagnostic (`stored_run`).
    fn run_of(&mut self, scope: &ElaboratorScope, (base, shape): (ArrayBase, ArrayShape), (fixed, indexes): (&[u64], &[BodyExpressionId]), span: Span) -> Option<SeparateRun> {
        if fixed.len() + indexes.len() > shape.dims.len() {
            return None;
        }
        let mut named = fixed.to_vec();
        named.extend(self.folded_indexes(scope, indexes, None, "the element of a connection")?);
        let span = indexes.last().map_or(span, |index| self.state.design.expression_node(*index).span);
        let (first, _) = self.stored_run(scope.values.file, span, &shape, &named, " carriers")?;
        Some(SeparateRun { first: base.carrier + first as u32, shape: ArrayShape::dense(shape.dims[named.len()..].to_vec()) })
    }

    /// Gives the caller's carriers `carriers`, which the port `port` of the hoisted frame `frame` is, the drive the hoisted module
    /// writes: its behavior is the caller's body's, and so is its drive (`hoist.rs`). `None` after a diagnostic.
    pub(in crate::elaboration) fn adopt_drives(&mut self, frame: usize, port: DeclarationId, carriers: Range<u32>) -> Option<()> {
        let Some(nature) = self.resolved_nature(port).ok()? else { return Some(()) };
        let Some((implementation, driven)) = self.drive_type(port, nature)? else { return Some(()) };
        let starts = match self.state.structure.frames[frame].resolved_arrays.get(&port).map(|(_, shape)| shape.clone()) {
            Some(shape) => self.resolved_element_starts((frame, port), &shape, Some(&(implementation.clone(), driven.clone())))?,
            // `lower_carriers` gives the one carrier of a scalar port its start
            None => vec![None; carriers.len()],
        };
        let writes_start = self.declared_start(port).is_some();
        for (carrier, start) in carriers.zip(starts) {
            let held = &mut self.state.digital.structure.carriers[carrier as usize];
            if let CarrierRole::Resolved { driven: drive @ None, .. } = &mut held.role {
                *drive = Some(driven.clone());
            }
            held.initial_value = held.initial_value.or(start);
            for of in self.state.digital.structure.resolved_carriers.iter_mut().filter(|of| of.carrier == carrier) {
                of.implementation.get_or_insert_with(|| implementation.clone());
                of.may_be_idle &= !writes_start;
            }
        }
        Some(())
    }
}

impl DigitalLowering<'_, '_, '_> {
    /// `part` of the element `element` of an array of `count` carriers of their own: that of the carrier for a constant element,
    /// else an index into the array of them all.
    pub(super) fn separate_part(&mut self, element: ElementRef, count: u64, part: DigitalElementPart, origin: IrOrigin) -> LoweredExpr {
        if let Some(at) = element.constant {
            return self.carrier_part(element.carrier + at as u32, part, origin);
        }
        let parts: Vec<LoweredExpr> = (0..count as u32).map(|at| self.carrier_part(element.carrier + at, part, origin.clone())).collect();
        let held = self.type_of(parts[0]);
        let array = self.emit(Expression::Array(parts), ValueType::Array(Box::new(held.clone()), count), origin.clone());
        self.emit(Expression::Index { expression: array, index: element.index }, held, origin)
    }

    /// `part` of the one carrier `carrier`.
    fn carrier_part(&mut self, carrier: u32, part: DigitalElementPart, origin: IrOrigin) -> LoweredExpr {
        match part {
            DigitalElementPart::Value => self.carrier_read(carrier, origin),
            DigitalElementPart::Previous => self.previous(carrier, origin),
            DigitalElementPart::Changed => self.carrier_changed(carrier, origin),
        }
    }

    /// Whether the carrier `carrier` changed in this microstep, as a `bool`: its event, read.
    fn carrier_changed(&mut self, carrier: u32, origin: IrOrigin) -> LoweredExpr {
        let event = self.read_event(&EventSource::Changed(carrier), &[], &origin);
        self.emit(Expression::Fired(event), ValueType::Bool, origin)
    }

    /// `index` as a position in an array of `count` elements: itself, a panic (`E0105`) when it is past the end.
    pub(super) fn checked_position(&mut self, index: LoweredExpr, count: u64, origin: &IrOrigin) -> LoweredExpr {
        let wide = ValueType::UnsignedInteger(64);
        let positions: Vec<LoweredExpr> = (0..count).map(|at| self.wide_integer(at, origin)).collect();
        let array = self.emit(Expression::Array(positions), ValueType::Array(Box::new(wide.clone()), count), origin.clone());
        self.emit(Expression::Index { expression: array, index }, wide, origin.clone())
    }

    /// Whether the position `index` is `at`.
    pub(super) fn is_position(&mut self, index: LoweredExpr, at: u64, origin: &IrOrigin) -> LoweredExpr {
        let at = self.wide_integer(at, origin);
        self.emit(Expression::Binary { operator: BinaryOp::Eq, left: index, right: at }, ValueType::Bool, origin.clone())
    }

    /// The commits `then` where `condition` holds, `otherwise` where it does not: the one `if` a commit has for each position the run
    /// may give.
    pub(super) fn commits_where(&mut self, condition: LoweredExpr, then: Vec<LoweredStmt>, otherwise: Vec<LoweredStmt>, origin: &IrOrigin) -> LoweredStmt {
        let (then, otherwise) = (self.block_of(then, origin), self.block_of(otherwise, origin));
        let branch = self.emit(Expression::If { condition, then, otherwise }, ValueType::Unit, origin.clone());
        self.statement(Statement::Expression(branch))
    }

    /// The block that runs `statements` and has no value.
    pub(super) fn block_of(&mut self, statements: Vec<LoweredStmt>, origin: &IrOrigin) -> LoweredExpr {
        self.emit(Expression::Block { statements, value: None }, ValueType::Unit, origin.clone())
    }

    /// The commit of `value` after `after` to the elements `target` names of an array of `count` resolved carriers, appended to
    /// `out`: one commit per element, of the carrier the element is.
    pub(super) fn commit_separate(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, (target, count): (&PlaceTarget, u64), (value, after): (LoweredExpr, Option<LoweredExpr>), origin: &IrOrigin) {
        let shape = target.run.clone().unwrap_or(ArrayShape::dense(Vec::new()));
        let first = match (target.constant, target.element) {
            (Some(_), _) | (None, None) => None,
            (None, Some(index)) => {
                let position = self.checked_position(index, count, origin);
                Some(self.held(scope, out, "element.position", position, origin))
            }
        };
        let holds = first.is_some() || shape.count() > 1;
        let value = if holds { self.held(scope, out, "element.value", value, origin) } else { value };
        let after = after.map(|after| if holds { self.held(scope, out, "element.delay", after, origin) } else { after });
        for at in 0..shape.count() {
            let mut part = value;
            for index in shape.indexes(at) {
                part = self.array_part(part, index, origin);
            }
            let written = (part, after, target);
            let statement = match first {
                None => self.commit_carrier(scope, target.carrier + (target.constant.unwrap_or(0) + at) as u32, written, origin),
                Some(first) => self.commit_chosen(scope, (first, at), (count, shape.count()), written, origin),
            };
            out.push(statement);
        }
    }

    /// The commit of `value` after `after` to the carrier `carrier`, in the part of its value `target` names.
    fn commit_carrier(&mut self, scope: &mut ElaboratorScope, carrier: u32, (value, after, target): (LoweredExpr, Option<LoweredExpr>, &PlaceTarget), origin: &IrOrigin) -> LoweredStmt {
        let path = (!target.path.is_empty()).then(|| CommitTarget { element: None, path: target.path.clone() });
        self.commit_at_positions(scope, SignalCommit { carrier, value, after, target: path }, origin)
    }

    /// The commit to the element `at` after the one the position `first` is, a multiple of `stride`, of `count` elements: an `if`
    /// for each position the run may give.
    fn commit_chosen(&mut self, scope: &mut ElaboratorScope, (first, at): (LoweredExpr, u64), (count, stride): (u64, u64), written: (LoweredExpr, Option<LoweredExpr>, &PlaceTarget), origin: &IrOrigin) -> LoweredStmt {
        let positions: Vec<u64> = (0..count).step_by(stride.max(1) as usize).collect();
        let (last, before) = positions.split_last().map_or((0, &[][..]), |(last, before)| (*last, before));
        let mut chosen = self.commit_carrier(scope, written.2.carrier + (last + at) as u32, written, origin);
        for position in before.iter().rev() {
            let condition = self.is_position(first, *position, origin);
            let commit = self.commit_carrier(scope, written.2.carrier + (position + at) as u32, written, origin);
            chosen = self.commits_where(condition, vec![commit], vec![chosen], origin);
        }
        chosen
    }
}
