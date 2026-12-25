//! The language's own productions (Appendix B.3): natures, signals, modules,
//! behavior blocks. Each is a function over the shared [`Handles`], used by
//! [`item::build`] for the item level.
//!
//! `analog`, `digital` and `gnd` are contextual keywords: plain identifiers
//! that mean something only at the position a production names, so [`word`]
//! matches them by text. A nature has no body; one written is read only to
//! name, in its refusal, the `impl` of each old field.

use super::*;

/// The grammar of the language's own productions (Appendix B.3): natures, signals, modules, behavior blocks. Each production is a method that returns its parser.
pub struct ModuleGrammar;

/// A field of a refused nature body: the capability trait that replaces it and the argument the trait takes.
#[derive(Clone)]
pub(crate) struct RefusedNatureField {
    /// `Potential`, `Flow` or `Discrete`.
    capability: &'static str,
    /// The quantity, or the value type, as written.
    argument: String,
}

impl RefusedNatureField {
    /// The `impl` that replaces the field in the nature `head`: `impl Potential<Voltage> for N {}`,
    /// `impl<T: Repr> Discrete<T> for Bit<T> {}`.
    pub(crate) fn replacement(&self, head: &RefusedNatureHead) -> String {
        format!("impl{} {}<{}> for {} {{}}", head.parameters, self.capability, self.argument, head.self_type)
    }
}

/// The name of a nature written with a body, as the `impl`s that replace its fields write it.
pub(crate) struct RefusedNatureHead {
    /// The nature's name.
    pub(crate) name: String,
    /// Its generic parameters as written (`<T: Repr>`), empty for none.
    parameters: String,
    /// The nature as a type: its name with the names of its parameters (`Bit<T>`).
    self_type: String,
}

impl RefusedNatureHead {
    /// The head of the nature `name` with the generic parameters `generics`.
    fn of(name: &Identifier, generics: &Option<Generics>) -> RefusedNatureHead {
        let names: Vec<String> = generics.iter().flat_map(|written| written.params.iter().map(|parameter| parameter.name.spelled())).collect();
        let self_type = if names.is_empty() { name.spelled() } else { format!("{}<{}>", name.spelled(), names.join(", ")) };
        RefusedNatureHead { name: name.spelled(), parameters: SyntaxPrinter::generics_text(generics), self_type }
    }
}

impl ModuleGrammar {
    /// Parse `src` as one item of a module body.
    pub fn parse(src: &str) -> Parsed<ModuleItem> {
        let (tokens, diags) = SourceParser::tokenize_limited(src);
        let input = TokenInput::over(&tokens, src.len());
        let h = Handles::declare();
        ParseDiagnostics::finish(crate::stack::Stack::deep(|| ModuleGrammar::module_item(&h).then_ignore(end()).parse(input).into_output_errors()), diags, &tokens)
    }

    /// A contextual keyword: the identifier `word`.
    pub(crate) fn word<'a, I: In<'a>>(word: &'static str) -> impl Parser<'a, I, (), Extra<'a>> + Clone {
        select! { Token::Identifier(s) if s == word => () }
    }

    // ---- natures ----------------------------------------------------------------------------------

    /// `nature Name<G>;`: a nature has no body (Part II §4). A body written in the form of the old fields is refused at
    /// the parse, the help naming the `impl` that replaces each field (`potential: Voltage { .. }` is
    /// `impl Potential<Voltage> for N`).
    pub(crate) fn nature_declaration<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, ItemKind> {
        TokenInput::keyword(Keyword::Nature)
            .ignore_then(TokenInput::identifier())
            .then(GenericsGrammar::parameters(h).or_not())
            .then(choice((
                TokenInput::punctuation(Punctuation::Semi).to(None),
                ModuleGrammar::refused_nature_body(h).map(Some),
            )))
            .validate(|((name, generics), body): ((Identifier, Option<Generics>), Option<(Vec<RefusedNatureField>, Span)>), _, emitter| {
                if let Some((fields, span)) = body {
                    let head = RefusedNatureHead::of(&name, &generics);
                    emitter.emit(Rich::custom(span, ParseDiagnostics::nature_body(&head, &fields)));
                }
                ItemKind::Nature(NatureDeclaration { name, generics })
            })
            .boxed()
    }

