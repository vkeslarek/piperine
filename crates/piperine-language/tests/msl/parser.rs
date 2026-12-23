//! Scope: the MSL parser (`piperine_language::msl::parser`) building spanned AST
//! nodes. Types, paths, generics and patterns, extended with expressions/statements, items and the
//! language's own productions.
//! Fixtures are minimal sources; assertions name the AST node and, where the
//! spec says a node's span covers its text, the exact byte range.

use piperine_language::msl::Span;
use piperine_language::msl::SyntaxPrinter;
use piperine_language::msl::ast::*;
use piperine_language::msl::parser::{ExpressionGrammar, SourceParser, GenericsGrammar, PatternGrammar, TypeGrammar};

/// Counts the statements and expressions of a syntax tree.
struct StatementCounter;

impl StatementCounter {
    fn expression(e: &SyntaxExpression, acc: &mut (usize, usize)) {
        match &e.kind {
            SyntaxExpressionKind::Block(b) => StatementCounter::block(b, acc),
            SyntaxExpressionKind::If { then, else_, .. } => {
                StatementCounter::block(then, acc);
                if let Some(e) = else_ {
                    StatementCounter::expression(e, acc);
                }
            }
            SyntaxExpressionKind::Match { arms, .. } => arms.iter().for_each(|a| StatementCounter::expression(&a.body, acc)),
            SyntaxExpressionKind::For { body, .. } | SyntaxExpressionKind::While { body, .. } | SyntaxExpressionKind::Loop { body } => StatementCounter::block(body, acc),
            _ => {}
        }
    }

    fn block(b: &SyntaxBlock, acc: &mut (usize, usize)) {
        for s in &b.statements {
            match &s.kind {
                SyntaxStatementKind::Contribution { .. } => acc.0 += 1,
                SyntaxStatementKind::Commit { .. } => acc.1 += 1,
                SyntaxStatementKind::Expression { expression: e, .. } => StatementCounter::expression(e, acc),
                _ => {}
            }
        }
    }
}

/// Parses a source text as one syntactic form.
struct ParsedSource;

impl ParsedSource {
    fn value_type(src: &str) -> SyntaxType {
        let (t, diags) = TypeGrammar::parse(src);
        assert!(diags.is_empty(), "{src:?}: {diags:?}");
        t.unwrap_or_else(|| panic!("{src:?} did not parse"))
    }

    fn pattern(src: &str) -> SyntaxPattern {
        let (p, diags) = PatternGrammar::parse(src);
        assert!(diags.is_empty(), "{src:?}: {diags:?}");
        p.unwrap_or_else(|| panic!("{src:?} did not parse"))
    }

    fn expression(src: &str) -> SyntaxExpression {
        let (e, diags) = ExpressionGrammar::parse(src);
        assert!(diags.is_empty(), "{src:?}: {diags:?}");
        e.unwrap_or_else(|| panic!("{src:?} did not parse"))
    }

    fn block(src: &str) -> SyntaxBlock {
        let (b, diags) = ExpressionGrammar::parse_block(src);
        assert!(diags.is_empty(), "{src:?}: {diags:?}");
        b.unwrap_or_else(|| panic!("{src:?} did not parse"))
    }

    /// Parse a whole file, expecting no diagnostics.
    fn file(src: &str) -> File {
        let r = SourceParser::parse(src);
        assert!(r.diagnostics.is_empty(), "{src:?}: {:?}", r.diagnostics);
        r.file
    }

    fn only_item(src: &str) -> Item {
        let mut f = ParsedSource::file(src);
        assert_eq!(f.items.len(), 1, "{src:?}");
        f.items.remove(0)
    }

    /// A module item, expecting no diagnostics.
    fn module_item(src: &str) -> ModuleItem {
        let (it, diags) = piperine_language::msl::parser::ModuleGrammar::parse(src);
        assert!(diags.is_empty(), "{src:?}: {diags:?}");
        it.unwrap_or_else(|| panic!("{src:?} did not parse"))
    }
}

/// Reads the parts of a parsed tree: path names, operands, spans, docs and attributes.
struct SyntaxReading;

impl SyntaxReading {
    fn path_names(p: &SyntaxPath) -> Vec<&str> {
        p.segments.iter().map(|s| s.identifier.name.as_str()).collect()
    }

    /// The type is a path whose segment names are `names`.
    fn assert_path_type(t: &SyntaxType, names: &[&str]) {
        match &t.kind {
            SyntaxTypeKind::Path(p) => assert_eq!(SyntaxReading::path_names(p), names),
            other => panic!("expected a path type, got {other:?}"),
        }
    }

    fn angle_arguments(t: &SyntaxType) -> &[GenericArgument] {
        let SyntaxTypeKind::Path(p) = &t.kind else { panic!("not a path type: {t:?}") };
        match p.segments.last().and_then(|s| s.arguments.as_ref()) {
            Some(GenericArguments::Angle { arguments: args, .. }) => args,
            other => panic!("expected angle args, got {other:?}"),
        }
    }

    /// The expression is `lhs op rhs`; returns both sides.
    fn binary(e: &SyntaxExpression, op: BinaryOperator) -> (&SyntaxExpression, &SyntaxExpression) {
        match &e.kind {
            SyntaxExpressionKind::Binary { op: o, left: lhs, right: rhs } if *o == op => (lhs, rhs),
            other => panic!("expected {op:?}, got {other:?}"),
        }
    }

    fn is_path(e: &SyntaxExpression, name: &str) -> bool {
        matches!(&e.kind, SyntaxExpressionKind::Path(p) if SyntaxReading::path_names(p) == [name])
    }

    fn is_integer(e: &SyntaxExpression, text: &str) -> bool {
        matches!(&e.kind, SyntaxExpressionKind::Literal(Literal { kind: LiteralKind::Integer(t), .. }) if t == text)
    }

    /// Counts of (contributions, commits) in a block, at any nesting.
    fn count_statements(b: &SyntaxBlock) -> (usize, usize) {
        let mut acc = (0, 0);
        StatementCounter::block(b, &mut acc);
        acc
    }

    /// The source text a node's span covers.
    fn text<'s>(src: &'s str, span: &Location) -> &'s str {
        &src[span.0.range()]
    }

    /// The field list of the `Call`'s param block of a module-body `let`.
    fn let_param_fields(src: &str) -> Vec<SyntaxFieldInitializer> {
        let f = ParsedSource::file(src);
        let ItemKind::Module(m) = &f.items[0].kind else { panic!("not a module") };
        for item in &m.body {
            if let ModuleItemKind::Let { value, .. } = &item.kind {
                if let SyntaxExpressionKind::Call { params: Some(p), .. } = &value.kind {
                    return p.clone();
                }
            }
        }
        panic!("no let with a param block in {src}")
    }

    /// The statements of a `fn` body source.
    fn fn_statements(src: &str) -> Vec<SyntaxStatement> {
        let ItemKind::Fn(f) = ParsedSource::only_item(src).kind else { panic!("not a fn") };
        f.body.expect("a body").statements
    }

    fn doc_texts(m: &SyntaxMetadata) -> Vec<String> {
        m.docs.iter().map(|d| d.text.trim().to_string()).collect()
    }

    fn attribute_names(m: &SyntaxMetadata) -> Vec<String> {
        m.attributes.iter().map(|a| SyntaxReading::path_names(&a.path).join("::")).collect()
    }
}

/// Walks the forms of the grammar, one section of the parser test per function.
struct GrammarWalk;

impl GrammarWalk {
    fn natures_signals_and_signal_types() {
        // ---- nature_decl (B.3.2, Part II §4): no body ----
        let src = "nature Electrical;";
        let item = ParsedSource::only_item(src);
        assert_eq!(SyntaxReading::text(src, &item.span), src);
        let ItemKind::Nature(n) = &item.kind else { panic!("{:?}", item.kind) };
        assert_eq!(n.name.name, "Electrical");

        // Generics.
        let ItemKind::Nature(n) = &ParsedSource::only_item("nature Bit<T: Repr>;").kind else { panic!() };
        assert!(n.generics.is_some());

        // `pub` and attributes in front (B.3.5 amendment 1).
        let item = ParsedSource::only_item("#[doc = \"x\"] pub nature N;");
        assert!(item.public);
        assert_eq!(item.meta.attributes.len(), 1);

        // ---- sigtype (Part II §7): `flip`, arrays of sigtypes ----
        let t = ParsedSource::value_type("flip Stream<T>");
        let SyntaxTypeKind::Flip(inner) = &t.kind else { panic!("{t:?}") };
        SyntaxReading::assert_path_type(inner, &["Stream"]);
        let t = ParsedSource::value_type("[flip Stream<T>; N]");
        let SyntaxTypeKind::Array { element: elem, len } = &t.kind else { panic!("{t:?}") };
        assert!(matches!(elem.kind, SyntaxTypeKind::Flip(_)));
        assert!(matches!(len.kind, SyntaxExpressionKind::Path(_)));
        let t = ParsedSource::value_type("[[Electrical; 2]; 3]");
        assert!(matches!(&t.kind, SyntaxTypeKind::Array { element: elem, .. } if matches!(elem.kind, SyntaxTypeKind::Array { .. })));
        SyntaxReading::assert_path_type(&ParsedSource::value_type("Option<Electrical>"), &["Option"]);

        // ---- struct_field: carrier fields make a bundle; `dir` per field ----
        let src = "struct Stream<T> { in data: T, out ready: Bit, pub valid: Bit }";
        let item = ParsedSource::only_item(src);
        let ItemKind::Struct(s) = &item.kind else { panic!() };
        let Fields::Named(fields) = &s.fields else { panic!() };
        assert_eq!(fields.iter().map(|f| f.direction).collect::<Vec<_>>(), [Some(Direction::In), Some(Direction::Out), None]);
        assert!(fields[2].public);
        assert_eq!(SyntaxReading::text(src, &fields[0].span), "in data: T");
        let src = "struct Pair { a: flip Stream<T>, b: [Electrical; 2] }";
        let ItemKind::Struct(s) = ParsedSource::only_item(src).kind else { panic!() };
        let Fields::Named(fields) = &s.fields else { panic!() };
        assert!(matches!(fields[0].value_type.kind, SyntaxTypeKind::Flip(_)));
        assert!(matches!(fields[1].value_type.kind, SyntaxTypeKind::Array { .. }));

        // ---- signal_decl ----
        let src = "signal x: Bit<u8> = 0;";
        let it = ParsedSource::module_item(src);
        assert_eq!(SyntaxReading::text(src, &it.span), src);
        let ModuleItemKind::Signal { name, value_type: ty, initial_value: init, .. } = &it.kind else { panic!("{:?}", it.kind) };
        assert_eq!(name.name, "x");
        SyntaxReading::assert_path_type(ty, &["Bit"]);
        assert!(init.is_some());
        let it = ParsedSource::module_item("signal rx: flip Stream<T>;");
        let ModuleItemKind::Signal { value_type: ty, initial_value: init, .. } = &it.kind else { panic!() };
        assert!(matches!(ty.kind, SyntaxTypeKind::Flip(_)) && init.is_none());
        let it = ParsedSource::module_item("/// doc\n#[a] pub signal s: [Bit; 4];");
        assert!(it.public);
        assert_eq!((it.meta.docs.len(), it.meta.attributes.len()), (1, 1));
    }

