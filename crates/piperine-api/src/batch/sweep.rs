//! `Sweep::run`: the points of the grid run, and the one table of their rows.

use super::axis::SweepGrid;
use super::declared_checks::Judging;
use super::point::PointOutcome;
use super::runner::BatchRunner;
use super::{CancelledBatch, BatchOptions, BatchReport, BatchSink, PointResult, Sweep};
use crate::compiled_design::CompiledDesign;
use crate::failure::Failure;
use crate::host_value::HostValue;
use crate::request::{PointLimit, RunSpec};
use crate::session::ParamTrial;
use crate::table::{Table, TableCell, TableColumn};

impl Sweep {
    /// How many points the sweep has, the product of its axes' values, read without a design: what a host says before it
    /// runs one. `P0010` for a sweep with no axis, an axis with no point, or more points than the limit.
    pub fn point_count(&self) -> Result<usize, Failure> {
        let refused = |message: &str| Failure::Host { code: "P0010", message: message.to_string() };
        if self.axes.is_empty() {
            return Err(refused("`sweeps` has no axis"));
        }
        let mut points = 1;
        for axis in &self.axes {
            points = PointLimit::product(points, axis.values()?.len())
                .ok_or_else(|| refused(&format!("the grid of `sweeps` has more than {} points", PointLimit::MOST)))?;
        }
        Ok(points)
    }

    /// The run of `spec` at every point of the grid, on `design`, as one table: a column per axis, named by its param's full
    /// path, then the columns of the first point that ran; each row of a point after the point's values. Every point reaches
    /// `sink`; one that failed, or whose columns are not the first one's (`P0010`), adds no row and the sweep goes on.
    ///
    /// An axis of no param is `E0801`, an axis of no point `P0010` and a value its param cannot take `E0802`, before any point
    /// runs. A value a `where` refuses is a point that is not simulated ([`Failure::is_refused_by_where`]).
    pub fn run(&self, design: &CompiledDesign, spec: &RunSpec, options: &BatchOptions, sink: &mut dyn BatchSink) -> Result<Table, Failure> {
        self.report(design, spec, options, sink).map(|report| report.table)
    }

    /// [`Sweep::run`] with how the points ended beside the table.
    pub(crate) fn report(&self, design: &CompiledDesign, spec: &RunSpec, options: &BatchOptions, sink: &mut dyn BatchSink) -> Result<SweepReport, Failure> {
        let mut grid = SweepGrid::of(self, design.ir(), design.ir().top().path())?;
        grid.refuse_unreadable(&ParamTrial::of(design, &spec.point())?)?;
        let mut table = SweepTable::new(grid.labels()).with_whole(grid.whole());
        let mut report = SweepReport::default();
        let runner = BatchRunner::new(design, spec, options);
        let ran = runner.run(&mut grid, &mut |outcome: PointOutcome| {
            let shown = outcome.shown().and_then(|result| {
                table.push(&outcome.values, &result.table)?;
                Ok(result)
            });
            report.count(&shown);
            report.judging = report.judging.max(outcome.judging);
            report.idle += usize::from(shown.is_ok() && outcome.judging != Judging::CanFail);
            sink.point(outcome.index, &outcome.values, &shown);
        });
        report.table = table.table();
        report.table.fast_step = spec.fast_step();
        match ran {
            Ok(()) => Ok(report),
            Err(Failure::Cancelled) => {
                sink.interrupted(CancelledBatch { report: BatchReport::Sweep(report), cut: runner.cut() });
                Err(Failure::Cancelled)
            }
            Err(failure) => Err(failure),
        }
    }
}

