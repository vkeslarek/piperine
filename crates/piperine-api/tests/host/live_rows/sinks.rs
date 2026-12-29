//! The sink the cases watch a run with.

use piperine_api::{CancelToken, Record, RunSink, TableCell};

/// Keeps what a run hands, and cancels a token at a count of rows or of records.
#[derive(Default)]
pub struct Live {
    /// The column lists told.
    pub columns: Vec<Vec<String>>,
    /// The rows handed.
    pub rows: Vec<Vec<TableCell>>,
    /// The records handed.
    pub records: Vec<Record>,
    /// Cancels the token when the rows reach the count.
    pub stop_at_row: Option<(CancelToken, usize)>,
    /// Cancels the token when the records reach each count.
    pub stop_at_record: Option<(CancelToken, Vec<usize>)>,
}

impl RunSink for Live {
    fn record(&mut self, record: &Record) {
        self.records.push(record.clone());
        if let Some((token, counts)) = &self.stop_at_record
            && counts.contains(&self.records.len())
        {
            token.cancel();
        }
    }

    fn columns(&mut self, columns: &[String]) {
        self.columns.push(columns.to_vec());
    }

    fn row(&mut self, row: &[TableCell]) {
        self.rows.push(row.to_vec());
        if let Some((token, at)) = &self.stop_at_row
            && self.rows.len() == *at
        {
            token.cancel();
        }
    }
}
