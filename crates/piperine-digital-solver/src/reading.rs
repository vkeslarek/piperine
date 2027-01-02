//! What the digital half reads of a device's shape, once at bind: `ShapeView` gives the pins, the functions and
//! the reactions in the vocabulary of the specification, and each pin is named by its place in its table, as the
//! owner's bindings are. The engine never reads the raw shape again: the plan, the function and reaction runs, the
//! landing and the shadow take what they need from an `InstanceReading`.

use piperine_abi::function_kind::FunctionKind;
use piperine_abi::raw::{RawShape, WHOLE_ARRAY};
use piperine_abi::shape::index::{ContinuousPinIndex, DiscretePinIndex, EventPinIndex};
use piperine_abi::shape::specification::{Aspect, DiscretePinFlag, FunctionSpecification, LeastDelay, Linkage, LinkageKind, TypedRead, TypedWrite};
use piperine_abi::shape::view::ShapeView;

use crate::pin_tables::{PinPlace, PinTables};
use crate::plan::OutputPins;

/// Which pin table a pin is a row of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PinKind {
    /// A continuous pin.
    Continuous,
    /// A discrete pin.
    Discrete,
    /// An event pin.
    Event,
}

/// One pin as the digital half needs it.
#[derive(Clone, Debug)]
pub(crate) struct PinReading {
    /// The pin's name.
    pub name: String,
    /// The pin table it is in.
    pub kind: PinKind,
    /// The net it is on.
    pub linkage: Linkage,
    /// The number of elements of an array pin; 0 for one carrier.
    pub count: u64,
    /// The size of the value, in bytes.
    pub size: u32,
    /// The alignment of the value, in bytes.
    pub align: u32,
    /// The leaves of the value as `(leaf, offset, count)`; the layout is equal to another when size, alignment and these are.
    pub fields: Vec<(u32, u32, u32)>,
    /// Whether the net refuses a host write while the pin itself holds false.
    pub where_condition: bool,
}

impl PinReading {
    /// Whether the net the pin is on is a parameter or a global: what the cone and the host writes call a `PARAM` or a `GLOBAL`.
    pub fn is_parameter_or_global(&self) -> bool {
        !matches!(self.linkage.kind(), LinkageKind::Private | LinkageKind::Port)
    }

    /// Whether the pin is a global: a net the session supplies rather than the netlist or the host.
    pub fn is_global(&self) -> bool {
        !matches!(self.linkage.kind(), LinkageKind::Private | LinkageKind::Port | LinkageKind::Parameter)
    }

    /// Whether the pin is a port.
    pub fn is_port(&self) -> bool {
        self.linkage.kind() == LinkageKind::Port
    }

    /// Whether the pins have equal layouts (P4): equal size, alignment and, per leaf, equal type, offset and count.
    pub fn same_layout(&self, other: &PinReading) -> bool {
        (self.size, self.align, &self.fields) == (other.size, other.align, &other.fields)
    }
}

/// Which of a pin's bytes a read or a write names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PinAspect {
    /// The pin's value.
    Value,
    /// A discrete pin's value before its latest change.
    Previous,
    /// Whether a discrete pin changed, or an event pin fired, in this microstep: one byte.
    Changed,
}

/// What a read or a write of a call frame names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CellSource {
    /// An aspect of a pin.
    Pin {
        /// The pin's place.
        pin: PinPlace,
        /// Which of its bytes.
        aspect: PinAspect,
    },
    /// A coordinate of the call (`TIME`, `EQUILIBRIUM`, `TICK`, `HORIZON`, the continuation values), by its aspect.
    Ambient(Aspect),
    /// Nothing the digital side supplies: its bytes are zero.
    Nothing,
}

/// One read or write of a call frame, with the element of an array it names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CellReading {
    /// What it names.
    pub source: CellSource,
    /// The element of an array pin; 0 for a single value, `WHOLE_ARRAY` for all of it.
    pub element: u64,
}

impl CellReading {
    /// The pin of the cell, when it names one.
    pub fn pin(&self) -> Option<PinPlace> {
        match self.source {
            CellSource::Pin { pin, .. } => Some(pin),
            _ => None,
        }
    }

    /// Whether the cell is the whole of an array pin.
    pub fn is_whole(&self) -> bool {
        self.element == WHOLE_ARRAY
    }
}

/// One commit site of a reaction, as the engine checks the commits that go through it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StatementReading {
    /// The pin it commits to.
    pub pin: PinPlace,
    /// The first byte a commit may write.
    pub offset: u32,
    /// The number of bytes a commit may write.
    pub length: u32,
    /// Whether each commit removes every pending commit of the site.
    pub replaces_pending: bool,
    /// The discrete pin holding the promised least delay of every commit, when the site promises one.
    pub minimum_delay: Option<PinPlace>,
}

