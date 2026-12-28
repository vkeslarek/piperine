//! The derivatives of the printed signals beside their values: which signals have one ([`SignalNames`]), where a point holds it
//! ([`GradientColumns`]), and the cells they add to the rows of a transient ([`GradientRows`]).
//!
//! A signal that is a real has a column `d(<signal>)/d(<param>)` for each param: a node, a flow, a real net, a real
//! operating-point variable, and each real of a composite one by its own path. A value that is not a float has none, and neither
//! has a printed param, which is an input of the run. Where a derivative is missing its code stands in the cell.

use piperine_ir::Ir;
use piperine_solver::prelude::{CircuitInstance, GradientRequest, GradientView, MissingGradient, NetId, ObservedReal};

use super::{FloatLeaf, GradientParams, NoGradient};
use crate::failure::Failure;
use crate::probe::{Column, Probe};
use crate::table::TableCell;

/// The printed signals that have a derivative, known before a circuit is.
pub(crate) struct SignalNames {
    /// The signals, in the order printed.
    signals: Vec<PrintedReal>,
    /// The full path of each param, in the order of the key.
    params: Vec<String>,
}

/// One real of a printed signal.
struct PrintedReal {
    /// The place of its probe among those printed.
    probe: usize,
    /// Its name.
    label: String,
    /// Its path in the composite value the probe shows whole; `None` for a probe that shows the real itself.
    leaf: Option<String>,
    /// Where it is in the bytes of its net or variable, 0 for a node or a flow; `None` for a float whose derivative no run
    /// carries.
    offset: Option<u32>,
}

impl SignalNames {
    /// The reals `probes` print in `ir`, for a run by `params`; none for a run by no param, whose table has no column of them.
    pub(crate) fn of(ir: &Ir, probes: &[Probe], params: &GradientParams) -> SignalNames {
        let asked = if params.is_empty() { &[] } else { probes };
        let signals = asked.iter().enumerate().flat_map(|(at, probe)| PrintedReal::of(ir, at, probe)).collect();
        SignalNames { signals, params: params.labels() }
    }

    /// `P0010` for a run by `params` that prints whole an array of reals longer than the default table shows: each element would
    /// be a column by each param.
    pub(crate) fn refuse_long(ir: &Ir, probes: &[Probe], params: &GradientParams) -> Result<(), Failure> {
        let Some(array) = probes.iter().filter(|_| !params.is_empty()).find_map(|probe| probe.long_array_of_reals(ir)) else { return Ok(()) };
        let message = format!("`gradients` with {array} printed whole: print the elements whose derivatives the run reads");
        Err(Failure::Host { code: "P0010", message })
    }

    /// The names of the columns: each signal in turn by each param.
    pub(crate) fn columns(&self) -> Vec<String> {
        let by_params = |signal: &PrintedReal| self.params.iter().map(|param| format!("d({})/d({param})", signal.label)).collect::<Vec<_>>();
        self.signals.iter().flat_map(by_params).collect()
    }

    /// The columns over `circuit`, in which each signal of `probes` has its place.
    pub(crate) fn bound(self, probes: &[Probe], circuit: &CircuitInstance) -> Result<GradientColumns, Failure> {
        let names = self.columns();
        let mut columns = GradientColumns { signals: Vec::new(), names, params: self.params, observed: Vec::new() };
        for signal in self.signals {
            let column = probes[signal.probe].column(circuit)?;
            columns.bind(signal, column)?;
        }
        Ok(columns)
    }
}

