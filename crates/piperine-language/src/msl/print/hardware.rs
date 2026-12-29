//! The printer of hardware: modules, their items, behavior blocks, digital reactions and generation.

use super::{SyntaxChild, SyntaxPrinter};
use crate::msl::ast::*;
use crate::msl::span::Span;

impl SyntaxPrinter<'_> {
    /// Returns a signal declaration with its optional initial value and `where`.
    pub(super) fn signal(&self, name: &Identifier, t: &SyntaxType, init: &Option<SyntaxExpression>, where_: &Option<SyntaxExpression>) -> String {
        let init = init.as_ref().map_or(String::new(), |e| format!(" = {}", self.expression(e)));
        let where_ = where_.as_ref().map_or(String::new(), |e| format!(" where {}", self.expression(e)));
        format!("signal {}: {}{init}{where_};", name.spelled(), self.value_type(t))
    }

    /// Returns a reaction's event and body in source form.
    pub(super) fn reaction(&self, r: &SyntaxReaction) -> String {
        format!("on {} {}", self.expression(&r.event), self.block(&r.body))
    }

    // ---- items --------------------------------------------------------------------------------

    /// `alias Name<G> = Target { bindings };`, the block left out when the alias has none (§8.6).
    pub(super) fn alias(&self, a: &AliasDeclaration) -> String {
        let bindings = a.bindings.as_ref().map_or(String::new(), |b| format!(" {}", self.field_initializers(b)));
        format!("alias {}{} = {}{bindings};", a.name.spelled(), self.generics(&a.generics), self.path(&a.target))
    }

    /// Returns a module declaration, laying out its ports and body with hooks.
    pub(super) fn module(&self, m: &SyntaxModuleDeclaration, brace: Option<usize>) -> String {
        let mut s = String::new();
        if let Some(abi) = &m.abi {
            s.push_str(&format!("extern {} ", self.literal(abi)));
        }
        s.push_str(&format!("module {}{}", m.name.spelled(), self.generics(&m.generics)));
        let ports = m
            .ports
            .iter()
            .map(|p| {
                SyntaxChild::new(Self::extent(&p.meta, p.span), move || {
                    let default = p.default.as_ref().map_or(String::new(), |d| format!(" = {}", self.expression(d)));
                    format!("{}{}{}: {}{default}", self.meta(&p.meta), Self::direction(&p.direction), p.name.spelled(), self.value_type(&p.value_type))
                })
            })
            .collect();
        s.push_str(&self.list("(", ports, ")"));
        if let Some(r) = &m.return_type {
            s.push_str(&format!(" -> {}", self.value_type(r)));
        }
        if let Some(w) = &m.where_ {
            s.push_str(&format!(" where {}", self.expression(w)));
        }
        let mut kids: Vec<SyntaxChild<'_>> =
            m.body.iter().map(|i| SyntaxChild::new(Self::extent(&i.meta, i.span), move || self.module_item(i))).collect();
        if let Some(r) = &m.result {
            kids.push(SyntaxChild::new(r.span.0, move || self.expression(r)));
        }
        s.push_str(&format!(" {}", Self::braces(&self.lines(kids, "", brace))));
        s
    }

    /// Returns a module body item with its metadata and visibility.
    pub(super) fn module_item(&self, i: &ModuleItem) -> String {
        let body = match &i.kind {
            ModuleItemKind::Param { name, value_type: t, default, where_ } => {
                let mut s = format!("{}: {}", name.spelled(), self.value_type(t));
                if let Some(d) = default {
                    s.push_str(&format!(" = {}", self.expression(d)));
                }
                if let Some(w) = where_ {
                    s.push_str(&format!(" where {}", self.expression(w)));
                }
                s.push(';');
                s
            }
            ModuleItemKind::Signal { name, value_type: t, initial_value: init, where_ } => self.signal(name, t, init, where_),
            ModuleItemKind::Let { pattern: p, value } => format!("let {} = {};", self.pattern1(p), self.expression(value)),
            ModuleItemKind::Definition { place, value, after } => {
                let after = after.as_ref().map_or(String::new(), |a| format!(" after {}", self.expression(a)));
                format!("{} = {}{after};", self.expression(place), self.expression(value))
            }
            ModuleItemKind::Generation(g) => {
                self.generation(g, &|i: &ModuleItem| Self::extent(&i.meta, i.span), &|i| self.module_item(i))
            }
            ModuleItemKind::Error => "/* error */".to_string(),
        };
        format!("{}{}{body}", self.meta(&i.meta), Self::visibility(i.public))
    }

    /// `for`/`if` generation over items with the extent `ext`, printed by `leaf`.
    pub(super) fn generation<X>(&self, g: &SyntaxGeneration<X>, ext: &dyn Fn(&X) -> Span, leaf: &dyn Fn(&X) -> String) -> String {
        let body = |items: &[X], brace: Option<usize>| {
            let kids = items.iter().map(|x| SyntaxChild::new(ext(x), move || leaf(x))).collect();
            Self::braces(&self.lines(kids, "", brace))
        };
        match &g.kind {
            GenerationKind::For { pattern: p, iter, body: b } => {
                format!("for {} in {} {}", self.pattern1(p), self.expression(iter), body(b, Self::last_brace(g.span)))
            }
            GenerationKind::If { condition: cond, then, else_ } => {
                let then_brace = if else_.is_none() { Self::last_brace(g.span) } else { None };
                let mut s = format!("if {} {}", self.expression(cond), body(then, then_brace));
                match else_.as_deref() {
                    Some(GenerationElse::Block(b)) => s.push_str(&format!(" else {}", body(b, Self::last_brace(g.span)))),
                    Some(GenerationElse::If(inner)) => s.push_str(&format!(" else {}", self.generation(inner, ext, leaf))),
                    None => {}
                }
                s
            }
        }
    }

    /// Returns an analog or digital behavior block and its target.
    pub(super) fn behavior(&self, b: &BehaviorBlock, brace: Option<usize>) -> String {
        let (word, kids) = match &b.body {
            BehaviorBody::Analog(stmts) => ("analog", self.statements(stmts)),
            BehaviorBody::Digital(items) => (
                "digital",
                items.iter().map(|i| SyntaxChild::new(Self::extent(&i.meta, i.span), move || self.digital_item(i))).collect(),
            ),
        };
        let lines = self.lines(kids, "", brace);
        let names = if b.names.is_empty() {
            String::new()
        } else {
            format!("<{}>", b.names.iter().map(|i| self.identifier(i)).collect::<Vec<_>>().join(", "))
        };
        format!("{word}{names} for {} {}", self.path(&b.target), Self::braces(&lines))
    }

    /// Returns a digital reaction or generation with its metadata.
    pub(super) fn digital_item(&self, i: &DigitalItem) -> String {
        let body = match &i.kind {
            DigitalItemKind::Reaction(r) => self.reaction(r),
            DigitalItemKind::Generation(g) => {
                self.generation(g, &|i: &DigitalItem| Self::extent(&i.meta, i.span), &|i| self.digital_item(i))
            }
            DigitalItemKind::Error => "/* error */".to_string(),
        };
        format!("{}{body}", self.meta(&i.meta))
    }
}
