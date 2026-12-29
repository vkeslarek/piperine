//! The constants written as a lone name where a type may stand (`P<n>`, §3.8.5). The parser reads the name as a type; what it
//! resolves to says it is a constant. Each such type node has the expression that is its name, so an argument `n` is read as the
//! argument `{ n }` is. A side table: the authored arguments stay as written.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::Design;
use super::body::{BodyExpressionKind, BodyTypeKind, ExpressionNode, GenericArgumentNode};
use super::declaration::{DeclarationKind, GenericParamData};
use super::ids::{BodyExpressionId, BodyTypeId, DeclarationId};
use super::resolution::PomResolution;

/// The expression each type node that is the name of a value stands for.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct ConstantNames {
    /// The expression of each such type node.
    of_type: BTreeMap<BodyTypeId, BodyExpressionId>,
}

impl Design {
    /// Gives every type node that is the name of a value the expression of that name. Run once every name is resolved.
    pub(super) fn name_constants(&mut self) {
        for index in 0..self.type_count() as u32 {
            let ty = BodyTypeId(index);
            let node = self.type_node(ty);
            let BodyTypeKind::Path(path) = node.kind else { continue };
            let Some(last) = self.path_node(path).segments.last() else { continue };
            let PomResolution::Declaration(named) = last.resolution else { continue };
            if last.arguments.is_some() || !self.is_value(named) {
                continue;
            }
            let expression = ExpressionNode { kind: BodyExpressionKind::Path(path), span: node.span, owner: node.owner };
            let expression = self.push_expression(expression);
            self.constant_names.of_type.insert(ty, expression);
        }
    }

    /// Whether `declaration` is a value and no type: a const parameter, a `const`, a param, a port, a signal or a binding.
    fn is_value(&self, declaration: DeclarationId) -> bool {
        match &self.declaration_data(declaration).kind {
            DeclarationKind::GenericParam(GenericParamData::Const { .. }) => true,
            DeclarationKind::Const(_) | DeclarationKind::Param(_) | DeclarationKind::Binding(_) | DeclarationKind::Port(_) | DeclarationKind::Signal(_) | DeclarationKind::FnParam(_) => true,
            _ => false,
        }
    }

    /// The expression of the generic argument `argument` when it is a constant: a literal, a block or the lone name of a value
    /// (§3.8.5). `None` for a type.
    pub(crate) fn constant_argument(&self, argument: &GenericArgumentNode) -> Option<BodyExpressionId> {
        match argument {
            GenericArgumentNode::Const(expression) => Some(*expression),
            GenericArgumentNode::Type(ty) => self.constant_names.of_type.get(ty).copied(),
        }
    }
}
