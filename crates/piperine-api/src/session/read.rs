//! Reading a session: the value of any path at the instant the run is at, whether or not the run prints it.

use super::Session;
use crate::failure::Failure;
use crate::run_control::SessionCall;
use crate::table::TableCell;

impl Session {
    /// The value of `path`, any entry a run prints (a carrier, a param, a node, `i(<instance>)`), at the instant the session
    /// is at, as the cell a column of it holds. Before the run a param or a carrier has a value and a node has none.
    pub fn read(&self, path: &str) -> Result<TableCell, Failure> {
        let _ = path;
        self.admit(SessionCall::Read)?;
        Err(SessionCall::Read.not_written("T25"))
    }
}
