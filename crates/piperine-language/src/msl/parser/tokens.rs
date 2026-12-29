//! Shared parser plumbing: error types, the recursive handles, token helpers.

use chumsky::extra;
use chumsky::input::ValueInput;
use chumsky::prelude::*;
use chumsky::recursive::{Direct, Recursive};

use crate::msl::ast::*;
use crate::msl::diagnostic::Diagnostic;
use crate::msl::lexer::{Keyword, Token};
use crate::msl::span::Span;

use super::{ExpressionGrammar, ItemGrammar, PatternGrammar, TypeGrammar};

/// A custom parse error: a spec code, a message, an optional help line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Custom {
    /// The diagnostic code.
    pub code: &'static str,
    /// The diagnostic message.
    pub message: String,
    /// Optional guidance for correcting the error.
    pub help: Option<String>,
}

/// One row of B.3.6: a form Rust has and the language removes.
pub(crate) struct RemovedForm {
    /// The start of the row's first cell.
    pub row: &'static str,
    pub code: &'static str,
    pub message: &'static str,
    pub help: &'static str,
}

/// The rows of B.3.6, in the order of the spec's table.
pub(crate) const REMOVED_FORMS: &[RemovedForm] = &[
    RemovedForm { row: "type aliases", code: "E0903", message: "type aliases are not part of the language", help: "write the type out" },
    RemovedForm { row: "associated types", code: "E0903", message: "associated types are not part of the language", help: "name the type where it is used" },
    RemovedForm { row: "`static` items", code: "E0903", message: "`static` items are not part of the language", help: "write a `const` item; state lives in signals" },
    RemovedForm { row: "trait-bound `where` clauses", code: "E0900", message: "trait-bound `where` clauses are not part of the language", help: "write the bound in the generic list: `<T: Tr>`" },
    RemovedForm { row: "`impl Trait` types", code: "E0900", message: "`impl Trait` types are not part of the language", help: "write a named generic: `<T: Tr>`" },
    RemovedForm { row: "qualified paths", code: "E0900", message: "qualified paths are not part of the language", help: "write a path through the type: `T::X`" },
    RemovedForm { row: "restricted visibility", code: "E0900", message: "restricted visibility is not part of the language", help: "write `pub` or no visibility" },
    RemovedForm { row: "loop labels", code: "E0905", message: "loop labels are not part of the language", help: "restructure the loop" },
    RemovedForm { row: "references and borrows", code: "E0101", message: "references and borrows are not part of the language", help: "pass the value itself: every value is copied where it is used" },
    RemovedForm { row: "pattern parameters", code: "E0900", message: "pattern parameters are not part of the language", help: "write a plain name, then `let`" },
    RemovedForm { row: "half-open range patterns", code: "E0900", message: "half-open range patterns are not part of the language", help: "write `..=x` or a guard" },
    RemovedForm { row: "a leading `::`", code: "E0900", message: "a leading `::` is not part of the language", help: "write a path from a name in scope" },
    RemovedForm { row: "inner attributes", code: "E0900", message: "inner attributes are not part of the language", help: "write an outer attribute on the item" },
    RemovedForm { row: "the never type", code: "E0900", message: "the never type is not part of the language", help: "write a unit return type" },
    RemovedForm { row: "raw-pointer types", code: "E0900", message: "raw-pointer types are not part of the language", help: "write a value or an array" },
    RemovedForm { row: "named function-pointer parameters", code: "E0900", message: "named function-pointer parameters are not part of the language", help: "write the types only: `fn(f64) -> f64`" },
    RemovedForm { row: "attributes and doc comments on a generic parameter", code: "E0900", message: "attributes and doc comments on generic parameters and struct-literal fields, and doc comments on parameters, are not part of the language", help: "put the attribute or comment on the item" },
    RemovedForm { row: "`const fn`", code: "E0900", message: "`const fn` is not part of the language", help: "write `fn`: any function may be called in a const expression" },
    RemovedForm { row: "`union` items", code: "E0900", message: "`union` items are not part of the language", help: "write a `struct` or an `enum`" },
    RemovedForm { row: "`extern` blocks", code: "E0900", message: "`extern` blocks are not part of the language", help: "write an `extern \"C\" fn` item" },
    RemovedForm { row: "`extern crate` items", code: "E0900", message: "`extern crate` is not part of the language", help: "name the dependency under `[dependencies]` in Piperine.toml" },
];

