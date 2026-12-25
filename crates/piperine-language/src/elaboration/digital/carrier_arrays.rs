//! Arrays of carriers and of nodes declared (part II §5.1.8): a `signal` or a port
//! `[N; K]` of a discrete nature is **one** carrier of the body with `count` elements of its value type (a nested
//! array is one carrier of the product of the lengths, row-major: `x[r][c]` is element `r * C + c`), so a design holds
//! no storage proportional to `K` beyond what is written. Its initial value is `[x; K]` (every element starts at `x`) or
//! `[a, b, c]` (each element its own), kept on the carrier as one element's value or an array constant. An array of
//! nodes `[Electrical; K]` is `K` nodes of the body named `bl[0]` to `bl[K-1]` (an MNA unknown each is inherent), kept
//! under one name by a `NodeArray` (the host reads `Top.bl[2]` and `Top.bl`).

use super::DigitalLowering;
use piperine_ir::{AggregateData, IrOrigin, TypeConstant, NodeArray, ValueType};

use crate::elaboration::constants::{Bindings, PlacedLength};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::structure::generated_arrays::{AbsentElement, GeneratedPlaces};
use crate::pom::{BundlePlace, DeclarationId, BodyExpressionId, BodyExpressionKind};
use crate::types::{Length, CheckedType, Substitution};

/// Why the length of an array type has no value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::elaboration) enum LengthFault {
    /// The length does not fold to a constant.
    NotConstant,
    /// The length folds to this negative number.
    Negative(i128),
    /// The length folds past the limit of Appendix C.2.1: what is wrong with it, naming the number.
    PastLimit(String),
}

/// The shape of a declared array: its lengths from the outermost level in, and the elements it holds. An array the source writes
/// holds one at each place; one a generation made holds those its iterations elaborated (`generated_arrays.rs`), stored one after
/// another in the order of their places.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::elaboration) struct ArrayShape {
    /// One length per nesting level, outermost first.
    pub(in crate::elaboration) dims: Vec<u64>,
    /// The places of the outer levels, for the ones a generation makes.
    pub(in crate::elaboration) generated: Option<GeneratedPlaces>,
}

impl ArrayShape {
    /// The shape of an array of the lengths `dims` that holds an element at every place.
    pub(in crate::elaboration) fn dense(dims: Vec<u64>) -> ArrayShape {
        ArrayShape { dims, generated: None }
    }

    /// The shape itself, whose elements 64 bits count: [`LengthFault::PastLimit`] when they do not. One length of zero leaves none,
    /// whatever the others are.
    fn counted(self) -> Result<ArrayShape, LengthFault> {
        let (generated, inner) = match &self.generated {
            Some(places) => (places.stored(), &self.dims[places.levels()..]),
            None => (1, self.dims.as_slice()),
        };
        let fits = inner.contains(&0) || inner.iter().try_fold(generated, |count, length| count.checked_mul(*length)).is_some();
        if fits { Ok(self) } else { Err(LengthFault::PastLimit(format!("an array of the shape {} holds more elements than 64 bits count", self.text()))) }
    }

    /// The lengths as written, outermost first: `[2][4]`.
    fn text(&self) -> String {
        self.dims.iter().map(|length| format!("[{length}]")).collect()
    }

    /// The number of generated elements and the number of elements each holds.
    fn parts(&self) -> (u64, u64) {
        match &self.generated {
            Some(places) => (places.stored(), self.dims[places.levels()..].iter().product()),
            None if self.dims.contains(&0) => (1, 0),
            None => (1, self.dims.iter().product()),
        }
    }

    /// The number of elements the array holds.
    pub(in crate::elaboration) fn count(&self) -> u64 {
        let (generated, inner) = self.parts();
        generated * inner
    }

    /// The subscripts of the stored element `stored`: `[1][0]` for element 2 of a `[2][2]` array, `[3]` for element 2 of a
    /// generated array whose iteration 1 declared none.
    pub(in crate::elaboration) fn subscripts(&self, stored: u64) -> String {
        ArrayShape::subscript_text(&self.indexes(stored))
    }

