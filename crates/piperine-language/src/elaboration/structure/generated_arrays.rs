//! Generated items as arrays (part III §8.2.7, §8.2.23, §8.2.24): an item written in generation is an array with one level for
//! each generation `for` around it, keyed by the iteration. An array holds the elements the generation elaborated and no other:
//! they are stored one after another in the order of their iterations, and [`GeneratedPlaces`] maps the indexes of an iteration
//! to the stored place, or to none for an iteration whose arm declares no element (a gap). An index known at elaboration reads
//! the map: a place with no element is `E0342`. An index the run computes reads the map as a constant table and ends the run at
//! a place with no element (`E0105`). An array with a gap has no value as a whole; one with none needs no map at all.

use std::sync::Arc;

use super::StructureLowering;
use super::generation::GeneratedItems;
use crate::elaboration::digital::carrier_arrays::ArrayShape;
use crate::msl::{Diagnostic, Span};
use crate::pom::{BodyExpressionKind, DeclarationId, DeclarationKind, FileId, GenerationData};

/// What the table of a gapped array holds at a place with no element: no array has as many.
pub(in crate::elaboration) const NO_ELEMENT: u64 = u64::MAX;

/// The places of a generated array: how many iterations each generation `for` around it has, and which of them elaborated an
/// element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::elaboration) struct GeneratedPlaces {
    /// The item, which a diagnostic names.
    pub(in crate::elaboration) declaration: DeclarationId,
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
    /// The places of the item `item` whose generation `for`s have `trips` iterations: from the iterations that elaborated it.
    fn of_item(items: &GeneratedItems, item: DeclarationId, loops: &[DeclarationId], trips: Vec<Option<u64>>) -> Option<GeneratedPlaces> {
        let iterations = items.of(item)?;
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
    pub(in crate::elaboration) fn run(&self, start: u64, length: u64) -> Result<(u64, u64), u64> {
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
        let loops = self.state.design.generation_loops(item);
        if loops.is_empty() {
            return None;
        }
        let trips = loops.iter().map(|generation| self.trips_of(*generation, frame)).collect();
        let known = self.generation_of_frame(frame);
        let places = GeneratedPlaces::of_item(known, item, &loops, trips)?;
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
            .filter(|item| matches!(self.state.design.declaration_data(*item).kind, DeclarationKind::Signal(_)) && !self.state.design.generation_loops(*item).is_empty())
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

