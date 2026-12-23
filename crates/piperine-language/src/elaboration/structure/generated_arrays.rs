//! Generated items as arrays (part III §8.2.7, §8.2.23, §8.2.24): an item written in generation is an array with one level for
//! each generation `for` around it, keyed by the iteration. An array holds the elements the generation elaborated and no other:
//! they are stored one after another in the order of their iterations, and [`GeneratedPlaces`] maps the indexes of an iteration
//! to the stored place, or to none for an iteration whose arm declares no element (a gap). An index known at elaboration reads
//! the map: a place with no element is `E0342`. An index the run computes reads the map as a constant table and ends the run at
//! a place with no element (`E0105`). An array with a gap has no value as a whole; one with none needs no map at all.

use std::sync::Arc;

use piperine_ir::{Expression, ExpressionId as LoweredExpr, IrOrigin, ValueType};

use super::StructureLowering;
use super::generation::GeneratedItems;
use crate::elaboration::digital::DigitalLowering;
use crate::elaboration::digital::carrier_arrays::ArrayShape;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::{Diagnostic, Span};
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, FileId, GenerationData};

/// What the table of a gapped array holds at a place with no element: no array has as many.
const NO_ELEMENT: u64 = u64::MAX;

/// The places of a generated array: how many iterations each generation `for` around it has, and which of them elaborated an
/// element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::elaboration) struct GeneratedPlaces {
    /// The item, which a diagnostic names.
    declaration: DeclarationId,
    /// The iterations of each `for` around the item, outermost first.
    trips: Arc<[u64]>,
    /// The places that hold an element, row-major over `trips` and ascending: the stored element `k` is at the place `held[k]`.
    /// `None` when every place holds one.
    held: Option<Arc<[u64]>>,
}

/// Why an index names no element of an array.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::elaboration) enum AbsentElement {
    /// The index `at` of the level `level` is past its `length`.
    PastEnd {
        /// The level, outermost 0.
        level: usize,
        /// The index.
        at: u64,
        /// The length of the level.
        length: u64,
    },
    /// The iteration with these ordinals declared no element.
    NotElaborated {
        /// One ordinal per generation `for`, outermost first.
        ordinals: Vec<u64>,
        /// Whether the indexes name this very element, not a run of elements it is one of.
        named: bool,
    },
}

impl GeneratedPlaces {
    /// These places under the name of `binding`: a `let` item has none of its own, and each name it binds is an array.
    pub(in crate::elaboration) fn naming(&self, binding: DeclarationId) -> GeneratedPlaces {
        GeneratedPlaces { declaration: binding, ..self.clone() }
    }

    /// The number of generation levels.
    pub(in crate::elaboration) fn levels(&self) -> usize {
        self.trips.len()
    }

    /// The iterations of each level.
    pub(in crate::elaboration) fn trips(&self) -> &[u64] {
        &self.trips
    }

    /// The number of elements stored.
    pub(in crate::elaboration) fn stored(&self) -> u64 {
        match &self.held {
            Some(held) => held.len() as u64,
            None => self.trips.iter().product(),
        }
    }

    /// The places that hold an element, when some do not.
    pub(in crate::elaboration) fn held(&self) -> Option<&[u64]> {
        self.held.as_deref()
    }

    /// The ordinals of the place `place`.
    pub(in crate::elaboration) fn ordinals(&self, place: u64) -> Vec<u64> {
        let mut rest = place;
        let mut below: u64 = self.trips.iter().product();
        let mut ordinals = Vec::with_capacity(self.trips.len());
        for trips in self.trips.iter() {
            below /= (*trips).max(1);
            ordinals.push(rest / below.max(1));
            rest %= below.max(1);
        }
        ordinals
    }

    /// The place of the stored element `stored`.
    pub(in crate::elaboration) fn place_of(&self, stored: u64) -> u64 {
        match &self.held {
            Some(held) => held.get(stored as usize).copied().unwrap_or(stored),
            None => stored,
        }
    }

