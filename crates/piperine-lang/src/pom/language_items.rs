//! The language items: the declarations of `std` the compiler gives a meaning to (code-clarity design.md, CC-11).
//!
//! Each one is found **once**, by its path from the root of `std`, when the design is resolved; from then on the
//! compiler compares declaration ids, never names. A model's own item of the same name is another declaration with
//! another id, so it is the model's (shadowing needs no rule). This file holds the only table from a `std` path to a
//! [`LanguageItem`]; a later item is one more variant, one more arm of [`LanguageItem::path`] and of
//! [`LanguageItem::is_declared_by`], and one more entry of [`LanguageItem::ALL`].

use std::collections::BTreeMap;

use super::decl::DeclKind;
use super::design::Design;
use super::ids::DeclId;
use super::resolution::Resolution;

/// A `std` item the compiler gives meaning to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LanguageItem {
    /// `std::io::parse_table`, the table reader of §22.6.4.
    ParseTable,
    /// `std::io::parse_hex`, the hex image reader of §22.6.4.
    ParseHex,
    /// `std::analog::table_model`, the interpolated table of §22.2.15.
    TableModel,
    /// `std::values::logic`, the function that makes a `Logic<N>` from a pattern (§22.1.4).
    LogicFunction,
    /// `std::values::matches_bits`, the pattern test of §22.1.4.
    MatchesBits,
    /// `std::logic::Logic`, the four-state struct of §22.1.
    Logic,
    /// `std::traits::Repr`, the layout of a value on levels (§2).
    Repr,
    /// `std::traits::Repr::WIDTH`, the level count of a type (§2).
    ReprWidth,
    /// `std::traits::Repr::encode`, the levels of a value (§2).
    ReprEncode,
    /// `std::traits::Repr::decode`, the value of levels (§2).
    ReprDecode,
    /// `std::traits::PartialEq`, `==` and `!=` (H.8 rule 2).
    PartialEq,
    /// `std::traits::Eq` (H.8 rule 2).
    Eq,
    /// `std::traits::PartialOrd`, the ordering operators (H.8 rule 3).
    PartialOrd,
    /// `std::traits::Ord` (H.8 rule 3).
    Ord,
    /// `std::traits::Default`, the value with no initial value (H.8 rule 4).
    Default,
    /// `std::traits::Debug` (H.8 rule 5).
    Debug,
    /// `std::traits::Hash` (H.8 rule 5).
    Hash,
    /// `std::traits::From`, a total conversion (H.8 rule 8).
    From,
    /// `std::traits::BitAnd`, `a & b` (H.10).
    BitAnd,
    /// `std::traits::BitOr`, `a | b` (H.10).
    BitOr,
    /// `std::traits::BitXor`, `a ^ b` (H.10).
    BitXor,
    /// `std::traits::Not`, `!a` (H.10).
    Not,
    /// `std::traits::Shl`, `a << k` (H.10).
    Shl,
    /// `std::traits::Shr`, `a >> k` (H.10).
    Shr,
    /// `std::traits::Resolve`, the drives of a discrete nature combined (§4 rule 8).
    Resolve,
    /// `std::io::TableRow`, the rows `parse_table` reads: an `f64` or a tuple of `f64` (§22.6.4).
    TableRow,
    /// `std::io::Integer`, the elements `parse_hex` reads: the integer types (§22.6.4).
    Integer,
    /// `std::traits::Default::default`, the default value (H.8 rule 4).
    DefaultFunction,
    /// `std::traits::From::from`, the conversion (H.8 rule 8).
    FromFunction,
    /// `std::traits::PartialEq::eq`, the function of `==` (H.8 rule 2).
    EqualFunction,
    /// `std::traits::PartialEq::ne`, the function of `!=` (H.8 rule 2).
    NotEqualFunction,
    /// `std::traits::BitAnd::bitand`, the function of `&` (H.10).
    BitAndFunction,
    /// `std::traits::BitOr::bitor`, the function of `|` (H.10).
    BitOrFunction,
    /// `std::traits::BitXor::bitxor`, the function of `^` (H.10).
    BitXorFunction,
    /// `std::traits::Not::not`, the function of `!` (H.10).
    NotFunction,
    /// `std::traits::Shl::shl`, the function of `<<` (H.10).
    ShlFunction,
    /// `std::traits::Shr::shr`, the function of `>>` (H.10).
    ShrFunction,
}

