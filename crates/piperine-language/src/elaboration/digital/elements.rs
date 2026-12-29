//! Elements of arrays of carriers read in the elaborated body (part II §5.1.8): `mem[i]` reads
//! one element (`Expr::CarrierElement`), `lines[k].prev()` its previous value (`Expr::ElementPrevious`), `lines[i].changed()`
//! read as a `bool` its change (`Expr::ElementChanged`), and `on lines[k].rise()` is an event of that element only
//! (`EventSource::ElementChanged`, `k` folded). A nested array `g[r][c]` is one element of one carrier, row-major:
//! `r * C + c`. A constant index at or past the count is `E0104` naming it (§1 rule 11); an index in an event head that
//! does not fold is `E0188` naming it (QC4: the user chose the const-expression code).

use super::DigitalLowering;
use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, IrOrigin, ValueType};

use super::array_places::ElementRun;
use super::carrier_arrays::ArrayShape;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Diagnostic;
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, PomResolution, BundlePlace};

/// One element of an array carrier a source form names, lowered.
#[derive(Clone, Copy, Debug)]
pub(in crate::elaboration) struct ElementRef {
    /// The array carrier of the body; the first element's, for an array whose elements are carriers of their own.
    pub(in crate::elaboration) carrier: u32,
    /// The number of consecutive carriers the elements of an array of resolved carriers are, one each
    /// (`separate_elements.rs`); `None` for one array carrier.
    pub(in crate::elaboration) separate: Option<u64>,
    /// The element's index as an IR integer expression.
    pub(in crate::elaboration) index: LoweredExpr,
    /// The element when the index folds to a constant.
    pub(in crate::elaboration) constant: Option<u64>,
}

/// Where the elements of an array of carriers are in the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::elaboration) struct ArrayBase {
    /// The one array carrier, or the carrier of element 0.
    pub(in crate::elaboration) carrier: u32,
    /// The number of consecutive carriers the elements are, for an array of resolved carriers (`separate_elements.rs`).
    pub(in crate::elaboration) separate: Option<u64>,
}

impl ArrayBase {
    /// The one carrier `carrier` that holds every element.
    pub(in crate::elaboration) fn of_carrier(carrier: u32) -> ArrayBase {
        ArrayBase { carrier, separate: None }
    }

    /// The element `index` of the array, `constant` when it folds.
    pub(in crate::elaboration) fn element(self, index: LoweredExpr, constant: Option<u64>) -> ElementRef {
        ElementRef { carrier: self.carrier, separate: self.separate, index, constant }
    }
}

/// Which part of an element of an array of carriers a read takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::elaboration) enum DigitalElementPart {
    /// `x[i]`.
    Value,
    /// `x[i].prev()`.
    Previous,
    /// `x[i].changed()`.
    Changed,
}

impl DigitalElementPart {
    /// The read of this part of the element `index` of `carrier`.
    fn of(self, carrier: u32, index: LoweredExpr) -> Expression {
        match self {
            DigitalElementPart::Value => Expression::CarrierElement { carrier, index },
            DigitalElementPart::Previous => Expression::ElementPrevious { carrier, index },
            DigitalElementPart::Changed => Expression::ElementChanged { carrier, index },
        }
    }

    /// The type this part has, of an element of type `element`.
    fn value_type(self, element: &ValueType) -> ValueType {
        match self {
            DigitalElementPart::Changed => ValueType::Bool,
            DigitalElementPart::Value | DigitalElementPart::Previous => element.clone(),
        }
    }
}

/// What looking for an element in a source form found.
pub(in crate::elaboration) enum ElementLookup {
    /// The form is no element of an array of carriers.
    No,
    /// A diagnostic was reported.
    Failed,
    /// The element.
    Found(ElementRef),
    /// The elements of a sub-array of a nested array of carriers (`g[r]`).
    Part(ElementRun),
}

