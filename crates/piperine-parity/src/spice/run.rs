//! One cell of a matrix run on both sides: the oracle's answer to the cell's `.cir` and the MSL twin solved with the
//! values of the same analysis card. Each analysis has a type that reads the twin's result in the form the oracle prints
//! and compares every quantity under the cell's contract; no number is written here, a bound is the contract's.

use piperine_solver::prelude::{
    AcSweepAnalysisOptions, AnalogVariable, AnalysisContext, DcAnalysisResult, NodeIdentifier, NoiseAnalysisOptions, NoiseAnalysisResult, NoiseContribution, PoleZeroOptions, Reentry, SensitivityAnalysisOptions, TransferFunctionAnalysisOptions, TransferInput, TransientAnalysisOptions,
};

use crate::bench::Bench;
use crate::contract::{Coordinate, Point, ToleranceContract};
use crate::spice::recorded::RecordedPoints;
use crate::golden::{Complex, Golden};
use crate::ngspice::NgspiceReference;
use crate::observed_variable::ObservedVariable;
use crate::spice::deck::{AnalysisCard, AnalysisKind, Deck, DeckTolerances};
use crate::spice::exceeded_limits::ExceededLimit;
use crate::spice::harmonics::{HarmonicTable, RandomStatistics};
use crate::waveform::Waveform;

/// A quantity a cell compares at one point of an analysis: a node voltage `v(<node>)` or the flow of a source `i(<source>)`.
#[derive(Clone, Debug, PartialEq)]
pub enum Quantity {
    /// `v(<node>)`: the potential of a node of the twin's top module.
    Voltage(String),
    /// `i(<source>)`: the flow of the source instance of the twin's top module.
    Current(String),
    /// `statistics(<quantity>)`: the mean, the variance and the spectrum of the quantity's waveform, for a random source.
    Statistics(Box<Quantity>),
    /// The samples of a correlated random source by its spectrum: its octave bands and its mean, the mean's error that of
    /// a correlated process (`RandomStatistics::assert_correlated_consistent`); no variance, whose error is not that of
    /// independent samples.
    Spectrum(Box<Quantity>),
    /// `@<instance>[<name>]`: the operating-point variable `name` of an instance of the twin's top module (a named `let` of
    /// its `analog` block, §11 rule 6), against what ngspice prints for the same instance parameter. `@<instance>[<name>=<twin>]`
    /// reads the twin's variable `twin` for ngspice's `name`, where the module could not take ngspice's name (a `let p` beside
    /// the port `p`); a `let` that shadows a param is `<twin>` = `analog.<let>` (§21 rule 5), and one of a device the module
    /// places is `<placement>.<let>`. A parameter ngspice derives and keeps on the model card is `@<card>[<name>=<instance>:<twin>]`,
    /// against the instance that takes the card.
    Variable {
        /// The instance, as the `.cir` names it.
        instance: String,
        /// The operating-point variable as ngspice names it.
        name: String,
        /// The operating-point variable as the module names it.
        twin: String,
    },
    /// `limits(<instance>)`: the limits of the safe operating area an instance exceeds at an operating point, ngspice's warnings
    /// against the records of the module: as many on each side, and each value with its limit.
    Limits(String),
}

impl Quantity {
    /// The quantity a cell writes as `text`; a refusal names the text.
    pub fn parse(text: &str) -> Result<Quantity, String> {
        let inner = |prefix: &str| text.strip_prefix(prefix).and_then(|rest| rest.strip_suffix(')')).filter(|name| !name.is_empty()).map(str::to_string);
        if let Some(wrapped) = inner("statistics(") {
            return Quantity::parse(&wrapped).map(|quantity| Quantity::Statistics(Box::new(quantity)));
        }
        if let Some(wrapped) = inner("spectrum(") {
            return Quantity::parse(&wrapped).map(|quantity| Quantity::Spectrum(Box::new(quantity)));
        }
        if let Some((instance, name)) = text.strip_prefix('@').and_then(|rest| rest.strip_suffix(']')).and_then(|rest| rest.split_once('[')).filter(|(instance, name)| !instance.is_empty() && !name.is_empty()) {
            let (oracle, twin) = name.split_once('=').unwrap_or((name, name));
            return Ok(Quantity::Variable { instance: instance.to_string(), name: oracle.to_string(), twin: twin.to_string() });
        }
        if let Some(instance) = inner("limits(") {
            return Ok(Quantity::Limits(instance));
        }
        inner("v(").map(Quantity::Voltage).or_else(|| inner("i(").map(Quantity::Current)).ok_or_else(|| format!("`{text}` is no quantity of this analysis: write `v(<node>)`, `i(<source>)` or `@<instance>[<name>]`"))
    }

    /// The vector as ngspice names it, in lower case.
    pub fn vector(&self) -> String {
        match self {
            Quantity::Voltage(node) => format!("v({})", node.to_ascii_lowercase()),
            Quantity::Current(source) => format!("i({})", source.to_ascii_lowercase()),
            Quantity::Statistics(inner) | Quantity::Spectrum(inner) => inner.vector(),
            Quantity::Limits(instance) => format!("limits({})", instance.to_ascii_lowercase()),
            Quantity::Variable { instance, name, .. } => format!("@{}[{}]", instance.to_ascii_lowercase(), name.to_ascii_lowercase()),
        }
    }

    /// The path below the top of the operating-point variable the quantity reads, when it reads one: `m1.gm`.
    pub fn variable_path(&self) -> Option<String> {
        match self {
            Quantity::Variable { instance, twin, .. } => {
                let (instance, twin) = twin.split_once(':').unwrap_or((instance, twin));
                Some(format!("{}.{twin}", instance.to_ascii_lowercase()))
            }
            Quantity::Statistics(inner) | Quantity::Spectrum(inner) => inner.variable_path(),
            Quantity::Voltage(_) | Quantity::Current(_) | Quantity::Limits(_) => None,
        }
    }

    /// The paths of the operating-point variables the quantities `texts` of a cell read; a text of another form, a noise
    /// density or a root, reads none.
    pub fn observed(texts: &[String]) -> Vec<String> {
        texts.iter().filter_map(|text| Quantity::parse(text).ok()?.variable_path()).collect()
    }

    /// The value of the quantity as `node` and `branch` read it from a result: `node` for a potential, `branch` for the
    /// flow of a source.
    pub fn read<T>(&self, node: impl Fn(&str) -> Option<T>, branch: impl Fn(&str) -> Option<T>) -> Option<T> {
        match self {
            Quantity::Voltage(name) => node(name),
            Quantity::Current(name) => branch(name),
            Quantity::Statistics(inner) | Quantity::Spectrum(inner) => inner.read(node, branch),
            Quantity::Variable { .. } | Quantity::Limits(_) => None,
        }
    }
}

