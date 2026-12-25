//! Expressions, blocks and statements.
//!
//! Precedence follows Rust: assignment, range, `||`, `&&`, comparison, `|`,
//! `^`, `&`, shifts, `+ -`, `* / %`, `as`, unary, postfix. `+>` and `<-` are
//! not expression operators: each ends the left side of its statement
//! (Appendix A.5 rule 6), so they appear only in [`ExpressionGrammar::statement`].
//!
//! Two expression parsers exist: the full one and one that refuses a struct
//! literal or instance param block at the top level (`if x { .. }`,
//! `match v { .. }`, `for i in r { .. }`, `on e { .. }`), as in Rust.

use chumsky::input::MapExtra;
use chumsky::pratt::{infix, left, none, postfix, prefix};

use super::*;

/// The expression grammar: expressions, blocks and statements. Each production is a method that
/// returns its parser.
pub struct ExpressionGrammar;

/// One of the operators the lexer spells as `>` tokens that touch: the lexer emits every `>` alone
/// so `Vec<Vec<T>>` needs no splitting, and `>=`, `>>` and `>>=` are joined here.
#[derive(Clone, Copy, PartialEq, Eq)]
enum GreaterThanFamily {
    /// `>`.
    Greater,
    /// `>=`.
    GreaterOrEqual,
    /// `>>`.
    ShiftRight,
    /// `>>=`.
    ShiftRightAssign,
}

/// A prefix form: an operator that builds a node, or a removed reference form (B.3.6) that stands
/// as its operand once it is reported.
#[derive(Clone)]
enum Prefix {
    /// `-x` or `!x`.
    Operator(SyntaxUnaryOperator),
    /// `&x`, `&&x`, `&mut x` or `*x`.
    Reference,
}

/// A postfix form: field, method call, call, index, `?`.
#[derive(Clone)]
enum Postfix {
    /// `x.name` or `x.0`.
    Field(Identifier),
    /// `x.0.1`: the lexer reads `0.1` as one float, so it is split here.
    Field2(Identifier, Identifier),
    /// `x.name::<T>(args)`.
    Method(Identifier, Option<GenericArguments>, Vec<SyntaxArgument>),
    /// `f(args)`, with an instance's `{ .. }` param block where the context admits one.
    Call(Vec<SyntaxArgument>, Option<Vec<SyntaxFieldInitializer>>),
    /// `x[i]`.
    Index(SyntaxExpression),
    /// `x?`.
    Try,
}

/// What follows the first element of an array literal: `[e; n]` or `[a, b]`.
#[derive(Clone)]
enum ArrayTail {
    /// `; n`: the repeat count.
    Repeat(SyntaxExpression),
    /// `, b, c`: the other elements, none for `[a]`.
    List(Vec<SyntaxExpression>),
}

/// What ends the left side of a simple statement.
#[derive(Clone)]
enum StatementTail {
    /// `+> rhs;`.
    Contribution(SyntaxExpression),
    /// `<- value [after delay];`.
    Commit(SyntaxExpression, Option<SyntaxExpression>),
    /// `;`.
    Semi,
    /// The block's closing `}`: the last statement, with no `;`.
    Last,
}

impl ExpressionGrammar {
    /// Parse `src` as one braced block `{ stmt* }`.
    pub fn parse_block(src: &str) -> Parsed<SyntaxBlock> {
        let (tokens, diags) = SourceParser::tokenize_limited(src);
        let input = TokenInput::over(&tokens, src.len());
        let h = Handles::declare();
        ParseDiagnostics::finish(crate::stack::Stack::deep(|| h.block.clone().then_ignore(end()).parse(input).into_output_errors()), diags, &tokens)
    }

    /// Parse `src` as one expression.
    pub fn parse(src: &str) -> Parsed<SyntaxExpression> {
        let (tokens, diags) = SourceParser::tokenize_limited(src);
        let input = TokenInput::over(&tokens, src.len());
        let h = Handles::declare();
        ParseDiagnostics::finish(crate::stack::Stack::deep(|| h.expression.clone().then_ignore(end()).parse(input).into_output_errors()), diags, &tokens)
    }

    /// An expression node of `kind` over `span`.
    fn node(kind: SyntaxExpressionKind, span: Span) -> SyntaxExpression {
        SyntaxExpression { kind, span: Location(span) }
    }

    // ---- `>`-family operators -----------------------------------------------------------------

    /// One `>` token, as its span.
    fn greater_than<'a, I: In<'a>>() -> impl Parser<'a, I, Span, Extra<'a>> + Clone {
        just(Token::Punctuation(Punctuation::GreaterThan)).map_with(|_, e| e.span())
    }

    /// One `=` token, as its span.
    fn equals<'a, I: In<'a>>() -> impl Parser<'a, I, Span, Extra<'a>> + Clone {
        just(Token::Punctuation(Punctuation::Eq)).map_with(|_, e| e.span())
    }

    /// After `as T`, `<` and `<<` open generic arguments, never a comparison or
    /// a shift (Rust rejects `a as u8 < b`).
    fn not_before_angle<'a, I: In<'a>>() -> impl Parser<'a, I, (), Extra<'a>> + Clone {
        any().filter(|t: &Token| !matches!(t, Token::Punctuation(Punctuation::LessThan | Punctuation::Shl))).rewind().ignored().or(end())
    }

    /// Succeeds, consuming nothing, when the next token is not `punct`.
    fn not_before<'a, I: In<'a>>(punct: Punctuation) -> impl Parser<'a, I, (), Extra<'a>> + Clone {
        any().filter(move |t: &Token| *t != Token::Punctuation(punct)).rewind().ignored()
    }