    /// The stored run `(first, length)` of the places from `start` to `start + length`; the first of them that holds no element
    /// when one does not.
    fn run(&self, start: u64, length: u64) -> Result<(u64, u64), u64> {
        let Some(held) = &self.held else { return Ok((start, length)) };
        let first = held.partition_point(|place| *place < start);
        // the places are ascending: the run is whole when its last place is `length - 1` elements after its first
        if length == 0 || held.get(first + length as usize - 1) == Some(&(start + length - 1)) {
            return Ok((first as u64, length));
        }
        let present = held[first..].iter().zip(start..start + length).take_while(|(place, wanted)| *place == wanted).count() as u64;
        Err(start + present)
    }
}

impl ArrayShape {
    /// The stored run `(first, length)` of the elements below the indexes `indexes`, one per outer level: one element when they
    /// name every level. Why there is none when an index is past its level or an element of the run was not elaborated.
    pub(in crate::elaboration) fn run(&self, indexes: &[u64]) -> Result<(u64, u64), AbsentElement> {
        for (level, (at, length)) in indexes.iter().zip(&self.dims).enumerate() {
            if at >= length {
                return Err(AbsentElement::PastEnd { level, at: *at, length: *length });
            }
        }
        let levels = self.generated.as_ref().map_or(0, GeneratedPlaces::levels);
        let below = |from: usize, to: usize| -> u64 { self.dims[from.min(to)..to].iter().product() };
        let flat = |indexes: &[u64], dims: &[u64]| indexes.iter().zip(dims).fold(0u64, |flat, (at, length)| flat * length + at);
        let split = indexes.len().min(levels);
        let (iterations, inner) = indexes.split_at(split);
        let length = below(indexes.len().max(levels), self.dims.len());
        let offset = flat(inner, &self.dims[levels..]) * length;
        let Some(generated) = &self.generated else { return Ok((offset, length)) };
        let (run, start) = (below(split, levels), flat(iterations, &self.dims) * below(split, levels));
        match generated.run(start, run) {
            // a run of whole generated elements, or a run inside one
            Ok((first, count)) => Ok((first * below(levels, self.dims.len()) + offset, count * length)),
            Err(absent) => Err(AbsentElement::NotElaborated { ordinals: generated.ordinals(absent), named: split == levels }),
        }
    }

    /// Whether some iteration of the array declared no element.
    pub(in crate::elaboration) fn has_gap(&self) -> bool {
        self.generated.as_ref().is_some_and(|places| places.held.is_some())
    }

    /// The record of how the host names the elements of the array of carriers `name`, when the element `k` is not `name[k]`.
    pub(in crate::elaboration) fn element_names(&self, name: &str, origin: IrOrigin) -> Option<piperine_ir::ElementNames> {
        if self.dims.len() < 2 && !self.has_gap() {
            return None;
        }
        let held = self.has_gap().then(|| {
            let below: u64 = self.dims[self.generated.as_ref().map_or(0, GeneratedPlaces::levels)..].iter().product();
            let places = self.generated.as_ref().and_then(GeneratedPlaces::held).unwrap_or(&[]);
            places.iter().flat_map(|place| (0..below).map(move |inner| place * below + inner)).collect()
        });
        Some(piperine_ir::ElementNames { name: name.to_string(), lengths: self.dims.clone(), held, origin })
    }
}

impl GeneratedItems {
    /// The places of the item `item` whose generation `for`s have `trips` iterations: from the iterations that elaborated it.
    fn places_of(&self, item: DeclarationId, loops: &[DeclarationId], trips: Vec<Option<u64>>) -> Option<GeneratedPlaces> {
        let iterations = self.of(item)?;
        let ordinals = |iteration: &super::generation::Iteration| -> Vec<u64> {
            loops.iter().filter_map(|generation| iteration.ordinals.iter().find(|(held, _)| held == generation).map(|(_, ordinal)| u64::from(*ordinal))).collect()
        };
        // a range that reads the variable of a `for` around it has no one length: the array is as long as its longest row
        let trips: Vec<u64> = trips
            .into_iter()
            .enumerate()
            .map(|(level, known)| known.unwrap_or_else(|| iterations.iter().filter_map(|iteration| ordinals(iteration).get(level).map(|at| at + 1)).max().unwrap_or(0)))
            .collect();
        let whole = iterations.len() as u64 == trips.iter().product::<u64>();
        let held = (!whole).then(|| iterations.iter().map(|iteration| ordinals(iteration).iter().zip(&trips).fold(0u64, |place, (at, length)| place * length + at)).collect());
        Some(GeneratedPlaces { declaration: item, trips: trips.into(), held })
    }
}

