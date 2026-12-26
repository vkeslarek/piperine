//! `ShapePrinter`: the builder calls a plan made, printed as the `ShapeBuilder` calls that make them again. One call
//! per continuous and event pin, term, limit, small-signal source, crossing, operating-point variable, trace, function
//! and reaction, in the order the plan made them so each row keeps its index, each under a comment with the row's
//! index, name and origin; the discrete pins, which grow with a design, are rows of the table file, declared by one
//! statement (design.md §6.1). A shipped layout prints by its static (`F64`), every read and write as the constructor that names it,
//! with its byte length and what it addresses. The printer records every ABI item it names, so the file that holds
//! the calls imports exactly those.

use std::collections::BTreeSet;

use piperine_abi::layout::{BIT, BYTE, F64, NONE};
use piperine_abi::raw::{ShapeField, ShapeLayout, leaf};
use piperine_abi::shape::builder::{AuthoredPin, ShapeBuilder};
use piperine_abi::shape::specification::{
    Aspect, CommitSiteSpecification, ContinuousPinSpecification, DelayInterpolation, FunctionSpecification, Linkage,
    LinkageKind, Read, ReactionSpecification, TermEnd, TermOperator, ToleranceSource, TypedRead, Write,
};

use crate::print::static_rows::StaticRows;
use crate::print::{BlockChunks, LibraryPrinter, Text};
use crate::runtime::tables::TableSection;