/// Everything one cell needs on both sides.
pub struct CellRun {
    /// The name the run is reported under: the model and the case.
    pub label: String,
    /// The twin, compiled and bound.
    pub bench: Bench,
    /// The oracle's answer to the cell's deck.
    pub reference: NgspiceReference,
    /// The analysis card of the deck.
    pub card: AnalysisCard,
    /// The quantities of the cell, as written.
    pub quantities: Vec<String>,
    /// The contract that judges the cell.
    pub contract: ToleranceContract,
    /// The instance whose stimulus is the input of a pole-zero run.
    pub input: Option<String>,
    /// The temperature of `.options temp=`, in degrees Celsius, when the deck sets one.
    pub temperature: Option<f64>,
    /// The tolerances the deck's `.options` states, which the twin is solved with as ngspice is.
    pub tolerances: DeckTolerances,
    /// The points ngspice is recorded to be wrong at.
    pub recorded: RecordedPoints,
}

impl CellRun {
    /// The solver's context: the run's temperature and tolerances, the same the oracle's `.options` sets.
    pub fn context(&self) -> AnalysisContext {
        let mut context = AnalysisContext::default();
        self.tolerances.apply(&mut context.tolerances);
        if let Some(celsius) = self.temperature {
            context.tolerances.set_temperature(celsius + 273.15);
        }
        context
    }

    /// The oracle's run, when there is one: a disabled comparison is `None`.
    pub fn golden(&self) -> Option<&Golden> {
        match &self.reference {
            NgspiceReference::Golden(golden) => Some(golden),
            NgspiceReference::Skipped => None,
        }
    }

    /// The point a comparison is reported at.
    pub fn point<'a>(&'a self, golden: &'a Golden, quantity: &'a str, at: Coordinate) -> Point<'a> {
        Point::new(&self.label, quantity, at).with_ngspice(golden.version())
    }

    /// The parsed quantities of the cell: values at points; `statistics(...)` belongs to a transient alone.
    pub fn parsed(&self) -> Result<Vec<Quantity>, String> {
        let quantities = self.parsed_with_statistics()?;
        match quantities.iter().find(|quantity| matches!(quantity, Quantity::Statistics(_) | Quantity::Spectrum(_))) {
            Some(found) => Err(format!("{}: `statistics({})` compares a random source's waveform and belongs to a transient", self.label, found.vector())),
            None => Ok(quantities),
        }
    }

    /// Whether the cell compares statistics, which read samples at print points and need no finer step than half of one.
    pub fn is_statistical(&self) -> bool {
        self.contract.is_statistical()
    }

    /// Refuses a cell that compares a statistic under another class than `STATISTICAL`, or a point under it.
    pub fn require_contract_class(&self, quantities: &[Quantity]) -> Result<(), String> {
        for quantity in quantities {
            let statistical = matches!(quantity, Quantity::Statistics(_) | Quantity::Spectrum(_));
            if statistical != self.contract.is_statistical() {
                return Err(format!("{}: `{}` is compared under the class STATISTICAL if and only if it is a `statistics(...)` or `spectrum(...)` quantity", self.label, quantity.vector()));
            }
        }
        Ok(())
    }

    /// The parsed quantities of a transient cell, `statistics(...)` among them.
    pub fn parsed_with_statistics(&self) -> Result<Vec<Quantity>, String> {
        self.quantities.iter().map(|text| Quantity::parse(text)).collect()
    }

    /// The value of `quantity` at the equilibrium `solved`, the last one the circuit accepted.
    fn equilibrium_value(&mut self, solved: &DcAnalysisResult, quantity: &Quantity) -> Result<f64, String> {
        match quantity.variable_path() {
            Some(path) => self.variable(&path)?,
            None => quantity.read(|node| solved.get_node(&self.bench.node(node)), |source| solved.get_branch(self.bench.source(source))),
        }
        .ok_or_else(|| format!("{}: the solve holds no `{}`", self.label, quantity.vector()))
    }

    /// The operating-point variable `path` names below the top at the last accepted solution: the bytes the solver kept
    /// (ABI §6.5), an `f64` as the device wrote it.
    fn variable(&mut self, path: &str) -> Result<Option<f64>, String> {
        let variable = self.bench.variable(path)?;
        Ok(self.bench.circuit().bound().analog.var(variable.instance(), variable.name()).and_then(ObservedVariable::value))
    }

    /// The name the oracle's export of the `index`th quantity is written under.
    pub fn export(&self, index: usize) -> String {
        ControlBlock::export_name(&self.label, index)
    }

    /// The control block that runs the analysis and writes what each quantity needs.
    pub fn control(kind: AnalysisKind, deck: &Deck, label: &str, quantities: &[String]) -> Result<Vec<String>, String> {
        ControlBlock { kind, deck, label, quantities }.lines()
    }
}

/// The control block of the oracle's run, written from the analysis card and the quantities of a cell.
struct ControlBlock<'a> {
    kind: AnalysisKind,
    deck: &'a Deck,
    label: &'a str,
    quantities: &'a [String],
}

