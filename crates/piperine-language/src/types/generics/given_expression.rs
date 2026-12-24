//! A const expression of a generic item read where another item uses that one (§3.8.9): the length `N + 1` of a field of
//! `Tail<N>`, read from a `Tail<M>` inside a function over its own `N`, keeps what the struct's `N` stands for there, so an
//! instantiation of the function folds it over the right values.

use super::associated_length::AssociatedConstants;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyWalk, DeclarationId, DeclarationKind, Design, GenericParamData, PomResolution};
use crate::types::{CheckedType, ConstTerm, FoldValues, GenericValue, Length, Substitution};

/// A const expression with what each generic parameter it reads is given.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct GivenExpression {
    /// The expression, as its item writes it.
    expression: BodyExpressionId,
    /// Every generic parameter the expression reads, in the order read, with the argument it stands for; a parameter nothing
    /// gives stands for itself.
    arguments: Vec<(DeclarationId, GenericValue)>,
}

impl GivenExpression {
    /// `expression` with every generic parameter it reads standing for itself. `None` for an expression that reads a param of a
    /// module, whose value the body it is lowered for gives, not an argument.
    pub(super) fn standing(design: &Design, expression: BodyExpressionId) -> Option<GivenExpression> {
        let mut given = GivenExpression { expression, arguments: Vec::new() };
        given.reads_only_generic_parameters(design, expression).then_some(given)
    }

    /// Adds each generic parameter `expression` reads to the arguments, once, standing for itself; whether it reads no param of
    /// a module.
    fn reads_only_generic_parameters(&mut self, design: &Design, expression: BodyExpressionId) -> bool {
        let node = design.expression_node(expression);
        if let BodyExpressionKind::Path(path) = &node.kind {
            // `T::WIDTH` reads `T` in its first segment
            for segment in &design.path_node(*path).segments {
                let PomResolution::Declaration(read) = segment.resolution else { continue };
                let itself = match &design.declaration_data(read).kind {
                    DeclarationKind::Param(_) => return false,
                    DeclarationKind::GenericParam(GenericParamData::Const { .. }) => GenericValue::Const(ConstTerm::Param(read)),
                    DeclarationKind::GenericParam(_) => GenericValue::Type(CheckedType::Param(read)),
                    _ => continue,
                };
                self.add_standing(read, itself);
            }
            // `Self::COUNT` reads what the trait or the `impl` around it is given
            let constants = AssociatedConstants::of(design);
            for (parameter, itself) in constants.owner(expression).map_or_else(Vec::new, |owner| constants.standing(owner)) {
                self.add_standing(parameter, itself);
            }
        }
        BodyWalk::new(design).expression_children(&node.kind).into_iter().all(|child| self.reads_only_generic_parameters(design, child))
    }

    /// Adds `parameter` to the arguments, standing for `itself`, when it is not one of them.
    fn add_standing(&mut self, parameter: DeclarationId, itself: GenericValue) {
        if !self.arguments.iter().any(|(known, _)| *known == parameter) {
            self.arguments.push((parameter, itself));
        }
    }

    /// Whether the expression, or one it is given, reads a param of a module.
    pub fn reads_module_param(&self, design: &Design) -> bool {
        let given = self.arguments().any(|argument| match argument {
            GenericValue::Const(term) => term.expressions().into_iter().any(|expression| GivenExpression::standing(design, expression).is_none()),
            _ => false,
        });
        given || GivenExpression::standing(design, self.expression).is_none()
    }

    /// Whether `substitution` replaces a parameter the expression reads by something else than itself.
    pub(super) fn is_changed_by(&self, substitution: &Substitution) -> bool {
        self.arguments.iter().any(|(parameter, standing)| substitution.get(*parameter).is_some_and(|given| given != standing))
    }

    /// The expression as its item writes it.
    pub fn expression(&self) -> BodyExpressionId {
        self.expression
    }

    /// What each parameter the expression reads is given.
    pub fn arguments(&self) -> impl Iterator<Item = &GenericValue> {
        self.arguments.iter().map(|(_, argument)| argument)
    }

    /// The same expression with each argument replaced by what `replace` gives for it.
    pub fn with_arguments(&self, replace: &dyn Fn(&GenericValue) -> GenericValue) -> GivenExpression {
        GivenExpression { expression: self.expression, arguments: self.arguments.iter().map(|(parameter, argument)| (*parameter, replace(argument))).collect() }
    }

    /// What the expression folds over: each const argument as `constant` reads it, and each type argument as `given` reads it, with
    /// its level count, which `T::WIDTH` reads (§2), when that is known. A const parameter whose argument has no number is left out.
    pub fn values(&self, constant: &dyn Fn(&ConstTerm) -> Option<i128>, given: &dyn Fn(&CheckedType) -> (CheckedType, Option<u32>)) -> FoldValues {
        let mut values = FoldValues::default();
        for (parameter, argument) in &self.arguments {
            match argument {
                GenericValue::Const(term) => constant(term).and_then(|number| u128::try_from(number).ok()).into_iter().for_each(|number| values.bind_number(*parameter, number)),
                GenericValue::Type(ty) => {
                    let (read, levels) = given(ty);
                    values.bind_type(*parameter, read, levels);
                }
                GenericValue::Function(_) | GenericValue::Closure(_) => {}
            }
        }
        values
    }

    /// The expression as a message writes it, with what its parameters stand for: `N + 1 with N = M`.
    pub(in crate::types) fn name(&self, design: &Design) -> String {
        let given: Vec<String> = self.arguments.iter().map(|(parameter, argument)| format!("{} = {}", Length::Generic(ConstTerm::Param(*parameter)).name(design), argument.name(design))).collect();
        format!("{} with {}", design.expression(self.expression).text(), given.join(", "))
    }
}

impl ConstTerm {
    /// The params of modules the term reads, those of the arguments it is given included.
    pub fn module_params(&self, design: &Design) -> Vec<DeclarationId> {
        let walk = BodyWalk::new(design);
        let (mut params, mut open) = (Vec::new(), self.expressions());
        while let Some(expression) = open.pop() {
            let kind = &design.expression_node(expression).kind;
            if let BodyExpressionKind::Path(path) = kind
                && let Some(PomResolution::Declaration(read)) = design.path_node(*path).segments.last().map(|segment| segment.resolution)
                && matches!(design.declaration_data(read).kind, DeclarationKind::Param(_))
            {
                params.push(read);
            }
            open.extend(walk.expression_children(kind));
        }
        params
    }
}
