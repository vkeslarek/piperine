//! A trait's constant read through a type (§3.7.1): `W::NAME`, `Self::NAME` and `S::NAME` read the constant as the call of a
//! trait function with no parameter is made (§3.7.8). The one lookup gives the candidates: the traits that bound a type
//! parameter, a trait's own `Self` with its supertraits, the trait an `impl` implements for the `Self` of its items, and the
//! ranks of a named type. Two candidates of one rank are `E0164`; one is recorded as the [`AssociatedRead`] the instance
//! dispatches, so the constant is the one of the `impl` chosen, or the trait's default instantiated for that `impl`.

use crate::msl::words::PathWord;
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, GenericParamData, PomResolution};

use super::ExpressionTyping;
use crate::types::generics::bounds::BoundCheck;
use crate::types::{AssociatedName, AssociatedRead, CheckedType, Substitution, TraitArguments};

impl ExpressionTyping<'_, '_> {
    /// Judges the read `expr` of the constant `constant` through a type, and records how the instance dispatches it. Nothing
    /// is recorded for a constant that is no trait's (a free `const`, an inherent `impl`'s), which is read as it is named.
    pub(super) fn associated_constant(&mut self, expr: BodyExpressionId, constant: DeclarationId) {
        let design = self.state.design;
        let BodyExpressionKind::Path(path) = &design.expression_node(expr).kind else { return };
        let segments = design.path_node(*path).segments.clone();
        let ([.., owner, member], true) = (segments.as_slice(), self.of_a_trait(constant)) else { return };
        let name = AssociatedName::constant(&member.name.text);
        let read = match owner.resolution {
            _ if segments.len() == 2 && owner.name.text == PathWord::SELF_TYPE => self.constant_through_self(expr, name),
            PomResolution::Declaration(parameter) if matches!(design.declaration_data(parameter).kind, DeclarationKind::GenericParam(GenericParamData::Type { .. })) => {
                self.constant_through_bounds(expr, parameter, name)
            }
            _ => match self.path_owner_type(expr) {
                Some(owner_type) => self.constant_through_type(expr, &owner_type, name),
                None => {
                    self.constant_through_no_type(expr, name);
                    None
                }
            },
        };
        let Some(read) = read else { return };
        // every item the instance may dispatch to is checked, as a call through a bound reaches every `impl`'s function
        self.reach(read.item);
        let implementations = self.state.traits.implementations_of(read.item);
        implementations.into_iter().for_each(|item| self.reach(item));
        self.state.result.associated_reads.insert(expr, read);
    }

    /// Whether `constant` is declared in a trait or in an `impl` of one.
    fn of_a_trait(&self, constant: DeclarationId) -> bool {
        let design = self.state.design;
        design.declaration_data(constant).parent.is_some_and(|parent| match &design.declaration_data(parent).kind {
            DeclarationKind::Trait(_) => true,
            DeclarationKind::Impl(data) => data.trait_.is_some(),
            _ => false,
        })
    }

    /// `Self::NAME` at `expr`: in a trait, read through the trait's own `Self` as through a bound; in an `impl` of a trait,
    /// through the type the `impl` is written for, the inherent `impl`s of that type first, then the trait the `impl`
    /// implements with the arguments its header gives it, as a bound `Self: Tr<..>` gives them; in an inherent `impl`, through
    /// its type.
    fn constant_through_self(&mut self, expr: BodyExpressionId, name: AssociatedName<'_>) -> Option<AssociatedRead> {
        let design = self.state.design;
        let owner = self.enclosing_impl_or_trait(expr)?;
        let DeclarationKind::Impl(data) = &design.declaration_data(owner).kind else { return self.constant_through_bounds(expr, owner, name) };
        let (written, self_value_type) = (data.trait_, data.self_value_type);
        let receiver = self.lower_type_quietly(self_value_type)?;
        let implemented = written.and_then(|path| design.path_node(path).segments.last().map(|segment| segment.resolution));
        let Some(PomResolution::Declaration(trait_declaration)) = implemented else { return self.constant_through_type(expr, &receiver, name) };
        if !matches!(receiver, CheckedType::Param(_)) && self.inherent_constant(&receiver, expr, name) {
            return None;
        }
        let (_, header) = BoundCheck::new(self).impl_header(owner, trait_declaration, &receiver)?;
        let candidates = self.generics().seeded_candidates(vec![(trait_declaration, Some(TraitArguments { values: header, through: Substitution::new() }))], &receiver, name);
        if candidates.is_empty() {
            return self.constant_through_type(expr, &receiver, name);
        }
        let read = self.one_bound_candidate(expr, &receiver, name, candidates)?;
        // the `impl`'s own trait is the `impl` itself; a supertrait's is chosen by its clause's arguments in the instance
        let own = self.trait_declaring(read.item) == Some(trait_declaration);
        Some(AssociatedRead { implementation: own.then_some(owner), ..read })
    }

    /// Whether the inherent `impl`s of `receiver` give the constant `name`: rank 1 of the lookup, read as it is named.
    fn inherent_constant(&mut self, receiver: &CheckedType, expr: BodyExpressionId, name: AssociatedName<'_>) -> bool {
        let calling_crate = self.state.lookup.crate_of(self.state.design.expression_node(expr).owner);
        let entries = BoundCheck::new(self).member_entries(receiver, name, calling_crate);
        entries.first().is_some_and(|(entry, _)| self.state.traits.trait_of_impl(*entry).is_none() && matches!(self.state.design.declaration_data(*entry).kind, DeclarationKind::Impl(_)))
    }

