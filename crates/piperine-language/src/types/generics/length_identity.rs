//! The identity of a length written as an expression over const parameters (§1.2.3): inside a generic definition two lengths
//! are one type only when they are the same expression token for token, so `N + 1` and `1 + N` are two lengths though they
//! evaluate equal at every `N`. Each length expression is stood for by the first expression of the definition that has the
//! same tokens and names, so two equal lengths hold one id and the derived equality of a type reads the identity.

use crate::pom::{DeclarationId, DeclarationKind, BodyTypeId, BodyTypeKind, BodyExpressionId, BodyExpressionKind, BodyStatementKind, Design, LiteralKind, PomResolution};

use super::GenericsSolver;
use super::associated_length::AssociatedConstants;
use crate::types::{ConstTerm, GenericSignature, Length};

/// The tokens of a const expression as one key: the operators, the literals as written and each name by its declaration.
struct LengthTokens<'d> {
    /// The design the expression is read from.
    design: &'d Design,
}

impl LengthTokens<'_> {
    /// `expr` without the parentheses and the one-expression blocks around it.
    fn without_delimiters(&self, expr: BodyExpressionId) -> BodyExpressionId {
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.without_delimiters(*inner),
            BodyExpressionKind::Block(block) if let [only] = block.statements.as_slice() && let BodyStatementKind::Expression { expression, semi: false } = &self.design.statement_node(*only).kind => self.without_delimiters(*expression),
            _ => expr,
        }
    }

    /// The key of `expr`: equal for two expressions with the same tokens that name the same declarations, and never equal
    /// to the key of another expression. A form a length does not take has a key of its own id.
    fn key(&self, expr: BodyExpressionId) -> String {
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Literal(literal) => match &literal.kind {
                LiteralKind::Integer(text) => format!("int:{text}"),
                _ => self.unique(expr),
            },
            BodyExpressionKind::Path(path) => {
                let segments = &self.design.path_node(*path).segments;
                match segments.last().map(|segment| segment.resolution) {
                    // `T::COUNT` and `U::COUNT` are two names of one declaration
                    Some(PomResolution::Declaration(declaration)) if let Some(owner) = AssociatedConstants::of(self.design).owner(expr) => format!("name:{}::{}", owner.0, declaration.0),
                    Some(PomResolution::Declaration(declaration)) if segments.iter().all(|segment| segment.arguments.is_none()) => format!("name:{}", declaration.0),
                    _ => self.unique(expr),
                }
            }
            BodyExpressionKind::Parenthesized(inner) => format!("({})", self.key(*inner)),
            BodyExpressionKind::Unary { op, expression } => format!("{op:?}[{}]", self.key(*expression)),
            BodyExpressionKind::Binary { op, left, right } => format!("{op:?}[{},{}]", self.key(*left), self.key(*right)),
            BodyExpressionKind::Cast { expression, value_type } => format!("as[{},{}]", self.key(*expression), self.type_key(*value_type)),
            BodyExpressionKind::Block(block) if let [only] = block.statements.as_slice() && let BodyStatementKind::Expression { expression, semi: false } = &self.design.statement_node(*only).kind => format!("{{{}}}", self.key(*expression)),
            BodyExpressionKind::Call { callee, arguments, params: None, .. } => format!("call[{},{}]", self.key(*callee), arguments.iter().map(|argument| self.key(argument.value)).collect::<Vec<_>>().join(",")),
            BodyExpressionKind::MethodCall { receiver, method, arguments, generics: None, .. } => format!("method[{},{},{}]", method.text, self.key(*receiver), arguments.iter().map(|argument| self.key(argument.value)).collect::<Vec<_>>().join(",")),
            _ => self.unique(expr),
        }
    }

    /// The key of the type a cast names: its resolved declaration or built-in, so the same type written at two sites has one key.
    fn type_key(&self, written: BodyTypeId) -> String {
        match &self.design.type_node(written).kind {
            BodyTypeKind::Path(path) => {
                let segments = &self.design.path_node(*path).segments;
                match segments.last().map(|segment| segment.resolution) {
                    Some(PomResolution::Declaration(declaration)) if segments.iter().all(|segment| segment.arguments.is_none()) => format!("type:{}", declaration.0),
                    Some(PomResolution::PreludeFamily { declaration, width }) if segments.iter().all(|segment| segment.arguments.is_none()) => format!("family:{}:{width}", declaration.0),
                    _ => format!("written:{}", written.0),
                }
            }
            _ => format!("written:{}", written.0),
        }
    }

    /// Whether every form of `expr` has tokens a key can read: a form that has none (a call, a field) is no written length to compare
    /// token for token, and is judged by value at the instantiation instead.
    fn is_written_in_tokens(&self, expr: BodyExpressionId) -> bool {
        !self.key(expr).contains("expression:")
    }

    /// A key that no other expression has.
    fn unique(&self, expr: BodyExpressionId) -> String {
        format!("expression:{}", expr.0)
    }
}

