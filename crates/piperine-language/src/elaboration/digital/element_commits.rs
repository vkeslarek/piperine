//! The targets of commits and definitions that name an element of an array of carriers or a part of a value (part IV §12.1): `bits[3] <- x`, `mem[a] <- d`, `st.n <- 3`, `word[2] <- true`, `mem[a].f <- v`
//! and the definitions `bits[0] = a`. The commit is `Statement::Commit { target: Some(CommitTarget { element, path }) }`:
//! `element` the flat element of the array carrier (any integer expression), `path` the fields and constant elements
//! below it. A definition names a constant element (`Drive.element`), so a generation or an unrolled loop gives each
//! element its own drive; one that does not fold is `E0188` naming it (QC4). A place with fewer indexes than the array has
//! levels names a run of elements, the whole array with none (`array_places.rs`).

use std::ops::Range;

use super::DigitalLowering;
use super::carrier_arrays::ArrayShape;
use super::elements::{ArrayBase, ElementRef};
use piperine_ir::{CommitTarget, ExpressionId as LoweredExpr, Projection, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Diagnostic;
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationKind, PomResolution};

/// A place a commit or a definition writes, lowered.
#[derive(Clone)]
pub(in crate::elaboration) struct PlaceTarget {
    /// The carrier of the body.
    pub(in crate::elaboration) carrier: u32,
    /// The flat element of an array carrier, as an expression.
    pub(in crate::elaboration) element: Option<LoweredExpr>,
    /// The element when it folds to a constant.
    pub(in crate::elaboration) constant: Option<u64>,
    /// The steps into the element's value.
    pub(in crate::elaboration) path: Vec<Projection>,
    /// The levels of the elements the place names from `element` on, for a whole array of carriers or a sub-array of a nested
    /// one; `None` for one carrier or one element.
    pub(in crate::elaboration) run: Option<ArrayShape>,
    /// The number of consecutive carriers from `carrier` on the elements of an array of resolved carriers are
    /// (`separate_elements.rs`); `None` for one carrier.
    pub(in crate::elaboration) separate: Option<u64>,
}

impl PlaceTarget {
    /// The carrier `carrier` whole.
    pub(in crate::elaboration) fn of_carrier(carrier: u32) -> PlaceTarget {
        PlaceTarget { carrier, element: None, constant: None, path: Vec::new(), run: None, separate: None }
    }

    /// The carriers the place may write: the one carrier, or, of an array of resolved carriers, those of the elements it names,
    /// every one for an element the run chooses.
    pub(super) fn written_carriers(&self) -> Range<u32> {
        let named = self.run.as_ref().map_or(1, ArrayShape::count) as u32;
        match (self.separate, self.constant) {
            (None, _) => self.carrier..self.carrier + 1,
            (Some(_), Some(first)) => self.carrier + first as u32..self.carrier + first as u32 + named,
            (Some(count), None) => self.carrier..self.carrier + count as u32,
        }
    }

    /// The carrier and the element of it that the constant element `element` of the place is: a carrier of its own for an array
    /// of resolved carriers.
    pub(super) fn placed(&self, element: Option<u64>) -> (u32, Option<u64>) {
        match (self.separate, element) {
            (Some(_), Some(element)) => (self.carrier + element as u32, None),
            _ => (self.carrier, element),
        }
    }
}

impl PlaceTarget {
    /// The IR target of a commit: `None` for the whole carrier.
    pub(super) fn commit_target(&self) -> Option<CommitTarget> {
        (self.element.is_some() || !self.path.is_empty()).then(|| CommitTarget { element: self.element, path: self.path.clone() })
    }
}

/// One step of a place from its root carrier outward.
pub(super) enum ElementCommitStep {
    /// `[index]`.
    Index(BodyExpressionId),
    /// `.name` of the value `inner` evaluates to.
    Field { inner: BodyExpressionId, name: String },
}