impl ControlBlock<'_> {
    /// The lines of the block.
    fn lines(&self) -> Result<Vec<String>, String> {
        let card = self.deck.card();
        let mut lines = Vec::new();
        match self.kind {
            AnalysisKind::OperatingPoint => lines.extend(self.printed(card.command_line(), self.point_prints())),
            AnalysisKind::DirectCurrentSweep => lines.extend(self.saved()?.into_iter().chain(self.run_then(card.command_line(), self.exports(|text| Quantity::parse(text).map_or_else(|_| text.to_string(), |quantity| quantity.vector()))))),
            AnalysisKind::SmallSignal => lines.extend(self.run_then(card.command_line(), self.exports(|text| text.to_string()))),
            AnalysisKind::Transient => lines.extend(self.saved()?.into_iter().chain(self.run_then(card.command_line(), self.exports(|text| Quantity::parse(text).map_or_else(|_| text.to_string(), |quantity| quantity.vector()))))),
            AnalysisKind::Noise => lines.extend(self.run_then(card.command_line(), self.noise_exports()?)),
            AnalysisKind::Distortion => lines.extend(self.distortion()?),
            AnalysisKind::TransferFunction => lines.extend(self.printed(card.command_line(), ["print all".to_string()])),
            AnalysisKind::PoleZero => lines.extend(self.printed(card.command_line(), ["display".to_string(), "print all".to_string()])),
            AnalysisKind::Sensitivity => lines.extend(self.printed(card.command_line(), [format!("print {}", self.sensitivity_names()?.join(" "))])),
        }
        Ok(lines)
    }

    /// The analysis command and then what writes its results to files: `wrdata` keeps ngspice's own print precision, which the
    /// grids of the exports are compared at.
    fn run_then(&self, command: String, exports: Vec<String>) -> Vec<String> {
        std::iter::once(command).chain(exports).collect()
    }

    /// The analysis command and then what prints its results, at ten digits.
    fn printed(&self, command: String, prints: impl IntoIterator<Item = String>) -> Vec<String> {
        ["set numdgt=10".to_string(), command].into_iter().chain(prints).collect()
    }

    /// One `print` per quantity of an operating point; the limits of an instance are warnings ngspice prints by itself.
    fn point_prints(&self) -> Vec<String> {
        let vectors = self.quantities.iter().filter_map(|text| match Quantity::parse(text) {
            Ok(Quantity::Limits(_)) => None,
            Ok(quantity) => Some(quantity.vector()),
            Err(_) => Some(text.clone()),
        });
        vectors.map(|vector| format!("print {vector}")).collect()
    }

    /// The `save` before a DC sweep or a transient that exports an instance's operating-point variables: ngspice keeps one at
    /// each point only when a `save` names it; `all` keeps the vectors it keeps by itself. None when the cell reads no variable.
    fn saved(&self) -> Result<Option<String>, String> {
        let quantities: Vec<Quantity> = self.quantities.iter().map(|text| Quantity::parse(text)).collect::<Result<_, String>>()?;
        let saved: Vec<String> = quantities.iter().filter(|quantity| quantity.variable_path().is_some()).map(Quantity::vector).collect();
        Ok((!saved.is_empty()).then(|| format!("save all {}", saved.join(" "))))
    }

    /// One `wrdata` per quantity, of the vector `vector` names.
    fn exports(&self, vector: impl Fn(&str) -> String) -> Vec<String> {
        self.quantities.iter().enumerate().map(|(index, text)| format!("wrdata {} {}", ControlBlock::export_name(self.label, index), vector(text))).collect()
    }

    /// The name of the export of the `index`th quantity of the cell `label`.
    fn export_name(label: &str, index: usize) -> String {
        format!("{}_q{index}", label.replace(|letter: char| !letter.is_ascii_alphanumeric(), "_"))
    }

    /// The transient and ngspice's `fourier` command over the deck's `.four` card, with a table long enough for the harmonics listed.
    fn distortion(&self) -> Result<Vec<String>, String> {
        let (fundamental, vector) = self.deck.fourier().ok_or_else(|| "a distortion cell's deck holds no `.four <frequency> <vector>` card".to_string())?;
        let count = self.quantities.iter().map(|text| DistortionComparison::harmonic(text)).collect::<Result<Vec<usize>, String>>()?.into_iter().max().ok_or("a distortion cell lists no harmonic")? + 1;
        Ok(vec!["set numdgt=10".to_string(), format!("set nfreqs={count}"), self.deck.card().command_line(), format!("fourier {fundamental} {vector}")])
    }

    /// The exports of a noise run: the spectra are in the plot `noise1`, the totals in `noise2`; an `onoise_sum(...)` is
    /// computed in `noise1` from the per-source spectra it names, and an
    /// `onoise(<instance>.<source>)` is one of them.
    fn noise_exports(&self) -> Result<Vec<String>, String> {
        let mut lines = Vec::new();
        for (index, text) in self.quantities.iter().enumerate() {
            if let Some(sources) = NoiseSum::sources(text) {
                let export = ControlBlock::export_name(self.label, index);
                lines.push("setplot noise1".to_string());
                lines.push(format!("let {export} = {}", NoiseSum::expression(&sources)));
                lines.push(format!("wrdata {export} {export}"));
                continue;
            }
            let (plot, vector) = match text.as_str() {
                "onoise" => ("noise1", "onoise_spectrum".to_string()),
                "inoise" => ("noise1", "inoise_spectrum".to_string()),
                "onoise_total" => ("noise2", "onoise_total".to_string()),
                "inoise_total" => ("noise2", "inoise_total".to_string()),
                other => match TwinNoiseSource::parse(other) {
                    Some(source) => ("noise1", source.vector()),
                    None => return Err(format!("`{other}` is no quantity of a noise run: `onoise`, `inoise`, `onoise_total`, `inoise_total`, `onoise(<instance>.<source>)` or `onoise_sum(<vector> ...)`")),
                },
            };
            lines.push(format!("setplot {plot}"));
            lines.push(format!("wrdata {} {vector}", ControlBlock::export_name(self.label, index)));
        }
        Ok(lines)
    }

    /// The names a sensitivity run prints: a quantity `printed=instance.param` is printed as `printed`.
    fn sensitivity_names(&self) -> Result<Vec<String>, String> {
        self.quantities.iter().map(|text| SensitivityQuantity::parse(text).map(|quantity| quantity.printed)).collect()
    }
}

/// A noise quantity `onoise_sum(<vector> ...)`: the root of the sum of the squares of ngspice's per-source output spectra,
/// the vectors `onoise_<instance><source>` of the plot `noise1` (written when the `.noise` card gives its points per
/// summary). A device whose ngspice total leaves out sources it computes (a row of `deviations.md`) is held to this closed
/// form: its own output density, every source in, against the sum of the sources ngspice prints one by one.
pub struct NoiseSum;

impl NoiseSum {
    /// The per-source vectors `text` names, when it is an `onoise_sum(...)` quantity of at least one vector.
    pub fn sources(text: &str) -> Option<Vec<String>> {
        let inner = text.strip_prefix("onoise_sum(")?.strip_suffix(')')?;
        let sources: Vec<String> = inner.split_whitespace().map(str::to_string).collect();
        if sources.is_empty() { None } else { Some(sources) }
    }

    /// The ngspice expression of the sum: the root of the sum of each spectrum times itself.
    pub fn expression(sources: &[String]) -> String {
        let squares: Vec<String> = sources.iter().map(|source| format!("{source} * {source}")).collect();
        format!("sqrt({})", squares.join(" + "))
    }
}

/// A quantity of a sensitivity run: `printed=instance.param`, the name ngspice prints and the param the twin differentiates.
struct SensitivityQuantity {
    printed: String,
    instance: String,
    param: String,
}

impl SensitivityQuantity {
    /// The quantity a cell writes as `text`.
    fn parse(text: &str) -> Result<SensitivityQuantity, String> {
        let wrong = || format!("`{text}` is no quantity of a sensitivity run: write `printed=instance.param`, as `r1=r1.r`");
        let (printed, target) = text.split_once('=').ok_or_else(wrong)?;
        let (instance, param) = target.split_once('.').ok_or_else(wrong)?;
        Ok(SensitivityQuantity { printed: printed.to_string(), instance: instance.to_string(), param: param.to_string() })
    }
}

/// The operating point: each quantity against what ngspice prints.
pub struct OperatingPointComparison<'a> {
    /// The cell.
    pub run: &'a mut CellRun,
}