impl PrintedReal {
    /// The reals `probe`, printed at `at`, shows in `ir`.
    fn of(ir: &Ir, at: usize, probe: &Probe) -> Vec<PrintedReal> {
        let whole = |offset| vec![PrintedReal { probe: at, label: probe.label(), leaf: None, offset }];
        match probe {
            Probe::Node { .. } | Probe::Flow { .. } | Probe::Current { .. } => whole(Some(0)),
            Probe::Net { value_type, .. } | Probe::OperatingPointVariable { value_type, shape: None, .. } => FloatLeaf::of(ir, value_type).first().map(|float| whole(float.offset)).unwrap_or_default(),
            Probe::Shaped { path, leaf, .. } => {
                // a composite param is an input, and no net
                let Some(net) = ir.net_at(path) else { return Vec::new() };
                let held = Probe::net_type(&net);
                match leaf {
                    Some(leaf) => FloatLeaf::named(ir, &held, leaf).map(|float| whole(float.offset)).unwrap_or_default(),
                    None => PrintedReal::parts(at, &probe.label(), FloatLeaf::of(ir, &held)),
                }
            }
            Probe::OperatingPointVariable { value_type, shape: Some(_), .. } => PrintedReal::parts(at, &probe.label(), FloatLeaf::of(ir, value_type)),
            Probe::Param { .. } | Probe::Constant { .. } | Probe::Empty { .. } => Vec::new(),
        }
    }

    /// The reals `floats` of the composite the probe at `at` prints whole as `label`, each named as a CSV names its column.
    fn parts(at: usize, label: &str, floats: Vec<FloatLeaf>) -> Vec<PrintedReal> {
        let named = |leaf: &str| if leaf.starts_with('[') { format!("{label}{leaf}") } else { format!("{label}.{leaf}") };
        floats.into_iter().map(|float| PrintedReal { probe: at, label: named(&float.name), leaf: Some(float.name), offset: float.offset }).collect()
    }
}

/// The derivatives of the printed signals of a run over one circuit.
pub(crate) struct GradientColumns {
    /// The signals, in the order printed.
    signals: Vec<SignalColumn>,
    /// The names of the columns.
    names: Vec<String>,
    /// The full path of each param.
    params: Vec<String>,
    /// What the solver is asked for beside the unknowns.
    observed: Vec<ObservedReal>,
}

/// One real of a printed signal, bound to a circuit.
struct SignalColumn {
    /// The place of its probe among those printed.
    probe: usize,
    /// Its path in the composite value the probe shows whole.
    leaf: Option<String>,
    /// Where a point holds its derivative.
    read: DerivativePlace,
    /// Which point a row between two steps reads.
    rule: ColumnRule,
}

/// Where a point holds the derivative of a signal.
enum DerivativePlace {
    /// An unknown of the solution less another, each by its index; `None` for ground.
    Unknown(Option<usize>, Option<usize>),
    /// A current that is a sum: unknowns of the solution and observed reals from `first` on, one for each of `negated`, each
    /// taken off when its flag says so.
    Current {
        /// The unknowns, by index.
        unknowns: Vec<(bool, usize)>,
        /// The place of the first observed real in the request.
        first: usize,
        /// Whether each observed real is taken off.
        negated: Vec<bool>,
    },
    /// The sum of `count` observed reals, from `first` on.
    Observed {
        /// The place of the first in the request.
        first: usize,
        /// How many there are.
        count: usize,
    },
    /// Nowhere: the signal is 0 whatever the params are, a node that is ground.
    Zero,
    /// Nowhere: no run carries it.
    NotCarried,
}

/// Which point a row between two accepted steps takes a derivative from: the ones its value is read from.
#[derive(Clone, Copy, PartialEq)]
enum ColumnRule {
    /// Both, by the line the value is read on.
    Interpolated,
    /// The one after the last change of the net.
    Held,
    /// The step at or after the row.
    Later,
    /// The step before the row.
    Earlier,
}

