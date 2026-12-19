//! Record sites (part VI §19): a call of the `std` function `emit("stream", f: e, ..)` and the
//! functions that reach it (`log`, `require`). A site is allowed in a reaction
//! and in `analog`; a `fn` that reaches one is callable only there, so a definition, a body `let` or a const context
//! that reaches one is `E0601`. A site reached from `analog` that writes `sim` or `checks` (through `finish` or
//! `check`), and an `emit` whose stream is one of them, is `E0603`. A field name is distinct in one site (`E0604`); a
//! field has one type per stream in a module (`E0605`); a field's type implements `RecordValue` (`E0606`, §3.2.13).

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::ReservedStream;

use crate::msl::Span;
use crate::pom::{BodyArgument, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, FileId, LanguageItem, LiteralKind, PomResolution};
use crate::types::RecordArgument;

use crate::types::check::TypeCheckContext;
use super::ModuleTyping;
use crate::types::CheckedType;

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
    /// Whether this is a reserved stream (§19 rule 4).
    fn is_reserved(&self) -> bool {
        matches!(self, WrittenStream::Named(name) if ReservedStream::named(name).is_some())
    }
}

/// One site of the reachable set whose stream is a literal: where it is written, its stream and its typed fields.
#[derive(Debug)]
struct TypedRecordSite {
    owner: DeclarationId,
    stream: String,
    fields: Vec<(String, CheckedType, Span, FileId)>,
}

/// What the checker knows of `emit`.
#[derive(Debug, Default)]
pub(super) struct Records {
    sites: Vec<TypedRecordSite>,
    /// The emitting functions each module or function calls, in call order.
    calls: BTreeMap<DeclarationId, Vec<DeclarationId>>,
    /// The streams each function writes, directly or through the functions it calls.
    streams: BTreeMap<DeclarationId, BTreeSet<WrittenStream>>,
    /// The functions whose streams are being collected, so a recursion ends.
    open: Vec<DeclarationId>,
}

impl Records {
    /// The streams of every function that writes one.
    pub(super) fn emitting(&self) -> BTreeMap<DeclarationId, BTreeSet<WrittenStream>> {
        self.streams.iter().filter(|(_, s)| !s.is_empty()).map(|(f, s)| (*f, s.clone())).collect()
    }
}

impl ModuleTyping<'_, '_> {
    /// A call of the `std` function `emit` (§19), its fields typed by the call (§3.2.12, §3.2.13): held to the rules of a
    /// site. Its stream is the text of the first argument, known here when it is a string literal.
    pub(in crate::types) fn emit_call(&mut self, expr: BodyExpressionId, args: &[BodyArgument]) {
        let stream = self.stream_literal(args);
        let written: Vec<(String, BodyExpressionId)> = self.state.result.record_arguments.get(&expr).into_iter().flatten().filter_map(|argument| match argument {
            RecordArgument::Field { name, value } => Some((name.clone(), *value)),
            RecordArgument::Forward { .. } => None,
        }).collect();
        let typed = written.into_iter().filter_map(|(name, value)| self.state.result.expressions[value.index()].clone().map(|ty| (name, ty, self.state.design.expression_node(value).span))).collect();
        self.record_site(expr, stream, typed);
    }

    /// The stream a call of `emit` with `args` names, when its first argument is a string literal.
    fn stream_literal(&self, args: &[BodyArgument]) -> Option<String> {
        let first = args.first().filter(|arg| arg.name.is_none() && !arg.forward)?;
        match &self.state.design.expression_node(first.value).kind {
            BodyExpressionKind::Literal(lit) if matches!(lit.kind, LiteralKind::Str { .. }) => lit.str_value(),
            _ => None,
        }
    }

    /// The rules of the site `expr`, with the literal stream `stream` and the typed `fields`: written
    /// in a reaction, in `analog` or in a `fn` (`E0601`); never on a reserved stream (`E0603`). A site whose stream is a literal is kept for
    /// the conflicts between sites (§19 rule 12).
    fn record_site(&mut self, expr: BodyExpressionId, stream: Option<String>, fields: Vec<(String, CheckedType, Span)>) {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        match self.state.values.context() {
            TypeCheckContext::Reaction | TypeCheckContext::Analog | TypeCheckContext::Function => {}
            TypeCheckContext::Module | TypeCheckContext::Const => {
                let message = "`emit` is written in a reaction, in `analog` or in a `fn` only (§19 rule 10)".to_string();
                self.coded(file, "E0601", span, message, "`emit` out of place");
            }
        }
        let Some(name) = stream else { return };
        // `sim` and `checks` are written by `finish` and `check` alone (§19 rule 4)
        if ReservedStream::named(&name).is_some() {
            self.emit_writes_reserved(file, span, &name);
        }
        let typed = fields.into_iter().map(|(field_name, found, field_span)| (field_name, found, field_span, file)).collect();
        if let Some(owner) = self.state.values.owner() {
            self.state.modules.records.sites.push(TypedRecordSite { owner, stream: name, fields: typed });
        }
    }

