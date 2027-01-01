//! `Table`: the result of an analysis as named columns and rows of typed cells. A discrete net is decoded by its carrier type from the bytes the solver holds: the
//! value little-endian at its field's offset and nothing else (`CarrierLayout`, contract D3).

mod harmonics;
mod rows;
mod scattering;

use std::ops::Range;

use piperine_abi::raw::leaf;
use piperine_digital_solver::tick::TickResolution;
use piperine_ir::ValueType;
use piperine_plan::CarrierLayout;
use piperine_solver::prelude::{AcAnalysisResult, AcAnalysisStep, DcAnalysisResult, FlowTerm, PoleZeroResult, SensitivityResult, VariableValue, TransferFunctionAnalysisResult, TransientAnalysisResult};

use crate::composite::{ArrayPart, CompositeCell};
use crate::number_cell::{FloatCell, NumberCell, WideCell};
use crate::failure::Failure;
use crate::print_grid::PrintGrid;
use crate::gradients::NoGradient;
use crate::noise::NoiseReport;
use crate::probe::Probe;
use crate::held::Held;
use crate::session::ParamPath;
use crate::session::observables::ObservablePath;

pub use rows::{TableRows, TableRowsIterator};

/// One value of a table.
#[derive(Debug, Clone, PartialEq)]
pub enum TableCell {
    /// A real value.
    Real(f64),
    /// A boolean value.
    Bool(bool),
    /// An integer value.
    Integer(i128),
    /// An `f16`, `f32` or `f128`, exact (`FloatCell`).
    Float(FloatCell),
    /// An integer wider than 64 bits, exact (`WideCell`).
    Wide(WideCell),
    /// A name, such as the signal column of an operating point.
    Text(String),
    /// The pattern of a `Logic<N>`: `N` characters of `0`, `1`, `x` and `z`, the highest level first (§22.1.1).
    Logic(String),
    /// A tuple, an array, a struct, an enum with a payload or an `Option`: the tree of its parts
    /// (`CompositeCell`), which the formats write as a literal or as leaves.
    Composite(Box<CompositeCell>),
    /// No value of its own, which is not an unknown one (part VIII, the absent cell): a leaf the type can
    /// hold and the value of this row does not (the payload of a `None`, a field of another variant), or a
    /// param no placement has given a value. An empty field in a text table and in CSV, `null` in JSON
    /// Lines, nothing in a plot. A host never writes it where a value was there to read.
    Absent,
}

/// What a column of a table, or a row of a table of signals, shows beside its name. A reader of a table takes it from here
/// and reads nothing out of a name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Shown {
    /// Nothing a probe of the run gave: a param, a quantity, a derivative.
    #[default]
    Other,
    /// The value of the probe at this place among the printed ones, or a leaf of it.
    Probe(usize),
    /// The magnitude of a phasor; its phase is the column after it.
    Magnitude {
        /// The name of the signal the phasor is of.
        signal: String,
        /// The place of its probe among the printed ones; none for an entry of a matrix.
        probe: Option<usize>,
    },
    /// The phase of a phasor, in degrees.
    Phase {
        /// The name of the signal the phasor is of.
        signal: String,
        /// The place of its probe among the printed ones; none for an entry of a matrix.
        probe: Option<usize>,
    },
}

impl Shown {
    /// The place among the printed probes of the one shown; none where no probe is.
    pub fn probe(&self) -> Option<usize> {
        match self {
            Shown::Other => None,
            Shown::Probe(at) => Some(*at),
            Shown::Magnitude { probe, .. } | Shown::Phase { probe, .. } => *probe,
        }
    }
}

/// A column of a table: its name and what it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableColumn {
    /// The name the table prints.
    pub name: String,
    /// What it shows.
    pub shown: Shown,
}

impl TableColumn {
    /// The column `name` of the value of the probe at `at`.
    pub fn probe(name: impl Into<String>, at: usize) -> TableColumn {
        TableColumn { name: name.into(), shown: Shown::Probe(at) }
    }

    /// The column `mag(<signal>)`.
    pub fn magnitude(signal: impl Into<String>, probe: Option<usize>) -> TableColumn {
        let signal = signal.into();
        TableColumn { name: format!("mag({signal})"), shown: Shown::Magnitude { signal, probe } }
    }

    /// The column `phase(<signal>)`.
    pub fn phase(signal: impl Into<String>, probe: Option<usize>) -> TableColumn {
        let signal = signal.into();
        TableColumn { name: format!("phase({signal})"), shown: Shown::Phase { signal, probe } }
    }
}

impl<Name: Into<String>> From<Name> for TableColumn {
    /// The column `name`, which shows no probe.
    fn from(name: Name) -> TableColumn {
        TableColumn { name: name.into(), shown: Shown::Other }
    }
}

/// Columns and rows; every row has one cell per column. Two tables with the same names and cells are equal, whatever their
/// columns show.
#[derive(Debug, Clone, Default)]
pub struct Table {
    /// Column names in row order.
    pub columns: Vec<String>,
    /// Rows of cells in column order; a clone of the table shares them (`TableRows`).
    pub rows: TableRows,
    /// What each column shows, by place; a column past its end shows no probe.
    shown: Vec<Shown>,
    /// What each row shows in a table whose rows are signals, by place; a row past its end shows no probe.
    row_shown: Vec<Shown>,
    /// The fast step of the fast run whose table this is, in seconds, which whatever shows the table says; `None` for any
    /// other. Two tables are compared by names and cells alone.
    pub fast_step: Option<f64>,
    /// The tick of the session whose run this table is of, by which a print grid compares its rows with the steps.
    pub(crate) resolution: TickResolution,
}

impl PartialEq for Table {
    fn eq(&self, other: &Table) -> bool {
        self.columns == other.columns && self.rows == other.rows
    }
}

impl TableCell {
    /// Whether two cells are the same value, a real by its bits: a NaN is the same as itself, inside a composite value too.
    pub(crate) fn is_same(&self, other: &TableCell) -> bool {
        match (self, other) {
            (TableCell::Real(a), TableCell::Real(b)) => a.to_bits() == b.to_bits(),
            (TableCell::Composite(a), TableCell::Composite(b)) => a.is_same(b),
            _ => self == other,
        }
    }

