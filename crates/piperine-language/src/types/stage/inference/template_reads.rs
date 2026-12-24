//! The items a read through a template may name (§8.4.8): `c.k`, where `c` is placed through a param that holds a template. Only
//! elaboration knows which module one instance places, and each it may place is a module some placement of the design gives the
//! param. The stage of the read is the latest of what those modules' items carry, so a position refuses it when the item of one
//! of them is too late, and admits it when none is (Appendix B.2.1).

use std::collections::BTreeSet;

use crate::pom::{BodyExpressionId, BodyExpressionKind, CallClass, DeclarationId, DeclarationKind, StructClass};
use crate::types::CheckedType;

use super::StageInference;

/// The modules a template value may be, as far as the design tells.
#[derive(Debug, Default)]
struct GivenModules {
    /// The modules found.
    modules: BTreeSet<DeclarationId>,
    /// The params and `let`s followed already, each once.
    followed: BTreeSet<DeclarationId>,
}

impl StageInference<'_, '_> {
    /// The items the read `expr` through a template names, one for each module its instance may be of. `None` for any other
    /// expression, and when the design does not tell one of the modules or the module has no item of that name (elaboration
    /// refuses the read, `E0161`).
    pub(super) fn items_through_templates(&self, expr: BodyExpressionId) -> Option<Vec<DeclarationId>> {
        let BodyExpressionKind::Field { expression: receiver, name, .. } = &self.design.expression_node(expr).kind else { return None };
        let head = self.template_head_of(*receiver)?;
        let mut given = GivenModules::default();
        if !self.modules_held_by(head, &mut given) {
            return None;
        }
        given.modules.iter().map(|module| self.design.items_by_name(*module).get(&name.text).copied()).collect()
    }

    /// The head of the placement `receiver` names (`c`, `bank.c`, `cs[0]`), when it places through a template.
    fn template_head_of(&self, receiver: BodyExpressionId) -> Option<BodyExpressionId> {
        let mut at = self.design.inside_parentheses(receiver);
        while let BodyExpressionKind::Index { expression, .. } = &self.design.expression_node(at).kind {
            at = self.design.inside_parentheses(*expression);
        }
        let value = self.design.inside_parentheses(self.bindings.value_of(self.design.name_or_item(at)?)?);
        match &self.design.expression_node(value).kind {
            BodyExpressionKind::Call { callee, class: CallClass::Instance { module: None, .. }, .. } => Some(*callee),
            _ => None,
        }
    }

    /// Adds to `given` the modules the template value `value` may be of; `false` when the design does not tell one. A template written
    /// out names its module, wherever it stands; the type of any other names it too (§8.4.1), but for a value of a template param's
    /// type, which is one the param is given.
    fn modules_held_by(&self, value: BodyExpressionId, given: &mut GivenModules) -> bool {
        let value = self.design.inside_parentheses(value);
        if let Some(CheckedType::Module(module)) = self.types.value_type(value) {
            given.modules.insert(module.declaration);
            return true;
        }
        if let BodyExpressionKind::Struct { class: StructClass::Template(module), .. } = &self.design.expression_node(value).kind {
            given.modules.insert(*module);
            return true;
        }
        let Some(named) = self.design.path_declaration(value) else { return false };
        if !given.followed.insert(named) {
            return true;
        }
        match &self.design.declaration_data(named).kind {
            DeclarationKind::Module(_) | DeclarationKind::Alias(_) => {
                let module = self.design.alias_module(named).unwrap_or(named);
                given.modules.insert(module);
                true
            }
            DeclarationKind::Binding(_) => self.bindings.value_of(named).is_some_and(|value| self.modules_held_by(value, given)),
            DeclarationKind::Param(param) => {
                let default = param.default.filter(|_| self.bindings.holds_default(named, self.design.declaration_data(named).parent));
                default.iter().chain(self.bindings.given_to(named)).all(|value| self.modules_held_by(*value, given))
            }
            _ => false,
        }
    }
}
