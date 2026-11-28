//! Record sites (DIG-05 AC 11 to 15, part VI §19): a call of the `std` function `emit("stream", f: e, ..)`, the form
//! `emit!("stream", f = e, ..)`, and the functions that reach them (`log`, `require`). A site is allowed in a reaction
//! and in `analog`; a `fn` that reaches one is callable only there, so a definition, a body `let` or a const context
//! that reaches one is `E0601`. A site reached from `analog` that writes `sim` or `checks` is `E0603`. A field name is
//! distinct in one site (`E0604`); a field has one type per stream in a module, and the type the stdlib gives it on a
//! reserved stream (`E0605`); a field's type implements `RecordValue` (`E0606`, §3.2.13).

use std::collections::{BTreeMap, BTreeSet};

use crate::msl::Span;
use crate::pom::{Arg, DeclId, DeclKind, ExprId, ExprKind, FieldInit, FileId, LanguageItem, Lit, LitKind, Resolution};
use crate::types::generics::bounds::BoundCheck;
use crate::types::RecordArgument;

use crate::types::check::Context;
use super::ModuleTyping;
use crate::types::Ty;

/// A stream a site writes (§19): named by a string literal, or given by a `str` parameter of the function the site is
/// written in, whose text only the elaborator knows.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum WrittenStream {
    /// The stream the literal names.
    Named(String),
    /// A stream the caller of the function gives.
    Given,
}

impl WrittenStream {
    /// Whether this is `sim` or `checks`, a reserved stream (§19 rule 2).
    fn is_reserved(&self) -> bool {
        matches!(self, WrittenStream::Named(name) if is_reserved(name))
    }
}

/// One site of the reachable set whose stream is a literal: where it is written, its stream and its typed fields.
#[derive(Debug)]
struct Site {
    owner: DeclId,
    stream: String,
    fields: Vec<(String, Ty, Span, FileId)>,
}

/// What the checker knows of `emit!`.
#[derive(Debug, Default)]
pub(super) struct Records {
    sites: Vec<Site>,
    /// The emitting functions each module or function calls, in call order.
    calls: BTreeMap<DeclId, Vec<DeclId>>,
    /// The streams each function writes, directly or through the functions it calls.
    streams: BTreeMap<DeclId, BTreeSet<WrittenStream>>,
    /// The functions whose streams are being collected, so a recursion ends.
    open: Vec<DeclId>,
}

impl Records {
    /// The streams of every function that writes one.
    pub(super) fn emitting(&self) -> BTreeMap<DeclId, BTreeSet<WrittenStream>> {
        self.streams.iter().filter(|(_, s)| !s.is_empty()).map(|(f, s)| (*f, s.clone())).collect()
    }
}

/// The type the stdlib gives a field of a reserved stream (§19 rule 15, §22.6).
fn reserved_field(stream: &str, field: &str) -> Option<Ty> {
    match (stream, field) {
        ("sim", "finish" | "failed") | ("checks", "pass") => Some(Ty::Bool),
        ("sim", "msg") | ("checks", "kind" | "name") => Some(Ty::Str),
        ("checks", "margin") => Some(Ty::F64),
        _ => None,
    }
}

fn is_reserved(stream: &str) -> bool {
    matches!(stream, "sim" | "checks")
}

impl ModuleTyping<'_, '_> {
    /// `emit!("stream", f = e, ..)`: an expression of type `()`. A field name is written once (`E0604`) and its type
    /// implements `RecordValue` (`E0606`, §19 rule 11).
    pub(in crate::types) fn emit(&mut self, expr: ExprId, stream: &Lit, fields: &[FieldInit]) -> Option<Ty> {
        let file = self.file_of_expr(expr);
        let mut seen = BTreeSet::new();
        let mut typed = Vec::new();
        for field in fields {
            // An event is judged below, as a field whose type is no field type (`E0606`).
            self.state.values.set_event_slot(field.value);
            let found = self.expressions().infer(field.value);
            let field_name = field.name.text.clone();
            if !seen.insert(field_name.clone()) {
                let message = format!("the field `{field_name}` is written twice in one `emit!` (§19 rule 11)");
                self.coded(file, "E0604", field.span, message, "a field name that is not free");
                continue;
            }
            let Some(found) = found else { continue };
            if !BoundCheck::new(self.checker).carries_record_value(&found) {
                let message = format!("the field `{field_name}` has type `{}`, which does not implement `RecordValue` (§19 rule 11)", found.name(self.state.design));
                self.coded(file, "E0606", field.span, message, "no field type");
                continue;
            }
            typed.push((field_name, found, field.span));
        }
        self.record_site(expr, "emit!", stream.str_value(), typed);
        Some(Ty::Unit)
    }