impl LanguageItem {
    /// Every language item.
    pub const ALL: [LanguageItem; 37] = [
        LanguageItem::ParseTable,
        LanguageItem::ParseHex,
        LanguageItem::TableModel,
        LanguageItem::LogicFunction,
        LanguageItem::MatchesBits,
        LanguageItem::Logic,
        LanguageItem::Repr,
        LanguageItem::ReprWidth,
        LanguageItem::ReprEncode,
        LanguageItem::ReprDecode,
        LanguageItem::PartialEq,
        LanguageItem::Eq,
        LanguageItem::PartialOrd,
        LanguageItem::Ord,
        LanguageItem::Default,
        LanguageItem::Debug,
        LanguageItem::Hash,
        LanguageItem::From,
        LanguageItem::BitAnd,
        LanguageItem::BitOr,
        LanguageItem::BitXor,
        LanguageItem::Not,
        LanguageItem::Shl,
        LanguageItem::Shr,
        LanguageItem::Resolve,
        LanguageItem::TableRow,
        LanguageItem::Integer,
        LanguageItem::DefaultFunction,
        LanguageItem::FromFunction,
        LanguageItem::EqualFunction,
        LanguageItem::NotEqualFunction,
        LanguageItem::BitAndFunction,
        LanguageItem::BitOrFunction,
        LanguageItem::BitXorFunction,
        LanguageItem::NotFunction,
        LanguageItem::ShlFunction,
        LanguageItem::ShrFunction,
    ];

    /// The path of the item's declaration from the root of `std`.
    pub fn path(self) -> &'static str {
        match self {
            LanguageItem::ParseTable => "io::parse_table",
            LanguageItem::ParseHex => "io::parse_hex",
            LanguageItem::TableModel => "analog::table_model",
            LanguageItem::LogicFunction => "values::logic",
            LanguageItem::MatchesBits => "values::matches_bits",
            LanguageItem::Logic => "logic::Logic",
            LanguageItem::Repr => "traits::Repr",
            LanguageItem::ReprWidth => "traits::Repr::WIDTH",
            LanguageItem::ReprEncode => "traits::Repr::encode",
            LanguageItem::ReprDecode => "traits::Repr::decode",
            LanguageItem::PartialEq => "traits::PartialEq",
            LanguageItem::Eq => "traits::Eq",
            LanguageItem::PartialOrd => "traits::PartialOrd",
            LanguageItem::Ord => "traits::Ord",
            LanguageItem::Default => "traits::Default",
            LanguageItem::Debug => "traits::Debug",
            LanguageItem::Hash => "traits::Hash",
            LanguageItem::From => "traits::From",
            LanguageItem::BitAnd => "traits::BitAnd",
            LanguageItem::BitOr => "traits::BitOr",
            LanguageItem::BitXor => "traits::BitXor",
            LanguageItem::Not => "traits::Not",
            LanguageItem::Shl => "traits::Shl",
            LanguageItem::Shr => "traits::Shr",
            LanguageItem::Resolve => "traits::Resolve",
            LanguageItem::TableRow => "io::TableRow",
            LanguageItem::Integer => "io::Integer",
            LanguageItem::DefaultFunction => "traits::Default::default",
            LanguageItem::FromFunction => "traits::From::from",
            LanguageItem::EqualFunction => "traits::PartialEq::eq",
            LanguageItem::NotEqualFunction => "traits::PartialEq::ne",
            LanguageItem::BitAndFunction => "traits::BitAnd::bitand",
            LanguageItem::BitOrFunction => "traits::BitOr::bitor",
            LanguageItem::BitXorFunction => "traits::BitXor::bitxor",
            LanguageItem::NotFunction => "traits::Not::not",
            LanguageItem::ShlFunction => "traits::Shl::shl",
            LanguageItem::ShrFunction => "traits::Shr::shr",
        }
    }

    /// Whether a declaration of kind `kind` can be this item: a function for the five functions and the functions of a
    /// trait, a struct for `Logic`, a constant for `Repr::WIDTH`, a trait for each trait.
    fn is_declared_by(self, kind: &DeclKind) -> bool {
        match self {
            LanguageItem::ParseTable
            | LanguageItem::ParseHex
            | LanguageItem::TableModel
            | LanguageItem::LogicFunction
            | LanguageItem::MatchesBits
            | LanguageItem::ReprEncode
            | LanguageItem::ReprDecode
            | LanguageItem::DefaultFunction
            | LanguageItem::FromFunction
            | LanguageItem::EqualFunction
            | LanguageItem::NotEqualFunction
            | LanguageItem::BitAndFunction
            | LanguageItem::BitOrFunction
            | LanguageItem::BitXorFunction
            | LanguageItem::NotFunction
            | LanguageItem::ShlFunction
            | LanguageItem::ShrFunction => matches!(kind, DeclKind::Fn(_)),
            LanguageItem::Logic => matches!(kind, DeclKind::Struct(_)),
            LanguageItem::ReprWidth => matches!(kind, DeclKind::Const(_)),
            LanguageItem::Repr
            | LanguageItem::PartialEq
            | LanguageItem::Eq
            | LanguageItem::PartialOrd
            | LanguageItem::Ord
            | LanguageItem::Default
            | LanguageItem::Debug
            | LanguageItem::Hash
            | LanguageItem::From
            | LanguageItem::BitAnd
            | LanguageItem::BitOr
            | LanguageItem::BitXor
            | LanguageItem::Not
            | LanguageItem::Shl
            | LanguageItem::Shr
            | LanguageItem::Resolve
            | LanguageItem::TableRow
            | LanguageItem::Integer => matches!(kind, DeclKind::Trait(_)),
        }
    }
}

