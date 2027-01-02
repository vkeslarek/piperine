//! `CarrierUses`: where each carrier of each body is met by another part of the design, built in one pass over the
//! bodies the first time it is asked: the carriers a child of the body binds a
//! carrier port to, the carriers a parent reads as `inst.name`, and the array carriers an undelayed definition of one
//! element writes. A plan asks this of every carrier of a body that holds 100 000 of them: a scan of the children,
//! of every body's reaches or of the drives per question is quadratic in the design.

use std::collections::BTreeSet;

use crate::model::{BodyData, ReachedItem};

/// The carriers of each body that others meet, by body index.
#[derive(Debug, Default)]
pub(crate) struct CarrierUses {
    /// The carriers of each body a child binds one of its carrier ports to.
    bound: Vec<BTreeSet<u32>>,
    /// The carriers of each body a parent reads as `inst.name`.
    reached: Vec<BTreeSet<u32>>,
    /// The carriers of each body an undelayed definition of one element writes.
    element_driven: Vec<BTreeSet<u32>>,
}

impl CarrierUses {
    /// The uses of every carrier of `bodies`: one pass over the bodies, their children, their reaches and their drives.
    pub(crate) fn of(bodies: &[BodyData]) -> CarrierUses {
        let mut uses = CarrierUses { bound: vec![BTreeSet::new(); bodies.len()], reached: vec![BTreeSet::new(); bodies.len()], element_driven: vec![BTreeSet::new(); bodies.len()] };
        for (index, body) in bodies.iter().enumerate() {
            uses.bound[index].extend(body.child_carriers.iter().flatten().flatten().copied());
            uses.element_driven[index].extend(body.drives.iter().filter(|drive| drive.element.is_some() && drive.after.is_none()).map(|drive| drive.carrier));
            for reach in &body.reaches {
                let ReachedItem::Carrier { child_carrier, .. } = reach.item else { continue };
                if let Some(child) = body.children.get(reach.child as usize) {
                    uses.reached[child.body.index()].insert(child_carrier);
                }
            }
        }
        uses
    }

    /// Whether a child of body `body` binds one of its carrier ports to carrier `carrier`.
    pub(crate) fn is_bound_by_child(&self, body: usize, carrier: u32) -> bool {
        self.bound.get(body).is_some_and(|set| set.contains(&carrier))
    }

    /// Whether a parent reads carrier `carrier` of body `body` as `inst.name`.
    pub(crate) fn is_reached(&self, body: usize, carrier: u32) -> bool {
        self.reached.get(body).is_some_and(|set| set.contains(&carrier))
    }

    /// Whether an undelayed definition of one element of carrier `carrier` of body `body` writes it.
    pub(crate) fn is_element_driven(&self, body: usize, carrier: u32) -> bool {
        self.element_driven.get(body).is_some_and(|set| set.contains(&carrier))
    }
}
