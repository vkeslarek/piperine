//! The operating-point variables a host names by path (§21 rules 5 and 6): `Top.g.id` names the observable
//! `let` `id` of the instance `Top.g`, a `let` at the top level of its body or of its `analog` block (`Body::observables`),
//! of a type with `Repr`; `Top.g.analog.id` names a top-level `let` of its `analog` block, the one that shadows a param, a port,
//! a signal or a body `let` of `g` included. Its value is the one the solver kept at the last accepted solution (ABI §6.5): a row of `op`, a
//! point of `dc`, a step of a transient, of the orbit of a periodic steady state, the operating point of `ac`. The bytes
//! are the value laid out as a pin of its type holds it, decoded by that type: a scalar as `TableCell::decode` reads a
//! carrier, a tuple, an array, a struct, an enum or an `Option` by its `CellShape`. A `let` of a nested block or of a type
//! with no `Repr` is not listed, so its path names nothing (`E0801`, the fall-through of `Probe::resolve`). An explicit node
//! (Part II §6 rule 19), which the solver holds no unknown for, is listed the same way, under the path of its signal: a run prints
//! its value as it prints a `let`'s, and no unknown is made for it, so that a print changes nothing the solver computes.

use piperine_ir::{InstanceHandle, Ir, Observable, ObservableScope, UnlistedPlacement, ValueType};
use piperine_plan::BodyPlan;
use piperine_solver::prelude::VariableValue;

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
        [entry.to_string(), format!("{top}.{entry}")].into_iter().find_map(|path| {
            // the name of a variable of an operator holds the operator's path (`l.r`), so the instance is the longest one the path has
            let (instance, name) = path.rmatch_indices('.').find_map(|(dot, _)| Some((ir.instance_at(&path[..dot])?, &path[dot + 1..])))?;
            Self::listed(ir, instance, name)
        })
    }

    /// Whether `entry`, written in full or relative to `top`, names an explicit node of `ir`, which the solver holds no unknown for.
    pub(crate) fn names_explicit_node(ir: &Ir, top: &str, entry: &str) -> bool {
        [entry.to_string(), format!("{top}.{entry}")].iter().any(|path| {
            let named = path.rmatch_indices('.').find_map(|(dot, _)| Some((ir.instance_at(&path[..dot])?, &path[dot + 1..])));
            named.is_some_and(|(instance, name)| instance.body().observables().iter().any(|value| value.scope == ObservableScope::Signal && value.name == name))
        })
    }

    /// The name of the `let` `written` names under `analog`, its operator's path before it (`l.analog.id` names `l.id`); `None` for
    /// a path with no `analog` component before its last.
    fn under_analog(written: &str) -> Option<String> {
        let (owner, name) = written.rsplit_once('.')?;
        let operator = owner.strip_suffix(Observable::ANALOG_COMPONENT)?;
        (operator.is_empty() || operator.ends_with('.')).then(|| format!("{operator}{name}"))
    }

    /// The probe of the observable `written`, a path below `instance`; `None` when the instance lists none of that name there.
    fn listed(ir: &Ir, instance: InstanceHandle<'_>, written: &str) -> Option<Result<Probe, Failure>> {
        let body = instance.body();
        let label = format!("{}.{written}", instance.path());
        let analog = Self::under_analog(written);
        let found = match &analog {
            Some(name) => body.observables().iter().position(|observable| observable.scope == ObservableScope::Analog && observable.name == *name),
            None => body.observables().iter().position(|observable| !observable.shadowed && observable.name == written),
        };
        let Some(k) = found else {
            // the elaborator lists such a `let` for the run that prints it alone (`StructuralOverrides::with_observed`)
            return body.unlisted_observables().iter().find(|unlisted| analog.is_none() && unlisted.name == written).map(|unlisted| {
                let places = match &unlisted.placement {
                    UnlistedPlacement::Primitive => "a primitive (a `ddt`, a `delay` or a `convolve`)".to_string(),
                    UnlistedPlacement::Module(module) => format!("the module `{module}`"),
                };
                let message = format!("`{label}` is a `let` whose value places {places}: its value is kept for a run that prints it, so name it in `print`");
                Err(Failure::Host { code: "E0801", message })
            });
        };
        if !BodyPlan::can_carry_observable(body, k) {
            // a type with `Repr` has a layout (§21 rule 5), so this names a broken invariant, never a form of the language
            return Some(Err(Failure::Backend(format!("the operating-point variable `{label}` has a type with `Repr` and no pin layout"))));
        }
        let value_type = ir.expression_type(body.observables()[k].expression).clone();
        let composite = matches!(value_type, ValueType::Tuple(_) | ValueType::Array(..) | ValueType::Struct(_) | ValueType::Enum(_));
        let shape = if composite { CellShape::of(ir, &value_type) } else { None };
        let is_signal = body.observables()[k].scope == ObservableScope::Signal;
        let name = body.observables()[k].host_name();
        Some(Ok(Probe::OperatingPointVariable { path: label, instance: instance.path().to_string(), name, value_type, shape, is_signal }))
    }

    /// The cell of what the operating-point variable `label` gave, a value of `value_type`: a composite by its `shape`, a scalar as
    /// `TableCell::decode` reads a carrier, and the absent cell when its evaluation panicked (§21 rule 6).
    pub(crate) fn cell(label: &str, value_type: &ValueType, shape: Option<&CellShape>, value: &VariableValue) -> Result<TableCell, Failure> {
        let Some(bytes) = value.bytes() else { return Ok(TableCell::Absent) };
        let decoded = match shape {
            Some(shape) => shape.decode(bytes),
            None => TableCell::decode(value_type, bytes),
        };
        decoded.map_err(|failure| Failure::Backend(format!("the operating-point variable `{label}`: {failure}")))
    }
}
