//! The inputs of a core module fixed once per analysis (Part IV §14.6.2, §14.14.1, §14.14.2; Appendix B.2.1, rows 15 and 19):
//! the `td` of a `delay` with no `max` and its `max`, the kernel of a `convolve` and its two tolerances. The checker judges each by its content stage
//! (P2.6), so any expression constant during the analysis is lowered here, a function's result and `temperature()` included,
//! and never refused by the form it is written in. What the checker cannot see, a value input of a placed module whose
//! caller gives it a value that varies, is judged here on the lowered form, after the value inputs are substituted: what it
//! reads besides its own locals must be constant during the analysis, else the row's code at the argument.

use std::collections::BTreeSet;

use piperine_ir::{Expression, ExpressionId as LoweredExpr, Statement, ValueEnvironment};

use super::AnalogLowering;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Diagnostic;
use crate::pom::{BodyExpressionId, BodyExpressionKind, LanguageItem, PomResolution};

/// One input of a core module fixed once per analysis, as a message names it.
#[derive(Debug, Clone, Copy)]
pub(super) struct VaryingInput {
    /// The code of its row of T1.
    code: &'static str,
    /// The input and its module, in words (`` the `max` of `delay` ``).
    what: &'static str,
    /// The section of Part IV that fixes it.
    section: &'static str,
    /// What it may be written over.
    writing: &'static str,
}

impl VaryingInput {
    /// The `td` of a `delay` with no `max` (row 15).
    pub(super) const DELAY_TD: VaryingInput = VaryingInput { code: "E0452", what: "the `td` of `delay` with no `max`", section: "§14.6.2", writing: "params and constants" };
    /// The `max` of a `delay` (row 15).
    pub(super) const DELAY_MAX: VaryingInput = VaryingInput { code: "E0452", what: "the `max` of `delay`", section: "§14.6.2", writing: "params and constants" };
    /// The `reltol` of a `convolve` (row 19).
    pub(super) const CONVOLVE_RELTOL: VaryingInput = VaryingInput { code: "E0458", what: "the `reltol` of `convolve`", section: "§14.14.2", writing: "params and constants" };
    /// The `abstol` of a `convolve` (row 19).
    pub(super) const CONVOLVE_ABSTOL: VaryingInput = VaryingInput { code: "E0458", what: "the `abstol` of `convolve`", section: "§14.14.2", writing: "params and constants" };
    /// The `steady` of a `convolve` (row 19).
    pub(super) const CONVOLVE_STEADY: VaryingInput = VaryingInput { code: "E0458", what: "the `steady` of `convolve`", section: "§14.14.1", writing: "params and constants" };
    /// The `second_integral` of a `convolve` (row 19).
    pub(super) const CONVOLVE_SECOND_INTEGRAL: VaryingInput = VaryingInput { code: "E0458", what: "the `second_integral` of `convolve`", section: "§14.14.1", writing: "its own argument, params and constants" };
    /// The `response` of a `convolve` (row 19).
    pub(super) const CONVOLVE_RESPONSE: VaryingInput = VaryingInput { code: "E0458", what: "the `response` of `convolve`", section: "§14.14.1", writing: "its own argument, params and constants" };
}

impl AnalogLowering<'_, '_, '_> {
    /// The optional input `arg` of a core module fixed once per analysis, lowered in the standalone `scope` of its site:
    /// `Some(None)` for one left out or given `None` (the solver's default), `Some(Some(value))` for a value, `None` after a
    /// diagnostic. A value reaching a value input of a placed module is read in the caller's frame.
    pub(super) fn analysis_input(&mut self, scope: &mut ElaboratorScope, arg: Option<BodyExpressionId>, input: VaryingInput) -> Option<Option<LoweredExpr>> {
        let Some(arg) = arg else { return Some(None) };
        let node = self.state.design.expression_node(arg).clone();
        match &node.kind {
            BodyExpressionKind::Parenthesized(inner) => return self.analysis_input(scope, Some(*inner), input),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                Some(resolution) if self.state.design.language_items().names(resolution, LanguageItem::OptionNone) => return Some(None),
                Some(PomResolution::Declaration(decl)) => match self.structure().input_of(scope, decl) {
                    Some(None) => return Some(None),
                    Some(Some(given)) => return self.structure().in_caller(scope, |this, scope| this.analog().analysis_input(scope, Some(given), input)),
                    None => {}
                },
                _ => {}
            },
            BodyExpressionKind::Call { arguments, .. } if self.values().is_some_call(arg) => return self.analysis_input(scope, arguments.first().map(|argument| argument.value), input),
            _ => {}
        }
        let lowered = self.values().lower_expression(scope, arg)?;
        if !self.constant_but_its_own(lowered) {
            self.refuse_varying(scope, arg, input);
            return None;
        }
        Some(Some(lowered))
    }

    /// The code of `input`'s row at `argument`, which reads what varies during an analysis.
    pub(super) fn refuse_varying(&mut self, scope: &ElaboratorScope, argument: BodyExpressionId, input: VaryingInput) {
        let module = self.state.design.declaration_data(self.state.structure.frames[scope.values.frame].module).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let message = format!("{} in module `{module}` reads what is not constant during an analysis ({}): write it over {}", input.what, input.section, input.writing);
        let at = self.state.design.expression_node(argument).span;
        self.report(scope.values.file, Diagnostic::new(input.code, message, at, "reads what varies during an analysis"));
    }

    /// Whether the lowered `expr` is constant during an analysis (§14.4.1) but for the locals it binds itself: a
    /// closure's parameters, the `let`s and loop variables inside it. A local bound outside would be a capture of
    /// the code around the call, which may vary.
    pub(super) fn constant_but_its_own(&self, expr: LoweredExpr) -> bool {
        let (expressions, statements) = self.reached(expr);
        let mut own = BTreeSet::new();
        for e in &expressions {
            match self.state.builder.expression_kind(*e) {
                Some(Expression::Closure { params, .. }) => own.extend(params.iter().copied()),
                Some(Expression::ForRange { local, .. }) => {
                    own.insert(*local);
                }
                _ => {}
            }
        }
        for s in &statements {
            if let Some(Statement::Let { local, .. }) = self.state.builder.statement_kind(*s) {
                own.insert(*local);
            }
        }
        expressions.iter().all(|e| match self.state.builder.expression_kind(*e) {
            Some(Expression::Local(local)) => own.contains(local),
            Some(Expression::Environment(ValueEnvironment::Temperature | ValueEnvironment::TemperatureGiven | ValueEnvironment::Analysis(_))) => true,
            Some(
                Expression::Probe { .. }
                | Expression::Flow { .. }
                | Expression::Environment(_)
                | Expression::Carrier(_)
                | Expression::Previous(_)
                | Expression::Fired(_)
                | Expression::Derivative(_)
                | Expression::Delay(_)
                | Expression::Convolution(_)
                | Expression::LastAccepted(_)
                | Expression::Noise(_)
                | Expression::Stimulus { .. }
                | Expression::Limit { .. },
            ) => false,
            Some(_) => true,
            None => false,
        })
    }
}
