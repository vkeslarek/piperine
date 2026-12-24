//! `Recorder`: the rows of a transient, made as the run goes. The
//! session hands it each accepted step; it keeps the rows the run prints and nothing of the
//! steps the solver took. A step is read through a closure over the step's own values, so the
//! recorder knows nothing of the solver.
//!
//! A discrete net is held, not sampled: the solver reports each change of a net as it commits
//! it (`Recorder::change`, before the step's call), so a row on the grid at `k*h` shows the net
//! as it was after the last instant at or before `k*h`, however many instants lay between two
//! analog steps. At every step the value the changes add up to must be the one the solver
//! reads; a difference is a change the solver did not report, and the run fails naming the net.
//! An array of carriers changes one element at a time (`CellChange`), and a param a net holds changes as any net.

mod cell_change;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use piperine_solver::prelude::{NetId, StepObserver, StepView};

use cell_change::CellChange;

use crate::failure::Failure;
use crate::probe::{Column, Probe};
use crate::session::observables::ObservablePath;
use crate::table::{TableCell, Table};
use crate::table_file::TableFile;

/// What a closure reads for one column of one step: its cell, `None` when the step holds no
/// value for it, a `Failure` when the value cannot be decoded.
pub(crate) type Read<'a> = dyn Fn(&Column) -> Result<Option<TableCell>, Failure> + 'a;

/// The print grid of a run: the multiples `k*h` of `h` from the first not before `from` to the
/// last not past `stop`, and what it holds while the run goes. The bounds and the slack are the
/// ones `Table::on_grid` computes, so the rows are the same bits.
struct RecorderGrid {
    step: f64,
    step_limit: u64,
    slack: f64,
    /// The next multiple to make a row for.
    multiple: u64,
    /// The previous step: its time and one cell per column. The only step held.
    prev: Option<(f64, Vec<TableCell>)>,
}

/// The changes of printed nets since the previous step, folded: of the changes of one column that reach the same
/// grid row only the latest is kept, and with no grid only the latest of the column. A change reaches the first row
/// whose time plus the slack is not before it, and every row after it until a later change of the column, so the
/// latest change at or before a row is all that row reads. A column therefore holds at most one change per grid
/// row still to be made, however many changes the run makes; a change of a whole array column holds at most one value per
/// element, so it is never larger than the row it makes.
struct PendingChanges {
    /// Per column: the changes not applied yet, oldest first, each with the first grid multiple it reaches.
    per_column: Vec<Vec<(u64, CellChange)>>,
    /// The columns that hold an entry.
    columns_with_changes: Vec<usize>,
}

impl PendingChanges {
    /// Room for `columns` columns.
    fn new(columns: usize) -> PendingChanges {
        PendingChanges { per_column: vec![Vec::new(); columns], columns_with_changes: Vec::new() }
    }

    /// The first multiple `k` of `step` with `k * step + slack` not before `time`: the first row the change reaches.
    fn first_row(time: f64, step: f64, slack: f64) -> u64 {
        let mut k = ((time - slack) / step).ceil().max(0.0) as u64;
        while (k as f64 * step + slack) < time {
            k += 1;
        }
        while k > 0 && (((k - 1) as f64) * step + slack) >= time {
            k -= 1;
        }
        k
    }

    /// The change `change` of `column` at `time`; `grid` is the step and the slack of the print grid, if the run has one.
    /// It joins the column's last change when that reaches the same row.
    fn push(&mut self, column: usize, time: f64, change: CellChange, grid: Option<(f64, f64)>) {
        let key = grid.map_or(0, |(step, slack)| PendingChanges::first_row(time, step, slack));
        let entries = &mut self.per_column[column];
        if entries.is_empty() {
            self.columns_with_changes.push(column);
        }
        match entries.last_mut() {
            Some(last) if last.0 == key => last.1.join(change),
            _ => entries.push((key, change)),
        }
    }

    /// Moves into `held`, oldest first, the changes of each column that reach the grid multiple `row` or an earlier one.
    fn apply_through(&mut self, row: u64, held: &mut [TableCell]) {
        for &column in &self.columns_with_changes {
            let entries = &mut self.per_column[column];
            let reached = entries.partition_point(|(key, _)| *key <= row);
            for (_, change) in entries.drain(..reached) {
                change.apply(&mut held[column]);
            }
        }
    }

    /// Moves into `held` every change of each column, oldest first, and empties the set.
    fn apply_all(&mut self, held: &mut [TableCell]) {
        for column in self.columns_with_changes.drain(..) {
            for (_, change) in self.per_column[column].drain(..) {
                change.apply(&mut held[column]);
            }
        }
    }

    /// Forgets every change.
    fn clear(&mut self) {
        for column in self.columns_with_changes.drain(..) {
            self.per_column[column].clear();
        }
    }
}

/// The rows of one transient, made step by step.
pub(crate) struct Recorder {
    columns: Vec<Column>,
    labels: Vec<String>,
    from: f64,
    grid: Option<RecorderGrid>,
    rows: Vec<Vec<TableCell>>,
    /// The columns of each printed net, by its path (a net printed twice is two columns).
    by_path: HashMap<String, Vec<usize>>,
    /// Each net column's value as the changes so far make it; a placeholder for a column that is no
    /// net.
    held: Vec<TableCell>,
    /// The changes of printed nets since the previous step, folded to the latest per column and row.
    changes: PendingChanges,
    /// Whether a step has been seen: the first seeds `held` from the net reader.
    started: bool,
    /// The rows already made whose time plus the slack is still past the last step: the index in
    /// `rows` and the time. A change that arrives with a time inside one's slack reaches it, so
    /// at most the rows of one slack window are held here.
    pending: Vec<(usize, f64)>,
    /// The file the rows go to as they are made, when the run names one: a row leaves `rows` once no late change can reach it.
    file: Option<TableFile>,
    /// How many rows were written to `file`: `rows` holds the ones after them, and a pending row is named by its place among all.
    flushed: usize,
    /// The first failure of the run: the recorder makes no row after it and `finish` reports it.
    failure: Option<Failure>,
    /// The time of the last step the observer saw: how far the run got, with or without an
    /// analog unknown to step.
    reached: Option<f64>,
}

impl Recorder {
    /// A recorder of `columns`, named `labels` (one each, in order), keeping the steps at or after
    /// `from`.
    pub(crate) fn new(columns: Vec<Column>, labels: Vec<String>, from: f64) -> Recorder {
        let mut by_path: HashMap<String, Vec<usize>> = HashMap::new();
        for (at, (column, label)) in columns.iter().zip(&labels).enumerate() {
            match column {
                Column::Net { .. } | Column::Param { .. } => by_path.entry(label.clone()).or_default().push(at),
                // a column showing one leaf of a net is still changed by the net's path
                Column::Shaped { path, .. } | Column::Array { path, .. } => by_path.entry(path.clone()).or_default().push(at),
                Column::Unknown { .. } | Column::Held { .. } | Column::Empty | Column::Variable { .. } => {}
            }
        }
        // every net column is seeded by the first step, and no other column reads `held`
        let held = vec![TableCell::Real(0.0); columns.len()];
        let columns_count = columns.len();
        Recorder { columns, labels, from, grid: None, rows: Vec::new(), file: None, flushed: 0, by_path, held, changes: PendingChanges::new(columns_count), started: false, pending: Vec::new(), failure: None, reached: None }
    }

    /// The paths of the printed nets: the only changes `change` takes.
    pub(crate) fn printed_paths(&self) -> Vec<String> {
        let mut paths: Vec<String> = self.by_path.keys().cloned().collect();
        paths.sort_unstable();
        paths
    }