    /// The value of the net of a param: the bytes of the value itself. A length other than the type's is a `Failure`.
    pub fn decode_param(ty: &ValueType, bytes: &[u8]) -> Result<TableCell, Failure> {
        if NumberCell::is_number_width(ty) {
            return NumberCell::decode(ty, bytes);
        }
        let wrong = || Failure::Backend(format!("cannot decode a param of type {ty} from {} bytes", bytes.len()));
        let width = match ty {
            ValueType::F64 => 8,
            ValueType::Bool => 1,
            ValueType::UnsignedInteger(n) | ValueType::Integer(n) if (1..=64).contains(n) => (*n as usize).div_ceil(8).next_power_of_two(),
            _ => return Err(wrong()),
        };
        if bytes.len() != width {
            return Err(wrong());
        }
        let mut word = [0u8; 8];
        word[..width].copy_from_slice(bytes);
        let raw = u64::from_le_bytes(word);
        Ok(match ty {
            ValueType::F64 => TableCell::Real(f64::from_bits(raw)),
            ValueType::Bool => TableCell::Bool(raw != 0),
            ValueType::Integer(_) => {
                let shift = 64 - 8 * width as u32;
                TableCell::Integer(i128::from(((raw << shift) as i64) >> shift))
            }
            _ => TableCell::Integer(i128::from(raw)),
        })
    }

    /// The value of the param at `path`, from the bytes of its net; a refusal names the param.
    pub(crate) fn of_param(path: &str, ty: &ValueType, bytes: &[u8]) -> Result<TableCell, Failure> {
        TableCell::decode_param(ty, bytes).map_err(|failure| Failure::Backend(format!("the param `{path}`: {failure}")))
    }

    /// The value of `bytes`, laid out as a carrier of `ty`. Bytes of another length than the
    /// layout's are a `Failure`, never a truncated value.
    pub fn decode(ty: &ValueType, bytes: &[u8]) -> Result<TableCell, Failure> {
        if NumberCell::is_number_width(ty) {
            return NumberCell::decode(ty, bytes);
        }
        let refused = |why: String| Failure::Backend(format!("cannot decode a value of type {ty}: {why}"));
        let layout = CarrierLayout::of(ty).ok_or_else(|| refused("no carrier holds it".into()))?;
        if bytes.len() != layout.size as usize {
            return Err(refused(format!("{} bytes where its layout holds {}", bytes.len(), layout.size)));
        }
        let field = layout.fields.get(0).ok_or_else(|| refused("its layout has no field".into()))?;
        let at = field.offset as usize;
        let le = |n: usize| {
            let mut word = [0u8; 8];
            word[..n].copy_from_slice(&bytes[at..at + n]);
            u64::from_le_bytes(word)
        };
        // a signed leaf of `n` bytes, sign-extended
        let signed = |n: usize| {
            let shift = 64 - 8 * n as u32;
            i128::from(((le(n) << shift) as i64) >> shift)
        };
        Ok(match field.leaf {
            leaf::BOOL => TableCell::Bool(bytes[at] != 0),
            leaf::F64 => TableCell::Real(f64::from_bits(le(8))),
            leaf::U8 => TableCell::Integer(i128::from(le(1))),
            leaf::U16 => TableCell::Integer(i128::from(le(2))),
            leaf::U32 => TableCell::Integer(i128::from(le(4))),
            leaf::U64 => TableCell::Integer(i128::from(le(8))),
            leaf::I8 => TableCell::Integer(signed(1)),
            leaf::I16 => TableCell::Integer(signed(2)),
            leaf::I32 => TableCell::Integer(signed(4)),
            leaf::I64 => TableCell::Integer(signed(8)),
            other => return Err(refused(format!("leaf {other} is no value a table shows"))),
        })
    }
}

impl Table {
    /// The table of `rows` under the columns `names`, none of which shows a probe.
    pub fn new(names: Vec<String>, rows: TableRows) -> Table {
        Table { columns: names, rows, shown: Vec::new(), row_shown: Vec::new(), fast_step: None, resolution: TickResolution::default() }
    }

    /// The table of `rows` under `columns`.
    pub fn of(columns: Vec<TableColumn>, rows: TableRows) -> Table {
        let (columns, shown) = columns.into_iter().map(|column| (column.name, column.shown)).unzip();
        Table { columns, rows, shown, row_shown: Vec::new(), fast_step: None, resolution: TickResolution::default() }
    }

    /// What the column at `column` shows.
    pub fn shown(&self, column: usize) -> &Shown {
        self.shown.get(column).unwrap_or(&Shown::Other)
    }

    /// What the row at `row` shows, in a table whose rows are signals.
    pub fn row_shown(&self, row: usize) -> &Shown {
        self.row_shown.get(row).unwrap_or(&Shown::Other)
    }

