//! Lowering of value code (§1.5, §3): [`ValueLowering`] and the state it keeps.

mod aggregate;
mod argument_order;
mod callable_params;
mod closures;
pub(super) mod compound;
mod control;
mod derived_equality;
mod exits;
pub(super) mod expressions;
pub(super) mod files;
mod filtered_sequences;
pub(super) mod link;
mod imported;
mod intrinsics;
mod iterators;
pub(super) mod leaf_values;
mod levels;
mod logical_impls;
mod methods;
mod node_exits;
pub(super) mod numbered_functions;
pub(super) mod numbered_types;
pub(super) mod optional_inputs;
pub(super) mod operand_exits;
pub(super) mod bound_lets;
pub(super) mod patterns;
mod repr;
mod residual_lowering;
mod sequence_values;
mod returns;
mod try_impls;
pub(super) mod state;
pub(super) mod table_model;
pub(super) mod tables;
mod types;

use crate::pom::PomResolution;
use crate::pom::BodyExpressionKind;
use crate::pom::BodyExpressionId;
use crate::elaboration::elaborator::ElaboratorScope;
use std::ops::{Deref, DerefMut};

use super::elaborator::Elaboration;

/// Lowers value code (§1.5, §3): the owner of the methods of `elaboration/value/`. It borrows the whole run: lowering is mutually recursive and reaches the other concerns.
pub(in crate::elaboration) struct ValueLowering<'e, 'd, 't> {
    /// The run this view lowers through.
    elaboration: &'e mut Elaboration<'d, 't>,
}

impl<'e, 'd, 't> ValueLowering<'e, 'd, 't> {
    /// The value lowering of `elaboration`.
    pub(in crate::elaboration) fn new(elaboration: &'e mut Elaboration<'d, 't>) -> Self {
        ValueLowering { elaboration }
    }
}

impl<'d, 't> Deref for ValueLowering<'_, 'd, 't> {
    type Target = Elaboration<'d, 't>;

    /// The run the view lowers through: what is no concern of its own (reporting, emitting, the other concerns) is asked of it.
    fn deref(&self) -> &Elaboration<'d, 't> {
        self.elaboration
    }
}

impl<'d, 't> DerefMut for ValueLowering<'_, 'd, 't> {
    /// The run the view lowers through, for writing.
    fn deref_mut(&mut self) -> &mut Elaboration<'d, 't> {
        self.elaboration
    }
}

impl ValueLowering<'_, '_, '_> {
    /// Whether `expr` is a name bound to a value with a node in a part.
    pub(in crate::elaboration) fn names_held_nodes(&self, scope: &ElaboratorScope, expr: BodyExpressionId) -> bool {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(expr).kind else { return false };
        matches!(self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution), Some(PomResolution::Declaration(name)) if scope.values.unrolled.holds_nodes(name))
    }
}