impl StructureLowering<'_, '_, '_> {
    /// The generation of the module of the frame `frame`.
    pub(in crate::elaboration) fn generation_of_frame(&mut self, frame: usize) -> &mut GeneratedItems {
        self.expand_reached_generation(frame);
        let structure = &mut self.elaboration.state.structure;
        match structure.generated.frame == frame {
            true => &mut structure.generated,
            false => &mut structure.frames[frame].generated,
        }
    }

    /// The places of the generated array the item `decl` of the frame `frame` is: `None` for an item with no generation `for`
    /// around it. A field of a bundle has the places of the bundle.
    pub(in crate::elaboration) fn generated_places(&mut self, decl: DeclarationId, frame: usize) -> Option<GeneratedPlaces> {
        let item = self.state.design.leaf_owner(decl).unwrap_or(decl);
        let known = self.generation_of_frame(frame);
        if let Some(places) = known.places.get(&item) {
            return Some(places.clone());
        }
        known.of(item)?;
        let loops = self.generation_loops(item);
        if loops.is_empty() {
            return None;
        }
        let trips = loops.iter().map(|generation| self.trips_of(*generation, frame)).collect();
        let known = self.generation_of_frame(frame);
        let places = known.places_of(item, &loops, trips)?;
        known.places.insert(item, places.clone());
        Some(places)
    }

    /// The signals of the body written in a generation `for` that no iteration elaborated, a field of a bundle each: arrays of no
    /// element, of a range with no iteration or in an arm that was not elaborated.
    pub(in crate::elaboration) fn unelaborated_signals(&self) -> Vec<DeclarationId> {
        let items: Vec<DeclarationId> = self
            .state
            .structure
            .generated
            .never_elaborated()
            .filter(|item| matches!(self.state.design.declaration_data(*item).kind, DeclarationKind::Signal(_)) && !self.generation_loops(*item).is_empty())
            .collect();
        self.state.design.module_items(&items)
    }

    /// The iterations of the `for` `generation` of the frame `frame`; `None` when its range reads the variable of a `for` around it.
    fn trips_of(&mut self, generation: DeclarationId, frame: usize) -> Option<u64> {
        let DeclarationKind::Generation(GenerationData::For { iter, .. }) = &self.state.design.declaration_data(generation).kind else { return None };
        let iterable = *iter;
        let bindings = self.frame_bindings(frame);
        let BodyExpressionKind::Range { low: Some(low), high: Some(high), inclusive } = self.state.design.expression_node(iterable).kind else {
            return self.state.constants.element_count(iterable, &bindings).ok();
        };
        let mut bound = |bound| match self.state.constants.value(bound, &bindings) {
            Ok(piperine_ir::TypeConstant::Integer(value)) => Some(value),
            _ => None,
        };
        let (first, last) = (bound(low)?, bound(high)?);
        u64::try_from((last + i128::from(inclusive) - first).max(0)).ok()
    }

    /// `E0342` for the element `absent` of the array of `places`, asked for at `span`: past its end, or not elaborated. One of a
    /// run of elements is the reason the array, or the part of it that is named, has no value as a whole.
    pub(in crate::elaboration) fn report_absent_element(&mut self, file: FileId, span: Span, places: &GeneratedPlaces, absent: &AbsentElement) {
        let decl = places.declaration;
        let (ordinals, named) = match absent {
            AbsentElement::PastEnd { at, length, .. } => return self.refer_outside_generation(file, span, decl, Some((*at, *length))),
            AbsentElement::NotElaborated { ordinals, named } => (ordinals, *named),
        };
        let name = self.state.design.declaration_data(decl).name.as_ref().map_or("", |name| name.text.as_str()).to_string();
        let element = format!("{name}{}", ArrayShape::subscript_text(ordinals));
        self.report(file, Diagnostic::new("E0342", GeneratedPlaces::absent_message(&name, &element, named), span, "no such generated item"));
    }
}

