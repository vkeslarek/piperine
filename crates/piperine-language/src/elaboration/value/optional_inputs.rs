//! An optional input of a core module whose value the checker judged against its position (Appendix B.2.1): the tolerances of
//! `cross` (row 5), the `max` of `delay` (row 15), the two tolerances of `convolve` (row 5). One left out or given `None`
//! keeps the solver's default; `Some(x)` is `x`; a value input of a placed module is what its caller gave, read in the caller's
//! frame. Whatever value the checker let stand is lowered as any expression, a function of params included: no form is
//! refused here, and a value later than the position admits never reaches elaboration.

use piperine_ir::{Expression, ExpressionId as LoweredExpr, ValueType};

use super::ValueLowering;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::constants::ConstTree;
use crate::elaboration::{ConstFault, GivenInput, ProbedTag};
use crate::evaluation::InputTags;
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, PomResolution};

/// How the value of an optional input is lowered once it is unwrapped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::elaboration) enum OptionalInputRead {
    /// As the argument of an event, which binds no local (`cross`).
    EventArgument,
    /// As any expression, in the scope given (the standalone scope of a `delay` or a `convolve` site).
    Expression,
}

/// An optional input of a core module once elaboration has read whether it is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::elaboration) enum OptionalInput {
    /// Left out, or `None` in this instance: the solver's default.
    Left,
    /// `Some(x)` in this instance: `x`, lowered.
    Given(LoweredExpr),
    /// An `Option` whose presence no fold settles before the run: an `if` whose condition, or a `match` whose scrutinee, reads
    /// what the run gives (`temperature()`, a probe).
    Unsettled(BodyExpressionId),
    /// An `Option` whose presence the evaluator does not settle for a reason of its own (a panic, a param the instance does not
    /// bind): the fault, which names it.
    Refused(BodyExpressionId, ConstFault),
}