    fn modules_ports_items_and_generation() {
        // ---- module_decl, port, dir, param ----
        let src = "module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; tc1: f64 = 0.0; }";
        let item = ParsedSource::only_item(src);
        assert_eq!(SyntaxReading::text(src, &item.span), src);
        let ItemKind::Module(m) = &item.kind else { panic!("{:?}", item.kind) };
        assert_eq!(m.name.name, "Resistor");
        assert_eq!(m.ports.len(), 2);
        assert_eq!(SyntaxReading::text(src, &m.ports[0].span), "p: Electrical");
        assert!(m.abi.is_none() && m.return_type.is_none() && m.where_.is_none() && m.result.is_none());
        assert_eq!(m.body.len(), 2);
        let ModuleItemKind::Param { name, value_type: ty, default, where_ } = &m.body[0].kind else { panic!() };
        assert_eq!(name.name, "r");
        SyntaxReading::assert_path_type(ty, &["f64"]);
        assert!(default.is_none() && where_.is_some());
        assert_eq!(SyntaxReading::text(src, &m.body[0].span), "r: f64 where r > 0.0;");
        let ModuleItemKind::Param { default, where_, .. } = &m.body[1].kind else { panic!() };
        assert!(default.is_some() && where_.is_none());
        let ModuleItemKind::Param { default, where_, .. } =
            &ParsedSource::module_item("tnom: f64 = 300.15 where tnom > 0.0;").kind else { panic!() };
        assert!(default.is_some() && where_.is_some());

        // Directions, defaults, attributes, docs on ports; generics; result type;
        // `where`; `pub extern "abi" module`.
        let src = "pub extern \"osdi\" module Q<N: u32>(/// d\n#[a] in a: Bit, out b: Bit = Bit::Low, c: f64) -> Bit where N > 0 { r: f64; }";
        let item = ParsedSource::only_item(src);
        assert!(item.public);
        let ItemKind::Module(m) = &item.kind else { panic!() };
        assert_eq!(m.abi.as_ref().map(|l| l.kind.clone()), Some(LiteralKind::Str { text: "osdi".into(), raw_hash_count: None }));
        assert!(m.generics.is_some() && m.return_type.is_some() && m.where_.is_some());
        assert_eq!(m.ports.iter().map(|p| p.direction).collect::<Vec<_>>(), [Some(Direction::In), Some(Direction::Out), None]);
        assert_eq!((m.ports[0].meta.docs.len(), m.ports[0].meta.attributes.len()), (1, 1));
        assert!(m.ports[1].default.is_some() && m.ports[2].default.is_none());
        // A port may take a sigtype.
        let ItemKind::Module(m) = ParsedSource::only_item("module M(rx: flip Stream<T>, v: [Electrical; 4]) {}").kind else { panic!() };
        assert!(matches!(m.ports[0].value_type.kind, SyntaxTypeKind::Flip(_)));
        assert!(matches!(m.ports[1].value_type.kind, SyntaxTypeKind::Array { .. }));
        // An empty port list and a trailing comma.
        assert!(matches!(ParsedSource::only_item("module M() {}").kind, ItemKind::Module(_)));
        let ItemKind::Module(m) = ParsedSource::only_item("module M(a: Bit,) {}").kind else { panic!() };
        assert_eq!(m.ports.len(), 1);

        // ---- module result expression ----
        let src = "module Id(a: Bit) -> Bit { a }";
        let ItemKind::Module(m) = &ParsedSource::only_item(src).kind else { panic!() };
        assert_eq!(SyntaxReading::text(src, &m.result.as_ref().unwrap().span), "a");
        let src = "module Sum(a: Bit) -> Bit { let t = a + 1; t * 2 }";
        let ItemKind::Module(m) = &ParsedSource::only_item(src).kind else { panic!() };
        assert_eq!(m.body.len(), 1);
        assert_eq!(SyntaxReading::text(src, &m.result.as_ref().unwrap().span), "t * 2");

        // ---- `let`, definitions, `after`, places ----
        let src = "let x = a + b;";
        let it = ParsedSource::module_item(src);
        assert_eq!(SyntaxReading::text(src, &it.span), src);
        assert!(matches!(&it.kind, ModuleItemKind::Let { pattern: pat, .. } if matches!(pat.kind, SyntaxPatternKind::Identifier { .. })));
        let src = "y = a after 1n;";
        let it = ParsedSource::module_item(src);
        assert_eq!(SyntaxReading::text(src, &it.span), src);
        let ModuleItemKind::Definition { place, value, after } = &it.kind else { panic!("{:?}", it.kind) };
        assert!(matches!(place.kind, SyntaxExpressionKind::Path(_)) && matches!(value.kind, SyntaxExpressionKind::Path(_)));
        assert_eq!(SyntaxReading::text(src, &after.as_ref().unwrap().span), "1n");
        let ModuleItemKind::Definition { place, after, .. } = &ParsedSource::module_item("st.n = x;").kind else { panic!() };
        assert!(matches!(&place.kind, SyntaxExpressionKind::Field { name, .. } if name.name == "n") && after.is_none());
        let ModuleItemKind::Definition { place, .. } = &ParsedSource::module_item("sh[3] = y;").kind else { panic!() };
        assert!(matches!(place.kind, SyntaxExpressionKind::Index { .. }));
        let ModuleItemKind::Definition { place, .. } = &ParsedSource::module_item("bus[i].data = y;").kind else { panic!() };
        assert!(matches!(&place.kind, SyntaxExpressionKind::Field { expression: expr, .. } if matches!(expr.kind, SyntaxExpressionKind::Index { .. })));

        // ---- instance: positional, named, param block, callees ----
        let ItemKind::Module(m) = ParsedSource::only_item(
            "module T(a: Electrical) { let u = Resistor(a, gnd) { r: 1k }; let v = Nch(d, g, s, b, w: 1u); }",
        )
        .kind
        else {
            panic!()
        };
        let ModuleItemKind::Let { value, .. } = &m.body[0].kind else { panic!() };
        let SyntaxExpressionKind::Call { callee, arguments: args, params } = &value.kind else { panic!("{:?}", value.kind) };
        assert!(matches!(callee.kind, SyntaxExpressionKind::Path(_)));
        assert_eq!(args.len(), 2);
        assert_eq!(params.as_ref().map(Vec::len), Some(1));
        let ModuleItemKind::Let { value, .. } = &m.body[1].kind else { panic!() };
        let SyntaxExpressionKind::Call { arguments: args, params, .. } = &value.kind else { panic!() };
        assert_eq!((args.len(), args[4].name.as_ref().map(|n| n.name.as_str()), params.is_none()), (5, Some("w"), true));
        // The callee is a call or a parenthesized expression (B.3.5 amendment 6).
        let SyntaxExpressionKind::Call { callee, arguments: args, .. } = &ParsedSource::expression("nch(0.13u, 2u)(d, g, s, b)").kind else { panic!() };
        assert!(matches!(callee.kind, SyntaxExpressionKind::Call { .. }) && args.len() == 4);
        let SyntaxExpressionKind::Call { callee, .. } = &ParsedSource::expression("(pick)(x)").kind else { panic!() };
        assert!(matches!(callee.kind, SyntaxExpressionKind::Parenthesized(_)));
        // ---- template: `path generic_arguments? { fields }` ----
        let src = "Resistor { r: 1k, tc1: 0.1 }";
        let e = ParsedSource::expression(src);
        let SyntaxExpressionKind::Struct { path, fields } = &e.kind else { panic!("{:?}", e.kind) };
        assert_eq!((SyntaxReading::path_names(path), fields.len()), (vec!["Resistor"], 2));
        assert_eq!(SyntaxReading::text(src, &e.span), src);
        let SyntaxExpressionKind::Struct { path, .. } = &ParsedSource::expression("Nch::<2> { w: 1u }").kind else { panic!() };
        assert!(path.segments[0].arguments.is_some());

        // ---- gen<module_item>: for, if / else if / else ----
        let src = "for i in 0..N { q[i] = d[i]; r: f64; }";
        let it = ParsedSource::module_item(src);
        assert_eq!(SyntaxReading::text(src, &it.span), src);
        let ModuleItemKind::Generation(g) = &it.kind else { panic!("{:?}", it.kind) };
        assert_eq!(SyntaxReading::text(src, &g.span), src);
        let GenerationKind::For { pattern: pat, iter, body } = &g.kind else { panic!() };
        assert!(matches!(pat.kind, SyntaxPatternKind::Identifier { .. }) && matches!(iter.kind, SyntaxExpressionKind::Range { .. }));
        assert_eq!(body.len(), 2);
        let src = "if A { x = 1; } else if B { x = 2; } else { x = 3; }";
        let ModuleItemKind::Generation(g) = &ParsedSource::module_item(src).kind else { panic!() };
        let GenerationKind::If { then, else_, .. } = &g.kind else { panic!() };
        assert_eq!(then.len(), 1);
        let GenerationElse::If(second) = &**else_.as_ref().unwrap() else { panic!() };
        let GenerationKind::If { else_, .. } = &second.kind else { panic!() };
        assert!(matches!(&**else_.as_ref().unwrap(), GenerationElse::Block(b) if b.len() == 1));
        // Nested generation, and `else for` (B.3.5 amendment 7 reads `else gen<X>`).
        let ModuleItemKind::Generation(g) = &ParsedSource::module_item("for i in 0..2 { for j in 0..2 { a[i][j] = 0; } }").kind else { panic!() };
        let GenerationKind::For { body, .. } = &g.kind else { panic!() };
        assert!(matches!(body[0].kind, ModuleItemKind::Generation(_)));
    }

    fn behavior_blocks_and_builtin_forms() {
        // ---- behavior_block: analog ----
        let src = "analog for Resistor { i(p, n) +> v(p, n) / r; }";
        let item = ParsedSource::only_item(src);
        assert_eq!(SyntaxReading::text(src, &item.span), src);
        let ItemKind::Behavior(b) = &item.kind else { panic!("{:?}", item.kind) };
        assert_eq!(b.kind, BehaviorKind::Analog);
        assert!(b.names.is_empty());
        assert_eq!(SyntaxReading::path_names(&b.target), ["Resistor"]);
        let BehaviorBody::Analog(stmts) = &b.body else { panic!() };
        assert_eq!(stmts.len(), 1);
        assert!(matches!(stmts[0].kind, SyntaxStatementKind::Contribution { .. }));
        assert_eq!(SyntaxReading::text(src, &stmts[0].span), "i(p, n) +> v(p, n) / r;");

        // `names`: the generic names of the module, and a target with arguments.
        let src = "analog<N, M> for Urc<N, M> { let k = N * M; i(a, b) +> k; }";
        let ItemKind::Behavior(b) = &ParsedSource::only_item(src).kind else { panic!() };
        assert_eq!(b.names.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["N", "M"]);
        assert!(b.target.segments[0].arguments.is_some());
        let BehaviorBody::Analog(stmts) = &b.body else { panic!() };
        assert_eq!(stmts.len(), 2);
        // `contribution` at any depth of an analog block (B.3.4 rule 1).
        let ItemKind::Behavior(b) =
            &ParsedSource::only_item("analog for M { if a { for k in 0..3 { match x { _ => { i(p, n) +> 1.0; } } } } }").kind
        else {
            panic!()
        };
        assert!(matches!(b.body, BehaviorBody::Analog(_)));

        // ---- behavior_block: digital, reaction, commit ----
        let src = "digital for Reg { on clk.rise() { q <- d after 1n; } }";
        let item = ParsedSource::only_item(src);
        assert_eq!(SyntaxReading::text(src, &item.span), src);
        let ItemKind::Behavior(b) = &item.kind else { panic!() };
        assert_eq!(b.kind, BehaviorKind::Digital);
        let BehaviorBody::Digital(items) = &b.body else { panic!() };
        let DigitalItemKind::Reaction(r) = &items[0].kind else { panic!() };
        assert_eq!(SyntaxReading::text(src, &r.event.span), "clk.rise()");
        assert_eq!(SyntaxReading::text(src, &items[0].span), "on clk.rise() { q <- d after 1n; }");
        assert!(matches!(&r.body.statements[0].kind, SyntaxStatementKind::Commit { after: Some(_), .. }));
        let ItemKind::Behavior(b) = &ParsedSource::only_item("digital<W> for Pipe<W> { on a { x <- 1; } on b { y[2] <- 0; } }").kind else {
            panic!()
        };
        assert_eq!(b.names.len(), 1);
        let BehaviorBody::Digital(items) = &b.body else { panic!() };
        assert_eq!(items.len(), 2);

        // gen<digital_item>: for / if over reactions.
        let src = "digital for P { for i in 0..N { on e(i) { q[i] <- d[i]; } } if C { on a { x <- 1; } } else { on b { x <- 0; } } }";
        let ItemKind::Behavior(b) = &ParsedSource::only_item(src).kind else { panic!() };
        let BehaviorBody::Digital(items) = &b.body else { panic!() };
        assert!(matches!(&items[0].kind, DigitalItemKind::Generation(g) if matches!(g.kind, GenerationKind::For { .. })));
        let DigitalItemKind::Generation(g) = &items[1].kind else { panic!() };
        let GenerationKind::If { then, else_, .. } = &g.kind else { panic!() };
        assert!(matches!(then[0].kind, DigitalItemKind::Reaction(_)));
        assert!(matches!(&**else_.as_ref().unwrap(), GenerationElse::Block(_)));

        // A commit at any depth of a reaction (B.3.4 rule 2).
        let ItemKind::Behavior(_) =
            &ParsedSource::only_item("digital for M { on e { if a { match x { _ => { q <- 1; } } } } }").kind
        else {
            panic!()
        };

        // ---- attr_derivative, attr_derive, attr_link; call and method_call with named arguments ----
        let item = ParsedSource::only_item("#[derivative(df_dx, df_dy)] extern \"C\" fn f(x: f64, y: f64) -> f64;");
        let AttributeInput::List(args) = &item.meta.attributes[0].input else { panic!() };
        assert_eq!(args.len(), 2);
        assert!(matches!(&item.kind, ItemKind::Fn(f) if f.abi.is_some() && f.body.is_none()));
        let item = ParsedSource::only_item("#[derive(Repr, Clone)] struct S;");
        assert!(matches!(&item.meta.attributes[0].input, AttributeInput::List(a) if a.len() == 2));
        let item = ParsedSource::only_item("#[link(\"x.osdi\", model = \"bsim4\")] extern \"osdi\" module B() { w: f64; }");
        let AttributeInput::List(args) = &item.meta.attributes[0].input else { panic!() };
        assert!(matches!(&args[0], AttributeArgument::Literal(_)) && matches!(&args[1], AttributeArgument::NameValue(n, _) if n.name == "model"));
        let SyntaxExpressionKind::Call { arguments: args, .. } = &ParsedSource::expression("f(1, 2, w: 3, l: 4)").kind else { panic!() };
        assert_eq!(args.iter().filter(|a| a.name.is_some()).count(), 2);
        let SyntaxExpressionKind::MethodCall { method, arguments: args, .. } = &ParsedSource::expression("x.scale(2, by: 3)").kind else { panic!() };
        assert_eq!((method.name.as_str(), args.len(), args[1].name.is_some()), ("scale", 2, true));

        // ---- emit and include_str (calls) ----
        let src = "emit(\"sim\", finish: true, code: 3)";
        let e = ParsedSource::expression(src);
        let SyntaxExpressionKind::Call { arguments: args, .. } = &e.kind else { panic!("{:?}", e.kind) };
        assert_eq!(args.iter().map(|a| a.name.as_ref().map(|n| n.name.as_str())).collect::<Vec<_>>(), [None, Some("finish"), Some("code")]);
        assert_eq!(SyntaxReading::text(src, &e.span), src);
        assert!(matches!(ParsedSource::expression("emit(\"sim\", a: 1,)").kind, SyntaxExpressionKind::Call { .. }));
        // An `emit` statement inside a behavior block.
        let ItemKind::Behavior(b) = &ParsedSource::only_item("analog for M { emit(\"x\", a: 1); }").kind else { panic!() };
        let BehaviorBody::Analog(stmts) = &b.body else { panic!() };
        assert!(matches!(&stmts[0].kind, SyntaxStatementKind::Expression { expression: SyntaxExpression { kind: SyntaxExpressionKind::Call { .. }, .. }, semi: true }));
        let src = "const A: str = include_str(\"a.txt\");";
        let ItemKind::Const(c) = &ParsedSource::only_item(src).kind else { panic!() };
        let value = c.value.as_ref().unwrap();
        assert!(matches!(&value.kind, SyntaxExpressionKind::Call { arguments: args, .. } if matches!(&args[..], [arg] if matches!(&arg.value.kind, SyntaxExpressionKind::Literal(l) if l.kind == LiteralKind::Str { text: "a.txt".into(), raw_hash_count: None }))));
        assert_eq!(SyntaxReading::text(src, &value.span), "include_str(\"a.txt\")");
    }