    /// Fail unless the spans touch: the tokens were written as one operator.
    fn touching(spans: &[Span], span: Span, operator: &str) -> Result<(), Err<'static>> {
        if spans.windows(2).all(|w| w[0].end == w[1].start) {
            Ok(())
        } else {
            Err(Rich::custom(
                span,
                Custom {
                    code: "E0900",
                    message: format!("`{operator}` must be written without spaces between its characters"),
                    help: None,
                },
            ))
        }
    }

    /// The operator `want` of the `>` family, its tokens joined.
    fn greater_than_operator<'a, I: In<'a>>(want: GreaterThanFamily) -> P<'a, I, GreaterThanFamily> {
        match want {
            GreaterThanFamily::Greater => Self::greater_than()
                .then_ignore(Self::not_before(Punctuation::GreaterThan))
                .then_ignore(Self::not_before(Punctuation::Eq))
                .to(GreaterThanFamily::Greater)
                .boxed(),
            GreaterThanFamily::GreaterOrEqual => Self::greater_than()
                .then(Self::equals())
                .try_map(|(a, b), sp| Self::touching(&[a, b], sp, ">=").map(|_| GreaterThanFamily::GreaterOrEqual))
                .boxed(),
            GreaterThanFamily::ShiftRight => Self::greater_than()
                .then(Self::greater_than())
                .try_map(|(a, b), sp| Self::touching(&[a, b], sp, ">>"))
                .then_ignore(Self::not_before(Punctuation::Eq))
                .to(GreaterThanFamily::ShiftRight)
                .boxed(),
            GreaterThanFamily::ShiftRightAssign => Self::greater_than()
                .then(Self::greater_than())
                .then(Self::equals())
                .try_map(|((a, b), c), sp| Self::touching(&[a, b, c], sp, ">>=").map(|_| GreaterThanFamily::ShiftRightAssign))
                .boxed(),
        }
    }

    // ---- node builders ------------------------------------------------------------------------

    /// The node of a postfix form applied to `lhs`.
    fn apply_postfix<'a, I: In<'a>>(lhs: SyntaxExpression, form: Postfix, e: &mut MapExtra<'a, '_, I, Extra<'a>>) -> SyntaxExpression {
        let kind = match form {
            Postfix::Field(name) => SyntaxExpressionKind::Field { expression: Box::new(lhs), name },
            Postfix::Field2(first, second) => {
                let inner = SyntaxExpression {
                    span: Location(lhs.span.0.to(first.span.0)),
                    kind: SyntaxExpressionKind::Field { expression: Box::new(lhs), name: first },
                };
                SyntaxExpressionKind::Field { expression: Box::new(inner), name: second }
            }
            Postfix::Method(method, generics, args) => {
                SyntaxExpressionKind::MethodCall { receiver: Box::new(lhs), method, generics, arguments: args }
            }
            Postfix::Call(args, params) => SyntaxExpressionKind::Call { callee: Box::new(lhs), arguments: args, params },
            Postfix::Index(i) => SyntaxExpressionKind::Index { expression: Box::new(lhs), index: Box::new(i) },
            Postfix::Try => SyntaxExpressionKind::Try(Box::new(lhs)),
        };
        Self::node(kind, e.span())
    }

    /// The node of a binary operation.
    fn binary<'a, I: In<'a>>(lhs: SyntaxExpression, op: BinaryOperator, rhs: SyntaxExpression, e: &mut MapExtra<'a, '_, I, Extra<'a>>) -> SyntaxExpression {
        Self::node(SyntaxExpressionKind::Binary { op, left: Box::new(lhs), right: Box::new(rhs) }, e.span())
    }

    // ---- the expression, level by level -------------------------------------------------------

    /// The expression parser; `allow_struct` admits `Path { .. }` and an
    /// instance's `{ .. }` param block at the top level. `me` is the handle of
    /// the parser being defined (for closure bodies and assignment's right side).
    pub(crate) fn expression<'a, I: In<'a>>(
        handles: &Handles<'a, I>,
        allow_struct: bool,
        me: Rec<'a, I, SyntaxExpression>,
    ) -> P<'a, I, SyntaxExpression> {
        let atom = Self::atom(handles, allow_struct, me.clone());
        let operand = Self::operators(handles, atom, allow_struct);
        Self::assignment(Self::range(operand), me)
    }

    /// `lhs = rhs` and the compound assignments, right-associative through `me`; a range alone
    /// otherwise.
    fn assignment<'a, I: In<'a>>(range: P<'a, I, SyntaxExpression>, me: Rec<'a, I, SyntaxExpression>) -> P<'a, I, SyntaxExpression> {
        range
            .then(Self::assignment_operator().then(me).or_not())
            .map_with(|(lhs, tail), e| match tail {
                None => lhs,
                Some((op, rhs)) => Self::node(SyntaxExpressionKind::Assign { op, left: Box::new(lhs), right: Box::new(rhs) }, e.span()),
            })
            .boxed()
    }

    /// `=` (no operator) or a compound assignment's operator.
    fn assignment_operator<'a, I: In<'a>>() -> impl Parser<'a, I, Option<BinaryOperator>, Extra<'a>> + Clone {
        choice((
            TokenInput::punctuation(Punctuation::Eq).to(None),
            TokenInput::punctuation(Punctuation::PlusEq).to(Some(BinaryOperator::Add)),
            TokenInput::punctuation(Punctuation::MinusEq).to(Some(BinaryOperator::Sub)),
            TokenInput::punctuation(Punctuation::StarEq).to(Some(BinaryOperator::Mul)),
            TokenInput::punctuation(Punctuation::SlashEq).to(Some(BinaryOperator::Div)),
            TokenInput::punctuation(Punctuation::PercentEq).to(Some(BinaryOperator::Rem)),
            TokenInput::punctuation(Punctuation::CaretEq).to(Some(BinaryOperator::BitXor)),
            TokenInput::punctuation(Punctuation::AndEq).to(Some(BinaryOperator::BitAnd)),
            TokenInput::punctuation(Punctuation::OrEq).to(Some(BinaryOperator::BitOr)),
            TokenInput::punctuation(Punctuation::ShlEq).to(Some(BinaryOperator::Shl)),
            Self::greater_than_operator(GreaterThanFamily::ShiftRightAssign).to(Some(BinaryOperator::Shr)),
        ))
    }

    /// `..`, `a..`, `..b`, `a..b` and the `..=` forms over two operands; an operand alone otherwise.
    fn range<'a, I: In<'a>>(operand: P<'a, I, SyntaxExpression>) -> P<'a, I, SyntaxExpression> {
        let prefix_range = Self::range_operator()
            .then(operand.clone().or_not())
            .validate(|(inclusive, hi), e, emitter| {
                if inclusive && hi.is_none() {
                    emitter.emit(Rich::custom(e.span(), ParseDiagnostics::unbounded_inclusive_range()));
                }
                Self::node(SyntaxExpressionKind::Range { low: None, high: hi.map(Box::new), inclusive }, e.span())
            })
            .boxed();
        let infix_range = operand
            .clone()
            .then(Self::range_operator().then(operand.or_not()).or_not())
            .validate(|(lo, tail), e, emitter| match tail {
                None => lo,
                Some((inclusive, hi)) => {
                    if inclusive && hi.is_none() {
                        emitter.emit(Rich::custom(e.span(), ParseDiagnostics::unbounded_inclusive_range()));
                    }
                    Self::node(SyntaxExpressionKind::Range { low: Some(Box::new(lo)), high: hi.map(Box::new), inclusive }, e.span())
                }
            })
            .boxed();
        TokenInput::first_of(vec![prefix_range, infix_range])
    }

    /// `..=` (true) or `..` (false).
    fn range_operator<'a, I: In<'a>>() -> impl Parser<'a, I, bool, Extra<'a>> + Clone {
        choice((TokenInput::punctuation(Punctuation::DotDotEq).to(true), TokenInput::punctuation(Punctuation::DotDot).to(false)))
    }

    /// Every level from `||` down to postfix: one Pratt parser over the atom.
    ///
    /// One precedence-climbing loop replaces a parser per precedence level, so
    /// a nesting level costs one frame chain rather than a dozen.
    fn operators<'a, I: In<'a>>(handles: &Handles<'a, I>, atom: P<'a, I, SyntaxExpression>, allow_struct: bool) -> P<'a, I, SyntaxExpression> {
        let cast = TokenInput::keyword(Keyword::As).ignore_then(handles.base_type.clone()).then_ignore(Self::not_before_angle());
        atom.pratt((
            postfix(15, Self::postfix_operator(handles, allow_struct), Self::apply_postfix::<I>),
            prefix(14, Self::unary_operator(), |op, rhs: SyntaxExpression, e| match op {
                Prefix::Operator(op) => Self::node(SyntaxExpressionKind::Unary { op, expression: Box::new(rhs) }, e.span()),
                Prefix::Reference => rhs,
            }),
            postfix(13, cast, |lhs: SyntaxExpression, ty, e| Self::node(SyntaxExpressionKind::Cast { expression: Box::new(lhs), value_type: ty }, e.span())),
            infix(left(12), Self::product_operator(), Self::binary::<I>),
            infix(left(11), Self::sum_operator(), Self::binary::<I>),
            infix(left(10), Self::shift_operator(), Self::binary::<I>),
            infix(left(9), Self::binary_operator(Punctuation::And, BinaryOperator::BitAnd), Self::binary::<I>),
            infix(left(8), Self::binary_operator(Punctuation::Caret, BinaryOperator::BitXor), Self::binary::<I>),
            infix(left(7), Self::binary_operator(Punctuation::Or, BinaryOperator::BitOr), Self::binary::<I>),
            infix(none(6), Self::comparison_operator(), Self::binary::<I>),
            infix(left(5), Self::binary_operator(Punctuation::AndAnd, BinaryOperator::And), Self::binary::<I>),
            infix(left(4), Self::binary_operator(Punctuation::OrOr, BinaryOperator::Or), Self::binary::<I>),
        ))
        .boxed()
    }

    /// The token `punct` read as the binary operator `op`.
    fn binary_operator<'a, I: In<'a>>(punct: Punctuation, op: BinaryOperator) -> impl Parser<'a, I, BinaryOperator, Extra<'a>> + Clone {
        TokenInput::punctuation(punct).to(op)
    }

    /// `-`, `!`, or a removed reference form (B.3.6), reported at the operator and read as the operand.
    fn unary_operator<'a, I: In<'a>>() -> impl Parser<'a, I, Prefix, Extra<'a>> + Clone {
        choice((
            TokenInput::punctuation(Punctuation::Minus).to(Prefix::Operator(SyntaxUnaryOperator::Neg)),
            TokenInput::punctuation(Punctuation::Not).to(Prefix::Operator(SyntaxUnaryOperator::Not)),
            choice((TokenInput::reference_head(), TokenInput::punctuation(Punctuation::Star).map_with(|_, e| e.span()))).validate(|head, _, emitter| {
                emitter.emit(ParseDiagnostics::removed("references and borrows", head));
                Prefix::Reference
            }),
        ))
    }

    /// `*`, `/`, `%`.
    fn product_operator<'a, I: In<'a>>() -> impl Parser<'a, I, BinaryOperator, Extra<'a>> + Clone {
        choice((
            Self::binary_operator(Punctuation::Star, BinaryOperator::Mul),
            Self::binary_operator(Punctuation::Slash, BinaryOperator::Div),
            Self::binary_operator(Punctuation::Percent, BinaryOperator::Rem),
        ))
    }

    /// `+`, `-`.
    fn sum_operator<'a, I: In<'a>>() -> impl Parser<'a, I, BinaryOperator, Extra<'a>> + Clone {
        choice((Self::binary_operator(Punctuation::Plus, BinaryOperator::Add), Self::binary_operator(Punctuation::Minus, BinaryOperator::Sub)))
    }

    /// `<<`, `>>`.
    fn shift_operator<'a, I: In<'a>>() -> impl Parser<'a, I, BinaryOperator, Extra<'a>> + Clone {
        choice((
            Self::binary_operator(Punctuation::Shl, BinaryOperator::Shl),
            Self::greater_than_operator(GreaterThanFamily::ShiftRight).to(BinaryOperator::Shr),
        ))
    }

    /// `==`, `!=`, `<=`, `<`, `>=`, `>`.
    fn comparison_operator<'a, I: In<'a>>() -> impl Parser<'a, I, BinaryOperator, Extra<'a>> + Clone {
        choice((
            Self::binary_operator(Punctuation::EqEq, BinaryOperator::Eq),
            Self::binary_operator(Punctuation::Ne, BinaryOperator::Ne),
            Self::binary_operator(Punctuation::LessEqual, BinaryOperator::LessEqual),
            Self::binary_operator(Punctuation::LessThan, BinaryOperator::LessThan),
            Self::greater_than_operator(GreaterThanFamily::GreaterOrEqual).to(BinaryOperator::GreaterEqual),
            Self::greater_than_operator(GreaterThanFamily::Greater).to(BinaryOperator::GreaterThan),
        ))
    }

    // ---- postfix ------------------------------------------------------------------------------

    /// A postfix form: `.field`, `.method(..)`, a call, an index or `?`.
    fn postfix_operator<'a, I: In<'a>>(handles: &Handles<'a, I>, allow_struct: bool) -> P<'a, I, Postfix> {
        let index = handles
            .expression
            .clone()
            .delimited_by(TokenInput::punctuation(Punctuation::LeftBracket), TokenInput::punctuation(Punctuation::RightBracket))
            .map(Postfix::Index);
        TokenInput::first_of(vec![
            Self::method_or_field(handles).boxed(),
            Self::call(handles, allow_struct).boxed(),
            index.boxed(),
            TokenInput::punctuation(Punctuation::Question).to(Postfix::Try).boxed(),
        ])
    }

    /// `(a, name: b)`: a call's arguments, each optionally named.
    fn arguments<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, Vec<SyntaxArgument>, Extra<'a>> + Clone + use<'a, I> {
        let forwarded = TokenInput::punctuation(Punctuation::DotDot).ignore_then(TokenInput::identifier()).map_with(|name, e| SyntaxArgument {
            name: None,
            forward: true,
            value: SyntaxExpression { span: name.span, kind: SyntaxExpressionKind::Path(SyntaxPath { segments: vec![SyntaxPathSegment { identifier: name.clone(), arguments: None }], span: name.span }) },
            span: Location(e.span()),
        });
        let written = TokenInput::identifier()
            .then_ignore(TokenInput::punctuation(Punctuation::Colon))
            .or_not()
            .then(handles.expression.clone())
            .map_with(|(name, value), e| SyntaxArgument { name, forward: false, value, span: Location(e.span()) });
        choice((forwarded, written))
            .separated_by(TokenInput::punctuation(Punctuation::Comma))
            .allow_trailing()
            .collect::<Vec<_>>()
            .delimited_by(TokenInput::punctuation(Punctuation::LeftParenthesis), TokenInput::punctuation(Punctuation::RightParenthesis))
    }

    /// `(args)`, followed by an instance's `{ .. }` param block where `allow_struct` admits one.
    fn call<'a, I: In<'a>>(handles: &Handles<'a, I>, allow_struct: bool) -> impl Parser<'a, I, Postfix, Extra<'a>> + Clone + use<'a, I> {
        let params = if allow_struct { Self::field_values(handles).or_not().boxed() } else { empty().to(None).boxed() };
        Self::arguments(handles).then(params).map(|(a, p)| Postfix::Call(a, p))
    }

    /// `.name`, `.name(args)`, `.0` or `.0.1`.
    fn method_or_field<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, Postfix, Extra<'a>> + Clone + use<'a, I> {
        TokenInput::punctuation(Punctuation::Dot).ignore_then(TokenInput::first_of(vec![
            TokenInput::identifier()
                .then(TypeGrammar::generic_arguments(handles, true).or_not())
                .then(Self::arguments(handles))
                .map(|((name, g), a)| Postfix::Method(name, g, a))
                .boxed(),
            Self::field_name().map(Postfix::Field).boxed(),
            Self::nested_tuple_index().map(|(a, b)| Postfix::Field2(a, b)).boxed(),
        ]))
    }

    /// The name a dot selects: an identifier or a tuple index.
    pub(super) fn field_name<'a, I: In<'a>>() -> impl Parser<'a, I, Identifier, Extra<'a>> + Clone {
        let tuple_index = select! { Token::Integer(s) => s }.validate(|name: String, e, emitter| {
            if !Self::is_tuple_index(&name) {
                emitter.emit(Rich::custom(e.span(), Self::no_tuple_index(&name)));
            }
            Identifier { name, raw: false, span: Location(e.span()) }
        });
        TokenInput::identifier().or(tuple_index)
    }

    /// Whether `text` is the spelling of a tuple index: decimal digits with no `_`, no suffix and no leading zero (A.8
    /// rule 17).
    fn is_tuple_index(text: &str) -> bool {
        text.bytes().all(|c| c.is_ascii_digit()) && (text.len() == 1 || !text.starts_with('0'))
    }

    /// The `E0900` of `text` written where a tuple index is.
    fn no_tuple_index(text: &str) -> Custom {
        Custom { code: "E0900", message: format!("`{text}` is not a tuple index"), help: Some("a tuple index is `0`, `1`, ..: decimal digits with no `_`, suffix or leading zero".into()) }
    }

    /// `0.1` after a dot: two tuple indexes lexed as one float.
    pub(super) fn nested_tuple_index<'a, I: In<'a>>() -> impl Parser<'a, I, (Identifier, Identifier), Extra<'a>> + Clone {
        select! { Token::Float { raw, .. } => raw }.try_map(|raw: String, span: Span| {
            match raw.split_once('.') {
                Some((a, b)) if !a.is_empty() && !b.is_empty() && Self::is_tuple_index(a) && Self::is_tuple_index(b) =>
                {
                    let mid = span.start + a.len();
                    Ok((
                        Identifier { name: a.to_string(), raw: false, span: Location(Span::new(span.start, mid)) },
                        Identifier { name: b.to_string(), raw: false, span: Location(Span::new(mid + 1, span.end)) },
                    ))
                }
                _ => Err(Rich::custom(span, Self::no_tuple_index(&raw))),
            }
        })
    }

    // ---- atoms --------------------------------------------------------------------------------

    /// The operand of the operators: a literal, a macro form, a group, an array, a block-like
    /// expression, a jump, a closure or a path.
    fn atom<'a, I: In<'a>>(handles: &Handles<'a, I>, allow_struct: bool, me: Rec<'a, I, SyntaxExpression>) -> P<'a, I, SyntaxExpression> {
        // A malformed token already reported by the lexer.
        let error_atom = just(Token::Error).map_with(|_, e| Self::node(SyntaxExpressionKind::Error, e.span()));
        let continue_expression = TokenInput::keyword(Keyword::Continue).map_with(|_, e| Self::node(SyntaxExpressionKind::Continue, e.span()));
        // A slice of boxed alternatives, not a tuple: a tuple `choice` keeps every
        // alternative's temporaries in one stack frame (60 KiB in a debug build).
        TokenInput::first_of(vec![
            TokenInput::literal_expression().boxed(),
            Self::parenthesized(handles).boxed(),
            Self::array(handles).boxed(),
            Self::block_like(handles),
            Self::break_expression(me.clone()).boxed(),
            continue_expression.boxed(),
            Self::return_expression(me.clone()).boxed(),
            Self::closure(handles, me).boxed(),
            error_atom.boxed(),
            Self::macro_call(handles).boxed(),
            Self::qualified_path(handles).boxed(),
            Self::reference_node().boxed(),
            Self::path_expression(handles, allow_struct),
        ])
        .labelled("expression")
        .boxed()
    }

    /// `(e)` or a tuple `(a, b)`, `(a,)`, `()`.
    fn parenthesized<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, SyntaxExpression, Extra<'a>> + Clone + use<'a, I> {
        handles
            .expression
            .clone()
            .separated_by(TokenInput::punctuation(Punctuation::Comma))
            .collect::<Vec<_>>()
            .then(TokenInput::punctuation(Punctuation::Comma).or_not())
            .delimited_by(TokenInput::punctuation(Punctuation::LeftParenthesis), TokenInput::punctuation(Punctuation::RightParenthesis))
            .validate(|(mut items, trailing), e, emitter| {
                if items.is_empty() && trailing.is_some() {
                    emitter.emit(Rich::custom(e.span(), Custom { code: "E0900", message: "`(,)` is no tuple".into(), help: Some("the empty tuple is `()`".into()) }));
                }
                if items.len() == 1 && trailing.is_none() {
                    Self::node(SyntaxExpressionKind::Parenthesized(Box::new(items.remove(0))), e.span())
                } else {
                    Self::node(SyntaxExpressionKind::Tuple(items), e.span())
                }
            })
    }

    /// `[e; n]`, `[a, b]` or `[]`: the first element is parsed once.
    fn array<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, SyntaxExpression, Extra<'a>> + Clone + use<'a, I> {
        handles
            .expression
            .clone()
            .then(Self::array_tail(handles))
            .or_not()
            .delimited_by(TokenInput::punctuation(Punctuation::LeftBracket), TokenInput::punctuation(Punctuation::RightBracket))
            .map_with(|first, e| match first {
                None => Self::node(SyntaxExpressionKind::Array(Vec::new()), e.span()),
                Some((elem, ArrayTail::Repeat(len))) => {
                    Self::node(SyntaxExpressionKind::ArrayRepeat { element: Box::new(elem), len: Box::new(len) }, e.span())
                }
                Some((first, ArrayTail::List(mut rest))) => {
                    rest.insert(0, first);
                    Self::node(SyntaxExpressionKind::Array(rest), e.span())
                }
            })
    }

    /// What follows an array literal's first element.
    fn array_tail<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, ArrayTail, Extra<'a>> + Clone + use<'a, I> {
        choice((
            TokenInput::punctuation(Punctuation::Semi).ignore_then(handles.expression.clone()).map(ArrayTail::Repeat),
            TokenInput::punctuation(Punctuation::Comma)
                .ignore_then(
                    handles
                        .expression
                        .clone()
                        .separated_by(TokenInput::punctuation(Punctuation::Comma))
                        .allow_trailing()
                        .collect::<Vec<_>>(),
                )
                .map(ArrayTail::List),
            empty().to(Vec::new()).map(ArrayTail::List),
        ))
    }

    /// `{ name: value, .. }`: a struct literal's fields or an instance's param block. A field is
    /// `name: value`, or the shorthand `name` for `name: name`.
    pub(crate) fn field_values<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, Vec<SyntaxFieldInitializer>, Extra<'a>> + Clone + use<'a, I> {
        let field = ItemGrammar::rejected_meta(handles)
            .ignore_then(TokenInput::identifier())
            .then(TokenInput::punctuation(Punctuation::Colon).ignore_then(handles.expression.clone()).or_not())
            .map_with(|(name, value), e| {
                let shorthand = value.is_none();
                let value = value.unwrap_or_else(|| SyntaxExpression {
                    span: name.span,
                    kind: SyntaxExpressionKind::Path(SyntaxPath {
                        segments: vec![SyntaxPathSegment { identifier: name.clone(), arguments: None }],
                        span: name.span,
                    }),
                });
                SyntaxFieldInitializer { name, value, shorthand, span: Location(e.span()) }
            });
        field
            .separated_by(TokenInput::punctuation(Punctuation::Comma))
            .allow_trailing()
            .collect::<Vec<_>>()
            .delimited_by(TokenInput::punctuation(Punctuation::LeftBrace), TokenInput::punctuation(Punctuation::RightBrace))
    }

    /// `gnd`, the reference node: a keyword read as a value, the path of one segment the resolver knows it by. It is no
    /// name, so no path goes on from it and no declaration takes it.
    fn reference_node<'a, I: In<'a>>() -> impl Parser<'a, I, SyntaxExpression, Extra<'a>> + Clone {
        TokenInput::keyword(Keyword::Gnd).map_with(|_, e| {
            let span = Location(e.span());
            let identifier = Identifier { name: Keyword::Gnd.as_str().to_string(), raw: false, span };
            let path = SyntaxPath { segments: vec![SyntaxPathSegment { identifier, arguments: None }], span };
            Self::node(SyntaxExpressionKind::Path(path), e.span())
        })
    }

    /// A path, or a struct literal `Path { .. }` where `allow_struct` admits one.
    fn path_expression<'a, I: In<'a>>(handles: &Handles<'a, I>, allow_struct: bool) -> P<'a, I, SyntaxExpression> {
        let path = TypeGrammar::path(handles, true);
        if allow_struct {
            path.then(Self::field_values(handles).or_not())
                .map_with(|(path, fields), e| match fields {
                    Some(fields) => Self::node(SyntaxExpressionKind::Struct { path, fields }, e.span()),
                    None => Self::node(SyntaxExpressionKind::Path(path), e.span()),
                })
                .boxed()
        } else {
            path.map_with(|path, e| Self::node(SyntaxExpressionKind::Path(path), e.span())).boxed()
        }
    }

    /// Any `name!(..)` is a macro: E0901, then the group is skipped; the help of `emit!(` and `include_str!(` names
    /// the function that replaced it.
    fn macro_call<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, SyntaxExpression, Extra<'a>> + Clone + use<'a, I> {
        TypeGrammar::path(handles, true)
            .then_ignore(TokenInput::punctuation(Punctuation::Not))
            .then_ignore(Recovery::skip_group())
            .validate(|_, e, emitter| {
                emitter.emit(ParseDiagnostics::macro_error(e.span()));
                Self::node(SyntaxExpressionKind::Error, e.span())
            })
    }

    /// `<T as Tr>::f`: a removed form (B.3.6), reported once.
    fn qualified_path<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, SyntaxExpression, Extra<'a>> + Clone + use<'a, I> {
        TypeGrammar::qualified_path(handles).validate(|_, e, emitter| {
            emitter.emit(ParseDiagnostics::removed("qualified paths", e.span()));
            Self::node(SyntaxExpressionKind::Error, e.span())
        })
    }

    /// `break` with an optional value.
    fn break_expression<'a, I: In<'a>>(me: Rec<'a, I, SyntaxExpression>) -> impl Parser<'a, I, SyntaxExpression, Extra<'a>> + Clone {
        TokenInput::keyword(Keyword::Break)
            .ignore_then(me.or_not())
            .map_with(|v, e| Self::node(SyntaxExpressionKind::Break(v.map(Box::new)), e.span()))
    }

    /// `return` with an optional value.
    fn return_expression<'a, I: In<'a>>(me: Rec<'a, I, SyntaxExpression>) -> impl Parser<'a, I, SyntaxExpression, Extra<'a>> + Clone {
        TokenInput::keyword(Keyword::Return)
            .ignore_then(me.or_not())
            .map_with(|v, e| Self::node(SyntaxExpressionKind::Return(v.map(Box::new)), e.span()))
    }

    /// `move |a, b: T| -> R { .. }` / `|x| x + 1` / `|| 0`.
    fn closure<'a, I: In<'a>>(handles: &Handles<'a, I>, me: Rec<'a, I, SyntaxExpression>) -> impl Parser<'a, I, SyntaxExpression, Extra<'a>> + Clone + use<'a, I> {
        TokenInput::keyword(Keyword::Move)
            .map_with(|_, e| e.span())
            .validate(|at, _, emitter| emitter.emit(ReservedMarker::report(Keyword::Move, at)))
            .or_not()
            .then(Self::closure_parameters(handles))
            .then(TokenInput::first_of(vec![
                TokenInput::punctuation(Punctuation::Arrow)
                    .ignore_then(handles.value_type.clone())
                    .then(handles.block.clone().map_with(|b: SyntaxBlock, e| {
                        Self::node(SyntaxExpressionKind::Block(b), e.span())
                    }))
                    .map(|(ty, body)| (Some(ty), body))
                    .boxed(),
                me.map(|body| (None, body)).boxed(),
            ]))
            .map_with(|((_, params), (ret, body)), e| Self::node(SyntaxExpressionKind::Closure { params, return_type: ret, body: Box::new(body) }, e.span()))
    }

    /// `||` or `|a, b: T|`.
    fn closure_parameters<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, Vec<SyntaxClosureParam>, Extra<'a>> + Clone + use<'a, I> {
        let parameter = PatternGrammar::binding(handles)
            .then(TokenInput::punctuation(Punctuation::Colon).ignore_then(handles.value_type.clone()).or_not())
            .map_with(|(pat, ty), e| SyntaxClosureParam { pattern: pat, value_type: ty, span: Location(e.span()) });
        choice((
            TokenInput::punctuation(Punctuation::OrOr).to(Vec::new()),
            parameter
                .separated_by(TokenInput::punctuation(Punctuation::Comma))
                .allow_trailing()
                .collect::<Vec<_>>()
                .delimited_by(TokenInput::punctuation(Punctuation::Or), TokenInput::punctuation(Punctuation::Or)),
        ))
    }

    // ---- block-like expressions ---------------------------------------------------------------

    /// `if`, `match`, `while`, `loop`, `for` and a plain block: expressions that
    /// end at their closing brace, so a statement needs no `;` after them.
    pub(crate) fn block_like<'a, I: In<'a>>(handles: &Handles<'a, I>) -> P<'a, I, SyntaxExpression> {
        let loop_expression = TokenInput::keyword(Keyword::Loop)
            .ignore_then(handles.block.clone())
            .map_with(|body, e| Self::node(SyntaxExpressionKind::Loop { body }, e.span()));
        TokenInput::first_of(vec![
            Self::if_expression(handles).boxed(),
            Self::match_expression(handles).boxed(),
            Self::while_expression(handles).boxed(),
            loop_expression.boxed(),
            Self::for_expression(handles).boxed(),
            Self::block_expression(handles).boxed(),
        ])
    }

    /// A block as an expression.
    fn block_expression<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, SyntaxExpression, Extra<'a>> + Clone + use<'a, I> {
        handles.block.clone().map_with(|b: SyntaxBlock, e| Self::node(SyntaxExpressionKind::Block(b), e.span()))
    }

    /// `let pat = expr` or an expression, with no struct literal at the top.
    fn condition<'a, I: In<'a>>(handles: &Handles<'a, I>) -> P<'a, I, SyntaxExpression> {
        TokenInput::first_of(vec![
            TokenInput::keyword(Keyword::Let)
                .ignore_then(handles.pattern.clone())
                .then_ignore(TokenInput::punctuation(Punctuation::Eq))
                .then(Self::head_value(handles))
                .map_with(|(pat, e), sp| Self::node(SyntaxExpressionKind::Let { pattern: pat, expression: Box::new(e) }, sp.span()))
                .boxed(),
            Self::head_value(handles),
        ])
    }

    /// The value in the head of a form with a body, with no struct literal at the top. A brace after it opens the body, so
    /// fields written there (`if a == A { x: 1 } { .. }`) are one `E0900`: the parser reads on at the brace of the body.
    pub(crate) fn head_value<'a, I: In<'a>>(handles: &Handles<'a, I>) -> P<'a, I, SyntaxExpression> {
        let refused = Self::fields_before_a_body()
            .then_ignore(Recovery::skip_group())
            .then_ignore(Recovery::skip_head_rest())
            .validate(|colon: Span, _, emitter| emitter.emit(ParseDiagnostics::fields_in_a_head(colon)));
        handles.expression_namespace.clone().then_ignore(refused.or_not()).boxed()
    }

    /// Looks ahead, without consuming, for the fields `{ name: ..` of a literal and a `{` after their group in the same statement; the
    /// span of the `:`. A group with a `;` of its own is a body, a param of a generation in it (`{ x: f64 = 1.0; }`, §8.1.20), and so is
    /// one an `else` follows. It reads tokens only, so a failure is positioned at the brace.
    fn fields_before_a_body<'a, I: In<'a>>() -> impl Parser<'a, I, Span, Extra<'a>> + Clone {
        custom(|inp| {
            let marker = inp.save();
            let start = inp.cursor();
            let opened = inp.next().is_some_and(|token| TokenInput::is_left_brace(&token));
            let first = inp.span_since(&start);
            let named = opened && inp.next().is_some_and(|token| matches!(token, Token::Identifier(_) | Token::RawIdentifier(_)));
            let before = inp.cursor();
            let fields = named && inp.next().is_some_and(|token| matches!(token, Token::Punctuation(Punctuation::Colon)));
            let colon = inp.span_since(&before);
            // the group of the fields is open
            let mut depth = 1usize;
            let mut body = false;
            // the token read is the first after a group that closed
            let mut follows = false;
            while fields && !body {
                let Some(token) = inp.next() else { break };
                if TokenInput::is_opener(&token) {
                    body = depth == 0 && TokenInput::is_left_brace(&token);
                    depth += 1;
                } else if TokenInput::is_closer(&token) {
                    let Some(outer) = depth.checked_sub(1) else { break };
                    depth = outer;
                    follows = depth == 0;
                    continue;
                } else if depth <= 1 && matches!(token, Token::Punctuation(Punctuation::Semi)) {
                    break;
                } else if follows && matches!(token, Token::Keyword(Keyword::Else)) {
                    break;
                }
                follows = false;
            }
            inp.rewind(marker);
            if body { Ok(colon) } else { Err(ParseDiagnostics::nothing_expected::<I>(first)) }
        })
    }

    /// `if cond { .. }`, with an `else` block or an `else if` chain.
    fn if_expression<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, SyntaxExpression, Extra<'a>> + Clone + use<'a, I> {
        let condition = Self::condition(handles);
        let block = handles.block.clone();
        let block_expression = Self::block_expression(handles);
        recursive(move |if_expression| {
            TokenInput::keyword(Keyword::If)
                .ignore_then(condition.clone())
                .then(block.clone())
                .then(TokenInput::keyword(Keyword::Else).ignore_then(TokenInput::first_of(vec![if_expression.boxed(), block_expression.clone().boxed()])).or_not())
                .map_with(|((cond, then), else_), e| {
                    Self::node(SyntaxExpressionKind::If { condition: Box::new(cond), then, else_: else_.map(Box::new) }, e.span())
                })
        })
    }

    /// `match scrutinee { arm* }`.
    fn match_expression<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, SyntaxExpression, Extra<'a>> + Clone + use<'a, I> {
        let arms = Self::match_arm(handles)
            .repeated()
            .collect::<Vec<_>>()
            .delimited_by(TokenInput::punctuation(Punctuation::LeftBrace), TokenInput::punctuation(Punctuation::RightBrace));
        TokenInput::keyword(Keyword::Match)
            .ignore_then(Self::head_value(handles))
            .then(arms)
            .map_with(|(scrutinee, arms), e| {
                Self::node(SyntaxExpressionKind::Match { scrutinee: Box::new(scrutinee), arms }, e.span())
            })
    }

    /// `pat [if guard] => body`, the comma optional after a block-like body.
    fn match_arm<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, SyntaxArm, Extra<'a>> + Clone + use<'a, I> {
        ItemGrammar::meta(handles)
            .then(handles.pattern.clone())
            .then(TokenInput::keyword(Keyword::If).ignore_then(handles.expression.clone()).or_not())
            .then_ignore(TokenInput::punctuation(Punctuation::FatArrow))
            .then(choice((
                // A block-like body needs no comma.
                Self::block_expression(handles).then_ignore(TokenInput::punctuation(Punctuation::Comma).or_not()),
                handles
                    .expression
                    .clone()
                    .then_ignore(choice((TokenInput::punctuation(Punctuation::Comma), TokenInput::punctuation(Punctuation::RightBrace).rewind()))),
            )))
            .map_with(|(((meta, pat), guard), body), e| SyntaxArm {
                meta,
                pattern: pat,
                guard,
                body,
                span: Location(e.span()),
            })
    }

    /// `while cond { .. }`.
    fn while_expression<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, SyntaxExpression, Extra<'a>> + Clone + use<'a, I> {
        TokenInput::keyword(Keyword::While)
            .ignore_then(Self::condition(handles))
            .then(handles.block.clone())
            .map_with(|(cond, body), e| Self::node(SyntaxExpressionKind::While { condition: Box::new(cond), body }, e.span()))
    }

    /// `for pat in iter { .. }`.
    fn for_expression<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, SyntaxExpression, Extra<'a>> + Clone + use<'a, I> {
        TokenInput::keyword(Keyword::For)
            .ignore_then(PatternGrammar::binding(handles))
            .then_ignore(TokenInput::keyword(Keyword::In))
            .then(Self::head_value(handles))
            .then(handles.block.clone())
            .map_with(|((pat, iter), body), e| {
                Self::node(SyntaxExpressionKind::For { pattern: pat, iter: Box::new(iter), body }, e.span())
            })
    }

    // ---- blocks and statements ----------------------------------------------------------------

    /// A block: `{ stmt* }`.
    pub(crate) fn block<'a, I: In<'a>>(handles: &Handles<'a, I>) -> P<'a, I, SyntaxBlock> {
        Self::statement(handles)
            .repeated()
            .collect::<Vec<_>>()
            .delimited_by(TokenInput::punctuation(Punctuation::LeftBrace), TokenInput::punctuation(Punctuation::RightBrace))
            .map_with(|stmts, e| SyntaxBlock { statements: stmts, span: Location(e.span()) })
            .boxed()
    }

    /// One statement: `let`, `;`, a block-like expression, an expression
    /// statement, a `contribution` (`e +> e;`) or a `commit` (`place <- e
    /// [after e];`). The last statement of a block may omit its `;`.
    pub(crate) fn statement<'a, I: In<'a>>(handles: &Handles<'a, I>) -> P<'a, I, SyntaxStatement> {
        // Every form but an item takes outer docs and attributes (Rust's `stmt`).
        let empty = TokenInput::punctuation(Punctuation::Semi).map_with(|_, e| Self::statement_node(SyntaxStatementKind::Empty, e.span()));
        let with_meta = ItemGrammar::meta(handles)
            .then(TokenInput::first_of(vec![
                empty.boxed(),
                Self::let_statement(handles).boxed(),
                Self::signal_statement(handles).boxed(),
                Self::reaction_statement(handles).boxed(),
                Self::block_like_statement(handles).boxed(),
                Self::simple_statement(handles).boxed(),
            ]))
            .map(|(meta, mut s): (SyntaxMetadata, SyntaxStatement)| {
                s.meta = meta;
                s
            });
        let statement = TokenInput::first_of(vec![Self::item_statement(handles).boxed(), with_meta.boxed()])
            .labelled("statement")
            .boxed();
        Recovery::recover(statement, false, |span| SyntaxStatement {
            meta: SyntaxMetadata::default(),
            kind: SyntaxStatementKind::Expression { expression: SyntaxExpression { kind: SyntaxExpressionKind::Error, span: Location(span) }, semi: true },
            span: Location(span),
        })
    }

    /// A statement node of `kind` over `span`, with no docs or attributes yet.
    fn statement_node(kind: SyntaxStatementKind, span: Span) -> SyntaxStatement {
        SyntaxStatement { meta: SyntaxMetadata::default(), kind, span: Location(span) }
    }

    /// `let pat [: T] [= init [else { .. }]];`.
    fn let_statement<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, SyntaxStatement, Extra<'a>> + Clone + use<'a, I> {
        TokenInput::keyword(Keyword::Let)
            .ignore_then(PatternGrammar::binding(handles))
            .then(TokenInput::punctuation(Punctuation::Colon).ignore_then(handles.value_type.clone()).or_not())
            .then(
                TokenInput::punctuation(Punctuation::Eq)
                    .ignore_then(handles.expression.clone())
                    // `else` is matched without listing it among the expected tokens: it is
                    // rare enough that an error after `let x = 1` names `;` first.
                    .then(select! { Token::Keyword(Keyword::Else) => () }.ignore_then(handles.block.clone()).or_not())
                    .or_not(),
            )
            .then_ignore(TokenInput::punctuation(Punctuation::Semi))
            .map_with(|((pat, ty), tail), e| {
                let (init, else_) = match tail {
                    Some((init, else_)) => (Some(init), else_),
                    None => (None, None),
                };
                Self::statement_node(SyntaxStatementKind::Let { pattern: pat, value_type: ty, initial_value: init, else_ }, e.span())
            })
    }

    /// Whether the token starts a block-like expression. Which of the two statement forms applies
    /// is decided by the first token, so a statement is never parsed twice (that would cost
    /// 2^depth when an error sits deep inside nested blocks).
    fn starts_block_like(t: &Token) -> bool {
        matches!(
            t,
            Token::Keyword(Keyword::If | Keyword::Match | Keyword::While | Keyword::Loop | Keyword::For)
                | Token::Punctuation(Punctuation::LeftBrace)
        )
    }

    /// A block-like expression as a statement, its `;` optional.
    fn block_like_statement<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, SyntaxStatement, Extra<'a>> + Clone + use<'a, I> {
        any()
            .filter(Self::starts_block_like)
            .rewind()
            .ignore_then(Self::block_like(handles))
            .then(TokenInput::punctuation(Punctuation::Semi).or_not())
            .map_with(|(expr, semi), e| Self::statement_node(SyntaxStatementKind::Expression { expression: expr, semi: semi.is_some() }, e.span()))
    }

    /// An expression, then what ends the statement: `+> rhs;`, `<- value [after e];`, `;`, or the
    /// block's `}`.
    fn simple_statement<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, SyntaxStatement, Extra<'a>> + Clone + use<'a, I> {
        any()
            .filter(|t: &Token| !Self::starts_block_like(t))
            .rewind()
            .ignore_then(handles.expression.clone())
            .then(Self::statement_tail(handles))
            .map_with(|(lhs, tail), e| {
                let kind = match tail {
                    StatementTail::Contribution(rhs) => SyntaxStatementKind::Contribution { left: lhs, right: rhs },
                    StatementTail::Commit(value, after) => SyntaxStatementKind::Commit { place: lhs, value, after },
                    StatementTail::Semi => SyntaxStatementKind::Expression { expression: lhs, semi: true },
                    StatementTail::Last => SyntaxStatementKind::Expression { expression: lhs, semi: false },
                };
                Self::statement_node(kind, e.span())
            })
    }

    /// What ends a simple statement.
    fn statement_tail<'a, I: In<'a>>(handles: &Handles<'a, I>) -> P<'a, I, StatementTail> {
        let semi = TokenInput::punctuation(Punctuation::Semi);
        TokenInput::first_of(vec![
            TokenInput::punctuation(Punctuation::PlusGreaterThan)
                .ignore_then(handles.expression.clone())
                .then_ignore(semi.clone())
                .map(StatementTail::Contribution)
                .boxed(),
            TokenInput::punctuation(Punctuation::LessThanMinus)
                .ignore_then(handles.expression.clone())
                .then(TokenInput::keyword(Keyword::After).ignore_then(handles.expression.clone()).or_not())
                .then_ignore(semi.clone())
                .map(|(v, after)| StatementTail::Commit(v, after))
                .boxed(),
            semi.to(StatementTail::Semi).boxed(),
            TokenInput::punctuation(Punctuation::RightBrace).rewind().to(StatementTail::Last).boxed(),
        ])
    }

    /// `signal name: T [= init] [where cond];`: a module and `digital` form, parsed here so a context check can
    /// name it where it is not allowed.
    fn signal_statement<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, SyntaxStatement, Extra<'a>> + Clone + use<'a, I> {
        TokenInput::keyword(Keyword::Signal)
            .ignore_then(TokenInput::identifier())
            .then_ignore(TokenInput::punctuation(Punctuation::Colon))
            .then(TypeGrammar::signal_type(handles))
            .then(TokenInput::punctuation(Punctuation::Eq).ignore_then(handles.expression.clone()).or_not())
            .then(TokenInput::keyword(Keyword::Where).ignore_then(handles.expression.clone()).or_not())
            .then_ignore(TokenInput::punctuation(Punctuation::Semi))
            .map_with(|(((name, ty), init), where_), e| Self::statement_node(SyntaxStatementKind::Signal { name, value_type: ty, initial_value: init, where_ }, e.span()))
    }

    /// `on event { .. }`: a module and `digital` form, parsed here so a context check can name it
    /// where it is not allowed.
    fn reaction_statement<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, SyntaxStatement, Extra<'a>> + Clone + use<'a, I> {
        TokenInput::keyword(Keyword::On)
            .ignore_then(Self::head_value(handles))
            .then(handles.block.clone())
            .map_with(|(event, body), e| Self::statement_node(SyntaxStatementKind::Reaction(SyntaxReaction { event, body }), e.span()))
    }

    /// A Rust item inside a block: it starts with an item keyword, after any doc comments and
    /// attributes (which are then the item's own).
    fn item_statement<'a, I: In<'a>>(handles: &Handles<'a, I>) -> impl Parser<'a, I, SyntaxStatement, Extra<'a>> + Clone + use<'a, I> {
        let item_keyword = any().filter(|t: &Token| {
            matches!(
                t,
                Token::Keyword(Keyword::Const | Keyword::Fn | Keyword::Use | Keyword::Struct | Keyword::Enum | Keyword::Impl | Keyword::Trait | Keyword::Mod | Keyword::Module | Keyword::Pub | Keyword::Extern | Keyword::Type | Keyword::Static)
            )
        });
        // `alias Name` opens an item too (A.1): the item is kept and `E0383` names it (§8.6.1).
        let item_head = choice((item_keyword.ignored(), ModuleGrammar::alias_head()));
        ItemGrammar::meta(handles)
            .ignore_then(item_head)
            .rewind()
            .ignore_then(handles.item.clone())
            .map_with(|item, e| Self::statement_node(SyntaxStatementKind::Item(Box::new(item)), e.span()))
    }
}
