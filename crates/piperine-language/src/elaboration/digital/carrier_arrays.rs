//! Arrays of carriers and of nodes declared (part II §5.1.8): a `signal` or a port
//! `[N; K]` of a discrete nature is **one** carrier of the body with `count` elements of its value type (a nested
//! array is one carrier of the product of the lengths, row-major: `x[r][c]` is element `r * C + c`), so a design holds
//! no storage proportional to `K` beyond what is written. Its initial value is `[x; K]` (every element starts at `x`) or
//! `[a, b, c]` (each element its own), kept on the carrier as one element's value or an array constant. An array of
//! nodes `[Electrical; K]` is `K` nodes of the body named `bl[0]` to `bl[K-1]` (an MNA unknown each is inherent), kept
//! under one name by a `NodeArray` (the host reads `Top.bl[2]` and `Top.bl`).

use super::DigitalLowering;
use piperine_ir::{AggregateData, TypeConstant, NodeArray, ValueType};

use crate::elaboration::constants::Bindings;
use crate::elaboration::elaborator::ElaboratorScope;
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

/// The shape of a declared array: its lengths from the outermost level in, and the number of elements they make.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::elaboration) struct ArrayShape {
    /// One length per nesting level, outermost first.
    pub(in crate::elaboration) dims: Vec<u64>,
}

impl ArrayShape {
    /// The number of elements: the product of the lengths.
    pub(in crate::elaboration) fn count(&self) -> u64 {
        self.dims.iter().product()
    }

    /// The text of element `flat`: `[1][0]` for element 2 of a `[2][2]` array.
    pub(in crate::elaboration) fn subscripts(&self, flat: u64) -> String {
        self.indexes(flat).into_iter().map(|index| format!("[{index}]")).collect()
    }

    /// The index of element `flat` in each level, outermost first: `1, 0` for element 2 of a `[2][2]` array.
    pub(in crate::elaboration) fn indexes(&self, flat: u64) -> Vec<u64> {
        let mut rest = flat;
        let mut indexes = Vec::with_capacity(self.dims.len());
        for level in 0..self.dims.len() {
            let below: u64 = self.dims[level + 1..].iter().product();
            indexes.push(rest / below);
            rest %= below;
        }
        indexes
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
    /// panic of the const expression the length is, §1 rule 11), `E0188` naming `what` for one that does not fold.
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
            LengthFault::NotConstant => {
                let message = format!("not a const expression: the length of an array of {what} must fold at elaboration (§1.2.3)");
                self.report(file, crate::msl::Diagnostic::new("E0188", message, span, "not a const expression"));
            }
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
                    _ => return Err(LengthFault::NotConstant),
                },
                Length::Generic(_) => return Err(LengthFault::NotConstant),
            });
            at = element;
        }
        Ok(ArrayShape { dims })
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
                self.carrier_holds_no_value(file, span);
                None
            }
        }
    }

    /// The initial value of an array carrier, `init` written, folded: `[x; K]` is one element's value, every
    /// element starting at `x`; `[a, b, c]` an array constant of every element's, row-major for a nested array
    /// (`[[a, b], [c, d]]`). `None` after a diagnostic.
    pub(super) fn array_initial_value(&mut self, init: BodyExpressionId, shape: &ArrayShape, element: &ValueType, frame: usize) -> Option<TypeConstant> {
        let bindings = self.frame_bindings(frame);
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
            lengths.push(self.repeat_length(len, bindings)?);
            repeated = inner;
        }
        if self.levels_written(repeated) <= held {
            self.lengths_agree(init, &lengths, shape)?;
            let value = self.carrier_initial_value_over(repeated, bindings)?;
            let value = self.values().ir_constant(value, element);
            // a value with no level of the array's own is each element's
            return Some(if lengths.is_empty() { ElementStarts::Each(vec![value; shape.count() as usize]) } else { ElementStarts::Every(value) });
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

    /// The length `K` of a written `[x; K]`, folded over `bindings`. `None` after a diagnostic.
    fn repeat_length(&mut self, length: BodyExpressionId, bindings: &Bindings) -> Option<u64> {
        let folded = match self.state.constants.value(length, bindings) {
            Ok(TypeConstant::Integer(length)) => u64::try_from(length).ok(),
            Ok(_) => None,
            Err(fault) => {
                self.const_fault(&fault, "the length of an initial value");
                return None;
            }
        };
        if folded.is_none() {
            self.unexplained("the length of an initial value is no `usize`");
        }
        folded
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
        self.report(file, crate::msl::Diagnostic::new("E0210", message, span, "another length"));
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
        let loops = self.generation_loops(decl).len();
        let inner = ArrayShape { dims: shape.dims[loops.min(shape.dims.len())..].to_vec() };
        let mut parts = Vec::with_capacity(shape.count() as usize);
        for iteration in &iterations {
            let bindings = self.structure().iteration_bindings(Some(iteration));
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