impl OperatingPointComparison<'_> {
    /// Compares every quantity; the number of comparisons made.
    pub fn compare(&mut self) -> Result<usize, String> {
        let quantities = self.run.parsed()?;
        let context = self.run.context();
        let solved = self.run.bench.circuit().dc(context).expect("dc").solve().map_err(|error| format!("{}: the operating point does not solve: {error}", self.run.label))?;
        let mut comparisons = 0;
        for quantity in &quantities {
            if let Quantity::Limits(instance) = quantity {
                comparisons += self.compare_limits(instance)?;
                continue;
            }
            let actual = self.run.equilibrium_value(&solved, quantity)?;
            if let Some(golden) = self.run.golden() {
                let name = quantity.vector();
                let at = self.run.point(golden, &name, Coordinate::OperatingPoint);
                self.run.contract.assert(&at, golden.printed(&name), actual);
                comparisons += 1;
            }
        }
        Ok(comparisons)
    }

    /// Compares the limits `instance` exceeds, one comparison for their number and two for each: its value and its limit.
    fn compare_limits(&self, instance: &str) -> Result<usize, String> {
        let path = self.run.bench.path(&instance.to_ascii_lowercase());
        let recorded = ExceededLimit::recorded(&self.run.bench.operating_point_records(self.run.context())?, &path);
        let Some(golden) = self.run.golden() else { return Ok(0) };
        let printed = ExceededLimit::printed(golden.stdout(), instance).map_err(|refusal| format!("{}: {refusal}", self.run.label))?;
        if printed.len() != recorded.len() {
            return Err(format!("{}: ngspice warns of {} limits of `{instance}` and the twin records {}: {printed:?} against {recorded:?}", self.run.label, printed.len(), recorded.len()));
        }
        for (index, (printed, recorded)) in printed.iter().zip(&recorded).enumerate() {
            for (part, expected, actual) in [("value", printed.measured, recorded.measured), ("limit", printed.limit, recorded.limit)] {
                let name = format!("limits({instance}) {} {part}", index + 1);
                self.run.contract.assert(&self.run.point(golden, &name, Coordinate::OperatingPoint), expected, actual);
            }
        }
        Ok(1 + 2 * printed.len())
    }
}

/// A DC sweep: the source named by the card is set to each value of ngspice's export and solved.
pub struct SweepComparison<'a> {
    /// The cell.
    pub run: &'a mut CellRun,
}

impl SweepComparison<'_> {
    /// Compares every quantity at every sweep value, each value solved once; the number of comparisons made.
    pub fn compare(&mut self) -> Result<usize, String> {
        let quantities = self.run.parsed()?;
        let source = self.run.card.argument(0)?.to_ascii_lowercase();
        let rows = self.rows(quantities.len())?;
        let mut comparisons = 0;
        let values = self.sweep_values(&rows)?;
        for (index, sweep) in values.iter().copied().enumerate() {
            let actual = self.solve_at(&source, sweep, SweepNeighbours { before: index > 0, after: index + 1 < values.len() }, &quantities)?;
            let Some(golden) = self.run.golden() else { continue };
            for ((quantity, rows), actual) in quantities.iter().zip(&rows).zip(actual) {
                self.run.contract.assert(&self.run.point(golden, &quantity.vector(), Coordinate::Sweep(sweep)), rows[index].1, actual);
                comparisons += 1;
            }
        }
        Ok(comparisons)
    }

    /// The oracle's rows of each of the cell's `count` quantities, the sweep value and ngspice's value there; none with no oracle.
    fn rows(&self, count: usize) -> Result<Vec<Vec<(f64, f64)>>, String> {
        let Some(golden) = self.run.golden() else { return Ok(Vec::new()) };
        let rows: Vec<Vec<(f64, f64)>> = (0..count).map(|index| golden.real(&self.run.export(index))).collect();
        let same_sweep = |one: &[(f64, f64)], other: &[(f64, f64)]| one.len() == other.len() && one.iter().zip(other).all(|(left, right)| left.0 == right.0);
        if rows.windows(2).all(|pair| same_sweep(&pair[0], &pair[1])) { Ok(rows) } else { Err(format!("{}: the exports of the quantities are not of one sweep", self.run.label)) }
    }

    /// The values the twin is solved at: those of the oracle's rows, the card's own with no oracle.
    fn sweep_values(&self, rows: &[Vec<(f64, f64)>]) -> Result<Vec<f64>, String> {
        rows.first().map_or_else(|| self.card_values(), |rows| Ok(rows.iter().map(|(sweep, _)| *sweep).collect()))
    }

    /// The values the card sweeps through: `start`, `start + step`, ... up to `stop`.
    fn card_values(&self) -> Result<Vec<f64>, String> {
        let (start, stop, step) = (AnalysisCard::number(self.run.card.argument(1)?)?, AnalysisCard::number(self.run.card.argument(2)?)?, AnalysisCard::number(self.run.card.argument(3)?)?);
        let count = ((stop - start) / step).round() as usize;
        Ok((0..=count).map(|index| start + step * index as f64).collect())
    }

    /// The twin solved with `source`'s `dc` at `sweep`, as a point of a DC sweep and no operating point (§11.1.1: a model may
    /// report a quantity at `.op` alone, as ngspice does), and the value of each quantity there.
    fn solve_at(&mut self, source: &str, sweep: f64, neighbours: SweepNeighbours, quantities: &[Quantity]) -> Result<Vec<f64>, String> {
        self.run.bench.set(source, "dc", sweep);
        let context = self.run.context();
        let solved = self.run.bench.circuit().dc(context).expect("dc").as_a_sweep_point().followed_by_another_point(neighbours.after).after_another_point(neighbours.before).solve().map_err(|error| format!("{}: the solve at {sweep} does not solve: {error}", self.run.label))?;
        quantities.iter().map(|quantity| self.run.equilibrium_value(&solved, quantity)).collect()
    }
}

/// Whether a point of a sweep has points on either side of it.
#[derive(Clone, Copy)]
struct SweepNeighbours {
    /// A point came before it.
    before: bool,
    /// Another point follows it.
    after: bool,
}

/// The frequency sweep a card writes: `dec|oct|lin`, points, start, stop.
struct FrequencySweep;

impl FrequencySweep {
    /// The options of the sweep whose four words are at `first` in the card's arguments.
    fn of(card: &AnalysisCard, first: usize) -> Result<AcSweepAnalysisOptions, String> {
        let kind = card.argument(first)?.to_ascii_lowercase();
        let points = AnalysisCard::number(card.argument(first + 1)?)?;
        let (start, stop) = (AnalysisCard::number(card.argument(first + 2)?)?, AnalysisCard::number(card.argument(first + 3)?)?);
        let steps = match kind.as_str() {
            "dec" => (points * (stop / start).log10()).round() as usize + 1,
            "oct" => (points * (stop / start).log2()).round() as usize + 1,
            "lin" => points as usize,
            other => return Err(format!("`{other}` is no sweep: `dec`, `oct` or `lin`")),
        };
        Ok(AcSweepAnalysisOptions { start_frequency: start, stop_frequency: stop, steps, logarithmic: kind != "lin" })
    }
}

/// An AC sweep: magnitude under the cell's contract (`AC_MAGNITUDE` in a cell of `AC_PHASE`, whose bound is in radians) and
/// phase under `AC_PHASE`, at ngspice's grid.
pub struct SmallSignalComparison<'a> {
    /// The cell.
    pub run: &'a mut CellRun,
}