    /// The body `{ potential: Q { .. }, flow: R, value: T }` a nature no longer takes, read only to name the `impl` of
    /// each field in the diagnostic, with its span. Any other braced body is refused the same way, naming no `impl`.
    fn refused_nature_body<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, (Vec<RefusedNatureField>, Span)> {
        let any_body = TokenInput::punctuation(Punctuation::LeftBrace).rewind().ignore_then(Recovery::skip_group()).map_with(|_, e| (Vec::new(), e.span()));
        ModuleGrammar::written_nature_fields(h).or(any_body).boxed()
    }

    /// The fields of the old nature body, each with the capability and the argument of its `impl`.
    fn written_nature_fields<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, (Vec<RefusedNatureField>, Span)> {
        let attribute = TokenInput::identifier().then_ignore(TokenInput::punctuation(Punctuation::Colon)).then_ignore(h.expression.clone());
        let attributes = attribute
            .separated_by(TokenInput::punctuation(Punctuation::Comma))
            .allow_trailing()
            .collect::<Vec<_>>()
            .delimited_by(TokenInput::punctuation(Punctuation::LeftBrace), TokenInput::punctuation(Punctuation::RightBrace));
        let quantity = choice((ModuleGrammar::word("potential").to("Potential"), ModuleGrammar::word("flow").to("Flow")))
            .then_ignore(TokenInput::punctuation(Punctuation::Colon))
            .then(TokenInput::identifier())
            .then_ignore(attributes.or_not())
            .map(|(capability, quantity)| RefusedNatureField { capability, argument: quantity.spelled() });
        let value = ModuleGrammar::word("value")
            .ignore_then(TokenInput::punctuation(Punctuation::Colon))
            .ignore_then(h.value_type.clone())
            .map(|ty| RefusedNatureField { capability: "Discrete", argument: SyntaxPrinter::type_text(&ty) });
        let field = ItemGrammar::meta(h).ignore_then(TokenInput::first_of(vec![quantity.boxed(), value.boxed()])).labelled("nature field");
        field
            .separated_by(TokenInput::punctuation(Punctuation::Comma))
            .allow_trailing()
            .collect::<Vec<_>>()
            .delimited_by(TokenInput::punctuation(Punctuation::LeftBrace), TokenInput::punctuation(Punctuation::RightBrace))
            .map_with(|fields, e| (fields, e.span()))
            .boxed()
    }

    // ---- module items -----------------------------------------------------------------------------

    /// `signal name: sigtype = init where cond;`
    fn signal_declaration<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, ModuleItemKind> {
        TokenInput::keyword(Keyword::Signal)
            .ignore_then(TokenInput::identifier())
            .then_ignore(TokenInput::punctuation(Punctuation::Colon))
            .then(TypeGrammar::signal_type(h))
            .then(TokenInput::punctuation(Punctuation::Eq).ignore_then(h.expression.clone()).or_not())
            .then(TokenInput::keyword(Keyword::Where).ignore_then(h.expression.clone()).or_not())
            .then_ignore(TokenInput::punctuation(Punctuation::Semi))
            .map(|(((name, ty), init), where_)| ModuleItemKind::Signal { name, value_type: ty, initial_value: init, where_ })
            .boxed()
    }