/// One of the three markers of B.3.6 (`mut`, `ref`, `move`): a reserved word (A.1) with the plain
/// form to write instead.
pub(crate) struct ReservedMarker {
    /// The reserved word.
    pub word: Keyword,
    /// What to write in its place.
    pub help: &'static str,
}

/// The markers, one row each.
pub(crate) const RESERVED_MARKERS: &[ReservedMarker] = &[
    ReservedMarker { word: Keyword::Mut, help: "write the plain form `let x`: every local may be assigned" },
    ReservedMarker { word: Keyword::Ref, help: "write the plain name: a pattern binds a copy" },
    ReservedMarker { word: Keyword::Move, help: "write `|x| e`: a closure captures by value" },
];

impl ReservedMarker {
    /// The marker for a keyword, when it is one.
    pub(crate) fn of(word: Keyword) -> Option<&'static ReservedMarker> {
        RESERVED_MARKERS.iter().find(|m| m.word == word)
    }

    /// What to write in place of the keyword `word`: the help of its row, the raw identifier of an added keyword, or another name.
    pub(crate) fn help(word: Keyword) -> String {
        match Self::of(word) {
            Some(marker) => marker.help.to_string(),
            None if Keyword::ADDED.contains(&word) => format!("choose another name, or write the keyword as a raw identifier: `r#{}`", word.as_str()),
            None => "choose another name".to_string(),
        }
    }

    /// `E0903` at the word `word` found at `span`, with the help of its row.
    pub(crate) fn report(word: Keyword, span: Span) -> Err<'static> {
        Rich::custom(span, Custom { code: "E0903", message: format!("{} is a reserved keyword", Token::Keyword(word)), help: Some(Self::help(word)) })
    }
}

impl std::fmt::Display for Custom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

pub(crate) type Parsed<O> = (Option<O>, Vec<Diagnostic>);
pub(crate) type Err<'a> = Rich<'a, Token, Span, Custom>;
pub(crate) type Extra<'a> = extra::Err<Err<'a>>;
pub(crate) type P<'a, I, O> = Boxed<'a, 'a, I, O, Extra<'a>>;
pub(crate) type Rec<'a, I, O> = Recursive<Direct<'a, 'a, I, O, Extra<'a>>>;

/// An input of spanned MSL tokens.
///
/// Kept as a trait alias: stable Rust has no `trait X = ..`, and this bound is written on every
/// grammar signature (113 of them); the blanket impl is the alias, so there is one implementor-less
/// name for `ValueInput<'a, Token = Token, Span = Span>`.
pub(crate) trait In<'a>: ValueInput<'a, Token = Token, Span = Span> {}
impl<'a, I> In<'a> for I where I: ValueInput<'a, Token = Token, Span = Span> {}

/// The mutually recursive parsers, declared up front and defined once.
#[derive(Clone)]
pub(crate) struct Handles<'a, I: In<'a>> {
    /// A type, with the `?` forms after it (`type`, B.3.7).
    pub value_type: Rec<'a, I, SyntaxType>,
    /// A type with no `?` after it (`type_base`, B.3.7): the type after `as`.
    pub base_type: Rec<'a, I, SyntaxType>,
    /// A pattern, alternatives (`a | b`) included.
    pub pattern: Rec<'a, I, SyntaxPattern>,
    /// A pattern with no top-level alternative: `let`, parameters, `for`.
    pub pattern1: Rec<'a, I, SyntaxPattern>,
    pub expression: Rec<'a, I, SyntaxExpression>,
    /// An expression that refuses a struct literal at the top level.
    pub expression_namespace: Rec<'a, I, SyntaxExpression>,
    pub block: Rec<'a, I, SyntaxBlock>,
    pub item: Rec<'a, I, Item>,
}

