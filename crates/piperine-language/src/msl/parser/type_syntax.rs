//! Types, paths and generics.

use super::*;

/// The grammar of the generic parameters of a declaration: `<T: Bound = Default, const N: u32 = 4>`.
pub struct GenericsGrammar;

impl GenericsGrammar {
    /// Parse `src` as generic parameters (`<T: Repr = bool, const N: u32>`).
    pub fn parse(src: &str) -> Parsed<Generics> {
        let (tokens, diags) = SourceParser::tokenize_limited(src);
        let input = TokenInput::over(&tokens, src.len());
        let h = Handles::declare();
        ParseDiagnostics::finish(crate::stack::Stack::deep(|| GenericsGrammar::parameters(&h).then_ignore(end()).parse(input).into_output_errors()), diags, &tokens)
    }

    /// `<T: Bound + Bound = Default, const N: u32 = 4>` on a declaration.
    pub(crate) fn parameters<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, Generics> {
        let bounds = TypeGrammar::bound(h).separated_by(TokenInput::punctuation(Punctuation::Plus)).at_least(1).collect::<Vec<_>>();
        let type_param = TokenInput::identifier()
            .then(TokenInput::punctuation(Punctuation::Colon).ignore_then(bounds).or_not())
            .then(TokenInput::punctuation(Punctuation::Eq).ignore_then(h.value_type.clone()).or_not())
            .map_with(|((name, bounds), default), e| SyntaxGenericParam {
                name,
                kind: GenericParamKind::Type { bounds: bounds.unwrap_or_default(), default },
                span: Location(e.span()),
            });
        let const_param = TokenInput::keyword(Keyword::Const)
            .ignore_then(TokenInput::identifier())
            .then_ignore(TokenInput::punctuation(Punctuation::Colon))
            .then(h.value_type.clone())
            .then(TokenInput::punctuation(Punctuation::Eq).ignore_then(TokenInput::literal_expression().or(h.block.clone().map_with(|b: SyntaxBlock, e| {
                SyntaxExpression { span: Location(e.span()), kind: SyntaxExpressionKind::Block(b) }
            }))).or_not())
            .map_with(|((name, ty), default), e| SyntaxGenericParam {
                name,
                kind: GenericParamKind::Const { value_type: ty, default },
                span: Location(e.span()),
            });
        ItemGrammar::rejected_meta(h)
            .ignore_then(choice((const_param, type_param)))
            .separated_by(TokenInput::punctuation(Punctuation::Comma))
            .allow_trailing()
            .collect::<Vec<_>>()
            .delimited_by(TokenInput::punctuation(Punctuation::LessThan), TokenInput::punctuation(Punctuation::GreaterThan))
            .map_with(|params, e| Generics { params, span: Location(e.span()) })
            .boxed()
    }
}

/// The type grammar: types, paths and generic arguments. Each production is a method that returns its parser.
pub struct TypeGrammar;

impl TypeGrammar {
    /// Parse `src` as one type. Lexical diagnostics come first-class in the result.
    pub fn parse(src: &str) -> Parsed<SyntaxType> {
        let (tokens, diags) = SourceParser::tokenize_limited(src);
        let input = TokenInput::over(&tokens, src.len());
        let h = Handles::declare();
        ParseDiagnostics::finish(crate::stack::Stack::deep(|| TypeGrammar::definition(&h).then_ignore(end()).parse(input).into_output_errors()), diags, &tokens)
    }

