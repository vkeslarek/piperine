//! The cells of a `parse_table` row (§22.6.4 rule 3): each cell is read at its own type, an integer of any width with its
//! range, a float of its format rounded once from the text, `bool`, `Option`, and structurally a tuple, an array and a struct
//! of those. A row has one token per leaf cell, in the order the type lists them.

use piperine_ir::{IrReal, TypeConstant};
use piperine_numbers::dynamic::DynamicInteger;
use piperine_numbers::format::BinaryFormat;

use super::composite::CompositeKind;
use super::{ConstEval, ConstFault};
use crate::elaboration::value::tables::{TableTokenCell, TableFault};
use crate::pom::BodyExpressionId;
use crate::refusal::forms::ConstantForm;
use crate::types::{CheckedType, Length, Nominal};

/// Where a row is being read: the expression whose type asked for it, the name of its text and the line.
pub(super) struct TableRowSite<'a> {
    /// The `parse_table` call.
    pub(super) expression: BodyExpressionId,
    /// How the diagnostics name the text.
    pub(super) source: &'a str,
    /// The line of the row.
    pub(super) row: usize,
}

impl TableRowSite<'_> {
    /// A fault of a cell as the evaluator reports it.
    fn fault(&self, fault: TableFault) -> ConstFault {
        ConstFault::Coded { expression: self.expression, code: fault.code, message: fault.message, label: "the text parsed here" }
    }
}

impl ConstEval<'_, '_> {
    /// The number of tokens a row of type `ty` has, `ParserOverThisElementType` for a type that is no row.
    pub(super) fn table_columns(&self, expr: BodyExpressionId, ty: &CheckedType) -> Result<usize, ConstFault> {
        let parts = |types: Vec<CheckedType>| types.iter().try_fold(0usize, |sum, part| self.table_columns(expr, part).map(|columns| sum + columns));
        match ty {
            CheckedType::F64 | CheckedType::F32 | CheckedType::F16 | CheckedType::F128 | CheckedType::Bool | CheckedType::UnsignedInteger(_) | CheckedType::Integer(_) => Ok(1),
            CheckedType::Enum(_) if let Some(inner) = ty.optional_payload(self.design) => self.table_columns(expr, inner),
            CheckedType::Tuple(items) => parts(items.clone()),
            CheckedType::Array(element, Length::Fixed(length)) => {
                let length = usize::try_from(*length).map_err(|_| ConstFault::refused(expr, ConstantForm::ArrayTooLongToParse))?;
                Ok(self.table_columns(expr, element)? * length)
            }
            CheckedType::Struct(nominal) => parts(self.table_struct_fields(nominal)),
            _ => Err(ConstFault::refused(expr, ConstantForm::ParserOverThisElementType)),
        }
    }

    /// The field types of the struct `nominal` as the instance has them.
    fn table_struct_fields(&self, nominal: &Nominal) -> Vec<CheckedType> {
        self.types.instance_fields(nominal.declaration, nominal).into_iter().map(|field| field.value_type).collect()
    }

    /// The value of type `ty` the next tokens of `cells` stand for.
    pub(super) fn read_table_cell(&mut self, site: &TableRowSite, ty: &CheckedType, cells: &mut std::slice::Iter<&str>) -> Result<TypeConstant, ConstFault> {
        match ty {
            CheckedType::F64 => self.read_real_cell(site, cells),
            CheckedType::F32 => self.read_float_cell(site, cells, BinaryFormat::SINGLE),
            CheckedType::F16 => self.read_float_cell(site, cells, BinaryFormat::HALF),
            CheckedType::F128 => self.read_float_cell(site, cells, BinaryFormat::QUAD),
            CheckedType::Bool => Ok(TypeConstant::Bool(self.next_cell(site, cells)?.boolean().map_err(|fault| site.fault(fault))?)),
            CheckedType::UnsignedInteger(bits) => self.read_integer_cell(site, cells, *bits, false),
            CheckedType::Integer(bits) => self.read_integer_cell(site, cells, *bits, true),
            CheckedType::Enum(_) if let Some(inner) = ty.optional_payload(self.design) => self.read_option_cell(site, inner, cells),
            CheckedType::Tuple(items) => self.read_cells(site, CompositeKind::Tuple, items, cells),
            CheckedType::Array(element, Length::Fixed(length)) => {
                let length = usize::try_from(*length).map_err(|_| ConstFault::refused(site.expression, ConstantForm::ArrayTooLongToParse))?;
                self.read_cells(site, CompositeKind::Array, &vec![(**element).clone(); length], cells)
            }
            CheckedType::Struct(nominal) => {
                let fields = self.table_struct_fields(nominal);
                self.read_cells(site, CompositeKind::Struct, &fields, cells)
            }
            _ => Err(ConstFault::refused(site.expression, ConstantForm::ParserOverThisElementType)),
        }
    }

