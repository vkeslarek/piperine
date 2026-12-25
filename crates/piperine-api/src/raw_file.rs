//! `RawPlot`: a run's table as one ngspice raw plot, and the two forms of the file that holds it.

use std::io::{self, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::composite::CellShape;
use crate::failure::Failure;
use crate::number_cell::WideCell;
use crate::probe::Probe;
use crate::request::{RawFormat, RequestAnalysis};
use crate::run_control::SessionState;
use crate::session::Session;
use crate::table::{Table, TableCell};

/// The type ngspice gives a vector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawKind {
    /// Seconds: the scale of a transient.
    Time,
    /// Hertz: the scale of a frequency sweep.
    Frequency,
    /// A potential.
    Voltage,
    /// A flow.
    Current,
    /// Any other value.
    NoType,
}

impl RawKind {
    /// The type as the `Variables:` lines write it.
    fn name(self) -> &'static str {
        match self {
            RawKind::Time => "time",
            RawKind::Frequency => "frequency",
            RawKind::Voltage => "voltage",
            RawKind::Current => "current",
            RawKind::NoType => "notype",
        }
    }
}

/// One vector of a raw plot.
#[derive(Debug, Clone, PartialEq)]
pub struct RawVariable {
    /// The vector's name.
    pub name: String,
    /// The vector's type.
    pub kind: RawKind,
}

/// A run's table as one ngspice raw plot.
#[derive(Debug, Clone, PartialEq)]
pub struct RawPlot {
    /// The `Title:` line.
    pub title: String,
    /// The `Plotname:` line.
    pub plot_name: &'static str,
    /// Whether each value has an imaginary part.
    pub complex: bool,
    /// The scale first.
    pub variables: Vec<RawVariable>,
    /// One row per point, one `[real, imaginary]` per variable; the imaginary part of a real plot is 0.
    pub points: Vec<Vec<[f64; 2]>>,
}

impl RawPlot {
    /// The plot of a session that ran: `P0010` for a text leaf (naming the signal), and before the run the refusal
    /// `Session::plot` gives. A run whose rows went to a `table_file` holds none to write.
    pub fn of(session: &Session) -> Result<RawPlot, Failure> {
        if !matches!(session.state(), SessionState::Finished(_)) {
            return Err(Failure::Backend("no raw plot: the session has not run to its end".into()));
        }
        if session.table_file_rows().is_some() {
            return Err(Failure::Backend("no raw plot: the rows of the run went to its `table_file`".into()));
        }
        let spec = session.spec();
        let title = format!("run {}: {}, top {}", spec.name, spec.analysis.name(), session.top());
        RawPlot::of_table(&title, &spec.analysis, session.probes(), session.table())
    }

    /// The plot of `table`, the result of `analysis` printed through `probes`, titled `title`. A composite value is one vector
    /// per leaf, and one with no leaf (an array of no element) none. `P0010` for an analysis whose result is no vector over a
    /// scale, for a leaf that is text, and for a plot that would hold no variable.
    pub fn of_table(title: &str, analysis: &RequestAnalysis, probes: &[Probe], table: &Table) -> Result<RawPlot, Failure> {
        let form = RawForm::of(analysis)?;
        let table = if form.scale == RawScale::Absent { RawPlot::one_point(table)? } else { table.clone() };
        // the leaves first: a number width inside a composite is a cell of its own only then
        let table = table.expanded(true)?.plotted();
        let vectors = RawVector::all(&form, probes, &table);
        // ngspice refuses to load a plot of no variable; a plot over a scale holds at least that one
        if vectors.is_empty() {
            return Err(Failure::Host { code: "P0010", message: "`raw` has nothing to write: the run prints no value".to_string() });
        }
        let points = table
            .rows
            .iter()
            .map(|row| vectors.iter().map(|vector| vector.value(row)).collect::<Result<Vec<_>, Failure>>())
            .collect::<Result<Vec<_>, Failure>>()?;
        let variables = vectors.into_iter().map(|vector| vector.variable).collect();
        Ok(RawPlot { title: title.to_string(), plot_name: form.plot_name, complex: form.complex, variables, points })
    }

    /// The table of an operating point, one row per signal, as one row with a column per signal.
    fn one_point(table: &Table) -> Result<Table, Failure> {
        let mut columns = Vec::with_capacity(table.rows.len());
        let mut values = Vec::with_capacity(table.rows.len());
        for row in &table.rows {
            let [TableCell::Text(signal), value] = row.as_slice() else {
                return Err(Failure::Backend(format!("a row of an operating point is a signal and its value, found {row:?}")));
            };
            columns.push(signal.clone());
            values.push(value.clone());
        }
        Ok(Table { columns, rows: vec![values].into() })
    }

    /// The file: the header, then `Values:` or `Binary:`. A text that would break a line of the header, or end a name before
    /// its end, is refused before anything is written, so ngspice never misreads a file.
    pub fn write(&self, format: RawFormat, date: &str, out: &mut dyn Write) -> io::Result<()> {
        self.refuse_unreadable(date)?;
        self.write_header(date, out)?;
        match format {
            RawFormat::Ascii => self.write_text(out),
            RawFormat::Binary => self.write_binary(out),
        }
    }

    /// Refuses a title or a date of more than one line, and a name with a blank in it, where ngspice ends the name.
    fn refuse_unreadable(&self, date: &str) -> io::Result<()> {
        let refused = |what: &str, text: &str| Err(io::Error::new(io::ErrorKind::InvalidInput, format!("a raw file cannot hold the {what} {text:?}")));
        if let Some(line) = [self.title.as_str(), date].into_iter().find(|line| line.contains(['\n', '\r'])) {
            return refused("line", line);
        }
        match self.variables.iter().find(|variable| variable.name.is_empty() || variable.name.contains(char::is_whitespace)) {
            Some(variable) => refused("name", &variable.name),
            None => Ok(()),
        }
    }