    /// The index in each level, outermost first, of the stored element `stored`: `1, 0` for element 2 of a `[2][2]` array, `3` for
    /// element 2 of a generated array whose iteration 1 declared none.
    pub(in crate::elaboration) fn indexes(&self, stored: u64) -> Vec<u64> {
        let (_, inner) = self.parts();
        let mut rest = match &self.generated {
            Some(places) => places.place_of(stored / inner) * inner + stored % inner,
            None => stored,
        };
        let mut indexes = Vec::with_capacity(self.dims.len());
        for level in 0..self.dims.len() {
            let below: u64 = self.dims[level + 1..].iter().product();
            indexes.push(rest / below);
            rest %= below;
        }
        indexes
    }

    /// `[1][0]` for the indexes 1 and 0.
    pub(in crate::elaboration) fn subscript_text(indexes: &[u64]) -> String {
        indexes.iter().map(|index| format!("[{index}]")).collect()
    }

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
        self.generated.as_ref().is_some_and(|places| places.held().is_some())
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

/// What the elements of an array start at.
enum ElementStarts {
    /// Every element at one value.
    Every(TypeConstant),
    /// Each element at its own, row-major.
    Each(Vec<TypeConstant>),
}

impl DigitalLowering<'_, '_, '_> {
    /// Whether `decl` is an array of carriers of length 0 in `frame` (§1.2.3: the length is known and not negative, so
    /// zero is legal): it has no element, so the body gets no carrier for it.
    pub(in crate::elaboration) fn is_empty_array(&mut self, frame: usize, decl: DeclarationId) -> bool {
        let Some(array) = self.state.constants.typed_carrier_array(decl) else { return false };
        self.shape_in(&array, frame, decl).is_some_and(|shape| shape.count() == 0)
    }

    /// Keeps the name of the array `decl` of no element in the body's record, under the prefix of its `frame` (a hoisted
    /// placement's array is `p.none`, like its carriers): a host that names it reads the empty array.
    pub(super) fn record_empty_array(&mut self, frame: usize, decl: DeclarationId) {
        let declared = self.state.design.declaration_data(decl).name.as_ref().map_or("", |n| n.text.as_str());
        let name = format!("{}{declared}", self.state.structure.frames[frame].prefix);
        self.elaboration.state.digital.structure.empty_arrays.push(piperine_ir::EmptyArray { name, origin: self.state.locator.declaration(decl) });
    }

    /// Keeps how a host names the elements of the array of carriers `decl` of `frame`, the carrier `carrier` of the body, when its
    /// element `k` is not `name[k]`: one of several levels, or one a generation made with a gap.
    pub(super) fn record_element_names(&mut self, frame: usize, decl: DeclarationId, carrier: u32) {
        let Some(array) = self.state.constants.typed_carrier_array(decl) else { return };
        let Some(shape) = self.shape_in(&array, frame, decl) else { return };
        let held = &self.state.digital.structure.carriers[carrier as usize];
        if let Some(names) = shape.element_names(&held.name, held.origin.clone()) {
            self.elaboration.state.digital.structure.element_names.push(names);
        }
    }

    /// The shape of the array type `ty` of the declaration `decl` of `frame`: a length that reads a param is folded over the
    /// frame's params (§8.1.2, QC2). `None` when a length does not fold.
    pub(in crate::elaboration) fn shape_in(&mut self, ty: &CheckedType, frame: usize, decl: DeclarationId) -> Option<ArrayShape> {
        self.shape_of_declaration(ty, frame, decl).ok()
    }

    /// The shape of the array type `ty` of the declaration `decl` of `frame`: the levels the generation around `decl` makes with
    /// the places its iterations elaborated, then the levels its own type writes.
    fn shape_of_declaration(&mut self, ty: &CheckedType, frame: usize, decl: DeclarationId) -> Result<ArrayShape, LengthFault> {
        let bindings = self.frame_bindings(frame);
        let Some(places) = self.structure().generated_places(decl, frame) else { return self.shape_over(ty, &bindings) };
        let mut inner = ty;
        for _ in 0..places.levels() {
            if let CheckedType::Array(element, _) = inner {
                inner = element;
            }
        }
        let mut dims = places.trips().to_vec();
        dims.extend(self.shape_over(inner, &bindings)?.dims);
        ArrayShape { dims, generated: Some(places) }.counted()
    }

