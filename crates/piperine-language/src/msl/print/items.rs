//! The printer of items: types, generics, functions, structs, enums, `use` trees and natures.

use super::{SyntaxChild, SyntaxPrinter, SyntaxShape};
use crate::msl::ast::*;

impl SyntaxPrinter<'_> {
    /// Returns generic arguments in their authored angle or function-bound form.
    pub(super) fn generic_arguments(&self, g: &GenericArguments) -> String {
        match g {
            GenericArguments::Angle { arguments: args, after_double_colon: turbofish, .. } => {
                let items: Vec<String> = args
                    .iter()
                    .map(|a| match a {
                        GenericArgument::Type(t) => self.value_type(t),
                        GenericArgument::Const(e) => self.expression(e),
                    })
                    .collect();
                // `<-` is the commit operator: a leading minus needs a space.
                let gap = if items.first().is_some_and(|i| i.starts_with('-')) { " " } else { "" };
                format!("{}<{gap}{}>", if *turbofish { "::" } else { "" }, items.join(", "))
            }
            GenericArguments::Parenthesized { inputs, output, .. } => {
                let items: Vec<String> = inputs.iter().map(|t| self.value_type(t)).collect();
                let ret = output.as_ref().map_or(String::new(), |o| format!(" -> {}", self.value_type(o)));
                format!("({}){ret}", items.join(", "))
            }
        }
    }

    /// Returns a declaration's generic parameter list, or an empty string when absent.
    pub(super) fn generics(&self, g: &Option<Generics>) -> String {
        let Some(g) = g else { return String::new() };
        let items: Vec<String> = g
            .params
            .iter()
            .map(|p| match &p.kind {
                GenericParamKind::Type { bounds, default } => {
                    let mut s = p.name.spelled();
                    if !bounds.is_empty() {
                        s.push_str(&format!(": {}", bounds.iter().map(|b| self.path(b)).collect::<Vec<_>>().join(" + ")));
                    }
                    if let Some(d) = default {
                        s.push_str(&format!(" = {}", self.value_type(d)));
                    }
                    s
                }
                GenericParamKind::Const { value_type: t, default } => {
                    let mut s = format!("const {}: {}", p.name.spelled(), self.value_type(t));
                    if let Some(d) = default {
                        s.push_str(&format!(" = {}", self.expression(d)));
                    }
                    s
                }
            })
            .collect();
        format!("<{}>", items.join(", "))
    }

    /// Returns the source form of an authored type.
    pub(super) fn value_type(&self, t: &SyntaxType) -> String {
        match &t.kind {
            SyntaxTypeKind::Path(p) => self.path(p),
            SyntaxTypeKind::Array { element: elem, len } => format!("[{}; {}]", self.value_type(elem), self.expression(len)),
            SyntaxTypeKind::Tuple(items) => match items.as_slice() {
                [one] => format!("({},)", self.value_type(one)),
                _ => format!("({})", items.iter().map(|t| self.value_type(t)).collect::<Vec<_>>().join(", ")),
            },
            SyntaxTypeKind::Flip(inner) => format!("flip {}", self.value_type(inner)),
            // `T?` binds tighter than `flip` and `fn(..) -> R`: a type of those two forms is parenthesized.
            SyntaxTypeKind::Optional(inner) if matches!(inner.kind, SyntaxTypeKind::Flip(_) | SyntaxTypeKind::FnPointer { .. }) => {
                format!("({})?", self.value_type(inner))
            }
            SyntaxTypeKind::Optional(inner) => format!("{}?", self.value_type(inner)),
            SyntaxTypeKind::FnPointer { params, return_type: ret } => {
                let ret = ret.as_ref().map_or(String::new(), |r| format!(" -> {}", self.value_type(r)));
                format!("fn({}){ret}", params.iter().map(|t| self.value_type(t)).collect::<Vec<_>>().join(", "))
            }
            SyntaxTypeKind::Infer => "_".to_string(),
        }
    }

    // ---- patterns -----------------------------------------------------------------------------

    /// Returns an item with its metadata and visibility.
    pub(super) fn item(&self, i: &Item) -> String {
        format!("{}{}{}", self.meta(&i.meta), Self::visibility(i.public), self.item_kind(&i.kind, Self::last_brace(i.span)))
    }

    /// An item's own text; `brace` is where the `}` closing its body stands.
    pub(super) fn item_kind(&self, k: &ItemKind, brace: Option<usize>) -> String {
        match k {
            ItemKind::Fn(f) => self.fn_declaration(f),
            ItemKind::Struct(s) => {
                let abi = s.abi.as_ref().map_or(String::new(), |abi| format!("extern {} ", self.literal(abi)));
                format!("{abi}struct {}{}{}", s.name.spelled(), self.generics(&s.generics), self.fields(&s.fields, true, brace))
            }
            ItemKind::Enum(e) => {
                let kids = e.variants.iter().map(|v| SyntaxChild::new(Self::extent(&v.meta, v.span), move || self.variant(v))).collect();
                let lines = self.lines(kids, ",", brace);
                format!("enum {}{} {}", e.name.spelled(), self.generics(&e.generics), Self::braces(&lines))
            }
            ItemKind::Impl(i) => {
                let head = match &i.trait_ {
                    Some(t) => format!("{} for {}", self.path(t), self.value_type(&i.self_value_type)),
                    None => self.value_type(&i.self_value_type),
                };
                format!("impl{} {head} {}", self.generics(&i.generics), Self::braces(&self.impl_items(&i.items, brace)))
            }
            ItemKind::Trait(t) => {
                let supers = if t.supertraits.is_empty() {
                    String::new()
                } else {
                    format!(": {}", t.supertraits.iter().map(|p| self.path(p)).collect::<Vec<_>>().join(" + "))
                };
                let abi = t.abi.as_ref().map_or(String::new(), |abi| format!("extern {} ", self.literal(abi)));
                format!(
                    "{abi}trait {}{}{supers} {}",
                    t.name.spelled(),
                    self.generics(&t.generics),
                    Self::braces(&self.impl_items(&t.items, brace))
                )
            }
            ItemKind::Const(c) => self.const_item(c),
            ItemKind::Use(u) => format!("use {};", self.use_tree(u)),
            ItemKind::Mod(m) => match &m.items {
                None => format!("mod {};", m.name.spelled()),
                Some(items) => {
                    let kids = items.iter().map(|i| SyntaxChild::new(Self::extent(&i.meta, i.span), move || self.item(i))).collect();
                    let (out, spans) = self.children(kids, "", SyntaxShape::Items);
                    let blocks: Vec<String> = out.into_iter().map(|(_, t)| t).collect();
                    let mut body = blocks.join("\n\n");
                    for line in self.hooks.inside(Self::close(brace, &spans), &spans, SyntaxShape::Items) {
                        body.push_str(&format!("\n{line}"));
                    }
                    if body.is_empty() {
                        format!("mod {} {{}}", m.name.spelled())
                    } else {
                        format!("mod {} {{\n{}\n}}", m.name.spelled(), Self::indent(body.trim_start_matches('\n')))
                    }
                }
            },
            ItemKind::Nature(n) => self.nature(n, brace),
            ItemKind::Module(m) => self.module(m, brace),
            ItemKind::Behavior(b) => self.behavior(b, brace),
            ItemKind::Alias(a) => self.alias(a),
            ItemKind::Error => "/* error */".to_string(),
        }
    }

    /// Returns a function signature and its body or terminating semicolon.
    pub(super) fn fn_declaration(&self, f: &FnDeclaration) -> String {
        let mut s = String::new();
        if f.is_const {
            s.push_str("const ");
        }
        if let Some(abi) = &f.abi {
            s.push_str(&format!("extern {} ", self.literal(abi)));
        }
        s.push_str(&format!("fn {}{}", f.name.spelled(), self.generics(&f.generics)));
        let params: Vec<SyntaxChild<'_>> = f
            .params
            .iter()
            .filter_map(|p| match p {
                SyntaxFnParam::SelfValue(at) => Some(SyntaxChild::new(at.0, || "self".to_string())),
                SyntaxFnParam::Named { meta, name, value_type: t, span } => {
                    Some(SyntaxChild::new(Self::extent(meta, *span), move || format!("{}{}: {}", self.meta(meta), name.spelled(), self.value_type(t))))
                }
                SyntaxFnParam::Variadic { meta, name, value_type: t, span } => {
                    Some(SyntaxChild::new(Self::extent(meta, *span), move || format!("{}..{}: {}", self.meta(meta), name.spelled(), self.value_type(t))))
                }
                SyntaxFnParam::Error(_) => None,
            })
            .collect();
        s.push_str(&self.list("(", params, ")"));
        if let Some(r) = &f.return_type {
            s.push_str(&format!(" -> {}", self.value_type(r)));
        }
        if let Some(w) = &f.where_ {
            s.push_str(&format!(" where {}", self.expression(w)));
        }
        match &f.body {
            Some(b) => s.push_str(&format!(" {}", self.block(b))),
            None => s.push(';'),
        }
        s
    }

    /// Returns a constant declaration with its optional value.
    pub(super) fn const_item(&self, c: &ConstItem) -> String {
        let value = c.value.as_ref().map_or(String::new(), |v| format!(" = {}", self.expression(v)));
        format!("const {}: {}{value};", c.name.spelled(), self.value_type(&c.value_type))
    }

    /// Returns laid-out implementation or trait items, including hook additions.
    pub(super) fn impl_items(&self, items: &[ImplItem], brace: Option<usize>) -> Vec<String> {
        let kids = items
            .iter()
            .map(|i| {
                SyntaxChild::new(Self::extent(&i.meta, i.span), move || {
                    let body = match &i.kind {
                        ImplItemKind::Fn(f) => self.fn_declaration(f),
                        ImplItemKind::Const(c) => self.const_item(c),
                    };
                    format!("{}{}{body}", self.meta(&i.meta), Self::visibility(i.public))
                })
            })
            .collect();
        self.lines(kids, "", brace)
    }

    /// Returns a field with its metadata, direction, type and optional initial value.
    pub(super) fn field(&self, f: &SyntaxField) -> String {
        let init = f.initial_value.as_ref().map_or(String::new(), |init| format!(" = {}", self.expression(init)));
        let body = match &f.name {
            Some(n) => format!("{}: {}{init}", n.spelled(), self.value_type(&f.value_type)),
            None => self.value_type(&f.value_type),
        };
        format!("{}{}{}{body}", self.meta(&f.meta), Self::visibility(f.public), Self::direction(&f.direction))
    }

    /// The body of a struct (`unit_semi`: a unit struct or tuple struct ends in
    /// `;`) or of an enum variant; `brace` is where its `}` stands, when known.
    pub(super) fn fields(&self, f: &Fields, unit_semi: bool, brace: Option<usize>) -> String {
        match f {
            Fields::Named(fs) => {
                let kids = fs.iter().map(|f| SyntaxChild::new(Self::extent(&f.meta, f.span), move || self.field(f))).collect();
                format!(" {}", Self::braces(&self.lines(kids, ",", brace)))
            }
            Fields::Tuple(fs) => {
                let kids = fs.iter().map(|f| SyntaxChild::new(Self::extent(&f.meta, f.span), move || self.field(f))).collect();
                format!("{}{}", self.list("(", kids, ")"), if unit_semi { ";" } else { "" })
            }
            Fields::Unit => if unit_semi { ";".to_string() } else { String::new() },
        }
    }

    /// An enum variant, without the `,` the enum adds.
    pub(super) fn variant(&self, v: &SyntaxVariant) -> String {
        let disc = v.discriminant.as_ref().map_or(String::new(), |d| format!(" = {}", self.expression(d)));
        format!("{}{}{}{disc}", self.meta(&v.meta), v.name.spelled(), self.fields(&v.fields, false, None))
    }

    /// Returns an import tree without the enclosing `use` and semicolon.
    pub(super) fn use_tree(&self, u: &UseTree) -> String {
        let prefix: Vec<String> = u.path.iter().map(|i| i.spelled()).collect();
        let joined = prefix.join("::");
        match &u.kind {
            UseKind::Simple { alias } => match alias {
                Some(a) => format!("{joined} as {}", a.spelled()),
                None => joined,
            },
            UseKind::Glob => if joined.is_empty() { "*".to_string() } else { format!("{joined}::*") },
            UseKind::Group(trees) => {
                let inner = trees.iter().map(|t| self.use_tree(t)).collect::<Vec<_>>().join(", ");
                if joined.is_empty() { format!("{{{inner}}}") } else { format!("{joined}::{{{inner}}}") }
            }
        }
    }

    /// Returns a nature declaration with its fields laid out by the hooks, or `nature N;` when it has none.
    pub(super) fn nature(&self, n: &NatureDeclaration, brace: Option<usize>) -> String {
        if n.fields.is_empty() {
            return format!("nature {}{};", n.name.spelled(), self.generics(&n.generics));
        }
        let kids = n
            .fields
            .iter()
            .map(|f| SyntaxChild::new(Self::extent(&f.meta, f.span), move || format!("{}{}", self.meta(&f.meta), self.nature_field(&f.kind))))
            .collect();
        let lines = self.lines(kids, ",", brace);
        format!("nature {}{} {}", n.name.spelled(), self.generics(&n.generics), Self::braces(&lines))
    }

    /// A nature field, without the `,` the nature adds.
    pub(super) fn nature_field(&self, k: &NatureFieldKind) -> String {
        match k {
            NatureFieldKind::Quantity { which, name, attributes: attrs } => {
                let w = match which {
                    SyntaxQuantity::Potential => "potential",
                    SyntaxQuantity::Flow => "flow",
                };
                let block = if attrs.is_empty() { String::new() } else { format!(" {}", self.field_initializers(attrs)) };
                format!("{w}: {}{block}", name.spelled())
            }
            NatureFieldKind::Value(t) => format!("value: {}", self.value_type(t)),
        }
    }
}