    /// The lines before the values.
    fn write_header(&self, date: &str, out: &mut dyn Write) -> io::Result<()> {
        writeln!(out, "Title: {}", self.title)?;
        writeln!(out, "Date: {date}")?;
        writeln!(out, "Plotname: {}", self.plot_name)?;
        writeln!(out, "Flags: {}", if self.complex { "complex" } else { "real" })?;
        writeln!(out, "No. Variables: {}", self.variables.len())?;
        writeln!(out, "No. Points: {}", self.points.len())?;
        writeln!(out, "Variables:")?;
        for (index, variable) in self.variables.iter().enumerate() {
            writeln!(out, "\t{index}\t{}\t{}", variable.name, variable.kind.name())?;
        }
        Ok(())
    }

    /// The values as text, one on a line, the first of a point after the point's index.
    fn write_text(&self, out: &mut dyn Write) -> io::Result<()> {
        writeln!(out, "Values:")?;
        for (index, point) in self.points.iter().enumerate() {
            write!(out, " {index}")?;
            for [real, imaginary] in point {
                if self.complex {
                    writeln!(out, "\t{},{}", RawPlot::number_text(*real), RawPlot::number_text(*imaginary))?;
                } else {
                    writeln!(out, "\t{}", RawPlot::number_text(*real))?;
                }
            }
        }
        Ok(())
    }

    /// The values as little-endian doubles, point by point.
    fn write_binary(&self, out: &mut dyn Write) -> io::Result<()> {
        writeln!(out, "Binary:")?;
        for [real, imaginary] in self.points.iter().flatten() {
            out.write_all(&real.to_le_bytes())?;
            if self.complex {
                out.write_all(&imaginary.to_le_bytes())?;
            }
        }
        Ok(())
    }

    /// `value` with 15 decimals and the exponent as C writes it: `1.250000000000000e-01`.
    fn number_text(value: f64) -> String {
        if value.is_nan() {
            return "nan".to_string();
        }
        let text = format!("{value:.15e}");
        // an infinite value has no exponent: `inf`, as C reads it
        let Some((mantissa, exponent)) = text.split_once('e') else { return text };
        let (sign, digits) = exponent.strip_prefix('-').map_or(('+', exponent), |digits| ('-', digits));
        format!("{mantissa}e{sign}{digits:0>2}")
    }
}

/// What the first column of an analysis's table is in the plot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RawScale {
    /// There is none: an operating point, whose first variable is its first signal.
    Absent,
    /// The swept param, under the column's own name.
    Swept,
    /// The time.
    Time,
    /// The frequency.
    Frequency,
}

/// How the table of one analysis is laid out as a raw plot.
struct RawForm {
    /// The `Plotname:` line.
    plot_name: &'static str,
    /// The scale.
    scale: RawScale,
    /// Whether each value has an imaginary part.
    complex: bool,
}

impl RawForm {
    /// The form of the result of `analysis`: `P0010` for one that is no vector over a scale.
    fn of(analysis: &RequestAnalysis) -> Result<RawForm, Failure> {
        let (plot_name, scale) = match analysis {
            RequestAnalysis::Op => ("Operating Point", RawScale::Absent),
            RequestAnalysis::Dc { .. } => ("DC transfer characteristic", RawScale::Swept),
            RequestAnalysis::Transient { .. } => ("Transient Analysis", RawScale::Time),
            RequestAnalysis::Pss { .. } => ("Periodic Steady State Analysis", RawScale::Time),
            RequestAnalysis::Ac { .. } => ("AC Analysis", RawScale::Frequency),
            RequestAnalysis::Noise { .. } => ("Noise Spectral Density Curves", RawScale::Frequency),
            RequestAnalysis::Tf { .. } | RequestAnalysis::Pz { .. } | RequestAnalysis::Sensitivity { .. } | RequestAnalysis::Sp { .. } => {
                let message = format!("`raw` is not read by a `{}` run: its result is no vector over a scale", analysis.name());
                return Err(Failure::Host { code: "P0010", message });
            }
        };
        Ok(RawForm { plot_name, scale, complex: matches!(analysis, RequestAnalysis::Ac { .. }) })
    }

    /// The variable of the scale, whose column is `column`; `None` for an operating point.
    fn scale_variable(&self, column: &str) -> Option<RawVariable> {
        let (name, kind) = match self.scale {
            RawScale::Absent => return None,
            RawScale::Swept => (column, RawKind::NoType),
            RawScale::Time => ("time", RawKind::Time),
            RawScale::Frequency => ("frequency", RawKind::Frequency),
        };
        Some(RawVariable { name: name.to_string(), kind })
    }
}

/// Where the values of a vector stand in a row of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RawPlace {
    /// A real value, by its column.
    Value(usize),
    /// A phasor, by the column of its magnitude; the phase, in degrees, is the next one.
    Phasor(usize),
}

/// One vector of a raw plot and how it is read from a row.
struct RawVector {
    /// Its name and type.
    variable: RawVariable,
    /// The signal it shows, as the table names it.
    signal: String,
    /// Whether the signal is a `Logic<N>`, whose cell is a pattern of `0`, `1`, `x` and `z`.
    logic: bool,
    /// Where its values are.
    place: RawPlace,
}

impl RawVector {
    /// The vectors of `table`, whose cells are leaves, in the order of its columns.
    fn all(form: &RawForm, probes: &[Probe], table: &Table) -> Vec<RawVector> {
        let mut vectors = Vec::with_capacity(table.columns.len());
        let mut at = 0;
        while let Some(column) = table.columns.get(at) {
            let phasor = if form.complex { RawVector::phasor_signal(column, table.columns.get(at + 1)) } else { None };
            if let (0, Some(variable)) = (at, form.scale_variable(column)) {
                vectors.push(RawVector { variable, signal: column.clone(), logic: false, place: RawPlace::Value(0) });
            } else if let Some(signal) = phasor {
                vectors.push(RawVector::of_signal(signal, probes, RawPlace::Phasor(at)));
                at += 1;
            } else if !RawVector::has_no_leaf(table, at) {
                vectors.push(RawVector::of_signal(column, probes, RawPlace::Value(at)));
            }
            at += 1;
        }
        vectors
    }

