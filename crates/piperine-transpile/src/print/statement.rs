//! `StatementPrinter`: the statements of the IR as Rust lines (one statement each): a `let`, an
//! expression statement, a contribution in the structured form of an `analog` block, and an
//! assignment (`x = e;`, `x = x + e;`, through field and index projections). The values a statement holds print through the owner's `ExpressionPrinter`; a
//! trace, an `emit` and a commit through its `RecordPrinter`.

use piperine_ir::{Addend, BinaryOp, Expression, ExpressionId, Local, Place, Projection, QuantityRole, Statement, StatementId, ModelTypeKind, ValueType};

use crate::TranspileError;
use crate::print::analog::written::WrittenBlock;
use crate::print::expression::{ExpressionPiece, Precedence};
use crate::print::text::Text;
use crate::print::{ContributionSums, ExpressionPrinter};

/// Prints the statements of one owner: what it reads of each local (its type, whether it is
/// `mut`, whether the elaborator made it) and the accumulators a contribution adds to.
#[derive(Debug)]
pub struct StatementPrinter {
    /// The type of each local of the owner, by index.
    local_types: Vec<ValueType>,
    /// Whether each local of the owner was declared `let mut`, by index: only that local prints
    /// `let mut` and is the target of an assignment (§1.5.12).
    mutable: Vec<bool>,
    /// Whether each local of the owner is a temporary the elaborator made (its IR name holds a `$`, which no
    /// written identifier can), by index: such a local may go unread (a `match` temporary whose arm binds nothing).
    synthesized: Vec<bool>,
    /// The accumulators a contribution adds to, in the structured form of an `analog` block
    /// (`ContributionSums`); `None` where a contribution has no lowering.
    sums: Option<ContributionSums>,
    /// Whether the code leaves out the contributions and the traces: that of a function other than `terms`, which alone writes them.
    leaves_out_terms: bool,
}

impl StatementPrinter {
    /// The printer of the statements of an owner whose locals are `locals`, where a contribution has no lowering.
    pub(crate) fn of_locals(locals: &[Local]) -> StatementPrinter {
        StatementPrinter {
            local_types: locals.iter().map(|l| l.value_type.clone()).collect(),
            mutable: locals.iter().map(|l| l.mutable).collect(),
            synthesized: locals.iter().map(Self::is_synthesized).collect(),
            sums: None,
            leaves_out_terms: false,
        }
    }

    /// This printer with a contribution printing as an addition to the accumulators `sums` names.
    pub(crate) fn with_contribution_sums(self, sums: ContributionSums) -> StatementPrinter {
        StatementPrinter { sums: Some(sums), ..self }
    }

    /// This printer without the contributions and the traces, which are the business of `terms` (ABI §6.6 rule 4): what they read is
    /// no read of the function printed.
    pub(crate) fn without_terms(self) -> StatementPrinter {
        StatementPrinter { leaves_out_terms: true, ..self }
    }

    /// Whether the code leaves out the contributions and the traces.
    pub(crate) fn leaves_out_terms(&self) -> bool {
        self.leaves_out_terms
    }

    /// The type of local `local` of the owner; `None` for an index out of range.
    pub(crate) fn local_type(&self, local: u32) -> Option<&ValueType> {
        self.local_types.get(local as usize)
    }

    /// Whether `local` is a temporary of the elaborator rather than a name the author wrote: its name holds a character no
    /// MSL name holds, `$` of a temporary or `.` of a record field or of a parameter of an unrolled call.
    fn is_synthesized(local: &Local) -> bool {
        local.name.contains(['$', '.'])
    }

