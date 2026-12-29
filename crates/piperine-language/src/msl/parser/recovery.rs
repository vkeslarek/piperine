//! Error recovery: a construct that fails to parse is replaced by an error node and parsing
//! resumes at the next boundary, so one run reports every error and still returns a partial tree.
//! Recovery always consumes at least one token, so a repeating parser cannot loop on it.

use super::*;

/// The recovery of a failed item or statement, and the skips it is made of.
pub(crate) struct Recovery;

impl Recovery {
    /// Tokens up to, not including, the next `;`, `{` or `}`: the rest of a form
    /// whose own diagnostic says all there is to say.
    pub(crate) fn skip_to_end<'a, I: In<'a>>() -> impl Parser<'a, I, (), Extra<'a>> + Clone {
        any()
            .filter(|t: &Token| !matches!(t, Token::Punctuation(Punctuation::Semi | Punctuation::LeftBrace | Punctuation::RightBrace)))
            .repeated()
            .ignored()
    }

    /// The rest of an item head up to its `{` or `;` (not consumed); a bracket,
    /// parenthesis or brace group inside it is skipped whole.
    pub(crate) fn skip_head_rest<'a, I: In<'a>>() -> P<'a, I, ()> {
        choice((
            any().filter(|t: &Token| matches!(t, Token::Punctuation(Punctuation::LeftParenthesis | Punctuation::LeftBracket))).rewind().ignore_then(Recovery::skip_group()),
            any().filter(|t: &Token| !TokenInput::is_closer(t) && !matches!(t, Token::Punctuation(Punctuation::Semi | Punctuation::LeftBrace))).ignored(),
        ))
        .repeated()
        .ignored()
        .boxed()
    }

    /// A balanced `( .. )`, `[ .. ]` or `{ .. }` group, contents skipped. An
    /// opener closed by another kind of delimiter (or never) is no group.
    pub(crate) fn skip_group<'a, I: In<'a>>() -> P<'a, I, ()> {
        recursive(|nested| {
            let inner = choice((
                nested,
                any().filter(|t: &Token| !TokenInput::is_opener(t) && !TokenInput::is_closer(t)).ignored(),
            ))
            .repeated()
            .boxed();
            let group = |open: Punctuation, close: Punctuation| {
                just(Token::Punctuation(open)).ignore_then(inner.clone()).then_ignore(just(Token::Punctuation(close))).ignored()
            };
            choice((
                group(Punctuation::LeftParenthesis, Punctuation::RightParenthesis),
                group(Punctuation::LeftBracket, Punctuation::RightBracket),
                group(Punctuation::LeftBrace, Punctuation::RightBrace),
            ))
        })
        .boxed()
    }

    /// A token that starts a file-level item.
    pub(crate) fn starts_item(t: &Token) -> bool {
        matches!(
            t,
            Token::Keyword(
                Keyword::Fn | Keyword::Struct | Keyword::Enum | Keyword::Impl | Keyword::Trait | Keyword::Const | Keyword::Use | Keyword::Mod
                    | Keyword::Module | Keyword::Nature | Keyword::Pub | Keyword::Extern
            ) | Token::Punctuation(Punctuation::Pound)
                | Token::DocOuter(_)
                | Token::DocOuterBlock(_)
        )
    }

    /// Skip the rest of a failed item: stop after its `{ .. }` body, the `;` behind it, or its `;`, or
    /// before the next item keyword or a closing delimiter that is not ours.
    pub(crate) fn skip_rest_of_item<'a, I: In<'a>>() -> P<'a, I, ()> {
        let behavior_start = select! { Token::Identifier(s) if s == "analog" || s == "digital" => () }
            .then(any().filter(|t: &Token| matches!(t, Token::Keyword(Keyword::For) | Token::Punctuation(Punctuation::LessThan))))
            .rewind()
            .ignored();
        // `Name<..>`: a generic list is skipped to its `>`, item keywords inside
        // it (`const N: u32`) are no place to resume.
        let angle_list = select! { Token::Identifier(_) => () }
            .then(just(Token::Punctuation(Punctuation::LessThan)))
            .ignore_then(
                any()
                    .filter(|t: &Token| !TokenInput::is_closer(t) && !matches!(t, Token::Punctuation(Punctuation::GreaterThan | Punctuation::Semi | Punctuation::LeftBrace)))
                    .repeated(),
            )
            .then_ignore(just(Token::Punctuation(Punctuation::GreaterThan)).or_not())
            .ignored();
        let more = choice((
            angle_list,
            // A bracket or parenthesis group is skipped whole.
            any()
                .filter(|t: &Token| matches!(t, Token::Punctuation(Punctuation::LeftParenthesis | Punctuation::LeftBracket)))
                .rewind()
                .ignore_then(Recovery::skip_group()),
            any()
                .filter(|t: &Token| {
                    !TokenInput::is_closer(t) && !Recovery::starts_item(t) && !matches!(t, Token::Punctuation(Punctuation::Semi | Punctuation::LeftBrace))
                })
                .ignored(),
        ))
        .and_is(behavior_start.not())
        .and_is(ModuleGrammar::alias_head().rewind().not());
        let done = choice((
            // the `;` after a brace group ends the same item (`alias Name = Target { .. };`)
            any().filter(TokenInput::is_left_brace).rewind().ignore_then(Recovery::skip_group()).then_ignore(just(Token::Punctuation(Punctuation::Semi)).or_not()),
            just(Token::Punctuation(Punctuation::Semi)).ignored(),
        ));
        more.repeated().ignore_then(done.or_not()).ignored().boxed()
    }

    /// Skip the rest of a failed statement: through its `;`, or up to the `}`
    /// that closes the block.
    pub(crate) fn skip_rest_of_statement<'a, I: In<'a>>() -> P<'a, I, ()> {
        // Only the `}` that ends the block stops the skip; a `)` or `]` that no
        // group of the statement closes is skipped with it.
        let more = choice((
            any().filter(TokenInput::is_opener).rewind().ignore_then(Recovery::skip_group()),
            any()
                .filter(|t: &Token| !matches!(t, Token::Punctuation(Punctuation::Semi | Punctuation::RightBrace)))
                .ignored(),
        ));
        more.repeated().ignore_then(just(Token::Punctuation(Punctuation::Semi)).ignored().or_not()).ignored().boxed()
    }

    /// `p`, or on failure an error node covering what was skipped. `item_like`
    /// picks the boundary: a whole item (after its body) or a statement (after
    /// its `;`).
    pub(crate) fn recover<'a, I: In<'a>, O: Clone + 'a>(
        p: P<'a, I, O>,
        item_like: bool,
        error: fn(Span) -> O,
    ) -> P<'a, I, O> {
        Recovery::recover_unless(p, item_like, error, None)
    }

    /// [`recover`] that stands aside where `unless` matches: a module body ends
    /// with an expression that is no item, and must not be skipped as one.
    pub(crate) fn recover_unless<'a, I: In<'a>, O: Clone + 'a>(
        p: P<'a, I, O>,
        item_like: bool,
        error: fn(Span) -> O,
        unless: Option<P<'a, I, ()>>,
    ) -> P<'a, I, O> {
        let skip = if item_like { Recovery::skip_rest_of_item() } else { Recovery::skip_rest_of_statement() };
        // The first token is taken unconditionally (never a closing delimiter:
        // the enclosing group must see it), so recovery makes progress.
        let first = any().filter(|t: &Token| !TokenInput::is_closer(t));
        let skipped = first.ignore_then(skip).map_with(move |_, e| error(e.span()));
        match unless {
            None => p.recover_with(via_parser(skipped)).boxed(),
            Some(unless) => p.recover_with(via_parser(skipped.and_is(unless.not()))).boxed(),
        }
    }
}