    /// The vector of `signal`, a column of the table or a leaf of one: a potential is `v(<path>)`, a flow is a current under
    /// the table's own label `i(<path>)`, and any other signal has no type and its own name.
    fn of_signal(signal: &str, probes: &[Probe], place: RawPlace) -> RawVector {
        let shown = ShownLeaf::of(signal, probes);
        let (name, kind) = match shown.as_ref().map(|shown| shown.probe) {
            Some(Probe::Node { .. }) => (format!("v({signal})"), RawKind::Voltage),
            Some(Probe::Flow { .. } | Probe::Term { .. }) => (signal.to_string(), RawKind::Current),
            _ => (signal.to_string(), RawKind::NoType),
        };
        let logic = shown.is_some_and(|shown| shown.is_logic());
        RawVector { variable: RawVariable { name, kind }, signal: signal.to_string(), logic, place }
    }

    /// The signal whose magnitude and phase are the columns `first` and `second` of an `ac` table; `None` for any other pair.
    fn phasor_signal<'t>(first: &'t str, second: Option<&String>) -> Option<&'t str> {
        let signal = first.strip_prefix("mag(")?.strip_suffix(')')?;
        (*second? == format!("phase({signal})")).then_some(signal)
    }

    /// Whether the column `at` holds a composite value with no leaf (an array of no element), which has nothing to write. The
    /// type of a column is one for every row, so the first row tells.
    fn has_no_leaf(table: &Table, at: usize) -> bool {
        table.rows.first().is_some_and(|row| matches!(row.get(at), Some(TableCell::Composite(_))))
    }

    /// The value of this vector in `row`: its real and its imaginary part.
    fn value(&self, row: &[TableCell]) -> Result<[f64; 2], Failure> {
        match self.place {
            RawPlace::Value(at) => Ok([self.number(row.get(at))?, 0.0]),
            RawPlace::Phasor(at) => {
                let magnitude = self.number(row.get(at))?;
                let phase = self.number(row.get(at + 1))?.to_radians();
                Ok([magnitude * phase.cos(), magnitude * phase.sin()])
            }
        }
    }

    /// The number of `cell`: a `bool` is 0 or 1, an integer the nearest `f64`, and a value that is absent or has an unknown
    /// level NaN. `P0010` for a text.
    fn number(&self, cell: Option<&TableCell>) -> Result<f64, Failure> {
        match cell {
            Some(TableCell::Real(value)) => Ok(*value),
            Some(TableCell::Bool(value)) => Ok(f64::from(u8::from(*value))),
            Some(TableCell::Integer(value)) => Ok(*value as f64),
            Some(TableCell::Float(value)) => Ok(value.nearest_f64()),
            Some(TableCell::Wide(value)) => Ok(value.nearest_f64()),
            Some(TableCell::Absent) => Ok(f64::NAN),
            Some(TableCell::Text(pattern)) if self.logic => Ok(RawVector::levels(pattern)),
            Some(TableCell::Text(text)) => Err(self.refused(text)),
            Some(TableCell::Composite(_)) | None => Err(Failure::Backend(format!("a row holds no value for `{}`", self.signal))),
        }
    }

    /// The number a `Logic<N>` pattern writes, the highest level first; NaN when a level is `x` or `z`.
    fn levels(pattern: &str) -> f64 {
        let levels = pattern.len();
        let mut limbs = vec![0u64; WideCell::limb_count(levels as u32)];
        for (level, character) in pattern.chars().rev().enumerate() {
            match character {
                '0' => {}
                '1' => limbs[level / 64] |= 1 << (level % 64),
                _ => return f64::NAN,
            }
        }
        WideCell { signed: false, width: levels as u32, limbs }.nearest_f64()
    }

    /// The `P0010` of a signal that holds the text `text`.
    fn refused(&self, text: &str) -> Failure {
        let message = format!("`raw` cannot hold `{}`: its value is the text `{text}`, and a raw file holds numbers; `print` the signals to write", self.signal);
        Failure::Host { code: "P0010", message }
    }
}

/// A leaf of what a probe shows.
struct ShownLeaf<'a> {
    /// The probe.
    probe: &'a Probe,
    /// The leaf's path from the probe's own column; empty for the column itself.
    leaf: &'a str,
}

impl<'a> ShownLeaf<'a> {
    /// The leaf `signal` names among what `probes` show: the probe of that column, else the one with the longest label the
    /// name goes on from.
    fn of(signal: &'a str, probes: &'a [Probe]) -> Option<ShownLeaf<'a>> {
        probes.iter().filter_map(|probe| Some(ShownLeaf { probe, leaf: ShownLeaf::below(signal, &probe.label())? })).min_by_key(|shown| shown.leaf.len())
    }

    /// What follows `name` in `path` when `path` is `name` or a part of it.
    fn below<'p>(path: &'p str, name: &str) -> Option<&'p str> {
        path.strip_prefix(name).filter(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
    }

    /// Whether the leaf is a `Logic<N>` of the standard library.
    fn is_logic(&self) -> bool {
        match self.probe {
            // the leaf the entry named stands before the one the column adds
            Probe::Shaped { shape, leaf, .. } => ShownLeaf::is_logic_at(shape, &format!("{}{}", leaf.as_deref().unwrap_or(""), self.leaf)),
            Probe::OperatingPointVariable { shape: Some(shape), .. } => ShownLeaf::is_logic_at(shape, self.leaf),
            _ => false,
        }
    }

    /// Whether the part of `shape` at `path`, named as `CompositeCell::leaves` names it, is a `Logic<N>`.
    fn is_logic_at(shape: &CellShape, path: &str) -> bool {
        if shape.logic_levels().is_some() {
            return path.is_empty();
        }
        let name = path.strip_prefix('.').unwrap_or(path);
        match shape {
            CellShape::Scalar(_) | CellShape::Text(_) | CellShape::Levels(_) => false,
            CellShape::Struct { fields, .. } => ShownLeaf::is_logic_field(fields, name),
            CellShape::Tuple(parts) => parts.iter().enumerate().any(|(k, part)| ShownLeaf::is_logic_part(part, name, &k.to_string())),
            CellShape::Array(element, _) => path.strip_prefix('[').and_then(|rest| rest.split_once(']')).is_some_and(|(_, rest)| ShownLeaf::is_logic_at(element, rest)),
            CellShape::Enum { variants, .. } => variants.iter().any(|variant| {
                ShownLeaf::below(name, &variant.name).and_then(|rest| rest.strip_prefix('.')).is_some_and(|field| ShownLeaf::is_logic_field(&variant.fields, field))
            }),
            CellShape::Option(inner) => ShownLeaf::is_logic_part(inner, name, "Some.0"),
        }
    }

    /// Whether `path` is a `Logic<N>` in one of `fields`.
    fn is_logic_field(fields: &[(String, CellShape)], path: &str) -> bool {
        fields.iter().any(|(name, part)| ShownLeaf::is_logic_part(part, path, name))
    }

    /// Whether `path` goes through the part `name`, of shape `part`, to a `Logic<N>`.
    fn is_logic_part(part: &CellShape, path: &str, name: &str) -> bool {
        ShownLeaf::below(path, name).is_some_and(|rest| ShownLeaf::is_logic_at(part, rest))
    }
}