    /// A `place`: a path followed by `[expr]`, `.name` and `.0` steps. It names a
    /// carrier, an element of one or a field of one.
    fn place<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, SyntaxExpression> {
        /// An index or field selection appended to a place during parsing.
        #[derive(Clone)]
        enum SyntaxPlaceStep {
            Index(SyntaxExpression),
            Field(Identifier),
            /// `.0.1`, two tuple indexes lexed as one float.
            Fields(Identifier, Identifier),
        }
        let step = TokenInput::first_of(vec![
            h.expression
                .clone()
                .delimited_by(TokenInput::punctuation(Punctuation::LeftBracket), TokenInput::punctuation(Punctuation::RightBracket))
                .map(SyntaxPlaceStep::Index)
                .boxed(),
            TokenInput::punctuation(Punctuation::Dot).ignore_then(ExpressionGrammar::field_name()).map(SyntaxPlaceStep::Field).boxed(),
            TokenInput::punctuation(Punctuation::Dot).ignore_then(ExpressionGrammar::nested_tuple_index()).map(|(first, second)| SyntaxPlaceStep::Fields(first, second)).boxed(),
        ]);
        // A parenthesized place is parsed so that its one diagnostic names it.
        let paren = h
            .expression
            .clone()
            .delimited_by(TokenInput::punctuation(Punctuation::LeftParenthesis), TokenInput::punctuation(Punctuation::RightParenthesis))
            .validate(|inner, e, emitter| {
                let span = e.span();
                emitter.emit(Rich::custom(span, ParseDiagnostics::not_a_place()));
                SyntaxExpression { span: Location(span), kind: SyntaxExpressionKind::Parenthesized(Box::new(inner)) }
            });
        let head = TokenInput::first_of(vec![
            TypeGrammar::path(h, true).map_with(|path, e| SyntaxExpression { span: Location(e.span()), kind: SyntaxExpressionKind::Path(path) }).boxed(),
            paren.boxed(),
        ]);
        head
            .foldl_with(step.repeated(), |lhs, step, e| {
                let kind = match step {
                    SyntaxPlaceStep::Index(i) => SyntaxExpressionKind::Index { expression: Box::new(lhs), index: Box::new(i) },
                    SyntaxPlaceStep::Field(name) => SyntaxExpressionKind::Field { expression: Box::new(lhs), name },
                    SyntaxPlaceStep::Fields(first, name) => {
                        let inner = SyntaxExpression { kind: SyntaxExpressionKind::Field { expression: Box::new(lhs), name: first }, span: Location(e.span()) };
                        SyntaxExpressionKind::Field { expression: Box::new(inner), name }
                    }
                };
                SyntaxExpression { kind, span: Location(e.span()) }
            })
            .boxed()
    }