    /// Statement `s` of the owner `expressions` prints: `let name = init;`, `expr;`, a
    /// contribution, an assignment, or a record write.
    pub fn statement(&self, expressions: &ExpressionPrinter<'_>, s: StatementId) -> Result<String, TranspileError> {
        let ir = expressions.ir;
        match ir.statement(s) {
            Statement::Let { local, initial_value: init } => self.let_statement(expressions, *local, *init),
            Statement::Expression(e) => Self::expression_statement(expressions, *e),
            Statement::Contribute { branch, quantity, addends } => match &self.sums {
                Some(sums) => Self::contribution(expressions, sums, *branch, *quantity, addends),
                None => Err(TranspileError::Unsupported {
                    form: "contribution".into(),
                    path: format!("{} s{}", expressions.path, s.index()),
                    origin: addends.first().map_or_else(|| expressions.origin.clone(), |a| ir.expression_origin(a.value).clone()),
                }),
            },
            Statement::Assign { place, operator: op, value } => self.assign(expressions, place, *op, *value),
            Statement::BoundStep { value, .. } => Err(expressions.unsupported(*value, "`bound_step` outside the top level of the `analog` block")),
            Statement::Trace { site, fields } => expressions.records().trace(expressions, s, *site, fields),
            Statement::Emit { stream, fields } => expressions.records().emit(expressions, s, *stream, fields),
            Statement::Commit { carrier, value, after, target } => expressions.records().commit(expressions, s, *carrier, *value, *after, target.as_ref()),
        }
    }

    /// `let name = init;`: `let mut` for a local declared so, an annotation for a function value.
    fn let_statement(&self, expressions: &ExpressionPrinter<'_>, local: u32, init_id: ExpressionId) -> Result<String, TranspileError> {
        let Some(name) = expressions.local(local) else {
            return Err(expressions.unsupported(init_id, "a let of a local out of range"));
        };
        let init = expressions.expression(init_id)?;
        // a deferred `let x;` starts at a placeholder its first assignment overwrites
        // a temporary the elaborator makes for a `match` (`match$0`) is unread when its arm binds nothing (`Some(_)`)
        let keyword = if self.mutable.get(local as usize).copied().unwrap_or(false) {
            "#[allow(unused_assignments, unused_variables)] let mut"
        } else if self.synthesized.get(local as usize).copied().unwrap_or(false) {
            "#[allow(unused_variables)] let"
        } else {
            "let"
        };
        // a function value has no type of its own to infer: the local is the `Rc<dyn Fn>` it holds; a value that ends in a `loop`
        // may leave only by `return` (the tangent of `loop { .. return r; }`), so Rust types it `!` and the local needs its own type
        let annotation = match self.local_types.get(local as usize) {
            Some(ty @ ValueType::Fn(..)) => format!(": {}", expressions.rust_type(ty, &expressions.path)?),
            Some(ty) if Self::ends_in_loop(expressions.ir, init_id) => format!(": {}", expressions.rust_type(ty, &expressions.path)?),
            _ => String::new(),
        };
        Ok(format!("{keyword} {name}{annotation} = {init};"))
    }

    /// Whether the `let` of `local` says already that nothing may read it.
    pub(crate) fn allows_unread(&self, local: u32) -> bool {
        [&self.mutable, &self.synthesized].iter().any(|marked| marked.get(local as usize).copied().unwrap_or(false))
    }

    /// Whether the value of `e` is the value of a `loop`: the loop itself, or a block whose result ends in one.
    fn ends_in_loop(ir: &piperine_ir::Ir, e: ExpressionId) -> bool {
        match ir.expression(e) {
            Expression::Loop { .. } => true,
            Expression::Block { value: Some(value), .. } => Self::ends_in_loop(ir, *value),
            _ => false,
        }
    }

    /// `e` as a statement: an `if` closes with its brace; anything else takes a `;`.
    fn expression_statement(expressions: &ExpressionPrinter<'_>, e: ExpressionId) -> Result<String, TranspileError> {
        let piece: ExpressionPiece = expressions.piece(e)?;
        let ir = expressions.ir;
        let block = matches!(ir.expression(e), Expression::If { .. }) && *ir.expression_type(e) == ValueType::Unit && piece.precedence == Precedence::Low;
        Ok(if block { piece.text } else { format!("{};", piece.text) })
    }