/// A reaction of the shape.
#[derive(Clone, Debug)]
pub(crate) struct ReactionReading {
    /// The reaction's name.
    pub name: String,
    /// The event pins that trigger it.
    pub on: Vec<PinPlace>,
    /// What it reads, in frame order.
    pub reads: Vec<CellReading>,
    /// The byte length of each read.
    pub read_lengths: Vec<usize>,
    /// Its commit sites, in order.
    pub statements: Vec<StatementReading>,
    /// Whether it cannot be undone.
    pub irreversible: bool,
    /// Whether it reads `HORIZON`: only such a reaction is called again when another's commit cuts its horizon.
    pub reads_horizon: bool,
}

impl ReactionReading {
    /// Whether `reads` holds the `HORIZON` coordinate of the call.
    pub fn reads_the_horizon(reads: &[CellReading]) -> bool {
        reads.iter().any(|cell| cell.source == CellSource::Ambient(Aspect::Horizon))
    }

    /// Whether it reads a continuous pin.
    pub fn reads_a_continuous_pin(&self) -> bool {
        self.reads.iter().filter_map(CellReading::pin).any(|pin| matches!(pin, PinPlace::Continuous(_)))
    }
}

/// A function of the shape.
#[derive(Clone, Debug)]
pub(crate) struct FunctionReading {
    /// The function's name.
    pub name: String,
    /// Whether it writes only pins: a discrete function.
    pub discrete: bool,
    /// What it reads, in frame order.
    pub reads: Vec<CellReading>,
    /// The byte length of each read.
    pub read_lengths: Vec<usize>,
    /// What it writes, in frame order.
    pub writes: Vec<CellReading>,
    /// The byte length of each write.
    pub write_lengths: Vec<usize>,
    /// The number of partials it declares.
    pub partials: usize,
}

/// A device's shape as the digital half reads it.
#[derive(Clone, Debug)]
pub(crate) struct InstanceReading {
    /// The pins, by table.
    pub pins: PinTables<PinReading>,
    /// The functions, in shape order.
    pub functions: Vec<FunctionReading>,
    /// The reactions, in shape order.
    pub reactions: Vec<ReactionReading>,
}

impl InstanceReading {
    /// Reads `shape`; the refusal names the entry the vocabulary has no word for.
    pub fn of(shape: &RawShape<'_>) -> Result<Self, String> {
        let view = ShapeView::of(shape).map_err(|refused| refused.to_string())?;
        let outputs = OutputPins::of(&view);
        let mut pins = Self::pins(&view);
        let pinned = pins.continuous.len();
        pins.continuous.extend(outputs.terms().iter().filter_map(|term| view.terms().nth(*term)).map(|(_, term)| PinReading {
            name: term.name.into(),
            kind: PinKind::Continuous,
            linkage: Linkage::private(),
            count: 0,
            size: 8,
            align: 8,
            fields: Vec::new(),
            where_condition: false,
        }));
        let mut functions = Vec::new();
        for (_, specification) in view.functions() {
            functions.push(Self::function(specification));
        }
        let mut reactions = Vec::new();
        for (_, reaction) in view.reactions() {
            let on = reaction.triggering_events.iter().map(|event| PinPlace::Event(*event)).collect();
            let reads = Self::cells(&reaction.reads, Some((&outputs, pinned)));
            let reads_horizon = ReactionReading::reads_the_horizon(&reads);
            let statements = reaction.commit_sites.iter().map(Self::statement).collect::<Result<Vec<_>, _>>()?;
            reactions.push(ReactionReading {
                name: reaction.name.into(),
                on,
                reads,
                read_lengths: reaction.reads.iter().map(|read| read.byte_length as usize).collect(),
                statements,
                irreversible: reaction.irreversible,
                reads_horizon,
            });
        }
        let reading = Self { pins, functions, reactions };
        reading.check_places()?;
        Ok(reading)
    }

    /// Every pin a read, a write, a trigger or a commit site names is a row of its table; the refusal names the
    /// first that is not.
    fn check_places(&self) -> Result<(), String> {
        let cells = self.functions.iter().flat_map(|function| function.reads.iter().chain(&function.writes)).chain(self.reactions.iter().flat_map(|reaction| &reaction.reads));
        let triggers = self.reactions.iter().flat_map(|reaction| reaction.on.iter().copied());
        let sites = self.reactions.iter().flat_map(|reaction| reaction.statements.iter().flat_map(|statement| [Some(statement.pin), statement.minimum_delay].into_iter().flatten()));
        match cells.filter_map(CellReading::pin).chain(triggers).chain(sites).find(|place| self.pins.get(*place).is_none()) {
            Some(place) => Err(format!("{place:?} is outside its table")),
            None => Ok(()),
        }
    }