    /// `Segment (:: Segment)*`. A segment's generic arguments need a turbofish
    /// (`idt::<Heat>`) in an expression path and take `::` optionally in a type
    /// path (`Bit<u8>`); `Fn(A) -> R` is the bound sugar.
    pub(crate) fn path<'a, I: In<'a>>(h: &Handles<'a, I>, in_expr: bool) -> P<'a, I, SyntaxPath> {
        TypeGrammar::path_with_sugar(h, in_expr, false)
    }

    /// A bound path: `Repr`, `Fn(Cell) -> R`.
    fn bound<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, SyntaxPath> {
        TypeGrammar::path_with_sugar(h, false, true)
    }

    /// A path; `in_expr` asks for the turbofish before generic arguments and `sugar` admits `Fn(A) -> R`.
    fn path_with_sugar<'a, I: In<'a>>(h: &Handles<'a, I>, in_expr: bool, sugar: bool) -> P<'a, I, SyntaxPath> {
        let args = if sugar {
            TypeGrammar::generic_arguments(h, in_expr).or(TypeGrammar::fn_sugar(h)).or_not().boxed()
        } else {
            TypeGrammar::generic_arguments(h, in_expr).or_not().boxed()
        };
        let seg = TokenInput::path_identifier().then(args).map(|(ident, args)| SyntaxPathSegment { identifier: ident, arguments: args });
        // A leading `::` is removed (B.3.6): reported at the `::`, the path kept.
        let leading = just(Token::Punctuation(Punctuation::ColonColon)).map_with(|_, e| e.span()).or_not();
        leading
            .then(seg.separated_by(TokenInput::punctuation(Punctuation::ColonColon)).at_least(1).collect::<Vec<_>>())
            .validate(|(leading, segments), e, emitter| {
                if let Some(at) = leading {
                    emitter.emit(ParseDiagnostics::removed("a leading `::`", at));
                }
                SyntaxPath { segments, span: Location(e.span()) }
            })
            .labelled("path")
            .boxed()
    }

    /// `<A, B, 4, { N + 1 }>`, with a required `::` in front when `in_expr`.
    pub(crate) fn generic_arguments<'a, I: In<'a>>(
        h: &Handles<'a, I>,
        in_expr: bool,
    ) -> P<'a, I, GenericArguments> {
        let arg = choice((
            h.block.clone().map_with(|b: SyntaxBlock, e| {
                GenericArgument::Const(SyntaxExpression { span: Location(e.span()), kind: SyntaxExpressionKind::Block(b) })
            }),
            TokenInput::literal_expression().map(GenericArgument::Const),
            TypeGrammar::negative_literal().map(GenericArgument::Const),
            h.value_type.clone().map(GenericArgument::Type),
        ));
        let colons = TokenInput::punctuation(Punctuation::ColonColon);
        let open = if in_expr {
            colons.map(|_| true).boxed()
        } else {
            colons.or_not().map(|c| c.is_some()).boxed()
        };
        open.then(
            arg.separated_by(TokenInput::punctuation(Punctuation::Comma))
                .allow_trailing()
                .collect::<Vec<_>>()
                .delimited_by(TokenInput::punctuation(Punctuation::LessThan), TokenInput::punctuation(Punctuation::GreaterThan)),
        )
        .map_with(|(turbofish, args), e| GenericArguments::Angle { arguments: args, after_double_colon: turbofish, span: Location(e.span()) })
        .boxed()
    }

    /// `- literal`: a negative literal as a const argument (A.5 rule 4).
    fn negative_literal<'a, I: In<'a>>() -> impl Parser<'a, I, SyntaxExpression, Extra<'a>> + Clone {
        TokenInput::punctuation(Punctuation::Minus).ignore_then(TokenInput::literal_expression()).map_with(|inner, e| SyntaxExpression {
            span: Location(e.span()),
            kind: SyntaxExpressionKind::Unary { op: SyntaxUnaryOperator::Neg, expression: Box::new(inner) },
        })
    }

    /// `(A, B) -> R` after the name `Fn`.
    fn fn_sugar<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, GenericArguments> {
        let inputs = h
            .value_type
            .clone()
            .separated_by(TokenInput::punctuation(Punctuation::Comma))
            .allow_trailing()
            .collect::<Vec<_>>()
            .delimited_by(TokenInput::punctuation(Punctuation::LeftParenthesis), TokenInput::punctuation(Punctuation::RightParenthesis));
        inputs
            .then(TokenInput::punctuation(Punctuation::Arrow).ignore_then(h.value_type.clone()).or_not())
            .map_with(|(inputs, output), e| GenericArguments::Parenthesized {
                inputs,
                output: output.map(Box::new),
                span: Location(e.span()),
            })
            .boxed()
    }

    /// `<T as Tr>::X`: a qualified path, a removed form (B.3.6); the caller reports it.
    pub(crate) fn qualified_path<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, ()> {
        TokenInput::punctuation(Punctuation::LessThan)
            .ignore_then(h.value_type.clone())
            .ignore_then(TokenInput::keyword(Keyword::As))
            .ignore_then(TypeGrammar::bound(h))
            .ignore_then(TokenInput::punctuation(Punctuation::GreaterThan))
            .ignore_then(TokenInput::punctuation(Punctuation::ColonColon).ignore_then(TokenInput::path_identifier()).repeated().at_least(1))
            .ignored()
            .boxed()
    }

    /// Whether `t` is a carrier type: a path, or `flip` or an array of one.
    fn is_carrier(t: &SyntaxType) -> bool {
        match &t.kind {
            SyntaxTypeKind::Path(_) => true,
            SyntaxTypeKind::Flip(inner) | SyntaxTypeKind::Array { element: inner, .. } => TypeGrammar::is_carrier(inner),
            _ => false,
        }
    }

    /// A `sigtype` (B.3.3): `flip`, a path and an array of them. Only a `signal`
    /// declaration takes one; a tuple, a reference or a function pointer there is
    /// reported (`E0900`) and the declaration is kept.
    pub(crate) fn signal_type<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, SyntaxType> {
        h.value_type
            .clone()
            .validate(|t, _, emitter| {
                if !TypeGrammar::is_carrier(&t) {
                    emitter.emit(Rich::custom(
                        t.span.0,
                        Custom {
                            code: "E0900",
                            message: "a signal's type is a nature, a bundle or an array of them".into(),
                            help: Some("write a nature or bundle: `Bit`, `flip Stream<T>` or `[Bit; 4]`".into()),
                        },
                    ));
                }
                t
            })
            .boxed()
    }

    /// The type parser (also `sigtype` of B.3: `flip` and arrays are types): a base type and the `?` after it, each one
    /// wrapping the type before it, `T??` being `Option<Option<T>>` (B.3.7).
    pub(crate) fn definition<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, SyntaxType> {
        h.base_type
            .clone()
            .foldl_with(TokenInput::punctuation(Punctuation::Question).repeated(), |inner, _, e| SyntaxType {
                kind: SyntaxTypeKind::Optional(Box::new(inner)),
                span: Location(e.span()),
            })
            .boxed()
    }

    /// A type with no `?` after it (`type_base`, B.3.7): the type after `as`, where a `?` is the operator.
    pub(crate) fn base<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, SyntaxType> {
        let ty = h.value_type.clone();
        let mk = |kind: SyntaxTypeKind, span: Span| SyntaxType { kind, span: Location(span) };

        let flip = TokenInput::keyword(Keyword::Flip)
            .ignore_then(ty.clone())
            .validate(move |t: SyntaxType, e, emitter| {
                if matches!(t.kind, SyntaxTypeKind::Flip(_)) {
                    emitter.emit(Rich::custom(e.span(), Custom { code: "E0900", message: "`flip flip` is no type".into(), help: Some("`flip` is written once".into()) }));
                }
                mk(SyntaxTypeKind::Flip(Box::new(t)), e.span())
            });

        // `&T`, `&&T`, `&mut T`: removed (B.3.6); reported at the head, read as the type it borrows.
        let reference = TokenInput::reference_head().then(ty.clone()).validate(|(head, inner), _, emitter| {
            emitter.emit(ParseDiagnostics::removed("references and borrows", head));
            inner
        });

        // `[T; N]`. `[T]` is no type (B.3.7): it is reported at the type and stands as an inferred one, so the
        // form around it (`&[T]`) is still reported for itself.
        let array = ty
            .clone()
            .then(TokenInput::punctuation(Punctuation::Semi).ignore_then(h.expression.clone()).or_not())
            .delimited_by(TokenInput::punctuation(Punctuation::LeftBracket), TokenInput::punctuation(Punctuation::RightBracket))
            .validate(move |(elem, len), e, emitter| match len {
                Some(len) => mk(SyntaxTypeKind::Array { element: Box::new(elem), len: Box::new(len) }, e.span()),
                None => {
                    emitter.emit(Rich::custom(
                        e.span(),
                        Custom {
                            code: "E0900",
                            message: "slice types are not part of the language".into(),
                            help: Some("write an array type with its length, `[T; N]`: a function takes a table as `[T; N]` under `const N: usize`".into()),
                        },
                    ));
                    mk(SyntaxTypeKind::Infer, e.span())
                }
            });

        // `fn(A, B) -> R`, taken only where a type is expected.
        // A parameter name is removed (B.3.6): reported, the type kept.
        let named_param = TokenInput::identifier()
            .then_ignore(TokenInput::punctuation(Punctuation::Colon))
            .then(ty.clone())
            .validate(|(_, t), e, emitter| {
                emitter.emit(ParseDiagnostics::removed("named function-pointer parameters", e.span()));
                t
            });
        let fn_ptr = TokenInput::keyword(Keyword::Fn)
            .ignore_then(
                named_param
                    .or(ty.clone())
                    .separated_by(TokenInput::punctuation(Punctuation::Comma))
                    .allow_trailing()
                    .collect::<Vec<_>>()
                    .delimited_by(TokenInput::punctuation(Punctuation::LeftParenthesis), TokenInput::punctuation(Punctuation::RightParenthesis)),
            )
            .then(TokenInput::punctuation(Punctuation::Arrow).ignore_then(ty.clone()).or_not())
            .map_with(move |(params, ret), e| mk(SyntaxTypeKind::FnPointer { params, return_type: ret.map(Box::new) }, e.span()));

        // `(T)` is T; `(T,)`, `(A, B)` and `()` are tuples.
        let tuple_or_paren = ty
            .clone()
            .separated_by(TokenInput::punctuation(Punctuation::Comma))
            .collect::<Vec<_>>()
            .then(TokenInput::punctuation(Punctuation::Comma).or_not())
            .delimited_by(TokenInput::punctuation(Punctuation::LeftParenthesis), TokenInput::punctuation(Punctuation::RightParenthesis))
            .map_with(move |(mut items, trailing), e| {
                if items.len() == 1 && trailing.is_none() {
                    items.remove(0)
                } else {
                    mk(SyntaxTypeKind::Tuple(items), e.span())
                }
            });

        let infer = TokenInput::punctuation(Punctuation::Underscore).map_with(move |_, e| mk(SyntaxTypeKind::Infer, e.span()));

        // Removed forms (B.3.6): each is reported once and stands as an inferred type.
        let impl_trait = TokenInput::keyword(Keyword::Impl)
            .ignore_then(TypeGrammar::bound(h).separated_by(TokenInput::punctuation(Punctuation::Plus)).at_least(1).collect::<Vec<_>>())
            .validate(move |_, e, emitter| {
                emitter.emit(ParseDiagnostics::removed("`impl Trait` types", e.span()));
                mk(SyntaxTypeKind::Infer, e.span())
            });
        let never = TokenInput::punctuation(Punctuation::Not).validate(move |_, e, emitter| {
            emitter.emit(ParseDiagnostics::removed("the never type", e.span()));
            mk(SyntaxTypeKind::Infer, e.span())
        });
        let raw_pointer = TokenInput::punctuation(Punctuation::Star)
            .ignore_then(TokenInput::keyword(Keyword::Const).or(TokenInput::keyword(Keyword::Mut)))
            .ignore_then(ty.clone())
            .validate(move |_, e, emitter| {
                emitter.emit(ParseDiagnostics::removed("raw-pointer types", e.span()));
                mk(SyntaxTypeKind::Infer, e.span())
            });
        let qualified = TypeGrammar::qualified_path(h).validate(move |_, e, emitter| {
            emitter.emit(ParseDiagnostics::removed("qualified paths", e.span()));
            mk(SyntaxTypeKind::Infer, e.span())
        });
        let path_ty = TypeGrammar::path(h, false).map_with(move |p, e| mk(SyntaxTypeKind::Path(p), e.span()));

        TokenInput::first_of(vec![
            flip.boxed(),
            fn_ptr.boxed(),
            reference.boxed(),
            array.boxed(),
            tuple_or_paren.boxed(),
            infer.boxed(),
            impl_trait.boxed(),
            never.boxed(),
            raw_pointer.boxed(),
            qualified.boxed(),
            path_ty.boxed(),
        ])
            .labelled("type")
            .boxed()
    }
}