    /// The composite of `kind` whose parts are the cells of `types`, in order.
    fn read_cells(&mut self, site: &TableRowSite, kind: CompositeKind, types: &[CheckedType], cells: &mut std::slice::Iter<&str>) -> Result<TypeConstant, ConstFault> {
        let parts = types.iter().map(|part| self.read_table_cell(site, part, cells)).collect::<Result<Vec<_>, _>>()?;
        Ok(self.make(kind, parts))
    }

    /// The next token as a cell; the column count was checked, so a missing one is the checker's mistake.
    fn next_cell<'b, 'c: 'b>(&self, site: &'b TableRowSite<'_>, cells: &mut std::slice::Iter<'_, &'c str>) -> Result<TableTokenCell<'b>, ConstFault> {
        let token: &'c str = cells.next().ok_or_else(|| ConstFault::refused(site.expression, ConstantForm::ParserWhoseArrayTypeCheckerDidNot))?;
        Ok(TableTokenCell::new(site.source, site.row, token))
    }

    /// An `f64` cell.
    fn read_real_cell(&mut self, site: &TableRowSite, cells: &mut std::slice::Iter<&str>) -> Result<TypeConstant, ConstFault> {
        let value = self.next_cell(site, cells)?.real().map_err(|fault| site.fault(fault))?;
        Ok(TypeConstant::Real(IrReal::new(value)))
    }

    /// A float cell of `format`: its bit pattern, rounded once from the text.
    fn read_float_cell(&mut self, site: &TableRowSite, cells: &mut std::slice::Iter<&str>, format: BinaryFormat) -> Result<TypeConstant, ConstFault> {
        let pattern = self.next_cell(site, cells)?.float_pattern(format).map_err(|fault| site.fault(fault))?;
        Ok(TypeConstant::FloatBits(pattern))
    }

    /// An integer cell of `bits` bits: a value for at most 64 bits, a handle of the wide arena for more.
    fn read_integer_cell(&mut self, site: &TableRowSite, cells: &mut std::slice::Iter<&str>, bits: u32, signed: bool) -> Result<TypeConstant, ConstFault> {
        let limbs = self.next_cell(site, cells)?.integer(bits, signed).map_err(|fault| site.fault(fault))?;
        if bits > 64 {
            return Ok(self.wide_constant(&DynamicInteger::from_pattern(bits, signed, &limbs)));
        }
        let pattern = i128::from(limbs.first().copied().unwrap_or(0));
        let negative = signed && pattern >> (bits - 1) & 1 == 1;
        Ok(TypeConstant::Integer(if negative { pattern - (1i128 << bits) } else { pattern }))
    }

    /// An `Option` cell of `k` columns: `None` exactly when every one of them is `none`; otherwise the `Some` of the cell of
    /// the inner type, each inner part read by the rule of its own type (an inner `Option` reads its own `none`s, and a leaf
    /// that is no `Option` refuses a `none` as `E0706`). An `Option` of no column is no row (the bound refuses it).
    fn read_option_cell(&mut self, site: &TableRowSite, inner: &CheckedType, cells: &mut std::slice::Iter<&str>) -> Result<TypeConstant, ConstFault> {
        let columns = self.table_columns(site.expression, inner)?;
        if columns == 0 {
            return Err(ConstFault::refused(site.expression, ConstantForm::ParserOverThisElementType));
        }
        if cells.clone().take(columns).all(|token| TableTokenCell::new(site.source, site.row, token).is_absent()) {
            cells.nth(columns - 1);
            return Ok(self.make(CompositeKind::Option, Vec::new()));
        }
        let held = self.read_table_cell(site, inner, cells)?;
        Ok(self.make(CompositeKind::Option, vec![held]))
    }
}