    /// The shape of the array type `ty` of the declaration `decl` in `frame`, or the diagnostic of why it has none:
    /// `E0104` for a length that folds to a negative number (§1.2.3 makes a length known and not negative, so a
    /// panic of the const expression the length is, §1 rule 11) or past the limit of Appendix C.2.1, `E0188` naming `what` for one that does not fold.
    pub(in crate::elaboration) fn declared_shape(&mut self, ty: &CheckedType, frame: usize, decl: DeclarationId, what: &str) -> Option<ArrayShape> {
        let fault = match self.shape_of_declaration(ty, frame, decl) {
            Ok(shape) => return Some(shape),
            Err(fault) => fault,
        };
        let data = self.state.design.declaration_data(decl);
        let (file, span) = (data.file, data.span);
        match fault {
            LengthFault::Negative(length) => {
                let message = format!("the length of an array of {what} is {length}: a length is known and not negative (§1.2.3)");
                self.report(file, crate::msl::Diagnostic::new("E0104", message, span, "negative length"));
            }
            LengthFault::PastLimit(message) => self.report(file, crate::msl::Diagnostic::new("E0104", message, span, "too many elements")),
            LengthFault::NotConstant => {
                let message = format!("not a const expression: the length of an array of {what} must fold at elaboration (§1.2.3)");
                self.report(file, crate::msl::Diagnostic::new("E0188", message, span, "not a const expression"));
            }
        }
        None
    }

    /// The shape of the array type `ty` with the lengths that read params folded over `bindings`. The fault when a length
    /// does not fold, folds to a negative number or is past the limit of Appendix C.2.1 (reported where the length is declared, `declared_shape`).
    pub(in crate::elaboration) fn shape_over(&mut self, ty: &CheckedType, bindings: &Bindings) -> Result<ArrayShape, LengthFault> {
        let mut dims = Vec::new();
        let mut at = ty;
        while let CheckedType::Array(element, length) = at {
            let count = match length {
                Length::Fixed(length) => *length,
                // the length of an array a generation `for` makes: the trips of its range (§8.2.23)
                Length::Generic(crate::types::ConstTerm::Expression(expr)) if let BodyExpressionKind::Range { low: Some(lo), high: Some(hi), inclusive } = self.state.design.expression_node(*expr).kind => {
                    let bound = |this: &mut Self, bound| match this.state.constants.value(bound, bindings) {
                        Ok(piperine_ir::TypeConstant::Integer(value)) => Ok(value),
                        _ => Err(LengthFault::NotConstant),
                    };
                    let (first, last) = (bound(self, lo)?, bound(self, hi)?);
                    let count = last + i128::from(inclusive) - first;
                    u64::try_from(count.max(0)).map_err(|_| LengthFault::Negative(count))?
                }
                Length::Generic(crate::types::ConstTerm::Expression(expr)) => match self.state.constants.value(*expr, bindings) {
                    Ok(piperine_ir::TypeConstant::Integer(count)) => u64::try_from(count).map_err(|_| LengthFault::Negative(count))?,
                    // the array of a generation `for` over an array, a range held by a name or an iterator: its elements
                    _ => self.state.constants.element_count(*expr, bindings).map_err(|_| LengthFault::NotConstant)?,
                },
                // the length of an item of an instance, read through it
                Length::Generic(crate::types::ConstTerm::Placed(placed)) => match bindings.placed(placed) {
                    Some(PlacedLength::One(count)) => u64::try_from(count).map_err(|_| LengthFault::Negative(count))?,
                    Some(PlacedLength::Several) | None => return Err(LengthFault::NotConstant),
                },
                Length::Generic(_) => return Err(LengthFault::NotConstant),
            };
            if let Some(message) = Length::past_limit(u128::from(count)) {
                return Err(LengthFault::PastLimit(message));
            }
            dims.push(count);
            at = element;
        }
        ArrayShape::dense(dims).counted()
    }