    /// Whether `column` shows a net, whose value is made of its changes and never sampled at a step.
    fn follows_changes(column: &Column) -> bool {
        matches!(column, Column::Net { .. } | Column::Shaped { .. } | Column::Array { .. } | Column::Param { .. })
    }

    /// The columns of the net a change names by `path`, and the element that changed when the change is of one element of
    /// an array net, named `net[element]`; `None` for a net no column prints.
    fn changed_columns<'r>(by_path: &'r HashMap<String, Vec<usize>>, path: &str) -> Option<(&'r [usize], Option<usize>)> {
        if let Some(columns) = by_path.get(path) {
            return Some((columns.as_slice(), None));
        }
        let (net, element) = path.strip_suffix(']')?.rsplit_once('[')?;
        Some((by_path.get(net)?.as_slice(), Some(element.parse().ok()?)))
    }

    /// A change of the net at `path` to `bytes` at `time`, as the solver commits it. A path no
    /// column prints is not the recorder's.
    pub(crate) fn change(&mut self, path: &str, time: f64, bytes: &[u8]) {
        let Some((at, element)) = Recorder::changed_columns(&self.by_path, path) else { return };
        let slack = self.grid.as_ref().map_or(0.0, |grid| grid.slack);
        if self.failure.is_some() {
            return;
        }
        for &column in at {
            match CellChange::of(&self.columns[column], element, bytes) {
                Ok(None) => {}
                Ok(Some(change)) => {
                    Recorder::reach_pending(&mut self.rows, self.flushed, &self.pending, slack, column, time, &change);
                    self.changes.push(column, time, change, self.grid.as_ref().map(|grid| (grid.step, grid.slack)));
                }
                Err(failure) => {
                    self.failure = Some(failure);
                    return;
                }
            }
        }
    }

    /// A change at `time` reaches every row already made whose time plus the slack is not before
    /// it: the row shows the net as the last instant within rounding of it left it.
    fn reach_pending(rows: &mut [Vec<TableCell>], flushed: usize, pending: &[(usize, f64)], slack: f64, column: usize, time: f64, change: &CellChange) {
        for &(row, at) in pending {
            if time <= at + slack {
                change.clone().apply(&mut rows[row - flushed][column + 1]);
            }
        }
    }

    /// The recorder of a run with a print grid of step `h` up to `stop`: one row per multiple
    /// of `h` from the first not before `from`.
    pub(crate) fn with_grid(mut self, h: f64, stop: f64) -> Recorder {
        // the tolerance on k absorbs the rounding of `stop / h` and `from / h`
        let kmin = (self.from / h - 1e-9).ceil().max(0.0) as u64;
        let kmax = (stop / h + 1e-9).floor() as u64;
        self.grid = Some(RecorderGrid { step: h, step_limit: kmax, slack: 1e-9 * h, multiple: kmin, prev: None });
        self
    }

    /// The run ended at `end` (a `finish` before its `stop`): the grid has no multiple past it.
    pub(crate) fn end_at(&mut self, end: f64) {
        if let Some(grid) = self.grid.as_mut() {
            grid.step_limit = grid.step_limit.min((end / grid.step + 1e-9).floor() as u64);
        }
    }

    /// The time of the last step the observer saw; `None` before the first.
    pub(crate) fn reached(&self) -> Option<f64> {
        self.reached
    }

    /// One accepted step at `time`, its values read by `read`.
    pub(crate) fn step(&mut self, time: f64, read: &Read<'_>) {
        self.reached = Some(time);
        if self.failure.is_some() {
            return;
        }
        let cells = match self.cells(time, read) {
            Ok(cells) => cells,
            Err(failure) => {
                self.failure = Some(failure);
                return;
            }
        };
        if !self.started {
            // the start of a run: a net holds what the reader says (a restored run has no change
            // for it), and the changes of instants up to the start are in it
            self.started = true;
            self.changes.clear();
            for (held, (cell, column)) in self.held.iter_mut().zip(cells.iter().zip(&self.columns)) {
                if Recorder::follows_changes(column) {
                    *held = cell.clone();
                }
            }
        }
        if self.grid.is_some() {
            self.on_grid(time, &cells);
        } else if time >= self.from {
            self.rows.push(Recorder::row(time, cells.clone()));
        }
        self.settle(time, cells);
        self.write_settled_rows();
    }

    /// Whether every column holds one value in each cell, so a row can be written the moment it is made. A column of composite
    /// values names its leaf columns from the rows it holds, which only the whole table knows: such a table is written when the
    /// run ends.
    pub(crate) fn can_stream(&self) -> bool {
        self.columns.iter().all(|column| !matches!(column, Column::Array { .. } | Column::Shaped { leaf: None, .. }))
    }

    /// The recorder with the rows of the run written to `file` as they are made, and none kept: the header is the table's own.
    pub(crate) fn with_file(mut self, path: &std::path::Path) -> Result<Recorder, Failure> {
        let mut columns = vec!["time".to_string()];
        columns.extend(self.labels.iter().cloned());
        self.file = Some(TableFile::create(path, &columns)?);
        Ok(self)
    }

    /// Writes to the file, in order, the rows no late change can reach any more: those before the first pending row.
    fn write_settled_rows(&mut self) {
        let Some(file) = self.file.as_mut() else { return };
        if self.failure.is_some() {
            return;
        }
        let first_pending = self.pending.first().map_or(self.flushed + self.rows.len(), |(row, _)| *row);
        let settled = first_pending - self.flushed;
        for row in self.rows.drain(..settled) {
            if let Err(failure) = file.row(&row) {
                self.failure = Some(failure);
                return;
            }
        }
        self.flushed += settled;
    }

    /// The end of a step: every change of the step is applied, and each net the changes make
    /// must be the net the solver reads. Then the step is the previous one.
    fn settle(&mut self, time: f64, cells: Vec<TableCell>) {
        self.changes.apply_all(&mut self.held);
        for (at, column) in self.columns.iter().enumerate() {
            if Recorder::follows_changes(column) && !self.held[at].is_same(&cells[at]) {
                let (held, read) = (&self.held[at], &cells[at]);
                self.failure = Some(Failure::Backend(format!(
                    "the net `{}` changed without a change reaching the recorder: its changes make {held:?} at {time} and the solver reads {read:?}",
                    self.labels[at]
                )));
                return;
            }
        }
        if let Some(grid) = self.grid.as_mut() {
            grid.prev = Some((time, cells));
        }
    }

    /// Prepends the observation time to the recorded cells.
    fn row(time: f64, cells: Vec<TableCell>) -> Vec<TableCell> {
        let mut row = vec![TableCell::Real(time)];
        row.extend(cells);
        row
    }

    /// A step on the grid: a row for every pending multiple not past it. A multiple before the
    /// first step is no row; a node or a flow on an accepted step is that step's value and
    /// between two steps the linear interpolation of `Table::on_grid`, expression for
    /// expression; a net is its value after the last change at or before the multiple.
    fn on_grid(&mut self, time: f64, cells: &[TableCell]) {
        let Some(grid) = self.grid.as_ref() else { return };
        let (h, kmax, slack) = (grid.step, grid.step_limit, grid.slack);
        let mut k = grid.multiple;
        self.pending.retain(|(_, at)| at + slack > time);
        if grid.prev.is_none() {
            while k <= kmax && (k as f64 * h) < time {
                k += 1;
            }
        }
        while k <= kmax {
            let at = k as f64 * h;
            if at > time {
                break;
            }
            self.changes.apply_through(k, &mut self.held);
            let prev = self.grid.as_ref().and_then(|g| g.prev.as_ref());
            let values = cells.iter().enumerate().map(|(i, b)| match (&self.columns[i], prev) {
                (Column::Net { .. } | Column::Shaped { .. } | Column::Array { .. } | Column::Param { .. }, _) => self.held[i].clone(),
                // an operating-point variable is a real of the accepted solution, interpolated as an unknown is
                (Column::Unknown { .. } | Column::Variable { .. }, Some((t0, before))) if at != time => match (&before[i], b) {
                    (TableCell::Real(a), TableCell::Real(b)) => TableCell::Real(a + (b - a) * (at - t0) / (time - t0)),
                    (before, _) => before.clone(),
                },
                (Column::Held { held }, _) => held.cell_at(at),
                (Column::Unknown { .. } | Column::Empty | Column::Variable { .. }, _) => b.clone(),
            });
            let row = Recorder::row(at, values.collect());
            if at + slack > time {
                self.pending.push((self.flushed + self.rows.len(), at));
            }
            self.rows.push(row);
            k += 1;
        }
        if let Some(grid) = self.grid.as_mut() {
            grid.multiple = k;
        }
    }

    /// Every column's cell at the step at `time`.
    fn cells(&self, time: f64, read: &Read<'_>) -> Result<Vec<TableCell>, Failure> {
        self.columns
            .iter()
            .zip(&self.labels)
            .map(|(column, label)| read(column)?.ok_or_else(|| Failure::Backend(format!("the step at {time} holds no value for `{label}`"))))
            .collect()
    }

    /// The table of the run: the column `time`, then one per label; and, when its rows went to a file, how many: such a table holds no row.
    pub(crate) fn finish(mut self) -> Result<(Table, Option<u64>), Failure> {
        if let Some(failure) = self.failure {
            return Err(failure);
        }
        if let Some(RecorderGrid { step: h, step_limit: kmax, slack, multiple: k, prev: Some((last, cells)) }) = self.grid {
            // a multiple within rounding of the last step takes that step's values; one further
            // past is a run that stopped short
            for k in k..=kmax {
                let at = k as f64 * h;
                if at > last + slack {
                    return Err(Failure::Backend(format!("the print grid reaches {at}, past the last step of the run at {last}")));
                }
                self.rows.push(Recorder::row(at, cells.clone()));
            }
        }
        let mut written = None;
        if let Some(mut file) = self.file.take() {
            for row in self.rows.drain(..) {
                file.row(&row)?;
            }
            written = Some(file.finish()?);
        }
        let mut columns = vec!["time".to_string()];
        columns.extend(self.labels);
        Ok((Table { columns, rows: self.rows }, written))
    }
}