impl GradientColumns {
    /// Adds `signal`, whose value is at `column`.
    fn bind(&mut self, signal: PrintedReal, column: Column) -> Result<(), Failure> {
        let first = self.observed.len();
        let mut rule = ColumnRule::Interpolated;
        let mut read = DerivativePlace::NotCarried;
        if let Some(leaf) = signal.offset {
            match column {
                Column::Unknown { index, minus } => read = DerivativePlace::Unknown(index, minus),
                // a constant of the design has no derivative asked (`PrintedReal::of`): this one is the potential of ground
                Column::Constant { .. } => read = DerivativePlace::Zero,
                Column::Current { unknowns, terms } => {
                    let negated = terms.iter().map(|(negated, _)| *negated).collect();
                    read = DerivativePlace::Current { unknowns, first: self.observed.len(), negated };
                    self.observed.extend(terms.into_iter().map(|(_, term)| ObservedReal::Flow(term)));
                }
                Column::Net { id, .. } | Column::Shaped { id, .. } => {
                    rule = ColumnRule::Held;
                    self.observed.push(ObservedReal::Net { net: NetId(id), leaf });
                }
                Column::Array { id, .. } => {
                    rule = ColumnRule::Later;
                    self.observed.push(ObservedReal::Net { net: NetId(id), leaf });
                }
                Column::Variable { instance, name, shape, .. } => {
                    if shape.is_some() {
                        rule = ColumnRule::Earlier;
                    }
                    self.observed.push(ObservedReal::Variable { instance, name, leaf });
                }
                Column::Param { .. } | Column::Held { .. } | Column::Empty => return Err(Failure::Backend(format!("`{}` has a derivative and no place in the solution", signal.label))),
            }
        }
        let count = self.observed.len() - first;
        if count > 0 && !matches!(read, DerivativePlace::Current { .. }) {
            read = DerivativePlace::Observed { first, count };
        }
        self.signals.push(SignalColumn { probe: signal.probe, leaf: signal.leaf, read, rule });
        Ok(())
    }

    /// The names of the columns.
    pub(crate) fn names(&self) -> &[String] {
        &self.names
    }

    /// The full path of each param.
    pub(crate) fn params(&self) -> &[String] {
        &self.params
    }

    /// The param of each column of `names`: each signal stands by each param in turn.
    pub(crate) fn column_params(&self) -> Vec<String> {
        self.params.iter().cycle().take(self.names.len()).cloned().collect()
    }

    /// The names of the columns of an operating point, whose rows are the signals: one for each param.
    pub(crate) fn value_names(&self) -> Vec<String> {
        self.params.iter().map(|param| format!("d(value)/d({param})")).collect()
    }

    /// What the solver is asked for: `design`, which says how the params move it, with the reals read beside the unknowns.
    pub(crate) fn request(&self, design: GradientRequest) -> GradientRequest {
        GradientRequest { observed: self.observed.clone(), ..design }
    }

    /// The derivatives `view` holds, one cell for each name, whatever value the signals have.
    fn cells(&self, view: &GradientView) -> Vec<TableCell> {
        let by_params = |signal: &SignalColumn| (0..self.params.len()).map(|param| signal.read.cell(view, param)).collect::<Vec<_>>();
        self.signals.iter().flat_map(by_params).collect()
    }

    /// The cells of a row whose printed values are `values`, at the point of `view`.
    pub(crate) fn beside(&self, values: &[TableCell], view: &GradientView) -> Vec<TableCell> {
        self.present(values, self.cells(view))
    }

    /// `cells` with the absent cell for each signal the values `values` do not hold: the leaf of another variant, of a `None`.
    fn present(&self, values: &[TableCell], cells: Vec<TableCell>) -> Vec<TableCell> {
        let is_held = |at: usize| self.signals[at / self.params.len()].is_held(values);
        cells.into_iter().enumerate().map(|(at, cell)| if is_held(at) { cell } else { TableCell::Absent }).collect()
    }