/// A named `u32` constant of the ABI.
type Named = (&'static str, u32);

const LEAVES: &[Named] = &[
    ("BOOL", leaf::BOOL),
    ("U8", leaf::U8),
    ("U16", leaf::U16),
    ("U32", leaf::U32),
    ("U64", leaf::U64),
    ("I8", leaf::I8),
    ("I16", leaf::I16),
    ("I32", leaf::I32),
    ("I64", leaf::I64),
    ("F32", leaf::F32),
    ("F64", leaf::F64),
];

/// The name of each row of a builder's tables, for the comment on a read or write.
#[derive(Debug, Default)]
struct RowNames {
    continuous: Vec<String>,
    discrete: Vec<String>,
    event: Vec<String>,
    terms: Vec<String>,
    limits: Vec<String>,
    sources: Vec<String>,
    crossings: Vec<String>,
    variables: Vec<String>,
    traces: Vec<String>,
}

impl RowNames {
    /// The names of every row of `builder`.
    fn of(builder: &ShapeBuilder) -> RowNames {
        let mut names = RowNames::default();
        for pin in builder.pins() {
            match pin {
                AuthoredPin::Continuous(_, pin) => names.continuous.push(pin.name.to_string()),
                AuthoredPin::Discrete(_, pin) => names.discrete.push(pin.name.to_string()),
                AuthoredPin::Event(_, pin) => names.event.push(pin.name.to_string()),
            }
        }
        names.terms = builder.terms().iter().map(|row| row.name.to_string()).collect();
        names.limits = builder.limits().iter().map(|row| row.name.to_string()).collect();
        names.sources = builder.small_signal_sources().iter().map(|row| row.name.to_string()).collect();
        names.crossings = builder.crossings().iter().map(|row| row.name.to_string()).collect();
        names.variables = builder.operating_point_variables().iter().map(|row| row.name.to_string()).collect();
        names.traces = builder.traces().iter().map(|row| row.name.to_string()).collect();
        names
    }

    /// The name of row `index` of a table, or the row's number.
    fn row(table: &[String], index: u32) -> String {
        table.get(index as usize).cloned().unwrap_or_else(|| format!("row {index}"))
    }

    /// What an aspect of a row addresses, as a reader names it: `a`, `b0.flow`, `vd.previous`, `time`.
    fn aspect(&self, aspect: Aspect, index: u32) -> String {
        match aspect {
            Aspect::ContinuousPinValue => Self::row(&self.continuous, index),
            Aspect::DiscretePinValue => Self::row(&self.discrete, index),
            Aspect::DiscretePinPrevious => format!("{}.previous", Self::row(&self.discrete, index)),
            Aspect::DiscretePinChanged => format!("{}.changed", Self::row(&self.discrete, index)),
            Aspect::EventPinFired => format!("{}.fired", Self::row(&self.event, index)),
            Aspect::TermValue => Self::row(&self.terms, index),
            Aspect::TermDelay => format!("{}.delay", Self::row(&self.terms, index)),
            Aspect::LimitValue => Self::row(&self.limits, index),
            Aspect::LimitPrevious => format!("{}.previous", Self::row(&self.limits, index)),
            Aspect::LimitAge => format!("{}.age", Self::row(&self.limits, index)),
            Aspect::LimitProposed => format!("{}.proposed", Self::row(&self.limits, index)),
            Aspect::SmallSignalSourceValue => Self::row(&self.sources, index),
            Aspect::SmallSignalSourceStrength => format!("{}.strength", Self::row(&self.sources, index)),
            Aspect::CrossingValue => Self::row(&self.crossings, index),
            Aspect::OperatingPointVariableValue => Self::row(&self.variables, index),
            Aspect::TraceRecord => Self::row(&self.traces, index),
            Aspect::Time => "time".to_string(),
            Aspect::Frequency => "frequency".to_string(),
            Aspect::Equilibrium => "equilibrium".to_string(),
            Aspect::MinimumConductance => "minimum_conductance".to_string(),
            Aspect::SourceScale => "source_scale".to_string(),
            Aspect::Tick => "tick".to_string(),
            Aspect::Horizon => "horizon".to_string(),
            Aspect::StepBound => "step_bound".to_string(),
            Aspect::TermKernelLag => format!("{}.kernel_lag", Self::row(&self.terms, index)),
            Aspect::TermKernelValue => format!("{}.kernel_value", Self::row(&self.terms, index)),
            Aspect::TermSteadyGain => format!("{}.steady_gain", Self::row(&self.terms, index)),
            Aspect::TermResponse => format!("{}.response", Self::row(&self.terms, index)),
            Aspect::TermOutput => format!("{}.output", Self::row(&self.terms, index)),
        }
    }
}

/// Prints a builder's calls as `ShapeBuilder` calls and records the ABI items the calls name.
#[derive(Debug)]
pub struct ShapePrinter {
    uses: BTreeSet<&'static str>,
    /// The most partials a function declares a statement each.
    bound: usize,
}

impl Default for ShapePrinter {
    fn default() -> ShapePrinter {
        ShapePrinter { uses: BTreeSet::new(), bound: BlockChunks::BOUND }
    }
}

impl ShapePrinter {
    /// A shape printer with no recorded imports.
    pub fn new() -> ShapePrinter {
        ShapePrinter::default()
    }

    /// The printer with `bound` in place of `BlockChunks::BOUND`.
    pub fn with_bound(self, bound: usize) -> ShapePrinter {
        ShapePrinter { bound, ..self }
    }

    /// The paths of every ABI item a printed shape names, sorted: what its file imports.
    pub fn uses(&self) -> &BTreeSet<&'static str> {
        &self.uses
    }

    /// The calls of `builder` as the statements that make them again: `let mut s = ShapeBuilder::new();`, one call
    /// per row under its comment, but the discrete pins, which one statement declares from the rows of the table file
    /// that `owner` (a body or a unit, `TableSection`) owns, and the frozen shape `s.freeze()` as the value.
    pub fn prototype(&mut self, builder: &ShapeBuilder, owner: u32) -> String {
        self.uses.insert("piperine_abi::shape::builder::ShapeBuilder");
        let names = RowNames::of(builder);
        let mut t = Text::new();
        t.line("let mut s = ShapeBuilder::new();");
        self.pins(&mut t, builder);
        Self::discrete_pins(&mut t, builder, owner);
        self.analog(&mut t, builder);
        self.watches(&mut t, builder);
        for (i, function) in builder.functions().iter().enumerate() {
            t.line(&format!("// function {i} `{}` @ {}", function.name, function.origin));
            self.function(&mut t, &names, function);
        }
        for (i, reaction) in builder.reactions().iter().enumerate() {
            t.line(&format!("// reaction {i} `{}` @ {}", reaction.name, reaction.origin));
            self.reaction(&mut t, &names, reaction);
        }
        t.line("s.freeze().unwrap_or_else(|refused| panic!(\"the shape the plan froze is refused: {refused}\"))");
        let mut text = t.finish();
        text.pop();
        text
    }

    /// One call per continuous and event pin, in the order the plan made them: the comment numbers the pin in the
    /// present order. The discrete pins are declared from the table (`ShapePrinter::discrete_pins`); a pin's index is its
    /// row in its own table, so declaring them apart from the others gives every pin the index it had.
    fn pins(&mut self, t: &mut Text, builder: &ShapeBuilder) {
        for (present, pin) in builder.pins().iter().enumerate() {
            match pin {
                AuthoredPin::Continuous(_, pin) => {
                    t.line(&format!("// pin {present} `{}` @ {}", pin.name, pin.origin));
                    let call = self.continuous_pin(pin);
                    t.line(&format!("s.continuous_pin({call});"));
                }
                AuthoredPin::Discrete(..) => {}
                AuthoredPin::Event(_, pin) => {
                    t.line(&format!("// pin {present} `{}` @ {}", pin.name, pin.origin));
                    self.uses.insert("piperine_abi::shape::specification::EventPinSpecification");
                    let linkage = self.linkage(pin.linkage);
                    t.line(&format!("s.event_pin(EventPinSpecification::new({:?}, {linkage}).origin({:?}));", pin.name, pin.origin));
                }
            }
        }
    }

    /// The specification of a continuous pin, with every setting the plan gave.
    fn continuous_pin(&mut self, pin: &ContinuousPinSpecification<'_>) -> String {
        self.uses.insert("piperine_abi::shape::specification::ContinuousPinSpecification");
        let mut call = format!("ContinuousPinSpecification::new({:?}, {}).origin({:?})", pin.name, self.linkage(pin.linkage), pin.origin);
        if !pin.unit.is_empty() {
            call.push_str(&format!(".unit({:?})", pin.unit));
        }
        for (setting, value) in [("hold_potential", pin.hold_potential), ("potential_tolerance", pin.potential_tolerance), ("flow_tolerance", pin.flow_tolerance)] {
            if let Some(value) = value {
                call.push_str(&format!(".{setting}({})", Text::real(value)));
            }
        }
        call
    }

    /// The one statement that declares every discrete pin of `builder`, in its order, from the rows `owner` owns in the
    /// table file (`TableWriter::pins` writes them); nothing when the shape has none. The comment names the first and the
    /// last pin, so a reader finds them in the decoded table.
    fn discrete_pins(t: &mut Text, builder: &ShapeBuilder, owner: u32) {
        let pins = builder.tables().discrete_pins;
        let (Some(first), Some(last)) = (pins.first(), pins.last()) else { return };
        t.line(&format!("// discrete pins 0 `{}` to {} `{}` @ the table file, {}", first.name, pins.len() - 1, last.name, TableSection::new(owner, TableSection::PINS)));
        t.line(&format!(
            "{}().pins({owner}).unwrap_or_else(|fault| panic!(\"the discrete pins of the table file are refused: {{}}\", fault.message)).declare(&mut s);",
            Text::generated(LibraryPrinter::TABLES)
        ));
    }

    /// A linkage as the constructor that makes it.
    fn linkage(&mut self, linkage: Linkage) -> String {
        self.uses.insert("piperine_abi::shape::specification::Linkage");
        let made = match linkage.kind() {
            LinkageKind::Private => "Linkage::private()".to_string(),
            LinkageKind::Port => format!("Linkage::port({})", linkage.port_position()),
            LinkageKind::Parameter => "Linkage::parameter()".to_string(),
            LinkageKind::Temperature => "Linkage::temperature()".to_string(),
            LinkageKind::TemperatureGiven => "Linkage::temperature_given()".to_string(),
            LinkageKind::Resolution => "Linkage::resolution()".to_string(),
            LinkageKind::AnalysisDc => "Linkage::analysis_dc()".to_string(),
            LinkageKind::AnalysisTransient => "Linkage::analysis_transient()".to_string(),
            LinkageKind::AnalysisAc => "Linkage::analysis_ac()".to_string(),
            LinkageKind::AnalysisNoise => "Linkage::analysis_noise()".to_string(),
            LinkageKind::Start => "Linkage::start()".to_string(),
            LinkageKind::Settle => "Linkage::settle()".to_string(),
            LinkageKind::SessionParameter => "Linkage::session_parameter()".to_string(),
            LinkageKind::AnalysisDcSweep => "Linkage::analysis_dc_sweep()".to_string(),
        };
        if linkage.is_optional() { format!("{made}.optional()") } else { made }
    }

    /// One call per term, limit and small-signal source.
    fn analog(&mut self, t: &mut Text, builder: &ShapeBuilder) {
        for (i, term) in builder.terms().iter().enumerate() {
            t.line(&format!("// term {i} `{}` @ {}", term.name, term.origin));
            self.uses.insert("piperine_abi::shape::specification::TermSpecification");
            let operator = self.operator(term.operator);
            let (positive, negative) = (self.term_end(term.positive), self.term_end(term.negative));
            let mut call = format!("TermSpecification::new({:?}, {operator}, {positive}, {negative}).origin({:?})", term.name, term.origin);
            if term.state_tolerance != ToleranceSource::SessionDefault {
                call.push_str(&format!(".state_tolerance({})", self.tolerance(term.state_tolerance)));
            }
            if term.maximum_delay != ToleranceSource::SessionDefault {
                call.push_str(&format!(".maximum_delay({})", self.tolerance(term.maximum_delay)));
            }
            if term.compaction_relative_tolerance != ToleranceSource::SessionDefault {
                call.push_str(&format!(".compaction_relative_tolerance({})", self.tolerance(term.compaction_relative_tolerance)));
            }
            if term.compaction_absolute_tolerance != ToleranceSource::SessionDefault {
                call.push_str(&format!(".compaction_absolute_tolerance({})", self.tolerance(term.compaction_absolute_tolerance)));
            }
            if term.interpolation != DelayInterpolation::Linear {
                self.uses.insert("piperine_abi::shape::specification::DelayInterpolation");
                call.push_str(&format!(".interpolation(DelayInterpolation::{:?})", term.interpolation));
            }
            t.line(&format!("s.term({call});"));
        }
        for (i, limit) in builder.limits().iter().enumerate() {
            t.line(&format!("// limit {i} `{}` @ {}", limit.name, limit.origin));
            self.uses.insert("piperine_abi::shape::specification::LimitSpecification");
            t.line(&format!("s.limit(LimitSpecification::new({:?}).origin({:?}));", limit.name, limit.origin));
        }
        for (i, source) in builder.small_signal_sources().iter().enumerate() {
            t.line(&format!("// small-signal source {i} `{}` @ {}", source.name, source.origin));
            self.uses.insert("piperine_abi::shape::specification::SmallSignalSourceSpecification");
            self.uses.insert("piperine_abi::shape::specification::SmallSignalSourceKind");
            t.line(&format!(
                "s.small_signal_source(SmallSignalSourceSpecification::new({:?}, SmallSignalSourceKind::{:?}).origin({:?}));",
                source.name, source.kind, source.origin
            ));
        }
    }

    /// One call per crossing, operating-point variable and trace; the step-bound watches are the lowering's.
    fn watches(&mut self, t: &mut Text, builder: &ShapeBuilder) {
        for (i, crossing) in builder.crossings().iter().enumerate() {
            t.line(&format!("// crossing {i} `{}` @ {}", crossing.name, crossing.origin));
            self.uses.insert("piperine_abi::shape::specification::CrossingSpecification");
            let event = self.index("EventPinIndex", crossing.event_pin.position());
            let mut call = format!("CrossingSpecification::new({:?}, {event}).origin({:?})", crossing.name, crossing.origin);
            if crossing.time_tolerance != ToleranceSource::SessionDefault {
                call.push_str(&format!(".time_tolerance({})", self.tolerance(crossing.time_tolerance)));
            }
            if crossing.value_tolerance != ToleranceSource::SessionDefault {
                call.push_str(&format!(".value_tolerance({})", self.tolerance(crossing.value_tolerance)));
            }
            t.line(&format!("s.crossing({call});"));
        }
        for (i, variable) in builder.operating_point_variables().iter().enumerate() {
            t.line(&format!("// operating-point variable {i} `{}` @ {}", variable.name, variable.origin));
            self.uses.insert("piperine_abi::shape::specification::OperatingPointVariableSpecification");
            let layout = self.layout(variable.layout);
            t.line(&format!(
                "s.operating_point_variable(OperatingPointVariableSpecification::new({:?}, {layout}).origin({:?}));",
                variable.name, variable.origin
            ));
        }
        for (i, trace) in builder.traces().iter().enumerate() {
            t.line(&format!("// trace {i} `{}` @ {}", trace.name, trace.origin));
            self.uses.insert("piperine_abi::shape::specification::TraceSpecification");
            let layout = self.layout(trace.layout);
            t.line(&format!("s.trace(TraceSpecification::new({:?}, {layout}).origin({:?}));", trace.name, trace.origin));
        }
    }

    /// A function: its reads and writes, one per line with its byte length and what it addresses, then its
    /// partials, each as the derivative it is.
    fn function(&mut self, t: &mut Text, names: &RowNames, function: &FunctionSpecification<'_>) {
        self.uses.insert("piperine_abi::shape::specification::FunctionSpecification");
        t.line("s.function({");
        t.indented(|t| {
            t.line(&format!("let mut function = FunctionSpecification::new({:?}).origin({:?});", function.name, function.origin));
            if function.owns_limit_correction {
                t.line("function.owns_limit_correction();");
            }
            self.reads(t, names, "function", &function.reads);
            for typed in &function.writes {
                let write = self.write(typed.write);
                let what = names.aspect(typed.write.aspect(), typed.write.index());
                t.line(&format!("function.write_bytes({write}, {}); // {what}", typed.byte_length));
            }
            if !function.partials.is_empty() {
                self.uses.insert("piperine_abi::shape::index::ReadPosition");
                self.uses.insert("piperine_abi::shape::index::WritePosition");
            }
            if function.partials.len() > self.bound {
                Self::partial_table(t, function);
            } else {
                for partial in &function.partials {
                    let of = function.writes.get(partial.write.position() as usize).map_or_else(String::new, |w| names.aspect(w.write.aspect(), w.write.index()));
                    let by = function.reads.get(partial.read.position() as usize).map_or_else(String::new, |r| names.aspect(r.read.aspect(), r.read.index()));
                    t.line(&format!(
                        "function.partial_at(WritePosition::at({}), {}, ReadPosition::at({}), {}); // d {of} / d {by}",
                        partial.write.position(),
                        partial.write_offset,
                        partial.read.position(),
                        partial.read_offset
                    ));
                }
            }
            t.line("function");
        });
        t.line("});");
    }

    /// The partials of `function` from a table and a loop, in their order.
    fn partial_table(t: &mut Text, function: &FunctionSpecification<'_>) {
        let rows = function.partials.iter().map(|partial| [partial.write.position(), partial.write_offset, partial.read.position(), partial.read_offset]).collect();
        t.line("// partials, a row each: the write and its byte, the read and its byte");
        StaticRows::new(rows).run(t, ["write_", "write_offset_", "read_", "read_offset_"], |t| {
            t.line("function.partial_at(WritePosition::at(write_), write_offset_, ReadPosition::at(read_), read_offset_);");
        });
    }

    /// A reaction: what triggers it, its reads, and its commit sites.
    fn reaction(&mut self, t: &mut Text, names: &RowNames, reaction: &ReactionSpecification<'_>) {
        self.uses.insert("piperine_abi::shape::specification::ReactionSpecification");
        t.line("s.reaction({");
        t.indented(|t| {
            t.line(&format!("let mut reaction = ReactionSpecification::new({:?}).origin({:?});", reaction.name, reaction.origin));
            if reaction.irreversible {
                t.line("reaction.irreversible = true;");
            }
            for event in &reaction.triggering_events {
                let pin = self.index("EventPinIndex", event.position());
                t.line(&format!("reaction.triggered_by({pin}); // {}", RowNames::row(&names.event, event.position())));
            }
            self.reads(t, names, "reaction", &reaction.reads);
            for site in &reaction.commit_sites {
                let call = self.commit_site(site);
                t.line(&format!("reaction.commit_site({call}); // {}", names.aspect(site.target.aspect(), site.target.index())));
            }
            t.line("reaction");
        });
        t.line("});");
    }

    /// The reads of a function or reaction, one per line with its byte length and what it addresses.
    fn reads(&mut self, t: &mut Text, names: &RowNames, entry: &str, reads: &[TypedRead]) {
        for typed in reads {
            let read = self.read(typed.read);
            let what = names.aspect(typed.read.aspect(), typed.read.index());
            t.line(&format!("{entry}.read_bytes({read}, {}); // {what}", typed.byte_length));
        }
    }

    /// A commit site as the constructor that makes it.
    fn commit_site(&mut self, site: &CommitSiteSpecification) -> String {
        self.uses.insert("piperine_abi::shape::specification::CommitSiteSpecification");
        let mut call = match site.target.aspect() {
            Aspect::EventPinFired => format!("CommitSiteSpecification::event_pin({})", self.index("EventPinIndex", site.target.index())),
            _ => format!(
                "CommitSiteSpecification::discrete_pin({}, {}, {})",
                self.index("DiscretePinIndex", site.target.index()),
                site.offset,
                site.length
            ),
        };
        if site.replaces_pending {
            call.push_str(".replaces_pending()");
        }
        if site.minimum_delay != 0.0 {
            call.push_str(&format!(".minimum_delay({})", Text::real(site.minimum_delay)));
        }
        call
    }

    /// The index type each aspect's table is numbered by, and the constructor of a read of it.
    fn read_constructor(aspect: Aspect) -> (&'static str, &'static str) {
        match aspect {
            Aspect::ContinuousPinValue => ("continuous_pin_value", "ContinuousPinIndex"),
            Aspect::DiscretePinValue => ("discrete_pin_value", "DiscretePinIndex"),
            Aspect::DiscretePinPrevious => ("discrete_pin_previous", "DiscretePinIndex"),
            Aspect::DiscretePinChanged => ("discrete_pin_changed", "DiscretePinIndex"),
            Aspect::EventPinFired => ("event_pin_fired", "EventPinIndex"),
            Aspect::LimitValue => ("limit_value", "LimitIndex"),
            Aspect::LimitPrevious => ("limit_previous", "LimitIndex"),
            Aspect::LimitAge => ("limit_age", "LimitIndex"),
            Aspect::SmallSignalSourceValue => ("small_signal_source_value", "SmallSignalSourceIndex"),
            Aspect::Time => ("time", ""),
            Aspect::Frequency => ("frequency", ""),
            Aspect::Equilibrium => ("equilibrium", ""),
            Aspect::MinimumConductance => ("minimum_conductance", ""),
            Aspect::SourceScale => ("source_scale", ""),
            Aspect::Tick => ("tick", ""),
            Aspect::TermKernelLag => ("term_kernel_lag", "TermIndex"),
            Aspect::TermOutput => ("term_output", "TermIndex"),
            _ => ("horizon", ""),
        }
    }

    /// A read as the constructor that names it, an element of an array or the whole of it after.
    fn read(&mut self, read: Read) -> String {
        self.uses.insert("piperine_abi::shape::specification::Read");
        let (constructor, table) = Self::read_constructor(read.aspect());
        let argument = if table.is_empty() { String::new() } else { self.index(table, read.index()) };
        let made = format!("Read::{constructor}({argument})");
        match read.element_number() {
            0 => made,
            Read::WHOLE_ARRAY => format!("{made}.whole_array()"),
            element => format!("{made}.element({element})"),
        }
    }

    /// A write as the constructor that names it.
    fn write(&mut self, write: Write) -> String {
        self.uses.insert("piperine_abi::shape::specification::Write");
        let (constructor, table) = match write.aspect() {
            Aspect::EventPinFired => ("event_pin_fired", "EventPinIndex"),
            Aspect::TermValue => ("term_value", "TermIndex"),
            Aspect::TermDelay => ("term_delay", "TermIndex"),
            Aspect::LimitValue => ("limit_value", "LimitIndex"),
            Aspect::LimitProposed => ("limit_proposed", "LimitIndex"),
            Aspect::SmallSignalSourceStrength => ("small_signal_source_strength", "SmallSignalSourceIndex"),
            Aspect::CrossingValue => ("crossing_value", "CrossingIndex"),
            Aspect::OperatingPointVariableValue => ("operating_point_variable_value", "OperatingPointVariableIndex"),
            Aspect::TraceRecord => ("trace_record", "TraceIndex"),
            Aspect::StepBound => ("step_bound", ""),
            Aspect::TermKernelValue => ("term_kernel_value", "TermIndex"),
            Aspect::TermSteadyGain => ("term_steady_gain", "TermIndex"),
            Aspect::TermResponse => ("term_response", "TermIndex"),
            _ => ("discrete_pin_value", "DiscretePinIndex"),
        };
        let argument = if table.is_empty() { String::new() } else { self.index(table, write.index()) };
        format!("Write::{constructor}({argument})")
    }

    /// `Index::at(position)` of one of the typed indices.
    fn index(&mut self, table: &'static str, position: u32) -> String {
        self.uses.insert(match table {
            "ContinuousPinIndex" => "piperine_abi::shape::index::ContinuousPinIndex",
            "DiscretePinIndex" => "piperine_abi::shape::index::DiscretePinIndex",
            "EventPinIndex" => "piperine_abi::shape::index::EventPinIndex",
            "TermIndex" => "piperine_abi::shape::index::TermIndex",
            "LimitIndex" => "piperine_abi::shape::index::LimitIndex",
            "SmallSignalSourceIndex" => "piperine_abi::shape::index::SmallSignalSourceIndex",
            "CrossingIndex" => "piperine_abi::shape::index::CrossingIndex",
            "OperatingPointVariableIndex" => "piperine_abi::shape::index::OperatingPointVariableIndex",
            _ => "piperine_abi::shape::index::TraceIndex",
        });
        format!("{table}::at({position})")
    }

    /// A term operator by its name.
    fn operator(&mut self, operator: TermOperator) -> String {
        self.uses.insert("piperine_abi::shape::specification::TermOperator");
        format!("TermOperator::{operator:?}")
    }

    /// A term end: a continuous pin, or the reference node.
    fn term_end(&mut self, end: TermEnd) -> String {
        self.uses.insert("piperine_abi::shape::specification::TermEnd");
        match end {
            TermEnd::Pin(pin) => format!("TermEnd::Pin({})", self.index("ContinuousPinIndex", pin.position())),
            TermEnd::Ground => "TermEnd::Ground".to_string(),
        }
    }

    /// A tolerance or bound: a discrete pin, or the session's own.
    fn tolerance(&mut self, source: ToleranceSource) -> String {
        self.uses.insert("piperine_abi::shape::specification::ToleranceSource");
        match source {
            ToleranceSource::Pin(pin) => format!("ToleranceSource::Pin({})", self.index("DiscretePinIndex", pin.position())),
            ToleranceSource::SessionDefault => "ToleranceSource::SessionDefault".to_string(),
        }
    }

    /// The name of a shipped layout `l` equals, field names included; `None` for any other.
    fn shipped(l: &ShapeLayout<'_>) -> Option<&'static str> {
        let same = |s: &ShapeLayout<'_>| {
            ShapeLayout::equals(l, s) && l.fields.iter().zip(s.fields.iter()).all(|(a, b)| a.name.as_str() == b.name.as_str())
        };
        [("F64", &F64), ("BIT", &BIT), ("BYTE", &BYTE), ("NONE", &NONE)]
            .into_iter()
            .find_map(|(name, s)| same(s).then_some(name))
    }

    /// `&F64` for a shipped layout; a `Layout` literal for any other.
    fn layout(&mut self, l: &ShapeLayout<'_>) -> String {
        if let Some(name) = Self::shipped(l) {
            self.uses.insert(match name {
                "F64" => "piperine_abi::layout::F64",
                "BIT" => "piperine_abi::layout::BIT",
                "BYTE" => "piperine_abi::layout::BYTE",
                _ => "piperine_abi::layout::NONE",
            });
            return format!("&{name}");
        }
        for path in ["piperine_abi::raw::ShapeLayout", "piperine_abi::raw::List", "piperine_abi::raw::ShapeField", "piperine_abi::raw::Str"] {
            self.uses.insert(path);
        }
        let fields: Vec<String> = l.fields.iter().map(|f| self.field(f)).collect();
        format!("&ShapeLayout {{ size: {}, align: {}, fields: List::from_slice(&[{}]) }}", l.size, l.align, fields.join(", "))
    }

    /// A layout field as a Rust literal, recording the leaf constant it names.
    fn field(&mut self, f: &ShapeField<'_>) -> String {
        let leaf = match LEAVES.iter().find(|(_, v)| *v == f.leaf) {
            Some((name, _)) => {
                self.uses.insert("piperine_abi::raw::leaf");
                format!("leaf::{name}")
            }
            None => f.leaf.to_string(),
        };
        format!("ShapeField {{ name: Str::from_static({:?}), leaf: {leaf}, offset: {}, count: {} }}", f.name.as_str(), f.offset, f.count)
    }
}