impl DigitalLowering<'_, '_, '_> {
    /// The name `expr` indexes, and its indexes, the outermost level first: `g` and `r`, `c` of `g[r][c]`. A name bound to an array
    /// of carriers or of nodes is the array it stands for, whose own indexes come first (`references.rs`): the array literal itself,
    /// where the run picks an element of one written in place (`written_arrays.rs`).
    pub(in crate::elaboration) fn indexed_name(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> (BodyExpressionId, Vec<BodyExpressionId>) {
        let mut at = self.written_element(scope, expr);
        let mut indexes = Vec::new();
        loop {
            match self.state.design.expression_node(at).kind {
                BodyExpressionKind::Index { expression: inner, index } => {
                    indexes.push(index);
                    at = self.written_element(scope, inner);
                }
                _ => match self.referenced_array(scope, at).filter(|_| !indexes.is_empty()) {
                    Some(array) => at = self.state.design.inside_parentheses(array),
                    None => break,
                },
            }
        }
        indexes.reverse();
        (at, indexes)
    }

    /// Whether one of `indexes` is a range: the place it is written in is the array of the values it covers and names no element
    /// (§1.5.9).
    pub(super) fn names_a_range(&self, indexes: &[BodyExpressionId]) -> bool {
        indexes.iter().any(|index| matches!(self.state.design.expression_node(*index).kind, BodyExpressionKind::Range { .. }))
    }

    /// The element `expr` names when it is `x[i]` (or `g[r][c]`) of an array of carriers of this module, or the handle
    /// bound to one.
    pub(in crate::elaboration) fn element_lookup(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId) -> ElementLookup {
        let named = self.indexed_name(scope, expr);
        self.element_at(scope, expr, named)
    }

    /// The element `indexes` name of the array `at`, or the handle `at` is bound to one, for the expression `expr` that names it.
    pub(super) fn element_at(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, (at, mut indexes): (BodyExpressionId, Vec<BodyExpressionId>)) -> ElementLookup {
        if self.names_a_range(&indexes) {
            return ElementLookup::No;
        }
        // a part of a value that has a history of its own is an element where the run picks it (`part_histories.rs`)
        let written = self.state.design.inside_parentheses(expr);
        if self.state.types.is_part_history(written) {
            return self.history_element(scope, written);
        }
        // a carrier declared inside generation, named inside its loops, is the iteration's element (§8.2.23)
        let generated = self.generated_carrier_levels(scope, at);
        // a field of an element of an array of bundles (`rx[k].valid`) is that element of its leaf (struct of arrays, `bundles.rs`)
        let bundled = self.structure().bundle_leaf(scope, at);
        // a handle bound to an element is that element
        if indexes.is_empty() && generated.is_empty() && !self.structure().is_bundle_element_field(scope, at) {
            return self.element_of_a_handle(scope, at);
        }
        let span = self.state.design.expression_node(expr).span;
        let (frame, decl) = match self.element_place(scope, at, bundled, &mut indexes) {
            Ok(place) => place,
            Err(lookup) => return lookup,
        };
        if self.state.types.carrier_array(decl).is_none() {
            return ElementLookup::No;
        }
        if self.structure().elaborated_item(frame, decl, scope.values.file, span).is_none() {
            return ElementLookup::Failed;
        }
        let separate = self.separate_array(frame, decl);
        let held = if separate.is_none() { self.structure().frame_carrier(frame, decl) } else { None };
        if !indexes.is_empty() && self.state.structure.frames.get(frame).is_some_and(|f| f.empty_arrays.contains(&decl)) {
            self.element_of_empty_array(scope, (frame, decl), &indexes, span);
            return ElementLookup::Failed;
        }
        if let Some((base, shape)) = separate {
            return self.element_among(scope, (base, &shape), (&generated, &indexes), span);
        }
        let Some(carrier) = held else { return ElementLookup::No };
        let Some(shape) = self.carrier_shape_in(scope, frame, decl) else {
            self.not_folded(scope, span, "the length of the array of an element");
            return ElementLookup::Failed;
        };
        self.element_among(scope, (ArrayBase::of_carrier(carrier), &shape), (&generated, &indexes), span)
    }

    /// The element a name with no index reads: that of the handle it is bound to, when it is bound to one.
    fn element_of_a_handle(&mut self, scope: &mut ElaboratorScope, at: BodyExpressionId) -> ElementLookup {
        let bound = match &self.state.design.expression_node(at).kind {
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(decl)) => scope.digital.handles.get(&decl).copied(),
                _ => None,
            },
            _ => None,
        };
        match bound {
            Some(bound) if bound != at => self.element_lookup(scope, bound),
            _ => ElementLookup::No,
        }
    }

    /// The frame and declaration of the array an indexed name reads, `indexes` gaining the elements the path to it
    /// chooses; `Err` with the answer where the name reaches no declaration.
    fn element_place(&mut self, scope: &mut ElaboratorScope, at: BodyExpressionId, bundled: Option<BundlePlace>, indexes: &mut Vec<BodyExpressionId>) -> Result<(usize, DeclarationId), ElementLookup> {
        Ok(match bundled {
            Some(place) => {
                indexes.splice(0..0, place.elements);
                (scope.values.frame, place.declaration)
            }
            // an array of carriers of a placed child (`c.q[1]`, §8.2.8)
            None if self.structure().names_child_item(at) => {
                let Some((frame, item, elements)) = self.structure().reached_place(scope, at) else { return Err(ElementLookup::Failed) };
                indexes.splice(0..0, elements);
                (frame, item)
            }
            None => {
                let BodyExpressionKind::Path(path) = self.state.design.expression_node(at).kind.clone() else { return Err(ElementLookup::No) };
                let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(path).segments.last().map(|s| s.resolution) else { return Err(ElementLookup::No) };
                (scope.values.frame, decl)
            }
        })
    }

    /// What `(fixed, indexes)` name of the array at `base` of shape `shape`: an element, or a sub-array for fewer indexes than
    /// levels.
    fn element_among(&mut self, scope: &mut ElaboratorScope, (base, shape): (ArrayBase, &ArrayShape), (fixed, indexes): (&[u64], &[BodyExpressionId]), span: crate::msl::Span) -> ElementLookup {
        let levels = fixed.len() + indexes.len();
        // more indexes than levels: the rest index the value of the element, which the caller reads first
        if levels > shape.dims.len() {
            return ElementLookup::No;
        }
        if levels < shape.dims.len() {
            return self.named_run(scope, base, shape, (fixed, indexes), span).map_or(ElementLookup::Failed, ElementLookup::Part);
        }
        self.flat_element(scope, base, shape, (fixed, indexes), span).map_or(ElementLookup::Failed, ElementLookup::Found)
    }

    /// The shape of the array of carriers `decl` of the frame `frame`, read from `scope`: another frame than its own is read under that
    /// frame's generic arguments. `None` when a length does not fold.
    fn carrier_shape_in(&mut self, scope: &ElaboratorScope, frame: usize, decl: DeclarationId) -> Option<ArrayShape> {
        let outer = (frame != scope.values.frame).then(|| self.elaboration.state.constants.set_substitution(self.state.structure.frames[frame].substitution.clone()));
        let shape = self.state.constants.typed_carrier_array(decl).and_then(|array| self.shape_in(&array, frame, decl));
        if let Some(outer) = outer {
            self.state.constants.set_substitution(outer);
        }
        shape
    }

    /// The levels of the carrier `root` names that the generation `for`s around the code being lowered fix: the ordinals of
    /// the iterations of the loops that declare it and that `scope` is inside, outermost first (§8.2.23). Empty for a
    /// carrier declared outside generation, or for code outside its loops.
    pub(in crate::elaboration) fn generated_carrier_levels(&mut self, scope: &ElaboratorScope, root: BodyExpressionId) -> Vec<u64> {
        let Some(decl) = self.root_declaration(scope, root) else { return Vec::new() };
        let frame = &self.state.structure.frames[scope.values.frame];
        if !(frame.carriers.contains_key(&decl) || frame.resolved_arrays.contains_key(&decl)) {
            return Vec::new();
        }
        self.iteration_levels(scope, decl)
    }

    /// The levels of the array the carrier or the node `decl` is that the generation `for`s around the code being lowered fix.
    pub(in crate::elaboration) fn iteration_levels(&self, scope: &ElaboratorScope, decl: DeclarationId) -> Vec<u64> {
        match self.state.structure.generated.of(decl) {
            Some(_) => self.implicit_ordinals(decl, &scope.digital.ordinals),
            None => Vec::new(),
        }
    }

    /// The stored element of the array at `base` named by `(fixed, indexes)`, one per level: the levels generation
    /// fixes, then the written indexes. Fewer than the levels name the run of elements below them: its first element when every
    /// index folds, else its number among the runs of that length. The index expression, and the element when every index folds.
    /// `None` after a diagnostic (`stored_run`).
    pub(super) fn flat_element(&mut self, scope: &mut ElaboratorScope, base: ArrayBase, shape: &ArrayShape, (fixed, indexes): (&[u64], &[BodyExpressionId]), span: crate::msl::Span) -> Option<ElementRef> {
        let origin = self.state.locator.origin(scope.values.file, span);
        let mut lowered = Vec::with_capacity(fixed.len() + indexes.len());
        for ordinal in fixed {
            lowered.push(self.emit(Expression::Integer(i128::from(*ordinal)), ValueType::UnsignedInteger(64), origin.clone()));
        }
        // an index over constants, the loop variables of generation and of unrolled loops included, is its constant
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        for index in indexes {
            let folded = match self.state.constants.value(*index, &bindings) {
                Ok(piperine_ir::TypeConstant::Integer(at)) => Some(self.emit(Expression::Integer(at), ValueType::UnsignedInteger(64), origin.clone())),
                _ => None,
            };
            match folded {
                Some(constant) => lowered.push(constant),
                None => lowered.push(self.values().lower_expression(scope, *index)?),
            }
        }
        let mut constants: Vec<Option<u64>> = lowered.iter().map(|e| self.constant_index(*e)).collect();
        for ((index, constant), length) in lowered.iter_mut().zip(&mut constants).zip(&shape.dims) {
            // a generated array names the iteration it lacks (`stored_run`)
            let Some(at) = constant.filter(|at| at >= length && shape.generated.is_none()) else { continue };
            let message = format!("the element {at} is out of range for an array of {length} carriers (§1 rule 11)");
            // code that runs fails where it is reached, as with an index of the run; anywhere else the element does not exist
            if !scope.analog.in_analog_block && !scope.digital.in_reaction {
                self.report(scope.values.file, Diagnostic::new("E0104", message, span, "index out of range"));
                return None;
            }
            let text = self.state.builder.text(&message);
            let why = self.emit(Expression::Integer(i128::from(text)), ValueType::Text, origin.clone());
            *index = self.values().emit_panic(why, None, &ValueType::UnsignedInteger(64), origin.clone());
            *constant = None;
        }
        if let Some(known) = constants.iter().copied().collect::<Option<Vec<u64>>>() {
            let (stored, _) = self.stored_run(scope.values.file, span, shape, &known, " carriers")?;
            let index = match lowered[..] {
                [only] if known[0] == stored => only,
                _ => self.emit(Expression::Integer(i128::from(stored)), ValueType::UnsignedInteger(64), origin),
            };
            return Some(base.element(index, Some(stored)));
        }
        // a level whose index is known is judged here, the others by the run
        for (level, constant) in constants.iter().enumerate() {
            let Some(at) = constant.filter(|at| *at >= shape.dims[level]) else { continue };
            // the levels before it are in range: only this one is reported
            let mut up_to: Vec<u64> = vec![0; level];
            up_to.push(at);
            self.stored_run(scope.values.file, span, shape, &up_to, " carriers");
            return None;
        }
        // which iterations a run of generated elements chosen by the run holds is not known: every one must be there
        if shape.generated.as_ref().is_some_and(|places| lowered.len() < places.levels()) {
            self.stored_run(scope.values.file, span, shape, &[], " carriers")?;
        }
        let index = self.run_time_element(shape, &lowered, &origin);
        Some(base.element(index, None))
    }

    /// The stored element of an array of `shape` at the indexes `lowered`, one per level, some of which only the run
    /// knows: `r * C + c` over the levels, in 64 bits, the levels a generation made with a gap through
    /// their table (`run_time_place`). The one index of an array of one level is itself the element.
    fn run_time_element(&mut self, shape: &ArrayShape, lowered: &[LoweredExpr], origin: &IrOrigin) -> LoweredExpr {
        let mapped = shape.generated.clone().filter(|places| places.held().is_some());
        let (start, mut flat) = match &mapped {
            Some(places) => (places.levels(), Some(self.run_time_place(places, &lowered[..places.levels()], origin))),
            None => (0, None),
        };
        if let ([only], None) = (lowered, flat) {
            return *only;
        }
        let wide = ValueType::UnsignedInteger(64);
        for level in start..lowered.len() {
            let length = shape.dims[level];
            // past the end of a level inside another lies an element of the next row: the level has its own bound
            let at = match flat.is_some() && self.constant_index(lowered[level]).is_none() {
                true => self.run_time_level(lowered[level], length, origin),
                false => self.emit(Expression::Cast { expression: lowered[level], to: wide.clone() }, wide.clone(), origin.clone()),
            };
            flat = Some(match flat {
                None => at,
                Some(before) => {
                    let stride = self.emit(Expression::Integer(i128::from(length)), wide.clone(), origin.clone());
                    let scaled = self.emit(Expression::Binary { operator: BinaryOp::Mul, left: before, right: stride }, wide.clone(), origin.clone());
                    self.emit(Expression::Binary { operator: BinaryOp::Add, left: scaled, right: at }, wide.clone(), origin.clone())
                }
            });
        }
        // an array has at least one level
        flat.unwrap_or_else(|| self.emit(Expression::Integer(0), wide, origin.clone()))
    }

    /// The value of a lowered index when it is a constant.
    pub(super) fn constant_index(&self, index: LoweredExpr) -> Option<u64> {
        match self.state.builder.expression_kind(index) {
            Some(Expression::Integer(n)) => u64::try_from(*n).ok(),
            _ => None,
        }
    }

    /// `x[i]`: one element's value, typed as the carrier's value type.
    pub(in crate::elaboration) fn carrier_element_read(&mut self, scope: &ElaboratorScope, element: ElementRef, origin: IrOrigin) -> LoweredExpr {
        self.element_part(scope, element, DigitalElementPart::Value, origin)
    }

    /// `x[i].prev()`: the value the element had before its last change.
    pub(super) fn element_previous(&mut self, scope: &ElaboratorScope, element: ElementRef, origin: IrOrigin) -> LoweredExpr {
        self.element_part(scope, element, DigitalElementPart::Previous, origin)
    }

    /// `x[i].changed()` read as a `bool`: whether the element changed in this microstep.
    pub(super) fn element_changed(&mut self, scope: &ElaboratorScope, element: ElementRef, origin: IrOrigin) -> LoweredExpr {
        self.element_part(scope, element, DigitalElementPart::Changed, origin)
    }

    /// `part` of one element. In the `analog` block (`AnalogScope::in_analog_block`), an element decided at run time is that
    /// index into the array of every element's `part`: the analog side reads constant elements only. Digital code (a
    /// definition, a guard, a reaction) reads one at a run time element through the array's view (ABI §7.1, `WHOLE_ARRAY`).
    pub(super) fn element_part(&mut self, scope: &ElaboratorScope, element: ElementRef, part: DigitalElementPart, origin: IrOrigin) -> LoweredExpr {
        if let Some(count) = element.separate {
            return self.separate_part(element, count, part, origin);
        }
        let ty = part.value_type(&self.state.digital.structure.carriers[element.carrier as usize].value_type);
        if let Some(at) = element.constant {
            return self.constant_element_part(scope, element.carrier, at, part, origin);
        }
        if scope.analog.in_analog_block {
            let array = self.elements_of_array(scope, element.carrier, part, origin.clone());
            return self.emit(Expression::Index { expression: array, index: element.index }, ty, origin);
        }
        self.emit(part.of(element.carrier, element.index), ty, origin)
    }

    /// `part` of the constant element `at` of the array carrier `carrier`. The `analog` block reads the value and the
    /// previous value of an element through its mirror (`analog_mirror`): the analog side holds one slot per carrier.
    fn constant_element_part(&mut self, scope: &ElaboratorScope, carrier: u32, at: u64, part: DigitalElementPart, origin: IrOrigin) -> LoweredExpr {
        let ty = part.value_type(&self.state.digital.structure.carriers[carrier as usize].value_type);
        match part {
            DigitalElementPart::Value if scope.analog.in_analog_block => {
                let mirror = self.analog_mirror(carrier, at, origin.clone());
                self.emit(Expression::Carrier(mirror), ty, origin)
            }
            DigitalElementPart::Previous if scope.analog.in_analog_block => {
                let mirror = self.analog_mirror(carrier, at, origin.clone());
                self.emit(Expression::Previous(mirror), ty, origin)
            }
            _ => {
                let index = self.emit(Expression::Integer(i128::from(at)), ValueType::UnsignedInteger(64), origin.clone());
                self.emit(part.of(carrier, index), ty, origin)
            }
        }
    }

    /// The array of `part` of every element of the array carrier `carrier`, each a constant element read: how code that
    /// becomes a function reads an array of carriers whole (ABI §7.1).
    pub(in crate::elaboration) fn elements_of_array(&mut self, scope: &ElaboratorScope, carrier: u32, part: DigitalElementPart, origin: IrOrigin) -> LoweredExpr {
        let held = self.state.digital.structure.carriers[carrier as usize].clone();
        let count = held.count.unwrap_or(0);
        let ty = part.value_type(&held.value_type);
        let mut parts = Vec::with_capacity(count as usize);
        for at in 0..count {
            parts.push(self.constant_element_part(scope, carrier, at, part, origin.clone()));
        }
        self.emit(Expression::Array(parts), ValueType::Array(Box::new(ty), count), origin)
    }

    /// The scalar carrier that mirrors the element `at` of the array carrier `carrier` for the `analog` block: a signal
    /// `<array>$analog[<at>]` defined as that element, made once per body. The analog side holds one slot per carrier
    /// it reads, the size of one value; the definition is a function of the digital side, re-run when the element
    /// changes, so the mirror and the element hold one value at every instant.
    fn analog_mirror(&mut self, carrier: u32, at: u64, origin: IrOrigin) -> u32 {
        if let Some(mirror) = self.state.digital.structure.analog_mirrors.get(&(carrier, at)) {
            return *mirror;
        }
        let held = self.state.digital.structure.carriers[carrier as usize].clone();
        let name = piperine_ir::CarrierRole::analog_mirror_name(&held.name, at);
        let mirror = self.add_carrier(piperine_ir::Carrier { name, value_type: held.value_type.clone(), role: piperine_ir::CarrierRole::Internal, initial_value: None, origin: origin.clone(), count: None });
        let index = self.emit(Expression::Integer(i128::from(at)), ValueType::UnsignedInteger(64), origin.clone());
        let value = self.emit(Expression::CarrierElement { carrier, index }, held.value_type, origin.clone());
        self.state.digital.structure.drives.push(piperine_ir::Drive { carrier: mirror, value, after: None, origin, element: None, path: Vec::new() });
        self.state.digital.structure.analog_mirrors.insert((carrier, at), mirror);
        mirror
    }

    /// The element a receiver names, folded, `what` it is in the message: the mismatch of a constant expected naming the index
    /// when it does not fold (QC4, `E0188`, the code of a non-constant where a constant is required).
    pub(super) fn folded_element(&mut self, scope: &ElaboratorScope, recv: BodyExpressionId, element: ElementRef, what: &str) -> Option<u64> {
        if element.constant.is_none() {
            let written = self.receiver_as_written(scope, recv);
            let span = self.state.design.expression_node(written).span;
            self.not_folded(scope, span, what);
        }
        element.constant
    }

    /// `recv`, or the expression the caller wrote for it when it is a handle bound by an inlined call (`self` of a method of
    /// `std`): the one whose source text a diagnostic can quote.
    fn receiver_as_written(&self, scope: &ElaboratorScope, recv: BodyExpressionId) -> BodyExpressionId {
        let peeled = self.named_place(scope, recv);
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(peeled).kind else { return recv };
        let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution) else { return recv };
        match scope.digital.handles.get(&decl) {
            Some(bound) if *bound != peeled => self.receiver_as_written(scope, *bound),
            _ => recv,
        }
    }
}