    /// `E0603` for an `emit` whose stream is `stream`, a reserved one (§19 rule 4).
    fn emit_writes_reserved(&mut self, file: FileId, span: Span, stream: &str) {
        let message = format!("`emit` writes the stream `{stream}`, which only `finish` and `check` write (§19 rule 4)");
        self.coded(file, "E0603", span, message, "a reserved stream written by `emit`");
    }

    /// Reports `E0603` when a site reached from `analog` writes a reserved stream.
    fn analog_writes_reserved(&mut self, file: FileId, span: Span, stream: &str) {
        let message = format!("a site reached from `analog` writes the stream `{stream}`: only a reaction decides what the host reads there (§19 rules 4 and 14)");
        self.coded(file, "E0603", span, message, "`analog` writes a reserved stream");
    }

    /// A call of `function`, which may reach `emit`: from `analog` it writes neither `sim` nor `checks`
    /// (`E0603`). Where an emitting call may not stand at all, in a definition, a body `let` or a const
    /// context, it is `E0122` (`refuse_outside_class`); `E0601` is `emit` written directly (§19 rule 10).
    pub(in crate::types) fn emitting_call(&mut self, expr: BodyExpressionId, function: DeclarationId) {
        let streams = self.function_streams(function);
        if streams.is_empty() {
            return;
        }
        if let Some(owner) = self.state.values.owner() {
            self.state.modules.records.calls.entry(owner).or_default().push(function);
        }
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        if self.state.values.context() == TypeCheckContext::Analog
            && let Some(WrittenStream::Named(stream)) = streams.iter().find(|stream| stream.is_reserved())
        {
            self.analog_writes_reserved(file, span, &stream.clone());
        }
    }

    /// The streams `function` writes, directly or through the functions it calls: read off the
    /// source, so a function not checked yet answers too.
    fn function_streams(&mut self, function: DeclarationId) -> BTreeSet<WrittenStream> {
        if let Some(known) = self.state.modules.records.streams.get(&function) {
            return known.clone();
        }
        if self.state.modules.records.open.contains(&function) {
            return BTreeSet::new();
        }
        if let Some(stream) = self.state.design.language_items().item(function).and_then(LanguageItem::reserved_stream) {
            return BTreeSet::from([WrittenStream::Named(stream.name().to_string())]);
        }
        let DeclarationKind::Fn(f) = &self.state.design.declaration_data(function).kind else { return BTreeSet::new() };
        let Some(body) = f.body.clone() else { return BTreeSet::new() };
        self.state.modules.records.open.push(function);
        let mut found = BTreeSet::new();
        let mut all = Vec::new();
        for e in crate::pom::BodyWalk::new(self.state.design).block_expressions(&body) {
            crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(e, &mut all);
        }
        for e in all {
            match &self.state.design.expression_node(e).kind {
                BodyExpressionKind::Call { callee, arguments: args, .. } => {
                    let Some(PomResolution::Declaration(g)) = self.expressions().callee_resolution(*callee) else { continue };
                    if self.state.design.language_items().item(g) == Some(LanguageItem::Emit) {
                        found.insert(self.stream_literal(args).map_or(WrittenStream::Given, WrittenStream::Named));
                    } else if matches!(self.state.design.declaration_data(g).kind, DeclarationKind::Fn(_)) {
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
        let modules: Vec<DeclarationId> = self.state.result.reached.iter().copied().filter(|d| matches!(self.state.design.declaration_data(*d).kind, DeclarationKind::Module(_))).collect();
        for module in modules {
            let mut owners = Vec::new();
            self.called_from(module, &mut owners);
            owners.push(module);
            let mut types: BTreeMap<(String, String), CheckedType> = BTreeMap::new();
            for owner in owners {
                let sites: Vec<(String, Vec<(String, CheckedType, Span, FileId)>)> = self.state.modules.records.sites.iter().filter(|s| s.owner == owner).map(|s| (s.stream.clone(), s.fields.clone())).collect();
                for (stream, fields) in sites {
                    for (field, ty, span, file) in fields {
                        // a float literal's width is settled once every declaration is checked (§1.4.4)
                        let ty = self.state.literals.with_widths(&ty);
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

    /// The functions `owner` calls that reach `emit`, transitively, the deepest first.
    fn called_from(&self, owner: DeclarationId, out: &mut Vec<DeclarationId>) {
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