    /// `W::NAME` at `expr`, `parameter` a type parameter or a trait's own `Self`: the constant of the trait that bounds it, or of
    /// a supertrait with the arguments its clause gives under the bound's, as a method through the bound is found.
    fn constant_through_bounds(&mut self, expr: BodyExpressionId, parameter: DeclarationId, name: AssociatedName<'_>) -> Option<AssociatedRead> {
        let candidates = self.generics().trait_member_candidates(parameter, name);
        self.one_bound_candidate(expr, &CheckedType::Param(parameter), name, candidates)
    }

    /// The one of the candidates `candidates` (each the constant of a trait with the arguments its bound gives it) that the read
    /// `expr` through `receiver` reads, dispatched by those arguments in the instance; two are `E0164` naming each trait with its
    /// arguments, none is no read of a trait's constant.
    fn one_bound_candidate(&mut self, expr: BodyExpressionId, receiver: &CheckedType, name: AssociatedName<'_>, mut candidates: Vec<(DeclarationId, Option<TraitArguments>)>) -> Option<AssociatedRead> {
        if candidates.len() > 1 {
            let design = self.state.design;
            let named: Vec<String> = candidates.iter().map(|(item, given)| {
                let owner = design.declaration_data(*item).parent.and_then(|parent| design.declaration_data(parent).name.as_ref()).map_or_else(|| "a trait".to_string(), |written| written.text.clone());
                match given.as_ref().filter(|given| !given.values.is_empty()) {
                    Some(given) => format!("{owner}<{}>", given.values.iter().map(|value| value.name(design)).collect::<Vec<_>>().join(", ")),
                    None => owner,
                }
            }).collect();
            self.report_ambiguous(expr, receiver, name.text, &named, "bound the type by one use of each trait that gives the constant");
            return None;
        }
        let (item, given) = candidates.pop()?;
        Some(AssociatedRead { item, receiver: receiver.clone(), arguments: given.unwrap_or_default(), implementation: None })
    }

    /// `S::NAME` at `expr` through the named type `owner_type`: the ranks of the lookup on that type, as `S::f()` has them.
    /// Rank 1 is read as it is named; one `impl` of a trait in rank 2 is the read's; two are `E0164`, naming each `impl` by
    /// its trait's arguments.
    fn constant_through_type(&mut self, expr: BodyExpressionId, owner_type: &CheckedType, name: AssociatedName<'_>) -> Option<AssociatedRead> {
        let calling_crate = self.state.lookup.crate_of(self.state.design.expression_node(expr).owner);
        let entries = BoundCheck::new(self).member_entries(owner_type, name, calling_crate);
        let trait_entries: Vec<(DeclarationId, DeclarationId, DeclarationId)> = entries.iter().filter_map(|(entry, item)| self.state.traits.trait_of_impl(*entry).map(|trait_declaration| (*entry, *item, trait_declaration))).collect();
        match trait_entries.as_slice() {
            [] => None,
            [(entry, item, trait_declaration)] => {
                let declared = self.state.traits.item(*trait_declaration, name.text).unwrap_or(*item);
                Some(AssociatedRead { item: declared, receiver: owner_type.clone(), arguments: TraitArguments::default(), implementation: Some(*entry) })
            }
            several => {
                let named: Vec<String> = several.iter().map(|(entry, _, trait_declaration)| self.implementation_name(*entry, *trait_declaration, owner_type)).collect();
                self.report_ambiguous(expr, owner_type, name.text, &named, "read it through a bound that writes the trait's arguments (`X: Tr<..>`) to select one");
                None
            }
        }
    }

    /// `Tr::NAME` at `expr`, a trait's constant read through the trait: no type is `Self`, so no `impl` gives the constant
    /// (`E0181`); it is read through a type, `T::NAME`.
    fn constant_through_no_type(&mut self, expr: BodyExpressionId, name: AssociatedName<'_>) {
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        let message = format!("`{}` is read through a trait, which names no type for `Self`: read it through a type that implements the trait, `T::{}` (§3.7.1)", name.text, name.text);
        self.coded(file, "E0181", span, message, "no type for `Self`");
    }

    /// The `impl` `entry` of the trait `trait_declaration` for `owner_type`, named by the trait and the arguments its header gives
    /// it (`A<2, u8>`).
    fn implementation_name(&mut self, entry: DeclarationId, trait_declaration: DeclarationId, owner_type: &CheckedType) -> String {
        let design = self.state.design;
        let named = design.declaration_data(trait_declaration).name.as_ref().map_or_else(|| "a trait".to_string(), |written| written.text.clone());
        match BoundCheck::new(self).impl_header(entry, trait_declaration, owner_type).map(|(_, arguments)| arguments.iter().map(|value| value.name(design)).collect::<Vec<_>>()) {
            Some(arguments) if !arguments.is_empty() => format!("{named}<{}>", arguments.join(", ")),
            _ => named,
        }
    }

    /// The trait that declares the item `item`, when a trait does.
    fn trait_declaring(&self, item: DeclarationId) -> Option<DeclarationId> {
        let design = self.state.design;
        design.declaration_data(item).parent.filter(|parent| matches!(design.declaration_data(*parent).kind, DeclarationKind::Trait(_)))
    }

    /// The `impl` or the trait the expression `expr` is written in, through the items around it.
    fn enclosing_impl_or_trait(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        let design = self.state.design;
        let mut at = Some(design.expression_node(expr).owner);
        while let Some(declaration) = at {
            if matches!(design.declaration_data(declaration).kind, DeclarationKind::Impl(_) | DeclarationKind::Trait(_)) {
                return Some(declaration);
            }
            at = design.declaration_data(declaration).parent;
        }
        None
    }
}