/// The declarations of the language items of one design, found once from `std`'s own files.
///
/// A `std` written for a test may declare only some of them: an item it does not declare is absent here, and a use
/// of it by the compiler is an internal error (`P0004`) at that use, never a fallback.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LanguageItems {
    /// The declaration of each item `std` declares.
    by_item: BTreeMap<LanguageItem, DeclId>,
    /// The item each of those declarations is.
    by_declaration: BTreeMap<DeclId, LanguageItem>,
}

impl LanguageItems {
    /// The language items `design`'s `std` declares, each at its [`LanguageItem::path`] and of its kind.
    pub(crate) fn of(design: &Design) -> LanguageItems {
        let standard = design.std_crate();
        let mut items = LanguageItems::default();
        for item in LanguageItem::ALL {
            let Some(declaration) = standard.find(item.path()).filter(|declaration| item.is_declared_by(declaration.kind())) else { continue };
            items.by_item.insert(item, declaration.id());
            items.by_declaration.insert(declaration.id(), item);
        }
        items
    }

    /// The declaration of `item`, `None` when `std` does not declare it.
    pub fn declaration(&self, item: LanguageItem) -> Option<DeclId> {
        self.by_item.get(&item).copied()
    }

    /// The language item `declaration` is, `None` for any other declaration (a model's own among them).
    pub fn item(&self, declaration: DeclId) -> Option<LanguageItem> {
        self.by_declaration.get(&declaration).copied()
    }

    /// The language item a name resolved to, `None` when it names no declaration or one that is no item.
    pub fn resolved(&self, resolution: Resolution) -> Option<LanguageItem> {
        match resolution {
            Resolution::Decl(declaration) => self.item(declaration),
            _ => None,
        }
    }

    /// Whether a name resolved to the declaration of `item`.
    pub fn names(&self, resolution: Resolution, item: LanguageItem) -> bool {
        self.resolved(resolution) == Some(item)
    }
}
