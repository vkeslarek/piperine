//! The identity of a length written as an expression over const parameters (§1.2.3): inside a generic definition two lengths
//! are one type only when they are the same expression token for token, so `N + 1` and `1 + N` are two lengths though they
//! evaluate equal at every `N`. Each length expression is stood for by the first expression of the definition that has the
//! same tokens and names, so two equal lengths hold one id and the derived equality of a type reads the identity.

use std::collections::BTreeMap;

use crate::msl::words::PathWord;
use crate::msl::{Lexer, Span};
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, Design, PomResolution};

use super::GenericsSolver;
use super::associated_length::AssociatedConstants;
use super::constant_reads::ConstantReads;
use crate::types::{ConstTerm, GenericSignature, Length};

/// The tokens of a const expression as one key: each token as written, but a name by what it resolves to.
struct LengthTokens<'d> {
    /// The design the expression is read from.
    design: &'d Design,
}

impl LengthTokens<'_> {
    /// The key of `expr`: equal for two expressions with the same tokens, the labels of their arguments among them, whose names
    /// are the same declarations, and never equal to the key of another expression.
    fn key(&self, expr: BodyExpressionId) -> String {
        let node = self.design.expression_node(expr);
        let written = self.design.file_data(self.design.declaration_data(node.owner).file).text.get(node.span.range()).unwrap_or_default();
        let names = self.names(expr);
        let (tokens, _) = Lexer::tokenize(written);
        let token = |span: &Span| names.get(&(node.span.start + span.start)).cloned().unwrap_or_else(|| written.get(span.range()).unwrap_or_default().to_string());
        let key = tokens.iter().map(|(_, span)| token(span)).collect::<Vec<_>>().join(" ");
        // an expression with no text of its own is like no other
        if key.is_empty() { format!("<expression {}>", expr.0) } else { key }
    }

    /// What each name of the paths of `expr` stands for, by where it is written. One `expr` declares itself is its spelling, and so
    /// is one the resolution leaves to the types.
    fn names(&self, expr: BodyExpressionId) -> BTreeMap<usize, String> {
        let reads = ConstantReads::of(self.design, expr);
        let mut names = BTreeMap::new();
        for path in reads.paths() {
            let path = self.design.path_node(*path);
            for segment in &path.segments {
                let meaning = match segment.resolution {
                    // `Self` is the type of the `impl` or the trait around it
                    _ if segment.name.text == PathWord::SELF_TYPE && let Some(owner) = AssociatedConstants::of(self.design).enclosing_owner(path) => format!("<self type of {}>", owner.0),
                    PomResolution::Declaration(declaration) if !reads.declares(declaration) => format!("<declaration {}>", declaration.0),
                    PomResolution::PreludeFamily { declaration, width } => format!("<family {} {width}>", declaration.0),
                    PomResolution::Declaration(_) | PomResolution::Ground | PomResolution::Unresolved | PomResolution::Deferred(_) => continue,
                };
                names.insert(segment.name.span.start, meaning);
            }
        }
        names
    }
}

impl GenericsSolver<'_, '_> {
    /// The expression that stands for the length `expr`: the first one met with the same tokens and names (§1.2.3). The
    /// braces or parentheses around the whole of it delimit it (`[u8; {N + 1}]`, `S<{N + 1}>`) and are no tokens of it.
    pub(in crate::types) fn canonical_length(&mut self, expr: BodyExpressionId) -> BodyExpressionId {
        let expr = self.state.design.same_value(expr);
        let key = LengthTokens { design: self.state.design }.key(expr);
        *self.state.generics.canonical_lengths.entry(key).or_insert(expr)
    }

    /// The expression that stands for the length of the range `expr`, an array indexed by `range`: two ranges with both bounds written
    /// alike have one length whatever arrays they index; one with no last bound ends where its own array does.
    pub(in crate::types) fn canonical_range_length(&mut self, expr: BodyExpressionId, range: BodyExpressionId) -> BodyExpressionId {
        let is_bounded = matches!(self.state.design.expression_node(range).kind, BodyExpressionKind::Range { high: Some(_), .. });
        let key = LengthTokens { design: self.state.design }.key(if is_bounded { range } else { expr });
        *self.state.generics.canonical_lengths.entry(key).or_insert(expr)
    }

    /// The generic params of the definition `current`: its own, those of the `impl` or trait around it, which a method's
    /// signature and body write lengths over as much as its own, and that `impl` or trait, whose `Self` they read constants through.
    fn definition_parameters(&self, current: DeclarationId) -> Vec<DeclarationId> {
        let design = self.state.design;
        let enclosing = design.declaration_data(current).parent.filter(|parent| matches!(design.declaration_data(*parent).kind, DeclarationKind::Impl(_) | DeclarationKind::Trait(_)));
        std::iter::once(current).chain(enclosing).flat_map(|item| GenericSignature::of(design, item).parameters().iter().map(|parameter| parameter.declaration).collect::<Vec<_>>()).chain(enclosing).collect()
    }

    /// Whether `length` is written over the generic params of `current`, the definition being checked: a bare const param of it, or
    /// an expression that names one.
    pub(in crate::types) fn is_written_in_the_definition(&self, length: &Length, current: DeclarationId) -> bool {
        let own = self.definition_parameters(current);
        match length {
            Length::Generic(ConstTerm::Param(parameter)) => own.contains(parameter),
            Length::Generic(ConstTerm::Expression(expr)) => ConstantReads::of(self.state.design, *expr).generic_parameters().iter().any(|name| own.contains(name)),
            _ => false,
        }
    }

    /// Whether `found` and `expected`, two lengths a definition meets, are two lengths of the definition being checked that are
    /// not the same expression token for token (§1.2.3): `N + 1` and `1 + N` are two types though they evaluate equal, and so are
    /// `N` and `N + 0`, a bare param being one token. A length
    /// of another item (a callee's, before its arguments are folded) is compared by value at the instantiation instead.
    pub(in crate::types) fn lengths_of_the_definition_differ(&self, found: &Length, expected: &Length) -> bool {
        let Some(current) = self.state.generics.generic_item() else { return false };
        let written_here = |length: &Length| self.is_written_in_the_definition(length, current);
        matches!((found, expected), (Length::Generic(_), Length::Generic(_))) && found != expected && written_here(found) && written_here(expected)
    }
}

impl GenericsSolver<'_, '_> {
    /// Whether `found` is an array whose length is an expression over the const params of the definition being checked, where
    /// `expected` is an array whose length is another expression: the one the instantiation of the definition folds.
    pub(in crate::types) fn length_is_written_in_the_definition(&self, found: &crate::types::CheckedType, expected: &crate::types::CheckedType) -> bool {
        use crate::types::CheckedType;
        let (CheckedType::Array(_, written), CheckedType::Array(_, wanted)) = (found, expected) else { return false };
        let Some(current) = self.state.generics.generic_item() else { return false };
        matches!((written, wanted), (Length::Generic(ConstTerm::Expression(_)), Length::Generic(ConstTerm::Expression(_) | ConstTerm::Given(_)))) && written != wanted && self.is_written_in_the_definition(written, current)
    }
}
