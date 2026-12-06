//! The reference interpreter (feature `ir-interp`): an elaborated [`Ir`] run through the solver
//! by walking each body's `analog` block over dual numbers. It spawns no process and reads no
//! file; the solver meets it through shapes and `eval` only (abi.md). Module `interpreter` holds the
//! [`Interpreter`] and module `rejected` the [`Rejected`] error of an `Ir` that fails `check()`.
//!
//! The interpreter is the reference for the analog core (Q10): the oracle the generated code is
//! compared with, not a second implementation to keep fast. A form the analog core does not yet give
//! a meaning to is refused by name, with its origin, when the walk reaches it (`walk`), and a refusal
//! has no test of its own: the form's first implementation is what tests it.
//!
//! Module `composite` finds unsupported composite forms; `generics` finds generic instantiations;
//! `operators` finds unsupported analog operators; `param_types` and `widths` check parameter
//! types and number widths the interpreter cannot run. Module `device` provides the factory and
//! interpreted instances, and `dual` provides the forward-mode numbers used by `walk`.
//!
//! Data path: `BodyPlan` → `Interpreter` → `Interpreted` (a body the solver calls through the ABI), with an `Ir` that fails
//! `check()` refused as `Rejected`.

#![deny(missing_docs)]

/// Detection of unsupported composite forms.
mod composite;
/// Device factories and interpreted instances.
mod device;
mod dual;
/// Detection of unsupported generic instantiations.
mod generics;
mod interpreter;
/// Detection of unsupported analog operators.
mod operators;
/// Detection of unsupported parameter types.
mod param_types;
mod rejected;
/// Detection of unsupported number widths.
mod widths;
mod walk;

pub use device::{BodyFactory, Interpreted};
pub use dual::InterpreterDual;
pub use piperine_plan::BodyPlan;
pub use walk::{WalkValue, InterpreterWalk};
pub use interpreter::Interpreter;
pub use rejected::Rejected;