impl<'a, I: In<'a>> Handles<'a, I> {
    /// The mutually recursive parsers, each defined once, and none of them owning another.
    ///
    /// A definition holds other parsers of the set. It gets them as the weak clone that `recursive` hands to its
    /// closure, and the handles returned here are the only strong ones: dropping them frees the grammar.
    /// `Recursive::declare` clones are strong, so its definitions would form a reference cycle that no drop frees.
    /// The closures nest because a weak clone exists only inside its `recursive` call: every definition is built in
    /// the innermost one, where all eight exist, and each level takes its own on the way out.
    pub(crate) fn declare() -> Handles<'a, I> {
        let ((value_type, (base_type, (pattern, (pattern1, (expression, (expression_namespace, (block, (item, ())))))))), _) =
            Self::declare_handle(|all| all.value_type.clone(), |value_type| {
                Self::declare_handle(|all| all.base_type.clone(), |base_type| {
                    Self::declare_handle(|all| all.pattern.clone(), |pattern| {
                        Self::declare_handle(|all| all.pattern1.clone(), |pattern1| {
                            Self::declare_handle(|all| all.expression.clone(), |expression| {
                                Self::declare_handle(|all| all.expression_namespace.clone(), |expression_namespace| {
                                    Self::declare_handle(|all| all.block.clone(), |block| {
                                        Self::declare_handle(|all| all.item.clone(), |item| {
                                            let weak = Handles {
                                                value_type,
                                                base_type,
                                                pattern,
                                                pattern1,
                                                expression,
                                                expression_namespace,
                                                block,
                                                item,
                                            };
                                            ((), weak.definitions())
                                        })
                                    })
                                })
                            })
                        })
                    })
                })
            });
        Handles { value_type, base_type, pattern, pattern1, expression, expression_namespace, block, item }
    }

    /// One handle of the knot. `build` takes the weak clone and returns what it declared inside (`R`) with every
    /// definition; `pick` takes this handle's definition out of them.
    fn declare_handle<O: 'a, R>(
        pick: impl FnOnce(&Definitions<'a, I>) -> P<'a, I, O>,
        build: impl FnOnce(Rec<'a, I, O>) -> (R, Definitions<'a, I>),
    ) -> ((Rec<'a, I, O>, R), Definitions<'a, I>) {
        let mut built = None;
        let owned = recursive(|weak| {
            let (inner, definitions) = build(weak);
            let definition = pick(&definitions);
            built = Some((inner, definitions));
            definition
        });
        let (inner, definitions) = built.expect("`recursive` runs its closure once, before it returns");
        ((owned, inner), definitions)
    }

    /// Every definition of the set, built over these weak handles.
    fn definitions(&self) -> Definitions<'a, I> {
        let (pattern, pattern1) = PatternGrammar::definition(self);
        Definitions {
            value_type: TypeGrammar::definition(self),
            base_type: TypeGrammar::base(self),
            pattern: pattern,
            pattern1: pattern1,
            expression: ExpressionGrammar::expression(self, true, self.expression.clone()),
            expression_namespace: ExpressionGrammar::expression(self, false, self.expression_namespace.clone()),
            block: ExpressionGrammar::block(self),
            item: ItemGrammar::definition(self),
        }
    }
}

/// The definition of each parser of [`Handles`], on its way from the knot's innermost closure to its own handle.
struct Definitions<'a, I: In<'a>> {
    value_type: P<'a, I, SyntaxType>,
    base_type: P<'a, I, SyntaxType>,
    pattern: P<'a, I, SyntaxPattern>,
    pattern1: P<'a, I, SyntaxPattern>,
    expression: P<'a, I, SyntaxExpression>,
    expression_namespace: P<'a, I, SyntaxExpression>,
    block: P<'a, I, SyntaxBlock>,
    item: P<'a, I, Item>,
}
