//! Calls of an associated function written in an `impl` (`Logic::from(b)`, `Pair::new(a, b)`): the arguments of a generic
//! `impl` read from the call (`impl<const N: usize> From<UInt<N>> for Logic<N>` meeting a `u4` gives `N = 4`), recorded as the
//! instantiation of the `impl` the elaborator runs. Which `impl` of a trait writes the function a name stands for (the one
//! whose source type the argument has, Appendix H.8 rule 8) is the lookup's (`associated_items.rs`).

use crate::msl::words::PathWord;
use crate::pom::{PomResolution, BodyArgument, BodyExpressionId, BodyExpressionKind, BodyTypeId, DeclarationId, DeclarationKind, GenericArgumentNode, GenericArgumentsNode};

use super::ExpressionTyping;
use super::call::CallParameters;
use crate::types::generics::inference::{BoundedCall, Inference};
use super::associated_items::AssociatedLookup;
use crate::types::{AssociatedName, CheckedType, GenericSignature, GenericValue, InherentConstant, Instantiation, Substitution};
use crate::types::generics::bounds::BoundCheck;

impl ExpressionTyping<'_, '_> {
    /// The generic `impl` (one with parameters of its own) `function` is written in.
    pub(in crate::types) fn generic_impl_of(&self, function: DeclarationId) -> Option<DeclarationId> {
        let owner = self.state.design.declaration_data(function).parent?;
        (matches!(self.state.design.declaration_data(owner).kind, DeclarationKind::Impl(_)) && self.state.design.declaration_data(owner).generics_span.is_some()).then_some(owner)
    }

    /// The type a written type is, a bundle the type of a reference to it (§7 rule 9), without a diagnostic of its own: `None` when
    /// it has none.
    pub(in crate::types) fn lower_type_quietly(&mut self, ty: BodyTypeId) -> Option<CheckedType> {
        self.state.result.written.get(&ty).cloned().or_else(|| self.lower_reference_type(ty))
    }