    /// The slots the array `decl` of nodes, of shape `shape`, takes in a body that has `before` nodes ahead of it. `E0104` when the
    /// last of them has no number: a body numbers its nodes in 32 bits (Appendix C.2.1).
    pub(in crate::elaboration) fn node_slots(&mut self, decl: DeclarationId, shape: &ArrayShape, before: u32) -> Option<u32> {
        let count = shape.count();
        if let Some(slots) = u32::try_from(count).ok().filter(|slots| before.checked_add(*slots).is_some()) {
            return Some(slots);
        }
        let data = self.state.design.declaration_data(decl);
        let (file, span) = (data.file, data.span);
        let message = format!("an array of {count} nodes after {before} others is past the limit of 2^32 - 1 ({}) nodes in one body (Appendix C.2.1)", u32::MAX);
        self.report(file, crate::msl::Diagnostic::new("E0104", message, span, "too many nodes"));
        None
    }

    /// `E0313` when the array `argument` handed to the array port `port` of a placement is not of the port's shape,
    /// the port's lengths folded over the placed module's params `keys` (§8.1.10). A shape that does not
    /// fold, or an argument that is no declared array, is left to the bind. Whether it reported.
    pub(in crate::elaboration) fn check_array_argument(&mut self, scope: &ElaboratorScope, (port, substitution): (DeclarationId, &Substitution), argument: BodyExpressionId, keys: &Bindings) -> bool {
        let Some(wanted) = self.port_shape((port, substitution), keys) else { return true };
        let Some(array) = self.typed(argument).filter(|ty| matches!(ty, CheckedType::Array(..))) else { return true };
        let Some(found) = self.shape_over(&array, &self.frame_bindings(scope.values.frame)).ok() else { return true };
        let found = self.levels_of_the_port(found, port, &wanted);
        self.same_shape(&found, &wanted, argument)
    }

    /// `E0313` when the field `from` of a bundle of this body, given by `argument`, is an array of another shape than the field `port`
    /// of the bundle port it joins, as [`check_array_argument`](Self::check_array_argument) reads them: the levels the element of an
    /// array of bundles leaves. `false` when it reported.
    pub(in crate::elaboration) fn check_leaf_shape(&mut self, scope: &ElaboratorScope, (port, substitution): (DeclarationId, &Substitution), (from, argument): (&BundlePlace, BodyExpressionId), keys: &Bindings) -> bool {
        let Some(wanted) = self.port_shape((port, substitution), keys) else { return true };
        let leaf = from.declaration;
        let Some(array) = self.state.constants.typed_carrier_array(leaf).or_else(|| self.state.constants.typed_node_array(leaf)) else { return true };
        let Some(held) = self.shape_in(&array, scope.values.frame, leaf) else { return true };
        let named = self.iteration_levels(scope, leaf).len() + from.elements.len();
        let found = ArrayShape::dense(held.dims.into_iter().skip(named).collect());
        let found = self.levels_of_the_port(found, port, &wanted);
        self.same_shape(&found, &wanted, argument)
    }

    /// `found`, the shape of the value connected to the array port `port` of shape `wanted`, down to the levels of the port: the
    /// value of an array of carriers holds the levels of the value of each carrier too (`[Bit<[u8; 2]>; 2]`), which are no
    /// levels of the array. The check compared the arrays of carriers themselves (§8.1.10).
    fn levels_of_the_port(&mut self, mut found: ArrayShape, port: DeclarationId, wanted: &ArrayShape) -> ArrayShape {
        if self.state.constants.typed_carrier_array(port).is_some() {
            found.dims.truncate(wanted.dims.len());
        }
        found
    }

