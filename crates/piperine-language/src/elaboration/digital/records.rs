//! Records (part VI §19): `emit("stream", f: e, …)` in a reaction is one
//! `Statement::Emit` naming the body's stream and its fields in source order. A string literal field
//! is text kept on the site, never sent (ABI §4.2); every other field is a value field of the
//! stream, typed by its first site, among them a `str` chosen at run time, which travels as the index of its text
//! (ABI §1.7); a `str` `let` or `str` param of an inlined call chosen at run time is a local holding that index. A `str`
//! known at elaboration (§1.2.9) is a literal, a
//! `const` of that type, a `let` bound to a text or a `str` param of an inlined call; `==` and `!=`
//! between texts are known at elaboration too. A function that reaches `emit` (`log`, `require`)
//! or takes a `str` is no IR function, IR functions being pure values: it is inlined at its call,
//! its `str` params bound to the texts the call gives and its other params to locals of the
//! reaction holding the arguments; one that calls itself is a function that gives its records beside its value
//! (`recorded_calls.rs`). An operand of a text comparison that is no text after inlining is `P0001`.

use super::DigitalLowering;
use piperine_ir::{ReservedField, ReservedStream, EmitField, Expression, ExpressionId as LoweredExpr, IrOrigin, Statement, Stream, StreamField, StatementId as LoweredStmt, TraceSite, ValueType};

use crate::elaboration::analog::optional_nodes::OptionalNode;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::constants::{ConstEval, ConstFault};
use crate::elaboration::value::operand_exits::{ExitArms, HeldOperand};
use crate::evaluation::{EvaluationEnvironment, Evaluator};
use crate::refusal::forms::ValueForm;
use super::emitting_callables::{CapturedNames, InlinedArgument};
use super::state::{BoundField, BoundValue};
use crate::msl::{Diagnostic, Span};
use crate::pom::{BinaryOperator, BlockNode, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, LanguageItem, PomResolution};
use crate::types::stream_names::StreamName;
use crate::types::{Callee, RecordArgument, CheckedType, Substitution};

/// One field of a record site, in the order written (§19): one the site writes, or one a forwarded named variadic was
/// bound to at an inlined call (§3.2.15).
enum SiteField {
    /// `name: value` written at the site.
    Written {
        /// The field's name.
        name: String,
        /// The field's value.
        value: BodyExpressionId,
    },
    /// A field of a forwarded named variadic.
    Bound(BoundField),
    /// A `bool` field a writer of a reserved stream sets to true by being called (`finish` writes `finish`).
    Raised(String),
}

impl SiteField {
    /// The field's name.
    fn name(&self) -> &str {
        match self {
            SiteField::Written { name, .. } => name,
            SiteField::Bound(field) => &field.name,
            SiteField::Raised(name) => name,
        }
    }
}

/// Why a `str` expression has no text after inlining.
enum MissingText {
    /// It is no form that stands for a text: `P0001` where one is required.
    NoText,
    /// It names a file that has no text, whose `E0612` or `E0613` is already reported.
    Reported,
    /// Its evaluation failed (§1.2.9): reported where a text is required, the reader's own refusal elsewhere.
    Faulted(ConstFault),
}

/// A call whose function is inlined where it stands (`DigitalLowering::is_inlined`).
pub(in crate::elaboration) struct InlinedCall<'c> {
    /// The call.
    pub(in crate::elaboration) call: BodyExpressionId,
    /// Its arguments, one slot per parameter (`ValueLowering::call_slots`): expressions of the caller, read under its substitution.
    pub(in crate::elaboration) slots: &'c [Option<BodyExpressionId>],
    /// The function.
    pub(in crate::elaboration) function: DeclarationId,
    /// The generic arguments its body is lowered under; `None` for a function that has none of its own.
    pub(in crate::elaboration) under: Option<Substitution>,
}

