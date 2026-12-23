//! Functions: each `fn` a body calls is one IR function (`variants.rs`), lowered when a call first reaches it. Its parameters are its first locals,
//! then every `let` and closure parameter of its body in declaration order.

use super::FunctionLowering;
use piperine_ir::{BuildFunctionSpec, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use super::instances::{ConcreteValue, FunctionInstance};
use crate::refusal::forms::ValueForm;
use crate::pom::{DeclarationId, DeclarationKind, FileId, BodyTypeId};
use crate::types::CheckedType;

impl FunctionLowering<'_, '_, '_> {
    /// The IR function of `function` for the instance `arguments`: the result is the type of the body. `None` after a
    /// diagnostic.
    pub(super) fn lower_function(&mut self, function: DeclarationId, arguments: &[ConcreteValue]) -> Option<BuildFunctionSpec> {
        let data = self.state.design.declaration_data(function).clone();
        let DeclarationKind::Fn(f) = &data.kind else { return None };
        let written = self.impl_qualified_name(function);
        // an instance of a generic function is named from the function and its arguments (D8)
        let name = if arguments.is_empty() { written } else { FunctionInstance { item: function, arguments: arguments.to_vec() }.name(self) };
        self.register_function_types(function);
        let mut scope = ElaboratorScope::new(data.file);
        scope.values.position = crate::types::PositionRow::numbered(24);
        // `freq()` in a function is the caller's `freq_`: the sweep's in an analog caller, 0 in a reaction.
        scope.analog.in_analog_code = true;
        let mut params = Vec::new();
        let mut ok = true;
        let design = self.state.design;
        let declared = data.children.iter().copied().filter(|c| matches!(design.declaration_data(*c).kind, DeclarationKind::FnParam(_)));
        for param in declared {
            match self.values().bind_local(&mut scope, param) {
                Some(index) => {
                    params.push(scope.values.locals[index as usize].clone());
                }
                None => ok = false,
            }
        }
        // The declared result is checked for a type the IR has; the variant's result is its body's.
        let declared_ret = match f.return_type {
            Some(ty) => self.lower_type(data.file, ty).is_some(),
            None => true,
        };
        let Some(body) = &f.body else {
            self.refuse(data.file, data.span, ValueForm::LoweredFunctionWithoutBody);
            return None;
        };
        // a function that holds function values as numbers keeps what they captured at its top (`value/numbered_functions.rs`)
        let lowered = if self.state.values.numbered_types.is_empty() {
            self.values().lower_function_body(&mut scope, function, data.file, body)?
        } else {
            self.values().lower_from_root(&mut scope, |values, scope| values.lower_function_body(scope, function, data.file, body))?
        };
        if !(ok && declared_ret) {
            return None;
        }
        let ret = self.type_of(lowered);
        Some(BuildFunctionSpec { name, origin: self.state.locator.declaration(function), params, return_type: ret, locals: scope.values.locals, body: lowered })
    }

    /// The arena entry of every instance of a generic type the body and the signature of `function` hold, under the
    /// substitution of the instance being lowered (the types of a body that is not generic were registered with the arena; a generic body names its instances only here).
    pub(in crate::elaboration) fn register_function_types(&mut self, function: DeclarationId) {
        let mut types: Vec<CheckedType> = (0..self.state.design.expression_count() as u32).map(crate::pom::BodyExpressionId).filter(|expr| self.state.design.expression_node(*expr).owner == function).filter_map(|expr| self.typed(expr)).collect();
        types.extend(self.state.design.declaration_data(function).children.iter().filter_map(|child| self.typed_local(*child)));
        if let DeclarationKind::Fn(signature) = &self.state.design.declaration_data(function).kind {
            types.extend(signature.return_type.and_then(|ret| self.typed_written(ret)));
        }
        types.iter().for_each(|ty| self.values().register_instances(ty));
    }

    /// The IR type a type written in a signature names: the checker's type of it, as an IR type.
    pub(super) fn lower_type(&mut self, file: FileId, ty: BodyTypeId) -> Option<ValueType> {
        // a function that returns a `str` returns the index of the text it chose
        let lowered = self.typed_written(ty).and_then(|t| self.computed_value_type(&t));
        if lowered.is_none() {
            let span = self.state.design.type_node(ty).span;
            match self.typed_written(ty) {
                Some(crate::types::CheckedType::Enum(_)) => self.refuse(file, span, ValueForm::EnumOfOneVariantWhoseTagHas),
                _ => self.refuse(file, span, ValueForm::TypeThatHasNoValueInIr),
            }
        }
        lowered
    }
}