    /// The shape of the array port `port` of a placed module, under the generic arguments of the instance, `substitution`, and its
    /// params `keys`. `None` for a port that is no array and for a length that does not fold.
    fn port_shape(&mut self, (port, substitution): (DeclarationId, &Substitution), keys: &Bindings) -> Option<ArrayShape> {
        self.under_instance(Some(substitution), |digital| {
            let array = digital.state.constants.typed_carrier_array(port).or_else(|| digital.state.constants.typed_node_array(port))?;
            digital.shape_over(&array, keys).ok()
        })
    }

    /// Whether `found`, the shape of what `argument` connects, is `wanted`, the port's; `E0313` when it is not.
    fn same_shape(&mut self, found: &ArrayShape, wanted: &ArrayShape, argument: BodyExpressionId) -> bool {
        if found == wanted {
            return true;
        }
        let message = format!("an array of {} is connected to a port of {}: the lengths or the shape differ (§8.1.10)", found.text(), wanted.text());
        let node = self.state.design.expression_node(argument);
        let file = self.state.design.declaration_data(node.owner).file;
        self.report(file, crate::msl::Diagnostic::new("E0313", message, node.span, "another array shape"));
        false
    }

    /// The shape and the innermost value type of the array of carriers `decl` declares; `None` after a diagnostic.
    pub(in crate::elaboration) fn carrier_array_shape(&mut self, decl: DeclarationId, frame: usize) -> Option<(ArrayShape, ValueType)> {
        let data = self.state.design.declaration_data(decl);
        let (file, span) = (data.file, data.span);
        let Some(array) = self.state.constants.typed_carrier_array(decl) else { return None };
        let shape = self.declared_shape(&array, frame, decl, "carriers")?;
        let CheckedType::Carrier { value, .. } = array.innermost() else { return None };
        match self.values().held_value_type(value) {
            Some(element) => Some((shape, element)),
            None => {
                self.carrier_holds_no_value(file, span);
                None
            }
        }
    }

    /// What the carrier `decl` of the reach frame `frame` holds: its value type, and the number of its elements when it is an array of
    /// carriers. `None` after a diagnostic.
    pub(in crate::elaboration) fn reached_carrier_type(&mut self, frame: usize, decl: DeclarationId) -> Option<(ValueType, Option<u64>)> {
        match self.state.constants.typed_carrier_array(decl).is_some() {
            true => self.carrier_array_shape(decl, frame).map(|(shape, element)| (element, Some(shape.count()))),
            false => self.carried_type(decl).map(|value| (value, None)),
        }
    }

    /// The initial value of an array carrier, `init` written, folded: `[x; K]` is one element's value, every
    /// element starting at `x`; `[a, b, c]` an array constant of every element's, row-major for a nested array
    /// (`[[a, b], [c, d]]`). `None` after a diagnostic.
    pub(super) fn array_initial_value(&mut self, init: BodyExpressionId, shape: &ArrayShape, element: &ValueType, frame: usize) -> Option<TypeConstant> {
        let bindings = self.frame_bindings(frame).for_initial_values();
        Some(match self.element_starts(init, shape, element, &bindings)? {
            ElementStarts::Every(value) => value,
            ElementStarts::Each(parts) => TypeConstant::Aggregate(self.state.builder.aggregate(AggregateData { value_type: ValueType::Array(Box::new(element.clone()), parts.len() as u64), variant: None, parts })),
        })
    }