impl GeneratedPlaces {
    /// The text of `E0342` for the element `element` of the generated array `name` that no iteration elaborated: named itself
    /// (`named`), or one of the elements a use of the whole array needs.
    pub(in crate::elaboration) fn absent_message(name: &str, element: &str, named: bool) -> String {
        match named {
            true => format!("the generated array `{name}` has no element `{element}`: that iteration takes an arm that does not declare it (§8.2.24)"),
            false => format!("the generated array `{name}` has no value as a whole: it has no element `{element}` (§8.2.7)"),
        }
    }
}

impl DigitalLowering<'_, '_, '_> {
    /// The stored run of the array `shape` its `indexes` name (one per outer level), read at `span`. `None` after a diagnostic:
    /// `E0342` for an element of a generated array that does not exist, `E0104` for an index past the end of a level that is
    /// written in a type, of an array of `what` (§1 rule 11).
    pub(in crate::elaboration) fn stored_run(&mut self, file: FileId, span: Span, shape: &ArrayShape, indexes: &[u64], what: &str) -> Option<(u64, u64)> {
        let absent = match shape.run(indexes) {
            Ok(run) => return Some(run),
            Err(absent) => absent,
        };
        match (&shape.generated, &absent) {
            (Some(places), AbsentElement::PastEnd { level, .. }) if *level < places.levels() => self.structure().report_absent_element(file, span, places, &absent),
            (Some(places), AbsentElement::NotElaborated { .. }) => self.structure().report_absent_element(file, span, places, &absent),
            (_, AbsentElement::PastEnd { at, length, .. }) => {
                let message = format!("the element {at} is out of range for an array of {length}{what} (§1 rule 11)");
                self.report(file, Diagnostic::new("E0104", message, span, "index out of range"));
            }
            (None, AbsentElement::NotElaborated { .. }) => self.internal_error("an array written in no generation lacks an element"),
        }
        None
    }

    /// The diagnostic for the element `indexes`, read from `scope`, name of the array `decl` of the frame `frame`, which holds none: `E0342` for a generated array,
    /// `E0104` for one declared with length 0, since no index is in range (§1 rule 11).
    pub(in crate::elaboration) fn element_of_empty_array(&mut self, scope: &ElaboratorScope, (frame, decl): (usize, DeclarationId), indexes: &[BodyExpressionId], span: Span) {
        let file = scope.values.file;
        if let Some(places) = self.structure().generated_places(decl, frame) {
            let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
            // an index only the run knows is out of range whatever it is: the first element stands for it
            let known = |this: &mut Self, index: &BodyExpressionId| match this.state.constants.value(*index, &bindings) {
                Ok(piperine_ir::TypeConstant::Integer(at)) => u64::try_from(at).unwrap_or(0),
                _ => 0,
            };
            let levels = places.levels();
            let mut at: Vec<u64> = Vec::with_capacity(levels);
            for index in indexes.iter().take(levels) {
                at.push(known(self, index));
            }
            at.resize(levels, 0);
            let shape = ArrayShape { dims: places.trips().to_vec(), generated: Some(places) };
            if self.stored_run(file, span, &shape, &at, " carriers").is_none() {
                return;
            }
        }
        let message = "the element is out of range for an array of 0 carriers (§1 rule 11)".to_string();
        self.report(file, Diagnostic::new("E0104", message, span, "index out of range"));
    }

    /// The array `decl` of the frame `frame` read or handed over as a whole at `span`: `None` after `E0342` for a generated array
    /// with a gap, which has no value as a whole (§8.2.7).
    pub(in crate::elaboration) fn whole_array(&mut self, frame: usize, decl: DeclarationId, file: FileId, span: Span) -> Option<()> {
        let Some(places) = self.structure().generated_places(decl, frame) else { return Some(()) };
        let shape = ArrayShape { dims: places.trips().to_vec(), generated: Some(places) };
        self.stored_run(file, span, &shape, &[], "").map(|_| ())
    }

    /// The stored place of the element `indexes` name, computed in the run: `indexes` one per generation level of `places`, each
    /// lowered. The map is a constant table, one level per `for`, whose own reads end the run past the end; a place that holds no
    /// element ends it too (`E0105`).
    pub(in crate::elaboration) fn run_time_place(&mut self, places: &GeneratedPlaces, indexes: &[LoweredExpr], origin: &IrOrigin) -> LoweredExpr {
        let wide = ValueType::UnsignedInteger(64);
        let (mut entry, mut ty) = self.place_table(places, 0, 0, origin);
        for index in indexes {
            if let ValueType::Array(element, _) = ty {
                ty = *element;
            }
            entry = self.emit(Expression::Index { expression: entry, index: *index }, ty.clone(), origin.clone());
        }
        // the entry is read by the test and by the value, and no local holds it: a guard and an event's argument bind none
        let absent = self.emit(Expression::Integer(i128::from(NO_ELEMENT)), wide.clone(), origin.clone());
        let exists = self.emit(Expression::Binary { operator: piperine_ir::BinaryOp::Ne, left: entry, right: absent }, ValueType::Bool, origin.clone());
        let name = self.state.design.declaration_data(places.declaration).name.as_ref().map_or("", |name| name.text.as_str()).to_string();
        let fault = self.fault_of(&format!("the generated array `{name}` has no element at that index: its iteration did not declare it (§8.2.24)"), &wide, origin);
        self.emit(Expression::If { condition: exists, then: entry, otherwise: fault }, wide, origin.clone())
    }

    /// The table of the stored places below the place `above` of the level `level`: nested arrays, one level per `for`.
    fn place_table(&mut self, places: &GeneratedPlaces, level: usize, above: u64, origin: &IrOrigin) -> (LoweredExpr, ValueType) {
        let wide = ValueType::UnsignedInteger(64);
        let Some(trips) = places.trips.get(level).copied() else {
            let stored = places.run(above, 1).map_or(NO_ELEMENT, |(first, _)| first);
            return (self.emit(Expression::Integer(i128::from(stored)), wide.clone(), origin.clone()), wide);
        };
        let parts: Vec<(LoweredExpr, ValueType)> = (0..trips).map(|at| self.place_table(places, level + 1, above * trips + at, origin)).collect();
        let element = parts.first().map_or(wide, |(_, ty)| ty.clone());
        let ty = ValueType::Array(Box::new(element), trips);
        let parts = parts.into_iter().map(|(part, _)| part).collect();
        (self.emit(Expression::Array(parts), ty.clone(), origin.clone()), ty)
    }

    /// The index `index` of a level of length `length`, computed in the run: one past the length ends the run (`E0105`), for a level
    /// inside another, whose end the bounds of the stored array do not hold.
    pub(in crate::elaboration) fn run_time_level(&mut self, index: LoweredExpr, length: u64, origin: &IrOrigin) -> LoweredExpr {
        let wide = ValueType::UnsignedInteger(64);
        let value = self.emit(Expression::Cast { expression: index, to: wide.clone() }, wide.clone(), origin.clone());
        let end = self.emit(Expression::Integer(i128::from(length)), wide.clone(), origin.clone());
        let inside = self.emit(Expression::Binary { operator: piperine_ir::BinaryOp::LessThan, left: value, right: end }, ValueType::Bool, origin.clone());
        let fault = self.fault_of(&format!("the index is out of range for a level of {length} elements (§1 rule 11)"), &wide, origin);
        self.emit(Expression::If { condition: inside, then: value, otherwise: fault }, wide, origin.clone())
    }

    /// The fault of a run with the text `text`, where a value of type `ty` is expected.
    fn fault_of(&mut self, text: &str, ty: &ValueType, origin: &IrOrigin) -> LoweredExpr {
        let text = self.state.builder.text(text);
        let message = self.emit(Expression::Integer(i128::from(text)), ValueType::Text, origin.clone());
        self.values().emit_panic(message, ty, origin.clone())
    }
}
