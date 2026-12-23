//! The operating-point variables a host names by path (§21 rules 5 and 6): `Top.g.id` names the observable
//! `let` `id` of the instance `Top.g`, a `let` at the top level of its body or of its `analog` block (`Body::observables`),
//! of a type with `Repr`; `Top.g.analog.id` names a top-level `let` of its `analog` block, the one that shadows a param, a port,
//! a signal or a body `let` of `g` included. Its value is the one the solver kept at the last accepted solution (ABI §6.5): a row of `op`, a
//! point of `dc`, a step of a transient, of the orbit of a periodic steady state, the operating point of `ac`. The bytes
//! are the value laid out as a pin of its type holds it, decoded by that type: a scalar as `TableCell::decode` reads a
//! carrier, a tuple, an array, a struct, an enum or an `Option` by its `CellShape`. A `let` of a nested block or of a type
//! with no `Repr` is not listed, so its path names nothing (`E0801`, the fall-through of `Probe::resolve`). An explicit node
//! (Part II §6 rule 19), which the solver holds no unknown for, is read the same way, under the path of its signal.

use piperine_ir::{InstanceHandle, Ir, Observable, ObservableScope, UnlistedPlacement, ValueType};
use piperine_plan::BodyPlan;

use crate::composite::CellShape;
use crate::failure::Failure;
use crate::probe::Probe;
use crate::table::TableCell;

/// The resolution of a path to an observable `let`.
pub(crate) struct ObservablePath;

impl ObservablePath {
    /// The probe of the operating-point variable `entry` names, written in full or relative to `top`; `None` when no
    /// instance of that path lists an observable of that name. `<instance>.<name>` names a `let` listed under its own name,
    /// and `<instance>.analog.<name>` a top-level `let` of an `analog` block, one that shadows an item of the body included
    /// (§21 rule 5). An observable the device library does not carry (one whose value reads an array carrier, which no
    /// analog function reads, ABI §7.3 condition 3) is refused by name, `P0001`, never an empty column.
    pub(crate) fn resolve(ir: &Ir, top: &str, entry: &str) -> Option<Result<Probe, Failure>> {
        let Some((instance, name)) = entry.rsplit_once('.') else {
            // `q` alone is the explicit node `q` of the top, named as a node of the top is
            return Self::explicit_nodes(ir, top).any(|name| name == entry).then(|| Self::listed(ir, top, entry, false)).flatten();
        };
        let (paths, analog) = match instance.rsplit_once('.') {
            Some((owner, component)) if component == Observable::ANALOG_COMPONENT => (vec![owner.to_string(), format!("{top}.{owner}")], true),
            None if instance == Observable::ANALOG_COMPONENT => (vec![top.to_string()], true),
            _ => (vec![instance.to_string(), format!("{top}.{instance}")], false),
        };
        paths.into_iter().find_map(|path| Self::listed(ir, &path, name, analog))
    }

    /// The names of the explicit nodes the instance at `path` lists (Part II §6 rule 19).
    pub(crate) fn explicit_nodes<'a>(ir: &'a Ir, path: &str) -> impl Iterator<Item = &'a str> {
        let listed = ir.instance_at(path).map(|instance| instance.body().observables()).unwrap_or_default();
        listed.iter().filter(|observable| observable.scope == ObservableScope::Signal).map(|observable| observable.name.as_str())
    }

    /// The probe of the observable `name` of the instance at `path`, read under `analog` when `analog` says so; `None` when the
    /// instance lists none of that name there.
    fn listed(ir: &Ir, path: &str, name: &str, analog: bool) -> Option<Result<Probe, Failure>> {
        let instance: InstanceHandle<'_> = ir.instance_at(path)?;
        let body = instance.body();
        let written = if analog { format!("{}.{name}", Observable::ANALOG_COMPONENT) } else { name.to_string() };
        let label = format!("{}.{written}", instance.path());
        let found = if analog {
            body.observables().iter().position(|observable| observable.scope == ObservableScope::Analog && observable.name == name)
        } else {
            body.observables().iter().position(|observable| !observable.shadowed && observable.name == name)
        };
        let Some(k) = found else {
            if analog {
                return None;
            }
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
        let composite = matches!(value_type, ValueType::Tuple(_) | ValueType::Array(..) | ValueType::Struct(_) | ValueType::Enum(_));
        let shape = if composite { CellShape::of(ir, &value_type) } else { None };
        let host_name = body.observables()[k].host_name();
        Some(Ok(Probe::Variable { path: label, instance: instance.path().to_string(), name: host_name, value_type, shape }))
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