    /// What the elements, each of type `element`, of an array of `shape` start at by the initial value `init`, folded over
    /// `bindings`. `None` after a diagnostic.
    fn element_starts(&mut self, init: BodyExpressionId, shape: &ArrayShape, element: &ValueType, bindings: &Bindings) -> Option<ElementStarts> {
        let held = Self::levels_of_value(element);
        // `[x; K]` down to the level of an element: every element starts at `x`
        let mut repeated = init;
        let mut lengths = Vec::new();
        while self.levels_written(repeated) > held
            && let BodyExpressionKind::ArrayRepeat { element: inner, len } = self.state.design.expression_node(repeated).kind.clone()
        {
            lengths.push(self.repeat_length(repeated, len, bindings)?);
            repeated = inner;
        }
        if self.levels_written(repeated) <= held {
            self.lengths_agree(init, &lengths, shape)?;
            let value = self.carrier_initial_value_over(repeated, bindings)?;
            let value = self.values().ir_constant(value, element);
            // one value for every element, whatever the length (§5.1.8): `[x; K]`, or the value of a field of an array of bundles; the
            // shape with no level is the one element of a generated array
            return Some(if shape.dims.is_empty() { ElementStarts::Each(vec![value]) } else { ElementStarts::Every(value) });
        }
        let value = self.carrier_initial_value_over(init, bindings)?;
        let lengths = self.lengths_of(value, self.levels_written(init) - held);
        self.lengths_agree(init, &lengths, shape)?;
        Some(ElementStarts::Each(self.element_values(value, element, shape.count())))
    }

    /// How many levels of arrays a value of type `ty` has.
    fn levels_of_value(ty: &ValueType) -> usize {
        match ty {
            ValueType::Array(inner, _) => 1 + Self::levels_of_value(inner),
            _ => 0,
        }
    }

    /// How many levels of arrays the type of the expression `expr` has.
    fn levels_written(&self, expr: BodyExpressionId) -> usize {
        let typed = self.typed(expr);
        let mut at = typed.as_ref();
        let mut levels = 0;
        while let Some(CheckedType::Array(element, _)) = at {
            levels += 1;
            at = Some(element);
        }
        levels
    }

    /// The length `K` of a written `[x; K]`, the expression `repeat`, folded over `bindings`. `None` after a diagnostic.
    fn repeat_length(&mut self, repeat: BodyExpressionId, length: BodyExpressionId, bindings: &Bindings) -> Option<u64> {
        match self.state.constants.repeat_count(repeat, length, bindings) {
            Ok(count) => Some(count),
            Err(fault) => {
                self.const_fault(&fault, "the length of an initial value");
                None
            }
        }
    }

    /// The lengths of the first `levels` levels of the array constant `value`, outermost first.
    fn lengths_of(&self, value: TypeConstant, levels: usize) -> Vec<u64> {
        let mut lengths = Vec::with_capacity(levels);
        let mut at = Some(value);
        while lengths.len() < levels
            && let Some(TypeConstant::Aggregate(id)) = at
        {
            let parts = &self.state.builder.aggregate_at(id).parts;
            lengths.push(parts.len() as u64);
            at = parts.first().copied();
        }
        lengths
    }

    /// Whether the `lengths` of the initial value `init` are those of the array of `shape`: all of them, or, for a value of fewer
    /// levels (the default of a field in an array of bundles), those of its innermost ones. `None` after the `E0210` of a length
    /// that reads a param and folds to another.
    fn lengths_agree(&mut self, init: BodyExpressionId, lengths: &[u64], shape: &ArrayShape) -> Option<()> {
        // an array of no element says nothing of the levels below it
        let empty = lengths.last() == Some(&0) && shape.dims.starts_with(lengths);
        if empty || shape.dims.ends_with(lengths) {
            return Some(());
        }
        let name = |lengths: &[u64]| lengths.iter().map(|length| format!("[{length}]")).collect::<String>();
        let message = format!("an initial value of {} for an array of {}: the lengths differ (§5.1.5)", name(lengths), name(&shape.dims));
        let node = self.state.design.expression_node(init);
        let (file, span) = (self.state.design.declaration_data(node.owner).file, node.span);
        let refused = crate::msl::Diagnostic::new("E0210", message, span, "another length");
        // the body said it already where it compared its lengths (`functions/module_lengths.rs`)
        if !self.state.diagnostics.iter().any(|said| said.file == file && said.diagnostic.code == refused.code && said.diagnostic.primary.0 == span) {
            self.report(file, refused);
        }
        None
    }