    /// The columns, each with what it shows.
    pub(crate) fn named_columns(&self) -> impl Iterator<Item = TableColumn> + '_ {
        self.columns.iter().enumerate().map(|(at, name)| TableColumn { name: name.clone(), shown: self.shown(at).clone() })
    }

    /// The signal whose phasor the columns `at` and `at + 1` are, with the place of its probe.
    pub(crate) fn phasor(&self, at: usize) -> Option<(&str, Option<usize>)> {
        match (self.shown(at), self.shown(at + 1)) {
            (Shown::Magnitude { signal, probe }, Shown::Phase { signal: paired, .. }) if signal == paired => Some((signal.as_str(), *probe)),
            _ => None,
        }
    }

    /// Names `columns` after the table's own; the rows are the caller's to extend.
    pub(crate) fn extend_columns(&mut self, columns: impl IntoIterator<Item = TableColumn>) {
        self.shown.resize(self.columns.len(), Shown::Other);
        for column in columns {
            self.columns.push(column.name);
            self.shown.push(column.shown);
        }
    }

    /// Adds the row `cells`, which shows `shown`.
    pub(crate) fn push_row(&mut self, cells: Vec<TableCell>, shown: Shown) {
        self.row_shown.resize(self.rows.len(), Shown::Other);
        self.row_shown.push(shown);
        self.rows.push(cells);
    }

    /// The table as a plot reads it: a cell of a number width (`f16`, `f32`, `f128`, an integer wider than 64 bits) is the
    /// nearest `f64` (Q2 (c): the plot is the one place a value goes through an `f64`).
    pub fn plotted(&self) -> Table {
        let plot = |cell: &TableCell| match cell {
            TableCell::Float(float) => TableCell::Real(float.nearest_f64()),
            TableCell::Wide(wide) => TableCell::Real(wide.nearest_f64()),
            other => other.clone(),
        };
        let rows = self.rows.iter().map(|row| row.iter().map(plot).collect()).collect();
        Table { columns: self.columns.clone(), rows, shown: self.shown.clone(), row_shown: self.row_shown.clone(), fast_step: self.fast_step, resolution: self.resolution }
    }

    /// The table with each column that holds composite values replaced by one column per leaf, named
    /// `<column>.<leaf>` (`<column>[k]` for an element, `<column>` itself for an enum's variant, whose
    /// payload leaves are `<column>.<Variant>.<field>`): the form CSV and a plot need (D13). The leaves
    /// of a column are those of every row, in the order each first appears; a row a leaf does not
    /// exist in (another variant, the `value` of an absent `Option`) is the absent cell. A row with no cell for a
    /// column, or a plain cell where the column holds composite values, is a `Failure`: the host fills nothing in.
    /// Where [each row is a signal](Table::has_a_row_per_signal) the plain values of such a column keep the column
    /// `<column>`, and each row is absent in the columns it has no value for.
    /// `with_text` keeps the leaves that are text (a
    /// variant's name); a plot has no use for them.
    pub fn expanded(&self, with_text: bool) -> Result<Table, Failure> {
        let mut columns = Vec::new();
        let mut source: Vec<(usize, Option<String>)> = Vec::new();
        for (c, name) in self.columns.iter().enumerate() {
            let mut leaves: Vec<String> = Vec::new();
            for row in &self.rows {
                if let Some(TableCell::Composite(value)) = row.get(c) {
                    for (leaf, cell) in value.leaves() {
                        if (with_text || !matches!(cell, TableCell::Text(_) | TableCell::Logic(_))) && !leaves.contains(&leaf) {
                            leaves.push(leaf);
                        }
                    }
                }
            }
            let is_plain = |cell: &TableCell| !matches!(cell, TableCell::Composite(_) | TableCell::Absent);
            let is_mixed = !leaves.is_empty() && self.has_a_row_per_signal() && self.rows.iter().any(|row| row.get(c).is_some_and(is_plain));
            if is_mixed && !leaves.iter().any(String::is_empty) {
                leaves.insert(0, String::new());
            }
            if leaves.is_empty() {
                columns.push(TableColumn { name: name.clone(), shown: self.shown(c).clone() });
                source.push((c, None));
                continue;
            }
            for leaf in leaves {
                let name = if leaf.is_empty() { name.clone() } else if leaf.starts_with('[') { format!("{name}{leaf}") } else { format!("{name}.{leaf}") };
                columns.push(TableColumn { name, shown: self.shown(c).clone() });
                source.push((c, Some(leaf)));
            }
        }
        let rows = self
            .rows
            .iter()
            .enumerate()
            .map(|(r, row)| {
                source
                    .iter()
                    .map(|(c, leaf)| match (leaf, row.get(*c)) {
                        (None, Some(cell)) => Ok(cell.clone()),
                        (Some(leaf), Some(TableCell::Composite(value))) => Ok(value.leaf(leaf).unwrap_or(TableCell::Absent)),
                        (Some(_), Some(TableCell::Absent)) => Ok(TableCell::Absent),
                        (Some(leaf), Some(cell)) if self.has_a_row_per_signal() => Ok(if leaf.is_empty() { cell.clone() } else { TableCell::Absent }),
                        (Some(_), Some(_)) => Err(Failure::Backend(format!("row {r}, column `{}` holds a plain value where the other rows hold composite ones", self.columns[*c]))),
                        (_, None) => Err(Failure::Backend(format!("row {r} has no cell for column `{}`", self.columns[*c]))),
                    })
                    .collect::<Result<Vec<_>, Failure>>()
            })
            .collect::<Result<Vec<_>, Failure>>()?;
        Ok(Table { row_shown: self.row_shown.clone(), fast_step: self.fast_step, ..Table::of(columns, rows.into()) })
    }

    /// Whether the rows are signals, each with a type of its own, as an operating point's are: the table whose
    /// first column is `signal`, which is the label of no probe.
    fn has_a_row_per_signal(&self) -> bool {
        self.columns.first().is_some_and(|column| column == "signal")
    }

    /// This table with the columns `names` after its own, `cells` giving those of each row.
    pub(crate) fn beside(mut self, names: Vec<String>, cells: Vec<Vec<TableCell>>) -> Table {
        self.extend_columns(names.into_iter().map(TableColumn::from));
        for (row, cells) in cells.into_iter().enumerate() {
            self.rows[row].extend(cells);
        }
        self
    }

    /// This table without its last `count` columns.
    pub(crate) fn without_last(&self, count: usize) -> Table {
        let kept = self.columns.len().saturating_sub(count);
        let rows = self.rows.iter().map(|row| row.iter().take(kept).cloned().collect()).collect();
        Table { row_shown: self.row_shown.clone(), fast_step: self.fast_step, ..Table::of(self.named_columns().take(kept).collect(), rows) }
    }

    /// The operating point: columns `signal` and `value`, one row per probe in order. `net`
    /// gives the bytes of a discrete net by its path, all of them or a range; `flows` and `term` are those of [`Table::point`].
    pub fn operating_point(probes: &[Probe], result: &DcAnalysisResult, flows: &[Vec<FlowTerm>], net: &dyn Fn(&str, Option<Range<u64>>) -> Option<Vec<u8>>, term: &dyn Fn(&str, &str) -> Option<f64>, variable: &dyn Fn(&str, &str) -> Option<VariableValue>) -> Result<Table, Failure> {
        Ok(Table::signals(probes, Table::point(probes, result, flows, net, term, variable)?))
    }

    /// The shape of an operating point's table: columns `signal` and `value`, one row per probe, `values` holding the
    /// value of each probe in order.
    pub(crate) fn signals(probes: &[Probe], values: Vec<TableCell>) -> Table {
        let rows = probes.iter().zip(values).map(|(probe, value)| vec![TableCell::Text(probe.label()), value]).collect();
        Table { row_shown: (0..probes.len()).map(Shown::Probe).collect(), ..Table::new(vec!["signal".into(), "value".into()], rows) }
    }

    /// The value of every probe at one operating point, in order. The current of a branch that is no potential branch is the sum
    /// of the terms `flows` gives at its probe's place, each read by `term` as what it adds to the branch at the solution just
    /// taken (a charge term adds nothing at an operating point, where the time derivative is zero), and `variable` what an operating-point variable of
    /// an instance gave at it.
    pub fn point(probes: &[Probe], result: &DcAnalysisResult, flows: &[Vec<FlowTerm>], net: &dyn Fn(&str, Option<Range<u64>>) -> Option<Vec<u8>>, term: &dyn Fn(&str, &str) -> Option<f64>, variable: &dyn Fn(&str, &str) -> Option<VariableValue>) -> Result<Vec<TableCell>, Failure> {
        probes
            .iter()
            .enumerate()
            .map(|(at, probe)| {
                let value = match probe {
                    Probe::Node { id, minus, .. } => Probe::potential(id, minus.as_ref(), |node| result.get_node(node)).map(TableCell::Real),
                    Probe::Flow { branch, .. } => result.get_branch(branch.clone()).map(TableCell::Real),
                    Probe::Net { path, value_type: ty, .. } => net(path, None).map(|bytes| TableCell::decode(ty, &bytes)).transpose()?,
                    Probe::Param { path, value_type: ty } => net(path, None).map(|bytes| TableCell::of_param(path, ty, &bytes)).transpose()?,
                    Probe::Shaped { path, shape, leaf, .. } => {
                        // of an array, the bytes of an element asked for and no other
                        let part = ArrayPart::of(shape, leaf.as_deref());
                        net(path, Some(part.range())).map(|bytes| Probe::shown(&part.shape, part.leaf.as_deref(), &bytes)).transpose()?
                    }
                    Probe::Current { .. } => probe.sum_of_flows(Table::current_terms(probe, flows, at)?, |asked| term(&asked.instance, &asked.term), |branch| result.get_branch(branch.clone())).map(TableCell::Real),
                    Probe::Empty { .. } => Some(Probe::empty_array()),
                    Probe::Constant { cell, .. } => Some(cell.clone()),
                    Probe::OperatingPointVariable { path, instance, name, value_type, shape, .. } => variable(instance, name).map(|value| ObservablePath::cell(path, value_type, shape.as_ref(), value.reading())).transpose()?,
                };
                value.ok_or_else(|| Failure::Backend(format!("the operating point holds no value for `{}`", probe.label())))
            })
            .collect()
    }

    /// The transfer function: columns `quantity` and `value`, the rows `gain`, `input_impedance`
    /// and `output_impedance` in that order (ngspice's `.tf` names them so). The
    /// solver's fields are `input_resistance` and `output_resistance`: for a resistive input
    /// they are the same number.
    pub fn transfer(result: &TransferFunctionAnalysisResult) -> Table {
        let rows = [("gain", result.gain), ("input_impedance", result.input_resistance), ("output_impedance", result.output_resistance)]
            .into_iter()
            .map(|(quantity, value)| vec![TableCell::Text(quantity.into()), TableCell::Real(value)])
            .collect();
        Table::new(vec!["quantity".into(), "value".into()], rows)
    }

    /// The poles and zeros: columns `kind`, `real` and `imag` (radians per second), one row per
    /// pole then one per zero, each in the solver's order.
    pub fn roots(result: &PoleZeroResult) -> Table {
        let kinds = [("pole", &result.poles), ("zero", &result.zeros)];
        let rows = kinds
            .into_iter()
            .flat_map(|(kind, roots)| roots.iter().map(move |root| vec![TableCell::Text(kind.into()), TableCell::Real(root.re), TableCell::Real(root.im)]))
            .collect();
        Table::new(vec!["kind".into(), "real".into(), "imag".into()], rows)
    }

    /// The sensitivities: the column `param` (the full path), then `d(<label>)` per probe; one row
    /// per `wrt` entry in order. `outputs[i]` is the key the result holds the derivative of
    /// `probes[i]` under: the label of the net the solver differentiated, or of a flow term's instance. Where the solver says a derivative is
    /// missing its code stands in the cell; one the result lacks is a `Failure`, never a zero; that of a node that is ground is the zero it is.
    pub fn sensitivities(probes: &[Probe], outputs: &[String], wrt: &[ParamPath], result: &SensitivityResult) -> Result<Table, Failure> {
        let mut columns = vec!["param".to_string()];
        columns.extend(probes.iter().map(|probe| format!("d({})", probe.label())));
        let rows = wrt
            .iter()
            .map(|param| {
                let mut row = vec![TableCell::Text(param.label())];
                for (probe, output) in probes.iter().zip(outputs) {
                    if let Some(missing) = result.missing(output, &param.instance, &param.param) {
                        row.push(TableCell::Text(NoGradient::from(missing).code().to_string()));
                        continue;
                    }
                    let derivative = if probe.is_ground() { Some(0.0) } else { result.get(output, &param.instance, &param.param) };
                    let missing = || Failure::Backend(format!("the sensitivity holds no derivative of `{}` by `{}`", probe.label(), param.label()));
                    row.push(TableCell::Real(derivative.ok_or_else(missing)?));
                }
                Ok(row)
            })
            .collect::<Result<Vec<_>, Failure>>()?;
        Ok(Table::new(columns, rows.into()))
    }

    /// A DC sweep: the column `swept` (the param's full path), then one column per probe; one
    /// row per point, `points` giving the swept value and the probes' values at it.
    pub fn sweep(swept: &str, probes: &[Probe], points: Vec<(f64, Vec<TableCell>)>) -> Table {
        let mut table = Table::sweep_columns(swept, probes);
        table.rows = points.into_iter().map(|(value, cells)| Table::sweep_row(value, cells)).collect();
        table
    }

    /// The columns of [`Table::sweep`], with no row.
    pub(crate) fn sweep_columns(swept: &str, probes: &[Probe]) -> Table {
        let mut columns = vec![TableColumn::from(swept)];
        columns.extend(probes.iter().enumerate().map(|(at, probe)| TableColumn::probe(probe.label(), at)));
        Table::of(columns, TableRows::default())
    }

    /// The row of [`Table::sweep`] at the swept `value`, `cells` holding the probes' values there.
    pub(crate) fn sweep_row(value: f64, cells: Vec<TableCell>) -> Vec<TableCell> {
        let mut row = vec![TableCell::Real(value)];
        row.extend(cells);
        row
    }

    /// An AC sweep: the column `freq`, then `mag(<path>)` and `phase(<path>)` per probe, the
    /// phase in degrees; one row per frequency. An operating-point variable is the column `<path>`, its value at the
    /// operating point the sweep is linearized at (§21 rule 6), the same in every row, which `variable` gives. The phasor
    /// of an explicit node, and the current of a branch that is no potential branch, is the sum of the terms `flows` gives at its probe's place, which the sweep
    /// was asked for (`AcSolver::with_terms`). A discrete net has no phasor: `E0801`.
    pub fn frequency(probes: &[Probe], result: &AcAnalysisResult, flows: &[Vec<FlowTerm>], variable: &dyn Fn(&str, &str) -> Option<VariableValue>) -> Result<Table, Failure> {
        let mut table = Table::frequency_columns(probes)?;
        table.rows = result.iter().map(|step| Table::frequency_row(probes, step, flows, variable)).collect::<Result<Vec<_>, Failure>>()?.into();
        Ok(table)
    }

    /// The columns of [`Table::frequency`], with no row.
    pub(crate) fn frequency_columns(probes: &[Probe]) -> Result<Table, Failure> {
        let mut columns = vec![TableColumn::from("freq")];
        for (at, probe) in probes.iter().enumerate() {
            if probe.is_held_variable() {
                columns.push(TableColumn::probe(probe.label(), at));
                continue;
            }
            if let Some(refusal) = probe.without_phasor() {
                return Err(refusal);
            }
            columns.push(TableColumn::magnitude(probe.label(), Some(at)));
            columns.push(TableColumn::phase(probe.label(), Some(at)));
        }
        Ok(Table::of(columns, TableRows::default()))
    }

    /// The row of [`Table::frequency`] for one solved `step`.
    pub(crate) fn frequency_row(probes: &[Probe], step: &AcAnalysisStep, flows: &[Vec<FlowTerm>], variable: &dyn Fn(&str, &str) -> Option<VariableValue>) -> Result<Vec<TableCell>, Failure> {
        let mut row = vec![TableCell::Real(step.frequency)];
        for (at, probe) in probes.iter().enumerate() {
            if probe.is_held_variable() {
                row.push(Table::operating_point_cell(probe, variable)?);
                continue;
            }
            let phasor = match probe {
                Probe::Node { id, minus, .. } => Probe::potential(id, minus.as_ref(), |node| step.get_node(node).copied()),
                Probe::Flow { branch, .. } => step.get_branch(branch.clone()).copied(),
                Probe::Current { .. } => probe.sum_of_flows(Table::current_terms(probe, flows, at)?, |term| step.term_phasor(term), |branch| step.get_branch(branch.clone()).copied()),
                Probe::OperatingPointVariable { .. } => Table::terms_of(probe, flows, at)?.iter().map(|term| step.term_phasor(term)).sum(),
                Probe::Net { .. } | Probe::Param { .. } | Probe::Shaped { .. } | Probe::Empty { .. } | Probe::Constant { .. } => None,
            };
            let phasor = phasor.ok_or_else(|| Failure::Backend(format!("the step at {} Hz holds no value for `{}`", step.frequency, probe.label())))?;
            row.push(TableCell::Real(phasor.norm()));
            row.push(TableCell::Real(phasor.arg().to_degrees()));
        }
        Ok(row)
    }

    /// The cell of the operating-point variable `probe` at the solution `variable` reads it from.
    fn operating_point_cell(probe: &Probe, variable: &dyn Fn(&str, &str) -> Option<VariableValue>) -> Result<TableCell, Failure> {
        let Probe::OperatingPointVariable { path, instance, name, value_type, shape, .. } = probe else {
            return Err(Failure::Backend(format!("`{}` is no operating-point variable", probe.label())));
        };
        let value = variable(instance, name).ok_or_else(|| Failure::Backend(format!("the operating point holds no value for `{path}`")))?;
        ObservablePath::cell(path, value_type, shape.as_ref(), value.reading())
    }

    /// This table with the column `<path>` of each operating-point variable among `probes` appended, the variable's value at
    /// the operating point the run is linearized at (§21 rule 6) in every row: what a `noise` run prints of them.
    pub fn with_operating_point_variables(mut self, probes: &[Probe], variable: &dyn Fn(&str, &str) -> Option<VariableValue>) -> Result<Table, Failure> {
        let cells = Table::operating_point_cells(probes, variable)?;
        self.extend_columns(Table::held_columns(probes));
        self.rows.iter_mut().for_each(|row| row.extend(cells.iter().cloned()));
        Ok(self)
    }

    /// The columns of the operating-point variables among `probes`, in order.
    pub(crate) fn held_columns(probes: &[Probe]) -> Vec<TableColumn> {
        probes.iter().enumerate().filter(|(_, probe)| probe.is_held_variable()).map(|(at, probe)| TableColumn::probe(probe.label(), at)).collect()
    }

    /// The cell of each operating-point variable among `probes`, in the order of [`Table::held_columns`].
    pub(crate) fn operating_point_cells(probes: &[Probe], variable: &dyn Fn(&str, &str) -> Option<VariableValue>) -> Result<Vec<TableCell>, Failure> {
        probes.iter().filter(|probe| probe.is_held_variable()).map(|probe| Table::operating_point_cell(probe, variable)).collect()
    }

    /// A noise run: the column `freq`, `onoise`, and `inoise` when the run has an input; one row
    /// per frequency, the densities in the report's unit.
    pub fn noise(report: &NoiseReport) -> Table {
        let mut table = Table::noise_columns(report.input.is_some());
        table.rows = report
            .frequencies
            .iter()
            .enumerate()
            .map(|(k, frequency)| Table::noise_row(*frequency, report.output[k], report.input.as_ref().map(|input| input[k])))
            .collect();
        table
    }

    /// The columns of [`Table::noise`] for a run that has an input or not, with no row.
    pub(crate) fn noise_columns(has_input: bool) -> Table {
        let mut columns = vec!["freq".to_string(), "onoise".to_string()];
        if has_input {
            columns.push("inoise".into());
        }
        Table::new(columns, TableRows::default())
    }

    /// The row of [`Table::noise`] at `frequency`, `output` and `input` being densities.
    pub(crate) fn noise_row(frequency: f64, output: f64, input: Option<f64>) -> Vec<TableCell> {
        let mut row = vec![TableCell::Real(frequency), TableCell::Real(output)];
        row.extend(input.map(TableCell::Real));
        row
    }

    /// The summary lines a noise run prints after its rows: `onoise_total`, and `inoise_total`
    /// with an input, each as a name and a value. A run that a `finish` ended at its operating point swept no frequency
    /// (§19 rule 5), so it has no band and no total.
    pub fn summary(report: &NoiseReport) -> Vec<(String, f64)> {
        if report.frequencies.is_empty() {
            return Vec::new();
        }
        let mut lines = vec![("onoise_total".to_string(), report.output_total)];
        if let Some(total) = report.input_total {
            lines.push(("inoise_total".to_string(), total));
        }
        lines
    }

    /// A transient: the column `time`, then one column per probe; one row per step the result
    /// keeps, in time order.
    pub fn transient(probes: &[Probe], result: &TransientAnalysisResult) -> Result<Table, Failure> {
        Table::transient_with(probes, result, &[], &[])
    }

    /// [`Table::transient`], a param no net holds read from `held` at each step's time, and the current of a branch that is no
    /// potential branch as the sum of the terms `flows` gives at its probe's place, which the run recorded
    /// (`PssAnalysisOptions::record_terms`).
    pub fn transient_with(probes: &[Probe], result: &TransientAnalysisResult, held: &[Held], flows: &[Vec<FlowTerm>]) -> Result<Table, Failure> {
        let mut columns = vec![TableColumn::from("time")];
        columns.extend(probes.iter().enumerate().map(|(at, probe)| TableColumn::probe(probe.label(), at)));
        let rows = result
            .iter()
            .map(|step| {
                let mut row = vec![TableCell::Real(step.time())];
                for (at, probe) in probes.iter().enumerate() {
                    let value = match probe {
                        Probe::Node { id, minus, .. } => Probe::potential(id, minus.as_ref(), |node| step.get_node(node)).map(TableCell::Real),
                        Probe::Flow { branch, .. } => step.get_branch(branch.clone()).map(TableCell::Real),
                        Probe::Net { path, value_type: ty, .. } => step.digital_named(path).map(|bytes| TableCell::decode(ty, bytes)).transpose()?,
                        // a composite param is the host's own value; any other shaped probe reads its net
                        Probe::Shaped { path, shape, leaf, .. } => match held.iter().find(|h| h.shows(path, leaf.as_deref())) {
                            Some(found) => Some(found.cell_at(step.time())),
                            None => step.printed_net(path).map(|bytes| Probe::shown(shape, leaf.as_deref(), &bytes)).transpose()?,
                        },
                        Probe::Param { path, value_type: ty } => match step.digital_named(path) {
                            Some(bytes) => Some(TableCell::of_param(path, ty, bytes)?),
                            None => held.iter().find(|h| h.path == *path).map(|h| h.cell_at(step.time())),
                        },
                        Probe::Current { .. } => probe.sum_of_flows(Table::current_terms(probe, flows, at)?, |term| step.term_value(term), |branch| step.get_branch(branch.clone())).map(TableCell::Real),
                        Probe::Empty { .. } => Some(Probe::empty_array()),
                        Probe::Constant { cell, .. } => Some(cell.clone()),
                        Probe::OperatingPointVariable { path, instance, name, value_type, shape, .. } => {
                            step.variable_value(instance, name).map(|value| ObservablePath::cell(path, value_type, shape.as_ref(), value.reading())).transpose()?
                        }
                    };
                    let missing = || Failure::Backend(format!("the step at {} holds no value for `{}`", step.time(), probe.label()));
                    row.push(value.ok_or_else(missing)?);
                }
                Ok(row)
            })
            .collect::<Result<Vec<_>, Failure>>()?;
        Ok(Table::of(columns, rows.into()))
    }

    /// The terms of the current `probe` at the place `at`: none for a current that is branch unknowns alone.
    fn current_terms<'f>(probe: &Probe, flows: &'f [Vec<FlowTerm>], at: usize) -> Result<&'f [FlowTerm], Failure> {
        if probe.has_flow_terms() { Table::terms_of(probe, flows, at) } else { Ok(&[]) }
    }

    /// The terms `flows` holds for `probe`, a current or an explicit node, at the place `at`. None is a refusal, never a sum of nothing.
    fn terms_of<'f>(probe: &Probe, flows: &'f [Vec<FlowTerm>], at: usize) -> Result<&'f [FlowTerm], Failure> {
        let missing = || Failure::Host { code: "E0801", message: format!("`{}` is read from the terms of its instance and this result records none for it", probe.label()) };
        flows.get(at).map(Vec::as_slice).filter(|terms| !terms.is_empty()).ok_or_else(missing)
    }

    /// The table on a print grid: one row per multiple `k*step` of `step`
    /// not past `stop`, from the first multiple not before `from`. The first column is the time;
    /// a real column is interpolated linearly between the two accepted steps around the time (a
    /// time that is an accepted step gives that step's value), a `bool` or integer column holds
    /// the last step at or before it; a real column whose next row is not real is a `Failure`. A
    /// multiple before the first step the table holds (a run that dropped its start, `from`) is
    /// not a row; one past its last step by more than rounding is a `Failure`.
    pub fn on_grid(&self, step: f64, from: f64, stop: f64) -> Result<Table, Failure> {
        let time = |row: &Vec<TableCell>| match row.first() {
            Some(TableCell::Real(t)) => Ok(*t),
            _ => Err(Failure::Backend("a table with no time in its first column has no print grid".into())),
        };
        let times = self.rows.iter().map(time).collect::<Result<Vec<f64>, Failure>>()?;
        let (Some(&first), Some(&last)) = (times.first(), times.last()) else { return Ok(self.clone()) };
        let grid = PrintGrid { step, resolution: self.resolution };
        let mut rows = Vec::new();
        for k in grid.first_from(from)..=grid.last_to(stop) {
            let at = grid.time(k);
            if !grid.takes(at, first) {
                continue;
            }
            if !grid.takes(last, at) {
                return Err(Failure::Backend(format!("the print grid reaches {at}, past the last step of the run at {last}")));
            }
            // the last step at or before `at`, and the last one on its tick or before, whose values a held column shows
            let lo = times.partition_point(|t| *t <= at).saturating_sub(1);
            let held = times.partition_point(|t| grid.takes(at, *t)).saturating_sub(1);
            let mut row = vec![TableCell::Real(at)];
            for column in 1..self.columns.len() {
                let low = &self.rows[lo][column];
                let value = match (low, self.rows.get(lo + 1)) {
                    _ if times[lo] == at || at > last => low.clone(),
                    (TableCell::Real(a), Some(next)) => match &next[column] {
                        TableCell::Real(b) => TableCell::Real(a + (b - a) * (at - times[lo]) / (times[lo + 1] - times[lo])),
                        _ => return Err(Failure::Backend(format!("column `{}` is real at {} and not at the next step: it cannot be interpolated", self.columns[column], times[lo]))),
                    },
                    _ => self.rows[held][column].clone(),
                };
                row.push(value);
            }
            rows.push(row);
        }
        Ok(Table { fast_step: self.fast_step, resolution: self.resolution, ..Table::of(self.named_columns().collect(), rows.into()) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use num_complex::Complex;
    use piperine_solver::prelude::{NodeIdentifier, TransferType};

    /// A table of one run of four columns, and its times.
    struct SampleTable;

    impl SampleTable {
        /// time, a real, a bool, an integer.
        fn run(steps: &[(f64, f64, bool, i128)]) -> Table {
            Table::new(vec!["time".into(), "v".into(), "b".into(), "n".into()], steps.iter().map(|(t, v, b, n)| vec![TableCell::Real(*t), TableCell::Real(*v), TableCell::Bool(*b), TableCell::Integer(*n)]).collect())
        }

        fn times(table: &Table) -> Vec<f64> {
            table.rows.iter().map(|r| if let TableCell::Real(t) = r[0] { t } else { panic!("a time") }).collect()
        }

        /// An `Option<u8>` cell: `None`, or `Some(n)`.
        fn option(held: Option<i128>) -> TableCell {
            let (variant, form) = if held.is_some() { ("Some", piperine_ir::TypeFieldsForm::Tuple) } else { ("None", piperine_ir::TypeFieldsForm::Unit) };
            let fields = held.map(|n| ("0".to_string(), CompositeCell::Scalar(TableCell::Integer(n)))).into_iter().collect();
            TableCell::Composite(Box::new(CompositeCell::Variant { enum_name: "Option".into(), variant: variant.into(), form, optional: true, fields }))
        }
    }

    #[test]
    fn a_print_grid_has_one_row_per_multiple() {
        // CLI-11 AC 4: accepted steps at 0, 0.3, 0.7, 1, 2.5; step 1, stop 2.5: the multiples
        // 0, 1, 2 are not past 2.5 and 3 is
        let table = SampleTable::run(&[(0.0, 0.0, false, 0), (0.3, 3.0, false, 0), (0.7, 1.0, false, 0), (1.0, 9.0, false, 0), (2.5, 0.0, false, 0)]);
        let grid = table.on_grid(1.0, 0.0, 2.5).expect("grid");
        assert_eq!(SampleTable::times(&grid), [0.0, 1.0, 2.0]);
        assert_eq!(grid.columns, table.columns);
        // a stop that is a multiple keeps it: 0.5, 1.0 with stop 1.0 and step 0.5 is 3 rows
        let table = SampleTable::run(&[(0.0, 0.0, false, 0), (1.0, 1.0, false, 0)]);
        assert_eq!(SampleTable::times(&table.on_grid(0.5, 0.0, 1.0).expect("grid")), [0.0, 0.5, 1.0]);
        // CLI-11 AC 4, `from`: the rows start at the first multiple not before `from` (0.5:
        // multiples 1 and 2); the table starts at 0.6, as a run with `record_from` 0.5 would
        let table = SampleTable::run(&[(0.6, 6.0, false, 0), (1.5, 15.0, false, 0), (2.0, 20.0, false, 0)]);
        assert_eq!(SampleTable::times(&table.on_grid(1.0, 0.5, 2.0).expect("grid")), [1.0, 2.0]);
        // a multiple before the first kept step is no row: from 0.5 against a table from 1.2
        let table = SampleTable::run(&[(1.2, 1.0, false, 0), (2.0, 2.0, false, 0)]);
        assert_eq!(SampleTable::times(&table.on_grid(1.0, 0.5, 2.0).expect("grid")), [2.0]);
    }

    #[test]
    fn a_step_at_the_instant_of_a_row_is_in_it_far_from_the_start() {
        // the edges `start + j * step` as a run tells them, in whole femtoseconds, and the rows `k * step`: at these times
        // the two numbers of one instant differ by units in the last place
        for (start, step, femtoseconds) in [(4_i64, 1e-6, 1_000_000_000_i64), (64, 1e-7, 100_000_000), (1000, 3.3e-8, 33_000_000)] {
            let first = start * 1_000_000_000_000_000 / femtoseconds + 1;
            let edges: Vec<(f64, f64, bool, i128)> = (0..100).map(|j| (((first + j) * femtoseconds) as f64 / 1e15, 0.0, false, i128::from(j))).collect();
            let grid = SampleTable::run(&edges).on_grid(step, edges[0].0, edges[99].0).expect("grid");
            let counts: Vec<&TableCell> = grid.rows.iter().map(|row| &row[3]).collect();
            assert_eq!(counts, (0..100).map(TableCell::Integer).collect::<Vec<_>>().iter().collect::<Vec<_>>(), "start {start} step {step:e}");
        }
    }

    #[test]
    fn continuous_is_interpolated_and_discrete_is_held() {
        // CLI-11 AC 5: v is 1 at 0.7 and 9 at 1.0, so at 0.9 it is 1 + 8 * 0.2 / 0.3 = 6.333...;
        // at 1.0, an accepted step, it is that step's 9 exactly; b and n hold the last step at
        // or before the time: at 0.9 the values of 0.7, at 1.0 those of 1.0
        let table = SampleTable::run(&[(0.0, 0.0, false, 0), (0.7, 1.0, true, 7), (1.0, 9.0, false, 10), (2.0, 3.0, true, 20)]);
        let grid = table.on_grid(0.3, 0.0, 1.8).expect("grid");
        let at = |t: f64| grid.rows.iter().find(|r| r[0] == TableCell::Real(t)).unwrap_or_else(|| panic!("no row at {t}: {grid:?}")).clone();
        // the multiples of 0.3 are k * 0.3 as the grid computes them
        let t09 = 3.0 * 0.3;
        let TableCell::Real(v) = at(t09)[1] else { panic!("a real") };
        assert!((v - (1.0 + 8.0 * (t09 - 0.7) / 0.3)).abs() <= 1e-12, "{v}");
        assert_eq!(at(t09)[2], TableCell::Bool(true));
        assert_eq!(at(t09)[3], TableCell::Integer(7));
        // the exact step: a grid of 1.0 over the same table
        let grid = table.on_grid(1.0, 0.0, 2.0).expect("grid");
        assert_eq!(grid.rows[1], vec![TableCell::Real(1.0), TableCell::Real(9.0), TableCell::Bool(false), TableCell::Integer(10)]);
        assert_eq!(grid.rows[2], vec![TableCell::Real(2.0), TableCell::Real(3.0), TableCell::Bool(true), TableCell::Integer(20)]);
        // a real is interpolated between two steps and a bool is held: at 0.5 between 1.0 and 3.0
        // the real is 2.0 and the bool is still false
        let table = Table::new(vec!["time".into(), "v".into(), "b".into()], vec![
                vec![TableCell::Real(0.0), TableCell::Real(1.0), TableCell::Bool(false)],
                vec![TableCell::Real(1.0), TableCell::Real(3.0), TableCell::Bool(true)],
            ].into());
        let grid = table.on_grid(0.5, 0.0, 1.0).expect("grid");
        assert_eq!(grid.rows[1], vec![TableCell::Real(0.5), TableCell::Real(2.0), TableCell::Bool(false)]);
        assert_eq!(grid.rows[2], vec![TableCell::Real(1.0), TableCell::Real(3.0), TableCell::Bool(true)]);
    }

    #[test]
    fn a_grid_wider_than_the_run_is_the_row_at_zero() {
        // edge case: `print_step` greater than `stop` gives the single row at time 0
        let table = SampleTable::run(&[(0.0, 4.0, true, 1), (1.0, 8.0, false, 2), (2.5, 9.0, false, 3)]);
        let grid = table.on_grid(10.0, 0.0, 2.5).expect("grid");
        assert_eq!(grid.rows, [vec![TableCell::Real(0.0), TableCell::Real(4.0), TableCell::Bool(true), TableCell::Integer(1)]]);
        // a table the run cut short of `stop` is a failure, never a row held past its end
        assert!(table.on_grid(1.0, 0.0, 3.5).is_err());
    }

    #[test]
    fn a_leaf_a_row_does_not_hold_is_the_absent_cell_and_a_missing_cell_is_a_failure() {
        // part VIII, the absent cell: the `Some.0` leaf of a `None` is `TableCell::Absent`, never an empty text, and the
        // leaves are those of every row; a row with no cell for a column, or a plain cell in a composite column, is
        // a `Failure` the host does not fill in
        let table = Table::new(vec!["time".into(), "o".into()], vec![vec![TableCell::Real(0.0), SampleTable::option(None)], vec![TableCell::Real(1.0), SampleTable::option(Some(7))]].into());
        let expanded = table.expanded(true).expect("every row is readable");
        assert_eq!(expanded.columns, ["time", "o", "o.Some.0"]);
        assert_eq!(expanded.rows[0], [TableCell::Real(0.0), TableCell::Text("None".into()), TableCell::Absent], "no payload in a `None`");
        assert_eq!(expanded.rows[1], [TableCell::Real(1.0), TableCell::Text("Some".into()), TableCell::Integer(7)]);

        let short = Table::new(table.columns.clone(), vec![vec![TableCell::Real(0.0), SampleTable::option(None)], vec![TableCell::Real(1.0)]].into());
        let refused = short.expanded(true).expect_err("a row with no cell for a column");
        assert!(refused.to_string().contains("row 1 has no cell for column `o`"), "{refused}");
        let plain = Table::new(table.columns.clone(), vec![vec![TableCell::Real(0.0), SampleTable::option(Some(1))], vec![TableCell::Real(1.0), TableCell::Integer(2)]].into());
        let refused = plain.expanded(true).expect_err("a plain cell in a composite column");
        assert!(refused.to_string().contains("plain value"), "{refused}");
    }

    #[test]
    fn the_values_of_different_signals_stand_in_one_csv_table() {
        // part VIII: the rows of an operating point are different signals, so its `value` holds plain values and composite
        // ones; the plain ones keep the column and each row is absent where it has no value
        let signal = |label: &str, value: TableCell| vec![TableCell::Text(label.into()), value];
        let table = Table::new(vec!["signal".into(), "value".into()], vec![signal("Top.x", TableCell::Real(1.0)), signal("Top.o", SampleTable::option(Some(7)))].into());
        let expanded = table.expanded(true).expect("every row is readable");
        assert_eq!(expanded.columns, ["signal", "value", "value.Some.0"]);
        assert_eq!(expanded.rows[0], [TableCell::Text("Top.x".into()), TableCell::Real(1.0), TableCell::Absent]);
        assert_eq!(expanded.rows[1], [TableCell::Text("Top.o".into()), TableCell::Text("Some".into()), TableCell::Integer(7)]);
    }

    #[test]
    fn a_real_column_that_stops_being_real_cannot_be_interpolated() {
        // a print grid between two rows needs two reals in a real column; a next row that holds another kind of cell
        // is a `Failure`, never the held low value
        let table = Table::new(vec!["time".into(), "v".into()], vec![vec![TableCell::Real(0.0), TableCell::Real(1.0)], vec![TableCell::Real(1.0), TableCell::Integer(2)]].into());
        let refused = table.on_grid(0.5, 0.0, 1.0).expect_err("0.5 lies between a real and an integer");
        assert!(refused.to_string().contains("column `v`") && refused.to_string().contains("cannot be interpolated"), "{refused}");
    }

    #[test]
    fn a_transfer_table_has_three_rows_in_order() {
        // HII-04 AC 1: columns quantity and value; rows gain, input then output resistance (the
        // solver's field names); a value is the solver's, to the bit
        let result = TransferFunctionAnalysisResult { gain: 0.75, input_resistance: 4000.0, output_resistance: 750.0, tf_type: TransferType::VoltageGain };
        let table = Table::transfer(&result);
        assert_eq!(table.columns, ["quantity", "value"]);
        assert_eq!(
            table.rows,
            [
                vec![TableCell::Text("gain".into()), TableCell::Real(0.75)],
                vec![TableCell::Text("input_impedance".into()), TableCell::Real(4000.0)],
                vec![TableCell::Text("output_impedance".into()), TableCell::Real(750.0)],
            ]
        );
    }

    #[test]
    fn roots_list_poles_then_zeros() {
        // HII-05 AC 1: kind, real, imag; every pole in the solver's order, then every zero
        let result = PoleZeroResult {
            poles: vec![Complex::new(-1.0e3, 2.0e3), Complex::new(-1.0e3, -2.0e3), Complex::new(-5.0, 0.0)],
            zeros: vec![Complex::new(7.0, 0.0)],
        };
        let table = Table::roots(&result);
        assert_eq!(table.columns, ["kind", "real", "imag"]);
        let row = |kind: &str, re: f64, im: f64| vec![TableCell::Text(kind.into()), TableCell::Real(re), TableCell::Real(im)];
        assert_eq!(table.rows, [row("pole", -1.0e3, 2.0e3), row("pole", -1.0e3, -2.0e3), row("pole", -5.0, 0.0), row("zero", 7.0, 0.0)]);
        // no zeros is a legitimate answer: the poles alone
        let none = Table::roots(&PoleZeroResult { poles: vec![Complex::new(-1.0, 0.0)], zeros: Vec::new() });
        assert_eq!(none.rows, [row("pole", -1.0, 0.0)]);
    }

    #[test]
    fn a_sensitivity_table_has_a_row_per_with_respect_to() {
        // HII-06 AC 1: `param`, then `d(<signal>)` per printed signal; one row per `wrt` entry in
        // the order given, each cell the derivative the result holds under that signal's net
        let probes = [
            Probe::Node { path: "Top.out".into(), id: NodeIdentifier::Anonymous(2), minus: None },
            Probe::Node { path: "Top.mid".into(), id: NodeIdentifier::Anonymous(3), minus: None },
        ];
        let outputs = ["v(n2)".to_string(), "v(n3)".to_string()];
        let wrt = [ParamPath { instance: "Top.r2".into(), param: "r".into() }, ParamPath { instance: "Top.r1".into(), param: "r".into() }];
        let mut d = std::collections::HashMap::new();
        for (net, param, value) in [("v(n2)", "Top.r2.r", 6.25e-4), ("v(n2)", "Top.r1.r", -1.875e-3), ("v(n3)", "Top.r2.r", 1.0), ("v(n3)", "Top.r1.r", 2.0)] {
            d.insert((net.to_string(), param.to_string()), value);
        }
        let table = Table::sensitivities(&probes, &outputs, &wrt, &SensitivityResult { derivatives: d, missing: std::collections::HashMap::new() }).expect("table");
        assert_eq!(table.columns, ["param", "d(Top.out)", "d(Top.mid)"]);
        assert_eq!(
            table.rows,
            [
                vec![TableCell::Text("Top.r2.r".into()), TableCell::Real(6.25e-4), TableCell::Real(1.0)],
                vec![TableCell::Text("Top.r1.r".into()), TableCell::Real(-1.875e-3), TableCell::Real(2.0)],
            ]
        );
        // a derivative the solver did not give is a failure, never a zero
        let empty = SensitivityResult { derivatives: std::collections::HashMap::new(), missing: std::collections::HashMap::new() };
        assert!(Table::sensitivities(&probes, &outputs, &wrt, &empty).is_err());
    }
}