/// The solver's step observer of a run: each accepted step goes to the recorder, read through the
/// step's solution and net reader.
pub(crate) struct Tap(pub(crate) Rc<RefCell<Recorder>>);

impl StepObserver for Tap {
    fn step(&mut self, step: &StepView<'_>) {
        self.0.borrow_mut().step(step.time(), &|column| match column {
            Column::Unknown { index } => Ok(step.unknown(*index).map(TableCell::Real)),
            Column::Net { id, value_type: ty } => step.net(NetId(*id)).map(|bytes| TableCell::decode(ty, bytes)).transpose(),
            Column::Shaped { id, shape, leaf, .. } => step.net_bytes(NetId(*id)).map(|bytes| Probe::shown(shape, leaf.as_deref(), &bytes)).transpose(),
            Column::Array { id, shape, leaf, .. } => step.net_bytes(NetId(*id)).map(|bytes| Probe::shown(shape, leaf.as_deref(), &bytes)).transpose(),
            Column::Param { id, value_type: ty } => step.net(NetId(*id)).map(|bytes| TableCell::decode_param(ty, bytes)).transpose(),
            Column::Held { held } => Ok(Some(held.cell_at(step.time()))),
            Column::Empty => Ok(Some(Probe::empty_array())),
            Column::Variable { instance, name, value_type, shape } => {
                step.operating_point_variable(instance, name).map(|bytes| ObservablePath::cell(&format!("{instance}.{name}"), value_type, shape.as_ref(), bytes)).transpose()
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use piperine_ir::ValueType;
    use piperine_plan::CarrierLayout;

    use super::*;
    use crate::composite::{CellShape, CompositeCell};

    /// A column of a recorded table: an analog unknown or a net.
    struct ColumnSample;

    impl ColumnSample {
        fn unknown(index: usize) -> Column {
            Column::Unknown { index }
        }

        fn net(id: u32, ty: ValueType) -> Column {
            Column::Net { id, value_type: ty }
        }

        /// The net `T.r`, an array of `length` carriers of shape `part`: whole, or its one `leaf`.
        fn array(id: u32, part: CellShape, length: usize, leaf: Option<&str>) -> Column {
            Column::Array { id, path: "T.r".into(), shape: CellShape::Array(Box::new(part), length), leaf: leaf.map(String::from) }
        }
    }

    /// The cells the solver would hold at one step, read by column.
    struct SolverReading;

    impl SolverReading {
        /// The step whose solution is `solution`, read by index.
        fn solution(solution: &[f64]) -> impl Fn(&Column) -> Result<Option<TableCell>, Failure> + '_ {
            move |column| match column {
                Column::Unknown { index } => Ok(solution.get(*index).map(|v| TableCell::Real(*v))),
                Column::Net { .. } | Column::Shaped { .. } | Column::Param { .. } | Column::Held { .. } | Column::Array { .. } | Column::Empty | Column::Variable { .. } => Ok(None),
            }
        }

        /// One analog unknown and the nets, read as the cells the solver would hold at the step.
        fn reading<'a>(v: f64, nets: &'a [TableCell]) -> impl Fn(&Column) -> Result<Option<TableCell>, Failure> + 'a {
            move |column| match column {
                Column::Unknown { .. } => Ok(Some(TableCell::Real(v))),
                Column::Net { id, .. } | Column::Shaped { id, .. } | Column::Param { id, .. } | Column::Array { id, .. } => Ok(nets.get(*id as usize).cloned()),
                Column::Held { held } => Ok(Some(held.cell_at(0.0))),
                Column::Empty => Ok(Some(Probe::empty_array())),
                Column::Variable { .. } => Ok(None),
            }
        }
    }

    /// A recorder over accepted steps, on a grid or off it.
    struct RecorderBuild;

    impl RecorderBuild {
        /// A run of one node column over `steps`, on a grid of `h` to `stop` from `from`, fed step by
        /// step.
        fn gridded(steps: &[(f64, f64)], h: f64, from: f64, stop: f64) -> Recorder {
            let mut recorder = Recorder::new(vec![ColumnSample::unknown(0)], vec!["v".into()], from).with_grid(h, stop);
            for (t, v) in steps {
                recorder.step(*t, &SolverReading::solution(&[*v]));
            }
            recorder
        }

        /// Irregular accepted steps from 0 to 1, values that no line fits.
        fn irregular() -> Vec<(f64, f64)> {
            let mut state = 0x2545_f491_4f6c_dd1d_u64;
            let mut time = 0.0;
            let mut steps = vec![(0.0, 0.0)];
            while time < 1.0 {
                state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                time = (time + 0.003 + (state >> 40) as f64 / (1u64 << 24) as f64 * 0.04).min(1.0);
                steps.push((time, (time * 7.3).sin() + time * time));
            }
            steps
        }

        // -- discrete nets -----------------------------------------------------------------------

        /// A recorder of `v` and the net `q` of type `ty`, on a grid of `h` to `stop`.
        fn with_net(ty: &ValueType, h: f64, stop: f64) -> Recorder {
            Recorder::new(vec![ColumnSample::unknown(0), ColumnSample::net(0, ty.clone())], vec!["v".into(), "T.q".into()], 0.0).with_grid(h, stop)
        }
    }

    /// A recorded table and what is read back out of it: its times, its net cells and the bytes of a cell.
    struct RecordedTable;

    impl RecordedTable {
        fn times(table: &Table) -> Vec<f64> {
            table.rows.iter().map(|r| if let TableCell::Real(t) = r[0] { t } else { panic!("a time") }).collect()
        }

        fn cells(table: &Table) -> Vec<TableCell> {
            table.rows.iter().map(|r| r[2].clone()).collect()
        }

        /// The bytes of `cell` as a carrier of `ty` holds them: the value at its offset.
        fn bytes(ty: &ValueType, cell: &TableCell) -> Vec<u8> {
            let layout = CarrierLayout::of(ty).expect("a carrier");
            let field = layout.fields.get(0).expect("a field");
            let mut out = vec![0u8; layout.size as usize];
            let at = field.offset as usize;
            match cell {
                TableCell::Bool(v) => out[at] = u8::from(*v),
                TableCell::Real(v) => out[at..at + 8].copy_from_slice(&v.to_le_bytes()),
                TableCell::Integer(v) => out[at..at + 4].copy_from_slice(&(*v as i32).to_le_bytes()),
                TableCell::Float(v) => out[at..at + v.format.bytes()].copy_from_slice(&v.to_bytes()),
                TableCell::Text(_) | TableCell::Composite(_) | TableCell::Wide(_) | TableCell::Absent => panic!("no scalar net of this test holds text, a composite, a wide integer or an absent cell"),
            }
            out
        }
    }

    #[test]
    fn the_recorder_reports_the_time_of_the_last_step_it_saw() {
        // HII-17 AC 3 (CLI-05 AC 11): how far a run got is its last observed step, `None` before one
        let mut recorder = Recorder::new(vec![ColumnSample::unknown(0)], vec!["a".into()], 0.0);
        assert_eq!(recorder.reached(), None);
        recorder.step(0.0, &SolverReading::solution(&[1.0]));
        recorder.step(2e-6, &SolverReading::solution(&[1.0]));
        assert_eq!(recorder.reached(), Some(2e-6));
    }

    #[test]
    fn without_a_grid_each_step_at_or_after_from_is_a_row() {
        // LR-03 AC 1: every step from `from` on is a row: the time and each column's cell
        let mut recorder = Recorder::new(vec![ColumnSample::unknown(1), ColumnSample::unknown(0)], vec!["b".into(), "a".into()], 0.0);
        for (t, a, b) in [(0.0, 1.0, 10.0), (0.4, 2.0, 20.0), (1.0, 3.0, 30.0)] {
            recorder.step(t, &SolverReading::solution(&[a, b]));
        }
        let table = recorder.finish().map(|(table, _)| table).expect("table");
        assert_eq!(table.columns, ["time", "b", "a"]);
        assert_eq!(table.rows, [
            vec![TableCell::Real(0.0), TableCell::Real(10.0), TableCell::Real(1.0)],
            vec![TableCell::Real(0.4), TableCell::Real(20.0), TableCell::Real(2.0)],
            vec![TableCell::Real(1.0), TableCell::Real(30.0), TableCell::Real(3.0)],
        ]);
    }

    #[test]
    fn a_from_past_the_start_drops_the_start_row() {
        // LR-03 AC 2: a step before `from` is no row; a step at `from` is
        let mut recorder = Recorder::new(vec![ColumnSample::unknown(0)], vec!["a".into()], 0.4);
        for (t, a) in [(0.0, 1.0), (0.3, 2.0), (0.4, 3.0), (0.9, 4.0)] {
            recorder.step(t, &SolverReading::solution(&[a]));
        }
        let table = recorder.finish().map(|(table, _)| table).expect("table");
        assert_eq!(RecordedTable::times(&table), [0.4, 0.9]);
        assert_eq!(table.rows[0][1], TableCell::Real(3.0));
    }

    #[test]
    fn a_signal_named_twice_gives_two_equal_columns() {
        // spec edge 3: a signal printed twice is two columns holding the same values
        let mut recorder = Recorder::new(vec![ColumnSample::unknown(0), ColumnSample::unknown(0)], vec!["a".into(), "a".into()], 0.0);
        recorder.step(0.0, &SolverReading::solution(&[5.0]));
        recorder.step(1.0, &SolverReading::solution(&[6.0]));
        let table = recorder.finish().map(|(table, _)| table).expect("table");
        assert_eq!(table.columns, ["time", "a", "a"]);
        for row in &table.rows {
            assert_eq!(row[1], row[2]);
        }
    }

    #[test]
    fn a_column_that_reads_nothing_fails_naming_it() {
        // LR-03 AC 3: a column a step holds no value for is a failure naming its label, never a
        // zero or a skipped cell
        let mut recorder = Recorder::new(vec![ColumnSample::unknown(0), ColumnSample::unknown(7)], vec!["a".into(), "ghost".into()], 0.0);
        recorder.step(0.0, &SolverReading::solution(&[1.0]));
        match recorder.finish().map(|(table, _)| table) {
            Err(Failure::Backend(message)) => assert!(message.contains("`ghost`"), "{message}"),
            other => panic!("a Failure naming ghost, found {other:?}"),
        }
    }

    #[test]
    fn grid_rows_run_from_the_first_multiple_not_before_from_to_stop() {
        // LR-05 AC 1: 0.5 on a grid from 0.6 to 2.0: the multiples 1.0, 1.5 and 2.0
        let steps = [(0.0, 0.0), (0.7, 7.0), (1.3, 13.0), (2.0, 20.0)];
        let table = RecorderBuild::gridded(&steps, 0.5, 0.6, 2.0).finish().map(|(table, _)| table).expect("table");
        assert_eq!(RecordedTable::times(&table), [1.0, 1.5, 2.0]);
        // a `from` that is a multiple keeps it
        assert_eq!(RecordedTable::times(&RecorderBuild::gridded(&steps, 0.5, 1.0, 2.0).finish().map(|(table, _)| table).expect("table")), [1.0, 1.5, 2.0]);
    }

    #[test]
    fn a_real_column_is_bit_equal_to_on_grid() {
        // LR-06 AC 1: the recorder's rows are the rows `on_grid` makes of the table of every step,
        // compared by bits, with and without `from`, for grids that miss and hit the steps
        let steps = RecorderBuild::irregular();
        let all = Table {
            columns: vec!["time".into(), "v".into()],
            rows: steps.iter().map(|(t, v)| vec![TableCell::Real(*t), TableCell::Real(*v)]).collect(),
        };
        for (h, from) in [(0.01, 0.0), (0.0137, 0.0), (0.01, 0.25), (0.0137, 0.3331), (0.1, 0.0), (0.25, 0.2)] {
            let expected = all.on_grid(h, from, 1.0).unwrap_or_else(|f| panic!("{f}"));
            let table = RecorderBuild::gridded(&steps, h, from, 1.0).finish().map(|(table, _)| table).unwrap_or_else(|f| panic!("{f}"));
            assert_eq!(table.rows.len(), expected.rows.len(), "h {h} from {from}");
            for (row, want) in table.rows.iter().zip(&expected.rows) {
                for (cell, want) in row.iter().zip(want) {
                    let (TableCell::Real(a), TableCell::Real(b)) = (cell, want) else { panic!("reals") };
                    assert_eq!(a.to_bits(), b.to_bits(), "h {h} from {from}: {a} against {b}");
                }
            }
        }
    }

    #[test]
    fn a_row_on_an_accepted_step_takes_its_value() {
        // LR-06 AC 2: a multiple that is a step's time is that step's value, not an
        // interpolation (1/3 + (0.9 - 1/3) is 0.8999999999999999, not 0.9)
        let a = 1.0 / 3.0;
        assert_ne!(a + (0.9 - a), 0.9, "the interpolation would differ from the value");
        let table = RecorderBuild::gridded(&[(0.0, 0.0), (0.25, a), (0.5, 0.9)], 0.5, 0.0, 0.5).finish().map(|(table, _)| table).expect("table");
        assert_eq!(table.rows[1], vec![TableCell::Real(0.5), TableCell::Real(0.9)]);
    }

    #[test]
    fn each_grid_row_is_made_when_its_step_arrives() {
        // LR-04 AC 1, LR-05 AC 2: after each step the rows are the multiples up to it, and the
        // recorder holds one step, the previous
        let mut recorder = Recorder::new(vec![ColumnSample::unknown(0)], vec!["v".into()], 0.0).with_grid(0.5, 2.0);
        let mut counts = Vec::new();
        for (t, v) in [(0.0, 0.0), (0.3, 3.0), (1.2, 12.0), (1.4, 14.0), (2.0, 20.0)] {
            recorder.step(t, &SolverReading::solution(&[v]));
            let held = recorder.grid.as_ref().and_then(|g| g.prev.as_ref()).map(|(t, cells)| (*t, cells.len()));
            assert_eq!(held, Some((t, 1)), "the step just taken is the one held");
            counts.push(recorder.rows.len());
        }
        // 0.0 at once; none at 0.3; 0.5 and 1.0 at 1.2; none at 1.4; 1.5 and 2.0 at 2.0
        assert_eq!(counts, [1, 1, 3, 3, 5]);
    }

    #[test]
    fn a_row_within_rounding_of_the_last_step_takes_its_values() {
        // LR-05 AC 5: a multiple a hair past the last step (within 1e-9 of the step) is a row of
        // the last step's values; the run's last step is 0.3 less a rounding
        let last = 0.3 - 1e-12;
        let table = RecorderBuild::gridded(&[(0.0, 0.0), (0.1, 1.0), (last, 3.0)], 0.1, 0.0, 0.3).finish().map(|(table, _)| table).expect("table");
        assert_eq!(RecordedTable::times(&table).len(), 4, "0, 0.1, 0.2 and 3 * 0.1");
        assert_eq!(table.rows[3][1], TableCell::Real(3.0));
    }

    #[test]
    fn a_row_past_the_last_step_fails() {
        // LR-05 AC 6: a multiple further past the last step than rounding is a failure with
        // `on_grid`'s message, never a row held past the run's end
        match RecorderBuild::gridded(&[(0.0, 0.0), (1.0, 1.0)], 0.5, 0.0, 2.0).finish().map(|(table, _)| table) {
            Err(Failure::Backend(message)) => assert!(message.contains("the print grid reaches 1.5, past the last step of the run at 1"), "{message}"),
            other => panic!("a failure, found {other:?}"),
        }
    }

    #[test]
    fn a_print_step_past_stop_gives_the_row_at_zero() {
        // edge case: a print step greater than stop gives the one row at 0
        let table = RecorderBuild::gridded(&[(0.0, 4.0), (1.0, 8.0), (2.5, 9.0)], 10.0, 0.0, 2.5).finish().map(|(table, _)| table).expect("table");
        assert_eq!(table.rows, [vec![TableCell::Real(0.0), TableCell::Real(4.0)]]);
    }

    #[test]
    fn a_discrete_column_holds_the_value_after_the_last_instant() {
        // LR-05 AC 4: at 0.5 the net is what the last instant at or before 0.5 left, though two
        // instants between the analog steps changed it; at 1.0 it is the change at 0.9
        let ty = ValueType::Bool;
        let mut recorder = RecorderBuild::with_net(&ty, 0.5, 1.5);
        recorder.step(0.0, &SolverReading::reading(0.0, &[TableCell::Bool(false)]));
        for (time, value) in [(0.4, true), (0.4, false), (0.9, true)] {
            recorder.change("T.q", time, &RecordedTable::bytes(&ty, &TableCell::Bool(value)));
        }
        recorder.step(1.5, &SolverReading::reading(0.0, &[TableCell::Bool(true)]));
        let table = recorder.finish().map(|(table, _)| table).expect("table");
        assert_eq!(RecordedTable::cells(&table), [TableCell::Bool(false), TableCell::Bool(false), TableCell::Bool(true), TableCell::Bool(true)]);
    }

    #[test]
    fn a_change_between_two_steps_reaches_the_rows_after_it() {
        // LR-05 AC 4: a change at 0.5 between the steps at 0 and 1 is in the rows from 0.5 on
        // (a row at the instant of the change shows it) and not in 0.25
        let ty = ValueType::Bool;
        let mut recorder = RecorderBuild::with_net(&ty, 0.25, 1.0);
        recorder.step(0.0, &SolverReading::reading(0.0, &[TableCell::Bool(false)]));
        recorder.change("T.q", 0.5, &RecordedTable::bytes(&ty, &TableCell::Bool(true)));
        recorder.step(1.0, &SolverReading::reading(0.0, &[TableCell::Bool(true)]));
        let table = recorder.finish().map(|(table, _)| table).expect("table");
        let want = [false, false, true, true, true].map(TableCell::Bool);
        assert_eq!(RecordedTable::cells(&table), want);
    }

    #[test]
    fn a_discrete_column_that_changes_only_at_steps_equals_on_grid() {
        // LR-06 AC 3: when a net changes only at accepted steps, the held column is the column
        // `on_grid` makes of the table of every step, for a bool and an integer
        let steps = RecorderBuild::irregular();
        for ty in [ValueType::Bool, ValueType::Integer(32)] {
            let cell = |n: usize| if ty == ValueType::Bool { TableCell::Bool(n / 7 % 2 == 1) } else { TableCell::Integer((n / 7) as i128) };
            let all = Table {
                columns: vec!["time".into(), "v".into(), "T.q".into()],
                rows: steps.iter().enumerate().map(|(n, (t, v))| vec![TableCell::Real(*t), TableCell::Real(*v), cell(n)]).collect(),
            };
            for (h, from) in [(0.01, 0.0), (0.0137, 0.3331), (0.25, 0.2)] {
                let mut recorder = Recorder::new(vec![ColumnSample::unknown(0), ColumnSample::net(0, ty.clone())], vec!["v".into(), "T.q".into()], from).with_grid(h, 1.0);
                for (n, (t, v)) in steps.iter().enumerate() {
                    // the solver reports a change when it commits it, before the step's call
                    if n == 0 || cell(n) != cell(n - 1) {
                        recorder.change("T.q", *t, &RecordedTable::bytes(&ty, &cell(n)));
                    }
                    recorder.step(*t, &SolverReading::reading(*v, &[cell(n)]));
                }
                let want = all.on_grid(h, from, 1.0).unwrap_or_else(|f| panic!("{f}"));
                let got = recorder.finish().map(|(table, _)| table).unwrap_or_else(|f| panic!("{f}"));
                assert_eq!(got.rows.len(), want.rows.len(), "{ty} h {h}");
                for (row, want) in got.rows.iter().zip(&want.rows) {
                    assert_eq!(row[0], want[0], "{ty} h {h}");
                    assert_eq!(row[2], want[2], "{ty} h {h} at {:?}", row[0]);
                }
            }
        }
    }

    #[test]
    fn a_change_within_rounding_of_a_row_counts_at_it() {
        // LR-05 AC 5: a change 1e-10 past the multiple 0.5 (slack 5e-10) is at it; one 1e-6 past
        // is after it
        let ty = ValueType::Bool;
        for (late, at_row) in [(1e-10, true), (1e-6, false)] {
            let mut recorder = RecorderBuild::with_net(&ty, 0.5, 1.0);
            recorder.step(0.0, &SolverReading::reading(0.0, &[TableCell::Bool(false)]));
            recorder.change("T.q", 0.5 + late, &RecordedTable::bytes(&ty, &TableCell::Bool(true)));
            recorder.step(1.0, &SolverReading::reading(0.0, &[TableCell::Bool(true)]));
            let table = recorder.finish().map(|(table, _)| table).expect("table");
            assert_eq!(RecordedTable::cells(&table)[1], TableCell::Bool(at_row), "a change {late} past the row");
            assert_eq!(RecordedTable::cells(&table)[2], TableCell::Bool(true));
        }
    }

    #[test]
    fn a_change_within_rounding_after_a_row_already_made_reaches_it() {
        // LR-05 AC 5 (verification F1): steps at 0, 0.5, 1.0 on the grid 0.5; the row at 0.5 is
        // made at the step at 0.5, and the change 1e-10 past it (slack 5e-10) arrives after; the
        // row shows the changed value and its analog cell stays the step's own
        let ty = ValueType::Bool;
        let mut recorder = RecorderBuild::with_net(&ty, 0.5, 1.0);
        recorder.step(0.0, &SolverReading::reading(1.0, &[TableCell::Bool(false)]));
        recorder.step(0.5, &SolverReading::reading(2.0, &[TableCell::Bool(false)]));
        recorder.change("T.q", 0.5 + 1e-10, &RecordedTable::bytes(&ty, &TableCell::Bool(true)));
        recorder.step(1.0, &SolverReading::reading(4.0, &[TableCell::Bool(true)]));
        let table = recorder.finish().map(|(table, _)| table).expect("table");
        assert_eq!(RecordedTable::cells(&table), [TableCell::Bool(false), TableCell::Bool(true), TableCell::Bool(true)]);
        let v: Vec<TableCell> = table.rows.iter().map(|r| r[1].clone()).collect();
        assert_eq!(v, [TableCell::Real(1.0), TableCell::Real(2.0), TableCell::Real(4.0)]);
    }

    #[test]
    fn several_changes_and_steps_within_the_slack_of_a_made_row_all_reach_it() {
        // F1: the row at 0.5 stays pending through a second step 2e-10 past it, then two changes
        // arrive (the last wins); a change 1e-6 past the row, beyond its slack, is not the row's.
        // A second net column is updated beside the first
        let ty = ValueType::Bool;
        let columns = vec![ColumnSample::unknown(0), ColumnSample::net(0, ty.clone()), ColumnSample::net(1, ty.clone())];
        let labels = vec!["v".into(), "T.q".into(), "T.r".into()];
        let mut recorder = Recorder::new(columns, labels, 0.0).with_grid(0.5, 1.0);
        let off = [TableCell::Bool(false), TableCell::Bool(false)];
        recorder.step(0.0, &SolverReading::reading(1.0, &off));
        recorder.step(0.5, &SolverReading::reading(2.0, &off));
        recorder.step(0.5 + 2e-10, &SolverReading::reading(2.0, &off));
        recorder.change("T.q", 0.5 + 3e-10, &RecordedTable::bytes(&ty, &TableCell::Bool(true)));
        recorder.change("T.r", 0.5 + 3e-10, &RecordedTable::bytes(&ty, &TableCell::Bool(true)));
        recorder.change("T.q", 0.5 + 4e-10, &RecordedTable::bytes(&ty, &TableCell::Bool(false)));
        recorder.change("T.r", 0.5 + 1e-6, &RecordedTable::bytes(&ty, &TableCell::Bool(false)));
        recorder.step(1.0, &SolverReading::reading(4.0, &[TableCell::Bool(false), TableCell::Bool(false)]));
        let table = recorder.finish().map(|(table, _)| table).expect("table");
        let col = |at: usize| table.rows.iter().map(|r| r[at].clone()).collect::<Vec<_>>();
        assert_eq!(col(2), [TableCell::Bool(false), TableCell::Bool(false), TableCell::Bool(false)]);
        assert_eq!(col(3), [TableCell::Bool(false), TableCell::Bool(true), TableCell::Bool(false)]);
        assert_eq!(col(1), [TableCell::Real(1.0), TableCell::Real(2.0), TableCell::Real(4.0)]);
    }

    #[test]
    fn a_real_typed_net_is_held_not_interpolated() {
        // LR-05 AC 4: a net of type f64 holds its last value; only a node or a flow is
        // interpolated
        let ty = ValueType::F64;
        let mut recorder = RecorderBuild::with_net(&ty, 0.5, 1.0);
        recorder.step(0.0, &SolverReading::reading(0.0, &[TableCell::Real(1.0)]));
        recorder.change("T.q", 1.0, &RecordedTable::bytes(&ty, &TableCell::Real(5.0)));
        recorder.step(1.0, &SolverReading::reading(0.0, &[TableCell::Real(5.0)]));
        let table = recorder.finish().map(|(table, _)| table).expect("table");
        assert_eq!(RecordedTable::cells(&table), [TableCell::Real(1.0), TableCell::Real(1.0), TableCell::Real(5.0)]);
    }

    #[test]
    fn a_zero_net_value_is_a_value() {
        // LR-05 with the explicit model: a net's bytes are its value, so all-zero bytes are `false`,
        // at the start and after a change
        let ty = ValueType::Bool;
        let mut recorder = RecorderBuild::with_net(&ty, 0.5, 1.0);
        recorder.step(0.0, &SolverReading::reading(0.0, &[TableCell::Bool(false)]));
        recorder.change("T.q", 0.5, &RecordedTable::bytes(&ty, &TableCell::Bool(true)));
        recorder.change("T.q", 0.75, &RecordedTable::bytes(&ty, &TableCell::Bool(false)));
        recorder.step(1.0, &SolverReading::reading(0.0, &[TableCell::Bool(false)]));
        let table = recorder.finish().map(|(table, _)| table).expect("table");
        assert_eq!(RecordedTable::cells(&table), [TableCell::Bool(false), TableCell::Bool(true), TableCell::Bool(false)]);
    }

    #[test]
    fn a_net_that_changed_unobserved_fails_naming_it() {
        // LR-06 AC 4: the reader says true at the step and no change reached the recorder: the
        // run fails naming the net and the time, never taking the reader's value
        let ty = ValueType::Bool;
        for grid in [true, false] {
            let mut recorder = Recorder::new(vec![ColumnSample::unknown(0), ColumnSample::net(0, ty.clone())], vec!["v".into(), "T.q".into()], 0.0);
            if grid {
                recorder = recorder.with_grid(0.5, 1.0);
            }
            recorder.step(0.0, &SolverReading::reading(0.0, &[TableCell::Bool(false)]));
            recorder.step(1.0, &SolverReading::reading(0.0, &[TableCell::Bool(true)]));
            match recorder.finish().map(|(table, _)| table) {
                Err(Failure::Backend(message)) => assert!(message.contains("`T.q`") && message.contains("at 1"), "{message}"),
                other => panic!("a failure naming the net, found {other:?}"),
            }
        }
    }

    #[test]
    fn a_resumed_run_seeds_its_nets_from_the_reader() {
        // contract.md point 2: a run restored from a state has no change for the nets it holds;
        // the first step is what the reader says, and the changes after it add up from there
        let ty = ValueType::Bool;
        let mut recorder = RecorderBuild::with_net(&ty, 0.5, 1.0);
        recorder.step(0.0, &SolverReading::reading(0.0, &[TableCell::Bool(true)]));
        recorder.change("T.q", 0.75, &RecordedTable::bytes(&ty, &TableCell::Bool(false)));
        recorder.step(1.0, &SolverReading::reading(0.0, &[TableCell::Bool(false)]));
        let table = recorder.finish().map(|(table, _)| table).expect("table");
        assert_eq!(RecordedTable::cells(&table), [TableCell::Bool(true), TableCell::Bool(true), TableCell::Bool(false)]);
    }

    #[test]
    fn the_recorder_holds_one_change_per_column_and_pending_row() {
        // DP-31: a net that changes 999 times between two steps leaves one change per grid row it reaches, and with no
        // grid one change in all
        let ty = ValueType::Bool;
        let mut gridded = RecorderBuild::with_net(&ty, 0.25, 1.0);
        let mut bare = Recorder::new(vec![ColumnSample::unknown(0), ColumnSample::net(0, ty.clone())], vec!["v".into(), "T.q".into()], 0.0);
        for recorder in [&mut gridded, &mut bare] {
            recorder.step(0.0, &SolverReading::reading(0.0, &[TableCell::Bool(false)]));
            for i in 1..1000 {
                recorder.change("T.q", i as f64 * 0.001, &RecordedTable::bytes(&ty, &TableCell::Bool(i % 2 == 1)));
            }
        }
        assert!(gridded.changes.per_column[1].len() <= 5, "one change per grid row 0 to 4, held {}", gridded.changes.per_column[1].len());
        assert_eq!(bare.changes.per_column[1].len(), 1, "with no grid the latest change of the column");
    }

    #[test]
    fn a_net_that_changes_many_times_between_rows_prints_the_rows_of_today() {
        // DP-31: the rows of a net that changes 999 times between two steps are the last change at or before each row
        // time (plus the slack), on a grid and without one
        let ty = ValueType::Bool;
        let value = |i: usize| TableCell::Bool(i % 3 == 1);
        let mut gridded = RecorderBuild::with_net(&ty, 0.25, 1.0);
        let mut bare = Recorder::new(vec![ColumnSample::unknown(0), ColumnSample::net(0, ty.clone())], vec!["v".into(), "T.q".into()], 0.0);
        for recorder in [&mut gridded, &mut bare] {
            recorder.step(0.0, &SolverReading::reading(0.0, &[TableCell::Bool(false)]));
            for i in 1..1000 {
                recorder.change("T.q", i as f64 * 0.001, &RecordedTable::bytes(&ty, &value(i)));
            }
            recorder.step(1.0, &SolverReading::reading(0.0, &[value(999)]));
        }
        let table = gridded.finish().map(|(table, _)| table).expect("table");
        let slack = 1e-9 * 0.25;
        let want: Vec<TableCell> = (0..=4)
            .map(|k| {
                let at = k as f64 * 0.25;
                (1..1000).rev().find(|i| *i as f64 * 0.001 <= at + slack).map_or(TableCell::Bool(false), value)
            })
            .collect();
        assert_eq!(RecordedTable::cells(&table), want);
        let table = bare.finish().map(|(table, _)| table).expect("table");
        assert_eq!(RecordedTable::cells(&table), [TableCell::Bool(false), value(999)], "one row per step, the last change at the second");
    }

    /// The array net `T.r` of two bytes, shown whole and by each element beside the net `T.q`, which changes with element 0.
    struct ArrayRun;

    impl ArrayRun {
        /// The recorder of `T.q`, `T.r[0]`, `T.r[1]` and `T.r`.
        fn recorder() -> Recorder {
            let byte = || CellShape::Scalar(ValueType::UnsignedInteger(8));
            let columns = vec![
                ColumnSample::net(0, ValueType::UnsignedInteger(8)),
                ColumnSample::array(1, byte(), 2, Some("[0]")),
                ColumnSample::array(2, byte(), 2, Some("[1]")),
                ColumnSample::array(3, byte(), 2, None),
            ];
            Recorder::new(columns, ["T.q", "T.r[0]", "T.r[1]", "T.r"].map(String::from).to_vec(), 0.0)
        }

        /// The cells of the four columns while the elements are `first` and `second`.
        fn cells(first: i128, second: i128) -> [TableCell; 4] {
            let [a, b] = [first, second].map(TableCell::Integer);
            [a.clone(), a.clone(), b.clone(), TableCell::Composite(Box::new(CompositeCell::Array(vec![CompositeCell::Scalar(a), CompositeCell::Scalar(b)])))]
        }

        /// The steps at 0 and 1 of `recorder`: element 0 is 5 at 0.3, element 1 is 6 at 0.6, element 0 is 7 at 0.9.
        fn feed(recorder: &mut Recorder) {
            recorder.step(0.0, &SolverReading::reading(0.0, &ArrayRun::cells(1, 2)));
            for (net, time, value) in [("T.q", 0.3, 5), ("T.r[0]", 0.3, 5), ("T.r[1]", 0.6, 6), ("T.q", 0.9, 7), ("T.r[0]", 0.9, 7)] {
                recorder.change(net, time, &[value]);
            }
            recorder.step(1.0, &SolverReading::reading(0.0, &ArrayRun::cells(7, 6)));
        }

        /// The rows of `recorder` without the time.
        fn rows(recorder: Recorder) -> Vec<Vec<TableCell>> {
            let (table, _) = recorder.finish().unwrap_or_else(|f| panic!("{f}"));
            table.rows.into_iter().map(|row| row[1..].to_vec()).collect()
        }
    }

    #[test]
    fn an_element_of_an_array_net_is_held_as_a_net_of_one_carrier_is() {
        // LR-05 AC 4: between the steps at 0 and 1 the rows at 0.25, 0.5 and 0.75 show the elements after the last change
        // at or before them, (1, 2), (5, 2) and (5, 6), never the (7, 6) the step at 1 reads; the net `T.q` is the witness
        let mut recorder = ArrayRun::recorder().with_grid(0.25, 1.0);
        ArrayRun::feed(&mut recorder);
        let want = [(1, 2), (1, 2), (5, 2), (5, 6), (7, 6)].map(|(first, second)| ArrayRun::cells(first, second).to_vec());
        assert_eq!(ArrayRun::rows(recorder), want);
    }

    #[test]
    fn an_array_net_without_a_grid_shows_each_step() {
        // LR-03 AC 1: with no grid the rows are the steps, the changes between them folded
        let mut recorder = ArrayRun::recorder();
        ArrayRun::feed(&mut recorder);
        assert_eq!(ArrayRun::rows(recorder), [ArrayRun::cells(1, 2).to_vec(), ArrayRun::cells(7, 6).to_vec()]);
    }

    #[test]
    fn a_change_of_an_element_within_rounding_of_a_made_row_reaches_it() {
        // LR-05 AC 5: the row at 0.5 is made by the step at 0.5; the change of element 1 a hair after it (1e-10, slack
        // 5e-10) reaches the row, in the column of the element and in the whole array, and leaves element 0 as it was
        let mut recorder = ArrayRun::recorder().with_grid(0.5, 1.0);
        for time in [0.0, 0.5] {
            recorder.step(time, &SolverReading::reading(0.0, &ArrayRun::cells(1, 2)));
        }
        recorder.change("T.r[1]", 0.5 + 1e-10, &[6]);
        recorder.step(1.0, &SolverReading::reading(0.0, &ArrayRun::cells(1, 6)));
        assert_eq!(ArrayRun::rows(recorder), [ArrayRun::cells(1, 2), ArrayRun::cells(1, 6), ArrayRun::cells(1, 6)].map(|cells| cells.to_vec()));
    }

    #[test]
    fn an_array_net_that_changed_unobserved_fails_naming_it() {
        // LR-06 AC 4: an element the solver reads changed with no change reported fails the run, for the element and the
        // whole array, naming the column and never taking the reader's value
        for leaf in [Some("[1]"), None] {
            let columns = vec![ColumnSample::array(0, CellShape::Scalar(ValueType::UnsignedInteger(8)), 2, leaf)];
            let mut recorder = Recorder::new(columns, vec!["the array".into()], 0.0).with_grid(0.5, 1.0);
            let read = |second| if leaf.is_some() { ArrayRun::cells(1, second)[2].clone() } else { ArrayRun::cells(1, second)[3].clone() };
            recorder.step(0.0, &SolverReading::reading(0.0, &[read(2)]));
            recorder.step(1.0, &SolverReading::reading(0.0, &[read(3)]));
            match recorder.finish() {
                Err(Failure::Backend(message)) => assert!(message.contains("`the array`") && message.contains("at 1"), "{message}"),
                other => panic!("a failure naming the column, found {other:?}"),
            }
        }
    }

    #[test]
    fn the_changes_of_an_array_hold_one_value_per_element_and_row() {
        // DP-31: 999 changes over the two elements between two steps leave one entry per grid row they reach, each of at
        // most the two elements; the column of element 0 holds nothing of the changes of element 1
        let mut recorder = ArrayRun::recorder().with_grid(0.25, 1.0);
        recorder.step(0.0, &SolverReading::reading(0.0, &ArrayRun::cells(1, 2)));
        for i in 1..1000u32 {
            recorder.change(if i % 2 == 0 { "T.r[0]" } else { "T.r[1]" }, f64::from(i) * 0.001, &[(i % 200) as u8]);
        }
        let whole = &recorder.changes.per_column[3];
        assert_eq!(whole.len(), 4, "one entry per row 1 to 4");
        for (_, change) in whole {
            let CellChange::Elements(parts) = change else { panic!("changes of elements: {change:?}") };
            assert_eq!(parts.len(), 2, "one value per element");
        }
        let mut only_second = ArrayRun::recorder().with_grid(0.25, 1.0);
        only_second.step(0.0, &SolverReading::reading(0.0, &ArrayRun::cells(1, 2)));
        only_second.change("T.r[1]", 0.3, &[9]);
        assert!(only_second.changes.per_column[1].is_empty(), "element 0 did not change");
    }

    #[test]
    fn an_element_of_an_array_of_arrays_changes_at_its_own_subscripts() {
        // part II §5.1.8: the net of a 2 by 3 array of carriers counts six elements in one run, so its element 5 is `[1][2]`:
        // the change at 0.3 reaches the row at 0.5 there and leaves `[0][2]` as it was. A carrier that itself holds an array
        // of three bytes is one element, `T.r[1]` with all of them, and the same change of the value
        let byte = || CellShape::Scalar(ValueType::UnsignedInteger(8));
        let row = || CellShape::Array(Box::new(byte()), 3);
        let cells = |last: u8| {
            let shape = CellShape::Array(Box::new(row()), 2);
            [TableCell::Integer(i128::from(last)), TableCell::Integer(2), shape.decode(&[0, 1, 2, 3, 4, last]).expect("six bytes")]
        };
        for (net, bytes) in [("T.r[5]", vec![9]), ("T.r[1]", vec![3, 4, 9])] {
            let columns = [Some("[1][2]"), Some("[0][2]"), None].into_iter().enumerate().map(|(id, leaf)| ColumnSample::array(id as u32, row(), 2, leaf)).collect();
            let labels = ["T.r[1][2]", "T.r[0][2]", "T.r"].map(String::from).to_vec();
            let mut recorder = Recorder::new(columns, labels, 0.0).with_grid(0.25, 0.5);
            recorder.step(0.0, &SolverReading::reading(0.0, &cells(5)));
            recorder.change(net, 0.3, &bytes);
            recorder.step(0.5, &SolverReading::reading(0.0, &cells(9)));
            assert_eq!(ArrayRun::rows(recorder), [cells(5), cells(5), cells(9)].map(|cells| cells.to_vec()), "{net}");
        }
    }

    #[test]
    fn a_leaf_of_an_element_the_value_does_not_hold_is_absent_until_it_does() {
        // part VIII, the absent cell: `T.r[1].value` of an array of `Option<u8>` is absent while the element is `None`, 4
        // once it is `Some(4)` at 0.3, and absent again after the `None` at 0.8
        let option = CellShape::Option(Box::new(CellShape::Scalar(ValueType::UnsignedInteger(8))));
        let mut recorder = Recorder::new(vec![ColumnSample::array(0, option, 2, Some("[1].value"))], vec!["T.r[1].value".into()], 0.0).with_grid(0.25, 1.0);
        recorder.step(0.0, &SolverReading::reading(0.0, &[TableCell::Absent]));
        recorder.change("T.r[1]", 0.3, &[1, 4]);
        recorder.change("T.r[1]", 0.8, &[0, 0]);
        recorder.step(1.0, &SolverReading::reading(0.0, &[TableCell::Absent]));
        let some = TableCell::Integer(4);
        let want = [TableCell::Absent, TableCell::Absent, some.clone(), some, TableCell::Absent].map(|cell| vec![cell]);
        assert_eq!(ArrayRun::rows(recorder), want);
    }

    #[test]
    fn a_param_a_net_holds_is_held_between_two_steps() {
        // LR-05 AC 4: a param's net set at 0.6, between the steps at 0 and 1, shows 2 at 0.5 and 5 from 1.0 on
        let ty = ValueType::F64;
        let mut recorder = Recorder::new(vec![Column::Param { id: 0, value_type: ty }], vec!["T.k".into()], 0.0).with_grid(0.5, 1.0);
        recorder.step(0.0, &SolverReading::reading(0.0, &[TableCell::Real(2.0)]));
        recorder.change("T.k", 0.6, &5.0f64.to_le_bytes());
        recorder.step(1.0, &SolverReading::reading(0.0, &[TableCell::Real(5.0)]));
        assert_eq!(ArrayRun::rows(recorder), [2.0, 2.0, 5.0].map(|value| vec![TableCell::Real(value)]));
    }

    #[test]
    fn a_nan_inside_a_composite_net_is_the_value_the_solver_reads() {
        // LR-06 AC 4: the changes and the reader agree on a NaN by its bits, inside an array as in a net of one real, so the
        // run goes on; a NaN is no number, so a comparison by value would call the two different
        let nan = |bits: u64| TableCell::Composite(Box::new(CompositeCell::Array(vec![CompositeCell::Scalar(TableCell::Real(f64::from_bits(bits)))])));
        let quiet = f64::NAN.to_bits();
        let mut recorder = Recorder::new(vec![ColumnSample::array(0, CellShape::Scalar(ValueType::F64), 1, None)], vec!["T.r".into()], 0.0);
        recorder.step(0.0, &SolverReading::reading(0.0, &[nan(0)]));
        recorder.change("T.r[0]", 0.5, &quiet.to_le_bytes());
        recorder.step(1.0, &SolverReading::reading(0.0, &[nan(quiet)]));
        let rows = ArrayRun::rows(recorder);
        assert!(rows[1][0].is_same(&nan(quiet)), "{rows:?}");
        assert!(!rows[1][0].is_same(&nan(quiet ^ 1)), "another pattern of NaN is another value");
    }
}
