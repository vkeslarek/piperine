//! `HostCarrier`: a discrete carrier a host names to force it or to wait on it, a whole one or one element of an array of
//! carriers.

use piperine_digital_solver::plan::DigitalPlan;
use piperine_ir::{Ir, ValueType};
use piperine_solver::prelude::{HostPlace, NetId};

use crate::failure::Failure;
use crate::probe::Probe;

/// A carrier, found in the design.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HostCarrier {
    /// The path of its net in the digital plan.
    pub net: String,
    /// The element of an array of carriers; `None` for the whole.
    pub element: Option<u64>,
    /// The type of what is named: an element's own.
    pub value_type: ValueType,
}

impl HostCarrier {
    /// The carrier `entry` names, in full or relative to `top`; `None` when it names no carrier. A field of an element of an
    /// array of bundles is the element of the field's array, as a column reads it.
    pub(crate) fn resolve(ir: &Ir, entry: &str) -> Option<HostCarrier> {
        let paths = [entry.to_string(), format!("{}.{entry}", ir.top().path())];
        let found = paths.iter().find_map(|path| HostCarrier::whole(ir, path).or_else(|| HostCarrier::element(ir, path)));
        found.or_else(|| HostCarrier::resolve(ir, &Probe::field_first(ir, ir.top().path(), entry)?))
    }

    /// The whole carrier at `path`; `None` for an array generated with a gap, which has no value as a whole.
    fn whole(ir: &Ir, path: &str) -> Option<HostCarrier> {
        let net = ir.net_at(path).filter(|net| !Probe::is_internal(net) && Probe::gapped(net).is_none())?;
        Some(HostCarrier { net: net.path().to_string(), element: None, value_type: Probe::net_type(&net) })
    }

    /// The element of an array of carriers at `path`: `Top.mem[2]`, `Top.grid[1][0]` of a nested one.
    fn element(ir: &Ir, path: &str) -> Option<HostCarrier> {
        let (net, leaf) = Probe::leaf_of(ir, path).filter(|(net, _)| !Probe::is_internal(net))?;
        // an array that is one value has no carrier of its own per element: only an array of carriers does
        let element = Probe::element_place(&net, &leaf)?;
        Some(HostCarrier { net: net.path().to_string(), element: Some(element), value_type: net.value_type().clone() })
    }

    /// Where the carrier is in `plan`, the plan of the circuit that runs.
    pub(crate) fn place(&self, plan: &DigitalPlan) -> Result<HostPlace, Failure> {
        let net = plan.net_by_name(&self.net).ok_or_else(|| Failure::Backend(format!("no net of the digital plan has the path `{}`", self.net)))?;
        Ok(HostPlace { net: NetId(net.0), element: self.element })
    }
}
