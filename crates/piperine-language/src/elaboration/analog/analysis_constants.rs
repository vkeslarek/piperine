//! What holds one value during an analysis (§14.4.1): a condition that reads literals, params, the kind of the analysis, its
//! temperature and its session parameters takes the same arm in every solve of it, so an arm it turns off is off for the whole of the
//! analysis and nothing there reads what stands in it (§14 rule 9).

use std::collections::BTreeSet;

use piperine_ir::{Expression, ExpressionId as LoweredExpr, FunctionId, IrBuilder, Statement, ValueEnvironment};

use crate::elaboration::functions::variants::Variants;
use crate::elaboration::value::state::ValueScope;

/// The reader of the values of a body that are constant during an analysis, through the `let`s that bind them.
pub(super) struct AnalysisConstants<'a> {
    /// The builder that holds the code.
    builder: &'a IrBuilder,
    /// The functions the code calls.
    functions: &'a Variants,
    /// The locals of the code and what each was bound to.
    values: &'a ValueScope,
}

/// The code a constant is computed by and that is still to be read.
struct ConstantCode {
    /// The expressions of the block: a local they read is one a `let` binds.
    block: Vec<LoweredExpr>,
    /// The expressions of the functions called: a local they read is one of the function's own.
    called: Vec<LoweredExpr>,
    /// The functions met.
    functions: BTreeSet<FunctionId>,
}

impl ConstantCode {
    /// Adds the body of `function`, once; `false` when it has none yet.
    fn call(&mut self, constants: &AnalysisConstants<'_>, function: FunctionId) -> bool {
        if self.functions.insert(function) {
            let Some(body) = constants.functions.body(constants.builder, function) else { return false };
            self.called.push(body);
        }
        true
    }
}

impl<'a> AnalysisConstants<'a> {
    /// The reader of the code of `builder`, which calls `functions`, whose locals are those of `values`.
    pub(super) fn new(builder: &'a IrBuilder, functions: &'a Variants, values: &'a ValueScope) -> Self {
        AnalysisConstants { builder, functions, values }
    }

    /// What `local` holds, when a `let` binds it and nothing assigns it.
    pub(super) fn initializer(&self, local: u32) -> Option<LoweredExpr> {
        let held = self.values.locals.get(local as usize)?;
        self.values.local_initializers.get(&local).copied().filter(|_| !held.mutable)
    }

    /// The expression whose value `expression` is: itself, or what the local it reads was bound to.
    pub(super) fn bound(&self, mut expression: LoweredExpr) -> LoweredExpr {
        while let Some(Expression::Local(local)) = self.builder.expression_kind(expression) {
            let Some(value) = self.initializer(*local) else { break };
            expression = value;
        }
        expression
    }

    /// Whether `local` holds one value during an analysis.
    pub(super) fn holds_local(&self, local: u32) -> bool {
        self.initializer(local).is_some_and(|value| self.expressions(value).is_some())
    }

    /// `expression` and what each local it reads was bound to, when its value is constant during an analysis; `None` when it reads
    /// anything that may change while the analysis runs.
    pub(super) fn expressions(&self, expression: LoweredExpr) -> Option<Vec<LoweredExpr>> {
        let mut found = vec![expression];
        let mut locals = BTreeSet::new();
        let mut code = ConstantCode { block: vec![expression], called: Vec::new(), functions: BTreeSet::new() };
        while let Some(at) = code.block.pop() {
            let kind = self.constant_form(&mut code, at)?;
            if !kind.statements().is_empty() {
                return None;
            }
            if let Expression::Local(local) = kind
                && locals.insert(*local)
            {
                let value = self.initializer(*local)?;
                found.push(value);
                code.block.push(value);
            }
            code.block.extend(kind.operands());
        }
        while let Some(at) = code.called.pop() {
            let kind = self.constant_form(&mut code, at)?;
            code.called.extend(kind.operands());
            code.called.extend(kind.statements().iter().filter_map(|under| self.builder.statement_kind(*under)).flat_map(Statement::operands));
        }
        Some(found)
    }

    /// The form of `at` when what it reads itself is constant during an analysis, the function it names added to `code`.
    fn constant_form(&self, code: &mut ConstantCode, at: LoweredExpr) -> Option<&'a Expression> {
        let kind = self.builder.expression_kind(at)?;
        let constant = match kind {
            Expression::Environment(read) => matches!(read, ValueEnvironment::Analysis(_) | ValueEnvironment::Temperature | ValueEnvironment::TemperatureGiven),
            Expression::Call { function, .. } | Expression::FunctionRef(function) => code.call(self, *function),
            // the solution, a past of it, and a site of the body
            Expression::Probe { .. } | Expression::Flow { .. } | Expression::Derivative(_) | Expression::Delay(_) | Expression::Convolution(_) | Expression::LastAccepted(_) => false,
            Expression::Limit { .. } | Expression::Stimulus { .. } | Expression::Noise(_) | Expression::Ddx { .. } => false,
            // the discrete state, which a reaction may change
            Expression::Carrier(_) | Expression::CarrierElement { .. } | Expression::Previous(_) | Expression::ParamPrevious(_) | Expression::ElementPrevious { .. } => false,
            Expression::ElementChanged { .. } | Expression::Fired(_) | Expression::Others(_) | Expression::Resolve { .. } => false,
            _ => true,
        };
        constant.then_some(kind)
    }
}
