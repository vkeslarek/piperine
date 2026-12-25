//! A folded composite as an IR constant (part I §1.5.25): the value `ConstEval` holds as a
//! tree (`ConstTree`) becomes a `Constant::Aggregate` of the builder's arena, its parts typed by the
//! IR type the checker gave the expression.
//!
//! A unit variant of an enum with no field is held as its tag, so where the
//! type is that enum it becomes the variant of the arena entry, as `types.rs` makes one.

use piperine_ir::{AggregateData, TypeConstant, Expression, ExpressionId as LoweredExpr, IrOrigin, IrReal, ValueType};

use super::ValueLowering;
use crate::elaboration::constants::{Bindings, CompositeKind, ConstFault, ConstTree};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, DeclarationId};
use crate::evaluation::Evaluator;

impl ValueLowering<'_, '_, '_> {
    /// The constant a composite-typed const expression `expr` folds to over `bindings`, added to
    /// the IR's composite constants. A length its type holds reads the params of `bindings`, as its value does.
    /// Where one of them has no value, the fault is the one of the value: a default over params is folded again where they have theirs.
    pub(in crate::elaboration) fn composite_constant(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let params = self.state.constants.frame_params().overlaid(bindings);
        let outer = self.state.constants.set_frame_params(params);
        // an instance of a generic type over a param (`Option<[f64; n]>`) is entered in the IR's types where its first value is read
        let held = self.folded_type(expr).and_then(|t| {
            self.register_instances(&t);
            self.value_type(&t)
        });
        self.state.constants.set_frame_params(outer);
        let Some(ty) = held else {
            // a length over a param nothing binds yet leaves the type open: the value reads the same param and names it
            self.state.constants.tree(expr, bindings)?;
            // one that reads no param (`None` of `Option<UInt<{ n }>>`) leaves its type to name it
            if let Some(param) = self.unbound_param_of_the_type(expr, bindings) {
                return Err(ConstFault::UnboundParam { expression: expr, param });
            }
            return Err(ConstFault::mistyped(expr, "a composite value whose type has no form a run holds"));
        };
        self.composite_constant_as(expr, bindings, &ty)
    }

    /// The composite constant `expr` folds to under `bindings`, held as `ty`: the type the caller knows it at when the expression
    /// has none of its own (the body of a generic `impl`, read for one instance of it).
    pub(in crate::elaboration) fn composite_constant_as(&mut self, expr: BodyExpressionId, bindings: &Bindings, ty: &ValueType) -> Result<TypeConstant, ConstFault> {
        let tree = self.state.constants.tree(expr, bindings)?;
        self.import_tree(expr, &tree, ty)
    }

    /// A read of the composite `const` `decl` in value code: its tree written out as the expression
    /// that builds the value (a tuple, an array, a struct or a variant of constants). `None` after
    /// a diagnostic.
    pub(in crate::elaboration) fn lower_composite_constant(&mut self, scope: &ElaboratorScope, decl: crate::pom::DeclarationId, expr: BodyExpressionId, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let tree = match Evaluator::over(&mut self.elaboration.state.constants).constant(decl) {
            Ok(known) => known.tree().clone(),
            Err(fault) => {
                self.const_fault(&fault, "a `const`");
                return None;
            }
        };
        let lowered = self.tree_expression(&tree, &ty, &origin);
        if lowered.is_none() {
            let span = self.state.design.expression_node(expr).span;
            self.elaboration.report(scope.values.file, crate::msl::Diagnostic::new("E0180", "a `const` composite of a type with no constant form (§1.5)".to_string(), span, "a value of the wrong type"));
        }
        lowered
    }

    /// `tree` as the expression of type `ty` that builds it. `None` for a type with no
    /// constant form.
    pub(in crate::elaboration) fn tree_expression(&mut self, tree: &ConstTree, ty: &ValueType, origin: &IrOrigin) -> Option<LoweredExpr> {
        match (tree, ty) {
            (ConstTree::Scalar(TypeConstant::Integer(position)), ValueType::Enum(id)) => Some(self.emit(Expression::VariantOf { value_type: *id, variant: *position as u32, fields: Vec::new() }, ty.clone(), origin.clone())),
            (ConstTree::Scalar(TypeConstant::Real(value)), _) => Some(self.emit(Expression::Real(IrReal::new(value.get())), ValueType::F64, origin.clone())),
            (ConstTree::Scalar(TypeConstant::Bool(value)), _) => Some(self.emit(Expression::Bool(*value), ValueType::Bool, origin.clone())),
            (ConstTree::Scalar(TypeConstant::Integer(value)), _) => Some(self.emit(Expression::Integer(*value), ty.clone(), origin.clone())),
            (ConstTree::Scalar(TypeConstant::FloatBits(bits)), _) => Some(self.emit(Expression::FloatBits(*bits), ty.clone(), origin.clone())),
            (ConstTree::Scalar(TypeConstant::Wide(id)), _) => Some(self.emit(Expression::Wide(*id), ty.clone(), origin.clone())),
            (ConstTree::Scalar(TypeConstant::Aggregate(_)), _) => None,
            (ConstTree::Composite { kind: CompositeKind::Range { .. }, .. }, _) => self.tree_expression(&Self::range_tree(tree)?, ty, origin),
            (ConstTree::Composite { kind: CompositeKind::Text(held), .. }, _) => {
                let index = self.text_index(*held);
                Some(self.emit(Expression::Integer(index), ValueType::Text, origin.clone()))
            }
            // an iterator folds to its elements
            (ConstTree::Composite { kind: CompositeKind::Array, parts }, ValueType::Tuple(_)) => self.constant_iterator(parts, ty, origin),
            (ConstTree::Composite { kind, parts }, _) => {
                let wanted = match (kind, ty) {
                    (CompositeKind::Tuple, ValueType::Tuple(types)) => types.clone(),
                    // `()` folds to the tuple of nothing
                    (CompositeKind::Tuple, ValueType::Unit) => Vec::new(),
                    (CompositeKind::Array, ValueType::Array(element, count)) => vec![(**element).clone(); *count as usize],
                    (CompositeKind::Struct, ValueType::Struct(id)) => self.state.values.type_arena.field_types(*id).to_vec(),
                    (CompositeKind::Variant(position), ValueType::Enum(id)) => self.state.values.type_arena.variant_field_types(*id, *position).to_vec(),
                    _ => return None,
                };
                let mut lowered = Vec::with_capacity(parts.len());
                for (part, part_ty) in parts.iter().zip(&wanted) {
                    lowered.push(self.tree_expression(part, part_ty, origin)?);
                }
                let built = match (kind, ty) {
                    (CompositeKind::Tuple, ValueType::Unit) => Expression::Unit,
                    (CompositeKind::Tuple, _) => Expression::Tuple(lowered),
                    (CompositeKind::Array, _) => Expression::Array(lowered),
                    (CompositeKind::Struct, ValueType::Struct(id)) => Expression::StructOf { value_type: *id, fields: lowered },
                    (CompositeKind::Variant(position), ValueType::Enum(id)) => Expression::VariantOf { value_type: *id, variant: *position, fields: lowered },
                    _ => return None,
                };
                Some(self.emit(built, ty.clone(), origin.clone()))
            }
        }
    }

    /// The folded range `tree` as the tuple its value is (`sequence_values.rs`): a bound it does not have is written as the one it
    /// has, under a flag that says it is not there. `None` for a range with no bound, which has no value to write, and for any
    /// other tree.
    fn range_tree(tree: &ConstTree) -> Option<ConstTree> {
        let ConstTree::Composite { kind: CompositeKind::Range { low, high, inclusive }, parts } = tree else { return None };
        let bounds = [parts.first()?.clone(), parts.last()?.clone()];
        let flags = [*low, *high, *inclusive].map(|flag| ConstTree::Scalar(TypeConstant::Bool(flag)));
        Some(ConstTree::Composite { kind: CompositeKind::Tuple, parts: bounds.into_iter().chain(flags).collect() })
    }

    /// The index in the design's table of the text `held`, an entry of the evaluator's: what a value that holds a `str` holds in
    /// its place (§22.9.1 rule 3).
    fn text_index(&mut self, held: u32) -> i128 {
        let text = self.state.constants.held_text_at(held);
        let index = i128::from(self.state.builder.text(&text));
        self.state.constants.remember_text(index, &text);
        index
    }

    /// The param the type of `expr` is written over that neither the frame being lowered nor `bindings` gives a value.
    fn unbound_param_of_the_type(&self, expr: BodyExpressionId, bindings: &Bindings) -> Option<DeclarationId> {
        let params = self.state.constants.frame_params().overlaid(bindings);
        let written = self.state.types.value_type(expr)?;
        written.module_params(self.state.design).into_iter().find(|param| params.get(*param).is_none())
    }

    /// The constant of `expr`, a value of type `T` bound to a param of type `Option<T>`: `Some` of it (§3.2.3).
    pub(in crate::elaboration) fn implicit_some_constant(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let payload = self.state.constants.tree(expr, bindings)?;
        let option = self.typed(expr).and_then(|held| crate::types::CheckedType::optional(self.state.design, held));
        let Some(option) = option.and_then(|option| {
            self.register_instances(&option);
            self.value_type(&option)
        }) else {
            return Err(ConstFault::mistyped(expr, "an implicit `Some` of a value with no value type"));
        };
        self.import_tree(expr, &ConstTree::optional(self.state.design, Some(payload)), &option)
    }

    /// `tree` as a constant of type `ty`; a tree that does not have the type is a fault at `expr`.
    pub(in crate::elaboration) fn import_tree(&mut self, expr: BodyExpressionId, tree: &ConstTree, ty: &ValueType) -> Result<TypeConstant, ConstFault> {
        self.typed_tree(tree, ty).map_err(|why| ConstFault::mistyped(expr, why))
    }

    /// `tree` as a constant of type `ty`, or what in it does not have the type.
    pub(in crate::elaboration) fn typed_tree(&mut self, tree: &ConstTree, ty: &ValueType) -> Result<TypeConstant, &'static str> {
        match (tree, ty) {
            // a unit variant of an enum with no field: its tag is the position of the variant
            (ConstTree::Scalar(TypeConstant::Integer(position)), ValueType::Enum(_)) => Ok(TypeConstant::Aggregate(self.state.builder.aggregate(AggregateData { value_type: ty.clone(), variant: Some(*position as u32), parts: Vec::new() }))),
            (ConstTree::Scalar(value), _) => Ok(*value),
            (ConstTree::Composite { kind: CompositeKind::Range { .. }, .. }, _) if let Some(range) = Self::range_tree(tree) => self.typed_tree(&range, ty),
            (ConstTree::Composite { kind: CompositeKind::Text(held), .. }, _) => Ok(TypeConstant::Integer(self.text_index(*held))),
            (ConstTree::Composite { kind, parts }, _) => {
                let (variant, wanted) = match (kind, ty) {
                    (CompositeKind::Tuple, ValueType::Tuple(types)) => (None, types.clone()),
                    (CompositeKind::Tuple, ValueType::Unit) => (None, Vec::new()),
                    (CompositeKind::Array, ValueType::Array(element, count)) => (None, vec![(**element).clone(); *count as usize]),
                    (CompositeKind::Struct, ValueType::Struct(id)) => (None, self.state.values.type_arena.field_types(*id).to_vec()),
                    (CompositeKind::Variant(position), ValueType::Enum(id)) => (Some(*position), self.state.values.type_arena.variant_field_types(*id, *position).to_vec()),
                    _ => return Err("a composite value that does not have the type its position needs"),
                };
                if wanted.len() != parts.len() {
                    return Err("a composite value with a different number of parts than its type");
                }
                let mut constants = Vec::with_capacity(parts.len());
                for (part, part_ty) in parts.iter().zip(&wanted) {
                    constants.push(self.typed_tree(part, part_ty)?);
                }
                Ok(TypeConstant::Aggregate(self.state.builder.aggregate(AggregateData { value_type: ty.clone(), variant, parts: constants })))
            }
        }
    }
}