    /// B.3's remaining productions: each node's span covers exactly its text.
    fn spans_of_instances_calls_places_names_and_attributes() {
        // ---- sigtype ----
        for src in ["flip Stream<T>", "[flip Stream<T>; N]", "[[Electrical; 2]; 3]", "Option<Electrical>"] {
            assert_eq!(SyntaxReading::text(src, &ParsedSource::value_type(src).span), src);
        }
        let src = "[flip Stream<T>; N]";
        let t = ParsedSource::value_type(src);
        let SyntaxTypeKind::Array { element: elem, len } = &t.kind else { panic!() };
        assert_eq!((SyntaxReading::text(src, &elem.span), SyntaxReading::text(src, &len.span)), ("flip Stream<T>", "N"));

        // ---- instance: call with a param block, callee, call, arguments ----
        let src = "let u = Resistor(a, gnd) { r: 1k, tc1: 0.1 };";
        let ModuleItemKind::Let { value, .. } = &ParsedSource::module_item(src).kind else { panic!() };
        assert_eq!(SyntaxReading::text(src, &value.span), "Resistor(a, gnd) { r: 1k, tc1: 0.1 }");
        let SyntaxExpressionKind::Call { callee, arguments: args, params } = &value.kind else { panic!() };
        assert_eq!(SyntaxReading::text(src, &callee.span), "Resistor");
        assert_eq!(args.iter().map(|a| SyntaxReading::text(src, &a.span)).collect::<Vec<_>>(), ["a", "gnd"]);
        let fields = params.as_ref().unwrap();
        assert_eq!(fields.iter().map(|f| SyntaxReading::text(src, &f.span)).collect::<Vec<_>>(), ["r: 1k", "tc1: 0.1"]);
        assert_eq!(fields.iter().map(|f| SyntaxReading::text(src, &f.name.span)).collect::<Vec<_>>(), ["r", "tc1"]);
        let src = "Nch::<2>(d, g, s, b, w: 1u)";
        let e = ParsedSource::expression(src);
        assert_eq!(SyntaxReading::text(src, &e.span), src);
        let SyntaxExpressionKind::Call { callee, arguments: args, .. } = &e.kind else { panic!() };
        assert_eq!(SyntaxReading::text(src, &callee.span), "Nch::<2>");
        assert_eq!(SyntaxReading::text(src, &args[4].span), "w: 1u");
        assert_eq!(SyntaxReading::text(src, &args[4].name.as_ref().unwrap().span), "w");
        assert_eq!(SyntaxReading::text(src, &args[4].value.span), "1u");
        // callee: a call, a parenthesized expression.
        let src = "nch(0.13u, 2u)(d, g, s, b)";
        let e = ParsedSource::expression(src);
        assert_eq!(SyntaxReading::text(src, &e.span), src);
        let SyntaxExpressionKind::Call { callee, .. } = &e.kind else { panic!() };
        assert_eq!(SyntaxReading::text(src, &callee.span), "nch(0.13u, 2u)");
        let src = "(pick)(x)";
        let SyntaxExpressionKind::Call { callee, arguments: args, .. } = &ParsedSource::expression(src).kind else { panic!() };
        assert_eq!((SyntaxReading::text(src, &callee.span), SyntaxReading::text(src, &args[0].span)), ("(pick)", "x"));

        // ---- method_call ----
        let src = "x.scale(2, by: 3)";
        let e = ParsedSource::expression(src);
        assert_eq!(SyntaxReading::text(src, &e.span), src);
        let SyntaxExpressionKind::MethodCall { receiver: recv, method, arguments: args, .. } = &e.kind else { panic!() };
        assert_eq!(SyntaxReading::text(src, &recv.span), "x");
        assert_eq!(SyntaxReading::text(src, &method.span), "scale");
        assert_eq!(args.iter().map(|a| SyntaxReading::text(src, &a.span)).collect::<Vec<_>>(), ["2", "by: 3"]);
        let src = "a.b().c::<T>(1)";
        let SyntaxExpressionKind::MethodCall { receiver: recv, generics, .. } = &ParsedSource::expression(src).kind else { panic!() };
        assert_eq!(SyntaxReading::text(src, &recv.span), "a.b()");
        assert!(generics.is_some());

        // ---- names: `analog<N, M> for ...` ----
        let src = "analog<N, M> for Urc<N, M> { i(a, b) +> 1.0; }";
        let ItemKind::Behavior(b) = &ParsedSource::only_item(src).kind else { panic!() };
        assert_eq!(b.names.iter().map(|n| SyntaxReading::text(src, &n.span)).collect::<Vec<_>>(), ["N", "M"]);
        assert_eq!(SyntaxReading::text(src, &b.target.span), "Urc<N, M>");

        // ---- place: path, index and field steps ----
        for place_src in ["st", "st.n", "sh[3]", "bus[i].data", "a::b[0][1].c"] {
            let src = format!("{place_src} = y;");
            let ModuleItemKind::Definition { place, .. } = &ParsedSource::module_item(&src).kind else { panic!() };
            assert_eq!(SyntaxReading::text(&src, &place.span), place_src);
        }
        let src = "bus[i].data = y;";
        let ModuleItemKind::Definition { place, .. } = &ParsedSource::module_item(src).kind else { panic!() };
        let SyntaxExpressionKind::Field { expression: base, name } = &place.kind else { panic!() };
        assert_eq!((SyntaxReading::text(src, &base.span), SyntaxReading::text(src, &name.span)), ("bus[i]", "data"));

        // ---- attr_derivative, attr_derive, attr_link ----
        for (src, attr_text, args) in [
            ("#[derivative(df_dx, df_dy)] extern \"C\" fn f(x: f64, y: f64) -> f64;", "#[derivative(df_dx, df_dy)]", vec!["df_dx", "df_dy"]),
            ("#[derive(Repr, Clone)] struct S;", "#[derive(Repr, Clone)]", vec!["Repr", "Clone"]),
            (
                "#[link(\"x.osdi\", model = \"bsim4\")] extern \"osdi\" module B() { w: f64; }",
                "#[link(\"x.osdi\", model = \"bsim4\")]",
                vec!["\"x.osdi\"", "model = \"bsim4\""],
            ),
        ] {
            let item = ParsedSource::only_item(src);
            let attr = &item.meta.attributes[0];
            assert_eq!(SyntaxReading::text(src, &attr.span), attr_text);
            assert_eq!(SyntaxReading::text(src, &attr.path.span), &attr_text[2..attr_text.find('(').unwrap()]);
            let AttributeInput::List(list) = &attr.input else { panic!() };
            let shown: Vec<&str> = list
                .iter()
                .map(|a| match a {
                    AttributeArgument::Path(p) => SyntaxReading::text(src, &p.span),
                    AttributeArgument::Literal(l) => SyntaxReading::text(src, &l.span),
                    AttributeArgument::NameValue(n, l) => &src[n.span.0.start..l.span.0.end],
                })
                .collect();
            assert_eq!(shown, args, "{src}");
        }
        let src = "#[doc = \"x\"] pub nature N;";
        let item = ParsedSource::only_item(src);
        assert_eq!(SyntaxReading::text(src, &item.meta.attributes[0].span), "#[doc = \"x\"]");
    }
}