impl DigitalLowering<'_, '_, '_> {
    /// Whether `place` names an element of an array of no carrier of the frame.
    pub(super) fn writes_empty_array(&mut self, scope: &ElaboratorScope, place: BodyExpressionId) -> bool {
        let (root, steps) = self.place_steps(scope, place);
        !steps.is_empty() && self.root_declaration(scope, root).is_some_and(|d| self.state.structure.frames.get(scope.values.frame).is_some_and(|f| f.empty_arrays.contains(&d)))
    }

    /// The place `place` of a commit or a definition, lowered. `None` after a diagnostic.
    pub(super) fn place_target(&mut self, scope: &mut ElaboratorScope, place: BodyExpressionId) -> Option<PlaceTarget> {
        if let Some(reached) = self.structure().reached_place_target(scope, place) {
            return reached;
        }
        let named = self.place_steps(scope, place);
        self.target_of_steps(scope, place, named)
    }

    /// The place the steps `steps` name from the carrier `root`, for the commit or the definition written at `place`. `None` after a
    /// diagnostic.
    pub(super) fn target_of_steps(&mut self, scope: &mut ElaboratorScope, place: BodyExpressionId, (root, steps): (BodyExpressionId, Vec<ElementCommitStep>)) -> Option<PlaceTarget> {
        if let Some(decl) = self.root_declaration(scope, root).filter(|decl| self.state.structure.frames.get(scope.values.frame).is_some_and(|frame| frame.empty_arrays.contains(decl))) {
            let indexes: Vec<BodyExpressionId> = steps
                .iter()
                .map_while(|step| match step {
                    ElementCommitStep::Index(index) => Some(*index),
                    ElementCommitStep::Field { .. } => None,
                })
                .collect();
            self.element_of_empty_array(scope, (scope.values.frame, decl), &indexes, self.state.design.expression_node(place).span);
            return None;
        }
        let apart = self.written_resolved_array(scope, root)?;
        let carrier = match &apart {
            Some((base, _)) => base.carrier,
            None => self.drive_target(scope, root)?,
        };
        let carried = self.state.digital.structure.carriers[carrier as usize].clone();
        let mut steps = steps.into_iter().peekable();
        let (mut element, mut constant, mut run) = (None, None, None);
        let array = match (apart, carried.count) {
            (Some(array), _) => Some(array),
            (None, Some(_)) => {
                let decl = self.root_declaration(scope, root)?;
                Some((ArrayBase::of_carrier(carrier), self.carrier_array_shape(decl, scope.values.frame)?.0))
            }
            (None, None) => None,
        };
        let separate = array.as_ref().and_then(|(base, _)| base.separate);
        if let Some((base, shape)) = array {
            let span = self.state.design.expression_node(place).span;
            // a carrier declared inside generation, named inside its loops, is the iteration's element (§8.2.23)
            let generated = self.generated_carrier_levels(scope, root);
            let mut indexes = Vec::new();
            for _ in generated.len()..shape.dims.len() {
                let Some(ElementCommitStep::Index(index)) = steps.next_if(|step| matches!(step, ElementCommitStep::Index(_))) else { break };
                indexes.push(index);
            }
            let first: ElementRef = if generated.len() + indexes.len() == shape.dims.len() {
                self.flat_element(scope, base, &shape, (&generated, &indexes), span)?
            } else {
                let named = self.named_run(scope, base, &shape, (&generated, &indexes), span)?;
                if steps.peek().is_some() {
                    self.internal_error("a field of an array of carriers as a place, which the checker gives no type");
                    return None;
                }
                run = Some(named.shape);
                named.first
            };
            (element, constant) = (Some(first.index), first.constant);
        }
        let below: Vec<ElementCommitStep> = steps.collect();
        let path = self.path_into(scope, carrier, &below)?;
        Some(PlaceTarget { carrier, element, constant, path, run, separate })
    }

    /// The steps `below` into the value of the carrier `carrier`, or of an element of it, lowered. `None` after a diagnostic.
    pub(super) fn path_into(&mut self, scope: &mut ElaboratorScope, carrier: u32, below: &[ElementCommitStep]) -> Option<Vec<Projection>> {
        let carried = &self.state.digital.structure.carriers[carrier as usize];
        // a resolved carrier is written with the type of its drive, not the one it reads (§5.2.15)
        let mut ty = match &carried.role {
            piperine_ir::CarrierRole::Resolved { driven: Some(driven), .. } => driven.clone(),
            // a drive of a resolved carrier picked its `impl` (§5.2.15), so the carrier has a driven type
            piperine_ir::CarrierRole::Resolved { driven: None, .. } => {
                self.internal_error("a drive of a resolved carrier whose module picked no `impl Resolve`");
                return None;
            }
            _ => carried.value_type.clone(),
        };
        let mut path = Vec::new();
        for step in below {
            match step {
                ElementCommitStep::Index(index) => {
                    path.push(Projection::Index(self.values().lower_expression(scope, *index)?));
                    ty = match ty {
                        ValueType::Array(element, _) => *element,
                        _ => {
                            self.untyped_place("an element of a value that is no array");
                            return None;
                        }
                    };
                }
                ElementCommitStep::Field { inner, name } => {
                    let Some(index) = self.typed(*inner).and_then(|inner_ty| self.values().field_index(&inner_ty, name)) else {
                        self.untyped_place("a field of a type that has none");
                        return None;
                    };
                    self.field_has_levels(scope, *inner, name)?;
                    path.push(Projection::Field(index));
                    ty = match ty {
                        ValueType::Tuple(parts) => parts.get(index as usize)?.clone(),
                        ValueType::Struct(id) => self.state.values.type_arena.field_types(id).get(index as usize)?.clone(),
                        _ => {
                            self.untyped_place("a field of a value that is no tuple or struct");
                            return None;
                        }
                    };
                }
            }
        }
        Some(path)
    }

    /// The part of the commit's place `place` that names a carrier the run chooses, and the steps below it into that carrier's value:
    /// an element of an array written in place it picks (`written_arrays.rs`), or a name of one it chose before. `None` where `place`
    /// names its carrier itself.
    pub(super) fn place_through_a_reference(&mut self, scope: &ElaboratorScope, place: BodyExpressionId) -> Option<(BodyExpressionId, Vec<ElementCommitStep>)> {
        let (root, mut steps) = self.place_steps(scope, place);
        let levels = match self.is_written_array(root) {
            true => self.typed(root)?.array_levels(),
            false => {
                self.chosen_reference(scope, root)?;
                0
            }
        };
        let below = steps.split_off(levels.min(steps.len()));
        let mut carrier = self.written_element(scope, place);
        for _ in &below {
            let (BodyExpressionKind::Index { expression, .. } | BodyExpressionKind::Field { expression, .. }) = self.state.design.expression_node(carrier).kind.clone() else { break };
            carrier = self.written_element(scope, expression);
        }
        Some((carrier, below))
    }

    /// `None` after the `E0112` at the place that names the field `name` of a value `inner` whose `Repr` is written by
    /// hand: the levels are the ones `encode` gives the whole value, and no field has some of its own to write (§2 rule 4).
    fn field_has_levels(&mut self, scope: &ElaboratorScope, inner: BodyExpressionId, name: &str) -> Option<()> {
        let held = self.typed(inner)?;
        if self.state.impls.hand_written_repr(&held).is_none() {
            return Some(());
        }
        let design = self.state.design;
        let span = design.expression_node(design.parent_expression(inner).unwrap_or(inner)).span;
        let message = format!("the field `{name}` is written alone into a value whose `Repr` is written by hand, where it has no levels of its own (part I §2 rule 4)");
        self.report(scope.values.file, Diagnostic::new("E0112", message, span, "a field with no levels").with_help("write the whole value"));
        None
    }

    /// The root expression of a place written in `scope` and the steps from it, outermost last.
    fn place_steps(&mut self, scope: &ElaboratorScope, place: BodyExpressionId) -> (BodyExpressionId, Vec<ElementCommitStep>) {
        let mut steps = Vec::new();
        let mut at = self.written_element(scope, place);
        loop {
            match self.state.design.expression_node(at).kind.clone() {
                BodyExpressionKind::Index { expression: expr, index } => {
                    steps.push(ElementCommitStep::Index(index));
                    at = self.written_element(scope, expr);
                }
                // a field of a bundle port or signal is the carrier its leaf stands for: the root of the place (`bundles.rs`), and
                // the element of an array of bundles it is in names the first levels of that leaf (`tx[k].a`, struct of arrays)
                BodyExpressionKind::Field { .. } if let Some(place) = self.state.design.bundle_place(at).filter(|place| self.state.design.leaf_owner(place.declaration).is_some()) => {
                    steps.extend(place.elements.iter().rev().map(|index| ElementCommitStep::Index(*index)));
                    break;
                }
                // a port or a signal of an instance (`inst.name`) is the root of the place, whose elements the steps name
                BodyExpressionKind::Field { resolution: PomResolution::Declaration(item), .. } if matches!(self.state.design.declaration_data(item).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_)) => break,
                BodyExpressionKind::Field { expression: expr, name, .. } => {
                    steps.push(ElementCommitStep::Field { inner: expr, name: name.text });
                    at = self.written_element(scope, expr);
                }
                // a part of what a `let` of a reference type names is that part of what it stands for (`references.rs`)
                _ if !steps.is_empty() && let Some(bound) = self.bound_name(scope, at) => at = self.written_element(scope, bound),
                _ => break,
            }
        }
        steps.reverse();
        (at, steps)
    }

    /// The port or signal declaration a root expression names.
    pub(super) fn root_declaration(&mut self, scope: &ElaboratorScope, root: BodyExpressionId) -> Option<crate::pom::DeclarationId> {
        if let Some(leaf) = self.structure().bundle_leaf(scope, root) {
            return Some(leaf.declaration);
        }
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(root).kind else { return None };
        match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
            Some(crate::pom::PomResolution::Declaration(decl)) => Some(decl),
            _ => None,
        }
    }

    /// `P0004` for the step `step` of a place, which the checker gives no type.
    fn untyped_place(&mut self, step: &str) {
        self.internal_error(&format!("the place of a definition or a commit is {step}, which the checker gives no type"));
    }
}
