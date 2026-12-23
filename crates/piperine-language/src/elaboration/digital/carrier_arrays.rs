//! Arrays of carriers and of nodes declared (part II §5.1.8): a `signal` or a port
//! `[N; K]` of a discrete nature is **one** carrier of the body with `count` elements of its value type (a nested
//! array is one carrier of the product of the lengths, row-major: `x[r][c]` is element `r * C + c`), so a design holds
//! no storage proportional to `K` beyond what is written. Its initial value is `[x; K]` (every element starts at `x`) or
//! `[a, b, c]` (each element its own), kept on the carrier as one element's value or an array constant. An array of
//! nodes `[Electrical; K]` is `K` nodes of the body named `bl[0]` to `bl[K-1]` (an MNA unknown each is inherent), kept
//! under one name by a `NodeArray` (the host reads `Top.bl[2]` and `Top.bl`).

use super::DigitalLowering;
use piperine_ir::{AggregateData, TypeConstant, NodeArray, ValueType};

use crate::elaboration::constants::{Bindings, PlacedLength};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::refusal::forms::DigitalForm;
use crate::pom::{DeclarationId, BodyExpressionId, BodyExpressionKind};
use crate::types::{Length, CheckedType};

/// Why the length of an array type has no value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum LengthFault {
    /// The length does not fold to a constant.
    NotConstant,
    /// The length folds to this negative number.
    Negative(i128),
    /// The length folds past the limit of Appendix C.2.1: what is wrong with it, naming the number.
    PastLimit(String),
}

/// The shape of a declared array: its lengths from the outermost level in, and the number of elements they make.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::elaboration) struct ArrayShape {
    /// One length per nesting level, outermost first.
    pub(in crate::elaboration) dims: Vec<u64>,
}

impl ArrayShape {
    /// The number of elements: the product of the lengths, which `shape_over` holds within 64 bits.
    pub(in crate::elaboration) fn count(&self) -> u64 {
        self.checked_count().unwrap_or(u64::MAX)
    }

    /// The number of elements, `None` past 64 bits. One length of zero leaves none, whatever the others are.
    fn checked_count(&self) -> Option<u64> {
        if self.dims.contains(&0) {
            return Some(0);
        }
        self.dims.iter().try_fold(1u64, |count, length| count.checked_mul(*length))
    }

    /// The lengths as written, outermost first: `[2][4]`.
    fn text(&self) -> String {
        self.dims.iter().map(|length| format!("[{length}]")).collect()
    }

    /// The text of element `flat`: `[1][0]` for element 2 of a `[2][2]` array.
    pub(in crate::elaboration) fn subscripts(&self, flat: u64) -> String {
        let mut rest = flat;
        let mut parts = Vec::new();
        for (level, _) in self.dims.iter().enumerate() {
            let below: u64 = self.dims[level + 1..].iter().product();
            parts.push(format!("[{}]", rest / below));
            rest %= below;
        }
        parts.concat()
    }
}

impl DigitalLowering<'_, '_, '_> {
    /// Whether `decl` is an array of carriers of length 0 in `frame` (§1.2.3: the length is known and not negative, so
    /// zero is legal): it has no element, so the body gets no carrier for it.
    pub(in crate::elaboration) fn is_empty_array(&mut self, frame: usize, decl: DeclarationId) -> bool {
        let Some(array) = self.state.constants.typed_carrier_array(decl) else { return false };
        self.shape_in(&array, frame).is_some_and(|shape| shape.count() == 0)
    }

    /// Keeps the name of the array `decl` of no element in the body's record, under the prefix of its `frame` (a hoisted
    /// placement's array is `p.none`, like its carriers): a host that names it reads the empty array.
    pub(super) fn record_empty_array(&mut self, frame: usize, decl: DeclarationId) {
        let declared = self.state.design.declaration_data(decl).name.as_ref().map_or("", |n| n.text.as_str());
        let name = format!("{}{declared}", self.state.structure.frames[frame].prefix);
        self.elaboration.state.digital.structure.empty_arrays.push(piperine_ir::EmptyArray { name, origin: self.state.locator.declaration(decl) });
    }

    /// `E0104` for an element of the empty array `decl`: no index is in range of a length of 0 (§1 rule 11).
    pub(super) fn element_of_empty_array(&mut self, file: crate::pom::FileId, span: crate::msl::Span) {
        let message = "the element is out of range for an array of 0 carriers (§1 rule 11)".to_string();
        self.report(file, crate::msl::Diagnostic::new("E0104", message, span, "index out of range"));
    }

    /// The shape of the array type `ty` of a declaration of `frame`: a length that reads a param is folded over the
    /// frame's params (§8.1.2, QC2). `None` when a length does not fold.
    pub(in crate::elaboration) fn shape_in(&mut self, ty: &CheckedType, frame: usize) -> Option<ArrayShape> {
        let bindings = self.frame_bindings(frame);
        self.shape_over(ty, &bindings).ok()
    }

    /// The shape of the array type `ty` of the declaration `decl` in `frame`, or the diagnostic of why it has none:
    /// `E0104` for a length that folds to a negative number (§1.2.3 makes a length known and not negative, so a
    /// panic of the const expression the length is, §1 rule 11) or past the limit of Appendix C.2.1, `P0001` naming `what` for one that does not fold.
    pub(in crate::elaboration) fn declared_shape(&mut self, ty: &CheckedType, frame: usize, decl: DeclarationId, what: &str) -> Option<ArrayShape> {
        let bindings = self.frame_bindings(frame);
        let fault = match self.shape_over(ty, &bindings) {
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
            LengthFault::NotConstant => self.refuse_with(file, span, DigitalForm::ArrayOfWhoseLengthIsNotConstant, [what.to_string()]),
        }
        None
    }

    /// The shape of the array type `ty` with the lengths that read params folded over `bindings`. The fault when a length
    /// does not fold, folds to a negative number or is past the limit of Appendix C.2.1 (reported where the length is declared, `declared_shape`).
    pub(super) fn shape_over(&mut self, ty: &CheckedType, bindings: &Bindings) -> Result<ArrayShape, LengthFault> {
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
                    _ => return Err(LengthFault::NotConstant),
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
        let shape = ArrayShape { dims };
        if shape.checked_count().is_none() {
            return Err(LengthFault::PastLimit(format!("an array of the shape {} holds more elements than 64 bits count", shape.text())));
        }
        Ok(shape)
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
    pub(in crate::elaboration) fn check_array_argument(&mut self, scope: &ElaboratorScope, port: DeclarationId, argument: BodyExpressionId, keys: &Bindings) -> bool {
        let Some(wanted) = self.state.constants.typed_carrier_array(port).or_else(|| self.state.constants.typed_node_array(port)) else { return true };
        let Some(wanted_shape) = self.shape_over(&wanted, keys).ok() else { return true };
        let Some(found) = self.typed(argument).filter(|ty| matches!(ty, CheckedType::Array(..))) else { return true };
        let Some(found_shape) = self.shape_over(&found, &self.frame_bindings(scope.values.frame)).ok() else { return true };
        if found_shape == wanted_shape {
            return true;
        }
        let message = format!("an array of {} is connected to a port of {}: the lengths or the shape differ (§8.1.10)", found_shape.text(), wanted_shape.text());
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
        let inner = ArrayShape { dims: shape.dims[loops.min(shape.dims.len())..].to_vec() };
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