    /// The pins, by table.
    fn pins(view: &ShapeView<'_>) -> PinTables<PinReading> {
        let continuous = view
            .continuous_pins()
            .map(|(_, pin)| PinReading { name: pin.name.into(), kind: PinKind::Continuous, linkage: pin.linkage, count: 0, size: 8, align: 8, fields: Vec::new(), where_condition: false })
            .collect();
        let discrete = view
            .discrete_pins()
            .map(|(_, pin)| PinReading {
                name: pin.name.into(),
                kind: PinKind::Discrete,
                linkage: pin.linkage,
                count: pin.element_count.unwrap_or(0),
                size: pin.layout.size,
                align: pin.layout.align,
                fields: pin.layout.fields.iter().map(|field| (field.leaf, field.offset, field.count)).collect(),
                where_condition: pin.flags & DiscretePinFlag::WhereCondition.bit() != 0,
            })
            .collect();
        let event = view
            .event_pins()
            .map(|(_, pin)| PinReading { name: pin.name.into(), kind: PinKind::Event, linkage: pin.linkage, count: 0, size: 0, align: 1, fields: Vec::new(), where_condition: false })
            .collect();
        PinTables { continuous, discrete, event }
    }

    /// One function: its reads and writes as cells.
    fn function(specification: &FunctionSpecification<'_>) -> FunctionReading {
        let writes = specification.writes.iter().map(Self::written).collect();
        let discrete = FunctionKind::of(specification) == FunctionKind::Digital;
        FunctionReading {
            name: specification.name.into(),
            discrete,
            reads: Self::cells(&specification.reads, None),
            read_lengths: specification.reads.iter().map(|read| read.byte_length as usize).collect(),
            writes,
            write_lengths: specification.writes.iter().map(|write| write.byte_length as usize).collect(),
            partials: specification.partials.len(),
        }
    }

    /// The cell a write names: a pin's value, or the firing of an event pin.
    fn written(typed: &TypedWrite) -> CellReading {
        let (aspect, index) = (typed.write.aspect(), typed.write.index());
        let source = match aspect {
            Aspect::DiscretePinValue => CellSource::Pin { pin: PinPlace::Discrete(DiscretePinIndex::at(index)), aspect: PinAspect::Value },
            Aspect::EventPinFired => CellSource::Pin { pin: PinPlace::Event(EventPinIndex::at(index)), aspect: PinAspect::Changed },
            _ => CellSource::Nothing,
        };
        CellReading { source, element: 0 }
    }

    /// The cells a list of reads names.
    fn cells(reads: &[TypedRead], outputs: Option<(&OutputPins, usize)>) -> Vec<CellReading> {
        let mut cells = Vec::with_capacity(reads.len());
        for typed in reads {
            let (aspect, index) = (typed.read.aspect(), typed.read.index());
            let pin = |pin: PinPlace, aspect: PinAspect| CellSource::Pin { pin, aspect };
            let source = match aspect {
                Aspect::ContinuousPinValue => pin(PinPlace::Continuous(ContinuousPinIndex::at(index)), PinAspect::Value),
                Aspect::DiscretePinValue => pin(PinPlace::Discrete(DiscretePinIndex::at(index)), PinAspect::Value),
                Aspect::DiscretePinPrevious => pin(PinPlace::Discrete(DiscretePinIndex::at(index)), PinAspect::Previous),
                Aspect::DiscretePinChanged => pin(PinPlace::Discrete(DiscretePinIndex::at(index)), PinAspect::Changed),
                Aspect::EventPinFired => pin(PinPlace::Event(EventPinIndex::at(index)), PinAspect::Changed),
                Aspect::Time | Aspect::Frequency | Aspect::Equilibrium | Aspect::MinimumConductance | Aspect::SourceScale | Aspect::Tick | Aspect::Horizon => {
                    CellSource::Ambient(aspect)
                }
                // a reaction samples the output of a term as it samples a continuous pin: at the accepted solution
                Aspect::TermOutput => outputs
                    .and_then(|(outputs, pinned)| Some(pin(PinPlace::Continuous(ContinuousPinIndex::at((pinned + outputs.position(index as usize)?) as u32)), PinAspect::Value)))
                    .unwrap_or(CellSource::Nothing),
                _ => CellSource::Nothing,
            };
            cells.push(CellReading { source, element: typed.read.element_number() });
        }
        cells
    }

    /// One commit site as the engine checks it.
    fn statement(site: &piperine_abi::shape::specification::CommitSiteSpecification) -> Result<StatementReading, String> {
        let index = site.target.index();
        let pin = match site.target.aspect() {
            Aspect::DiscretePinValue => PinPlace::Discrete(DiscretePinIndex::at(index)),
            Aspect::EventPinFired => PinPlace::Event(EventPinIndex::at(index)),
            other => return Err(format!("a commit site on {other:?} is no pin")),
        };
        let minimum_delay = match site.minimum_delay {
            LeastDelay::Pin(pin) => Some(PinPlace::Discrete(pin)),
            LeastDelay::NotPromised => None,
        };
        Ok(StatementReading { pin, offset: site.offset, length: site.length, replaces_pending: site.replaces_pending, minimum_delay })
    }
}