    /// A contribution of the structured form (`ContributionSums`): each addend added to its
    /// branch's sum, then the flag of its quantity set when the branch has one. An arm not taken
    /// never runs this, so it adds nothing (§11 rule 4).
    fn contribution(expressions: &ExpressionPrinter<'_>, sums: &ContributionSums, branch: u32, quantity: QuantityRole, addends: &[Addend]) -> Result<String, TranspileError> {
        let mut lines = Vec::with_capacity(addends.len() + 2);
        if let Some(first) = addends.first() {
            lines.push(sums.comment(branch, quantity, expressions.ir.expression_origin(first.value)));
        }
        for addend in addends.iter().filter(|addend| expressions.takes(addend)) {
            let sum = sums.sum(branch, quantity, addend.operator);
            let value = if addend.negated { expressions.negated(addend.value)? } else { expressions.right_of_add(addend.value)? };
            lines.push(format!("{sum} = {sum} + {value};"));
            for (column, tangent) in expressions.written.iter().flat_map(|written| written.tangents_of(addend.value)) {
                let name = WrittenBlock::variable(&sum, *column);
                let value = if addend.negated { expressions.negated(*tangent)? } else { expressions.right_of_add(*tangent)? };
                lines.push(format!("{name} = {name} + {value};"));
            }
        }
        lines.extend(sums.flag(branch, quantity).map(|flag| format!("{flag} = true;")));
        Ok(lines.join("\n"))
    }

    /// `place = value;`, or `place = place op value;` for `place op= value;`: the `runtime` integers,
    /// `RuntimeReal` has the operators but no `op=` forms (§1.5.12).
    fn assign(&self, expressions: &ExpressionPrinter<'_>, place: &Place, op: Option<BinaryOp>, value: ExpressionId) -> Result<String, TranspileError> {
        if !place.path.is_empty() {
            return self.assign_through(expressions, place, op, value);
        }
        let (Some(name), Some(ty)) = (expressions.local(place.local), self.local_types.get(place.local as usize)) else {
            return Err(expressions.unsupported(value, "an assignment to a local out of range"));
        };
        Self::assign_to(expressions, name, ty, op, value)
    }

    /// `target = value;` or `target = target op value;`, `target` a Rust place of type `ty`.
    fn assign_to(expressions: &ExpressionPrinter<'_>, name: &str, ty: &ValueType, op: Option<BinaryOp>, value: ExpressionId) -> Result<String, TranspileError> {
        let Some(op) = op else {
            // a temporary an inlined `Option` call assigns may never be read (`f().is_some()`): an
            // attribute on an assignment is unstable, on a block statement it is not
            return Ok(format!("#[allow(unused_assignments)] {{ {name} = {}; }}", expressions.expression(value)?));
        };
        let (symbol, right) = Self::compound_operands(expressions, ty, op, value)?;
        // the last assignment of a loop may never be read: an attribute on an assignment is
        // unstable, on a block statement it is not
        Ok(format!("#[allow(unused_assignments)] {{ {name} = {name} {symbol} {right}; }}"))
    }

    /// The operator symbol of `op=` and the right operand, printed at the strength the operator asks.
    fn compound_operands(expressions: &ExpressionPrinter<'_>, ty: &ValueType, op: BinaryOp, value: ExpressionId) -> Result<(String, String), TranspileError> {
        let real = *ty == ValueType::F64 && !expressions.plain;
        let (symbol, prec) = expressions.operator(value, op, real)?;
        if matches!(prec, Precedence::Compare | Precedence::And | Precedence::Or) {
            return Err(expressions.unsupported(value, &format!("`{op:?}=`: only an arithmetic or bit operator has a compound assignment")));
        }
        let right = expressions.piece(value)?;
        let right = match prec {
            Precedence::BitAnd | Precedence::BitOr | Precedence::BitXor | Precedence::Shift => right.at(Precedence::Unary),
            _ => right.at(ExpressionPrinter::stronger(prec)),
        };
        Ok((symbol.to_string(), right.to_string()))
    }

