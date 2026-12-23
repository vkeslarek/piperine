//! The external body check: a body that stands for a foreign device (`extern "cosim" module`, §8.5.7) is its ports and
//! its listed params and nothing else. It has no `analog` block, no branch, node, child, drive, event, reaction or
//! stream, and every carrier is an `in` or `out` port.

use super::IdCheck;
use crate::model::{BodyData, CarrierRole};

impl IdCheck<'_> {
    /// Reports every part of an external body that is not a port or a listed param.
    pub(super) fn external_bodies(&mut self) {
        let ir = self.reader.ir;
        for body in ir.bodies.iter().filter(|body| body.external.is_some()) {
            self.external_body(body);
        }
    }

    /// Reports the behavior, the nodes, the children and the non-port carriers of the external body `body`.
    fn external_body(&mut self, body: &BodyData) {
        let item = format!("body {}", body.name);
        let parts = [
            ("an analog block", usize::from(body.analog.is_some())),
            ("nodes", body.nodes.len()),
            ("branches", body.branches.len()),
            ("children", body.children.len()),
            ("drives", body.drives.len()),
            ("events", body.events.len()),
            ("reactions", body.reactions.len()),
            ("streams", body.streams.len()),
        ];
        for (part, count) in parts.into_iter().filter(|(_, count)| *count > 0) {
            self.findings.report(item.clone(), body.origin.clone(), format!("an external body has {part} ({count}): it stands for a foreign device"));
        }
        for carrier in body.carriers.iter().filter(|carrier| !matches!(carrier.role, CarrierRole::In | CarrierRole::Out)) {
            self.findings.report(item.clone(), carrier.origin.clone(), format!("carrier {} of an external body is not an `in` or `out` port", carrier.name));
        }
    }
}
