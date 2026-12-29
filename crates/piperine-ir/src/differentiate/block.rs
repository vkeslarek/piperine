//! The tangent pass over the code of one body (§14.2.3, "The unit"): [`Differentiation::of_block`] takes the statements of an
//! `analog` block that hold `Expression::Ddx` and gives the statements that hold none.
//!
//! A *round* walks the block once against one variable. It writes, beside each statement that binds or assigns a local whose
//! tangent a `ddx` of that variable reads (`need`), the tangent statement (`forward`), and puts in place of each `ddx` the tangent
//! of its value, an expression over the tangent locals. The tangent statements are statements like any other, so the round
//! against the next variable, or the next round against the same one, differentiates them where they are read: a `ddx` of a value
//! that reads a `ddx` is resolved one order a round. The tangent of a local is written once per variable, whatever the number of `ddx`
//! that read it, and the rounds are as many as the variables times the orders the source nests.
//!
//! An expression keeps its id and its value through the pass, and a statement its id: a table that names either stays right.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::build::IrBuilder;
use crate::ids::{ExpressionId, StatementId};
use crate::model::{Expression, IrOrigin, Local, ValueType};

use super::need::{Demands, TangentNeed};
use super::orders::Orders;
use super::statements::{TangentFrame, TangentStatement};
use super::widening::PairLocal;
use super::{Differentiation, NotDifferentiable, SignalValues, Variable};

/// The code of a body after the tangent pass.
#[derive(Debug, Clone, PartialEq)]
pub struct TangentCode {
    /// The statements, those given with their tangent statements beside them; empty for [`Differentiation::of_value`].
    pub statements: Vec<StatementId>,
    /// The value read after the statements: the one given to [`Differentiation::of_value`], at its own id.
    pub value: Option<ExpressionId>,
    /// The locals the code reads: those given, then the tangent locals and the temporaries.
    pub locals: Vec<Local>,
    /// How many tangent statements the pass wrote.
    pub tangent_statements: usize,
}

/// What the rounds against one variable have written.
#[derive(Debug, Clone, Default)]
pub(crate) struct Written {
    /// The tangent local of each local that has one.
    pub(crate) tangent_of: BTreeMap<u32, u32>,
    /// The locals whose tangent was written, 0 included.
    pub(crate) known: BTreeSet<u32>,
    /// The statements whose tangent statement stands beside them.
    pub(crate) beside: BTreeMap<StatementId, TangentStatement>,
    /// The part that holds the tangent of each part of a pair that has one (`widening`), as a local and a part of it; `None` for a
    /// tangent that is 0.
    pub(crate) parts: BTreeMap<(u32, u32), Option<(u32, u32)>>,
}

/// The rounds over one body.
struct BlockTangents<'b> {
    /// The builder of the code.
    builder: &'b mut IrBuilder,
    /// The statements, as the last round left them.
    statements: Vec<StatementId>,
    /// The value read after the statements.
    last: Option<ExpressionId>,
    /// The locals of the code.
    locals: Vec<Local>,
    /// The explicit signals the code reads the unknown of.
    signals: Rc<SignalValues>,
    /// What was written against each variable.
    written: Vec<(Variable, Written)>,
    /// The locals that hold a value and its tangents (`widening`).
    pairs: BTreeMap<u32, PairLocal>,
    /// How many tangent statements were written.
    tangent_statements: usize,
}

impl BlockTangents<'_> {
    /// Resolves every `ddx`, one round after the other.
    fn run(mut self) -> Result<TangentCode, NotDifferentiable> {
        let asked = self.need(None);
        if let Some(origin) = asked.in_a_closure {
            return Err(NotDifferentiable { form: Differentiation::DDX_IN_A_CLOSURE, origin, pass: None });
        }
        if let Some(origin) = asked.unbounded {
            return Err(NotDifferentiable { form: Differentiation::UNBOUNDED_ORDER, origin, pass: None });
        }
        if asked.highest > Differentiation::HIGHEST_ORDER
            && let Some(above) = Orders::above(self.builder, &self.signals, &self.statements, self.last, Differentiation::HIGHEST_ORDER)
        {
            return Err(NotDifferentiable { form: Differentiation::ORDER_ABOVE_HIGHEST, origin: above.origin, pass: above.pass });
        }
        let mut next = asked.first;
        // each round resolves one order of one variable
        for _ in 0..asked.highest as usize * asked.variables.len() {
            let Some((variable, _)) = next else { break };
            self.round(variable)?;
            next = self.need(None).first;
        }
        match next {
            Some((_, origin)) => Err(NotDifferentiable { form: Differentiation::DDX_LEFT, origin, pass: None }),
            None => Ok(TangentCode { statements: self.statements, value: self.last, locals: self.locals, tangent_statements: self.tangent_statements }),
        }
    }

    /// What the `ddx` against `variable`, or every `ddx`, read in the code as it stands.
    fn need(&self, variable: Option<Variable>) -> TangentNeed {
        let held = TangentFrame::held_in(self.builder, &self.locals, &self.statements, self.last);
        Demands::of(self.builder, (self.locals.as_slice(), self.signals.as_ref()), (&held, &self.pairs), &self.statements, self.last, variable)
    }

    /// One walk of the code against `variable`.
    fn round(&mut self, variable: Variable) -> Result<(), NotDifferentiable> {
        let need = self.need(Some(variable));
        let written = self.written.iter().position(|(of, _)| *of == variable).map(|at| self.written.swap_remove(at).1).unwrap_or_default();
        let frame = TangentFrame::of_body(self.builder, std::mem::take(&mut self.locals), &self.statements, self.last, need, written, self.pairs.clone());
        let mut differentiation = Differentiation { builder: &mut *self.builder, variable, frame: Some(frame), unwritable: None, signals: Rc::clone(&self.signals), width: ValueType::F64, shared_below: 0 };
        let walked = differentiation.walk_block(&self.statements, self.last);
        differentiation.written(walked)?;
        if let Some(frame) = differentiation.frame.take() {
            frame.retype_reads(differentiation.builder, self.last);
            let TangentFrame { locals, written: statements, tangent_of, written_tangents, pairs, tangent_statements, .. } = frame;
            self.locals = locals;
            self.statements = statements;
            self.pairs.extend(pairs);
            self.written.push((variable, Written { tangent_of, ..written_tangents }));
            self.tangent_statements += tangent_statements;
        }
        Ok(())
    }
}