    /// `place = value;` or `place op= value;` where the place has projections: Rust's place
    /// expression, each index checked. A place with an index under an operator, or with more than one index, is written by
    /// `assign_through_cells`, so that each index runs once (§1.5.12).
    fn assign_through(&self, expressions: &ExpressionPrinter<'_>, place: &Place, op: Option<BinaryOp>, value: ExpressionId) -> Result<String, TranspileError> {
        let (Some(name), Some(local_ty)) = (expressions.local(place.local), self.local_types.get(place.local as usize)) else {
            return Err(expressions.unsupported(value, "an assignment to a local out of range"));
        };
        let indexes = place.path.iter().filter(|step| matches!(step, Projection::Index(_))).count();
        if indexes > 1 || (indexes == 1 && op.is_some()) {
            return Self::assign_through_cells(expressions, (name, local_ty), &place.path, op, value);
        }
        let (mut target, mut ty) = (name.to_string(), local_ty.clone());
        for step in &place.path {
            match step {
                Projection::Field(k) => {
                    let label = expressions.field_name(&ty, *k).ok_or_else(|| expressions.unsupported(value, "an assignment to a field that does not exist"))?;
                    let next = Self::field_type(expressions, &ty, *k).ok_or_else(|| expressions.unsupported(value, "an assignment to a field that does not exist"))?;
                    target = format!("{target}.{label}");
                    ty = next;
                }
                Projection::Index(index) => {
                    let ValueType::Array(element, _) = &ty else { return Err(expressions.unsupported(value, "an assignment to an element of a value that is not an array")) };
                    let site = expressions.site(value);
                    target = format!("{target}[runtime::ControlIndex::of({}, {target}.len(), {site:?})]", expressions.index_value(*index)?);
                    ty = (**element).clone();
                }
            }
        }
        Self::assign_to(expressions, &target, &ty, op, value)
    }

    /// `place = value;` or `place op= value;` through a place whose indexes run once each, in order, whatever the place
    /// reads. Plain `=`: the operand first (it may read the array it assigns), then the indexes. `op=` is
    /// `place = place op value` (§1.5.12): the indexes, then the old value of the place, then the operand, which may write
    /// the array or a local the index reads. The rows are then borrowed one by one, each checked against its own length.
    /// The locals are the printer's own names (`Text::generated`), which no MSL name prints as, so none hides a name the
    /// place or the operand reads.
    fn assign_through_cells(expressions: &ExpressionPrinter<'_>, (name, local_ty): (&str, &ValueType), path: &[Projection], op: Option<BinaryOp>, value: ExpressionId) -> Result<String, TranspileError> {
        let operand = Text::generated("operand");
        let right = match op {
            Some(op) => Some(Self::compound_operands(expressions, &Self::place_type(expressions, local_ty, path, value)?, op, value)?),
            None => None,
        };
        let mut indexes = Vec::new();
        for step in path {
            if let Projection::Index(index) = step {
                indexes.push(format!("let {} = {};", Text::generated(&format!("at{}", indexes.len())), expressions.index_value(*index)?));
            }
        }
        let mut lines = Vec::new();
        let old = Text::generated("before");
        match &right {
            Some((_, right)) => {
                lines.append(&mut indexes);
                lines.push(format!("let {old} = {};", Self::element_of(expressions, (name, local_ty), path, value)?));
                lines.push(format!("let {operand} = {right};"));
            }
            None => {
                lines.push(format!("let {operand} = {};", expressions.expression(value)?));
                lines.append(&mut indexes);
            }
        }
        let (mut target, mut ty, mut cells) = (name.to_string(), local_ty.clone(), 0);
        for step in path {
            match step {
                Projection::Field(k) => {
                    let label = expressions.field_name(&ty, *k).ok_or_else(|| expressions.unsupported(value, "an assignment to a field that does not exist"))?;
                    let next = Self::field_type(expressions, &ty, *k).ok_or_else(|| expressions.unsupported(value, "an assignment to a field that does not exist"))?;
                    target = format!("{target}.{label}");
                    ty = next;
                }
                Projection::Index(_) => {
                    let ValueType::Array(element, _) = &ty else { return Err(expressions.unsupported(value, "an assignment to an element of a value that is not an array")) };
                    let (cell, site) = (Text::generated(&format!("cell{cells}")), expressions.site(value));
                    lines.push(format!("let {cell} = &mut {target}[runtime::ControlIndex::of({}, {target}.len(), {site:?})];", Text::generated(&format!("at{cells}"))));
                    (target, ty, cells) = (format!("(*{cell})"), (**element).clone(), cells + 1);
                }
            }
        }
        lines.push(match right {
            Some((symbol, _)) => format!("{target} = {old} {symbol} {operand};"),
            None => format!("{target} = {operand};"),
        });
        Ok(format!("#[allow(unused_assignments)] {{ {} }}", lines.join(" ")))
    }

