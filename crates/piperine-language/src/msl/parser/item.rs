//! Rust items (`fn`, `struct`, `enum`, `impl`, `trait`, `const`, `use`,
//! `mod`), attributes and doc comments.

use super::*;

/// The item grammar: attributes, doc comments, functions, structs, enums, impls, traits, constants and `use` trees.
pub(crate) struct ItemGrammar;

impl ItemGrammar {
    /// Doc comments and attributes in front of a declaration.
    pub(crate) fn meta<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, SyntaxMetadata> {
        /// One entry in front of a declaration.
        #[derive(Clone)]
        enum One {
            Doc(SyntaxDoc),
            Attribute(SyntaxAttribute),
            /// An inner attribute `#![..]`: removed, reported, dropped.
            Inner,
        }
        let doc = select! { Token::DocOuter(text) => (text, false), Token::DocOuterBlock(text) => (text, true) }
            .map_with(|(text, block), e| One::Doc(SyntaxDoc { text, block, span: Location(e.span()) }));

        let arg = choice((
            TokenInput::literal().map(AttributeArgument::Literal),
            TokenInput::identifier().then_ignore(TokenInput::punctuation(Punctuation::Eq)).then(TokenInput::literal()).map(|(n, l)| AttributeArgument::NameValue(n, l)),
            TypeGrammar::path(h, false).map(AttributeArgument::Path),
            ItemGrammar::keyword_stage().map(AttributeArgument::Path),
        ));
        let input = choice((
            TokenInput::punctuation(Punctuation::Eq).ignore_then(h.expression.clone()).map(AttributeInput::Eq),
            arg.separated_by(TokenInput::punctuation(Punctuation::Comma))
                .allow_trailing()
                .collect::<Vec<_>>()
                .delimited_by(TokenInput::punctuation(Punctuation::LeftParenthesis), TokenInput::punctuation(Punctuation::RightParenthesis))
                .map(AttributeInput::List),
            empty().to(AttributeInput::None),
        ));
        let attr = TokenInput::punctuation(Punctuation::Pound)
            .ignore_then(
                TypeGrammar::path(h, false)
                    .then(input)
                    .delimited_by(TokenInput::punctuation(Punctuation::LeftBracket), TokenInput::punctuation(Punctuation::RightBracket)),
            )
            .map_with(|(path, input), e| One::Attribute(SyntaxAttribute { path, input, span: Location(e.span()) }));

        let inner = TokenInput::punctuation(Punctuation::Pound)
            .ignore_then(TokenInput::punctuation(Punctuation::Not))
            .ignore_then(Recovery::skip_group())
            .validate(|_, e, emitter| {
                emitter.emit(ParseDiagnostics::removed("inner attributes", e.span()));
                One::Inner
            });
        choice((doc, inner, attr))
            .repeated()
            .collect::<Vec<_>>()
            .map(|all| {
                let mut m = SyntaxMetadata::default();
                for one in all {
                    match one {
                        One::Doc(d) => m.docs.push(d),
                        One::Attribute(a) => m.attributes.push(a),
                        One::Inner => {}
                    }
                }
                m
            })
            .boxed()
    }

