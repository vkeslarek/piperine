//! The simulator's own records of what a host forces and releases (§19 rule 15, §23.1 rule 3): each is a record of the reserved
//! stream `sim`, delivered whatever streams the run names. `kind` is `force` or `release`, `target` the path of the carrier,
//! the element or the node, and `value` what a force lays over it, as text.

use piperine_ir::{ReservedStream, ValueType};
use piperine_solver::protocol::SideObservation;

use super::{Record, RecordField, Streams};
use crate::composite::CellShape;
use crate::failure::Failure;
use crate::host_value::HostValue;
use crate::table::TableCell;

/// What a force or a release is about: a node, or a carrier or an element of one with the type of its value.
struct ForcedPlace<'ir> {
    /// The path of the instance that declares it.
    instance: &'ir str,
    /// The type of its value; `None` for a node, which holds a voltage.
    value_type: Option<&'ir ValueType>,
}

impl Streams {
    /// The `sim` record of a force of `o.path` to `bytes`.
    pub(super) fn force_record(&self, o: &SideObservation, bytes: &[u8]) -> Result<Record, Failure> {
        let place = self.forced_place(o)?;
        let cell = match place.value_type {
            None => {
                let volts = <[u8; 8]>::try_from(bytes).map_err(|_| Failure::Backend(format!("the force of the node `{}` at {} has {} bytes where a voltage has 8", o.path, o.time, bytes.len())))?;
                TableCell::Real(f64::from_le_bytes(volts))
            }
            Some(ty) => match CellShape::of(&self.ir, ty) {
                Some(shape) if !matches!(shape, CellShape::Scalar(_)) => shape.decode(bytes)?,
                _ => TableCell::decode(&self.ir.carried(ty), bytes)?,
            },
        };
        Ok(Streams::action_record(o, place.instance, "force", Some(Streams::forced_text(&cell))))
    }

    /// The `sim` record of a release of `o.path`.
    pub(super) fn release_record(&self, o: &SideObservation) -> Result<Record, Failure> {
        let place = self.forced_place(o)?;
        Ok(Streams::action_record(o, place.instance, "release", None))
    }

    /// The record of the action `kind` on `o.path`, declared by `instance`.
    fn action_record(o: &SideObservation, instance: &str, kind: &str, value: Option<String>) -> Record {
        let text = |value: &str| RecordField::Text(value.to_string());
        let mut fields = vec![("kind".to_string(), text(kind)), ("target".to_string(), text(&o.path))];
        fields.extend(value.map(|value| ("value".to_string(), RecordField::Text(value))));
        Record { time: o.time, instance: instance.to_string(), stream: ReservedStream::Simulation.name().to_string(), fields, iteration: None, analysis: Some(o.analysis) }
    }

    /// What `o.path` names: a node, a carrier, or the element `<carrier>[<k>]` of an array of carriers. A path that is none is
    /// a `Failure`, never a record of a guessed value.
    fn forced_place(&self, o: &SideObservation) -> Result<ForcedPlace<'_>, Failure> {
        if let Some(node) = self.ir.node_at(&o.path) {
            return Ok(ForcedPlace { instance: node.declared_by().path(), value_type: None });
        }
        // the type of an array's net is that of one element
        let element_of = || o.path.strip_suffix(']').and_then(|path| path.rsplit_once('[')).and_then(|(array, _)| self.ir.net_at(array));
        match self.ir.net_at(&o.path).or_else(element_of) {
            Some(net) => Ok(ForcedPlace { instance: net.declared_by().path(), value_type: Some(net.value_type()) }),
            None => Err(Failure::Backend(format!("a force or a release on `{}` at {}: no node or carrier of the design has that path", o.path, o.time))),
        }
    }

    /// The text of a forced value, as a host writes it (`HostValue::shown`): a composite one is the literal of its parts.
    fn forced_text(cell: &TableCell) -> String {
        match cell {
            TableCell::Real(value) => HostValue::Real(*value).shown(),
            TableCell::Bool(value) => value.to_string(),
            TableCell::Integer(value) => value.to_string(),
            TableCell::Float(value) => value.text(),
            TableCell::Wide(value) => value.text(),
            TableCell::Text(value) => value.clone(),
            TableCell::Composite(value) => value.literal(&Streams::forced_text),
            TableCell::Absent => String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_forced_value_is_written_as_a_host_writes_it() {
        // HIII-03 AC 5: the text of `HostValue::shown`, which `force` takes back
        let written = [
            (TableCell::Real(1.0), "1"),
            (TableCell::Real(2.5), "2.5"),
            (TableCell::Real(1e-12), "1e-12"),
            (TableCell::Bool(true), "true"),
            (TableCell::Integer(-3), "-3"),
            (TableCell::Text("10xz".into()), "10xz"),
        ];
        for (cell, text) in written {
            assert_eq!(Streams::forced_text(&cell), text, "{cell:?}");
        }
    }
}