impl DigitalLowering<'_, '_, '_> {
    /// `E0188` for a constant expected where `what` (the source text at `span`) does not fold at
    /// elaboration: it names the expression written.
    pub(in crate::elaboration) fn not_folded(&mut self, scope: &ElaboratorScope, span: crate::msl::Span, what: &str) {
        let text = self.state.design.file_data(scope.values.file).text.get(span.start..span.end).unwrap_or("").to_string();
        let message = format!("not a const expression: {what} must fold at elaboration, and `{text}` does not");
        self.report(scope.values.file, Diagnostic::new("E0188", message, span, "not a const expression"));
    }
}

impl DigitalLowering<'_, '_, '_> {
    /// The run of stored elements `(fixed, indexes)`, the levels generation fixes and then the written ones, name of an array of
    /// `shape`, `(first, length)`: each index folded over the frame's constants and the loop variables of `scope` (§8.2.23). `None` after a diagnostic: an index
    /// that does not fold is `E0188` naming it (QC4), one that names no element that of `stored_run`.
    pub(in crate::elaboration) fn element_run(&mut self, scope: &ElaboratorScope, shape: &ArrayShape, (fixed, indexes): (&[u64], &[BodyExpressionId]), whole: crate::msl::Span) -> Option<(u64, u64)> {
        if fixed.len() + indexes.len() > shape.dims.len() {
            return None;
        }
        let mut known = fixed.to_vec();
        known.extend(self.folded_indexes(scope, indexes, None, "the element of a connection")?);
        let span = indexes.last().map_or(whole, |index| self.state.design.expression_node(*index).span);
        self.stored_run(scope.values.file, span, shape, &known, "")
    }

    /// The constants of `indexes`, over the frame's constants and the loop variables of `scope`. `None` after `E0188` for the
    /// first that has none, which names as `what` that index, or the whole expression at `whole`.
    pub(super) fn folded_indexes(&mut self, scope: &ElaboratorScope, indexes: &[BodyExpressionId], whole: Option<crate::msl::Span>, what: &str) -> Option<Vec<u64>> {
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        let mut known = Vec::with_capacity(indexes.len());
        for index in indexes {
            let Some(at) = self.folded_index(*index, &bindings).and_then(|at| u64::try_from(at).ok()) else {
                let span = whole.unwrap_or(self.state.design.expression_node(*index).span);
                self.not_folded(scope, span, what);
                return None;
            };
            known.push(at);
        }
        Some(known)
    }

    /// The nodes the argument `arg` names in an array of nodes: the terminals of the whole array, of a sub-array `g[r]` of a
    /// nested one, or of one element (one terminal, and `true`: an element, no array). `Some(None)` when `arg` names no array
    /// of nodes; `None` after a diagnostic: an index that does not fold after unrolling (QC4, `E0188` naming it), or a
    /// constant past the end (`E0104`).
    fn node_run(&mut self, scope: &ElaboratorScope, arg: BodyExpressionId) -> Option<Option<(Vec<piperine_ir::Terminal>, bool)>> {
        let (at, mut indexes) = self.indexed_name(scope, arg);
        if self.names_a_range(&indexes) {
            return Some(None);
        }
        // a name of this module, a field of a bundle of it (at the element of an array of bundles it names, in front of the written
        // indexes: `d[k].p` is the element `k` of the leaf `d.p`), or a `pub` array of nodes of a placed child (`c.tap[k]`)
        let (frame, decl) = match self.state.design.expression_node(at).kind.clone() {
            BodyExpressionKind::Path(path) => {
                let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(path).segments.last().map(|s| s.resolution) else { return Some(None) };
                (scope.values.frame, decl)
            }
            BodyExpressionKind::Field { .. } if let Some(place) = self.structure().bundle_leaf(scope, at) => {
                indexes.splice(0..0, place.elements);
                (scope.values.frame, place.declaration)
            }
            BodyExpressionKind::Field { .. } => {
                let (frame, item, elements) = self.structure().reached_place(scope, at)?;
                indexes.splice(0..0, elements);
                if !self.structure().reach_node_array(frame, item) {
                    return Some(None);
                }
                (frame, item)
            }
            // a node of an array of them written in place, at an index that names none of its elements (`written_arrays.rs`)
            _ if !indexes.is_empty() && self.is_written_array(at) => {
                let known = self.folded_indexes(scope, &indexes, None, "the index of an array of nodes")?;
                let shape = ArrayShape::dense(vec![self.written_items(at).len() as u64]);
                let span = self.state.design.expression_node(arg).span;
                self.stored_run(scope.values.file, span, &shape, &known[..1], " nodes")?;
                return Some(None);
            }
            _ => return Some(None),
        };
        // the code of a child reads its own arrays of nodes by name, and its frame holds each once it is reached
        let is_elaborated = !self.state.structure.generated.of(decl).is_some_and(Vec::is_empty);
        if frame == scope.values.frame && is_elaborated && self.state.structure.frames.get(frame).is_some_and(|held| held.is_reached()) && self.state.types.node_array(decl).is_some() {
            self.structure().reach_node_array(frame, decl);
        }
        let Some(shape) = self.state.structure.frames.get(frame).and_then(|f| f.node_shapes.get(&decl)).cloned() else {
            // a node of an arm that was not elaborated (§8.2.24)
            if self.state.structure.generated.of(decl).is_some_and(Vec::is_empty) {
                let span = self.state.design.expression_node(arg).span;
                if let Some(places) = self.structure().generated_places(decl, frame) {
                    let none = ArrayShape { dims: places.trips().to_vec(), generated: Some(places) };
                    let known = self.folded_indexes(scope, &indexes[..indexes.len().min(none.dims.len())], None, "the index of an array of nodes")?;
                    self.stored_run(scope.values.file, span, &none, &known, " nodes")?;
                    // a range of no iteration makes the array of no node
                    return Some(Some((Vec::new(), false)));
                }
                self.elaboration.structure().refer_outside_generation(scope.values.file, span, decl, None);
                return None;
            }
            return Some(None);
        };
        let span = self.state.design.expression_node(arg).span;
        // an array port of a placement whose elements the placer connects one by one (`[a, gnd]`), and an array of signals with an
        // element that is an explicit node, are no run of the body's nodes
        let connected = self.state.structure.frames.get(frame).and_then(|f| f.node_elements.get(&decl)).cloned();
        let first = match &connected {
            Some(_) => 0,
            None => {
                let Some(piperine_ir::Terminal::Node(first)) = self.structure().frame_node(frame, decl) else { return Some(None) };
                first
            }
        };
        // inside the generation `for`s that declare the array, the name is the iteration's element (§8.2.23)
        let mut named = if frame == scope.values.frame { self.implicit_ordinals(decl, &scope.digital.ordinals) } else { Vec::new() };
        if indexes.len() + named.len() > shape.dims.len() {
            self.internal_error("an index of an array of nodes past its levels, which the checker types as no array");
            return None;
        }
        named.extend(self.folded_indexes(scope, &indexes, None, "the index of an array of nodes")?);
        let (start, below) = self.stored_run(scope.values.file, span, &shape, &named, " nodes")?;
        let start = start as usize;
        let terminals = match connected {
            Some(elements) => elements[start..start + below as usize].to_vec(),
            None => (0..below as u32).map(|k| piperine_ir::Terminal::Node(first + start as u32 + k)).collect(),
        };
        Some(Some((terminals, named.len() == shape.dims.len())))
    }

    /// The node `bl[k]` of an array of nodes names (`g[r][c]` of a nested one): its terminal. `Some(None)` when `arg` is no
    /// element of an array of nodes; `None` after a diagnostic (`node_run`).
    pub(in crate::elaboration) fn node_element(&mut self, scope: &ElaboratorScope, arg: BodyExpressionId) -> Option<Option<piperine_ir::Terminal>> {
        match self.node_run(scope, arg)? {
            Some((terminals, true)) => Some(terminals.first().copied()),
            Some(_) => {
                self.internal_error("an array of nodes where one node is named, which the checker refuses");
                None
            }
            None => Some(None),
        }
    }

    /// The terminals an argument at an array port of nodes gives the child: the nodes of the whole array or of a
    /// sub-array, one terminal each. `None` after a diagnostic.
    pub(in crate::elaboration) fn node_array_terminals(&mut self, scope: &ElaboratorScope, arg: BodyExpressionId) -> Option<Vec<piperine_ir::Terminal>> {
        match self.node_run(scope, arg)? {
            Some((terminals, false)) => Some(terminals),
            _ => {
                let message = "an expression that names no array of nodes is connected to an array port of nodes: a node port takes nodes, by name or in `[a, b]` (§8.1.11)";
                let span = self.state.design.expression_node(arg).span;
                self.report(scope.values.file, Diagnostic::new("E0315", message, span, "names no nodes"));
                None
            }
        }
    }
}

