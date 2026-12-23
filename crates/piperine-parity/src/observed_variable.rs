//! The operating-point variable of a twin a comparison reads (§21 rules 5 and 6): the named `let` a path below the top names,
//! as the host names it. The device library writes a `let` only when a host asked for it (`Ir::with_observed`), so a bench marks
//! the ones its comparison reads before it compiles the design, and reads each under the name the library lists it by.

use piperine_ir::{BodyId, Ir, Observable, ObservableScope, ValueType};

/// A named `let` of an instance of a design, an operating-point variable.
#[derive(Clone, Debug, PartialEq)]
pub struct ObservedVariable {
    /// The path of the instance.
    instance: String,
    /// The name the device library lists the `let` by: its own, or `analog.<name>` when it shadows an item of its module.
    name: String,
    /// The body that holds the `let`, and the place of the `let` among the body's observables.
    place: (BodyId, usize),
}

impl ObservedVariable {
    /// The variable `path` names in `ir`: `<instance>.<name>`, a `let` listed under its own name, or `<instance>.analog.<name>`,
    /// a `let` of the instance's `analog` block, one that shadows an item of the module included. A path that names no such
    /// `let`, or one that holds no `f64`, is refused by name.
    pub fn find(ir: &Ir, path: &str) -> Result<ObservedVariable, String> {
        let (owner, name) = path.rsplit_once('.').ok_or_else(|| format!("`{path}` names no variable of an instance"))?;
        let below_analog = owner.strip_suffix(Observable::ANALOG_COMPONENT).and_then(|instance| instance.strip_suffix('.'));
        let instance = below_analog.unwrap_or(owner);
        let body = ir.instance_at(instance).ok_or_else(|| format!("`{path}`: no instance `{instance}`"))?.body();
        let place = body.observables().iter().position(|listed| listed.name == name && if below_analog.is_some() { listed.scope == ObservableScope::Analog } else { !listed.shadowed });
        let place = place.ok_or_else(|| format!("`{path}`: `{instance}` lists no operating-point variable of that name"))?;
        let listed = &body.observables()[place];
        match ir.expression_type(listed.expression) {
            ValueType::F64 => Ok(ObservedVariable { instance: instance.to_string(), name: listed.host_name(), place: (body.id(), place) }),
            other => Err(format!("`{path}` holds a value of type {other:?}, which no contract compares")),
        }
    }

    /// The path of the instance.
    pub fn instance(&self) -> &str {
        &self.instance
    }

    /// The name the device library lists the variable by.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// `ir` with the variables `observed`, and no other, marked for the device library to write.
    pub fn mark(ir: Ir, observed: &[ObservedVariable]) -> Ir {
        if observed.is_empty() {
            return ir;
        }
        ir.with_observed(&observed.iter().map(|variable| variable.place).collect::<Vec<(BodyId, usize)>>())
    }

    /// The value `bytes` hold, the `f64` the device wrote; `None` when they are too few.
    pub fn value(bytes: &[u8]) -> Option<f64> {
        Some(f64::from_ne_bytes(bytes.get(..8)?.try_into().ok()?))
    }
}