/// The date line of a raw file.
pub struct RawDate;

impl RawDate {
    /// The seconds of a day.
    const DAY: i64 = 86_400;

    /// The days from 1 March of year 0 to 1 January 1970.
    const EPOCH: i64 = 719_468;

    /// The days of 400 years, after which the calendar repeats.
    const ERA: i64 = 146_097;

    /// The days of the week, from the first of the epoch.
    const WEEKDAYS: [&'static str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];

    /// The months, from March, where the counted year starts.
    const MONTHS: [&'static str; 12] = ["Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec", "Jan", "Feb"];

    /// `time` in UTC as `Thu Dec 24 03:15:02 2026`, computed from the seconds since the epoch.
    pub fn utc(time: SystemTime) -> String {
        let seconds = RawDate::seconds(time);
        let (days, second) = (seconds.div_euclid(RawDate::DAY), seconds.rem_euclid(RawDate::DAY));
        let (year, month, day) = RawDate::civil(days);
        let weekday = RawDate::WEEKDAYS[days.rem_euclid(7) as usize];
        format!("{weekday} {month} {day:>2} {:02}:{:02}:{:02} {year}", second / 3600, second / 60 % 60, second % 60)
    }

    /// The whole seconds from the epoch to `time`, negative before it.
    fn seconds(time: SystemTime) -> i64 {
        match time.duration_since(UNIX_EPOCH) {
            Ok(after) => after.as_secs() as i64,
            Err(before) => {
                let before = before.duration();
                -(before.as_secs() as i64) - i64::from(before.subsec_nanos() > 0)
            }
        }
    }

    /// The year, the month and the day of the month `days` days after the epoch. A year is counted from March, so the leap
    /// day is its last.
    fn civil(days: i64) -> (i64, &'static str, i64) {
        let days = days + RawDate::EPOCH;
        let (era, day_of_era) = (days.div_euclid(RawDate::ERA), days.rem_euclid(RawDate::ERA));
        let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        // the months from March have 153 days in every five
        let month = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * month + 2) / 5 + 1;
        // January and February are of the next calendar year
        let year = year_of_era + era * 400 + i64::from(month >= 10);
        (year, RawDate::MONTHS[month as usize], day)
    }
}

#[cfg(test)]
mod tests {
    use piperine_ir::{TypeFieldsForm, ValueType};
    use piperine_solver::prelude::{BranchIdentifier, NodeIdentifier};

    use super::*;
    use crate::composite::CompositeCell;
    use crate::number_cell::{FloatCell, FloatFormat};
    use crate::request::RequestGrid;

    /// The probes, the analyses and the tables the tests write by hand.
    struct Written;

    impl Written {
        /// The node `path`.
        fn node(path: &str) -> Probe {
            Probe::Node { path: path.into(), id: NodeIdentifier::Anonymous(0) }
        }

        /// The current of the instance `path`, which has a potential branch.
        fn flow(path: &str) -> Probe {
            Probe::Flow { instance: path.into(), branch: BranchIdentifier::new(path, "b0.flow") }
        }

        /// The current of the instance `path`, which has no potential branch.
        fn term(path: &str) -> Probe {
            Probe::Term { path: path.into(), instance: path.into(), term: "b0.flow".into() }
        }

        /// The discrete net `path` of type `value_type`.
        fn net(path: &str, value_type: ValueType) -> Probe {
            Probe::Net { path: path.into(), value_type, written: None }
        }

        /// The discrete net `path` holding a composite of `shape`.
        fn shaped(path: &str, shape: CellShape) -> Probe {
            Probe::Shaped { path: path.into(), shape, leaf: None, written: None }
        }

        /// The library's `Logic<N>` of `levels` levels.
        fn logic(levels: u32) -> CellShape {
            let plane = || CellShape::Scalar(ValueType::UnsignedInteger(levels));
            CellShape::Struct {
                name: format!("Logic<{levels}>"),
                declaration: format!("std::logic::Logic<{levels}>"),
                form: TypeFieldsForm::Named,
                fields: vec![("binary".into(), plane()), ("value".into(), plane())],
            }
        }

        /// A transient.
        fn transient() -> RequestAnalysis {
            RequestAnalysis::Transient { stop: 1.0, max_step: None, print_step: None, from: None }
        }

        /// A small-signal sweep.
        fn ac() -> RequestAnalysis {
            RequestAnalysis::Ac { from: 1.0, to: 10.0, grid: RequestGrid::Points(2) }
        }

        /// A table of the columns `columns`.
        fn table(columns: &[&str], rows: Vec<Vec<TableCell>>) -> Table {
            Table { columns: columns.iter().map(|column| column.to_string()).collect(), rows: rows.into() }
        }