    /// The values of the `count` elements of type `element` that `value` gives, row-major: the parts of a nested array constant
    /// down to its elements. A value of fewer levels than the array has, one element's among them, is that of every part it fits:
    /// the default of a field in an array of bundles.
    fn element_values(&mut self, value: TypeConstant, element: &ValueType, count: u64) -> Vec<TypeConstant> {
        let mut values = vec![value];
        while let Some(TypeConstant::Aggregate(first)) = values.first().copied() {
            let held = self.state.builder.aggregate_at(first).value_type.clone();
            if held == *element || !matches!(held, ValueType::Array(..)) {
                break;
            }
            values = values
                .into_iter()
                .flat_map(|part| match part {
                    TypeConstant::Aggregate(id) => self.state.builder.aggregate_at(id).parts.clone(),
                    scalar => vec![scalar],
                })
                .collect();
        }
        let held: Vec<TypeConstant> = values.into_iter().map(|part| self.values().ir_constant(part, element)).collect();
        held.iter().copied().cycle().take(count as usize).collect()
    }

    /// The initial value of the array carrier `decl` declared inside generation (shape `shape`, element type `element`): the
    /// value written is one generated element's, folded for each iteration with its loop variables bound, so every element
    /// starts at its own (§8.2.23). An element that is itself an array takes `[x; K]` or `[a, b, c]` as an array declared
    /// outside generation does. `None` after a diagnostic.
    pub(super) fn generated_array_initial_value(&mut self, decl: DeclarationId, init: BodyExpressionId, shape: &ArrayShape, element: &ValueType) -> Option<TypeConstant> {
        let iterations = self.state.structure.generated.of(decl)?.clone();
        let loops = self.state.design.generation_loops(decl).len();
        let inner = ArrayShape::dense(shape.dims[loops.min(shape.dims.len())..].to_vec());
        let mut parts = Vec::with_capacity(shape.count() as usize);
        for iteration in &iterations {
            let bindings = self.structure().iteration_bindings(Some(iteration)).for_initial_values();
            parts.extend(self.element_initial_value_parts(init, &inner, element, &bindings)?);
        }
        Some(TypeConstant::Aggregate(self.state.builder.aggregate(AggregateData { value_type: ValueType::Array(Box::new(element.clone()), parts.len() as u64), variant: None, parts })))
    }

    /// The initial values of the `inner.count()` carriers one generated element holds, `init` folded over
    /// `bindings`: one value, or each element of an array element's own. `None` after a diagnostic.
    fn element_initial_value_parts(&mut self, init: BodyExpressionId, inner: &ArrayShape, element: &ValueType, bindings: &Bindings) -> Option<Vec<TypeConstant>> {
        Some(match self.element_starts(init, inner, element, bindings)? {
            ElementStarts::Every(value) => vec![value; inner.count() as usize],
            ElementStarts::Each(parts) => parts,
        })
    }

    /// Gives the frame `frame` its array of nodes `decl`: a node of the body for each element, but for the elements that are explicit
    /// nodes, which stand for their expressions (`explicit_elements.rs`). `None` after a diagnostic.
    pub(in crate::elaboration) fn open_node_array(&mut self, decl: DeclarationId, role: piperine_ir::NodeRole, prefix: &str, frame: usize) -> Option<()> {
        if self.state.digital.structure.explicit_nodes.has_elements(frame, decl) {
            return self.add_nodes_beside_explicit(decl, role, prefix, frame);
        }
        let (shape, first) = self.add_node_array(decl, role, prefix, frame)?;
        self.state.structure.frames[frame].nodes.insert(decl, first);
        self.state.structure.frames[frame].node_shapes.insert(decl, shape);
        Some(())
    }