impl DigitalLowering<'_, '_, '_> {
    /// When `expr`, a statement of a block, is a call of `emit` or a call of a function that emits: its
    /// statements appended to `out`, and `Some(false)` after a diagnostic. `None` for any other
    /// expression.
    pub(in crate::elaboration) fn lower_record_statement(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, expr: BodyExpressionId) -> Option<bool> {
        let expr = self.state.design.inside_parentheses(expr);
        let node = self.state.design.expression_node(expr).clone();
        let writer = self.reserved_writer(expr);
        match &node.kind {
            // a call of `emit` is one site of the body's stream (§19)
            BodyExpressionKind::Call { .. } if self.calls_emit(expr) => Some(self.in_written_order(scope, out, expr, |this, scope, out| this.lower_emit_call(scope, out, expr))),
            // a call of `finish` or `check` is one site of the reserved stream it writes (§19 rule 4)
            BodyExpressionKind::Call { .. } if writer.is_some() => writer.map(|(item, function)| self.in_written_order(scope, out, expr, |this, scope, out| this.lower_reserved_call(scope, out, expr, item, function))),
            // a call of a function that declares a named variadic is inlined for its record type (§3.2.14); one with a value
            // is lowered where its value is read, a tail included
            BodyExpressionKind::Call { .. } if self.state.types.record_arguments(expr).is_some() => matches!(self.typed(expr), Some(CheckedType::Unit)).then(|| self.in_written_order(scope, out, expr, |this, scope, out| this.inline_variadic(scope, out, expr))),
            BodyExpressionKind::Call { .. } => {
                let function = self.plainly_called(expr)?;
                let slots = self.values().call_slots(expr);
                if !self.inlines_call(scope, function, None, &slots) {
                    return None;
                }
                Some(self.in_written_order(scope, out, expr, |this, scope, out| this.inline_emitting(scope, out, &InlinedCall { call: expr, slots: &slots, function, under: None })))
            }
            _ => None,
        }
    }

    /// Runs `lower`, the statements of the call `call`, after its arguments where they are not written in the order of the
    /// parameters they bind (§3.2.17, `argument_order.rs`). `false` after a diagnostic.
    fn in_written_order(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, call: BodyExpressionId, lower: impl FnOnce(&mut Self, &mut ElaboratorScope, &mut Vec<LoweredStmt>) -> bool) -> bool {
        if !self.values().reorders_arguments(scope, call) {
            return lower(self, scope, out);
        }
        let held = scope.values.held.clone();
        let mut arms = ExitArms::opened_in(scope);
        let lowered = self.values().hold_written_arguments(scope, out, &mut arms, call).is_some() && lower(self, scope, out);
        scope.values.held = held;
        lowered
    }

    /// The function `call` names when it runs with no generic argument; any other is lowered as a value is, which finds its instance.
    fn plainly_called(&mut self, call: BodyExpressionId) -> Option<DeclarationId> {
        let Some(Callee::Function(function)) = self.state.types.callee(call) else { return None };
        self.functions().called_instance(call).filter(|(called, under)| *called == function && under.is_empty()).map(|(called, _)| called)
    }

    /// Whether a call of `function`, its generic arguments those of the substitution in force, is inlined where it stands: it reaches
    /// `emit` (§19 rule 10), takes a `str`, a text that exists at elaboration only (§1.2.9), or a range or an iterator, read as the
    /// chain the call writes (`value/sequence_values.rs`), or reads a session parameter, which the IR keeps in the body that reads it
    /// and never in a function (`multiplicity()`, §8.5.2), or reaches `ddx`, `ac_stim` or `bound_step`, which belong to the body that
    /// calls it (§14.2.1).
    fn is_inlined(&mut self, function: DeclarationId) -> bool {
        // an `extern` function has no body to inline; its call is the call of a generic `extern` function, refused by name
        if matches!(&self.state.design.declaration_data(function).kind, DeclarationKind::Fn(f) if f.abi.is_some()) {
            return false;
        }
        let takes_source = self.state.design.declaration_data(function).children.iter().any(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::FnParam(_)) && matches!(self.typed_local(*c), Some(CheckedType::Str | CheckedType::Range { .. } | CheckedType::Iterator { .. })));
        if takes_source || self.takes_handle(function) || self.passes_numbered_functions(function) || self.state.design.named_variadic(function).is_some() {
            return true;
        }
        let reach = self.functions().call_reach(function);
        reach.emits || reach.reads_session || reach.intrinsics.any()
    }

    /// Whether the call of `function` with the arguments `slots`, its generic arguments `under`, is inlined where it stands: the function
    /// is, it is given a function value that emits and has no value of its own (`emitting_callables.rs`) or one that reaches an analog
    /// intrinsic (`analog/intrinsic_reach.rs`), or it is a recursion that makes structure, which an `analog` block unrolls (§3 rule 12).
    pub(in crate::elaboration) fn inlines_call(&mut self, scope: &ElaboratorScope, function: DeclarationId, under: Option<&Substitution>, slots: &[Option<BodyExpressionId>]) -> bool {
        let in_analog_block = scope.analog.in_analog_block;
        let inlined = self.under_instance(under, |digital| {
            let reach = digital.functions().call_reach(function);
            digital.is_inlined(function) || (in_analog_block && reach.recursive && reach.makes_structure)
        });
        inlined || self.passes_emission(scope, slots) || self.passes_intrinsic(scope, function, under, slots)
    }

    /// Whether `function`, called with the arguments `slots`, runs a function or a closure among them that reaches an analog intrinsic.
    /// A recursion is called when the argument has a value.
    fn passes_intrinsic(&mut self, scope: &ElaboratorScope, function: DeclarationId, under: Option<&Substitution>, slots: &[Option<BodyExpressionId>]) -> bool {
        if matches!(&self.state.design.declaration_data(function).kind, DeclarationKind::Fn(declared) if declared.body.is_none()) {
            return false;
        }
        self.passes_site(scope, slots) || (slots.iter().flatten().any(|argument| self.analog().intrinsic_callable(scope, *argument).is_some()) && !self.under_instance(under, |digital| digital.functions().call_reach(function)).recursive)
    }

    /// Whether one of the arguments `slots` is a function or a closure that holds an `ac_stim` or a `bound_step`, which has no value.
    fn passes_site(&mut self, scope: &ElaboratorScope, slots: &[Option<BodyExpressionId>]) -> bool {
        slots.iter().flatten().any(|argument| self.analog().holds_site_callable(scope, *argument))
    }

    /// Whether `call` calls the `std` function `emit` (§19).
    fn calls_emit(&self, call: BodyExpressionId) -> bool {
        matches!(self.state.types.callee(call), Some(Callee::Function(function)) if self.state.design.language_items().item(function) == Some(LanguageItem::Emit))
    }

    /// The language item `call` calls when it writes a reserved stream, `finish` or `check`, and the function it is.
    fn reserved_writer(&self, call: BodyExpressionId) -> Option<(LanguageItem, DeclarationId)> {
        match self.state.types.callee(call) {
            Some(Callee::Function(function)) => self.state.design.language_items().item(function).filter(|item| item.reserved_stream().is_some()).map(|item| (item, function)),
            _ => None,
        }
    }

    /// `finish(failed, msg)` and `check(kind, name, pass, margin)`: one site of the stream the item writes, with the
    /// arguments given in the order of the parameters; a parameter left out writes no field (§19 rule 4). `finish`
    /// also writes `finish: true`, the field a host reads to end the run.
    fn lower_reserved_call(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, call: BodyExpressionId, item: LanguageItem, function: DeclarationId) -> bool {
        let Some(stream) = item.reserved_stream() else { return false };
        let names: Vec<String> = self
            .state
            .design
            .declaration_data(function)
            .children
            .iter()
            .filter(|child| matches!(self.state.design.declaration_data(**child).kind, DeclarationKind::FnParam(_)))
            .filter_map(|child| self.state.design.declaration_data(*child).name.as_ref().map(|name| name.text.clone()))
            .collect();
        let slots = self.state.types.binding(call).map(<[_]>::to_vec).unwrap_or_default();
        let mut fields = Vec::new();
        if item == LanguageItem::Finish {
            fields.push(SiteField::Raised(ReservedField::Finish.name().to_string()));
        }
        for (name, slot) in names.into_iter().zip(slots) {
            if let Some(value) = slot {
                fields.push(SiteField::Written { name, value });
            }
        }
        self.lower_site(scope, out, call, stream.name().to_string(), fields)
    }

    /// `emit(stream, fields)` (§19): one site of the body's stream whose name is the text of `stream`, known at
    /// elaboration (`E0602` otherwise), with the fields the call writes and the ones it forwards, in the order written.
    fn lower_emit_call(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, call: BodyExpressionId) -> bool {
        let span = self.state.design.expression_node(call).span;
        let stream = self.state.types.binding(call).and_then(|slots| slots.first().copied().flatten());
        let Some(name) = stream.and_then(|stream| self.text_of(scope, stream)) else {
            let message = "the stream of an `emit` is not a text known at elaboration (§19)".to_string();
            self.report(scope.values.file, Diagnostic::new("E0602", message, span, "a stream named by no text"));
            return false;
        };
        let spelled = StreamName::new(&name);
        if !spelled.is_well_formed() {
            self.report(scope.values.file, Diagnostic::new("E0607", spelled.refusal(), span, "not identifiers joined by `.`"));
            return false;
        }
        if ReservedStream::named(&name).is_some() {
            let message = format!("`emit` writes the stream `{name}`, which only `finish` and `check` write (§19 rule 4)");
            self.report(scope.values.file, Diagnostic::new("E0603", message, span, "a reserved stream written by `emit`"));
            return false;
        }
        let mut fields = Vec::new();
        for argument in self.state.types.record_arguments(call).map(<[_]>::to_vec).unwrap_or_default() {
            match argument {
                RecordArgument::Field { name, value } => fields.push(SiteField::Written { name, value }),
                RecordArgument::Forward { variadic } => match scope.digital.records.get(&variadic) {
                    Some(given) => fields.extend(given.iter().cloned().map(SiteField::Bound)),
                    None => {
                        self.unbound_forward(scope, span);
                        return false;
                    }
                },
            }
        }
        let names: Vec<String> = fields.iter().map(|field| field.name().to_string()).collect();
        self.distinct_fields(scope, span, &names) && self.lower_site(scope, out, call, name, fields)
    }

    /// `P0004` at `span`: a forwarded named variadic is bound to no fields, which no checked model reaches.
    fn unbound_forward(&mut self, scope: &ElaboratorScope, span: Span) {
        let message = "internal error: a forwarded named variadic is bound to no fields".to_string();
        self.report(scope.values.file, Diagnostic::new("P0004", message, span, "this is a bug in the elaborator, not in the model"));
    }

    /// `E0604` for each name of `names` written twice once the forwarded fields are in (§3.2.15): whether every name
    /// is distinct.
    fn distinct_fields(&mut self, scope: &ElaboratorScope, span: Span, names: &[String]) -> bool {
        let mut seen = std::collections::BTreeSet::new();
        let mut distinct = true;
        for name in names {
            if !seen.insert(name) {
                let message = format!("the field `{name}` is written twice in one call once the forwarded fields are in (§3.2.15)");
                self.report(scope.values.file, Diagnostic::new("E0604", message, span, "a field name that is not free"));
                distinct = false;
            }
        }
        distinct
    }

    /// One site of the stream `name` of the instance whose code holds `expr`, with `fields` in order. The code of an operator stands in the
    /// body of its placer, and its stream is named by its place there (`l.trip`), so that a record carries the path of the operator
    /// (§19 rule 2; `Body::stream_instance`).
    fn lower_site(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, expr: BodyExpressionId, name: String, fields: Vec<SiteField>) -> bool {
        if scope.digital.record_log.is_none() && !self.admits_stream(scope, expr, &name) {
            return false;
        }
        let frame = scope.values.frame;
        // the design types a field of a stream by the name the code writes, whatever instance writes it (§19 rule 12)
        let written = name.clone();
        let name = if self.structure().is_operator(frame) { format!("{}{name}", self.state.structure.frames[frame].prefix) } else { name };
        let index = match self.state.digital.structure.streams.iter().position(|s| s.name == name) {
            Some(at) => at,
            None => {
                self.state.digital.structure.streams.push(Stream { name: name.clone(), fields: Vec::new() });
                self.state.digital.structure.streams.len() - 1
            }
        };
        let lowered: Vec<Option<EmitField>> = fields.into_iter().map(|field| self.lower_site_field(scope, index, expr, field)).collect();
        let ok = lowered.iter().all(Option::is_some);
        let lowered: Vec<EmitField> = lowered.into_iter().flatten().collect();
        let ok = ok && self.fields_agree(scope, &written, expr, &lowered, index);
        if ok && let Some(log) = scope.digital.record_log {
            // in a recursion the record goes to the log its calls carry, and the call where the recursion stands writes it
            return self.log_record(scope, out, expr, (index, lowered), log);
        } else if ok && scope.analog.in_analog_code {
            // `emit` in the `analog` block is a trace (§19 rule 4): one `TRACE` watch per site,
            // written where the statement executes (`traces.rs`)
            let site = self.state.digital.structure.traces.len() as u32;
            self.elaboration.state.digital.structure.traces.push(TraceSite { stream: index as u32, origin: self.expression_origin(expr) });
            out.push(self.statement(Statement::Trace { site, fields: lowered }));
        } else if ok {
            out.push(self.statement(Statement::Emit { stream: index as u32, fields: lowered }));
        }
        ok
    }

    /// Whether each of the `fields` of the site `expr` of the stream written `stream` (the body's stream at `index`) has the
    /// type the design gave that field (`E0605`, §19 rule 12).
    fn fields_agree(&mut self, scope: &ElaboratorScope, stream: &str, expr: BodyExpressionId, fields: &[EmitField], index: usize) -> bool {
        let at = (scope.values.file, self.state.design.expression_node(expr).span);
        let typed: Vec<(String, ValueType)> = fields
            .iter()
            .filter_map(|field| match field {
                EmitField::Text { name, .. } => Some((name.clone(), ValueType::Text)),
                EmitField::Value { field, value } => {
                    let name = self.state.digital.structure.streams[index].fields.get(*field as usize)?.name.clone();
                    Some((name, self.type_of(*value)))
                }
            })
            .collect();
        typed.into_iter().fold(true, |agree, (name, value_type)| self.one_type_per_field((stream.to_string(), name), value_type, at) && agree)
    }

    /// Whether the code of `scope` may write the stream `name` at `expr`: `analog` writes no reserved one, however the function that
    /// writes it is called (§19 rules 4 and 14). `false` after `E0603`.
    pub(super) fn admits_stream(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId, name: &str) -> bool {
        if !scope.analog.in_analog_code || ReservedStream::named(name).is_none() {
            return true;
        }
        let node = self.state.design.expression_node(expr);
        let (file, span) = (self.state.design.declaration_data(node.owner).file, node.span);
        let message = format!("a site reached from `analog` writes the stream `{name}`: only a reaction decides what the host reads there (§19 rules 4 and 14)");
        self.report(file, Diagnostic::new("E0603", message, span, "`analog` writes a reserved stream"));
        false
    }

    /// One field of the site `expr` of the stream at `index`: a text kept on the site, or a value field of the stream.
    /// `None` after a diagnostic.
    fn lower_site_field(&mut self, scope: &mut ElaboratorScope, index: usize, expr: BodyExpressionId, field: SiteField) -> Option<EmitField> {
        let (field_name, value) = match field {
            SiteField::Written { name, value } => (name, value),
            SiteField::Raised(name) => {
                let origin = self.expression_origin(expr);
                let raised = self.emit(Expression::Bool(true), ValueType::Bool, origin);
                return Some(self.value_field(index, name, raised));
            }
            SiteField::Bound(BoundField { name, value: BoundValue::Text(text) }) => return Some(EmitField::Text { name, text }),
            SiteField::Bound(BoundField { name, value: BoundValue::Local(local) }) => {
                let ty = scope.values.locals[local as usize].value_type.clone();
                let origin = self.expression_origin(expr);
                let read = self.emit(Expression::Local(local), ty, origin);
                return Some(self.value_field(index, name, read));
            }
        };
        if matches!(self.typed(value), Some(CheckedType::Str)) {
            // a text known here stays on the site; one chosen at run time is a value field holding its leaf (§22.9.1 rule 3)
            match self.text_reading(scope, value) {
                Ok(text) => return Some(EmitField::Text { name: field_name, text }),
                Err(missing) => self.run_time_text(missing)?,
            }
        }
        // a value given to an `Option` parameter of `finish` or `check` writes the value: a field left out is the `None`
        let value = self.values().lower_payload(scope, value)?;
        Some(self.value_field(index, field_name, value))
    }

    /// The value field `name` of the stream at `index`, written `value`: the stream's field of that name, added with the
    /// value's type at its first site (§19 rule 12).
    fn value_field(&mut self, index: usize, name: String, value: LoweredExpr) -> EmitField {
        let ty = self.type_of(value);
        let fields_of = &mut self.state.digital.structure.streams[index].fields;
        let at = match fields_of.iter().position(|field| field.name == name) {
            Some(at) => at,
            None => {
                fields_of.push(StreamField { name, value_type: ty });
                fields_of.len() - 1
            }
        };
        EmitField::Value { field: at as u32, value }
    }

    /// Whether the `str` expression `expr` is a text fixed here, or one that names a file that could not be read, which
    /// is reported where the text is asked for; else it is chosen at run time.
    pub(in crate::elaboration) fn is_text_known(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> bool {
        !matches!(self.text_reading(scope, expr), Err(MissingText::NoText))
    }

    /// The text a `str` expression stands for after inlining: a string literal, a `const` of type `str` (its literal, or the
    /// file its `include_str` reads, once, §20 rule 3), a call of `include_str` wherever it stands (§20 rule 1), a module-body
    /// `let`, a `let` bound to a text, a `str` param of an inlined function bound to one, or any other `str` expression the
    /// evaluator gives a value (§1.2.9: a call of a function that returns one, an `if` that chooses one).
    pub(in crate::elaboration) fn text_of(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<String> {
        self.text_reading(scope, expr).ok()
    }

    /// The text of `expr` as [`Self::text_of`] reads it, where a `str` must have one: `P0001` for an expression that has none,
    /// the fault of an evaluation that failed, nothing more for a file whose fault is already reported (`E0612`, `E0613`). `None`
    /// after a diagnostic.
    pub(in crate::elaboration) fn required_text(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<String> {
        match self.text_reading(scope, expr) {
            Ok(text) => Some(text),
            Err(MissingText::Reported) => None,
            Err(MissingText::Faulted(fault)) => {
                self.const_fault(&fault, "a `str`");
                None
            }
            // every caller asks only for a text `is_text_known` found: one chosen at run time is lowered as a value
            Err(MissingText::NoText) => {
                let span = self.state.design.expression_node(expr).span;
                self.internal_error(&format!("the `str` at {span:?}, with no text here, was asked for its text"));
                None
            }
        }
    }

    /// Whether a `str` with no text here is one the run chooses, which is lowered as the value that selects its text
    /// (§22.9.1 rule 3): `Some` when it is, `None` after the diagnostic of any other reason.
    fn run_time_text(&mut self, missing: MissingText) -> Option<()> {
        match missing {
            MissingText::NoText => Some(()),
            MissingText::Reported => None,
            MissingText::Faulted(fault) => {
                self.const_fault(&fault, "a `str`");
                None
            }
        }
    }

    /// The text of `expr` (see [`Self::text_of`]), or why it has none.
    fn text_reading(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Result<String, MissingText> {
        let design = self.state.design;
        let peeled = self.named_place(scope, expr);
        // an operand that ran already is the text it gave (`value/operand_exits.rs`)
        match scope.values.held.get(&peeled) {
            Some(HeldOperand::Text(text)) => return Ok(text.clone()),
            Some(HeldOperand::Value(_)) => return Err(MissingText::NoText),
            _ => {}
        }
        if let Some(argument) = design.include_str_argument(peeled) {
            return self.included_text(scope, peeled, argument);
        }
        match &design.expression_node(peeled).kind {
            BodyExpressionKind::Literal(lit) => lit.str_value().ok_or(MissingText::NoText),
            BodyExpressionKind::Path(path) => match design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(decl)) => match &design.declaration_data(decl).kind {
                    DeclarationKind::Const(constant) => match constant.value {
                        Some(value) => self.constant_text(decl, value),
                        None => Err(MissingText::NoText),
                    },
                    // a `str` param of a module: the text its placement bound (`templates.rs`)
                    DeclarationKind::Param(_) if let Some(text) = self.structure().bound_param_text(scope, decl) => Ok(text),
                    _ => match (scope.digital.texts.get(&decl), ConstEval::body_let_value(design, decl)) {
                        (Some(text), _) => Ok(text.clone()),
                        (None, Some(value)) => self.text_reading(scope, value),
                        (None, None) => Err(MissingText::NoText),
                    },
                },
                _ => Err(MissingText::NoText),
            },
            _ => self.evaluated_text(scope, peeled),
        }
    }

    /// The text of the `const` `decl` of type `str` whose initializer is `value`, evaluated once (§1.2.9). The file of an
    /// `include_str` is read once, its fault reported by `read_included_files`; any other fault is the caller's to report.
    fn constant_text(&mut self, decl: DeclarationId, value: BodyExpressionId) -> Result<String, MissingText> {
        match Evaluator::over(&mut self.elaboration.state.constants).constant_text(decl) {
            Ok(text) => Ok(text.to_string()),
            Err(_) if self.state.design.include_str_argument(value).is_some() => Err(MissingText::Reported),
            Err(fault) => Err(MissingText::Faulted(fault)),
        }
    }

    /// The text of `expr`, a form with no text of its own (a call of a function that returns a `str`, an `if` that chooses
    /// one): the value the evaluator gives it over the params of the scope's frame (§1.2.9), or its fault. A text that waits for a
    /// run-time value (`if ok { "up" } else { "down" }` over a runtime `ok`) has no value here: it is the reader's own refusal.
    fn evaluated_text(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Result<String, MissingText> {
        let environment = EvaluationEnvironment::with_bindings(self.scope_bindings(scope)).substituted(self.state.constants.substitution().clone());
        match Evaluator::over(&mut self.elaboration.state.constants).known_text(expr, &environment) {
            Ok(text) => Ok(text.to_string()),
            Err(ConstFault::Dynamic { .. } | ConstFault::UnboundParam { .. }) => Err(MissingText::NoText),
            Err(fault) => Err(MissingText::Faulted(fault)),
        }
    }

    /// The text of the file the call `call` of `include_str` names, its path `argument` read as a text where the call stands
    /// (§20 rule 1): read the first time it is named. A file with no text is `E0612` or `E0613` at the call.
    fn included_text(&mut self, scope: &ElaboratorScope, call: BodyExpressionId, argument: BodyExpressionId) -> Result<String, MissingText> {
        let path = self.text_reading(scope, argument)?;
        match Evaluator::over(&mut self.elaboration.state.constants).included_text(call, &path) {
            Ok(text) => Ok(text.to_string()),
            Err(fault) => {
                self.const_fault(&fault, "an `include_str`");
                Err(MissingText::Reported)
            }
        }
    }

    /// `let name = text;` of type `str`: the name stands for the text, and no local holds it. `false`
    /// after a diagnostic.
    pub(in crate::elaboration) fn lower_text_let(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, init: BodyExpressionId) -> bool {
        match self.required_text(scope, init) {
            Some(text) => {
                scope.digital.texts.insert(binding, text);
                true
            }
            None => false,
        }
    }

    /// `a == b`, `a != b`, `a < b`, `a <= b`, `a > b` and `a >= b` of two `str`: known at elaboration, the `bool` of how the texts
    /// compare, by code point. `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_text_comparison(&mut self, scope: &ElaboratorScope, op: BinaryOperator, lhs: BodyExpressionId, rhs: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let left = self.required_text(scope, lhs)?;
        let right = self.required_text(scope, rhs)?;
        // by code point: the byte order of UTF-8 is the order of the code points
        let order = left.cmp(&right);
        let holds = match op {
            BinaryOperator::Eq => order.is_eq(),
            BinaryOperator::Ne => order.is_ne(),
            BinaryOperator::LessThan => order.is_lt(),
            BinaryOperator::LessEqual => order.is_le(),
            BinaryOperator::GreaterThan => order.is_gt(),
            _ => order.is_ge(),
        };
        Some(self.emit(Expression::Bool(holds), ValueType::Bool, origin))
    }

    /// The call `inlined` of a function that reaches `emit`, inlined where it stands as statements of
    /// `out`; its value, if any, ends them as an expression statement. `false` after a diagnostic.
    fn inline_emitting(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, inlined: &InlinedCall<'_>) -> bool {
        let Some((stmts, value)) = self.inline_emitting_parts(scope, inlined) else { return false };
        out.extend(stmts);
        if let Some(value) = value {
            out.push(self.statement(Statement::Expression(value)));
        }
        true
    }

    /// The call `inlined` of a function that reaches `emit`, in a value position (`q <- noisy()`,
    /// `u && noisy()`): inlined as a block whose statements are the call's, so the `emit` runs
    /// in the reaction where the call stands (§19 rule 10), and whose value is the function's. `None` after a diagnostic.
    pub(in crate::elaboration) fn inline_emitting_value(&mut self, scope: &mut ElaboratorScope, inlined: &InlinedCall<'_>, origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(under) = &inlined.under {
            self.functions().admit_arguments(inlined.function, under)?;
        }
        // `f(a, b?)` of a node left out: the function around the call leaves before it
        let written: Vec<BodyExpressionId> = inlined.slots.iter().copied().flatten().collect();
        if let Some(exit) = self.values().exit_of_a_node(scope, &written) {
            let (exit, result) = (exit?, self.typed(inlined.call).and_then(|result| self.computed_value_type(&result)).unwrap_or(ValueType::Unit));
            return Some(self.values().fit_to(exit, &result));
        }
        if let Some(expanded) = self.expand_recursion(scope, inlined) {
            return expanded;
        }
        let (stmts, value) = self.inline_emitting_parts(scope, inlined)?;
        Some(self.inlined_block(stmts, value, origin))
    }

    /// The call `inlined` of a function that is or reaches a recursion with a part only the body that calls it can hold, a function value
    /// that emits or holds a site given to it among them: expanded level by level in an `analog` block, its arguments folded so it ends (§3 rule 12,
    /// `unroll.rs`); elsewhere it is `E0126`. `None` for any other call; `Some(None)` after a diagnostic.
    fn expand_recursion(&mut self, scope: &mut ElaboratorScope, inlined: &InlinedCall<'_>) -> Option<Option<LoweredExpr>> {
        let function = inlined.function;
        let (recursive, needs_caller) = self.under_instance(inlined.under.as_ref(), |digital| (digital.functions().call_reach(function).recursive, digital.needs_calling_body(function)));
        if !recursive || !(needs_caller || self.passes_emission(scope, inlined.slots) || self.passes_site(scope, inlined.slots)) {
            return None;
        }
        if !scope.analog.in_analog_block {
            let span = self.state.design.expression_node(inlined.call).span;
            self.analog().unfoldable_recursion(scope, function, span, "one that needs the body that calls it is unrolled in the statements of an `analog` block only");
            return Some(None);
        }
        let origin = self.expression_origin(inlined.call);
        Some(self.analog().lower_expanded_call(scope, inlined, origin))
    }

    /// The statements and the value of the body of the function of `inlined`, for its call:
    /// each `str` param bound to its text, each range or iterator param to the chain given it, each other param to a local holding its
    /// argument, all under the caller's substitution, then the body's statements under the instance's. A function that reaches itself is a function of its own that gives
    /// what it emits beside its value (`recorded_calls.rs`), unless it is expanded (`expand_recursion`). `None` after a diagnostic.
    fn inline_emitting_parts(&mut self, scope: &mut ElaboratorScope, inlined: &InlinedCall<'_>) -> Option<(Vec<LoweredStmt>, Option<LoweredExpr>)> {
        let InlinedCall { call, function, under, .. } = inlined;
        let (call, function) = (*call, *function);
        if let Some(expanded) = self.expand_recursion(scope, inlined) {
            return expanded.map(|value| (Vec::new(), Some(value)));
        }
        if self.under_instance(under.as_ref(), |digital| digital.functions().is_on_a_cycle(function)) {
            return self.lower_recorded_call(scope, inlined);
        }
        // the parameters stand for their arguments in the code of this body alone
        let caller = CapturedNames::of(scope, Substitution::new());
        let (mut out, body) = self.bind_inlined_arguments(scope, inlined)?;
        let origin = self.expression_origin(call);
        let lowered = self.under_instance(under.as_ref(), |this| this.lower_callee(scope, call, function, &body, origin));
        caller.restore(scope);
        let (stmts, value) = lowered?;
        out.extend(stmts);
        Some((out, value))
    }

    /// The statements of `body`, the body of `function` inlined for the call `call`, lowered in the file the function
    /// is written in; a diagnostic of another file than the call's is labelled with the call. `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_callee(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, function: DeclarationId, body: &BlockNode, origin: IrOrigin) -> Option<(Vec<LoweredStmt>, Option<LoweredExpr>)> {
        let file = self.state.design.declaration_data(function).file;
        let span = self.state.design.expression_node(call).span;
        let caller = scope.values.enter_callee(file, span);
        let (before, site) = (self.state.diagnostics.len(), scope.values.called_from);
        let lowered = self.values().lower_inlined_body_value(scope, body, function, origin);
        scope.values.leave_callee(caller);
        self.label_call(before, file, site);
        lowered
    }

    /// The `let`s that bind the params of the function of `inlined` for its call ([`InlinedArgument`]), and the body to inline after
    /// them. Each param takes the argument of its slot, the checker's binding (§3.2), so a named argument
    /// binds the param it names and one left out takes `Omittable::omitted()` (§3.2.2) where it stands.
    /// `None` after a diagnostic.
    fn bind_inlined_arguments(&mut self, scope: &mut ElaboratorScope, inlined: &InlinedCall<'_>) -> Option<(Vec<LoweredStmt>, BlockNode)> {
        let (name, body) = self.inlined_body(scope, inlined.function)?;
        let mut out = Vec::new();
        // every argument is read where the call stands, before any parameter is bound: a recursion passes its own
        let bindings = self.scope_bindings(scope);
        let arguments = self.inlined_arguments(scope, &mut out, inlined, &name)?;
        for (argument, slot) in arguments.into_iter().zip(inlined.slots) {
            let parameter = argument.parameter();
            let chooses = matches!(argument, InlinedArgument::Value { .. }) && self.state.types.is_structural_argument(parameter) && !self.state.types.is_assigned(parameter);
            let constant = slot.filter(|_| chooses).and_then(|slot| self.state.constants.value(slot, &bindings).ok());
            argument.bind(scope);
            // the index of a node the parameter gives is the constant of its argument
            if let Some(constant) = constant {
                scope.values.unrolled.bind(parameter, constant);
            }
        }
        Some((out, body))
    }

    /// The name and the body of `function`, for a call inlined where it stands; `None` after `P0001`, for an `extern` function, whose
    /// call is refused by name, never dropped.
    pub(in crate::elaboration) fn inlined_body(&mut self, scope: &ElaboratorScope, function: DeclarationId) -> Option<(String, BlockNode)> {
        let design = self.state.design;
        let data = design.declaration_data(function);
        let DeclarationKind::Fn(declared) = &data.kind else { return None };
        let Some(body) = &declared.body else {
            self.refuse(scope.values.file, data.span, ValueForm::CallOfFunctionWithNoBodyExtern);
            return None;
        };
        Some((data.name.as_ref().map_or_else(String::new, |name| name.text.clone()), body.clone()))
    }

    /// Each parameter of the function of `inlined`, named `name`, with the argument the call gives it, all evaluated where the call
    /// stands: the `let`s of the locals that hold them are appended to `out`. A parameter left out is `Omittable::omitted()` of its
    /// type (§3.2.2). `None` after a diagnostic.
    pub(in crate::elaboration) fn inlined_arguments(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, inlined: &InlinedCall<'_>, name: &str) -> Option<Vec<InlinedArgument>> {
        let children = self.state.design.declaration_data(inlined.function).children.clone();
        let parameters = children.into_iter().filter(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::FnParam(_))).collect::<Vec<_>>();
        let mut given = Vec::with_capacity(parameters.len());
        for (index, (parameter, slot)) in parameters.iter().zip(inlined.slots.iter().copied()).enumerate() {
            // the parameter has the type of the instance, its argument that of the caller
            let taken = self.under_instance(inlined.under.as_ref(), |digital| digital.typed_local(*parameter));
            given.push(match slot {
                Some(argument) => self.inlined_argument(scope, out, name, (*parameter, taken), argument),
                // a node left out is no value a local holds
                None if self.is_optional_node(taken.as_ref()) => Some(OptionalNode::left_out(*parameter)),
                None => self.omitted_argument(scope, out, name, *parameter, (inlined.call, index)),
            });
        }
        given.into_iter().collect()
    }

    /// Runs `lower` under the generic arguments `under` of the instance inlined, and puts the caller's back; under the caller's own for
    /// a function that has none.
    pub(in crate::elaboration) fn under_instance<T>(&mut self, under: Option<&Substitution>, lower: impl FnOnce(&mut Self) -> T) -> T {
        let outer = under.map(|instance| self.state.constants.set_substitution(instance.clone()));
        let lowered = lower(self);
        if let Some(outer) = outer {
            self.state.constants.set_substitution(outer);
        }
        lowered
    }

    /// The parameter `parameter` of the inlined function named `function_name`, which the call leaves out at the slot
    /// `slot`, with a local holding `Omittable::omitted()` of its type (§3.2.2). `None` after a diagnostic.
    fn omitted_argument(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, function_name: &str, parameter: DeclarationId, (call, slot): (BodyExpressionId, usize)) -> Option<InlinedArgument> {
        let name = format!("{function_name}.{}", self.parameter_name(parameter));
        let value = self.values().lower_omitted(scope, call, slot)?;
        Some(InlinedArgument::Value { parameter, local: self.store_local(scope, out, name, value) })
    }

    /// A new local named `name` holding `value`, its `let` appended to `out`: the index of the local.
    pub(in crate::elaboration) fn store_local(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, name: String, value: LoweredExpr) -> u32 {
        let local = scope.values.locals.len() as u32;
        let ty = self.type_of(value);
        scope.values.locals.push(piperine_ir::Local { name, value_type: ty, mutable: false });
        out.push(self.statement(Statement::Let { local, initial_value: value }));
        local
    }

    /// The call `call` of a function that declares a named variadic, as a statement: inlined where it stands (§3.2.14),
    /// its value, if any, ending it as an expression statement. `false` after a diagnostic.
    fn inline_variadic(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, call: BodyExpressionId) -> bool {
        let Some((stmts, value)) = self.inline_variadic_parts(scope, call) else { return false };
        out.extend(stmts);
        if let Some(value) = value {
            out.push(self.statement(Statement::Expression(value)));
        }
        true
    }

    /// The call `call` of a function that declares a named variadic, in a value position: the block of its inlined
    /// statements, whose value is the function's (§3.2.14). `None` after a diagnostic.
    pub(in crate::elaboration) fn inline_variadic_value(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let (stmts, value) = self.inline_variadic_parts(scope, call)?;
        let ty = value.map_or(ValueType::Unit, |v| self.type_of(v));
        Some(self.emit(Expression::Block { statements: stmts, value }, ty, origin))
    }

    /// The statements and the value of the call `call` of a function that declares a named variadic (§3.2.14): the
    /// instance for the call's record type, its arguments and fields bound under the caller's substitution, then its body
    /// lowered under the instance's. A function with a named variadic is never an IR function: a record is no IR value,
    /// so each call is its instance, inlined. `None` after a diagnostic.
    fn inline_variadic_parts(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId) -> Option<(Vec<LoweredStmt>, Option<LoweredExpr>)> {
        let instance = self.functions().concrete_instance(call)?;
        let function = instance.item;
        let span = self.state.design.expression_node(call).span;
        let under = self.instance_substitution(instance.item, &instance.arguments);
        if self.under_instance(Some(&under), |digital| digital.functions().call_reach(function)).recursive {
            self.analog().unfoldable_recursion(scope, function, span, "a recursion through a function that declares a named variadic is not inlined");
            return None;
        }
        // the parameters stand for their arguments in the code of this body alone
        let caller = CapturedNames::of(scope, Substitution::new());
        let (mut out, body) = self.bind_variadic_arguments(scope, call, function)?;
        let origin = self.expression_origin(call);
        let lowered = self.under_instance(Some(&under), |digital| digital.lower_callee(scope, call, function, &body, origin));
        caller.restore(scope);
        let (stmts, value) = lowered?;
        out.extend(stmts);
        Some((out, value))
    }

    /// The `let`s that bind the parameters of `function` for the call `call`, its named variadic bound to the call's
    /// fields (§3.2.14, §3.2.15), and the body to inline after them. `None` after a diagnostic.
    pub(in crate::elaboration) fn bind_variadic_arguments(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, function: DeclarationId) -> Option<(Vec<LoweredStmt>, BlockNode)> {
        let (name, body) = self.inlined_body(scope, function)?;
        let variadic = self.state.design.named_variadic(function)?;
        let Some(slots) = self.state.types.binding(call).map(<[_]>::to_vec) else {
            let span = self.state.design.expression_node(call).span;
            self.broken_invariant(scope.values.file, span, "a call whose arguments the checker did not bind");
            return None;
        };
        let children = self.state.design.declaration_data(function).children.clone();
        let params = children.into_iter().filter(|c| *c != variadic && matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::FnParam(_))).collect::<Vec<_>>();
        let mut out = Vec::new();
        // a left-out optional parameter is bound as an inlined call leaves one: not at all
        let given: Vec<Option<InlinedArgument>> = params
            .iter()
            .zip(slots)
            .filter_map(|(param, slot)| {
                let taken = self.typed_local(*param);
                slot.map(|argument| self.inlined_argument(scope, &mut out, &name, (*param, taken), argument))
            })
            .collect();
        let fields = self.bind_record_fields(scope, &mut out, call, &name, variadic);
        let given = given.into_iter().collect::<Option<Vec<_>>>()?;
        let fields = fields?;
        for argument in given {
            argument.bind(scope);
        }
        scope.digital.records.insert(variadic, fields);
        Some((out, body))
    }

    /// The fields of the call `call` for the named variadic `variadic` of `function_name`, in the order written: each
    /// written field a text or a local named `function.variadic.field`, each forwarded named variadic the fields it was
    /// bound to (§3.2.15). A name written twice once forwarded fields are in is `E0604`. `None` after a diagnostic.
    fn bind_record_fields(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, call: BodyExpressionId, function_name: &str, variadic: DeclarationId) -> Option<Vec<BoundField>> {
        let arguments = self.state.types.record_arguments(call).map(<[_]>::to_vec).unwrap_or_default();
        let variadic_name = self.state.design.declaration_data(variadic).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let span = self.state.design.expression_node(call).span;
        let mut fields: Vec<BoundField> = Vec::new();
        let mut ok = true;
        for argument in arguments {
            match argument {
                RecordArgument::Field { name, value } => match self.bind_record_field(scope, out, format!("{function_name}.{variadic_name}.{name}"), value) {
                    Some(value) => fields.push(BoundField { name, value }),
                    None => ok = false,
                },
                RecordArgument::Forward { variadic: forwarded } => match scope.digital.records.get(&forwarded) {
                    Some(given) => fields.extend(given.iter().cloned()),
                    None => {
                        self.unbound_forward(scope, span);
                        ok = false;
                    }
                },
            }
        }
        let names: Vec<String> = fields.iter().map(|field| field.name.clone()).collect();
        ok &= self.distinct_fields(scope, span, &names);
        ok.then_some(fields)
    }

    /// The written field `value` of an inlined call, bound where the call stands: a `str` known at elaboration to its text
    /// (§1.2.9), and any other value, a `str` chosen at run time among them, to a local named
    /// `name`. `None` after a diagnostic.
    fn bind_record_field(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, name: String, value: BodyExpressionId) -> Option<BoundValue> {
        if matches!(self.typed(value), Some(CheckedType::Str)) {
            match self.text_reading(scope, value) {
                Ok(text) => return Some(BoundValue::Text(text)),
                Err(missing) => self.run_time_text(missing)?,
            }
        }
        let lowered = self.values().lower_expression(scope, value)?;
        Some(BoundValue::Local(self.store_local(scope, out, name, lowered)))
    }
}
