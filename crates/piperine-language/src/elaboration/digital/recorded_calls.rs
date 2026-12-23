//! [`RecordedFunctions`]: a recursion that emits (§3 rule 12, §19 rule 10). `emit` is no structure, so such a recursion is legal
//! wherever its call is and is a residual recursive function like any other. An IR function is a pure value, so what it emits travels
//! beside its value: every function of the recursion takes the log of the records so far and gives `(value, log)`. The log holds how
//! many records were written, which one is wanted (the one at that index, or, for a negative one, the last of each site), and one
//! record per `emit` site of the recursion: whether it is held, and its value fields.
//!
//! The call where the recursion stands delivers the records. In an `analog` block a trace site holds the last record written in one
//! evaluation (§19 rule 4), which one call gives. In a reaction every record is delivered, in the order the recursion writes them: a
//! first call counts them, and each is computed again by a call that wants it; the functions are pure, so every call computes the same.
//!
//! The type of the log lists the sites of the whole recursion, those of the functions it inlines included, which only the lowering
//! of its bodies finds. The bodies are therefore lowered twice: a first time to find the functions and the sites, whose IR nothing
//! holds, and again with the type of the log known.

use std::rc::Rc;

use piperine_ir::{BinaryOp, BuildFunctionSpec, EmitField, Expression, ExpressionId as LoweredExpr, FunctionId, IrOrigin, Local, Place, Projection, Statement, StatementId as LoweredStmt, TraceSite, ValueType};

use super::records::InlinedCall;
use super::DigitalLowering;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Diagnostic;
use crate::pom::{BodyExpressionId, DeclarationId, DeclarationKind};
use crate::refusal::forms::ValueForm;
use crate::types::Substitution;

/// The statements a call is lowered to and its value, `None` for a function with no result.
type LoweredCall = (Vec<LoweredStmt>, Option<LoweredExpr>);

/// The type of a count of records and of the index of one.
const COUNT: ValueType = ValueType::Integer(32);

/// The log of the function being lowered, when it is one of a recursion that emits.
#[derive(Debug, Clone, Copy)]
pub(in crate::elaboration) struct RecordLog {
    /// The local that holds the log; `None` while the sites of the recursion are being found.
    local: Option<u32>,
    /// How many closures the code being lowered sits in: a closure writes no local of the function that makes it.
    closures: u32,
}

/// One function of a recursion that emits, at the generic arguments a call gives it.
#[derive(Debug, Clone)]
struct RecordedFunction {
    /// The function.
    function: DeclarationId,
    /// Its generic arguments; `None` for a function that has none.
    under: Option<Substitution>,
    /// Its IR function, once the sites are known.
    id: Option<FunctionId>,
    /// The type of its value.
    result: ValueType,
}

/// One field of a record a site writes.
#[derive(Debug, Clone)]
enum RecordedField {
    /// A text known at elaboration, kept on the site.
    Text {
        /// The field's name.
        name: String,
        /// The text.
        text: String,
    },
    /// A value field of the stream.
    Value {
        /// Its index among the fields of the stream.
        field: u32,
        /// Its type.
        value_type: ValueType,
    },
}

/// One `emit` site of the recursion.
#[derive(Debug, Clone)]
struct RecordedSite {
    /// The stream it writes, by its index in the body.
    stream: u32,
    /// Where it is written.
    origin: IrOrigin,
    /// Its fields, in the order written.
    fields: Vec<RecordedField>,
}

impl RecordedSite {
    /// The type of the record in the log: whether it is held, then each value field.
    fn record_type(&self) -> ValueType {
        let values = self.fields.iter().filter_map(|field| match field {
            RecordedField::Value { value_type, .. } => Some(value_type.clone()),
            RecordedField::Text { .. } => None,
        });
        ValueType::Tuple(std::iter::once(ValueType::Bool).chain(values).collect())
    }
}

