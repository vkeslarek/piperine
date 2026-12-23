//! A hand-written `impl Repr for T` (part I §2 rules 2 and 4), carried end to end: the type's IR entry
//! names its `WIDTH` and two IR functions, `T.encode` (the type to `[bool; WIDTH]`) and `T.decode`
//! (`[bool; WIDTH]` to `Option` of the type), so a carrier of it commits the levels `encode` gives and reads
//! its value back by `decode`.
//!
//! The author's `decode` is the IR's `decode`; `present` names the variant of its `Option` result that holds the value.


use super::ValueLowering;
use piperine_ir::{FunctionId, IrTypeId};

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
        Some(HandWrittenRepr { value_type: ty, width, encode, decode, present: self.present_variant()? })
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
        Some(HandWrittenRepr { value_type: ty, width, encode, decode, present: self.present_variant()? })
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
        let Some(CheckedType::Carrier { value, .. }) = self.state.constants.typed_carrier(decl) else { return None };
        let entry = self.state.impls.hand_written_repr(&value)?;
        let arguments = self.hand_written_arguments(entry.declaration, &value)?;
        Some((self.state.impls.library_item(entry.declaration, crate::pom::LanguageItem::ReprEncode)?, arguments))
    }

    /// The initial value of a carrier of a hand-written layout: the levels word `encode` gives for the folded
    /// `expr`, run for the arguments of its `impl`. `None` after a diagnostic.
    pub(in crate::elaboration) fn encoded_initial_value(&mut self, expr: crate::pom::BodyExpressionId, encode: DeclarationId, arguments: &[ConcreteValue], frame: usize) -> Option<piperine_ir::TypeConstant> {
        let bindings = self.frame_bindings(frame);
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
    pub(in crate::elaboration) fn encoded_default(&mut self, encode: DeclarationId, arguments: &[ConcreteValue], default: piperine_ir::TypeConstant) -> Option<piperine_ir::TypeConstant> {
        let DeclarationKind::Fn(data) = &self.state.design.declaration_data(encode).kind else { return None };
        let body = data.body.clone()?;
        let Some(crate::pom::BodyStatementKind::Expression { expression: at, .. }) = body.statements.last().map(|stmt| self.state.design.statement_node(*stmt).kind.clone()) else { return None };
        let tree = self.imported_tree(default);
        let outer = self.elaboration.state.constants.set_substitution(self.instance_substitution(encode, arguments));
        let word = self.state.constants.encoded_tree_word(at, encode, &tree);
        self.state.constants.set_substitution(outer);
        match word {
            Ok(word) => Some(word),
            Err(fault) => {
                self.const_fault(&fault, "the levels of a `Default` value");
                None
            }
        }
    }

    /// Writes each layout on its type; the functions are in the IR by now.
    pub(in crate::elaboration) fn set_hand_written_reprs(&mut self, layouts: Vec<HandWrittenRepr>) {
        if !self.state.diagnostics.is_empty() {
            return;
        }
        for layout in layouts {
            self.state.builder.set_repr(layout.value_type, piperine_ir::ReprForm::HandWritten { width: layout.width, encode: layout.encode, decode: layout.decode, present: layout.present });
        }
    }
}
