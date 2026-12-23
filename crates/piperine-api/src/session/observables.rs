//! The operating-point variables a host names by path (§21 rules 5 and 6): `Top.g.id` names the observable
//! `let` `id` of the instance `Top.g`, a `let` at the top level of its body or of its `analog` block (`Body::observables`),
//! of a type with `Repr`. Its value is the one the solver kept at the last accepted solution (ABI §6.5): a row of `op`, a
//! point of `dc`, a step of a transient, of the orbit of a periodic steady state, the operating point of `ac`. The bytes
//! are the value laid out as a pin of its type holds it, decoded by that type: a scalar as `TableCell::decode` reads a
//! carrier, a tuple, an array, a struct, an enum or an `Option` by its `CellShape`. A `let` of a nested block or of a type
//! with no `Repr` is not listed, so its path names nothing (`E0801`, the fall-through of `Probe::resolve`).

use piperine_ir::{InstanceHandle, Ir, UnlistedPlacement, ValueType};
use piperine_plan::BodyPlan;

use crate::composite::CellShape;
use crate::failure::Failure;
use crate::probe::Probe;
use crate::table::TableCell;

/// The resolution of a path to an observable `let`.
pub(crate) struct ObservablePath;

impl ObservablePath {
    /// The probe of the operating-point variable `entry` names, written in full or relative to `top`; `None` when no
    /// instance of that path lists an observable of that name. An observable the device library does not carry (one whose
    /// value reads an array carrier, which no analog function reads, ABI §7.3 condition 3) is refused by name, `P0001`,
    /// never an empty column.
    pub(crate) fn resolve(ir: &Ir, top: &str, entry: &str) -> Option<Result<Probe, Failure>> {
        let (instance, name) = entry.rsplit_once('.')?;
        let found = [instance.to_string(), format!("{top}.{instance}")].into_iter().find_map(|path| Self::listed(ir, &path, name))?;
        Some(found)
    }

    /// The probe of the observable `name` of the instance at `path`; `None` when the instance lists none of that name.
    fn listed(ir: &Ir, path: &str, name: &str) -> Option<Result<Probe, Failure>> {
        let instance: InstanceHandle<'_> = ir.instance_at(path)?;
        let body = instance.body();
        let label = format!("{}.{name}", instance.path());
        let Some(k) = body.observables().iter().position(|observable| observable.name == name) else {
            return body.unlisted_observables().iter().find(|unlisted| unlisted.name == name).map(|unlisted| {
                let message = match &unlisted.placement {
                    UnlistedPlacement::Primitive => format!(
                        "`{label}` is a `let` whose value places a primitive (a `ddt`, a `delay` or a `convolve`): its operating-point variable would add a site to every design, so it is not listed (GAPS.md L105)"
                    ),
                    UnlistedPlacement::Module(module) => format!(
                        "`{label}` is a `let` whose value places the module `{module}` (bound to the placement or inside an expression): that placement is inlined into its placer with no instance of its own, so its value is not listed (GAPS.md L104)"
                    ),
                };
                Err(Failure::Host { code: "P0001", message })
            });
        };
        if !BodyPlan::can_carry_observable(body, k) {
            let message = format!(
                "`{label}` is a `let` whose value reads an array carrier: its operating-point variable is written by an analog function, which reads no array (ABI §7.3, condition 3; GAPS.md H20)"
            );
            return Some(Err(Failure::Host { code: "P0001", message }));
        }
        let value_type = ir.expression_type(body.observables()[k].expression).clone();
        let composite = matches!(value_type, ValueType::Tuple(_) | ValueType::Array(..) | ValueType::Option(_) | ValueType::Struct(_) | ValueType::Enum(_));
        let shape = if composite { CellShape::of(ir, &value_type) } else { None };
        Some(Ok(Probe::OperatingPointVariable { path: label, instance: instance.path().to_string(), name: name.to_string(), value_type, shape }))
    }

    /// The cell of the bytes the solver kept for the operating-point variable `label`, a value of `value_type`: a composite
    /// by its `shape`, a scalar as `TableCell::decode` reads a carrier.
    pub(crate) fn cell(label: &str, value_type: &ValueType, shape: Option<&CellShape>, bytes: &[u8]) -> Result<TableCell, Failure> {
        let decoded = match shape {
            Some(shape) => shape.decode(bytes),
            None => TableCell::decode(value_type, bytes),
        };
        decoded.map_err(|failure| Failure::Backend(format!("the operating-point variable `{label}`: {failure}")))
    }
}
