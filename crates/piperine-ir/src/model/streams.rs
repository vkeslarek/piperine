//! `StreamTable`: the record streams of a design. A stream is identified by its name alone, whatever instances write
//! it (§19): the table is keyed by that name, not by instance.

use std::collections::BTreeMap;

use crate::model::Ir;

/// The record streams of a design, one per name, each with the instances that write it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StreamTable {
    /// Per stream name, the paths of the instances that write it, in instance order.
    writers: BTreeMap<String, Vec<String>>,
}

impl StreamTable {
    /// The paths of the instances that write the stream `name`, in instance order; empty when no stream has that name.
    pub fn writers(&self, name: &str) -> &[String] {
        self.writers.get(name).map_or(&[], Vec::as_slice)
    }
}

impl Ir {
    /// The stream table of the design.
    pub fn stream_table(&self) -> StreamTable {
        let mut table = StreamTable::default();
        for instance in self.instances() {
            for stream in instance.body().streams() {
                table.writers.entry(stream.name.clone()).or_default().push(instance.path().to_string());
            }
        }
        table
    }
}
