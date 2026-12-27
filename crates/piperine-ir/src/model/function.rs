//! Functions: their data and the generic instances they are made from.

use serde::{Deserialize, Serialize};

use crate::ids::{ExpressionId, FunctionId};
use crate::model::{Local, IrOrigin, ValueType};

/// A function's signature, local slots, body and source origin in the IR arena.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FunctionData {
    pub(crate) name: String,
    pub(crate) origin: IrOrigin,
    pub(crate) params: Vec<Local>,
    pub(crate) return_type: ValueType,
    pub(crate) locals: Vec<Local>,
    pub(crate) body: ExpressionId,
    /// The generic item this function is one instantiation of; `None` for a function as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) instance: Option<GenericInstance>,
    /// The function this one is the tangent function of (§14.2.3): its params are that function's params, then the
    /// tangent params, and the first half of what it returns is what that function returns. `None` for any other function.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) tangent_of: Option<FunctionId>,
    /// Set for a function of the written partials that is evaluated by dual numbers instead of having tangents written:
    /// its body only says which function it is of, and a printer evaluates that function once with a dual number as wide
    /// as the lanes. `None` for any other function.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) dual: Option<DualCall>,
}

/// How a function of the written partials is evaluated by dual numbers. Its params are those of `function`, then one
/// tangent param for each entry of `tangents`, and it returns the value of `function`, then one tangent for each lane of
/// `returned`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DualCall {
    /// The function evaluated.
    pub function: FunctionId,
    /// The lanes the dual numbers carry, at least one.
    pub lanes: u32,
    /// The param and the lane of each tangent param, in their order.
    pub tangents: Vec<(u32, u32)>,
    /// The lane of each tangent returned, in their order.
    pub returned: Vec<u32>,
}

/// One instantiation of a generic item: the item and the arguments, each printed as the source
/// spells it (`swap::<f64>` is item `swap`, arguments `["f64"]`). The IR name of the instance is
/// [`GenericInstance::name`], which `Ir::check` holds the function or type to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GenericInstance {
    /// The generic item's name as written.
    pub item: String,
    /// The generic arguments in order, a type, a const value or a function, each as printed.
    pub arguments: Vec<String>,
}

impl GenericInstance {
    /// The name of the instance, `item::<a, b>` (design D8): what its IR function carries.
    pub fn name(&self) -> String {
        format!("{}::<{}>", self.item, self.arguments.join(", "))
    }

    /// The name of the instance of a generic type, `item<a, b>` (design D8).
    pub fn type_name(&self) -> String {
        format!("{}<{}>", self.item, self.arguments.join(", "))
    }

    /// Whether `name` is the name of a body that lowers this instance of a generic module: the instance's name, then the
    /// values of the module's key params when it has any (`Ladder::<3>~r=1k`).
    pub fn names_body(&self, name: &str) -> bool {
        let own = self.name();
        name.strip_prefix(&own).is_some_and(|rest| rest.is_empty() || rest.starts_with('~'))
    }
}