    /// `gen<X>`: generation `for` and `if` over params, repeating the production
    /// `leaf`. The result parses `X` itself: a leaf, or a generation wrapped by
    /// `wrap` into an `X`.
    fn generation_of<'a, I: In<'a>, X: Clone + 'a>(
        h: &Handles<'a, I>,
        leaf: P<'a, I, X>,
        late: Option<P<'a, I, X>>,
        wrap: fn(SyntaxGeneration<X>, SyntaxMetadata) -> X,
    ) -> P<'a, I, X> {
        // A generation takes outer docs and attributes like any item.
        let meta = ItemGrammar::meta(h);
        // `late` is tried after a generation: a bare statement that `E0434`
        // names, inside a generation's list too (`else { y = 2; }`).
        let with_late = |mut alts: Vec<P<'a, I, X>>| {
            alts.extend(late.clone());
            TokenInput::first_of(alts)
        };
        let generation = recursive(|generation: Recursive<chumsky::recursive::Direct<'a, 'a, I, SyntaxGeneration<X>, Extra<'a>>>| {
            let item = with_late(vec![
                leaf.clone(),
                meta.clone().then(generation.clone()).map(move |(m, g)| wrap(g, m)).boxed(),
            ]);
            let list = item
                .repeated()
                .collect::<Vec<_>>()
                .delimited_by(TokenInput::punctuation(Punctuation::LeftBrace), TokenInput::punctuation(Punctuation::RightBrace))
                .boxed();
            let for_ = TokenInput::keyword(Keyword::For)
                .ignore_then(PatternGrammar::binding(h))
                .then_ignore(TokenInput::keyword(Keyword::In))
                .then(ExpressionGrammar::head_value(h))
                .then(list.clone())
                .map_with(|((pat, iter), body), e| SyntaxGeneration {
                    kind: GenerationKind::For { pattern: pat, iter, body },
                    span: Location(e.span()),
                });
            let else_ = TokenInput::keyword(Keyword::Else).ignore_then(TokenInput::first_of(vec![
                list.clone().map(GenerationElse::Block).boxed(),
                generation.clone().map(GenerationElse::If).boxed(),
            ]));
            let if_ = TokenInput::keyword(Keyword::If)
                .ignore_then(ExpressionGrammar::head_value(h))
                .then(list)
                .then(else_.or_not())
                .map_with(|((cond, then), else_), e| SyntaxGeneration {
                    kind: GenerationKind::If { condition: cond, then, else_: else_.map(Box::new) },
                    span: Location(e.span()),
                });
            TokenInput::first_of(vec![for_.boxed(), if_.boxed()])
        });
        with_late(vec![leaf, meta.then(generation).map(move |(m, g)| wrap(g, m)).boxed()])
    }

    /// Looks ahead, without consuming, for a statement that holds `+>` or `<-` at
    /// its own level before its `;`. It reads tokens only, so a failure is
    /// positioned at the item's start and never outweighs another alternative's.
    fn statement_with_arrow<'a, I: In<'a>>() -> impl Parser<'a, I, (), Extra<'a>> + Clone {
        custom(|inp| {
            let marker = inp.save();
            let start = inp.cursor();
            let (mut depth, mut found) = (0usize, false);
            while let Some(t) = inp.next() {
                match t {
                    Token::Punctuation(Punctuation::LeftParenthesis | Punctuation::LeftBracket | Punctuation::LeftBrace) => depth += 1,
                    Token::Punctuation(Punctuation::RightParenthesis | Punctuation::RightBracket | Punctuation::RightBrace) => match depth.checked_sub(1) {
                        Some(d) => depth = d,
                        None => break,
                    },
                    Token::Punctuation(Punctuation::PlusGreaterThan | Punctuation::LessThanMinus) if depth == 0 => {
                        found = true;
                        break;
                    }
                    Token::Punctuation(Punctuation::Semi) if depth == 0 => break,
                    _ => {}
                }
            }
            let span = inp.span_since(&start);
            inp.rewind(marker);
            if found {
                Ok(())
            } else {
                Err(ParseDiagnostics::nothing_expected::<I>(span))
            }
        })
    }

    /// One item of a module body, with error recovery.
    pub(crate) fn module_item<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, ModuleItem> {
        ModuleGrammar::recover_item(h, None)
    }

    /// Returns a module-item parser that recovers from errors unless the supplied parser matches.
    fn recover_item<'a, I: In<'a>>(h: &Handles<'a, I>, unless: Option<P<'a, I, ()>>) -> P<'a, I, ModuleItem> {
        // `name: type = default where cond;`
        let param = TokenInput::identifier()
            .then_ignore(TokenInput::punctuation(Punctuation::Colon))
            .then(h.value_type.clone())
            .then(TokenInput::punctuation(Punctuation::Eq).ignore_then(h.expression.clone()).or_not())
            .then(TokenInput::keyword(Keyword::Where).ignore_then(h.expression.clone()).or_not())
            .then_ignore(TokenInput::punctuation(Punctuation::Semi))
            .map(|(((name, ty), default), where_)| ModuleItemKind::Param { name, value_type: ty, default, where_ })
            .boxed();
        // `let pat = expr;`: a body `let` takes no type annotation.
        let annotation = TokenInput::punctuation(Punctuation::Colon).ignore_then(h.value_type.clone()).map_with(|_, e| e.span()).or_not();
        let let_item = TokenInput::keyword(Keyword::Let)
            .ignore_then(PatternGrammar::binding(h))
            .then(annotation)
            .then_ignore(TokenInput::punctuation(Punctuation::Eq))
            .then(h.expression.clone())
            .then_ignore(TokenInput::punctuation(Punctuation::Semi))
            .validate(|((pat, annotation), value), _, emitter| {
                if let Some(span) = annotation {
                    emitter.emit(Rich::custom(
                        span,
                        Custom {
                            code: "E0900",
                            message: "a body `let` takes no type annotation".into(),
                            help: Some("its type is that of its expression: write `let y = 1.0;`".into()),
                        },
                    ));
                }
                ModuleItemKind::Let { pattern: pat, value }
            })
            .boxed();
        // `place = expr [after expr];`
        let def = ModuleGrammar::place(h)
            .then_ignore(TokenInput::punctuation(Punctuation::Eq))
            .then(h.expression.clone())
            .then(TokenInput::keyword(Keyword::After).ignore_then(h.expression.clone()).or_not())
            .then_ignore(TokenInput::punctuation(Punctuation::Semi))
            .map(|((place, value), after)| ModuleItemKind::Definition { place, value, after })
            .boxed();
        // E0303: a module declaration is not a module item.
        let nested = any()
            .filter(|t: &Token| matches!(t, Token::Keyword(Keyword::Module | Keyword::Extern)))
            .rewind()
            .ignore_then(h.item.clone())
            .validate(|item, _, emitter| {
                emitter.emit(Rich::custom(
                    item.span.0,
                    Custom {
                        code: "E0303",
                        message: "a module declaration inside a module body".into(),
                        help: Some("modules are declared at file scope; instantiate the inner one instead".into()),
                    },
                ));
                ModuleItemKind::Error
            })
            .boxed();
        // E0383: an alias is an item of a namespace, not a module item (§8.6.1).
        let nested_alias = ModuleGrammar::alias_head()
            .rewind()
            .ignore_then(h.item.clone())
            .validate(|item, _, emitter| {
                emitter.emit(Rich::custom(item.span.0, ModuleGrammar::alias_out_of_namespace("a module body")));
                ModuleItemKind::Error
            })
            .boxed();
        let declared = TokenInput::first_of(vec![ModuleGrammar::signal_declaration(h), param, let_item, nested, nested_alias]);
        let leaf = ItemGrammar::meta(h)
            .then(TokenInput::visibility().or_not())
            .then(declared)
            .map_with(|((meta, public), kind), e| ModuleItem {
                meta,
                public: public.is_some(),
                kind,
                span: Location(e.span()),
            })
            .boxed();
        let def = ItemGrammar::meta(h)
            .then(def)
            .map_with(|(meta, kind), e| ModuleItem { meta, public: false, kind, span: Location(e.span()) })
            .boxed();
        let wrap = |g: SyntaxGeneration<ModuleItem>, meta: SyntaxMetadata| ModuleItem {
            span: g.span,
            meta,
            public: false,
            kind: ModuleItemKind::Generation(g),
        };
        // A commit, a contribution, a reaction or an expression statement (a call: `bound_step(dt);`) written where only
        // items go: parsed as the statement it is, so one diagnostic names it (E0404).
        let starts_behavior = TokenInput::first_of(vec![
            any().filter(|t: &Token| matches!(t, Token::Keyword(Keyword::On))).rewind().ignored().boxed(),
            ModuleGrammar::statement_with_arrow().boxed(),
            h.expression.clone().then(TokenInput::punctuation(Punctuation::Semi)).rewind().ignored().boxed(),
            TokenInput::macro_head().boxed(),
        ]);
        let stray = starts_behavior
            .ignore_then(ExpressionGrammar::statement(h))
            .validate(|s, e, emitter| {
                // a definition or a commit whose left side is no `place` says so, whatever else is wrong (B.3.3 item 4)
                let written_place = match &s.kind {
                    SyntaxStatementKind::Commit { place, .. } => Some(place),
                    SyntaxStatementKind::Expression { expression, .. } => match &expression.kind {
                        SyntaxExpressionKind::Assign { op: None, left, .. } => Some(&**left),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(place) = written_place.filter(|place| !SourceParser::is_place(place)) {
                    emitter.emit(Rich::custom(place.span.0, ParseDiagnostics::not_a_place()));
                    return ModuleItem { meta: SyntaxMetadata::default(), public: false, kind: ModuleItemKind::Error, span: Location(e.span()) };
                }
                if matches!(&s.kind, SyntaxStatementKind::Expression { expression: expr, .. } if matches!(expr.kind, SyntaxExpressionKind::Error)) {
                    // a `name!(..)` parsed as the statement it is: its `E0901` is already reported
                    return ModuleItem { meta: SyntaxMetadata::default(), public: false, kind: ModuleItemKind::Error, span: Location(e.span()) };
                }
                let what = match &s.kind {
                    SyntaxStatementKind::Commit { .. } => "a commit (`<-`)",
                    SyntaxStatementKind::Contribution { .. } => "a contribution (`+>`)",
                    SyntaxStatementKind::Reaction(_) => "`on`",
                    _ => "an expression statement",
                };
                let d = ParseCheck::misplaced(
                    check::ParseCheckContext::Module,
                    what,
                    s.span.0,
                    "",
                    "a commit belongs in a reaction (`on event { .. }`) of a `digital` block, a contribution or a call statement (`bound_step(dt);`) in an `analog` block; a module body holds declarations and definitions",
                );
                emitter.emit(Rich::custom(
                    s.span.0,
                    Custom { code: "E0404", message: d.message.clone(), help: d.help.clone() },
                ));
                ModuleItem { meta: SyntaxMetadata::default(), public: false, kind: ModuleItemKind::Error, span: Location(e.span()) }
            })
            .boxed();
        let item = ModuleGrammar::generation_of(h, TokenInput::first_of(vec![leaf, def]), Some(stray), wrap).labelled("module item").boxed();
        Recovery::recover_unless(
            item,
            true,
            |span| ModuleItem { meta: SyntaxMetadata::default(), public: false, kind: ModuleItemKind::Error, span: Location(span) },
            unless,
        )
    }

    // ---- modules ----------------------------------------------------------------------------------

    /// `[extern "abi"] module Name<G>(ports) [-> T] [where cond] { items [result] }`
    pub(crate) fn module_declaration<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, ItemKind> {
        let port = ItemGrammar::meta(h)
            .then(ItemGrammar::direction().or_not())
            .then(TokenInput::identifier())
            .then_ignore(TokenInput::punctuation(Punctuation::Colon))
            .then(h.value_type.clone())
            .then(TokenInput::punctuation(Punctuation::Eq).ignore_then(h.expression.clone()).or_not())
            .map_with(|((((meta, dir), name), ty), default), e| SyntaxPort {
                meta,
                direction: dir,
                name,
                value_type: ty,
                default,
                span: Location(e.span()),
            });
        // A port that fails to parse is skipped to the next `,` or the closing
        // `)` and dropped: the module keeps its other ports and its body.
        let bad_port = any()
            .filter(|t: &Token| !matches!(t, Token::Punctuation(Punctuation::Comma | Punctuation::RightParenthesis | Punctuation::RightBracket | Punctuation::RightBrace)))
            .ignore_then(
                choice((
                    any().filter(|t: &Token| matches!(t, Token::Punctuation(Punctuation::LeftParenthesis | Punctuation::LeftBracket | Punctuation::LeftBrace))).rewind().ignore_then(Recovery::skip_group()),
                    any().filter(|t: &Token| !matches!(t, Token::Punctuation(Punctuation::Comma | Punctuation::RightParenthesis | Punctuation::RightBracket | Punctuation::RightBrace))).ignored(),
                ))
                .repeated(),
            )
            .to(None);
        let ports = port
            .map(Some)
            .recover_with(via_parser(bad_port))
            .separated_by(TokenInput::punctuation(Punctuation::Comma))
            .allow_trailing()
            .collect::<Vec<_>>()
            .map(|ports| ports.into_iter().flatten().collect::<Vec<SyntaxPort>>())
            .delimited_by(TokenInput::punctuation(Punctuation::LeftParenthesis), TokenInput::punctuation(Punctuation::RightParenthesis));
        // The body's last expression is the result, not an item to skip.
        let result_ahead = h
            .expression
            .clone()
            .then(just(Token::Punctuation(Punctuation::RightBrace)))
            .rewind()
            .ignored()
            .boxed();
        let body = ModuleGrammar::recover_item(h, Some(result_ahead))
            .repeated()
            .collect::<Vec<_>>()
            .then(h.expression.clone().or_not())
            .delimited_by(TokenInput::punctuation(Punctuation::LeftBrace), TokenInput::punctuation(Punctuation::RightBrace));
        TokenInput::keyword(Keyword::Extern)
            .ignore_then(TokenInput::string_literal())
            .or_not()
            .then_ignore(TokenInput::keyword(Keyword::Module))
            .then(TokenInput::identifier())
            .then(GenericsGrammar::parameters(h).or_not())
            .then(ports)
            .then(TokenInput::punctuation(Punctuation::Arrow).ignore_then(h.value_type.clone()).or_not())
            .then(ItemGrammar::where_clause(h))
            .then(body)
            .map(|((((((abi, name), generics), ports), ret), where_), (body, result))| {
                ItemKind::Module(SyntaxModuleDeclaration { abi, name, generics, ports, return_type: ret, where_, body, result })
            })
            .validate(|kind, _, emitter| {
                // E0302: a result expression needs the `-> T` head (§8 rule 3).
                if let ItemKind::Module(m) = &kind {
                    if let (None, Some(result)) = (&m.return_type, &m.result) {
                        emitter.emit(Rich::custom(
                            result.span.0,
                            Custom {
                                code: "E0302",
                                message: "a module without `-> T` cannot end with an expression".into(),
                                help: Some("declare the result type: `module M(..) -> T { .. }`".into()),
                            },
                        ));
                    }
                }
                kind
            })
            .boxed()
    }

    // ---- aliases ----------------------------------------------------------------------------------

    /// `alias Name`: the contextual keyword `alias` before an identifier (A.1), which opens an alias item. Consumes the two
    /// tokens; callers that only look ahead rewind it.
    pub(crate) fn alias_head<'a, I: In<'a>>() -> impl Parser<'a, I, (), Extra<'a>> + Clone {
        ModuleGrammar::word("alias").then(select! { Token::Identifier(_) => () }).ignored()
    }

    /// `E0383`: an alias written in `place` (a module body, a block, a function body) instead of at namespace scope (§8.6.1).
    pub(crate) fn alias_out_of_namespace(place: &str) -> Custom {
        Custom {
            code: "E0383",
            message: format!("an alias declared in {place}"),
            help: Some("an alias is an item of a namespace: declare it in the file or in a `mod`, beside the modules".into()),
        }
    }

    /// `alias Name<G> = Target { name: value, .. };` (§8.6). The block is the one of a template; without it the alias binds
    /// nothing.
    pub(crate) fn alias_declaration<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, ItemKind> {
        ModuleGrammar::word("alias")
            .ignore_then(TokenInput::identifier())
            .then(GenericsGrammar::parameters(h).or_not())
            .then_ignore(TokenInput::punctuation(Punctuation::Eq))
            .then(TypeGrammar::path(h, false))
            .then(ExpressionGrammar::field_values(h).or_not())
            .then_ignore(TokenInput::punctuation(Punctuation::Semi))
            .map(|(((name, generics), target), bindings)| ItemKind::Alias(AliasDeclaration { name, generics, target, bindings }))
            .boxed()
    }

    // ---- behavior blocks --------------------------------------------------------------------------

    /// `on event { stmts and commits }`; the event is an expression that does
    /// not take a struct literal, so the `{` opens the body.
    fn reaction<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, SyntaxReaction> {
        TokenInput::keyword(Keyword::On)
            .ignore_then(ExpressionGrammar::head_value(h))
            .then(h.block.clone())
            .map(|(event, body)| SyntaxReaction { event, body })
            .boxed()
    }

    /// One item of a `digital` block: a reaction or a generation over reactions.
    /// A bare statement is parsed so that `E0434` can name it.
    fn digital_item<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, DigitalItem> {
        let reaction = ItemGrammar::meta(h)
            .then(ModuleGrammar::reaction(h))
            .map_with(|(meta, r), e| DigitalItem { meta, kind: DigitalItemKind::Reaction(r), span: Location(e.span()) })
            .boxed();
        let wrap = |g: SyntaxGeneration<DigitalItem>, meta: SyntaxMetadata| DigitalItem { span: g.span, meta, kind: DigitalItemKind::Generation(g) };
        let stray = ExpressionGrammar::statement(h)
            .validate(|_, e, emitter| {
                emitter.emit(Rich::custom(
                    e.span(),
                    Custom {
                        code: "E0434",
                        message: "a statement outside a reaction in a `digital` block".into(),
                        help: Some("a `digital` block holds reactions: `on event { .. }`".into()),
                    },
                ));
                DigitalItem { meta: SyntaxMetadata::default(), kind: DigitalItemKind::Error, span: Location(e.span()) }
            })
            .boxed();
        let item = ModuleGrammar::generation_of(h, reaction, Some(stray), wrap).labelled("reaction").boxed();
        Recovery::recover(item, true, |span| DigitalItem { meta: SyntaxMetadata::default(), kind: DigitalItemKind::Error, span: Location(span) })
    }

    /// The span of the trailing expression `statement` is, if it is one: an expression with no `;` that is not block-like
    /// (an `if`, a `match`, a loop or a block stands as a statement without it).
    fn trailing_value(statement: &SyntaxStatement) -> Option<Span> {
        let SyntaxStatementKind::Expression { expression, semi: false } = &statement.kind else { return None };
        let block_like = matches!(
            expression.kind,
            SyntaxExpressionKind::Block(_) | SyntaxExpressionKind::If { .. } | SyntaxExpressionKind::Match { .. } | SyntaxExpressionKind::While { .. } | SyntaxExpressionKind::Loop { .. } | SyntaxExpressionKind::For { .. }
        );
        (!block_like).then_some(expression.span.0)
    }

    /// `analog [<names>] for Path { stmts }` or `digital [<names>] for Path { reactions }`.
    pub(crate) fn behavior_block<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, ItemKind> {
        let names = TokenInput::identifier()
            .separated_by(TokenInput::punctuation(Punctuation::Comma))
            .at_least(1)
            .collect::<Vec<_>>()
            .delimited_by(TokenInput::punctuation(Punctuation::LessThan), TokenInput::punctuation(Punctuation::GreaterThan));
        // `analog` and `digital` are keywords only in front of `for` or `<`.
        let head = |name: &'static str| {
            ModuleGrammar::word(name)
                .ignore_then(names.clone().or_not())
                .then_ignore(TokenInput::keyword(Keyword::For))
                .then(TypeGrammar::path(h, false))
        };
        let analog = head("analog")
            .then(
                ExpressionGrammar::statement(h)
                    .repeated()
                    .collect::<Vec<_>>()
                    .delimited_by(TokenInput::punctuation(Punctuation::LeftBrace), TokenInput::punctuation(Punctuation::RightBrace))
                    .validate(|stmts: Vec<SyntaxStatement>, _, emitter| {
                        if let Some(span) = stmts.last().and_then(ModuleGrammar::trailing_value) {
                            emitter.emit(Rich::custom(
                                span,
                                Custom { code: "E0900", message: "an `analog` block holds statements and no trailing expression".into(), help: Some("end the statement with `;`".into()) },
                            ));
                        }
                        stmts
                    }),
            )
            .map(|((names, target), stmts)| {
                ItemKind::Behavior(BehaviorBlock {
                    kind: BehaviorKind::Analog,
                    names: names.unwrap_or_default(),
                    target,
                    body: BehaviorBody::Analog(stmts),
                })
            })
            .boxed();
        let digital = head("digital")
            .then(
                ModuleGrammar::digital_item(h)
                    .repeated()
                    .collect::<Vec<_>>()
                    .delimited_by(TokenInput::punctuation(Punctuation::LeftBrace), TokenInput::punctuation(Punctuation::RightBrace)),
            )
            .map(|((names, target), items)| {
                ItemKind::Behavior(BehaviorBlock {
                    kind: BehaviorKind::Digital,
                    names: names.unwrap_or_default(),
                    target,
                    body: BehaviorBody::Digital(items),
                })
            })
            .boxed();
        TokenInput::first_of(vec![analog, digital])
    }
}
