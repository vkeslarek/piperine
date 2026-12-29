//! The elements of the array a generation makes as digital code reads them (part III §8.2.7, §8.2.24): a constant index is a stored
//! run, or `E0342` where the generation elaborated no element; an index of the run is read through the map of the places.

use piperine_ir::{Expression, ExpressionId as LoweredExpr, IrOrigin, ValueType};

use super::DigitalLowering;
use super::carrier_arrays::ArrayShape;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::structure::generated_arrays::{AbsentElement, GeneratedPlaces, NO_ELEMENT};
use crate::msl::{Diagnostic, Span};
use crate::pom::{BodyExpressionId, DeclarationId, FileId};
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
    /// with a gap, which has no value as a whole (§8.2.7), and for a carrier of an arm that was not elaborated (§8.2.24).
    pub(in crate::elaboration) fn whole_array(&mut self, frame: usize, decl: DeclarationId, file: FileId, span: Span) -> Option<()> {
        self.structure().elaborated_item(frame, decl, file, span)?;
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
        // the entry is read by the test and by the value, each over a read of its own, and no local holds it: a guard and an event's
        // argument bind none
        let taken = self.read_again(entry);
        let absent = self.emit(Expression::Integer(i128::from(NO_ELEMENT)), wide.clone(), origin.clone());
        let exists = self.emit(Expression::Binary { operator: piperine_ir::BinaryOp::Ne, left: entry, right: absent }, ValueType::Bool, origin.clone());
        let name = self.state.design.declaration_data(places.declaration).name.as_ref().map_or("", |name| name.text.as_str()).to_string();
        let fault = self.fault_of(&format!("the generated array `{name}` has no element at that index: its iteration did not declare it (§8.2.24)"), &wide, origin);
        self.emit(Expression::If { condition: exists, then: taken, otherwise: fault }, wide, origin.clone())
    }

    /// The table of the stored places below the place `above` of the level `level`: nested arrays, one level per `for`.
    fn place_table(&mut self, places: &GeneratedPlaces, level: usize, above: u64, origin: &IrOrigin) -> (LoweredExpr, ValueType) {
        let wide = ValueType::UnsignedInteger(64);
        let Some(trips) = places.trips().get(level).copied() else {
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
        let taken = self.read_again(value);
        let inside = self.emit(Expression::Binary { operator: piperine_ir::BinaryOp::LessThan, left: value, right: end }, ValueType::Bool, origin.clone());
        let fault = self.fault_of(&format!("the index is out of range for a level of {length} elements (§1 rule 11)"), &wide, origin);
        self.emit(Expression::If { condition: inside, then: taken, otherwise: fault }, wide, origin.clone())
    }

    /// The fault of a run with the text `text`, where a value of type `ty` is expected.
    fn fault_of(&mut self, text: &str, ty: &ValueType, origin: &IrOrigin) -> LoweredExpr {
        let text = self.state.builder.text(text);
        let message = self.emit(Expression::Integer(i128::from(text)), ValueType::Text, origin.clone());
        self.values().emit_panic(message, None, ty, origin.clone())
    }
}
