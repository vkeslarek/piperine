//! The operators of a body: the instances of a module with a result (§8.3). Each is an instance with a path of its own, whose
//! code runs in the body of the module that places it (Appendix C.1.1): the body keeps the record of where its items went, so a host
//! that names the instance, its current or one of its params reads it there.

mod source_branches;
mod terminal_current;

use serde::{Deserialize, Serialize};

use crate::model::reading::InstanceHandle;
use crate::model::{Branch, Ir, IrOrigin, ParamOrigin, Terminal, TypeConstant, ValueType};

/// An instance of a module with a result, whose nodes, carriers and code joined the body that places it (Appendix
/// C.1.1). The IR keeps the walkable record so a reader sees what was placed where.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hoisted {
    /// The path of the instance below the instance of the body: `lag`, `above#[0].init`.
    pub name: String,
    /// Name of the placed module.
    pub module: String,
    /// Source location of the placement.
    pub origin: IrOrigin,
    /// The params of the module, in declaration order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<HoistedParam>,
    /// The branches of the body the module's `analog` blocks opened, in the order they did.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub branches: Vec<u32>,
    /// The branches of the body that measure the `inflow()` of the module's ports (§6 rule 5), which the source does not write.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inflows: Vec<u32>,
    /// What the placement connects to each terminal of the module, a port element of a conservative nature, in declaration
    /// order: the node of the placer's body outside any ammeter.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ports: Vec<Terminal>,
}

impl Hoisted {
    /// Whether the node `name` of the body is one the operator declares: its path is below the operator's.
    pub fn holds(&self, name: &str) -> bool {
        name.strip_prefix(self.name.as_str()).is_some_and(|rest| rest.starts_with('.'))
    }
}

/// A param of an operator.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HoistedParam {
    /// Name of the param.
    pub name: String,
    /// Its type.
    pub value_type: ValueType,
    /// The value it has in every instance of the body; `None` for one the placement derives from a param of its placer, which
    /// differs from instance to instance.
    pub value: Option<TypeConstant>,
    /// Where the value came from (§21 rule 11).
    pub origin: ParamOrigin,
}

/// An operator of one instance of the design: the instance whose body holds its code, and the record.
#[derive(Debug, Clone, Copy)]
pub struct OperatorHandle<'a> {
    /// The instance whose body holds the operator.
    placer: InstanceHandle<'a>,
    /// The record of the operator in that body.
    record: &'a Hoisted,
}

impl<'a> OperatorHandle<'a> {
    /// The instance whose body holds the operator: the nearest one above it that is no operator.
    pub fn placer(&self) -> InstanceHandle<'a> {
        self.placer
    }

    /// The record of the operator in the body of its placer.
    pub(crate) fn record(&self) -> &'a Hoisted {
        self.record
    }

    /// The path of the operator: `Top.adc.lag`.
    pub fn path(&self) -> String {
        format!("{}.{}", self.placer.path(), self.record.name)
    }

    /// The path of the operator below its placer: `lag`.
    pub fn name(&self) -> &'a str {
        &self.record.name
    }

    /// The name of the module placed, as written.
    pub fn module(&self) -> &'a str {
        &self.record.module
    }

    /// Where the placement is written.
    pub fn origin(&self) -> &'a IrOrigin {
        &self.record.origin
    }

    /// The params of the operator, in declaration order.
    pub fn params(&self) -> &'a [HoistedParam] {
        &self.record.params
    }

    /// The branches of the placer's body the operator's `analog` blocks write, each with its index there.
    pub fn branches(&self) -> Vec<(usize, &'a Branch)> {
        let branches = self.placer.body().branches();
        self.record.branches.iter().filter_map(|index| branches.get(*index as usize).map(|branch| (*index as usize, branch))).collect()
    }
}

impl Ir {
    /// The operator whose path is `path`; `None` when `path` names none.
    pub fn operator_at(&self, path: &str) -> Option<OperatorHandle<'_>> {
        path.rmatch_indices('.').find_map(|(dot, _)| {
            let placer = self.instance_at(&path[..dot])?;
            let record = placer.body().hoisted().iter().find(|record| record.name == path[dot + 1..])?;
            Some(OperatorHandle { placer, record })
        })
    }

    /// The operators of the instance `placer`, in the order its body placed them.
    pub fn operators_of<'a>(&'a self, placer: InstanceHandle<'a>) -> impl Iterator<Item = OperatorHandle<'a>> {
        placer.body().hoisted().iter().map(move |record| OperatorHandle { placer, record })
    }
}
