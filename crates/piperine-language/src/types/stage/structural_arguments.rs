//! The arguments that choose structure through a function (Appendix B.2.1, rows 4 and 18): a parameter read by the index of a node or by
//! the trip count of a loop that builds stands for its argument, for a function that takes hardware is written out where it is called
//! (Part I §3.1.5). So the argument stands where the parameter does, and a param of the module it reads is structural.

use std::collections::{BTreeMap, BTreeSet};

use crate::pom::{BodyExpressionId, BodyWalk, DeclarationId, DeclarationKind, Design};
use crate::types::{Callee, Types};

use super::BindingValues;

/// What the parameters read where structure is chosen stand for.
#[derive(Default)]
pub(in crate::types) struct StructuralArguments {
    /// The parameters of functions read there.
    pub(in crate::types) parameters: BTreeSet<DeclarationId>,
    /// Each argument a call gives one of them.
    pub(in crate::types) arguments: Vec<BodyExpressionId>,
}

impl StructuralArguments {
    /// The parameters `roots`, expressions that choose structure, read, and the arguments given them, through as many calls as there are.
    pub(in crate::types) fn read_by(design: &Design, types: &Types<'_>, bindings: &BindingValues, roots: Vec<BodyExpressionId>) -> StructuralArguments {
        let mut found = StructuralArguments::default();
        let mut read = Self::parameters_read(design, bindings, roots);
        if read.is_empty() {
            return found;
        }
        let given = Self::given(design, types);
        while let Some(parameter) = read.pop_first() {
            if !found.parameters.insert(parameter) {
                continue;
            }
            let arguments = given.get(&parameter).cloned().unwrap_or_default();
            read.extend(Self::parameters_read(design, bindings, arguments.clone()));
            found.arguments.extend(arguments);
        }
        found
    }

    /// The parameters of functions that `pending` read, through the `let`s they name.
    fn parameters_read(design: &Design, bindings: &BindingValues, mut pending: Vec<BodyExpressionId>) -> BTreeSet<DeclarationId> {
        let mut parameters = BTreeSet::new();
        let mut visited = BTreeSet::new();
        while let Some(at) = pending.pop() {
            if !visited.insert(at) {
                continue;
            }
            if let Some(named) = design.path_declaration(at) {
                match design.declaration_data(named).kind {
                    DeclarationKind::FnParam(_) => {
                        parameters.insert(named);
                    }
                    DeclarationKind::Binding(_) => pending.extend(bindings.value_of(named)),
                    _ => {}
                }
            }
            pending.extend(BodyWalk::new(design).expression_children(&design.expression_node(at).kind));
        }
        parameters
    }

    /// The arguments every call of the checked design gives each parameter.
    fn given(design: &Design, types: &Types<'_>) -> BTreeMap<DeclarationId, Vec<BodyExpressionId>> {
        let mut given: BTreeMap<DeclarationId, Vec<BodyExpressionId>> = BTreeMap::new();
        for index in 0..design.expression_count() {
            let call = BodyExpressionId(index as u32);
            let Some(Callee::Function(function) | Callee::Method(function) | Callee::Bound { item: function }) = types.callee(call) else { continue };
            let children = design.declaration_data(function).children.iter().copied();
            let parameters = children.filter(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::FnParam(_)));
            for (parameter, slot) in parameters.zip(types.binding(call).unwrap_or_default()) {
                given.entry(parameter).or_default().extend(*slot);
            }
        }
        given
    }
}