impl LengthTokens<'_> {
    /// The declarations `expr` names, every name of a path of one segment, and the open type a constant is read through.
    fn names(&self, expr: BodyExpressionId) -> Vec<DeclarationId> {
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Path(_) if let Some(owner) = AssociatedConstants::of(self.design).owner(expr) => vec![owner],
            BodyExpressionKind::Path(path) => match self.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                Some(PomResolution::Declaration(declaration)) => vec![declaration],
                _ => Vec::new(),
            },
            BodyExpressionKind::Parenthesized(inner) | BodyExpressionKind::Unary { expression: inner, .. } | BodyExpressionKind::Cast { expression: inner, .. } => self.names(*inner),
            BodyExpressionKind::Binary { left, right, .. } => self.names(*left).into_iter().chain(self.names(*right)).collect(),
            BodyExpressionKind::Call { arguments, .. } => arguments.iter().flat_map(|argument| self.names(argument.value)).collect(),
            BodyExpressionKind::MethodCall { receiver, arguments, .. } => self.names(*receiver).into_iter().chain(arguments.iter().flat_map(|argument| self.names(argument.value))).collect(),
            BodyExpressionKind::Block(block) => block.statements.iter().filter_map(|statement| match &self.design.statement_node(*statement).kind {
                BodyStatementKind::Expression { expression, .. } => Some(self.names(*expression)),
                _ => None,
            }).flatten().collect(),
            _ => Vec::new(),
        }
    }
}

impl GenericsSolver<'_, '_> {
    /// The expression that stands for the length `expr`: the first one met with the same tokens and names (§1.2.3). The
    /// braces or parentheses around the whole of it delimit it (`[u8; {N + 1}]`, `S<{N + 1}>`) and are no tokens of it.
    pub(in crate::types) fn canonical_length(&mut self, expr: BodyExpressionId) -> BodyExpressionId {
        let expr = LengthTokens { design: self.state.design }.without_delimiters(expr);
        let key = LengthTokens { design: self.state.design }.key(expr);
        *self.state.generics.canonical_lengths.entry(key).or_insert(expr)
    }

    /// The generic params of the definition `current`: its own, those of the `impl` or trait around it, which a method's
    /// signature and body write lengths over as much as its own, and that `impl` or trait, whose `Self` they read constants through.
    fn definition_parameters(&self, current: DeclarationId) -> Vec<DeclarationId> {
        let design = self.state.design;
        let enclosing = design.declaration_data(current).parent.filter(|parent| matches!(design.declaration_data(*parent).kind, DeclarationKind::Impl(_) | DeclarationKind::Trait(_)));
        std::iter::once(current).chain(enclosing).flat_map(|item| GenericSignature::of(design, item).parameters().iter().map(|parameter| parameter.declaration).collect::<Vec<_>>()).chain(enclosing).collect()
    }

    /// Whether `length` is written over the const params of `current`, the definition being checked, in tokens a key can read: a
    /// bare param of it, or an expression that names one.
    pub(in crate::types) fn is_written_in_the_definition(&self, length: &Length, current: DeclarationId) -> bool {
        let own = self.definition_parameters(current);
        let tokens = LengthTokens { design: self.state.design };
        match length {
            Length::Generic(ConstTerm::Param(parameter)) => own.contains(parameter),
            Length::Generic(ConstTerm::Expression(expr)) => tokens.is_written_in_tokens(*expr) && tokens.names(*expr).iter().any(|name| own.contains(name)),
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