/// What a sweep gives: its one table and how its points ended.
#[derive(Debug, Default)]
pub struct SweepReport {
    /// The rows of the points that ran, each after the values of its point.
    pub table: Table,
    /// How many points ended.
    pub points: usize,
    /// How many of them ran and gave their rows.
    pub simulated: usize,
    /// How many gave none for a reason other than a `where` that refuses their values.
    pub stopped: usize,
    /// How many of those that ran had a model that called `fatal`.
    pub fatal: usize,
    /// How many of those that ran with no `fatal` fail a check.
    pub unmet: usize,
    /// The most the design of some point can judge.
    judging: Judging,
    /// How many of the points that ran had a design that holds nothing that can fail it.
    idle: usize,
}

impl SweepReport {
    /// How many points fail a judged sweep.
    pub fn failed(&self) -> usize {
        self.stopped + self.fatal + self.unmet
    }

    /// Whether every point that could run did, to its end: what a sweep that judges nothing is asked.
    pub fn completed(&self) -> bool {
        self.stopped + self.fatal == 0
    }

    /// Whether the sweep passes: it was judged, no point failed, and one was simulated, for a run that judged nothing passes
    /// nothing.
    pub fn passed(&self) -> bool {
        self.failed() == 0 && self.simulated > 0 && self.nothing_judged().is_none()
    }

    /// How many of the points that ran had nothing to judge: no `require`, no `fatal` or other check that can fail them.
    pub fn idle(&self) -> usize {
        self.idle
    }

    /// Why nothing of the sweep can be judged: no point ran on a design that holds something that can fail it.
    pub fn nothing_judged(&self) -> Option<String> {
        (self.judging != Judging::CanFail).then(|| Failure::nothing_judged_sentence(self.judging == Judging::TargetsAlone))
    }

    /// Counts how the point that gave `result` ended.
    fn count(&mut self, result: &Result<PointResult, Failure>) {
        self.points += 1;
        match result {
            Ok(point) => {
                self.simulated += 1;
                if point.verdict.fatal().is_some() {
                    self.fatal += 1;
                } else if !point.verdict.passed() {
                    self.unmet += 1;
                }
            }
            Err(failure) if !failure.is_refused_by_where() => self.stopped += 1,
            Err(_) => {}
        }
    }
}

/// The table of a sweep as its points come in.
struct SweepTable {
    /// The columns of the axes.
    labels: Vec<String>,
    /// Whether each axis column is of integers.
    whole: Vec<bool>,
    /// The columns of the first point that ran; `None` before it.
    columns: Option<Vec<String>>,
    /// The rows so far.
    rows: Table,
}

impl SweepTable {
    /// A table with the axis columns `labels` and no row.
    fn new(labels: &[String]) -> SweepTable {
        SweepTable { labels: labels.to_vec(), whole: Vec::new(), columns: None, rows: Table::new(labels.to_vec(), Default::default()) }
    }

    /// The same table, whose axis column `i` holds integers where `whole[i]`.
    fn with_whole(mut self, whole: &[bool]) -> SweepTable {
        self.whole = whole.to_vec();
        self
    }

    /// The cell of the value `value` of the axis `axis`.
    fn axis_cell(&self, axis: usize, value: &HostValue) -> TableCell {
        match value {
            HostValue::Real(real) if self.whole.get(axis).is_some_and(|whole| *whole) => TableCell::Integer(*real as i128),
            _ => value.cell(),
        }
    }

    /// Adds the rows of `point`, the table of the point that sets `values`, each after those values. `P0010` naming both
    /// lists, and nothing added, when its columns are not those of the first point pushed.
    fn push(&mut self, values: &[(String, HostValue)], point: &Table) -> Result<(), Failure> {
        match &self.columns {
            None => {
                let axes = self.labels.iter().map(TableColumn::from);
                self.rows = Table::of(axes.chain(point.named_columns()).collect(), Default::default());
                self.columns = Some(point.columns.clone());
            }
            Some(first) if *first != point.columns => {
                let message = format!(
                    "the table of this point has the columns [{}], and the first point's has [{}]: a sweep has one table",
                    point.columns.join(", "),
                    first.join(", ")
                );
                return Err(Failure::Host { code: "P0010", message });
            }
            Some(_) => {}
        }
        for (at, row) in point.rows.iter().enumerate() {
            let cells = values.iter().enumerate().map(|(axis, (_, value))| self.axis_cell(axis, value)).chain(row.iter().cloned()).collect();
            self.rows.push_row(cells, point.row_shown(at).clone());
        }
        Ok(())
    }