/// The functions of a recursion that emits, reached from one call, and the sites in them.
#[derive(Debug, Default)]
pub(in crate::elaboration) struct RecordedFunctions {
    /// The functions, the one the call names first.
    functions: Vec<RecordedFunction>,
    /// The sites, in the order the bodies are lowered.
    sites: Vec<RecordedSite>,
    /// How many sites the lowering that knows the log has met.
    met: usize,
    /// The type of the log, once the sites are known.
    log: Option<ValueType>,
}

impl RecordedFunctions {
    /// The step into the log to the number of records written.
    const WRITTEN: [u32; 1] = [0];
    /// The step into the log to the index of the record wanted.
    const WANTED: [u32; 1] = [1];

    /// The type of the log: the two counts, and the records as nested pairs, so no tuple is wider than a record.
    fn log_type(&self) -> ValueType {
        let mut types = self.sites.iter().rev().map(RecordedSite::record_type);
        let last = types.next().unwrap_or(ValueType::Bool);
        let records = types.fold(last, |rest, record| ValueType::Tuple(vec![record, rest]));
        ValueType::Tuple(vec![COUNT, COUNT, records])
    }

    /// The steps into the log to the record of the site `site`.
    fn record_path(&self, site: usize) -> Vec<u32> {
        let mut path = vec![2];
        path.extend(std::iter::repeat_n(1, site));
        if site + 1 < self.sites.len() {
            path.push(0);
        }
        path
    }
}

impl RecordLog {
    /// The log as a closure made where it stands sees it.
    pub(in crate::elaboration) fn in_closure(self) -> RecordLog {
        RecordLog { closures: self.closures + 1, ..self }
    }
}