        /// The plot of a transient whose one row is `cell` at time 0, shown by `probe`.
        fn at_zero(probe: Probe, cell: TableCell) -> Result<RawPlot, Failure> {
            let table = Written::table(&["time", &probe.label()], vec![vec![TableCell::Real(0.0), cell]]);
            RawPlot::of_table("t", &Written::transient(), &[probe], &table)
        }

        /// The one value of the plot of `cell`.
        fn value(probe: Probe, cell: TableCell) -> f64 {
            let plot = Written::at_zero(probe, cell).unwrap_or_else(|f| panic!("{f}"));
            assert_eq!((plot.points.len(), plot.points[0].len()), (1, 2), "{plot:?}");
            plot.points[0][1][0]
        }

        /// The names and the types of the variables of `plot`.
        fn variables(plot: &RawPlot) -> Vec<(&str, RawKind)> {
            plot.variables.iter().map(|variable| (variable.name.as_str(), variable.kind)).collect()
        }
    }

    #[test]
    fn a_transient_is_time_then_one_vector_per_column() {
        let probes = [Written::node("Top.a"), Written::net("Top.n", ValueType::UnsignedInteger(8))];
        let rows = vec![vec![TableCell::Real(0.0), TableCell::Real(1.5), TableCell::Integer(3)], vec![TableCell::Real(1e-6), TableCell::Real(-2.0), TableCell::Integer(4)]];
        let table = Written::table(&["time", "Top.a", "Top.n"], rows);
        let plot = RawPlot::of_table("run step: transient, top Top", &Written::transient(), &probes, &table).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!((plot.title.as_str(), plot.plot_name, plot.complex), ("run step: transient, top Top", "Transient Analysis", false));
        assert_eq!(Written::variables(&plot), [("time", RawKind::Time), ("v(Top.a)", RawKind::Voltage), ("Top.n", RawKind::NoType)]);
        assert_eq!(plot.points, [vec![[0.0, 0.0], [1.5, 0.0], [3.0, 0.0]], vec![[1e-6, 0.0], [-2.0, 0.0], [4.0, 0.0]]]);
        // the orbit of a `pss` run is over time too, under its own plot name
        let pss = RequestAnalysis::Pss { period: 1.0, tstab: 0.0, max_step: None, print_step: None };
        let plot = RawPlot::of_table("t", &pss, &probes, &table).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!((plot.plot_name, plot.variables[0].name.as_str(), plot.variables[0].kind), ("Periodic Steady State Analysis", "time", RawKind::Time));
    }

    #[test]
    fn a_node_is_a_voltage_named_v_of_its_path() {
        let plot = Written::at_zero(Written::node("Top.stage.out"), TableCell::Real(1.0)).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(Written::variables(&plot)[1], ("v(Top.stage.out)", RawKind::Voltage));
    }

    #[test]
    fn a_flow_is_a_current_under_its_label() {
        for probe in [Written::flow("Top.v1"), Written::term("Top.v1")] {
            let plot = Written::at_zero(probe, TableCell::Real(1.0)).unwrap_or_else(|f| panic!("{f}"));
            assert_eq!(Written::variables(&plot)[1], ("i(Top.v1)", RawKind::Current));
        }
    }

    #[test]
    fn a_discrete_net_is_notype_under_its_path() {
        let plot = Written::at_zero(Written::net("Top.clk", ValueType::Bool), TableCell::Bool(true)).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(Written::variables(&plot)[1], ("Top.clk", RawKind::NoType));
    }

    #[test]
    fn an_operating_point_is_one_point_of_one_variable_per_row() {
        let pair = CellShape::Tuple(vec![CellShape::Scalar(ValueType::F64), CellShape::Scalar(ValueType::Bool)]);
        let probes = [Written::node("Top.a"), Written::shaped("Top.p", pair), Written::flow("Top.v1")];
        let parts = CompositeCell::Tuple(vec![CompositeCell::Scalar(TableCell::Real(2.5)), CompositeCell::Scalar(TableCell::Bool(true))]);
        let rows = vec![
            vec![TableCell::Text("Top.a".into()), TableCell::Real(10.0)],
            vec![TableCell::Text("Top.p".into()), TableCell::Composite(Box::new(parts))],
            vec![TableCell::Text("i(Top.v1)".into()), TableCell::Real(-0.25)],
        ];
        let table = Written::table(&["signal", "value"], rows);
        let plot = RawPlot::of_table("t", &RequestAnalysis::Op, &probes, &table).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!((plot.plot_name, plot.complex), ("Operating Point", false));
        assert_eq!(
            Written::variables(&plot),
            [("v(Top.a)", RawKind::Voltage), ("Top.p.0", RawKind::NoType), ("Top.p.1", RawKind::NoType), ("i(Top.v1)", RawKind::Current)]
        );
        assert_eq!(plot.points, [vec![[10.0, 0.0], [2.5, 0.0], [1.0, 0.0], [-0.25, 0.0]]]);
    }

    #[test]
    fn an_ac_pair_is_one_complex_vector() {
        let columns = ["freq", "mag(Top.a)", "phase(Top.a)", "mag(i(Top.v1))", "phase(i(Top.v1))"];
        let rows = vec![vec![TableCell::Real(1e3), TableCell::Real(2.0), TableCell::Real(90.0), TableCell::Real(3.0), TableCell::Real(180.0)]];
        let probes = [Written::node("Top.a"), Written::flow("Top.v1")];
        let plot = RawPlot::of_table("t", &Written::ac(), &probes, &Written::table(&columns, rows)).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!((plot.plot_name, plot.complex), ("AC Analysis", true));
        assert_eq!(Written::variables(&plot), [("frequency", RawKind::Frequency), ("v(Top.a)", RawKind::Voltage), ("i(Top.v1)", RawKind::Current)]);
        let [frequency, voltage, current] = plot.points[0].as_slice() else { panic!("three values, found {:?}", plot.points) };
        assert_eq!(*frequency, [1e3, 0.0]);
        // magnitude 2 at 90 degrees is 2i, magnitude 3 at 180 degrees is -3
        assert!(voltage[0].abs() <= 1e-15 && voltage[1] == 2.0, "{voltage:?}");
        assert!(current[0] == -3.0 && current[1].abs() <= 1e-15, "{current:?}");
    }

