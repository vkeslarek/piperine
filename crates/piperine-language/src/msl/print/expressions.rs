//! The printer of patterns, literals, expressions, blocks and statements.

use super::{SyntaxChild, SyntaxPrinter, WIDTH};
use crate::msl::ast::*;
use crate::msl::span::Span;

impl SyntaxPrinter<'_> {
    /// A pattern where alternatives are not allowed at the top: parenthesized.
    pub(super) fn pattern1(&self, p: &SyntaxPattern) -> String {
        match p.kind {
            SyntaxPatternKind::Or(_) => format!("({})", self.pattern(p)),
            _ => self.pattern(p),
        }
    }

    /// Returns a pattern in source form, preserving shorthand fields.
    pub(super) fn pattern(&self, p: &SyntaxPattern) -> String {
        match &p.kind {
            SyntaxPatternKind::Wild => "_".to_string(),
            SyntaxPatternKind::Rest => "..".to_string(),
            SyntaxPatternKind::Identifier { name, sub } => {
                let mut s = name.spelled();
                if let Some(sub) = sub {
                    s.push_str(&format!(" @ {}", self.pattern1(sub)));
                }
                s
            }
            SyntaxPatternKind::Literal(e) => self.expression(e),
            SyntaxPatternKind::Path(p) => self.path(p),
            SyntaxPatternKind::Tuple(items) => match items.as_slice() {
                [one] => format!("({},)", self.pattern(one)),
                _ => format!("({})", items.iter().map(|p| self.pattern(p)).collect::<Vec<_>>().join(", ")),
            },
            SyntaxPatternKind::TupleStruct { path: p, patterns: pats } => {
                format!("{}({})", self.path(p), pats.iter().map(|p| self.pattern(p)).collect::<Vec<_>>().join(", "))
            }
            SyntaxPatternKind::Struct { path: p, fields, rest } => {
                let mut items: Vec<String> = fields
                    .iter()
                    .map(|f| match &f.pattern {
                        Some(q) => format!("{}: {}", f.name.spelled(), self.pattern(q)),
                        None => f.name.spelled(),
                    })
                    .collect();
                if *rest {
                    items.push("..".to_string());
                }
                if items.is_empty() {
                    format!("{} {{}}", self.path(p))
                } else {
                    format!("{} {{ {} }}", self.path(p), items.join(", "))
                }
            }
            SyntaxPatternKind::Or(alts) => alts.iter().map(|p| self.pattern1_alternative(p)).collect::<Vec<_>>().join(" | "),
            SyntaxPatternKind::Range { low: lo, high: hi, inclusive } => {
                let op = if *inclusive { "..=" } else { ".." };
                format!(
                    "{}{op}{}",
                    lo.as_ref().map_or(String::new(), |e| self.expression(e)),
                    hi.as_ref().map_or(String::new(), |e| self.expression(e))
                )
            }
            SyntaxPatternKind::Array(items) => format!("[{}]", items.iter().map(|p| self.pattern(p)).collect::<Vec<_>>().join(", ")),
        }
    }

    /// An alternative of an `|` pattern: itself never an alternative.
    pub(super) fn pattern1_alternative(&self, p: &SyntaxPattern) -> String {
        self.pattern1(p)
    }

    // ---- expressions --------------------------------------------------------------------------

    /// Returns the source spelling of a literal, including raw string delimiters.
    pub(super) fn literal(&self, l: &Literal) -> String {
        match &l.kind {
            LiteralKind::Integer(s) => s.clone(),
            LiteralKind::Float { raw, .. } => raw.clone(),
            LiteralKind::Str { text, raw_hash_count: Some(n) } => {
                let hashes = "#".repeat(usize::from(*n));
                let body = crate::msl::lexer::Lexer::unescape(text).0;
                format!("r{hashes}\"{body}\"{hashes}")
            }
            LiteralKind::Str { text, raw_hash_count: None } => format!("\"{}\"", Self::escape(text)),
            LiteralKind::Bool(b) => b.to_string(),
        }
    }

    /// Wraps call arguments as layout children with their source ranges.
    pub(super) fn arguments<'a>(&'a self, a: &'a [SyntaxArgument]) -> Vec<SyntaxChild<'a>> {
        a.iter()
            .map(|a| {
                SyntaxChild::new(a.span.0, move || match &a.name {
                    _ if a.forward => format!("..{}", self.expression(&a.value)),
                    Some(n) => format!("{}: {}", n.spelled(), self.expression(&a.value)),
                    None => self.expression(&a.value),
                })
            })
            .collect()
    }

    /// Wraps expressions as layout children with their source ranges.
    pub(super) fn expressions<'a>(&'a self, items: &'a [SyntaxExpression]) -> Vec<SyntaxChild<'a>> {
        items.iter().map(|e| SyntaxChild::new(e.span.0, move || self.expression(e))).collect()
    }

    /// Returns a braced field initializer list, wrapping it when layout requires.
    pub(super) fn field_initializers(&self, f: &[SyntaxFieldInitializer]) -> String {
        if f.is_empty() {
            return "{}".to_string();
        }
        let items: Vec<String> = f
            .iter()
            .map(|f| match f.shorthand {
                true => f.name.spelled(),
                false => format!("{}: {}", f.name.spelled(), self.expression(&f.value)),
            })
            .collect();
        let spans: Vec<Span> = f.iter().map(|f| f.span.0).collect();
        let (lines, added) = self.list_lines(&items, &spans);
        let inline = format!("{{ {} }}", items.join(", "));
        if !added && inline.len() <= WIDTH && !inline.contains('\n') {
            inline
        } else {
            format!("{{\n{}\n}}", lines.join("\n"))
        }
    }

    /// Returns an expression's source form using a stack suitable for deep chains.
    pub(super) fn expression(&self, e: &SyntaxExpression) -> String {
        crate::stack::Stack::deep(|| self.expression_inner(e))
    }

    /// Returns the layout for an expression and recursively prints its children.
    pub(super) fn expression_inner(&self, e: &SyntaxExpression) -> String {
        match &e.kind {
            SyntaxExpressionKind::Literal(l) => self.literal(l),
            SyntaxExpressionKind::Path(p) => self.path(p),
            SyntaxExpressionKind::Unary { op, expression: x } => {
                let sym = match op {
                    SyntaxUnaryOperator::Neg => "-",
                    SyntaxUnaryOperator::Not => "!",
                };
                let inner = self.expression(x);
                // `- -x` is fine but kept apart.
                let sep = if sym == "-" && inner.starts_with('-') { " " } else { "" };
                format!("{sym}{sep}{inner}")
            }
            SyntaxExpressionKind::Binary { op, left: lhs, right: rhs } => format!("{} {} {}", self.expression(lhs), Self::binary_operator(*op), self.expression(rhs)),
            SyntaxExpressionKind::Assign { op, left: lhs, right: rhs } => {
                let sym = op.map_or("=".to_string(), |o| format!("{}=", Self::binary_operator(o)));
                format!("{} {sym} {}", self.expression(lhs), self.expression(rhs))
            }
            SyntaxExpressionKind::Cast { expression: x, value_type: t } => {
                // After `as`, a `?` is the operator (B.3.7 rule 3): a cast to `T?` is written `as (T?)`.
                let target = self.value_type(t);
                let target = if matches!(t.kind, SyntaxTypeKind::Optional(_)) { format!("({target})") } else { target };
                format!("{} as {target}", self.expression(x))
            }
            SyntaxExpressionKind::Call { callee, arguments: a, params } => {
                let mut s = format!("{}{}", self.expression(callee), self.list("(", self.arguments(a), ")"));
                if let Some(p) = params {
                    s.push(' ');
                    s.push_str(&self.field_initializers(p));
                }
                s
            }
            SyntaxExpressionKind::MethodCall { receiver: recv, method, generics: g, arguments: a } => {
                format!(
                    "{}.{}{}{}",
                    self.expression(recv),
                    method.spelled(),
                    g.as_ref().map_or(String::new(), |g| self.generic_arguments(g)),
                    self.list("(", self.arguments(a), ")")
                )
            }
            SyntaxExpressionKind::Field { expression: x, name } => format!("{}.{}", self.expression(x), name.spelled()),
            SyntaxExpressionKind::Index { expression: x, index } => format!("{}[{}]", self.expression(x), self.expression(index)),
            SyntaxExpressionKind::Range { low: lo, high: hi, inclusive } => format!(
                "{}{}{}",
                lo.as_ref().map_or(String::new(), |x| self.expression(x)),
                if *inclusive { "..=" } else { ".." },
                hi.as_ref().map_or(String::new(), |x| self.expression(x))
            ),
            SyntaxExpressionKind::Parenthesized(x) => format!("({})", self.expression(x)),
            SyntaxExpressionKind::Tuple(items) => match items.as_slice() {
                [one] => format!("({},)", self.expression(one)),
                _ => self.list("(", self.expressions(items), ")"),
            },
            SyntaxExpressionKind::Array(items) => self.list("[", self.expressions(items), "]"),
            SyntaxExpressionKind::ArrayRepeat { element: elem, len } => format!("[{}; {}]", self.expression(elem), self.expression(len)),
            SyntaxExpressionKind::Struct { path: p, fields } => format!("{} {}", self.path(p), self.field_initializers(fields)),
            SyntaxExpressionKind::Block(b) => self.block(b),
            SyntaxExpressionKind::If { condition: cond, then, else_ } => {
                let mut s = format!("if {} {}", self.expression(cond), self.block(then));
                if let Some(x) = else_ {
                    s.push_str(&format!(" else {}", self.expression(x)));
                }
                s
            }
            SyntaxExpressionKind::Let { pattern: p, expression: x } => format!("let {} = {}", self.pattern(p), self.expression(x)),
            SyntaxExpressionKind::Match { scrutinee, arms } => {
                let kids = arms.iter().map(|a| SyntaxChild::new(Self::extent(&a.meta, a.span), move || self.arm(a))).collect();
                let lines = self.lines(kids, ",", Self::last_brace(e.span));
                format!("match {} {}", self.expression(scrutinee), Self::braces(&lines))
            }
            SyntaxExpressionKind::While { condition: cond, body } => format!("while {} {}", self.expression(cond), self.block(body)),
            SyntaxExpressionKind::Loop { body } => format!("loop {}", self.block(body)),
            SyntaxExpressionKind::For { pattern: p, iter, body } => {
                format!("for {} in {} {}", self.pattern1(p), self.expression(iter), self.block(body))
            }
            SyntaxExpressionKind::Break(v) => v.as_ref().map_or("break".to_string(), |x| format!("break {}", self.expression(x))),
            SyntaxExpressionKind::Continue => "continue".to_string(),
            SyntaxExpressionKind::Return(v) => v.as_ref().map_or("return".to_string(), |x| format!("return {}", self.expression(x))),
            SyntaxExpressionKind::Closure { params, return_type: ret, body } => {
                let ps: Vec<String> = params
                    .iter()
                    .map(|p| match &p.value_type {
                        Some(t) => format!("{}: {}", self.pattern1(&p.pattern), self.value_type(t)),
                        None => self.pattern1(&p.pattern),
                    })
                    .collect();
                let head = if ps.is_empty() { "||".to_string() } else { format!("|{}|", ps.join(", ")) };
                match ret {
                    Some(r) => format!("{head} -> {} {}", self.value_type(r), self.expression(body)),
                    None => format!("{head} {}", self.expression(body)),
                }
            }
            SyntaxExpressionKind::Try(x) => format!("{}?", self.expression(x)),
            SyntaxExpressionKind::Error => "/* error */".to_string(),
        }
    }

    /// A match arm, without the `,` the match adds.
    pub(super) fn arm(&self, a: &SyntaxArm) -> String {
        let mut s = self.attributes_only(&a.meta);
        s.push_str(&self.pattern(&a.pattern));
        if let Some(g) = &a.guard {
            s.push_str(&format!(" if {}", self.expression(g)));
        }
        s.push_str(&format!(" => {}", self.expression(&a.body)));
        s
    }

    /// Documentation and attributes, each on its own line, in front of a node.
    pub(super) fn attributes_only(&self, m: &SyntaxMetadata) -> String {
        self.meta(m)
    }

    // ---- blocks and statements ----------------------------------------------------------------

    /// Returns a braced statement block with hook additions at its closing delimiter.
    pub(super) fn block(&self, b: &SyntaxBlock) -> String {
        Self::braces(&self.lines(self.statements(&b.statements), "", Self::last_brace(b.span)))
    }

    /// Wraps statements and their metadata as layout children.
    pub(super) fn statements<'a>(&'a self, stmts: &'a [SyntaxStatement]) -> Vec<SyntaxChild<'a>> {
        stmts.iter().map(|s| SyntaxChild::new(Self::extent(&s.meta, s.span), move || self.statement(s))).collect()
    }

    /// Returns a statement with its metadata.
    pub(super) fn statement(&self, s: &SyntaxStatement) -> String {
        format!("{}{}", self.meta(&s.meta), self.statement_kind(&s.kind))
    }

    /// Returns the source form and terminator of a statement kind.
    pub(super) fn statement_kind(&self, k: &SyntaxStatementKind) -> String {
        match k {
            SyntaxStatementKind::Let { pattern: p, value_type: t, initial_value: init, else_ } => {
                let mut out = format!("let {}", self.pattern1(p));
                if let Some(t) = t {
                    out.push_str(&format!(": {}", self.value_type(t)));
                }
                if let Some(i) = init {
                    out.push_str(&format!(" = {}", self.expression(i)));
                }
                if let Some(b) = else_ {
                    out.push_str(&format!(" else {}", self.block(b)));
                }
                out.push(';');
                out
            }
            SyntaxStatementKind::Expression { expression: e, semi } => {
                format!("{}{}", self.expression(e), if *semi { ";" } else { "" })
            }
            SyntaxStatementKind::Item(i) => self.item(i),
            SyntaxStatementKind::Contribution { left: lhs, right: rhs } => format!("{} +> {};", self.expression(lhs), self.expression(rhs)),
            SyntaxStatementKind::Commit { place, value, after } => {
                let mut out = format!("{} <- {}", self.expression(place), self.expression(value));
                if let Some(a) = after {
                    out.push_str(&format!(" after {}", self.expression(a)));
                }
                out.push(';');
                out
            }
            SyntaxStatementKind::Empty => ";".to_string(),
            SyntaxStatementKind::Signal { name, value_type: t, initial_value: init, where_ } => self.signal(name, t, init, where_),
            SyntaxStatementKind::Reaction(r) => self.reaction(r),
        }
    }
}
