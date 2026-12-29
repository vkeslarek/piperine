//! A hand-written `impl Repr for T` (part I §2 rules 2 and 4), carried end to end: the type's IR entry
//! names its `WIDTH` and two IR functions, `T.encode` (the type to `[bool; WIDTH]`) and `T.decode`
//! (`[bool; WIDTH]` to `Option` of the type), so a carrier of it commits the levels `encode` gives and reads
//! its value back by `decode`.
//!
//! A constant a pin starts from (a param's value, an initial value, or a part of one) that is of such a type is the levels
//! `encode` gives too, never the fields of the type: [`ValueLowering::encode_pin_constants`] writes them once every body is lowered.
//!
//! The author's `decode` is the IR's `decode`; `present` names the variant of its `Option` result that holds the value.


use super::ValueLowering;
use piperine_ir::{AggregateData, AggregateId, FunctionId, IrTypeId, TypeConstant, ValueType};

use std::collections::{BTreeMap, BTreeSet};

use crate::pom::{DeclarationId, DeclarationKind};
use crate::elaboration::functions::instances::ConcreteValue;
use crate::types::{ImplTarget, Nominal, CheckedType};

/// A hand-written layout whose functions exist, set on its type once they are in the IR.
pub(in crate::elaboration) struct HandWrittenRepr {
    /// The arena entry of the type.
    value_type: IrTypeId,
    /// The number of levels.
    width: u32,
    /// `T.encode`.
    encode: FunctionId,
    /// `T.decode`, the whole `Option` result.
    decode: FunctionId,
    /// The variant of the result of `decode` that holds the value: the tag of `Some`.
    present: u32,
    /// The declaration of `encode`, which a constant of the type is run through.
    encode_item: DeclarationId,
    /// What the parameters of the `impl` take for the type; empty for an `impl` with none.
    arguments: Vec<ConcreteValue>,
}