    #[test]
    fn an_operating_point_variable_in_an_ac_table_is_real() {
        let variable = Probe::OperatingPointVariable { path: "Top.m1.gm".into(), instance: "Top.m1".into(), name: "gm".into(), value_type: ValueType::F64, shape: None, is_signal: false };
        let columns = ["freq", "Top.m1.gm", "mag(Top.a)", "phase(Top.a)"];
        let rows = vec![vec![TableCell::Real(1.0), TableCell::Real(0.02), TableCell::Real(5.0), TableCell::Real(0.0)]];
        let plot = RawPlot::of_table("t", &Written::ac(), &[variable, Written::node("Top.a")], &Written::table(&columns, rows)).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(Written::variables(&plot), [("frequency", RawKind::Frequency), ("Top.m1.gm", RawKind::NoType), ("v(Top.a)", RawKind::Voltage)]);
        assert_eq!(plot.points, [vec![[1.0, 0.0], [0.02, 0.0], [5.0, 0.0]]]);
    }

    #[test]
    fn a_bool_is_0_or_1_and_an_absent_cell_is_nan() {
        let flag = || Written::net("Top.b", ValueType::Bool);
        assert_eq!(Written::value(flag(), TableCell::Bool(false)), 0.0);
        assert_eq!(Written::value(flag(), TableCell::Bool(true)), 1.0);
        assert!(Written::value(flag(), TableCell::Absent).is_nan());
        // 1.5 as an `f32`, 2^64 as a 65-bit integer
        let single = FloatCell { format: FloatFormat::Single, bits: 0x3fc0_0000 };
        assert_eq!(Written::value(Written::net("Top.f", ValueType::F32), TableCell::Float(single)), 1.5);
        let wide = WideCell { signed: false, width: 65, limbs: vec![0, 1] };
        assert_eq!(Written::value(Written::net("Top.w", ValueType::UnsignedInteger(65)), TableCell::Wide(wide)), 18446744073709551616.0);
    }

    #[test]
    fn a_logic_is_its_number_and_nan_with_an_unknown_level() {
        let read = |levels: u32, pattern: &str| Written::value(Written::shaped("Top.q", Written::logic(levels)), TableCell::Text(pattern.into()));
        assert_eq!(read(4, "1010"), 10.0);
        assert_eq!(read(1, "0"), 0.0);
        // 2^64 + 1 is no `f64`; the nearest is 2^64
        assert_eq!(read(65, &format!("1{}1", "0".repeat(63))), 18446744073709551616.0);
        assert!(read(4, "10x0").is_nan());
        assert!(read(4, "z010").is_nan());
        // an element of an array, a field of `Some`, and the leaf an entry names
        let bus = CellShape::Array(Box::new(Written::logic(2)), 2);
        let bits = |pattern: &str| CompositeCell::Scalar(TableCell::Text(pattern.into()));
        let value = CompositeCell::Array(vec![bits("11"), bits("1x")]);
        let plot = Written::at_zero(Written::shaped("Top.v", bus.clone()), TableCell::Composite(Box::new(value))).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(Written::variables(&plot)[1..], [("Top.v[0]", RawKind::NoType), ("Top.v[1]", RawKind::NoType)]);
        assert!(plot.points[0][1][0] == 3.0 && plot.points[0][2][0].is_nan(), "{plot:?}");
        let lane = CellShape::Struct { name: "Lane".into(), declaration: "Lane".into(), form: TypeFieldsForm::Named, fields: vec![("v".into(), bus)] };
        let named = Probe::Shaped { path: "Top.l".into(), shape: lane, leaf: Some("v[1]".into()), written: None };
        assert_eq!(Written::value(named, TableCell::Text("10".into())), 2.0);
    }

    #[test]
    fn a_composite_is_one_vector_per_numeric_leaf() {
        let fields = vec![("a".to_string(), CellShape::Scalar(ValueType::F32)), ("b".to_string(), CellShape::Array(Box::new(CellShape::Scalar(ValueType::Bool)), 2))];
        let shape = CellShape::Struct { name: "Pair".into(), declaration: "Pair".into(), form: TypeFieldsForm::Named, fields };
        let half = CompositeCell::Scalar(TableCell::Float(FloatCell { format: FloatFormat::Single, bits: 0x3f00_0000 }));
        let flags = CompositeCell::Array(vec![CompositeCell::Scalar(TableCell::Bool(true)), CompositeCell::Scalar(TableCell::Bool(false))]);
        let value = CompositeCell::Struct { name: "Pair".into(), form: TypeFieldsForm::Named, fields: vec![("a".into(), half), ("b".into(), flags)] };
        let plot = Written::at_zero(Written::shaped("Top.p", shape), TableCell::Composite(Box::new(value))).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(Written::variables(&plot)[1..], [("Top.p.a", RawKind::NoType), ("Top.p.b[0]", RawKind::NoType), ("Top.p.b[1]", RawKind::NoType)]);
        assert_eq!(plot.points, [vec![[0.0, 0.0], [0.5, 0.0], [1.0, 0.0], [0.0, 0.0]]]);
        // an array of no element has no leaf, so it gives no vector
        let none = Written::at_zero(Probe::Empty { path: "Top.none".into() }, Probe::empty_array()).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(Written::variables(&none), [("time", RawKind::Time)]);
    }

    #[test]
    fn an_operating_point_that_prints_nothing_is_refused() {
        // ngspice 47 aborts the load of a file of `No. Variables: 0`
        let empty = Written::table(&["signal", "value"], Vec::new());
        match RawPlot::of_table("t", &RequestAnalysis::Op, &[], &empty) {
            Err(Failure::Host { code: "P0010", message }) => assert_eq!(message, "`raw` has nothing to write: the run prints no value"),
            other => panic!("P0010, found {other:?}"),
        }
    }