    /// For each printed signal, whose value at the point is in `values`, its derivative by each param: the cells of its row in
    /// the table of an operating point. A signal that is no float has none; one that is a composite of several has the code of a
    /// derivative that is not given there, and each part printed by its own path has its own.
    pub(crate) fn by_signal(&self, values: &[TableCell], view: &GradientView) -> Vec<Vec<TableCell>> {
        let cells = self.beside(values, view);
        let row = |probe: usize| match self.signals.iter().position(|signal| signal.probe == probe) {
            None => vec![TableCell::Absent; self.params.len()],
            Some(at) if self.signals[at].leaf.is_some() => vec![DerivativePlace::not_carried(); self.params.len()],
            Some(at) => cells[at * self.params.len()..(at + 1) * self.params.len()].to_vec(),
        };
        (0..values.len()).map(row).collect()
    }
}

impl SignalColumn {
    /// Whether the value printed holds the signal.
    fn is_held(&self, values: &[TableCell]) -> bool {
        match (&self.leaf, values.get(self.probe)) {
            (_, None | Some(TableCell::Absent)) => false,
            (Some(leaf), Some(TableCell::Composite(whole))) => whole.leaf(leaf).is_some(),
            _ => true,
        }
    }
}

impl DerivativePlace {
    /// The derivative by param `param` at the point of `view`, or the code of what it misses.
    fn cell(&self, view: &GradientView, param: usize) -> TableCell {
        let found = match self {
            DerivativePlace::Unknown(plus, minus) => {
                let read = |at: &Option<usize>| at.map_or(Some(Ok(0.0)), |at| view.unknown(param, at));
                DerivativePlace::sum([read(plus), read(minus).map(|found| found.map(|value| -value))].into_iter())
            }
            DerivativePlace::Observed { first, count } => DerivativePlace::sum((*first..first + count).map(|position| view.observed(param, position))),
            DerivativePlace::Current { unknowns, first, negated } => {
                let solved = unknowns.iter().map(|(negated, at)| view.unknown(param, *at).map(|found| found.map(|value| if *negated { -value } else { value })));
                let seen = negated.iter().zip(*first..).map(|(negated, position)| view.observed(param, position).map(|found| found.map(|value| if *negated { -value } else { value })));
                DerivativePlace::sum(solved.chain(seen))
            }
            DerivativePlace::Zero => Some(Ok(0.0)),
            DerivativePlace::NotCarried => None,
        };
        match found {
            Some(Ok(value)) => TableCell::Real(value),
            Some(Err(missing)) => TableCell::Text(NoGradient::from(missing).code().to_string()),
            None => DerivativePlace::not_carried(),
        }
    }

    /// The sum of `terms`: what the first missing one says when one is.
    fn sum<'v>(terms: impl Iterator<Item = Option<Result<f64, &'v MissingGradient>>>) -> Option<Result<f64, &'v MissingGradient>> {
        let mut total = 0.0;
        for term in terms {
            match term? {
                Ok(value) => total += value,
                Err(missing) => return Some(Err(missing)),
            }
        }
        Some(Ok(total))
    }

    /// The cell of a derivative no run carries.
    fn not_carried() -> TableCell {
        TableCell::Text(NoGradient::NotCarried { what: String::new() }.code().to_string())
    }
}

/// Where a row of a transient lies.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum RowPlace {
    /// On the accepted step.
    Step,
    /// Between the step before and this one, at this part of the way.
    Between(f64),
}

/// Which step holds the derivative of a net at a row between two of them.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum NetTangent {
    /// The one before: the net did not change up to the row.
    Before,
    /// The one after: the net does not change from the row on.
    After,
    /// Neither: the net changed on both sides of the row, and its derivative between was not kept.
    Lost,
}

/// The derivatives a transient writes beside its rows.
pub(crate) struct GradientRows {
    /// The signals and where a step holds them.
    columns: GradientColumns,
    /// The cells of the step being recorded.
    now: Vec<TableCell>,
    /// Those of the step before.
    before: Vec<TableCell>,
}

impl GradientRows {
    /// The rows of a run with `columns`, before its first step.
    pub(crate) fn new(columns: GradientColumns) -> GradientRows {
        GradientRows { columns, now: Vec::new(), before: Vec::new() }
    }

