//! `piperine-mcu limits`: the table of the stream `limits` of a run.

use std::path::Path;

/// The last record of each memory, as a row that says it is an estimate.
pub struct LimitsTable;

impl LimitsTable {
    /// The table of the records in the file `records`.
    pub fn of_records(_records: &Path) -> Result<String, String> {
        panic!("not built yet (mcu-toolkit T62): the table of limits")
    }
}