    #[test]
    fn a_text_leaf_is_refused_naming_the_signal() {
        let refusal = |probe: Probe, cell: TableCell| match Written::at_zero(probe, cell) {
            Err(Failure::Host { code: "P0010", message }) => message,
            other => panic!("P0010, found {other:?}"),
        };
        let mode = Probe::Constant { path: "Top.mode".into(), cell: TableCell::Text("fast".into()) };
        assert!(refusal(mode, TableCell::Text("fast".into())).contains("`Top.mode`"));
        // a text of `0` and `1` alone is no number unless its type is `Logic<N>`
        let digits = Probe::Constant { path: "Top.code".into(), cell: TableCell::Text("101".into()) };
        assert!(refusal(digits, TableCell::Text("101".into())).contains("`Top.code`"));
        // a text among the leaves of a composite is refused, never left out
        let shape = CellShape::Tuple(vec![CellShape::Scalar(ValueType::F64), CellShape::Text(vec![String::new(), "slow".into()])]);
        let value = CompositeCell::Tuple(vec![CompositeCell::Scalar(TableCell::Real(1.0)), CompositeCell::Text("slow".into())]);
        assert!(refusal(Written::shaped("Top.t", shape), TableCell::Composite(Box::new(value))).contains("`Top.t.1`"));
    }

    #[test]
    fn a_dc_sweep_is_scaled_by_its_param() {
        let dc = RequestAnalysis::Dc { sweep: "v1.dc".into(), from: 0.0, to: 1.0, step: 1.0 };
        let rows = vec![vec![TableCell::Real(0.0), TableCell::Real(0.0)], vec![TableCell::Real(1.0), TableCell::Real(-1e-3)]];
        let plot = RawPlot::of_table("t", &dc, &[Written::flow("Top.v1")], &Written::table(&["Top.v1.dc", "i(Top.v1)"], rows)).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!((plot.plot_name, plot.complex), ("DC transfer characteristic", false));
        assert_eq!(Written::variables(&plot), [("Top.v1.dc", RawKind::NoType), ("i(Top.v1)", RawKind::Current)]);
        assert_eq!(plot.points, [vec![[0.0, 0.0], [0.0, 0.0]], vec![[1.0, 0.0], [-1e-3, 0.0]]]);
    }

    #[test]
    fn noise_is_real_over_frequency() {
        let noise = RequestAnalysis::Noise { output: "a".into(), input: Some("v1".into()), from: 1.0, to: 10.0, grid: RequestGrid::Points(2) };
        let rows = vec![vec![TableCell::Real(1.0), TableCell::Real(4e-9), TableCell::Real(8e-9)]];
        let plot = RawPlot::of_table("t", &noise, &[], &Written::table(&["freq", "onoise", "inoise"], rows)).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!((plot.plot_name, plot.complex), ("Noise Spectral Density Curves", false));
        assert_eq!(Written::variables(&plot), [("frequency", RawKind::Frequency), ("onoise", RawKind::NoType), ("inoise", RawKind::NoType)]);
        assert_eq!(plot.points, [vec![[1.0, 0.0], [4e-9, 0.0], [8e-9, 0.0]]]);
    }

    #[test]
    fn an_analysis_with_no_scale_is_refused_naming_it() {
        let table = Written::table(&["quantity", "value"], vec![vec![TableCell::Text("gain".into()), TableCell::Real(1.0)]]);
        match RawPlot::of_table("t", &RequestAnalysis::Tf { input: "v1".into(), output: "a".into() }, &[], &table) {
            Err(Failure::Host { code: "P0010", message }) => assert!(message.contains("`raw`") && message.contains("`tf`"), "{message}"),
            other => panic!("P0010, found {other:?}"),
        }
    }

    /// Plots written by hand, and the files they give.
    struct WrittenFile;

    impl WrittenFile {
        /// The date line of every file here.
        const DATE: &'static str = "Thu Dec 24 03:15:02 2026";

        /// Two points of a real plot of three variables.
        fn real() -> RawPlot {
            let variable = |name: &str, kind: RawKind| RawVariable { name: name.into(), kind };
            RawPlot {
                title: "run step: transient, top Top".into(),
                plot_name: "Transient Analysis",
                complex: false,
                variables: vec![variable("time", RawKind::Time), variable("v(Top.a)", RawKind::Voltage), variable("i(Top.v1)", RawKind::Current)],
                points: vec![vec![[0.0, 0.0], [0.125, 0.0], [-2.5, 0.0]], vec![[1e-6, 0.0], [1e100, 0.0], [0.0, 0.0]]],
            }
        }

        /// One point of a complex plot of two variables.
        fn complex() -> RawPlot {
            let variable = |name: &str, kind: RawKind| RawVariable { name: name.into(), kind };
            RawPlot {
                title: "run sweep: ac, top Top".into(),
                plot_name: "AC Analysis",
                complex: true,
                variables: vec![variable("frequency", RawKind::Frequency), variable("Top.n", RawKind::NoType)],
                points: vec![vec![[1000.0, 0.0], [0.5, -0.25]]],
            }
        }

        /// The file of `plot` in the form `format`.
        fn bytes(plot: &RawPlot, format: RawFormat) -> Vec<u8> {
            let mut bytes = Vec::new();
            plot.write(format, WrittenFile::DATE, &mut bytes).unwrap_or_else(|error| panic!("{error}"));
            bytes
        }

        /// What the text form of `plot` holds after the line `Values:`.
        fn values(plot: &RawPlot) -> String {
            let text = String::from_utf8(WrittenFile::bytes(plot, RawFormat::Ascii)).expect("text");
            text.split_once("\nValues:\n").expect("the values").1.to_string()
        }
    }