impl ValueLowering<'_, '_, '_> {
    /// The optional input `arg`, lowered as `read` says: `Some(None)` for one left out or given `None`, `Some(Some(value))` for a
    /// value, `None` after a diagnostic. Whether it is given is a choice of structure (§8.1.2): one no fold settles before the
    /// run is `E0188`, as any value a constant is required for is.
    pub(in crate::elaboration) fn optional_input(&mut self, scope: &mut ElaboratorScope, arg: Option<BodyExpressionId>, read: OptionalInputRead) -> Option<Option<LoweredExpr>> {
        match self.optional_presence(scope, arg, read)? {
            OptionalInput::Left => Some(None),
            OptionalInput::Given(value) => Some(Some(value)),
            OptionalInput::Unsettled(arg) => {
                let span = self.state.design.expression_node(arg).span;
                let message = "whether this optional input is given is not settled before the run; it is decided at elaboration (§8.1.2)".to_string();
                self.report(scope.values.file, crate::msl::Diagnostic::new("E0188", message, span, "not settled before the run"));
                None
            }
            OptionalInput::Refused(_, fault) => {
                self.const_fault(&fault, "whether this optional input is given");
                None
            }
        }
    }

    /// The optional input `arg` read by whether it is given in this instance: a value input of a placed module is what its
    /// caller gave, read in the caller's frame; any other is settled by the evaluator (`evaluation/presence.rs`), its tag over
    /// the params the frame knows, and a given one is lowered as its value; `Unsettled` for one whose tag reads what the run
    /// gives. `None` after a diagnostic.
    pub(in crate::elaboration) fn optional_presence(&mut self, scope: &mut ElaboratorScope, arg: Option<BodyExpressionId>, read: OptionalInputRead) -> Option<OptionalInput> {
        let Some(arg) = arg else { return Some(OptionalInput::Left) };
        // an argument lifted into the input's `Option` (§3.2.3) is the `Some` of what is written: it is given, whatever it
        // holds or forwards
        if self.state.types.lifted(arg).is_some() {
            return Some(OptionalInput::Given(self.given_value(scope, arg, read)?));
        }
        if let Some(input) = self.state.design.input_it_forwards(arg) {
            return match self.structure().input_of(scope, input) {
                Some(None) => Some(OptionalInput::Left),
                Some(Some(given)) => self.structure().in_caller(scope, |this, scope| this.values().optional_presence(scope, Some(given), read)),
                None => Some(OptionalInput::Unsettled(arg)),
            };
        }
        let probed = self.presence_tag(scope, arg);
        match probed.tag {
            Ok(false) => Some(OptionalInput::Left),
            // a payload the probe knows over the instance's params is that constant, whichever arm gave it
            Ok(true) if let Some(Ok(payload @ piperine_ir::TypeConstant::Real(_))) = probed.payload => {
                let origin = self.expression_origin(arg);
                Some(OptionalInput::Given(self.constant_expression(payload, piperine_ir::ValueType::F64, origin)))
            }
            Ok(true) => Some(OptionalInput::Given(self.given_value(scope, arg, read)?)),
            Err(ConstFault::Dynamic { .. }) => Some(OptionalInput::Unsettled(arg)),
            Err(fault) => Some(OptionalInput::Refused(arg, fault)),
        }
    }

    /// Whether the `Option` `arg` is given in this instance, settled by the evaluator over the params of the frame, each value
    /// input it reads standing for its caller's argument; the fault that leaves it unsettled otherwise (`Dynamic` for one
    /// that reads what the run gives), and its payload when the probe knows it.
    fn presence_tag(&mut self, scope: &mut ElaboratorScope, arg: BodyExpressionId) -> ProbedTag {
        let inputs = self.input_tags(scope, arg);
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        crate::evaluation::Presence::over(&mut self.state.constants).settled(arg, &bindings, &inputs)
    }

    /// The tag of each value input read in `arg` whose caller's argument is settled, read in the caller's frame (the argument
    /// map), or why it is not settled; one left out is its omitted value, `None`.
    fn input_tags(&mut self, scope: &mut ElaboratorScope, arg: BodyExpressionId) -> InputTags {
        let mut tags = InputTags::new();
        for input in self.state.design.inputs_read_in(arg) {
            let tag = match self.structure().input_of(scope, input) {
                Some(None) => Some(GivenInput::left_out()),
                Some(Some(given)) => self.structure().in_caller(scope, |this, scope| Some(this.values().presence_tag(scope, given).as_given())),
                None => None,
            };
            tags.extend(tag.map(|tag| (input, tag)));
        }
        // a parameter of a function expanded where it is called (one that returns an `Event`) stands for its argument
        for param in self.function_params_read_in(arg) {
            // out of the map while its argument is read: the argument of a call inside the function itself reads the outer one
            let Some(source) = scope.values.let_sources.remove(&param) else { continue };
            tags.insert(param, self.presence_tag(scope, source).as_given());
            scope.values.let_sources.insert(param, source);
        }
        tags
    }

    /// The parameters of a function read anywhere in `arg`.
    fn function_params_read_in(&self, arg: BodyExpressionId) -> Vec<DeclarationId> {
        let design = self.state.design;
        let mut below = Vec::new();
        crate::pom::BodyWalk::new(design).descendants_depth_first(arg, &mut below);
        below
            .into_iter()
            .filter_map(|at| match &design.expression_node(at).kind {
                BodyExpressionKind::Path(path) => match design.path_node(*path).segments.last()?.resolution {
                    PomResolution::Declaration(named) if matches!(design.declaration_data(named).kind, DeclarationKind::FnParam(_)) => Some(named),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    /// The value of `arg`, an `Option` given in this instance: its payload when the whole value folds, else the payload of the
    /// `Some` of the enum it lowers to; an event argument is read as one. `None` after a diagnostic.
    fn given_value(&mut self, scope: &mut ElaboratorScope, arg: BodyExpressionId, read: OptionalInputRead) -> Option<LoweredExpr> {
        if self.state.types.lifted(arg).is_some() {
            return self.lower_optional_value(scope, arg, read);
        }
        if let Some(Some(Some(value))) = self.folded_option(scope, arg) {
            return Some(value);
        }
        match read {
            OptionalInputRead::EventArgument if self.is_some_call(arg) => {
                let BodyExpressionKind::Call { arguments, .. } = &self.state.design.expression_node(arg).kind else { return None };
                let value = arguments.first()?.value;
                self.digital().event_argument(scope, value)
            }
            _ => {
                let option = self.lower_optional_value(scope, arg, read)?;
                let checked = self.typed(arg)?;
                let ty = self.value_type(&checked)?;
                let (variant, payload) = (self.present_variant()?, self.option_payload(&ty)?);
                let origin = self.expression_origin(arg);
                let message = "an optional input the instance gives is `None`".to_string();
                Some(self.emit(piperine_ir::Expression::Unwrap { expression: option, variant, field: 0, message }, payload, origin))
            }
        }
    }

    /// The payload the optional input `arg` folds to in this instance, for one read at elaboration (the group of a `noise`,
    /// the order of a `delay`): `Some(None)` for one left out or `None`. A value input of a placed module is what its caller
    /// gave, read in the caller's frame; a param it reads is structural (§8.1.2), so it folds over the frame's key params
    /// and, beneath a placement, over the values the placement gives. `what` names the input in a fault. `None` after a
    /// diagnostic.
    pub(in crate::elaboration) fn optional_constant(&mut self, scope: &mut ElaboratorScope, arg: Option<BodyExpressionId>, what: &str) -> Option<Option<ConstTree>> {
        let Some(arg) = arg else { return Some(None) };
        let forwarded = self.state.design.input_it_forwards(arg);
        if let Some(given) = forwarded.and_then(|input| self.structure().input_of(scope, input)) {
            return self.structure().in_caller(scope, |this, scope| this.values().optional_constant(scope, given, what));
        }
        let chain = self.structure().placement_chain(scope.values.frame);
        let keys = scope.values.keys.clone();
        let bindings = match self.structure().fold_bindings(&keys, &chain, arg) {
            Some(bindings) => bindings,
            None => self.scope_bindings(scope),
        };
        match self.state.constants.tree(arg, &bindings) {
            Ok(tree) => match tree.as_optional() {
                Some(payload) => Some(payload.cloned()),
                None => {
                    self.internal_error("an optional input folded to no `Option`");
                    None
                }
            },
            Err(fault) => {
                self.const_fault(&fault, what);
                None
            }
        }
    }

    /// `arg` lowered as `read` says: a value the checker lifted into the `Some` the input's type asks (§3.2.3) as written.
    fn lower_optional_value(&mut self, scope: &mut ElaboratorScope, arg: BodyExpressionId, read: OptionalInputRead) -> Option<LoweredExpr> {
        let outer = scope.values.payload.replace(arg);
        let lowered = match read {
            OptionalInputRead::EventArgument => self.digital().event_argument(scope, arg),
            OptionalInputRead::Expression => self.lower_expression(scope, arg),
        };
        scope.values.payload = outer;
        lowered
    }

    /// The optional input `arg` read by its value when it is an `Option` that folds over the params of the frame: a param, a
    /// `const`, a `let`, an `if` or a function's result that holds `None` or `Some(x)` is read as that, however it is written
    /// (`Some(None)` for `None`, `Some(Some(x))` for `Some(x)`). `None` when `arg` is no `Option` or does not fold (it reads
    /// what the solve gives), which is then lowered as any expression.
    fn folded_option(&mut self, scope: &ElaboratorScope, arg: BodyExpressionId) -> Option<Option<Option<LoweredExpr>>> {
        if !self.typed(arg).is_some_and(|ty| ty.is_optional(self.state.design)) {
            return None;
        }
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        let piperine_ir::TypeConstant::Aggregate(id) = self.composite_constant(arg, &bindings).ok()? else { return None };
        let parts = self.state.builder.aggregate_at(id).parts.clone();
        let origin = self.expression_origin(arg);
        Some(Some(parts.first().map(|payload| self.constant_expression(*payload, piperine_ir::ValueType::F64, origin))))
    }

    /// `arg`, a value given to the `Option` input of an intrinsic whose left out value is 0 (the phase of `ac_stim`): `Some(None)`
    /// for one that is `None` in this instance, its payload for one that is given, and for one the run decides the payload or 0.
    /// `None` after a diagnostic.
    pub(in crate::elaboration) fn payload_or_zero(&mut self, scope: &mut ElaboratorScope, arg: BodyExpressionId) -> Option<Option<LoweredExpr>> {
        match self.optional_presence(scope, Some(arg), OptionalInputRead::Expression)? {
            OptionalInput::Left => Some(None),
            OptionalInput::Given(value) => Some(Some(value)),
            OptionalInput::Unsettled(_) => self.payload_at_run(scope, arg).map(Some),
            OptionalInput::Refused(_, fault) => {
                self.const_fault(&fault, "whether this optional input is given");
                None
            }
        }
    }

    /// The payload of the `Option` `arg`, or 0 when it is `None`, chosen in the run. `None` after a diagnostic.
    fn payload_at_run(&mut self, scope: &mut ElaboratorScope, arg: BodyExpressionId) -> Option<LoweredExpr> {
        let origin = self.expression_origin(arg);
        let option = self.lower_expression(scope, arg)?;
        let (variant, payload) = (self.present_variant()?, self.option_payload(&self.type_of(option))?);
        let mut statements = Vec::new();
        let local = self.hold(scope, &mut statements, "optional", option);
        let whole = self.read(scope, local, &origin);
        let present = self.emit(Expression::IsVariant { expression: whole, variant }, ValueType::Bool, origin.clone());
        let whole = self.read(scope, local, &origin);
        let given = self.emit(Expression::VariantField { expression: whole, variant, field: 0 }, payload.clone(), origin.clone());
        let left_out = self.zero(&payload, origin.clone())?;
        let chosen = self.emit(Expression::If { condition: present, then: given, otherwise: left_out }, payload.clone(), origin.clone());
        Some(self.emit(Expression::Block { statements, value: Some(chosen) }, payload, origin))
    }

    /// `arg`, a value given to the `Option` input of an intrinsic, lowered as the value written: the checker lifted it into the
    /// `Some` the input's type asks (§3.2.3), and the intrinsic reads the payload. An argument the checker did not lift is
    /// lowered as it is.
    pub(in crate::elaboration) fn lower_payload(&mut self, scope: &mut ElaboratorScope, arg: BodyExpressionId) -> Option<LoweredExpr> {
        let outer = scope.values.payload.replace(arg);
        let lowered = self.lower_expression(scope, arg);
        scope.values.payload = outer;
        lowered
    }
}