impl SmallSignalComparison<'_> {
    /// Compares every quantity at every frequency; the number of comparisons made.
    pub fn compare(&mut self) -> Result<usize, String> {
        let quantities = self.run.parsed()?;
        let options = FrequencySweep::of(&self.run.card, 0)?;
        let context = self.run.context();
        let sweep = self.run.bench.circuit().ac(context).expect("ac").solve_sweep(options).map_err(|error| format!("{}: the sweep does not solve: {error}", self.run.label))?;
        let Some(golden) = self.run.golden() else { return Ok(0) };
        let mut comparisons = 0;
        for (index, quantity) in quantities.iter().enumerate() {
            let export = self.run.export(index);
            let rows = golden.complex(&export);
            golden.same_grid(&export, &sweep.iter().map(|step| step.frequency).collect::<Vec<f64>>());
            for ((frequency, wanted), step) in rows.iter().zip(sweep.iter()) {
                let actual = quantity
                    .read(|node| step.get_node(&self.run.bench.node(node)), |source| step.get_branch(self.run.bench.source(source)))
                    .ok_or_else(|| format!("{}: no `{}` at {frequency}", self.run.label, quantity.vector()))?;
                comparisons += self.compare_point(golden, quantity, *frequency, wanted, actual.norm(), actual.arg());
            }
        }
        Ok(comparisons)
    }

    /// The magnitude and, where the magnitude clears its floor, the phase of one point; the comparisons made.
    fn compare_point(&self, golden: &Golden, quantity: &Quantity, frequency: f64, wanted: &Complex, norm: f64, arg: f64) -> usize {
        let magnitude_name = format!("|{}|", quantity.vector());
        self.run.recorded.judge(self.run.contract.of_magnitude(), &self.run.point(golden, &magnitude_name, Coordinate::Frequency(frequency)), wanted.magnitude(), norm);
        if !ToleranceContract::phase_applies(wanted.magnitude()) {
            return 1;
        }
        let phase_name = format!("arg {}", quantity.vector());
        self.run.recorded.judge(&ToleranceContract::AC_PHASE, &self.run.point(golden, &phase_name, Coordinate::Frequency(frequency)), wanted.phase(), ToleranceContract::phase_beside(wanted.phase(), arg));
        2
    }
}

/// A transient: the twin's waveform read at ngspice's print points.
pub struct TransientComparison<'a> {
    /// The cell.
    pub run: &'a mut CellRun,
}

impl TransientComparison<'_> {
    /// The steps, accepted and rejected, a run may take for each one it would take at its largest step throughout.
    const STEPS_PER_LARGEST: usize = 4;

    /// The options the card writes: the stop time and the largest step. The step is never longer than the one the card states,
    /// the step the oracle's answer was converged at, nor than a tenth of the print step (half of it for a statistical cell,
    /// which has no point contract). The first step ends no later than `first_printed`, the first point ngspice prints: a
    /// branch released at the start jumps there, and a value read inside the step that holds the jump is a part of it. The
    /// budget of steps grows with a run that needs more at its largest step than a default one allows. No step but the last
    /// carries a re-entry state: the steps are read once, so a long run holds no circuit state per step.
    fn options(&self, first_printed: Option<f64>) -> Result<TransientAnalysisOptions, String> {
        let print_step = AnalysisCard::number(self.run.card.argument(0)?)?;
        let stop = AnalysisCard::number(self.run.card.argument(1)?)?;
        let printed = if self.run.is_statistical() { print_step / 2.0 } else { print_step / 10.0 };
        let cap = self.run.card.largest_step()?.map_or(printed, |stated| stated.min(printed));
        let mut options = TransientAnalysisOptions::new(stop, first_printed.map_or(cap, |first| first.min(cap))).with_reentry(Reentry::LastStep);
        options.max_time_step = cap;
        options.max_steps = options.max_steps.max(Self::STEPS_PER_LARGEST * (stop / cap).ceil() as usize);
        Ok(options)
    }

    /// The first time after the start at which ngspice prints; `None` when it was not run.
    fn first_printed(&self) -> Option<f64> {
        let golden = self.run.golden()?;
        golden.real(&self.run.export(0)).iter().map(|(time, _)| *time).find(|time| *time > 0.0)
    }

    /// The twin's transient, solved with the card's options, read as one waveform per quantity: the steps are read once and not
    /// kept, so a long run holds the values asked for and not every node of every step. `first_printed` is the first time a point
    /// is compared at, when points are.
    pub fn solve(&mut self, quantities: &[Quantity], first_printed: Option<f64>) -> Result<Vec<Waveform>, String> {
        let mut options = self.options(first_printed)?;
        options.record_operating_point_variables = quantities.iter().any(|quantity| quantity.variable_path().is_some());
        let context = self.run.context();
        let result = self.run.bench.circuit().transient(options, context).expect("transient").solve().map_err(|error| format!("{}: the transient does not solve: {error}", self.run.label))?;
        quantities.iter().map(|quantity| self.waveform(quantity, &result)).collect()
    }

    /// The waveform of `quantity` over the steps of a solved transient.
    fn waveform(&self, quantity: &Quantity, result: &piperine_solver::prelude::TransientAnalysisResult) -> Result<Waveform, String> {
        let mut times = Vec::new();
        let mut values = Vec::new();
        let variable = quantity.variable_path().map(|path| self.run.bench.variable(&path)).transpose()?;
        for step in result.iter() {
            let value = match &variable {
                Some(variable) => step.operating_point_variable(variable.instance(), variable.name()).and_then(ObservedVariable::value),
                None => quantity.read(|node| step.get_node(&self.run.bench.node(node)), |source| step.get_branch(self.run.bench.source(source))),
            };
            let value = value.ok_or_else(|| format!("{}: no `{}` in a step", self.run.label, quantity.vector()))?;
            times.push(step.time());
            values.push(value);
        }
        Ok(Waveform::new(times, values))
    }

    /// Compares every quantity at every print point; the number of comparisons made.
    pub fn compare(&mut self) -> Result<usize, String> {
        let quantities = self.run.parsed_with_statistics()?;
        self.run.require_contract_class(&quantities)?;
        let waveforms = self.solve(&quantities, self.first_printed())?;
        let Some(golden) = self.run.golden() else { return Ok(0) };
        let mut comparisons = 0;
        for (index, (quantity, waveform)) in quantities.iter().zip(waveforms).enumerate() {
            let rows = golden.real(&self.run.export(index));
            comparisons += match quantity {
                Quantity::Statistics(_) => self.compare_statistics(quantity, &waveform, &rows, false)?,
                Quantity::Spectrum(_) => self.compare_statistics(quantity, &waveform, &rows, true)?,
                _ => self.compare_points(golden, quantity, &waveform, &rows)?,
            };
        }
        Ok(comparisons)
    }

    /// The waveform at each print point against ngspice's value there, read between the twin's steps to the order of its
    /// integrator, so that the difference is the two solutions' and not the reading's; the number compared.
    fn compare_points(&self, golden: &Golden, quantity: &Quantity, waveform: &Waveform, rows: &[(f64, f64)]) -> Result<usize, String> {
        for (time, wanted) in rows {
            let actual = waveform.at_second_order(*time).ok_or_else(|| format!("{}: the time {time:e} s lies outside the solver's result", self.run.label))?;
            self.run.contract.assert(&self.run.point(golden, &quantity.vector(), Coordinate::Time(*time)), *wanted, actual);
        }
        Ok(rows.len())
    }

    /// The statistics of the twin's waveform at ngspice's print points against those of ngspice's samples: two runs of one
    /// distribution, not two runs of one sequence, so they agree within the standard errors of the estimators.
    fn compare_statistics(&self, quantity: &Quantity, waveform: &Waveform, rows: &[(f64, f64)], spectrum_only: bool) -> Result<usize, String> {
        let twin: Result<Vec<f64>, String> = rows.iter().map(|(time, _)| waveform.at(*time).ok_or_else(|| format!("{}: the time {time:e} s lies outside the solver's result", self.run.label))).collect();
        let wanted = RandomStatistics::of(&rows.iter().map(|(_, value)| *value).collect::<Vec<f64>>())?;
        let actual = RandomStatistics::of(&twin?)?;
        let name = format!("statistics of {}", quantity.vector());
        let fixture = format!("{} / {name}", self.run.label);
        Ok(if spectrum_only { wanted.assert_correlated_consistent(&actual, &fixture) } else { wanted.assert_consistent(&actual, &fixture) })
    }
}

