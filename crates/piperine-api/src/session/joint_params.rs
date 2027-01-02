//! `JointParams`: the params a session opens with, written together. The entries of a request, and the values of a point of a
//! batch after them, each go into one `HostWrite` in the order given; the device pins take the outcome in one write, and every
//! `where` of the design is judged once, on the values as they are then (Part VIII §23.1 rule 6). No order of the entries is
//! refused for a state it only passes through.

use piperine_ir::Ir;
use piperine_transpile::Compiled;

use super::{HostWrite, ParamTarget, ResolvedRequest, Session};
use crate::failure::Failure;
use crate::host_value::HostValue;
use crate::params::Params;
use crate::pins::PinPins;

/// The params of a request as they are read, one entry after another, before any pin is written.
pub(crate) struct JointParams<'a> {
    /// The design.
    ir: &'a Ir,
    /// The value of every param before the write.
    table: Params,
    /// What the entries so far give.
    write: HostWrite,
}

impl<'a> JointParams<'a> {
    /// No entry read: the values `ir` elaborated to, derived as `compiled` plans.
    pub(crate) fn of(ir: &'a Ir, compiled: &Compiled) -> JointParams<'a> {
        JointParams::over(ir, Params::with_plan(ir, compiled.derive_plan().clone()))
    }

    /// No entry read: the values of `table`.
    pub(crate) fn over(ir: &'a Ir, table: Params) -> JointParams<'a> {
        JointParams { ir, write: HostWrite::over(&table), table }
    }

    /// Reads the params of `request`, each in the order given.
    pub(crate) fn request(&mut self, request: &ResolvedRequest<'_>) -> Result<(), Failure> {
        for (target, value) in &request.params {
            Session::give_request(&mut self.write, self.ir, target, value)?;
        }
        Ok(())
    }

    /// Reads one value a host gives the param at `path`. `E0801` for a path of no param, `E0802` for a value the type of the
    /// param does not hold or a param that is not written.
    pub(crate) fn value(&mut self, path: &str, value: &HostValue) -> Result<(), Failure> {
        let target = ParamTarget::resolve(self.ir, self.ir.top().path(), path, Some(value))?;
        Session::refuse_kind(self.ir, self.write.table(), &target, value)?;
        Session::give_request(&mut self.write, self.ir, &target, value)
    }

    /// Writes every param to `pins` at once, with what `compiled` derives from them, and gives the table of what they are now.
    /// The refusals are those of [`HostWrite::commit`].
    pub(crate) fn commit(mut self, compiled: &Compiled, pins: &mut dyn PinPins) -> Result<Params, Failure> {
        self.write.commit(&mut self.table, compiled, pins)?;
        Ok(self.table)
    }
}