    /// [`Self::open_node_array`] for an array with an element that is an explicit node: its nodes are no run of the body's, so each
    /// element has its terminal. `None` after a diagnostic.
    fn add_nodes_beside_explicit(&mut self, decl: DeclarationId, role: piperine_ir::NodeRole, prefix: &str, frame: usize) -> Option<()> {
        let array = self.state.constants.typed_node_array(decl)?;
        let shape = self.declared_shape(&array, frame, decl, "nodes")?;
        let name = format!("{prefix}{}", self.state.design.declaration_data(decl).name.as_ref().map_or("", |n| n.text.as_str()));
        let mut elements = Vec::new();
        for flat in 0..shape.count() {
            elements.push(match self.state.digital.structure.explicit_nodes.element(frame, decl, flat) {
                Some(explicit) => explicit,
                None => {
                    let element = format!("{name}{}", shape.subscripts(flat));
                    let node = self.structure().lower_node_named(decl, role, &element, frame)?;
                    self.state.digital.structure.nodes.push(node);
                    piperine_ir::Terminal::Node(self.state.digital.structure.nodes.len() as u32 - 1)
                }
            });
        }
        self.state.structure.frames[frame].node_shapes.insert(decl, shape);
        self.state.structure.frames[frame].node_elements.insert(decl, elements);
        Some(())
    }

    /// The nodes of the array `decl` of nodes in `role`, named `name[0]` to `name[K-1]` (row-major for a nested array):
    /// added to the body's nodes with the array's name, `K` consecutive terminals (the first is returned). `None` after
    /// a diagnostic.
    fn add_node_array(&mut self, decl: DeclarationId, role: piperine_ir::NodeRole, prefix: &str, frame: usize) -> Option<(ArrayShape, piperine_ir::Terminal)> {
        let data = self.state.design.declaration_data(decl).clone();
        let array = self.state.constants.typed_node_array(decl)?;
        let shape = self.declared_shape(&array, frame, decl, "nodes")?;
        let name = format!("{prefix}{}", data.name.as_ref().map_or("", |n| n.text.as_str()));
        let first = self.state.digital.structure.nodes.len() as u32;
        let count = self.node_slots(decl, &shape, first)?;
        let init = match &data.kind {
            crate::pom::DeclarationKind::Signal(s) => s.initial_value,
            _ => None,
        };
        let inits = self.node_array_initial_value(decl, init, &shape, frame)?;
        for flat in 0..shape.count() {
            let element = format!("{name}{}", shape.subscripts(flat));
            let (mut spec, mut plan) = self.structure().lower_node_named(decl, role, &element, frame)?;
            spec.initial_value = inits[flat as usize];
            plan.initial_value = inits[flat as usize];
            self.state.digital.structure.nodes.push((spec, plan));
        }
        // an array of no node names no node: only its name is kept (§1.2.3)
        if shape.count() == 0 {
            self.record_empty_array(frame, decl);
        } else {
            self.elaboration.state.digital.structure.node_arrays.push(NodeArray { name, first, count, origin: self.state.locator.declaration(decl) });
        }
        Some((shape, piperine_ir::Terminal::Node(first)))
    }

    /// The initial potential of each node of the array `decl`, the `f64`s of the array constant written, row-major for a nested
    /// array; no initial value gives none. `None` after a diagnostic.
    fn node_array_initial_value(&mut self, decl: DeclarationId, init: Option<BodyExpressionId>, shape: &ArrayShape, frame: usize) -> Option<Vec<Option<piperine_ir::IrReal>>> {
        let count = shape.count() as usize;
        let Some(init) = init else { return Some(vec![None; count]) };
        if count == 0 {
            return Some(Vec::new());
        }
        // a node declared in generation starts at the value its own iteration folds (§8.2.23)
        let constant = match self.state.structure.generated.of(decl).is_some() {
            true => self.generated_array_initial_value(decl, init, shape, &ValueType::F64)?,
            false => self.array_initial_value(init, shape, &ValueType::F64, frame)?,
        };
        let potential = |value: &TypeConstant| match value {
            TypeConstant::Real(potential) => Some(Some(*potential)),
            _ => None,
        };
        let potentials: Option<Vec<Option<piperine_ir::IrReal>>> = match constant {
            TypeConstant::Aggregate(id) => self.state.builder.aggregate_at(id).parts.iter().map(potential).collect(),
            // `[x; K]`: every node starts at `x`
            single => potential(&single).map(|start| vec![start; count]),
        };
        if potentials.is_none() {
            self.internal_error("the initial value of an array of nodes is no array of `f64`, which the checker types");
        }
        potentials
    }
}
