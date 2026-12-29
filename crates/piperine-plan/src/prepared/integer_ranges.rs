//! [`IntegerRanges`]: between which bounds an integer expression of a body lies, by the literals it is made of and the ranges of
//! the loops around it. An index that lies within its array raises nothing, so the code after it runs as surely as the code before.

use std::collections::BTreeMap;

use piperine_ir::{BinaryOp, Expression, ExpressionId, Ir, Local, ModelTypeKind, Place, Projection, Statement, StatementId, ValueType};

/// The least and the greatest value an integer may have.
type Bounds = (i128, i128);

/// The bounds of the integer locals of a body met so far.
pub(super) struct IntegerRanges<'ir> {
    ir: &'ir Ir,
    /// The locals of the body.
    locals: &'ir [Local],
    /// The bounds of each local met, over every `let` and loop that binds it; `None` for one a value without bounds is bound to.
    known: BTreeMap<u32, Option<Bounds>>,
}

impl<'ir> IntegerRanges<'ir> {
    /// The ranges of a body of the locals `locals`, no local met yet.
    pub(super) fn new(ir: &'ir Ir, locals: &'ir [Local]) -> Self {
        IntegerRanges { ir, locals, known: BTreeMap::new() }
    }

    /// Notes the local `statement` binds, when it is a `let` of a value no statement assigns.
    pub(super) fn note(&mut self, statement: StatementId) {
        let Statement::Let { local, initial_value } = self.ir.statement(statement) else { return };
        let assigned = self.locals.get(*local as usize).is_none_or(|declared| declared.mutable);
        self.bind(*local, self.of(*initial_value).filter(|_| !assigned));
    }

    /// Notes the index of the loop `e`, when it is one over a range.
    pub(super) fn note_loop(&mut self, e: ExpressionId) {
        let Expression::ForRange { local, low, high, inclusive, .. } = self.ir.expression(e) else { return };
        let bounds = self.of(*low).zip(self.of(*high)).map(|((least, _), (_, end))| (least, if *inclusive { end } else { end - 1 }));
        self.bind(*local, bounds);
    }

    /// Adds `bounds` to those of `local`: code printed twice binds one local at each place.
    fn bind(&mut self, local: u32, bounds: Option<Bounds>) {
        let met = self.known.get(&local).copied().unwrap_or(bounds);
        self.known.insert(local, met.zip(bounds).map(|(met, bounds)| (met.0.min(bounds.0), met.1.max(bounds.1))));
    }

    /// The most passes the loop over `low..high` makes; `None` when its ends have no bounds.
    pub(super) fn passes(&self, low: ExpressionId, high: ExpressionId) -> Option<i128> {
        Some(self.of(high)?.1.saturating_sub(self.of(low)?.0).saturating_add(1))
    }

    /// The bounds of `e`; `None` where its form tells none.
    fn of(&self, e: ExpressionId) -> Option<Bounds> {
        let bounds = match self.ir.expression(e) {
            Expression::Integer(value) => (*value, *value),
            Expression::Local(local) => (*self.known.get(local)?)?,
            Expression::Cast { expression, .. } => self.of(*expression)?,
            Expression::Block { statements, value: Some(value) } if statements.is_empty() => self.of(*value)?,
            Expression::Length(array) => match self.ir.expression_type(*array) {
                ValueType::Array(_, count) => (i128::from(*count), i128::from(*count)),
                _ => return None,
            },
            Expression::Binary { operator, left, right } => Self::combined(*operator, self.of(*left)?, self.of(*right)?)?,
            _ => return None,
        };
        // what the type does not hold wraps
        self.ir.expression_type(e).integer_range().filter(|(least, greatest)| *least <= bounds.0 && bounds.1 <= *greatest).map(|_| bounds)
    }

    /// The bounds of `operator` over values within `left` and `right`.
    fn combined(operator: BinaryOp, left: Bounds, right: Bounds) -> Option<Bounds> {
        match operator {
            BinaryOp::Add => Some((left.0.checked_add(right.0)?, left.1.checked_add(right.1)?)),
            BinaryOp::Sub => Some((left.0.checked_sub(right.1)?, left.1.checked_sub(right.0)?)),
            BinaryOp::Mul => {
                let ends = [left.0.checked_mul(right.0)?, left.0.checked_mul(right.1)?, left.1.checked_mul(right.0)?, left.1.checked_mul(right.1)?];
                Some((*ends.iter().min()?, *ends.iter().max()?))
            }
            _ => None,
        }
    }

    /// Whether `index` names an element of an array of the type `array` in every value it may have.
    pub(super) fn within(&self, index: ExpressionId, array: &ValueType) -> bool {
        matches!((self.of(index), array), (Some((least, greatest)), ValueType::Array(_, count)) if least >= 0 && greatest < i128::from(*count))
    }

    /// Whether every index of `place` names an element of the array it reads.
    pub(super) fn holds_place(&self, place: &Place) -> bool {
        let Some(mut at) = self.locals.get(place.local as usize).map(|local| &local.value_type) else { return false };
        for step in &place.path {
            let part = match step {
                Projection::Field(field) => self.field_type(at, *field),
                Projection::Index(index) if !self.within(*index, at) => return false,
                Projection::Index(_) => match at {
                    ValueType::Array(element, _) => Some(&**element),
                    _ => None,
                },
            };
            let Some(part) = part else { return false };
            at = part;
        }
        true
    }

    /// The type of the field `field` of a value of the type `ty`.
    fn field_type<'t>(&self, ty: &'t ValueType, field: u32) -> Option<&'t ValueType>
    where
        'ir: 't,
    {
        match ty {
            ValueType::Tuple(parts) => parts.get(field as usize),
            ValueType::Struct(id) => match &self.ir.type_data(*id).kind {
                ModelTypeKind::Struct { fields, .. } => fields.get(field as usize).map(|(_, ty)| ty),
                ModelTypeKind::Enum { .. } => None,
            },
            _ => None,
        }
    }
}