impl ValueLowering<'_, '_, '_> {
    /// The hand-written layout of every struct and enum the run reached that has an `impl Repr`, its functions
    /// lowered; call before the functions are added to the IR. A type that is not reached has no entry and no
    /// layout. After a diagnostic, none.
    pub(in crate::elaboration) fn lower_hand_written_reprs(&mut self) -> Vec<HandWrittenRepr> {
        let impls: Vec<(DeclarationId, DeclarationId)> = self
            .state.impls
            .impls()
            .iter()
            .filter(|entry| entry.language_trait == Some(crate::pom::LanguageItem::Repr) && !entry.derived)
            .filter_map(|entry| match entry.target {
                ImplTarget::Declared(decl) => Some((entry.declaration, decl)),
                _ => None,
            })
            .collect();
        let mut layouts = Vec::new();
        for (owner, decl) in impls {
            if self.state.values.type_arena.id_of(decl).is_none() {
                // a generic type has no entry of its own: each instance the run reached gets the layout of the `impl` for its
                // arguments, `Pair<f64>.encode` and `Pair<f64>.decode` (GN-32 AC 1)
                for (nominal, ty) in self.state.values.type_arena.instances_of(decl) {
                    if let Some(layout) = self.lower_hand_written_instance(owner, &nominal, ty) {
                        layouts.push(layout);
                    }
                }
                continue;
            }
            if let Some(layout) = self.lower_hand_written_repr(owner, decl) {
                layouts.push(layout);
            }
        }
        layouts
    }

    /// The layout the `impl Repr` `owner` gives the type `decl`.
    fn lower_hand_written_repr(&mut self, owner: DeclarationId, decl: DeclarationId) -> Option<HandWrittenRepr> {
        let ty = self.state.values.type_arena.id_of(decl)?;
        let width = self.hand_written_width(owner, &[])?;
        let encode_item = self.state.impls.library_item(owner, crate::pom::LanguageItem::ReprEncode)?;
        let decode_item = self.state.impls.library_item(owner, crate::pom::LanguageItem::ReprDecode)?;
        let (encode, _) = self.functions().request(encode_item)?;
        let (decode, _) = self.functions().request(decode_item)?;
        Some(HandWrittenRepr { value_type: ty, width, encode, decode, present: self.present_variant()?, encode_item, arguments: Vec::new() })
    }

    /// The layout the generic `impl Repr` `owner` gives the instance `nominal` of its type, registered as the arena
    /// entry `ty`: `encode` and `decode` lowered once for the instance's arguments (§3.8.10).
    fn lower_hand_written_instance(&mut self, owner: DeclarationId, nominal: &Nominal, ty: IrTypeId) -> Option<HandWrittenRepr> {
        let instance = Self::declared_type(self.state.design.declaration_data(nominal.declaration).kind.clone(), nominal.declaration);
        let instance = match instance {
            CheckedType::Enum(_) => CheckedType::Enum(nominal.clone()),
            _ => CheckedType::Struct(nominal.clone()),
        };
        let arguments = self.hand_written_arguments(owner, &instance)?;
        let width = self.hand_written_width(owner, &arguments)?;
        let encode_item = self.state.impls.library_item(owner, crate::pom::LanguageItem::ReprEncode)?;
        let decode_item = self.state.impls.library_item(owner, crate::pom::LanguageItem::ReprDecode)?;
        let (encode, _) = self.functions().request_instance(encode_item, arguments.clone())?;
        let (decode, _) = self.functions().request_instance(decode_item, arguments.clone())?;
        Some(HandWrittenRepr { value_type: ty, width, encode, decode, present: self.present_variant()?, encode_item, arguments })
    }

    /// The checker's type of the struct or enum `decl`, not generic.
    fn declared_type(kind: DeclarationKind, decl: DeclarationId) -> CheckedType {
        match kind {
            DeclarationKind::Enum(_) => CheckedType::enumeration(decl),
            _ => CheckedType::structure(decl),
        }
    }

    /// The `encode` of the hand-written `Repr` of what the carrier `decl` holds, with the arguments its `impl` takes for
    /// that type; `None` for a derived layout.
    pub(in crate::elaboration) fn hand_written_encode(&self, decl: DeclarationId) -> Option<(DeclarationId, Vec<ConcreteValue>)> {
        let Some(CheckedType::Carrier { value, .. }) = self.state.constants.typed_carrier(decl).map(|ty| ty.innermost().clone()) else { return None };
        let entry = self.state.impls.hand_written_repr(&value)?;
        let arguments = self.hand_written_arguments(entry.declaration, &value)?;
        Some((self.state.impls.library_item(entry.declaration, crate::pom::LanguageItem::ReprEncode)?, arguments))
    }

    /// The initial value of a carrier of a hand-written layout: the levels word `encode` gives for the folded
    /// `expr`, run for the arguments of its `impl`. `None` after a diagnostic.
    pub(in crate::elaboration) fn encoded_initial_value(&mut self, expr: crate::pom::BodyExpressionId, encode: DeclarationId, arguments: &[ConcreteValue], frame: usize) -> Option<piperine_ir::TypeConstant> {
        let bindings = self.frame_bindings(frame).for_initial_values();
        let outer = self.elaboration.state.constants.set_substitution(self.instance_substitution(encode, arguments));
        let word = self.state.constants.encoded_word(expr, encode, &bindings);
        self.state.constants.set_substitution(outer);
        match word {
            Ok(word) => Some(word),
            Err(fault) => {
                self.const_fault(&fault, "a carrier's initial value");
                None
            }
        }
    }

    /// The levels word a carrier of a hand-written layout starts at when it writes no initial value: the levels `encode` gives
    /// for the `default` value of its type (§3.3.4), run for the arguments of its `impl`. `None` after a diagnostic.
    pub(in crate::elaboration) fn encoded_default(&mut self, encode: DeclarationId, arguments: &[ConcreteValue], default: TypeConstant) -> Option<TypeConstant> {
        self.encoded_constant(encode, arguments, default, "the levels of a `Default` value")
    }

    /// The levels word `encode`, run for the arguments of its `impl`, gives for the constant `value` of the IR; `what` names the
    /// constant in a fault. `None` after a diagnostic.
    fn encoded_constant(&mut self, encode: DeclarationId, arguments: &[ConcreteValue], value: TypeConstant, what: &str) -> Option<TypeConstant> {
        let DeclarationKind::Fn(data) = &self.state.design.declaration_data(encode).kind else { return None };
        let body = data.body.clone()?;
        let Some(crate::pom::BodyStatementKind::Expression { expression: at, .. }) = body.statements.last().map(|stmt| self.state.design.statement_node(*stmt).kind.clone()) else {
            let written = self.state.design.declaration_data(encode);
            let (file, span) = (written.file, written.span);
            self.broken_invariant(file, span, "an `encode` whose body ends in no expression gives no levels for a constant");
            return None;
        };
        let tree = self.imported_tree(value);
        let outer = self.elaboration.state.constants.set_substitution(self.instance_substitution(encode, arguments));
        let word = self.state.constants.encoded_tree_word(at, encode, &tree);
        self.state.constants.set_substitution(outer);
        match word {
            Ok(word) => Some(word),
            Err(fault) => {
                self.const_fault(&fault, what);
                None
            }
        }
    }

    /// Writes each layout on its type; the functions are in the IR by now.
    pub(in crate::elaboration) fn set_hand_written_reprs(&mut self, layouts: Vec<HandWrittenRepr>) {
        if !self.state.diagnostics.is_empty() {
            return;
        }
        for layout in &layouts {
            self.state.builder.set_repr(layout.value_type, piperine_ir::ReprForm::HandWritten { width: layout.width, encode: layout.encode, decode: layout.decode, present: layout.present });
        }
        self.encode_pin_constants(&layouts);
    }

    /// Writes every constant a pin starts from as the pin holds it: a value of a type of `layouts`, whole or a part of a
    /// composite, becomes the levels word its `encode` gives (§2 rule 4). The bodies are lowered by now, so whatever reads a
    /// constant as a value has read it.
    fn encode_pin_constants(&mut self, layouts: &[HandWrittenRepr]) {
        if layouts.is_empty() {
            return;
        }
        let named = |value: &TypeConstant| match value {
            TypeConstant::Aggregate(id) => Some(*id),
            _ => None,
        };
        let held: BTreeSet<AggregateId> = self.state.builder.pin_constants().into_iter().filter_map(|value| named(value)).collect();
        let mut encoded: BTreeMap<AggregateId, TypeConstant> = BTreeMap::new();
        for id in held {
            // the first fault is said once: the constants after it hold what was written
            let Some(value) = self.pin_constant(layouts, id) else { return };
            encoded.insert(id, value);
        }
        for value in self.state.builder.pin_constants() {
            if let Some(levels) = named(value).and_then(|id| encoded.get(&id)) {
                *value = *levels;
            }
        }
    }

    /// The composite constant `id` as a pin holds it: the levels word of a type of `layouts`, else the constant with each of its
    /// parts so. `None` after a diagnostic.
    fn pin_constant(&mut self, layouts: &[HandWrittenRepr], id: AggregateId) -> Option<TypeConstant> {
        let data = self.state.builder.aggregate_at(id).clone();
        if let ValueType::Struct(value_type) | ValueType::Enum(value_type) = data.value_type
            && let Some(layout) = layouts.iter().find(|layout| layout.value_type == value_type)
        {
            return self.encoded_constant(layout.encode_item, &layout.arguments, TypeConstant::Aggregate(id), "the levels of a constant");
        }
        let mut parts = Vec::with_capacity(data.parts.len());
        for part in &data.parts {
            parts.push(match part {
                TypeConstant::Aggregate(part) => self.pin_constant(layouts, *part)?,
                other => *other,
            });
        }
        if parts == data.parts {
            return Some(TypeConstant::Aggregate(id));
        }
        Some(TypeConstant::Aggregate(self.state.builder.aggregate(AggregateData { parts, ..data })))
    }
}