#[test]
fn inherited_rust_forms_parse() {
    // ---- types ----
    // Paths and generic arguments (types, literals, braced const blocks).
    SyntaxReading::assert_path_type(&ParsedSource::value_type("f64"), &["f64"]);
    SyntaxReading::assert_path_type(&ParsedSource::value_type("Self::WIDTH"), &["Self", "WIDTH"]);
    SyntaxReading::assert_path_type(&ParsedSource::value_type("crate::a::B"), &["crate", "a", "B"]);
    let bit = ParsedSource::value_type("Bit<u8>");
    SyntaxReading::assert_path_type(&bit, &["Bit"]);
    assert!(matches!(&SyntaxReading::angle_arguments(&bit)[0], GenericArgument::Type(t) if matches!(&t.kind, SyntaxTypeKind::Path(_))));
    let uint = ParsedSource::value_type("UInt<{N}>");
    assert!(matches!(&SyntaxReading::angle_arguments(&uint)[0], GenericArgument::Const(SyntaxExpression { kind: SyntaxExpressionKind::Block(_), .. })));
    let lit_arg = ParsedSource::value_type("Foo<3, true>");
    assert!(matches!(&SyntaxReading::angle_arguments(&lit_arg)[0], GenericArgument::Const(SyntaxExpression { kind: SyntaxExpressionKind::Literal(_), .. })));
    assert_eq!(SyntaxReading::angle_arguments(&lit_arg).len(), 2);
    // Nested generics close with two separate `>` tokens.
    let nested = ParsedSource::value_type("Vec<Vec<T>>");
    let GenericArgument::Type(inner) = &SyntaxReading::angle_arguments(&nested)[0] else { panic!() };
    SyntaxReading::assert_path_type(inner, &["Vec"]);
    // Trailing comma in generic arguments.
    assert_eq!(SyntaxReading::angle_arguments(&ParsedSource::value_type("Map<K, V,>")).len(), 2);

    // Arrays, slices, tuples, unit, parenthesized, references, `_`.
    assert!(matches!(ParsedSource::value_type("[Bit; 8]").kind, SyntaxTypeKind::Array { .. }));
    assert!(matches!(ParsedSource::value_type("[(f64, f64); N]").kind, SyntaxTypeKind::Array { .. }));
    assert!(matches!(ParsedSource::value_type("[bool; Self::WIDTH]").kind, SyntaxTypeKind::Array { .. }));
    assert!(matches!(&ParsedSource::value_type("(f64, f64)").kind, SyntaxTypeKind::Tuple(v) if v.len() == 2));
    assert!(matches!(&ParsedSource::value_type("(T,)").kind, SyntaxTypeKind::Tuple(v) if v.len() == 1));
    assert!(matches!(&ParsedSource::value_type("()").kind, SyntaxTypeKind::Tuple(v) if v.is_empty()));
    SyntaxReading::assert_path_type(&ParsedSource::value_type("(T)"), &["T"]);
    assert!(matches!(ParsedSource::value_type("_").kind, SyntaxTypeKind::Infer));

    // `flip` reverses a bundle type; it nests inside arrays (`sigtype`).
    assert!(matches!(&ParsedSource::value_type("flip Stream<T>").kind, SyntaxTypeKind::Flip(t) if matches!(t.kind, SyntaxTypeKind::Path(_))));
    let flipped_array = ParsedSource::value_type("[flip Stream<T>; N]");
    let SyntaxTypeKind::Array { element: elem, .. } = &flipped_array.kind else { panic!() };
    assert!(matches!(elem.kind, SyntaxTypeKind::Flip(_)));

    // Spans cover the text exactly.
    assert_eq!(ParsedSource::value_type("Bit<u8>").span.0, Span::new(0, 7));
    assert_eq!(ParsedSource::value_type("[Bit; 8]").span.0, Span::new(0, 8));
    assert_eq!(ParsedSource::value_type("flip Stream<T>").span.0, Span::new(0, 14));

    // ---- generics and bounds ----
    let (g, diags) = GenericsGrammar::parse("<T: Repr = bool, const N: u32, C: Fn(Cell), U: A + B>");
    assert!(diags.is_empty(), "{diags:?}");
    let g = g.unwrap();
    assert_eq!(g.params.len(), 4);
    assert!(matches!(&g.params[0].kind, GenericParamKind::Type { bounds, default: Some(_) } if bounds.len() == 1));
    assert!(matches!(&g.params[1].kind, GenericParamKind::Const { default: None, .. }));
    let GenericParamKind::Type { bounds, .. } = &g.params[2].kind else { panic!() };
    assert!(matches!(
        bounds[0].segments[0].arguments,
        Some(GenericArguments::Parenthesized { ref inputs, output: None, .. }) if inputs.len() == 1
    ));
    assert!(matches!(&g.params[3].kind, GenericParamKind::Type { bounds, default: None } if bounds.len() == 2));
    assert_eq!(g.span.0, Span::new(0, 53));

    // ---- patterns ----
    assert!(matches!(ParsedSource::pattern("_").kind, SyntaxPatternKind::Wild));
    assert!(matches!(&ParsedSource::pattern("x").kind, SyntaxPatternKind::Identifier { sub: None, .. }));
    assert!(matches!(&ParsedSource::pattern("x @ 1..=5").kind, SyntaxPatternKind::Identifier { sub: Some(_), .. }));
    assert!(matches!(&ParsedSource::pattern("Phase::Liquid").kind, SyntaxPatternKind::Path(p) if SyntaxReading::path_names(p) == ["Phase", "Liquid"]));
    assert!(matches!(&ParsedSource::pattern("Some(x)").kind, SyntaxPatternKind::TupleStruct { patterns: pats, .. } if pats.len() == 1));
    assert!(matches!(&ParsedSource::pattern("Data { n }").kind, SyntaxPatternKind::Struct { fields, rest: false, .. } if fields.len() == 1 && fields[0].pattern.is_none()));
    assert!(matches!(&ParsedSource::pattern("P { x: 0, .. }").kind, SyntaxPatternKind::Struct { fields, rest: true, .. } if fields.len() == 1 && fields[0].pattern.is_some()));
    assert!(matches!(&ParsedSource::pattern("(a, b)").kind, SyntaxPatternKind::Tuple(v) if v.len() == 2));
    assert!(matches!(&ParsedSource::pattern("()").kind, SyntaxPatternKind::Tuple(v) if v.is_empty()));
    assert!(matches!(ParsedSource::pattern("(a)").kind, SyntaxPatternKind::Identifier { .. }));
    assert!(matches!(&ParsedSource::pattern("[a, b, ..]").kind, SyntaxPatternKind::Array(v) if v.len() == 3 && matches!(v[2].kind, SyntaxPatternKind::Rest)));
    // Alternatives, including nested in a tuple (spec: `(None, y) | (y, None)`).
    assert!(matches!(&ParsedSource::pattern("(None, y) | (y, None)").kind, SyntaxPatternKind::Or(v) if v.len() == 2));
    // Literals: integers, negative, strings, bools.
    assert!(matches!(&ParsedSource::pattern("0").kind, SyntaxPatternKind::Literal(_)));
    assert!(matches!(&ParsedSource::pattern("-1").kind, SyntaxPatternKind::Literal(e) if matches!(e.kind, SyntaxExpressionKind::Unary { op: SyntaxUnaryOperator::Neg, .. })));
    assert!(matches!(&ParsedSource::pattern("\"s\"").kind, SyntaxPatternKind::Literal(_)));
    assert!(matches!(&ParsedSource::pattern("true").kind, SyntaxPatternKind::Literal(e) if matches!(&e.kind, SyntaxExpressionKind::Literal(Literal { kind: LiteralKind::Bool(true), .. }))));
    // Ranges.
    assert!(matches!(&ParsedSource::pattern("0..=9").kind, SyntaxPatternKind::Range { inclusive: true, low: Some(_), high: Some(_) }));
    assert!(matches!(&ParsedSource::pattern("0b00..=0b11").kind, SyntaxPatternKind::Range { inclusive: true, .. }));
    assert!(matches!(&ParsedSource::pattern("..=9").kind, SyntaxPatternKind::Range { low: None, high: Some(_), inclusive: true }));
    assert!(matches!(&ParsedSource::pattern("0..").kind, SyntaxPatternKind::Range { low: Some(_), high: None, inclusive: false }));
    assert!(matches!(&ParsedSource::pattern("A..=B").kind, SyntaxPatternKind::Range { .. }));
    // Spans.
    assert_eq!(ParsedSource::pattern("Some(x)").span.0, Span::new(0, 7));
    assert_eq!(ParsedSource::pattern("(None, y) | (y, None)").span.0, Span::new(0, 21));

    // ---- inherited lexical forms ----
    // Raw strings (`r"..."`, `r#"..."#`) are string literals; the AST keeps the
    // value, a backslash or quote inside it escaped.
    let raw = ParsedSource::expression(r##"r#"a "b" \c"#"##);
    assert!(matches!(&raw.kind, SyntaxExpressionKind::Literal(Literal { kind: LiteralKind::Str { text: s, raw_hash_count: Some(1) }, .. }) if s == r#"a \"b\" \\c"#), "{raw:?}");
    assert_eq!(raw.span.0, Span::new(0, 13));
    assert!(matches!(&ParsedSource::expression(r#"r"x""#).kind, SyntaxExpressionKind::Literal(Literal { kind: LiteralKind::Str { text: s, raw_hash_count: Some(0) }, .. }) if s == "x"));
    // `1.` is a float; `1..2`, `1.max(2)` and `t.0.1` keep their meaning.
    assert!(matches!(&ParsedSource::expression("1.").kind, SyntaxExpressionKind::Literal(Literal { kind: LiteralKind::Float { raw, .. }, .. }) if raw == "1."));
    assert!(matches!(&ParsedSource::expression("1. + 2.5").kind, SyntaxExpressionKind::Binary { .. }));
    assert!(matches!(&ParsedSource::expression("1..2").kind, SyntaxExpressionKind::Range { .. }));
    assert!(matches!(&ParsedSource::expression("1.max(2)").kind, SyntaxExpressionKind::MethodCall { .. }));
    assert!(matches!(&ParsedSource::expression("t.0.1").kind, SyntaxExpressionKind::Field { .. }));
    // Non-ASCII identifiers (Rust's `XID_Start` / `XID_Continue`).
    let f = ParsedSource::file("fn café(µ: f64) -> f64 { let π = µ; π }");
    let ItemKind::Fn(decl) = &f.items[0].kind else { panic!() };
    assert_eq!(decl.name.name, "café");
    // A leading byte order mark is skipped; spans stay in source bytes.
    let f = ParsedSource::file("\u{FEFF}fn f() {}");
    assert_eq!(f.items[0].span.0, Span::new(3, 12));
    // `let ... else`.
    let b = ParsedSource::block("{ let Some(x) = o else { return 0; }; x }");
    let SyntaxStatementKind::Let { else_: Some(diverge), initial_value: Some(_), .. } = &b.statements[0].kind else { panic!("{:?}", b.statements[0]) };
    assert_eq!(diverge.statements.len(), 1);
    assert!(matches!(&ParsedSource::block("{ let x = 1; }").statements[0].kind, SyntaxStatementKind::Let { else_: None, .. }));
}

#[test]
fn inherited_rust_forms_parse_expressions() {
    // ---- precedence, Rust's ----
    let e = ParsedSource::expression("1 + 2 * 3");
    let (l, r) = SyntaxReading::binary(&e, BinaryOperator::Add);
    assert!(SyntaxReading::is_integer(l, "1"));
    SyntaxReading::binary(r, BinaryOperator::Mul);
    assert_eq!(e.span.0, Span::new(0, 9));
    // `&` binds tighter than `==`; `as` tighter than `*`; `||` loosest.
    let e = ParsedSource::expression("(byte >> 7) & 1 == 1");
    let (l, _) = SyntaxReading::binary(&e, BinaryOperator::Eq);
    SyntaxReading::binary(l, BinaryOperator::BitAnd);
    let e = ParsedSource::expression("k as f64 * half");
    let (l, _) = SyntaxReading::binary(&e, BinaryOperator::Mul);
    assert!(matches!(l.kind, SyntaxExpressionKind::Cast { .. }));
    let e = ParsedSource::expression("a || b && c == d");
    let (_, r) = SyntaxReading::binary(&e, BinaryOperator::Or);
    let (_, r) = SyntaxReading::binary(r, BinaryOperator::And);
    SyntaxReading::binary(r, BinaryOperator::Eq);
    // Unary binds tighter than a cast: `-x as f64` is `(-x) as f64`.
    let e = ParsedSource::expression("-x as f64");
    let SyntaxExpressionKind::Cast { expression: inner, .. } = &e.kind else { panic!("{e:?}") };
    assert!(matches!(inner.kind, SyntaxExpressionKind::Unary { op: SyntaxUnaryOperator::Neg, .. }));
    assert!(matches!(ParsedSource::expression("!clk").kind, SyntaxExpressionKind::Unary { op: SyntaxUnaryOperator::Not, .. }));
    // The `>` family: `>>`, `>=`, `>`, `>>=` from touching `>` tokens.
    SyntaxReading::binary(&ParsedSource::expression("a >> b"), BinaryOperator::Shr);
    SyntaxReading::binary(&ParsedSource::expression("a >= b"), BinaryOperator::GreaterEqual);
    SyntaxReading::binary(&ParsedSource::expression("a > b"), BinaryOperator::GreaterThan);
    SyntaxReading::binary(&ParsedSource::expression("a <= b"), BinaryOperator::LessEqual);
    SyntaxReading::binary(&ParsedSource::expression("a << b"), BinaryOperator::Shl);
    assert!(matches!(ParsedSource::expression("a >>= 1").kind, SyntaxExpressionKind::Assign { op: Some(BinaryOperator::Shr), .. }));
    // Assignment, compound assignment, right associative.
    assert!(matches!(ParsedSource::expression("a = b").kind, SyntaxExpressionKind::Assign { op: None, .. }));
    assert!(matches!(ParsedSource::expression("s += 1").kind, SyntaxExpressionKind::Assign { op: Some(BinaryOperator::Add), .. }));
    let SyntaxExpressionKind::Assign { right: rhs, .. } = &ParsedSource::expression("a = b = c").kind else { panic!() };
    assert!(matches!(rhs.kind, SyntaxExpressionKind::Assign { .. }));
    // Ranges.
    assert!(matches!(ParsedSource::expression("0..7").kind, SyntaxExpressionKind::Range { low: Some(_), high: Some(_), inclusive: false }));
    assert!(matches!(ParsedSource::expression("0..=ROWS").kind, SyntaxExpressionKind::Range { inclusive: true, .. }));
    assert!(matches!(ParsedSource::expression("..4").kind, SyntaxExpressionKind::Range { low: None, high: Some(_), .. }));

    // ---- literals, paths, tuples, arrays ----
    assert!(matches!(ParsedSource::expression("true").kind, SyntaxExpressionKind::Literal(Literal { kind: LiteralKind::Bool(true), .. })));
    assert!(matches!(ParsedSource::expression("2.2u").kind, SyntaxExpressionKind::Literal(Literal { kind: LiteralKind::Float { raw, .. }, .. }) if raw == "2.2u"));
    assert!(matches!(ParsedSource::expression("Phase::Liquid").kind, SyntaxExpressionKind::Path(_)));
    assert!(matches!(ParsedSource::expression("(a)").kind, SyntaxExpressionKind::Parenthesized(_)));
    assert!(matches!(&ParsedSource::expression("(a, b)").kind, SyntaxExpressionKind::Tuple(v) if v.len() == 2));
    assert!(matches!(&ParsedSource::expression("()").kind, SyntaxExpressionKind::Tuple(v) if v.is_empty()));
    assert!(matches!(&ParsedSource::expression("[a, b]").kind, SyntaxExpressionKind::Array(v) if v.len() == 2));
    assert!(matches!(&ParsedSource::expression("[]").kind, SyntaxExpressionKind::Array(v) if v.is_empty()));
    assert!(matches!(ParsedSource::expression("[0; 4]").kind, SyntaxExpressionKind::ArrayRepeat { .. }));

    // ---- calls: positional, named, turbofish, instances, templates ----
    let SyntaxExpressionKind::Call { arguments: args, params: None, .. } = &ParsedSource::expression("idt(x, 1.0, reset: rst)").kind else { panic!() };
    assert_eq!(args.len(), 3);
    assert!(args[0].name.is_none() && args[1].name.is_none());
    assert_eq!(args[2].name.as_ref().map(|n| n.name.as_str()), Some("reset"));
    let SyntaxExpressionKind::Call { callee, .. } = &ParsedSource::expression("idt::<Heat>(pwr(t), 0.0, reset: ph != Phase::Boiling)").kind else { panic!() };
    let SyntaxExpressionKind::Path(p) = &callee.kind else { panic!() };
    assert!(matches!(&p.segments[0].arguments, Some(GenericArguments::Angle { after_double_colon: true, .. })));
    // An instance: a call followed by a param block; the callee may be a call.
    let SyntaxExpressionKind::Call { params: Some(params), .. } =
        &ParsedSource::expression("MemoryBank::<_, 64, 32>(wl, bl) { cell: Dram1T1C { cs: 30f } }").kind
    else {
        panic!()
    };
    assert_eq!(params.len(), 1);
    assert!(matches!(params[0].value.kind, SyntaxExpressionKind::Struct { .. }));
    let SyntaxExpressionKind::Call { callee, .. } = &ParsedSource::expression("nch(0.13u, 2u)(d, g, s, b)").kind else { panic!() };
    assert!(matches!(callee.kind, SyntaxExpressionKind::Call { .. }));
    // A struct expression or template, with and without fields.
    assert!(matches!(&ParsedSource::expression("Cell { wl: wl[r], bl: bl[c] }").kind, SyntaxExpressionKind::Struct { fields, .. } if fields.len() == 2));
    assert!(matches!(&ParsedSource::expression("Dram1T1C { cs: 30f }").kind, SyntaxExpressionKind::Struct { .. }));
    // Method calls, fields, tuple indexes, indexing, `?`.
    assert!(matches!(&ParsedSource::expression("x.known().unwrap_or(d)").kind, SyntaxExpressionKind::MethodCall { method, .. } if method.name == "unwrap_or"));
    assert!(matches!(&ParsedSource::expression("self.p").kind, SyntaxExpressionKind::Field { name, .. } if name.name == "p"));
    assert!(matches!(&ParsedSource::expression("t.0").kind, SyntaxExpressionKind::Field { name, .. } if name.name == "0"));
    assert!(matches!(ParsedSource::expression("sh[k + 1]").kind, SyntaxExpressionKind::Index { .. }));
    assert!(matches!(ParsedSource::expression("self.level(k)?").kind, SyntaxExpressionKind::Try(_)));
    let SyntaxExpressionKind::MethodCall { generics: Some(_), .. } = &ParsedSource::expression("it.collect::<Vec<_>>()").kind else { panic!() };

    // ---- closures ----
    let SyntaxExpressionKind::Closure { params, .. } = &ParsedSource::expression("|new, old| deltalim(new, old, 1.0)").kind else { panic!() };
    assert_eq!(params.len(), 2);
    assert!(matches!(&ParsedSource::expression("|x: f64| -> f64 { x }").kind, SyntaxExpressionKind::Closure { return_type: Some(_), .. }));
    assert!(matches!(&ParsedSource::expression("|| 0").kind, SyntaxExpressionKind::Closure { params, .. } if params.is_empty()));
    // A closure passed to a method, holding a `match` with or-patterns.
    ParsedSource::expression("d.iter().fold(None, |a, x| match (a, x) { (None, y) | (y, None) => y, _ => Some(0) })");

    // ---- control flow ----
    let e = ParsedSource::expression("if l < 0.18u { 0.42 } else if l < 1u { 0.45 } else { 0.47 }");
    let SyntaxExpressionKind::If { else_: Some(e1), .. } = &e.kind else { panic!() };
    let SyntaxExpressionKind::If { else_: Some(e2), .. } = &e1.kind else { panic!() };
    assert!(matches!(e2.kind, SyntaxExpressionKind::Block(_)));
    assert!(matches!(ParsedSource::expression("if let Some(x) = y { x } else { 0 }").kind, SyntaxExpressionKind::If { .. }));
    let e = ParsedSource::expression("match k { 0 => { a } 16 => b, _ if k % 2 == 1 => c, _ => d }");
    let SyntaxExpressionKind::Match { arms, .. } = &e.kind else { panic!() };
    assert_eq!(arms.len(), 4);
    assert!(arms[2].guard.is_some() && arms[0].guard.is_none());
    assert!(matches!(ParsedSource::expression("while i < 3 { i += 1; }").kind, SyntaxExpressionKind::While { .. }));
    assert!(matches!(ParsedSource::expression("loop { break; }").kind, SyntaxExpressionKind::Loop { .. }));
    assert!(matches!(ParsedSource::expression("for r in 0..ROWS { f(r); }").kind, SyntaxExpressionKind::For { .. }));
    assert!(matches!(ParsedSource::expression("{ let x = 1; x + 1 }").kind, SyntaxExpressionKind::Block(_)));
    assert!(matches!(ParsedSource::expression("return x").kind, SyntaxExpressionKind::Return(Some(_))));
    // A condition does not take a struct literal: `x { .. }` is the block.
    let SyntaxExpressionKind::If { condition: cond, then, .. } = &ParsedSource::expression("if flag { 1 } else { 2 }").kind else { panic!() };
    assert!(SyntaxReading::is_path(cond, "flag"));
    assert_eq!(then.statements.len(), 1);

    // ---- the library functions that were `!` forms ----
    let SyntaxExpressionKind::Call { arguments: args, .. } = &ParsedSource::expression("emit(\"sim\", finish: true, msg: msg)").kind else { panic!() };
    assert_eq!(args.len(), 3);
    assert!(matches!(&ParsedSource::expression("include_str(\"diode_iv.tbl\")").kind, SyntaxExpressionKind::Call { .. }));

    // ---- statements ----
    let b = ParsedSource::block("{ let (a, b) = (1, 2); let s: i2 = state; s += 1; bound_step(t / 50.0); s }");
    assert_eq!(b.statements.len(), 5);
    assert!(matches!(&b.statements[0].kind, SyntaxStatementKind::Let { initial_value: Some(_), value_type: None, .. }));
    assert!(matches!(&b.statements[1].kind, SyntaxStatementKind::Let { value_type: Some(_), .. }));
    assert!(matches!(&b.statements[2].kind, SyntaxStatementKind::Expression { semi: true, .. }));
    assert!(matches!(&b.statements[4].kind, SyntaxStatementKind::Expression { semi: false, .. }));
    // A block-like statement needs no `;` and does not swallow what follows.
    let b = ParsedSource::block("{ if a { f(); } g(); }");
    assert_eq!(b.statements.len(), 2);
    assert!(matches!(&b.statements[0].kind, SyntaxStatementKind::Expression { semi: false, .. }));
    assert_eq!(ParsedSource::block("{ ; }").statements.len(), 1);
    assert_eq!(ParsedSource::block("{}").span.0, Span::new(0, 2));
    // Spans: a statement covers its text including the `;`.
    let b = ParsedSource::block("{ let x = 1; }");
    assert_eq!(b.statements[0].span.0, Span::new(2, 12));
    assert_eq!(b.span.0, Span::new(0, 14));

    // ---- types holding expressions ----
    let t = ParsedSource::value_type("UInt<{N + 1}>");
    assert!(matches!(&SyntaxReading::angle_arguments(&t)[0], GenericArgument::Const(SyntaxExpression { kind: SyntaxExpressionKind::Block(_), .. })));
    assert!(matches!(ParsedSource::value_type("[Bit; N + 1]").kind, SyntaxTypeKind::Array { .. }));
}

#[test]
fn contribution_commit_at_any_depth() {
    // Top level.
    let b = ParsedSource::block("{ i(p, n) +> v(p, n) / r; }");
    assert!(matches!(&b.statements[0].kind, SyntaxStatementKind::Contribution { .. }));
    assert_eq!(b.statements[0].span.0, Span::new(2, 25));
    let b = ParsedSource::block("{ q <- d; }");
    assert!(matches!(&b.statements[0].kind, SyntaxStatementKind::Commit { after: None, .. }));
    // `after` belongs to the commit; the expression stops in front of it.
    let b = ParsedSource::block("{ clk <- !clk after period / 2.0 + j; }");
    let SyntaxStatementKind::Commit { value, after: Some(after), .. } = &b.statements[0].kind else { panic!() };
    assert!(matches!(value.kind, SyntaxExpressionKind::Unary { op: SyntaxUnaryOperator::Not, .. }));
    SyntaxReading::binary(after, BinaryOperator::Add);
    // Places: a carrier, an element, a field.
    let b = ParsedSource::block("{ st.n <- 1; sh[3] <- x; sh[7] <- rx; }");
    assert_eq!(SyntaxReading::count_statements(&b), (0, 3));
    let SyntaxStatementKind::Commit { place, .. } = &b.statements[0].kind else { panic!() };
    assert!(matches!(place.kind, SyntaxExpressionKind::Field { .. }));
    let SyntaxStatementKind::Commit { place, .. } = &b.statements[1].kind else { panic!() };
    assert!(matches!(place.kind, SyntaxExpressionKind::Index { .. }));
    // Under `if` / `else`.
    let b = ParsedSource::block("{ if ctl.high() { v(a, b) +> 0.0; } else { i(a, b) +> 0.0; } }");
    assert_eq!(SyntaxReading::count_statements(&b), (2, 0));
    // Under `match` arms with a block body.
    let b = ParsedSource::block(
        "{ match ph { Phase::Liquid => { pwr(t) +> ddt(m * cl * temp(t)); } \
           Phase::Boiling => { temp(t) +> tb; } \
           Phase::Vapor => { pwr(t) +> ddt(m * cv * temp(t)); } } }",
    );
    assert_eq!(SyntaxReading::count_statements(&b), (3, 0));
    // Under `for`, and nested several levels deep, commits as well.
    let b = ParsedSource::block("{ for k in 0..7 { sh[k] <- sh[k + 1]; } }");
    assert_eq!(SyntaxReading::count_statements(&b), (0, 1));
    let b = ParsedSource::block("{ if a { for k in 0..3 { match k { 0 => { x +> 1.0; } _ => { y <- 2; } } } } }");
    assert_eq!(SyntaxReading::count_statements(&b), (1, 1));
    // `while`, `loop` and a plain nested block.
    let b = ParsedSource::block("{ while c { x +> 1.0; } loop { y <- 1; } { z +> 2.0; } }");
    assert_eq!(SyntaxReading::count_statements(&b), (2, 1));
}

#[test]
fn unknown_is_an_ordinary_name() {
    // explicit-unknowns EU-02: `Unknown` is no literal and no reserved name; the parser takes it wherever an
    // identifier goes (the checker finds nothing by that name: `E0161`), and raises no `E0908`.
    assert!(matches!(&ParsedSource::expression("Unknown").kind, SyntaxExpressionKind::Path(_)));
    for src in [
        "fn Unknown() {}",
        "struct Unknown;",
        "enum E { Unknown }",
        "struct S { Unknown: u8 }",
        "const Unknown: u8 = 1;",
        "fn f(Unknown: u8) {}",
        "fn f() { let Unknown = 1; }",
        "fn f() { let (a, Unknown) = t; }",
        "fn f() { for Unknown in 0..3 {} }",
        "fn f() { let g = |Unknown| 1; }",
        "fn f() { let x = Unknown; g(Unknown, 1); }",
    ] {
        let r = SourceParser::parse(src);
        assert!(r.diagnostics.is_empty(), "{src:?}: {:?}", r.diagnostics);
    }
}

#[test]
fn a_struct_field_takes_an_initial_value_after_its_type() {
    // §7 rule 10: `out q: Bit = false` is the field default, an expression after the type; a field without one has none
    let ItemKind::Struct(s) = ParsedSource::only_item("struct Latch { out q: Bit<u8> = 1 + 2, in d: Bit }").kind else { panic!() };
    let Fields::Named(fields) = s.fields else { panic!("named fields") };
    assert!(matches!(&fields[0].initial_value, Some(SyntaxExpression { kind: SyntaxExpressionKind::Binary { .. }, .. })), "{:?}", fields[0].initial_value);
    assert!(fields[1].initial_value.is_none());
    // an `in` field takes one the same way (the consumer's start)
    let ItemKind::Struct(s) = ParsedSource::only_item("struct Hand { in ready: Bit = true }").kind else { panic!() };
    let Fields::Named(fields) = s.fields else { panic!("named fields") };
    assert!(matches!(&fields[0].initial_value, Some(SyntaxExpression { kind: SyntaxExpressionKind::Literal(_), .. })), "{:?}", fields[0].initial_value);
    assert!(piperine_language::msl::print::SyntaxPrinter::print(&SourceParser::parse("struct Hand { in ready: Bit = true }").file).contains("in ready: Bit = true"));
    // the printer writes it back, and reading that gives the same tree
    let printed = piperine_language::msl::print::SyntaxPrinter::print(&SourceParser::parse("struct Latch { out q: Bit<u8> = 1 + 2, in d: Bit }").file);
    assert!(printed.contains("out q: Bit<u8> = 1 + 2"), "{printed}");
    assert!(SourceParser::parse(&printed).diagnostics.is_empty(), "{printed}");
}

#[test]
fn inherited_rust_forms_parse_items() {
    // ---- fn ----
    let ItemKind::Fn(f) = ParsedSource::only_item("fn windup(u: f64, lo: f64, hi: f64) -> f64 { u.clamp(lo, hi) - u }").kind else { panic!() };
    assert_eq!(f.name.name, "windup");
    assert_eq!(f.params.len(), 3);
    assert!(f.return_type.is_some() && f.body.is_some() && f.abi.is_none());
    let item = ParsedSource::only_item("pub fn handshake(req: Bit, ack: Bit) -> Event { req.rise() && ack }");
    assert!(item.public);
    // A declaration without a body, `extern "C"`, generics, `where`, `self`.
    let ItemKind::Fn(f) = ParsedSource::only_item("pub fn pnjlim(new: f64, old: f64) -> f64;").kind else { panic!() };
    assert!(f.body.is_none());
    let ItemKind::Fn(f) = ParsedSource::only_item("extern \"C\" fn erfcx(x: f64) -> f64;").kind else { panic!() };
    assert!(matches!(&f.abi, Some(Literal { kind: LiteralKind::Str { text: s, .. }, .. }) if s == "C"));
    let ItemKind::Fn(f) = ParsedSource::only_item("fn f<const N: u32>(x: f64) -> f64 where N >= 1 { x }").kind else { panic!() };
    assert!(f.generics.is_some());
    let Some(SyntaxExpression { kind: SyntaxExpressionKind::Binary { op: BinaryOperator::GreaterEqual, .. }, .. }) = &f.where_ else { panic!("{:?}", f.where_) };
    let ItemKind::Fn(f) = ParsedSource::only_item("fn celsius(self) -> f64 { 1.0 }").kind else { panic!() };
    assert!(matches!(f.params[0], SyntaxFnParam::SelfValue(_)));
    // No trailing-comma requirement, and a trailing comma is fine.
    ParsedSource::file("fn f(a: u8,) {}");
    // ---- struct ----
    let ItemKind::Struct(s) = ParsedSource::only_item("struct Stream<T: Repr> { out valid: Bit, in ready: Bit, out data: Bit<T> }").kind else { panic!() };
    let Fields::Named(fields) = &s.fields else { panic!() };
    assert_eq!(fields.len(), 3);
    assert_eq!(fields[0].direction, Some(Direction::Out));
    assert_eq!(fields[1].direction, Some(Direction::In));
    assert!(matches!(ParsedSource::only_item("struct Wrap(u8, f64);").kind, ItemKind::Struct(StructDeclaration { fields: Fields::Tuple(v), .. }) if v.len() == 2));
    assert!(matches!(ParsedSource::only_item("struct U;").kind, ItemKind::Struct(StructDeclaration { fields: Fields::Unit, .. })));
    assert!(matches!(ParsedSource::only_item("struct Diff { p: Electrical, n: Electrical }").kind, ItemKind::Struct(_)));
    // ---- enum ----
    let ItemKind::Enum(e) = ParsedSource::only_item("enum Tx { Idle, Start, Data { n: u3 }, Stop }").kind else { panic!() };
    assert_eq!(e.variants.len(), 4);
    assert!(matches!(e.variants[2].fields, Fields::Named(_)));
    let ItemKind::Enum(e) = ParsedSource::only_item("enum Op { Add = 0b00, Sub = 0b01, }").kind else { panic!() };
    assert!(e.variants[0].discriminant.is_some());
    assert!(matches!(ParsedSource::only_item("enum Opt<T> { No, Yes(T) }").kind, ItemKind::Enum(EnumDeclaration { variants, .. }) if matches!(variants[1].fields, Fields::Tuple(_))));
    // ---- impl, trait ----
    let ItemKind::Impl(i) = ParsedSource::only_item("impl<T> Stream<T> { pub fn beat(self, clk: Bit) -> Event { clk.rise() && self.valid } }").kind else { panic!() };
    assert!(i.trait_.is_none() && i.generics.is_some() && i.items.len() == 1);
    assert!(i.items[0].public);
    let ItemKind::Impl(i) = ParsedSource::only_item("impl<T: Repr> Known for T {}").kind else { panic!() };
    assert_eq!(SyntaxReading::path_names(i.trait_.as_ref().unwrap()), ["Known"]);
    // An `impl` may hold `const` items (B.3.5 amendment 4).
    let ItemKind::Impl(i) = ParsedSource::only_item("impl Logic { pub const Z: Logic = Logic::z(); }").kind else { panic!() };
    assert!(matches!(i.items[0].kind, ImplItemKind::Const(_)));
    let ItemKind::Trait(t) = ParsedSource::only_item(
        "pub trait Repr: Copy { const WIDTH: u32; fn encode(self) -> [bool; Self::WIDTH]; fn known(self) -> Option<Self> { Some(self) } }",
    )
    .kind
    else {
        panic!()
    };
    assert_eq!(t.supertraits.len(), 1);
    assert_eq!(t.items.len(), 3);
    assert!(matches!(&t.items[0].kind, ImplItemKind::Const(ConstItem { value: None, .. })));
    // ---- const, use, mod ----
    let ItemKind::Const(c) = ParsedSource::only_item("const IV: [(f64, f64); 64] = parse_table(include_str(\"diode_iv.tbl\"));").kind else { panic!() };
    assert_eq!(c.name.name, "IV");
    let ItemKind::Use(u) = ParsedSource::only_item("use a::b::{c, d as e, f::*};").kind else { panic!() };
    assert_eq!(u.path.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    let UseKind::Group(g) = &u.kind else { panic!() };
    assert_eq!(g.len(), 3);
    assert!(matches!(&g[1].kind, UseKind::Simple { alias: Some(a) } if a.name == "e"));
    assert!(matches!(g[2].kind, UseKind::Glob));
    assert!(matches!(ParsedSource::only_item("use crate::prelude::*;").kind, ItemKind::Use(UseTree { kind: UseKind::Glob, .. })));
    let ItemKind::Mod(m) = ParsedSource::only_item("mod m { fn f() {} const X: u8 = 1; }").kind else { panic!() };
    assert_eq!(m.items.as_ref().map(Vec::len), Some(2));
    assert!(matches!(ParsedSource::only_item("mod ext;").kind, ItemKind::Mod(ModItem { items: None, .. })));
    // Items inside a block.
    let b = ParsedSource::block("{ const K: u8 = 1; fn g() {} let x = K; x }");
    assert!(matches!(b.statements[0].kind, SyntaxStatementKind::Item(_)) && matches!(b.statements[1].kind, SyntaxStatementKind::Item(_)));
    // Several items, in order; an empty file has none.
    assert_eq!(ParsedSource::file("fn a() {} fn b() {} struct C;").items.len(), 3);
    assert!(ParsedSource::file("").items.is_empty());
    assert!(ParsedSource::file("  // just a comment\n").items.is_empty());
    // The spec's closure-in-fn example, whole.
    ParsedSource::file("pub fn tri<T: Repr, const N: usize>(d: [Option<T>; N]) -> Option<T> {\n    d.iter().fold(None, |a, x| match (a, x) { (None, y) | (y, None) => y, _ => Some(0) })\n}");
    ParsedSource::file("pub fn finish() { emit(\"sim\", finish: true); }");
}

#[test]
fn doc_comments_and_attributes_attach() {
    let src = "/// Ideal resistor.\n/// Two lines.\n#[derive(Repr, Clone)]\n#[repr(u2)]\npub enum Op {\n    /// the add\n    Add = 0,\n    #[doc = \"sub\"] Sub = 1,\n}\n";
    let item = ParsedSource::only_item(src);
    // Docs keep their text verbatim and attach to the next item.
    let texts: Vec<_> = item.meta.docs.iter().map(|d| d.text.as_str()).collect();
    assert_eq!(texts, [" Ideal resistor.", " Two lines."]);
    assert_eq!(item.meta.attributes.len(), 2);
    assert_eq!(SyntaxReading::path_names(&item.meta.attributes[0].path), ["derive"]);
    let AttributeInput::List(args) = &item.meta.attributes[0].input else { panic!() };
    assert_eq!(args.len(), 2);
    assert!(matches!(&args[0], AttributeArgument::Path(p) if SyntaxReading::path_names(p) == ["Repr"]));
    assert_eq!(SyntaxReading::path_names(&item.meta.attributes[1].path), ["repr"]);
    // The item's span starts at its first doc comment.
    assert_eq!(item.span.0.start, 0);
    let ItemKind::Enum(e) = &item.kind else { panic!() };
    // Variants take docs and attributes too.
    assert_eq!(e.variants[0].meta.docs[0].text, " the add");
    assert!(matches!(&e.variants[1].meta.attributes[0].input, AttributeInput::Eq(_)));
    assert_eq!(SyntaxReading::path_names(&e.variants[1].meta.attributes[0].path), ["doc"]);

    // Struct fields, impl items.
    let item = ParsedSource::only_item("struct S {\n    /// a doc\n    #[doc = \"x\"]\n    pub a: Bit,\n    b: Bit,\n}");
    let ItemKind::Struct(StructDeclaration { fields: Fields::Named(f), .. }) = &item.kind else { panic!() };
    assert_eq!(f[0].meta.docs.len(), 1);
    assert_eq!(f[0].meta.attributes.len(), 1);
    assert!(f[0].public);
    assert!(f[1].meta.docs.is_empty() && f[1].meta.attributes.is_empty());
    let item = ParsedSource::only_item("impl X {\n    /// method doc\n    pub fn f(self) {}\n    /// const doc\n    const C: u8 = 1;\n}");
    let ItemKind::Impl(i) = &item.kind else { panic!() };
    assert_eq!(i.items[0].meta.docs[0].text, " method doc");
    assert_eq!(i.items[1].meta.docs[0].text, " const doc");

    // `#[link(..)]` with a string and a name-value argument.
    let item = ParsedSource::only_item("#[link(\"bsim4.osdi\", model = \"bsim4\")] fn f() {}");
    let AttributeInput::List(args) = &item.meta.attributes[0].input else { panic!() };
    assert!(matches!(&args[0], AttributeArgument::Literal(Literal { kind: LiteralKind::Str { text: s, .. }, .. }) if s == "bsim4.osdi"));
    assert!(matches!(&args[1], AttributeArgument::NameValue(n, _) if n.name == "model"));

    // Ordinary comments are discarded; `//!` is the file's inner doc.
    let f = ParsedSource::file("//! crate doc\n// plain\n/* block */\nfn f() {}");
    assert_eq!(f.inner_docs.len(), 1);
    assert_eq!(f.inner_docs[0].text, " crate doc");
    assert!(f.items[0].meta.docs.is_empty());
}

#[test]
fn every_production_parses_with_span() {
    GrammarWalk::natures_signals_and_signal_types();
    GrammarWalk::modules_ports_items_and_generation();
    GrammarWalk::behavior_blocks_and_builtin_forms();
    GrammarWalk::spans_of_instances_calls_places_names_and_attributes();
}

#[test]
fn contextual_keywords_are_identifiers_outside_nature() {
    // MSLP-06: `potential`, `flow`, `value`, `resolve`, `analog`, `digital`
    // are identifiers everywhere except at the position their production names.
    let f = ParsedSource::file(
        "fn analog(digital: f64) -> f64 { digital }
         fn flow(potential: f64, value: f64, resolve: f64) -> f64 { potential + value * resolve }
         struct S { value: f64, flow: f64, potential: f64 }
         const resolve: f64 = 1.0;
         module digital(analog: Electrical, flow: Electrical) { potential: f64; value = analog; }
         analog for digital { let potential = 1.0; let flow = potential; flow +> analog; }
         digital for analog { on potential { value <- resolve; } }",
    );
    assert_eq!(f.items.len(), 7);
    assert!(matches!(f.items[4].kind, ItemKind::Module(_)));
    assert!(matches!(f.items[5].kind, ItemKind::Behavior(_)));
    // Calls, fields, paths and patterns.
    for src in ["analog(1.0)", "digital.flow", "value::resolve", "potential + flow", "x.analog().digital"] {
        ParsedSource::expression(src);
    }
    ParsedSource::pattern("analog");
    ParsedSource::pattern("value");
    // Beside a nature they stay names.
    let f = ParsedSource::file("nature N; fn value() { let potential = 1; potential }");
    assert_eq!(f.items.len(), 2);
    // `analog` not followed by `for` or `<` is not a behavior block.
    assert!(!SourceParser::parse("analog { }").diagnostics.is_empty());
    assert!(!SourceParser::parse("analog Foo { }").diagnostics.is_empty());
}

#[test]
fn struct_expression_field_shorthand() {
    // Rust 2024 value grammar: `Logic { v, s: Strength::Strong }` is
    // `Logic { v: v, s: .. }`; the shorthand field's value is the name itself.
    let SyntaxExpressionKind::Struct { fields, .. } = &ParsedSource::expression("Logic { v, s: Strength::Strong }").kind else { panic!() };
    assert_eq!(fields.len(), 2);
    assert_eq!(fields[0].name.name, "v");
    assert!(matches!(&fields[0].value.kind, SyntaxExpressionKind::Path(p) if SyntaxReading::path_names(p) == ["v"]));
    assert!(matches!(&fields[1].value.kind, SyntaxExpressionKind::Path(p) if SyntaxReading::path_names(p) == ["Strength", "Strong"]));
    assert!(fields[0].shorthand && !fields[1].shorthand);
}

#[test]
fn nested_tuple_index() {
    // `x.0.1` is two tuple indexes, though the lexer reads `0.1` as a float.
    let src = "x.0.1";
    let e = ParsedSource::expression(src);
    let SyntaxExpressionKind::Field { expression: inner, name } = &e.kind else { panic!("{:?}", e.kind) };
    assert_eq!(name.name, "1");
    let SyntaxExpressionKind::Field { expression: base, name } = &inner.kind else { panic!() };
    assert_eq!(name.name, "0");
    assert!(matches!(&base.kind, SyntaxExpressionKind::Path(p) if SyntaxReading::path_names(p) == ["x"]));
    assert_eq!(SyntaxReading::text(src, &e.span), "x.0.1");
    assert_eq!(SyntaxReading::text(src, &inner.span), "x.0");
    // Three levels, and an ordinary float field is not one.
    assert!(matches!(&ParsedSource::expression("a.0.1.2").kind, SyntaxExpressionKind::Field { name, .. } if name.name == "2"));
    assert!(!ExpressionGrammar::parse("x.1.5e3").1.is_empty());
}

#[test]
fn negative_literal_is_a_const_generic_argument() {
    // POL-09 AC 1: `Int< -1 >` and `Int<{ -1 }>` parse clean; the argument is
    // the const expression `-1`; print gives each spelling back.
    let bare = ParsedSource::value_type("Int< -1 >");
    let GenericArgument::Const(e) = &SyntaxReading::angle_arguments(&bare)[0] else { panic!("not a const argument") };
    let SyntaxExpressionKind::Unary { op: SyntaxUnaryOperator::Neg, expression: inner } = &e.kind else { panic!("not -1: {e:?}") };
    assert!(SyntaxReading::is_integer(inner, "1"));
    // The braced spelling holds the same `Unary(Neg, Literal)` as its block tail.
    let braced = ParsedSource::value_type("Int<{ -1 }>");
    let GenericArgument::Const(SyntaxExpression { kind: SyntaxExpressionKind::Block(b), .. }) = &SyntaxReading::angle_arguments(&braced)[0] else { panic!() };
    let SyntaxStatementKind::Expression { expression: tail, semi: false } = &b.statements[0].kind else { panic!("{b:?}") };
    assert!(matches!(&tail.kind, SyntaxExpressionKind::Unary { op: SyntaxUnaryOperator::Neg, .. }), "{tail:?}");
    // Both spellings print and reparse to the same tree.
    for src in ["module M(a: Bit<Int< -1 >>) {}", "module M(a: Bit<Int<{ -1 }>>) {}"] {
        let first = ParsedSource::file(src);
        let text = piperine_language::msl::print::SyntaxPrinter::print(&first);
        let again = ParsedSource::file(&text);
        assert!(first == again, "{src}: printed as {text}");
        assert!(text.contains("-1"), "{text}");
    }
    // A float literal too.
    let f = ParsedSource::value_type("Foo< -1.5, 2 >");
    assert_eq!(SyntaxReading::angle_arguments(&f).len(), 2);
}

#[test]
fn commit_token_in_generic_arguments_is_still_an_error() {
    // POL-09 AC 2: `Int<-1>` lexes `<-` (the commit operator): a diagnostic at it.
    let src = "module M(a: Bit<Int<-1>>) {}";
    let r = SourceParser::parse(src);
    assert!(!r.diagnostics.is_empty(), "no diagnostic");
    let at = src.find("<-").unwrap();
    assert!(
        r.diagnostics.iter().any(|d| d.span().start == at && d.span().end == at + 2),
        "{:?}",
        r.diagnostics
    );
}

#[test]
fn function_pointer_types_parse() {
    // POL-09 AC 3: `fn(f64) -> f64`, `fn([T; N]) -> T` and `fn()` in a fn
    // parameter, a struct field, a `const` and a `let` annotation.
    let f = ParsedSource::value_type("fn(f64) -> f64");
    let SyntaxTypeKind::FnPointer { params, return_type: ret } = &f.kind else { panic!("{f:?}") };
    assert_eq!(params.len(), 1);
    SyntaxReading::assert_path_type(&params[0], &["f64"]);
    SyntaxReading::assert_path_type(ret.as_deref().expect("a return type"), &["f64"]);

    let g = ParsedSource::value_type("fn([T; 2]) -> T");
    let SyntaxTypeKind::FnPointer { params, return_type: ret } = &g.kind else { panic!("{g:?}") };
    assert!(matches!(&params[0].kind, SyntaxTypeKind::Array { .. }));
    assert!(ret.is_some());

    let h = ParsedSource::value_type("fn()");
    assert!(matches!(&h.kind, SyntaxTypeKind::FnPointer { params, return_type: ret } if params.is_empty() && ret.is_none()));

    let sources = [
        "fn apply(f: fn(f64) -> f64, x: f64) -> f64 { f(x) }",
        "struct S { f: fn([T; 2]) -> T }",
        "const F: fn() = g;",
        "fn k() { let f: fn(f64) -> f64 = g; }",
    ];
    for src in sources {
        let first = ParsedSource::file(src);
        let text = piperine_language::msl::print::SyntaxPrinter::print(&first);
        assert!(text.contains("fn("), "{src}: printed as {text}");
        assert!(first == ParsedSource::file(&text), "{src}: printed as {text}");
    }
    // `fn` at item position is still a function item.
    assert!(matches!(ParsedSource::only_item("fn g() {}").kind, ItemKind::Fn(_)));
}

#[test]
fn param_block_and_template_shorthand_keep_their_form() {
    // POL-11 AC 1: `{ r }` holds `shorthand == true` with the path `r` as its
    // value; `{ r: r }` holds `false`; both in a param block and a template.
    let fields = SyntaxReading::let_param_fields("module T() { let x = R(a, b) { r, c: 1p, d: d }; }");
    assert_eq!(fields.len(), 3);
    assert!(fields[0].shorthand);
    assert!(matches!(&fields[0].value.kind, SyntaxExpressionKind::Path(p) if SyntaxReading::path_names(p) == ["r"]));
    assert!(!fields[1].shorthand);
    assert!(!fields[2].shorthand, "`d: d` is the long form");
    // A template: `R { r, c: 1p }`.
    let SyntaxExpressionKind::Struct { fields, .. } = &ParsedSource::expression("R { r, c: 1p }").kind else { panic!() };
    assert!(fields[0].shorthand && !fields[1].shorthand);
    let SyntaxExpressionKind::Struct { fields, .. } = &ParsedSource::expression("R { r: r }").kind else { panic!() };
    assert!(!fields[0].shorthand);
}

#[test]
fn docs_and_attributes_attach_to_statements() {
    // POL-12 AC 1: docs and attributes before a `let`, an expression
    // statement, a contribution and a commit are held, in order, in the
    // metadata of that statement.
    let stmts = SyntaxReading::fn_statements(
        "fn f() {\n    /// first\n    /// second\n    #[a]\n    #[b = 1]\n    let y = 1;\n    /// call\n    g();\n    /// tail\n    #[c]\n    y\n}",
    );
    assert_eq!(stmts.len(), 3);
    let docs = |s: &SyntaxStatement| s.meta.docs.iter().map(|d| d.text.trim().to_string()).collect::<Vec<_>>();
    let attrs = |s: &SyntaxStatement| s.meta.attributes.iter().map(|a| SyntaxReading::path_names(&a.path).join("::")).collect::<Vec<_>>();
    assert!(matches!(stmts[0].kind, SyntaxStatementKind::Let { .. }));
    assert_eq!(docs(&stmts[0]), ["first", "second"]);
    assert_eq!(attrs(&stmts[0]), ["a", "b"]);
    assert_eq!(docs(&stmts[1]), ["call"]);
    assert!(attrs(&stmts[1]).is_empty());
    assert_eq!((docs(&stmts[2]), attrs(&stmts[2])), (vec!["tail".to_string()], vec!["c".to_string()]));

    // A contribution in an `analog` block, a commit in a reaction, and a
    // block-like statement.
    let f = ParsedSource::file(
        "analog for M {\n    /// gate current\n    #[probe]\n    i(a) +> 1.0;\n}\ndigital for M {\n    on e {\n        /// drive\n        q <- 1;\n        /// loop\n        if a { }\n    }\n}",
    );
    let ItemKind::Behavior(BehaviorBlock { body: BehaviorBody::Analog(a), .. }) = &f.items[0].kind else { panic!() };
    assert!(matches!(a[0].kind, SyntaxStatementKind::Contribution { .. }));
    assert_eq!((docs(&a[0]), attrs(&a[0])), (vec!["gate current".to_string()], vec!["probe".to_string()]));
    let ItemKind::Behavior(BehaviorBlock { body: BehaviorBody::Digital(d), .. }) = &f.items[1].kind else { panic!() };
    let DigitalItemKind::Reaction(r) = &d[0].kind else { panic!("{:?}", d[0].kind) };
    assert!(matches!(r.body.statements[0].kind, SyntaxStatementKind::Commit { .. }));
    assert_eq!(docs(&r.body.statements[0]), ["drive"]);
    assert_eq!(docs(&r.body.statements[1]), ["loop"]);

    // A doc before an item keyword stays the item's.
    let stmts = SyntaxReading::fn_statements("fn f() { /// the const\n const X: u8 = 1; }");
    let SyntaxStatementKind::Item(item) = &stmts[0].kind else { panic!("{:?}", stmts[0].kind) };
    assert_eq!(item.meta.docs.len(), 1);
    assert!(stmts[0].meta.docs.is_empty());
}

#[test]
fn docs_and_attributes_attach_to_hardware_items() {
    // POL-12 AC 3 and the six misleading diagnostics of A-07: each source
    // parses with no diagnostic, and the docs and attributes are held, in
    // order, in the metadata of the node they precede.
    let sources = [
        "analog for M {\n    /// gate current\n    i(a) +> 1.0;\n}",
        "fn f() {\n    /// x\n    let y = 1;\n}",
        "digital for M {\n    /// clock edge\n    on e { }\n}",
        "module M() {\n    /// drive\n    s = x;\n    for i in 0..2 { }\n}",
        "module M() {\n    /// loop\n    for i in 0..2 { }\n}",
    ];
    for src in sources {
        let r = SourceParser::parse(src);
        assert!(r.diagnostics.is_empty(), "{src}: {:?}", r.diagnostics);
    }

    // A reaction and a digital generation (`for` and `if`).
    let f = ParsedSource::file(
        "digital for M {\n    /// clock edge\n    /// second\n    #[a]\n    on e { }\n    /// gen for\n    for i in 0..2 { /// inner\n        on x { } }\n    #[g]\n    /// gen if\n    if true { on y { } } else { on z { } }\n}",
    );
    let ItemKind::Behavior(BehaviorBlock { body: BehaviorBody::Digital(d), .. }) = &f.items[0].kind else { panic!() };
    assert_eq!(SyntaxReading::doc_texts(&d[0].meta), ["clock edge", "second"]);
    assert_eq!(SyntaxReading::attribute_names(&d[0].meta), ["a"]);
    assert!(matches!(d[1].kind, DigitalItemKind::Generation(_)));
    assert_eq!(SyntaxReading::doc_texts(&d[1].meta), ["gen for"]);
    let DigitalItemKind::Generation(SyntaxGeneration { kind: GenerationKind::For { body, .. }, .. }) = &d[1].kind else { panic!() };
    assert_eq!(SyntaxReading::doc_texts(&body[0].meta), ["inner"]);
    assert_eq!((SyntaxReading::doc_texts(&d[2].meta), SyntaxReading::attribute_names(&d[2].meta)), (vec!["gen if".to_string()], vec!["g".to_string()]));

    // A definition and a module generation.
    let f = ParsedSource::file("module M() {\n    /// drive\n    #[d]\n    s = x after 1;\n    #[e]\n    /// gen\n    if a { } else { }\n}");
    let ItemKind::Module(m) = &f.items[0].kind else { panic!() };
    assert!(matches!(m.body[0].kind, ModuleItemKind::Definition { .. }));
    assert_eq!((SyntaxReading::doc_texts(&m.body[0].meta), SyntaxReading::attribute_names(&m.body[0].meta)), (vec!["drive".to_string()], vec!["d".to_string()]));
    assert!(matches!(m.body[1].kind, ModuleItemKind::Generation(_)));
    assert_eq!((SyntaxReading::doc_texts(&m.body[1].meta), SyntaxReading::attribute_names(&m.body[1].meta)), (vec!["gen".to_string()], vec!["e".to_string()]));
}

#[test]
fn an_element_of_a_local_is_a_place() {
    // §1.5.12: `buf[k] = x;` in a `fn` is an assignment to an element of a local array, with no `E0900`; so is a
    // compound assignment and an element of an element
    let stmts = SyntaxReading::fn_statements("fn f(x: f64) { let buf = [0.0; 4]; buf[2] = x; buf[1] += x; buf[0][1] = x; }");
    assert_eq!(stmts.len(), 4);
    for statement in &stmts[1..] {
        let SyntaxStatementKind::Expression { expression: e, .. } = &statement.kind else { panic!("{:?}", statement.kind) };
        let SyntaxExpressionKind::Assign { left, .. } = &e.kind else { panic!("{:?}", e.kind) };
        assert!(matches!(left.kind, SyntaxExpressionKind::Index { .. }), "{:?}", left.kind);
    }
    // the array may be named with the raw form of a reserved word, and the assignment may stand in a loop
    let stmts = SyntaxReading::fn_statements("fn f(x: f64) { let r#out = [0.0; 4]; for k in 0..4 { r#out[k] = x; } }");
    assert_eq!(stmts.len(), 2);
}

#[test]
fn a_stage_attribute_parses_on_an_item() {
    for stage in ["const", "param", "analysis", "discrete", "solve", "continuous", "linearized"] {
        let item = ParsedSource::only_item(&format!("#[stage({stage})] extern \"intrinsic\" fn f(x: f64) -> f64;"));
        let attribute = &item.meta.attributes[0];
        assert_eq!(attribute.path.segments.len(), 1, "{stage}");
        assert_eq!(attribute.path.segments[0].identifier.name, "stage", "{stage}");
        let AttributeInput::List(args) = &attribute.input else { panic!("{stage}: not a list") };
        assert!(matches!(&args[..], [AttributeArgument::Path(path)] if path.segments[0].identifier.name == stage), "{stage}");
    }
}

#[test]
fn extern_intrinsic_parses_on_every_item_kind() {
    // §3 rule 10, B.3.2: `extern "intrinsic"` stands before a `struct`, a `trait`, a `fn`, a method and a `module`.
    let source = "\
extern \"intrinsic\" struct S;
extern \"intrinsic\" trait Tr { extern \"intrinsic\" fn m(self) -> f64; }
extern \"intrinsic\" fn f(x: f64) -> f64;
impl S { extern \"intrinsic\" fn g(self) -> f64; }
extern \"intrinsic\" module M(a: f64) {}
";
    let file = ParsedSource::file(source);
    assert_eq!(file.items.len(), 5);
    let is_intrinsic = |abi: &Option<Literal>| abi.as_ref().is_some_and(Literal::is_intrinsic_abi);
    let ItemKind::Struct(s) = &file.items[0].kind else { panic!("{:?}", file.items[0].kind) };
    assert!(is_intrinsic(&s.abi));
    let ItemKind::Trait(t) = &file.items[1].kind else { panic!("{:?}", file.items[1].kind) };
    assert!(is_intrinsic(&t.abi));
    let ImplItemKind::Fn(method) = &t.items[0].kind else { panic!("not a fn") };
    assert!(is_intrinsic(&method.abi));
    let ItemKind::Fn(f) = &file.items[2].kind else { panic!("{:?}", file.items[2].kind) };
    assert!(is_intrinsic(&f.abi));
    let ItemKind::Impl(i) = &file.items[3].kind else { panic!("{:?}", file.items[3].kind) };
    let ImplItemKind::Fn(method) = &i.items[0].kind else { panic!("not a fn") };
    assert!(is_intrinsic(&method.abi));
    let ItemKind::Module(m) = &file.items[4].kind else { panic!("{:?}", file.items[4].kind) };
    assert!(is_intrinsic(&m.abi));
}

#[test]
fn an_attribute_on_self_is_e0904() {
    // B.3.2: `self` takes no attribute, `#[stage(S)]` included; the parser refuses it.
    let result = SourceParser::parse("impl S { fn g(#[stage(param)] self) -> f64 { 0.0 } }");
    let codes: Vec<String> = result.diagnostics.iter().map(|d| d.code.to_string()).collect();
    assert_eq!(codes, ["E0904"], "{:?}", result.diagnostics);
}

#[test]
fn a_stage_attribute_parses_on_a_parameter() {
    // §3 rule 10, B.3.2: `#[stage(S)]` stands before a parameter of an intrinsic, named or variadic, and the tree keeps it.
    let item = ParsedSource::only_item("extern \"intrinsic\" fn f(#[stage(param)] x: f64, #[stage(const)] ..rest: f64) -> f64;");
    let ItemKind::Fn(function) = &item.kind else { panic!("{:?}", item.kind) };
    assert_eq!(function.params.len(), 2);
    let SyntaxFnParam::Named { meta, name, .. } = &function.params[0] else { panic!("{:?}", function.params[0]) };
    assert_eq!(name.name, "x");
    assert_eq!(SyntaxReading::attribute_names(meta), ["stage"]);
    let AttributeInput::List(args) = &meta.attributes[0].input else { panic!("not a list") };
    assert!(matches!(&args[..], [AttributeArgument::Path(path)] if path.segments[0].identifier.name == "param"));
    let SyntaxFnParam::Variadic { meta, .. } = &function.params[1] else { panic!("{:?}", function.params[1]) };
    assert_eq!(SyntaxReading::attribute_names(meta), ["stage"]);
    let AttributeInput::List(args) = &meta.attributes[0].input else { panic!("not a list") };
    assert!(matches!(&args[..], [AttributeArgument::Path(path)] if path.segments[0].identifier.name == "const"));
}

#[test]
fn name05_ac3_struct_field_enum_variant_named_gnd_accept() {
    // NAME-05 AC 3, A.1 rule 6: `gnd` is a contextual keyword, one token class away from a plain identifier: a struct
    // field and an enum variant named `gnd` parse, are read after `.` and `::`, and `gnd` where a value name is read is
    // the one-segment path the resolution turns into the reference node.
    let file = ParsedSource::file("struct Pins { gnd: f64 }\nenum Rail { gnd, vdd }\nfn f(p: Pins) -> f64 { let r = Rail::gnd; p.gnd }");
    assert_eq!(file.items.len(), 3);
    let ItemKind::Struct(pins) = &file.items[0].kind else { panic!("{:?}", file.items[0].kind) };
    let Fields::Named(fields) = &pins.fields else { panic!("{:?}", pins.fields) };
    assert_eq!(fields[0].name.as_ref().map(|name| name.name.as_str()), Some("gnd"));
    let ItemKind::Enum(rail) = &file.items[1].kind else { panic!("{:?}", file.items[1].kind) };
    assert_eq!(rail.variants[0].name.name, "gnd");
    let read = ParsedSource::expression("v(gnd, a)");
    let SyntaxExpressionKind::Call { arguments, .. } = &read.kind else { panic!("{:?}", read.kind) };
    assert!(arguments.iter().any(|argument| SyntaxReading::is_path(&argument.value, "gnd")), "{arguments:?}");
    let (tokens, _) = piperine_language::msl::lexer::Lexer::tokenize("gnd");
    assert!(matches!(tokens[0].0, piperine_language::msl::lexer::Token::Identifier(ref name) if name == "gnd"), "{tokens:?}");
}

#[test]
fn name13_ac4_x_t_written_read_operator_applied_x() {
    // NAME-13 AC 4, B.3.7 rule 3: after `as T`, a `?` is the operator: `x as T?` is `(x as T)?`, and `T??` after `as`
    // is the operator twice.
    let read = ParsedSource::expression("x as u8?");
    let SyntaxExpressionKind::Try(cast) = &read.kind else { panic!("{:?}", read.kind) };
    let SyntaxExpressionKind::Cast { value_type, .. } = &cast.kind else { panic!("{:?}", cast.kind) };
    assert!(matches!(value_type.kind, SyntaxTypeKind::Path(_)), "{value_type:?}");
    let twice = ParsedSource::expression("x as u8??");
    let SyntaxExpressionKind::Try(inner) = &twice.kind else { panic!("{:?}", twice.kind) };
    assert!(matches!(inner.kind, SyntaxExpressionKind::Try(_)), "{:?}", inner.kind);
}

#[test]
fn an_optional_type_parses_in_every_type_position() {
    // §1.2.15, B.3.7: `T?` is a type wherever a type is written, `T??` nests, and `flip` and `fn` types keep their own reading.
    let optional = ParsedSource::value_type("f64?");
    assert!(matches!(&optional.kind, SyntaxTypeKind::Optional(inner) if matches!(inner.kind, SyntaxTypeKind::Path(_))));
    let nested = ParsedSource::value_type("u8??");
    assert!(matches!(&nested.kind, SyntaxTypeKind::Optional(inner) if matches!(inner.kind, SyntaxTypeKind::Optional(_))));
    let argument = ParsedSource::value_type("Vec<f64?>");
    assert!(matches!(&SyntaxReading::angle_arguments(&argument)[0], GenericArgument::Type(t) if matches!(t.kind, SyntaxTypeKind::Optional(_))));
    let source = "\
struct S { a: f64?, b: [u8?; 2] }
fn f(x: f64?, y: (u8?, bool)) -> f64? { let z: u8? = None; z }
module M(p: Electrical, k: f64? = None) -> f64? { k? }
analog for M { let w: f64? = None; }
";
    let file = ParsedSource::file(source);
    assert_eq!(file.items.len(), 4);
}

/// C412: `nature N;` is accepted, with or without generics, as a carrier type; a nature written with a body is refused at
/// the parse, the help naming the `impl` that replaces each field.
#[test]
fn name16_ac1_nature_n_written_accept_body_refused_parse() {
    for src in ["nature Voltage;", "pub nature Bit<T: Repr>;", "nature State;"] {
        let item = ParsedSource::only_item(src);
        assert!(matches!(&item.kind, ItemKind::Nature(_)), "{:?}", item.kind);
        assert_eq!(SyntaxReading::text(src, &item.span), src);
        let parsed = SourceParser::parse(src);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let printed = SyntaxPrinter::print(&parsed.file);
        assert_eq!(printed.trim_end(), src, "the printer writes the form that was parsed");
        let again = SourceParser::parse(&printed);
        assert!(again.file == parsed.file, "the printed text parses to the same tree");
    }
    let refused = [
        ("nature N { value: bool }", vec!["`impl Discrete<bool> for N {}`"]),
        (
            "nature Electrical { potential: Voltage { access: v, units: \"V\" }, flow: Current { access: i }, }",
            vec!["`impl Potential<Voltage> for Electrical {}`", "`impl Flow<Current> for Electrical {}`"],
        ),
        ("nature Bit<T: Repr> { /// level\n value: T }", vec!["`impl<T: Repr> Discrete<T> for Bit<T> {}`"]),
        // a body of any other keys, or an empty one, is the same refusal, its help naming no field
        ("nature N { foo: X }", vec!["`nature N;` and the impls of its capabilities"]),
        ("nature N { potential: V, foo: X }", vec!["`nature N;` and the impls of its capabilities"]),
        ("nature N {}", vec!["`nature N;` and the impls of its capabilities"]),
    ];
    for (src, impls) in refused {
        let parsed = SourceParser::parse(src);
        let [diagnostic] = parsed.diagnostics.as_slice() else { panic!("`{src}`: one diagnostic, got {:?}", parsed.diagnostics) };
        assert_eq!(diagnostic.code, "E0900", "{src}");
        assert_eq!(diagnostic.message, "a nature has no body: its capabilities are impls (§4)", "{src}");
        let help = diagnostic.help.as_deref().unwrap_or_default();
        for written in impls {
            assert!(help.contains(written), "`{src}`: the help names {written}: {help}");
        }
        assert_eq!(SyntaxReading::text(src, &Location(diagnostic.span())), &src[src.find('{').unwrap_or_default()..], "the body is what is refused");
    }
}

#[test]
fn diag01_ac2_doc_comment_attribute_written_analog_digital_accept() {
    // DIAG-01 AC 2 (A.4 rule 1): a doc comment or an attribute on a behavior block parses with no diagnostic
    for block in ["analog for M { }", "digital for M { }"] {
        for head in ["/// The block.", "#[doc = \"The block.\"]"] {
            let src = format!("module M() {{ }}\n{head}\n{block}\n");
            let result = SourceParser::parse(&src);
            assert!(result.diagnostics.is_empty(), "{src}: {:?}", result.diagnostics);
            assert_eq!(result.file.items.len(), 2, "{src}");
        }
    }
}

#[test]
fn a_signal_takes_a_where() {
    let src = "signal code: Bit<u8> = 0 where code <= 168;";
    let it = ParsedSource::module_item(src);
    assert_eq!(SyntaxReading::text(src, &it.span), src);
    let ModuleItemKind::Signal { name, initial_value: init, where_, .. } = &it.kind else { panic!("{:?}", it.kind) };
    assert_eq!(name.name, "code");
    assert!(init.is_some());
    let condition = where_.as_ref().expect("the `where` is read");
    assert_eq!(SyntaxReading::text(src, &condition.span), "code <= 168");
    // no initial value: the `where` stands after the type
    let it = ParsedSource::module_item("signal n: Bit<u8> where n != 3;");
    let ModuleItemKind::Signal { initial_value: init, where_, .. } = &it.kind else { panic!("{:?}", it.kind) };
    assert!(init.is_none() && where_.is_some());
    // the printer writes it back
    let parsed = SourceParser::parse("module M() { signal code: Bit<u8> = 0 where code <= 168; }");
    let printed = SyntaxPrinter::print(&parsed.file);
    assert!(printed.contains("signal code: Bit<u8> = 0 where code <= 168;"), "{printed}");
}