impl DigitalLowering<'_, '_, '_> {
    /// Whether `function` has a part only the body that calls it can hold, itself or in a function it calls: a handle, a session
    /// parameter, a site, or the fields of a named variadic. A recursion through one is no function of its own.
    pub(super) fn needs_calling_body(&mut self, function: DeclarationId) -> bool {
        self.takes_handle(function)
            || self.reads_session_parameter(function)
            || self.function_reach(function).any()
            || self.state.design.named_variadic(function).is_some()
            || self.analog().makes_structure(function)
    }

    /// The call `inlined` of a function on a recursion that emits: its statements, which deliver what it emits, and its value.
    /// `None` after a diagnostic.
    pub(super) fn lower_recorded_call(&mut self, scope: &mut ElaboratorScope, inlined: &InlinedCall<'_>) -> Option<LoweredCall> {
        let origin = self.expression_origin(inlined.call);
        let mut out = Vec::new();
        let mut arguments = Vec::new();
        for value in self.values().lower_slots(scope, inlined.call, inlined.slots)? {
            arguments.push(self.store_local(scope, &mut out, format!("argument{}", arguments.len()), value));
        }
        match scope.digital.record_log {
            Some(log) => self.call_in_recursion(scope, out, inlined, (arguments.as_slice(), log), origin),
            None => self.call_of_recursion(scope, out, inlined, &arguments, origin),
        }
    }

    /// A call inside a function of the recursion: it takes the log of the function and leaves it the one it gives back.
    fn call_in_recursion(&mut self, scope: &mut ElaboratorScope, mut out: Vec<LoweredStmt>, inlined: &InlinedCall<'_>, (arguments, log): (&[u32], RecordLog), origin: IrOrigin) -> Option<LoweredCall> {
        if log.closures > 0 {
            self.refuse_emission_in_closure(scope, inlined.call);
            return None;
        }
        let member = self.recorded_member(inlined.function, inlined.under.as_ref());
        let (Some(id), Some(log)) = (member.id, log.local) else {
            // while the sites are found the call has a type alone: nothing holds the IR of this lowering
            let local = Self::new_local(scope, "unread", member.result.clone(), false);
            let value = self.emit(Expression::Local(local), member.result.clone(), origin);
            return Some((out, (member.result != ValueType::Unit).then_some(value)));
        };
        let given = self.log_part(scope, log, &[], &origin)?;
        let returned = self.call_with_log(scope, &mut out, (id, &member.result), (arguments, given), &origin);
        let left = self.log_part(scope, returned, &[1], &origin)?;
        out.push(self.statement(Statement::Assign { place: Place { local: log, path: Vec::new() }, operator: None, value: left }));
        let value = if member.result == ValueType::Unit { None } else { Some(self.log_part(scope, returned, &[0], &origin)?) };
        Some((out, value))
    }

    /// The call where the recursion stands, in a reaction or an `analog` block: its value, and the records it writes.
    fn call_of_recursion(&mut self, scope: &mut ElaboratorScope, mut out: Vec<LoweredStmt>, inlined: &InlinedCall<'_>, arguments: &[u32], origin: IrOrigin) -> Option<LoweredCall> {
        let shared = self.recorded_functions(inlined.function, inlined.under.as_ref())?;
        let recursion: &RecordedFunctions = &shared;
        let entry = recursion.functions.first()?;
        let (id, result) = (entry.id?, entry.result.clone());
        let every = self.count(-1, &origin);
        let start = self.empty_log(recursion, every, &origin)?;
        let returned = self.call_with_log(scope, &mut out, (id, &result), (arguments, start), &origin);
        // the replay of a loop reads its values, and the loop it replays has written its records (`replays.rs`)
        if !scope.values.in_replay && !recursion.sites.is_empty() {
            if scope.analog.in_analog_code {
                self.deliver_records(scope, &mut out, recursion, returned, &origin)?;
            } else {
                self.deliver_in_order(scope, &mut out, (recursion, id, &result), (arguments, returned), &origin)?;
            }
        }
        let value = if result == ValueType::Unit { None } else { Some(self.log_part(scope, returned, &[0], &origin)?) };
        Some((out, value))
    }

    /// The loop that delivers every record in the order written: one call per record, which wants that one.
    fn deliver_in_order(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, (recursion, id, result): (&RecordedFunctions, FunctionId, &ValueType), (arguments, counted): (&[u32], u32), origin: &IrOrigin) -> Option<()> {
        let index = Self::new_local(scope, "record", COUNT, true);
        let first = self.count(0, origin);
        out.push(self.statement(Statement::Let { local: index, initial_value: first }));
        let mut body = Vec::new();
        let wanted = self.emit(Expression::Local(index), COUNT, origin.clone());
        let start = self.empty_log(recursion, wanted, origin)?;
        let returned = self.call_with_log(scope, &mut body, (id, result), (arguments, start), origin);
        self.deliver_records(scope, &mut body, recursion, returned, origin)?;
        body.push(self.step_count(scope, index, &[], origin)?);
        let read = self.emit(Expression::Local(index), COUNT, origin.clone());
        let written = self.log_part(scope, counted, &[1, RecordedFunctions::WRITTEN[0]], origin)?;
        let condition = self.emit(Expression::Binary { operator: BinaryOp::LessThan, left: read, right: written }, ValueType::Bool, origin.clone());
        let looped = self.emit(Expression::While { condition, body }, ValueType::Unit, origin.clone());
        out.push(self.statement(Statement::Expression(looped)));
        Some(())
    }

    /// One statement per site of `recursion`: the record the log of `returned`, what a call gave, holds of it, when it holds one,
    /// written to the stream of the site.
    fn deliver_records(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, recursion: &RecordedFunctions, returned: u32, origin: &IrOrigin) -> Option<()> {
        for (number, site) in recursion.sites.iter().enumerate() {
            let record: Vec<u32> = std::iter::once(1).chain(recursion.record_path(number)).collect();
            let mut next = 0;
            let mut fields = Vec::new();
            for field in &site.fields {
                fields.push(match field {
                    RecordedField::Text { name, text } => EmitField::Text { name: name.clone(), text: text.clone() },
                    RecordedField::Value { field, .. } => {
                        next += 1;
                        let path: Vec<u32> = record.iter().copied().chain([next]).collect();
                        EmitField::Value { field: *field, value: self.log_part(scope, returned, &path, &site.origin)? }
                    }
                });
            }
            let written = if scope.analog.in_analog_code {
                let traces = &mut self.state.digital.structure.traces;
                traces.push(TraceSite { stream: site.stream, origin: site.origin.clone() });
                Statement::Trace { site: traces.len() as u32 - 1, fields }
            } else {
                Statement::Emit { stream: site.stream, fields }
            };
            let written = self.statement(written);
            let path: Vec<u32> = record.iter().copied().chain([0]).collect();
            let held = self.log_part(scope, returned, &path, origin)?;
            out.push(self.when(held, vec![written], origin));
        }
        Some(())
    }

    /// The functions and the sites of the recursion `function` is on, at the generic arguments `under`, lowered the first time the
    /// body calls it: a stream is numbered in the body, so another body has its own. `None` after a diagnostic.
    fn recorded_functions(&mut self, function: DeclarationId, under: Option<&Substitution>) -> Option<Rc<RecordedFunctions>> {
        let known = self.state.digital.structure.recorded.iter().find(|known| known.functions.first().is_some_and(|entry| entry.function == function && entry.under.as_ref() == under));
        if let Some(known) = known {
            return Some(known.clone());
        }
        let outer = self.state.digital.recording.replace(RecordedFunctions::default());
        self.recorded_member(function, under);
        let lowered = self.lower_recorded_functions();
        let recursion = std::mem::replace(&mut self.state.digital.recording, outer);
        lowered?;
        let recursion = Rc::new(recursion?);
        self.state.digital.structure.recorded.push(recursion.clone());
        Some(recursion)
    }

    /// The function `function` at the generic arguments `under` among those of the recursion being lowered, added when it is new.
    fn recorded_member(&mut self, function: DeclarationId, under: Option<&Substitution>) -> RecordedFunction {
        let known = self.recursion().functions.iter().find(|known| known.function == function && known.under.as_ref() == under).cloned();
        if let Some(known) = known {
            return known;
        }
        let result = self.under_instance(under, |this| this.values().declared_result(function).unwrap_or(ValueType::Unit));
        let member = RecordedFunction { function, under: under.cloned(), id: None, result };
        self.recursion().functions.push(member.clone());
        member
    }

    /// The recursion being lowered.
    fn recursion(&mut self) -> &mut RecordedFunctions {
        self.state.digital.recording.get_or_insert_with(RecordedFunctions::default)
    }

    /// Finds the functions and the sites of the recursion being lowered, then lowers each function with its log. `None` after a
    /// diagnostic: `E0106` for a recursion whose generic arguments grow at each level (Appendix C.2).
    fn lower_recorded_functions(&mut self) -> Option<()> {
        let mut found = 0;
        while let Some(member) = self.recursion().functions.get(found).cloned() {
            found += 1;
            let limits = self.state.constants.limits();
            if limits.passed_by_specialisations(found) {
                let data = self.state.design.declaration_data(member.function);
                let message = format!("specialising `{}` never ends: it passes the specialisation limit of {} (Appendix C.2)", self.impl_qualified_name(member.function), limits.specialisations);
                let (file, span) = (data.file, data.span);
                self.report(file, Diagnostic::new("E0106", message, span, "a specialisation chain that does not end"));
                return None;
            }
            crate::stack::Stack::wide(|| self.recorded_body(&member))?;
        }
        let log = self.recursion().log_type();
        self.recursion().log = Some(log.clone());
        for at in 0..found {
            let result = self.recursion().functions[at].result.clone();
            let id = self.state.functions.variants.reserve_synthetic(ValueType::Tuple(vec![result, log.clone()]));
            self.recursion().functions[at].id = Some(id);
        }
        for at in 0..found {
            let member = self.recursion().functions[at].clone();
            let spec = crate::stack::Stack::wide(|| self.recorded_body(&member))?;
            self.state.functions.variants.fill_synthetic(member.id?, spec);
        }
        Some(())
    }

    /// The function `member` of the recursion being lowered: its parameters and the log, and its body as an inlined one, whose
    /// `return` and `?` give the value where it ends (`returns.rs`). `None` after a diagnostic.
    fn recorded_body(&mut self, member: &RecordedFunction) -> Option<BuildFunctionSpec> {
        self.under_instance(member.under.as_ref(), |this| this.recorded_body_here(member))
    }

    /// [`Self::recorded_body`] under the generic arguments of the function.
    fn recorded_body_here(&mut self, member: &RecordedFunction) -> Option<BuildFunctionSpec> {
        let data = self.state.design.declaration_data(member.function).clone();
        let DeclarationKind::Fn(declared) = &data.kind else { return None };
        let Some(body) = &declared.body else {
            self.refuse(data.file, data.span, ValueForm::CallOfFunctionWithNoBodyExtern);
            return None;
        };
        self.refuse_optional_references(member.function)?;
        self.functions().register_function_types(member.function);
        let mut scope = ElaboratorScope::new(data.file);
        scope.values.position = crate::types::PositionRow::numbered(24);
        // `freq()` in a function is the caller's, as in any function (`declarations.rs`)
        scope.analog.in_analog_code = true;
        for param in data.children.iter().copied().filter(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::FnParam(_))).collect::<Vec<_>>() {
            self.values().bind_local(&mut scope, param)?;
        }
        let origin = self.state.locator.declaration(member.function);
        let mut out = Vec::new();
        let log_type = self.recursion().log.clone();
        let log = log_type.as_ref().map(|value_type| {
            let given = Self::new_local(&mut scope, "records", value_type.clone(), false);
            let log = Self::new_local(&mut scope, "log", value_type.clone(), true);
            let read = self.emit(Expression::Local(given), value_type.clone(), origin.clone());
            out.push(self.statement(Statement::Let { local: log, initial_value: read }));
            (given, log)
        });
        let params = scope.values.locals[..log.map_or(scope.values.locals.len(), |(given, _)| given as usize + 1)].to_vec();
        scope.digital.record_log = Some(RecordLog { local: log.map(|(_, log)| log), closures: 0 });
        let (statements, value) = self.values().lower_inlined_body_value(&mut scope, body, member.function, origin.clone())?;
        out.append(&mut scope.values.pending);
        out.extend(statements);
        let value = self.recorded_value(&mut out, value, &member.result, &origin)?;
        // the value is computed before the log is read: what it calls may write a record
        let result = self.store_local(&mut scope, &mut out, "result".to_string(), value);
        let value = self.log_part(&scope, result, &[], &origin)?;
        let left = match log {
            Some((_, log)) => self.log_part(&scope, log, &[], &origin)?,
            None => self.emit(Expression::Unit, ValueType::Unit, origin.clone()),
        };
        let return_type = ValueType::Tuple(vec![self.type_of(value), self.type_of(left)]);
        let both = self.emit(Expression::Tuple(vec![value, left]), return_type.clone(), origin.clone());
        let lowered = self.emit(Expression::Block { statements: out, value: Some(both) }, return_type.clone(), origin.clone());
        let name = format!("{}$records{}", self.impl_qualified_name(member.function), member.id.map_or(0, FunctionId::index));
        Some(BuildFunctionSpec { name, origin, params, return_type, locals: scope.values.locals, body: lowered })
    }

    /// The value of a body whose tail is `value`, of the type `result`: a tail with no value is a statement of `out`, and a body that
    /// leaves by its last statement alone has a value nothing reads. `None` after a diagnostic.
    fn recorded_value(&mut self, out: &mut Vec<LoweredStmt>, value: Option<LoweredExpr>, result: &ValueType, origin: &IrOrigin) -> Option<LoweredExpr> {
        match value {
            Some(value) if *result == ValueType::Unit => {
                out.push(self.statement(Statement::Expression(value)));
                Some(self.emit(Expression::Unit, ValueType::Unit, origin.clone()))
            }
            Some(value) => Some(self.values().fit_to(value, result)),
            None => self.empty_value(result, origin),
        }
    }

    /// The `emit` site `call` of a function of the recursion, which writes `fields` to the stream `stream`: found, while the sites
    /// are found, else its record written to the log when it is the one wanted, and counted. `false` after a diagnostic.
    pub(super) fn log_record(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, call: BodyExpressionId, (stream, fields): (usize, Vec<EmitField>), log: RecordLog) -> bool {
        if log.closures > 0 {
            self.refuse_emission_in_closure(scope, call);
            return false;
        }
        let origin = self.expression_origin(call);
        let Some(local) = log.local else {
            let fields = fields
                .into_iter()
                .map(|field| match field {
                    EmitField::Text { name, text } => RecordedField::Text { name, text },
                    EmitField::Value { field, value } => RecordedField::Value { field, value_type: self.type_of(value) },
                })
                .collect();
            self.recursion().sites.push(RecordedSite { stream: stream as u32, origin, fields });
            return true;
        };
        let site = self.recursion().met;
        self.recursion().met += 1;
        let path = self.recursion().record_path(site);
        self.write_record(scope, out, (local, path), fields, &origin).is_some()
    }

    /// The statements that write `fields` at the steps `path` of the log `local` when that record is wanted, and count it.
    fn write_record(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, (local, path): (u32, Vec<u32>), fields: Vec<EmitField>, origin: &IrOrigin) -> Option<()> {
        // the fields are computed first: what one calls may write a record of its own
        let mut parts = vec![self.emit(Expression::Bool(true), ValueType::Bool, origin.clone())];
        for field in fields {
            if let EmitField::Value { value, .. } = field {
                let held = self.store_local(scope, out, format!("field{}", parts.len()), value);
                parts.push(self.log_part(scope, held, &[], origin)?);
            }
        }
        let record = ValueType::Tuple(parts.iter().map(|part| self.type_of(*part)).collect());
        let record = self.emit(Expression::Tuple(parts), record, origin.clone());
        let place = Place { local, path: path.into_iter().map(Projection::Field).collect() };
        let write = self.statement(Statement::Assign { place, operator: None, value: record });
        let (wanted, none) = (self.log_part(scope, local, &RecordedFunctions::WANTED, origin)?, self.count(0, origin));
        let every = self.emit(Expression::Binary { operator: BinaryOp::LessThan, left: wanted, right: none }, ValueType::Bool, origin.clone());
        let (wanted, written) = (self.log_part(scope, local, &RecordedFunctions::WANTED, origin)?, self.log_part(scope, local, &RecordedFunctions::WRITTEN, origin)?);
        let this = self.emit(Expression::Binary { operator: BinaryOp::Eq, left: wanted, right: written }, ValueType::Bool, origin.clone());
        let asked = self.emit(Expression::Binary { operator: BinaryOp::Or, left: every, right: this }, ValueType::Bool, origin.clone());
        out.push(self.when(asked, vec![write], origin));
        out.push(self.step_count(scope, local, &RecordedFunctions::WRITTEN, origin)?);
        Some(())
    }

    /// `E0126`: the call `call` emits in a closure of a recursion, and a closure writes no local of the function that makes it.
    fn refuse_emission_in_closure(&mut self, scope: &ElaboratorScope, call: BodyExpressionId) {
        let span = self.state.design.expression_node(call).span;
        if let Some(function) = self.recursion().functions.first().map(|entry| entry.function) {
            self.analog().unfoldable_recursion(scope, function, span, "a closure in it emits");
        }
    }

    /// The call of the function `id`, whose value is a `result`, with the locals `arguments` and the log `log`: the local that holds
    /// its value and its log.
    fn call_with_log(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, (function, result): (FunctionId, &ValueType), (arguments, log): (&[u32], LoweredExpr), origin: &IrOrigin) -> u32 {
        let mut given = Vec::with_capacity(arguments.len() + 1);
        for argument in arguments {
            let value_type = scope.values.locals[*argument as usize].value_type.clone();
            given.push(self.emit(Expression::Local(*argument), value_type, origin.clone()));
        }
        given.push(log);
        let returned = ValueType::Tuple(vec![result.clone(), self.type_of(log)]);
        let called = self.emit(Expression::Call { function, arguments: given }, returned, origin.clone());
        self.store_local(scope, out, "returned".to_string(), called)
    }

    /// The log a call of `recursion` starts from: no record written, and the one at `wanted` asked for.
    fn empty_log(&mut self, recursion: &RecordedFunctions, wanted: LoweredExpr, origin: &IrOrigin) -> Option<LoweredExpr> {
        let log = recursion.log.clone()?;
        let ValueType::Tuple(parts) = &log else { return None };
        let written = self.count(0, origin);
        let records = self.empty_value(parts.last()?, origin)?;
        Some(self.emit(Expression::Tuple(vec![written, wanted, records]), log, origin.clone()))
    }

    /// The value of the type `value_type` a record not written holds, which nothing reads: its zero. `None` after a diagnostic.
    fn empty_value(&mut self, value_type: &ValueType, origin: &IrOrigin) -> Option<LoweredExpr> {
        let empty = self.values().zero(value_type, origin.clone());
        if empty.is_none() {
            self.internal_error("a value a recursion emits or gives has a type with no zero");
        }
        empty
    }

    /// The part of the local `local` at the steps `path` into nested tuples; `None` for a step no tuple has, which is an internal
    /// error.
    fn log_part(&mut self, scope: &ElaboratorScope, local: u32, path: &[u32], origin: &IrOrigin) -> Option<LoweredExpr> {
        let mut value_type = scope.values.locals[local as usize].value_type.clone();
        let mut part = self.emit(Expression::Local(local), value_type.clone(), origin.clone());
        for step in path {
            let inner = match &value_type {
                ValueType::Tuple(parts) => parts.get(*step as usize).cloned(),
                _ => None,
            };
            let Some(inner) = inner else {
                self.internal_error("a step into the log of a recursion that emits names no part of it");
                return None;
            };
            part = self.emit(Expression::Field { expression: part, index: *step }, inner.clone(), origin.clone());
            value_type = inner;
        }
        Some(part)
    }

    /// The statement that adds one to the count at the steps `path` of the local `local`.
    fn step_count(&mut self, scope: &ElaboratorScope, local: u32, path: &[u32], origin: &IrOrigin) -> Option<LoweredStmt> {
        let (read, one) = (self.log_part(scope, local, path, origin)?, self.count(1, origin));
        let next = self.emit(Expression::Binary { operator: BinaryOp::Add, left: read, right: one }, COUNT, origin.clone());
        let place = Place { local, path: path.iter().copied().map(Projection::Field).collect() };
        Some(self.statement(Statement::Assign { place, operator: None, value: next }))
    }

    /// The statement `if condition { statements }`.
    fn when(&mut self, condition: LoweredExpr, statements: Vec<LoweredStmt>, origin: &IrOrigin) -> LoweredStmt {
        let then = self.emit(Expression::Block { statements, value: None }, ValueType::Unit, origin.clone());
        let otherwise = self.emit(Expression::Unit, ValueType::Unit, origin.clone());
        let tested = self.emit(Expression::If { condition, then, otherwise }, ValueType::Unit, origin.clone());
        self.statement(Statement::Expression(tested))
    }

    /// The count `number`.
    fn count(&mut self, number: i128, origin: &IrOrigin) -> LoweredExpr {
        self.emit(Expression::Integer(number), COUNT, origin.clone())
    }

    /// A new local of `scope` named `name`, of type `value_type`: its index.
    fn new_local(scope: &mut ElaboratorScope, name: &str, value_type: ValueType, mutable: bool) -> u32 {
        scope.values.locals.push(Local { name: name.to_string(), value_type, mutable });
        scope.values.locals.len() as u32 - 1
    }
}