impl DigitalLowering<'_, '_, '_> {
    /// The array carrier an argument at a carrier port names through `x[k]` or a sub-array `g[r]`, and the window of it
    /// the child's port is given: one element (`length` `None`) or the run of a sub-array. The outer `None` when `arg`
    /// is no part of an array of carriers; `Some(None)` after a diagnostic (an index that does not fold is `E0188`
    /// naming it, a constant past the end `E0104`).
    pub(in crate::elaboration) fn carrier_window(&mut self, scope: &ElaboratorScope, arg: BodyExpressionId) -> Option<Option<(u32, Option<piperine_ir::CarrierWindow>)>> {
        let (at, mut indexes) = self.indexed_name(scope, arg);
        // a range of the elements is the array of their values, an expression (§1.5.9)
        if self.names_a_range(&indexes) {
            return None;
        }
        // a field of an element of an array of bundles (`rx[k].valid`) is that element of its leaf (struct of arrays, `bundles.rs`)
        let decl = match self.structure().bundle_leaf(scope, at) {
            Some(place) => {
                indexes.splice(0..0, place.elements);
                place.declaration
            }
            None => {
                let BodyExpressionKind::Path(path) = self.state.design.expression_node(at).kind.clone() else { return None };
                let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(path).segments.last().map(|s| s.resolution) else { return None };
                decl
            }
        };
        let array = self.state.constants.typed_carrier_array(decl)?;
        let span = self.state.design.expression_node(arg).span;
        if !indexes.is_empty() && self.state.structure.frames.get(scope.values.frame).is_some_and(|f| f.empty_arrays.contains(&decl)) {
            self.element_of_empty_array(scope, (scope.values.frame, decl), &indexes, span);
            return Some(None);
        }
        let carrier = self.structure().frame_carrier(scope.values.frame, decl)?;
        let shape = self.shape_in(&array, scope.values.frame, decl)?;
        // a carrier declared inside generation, named inside its loops, is the iteration's element (§8.2.23)
        let generated = self.generated_carrier_levels(scope, at);
        let levels = generated.len() + indexes.len();
        // more indexes than levels: the rest index the value of an element, an expression that is no part of the array
        if levels > shape.dims.len() {
            return None;
        }
        if levels == 0 {
            // a generated array with a gap has no value as a whole (§8.2.7)
            return Some(self.whole_array(scope.values.frame, decl, scope.values.file, span).map(|()| (carrier, None)));
        }
        let mut named = generated;
        let Some(known) = self.folded_indexes(scope, &indexes, Some(span), "the element of a connection") else { return Some(None) };
        named.extend(known);
        let Some((first, length)) = self.stored_run(scope.values.file, span, &shape, &named, " carriers") else { return Some(None) };
        let window = piperine_ir::CarrierWindow { first, length: (levels < shape.dims.len()).then_some(length) };
        Some(Some((carrier, Some(window))))
    }
}