    /// The table of the rows pushed.
    fn table(self) -> Table {
        self.rows
    }
}

#[cfg(test)]
mod tests {
    use super::SweepTable;
    use crate::batch::{Sweep, SweepAxis};
    use crate::failure::Failure;
    use crate::host_value::HostValue;
    use crate::table::{Table, TableCell};

    /// The points these tests push.
    struct Points;

    impl Points {
        /// A table of one row of reals under `columns`.
        fn table(columns: &[&str]) -> Table {
            Table::new(columns.iter().map(|name| name.to_string()).collect(), std::iter::once(columns.iter().map(|_| TableCell::Real(1.0)).collect()).collect())
        }

        /// The values of a point that sets `Top.r` to `value`.
        fn values(value: f64) -> Vec<(String, HostValue)> {
            vec![("Top.r".to_string(), HostValue::Real(value))]
        }
    }

    #[test]
    fn smo03_ac12_a_point_with_other_columns_fails_with_p0010() {
        let mut table = SweepTable::new(&["Top.r".to_string()]);
        table.push(&Points::values(1.0), &Points::table(&["a", "c"])).unwrap_or_else(|f| panic!("{f}"));
        match table.push(&Points::values(2.0), &Points::table(&["a", "b"])) {
            Err(Failure::Host { code: "P0010", message }) => assert!(message.contains("[a, b]") && message.contains("[a, c]"), "{message}"),
            other => panic!("P0010, found {other:?}"),
        }
        let whole = table.table();
        assert_eq!(whole.columns, ["Top.r", "a", "c"]);
        assert_eq!(whole.rows, [vec![TableCell::Real(1.0), TableCell::Real(1.0), TableCell::Real(1.0)]]);
    }

    #[test]
    fn a_sweep_counts_the_product_of_its_axes() {
        let list = SweepAxis::Values { param: "r1.r".into(), values: vec![HostValue::Real(1.0), HostValue::Real(2.0), HostValue::Real(3.0)] };
        let steps = SweepAxis::Linear { param: "c1.c".into(), from: 1.0, to: 2.0, step: 1.0 };
        assert_eq!(Sweep { axes: vec![list.clone(), steps] }.point_count().unwrap_or_else(|f| panic!("{f}")), 6);
        let empty = SweepAxis::Values { param: "c1.c".into(), values: Vec::new() };
        for sweep in [Sweep { axes: Vec::new() }, Sweep { axes: vec![list, empty] }] {
            match sweep.point_count() {
                Err(Failure::Host { code: "P0010", .. }) => {}
                other => panic!("{sweep:?}: P0010, found {other:?}"),
            }
        }
    }

    #[test]
    fn a_product_of_axes_over_the_limit_is_p0010() {
        // 4000 x 4000 = 16 000 000, each axis well under the limit of 10 000 000
        let axis = |param: &str| SweepAxis::Linear { param: param.into(), from: 1.0, to: 4000.0, step: 1.0 };
        match (Sweep { axes: vec![axis("r1.r"), axis("c1.c")] }).point_count() {
            Err(Failure::Host { code: "P0010", message }) => assert!(message.contains("`sweeps`") && message.contains("10000000"), "{message}"),
            other => panic!("P0010, found {other:?}"),
        }
    }

    #[test]
    fn a_sweep_with_no_point_that_ran_has_the_axis_columns_alone() {
        let whole = SweepTable::new(&["Top.r".to_string()]).table();
        assert_eq!(whole.columns, ["Top.r"]);
        assert!(whole.rows.is_empty());
    }
}
