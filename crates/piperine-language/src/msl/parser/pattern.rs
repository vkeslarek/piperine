//! Patterns.

use super::*;

/// The pattern grammar. Each production is a method that returns its parser.
pub struct PatternGrammar;

impl PatternGrammar {
    /// Parse `src` as one pattern.
    pub fn parse(src: &str) -> Parsed<SyntaxPattern> {
        let (tokens, diags) = SourceParser::tokenize_limited(src);
        let input = TokenInput::over(&tokens, src.len());
        let h = Handles::declare();
        ParseDiagnostics::finish(crate::stack::Stack::deep(|| h.pattern.clone().then_ignore(end()).parse(input).into_output_errors()), diags, &tokens)
    }

    /// Both pattern parsers: the full one (alternatives allowed) and the one
    /// without a top-level alternative.
    pub(crate) fn definition<'a, I: In<'a>>(
        h: &Handles<'a, I>,
    ) -> (P<'a, I, SyntaxPattern>, P<'a, I, SyntaxPattern>) {
        let pat = h.pattern.clone();
        let pat1 = h.pattern1.clone();
        let mk = |kind: SyntaxPatternKind, span: Span| SyntaxPattern { kind, span: Location(span) };

        let wild = TokenInput::punctuation(Punctuation::Underscore).map_with(move |_, e| mk(SyntaxPatternKind::Wild, e.span()));
        let rest = TokenInput::punctuation(Punctuation::DotDot).map_with(move |_, e| mk(SyntaxPatternKind::Rest, e.span()));
        // `&p`: removed (B.3.6); reported at the head, read as the pattern it borrows.
        let reference = TokenInput::reference_head().then(pat1.clone()).validate(|(head, inner), _, emitter| {
            emitter.emit(ParseDiagnostics::removed("references and borrows", head));
            inner
        });

        // `(p)` is p; `(p,)`, `(a, b)` and `()` are tuples.
        let tuple = pat
            .clone()
            .separated_by(TokenInput::punctuation(Punctuation::Comma))
            .collect::<Vec<_>>()
            .then(TokenInput::punctuation(Punctuation::Comma).or_not())
            .delimited_by(TokenInput::punctuation(Punctuation::LeftParenthesis), TokenInput::punctuation(Punctuation::RightParenthesis))
            .map_with(move |(mut items, trailing), e| {
                if items.len() == 1 && trailing.is_none() && !matches!(items[0].kind, SyntaxPatternKind::Rest) {
                    items.remove(0)
                } else {
                    mk(SyntaxPatternKind::Tuple(items), e.span())
                }
            });
        let slice = pat
            .clone()
            .separated_by(TokenInput::punctuation(Punctuation::Comma))
            .allow_trailing()
            .collect::<Vec<_>>()
            .delimited_by(TokenInput::punctuation(Punctuation::LeftBracket), TokenInput::punctuation(Punctuation::RightBracket))
            .map_with(move |items, e| mk(SyntaxPatternKind::Array(items), e.span()));

        // A range bound: an optionally negated literal, or a path.
        let neg_lit = TokenInput::punctuation(Punctuation::Minus).or_not().then(TokenInput::literal_expression()).map_with(|(neg, l), e| match neg {
            Some(()) => SyntaxExpression {
                span: Location(e.span()),
                kind: SyntaxExpressionKind::Unary { op: SyntaxUnaryOperator::Neg, expression: Box::new(l) },
            },
            None => l,
        });
        let path_bound = TypeGrammar::path(h, true).map_with(|p: SyntaxPath, e| SyntaxExpression {
            span: Location(e.span()),
            kind: SyntaxExpressionKind::Path(p),
        });
        let bound = neg_lit.clone().or(path_bound);
        let range_op = TokenInput::punctuation(Punctuation::DotDotEq).to(true).or(TokenInput::punctuation(Punctuation::DotDot).to(false));

        // `..=hi`
        let range_to = TokenInput::punctuation(Punctuation::DotDotEq).ignore_then(bound.clone()).map_with(move |hi, e| {
            mk(SyntaxPatternKind::Range { low: None, high: Some(Box::new(hi)), inclusive: true }, e.span())
        });
        // `lo`, `lo..`, `lo..hi`, `lo..=hi` starting from a literal.
        let lit_or_range = neg_lit
            .clone()
            .then(range_op.clone().then(bound.clone().or_not()).or_not())
            .validate(move |(lo, tail), e, emitter| match tail {
                None => mk(SyntaxPatternKind::Literal(Box::new(lo)), e.span()),
                Some((inclusive, hi)) => {
                    if inclusive && hi.is_none() {
                        emitter.emit(Rich::custom(e.span(), ParseDiagnostics::unbounded_inclusive_range()));
                    }
                    mk(SyntaxPatternKind::Range { low: Some(Box::new(lo)), high: hi.map(Box::new), inclusive }, e.span())
                }
            });

        // `ref x`, `mut x`, `ref mut x`: each marker is a reserved word (`E0903`), the name is read as plain.
        let binding_mods = TokenInput::keyword(Keyword::Ref)
            .map_with(|_, e| (Keyword::Ref, e.span()))
            .or_not()
            .then(TokenInput::keyword(Keyword::Mut).map_with(|_, e| (Keyword::Mut, e.span())).or_not())
            .try_map(|(r, m), span| {
                if r.is_none() && m.is_none() {
                    Err(Rich::custom(span, Custom {
                        code: "E0900",
                        message: "expected a binding modifier".into(),
                        help: None,
                    }))
                } else {
                    Ok([r, m])
                }
            })
            .then(TokenInput::identifier())
            .then(TokenInput::punctuation(Punctuation::At).ignore_then(pat1.clone()).or_not())
            .validate(move |((markers, name), sub), e, emitter| {
                for (word, span) in markers.into_iter().flatten() {
                    emitter.emit(ReservedMarker::report(word, span));
                }
                mk(SyntaxPatternKind::Identifier { name, sub: sub.map(Box::new) }, e.span())
            });

        // A path: a binding (single segment), a unit/const path, a tuple struct,
        // a struct, or the start of a range.
        let field_pat = TokenInput::identifier()
            .then(TokenInput::punctuation(Punctuation::Colon).ignore_then(pat.clone()).or_not())
            .map_with(|(name, pat), e| FieldPattern { name, pattern: pat, span: Location(e.span()) });
        let struct_body = field_pat
            .separated_by(TokenInput::punctuation(Punctuation::Comma))
            .allow_trailing()
            .collect::<Vec<_>>()
            .then(TokenInput::punctuation(Punctuation::DotDot).or_not())
            .delimited_by(TokenInput::punctuation(Punctuation::LeftBrace), TokenInput::punctuation(Punctuation::RightBrace));
        let tuple_body = pat
            .clone()
            .separated_by(TokenInput::punctuation(Punctuation::Comma))
            .allow_trailing()
            .collect::<Vec<_>>()
            .delimited_by(TokenInput::punctuation(Punctuation::LeftParenthesis), TokenInput::punctuation(Punctuation::RightParenthesis));
        /// What follows a path in a pattern.
        enum Tail {
            Tuple(Vec<SyntaxPattern>),
            Struct(Vec<FieldPattern>, bool),
            Range(bool, Option<SyntaxExpression>),
            At(SyntaxPattern),
        }
        let tail = choice((
            tuple_body.map(Tail::Tuple),
            struct_body.map(|(fields, rest)| Tail::Struct(fields, rest.is_some())),
            range_op.then(bound.or_not()).map(|(inc, hi)| Tail::Range(inc, hi)),
            TokenInput::punctuation(Punctuation::At).ignore_then(pat1.clone()).map(Tail::At),
        ))
        .or_not();
        let path_pat = TypeGrammar::path(h, true).then(tail).validate(move |(path, tail), e, emitter| {
            // `self`, `Self`, `super` and `crate` are path keywords: never a name.
            if let (None | Some(Tail::At(_)), [seg]) = (&tail, path.segments.as_slice()) {
                if seg.arguments.is_none() && matches!(seg.identifier.name.as_str(), "self" | "Self" | "super" | "crate") {
                    emitter.emit(Rich::custom(
                        seg.identifier.span.0,
                        Custom {
                            code: "E0903",
                            message: format!("`{}` is a reserved keyword and cannot be used as an identifier", seg.identifier.name),
                            help: Some("choose another name for the binding".into()),
                        },
                    ));
                }
            }
            if let Some(Tail::Range(true, None)) = &tail {
                emitter.emit(Rich::custom(e.span(), ParseDiagnostics::unbounded_inclusive_range()));
            }
            (path, tail, e.span())
        })
        .map(move |(path, tail, span)| {
            match tail {
                Some(Tail::Tuple(pats)) => mk(SyntaxPatternKind::TupleStruct { path, patterns: pats }, span),
                Some(Tail::Struct(fields, rest)) => mk(SyntaxPatternKind::Struct { path, fields, rest }, span),
                Some(Tail::Range(inclusive, hi)) => {
                    let lo = SyntaxExpression { span: path.span, kind: SyntaxExpressionKind::Path(path) };
                    mk(SyntaxPatternKind::Range { low: Some(Box::new(lo)), high: hi.map(Box::new), inclusive }, span)
                }
                Some(Tail::At(sub)) if path.segments.len() == 1 && path.segments[0].arguments.is_none() => {
                    let name = path.segments[0].identifier.clone();
                    mk(SyntaxPatternKind::Identifier { name, sub: Some(Box::new(sub)) }, span)
                }
                Some(Tail::At(_)) | None if path.segments.len() == 1 && path.segments[0].arguments.is_none() => {
                    let name = path.segments[0].identifier.clone();
                    mk(SyntaxPatternKind::Identifier { name, sub: None }, span)
                }
                _ => mk(SyntaxPatternKind::Path(path), span),
            }
        });

        // `..x`: a half-open range pattern is removed (B.3.6); reported, stands as `_`.
        let half_open = TokenInput::punctuation(Punctuation::DotDot).ignore_then(neg_lit.clone().map(|_| ()).or(TypeGrammar::path(h, true).map(|_| ()))).validate(
            move |_, e, emitter| {
                emitter.emit(ParseDiagnostics::removed("half-open range patterns", e.span()));
                mk(SyntaxPatternKind::Wild, e.span())
            },
        );

        let no_alt = TokenInput::first_of(vec![
            wild.boxed(),
            half_open.boxed(),
            rest.boxed(),
            reference.boxed(),
            tuple.boxed(),
            slice.boxed(),
            range_to.boxed(),
            lit_or_range.boxed(),
            binding_mods.boxed(),
            path_pat.boxed(),
        ])
            .labelled("pattern")
            .boxed();

        let alts = TokenInput::punctuation(Punctuation::Or)
            .or_not()
            .ignore_then(pat1.clone().separated_by(TokenInput::punctuation(Punctuation::Or)).at_least(1).collect::<Vec<_>>())
            .map_with(move |mut v, e| {
                if v.len() == 1 { v.remove(0) } else { mk(SyntaxPatternKind::Or(v), e.span()) }
            })
            .boxed();

        (alts, no_alt)
    }

    /// A pattern in a binding position (`let`, `for`, a closure parameter): the same pattern as
    /// [`Handles::pattern1`], `Unknown` being an ordinary name that resolves to nothing.
    pub(crate) fn binding<'a, I: In<'a>>(h: &Handles<'a, I>) -> P<'a, I, SyntaxPattern> {
        h.pattern1.clone().boxed()
    }
}