    /// The names of the columns.
    pub(crate) fn names(&self) -> &[String] {
        self.columns.names()
    }

    /// Takes the derivatives of the step about to be recorded; an error when the step has none.
    pub(crate) fn take(&mut self, view: Option<&GradientView>) -> Result<(), Failure> {
        let view = view.ok_or_else(|| Failure::Backend("a step of a run with `gradients` holds no derivative".into()))?;
        self.now = self.columns.cells(view);
        Ok(())
    }

    /// The cells of the row at `place`, whose printed values are `values`; `net` says which step holds the derivative of the net
    /// of a printed column.
    pub(crate) fn row(&self, place: RowPlace, values: &[TableCell], net: &dyn Fn(usize) -> NetTangent) -> Vec<TableCell> {
        let cells = self.now.iter().enumerate().map(|(at, now)| match (place, self.before.get(at)) {
            (RowPlace::Between(part), Some(before)) => self.between(at, part, before, now, net),
            _ => now.clone(),
        });
        self.columns.present(values, cells.collect())
    }

    /// The cell at `at` of a row at `part` of the way from the step that holds `before` to the one that holds `now`.
    fn between(&self, at: usize, part: f64, before: &TableCell, now: &TableCell, net: &dyn Fn(usize) -> NetTangent) -> TableCell {
        let signal = &self.columns.signals[at / self.columns.params.len()];
        match (signal.rule, before, now) {
            (ColumnRule::Interpolated, TableCell::Real(before), TableCell::Real(now)) => TableCell::Real(before + (now - before) * part),
            // the reason of either end is the reason of what lies between
            (ColumnRule::Interpolated, TableCell::Real(_), now) => now.clone(),
            (ColumnRule::Interpolated | ColumnRule::Earlier, before, _) => before.clone(),
            (ColumnRule::Later, _, now) => now.clone(),
            (ColumnRule::Held, before, now) => match net(signal.probe) {
                NetTangent::Before => before.clone(),
                NetTangent::After => now.clone(),
                NetTangent::Lost => DerivativePlace::not_carried(),
            },
        }
    }

    /// The cells of a row made after the last step, on it, whose printed values are `values`.
    pub(crate) fn last_row(&self, values: &[TableCell]) -> Vec<TableCell> {
        self.columns.present(values, self.before.clone())
    }

    /// The step recorded is the one before the next.
    pub(crate) fn settle(&mut self) {
        self.before = std::mem::take(&mut self.now);
    }

    /// Puts the code of a derivative that is not kept in the last cells of the whole row `row` that belong to the printed column
    /// `probe`: a change of its net reached the row after it was made.
    pub(crate) fn lose(&self, probe: usize, row: &mut [TableCell]) {
        let first = row.len() - self.names().len();
        for (at, cell) in row[first..].iter_mut().enumerate() {
            if self.columns.signals[at / self.columns.params.len()].probe == probe {
                *cell = DerivativePlace::not_carried();
            }
        }
    }
}

#[cfg(test)]
impl GradientColumns {
    /// Columns written by hand: an unknown at 0, then a net the request observes first, by the param `Top.p`, printed first and
    /// second.
    pub(crate) fn of_an_unknown_and_a_net() -> GradientColumns {
        let signal = |probe, read, rule| SignalColumn { probe, leaf: None, read, rule };
        GradientColumns {
            signals: vec![signal(0, DerivativePlace::Unknown(Some(0), None), ColumnRule::Interpolated), signal(1, DerivativePlace::Observed { first: 0, count: 1 }, ColumnRule::Held)],
            names: vec!["d(v)/d(Top.p)".into(), "d(T.q)/d(Top.p)".into()],
            params: vec!["Top.p".into()],
            observed: vec![ObservedReal::Net { net: NetId(0), leaf: 0 }],
        }
    }
}