#[cfg(test)]
mod tests {
    use piperine_abi::layout::BIT;
    use piperine_abi::raw::{List, ShapeField, ShapeLayout, Str, leaf};
    use piperine_abi::shape::builder::{AuthoredPin, ShapeBuilder};
    use piperine_abi::shape::specification::{
        CommitSiteSpecification, ContinuousPinSpecification, CrossingSpecification, DiscretePinSpecification, EventPinSpecification, Linkage, Read,
        ReactionSpecification,
    };
    use piperine_ir::IrBuilder;
    use piperine_plan::BodyPlan;

    use super::ShapePrinter;
    use piperine_ir_fixtures::devices::Devices;

    /// The calls a printed builder holds, one per row.
    struct ShapeCalls;

    impl ShapeCalls {
        /// Each row's call and the name and origin its comment carries.
        fn entries(builder: &ShapeBuilder) -> Vec<(&'static str, String, String)> {
            let mut out: Vec<(&'static str, String, String)> = builder
                .pins()
                .iter()
                .filter_map(|pin| match pin {
                    AuthoredPin::Continuous(_, p) => Some(("s.continuous_pin(", p.name.to_string(), p.origin.to_string())),
                    AuthoredPin::Discrete(..) => None,
                    AuthoredPin::Event(_, p) => Some(("s.event_pin(", p.name.to_string(), p.origin.to_string())),
                })
                .collect();
            // the discrete pins are one statement, from the table file, under a comment naming the first and the last
            let discrete = builder.tables().discrete_pins;
            if let (Some(first), Some(last)) = (discrete.first(), discrete.last()) {
                out.push(("library_tables_().pins(", last.name.to_string(), "the table file, section (owner 0, kind 1)".to_string()));
                assert!(ShapePrinter::new().prototype(builder, 0).contains(&format!("// discrete pins 0 `{}` to {} `{}`", first.name, discrete.len() - 1, last.name)));
            }
            out.extend(builder.terms().iter().map(|x| ("s.term(", x.name.to_string(), x.origin.to_string())));
            out.extend(builder.limits().iter().map(|x| ("s.limit(", x.name.to_string(), x.origin.to_string())));
            out.extend(builder.small_signal_sources().iter().map(|x| ("s.small_signal_source(", x.name.to_string(), x.origin.to_string())));
            out.extend(builder.crossings().iter().map(|x| ("s.crossing(", x.name.to_string(), x.origin.to_string())));
            out.extend(builder.traces().iter().map(|x| ("s.trace(", x.name.to_string(), x.origin.to_string())));
            out.extend(builder.functions().iter().map(|x| ("s.function(", x.name.to_string(), x.origin.to_string())));
            out.extend(builder.reactions().iter().map(|x| ("s.reaction(", x.name.to_string(), x.origin.to_string())));
            out
        }

        /// The text holds one call per row, in the builder's order, each on the line after a comment with the row's
        /// name and origin.
        fn one_call_per_entry(what: &str, builder: &ShapeBuilder) -> String {
            let text = ShapePrinter::new().prototype(builder, 0);
            let lines: Vec<&str> = text.lines().collect();
            let calls: Vec<usize> = (0..lines.len()).filter(|i| lines[*i].starts_with("s.") || lines[*i].starts_with("library_tables_()")).collect();
            let expected = ShapeCalls::entries(builder);
            assert!(lines.last().is_some_and(|l| l.starts_with("s.freeze()")), "{what}");
            assert_eq!(calls.len(), expected.len() + 1, "{what}: calls\n{text}");
            for (at, (call, name, origin)) in calls.iter().zip(&expected) {
                assert!(lines[*at].starts_with(call), "{what}: line {at} is not `{call}…`: {}", lines[*at]);
                let comment = lines[at - 1];
                assert!(
                    comment.starts_with("// ") && comment.contains(&format!("`{name}`")) && comment.ends_with(&format!("@ {origin}")),
                    "{what}: the comment over `{name}` is `{comment}`"
                );
            }
            let comments = lines.iter().filter(|l| l.starts_with("// ")).count();
            assert_eq!(comments, expected.len(), "{what}: one comment per row");
            text
        }
    }

