//! Checks that need the whole tree: forms the grammar parses everywhere but
//! a context forbids. The parser accepts `signal`, `on`, `+>` and `<-` as
//! statements in any block; this pass names them where they do not belong.
//!
//! A statement of the wrong kind in a function body is `E0121` (Part I §3
//! rule 6); in any other block that is not its own (`+>` outside `analog`,
//! `<-` and `on` outside a reaction, `bound_step` outside `analog`, any of
//! them in a closure that is not inside a function) it is `E0404` (Part IV
//! §10 rule 8). A `module` inside a block is `E0303`, an `alias` `E0383` (§8.6.1).

use super::*;

/// The kind of block a statement sits in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParseCheckContext {
    /// A module body: the statements a module body does not hold.
    Module,
    /// The body of a `fn` (closures inside it included).
    Fn,
    Analog,
    Reaction,
    /// A closure outside a function.
    Closure,
    /// Anywhere else: a module body, a `const` initializer.
    Other,
}

impl ParseCheckContext {
    /// Returns the block description used in a misplaced-statement diagnostic.
    fn name(self) -> &'static str {
        match self {
            ParseCheckContext::Module => "a module body",
            ParseCheckContext::Fn => "a function body",
            ParseCheckContext::Analog => "an `analog` block",
            ParseCheckContext::Reaction => "a reaction",
            ParseCheckContext::Closure => "a closure",
            ParseCheckContext::Other => "this block",
        }
    }

    /// The diagnostic of an `on` written in this context: a statement of the wrong kind, except an
    /// `on` whose event expression holds a call of an event module (`on every(..) { .. }`,
    /// `on every(..) && en { .. }`, `on (every(..)) { .. }`) in a reaction, which is that module
    /// placed in a reaction body (`E0350`, §8.3.4).
    fn nested_reaction(self, reaction: &SyntaxReaction, span: Span) -> Diagnostic {
        let placed = match self {
            ParseCheckContext::Reaction => Self::called_module(&reaction.event),
            _ => None,
        };
        match placed {
            Some(name) => Diagnostic::new("E0350", format!("`{name}` is placed in a reaction body: it places no instance (§8.3.4)"), span, "placement in a reaction body")
                .with_help("a reaction is a top-level item of a `digital` block; a reaction body holds commits and `emit`"),
            None => ParseCheck::misplaced(self, "`on`", span, "a reaction belongs in a `digital` block", "a reaction is a top-level item of a `digital` block"),
        }
    }
}

impl ParseCheckContext {
    /// The name of the first one-segment call in an event expression, looking through parentheses,
    /// unary and binary operators: the call of an event module the event places.
    fn called_module(event: &SyntaxExpression) -> Option<&str> {
        match &event.kind {
            SyntaxExpressionKind::Call { callee, .. } => match &callee.kind {
                SyntaxExpressionKind::Path(path) if path.segments.len() == 1 => Some(path.segments[0].identifier.name.as_str()),
                _ => None,
            },
            SyntaxExpressionKind::Parenthesized(inner) | SyntaxExpressionKind::Unary { expression: inner, .. } => Self::called_module(inner),
            SyntaxExpressionKind::Binary { left: lhs, right: rhs, .. } => Self::called_module(lhs).or_else(|| Self::called_module(rhs)),
            _ => None,
        }
    }
}

/// The checks that need the whole tree: forms the grammar parses everywhere but a context forbids.
pub struct ParseCheck;