    /// A call of the `std` function `emit` (§19), its fields typed by the call (§3.2.12, §3.2.13): held to the rules of a
    /// site. Its stream is the text of the first argument, known here when it is a string literal.
    pub(in crate::types) fn emit_call(&mut self, expr: ExprId, args: &[Arg]) {
        let stream = self.stream_literal(args);
        let written: Vec<(String, ExprId)> = self.state.result.record_arguments.get(&expr).into_iter().flatten().filter_map(|argument| match argument {
            RecordArgument::Field { name, value } => Some((name.clone(), *value)),
            RecordArgument::Forward { .. } => None,
        }).collect();
        let typed = written.into_iter().filter_map(|(name, value)| self.state.result.exprs[value.index()].clone().map(|ty| (name, ty, self.state.design.expr_node(value).span))).collect();
        self.record_site(expr, "emit", stream, typed);
    }

    /// The stream a call of `emit` with `args` names, when its first argument is a string literal.
    fn stream_literal(&self, args: &[Arg]) -> Option<String> {
        let first = args.first().filter(|arg| arg.name.is_none() && !arg.forward)?;
        match &self.state.design.expr_node(first.value).kind {
            ExprKind::Lit(lit) if matches!(lit.kind, LitKind::Str { .. }) => lit.str_value(),
            _ => None,
        }
    }

    /// The rules of the site `expr`, written as `form`, with the literal stream `stream` and the typed `fields`: written
    /// in a reaction, in `analog` or in a `fn` (`E0601`); from `analog`, not on a reserved stream (`E0603`); on a reserved
    /// stream, each field the stdlib types of the type it gives (`E0605`). A site whose stream is a literal is kept for
    /// the conflicts between sites (§19 rule 12).
    fn record_site(&mut self, expr: ExprId, form: &str, stream: Option<String>, fields: Vec<(String, Ty, Span)>) {
        let file = self.file_of_expr(expr);
        let span = self.state.design.expr_node(expr).span;
        match self.state.values.context() {
            Context::Reaction | Context::Analog | Context::Function => {}
            Context::Module | Context::Const => {
                let message = format!("`{form}` is written in a reaction, in `analog` or in a `fn` only (§19 rule 10)");
                self.coded(file, "E0601", span, message, &format!("`{form}` out of place"));
            }
        }
        let Some(name) = stream else { return };
        // a stream other than `sim` and `checks` is a trace (§19 rule 4): it checks
        if self.state.values.context() == Context::Analog && is_reserved(&name) {
            self.analog_writes_reserved(file, span, &name);
        }
        let mut typed = Vec::new();
        for (field_name, found, field_span) in fields {
            if let Some(want) = reserved_field(&name, &field_name)
                && want != found
            {
                let message = format!("the field `{field_name}` of the stream `{name}` has type `{}`: the stdlib gives it `{}` (§19 rule 15)", found.name(self.state.design), want.name(self.state.design));
                self.coded(file, "E0605", field_span, message, "type of a reserved field");
                continue;
            }
            typed.push((field_name, found, field_span, file));
        }
        if let Some(owner) = self.state.values.owner() {
            self.state.modules.records.sites.push(Site { owner, stream: name, fields: typed });
        }
    }

    fn analog_writes_reserved(&mut self, file: FileId, span: Span, stream: &str) {
        let message = format!("a site reached from `analog` writes the stream `{stream}`: only a reaction decides what the host reads there (§19 rules 4 and 14)");
        self.coded(file, "E0603", span, message, "`analog` writes a reserved stream");
    }

