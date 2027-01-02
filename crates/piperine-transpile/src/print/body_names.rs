//! What the printers of the code of one body know of the body itself: [`BodyNames`].

use std::collections::BTreeSet;

use piperine_ir::Body;

use crate::print::Text;
use crate::print::expression::carrier_array::CarrierFacts;

/// The printed names of a body's params and what is known of its carriers. A body has a printer for each drive, event and reaction;
/// these are worked out once and shared by them all, so the text of a body of many drives costs in line with its length.
#[derive(Clone, Debug, Default)]
pub struct BodyNames {
    /// The printed name of each param, by index; empty for a function.
    pub(crate) params: Vec<String>,
    /// The printed name of each instance read, by its place: what the code of a derived value reads a sibling's param by.
    pub(crate) instance_reads: Vec<String>,
    /// The names a local must not print as: the params, the nodes and the carriers.
    pub(crate) reserved: BTreeSet<String>,
    /// What is known of each carrier, by index (arrays of carriers); empty for a function.
    pub(crate) facts: Vec<CarrierFacts>,
}

impl BodyNames {
    /// The names of `body`.
    pub fn of(body: Body<'_>) -> BodyNames {
        let params: Vec<String> = body.params().iter().map(|param| Text::identifier(&param.name)).collect();
        let facts = CarrierFacts::of_body(body);
        let nodes = body.nodes().iter().map(|node| Text::identifier(&node.name));
        let reserved = params.iter().cloned().chain(nodes).chain(facts.iter().map(|carrier| carrier.name.clone())).collect();
        let instance_reads = (0..body.instance_reads().len()).map(|place| Text::generated(&format!("sibling{place}"))).collect();
        BodyNames { params, instance_reads, reserved, facts }
    }
}
