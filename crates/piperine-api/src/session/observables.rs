//! The operating-point variables a host names by path (§21 rules 5 and 6; SM-03): `Top.g.id` names the observable
//! `let` `id` of the instance `Top.g`, a `let` at the top level of its body or of its `analog` block (`Body::observables`).
//! Its value is the one the solver kept at the last accepted solution (ABI §6.5): a row of `op`, a point of `dc`, a step
//! of a transient. A `let` of a nested block or of a type with no `Repr` is not listed, so its path names nothing
//! (`E0801`, the fall-through of `Probe::resolve`).

use piperine_ir::{InstanceHandle, Ir};
use piperine_plan::BodyPlan;

use crate::failure::Failure;
use crate::probe::Probe;
use crate::table::TableCell;

/// The resolution of a path to an observable `let`, and the decoding of the bytes the solver keeps for it.
pub(crate) struct ObservablePath;

impl ObservablePath {
    /// The probe of the operating-point variable `entry` names, written in full or relative to `top`; `None` when no
    /// instance of that path lists an observable of that name. An observable the device library does not carry (one of
    /// a body with no `analog` block, or whose value is not an `f64`) is refused by name, `P0001`, never an empty column.
    pub(crate) fn resolve(ir: &Ir, top: &str, entry: &str) -> Option<Result<Probe, Failure>> {
        let (instance, name) = entry.rsplit_once('.')?;
        let found = [instance.to_string(), format!("{top}.{instance}")].into_iter().find_map(|path| Self::listed(ir, &path, name))?;
        Some(found)
    }

    /// The probe of the observable `name` of the instance at `path`; `None` when the instance lists none of that name.
    fn listed(ir: &Ir, path: &str, name: &str) -> Option<Result<Probe, Failure>> {
        let instance: InstanceHandle<'_> = ir.instance_at(path)?;
        let body = instance.body();
        let k = body.observables().iter().position(|observable| observable.name == name)?;
        let label = format!("{}.{name}", instance.path());
        if !BodyPlan::carries_observable(body, k) {
            let value_type = ir.expression_type(body.observables()[k].expression);
            let message = format!(
                "`{label}` is a `let` of type {value_type} of a body {}: the device library keeps an operating-point variable of an `f64` `let` of a body with an `analog` block only",
                if body.analog().is_some() { "with an `analog` block" } else { "with no `analog` block" }
            );
            return Some(Err(Failure::Host { code: "P0001", message }));
        }
        Some(Ok(Probe::Variable { path: label, instance: instance.path().to_string(), name: name.to_string() }))
    }

    /// The cell of the bytes the solver kept for an operating-point variable: an `F64` value.
    pub(crate) fn cell(label: &str, bytes: &[u8]) -> Result<TableCell, Failure> {
        let value: [u8; 8] = bytes.try_into().map_err(|_| Failure::Backend(format!("the operating-point variable `{label}` holds {} bytes, not the 8 of an `f64`", bytes.len())))?;
        Ok(TableCell::Real(f64::from_le_bytes(value)))
    }
}