/// The harmonics of a transient: the twin's waveform and ngspice's `fourier` command, measured by the same sum.
pub struct DistortionComparison<'a> {
    /// The cell.
    pub run: &'a mut CellRun,
    /// The fundamental frequency of the deck's `.four` card, in hertz.
    pub fundamental: f64,
    /// The vector of the deck's `.four` card, as written.
    pub vector: String,
}

impl DistortionComparison<'_> {
    /// The harmonic a quantity `harmonic(k)` names.
    pub fn harmonic(text: &str) -> Result<usize, String> {
        text.strip_prefix("harmonic(").and_then(|rest| rest.strip_suffix(')')).and_then(|number| number.parse().ok()).filter(|harmonic| *harmonic >= 1).ok_or_else(|| format!("`{text}` is no quantity of a distortion run: write `harmonic(<k>)`"))
    }

    /// Compares each harmonic the cell lists; the number of comparisons made.
    pub fn compare(&mut self) -> Result<usize, String> {
        let harmonics: Result<Vec<usize>, String> = self.run.quantities.iter().map(|text| DistortionComparison::harmonic(text)).collect();
        let count = harmonics?.into_iter().max().ok_or_else(|| format!("{}: a distortion cell lists no harmonic", self.run.label))? + 1;
        let quantity = Quantity::parse(&self.vector)?;
        let mut transient = TransientComparison { run: &mut *self.run };
        let waveform = transient.solve(std::slice::from_ref(&quantity), None)?.remove(0);
        let actual = HarmonicTable::measure(&waveform, self.fundamental, count)?;
        let Some(golden) = self.run.golden() else { return Ok(0) };
        let wanted = HarmonicTable::printed(golden.stdout(), &quantity.vector())?;
        Ok(wanted.assert_against(&actual, count - 1, self.run.contract, &self.run.label, golden.version()))
    }
}

/// A noise run: the output density per frequency and the band totals, input-referred too when asked.
pub struct NoiseComparison<'a> {
    /// The cell.
    pub run: &'a mut CellRun,
}

impl NoiseComparison<'_> {
    /// The node of the card's output `v(<node>)`.
    fn output(&self) -> Result<String, String> {
        let output = self.run.card.argument(0)?;
        output.strip_prefix("v(").or_else(|| output.strip_prefix("V(")).and_then(|rest| rest.strip_suffix(')')).map(str::to_string).ok_or_else(|| format!("{}: the noise output `{output}` is no `v(<node>)`", self.run.label))
    }

    /// Compares every quantity; the number of comparisons made.
    pub fn compare(&mut self) -> Result<usize, String> {
        let sweep = FrequencySweep::of(&self.run.card, 2)?;
        let output = self.output()?;
        let input = self.run.card.argument(1)?.to_ascii_lowercase();
        let options = NoiseAnalysisOptions { sweep_options: sweep.clone(), output_node: self.run.bench.node(&output), reference_node: NodeIdentifier::Gnd, input_source_name: Some(self.run.bench.path(&input)), output_flow: None };
        let context = self.run.context();
        let result = self.run.bench.circuit().noise(options, context).map_err(|error| format!("{}: the noise analysis does not start: {error}", self.run.label))?.solve().map_err(|error| format!("{}: the noise sweep does not solve: {error}", self.run.label))?;
        let Some(golden) = self.run.golden() else { return Ok(0) };
        let band = Coordinate::Band(sweep.start_frequency, sweep.stop_frequency);
        let mut comparisons = 0;
        for (index, name) in self.run.quantities.iter().enumerate() {
            let export = self.run.export(index);
            comparisons += match name.as_str() {
                "onoise" => self.compare_density(golden, name, &export, &result.frequencies, result.out_noise_squared.iter().copied()),
                "inoise" => self.compare_density(golden, name, &export, &result.frequencies, result.input_noise_squared.clone().ok_or_else(|| format!("{}: the run has no input-referred density", self.run.label))?.into_iter()),
                "onoise_total" => self.compare_total(golden, name, &export, band, result.output_total),
                text if NoiseSum::sources(text).is_some() => self.compare_density(golden, name, &export, &result.frequencies, result.out_noise_squared.iter().copied()),
                "inoise_total" => self.compare_total(golden, name, &export, band, result.input_total.ok_or_else(|| format!("{}: the run has no input-referred total", self.run.label))?),
                other => self.compare_density(golden, name, &export, &result.frequencies, self.source_density(&result, other)?.into_iter()),
            };
        }
        Ok(comparisons)
    }

    /// The power density of the noise source the quantity `quantity`, `onoise(<instance>.<source>)`, names: every
    /// contribution of that name of the instance, summed (a module may write one source in the two arms of an `if`). A
    /// quantity of no other form, or a source the run does not have, fails by name, listing the sources the run has.
    fn source_density(&self, result: &NoiseAnalysisResult, quantity: &str) -> Result<Vec<f64>, String> {
        let source = TwinNoiseSource::parse(quantity).ok_or_else(|| format!("{}: `{quantity}` is no quantity of a noise run", self.run.label))?;
        let element = self.run.bench.path(&source.instance);
        let named: Vec<&NoiseContribution> = result.contributions().iter().filter(|contribution| contribution.element == element && contribution.source == source.source).collect();
        if named.is_empty() {
            let held: Vec<String> = result.contributions().iter().map(|contribution| format!("{}.{}", contribution.element, contribution.source)).collect();
            return Err(format!("{}: no noise source `{}` of `{element}`; the run has {held:?}", self.run.label, source.source));
        }
        Ok((0..result.frequencies.len()).map(|index| named.iter().map(|contribution| contribution.psd[index]).sum()).collect())
    }

    /// A density at every frequency: ngspice prints a root of a power, the twin holds the power.
    fn compare_density(&self, golden: &Golden, name: &str, export: &str, frequencies: &[f64], squared: impl Iterator<Item = f64>) -> usize {
        golden.same_grid(export, frequencies);
        let rows = golden.real(export);
        for ((frequency, wanted), actual_squared) in rows.iter().zip(squared) {
            self.run.recorded.judge(&self.run.contract, &self.run.point(golden, name, Coordinate::Frequency(*frequency)), *wanted, actual_squared.sqrt());
        }
        rows.len()
    }

    /// A band total.
    fn compare_total(&self, golden: &Golden, name: &str, export: &str, band: Coordinate, actual: f64) -> usize {
        self.run.recorded.judge(&self.run.contract, &self.run.point(golden, name, band), golden.real(export)[0].1, actual);
        1
    }
}

