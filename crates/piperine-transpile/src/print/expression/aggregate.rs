//! The aggregate forms of the IR as Rust: construction of tuples,
//! arrays, structs and enum variants; field and element reads; `len`; variant tests and
//! fields; `Option` packing; and the comparison of aggregates. An assignment through
//! field and index projections is a statement (`print/statement.rs`). Each is plain Rust over the
//! items of `print/types.rs`. An index outside its length is a panic naming the index and where it
//! was written (`runtime::ControlIndex`, §1.5.25).

use piperine_ir::{BinaryOp, Expression, ExpressionId, IrTypeId, ModelTypeKind, ValueType};

use crate::TranspileError;
use crate::print::expression::{ExpressionPiece, Precedence};
use crate::print::{Text, TypeItems, ExpressionPrinter};

impl ExpressionPrinter<'_> {
    /// The Rust of the aggregate form `e`.
    pub(super) fn aggregate(&self, e: ExpressionId) -> Result<ExpressionPiece, TranspileError> {
        let atom = |text: String| Ok(ExpressionPiece::new(text, Precedence::Atom));
        match self.ir.expression(e) {
            Expression::Tuple(parts) => {
                if !matches!(self.ir.expression_type(e), ValueType::Tuple(_)) {
                    return Err(self.unsupported(e, "a tuple expression that is not typed as a tuple"));
                }
                let parts = self.parts(parts)?;
                atom(if parts.len() == 1 { format!("({},)", parts[0]) } else { format!("({})", parts.join(", ")) })
            }
            Expression::Array(parts) => {
                let ValueType::Array(element, _) = self.ir.expression_type(e) else { return Err(self.unsupported(e, "an array expression that is not typed as an array")) };
                if parts.is_empty() {
                    // no element names the element type, so the empty array says it (H.5 rule 1)
                    return atom(format!("<[{}; 0]>::default()", self.rust_type(element, &format!("{} e{}", self.path, e.index()))?));
                }
                let parts = self.parts(parts)?;
                atom(format!("[{}]", parts.join(", ")))
            }
            Expression::ArrayRepeat { element, count } => {
                if !matches!(self.ir.expression_type(e), ValueType::Array(..)) {
                    return Err(self.unsupported(e, "an array expression that is not typed as an array"));
                }
                let part = self.expression(*element)?;
                // a function value is shared, not copied, so an array of them clones the one
                if TypeItems::holds_shared(self.ir, self.ir.expression_type(*element)) {
                    let one = Text::generated("element");
                    return atom(format!("{{ let {one} = {part}; std::array::from_fn::<_, {count}, _>(|_| {one}.clone()) }}"));
                }
                atom(format!("[{part}; {count}]"))
            }
            Expression::StructOf { value_type: ty, fields } => self.struct_expression(e, *ty, fields),
            Expression::VariantOf { value_type: ty, variant, fields } => self.variant_expression(e, *ty, *variant, fields),
            Expression::Field { expression: expr, index } => {
                let name = self.field_name(self.ir.expression_type(*expr), *index).ok_or_else(|| self.unsupported(e, "a field read of a value with no such field"))?;
                atom(format!("{}.{name}", self.operand(*expr)?))
            }
            Expression::Index { expression: expr, index } => atom(self.element_read(e, *expr, *index)?),
            Expression::Length(expr) => atom(format!("runtime::UnsignedInteger::<64>::new({}.len() as u64)", self.operand(*expr)?)),
            Expression::IsVariant { expression: expr, variant } => {
                let (name, _) = self.variant_label(self.ir.expression_type(*expr), *variant).ok_or_else(|| self.unsupported(e, "a variant test of a value that is not an enum"))?;
                atom(format!("matches!({}, {name} {{ .. }})", self.piece(*expr)?.text))
            }
            Expression::VariantField { expression: expr, variant, field } => {
                let fault = format!("{}: the value is not the variant {}", self.site(e), self.variant_label(self.ir.expression_type(*expr), *variant).map(|(name, _)| name).unwrap_or_default());
                self.variant_read(e, *expr, *variant, *field, &fault)
            }
            // `unwrap` and `expect`: the field, or a fault of the run that names the message
            Expression::Unwrap { expression: expr, variant, field, message } => self.variant_read(e, *expr, *variant, *field, message),
            _ => Err(self.unsupported(e, "a form that is not an aggregate")),
        }
    }

    /// Field `field` of variant `variant` of the enum value `expr`, or a fault of the run naming `fault` when the value is
    /// another variant.
    fn variant_read(&self, e: ExpressionId, expr: ExpressionId, variant: u32, field: u32, fault: &str) -> Result<ExpressionPiece, TranspileError> {
        let (name, fields) = self.variant_label(self.ir.expression_type(expr), variant).ok_or_else(|| self.unsupported(e, "a variant field of a value that is not an enum"))?;
        let (label, held) = fields.get(field as usize).cloned().ok_or_else(|| self.unsupported(e, "a variant field out of range"))?;
        // a payload held behind an `Rc` (R-4) is read as the value it holds
        let ValueType::Enum(owner) = self.ir.expression_type(expr).clone() else { return Err(self.unsupported(e, "a variant field of a value that is not an enum")) };
        let read = if piperine_ir::TypeReach::new(self.ir.types()).is_indirect(owner, &held) { "(*field_).clone()" } else { "field_" };
        // a scrutinee that is itself a `match` or an `if` needs no parentheses (rustc warns of them): the field of a variant of
        // a variant reads `match match ..`
        let scrutinee = self.piece(expr)?;
        let scrutinee = if ["match ", "if "].iter().any(|head| scrutinee.text.starts_with(head)) { scrutinee.text } else { scrutinee.at(Precedence::Atom) };
        Ok(ExpressionPiece::new(format!("match {scrutinee} {{ {name} {{ {label}: field_, .. }} => {read}, _ => runtime::Panic::raise({fault:?}.to_string()) }}"), Precedence::Atom))
    }

    /// `parts` each as a Rust expression.
    fn parts(&self, parts: &[ExpressionId]) -> Result<Vec<String>, TranspileError> {
        parts.iter().map(|part| self.expression(*part)).collect()
    }

    /// `where` an access was written: `file:line:col`, what a panic names.
    pub(crate) fn site(&self, e: ExpressionId) -> String {
        self.ir.expression_origin(e).to_string()
    }

    /// The printed label of field `index` of a struct or a tuple: its name, or its number.
    pub(crate) fn field_name(&self, ty: &ValueType, index: u32) -> Option<String> {
        match ty {
            ValueType::Tuple(parts) => ((index as usize) < parts.len()).then(|| index.to_string()),
            ValueType::Struct(id) => match &self.ir.type_data(*id).kind {
                ModelTypeKind::Struct { fields, .. } => fields.get(index as usize).map(|(name, _)| Self::label(name)),
                ModelTypeKind::Enum { .. } => None,
            },
            _ => None,
        }
    }

    /// A field name as it prints: a number as it is, a name as `Text::identifier`.
    fn label(name: &str) -> String {
        if name.chars().all(|c| c.is_ascii_digit()) { name.to_string() } else { Text::identifier(name) }
    }

    /// `Enum::Variant` and the labelled fields of variant `variant` of the enum `ty`.
    pub(super) fn variant_label(&self, ty: &ValueType, variant: u32) -> Option<(String, Vec<(String, ValueType)>)> {
        let ValueType::Enum(id) = ty else { return None };
        let ModelTypeKind::Enum { variants, .. } = &self.ir.type_data(*id).kind else { return None };
        let chosen = variants.get(variant as usize)?;
        let fields = chosen.fields.iter().map(|(name, ty)| (Self::label(name), ty.clone())).collect();
        Some((format!("{}::{}", TypeItems::new(self.ir).name(*id), Text::identifier(&chosen.name)), fields))
    }

    /// `S { a: x, b: y }`, `S(x, y)` or `S` for the struct `ty`.
    fn struct_expression(&self, e: ExpressionId, ty: IrTypeId, fields: &[ExpressionId]) -> Result<ExpressionPiece, TranspileError> {
        let data = self.ir.type_data(ty);
        let ModelTypeKind::Struct { form, fields: declared } = &data.kind else { return Err(self.unsupported(e, "a struct expression of a type that is not a struct")) };
        let values = self.parts(fields)?;
        let items = TypeItems::new(self.ir);
        let mut name = items.name(ty).to_string();
        // a field that holds a float of another width alone, `R::In<f32>`, gives Rust no real to infer: the literal names it
        if items.holds_real(&ValueType::Struct(ty)) && !declared.iter().any(|(_, field)| items.fixes_real(field)) {
            name.push_str(if self.plain { "::<f64>" } else { "::<R>" });
        }
        Ok(ExpressionPiece::new(self.constructed(&name, *form, declared, &values), Self::literal_precedence(*form)))
    }

    /// `E::V { n: x }`, `E::V(x)` or `E::V` for variant `variant` of the enum `ty`.
    fn variant_expression(&self, e: ExpressionId, ty: IrTypeId, variant: u32, fields: &[ExpressionId]) -> Result<ExpressionPiece, TranspileError> {
        let ModelTypeKind::Enum { variants, .. } = &self.ir.type_data(ty).kind else { return Err(self.unsupported(e, "a variant expression of a type that is not an enum")) };
        let chosen = variants.get(variant as usize).ok_or_else(|| self.unsupported(e, "a variant out of range"))?;
        let reach = piperine_ir::TypeReach::new(self.ir.types());
        let values: Vec<String> = self.parts(fields)?.into_iter().zip(&chosen.fields).map(|(value, (_, held))| if reach.is_indirect(ty, held) { format!("std::rc::Rc::new({value})") } else { value }).collect();
        let items = TypeItems::new(self.ir);
        // an enum that holds a real is generic over it, and a variant that holds none (`Dot`) names no real
        // for Rust to infer: it is written on the instance, `Shape::<f64>::Dot`
        let real = if self.plain { "f64" } else { "R" };
        let owner = if items.holds_real(&ValueType::Enum(ty)) { format!("{}::<{real}>", items.name(ty)) } else { items.name(ty).to_string() };
        let name = format!("{owner}::{}", Text::identifier(&chosen.name));
        Ok(ExpressionPiece::new(self.constructed(&name, chosen.form, &chosen.fields, &values), Self::literal_precedence(chosen.form)))
    }

    /// How strongly a literal of `form` binds: a braced one (`S { a: x }`) is no atom, because Rust
    /// refuses it bare in the head of an `if`, a `while` or a `match`, so it is parenthesized wherever
    /// it is an operand or a scrutinee; a unit or a tuple one is an atom.
    fn literal_precedence(form: piperine_ir::TypeFieldsForm) -> Precedence {
        if form == piperine_ir::TypeFieldsForm::Named { Precedence::Low } else { Precedence::Atom }
    }

    /// `name` built from `values` the way `form` writes it.
    fn constructed(&self, name: &str, form: piperine_ir::TypeFieldsForm, declared: &[(String, ValueType)], values: &[String]) -> String {
        match form {
            piperine_ir::TypeFieldsForm::Unit => name.to_string(),
            piperine_ir::TypeFieldsForm::Tuple => format!("{name}({})", values.join(", ")),
            piperine_ir::TypeFieldsForm::Named => {
                let pairs: Vec<String> = declared.iter().zip(values).map(|((field, _), value)| format!("{}: {value}", Self::label(field))).collect();
                format!("{name} {{ {} }}", pairs.join(", "))
            }
        }
    }

    /// An index as a Rust `i128`: the integer's value, whatever its sign; an integer wider than 64 bits is read saturated
    /// (`runtime::IndexPosition`), so a value past the `i128` range is still past every length and panics as a narrow one does
    /// (§1.5.25).
    pub(crate) fn index_value(&self, index: ExpressionId) -> Result<String, TranspileError> {
        if self.ir.expression_type(index).is_wide_integer() {
            return Ok(format!("runtime::IndexPosition::position({})", self.operand(index)?));
        }
        Ok(format!("{}.get() as i128", self.operand(index)?))
    }

    /// `base[index]` with the index checked.
    fn element_read(&self, e: ExpressionId, base: ExpressionId, index: ExpressionId) -> Result<String, TranspileError> {
        let (base_text, site) = (self.operand(base)?, self.site(e));
        Ok(format!("runtime::ControlIndex::at(&{base_text}, {}, {site:?})", self.index_value(index)?))
    }

    /// Whether `e` has an aggregate type.
    pub(super) fn is_aggregate_operand(&self, e: ExpressionId) -> bool {
        matches!(self.ir.expression_type(e), ValueType::Tuple(_) | ValueType::Array(..) | ValueType::Struct(_) | ValueType::Enum(_))
    }

    /// `a == b`, `a < b` over two aggregates: Rust's derived operators. The code's real `R` compares
    /// by value (`runtime::RuntimeReal` is `PartialEq + PartialOrd`), so an aggregate that holds one derives them.
    pub(super) fn aggregate_comparison(&self, e: ExpressionId, op: BinaryOp, lhs: ExpressionId, rhs: ExpressionId) -> Result<ExpressionPiece, TranspileError> {
        let symbol = match op {
            BinaryOp::Eq => "==",
            BinaryOp::Ne => "!=",
            BinaryOp::LessThan => "<",
            BinaryOp::LessEqual => "<=",
            BinaryOp::GreaterThan => ">",
            BinaryOp::GreaterEqual => ">=",
            _ => return Err(self.unsupported(e, "an operator that does not apply to aggregates")),
        };
        Ok(ExpressionPiece::new(format!("{} {symbol} {}", self.piece(lhs)?.at(Precedence::Unary), self.piece(rhs)?.at(Precedence::Unary)), Precedence::Compare))
    }
}