impl ParseCheck {
    /// Context diagnostics of a parsed file, in source order.
    pub(crate) fn file(file: &File) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        ParseCheck::items(&file.items, &mut out);
        out.sort_by_key(|d| d.span().start);
        out
    }

    /// Checks items in one scope and appends diagnostics for overloaded functions.
    fn items(list: &[Item], out: &mut Vec<Diagnostic>) {
        let mut seen = std::collections::HashSet::new();
        for item in list {
            ParseCheck::item_kind(&item.kind, out);
            if let ItemKind::Fn(f) = &item.kind {
                ParseCheck::overload(f, &mut seen, out);
            }
        }
    }

    /// E0143: a second function of the same name in one scope is an overload.
    fn overload(f: &FnDeclaration, seen: &mut std::collections::HashSet<String>, out: &mut Vec<Diagnostic>) {
        if !seen.insert(f.name.name.clone()) {
            out.push(
                Diagnostic::new(
                    "E0143",
                    format!("an overload of `{}` in a function signature", f.name.name),
                    f.name.span.0,
                    "this name is already a function in this scope",
                )
                .with_help("functions are not overloaded: give each its own name"),
            );
        }
    }

    /// E0142: no positional argument follows a named one (Part I §3.2.4); a forwarded `..name` is no positional argument
    /// (§3.2.15: it comes alone or after other fields).
    fn argument_order(args: &[SyntaxArgument], out: &mut Vec<Diagnostic>) {
        let mut named = None;
        for a in args {
            match (&a.name, &named) {
                (Some(n), None) => named = Some(n.name.clone()),
                (None, Some(n)) if !a.forward => out.push(
                    Diagnostic::new(
                        "E0142",
                        "a positional argument after a named one",
                        a.span.0,
                        format!("follows the named argument `{n}`"),
                    )
                    .with_help("write the positional arguments first: `f(1, 2, name: 3)`"),
                ),
                _ => {}
            }
        }
    }

    /// Checks the nested bodies and expressions of an item, appending diagnostics.
    fn item_kind(kind: &ItemKind, out: &mut Vec<Diagnostic>) {
        match kind {
            ItemKind::Fn(f) => ParseCheck::fn_declaration(f, out),
            ItemKind::Impl(i) => ParseCheck::impl_items(&i.items, out),
            ItemKind::Trait(t) => ParseCheck::impl_items(&t.items, out),
            ItemKind::Mod(m) => ParseCheck::items(m.items.as_deref().unwrap_or(&[]), out),
            ItemKind::Module(m) => ParseCheck::module(m, out),
            ItemKind::Behavior(b) => match &b.body {
                BehaviorBody::Analog(stmts) => stmts.iter().for_each(|s| ParseCheck::statement(s, ParseCheckContext::Analog, out)),
                BehaviorBody::Digital(list) => ParseCheck::digital(list, out),
            },
            ItemKind::Const(c) => {
                if let Some(v) = &c.value {
                    ParseCheck::expression(v, ParseCheckContext::Other, out);
                }
            }
            _ => {}
        }
    }

    /// Checks a module's constraints, defaults, result and body for misplaced forms.
    fn module(m: &SyntaxModuleDeclaration, out: &mut Vec<Diagnostic>) {
        let mut e = |x: &SyntaxExpression| ParseCheck::expression(x, ParseCheckContext::Other, out);
        m.where_.iter().for_each(&mut e);
        m.ports.iter().filter_map(|p| p.default.as_ref()).for_each(&mut e);
        m.result.iter().for_each(&mut e);
        ParseCheck::module_items(&m.body, out);
    }

    /// Checks module item expressions and recursively checks generated items.
    fn module_items(list: &[ModuleItem], out: &mut Vec<Diagnostic>) {
        for item in list {
            let mut e = |x: &SyntaxExpression| ParseCheck::expression(x, ParseCheckContext::Other, out);
            match &item.kind {
                ModuleItemKind::Param { default, where_, .. } => {
                    default.iter().chain(where_.iter()).for_each(&mut e);
                }
                ModuleItemKind::Signal { initial_value: init, where_, .. } => init.iter().chain(where_.iter()).for_each(&mut e),
                ModuleItemKind::Let { value, .. } => e(value),
                ModuleItemKind::Definition { place, value, after } => {
                    e(place);
                    e(value);
                    after.iter().for_each(&mut e);
                }
                ModuleItemKind::Generation(g) => {
                    let (exprs, lists) = ParseCheck::generation(g);
                    exprs.into_iter().for_each(|x| ParseCheck::expression(x, ParseCheckContext::Other, out));
                    lists.into_iter().for_each(|l| ParseCheck::module_items(l, out));
                }
                ModuleItemKind::Error => {}
            }
        }
    }

    /// The expressions (conditions, iterator) and the item lists of a generation,
    /// its `else` chain included.
    fn generation<X>(g: &SyntaxGeneration<X>) -> (Vec<&SyntaxExpression>, Vec<&[X]>) {
        let mut exprs = Vec::new();
        let mut lists: Vec<&[X]> = Vec::new();
        let mut next = Some(g);
        while let Some(g) = next {
            next = None;
            match &g.kind {
                GenerationKind::For { iter, body, .. } => {
                    exprs.push(iter);
                    lists.push(body);
                }
                GenerationKind::If { condition: cond, then, else_ } => {
                    exprs.push(cond);
                    lists.push(then);
                    match else_.as_deref() {
                        Some(GenerationElse::Block(b)) => lists.push(b),
                        Some(GenerationElse::If(inner)) => next = Some(inner),
                        None => {}
                    }
                }
            }
        }
        (exprs, lists)
    }

    /// Checks reactions and generated items in a digital behavior block.
    fn digital(list: &[DigitalItem], out: &mut Vec<Diagnostic>) {
        for item in list {
            match &item.kind {
                DigitalItemKind::Reaction(r) => {
                    ParseCheck::expression(&r.event, ParseCheckContext::Reaction, out);
                    ParseCheck::block(&r.body, ParseCheckContext::Reaction, out);
                }
                DigitalItemKind::Generation(g) => {
                    let (exprs, lists) = ParseCheck::generation(g);
                    exprs.into_iter().for_each(|x| ParseCheck::expression(x, ParseCheckContext::Reaction, out));
                    lists.into_iter().for_each(|l| ParseCheck::digital(l, out));
                }
                DigitalItemKind::Error => {}
            }
        }
    }

    /// Checks function bodies and duplicate function names in an implementation or trait.
    fn impl_items(list: &[ImplItem], out: &mut Vec<Diagnostic>) {
        let mut seen = std::collections::HashSet::new();
        for item in list {
            if let ImplItemKind::Fn(f) = &item.kind {
                ParseCheck::fn_declaration(f, out);
                ParseCheck::overload(f, &mut seen, out);
            }
        }
    }

    /// Checks an authored function body in function context, if one exists.
    fn fn_declaration(f: &FnDeclaration, out: &mut Vec<Diagnostic>) {
        if let Some(body) = &f.body {
            ParseCheck::block(body, ParseCheckContext::Fn, out);
        }
    }

    /// The diagnostic of a statement of the wrong kind: `E0121` in a function
    /// body, `E0404` in any other block.
    pub(crate) fn misplaced(ctx: ParseCheckContext, what: &str, span: Span, fn_help: &str, help: &str) -> Diagnostic {
        if ctx == ParseCheckContext::Fn {
            Diagnostic::new(
                "E0121",
                format!("{what} in a function body"),
                span,
                "a function has no time and no carriers",
            )
            .with_help(fn_help)
        } else {
            Diagnostic::new("E0404", format!("{what} in {}", ctx.name()), span, "a statement of the wrong kind here")
                .with_help(help)
        }
    }

    /// Checks each statement in a block against its enclosing context.
    fn block(b: &SyntaxBlock, ctx: ParseCheckContext, out: &mut Vec<Diagnostic>) {
        for s in &b.statements {
            ParseCheck::statement(s, ctx, out);
        }
    }

    /// Appends diagnostics for misplaced statement forms and checks their children.
    fn statement(s: &SyntaxStatement, ctx: ParseCheckContext, out: &mut Vec<Diagnostic>) {
        let span = s.span.0;
        match &s.kind {
            SyntaxStatementKind::Let { initial_value: init, else_, .. } => {
                if let Some(e) = init {
                    ParseCheck::expression(e, ctx, out);
                }
                if let Some(b) = else_ {
                    ParseCheck::block(b, ctx, out);
                }
            }
            SyntaxStatementKind::Expression { expression: e, .. } => ParseCheck::expression(e, ctx, out),
            SyntaxStatementKind::Item(item) => {
                if matches!(item.kind, ItemKind::Module(_)) {
                    out.push(
                        Diagnostic::new(
                            "E0303",
                            "a module declaration inside a block",
                            item.span.0,
                            "modules are declared at file scope",
                        )
                        .with_help("move the `module` out of the block, or into a `mod`"),
                    );
                }
                if matches!(item.kind, ItemKind::Alias(_)) {
                    let place = match ctx {
                        ParseCheckContext::Fn => "a function body",
                        _ => "a block",
                    };
                    let refused = ModuleGrammar::alias_out_of_namespace(place);
                    out.push(Diagnostic::new(refused.code, refused.message, item.span.0, "an item of a namespace").with_help(refused.help.unwrap_or_default()));
                }
                // A nested function is a function body of its own.
                ParseCheck::item_kind(&item.kind, out);
            }
            SyntaxStatementKind::Contribution { left: lhs, right: rhs } => {
                if ctx != ParseCheckContext::Analog {
                    out.push(ParseCheck::misplaced(
                        ctx,
                        "a contribution (`+>`)",
                        span,
                        "put the contribution in an `analog` block of a `module`",
                        "a contribution belongs in an `analog` block; a reaction commits with `<-`",
                    ));
                }
                ParseCheck::expression(lhs, ctx, out);
                ParseCheck::expression(rhs, ctx, out);
            }
            SyntaxStatementKind::Commit { place, value, after } => {
                if !SourceParser::is_place(place) {
                    let c = ParseDiagnostics::not_a_place();
                    out.push(Diagnostic::new(c.code, c.message, place.span.0, "not a place").with_help(c.help.unwrap_or_default()));
                }
                if ctx != ParseCheckContext::Reaction {
                    out.push(ParseCheck::misplaced(
                        ctx,
                        "a commit (`<-`)",
                        span,
                        "put the commit in a reaction (`on event { .. }`) of a `digital` block",
                        "a commit belongs in a reaction (`on event { .. }`) of a `digital` block; an `analog` block contributes with `+>`",
                    ));
                }
                ParseCheck::expression(place, ctx, out);
                ParseCheck::expression(value, ctx, out);
                if let Some(a) = after {
                    ParseCheck::expression(a, ctx, out);
                }
            }
            SyntaxStatementKind::Signal { initial_value: init, where_, .. } => {
                out.push(ParseCheck::misplaced(
                    ctx,
                    "`signal`",
                    span,
                    "declare the carrier in the body of a `module`",
                    "declare the carrier in the body of a `module`: `signal name: Type;`",
                ));
                for e in init.iter().chain(where_.iter()) {
                    ParseCheck::expression(e, ctx, out);
                }
            }
            SyntaxStatementKind::Reaction(r) => {
                out.push(ctx.nested_reaction(r, span));
                ParseCheck::expression(&r.event, ctx, out);
                ParseCheck::block(&r.body, ctx, out);
            }
            SyntaxStatementKind::Empty => {}
        }
    }

    /// Check an expression and the expressions inside it against the context `ctx`.
    fn expression(e: &SyntaxExpression, ctx: ParseCheckContext, out: &mut Vec<Diagnostic>) {
        crate::stack::Stack::deep(|| ParseCheck::expression_inner(e, ctx, out))
    }

    /// Walks an expression's children, checking argument order and nested contexts.
    fn expression_inner(e: &SyntaxExpression, ctx: ParseCheckContext, out: &mut Vec<Diagnostic>) {
        let mut sub = |x: &SyntaxExpression| ParseCheck::expression(x, ctx, out);
        match &e.kind {
            SyntaxExpressionKind::Literal(_) | SyntaxExpressionKind::Path(_) | SyntaxExpressionKind::Continue | SyntaxExpressionKind::Error => {}
            SyntaxExpressionKind::Unary { expression: x, .. }
            | SyntaxExpressionKind::Cast { expression: x, .. }
            | SyntaxExpressionKind::Field { expression: x, .. }
            | SyntaxExpressionKind::Parenthesized(x)
            | SyntaxExpressionKind::Try(x)
            | SyntaxExpressionKind::Let { expression: x, .. } => sub(x),
            SyntaxExpressionKind::Binary { left: lhs, right: rhs, .. } | SyntaxExpressionKind::Assign { left: lhs, right: rhs, .. } => {
                sub(lhs);
                sub(rhs);
            }
            SyntaxExpressionKind::Index { expression: a, index: b } => {
                sub(a);
                sub(b);
            }
            SyntaxExpressionKind::ArrayRepeat { element: elem, len } => {
                sub(elem);
                sub(len);
            }
            SyntaxExpressionKind::Range { low: lo, high: hi, .. } => {
                lo.iter().chain(hi.iter()).for_each(|x| sub(x));
            }
            SyntaxExpressionKind::Tuple(v) | SyntaxExpressionKind::Array(v) => v.iter().for_each(sub),
            SyntaxExpressionKind::Struct { fields, .. } => {
                fields.iter().for_each(|f| sub(&f.value));
            }
            SyntaxExpressionKind::Break(v) | SyntaxExpressionKind::Return(v) => v.iter().for_each(|x| sub(x)),
            SyntaxExpressionKind::Call { callee, arguments: args, params } => {
                ParseCheck::argument_order(args, out);
                let mut sub = |x: &SyntaxExpression| ParseCheck::expression(x, ctx, out);
                sub(callee);
                args.iter().for_each(|a| sub(&a.value));
                params.iter().flatten().for_each(|f| sub(&f.value));
            }
            SyntaxExpressionKind::MethodCall { receiver: recv, arguments: args, .. } => {
                ParseCheck::argument_order(args, out);
                let mut sub = |x: &SyntaxExpression| ParseCheck::expression(x, ctx, out);
                sub(recv);
                args.iter().for_each(|a| sub(&a.value));
            }
            SyntaxExpressionKind::Block(b) | SyntaxExpressionKind::Loop { body: b } => ParseCheck::block(b, ctx, out),
            SyntaxExpressionKind::If { condition: cond, then, else_ } => {
                sub(cond);
                ParseCheck::block(then, ctx, out);
                if let Some(x) = else_ {
                    ParseCheck::expression(x, ctx, out);
                }
            }
            SyntaxExpressionKind::Match { scrutinee, arms } => {
                sub(scrutinee);
                for a in arms {
                    if let Some(g) = &a.guard {
                        ParseCheck::expression(g, ctx, out);
                    }
                    ParseCheck::expression(&a.body, ctx, out);
                }
            }
            SyntaxExpressionKind::While { condition: cond, body } => {
                sub(cond);
                ParseCheck::block(body, ctx, out);
            }
            SyntaxExpressionKind::For { iter, body, .. } => {
                sub(iter);
                ParseCheck::block(body, ctx, out);
            }
            // A closure is a function: inside a function body it stays part of
            // it; elsewhere it is a block of its own kind.
            SyntaxExpressionKind::Closure { body, .. } => {
                let inner = if ctx == ParseCheckContext::Fn { ParseCheckContext::Fn } else { ParseCheckContext::Closure };
                ParseCheck::expression(body, inner, out);
            }
        }
    }
}