/// One noise source of one instance, `onoise(<instance>.<source>)`: its output density, which ngspice writes as
/// `onoise_<instance>_<source>` in the plot `noise1` when the card asks a summary at every point (its last argument 1).
struct TwinNoiseSource {
    /// The instance of the twin's top module.
    instance: String,
    /// The source, as both sides name it: `rd`, `rs`, `id`, `1overf`.
    source: String,
}

impl TwinNoiseSource {
    /// The source a quantity `onoise(<instance>.<source>)` names; `None` for any other text.
    fn parse(text: &str) -> Option<TwinNoiseSource> {
        let inner = text.strip_prefix("onoise(")?.strip_suffix(')')?;
        let (instance, source) = inner.split_once('.')?;
        (!instance.is_empty() && !source.is_empty()).then(|| TwinNoiseSource { instance: instance.to_string(), source: source.to_string() })
    }

    /// The vector ngspice writes the density under.
    fn vector(&self) -> String {
        format!("onoise_{}_{}", self.instance.to_ascii_lowercase(), self.source.to_ascii_lowercase())
    }
}

/// A transfer function: the gain and the two resistances against what ngspice prints.
pub struct TransferComparison<'a> {
    /// The cell.
    pub run: &'a mut CellRun,
}

impl TransferComparison<'_> {
    /// Compares `gain`, `output_resistance` and `input_resistance` as the cell lists them; the number of comparisons made.
    pub fn compare(&mut self) -> Result<usize, String> {
        let output = self.run.card.argument(0)?.to_string();
        let source = self.run.card.argument(1)?.to_ascii_lowercase();
        let node = output.to_ascii_lowercase().strip_prefix("v(").and_then(|rest| rest.strip_suffix(')')).map(str::to_string).ok_or_else(|| format!("{}: the output `{output}` of `.tf` is no `v(<node>)`", self.run.label))?;
        let options = TransferFunctionAnalysisOptions { output: AnalogVariable::Node(self.run.bench.node(&node)), output_ref: None, input: TransferInput::Voltage(self.run.bench.source(&source)) };
        let context = self.run.context();
        let result = self.run.bench.circuit().transfer_function(options, context).and_then(|mut solver| solver.solve()).map_err(|error| format!("{}: the transfer does not solve: {error}", self.run.label))?;
        let Some(golden) = self.run.golden() else { return Ok(0) };
        let rows = [("gain", "transfer_function".to_string(), result.gain), ("output_resistance", format!("output_impedance_at_{}", output.to_ascii_lowercase()), result.output_resistance), ("input_resistance", format!("{source}#input_impedance"), result.input_resistance)];
        let mut comparisons = 0;
        for (name, printed, actual) in rows.into_iter().filter(|(name, _, _)| self.run.quantities.iter().any(|listed| listed == name)) {
            self.run.contract.assert(&self.run.point(golden, name, Coordinate::OperatingPoint), golden.printed(&printed), actual);
            comparisons += 1;
        }
        Ok(comparisons)
    }
}

/// Poles and zeros, root for root, sorted by real then imaginary part.
pub struct RootsComparison<'a> {
    /// The cell.
    pub run: &'a mut CellRun,
}

impl RootsComparison<'_> {
    /// Orders roots by real part, then imaginary.
    fn sort(roots: &mut [Complex]) {
        roots.sort_by(|a, b| a.real.total_cmp(&b.real).then(a.imaginary.total_cmp(&b.imaginary)));
    }

    /// The roots ngspice printed as `<kind>(1)`, `<kind>(2)`, ..., sorted.
    fn printed(golden: &Golden, kind: &str) -> Vec<Complex> {
        let listed = golden.stdout().lines().filter(|line| line.trim_start().starts_with(&format!("{kind}(")) && line.contains(" : ")).count();
        let mut roots: Vec<Complex> = (1..=listed).map(|k| golden.printed_complex(&format!("{kind}({k})"))).collect();
        RootsComparison::sort(&mut roots);
        roots
    }

    /// Compares the `poles` and `zeros` the cell lists; the number of comparisons made.
    pub fn compare(&mut self) -> Result<usize, String> {
        let output = self.run.card.argument(2)?.to_string();
        let input = self.run.input.clone().ok_or_else(|| format!("{}: a pole-zero cell names the stimulus of the twin by `input`", self.run.label))?;
        let options = PoleZeroOptions { input: self.run.bench.stimulus(&input), output: AnalogVariable::Node(self.run.bench.node(&output)), output_ref: None };
        let context = self.run.context();
        let solver = self.run.bench.circuit().pz(options, context).map_err(|error| format!("{}: the pencil does not extract: {error}", self.run.label))?;
        let mut comparisons = 0;
        for (listed, kind, roots) in [("poles", "pole", solver.poles()), ("zeros", "zero", solver.zeros())] {
            if !self.run.quantities.iter().any(|name| name == listed) {
                continue;
            }
            let roots = roots.map_err(|error| format!("{}: no {listed}: {error}", self.run.label))?;
            let mut actual: Vec<Complex> = roots.iter().map(|root| Complex { real: root.re, imaginary: root.im }).collect();
            RootsComparison::sort(&mut actual);
            comparisons += self.compare_kind(kind, &actual)?;
        }
        Ok(comparisons)
    }

    /// The roots of one kind against ngspice's; the comparisons made.
    fn compare_kind(&self, kind: &str, actual: &[Complex]) -> Result<usize, String> {
        let Some(golden) = self.run.golden() else { return Ok(0) };
        let wanted = RootsComparison::printed(golden, kind);
        if wanted.len() != actual.len() {
            return Err(format!("{}: ngspice lists {} {kind}s, the twin gives {}: {actual:?}", self.run.label, wanted.len(), actual.len()));
        }
        for (k, (wanted, actual)) in wanted.iter().zip(actual).enumerate() {
            for (part, golden_value, actual_value) in [("re", wanted.real, actual.real), ("im", wanted.imaginary, actual.imaginary)] {
                let quantity = format!("{kind}({}) {part}", k + 1);
                self.run.contract.assert(&self.run.point(golden, &quantity, Coordinate::OperatingPoint), golden_value, actual_value);
            }
        }
        Ok(wanted.len() * 2)
    }
}