    #[test]
    fn every_shape_entry_is_one_call_under_its_comment() {
        let mut b = IrBuilder::new();
        let diode = Devices::diode(&mut b);
        let vsource = Devices::voltage_source(&mut b);
        let top = Devices::alone(&mut b, diode, "D", 1, vec![1e-14, 1.0, 0.0]);
        let ir = b.finish(top);
        for body in [diode, vsource] {
            let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
            let shape = plan.shape();
            // the diode: 3 params, 2 nodes, the temperature `vt()` reads and whether the run set it, 3 check pins; flow and
            // charge terms; one limit; the limit, terms and 3 check functions; and the pin and the function of the values
            // the params alone give, `prepared:values`, which this body has. The source: 2
            // params, 2 nodes, a branch flow pin; two FLOW terms; one stimulus; stim and terms
            let pins = shape.continuous_pins.len() + shape.discrete_pins.len() + shape.event_pins.len();
            let inputs = shape.limits.len() + shape.small_signal_sources.len();
            let counts = (pins, shape.terms.len(), inputs, shape.functions.len());
            let expected = if body == diode { (11, 2, 1, 6) } else { (5, 2, 1, 2) };
            assert_eq!(counts, expected, "{}", ir.body(body).name());
            ShapeCalls::one_call_per_entry(ir.body(body).name(), plan.builder());
        }

        // a shape with what M1 shapes lack: an event pin, a custom layout, a crossing, a reaction
        let u9_fields = [ShapeField { name: Str::from_static("v"), leaf: leaf::U16, offset: 0, count: 1 }];
        let u9 = ShapeLayout { size: 2, align: 2, fields: List::from_slice(&u9_fields) };
        let mut s = ShapeBuilder::new();
        let clk = s.discrete_pin(DiscretePinSpecification::new("clk", &BIT, Linkage::port(0)).origin("dff.msl:1:20"));
        s.discrete_pin(DiscretePinSpecification::new("count", &u9, Linkage::private()).origin("dff.msl:2:5"));
        let x = s.continuous_pin(ContinuousPinSpecification::new("x", Linkage::port(1)).origin("dff.msl:1:40"));
        let ev = s.event_pin(EventPinSpecification::new("event:0", Linkage::private()).origin("dff.msl:3:5"));
        s.crossing(CrossingSpecification::new("cross:0", ev).origin("dff.msl:3:9"));
        let mut reaction = ReactionSpecification::new("on clk").origin("dff.msl:4:5");
        reaction.triggered_by(ev);
        reaction.read::<f64>(Read::continuous_pin_value(x));
        reaction.commit_site(CommitSiteSpecification::discrete_pin(clk, 0, 1).minimum_delay(1e-9));
        s.reaction(reaction);
        let text = ShapeCalls::one_call_per_entry("the D flip-flop", &s);
        assert!(text.contains("s.event_pin(EventPinSpecification::new(\"event:0\", Linkage::private())"), "{text}");
        assert!(text.contains("CommitSiteSpecification::discrete_pin(DiscretePinIndex::at(0), 0, 1).minimum_delay(1e-9)"), "{text}");
        // the custom layout of the discrete pin `count` is a row of the table file, not a literal of the text
        assert!(!text.contains("leaf::U16"), "{text}");
        let mut writer = crate::print::TableWriter::new();
        writer.shape_pins(0, &s);
        let bytes = writer.finish();
        let tables = crate::runtime::tables::LibraryTables::open(&bytes).unwrap_or_else(|fault| panic!("{}", fault.message));
        let mut layouts = Vec::new();
        tables.pins(0).unwrap_or_else(|fault| panic!("{}", fault.message)).visit(&mut |pin| {
            layouts.push((pin.name.to_string(), pin.layout.fields.iter().map(|f| (f.leaf, f.offset, f.count)).collect::<Vec<_>>()));
        });
        assert_eq!(layouts[1], ("count".to_string(), vec![(leaf::U16, 0, 1)]));
        assert!(text.contains("reaction.read_bytes(Read::continuous_pin_value(ContinuousPinIndex::at(0)), 8); // x"), "{text}");
    }
}