    /// The one keyword an attribute argument may be: `const`, the first stage of `#[stage(const)]` (A.1), read as the
    /// one-segment path it names.
    fn keyword_stage<'a, I: In<'a>>() -> P<'a, I, SyntaxPath> {
        TokenInput::keyword(Keyword::Const)
            .map_with(|_, e| SyntaxPath {
                segments: vec![SyntaxPathSegment { identifier: Identifier { name: "const".to_string(), raw: false, span: Location(e.span()) }, arguments: None }],
                span: Location(e.span()),
            })
            .boxed()
    }

    /// Docs and attributes where Rust takes an outer attribute but the language
    /// does not (a parameter, a generic parameter, a struct-literal field): one
    /// `E0900` (B.3.6), the comments and attributes dropped.
    pub(crate) fn rejected_meta<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, ()> {
        ItemGrammar::meta(h)
            .validate(|m, e, emitter| {
                if !m.docs.is_empty() || !m.attributes.is_empty() {
                    emitter.emit(ParseDiagnostics::removed("attributes and doc comments on a generic parameter", e.span()));
                }
            })
            .boxed()
    }

    /// The attributes in front of a function parameter are kept (`#[stage(S)]`, A.1; any other is `E0904` when the
    /// attributes are checked); a doc comment there is the removed form (`E0900`, B.3.6), dropped.
    pub(crate) fn parameter_meta<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, SyntaxMetadata> {
        ItemGrammar::meta(h)
            .validate(|mut written, e, emitter| {
                if !written.docs.is_empty() {
                    emitter.emit(ParseDiagnostics::removed("attributes and doc comments on a generic parameter", e.span()));
                    written.docs.clear();
                }
                written
            })
            .boxed()
    }

    /// `where ..` on a struct, enum, trait or impl: every `where` there is the
    /// removed trait-bound form (B.3.6); reported at `where`, the clause skipped.
    fn removed_where<'a, I: In<'a>>() -> P<'a, I, ()> {
        TokenInput::keyword(Keyword::Where)
            .map_with(|_, e| e.span())
            .then_ignore(Recovery::skip_head_rest())
            .validate(|at, _, emitter| emitter.emit(ParseDiagnostics::removed("trait-bound `where` clauses", at)))
            .or_not()
            .ignored()
            .boxed()
    }

    /// A port direction: `in` or `out`.
    pub(crate) fn direction<'a, I: In<'a>>() -> impl Parser<'a, I, Direction, Extra<'a>> + Clone {
        choice((TokenInput::keyword(Keyword::In).to(Direction::In), TokenInput::keyword(Keyword::Out).to(Direction::Out)))
    }

    /// `fn name<G>(params) -> T where cond { body }` or `... ;`, with the
    /// optional `extern "C"` in front (a `const` before `fn` is reported, B.3.6).
    pub(crate) fn fn_declaration<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, FnDeclaration> {
        // E0143: a signature has no default value and no variadic parameter.
        let signature_error = |span: Span, what: &str| {
            Rich::custom(
                span,
                Custom {
                    code: "E0143",
                    message: format!("{what} in a function signature"),
                    help: Some("a function takes a fixed list of `name: type` parameters; model optional values with `Option<T>`".into()),
                },
            )
        };
        let default_value = TokenInput::punctuation(Punctuation::Eq).ignore_then(h.expression.clone()).map_with(|_, e| e.span());
        // `&self` and `&mut self` receivers are removed (B.3.6): reported, read as `self`.
        let ref_receiver = TokenInput::reference_head().then_ignore(TokenInput::keyword(Keyword::SelfLower)).validate(|_, e, emitter| {
            emitter.emit(Rich::custom(
                e.span(),
                Custom {
                    code: "E0101",
                    message: "references and borrows are not part of the language".into(),
                    help: Some("write `self`: a method takes `self` and returns what it changed".into()),
                },
            ));
            SyntaxFnParam::SelfValue(Location(e.span()))
        });
        // `mut x: T`: the marker is a reserved word (`E0903`), the parameter is read as a plain one.
        let marked_param = choice((TokenInput::keyword(Keyword::Mut).to(Keyword::Mut), TokenInput::keyword(Keyword::Ref).to(Keyword::Ref)))
            .map_with(|word, e| (word, e.span()))
            .then(TokenInput::identifier())
            .then_ignore(TokenInput::punctuation(Punctuation::Colon))
            .then(h.value_type.clone())
            .validate(|(((word, at), name), ty), e, emitter| {
                emitter.emit(ReservedMarker::report(word, at));
                SyntaxFnParam::Named { meta: SyntaxMetadata::default(), name, value_type: ty, span: Location(e.span()) }
            });
        // `(a, b): T`: a parameter is a plain name.
        let pattern_param = any()
            .filter(|t: &Token| {
                matches!(t, Token::Punctuation(Punctuation::LeftParenthesis | Punctuation::LeftBracket | Punctuation::And | Punctuation::Underscore))
            })
            .rewind()
            .ignore_then(h.pattern1.clone())
            .then_ignore(TokenInput::punctuation(Punctuation::Colon))
            .then_ignore(h.value_type.clone())
            .validate(|_, e, emitter| {
                emitter.emit(ParseDiagnostics::removed("pattern parameters", e.span()));
                SyntaxFnParam::Error(Location(e.span()))
            });
        let param = ItemGrammar::parameter_meta(h).then(TokenInput::first_of(vec![
            TokenInput::keyword(Keyword::SelfLower).map_with(|_, e| SyntaxFnParam::SelfValue(Location(e.span()))).boxed(),
            ref_receiver.boxed(),
            TokenInput::identifier()
                .then_ignore(TokenInput::punctuation(Punctuation::Colon))
                .then(h.value_type.clone())
                .then(default_value.or_not())
                .validate(move |((name, ty), default), e, emitter| {
                    if let Some(span) = default {
                        emitter.emit(signature_error(span, "a default value"));
                    }
                    SyntaxFnParam::Named { meta: SyntaxMetadata::default(), name, value_type: ty, span: Location(e.span()) }
                })
                .boxed(),
            marked_param.boxed(),
            TokenInput::punctuation(Punctuation::DotDot)
                .ignore_then(TokenInput::identifier())
                .then_ignore(TokenInput::punctuation(Punctuation::Colon))
                .then(h.value_type.clone())
                .map_with(|(name, ty), e| SyntaxFnParam::Variadic { meta: SyntaxMetadata::default(), name, value_type: ty, span: Location(e.span()) })
                .boxed(),
            TokenInput::punctuation(Punctuation::DotDotDot)
                .validate(move |_, e, emitter| {
                    emitter.emit(signature_error(e.span(), "a variadic parameter"));
                    SyntaxFnParam::Error(Location(e.span()))
                })
                .boxed(),
            pattern_param.boxed(),
        ]))
        .validate(|(written, parameter), e, emitter| {
            if matches!(parameter, SyntaxFnParam::SelfValue(_)) && !written.attributes.is_empty() {
                emitter.emit(Rich::custom(
                    e.span(),
                    Custom {
                        code: "E0904",
                        message: "an attribute on `self` is not one A.1 allows".into(),
                        help: Some("only `#[stage(S)]` stands on a parameter, and `self` has none".into()),
                    },
                ));
            }
            parameter.with_meta(written)
        });
        let removed_const = TokenInput::keyword(Keyword::Const)
            .map_with(|_, e| e.span())
            .then_ignore(TokenInput::keyword(Keyword::Fn).rewind())
            .validate(|at, _, emitter| emitter.emit(ParseDiagnostics::removed("`const fn`", at)))
            .or_not();
        removed_const
            .ignore_then(TokenInput::keyword(Keyword::Extern).ignore_then(TokenInput::string_literal()).or_not())
            .then_ignore(TokenInput::keyword(Keyword::Fn))
            .then(TokenInput::identifier())
            .then(GenericsGrammar::parameters(h).or_not())
            .then(
                param
                    .separated_by(TokenInput::punctuation(Punctuation::Comma))
                    .allow_trailing()
                    .collect::<Vec<_>>()
                    .delimited_by(TokenInput::punctuation(Punctuation::LeftParenthesis), TokenInput::punctuation(Punctuation::RightParenthesis)),
            )
            .then(TokenInput::punctuation(Punctuation::Arrow).ignore_then(h.value_type.clone()).or_not())
            .then(ItemGrammar::where_clause(h))
            .then(choice((h.block.clone().map(Some), TokenInput::punctuation(Punctuation::Semi).to(None))))
            .map(|((((((abi, name), generics), params), ret), where_), body)| FnDeclaration {
                abi,
                name,
                generics,
                params,
                return_type: ret,
                where_,
                body,
            })
            .boxed()
    }

    /// `where cond` after a head; a trait-bound clause (`where T: Tr`) is removed
    /// (B.3.6): reported at `where`, the bounds skipped, `T` kept as the condition.
    pub(crate) fn where_clause<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, Option<SyntaxExpression>> {
        TokenInput::keyword(Keyword::Where)
            .map_with(|_, e| e.span())
            .then(h.expression_namespace.clone())
            .then(TokenInput::punctuation(Punctuation::Colon).ignore_then(Recovery::skip_to_end()).or_not())
            // `where a, b`: one condition only. The comma is the fault; the rest
            // of the head is skipped up to its `{` or `;`, so the item survives.
            .then(
                TokenInput::punctuation(Punctuation::Comma)
                    .map_with(|_, e| e.span())
                    .then_ignore(Recovery::skip_head_rest())
                    .or_not(),
            )
            .validate(|(((at, cond), bounds), comma), _, emitter| {
                if bounds.is_some() {
                    emitter.emit(ParseDiagnostics::removed("trait-bound `where` clauses", at));
                }
                if let Some(span) = comma {
                    emitter.emit(Rich::custom(
                        span,
                        Custom {
                            code: "E0900",
                            message: "a `where` clause takes one condition".into(),
                            help: Some("join the conditions with `&&`".into()),
                        },
                    ));
                }
                cond
            })
            .or_not()
            .boxed()
    }

    /// `const NAME: ty = value;` (the value is optional in a trait).
    fn const_item<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, ConstItem> {
        TokenInput::keyword(Keyword::Const)
            .ignore_then(TokenInput::identifier())
            .then_ignore(TokenInput::punctuation(Punctuation::Colon))
            .then(h.value_type.clone())
            .then(TokenInput::punctuation(Punctuation::Eq).ignore_then(h.expression.clone()).or_not())
            .then_ignore(TokenInput::punctuation(Punctuation::Semi))
            .map(|((name, ty), value)| ConstItem { name, value_type: ty, value })
            .boxed()
    }

    /// Returns a parser for the functions and constants in an implementation or trait body, reporting and dropping associated types.
    fn impl_items<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, Vec<ImplItem>> {
        let item = ItemGrammar::meta(h)
            .then(TokenInput::visibility().or_not())
            .then(choice((
                ItemGrammar::fn_declaration(h).map(ImplItemKind::Fn),
                ItemGrammar::const_item(h).map(ImplItemKind::Const),
            )))
            .map_with(|((meta, public), kind), e| {
                Some(ImplItem { meta, public: public.is_some(), kind, span: Location(e.span()) })
            });
        // `type X;` and `type X = T;` are removed (B.3.6): reported, dropped.
        let associated_type = ItemGrammar::meta(h)
            .then(TokenInput::visibility().or_not())
            .ignore_then(TokenInput::keyword(Keyword::Type).map_with(|_, e| e.span()))
            .then_ignore(Recovery::skip_to_end())
            .then_ignore(TokenInput::punctuation(Punctuation::Semi).or_not())
            .validate(|at, _, emitter| {
                emitter.emit(ParseDiagnostics::removed("associated types", at));
                None
            });
        TokenInput::first_of(vec![item.boxed(), associated_type.boxed()])
            .repeated()
            .collect::<Vec<_>>()
            .map(|items| items.into_iter().flatten().collect())
            .delimited_by(TokenInput::punctuation(Punctuation::LeftBrace), TokenInput::punctuation(Punctuation::RightBrace))
            .boxed()
    }

    /// `{ fields }`, `( fields );` or `;`.
    fn fields<'a, I: In<'a>>(h: &Handles<'a, I>, unit_semi: bool) -> P<'a, I, Fields> {
        let named_field = ItemGrammar::meta(h)
            .then(TokenInput::visibility().or_not())
            .then(ItemGrammar::direction().or_not())
            .then(TokenInput::identifier())
            .then_ignore(TokenInput::punctuation(Punctuation::Colon))
            .then(h.value_type.clone())
            .then(TokenInput::punctuation(Punctuation::Eq).ignore_then(h.expression.clone()).or_not())
            .map_with(|(((((meta, public), dir), name), ty), init), e| SyntaxField {
                meta,
                public: public.is_some(),
                direction: dir,
                name: Some(name),
                value_type: ty,
                initial_value: init,
                span: Location(e.span()),
            });
        let named = named_field
            .separated_by(TokenInput::punctuation(Punctuation::Comma))
            .allow_trailing()
            .collect::<Vec<_>>()
            .delimited_by(TokenInput::punctuation(Punctuation::LeftBrace), TokenInput::punctuation(Punctuation::RightBrace))
            .map(Fields::Named);
        let tuple_field = ItemGrammar::meta(h)
            .then(TokenInput::visibility().or_not())
            .then(h.value_type.clone())
            .map_with(|((meta, public), ty), e| SyntaxField {
                meta,
                public: public.is_some(),
                direction: None,
                name: None,
                value_type: ty,
                initial_value: None,
                span: Location(e.span()),
            });
        let tuple = tuple_field
            .separated_by(TokenInput::punctuation(Punctuation::Comma))
            .allow_trailing()
            .collect::<Vec<_>>()
            .delimited_by(TokenInput::punctuation(Punctuation::LeftParenthesis), TokenInput::punctuation(Punctuation::RightParenthesis))
            .map(Fields::Tuple);
        if unit_semi {
            choice((named, tuple.then_ignore(TokenInput::punctuation(Punctuation::Semi)), TokenInput::punctuation(Punctuation::Semi).to(Fields::Unit))).boxed()
        } else {
            choice((named, tuple, empty().to(Fields::Unit))).boxed()
        }
    }

    /// `a::b::{c, d as e, *}`.
    fn use_tree<'a, I: In<'a>>() -> P<'a, I, UseTree> {
        recursive(|tree| {
            let prefix = TokenInput::path_identifier().then_ignore(TokenInput::punctuation(Punctuation::ColonColon)).repeated().collect::<Vec<_>>();
            let group = tree
                .separated_by(TokenInput::punctuation(Punctuation::Comma))
                .allow_trailing()
                .collect::<Vec<_>>()
                .delimited_by(TokenInput::punctuation(Punctuation::LeftBrace), TokenInput::punctuation(Punctuation::RightBrace));
            let alias = TokenInput::keyword(Keyword::As).ignore_then(TokenInput::identifier()).or_not();
            let end = choice((
                TokenInput::punctuation(Punctuation::Star).to(None),
                group.map(|g| Some(Err(g))),
                TokenInput::path_identifier().then(alias).map(|(last, alias)| Some(Ok((last, alias)))),
            ));
            prefix.then(end).map_with(|(mut path, end), e| {
                let kind = match end {
                    None => UseKind::Glob,
                    Some(Err(group)) => UseKind::Group(group),
                    Some(Ok((last, alias))) => {
                        path.push(last);
                        UseKind::Simple { alias }
                    }
                };
                UseTree { path, kind, span: Location(e.span()) }
            })
        })
        .boxed()
    }

    /// The item parser: Rust items (natures, modules and behavior blocks join
    /// it with their own tasks).
    pub(crate) fn definition<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, Item> {
        let struct_decl = TokenInput::keyword(Keyword::Extern)
            .ignore_then(TokenInput::string_literal())
            .or_not()
            .then_ignore(TokenInput::keyword(Keyword::Struct))
            .then(TokenInput::identifier())
            .then(GenericsGrammar::parameters(h).or_not())
            .then_ignore(ItemGrammar::removed_where())
            .then(ItemGrammar::fields(h, true))
            .map(|(((abi, name), generics), fields)| ItemKind::Struct(StructDeclaration { abi, name, generics, fields }));

        let variant = ItemGrammar::meta(h)
            .then(TokenInput::identifier())
            .then(ItemGrammar::fields(h, false))
            .then(TokenInput::punctuation(Punctuation::Eq).ignore_then(h.expression.clone()).or_not())
            .map_with(|(((meta, name), fields), discriminant), e| SyntaxVariant {
                meta,
                name,
                fields,
                discriminant,
                span: Location(e.span()),
            });
        let enum_decl = TokenInput::keyword(Keyword::Enum)
            .ignore_then(TokenInput::identifier())
            .then(GenericsGrammar::parameters(h).or_not())
            .then_ignore(ItemGrammar::removed_where())
            .then(
                variant
                    .separated_by(TokenInput::punctuation(Punctuation::Comma))
                    .allow_trailing()
                    .collect::<Vec<_>>()
                    .delimited_by(TokenInput::punctuation(Punctuation::LeftBrace), TokenInput::punctuation(Punctuation::RightBrace)),
            )
            .map(|((name, generics), variants)| ItemKind::Enum(EnumDeclaration { name, generics, variants }));

        let impl_block = TokenInput::keyword(Keyword::Impl)
            .ignore_then(GenericsGrammar::parameters(h).or_not())
            .then(h.value_type.clone())
            .then(TokenInput::keyword(Keyword::For).ignore_then(h.value_type.clone()).or_not())
            .then_ignore(ItemGrammar::removed_where())
            .then(ItemGrammar::impl_items(h))
            .try_map(|(((generics, first), second), items), span| match second {
                None => Ok(ItemKind::Impl(ImplBlock { generics, trait_: None, self_value_type: first, items })),
                Some(self_ty) => match first.kind {
                    SyntaxTypeKind::Path(trait_) => {
                        Ok(ItemKind::Impl(ImplBlock { generics, trait_: Some(trait_), self_value_type: self_ty, items }))
                    }
                    _ => Err(Rich::custom(
                        span,
                        Custom { code: "E0900", message: "the trait of an `impl` must be a path".into(), help: None },
                    )),
                },
            });

        let trait_decl = TokenInput::keyword(Keyword::Extern)
            .ignore_then(TokenInput::string_literal())
            .or_not()
            .then_ignore(TokenInput::keyword(Keyword::Trait))
            .then(TokenInput::identifier())
            .then(GenericsGrammar::parameters(h).or_not())
            .then(
                TokenInput::punctuation(Punctuation::Colon)
                    .ignore_then(TypeGrammar::path(h, false).separated_by(TokenInput::punctuation(Punctuation::Plus)).at_least(1).collect::<Vec<_>>())
                    .or_not(),
            )
            .then_ignore(ItemGrammar::removed_where())
            .then(ItemGrammar::impl_items(h))
            .map(|((((abi, name), generics), supertraits), items)| {
                ItemKind::Trait(TraitDeclaration { abi, name, generics, supertraits: supertraits.unwrap_or_default(), items })
            });

        // A leading `::` is removed (B.3.6): reported at the `::`, the tree kept.
        let use_decl = TokenInput::keyword(Keyword::Use)
            .ignore_then(TokenInput::punctuation(Punctuation::ColonColon).map_with(|_, e| e.span()).or_not())
            .then(ItemGrammar::use_tree())
            .then_ignore(TokenInput::punctuation(Punctuation::Semi))
            .validate(|(leading, tree), _, emitter| {
                if let Some(at) = leading {
                    emitter.emit(ParseDiagnostics::removed("a leading `::`", at));
                }
                ItemKind::Use(tree)
            });

        let mod_decl = TokenInput::keyword(Keyword::Mod)
            .ignore_then(TokenInput::identifier())
            .then(choice((
                TokenInput::punctuation(Punctuation::Semi).to(None),
                h.item
                    .clone()
                    .repeated()
                    .collect::<Vec<_>>()
                    .delimited_by(TokenInput::punctuation(Punctuation::LeftBrace), TokenInput::punctuation(Punctuation::RightBrace))
                    .map(Some),
            )))
            .map(|(name, items)| ItemKind::Mod(ModItem { name, items }));

        let macro_rules = select! { Token::Identifier(s) if s == "macro_rules" => () }
            .ignore_then(TokenInput::punctuation(Punctuation::Not))
            .ignore_then(TokenInput::identifier().or_not())
            .ignore_then(Recovery::skip_group())
            .validate(|_, e, emitter| {
                emitter.emit(ParseDiagnostics::macro_error(e.span()));
                ItemKind::Error
            });

        // `type`, `static`, `union` and `extern` blocks are removed (B.3.6): each is
        // reported once at its keyword, its rest skipped, and the item kept as an error.
        let skipped = |first: P<'a, I, Span>, row: &'static str| {
            first
                .then_ignore(Recovery::skip_to_end())
                .then_ignore(TokenInput::punctuation(Punctuation::Semi).or_not())
                .validate(move |at, _, emitter| {
                    emitter.emit(ParseDiagnostics::removed(row, at));
                    ItemKind::Error
                })
                .boxed()
        };
        let type_alias = skipped(TokenInput::keyword(Keyword::Type).map_with(|_, e| e.span()).boxed(), "type aliases");
        let static_item = skipped(TokenInput::keyword(Keyword::Static).map_with(|_, e| e.span()).boxed(), "`static` items");
        let union_item = select! { Token::Identifier(s) if s == "union" => () }
            .map_with(|_, e| e.span())
            .then_ignore(TokenInput::identifier())
            .then_ignore(GenericsGrammar::parameters(h).or_not())
            .then_ignore(Recovery::skip_group())
            .validate(|at, _, emitter| {
                emitter.emit(ParseDiagnostics::removed("`union` items", at));
                ItemKind::Error
            })
            .boxed();
        let extern_crate = skipped(
            TokenInput::keyword(Keyword::Extern).map_with(|_, e| e.span()).then_ignore(TokenInput::keyword(Keyword::Crate)).boxed(),
            "`extern crate` items",
        );
        let extern_block = TokenInput::keyword(Keyword::Extern)
            .map_with(|_, e| e.span())
            .then_ignore(TokenInput::string_literal().or_not())
            .then_ignore(Recovery::skip_group())
            .validate(|at, _, emitter| {
                emitter.emit(ParseDiagnostics::removed("`extern` blocks", at));
                ItemKind::Error
            })
            .boxed();

        // A `name!(..)` at the file's top: the macro's own `E0901`, named by the statement it parses as. It is tried
        // last, so `macro_rules!` keeps its own item.
        let stray_macro = TokenInput::macro_head()
            .ignore_then(ExpressionGrammar::statement(h))
            .map(|_| ItemKind::Error)
            .boxed();
        let kind = TokenInput::first_of(vec![
            ItemGrammar::fn_declaration(h).map(ItemKind::Fn).boxed(),
            ItemGrammar::const_item(h).map(|c| ItemKind::Const(c)).boxed(),
            struct_decl.boxed(),
            enum_decl.boxed(),
            impl_block.boxed(),
            trait_decl.boxed(),
            use_decl.boxed(),
            mod_decl.boxed(),
            ModuleGrammar::nature_declaration(h),
            ModuleGrammar::module_declaration(h),
            ModuleGrammar::behavior_block(h),
            ModuleGrammar::alias_declaration(h),
            macro_rules.boxed(),
            type_alias,
            static_item,
            union_item,
            extern_crate,
            extern_block,
            stray_macro,
        ]);
        let item = ItemGrammar::meta(h)
            .then(TokenInput::visibility().or_not())
            .then(kind)
            .validate(|((meta, public), kind), e, emitter| {
                // A behavior block has no visibility: the block is kept, `pub` reported.
                if let (Some(at), ItemKind::Behavior(_)) = (public, &kind) {
                    emitter.emit(Rich::custom(
                        at,
                        Custom {
                            code: "E0900",
                            message: "`pub` before a behavior block".into(),
                            help: Some("a behavior block has no visibility: remove `pub`".into()),
                        },
                    ));
                }
                Item { meta, public: public.is_some(), kind, span: Location(e.span()) }
            })
            .labelled("item")
            .boxed();
        Recovery::recover(item, true, |span| Item { meta: SyntaxMetadata::default(), public: false, kind: ItemKind::Error, span: Location(span) })
    }
}