    #[test]
    fn the_header_is_title_date_plotname_flags_counts_and_variables() {
        let header = "Title: run step: transient, top Top\nDate: Thu Dec 24 03:15:02 2026\nPlotname: Transient Analysis\nFlags: real\n\
                      No. Variables: 3\nNo. Points: 2\nVariables:\n\t0\ttime\ttime\n\t1\tv(Top.a)\tvoltage\n\t2\ti(Top.v1)\tcurrent\n";
        let bytes = WrittenFile::bytes(&WrittenFile::real(), RawFormat::Binary);
        assert_eq!(String::from_utf8_lossy(&bytes[..header.len()]), header);
        assert_eq!(&bytes[header.len()..header.len() + 8], b"Binary:\n");
        assert!(WrittenFile::bytes(&WrittenFile::real(), RawFormat::Ascii).starts_with(format!("{header}Values:\n").as_bytes()));
        let complex = "Title: run sweep: ac, top Top\nDate: Thu Dec 24 03:15:02 2026\nPlotname: AC Analysis\nFlags: complex\n\
                       No. Variables: 2\nNo. Points: 1\nVariables:\n\t0\tfrequency\tfrequency\n\t1\tTop.n\tnotype\n";
        assert!(WrittenFile::bytes(&WrittenFile::complex(), RawFormat::Binary).starts_with(format!("{complex}Binary:\n").as_bytes()));
    }

    #[test]
    fn the_ascii_form_writes_each_point_with_its_index() {
        let values = " 0\t0.000000000000000e+00\n\t1.250000000000000e-01\n\t-2.500000000000000e+00\n\
                      \x201\t1.000000000000000e-06\n\t1.000000000000000e+100\n\t0.000000000000000e+00\n";
        assert_eq!(WrittenFile::values(&WrittenFile::real()), values);
    }

    #[test]
    fn the_ascii_form_writes_a_complex_value_as_its_real_part_a_comma_and_its_imaginary_part() {
        let values = " 0\t1.000000000000000e+03,0.000000000000000e+00\n\t5.000000000000000e-01,-2.500000000000000e-01\n";
        assert_eq!(WrittenFile::values(&WrittenFile::complex()), values);
    }

    #[test]
    fn the_binary_form_is_little_endian_doubles_point_by_point() {
        // IEEE 754: 1000 is 0x408f400000000000, 0.5 is 0x3fe0000000000000, -0.25 is 0xbfd0000000000000
        let complex: [[u8; 8]; 4] = [
            [0, 0, 0, 0, 0, 0x40, 0x8f, 0x40],
            [0; 8],
            [0, 0, 0, 0, 0, 0, 0xe0, 0x3f],
            [0, 0, 0, 0, 0, 0, 0xd0, 0xbf],
        ];
        assert!(WrittenFile::bytes(&WrittenFile::complex(), RawFormat::Binary).ends_with(&[b"Binary:\n".as_slice(), complex.as_flattened()].concat()));
        // a real plot has no imaginary part: 0, 0.125 and -2.5, then the second point
        let mut plot = WrittenFile::real();
        plot.points[1] = vec![[0.5, 0.0], [1000.0, 0.0], [0.0, 0.0]];
        let real: [[u8; 8]; 6] = [
            [0; 8],
            [0, 0, 0, 0, 0, 0, 0xc0, 0x3f],
            [0, 0, 0, 0, 0, 0, 0x04, 0xc0],
            [0, 0, 0, 0, 0, 0, 0xe0, 0x3f],
            [0, 0, 0, 0, 0, 0x40, 0x8f, 0x40],
            [0; 8],
        ];
        assert!(WrittenFile::bytes(&plot, RawFormat::Binary).ends_with(&[b"Binary:\n".as_slice(), real.as_flattened()].concat()));
        assert_eq!(WrittenFile::bytes(&plot, RawFormat::Binary), WrittenFile::bytes(&plot, RawFormat::Binary), "the same plot and date give the same bytes");
    }

    #[test]
    fn nan_is_written_as_nan() {
        let mut plot = WrittenFile::real();
        plot.points = vec![vec![[0.0, 0.0], [f64::NAN, 0.0], [f64::NEG_INFINITY, 0.0]]];
        assert_eq!(WrittenFile::values(&plot), " 0\t0.000000000000000e+00\n\tnan\n\t-inf\n");
        let bytes = WrittenFile::bytes(&plot, RawFormat::Binary);
        let value: [u8; 8] = bytes[bytes.len() - 16..bytes.len() - 8].try_into().expect("eight bytes");
        assert!(f64::from_le_bytes(value).is_nan());
    }

    #[test]
    fn a_name_with_a_tab_is_refused() {
        let refused = |plot: &RawPlot, date: &str| {
            let mut bytes = Vec::new();
            let error = plot.write(RawFormat::Ascii, date, &mut bytes).expect_err("a refusal");
            assert!(bytes.is_empty(), "nothing is written before the refusal");
            error.kind()
        };
        for name in ["a\tb", "a\nb", "a b", ""] {
            let mut plot = WrittenFile::real();
            plot.variables[1].name = name.into();
            assert_eq!(refused(&plot, WrittenFile::DATE), io::ErrorKind::InvalidInput, "{name:?}");
        }
        let mut plot = WrittenFile::real();
        plot.title = "run a\nPlotname: b".into();
        assert_eq!(refused(&plot, WrittenFile::DATE), io::ErrorKind::InvalidInput);
        assert_eq!(refused(&WrittenFile::real(), "Thu\n"), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn the_date_is_utc_in_asctime_form() {
        use std::time::Duration;
        let after = |seconds: u64| RawDate::utc(UNIX_EPOCH + Duration::from_secs(seconds));
        assert_eq!(after(0), "Thu Jan  1 00:00:00 1970");
        // each as `date -u` prints it: today, the leap day of 2000, the last second of 1999, the 1 March of 2100, no leap year
        assert_eq!(after(1_798_082_102), "Thu Dec 24 03:15:02 2026");
        assert_eq!(after(951_782_400), "Tue Feb 29 00:00:00 2000");
        assert_eq!(after(946_684_799), "Fri Dec 31 23:59:59 1999");
        assert_eq!(after(4_107_542_400), "Mon Mar  1 00:00:00 2100");
        assert_eq!(RawDate::utc(UNIX_EPOCH - Duration::from_millis(500)), "Wed Dec 31 23:59:59 1969");
    }
}