    /// A call of `function`, written in the generic `impl` `owner`: the arguments of the `impl` are read from the type
    /// the call is expected to have and then from the types of the call's arguments (§1.4.4), an `impl` parameter with a default
    /// takes it, and the call is recorded as an instantiation of the `impl`. A function with parameters of its own beside them is a generic
    /// call (`GenericsSolver::generic_call`), which finds both lists together.
    pub(super) fn associated_call(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, function: DeclarationId, owner: DeclarationId, args: &[BodyArgument]) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let (params, ret) = self.declared_signature(function)?;
        let signature = self.generics().generic_signature(owner);
        let mut inference = Inference::new(&signature);
        self.learn_from_type_segment(&mut inference, callee, owner);
        self.generics().learn_from_expected(&mut inference, expr, &ret);
        let (aligned, given) = CallParameters::declared(self, function, 0, &params).aligned(&params, args);
        self.generics().learn_from_arguments(&mut inference, &aligned, &given);
        let substitution = self.generics().complete_arguments(&mut inference, &signature, owner, function, file, span)?;
        let arguments: Vec<GenericValue> = signature.parameters().iter().filter_map(|parameter| substitution.get(parameter.declaration).cloned()).collect();
        // the `impl`'s bounds hold in the one check of a call, as for the dot form (`W::same(w, x)` is `w.same(x)`, §3.7.8): every
        // argument, the `self` one included, meets its parameter before the bounds choose
        let no_impl = Substitution::new();
        let call = BoundedCall { signature: &signature, item: function, outer: &no_impl, receiver: None, params: &aligned, arguments: &given, substitution: &substitution, at: (file, span) };
        self.generics().call_bounds_hold(&call, &arguments)?;
        self.state.result.instantiations.insert(expr, Instantiation { item: owner, arguments });
        let params: Vec<CheckedType> = params.iter().map(|param| self.generics().substitute(&substitution, param)).collect();
        let ret = self.generics().substitute(&substitution, &ret);
        self.finish_call(expr, callee, function, params, ret, args)
    }

    /// `Range::contains(r, x)` and `Option::map(o, f)`: the method `function` of an `impl`, called by the path of the type it is written
    /// for, is the method call of its first argument, `r.contains(x)` (§3.7.8), when its body is the engine's or it has parameters of
    /// its own beside those of a generic `impl`: the receiver gives the `impl`'s, then the other arguments the method's. So is every
    /// method of `Range` and `Iterator`, whose type alone does not say which of its `impl`s apply to a value (H.6 rule 3). A first
    /// argument of another type, or of other arguments than the path writes on it, is `E0180`. `None` when `function` is no such
    /// method, or the call gives it no receiver.
    pub(super) fn method_as_the_dot(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, function: DeclarationId, args: &[BodyArgument]) -> Option<Option<CheckedType>> {
        let design = self.state.design;
        let is_generic_twice = design.declaration_data(function).generics_span.is_some() && self.generic_impl_of(function).is_some();
        let name = design.declaration_data(function).name.as_ref()?.text.as_str();
        let DeclarationKind::Impl(owner) = &design.declaration_data(design.declaration_data(function).parent?).kind else { return None };
        let own = self.lower_type_quietly(owner.self_value_type);
        let of_a_sequence = matches!(own, Some(CheckedType::Range { .. } | CheckedType::Iterator { .. }));
        if !self.takes_self(function) || !is_generic_twice && !of_a_sequence && self.engine_row(function).is_none() {
            return None;
        }
        let (first, rest) = args.split_first()?;
        let Some(inferred) = self.infer(first.value) else { return Some(None) };
        // an open float width in the receiver is chosen as the dot form chooses it (`method_of_open_float`, §1.4.2)
        let Ok(received) = self.method_of_open_float(expr, &inferred, name, rest) else { return Some(None) };
        let item = design.language_items().item(function);
        let found = self.method_of(expr, &received, name).filter(|(found, _)| *found == function || item.is_some() && design.language_items().item(*found) == item);
        if let Some((found, receiver)) = found
            && self.takes_written_arguments(callee, &receiver)
        {
            return Some(self.found_method_call(expr, (first.value, &receiver), found, rest));
        }
        if matches!(received, CheckedType::Range { iterable: false, .. }) && matches!(own, Some(CheckedType::Range { .. })) {
            return Some(self.method_not_found(expr, &received));
        }
        let (file, span) = (self.file_of_expression(first.value), design.expression_node(first.value).span);
        let written = !self.type_segment_arguments(callee).is_empty();
        let expected = if written { self.path_owner_type(callee) } else { own };
        if let Some(expected) = expected {
            self.mismatch(file, span, &expected, &received);
        }
        for argument in rest {
            self.infer_refused_argument(argument.value);
        }
        Some(None)
    }

    /// Whether the generic arguments the callee path `callee` writes on its type (`Range::<u8>::contains`) are those of `receiver`, an
    /// open literal's type meeting the one written. A path that writes none takes any.
    fn takes_written_arguments(&mut self, callee: BodyExpressionId, receiver: &CheckedType) -> bool {
        let own: Vec<GenericValue> = match receiver {
            CheckedType::Range { element, .. } | CheckedType::Iterator { element, .. } => vec![GenericValue::Type((**element).clone())],
            CheckedType::Struct(nominal) | CheckedType::Enum(nominal) => nominal.arguments.clone(),
            _ => Vec::new(),
        };
        self.type_segment_arguments(callee).into_iter().zip(own).all(|(written, own)| match (written, own) {
            (Some(GenericValue::Type(written)), GenericValue::Type(own)) => self.state.literals.takes(&own, &written),
            (Some(written), own) => written == own,
            (None, _) => true,
        })
    }

    /// What the type segment of the callee path writes (`Mine::<u8>::default()`, `W::<16>::mk(..)`): its generic arguments are the arguments of the
    /// type the `impl` `owner` is written for, so each one, a type or a const, gives its parameter. `Self::k(..)` in an `impl`
    /// names the type that `impl` is written for, with its own parameters (§3.7.9): `Self` in `impl<T> G<T>` is `G<T>`, so the
    /// item is the one of the instance the enclosing function runs for.
    pub(in crate::types) fn learn_from_type_segment(&mut self, inference: &mut Inference<'_>, callee: BodyExpressionId, owner: DeclarationId) {
        let design = self.state.design;
        let DeclarationKind::Impl(data) = &design.declaration_data(owner).kind else { return };
        let declared_arguments: Vec<GenericValue> = match self.lower_type_quietly(data.self_value_type) {
            Some(CheckedType::Struct(nominal) | CheckedType::Enum(nominal)) => nominal.arguments,
            _ => return,
        };
        for (declared, written) in declared_arguments.iter().zip(self.type_segment_arguments(callee)) {
            if let Some(written) = written {
                inference.unify_value(declared, &written);
            }
        }
    }

    /// The generic arguments the type segment of the callee path gives, each `None` when it has no type: those written on it
    /// (`W::<16>`), or for `Self` those of the type the enclosing `impl` is written for; none for any other segment.
    fn type_segment_arguments(&mut self, callee: BodyExpressionId) -> Vec<Option<GenericValue>> {
        let design = self.state.design;
        let BodyExpressionKind::Path(path) = &design.expression_node(callee).kind else { return Vec::new() };
        let segments = design.path_node(*path).segments.clone();
        let Some(owner) = segments.len().checked_sub(2).map(|index| &segments[index]) else { return Vec::new() };
        if let Some(GenericArgumentsNode::Angle { arguments, .. }) = owner.arguments.clone() {
            let file = self.file_of_expression(callee);
            return arguments.into_iter().map(|written| match (design.constant_argument(&written), written) {
                (Some(constant), _) => self.generics().const_term(constant, file).map(GenericValue::Const),
                (None, GenericArgumentNode::Type(written)) => self.lower_type_quietly(written).map(GenericValue::Type),
                (None, GenericArgumentNode::Const(_)) => None,
            }).collect();
        }
        if segments.len() != 2 || owner.name.text != PathWord::SELF_TYPE {
            return Vec::new();
        }
        let Some(enclosing) = self.enclosing_impl_or_trait(callee) else { return Vec::new() };
        let DeclarationKind::Impl(enclosing_data) = &design.declaration_data(enclosing).kind else { return Vec::new() };
        match self.lower_type_quietly(enclosing_data.self_value_type) {
            Some(CheckedType::Struct(nominal) | CheckedType::Enum(nominal)) => nominal.arguments.into_iter().map(Some).collect(),
            _ => Vec::new(),
        }
    }

    /// `u8::MAX`, `i16::MIN`, `f64::EPSILON`: a constant read through a primitive type, which the POM leaves for the checker (the
    /// type is no declaration to search). The lookup of §3.7.8 gives it, the inherent `impl`s first, then the traits the type
    /// implements; a type with no such constant is `E0161`. `None` when `expr` is no such path.
    pub(super) fn primitive_owned_constant(&mut self, expr: BodyExpressionId) -> Option<Option<CheckedType>> {
        let design = self.state.design;
        let BodyExpressionKind::Path(path) = &design.expression_node(expr).kind else { return None };
        let [_, member] = design.path_node(*path).segments.as_slice() else { return None };
        if !matches!(member.resolution, PomResolution::Deferred(_)) {
            return None;
        }
        let member = member.clone();
        let own = self.path_owner_type(expr)?;
        let name = AssociatedName::constant(&member.name.text);
        Some(match self.item_through_type(expr, &own, name, &[]) {
            AssociatedLookup::Inherent(item) => self.inherent_constant_read(expr, item, &own),
            AssociatedLookup::Read(read) => self.trait_constant_read(expr, read),
            AssociatedLookup::Refused => None,
            AssociatedLookup::AsNamed => {
                let (file, span) = (self.file_of_expression(expr), design.expression_node(expr).span);
                let message = format!("`{}` has no associated constant `{}` (§1.1.9)", own.name(design), member.name.text);
                self.coded(file, "E0161", span, message, "no such constant");
                None
            }
        })
    }

    /// The read `expr` of the constant `item` an inherent `impl` writes, through the type `own`: what `own` gives the `impl`'s
    /// parameters (`N = 8` of `UInt<N>` meeting `u8`) is recorded for the instance, and the constant's written type is read under it.
    pub(super) fn inherent_constant_read(&mut self, expr: BodyExpressionId, item: DeclarationId, own: &CheckedType) -> Option<CheckedType> {
        let design = self.state.design;
        let DeclarationKind::Const(constant) = &design.declaration_data(item).kind else { return None };
        let value_type = constant.value_type;
        let entry = design.declaration_data(item).parent?;
        let DeclarationKind::Impl(data) = &design.declaration_data(entry).kind else { return None };
        let declared = self.lower_type_quietly(data.self_value_type)?;
        self.require_visible_at(expr, item);
        self.reach(item);
        let signature = self.generics().generic_signature(entry);
        let mut inference = Inference::new(&signature);
        inference.unify(&declared, own);
        let bindings: Substitution = inference.found().clone();
        let ty = self.lower_type(value_type).map(|ty| bindings.apply(&ty));
        self.state.result.inherent_constants.insert(expr, InherentConstant { item, bindings });
        ty
    }

    /// The read `expr` of a trait's constant through a primitive type, dispatched by the instance as any trait item through a
    /// type is: its written type with `Self` the type and the trait's parameters the `impl`'s arguments.
    fn trait_constant_read(&mut self, expr: BodyExpressionId, read: crate::types::AssociatedRead) -> Option<CheckedType> {
        let design = self.state.design;
        let trait_declaration = design.declaration_data(read.item).parent.filter(|parent| matches!(design.declaration_data(*parent).kind, DeclarationKind::Trait(_)))?;
        let DeclarationKind::Const(constant) = &design.declaration_data(read.item).kind else { return None };
        let value_type = constant.value_type;
        let values = match read.implementation {
            Some(entry) => BoundCheck::new(self).impl_header(entry, trait_declaration, &read.receiver).map_or_else(Vec::new, |(_, header)| header),
            None => read.arguments.values.clone(),
        };
        let mut substitution = Substitution::of(&GenericSignature::of(design, trait_declaration), &values);
        substitution.bind(trait_declaration, GenericValue::Type(read.receiver.clone()));
        self.require_visible_at(expr, read.item);
        self.record_read(expr, read);
        self.lower_type(value_type).map(|ty| substitution.apply(&ty))
    }
}