    /// The value of the element or field `path` reaches, read with the indexes the `at<k>_` locals hold, each checked against
    /// the length of its row.
    fn element_of(expressions: &ExpressionPrinter<'_>, (name, local_ty): (&str, &ValueType), path: &[Projection], value: ExpressionId) -> Result<String, TranspileError> {
        let (mut target, mut ty, mut cells) = (name.to_string(), local_ty.clone(), 0);
        for step in path {
            match step {
                Projection::Field(k) => {
                    let label = expressions.field_name(&ty, *k).ok_or_else(|| expressions.unsupported(value, "an assignment to a field that does not exist"))?;
                    let next = Self::field_type(expressions, &ty, *k).ok_or_else(|| expressions.unsupported(value, "an assignment to a field that does not exist"))?;
                    target = format!("{target}.{label}");
                    ty = next;
                }
                Projection::Index(_) => {
                    let ValueType::Array(element, _) = &ty else { return Err(expressions.unsupported(value, "an assignment to an element of a value that is not an array")) };
                    let site = expressions.site(value);
                    target = format!("{target}[runtime::ControlIndex::of({}, {target}.len(), {site:?})]", Text::generated(&format!("at{cells}")));
                    (ty, cells) = ((**element).clone(), cells + 1);
                }
            }
        }
        Ok(target)
    }

    /// The type of the element or field `path` reaches from a local of type `local_ty`.
    fn place_type(expressions: &ExpressionPrinter<'_>, local_ty: &ValueType, path: &[Projection], value: ExpressionId) -> Result<ValueType, TranspileError> {
        let mut ty = local_ty.clone();
        for step in path {
            ty = match (step, &ty) {
                (Projection::Index(_), ValueType::Array(element, _)) => (**element).clone(),
                (Projection::Field(k), _) => Self::field_type(expressions, &ty, *k).ok_or_else(|| expressions.unsupported(value, "an assignment to a field that does not exist"))?,
                _ => return Err(expressions.unsupported(value, "an assignment to an element of a value that is not an array")),
            };
        }
        Ok(ty)
    }

    /// The type of field `index` of a struct or a tuple type.
    fn field_type(expressions: &ExpressionPrinter<'_>, ty: &ValueType, index: u32) -> Option<ValueType> {
        match ty {
            ValueType::Tuple(parts) => parts.get(index as usize).cloned(),
            ValueType::Struct(id) => match &expressions.ir.type_data(*id).kind {
                ModelTypeKind::Struct { fields, .. } => fields.get(index as usize).map(|(_, ty)| ty.clone()),
                ModelTypeKind::Enum { .. } => None,
            },
            _ => None,
        }
    }
}
