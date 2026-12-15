//! The port list of a module (§8.1.4): a module with no result is placed and lists carriers, a module with a result is
//! called and takes operands. A parameter of a value type in the port list of a module with no result is `E0324`.

use crate::pom::{DeclarationId, DeclarationKind, FileId, PortData};
use crate::types::CheckedType;

use super::ModuleTyping;

impl ModuleTyping<'_, '_> {
    /// The type of the port `decl` of its module: `E0324` and `None` when the type is a value type and the module has no
    /// result (the message names the parameter and the two forms that replace it); the carrier predicate of `port_type`
    /// otherwise. A nature parameter, alone or as the element of an array of any depth, is a carrier port; any other type parameter is a value type.
    pub(in crate::types) fn listed_port_type(&mut self, decl: DeclarationId, port: &PortData, file: FileId) -> Option<CheckedType> {
        let lowered = self.expressions().lower_type(port.value_type)?;
        if self.lists_carriers_only(decl) && lowered.is_value() && !self.is_nature_parameter(lowered.innermost()) {
            self.value_type_in_device_list(decl, port, file, &lowered);
            return None;
        }
        self.carriers().port_type_of(port.value_type, lowered)
    }

    /// Whether the module that declares the port `decl` has no result, so that its list holds carriers only.
    pub(in crate::types) fn lists_carriers_only(&self, decl: DeclarationId) -> bool {
        let Some(parent) = self.state.design.declaration_data(decl).parent else { return false };
        matches!(&self.state.design.declaration_data(parent).kind, DeclarationKind::Module(module) if module.return_type.is_none())
    }

    /// Reports `E0324` for the port `decl` of the value type `lowered`.
    pub(in crate::types) fn value_type_in_device_list(&mut self, decl: DeclarationId, port: &PortData, file: FileId, lowered: &CheckedType) {
        let name = self.state.design.declaration_data(decl).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let span = self.state.design.type_node(port.value_type).span;
        let type_name = lowered.name(self.state.design);
        let message = format!("the port `{name}` has the type `{type_name}`, which is no node or carrier, and a module with no result lists carriers only (§8.1.4): declare `{name}` as a param in the block, or give the module a result (`-> T`) so that `{name}` is an operand");
        self.coded(file, "E0324", span, message, "a value type in the port list of a module with no result");
    }
}
