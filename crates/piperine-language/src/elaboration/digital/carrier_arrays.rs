//! Arrays of carriers and of nodes declared (part II §5.1.8): a `signal` or a port
//! `[N; K]` of a discrete nature is **one** carrier of the body with `count` elements of its value type (a nested
//! array is one carrier of the product of the lengths, row-major: `x[r][c]` is element `r * C + c`), so a design holds
//! no storage proportional to `K` beyond what is written. Its initial value is `[x; K]` (every element starts at `x`) or
//! `[a, b, c]` (each element its own), kept on the carrier as one element's value or an array constant. An array of
//! nodes `[Electrical; K]` is `K` nodes of the body named `bl[0]` to `bl[K-1]` (an MNA unknown each is inherent), kept
//! under one name by a `NodeArray` (the host reads `Top.bl[2]` and `Top.bl`).

use super::DigitalLowering;
use piperine_ir::{AggregateData, IrOrigin, TypeConstant, NodeArray, ValueType};

use crate::elaboration::constants::Bindings;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::structure::generated_arrays::{AbsentElement, GeneratedPlaces};
use crate::refusal::forms::DigitalForm;
use crate::pom::{DeclarationId, BodyExpressionId, BodyExpressionKind};
use crate::types::{Length, CheckedType};

/// Why the length of an array type has no value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LengthFault {
    /// The length does not fold to a constant.
    NotConstant,
    /// The length folds to this negative number.
    Negative(i128),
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

    /// The number of generated elements and the number of elements each holds.
    fn parts(&self) -> (u64, u64) {
        match &self.generated {
            Some(places) => (places.stored(), self.dims[places.levels()..].iter().product()),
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
        let (_, inner) = self.parts();
        let place = match &self.generated {
            Some(places) => places.place_of(stored / inner) * inner + stored % inner,
            None => stored,
        };
        let mut rest = place;
        let mut indexes = Vec::with_capacity(self.dims.len());
        for level in 0..self.dims.len() {
            let below: u64 = self.dims[level + 1..].iter().product();
            indexes.push(rest / below);
            rest %= below;
        }
        ArrayShape::subscript_text(&indexes)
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
        Ok(ArrayShape { dims, generated: Some(places) })
    }

    /// The shape of the array type `ty` of the declaration `decl` in `frame`, or the diagnostic of why it has none:
    /// `E0104` for a length that folds to a negative number (§1.2.3 makes a length known and not negative, so a
    /// panic of the const expression the length is, §1 rule 11), `P0001` naming `what` for one that does not fold.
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
            LengthFault::NotConstant => self.refuse_with(file, span, DigitalForm::ArrayOfWhoseLengthIsNotConstant, [what.to_string()]),
        }
        None
    }

    /// The shape of the array type `ty` with the lengths that read params folded over `bindings`. The fault when a length
    /// does not fold, or folds to a negative number (reported where the length is declared, `declared_shape`).
    pub(super) fn shape_over(&mut self, ty: &CheckedType, bindings: &Bindings) -> Result<ArrayShape, LengthFault> {
        let mut dims = Vec::new();
        let mut at = ty;
        while let CheckedType::Array(element, length) = at {
            dims.push(match length {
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
                Length::Generic(_) => return Err(LengthFault::NotConstant),
            });
            at = element;
        }
        Ok(ArrayShape::dense(dims))
    }

    /// `E0313` when the array `argument` handed to the array port `port` of a placement is not of the port's shape,
    /// the port's lengths folded over the placed module's params `keys` (§8.1.10). A shape that does not
    /// fold, or an argument that is no declared array, is left to the bind. Whether it reported.
    pub(in crate::elaboration) fn check_array_argument(&mut self, scope: &ElaboratorScope, port: DeclarationId, argument: BodyExpressionId, keys: &Bindings) -> bool {
        let Some(wanted) = self.state.constants.typed_carrier_array(port).or_else(|| self.state.constants.typed_node_array(port)) else { return true };
        let Some(wanted_shape) = self.shape_over(&wanted, keys).ok() else { return true };
        let Some(found) = self.typed(argument).filter(|ty| matches!(ty, CheckedType::Array(..))) else { return true };
        let Some(found_shape) = self.shape_over(&found, &self.frame_bindings(scope.values.frame)).ok() else { return true };
        if found_shape == wanted_shape {
            return true;
        }
        let name = |shape: &ArrayShape| shape.dims.iter().map(|length| format!("[{length}]")).collect::<String>();
        let message = format!("an array of {} is connected to a port of {}: the lengths or the shape differ (§8.1.10)", name(&found_shape), name(&wanted_shape));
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
        match self.values().value_type(value) {
            Some(element) => Some((shape, element)),
            None => {
                self.refuse(file, span, DigitalForm::CarrierWhoseValueTypeHasNoValue);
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

    /// The initial value of the array carrier `decl` (`init` written), folded: `[x; K]` is one element's value, every
    /// element starting at `x`; `[a, b, c]` an array constant of every element's. `None` after a diagnostic.
    pub(super) fn array_initial_value(&mut self, decl: DeclarationId, init: BodyExpressionId, shape: &ArrayShape, element: &ValueType, frame: usize) -> Option<TypeConstant> {
        let file = self.state.design.declaration_data(decl).file;
        let node = self.state.design.expression_node(init).clone();
        // `[x; K]` of the innermost level: every element starts at `x`
        let mut repeated = init;
        while let BodyExpressionKind::ArrayRepeat { element: elem, .. } = self.state.design.expression_node(repeated).kind.clone() {
            repeated = elem;
        }
        if repeated != init && !matches!(self.state.design.expression_node(repeated).kind, BodyExpressionKind::Array(_)) {
            let value = self.carrier_initial_value(repeated, frame)?;
            return Some(self.values().ir_constant(value, element));
        }
        if shape.dims.len() > 1 {
            self.refuse(file, node.span, DigitalForm::InitialValueOfNestedArrayOfCarriers);
            return None;
        }
        let value = self.carrier_initial_value(init, frame)?;
        Some(match value {
            TypeConstant::Aggregate(id) => TypeConstant::Aggregate(id),
            other => TypeConstant::Aggregate(self.state.builder.aggregate(AggregateData { value_type: ValueType::Array(Box::new(element.clone()), shape.count()), variant: None, parts: vec![other; shape.count() as usize] })),
        })
    }

    /// The initial value of the array carrier `decl` declared inside generation (shape `shape`, element type `element`): the
    /// value written is one generated element's, folded for each iteration with its loop variables bound, so every element
    /// starts at its own (§8.2.23). An element that is itself an array takes `[x; K]` or `[a, b, c]` as an array declared
    /// outside generation does. `None` after a diagnostic.
    pub(super) fn generated_array_initial_value(&mut self, decl: DeclarationId, init: BodyExpressionId, shape: &ArrayShape, element: &ValueType) -> Option<TypeConstant> {
        let iterations = self.state.structure.generated.of(decl)?.clone();
        let loops = self.generation_loops(decl).len();
        let inner = ArrayShape::dense(shape.dims[loops.min(shape.dims.len())..].to_vec());
        let mut parts = Vec::with_capacity(shape.count() as usize);
        for iteration in &iterations {
            let bindings = self.structure().iteration_bindings(Some(iteration));
            parts.extend(self.element_initial_value_parts(decl, init, &inner, element, &bindings)?);
        }
        Some(TypeConstant::Aggregate(self.state.builder.aggregate(AggregateData { value_type: ValueType::Array(Box::new(element.clone()), parts.len() as u64), variant: None, parts })))
    }

    /// The initial values of the `inner.count()` carriers one generated element of `decl` holds, `init` folded over
    /// `bindings`: one value, or each element of an array element's own. `None` after a diagnostic.
    fn element_initial_value_parts(&mut self, decl: DeclarationId, init: BodyExpressionId, inner: &ArrayShape, element: &ValueType, bindings: &Bindings) -> Option<Vec<TypeConstant>> {
        let count = inner.count() as usize;
        let mut repeated = init;
        while let BodyExpressionKind::ArrayRepeat { element: elem, .. } = self.state.design.expression_node(repeated).kind.clone() {
            repeated = elem;
        }
        if inner.dims.is_empty() || (repeated != init && !matches!(self.state.design.expression_node(repeated).kind, BodyExpressionKind::Array(_))) {
            let value = self.carrier_initial_value_over(repeated, bindings)?;
            return Some(vec![self.values().ir_constant(value, element); count]);
        }
        if inner.dims.len() > 1 {
            let span = self.state.design.expression_node(init).span;
            self.elaboration.refuse(self.state.design.declaration_data(decl).file, span, DigitalForm::InitialValueOfNestedArrayOfCarriers);
            return None;
        }
        match self.carrier_initial_value_over(init, bindings)? {
            TypeConstant::Aggregate(id) => Some(self.state.builder.aggregate_at(id).parts.clone()),
            other => Some(vec![self.values().ir_constant(other, element); count]),
        }
    }

    /// The nodes of the array `decl` of nodes in `role`, named `name[0]` to `name[K-1]` (row-major for a nested array):
    /// added to the body's nodes with the array's name, `K` consecutive terminals (the first is returned). `None` after
    /// a diagnostic.
    pub(in crate::elaboration) fn add_node_array(&mut self, decl: DeclarationId, role: piperine_ir::NodeRole, prefix: &str, frame: usize) -> Option<(crate::elaboration::digital::carrier_arrays::ArrayShape, piperine_ir::Terminal)> {
        let data = self.state.design.declaration_data(decl).clone();
        let array = self.state.constants.typed_node_array(decl)?;
        let shape = self.declared_shape(&array, frame, decl, "nodes")?;
        let name = format!("{prefix}{}", data.name.as_ref().map_or("", |n| n.text.as_str()));
        let first = self.state.digital.structure.nodes.len() as u32;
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
            self.elaboration.state.digital.structure.node_arrays.push(NodeArray { name, first, count: shape.count() as u32, origin: self.state.locator.declaration(decl) });
        }
        Some((shape, piperine_ir::Terminal::Node(first)))
    }

    /// The initial potential of each node of the array `decl`: `[x; K]` gives every node `x`, `[a, b, c]` each its own,
    /// no initial value none. `None` after a diagnostic.
    fn node_array_initial_value(&mut self, decl: DeclarationId, init: Option<BodyExpressionId>, shape: &ArrayShape, frame: usize) -> Option<Vec<Option<piperine_ir::IrReal>>> {
        let count = shape.count() as usize;
        let Some(init) = init else { return Some(vec![None; count]) };
        let file = self.state.design.declaration_data(decl).file;
        let bindings = self.frame_bindings(frame);
        let real = |this: &mut Self, expr: BodyExpressionId| match this.state.constants.value(expr, &bindings) {
            Ok(TypeConstant::Real(value)) => Some(value),
            Ok(_) => {
                this.elaboration.refuse(file, this.state.design.expression_node(expr).span, DigitalForm::InitialValueOfArrayOfNodesThat);
                None
            }
            Err(fault) => {
                this.const_fault(&fault, "a node's initial value");
                None
            }
        };
        match self.state.design.expression_node(init).kind.clone() {
            BodyExpressionKind::ArrayRepeat { element: elem, .. } => {
                let value = real(self, elem)?;
                Some(vec![Some(value); count])
            }
            BodyExpressionKind::Array(items) if items.len() == count => items.iter().map(|item| real(self, *item).map(Some)).collect(),
            _ => {
                self.elaboration.refuse(file, self.state.design.expression_node(init).span, DigitalForm::InitialValueOfArrayOfNodesOther);
                None
            }
        }
    }
}