    /// A call of `function`, which may reach `emit!`: from `analog` it writes neither `sim` nor `checks`
    /// (`E0603`). Where an emitting call may not stand at all, in a definition, a body `let` or a const
    /// context, it is `E0122` (`refuse_outside_class`); `E0601` is `emit!` written directly (§19 rule 10).
    pub(in crate::types) fn emitting_call(&mut self, expr: ExprId, function: DeclId) {
        let streams = self.function_streams(function);
        if streams.is_empty() {
            return;
        }
        if let Some(owner) = self.state.values.owner() {
            self.state.modules.records.calls.entry(owner).or_default().push(function);
        }
        let file = self.file_of_expr(expr);
        let span = self.state.design.expr_node(expr).span;
        if self.state.values.context() == Context::Analog
            && let Some(WrittenStream::Named(stream)) = streams.iter().find(|stream| stream.is_reserved())
        {
            self.analog_writes_reserved(file, span, &stream.clone());
        }
    }

    /// The streams `function` writes, directly or through the functions it calls: read off the
    /// source, so a function not checked yet answers too.
    fn function_streams(&mut self, function: DeclId) -> BTreeSet<WrittenStream> {
        if let Some(known) = self.state.modules.records.streams.get(&function) {
            return known.clone();
        }
        if self.state.modules.records.open.contains(&function) {
            return BTreeSet::new();
        }
        let DeclKind::Fn(f) = &self.state.design.decl_data(function).kind else { return BTreeSet::new() };
        let Some(body) = f.body.clone() else { return BTreeSet::new() };
        self.state.modules.records.open.push(function);
        let mut found = BTreeSet::new();
        let mut all = Vec::new();
        for e in crate::pom::BodyWalk::new(self.state.design).block_expressions(&body) {
            crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(e, &mut all);
        }
        for e in all {
            match &self.state.design.expr_node(e).kind {
                ExprKind::Emit { stream, .. } => {
                    found.insert(WrittenStream::Named(stream.str_value().unwrap_or_default()));
                }
                ExprKind::Call { callee, args, .. } => {
                    let Some(Resolution::Decl(g)) = self.expressions().callee_resolution(*callee) else { continue };
                    if self.state.design.language_items().item(g) == Some(LanguageItem::Emit) {
                        found.insert(self.stream_literal(args).map_or(WrittenStream::Given, WrittenStream::Named));
                    } else if matches!(self.state.design.decl_data(g).kind, DeclKind::Fn(_)) {
                        found.extend(self.function_streams(g));
                    }
                }
                _ => {}
            }
        }
        self.state.modules.records.open.pop();
        self.state.modules.records.streams.insert(function, found.clone());
        found
    }

    /// One field has one type per stream in a module, the sites of the functions it calls
    /// included (`E0605`, §19 rule 12): the library's sites are read first, so the one that
    /// disagrees is the module's own.
    pub(in crate::types) fn record_conflicts(&mut self) {
        let modules: Vec<DeclId> = self.state.result.reached.iter().copied().filter(|d| matches!(self.state.design.decl_data(*d).kind, DeclKind::Module(_))).collect();
        for module in modules {
            let mut owners = Vec::new();
            self.called_from(module, &mut owners);
            owners.push(module);
            let mut types: BTreeMap<(String, String), Ty> = BTreeMap::new();
            for owner in owners {
                let sites: Vec<(String, Vec<(String, Ty, Span, FileId)>)> = self.state.modules.records.sites.iter().filter(|s| s.owner == owner).map(|s| (s.stream.clone(), s.fields.clone())).collect();
                for (stream, fields) in sites {
                    for (field, ty, span, file) in fields {
                        match types.get(&(stream.clone(), field.clone())) {
                            Some(first) if *first != ty => {
                                let message = format!("the field `{field}` of the stream `{stream}` has type `{}` here and `{}` at another site (§19 rule 12)", ty.name(self.state.design), first.name(self.state.design));
                                self.coded(file, "E0605", span, message, "a field with two types");
                            }
                            Some(_) => {}
                            None => {
                                types.insert((stream.clone(), field), ty);
                            }
                        }
                    }
                }
            }
        }
    }

    /// The functions `owner` calls that reach `emit!`, transitively, the deepest first.
    fn called_from(&self, owner: DeclId, out: &mut Vec<DeclId>) {
        for callee in self.state.modules.records.calls.get(&owner).into_iter().flatten() {
            if !out.contains(callee) {
                self.called_from(*callee, out);
                if !out.contains(callee) {
                    out.push(*callee);
                }
            }
        }
    }
}