/// DC sensitivities of one node to params: `printed=instance.param`.
pub struct SensitivityComparison<'a> {
    /// The cell.
    pub run: &'a mut CellRun,
}

impl SensitivityComparison<'_> {
    /// Compares every derivative the cell lists; the number of comparisons made.
    pub fn compare(&mut self) -> Result<usize, String> {
        let output = self.run.card.argument(0)?.to_ascii_lowercase();
        let node = output.strip_prefix("v(").and_then(|rest| rest.strip_suffix(')')).map(str::to_string).ok_or_else(|| format!("{}: the output `{output}` of `.sens` is no `v(<node>)`", self.run.label))?;
        let quantities: Result<Vec<SensitivityQuantity>, String> = self.run.quantities.iter().map(|text| SensitivityQuantity::parse(text)).collect();
        let quantities = quantities?;
        let variable = AnalogVariable::Node(self.run.bench.node(&node));
        let params: Vec<(String, String)> = quantities.iter().map(|quantity| (self.run.bench.path(&quantity.instance), quantity.param.clone())).collect();
        let net = self.run.bench.circuit().nets().into_iter().find(|net| net.analog_variable().is_some_and(|candidate| **candidate == variable)).ok_or_else(|| format!("{}: no net for `{output}`", self.run.label))?;
        let label = net.label().to_string();
        let context = self.run.context();
        let result = self.run.bench.circuit().sensitivity(SensitivityAnalysisOptions::new(vec![net], params), context).and_then(|solver| solver.solve()).map_err(|error| format!("{}: the sensitivity does not solve: {error}", self.run.label))?;
        let Some(golden) = self.run.golden() else { return Ok(0) };
        for quantity in &quantities {
            let actual = result.get(&label, &self.run.bench.path(&quantity.instance), &quantity.param).ok_or_else(|| format!("{}: no d({output})/d({}.{})", self.run.label, quantity.instance, quantity.param))?;
            let name = format!("d {output} / d {}.{}", quantity.instance, quantity.param);
            self.run.contract.assert(&self.run.point(golden, &name, Coordinate::OperatingPoint), golden.printed(&quantity.printed), actual);
        }
        Ok(quantities.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quantity_is_a_voltage_or_a_current_and_nothing_else() {
        assert_eq!(Quantity::parse("v(mid)"), Ok(Quantity::Voltage("mid".into())));
        assert_eq!(Quantity::parse("i(V1)"), Ok(Quantity::Current("V1".into())));
        assert_eq!(Quantity::parse("v(MID)").map(|quantity| quantity.vector()), Ok("v(mid)".to_string()));
        assert!(Quantity::parse("mid").expect_err("no brackets").contains("no quantity"));
        assert!(Quantity::parse("v()").is_err());
        assert_eq!(Quantity::parse("@D1[gd]"), Ok(Quantity::Variable { instance: "D1".into(), name: "gd".into(), twin: "gd".into() }));
        assert_eq!(Quantity::parse("@R2[p=power]"), Ok(Quantity::Variable { instance: "R2".into(), name: "p".into(), twin: "power".into() }));
        assert_eq!(Quantity::parse("@R2[p=power]").map(|quantity| quantity.vector()), Ok("@r2[p]".to_string()));
        assert_eq!(Quantity::parse("@D1[gd]").map(|quantity| quantity.vector()), Ok("@d1[gd]".to_string()));
        assert!(Quantity::parse("@d1[]").is_err());
        assert_eq!(Quantity::parse("limits(Q1)"), Ok(Quantity::Limits("Q1".into())));
    }

    #[test]
    fn a_sweep_saves_the_operating_point_variables_it_exports_and_nothing_when_it_has_none() {
        let deck = Deck::parse("* t\n.dc vd 0.5 1.0 0.25\n").expect("a deck");
        let control = |quantities: &[&str]| CellRun::control(AnalysisKind::DirectCurrentSweep, &deck, "m-c", &quantities.iter().map(|text| text.to_string()).collect::<Vec<String>>());
        assert_eq!(control(&["i(vd)"]), Ok(vec!["dc vd 0.5 1.0 0.25".to_string(), "wrdata m_c_q0 i(vd)".to_string()]));
        let with_a_variable = ["save all @m1[qb]", "dc vd 0.5 1.0 0.25", "wrdata m_c_q0 i(vd)", "wrdata m_c_q1 @m1[qb]"];
        assert_eq!(control(&["i(vd)", "@m1[qb=charge]"]), Ok(with_a_variable.map(str::to_string).to_vec()));
    }

    #[test]
    fn an_operating_point_prints_each_vector_and_leaves_the_limits_to_the_warnings() {
        let deck = Deck::parse("* t\n.op\n").expect("a deck");
        let texts = ["v(c)", "limits(q1)"].map(str::to_string);
        assert_eq!(CellRun::control(AnalysisKind::OperatingPoint, &deck, "m-c", &texts), Ok(vec!["set numdgt=10".to_string(), "op".to_string(), "print v(c)".to_string()]));
    }

    #[test]
    fn a_transient_saves_the_operating_point_variables_it_exports_and_nothing_when_it_has_none() {
        let deck = Deck::parse("* t\n.tran 1n 10n\n").expect("a deck");
        let control = |quantities: &[&str]| CellRun::control(AnalysisKind::Transient, &deck, "m-c", &quantities.iter().map(|text| text.to_string()).collect::<Vec<String>>());
        assert_eq!(control(&["statistics(v(a))"]), Ok(vec!["tran 1n 10n".to_string(), "wrdata m_c_q0 v(a)".to_string()]));
        let with_a_variable = ["save all @m1[qgs]", "tran 1n 10n", "wrdata m_c_q0 v(a)", "wrdata m_c_q1 @m1[qgs]"];
        assert_eq!(control(&["v(a)", "@M1[qgs=charge]"]), Ok(with_a_variable.map(str::to_string).to_vec()));
    }

    #[test]
    fn the_variables_a_cell_reads_are_paths_below_the_top_and_other_quantities_read_none() {
        let texts = ["v(a)", "@M1[is=analog.is]", "onoise", "@m2[vbs=device.vbs]", "i(v1)", "@card[vto=m1:analog.vto]"].map(str::to_string);
        assert_eq!(Quantity::observed(&texts), ["m1.analog.is", "m2.device.vbs", "m1.analog.vto"]);
        assert_eq!(Quantity::parse(&texts[5]).map(|quantity| quantity.vector()), Ok("@card[vto]".to_string()));
    }

    #[test]
    fn the_sensitivity_quantity_names_the_printed_vector_the_instance_and_the_param() {
        let quantity = SensitivityQuantity::parse("r1=r1.r").expect("parses");
        assert_eq!((quantity.printed.as_str(), quantity.instance.as_str(), quantity.param.as_str()), ("r1", "r1", "r"));
        assert!(SensitivityQuantity::parse("r1").is_err());
    }
}
