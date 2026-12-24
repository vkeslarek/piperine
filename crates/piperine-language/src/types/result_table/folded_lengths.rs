//! The `Types` methods of `types::folded_lengths`.

use std::rc::Rc;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyWalk, CallClass, DeclarationId, DeclarationKind, Design, GenericParamData, PomResolution};
use crate::types::{CheckedType, Types};

impl Types<'_> {
    /// The value of the const expression `expr`: the one known under what `given` says its parameters are, else what `evaluate` gives,
    /// which is known from here on. An expression with no value is asked again: the fault is the caller's to say.
    pub(crate) fn folded_once(&self, expr: BodyExpressionId, given: impl Fn(DeclarationId) -> Option<i128>, evaluate: impl FnOnce() -> Option<u128>) -> Option<u128> {
        let numbers = if self.folded_lengths.settled { self.parameters_read(expr).and_then(|reads| reads.iter().map(|read| given(*read)).collect::<Option<Vec<i128>>>()) } else { None };
        let Some(numbers) = numbers else { return evaluate() };
        let key = (expr, numbers);
        if let Some(known) = self.folded_lengths.values.borrow().get(&key) {
            return Some(*known);
        }
        let value = evaluate()?;
        self.folded_lengths.values.borrow_mut().insert(key, value);
        Some(value)
    }

    /// The const parameters and params `expr` reads, when they are all its value depends on.
    pub(in crate::types) fn parameters_read(&self, expr: BodyExpressionId) -> Option<Rc<[DeclarationId]>> {
        if let Some(known) = self.folded_lengths.reads.borrow().get(&expr) {
            return known.clone();
        }
        let mut inside = Vec::new();
        BodyWalk::new(self.design).descendants_depth_first(expr, &mut inside);
        let mut reads = Vec::new();
        let plain = inside.into_iter().all(|inner| self.is_plain_read(inner, &mut reads));
        let reads: Option<Rc<[DeclarationId]>> = plain.then(|| reads.into());
        self.folded_lengths.reads.borrow_mut().insert(expr, reads.clone());
        reads
    }

    /// Whether the value of `expr`, its operands aside, is the same in every instance but for the parameter it names, which is added
    /// to `reads`.
    pub(in crate::types) fn is_plain_read(&self, expr: BodyExpressionId, reads: &mut Vec<DeclarationId>) -> bool {
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Path(path) => {
                let resolution = self.design.path_node(*path).segments.last().map(|segment| segment.resolution);
                let Some(PomResolution::Declaration(read)) = resolution else { return false };
                if self.is_parameter(read) && self.has_plain_type(expr) {
                    reads.push(read);
                    return true;
                }
                Self::is_plain_item(self.design, read)
            }
            BodyExpressionKind::Call { params: None, class: CallClass::Function, .. } => self.has_plain_type(expr),
            BodyExpressionKind::Literal(_) | BodyExpressionKind::Parenthesized(_) | BodyExpressionKind::Unary { .. } | BodyExpressionKind::Binary { .. } | BodyExpressionKind::Cast { .. } => self.has_plain_type(expr),
            _ => false,
        }
    }

    /// Whether `declaration` is a const parameter or a param.
    pub(in crate::types) fn is_parameter(&self, declaration: DeclarationId) -> bool {
        matches!(self.design.declaration_data(declaration).kind, DeclarationKind::GenericParam(GenericParamData::Const { .. }) | DeclarationKind::Param(_))
    }

    /// Whether `declaration` is a constant or a function that no instance changes: one of a namespace, with no parameters of its own.
    pub(in crate::types) fn is_plain_item(design: &Design, declaration: DeclarationId) -> bool {
        let data = design.declaration_data(declaration);
        let of_a_namespace = data.parent.is_none_or(|parent| matches!(design.declaration_data(parent).kind, DeclarationKind::Namespace(_)));
        let generic = data.children.iter().any(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::GenericParam(_)));
        of_a_namespace && !generic && matches!(data.kind, DeclarationKind::Const(_) | DeclarationKind::Fn(_))
    }

    /// Whether the type of `expr` is a number type or `bool`, written out.
    pub(in crate::types) fn has_plain_type(&self, expr: BodyExpressionId) -> bool {
        matches!(self.value_type(expr), Some(CheckedType::Bool | CheckedType::Integer(_) | CheckedType::UnsignedInteger(_) | CheckedType::F64))
    }
}
