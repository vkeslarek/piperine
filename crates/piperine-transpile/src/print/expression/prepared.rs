//! The reads of the values params alone give (`PreparedValues`): an expression the plan stores is a read of the pin
//! `prepared:values`, bound as `prepared_`, a `runtime::PreparedPin`; an element or a field of one is read at its own bytes, the
//! rest of the value left alone. A statement the plan leaves out prints as the raise of the fault it held where it stood, or as
//! nothing.
//!
//! A value whose computation can fault is read through `sound`, which raises the fault first, as the computation did where the
//! value was read.

use piperine_ir::{Expression, ExpressionId, ModelTypeKind, Statement, StatementId, ValueType};
use piperine_plan::PreparedValues;

use crate::TranspileError;
use crate::print::Text;

use super::{ExpressionPiece, ExpressionPrinter};

/// The bytes of the pin a read takes.
struct PreparedPlace {
    /// The Rust expression of the offset of the first one.
    offset: String,
    /// The slot of the fault the value may hold.
    slot: Option<u32>,
}

impl<'a> ExpressionPrinter<'a> {
    /// This printer reading `prepared` from the pin.
    pub(crate) fn with_prepared(self, prepared: &'a PreparedValues) -> ExpressionPrinter<'a> {
        ExpressionPrinter { prepared: Some(prepared).filter(|prepared| !prepared.is_empty()), ..self }
    }

    /// The variable the pin is bound to: `prepared_`.
    pub(crate) fn prepared_name() -> String {
        Text::generated("prepared")
    }

    /// Whether the code reads `e` whole from the pin.
    pub(super) fn reads_prepared(&self, e: ExpressionId) -> bool {
        self.prepared.is_some_and(|prepared| prepared.item(e).is_some())
    }

    /// Whether the code holds nothing in the place of `statement`.
    pub(crate) fn leaves_out(&self, statement: StatementId) -> bool {
        self.leaves_out_as_term(statement) || self.drops(statement) || self.prepared.and_then(|prepared| prepared.omitted(statement)) == Some(None)
    }

    /// Whether the code is that of a function other than `terms` and `statement` does nothing but contribute and trace. An `if` around
    /// contributions alone is left out with its condition, whose reads are no reads of the function either.
    fn leaves_out_as_term(&self, statement: StatementId) -> bool {
        self.statements.leaves_out_terms()
            && match self.ir.statement(statement) {
                Statement::Contribute { .. } | Statement::Trace { .. } => true,
                Statement::Expression(e) => self.leaves_out_as_terms(*e),
                _ => false,
            }
    }

    /// As `leaves_out_as_term`, of the code of the unit `e`: a block or a choice of such statements. A condition that holds statements stays.
    pub(super) fn leaves_out_as_terms(&self, e: ExpressionId) -> bool {
        self.statements.leaves_out_terms()
            && match self.ir.expression(e) {
                Expression::Unit => true,
                Expression::Block { statements, value } => statements.iter().all(|statement| self.leaves_out_as_term(*statement)) && value.is_none_or(|value| self.leaves_out_as_terms(value)),
                Expression::If { condition, then, otherwise } => self.holds_no_statement(*condition) && self.leaves_out_as_terms(*then) && self.leaves_out_as_terms(*otherwise),
                _ => false,
            }
    }

    /// Whether no statement stands in `e` or under it.
    fn holds_no_statement(&self, e: ExpressionId) -> bool {
        let kind = self.ir.expression(e);
        kind.statements().is_empty() && kind.operands().into_iter().all(|operand| self.holds_no_statement(operand))
    }

    /// Whether `statements` are some and the code holds nothing in the place of each.
    pub(super) fn leaves_out_all(&self, statements: &[StatementId]) -> bool {
        !statements.is_empty() && statements.iter().all(|statement| self.leaves_out(*statement))
    }

    /// What stands in the place of `statement` when the code leaves it out: the raise of its fault, or nothing.
    pub(super) fn omitted_statement(&self, statement: StatementId) -> Option<String> {
        if self.leaves_out_as_term(statement) {
            return Some(String::new());
        }
        let slot = self.prepared?.omitted(statement)?;
        Some(slot.map_or_else(String::new, |slot| format!("{}.raise({slot});", self.read(&Self::prepared_name()))))
    }

    /// `e` as a read of the pin at the code's own real; `None` for an expression the code evaluates.
    pub(super) fn prepared_piece(&self, e: ExpressionId) -> Result<Option<ExpressionPiece>, TranspileError> {
        let Some(place) = self.prepared_place(e)? else { return Ok(None) };
        let pin = self.read(&Self::prepared_name());
        let sound = place.slot.map_or_else(String::new, |slot| format!(".sound({slot})"));
        let value = format!("{pin}{sound}.at::<{}>({})", self.pin_type(self.ir.expression_type(e))?, place.offset);
        Ok(Some(self.carrier_value(e, value)))
    }

    /// The bytes of the pin that hold `e`: a stored value, or an element or a field of one.
    fn prepared_place(&self, e: ExpressionId) -> Result<Option<PreparedPlace>, TranspileError> {
        let Some(prepared) = self.prepared else { return Ok(None) };
        if let Some(item) = prepared.item(e) {
            return Ok(Some(PreparedPlace { offset: item.offset.to_string(), slot: item.slot }));
        }
        let (Expression::Index { expression: base, .. } | Expression::Field { expression: base, .. }) = self.ir.expression(e) else { return Ok(None) };
        let Some(within) = self.prepared_place(*base)? else { return Ok(None) };
        let step = match (self.ir.expression(e), self.ir.expression_type(*base)) {
            (Expression::Index { index, .. }, ValueType::Array(element, count)) => {
                format!("runtime::ControlIndex::of({}, {count}, {:?}) * {}", self.index_value(*index)?, self.site(e), self.prepared_width(e, element)?)
            }
            (Expression::Field { index, .. }, ty) => self.prepared_field(e, ty, *index)?.to_string(),
            _ => return Err(self.unsupported(e, "a part of a stored value that has no such part")),
        };
        Ok(Some(PreparedPlace { offset: format!("{} + {step}", within.offset), slot: within.slot }))
    }

    /// The offset of field `index` in the bytes of a value of `ty`: its fields one after another.
    fn prepared_field(&self, e: ExpressionId, ty: &ValueType, index: u32) -> Result<u32, TranspileError> {
        let fields: Vec<&ValueType> = match ty {
            ValueType::Tuple(parts) => parts.iter().collect(),
            ValueType::Struct(id) => match &self.ir.type_data(*id).kind {
                ModelTypeKind::Struct { fields, .. } => fields.iter().map(|(_, field)| field).collect(),
                ModelTypeKind::Enum { .. } => Vec::new(),
            },
            _ => Vec::new(),
        };
        fields.into_iter().take(index as usize).map(|field| self.prepared_width(e, field)).sum()
    }

    /// The bytes a part of type `ty` of the stored value `e` reads takes.
    fn prepared_width(&self, e: ExpressionId, ty: &ValueType) -> Result<u32, TranspileError> {
        PreparedValues::width(self.ir, ty).ok_or_else(|| self.unsupported(e, "a part of a stored value whose type has no layout"))
    }
}