impl Differentiation<'_> {
    /// The form named when a `ddx` stands in the body of a closure: its value may read a param, whose tangent is that of the
    /// argument of each call. A call of such a closure is written out as statements where it stands.
    pub const DDX_IN_A_CLOSURE: &'static str = "a `ddx` in the body of a closure";

    /// The form named when a `ddx` reads, through what a loop carries, a value made from its own result (§14.2.3, the loop rule).
    pub const UNBOUNDED_ORDER: &'static str = "a `ddx` of its own result in a loop that is not unrolled";

    /// The highest order of a derivative (§14.2.3): the size of the tangents doubles with the order.
    pub const HIGHEST_ORDER: u32 = 8;

    /// The form named when a `ddx` forms a derivative of an order above [`Differentiation::HIGHEST_ORDER`], refused before a tangent is
    /// written. The `ddx` named is the first that does, so the order is always the one after the highest.
    pub const ORDER_ABOVE_HIGHEST: &'static str = "a `ddx` of order 9, where 8 is the highest,";

    /// The form named when a `ddx` is left after the rounds its order asks for: a broken invariant of the pass, never a
    /// source it refuses.
    pub const DDX_LEFT: &'static str = "a `ddx` the tangent pass did not resolve";

    /// The form named when the walk reads the tangent of a local none was written for: a broken invariant of the pass (what
    /// `need` finds holds every local the walk reads), never a silent 0.
    pub const TANGENT_NOT_WRITTEN: &'static str = "a local whose tangent was not written";

    /// The statements of an `analog` block, over the locals `locals`, with every `ddx` resolved: the tangent statements the
    /// `ddx` read stand beside the statements they are the tangent of, and each `ddx` is the tangent of its value. Every
    /// expression given is read by one parent. `signals` says what the potential of an explicit signal the block reads moves as.
    pub fn of_block(builder: &mut IrBuilder, locals: Vec<Local>, statements: &[StatementId], signals: SignalValues) -> Result<TangentCode, NotDifferentiable> {
        BlockTangents { builder, statements: statements.to_vec(), last: None, locals, signals: Rc::new(signals), written: Vec::new(), pairs: BTreeMap::new(), tangent_statements: 0 }.run()
    }

    /// Resolves every `ddx` of `value`, an expression evaluated on its own over the locals `locals`. The tangent statements it
    /// needs run before it: the form at `value` is then the block of them. `signals` is as for [`Differentiation::of_block`].
    pub fn of_value(builder: &mut IrBuilder, locals: Vec<Local>, value: ExpressionId, signals: SignalValues) -> Result<TangentCode, NotDifferentiable> {
        let mut code = BlockTangents { builder: &mut *builder, statements: Vec::new(), last: Some(value), locals, signals: Rc::new(signals), written: Vec::new(), pairs: BTreeMap::new(), tangent_statements: 0 }.run()?;
        let statements = std::mem::take(&mut code.statements);
        if !statements.is_empty()
            && let Some(data) = builder.expression_data(value).cloned()
        {
            let last = builder.expression(data.kind, data.value_type, data.origin);
            builder.replace_expression(value, Expression::Block { statements, value: Some(last) });
        }
        Ok(code)
    }

    /// Walks `statements`, then `last`, the value read after them.
    fn walk_block(&mut self, statements: &[StatementId], last: Option<ExpressionId>) -> Result<(), NotDifferentiable> {
        for statement in statements {
            self.statement_in_place(*statement)?;
        }
        if let Some(last) = last {
            self.flat(last, false)?;
        }
        match self.frame.as_ref().and_then(|frame| frame.waiting.first()).copied() {
            Some((_, tangent)) => Err(NotDifferentiable { form: Self::TANGENT_NOT_WRITTEN, origin: self.origin_of(tangent), pass: None }),
            None => Ok(()),
        }
    }

    /// The origin of a place no expression names.
    pub(crate) fn no_origin() -> IrOrigin {
        IrOrigin { file: "".into(), line: 0, column: 0 }
    }
}
