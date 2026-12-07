//! What the digital half reads of a device's shape, once at bind: `ShapeView` gives the pins, the functions and
//! the reactions in the vocabulary of the specification, and `PresentNumbering` gives each pin the present index
//! the owner's bindings and the call frames use. The engine never reads the raw shape again: the plan, the
//! function and reaction runs, the landing and the shadow take what they need from an `InstanceReading`.

use piperine_abi::raw::{RawShape, WHOLE, part};
use piperine_abi::shape::present_numbering::PinRow;
use piperine_abi::shape::specification::{Aspect, DiscretePinFlag, FunctionSpecification, Linkage, LinkageKind, TypedRead, TypedWrite, Write};
use piperine_abi::shape::view::ShapeView;

/// Which pin table a present pin is a row of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PinKind {
    /// A continuous pin.
    Continuous,
    /// A discrete pin.
    Discrete,
    /// An event pin.
    Event,
}

/// One present pin as the digital half needs it.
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

/// What a read or a write of a call frame names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CellSource {
    /// A part (`part::VALUE`, `PREVIOUS` or `CHANGED`) of the pin at a present index.
    Pin {
        /// The present pin.
        pin: u32,
        /// The `part::*` constant.
        part: u32,
    },
    /// An environment value, by its `ambient::*` constant.
    Ambient(u32),
    /// Nothing the digital side supplies: its bytes are zero.
    Nothing,
}

/// One read or write of a call frame, with the element of an array it names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CellReading {
    /// What it names.
    pub source: CellSource,
    /// The element of an array pin; 0 for a single value, `WHOLE` for all of it.
    pub element: u64,
}

impl CellReading {
    /// The present pin of the cell, when it names one.
    pub fn pin(&self) -> Option<u32> {
        match self.source {
            CellSource::Pin { pin, .. } => Some(pin),
            _ => None,
        }
    }

    /// Whether the cell is the whole of an array pin.
    pub fn is_whole(&self) -> bool {
        self.element == WHOLE
    }
}

/// One commit site of a reaction, as the engine checks the commits that go through it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StatementReading {
    /// The present pin it commits to.
    pub pin: u32,
    /// The first byte a commit may write.
    pub offset: u32,
    /// The number of bytes a commit may write.
    pub length: u32,
    /// Whether each commit removes every pending commit of the site.
    pub replaces_pending: bool,
    /// The promised least delay of every commit, in seconds; 0 promises nothing.
    pub minimum_delay: f64,
}

/// A reaction of the shape.
#[derive(Clone, Debug)]
pub(crate) struct ReactionReading {
    /// The reaction's name.
    pub name: String,
    /// The event pins that trigger it, as present indices.
    pub on: Vec<u32>,
    /// What it reads, in frame order.
    pub reads: Vec<CellReading>,
    /// The byte length of each read.
    pub read_lengths: Vec<usize>,
    /// Its commit sites, in order.
    pub statements: Vec<StatementReading>,
    /// Whether it cannot be undone.
    pub irreversible: bool,
}

impl ReactionReading {
    /// Whether it reads a continuous pin.
    pub fn reads_a_continuous_pin(&self, pins: &[PinReading]) -> bool {
        self.reads.iter().filter_map(CellReading::pin).any(|pin| pins[pin as usize].kind == PinKind::Continuous)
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
    /// The pins, by present index.
    pub pins: Vec<PinReading>,
    /// The functions, in shape order.
    pub functions: Vec<FunctionReading>,
    /// The reactions, in shape order.
    pub reactions: Vec<ReactionReading>,
}

impl InstanceReading {
    /// Reads `shape`; the refusal names the entry the vocabulary has no word for.
    pub fn of(shape: &RawShape<'_>) -> Result<Self, String> {
        let view = ShapeView::of(shape).map_err(|refused| refused.to_string())?;
        let pins = Self::pins(&view)?;
        let mut functions = Vec::new();
        for (_, specification) in view.functions() {
            functions.push(Self::function(&view, specification)?);
        }
        let mut reactions = Vec::new();
        for (_, reaction) in view.reactions() {
            let on = reaction.triggering_events.iter().map(|event| Self::present(&view, PinRow::Event(*event))).collect::<Result<Vec<_>, _>>()?;
            let reads = Self::cells(&view, &reaction.reads)?;
            let statements = reaction.commit_sites.iter().map(|site| Self::statement(&view, site)).collect::<Result<Vec<_>, _>>()?;
            reactions.push(ReactionReading {
                name: reaction.name.into(),
                on,
                reads,
                read_lengths: reaction.reads.iter().map(|read| read.byte_length as usize).collect(),
                statements,
                irreversible: reaction.irreversible,
            });
        }
        Ok(Self { pins, functions, reactions })
    }

    /// The present index of a pin row.
    fn present(view: &ShapeView<'_>, row: PinRow) -> Result<u32, String> {
        view.numbering().present(row).ok_or_else(|| format!("{row:?} is outside its table"))
    }

    /// The pins in present order.
    fn pins(view: &ShapeView<'_>) -> Result<Vec<PinReading>, String> {
        let continuous: Vec<_> = view.continuous_pins().map(|(_, pin)| pin).collect();
        let discrete: Vec<_> = view.discrete_pins().map(|(_, pin)| pin).collect();
        let event: Vec<_> = view.event_pins().map(|(_, pin)| pin).collect();
        let mut pins = Vec::new();
        for present in 0..(continuous.len() + discrete.len() + event.len()) as u32 {
            let row = view.numbering().row(present).ok_or_else(|| format!("pin {present} is outside its shape"))?;
            pins.push(match row {
                PinRow::Continuous(pin) => {
                    let pin = continuous[pin.position() as usize];
                    PinReading { name: pin.name.into(), kind: PinKind::Continuous, linkage: pin.linkage, count: 0, size: 8, align: 8, fields: Vec::new(), where_condition: false }
                }
                PinRow::Discrete(pin) => {
                    let pin = discrete[pin.position() as usize];
                    let fields = pin.layout.fields.iter().map(|field| (field.leaf, field.offset, field.count)).collect();
                    PinReading {
                        name: pin.name.into(),
                        kind: PinKind::Discrete,
                        linkage: pin.linkage,
                        count: pin.element_count.unwrap_or(0),
                        size: pin.layout.size,
                        align: pin.layout.align,
                        fields,
                        where_condition: pin.flags & DiscretePinFlag::WhereCondition.bit() != 0,
                    }
                }
                PinRow::Event(pin) => {
                    let pin = event[pin.position() as usize];
                    PinReading { name: pin.name.into(), kind: PinKind::Event, linkage: pin.linkage, count: 0, size: 0, align: 1, fields: Vec::new(), where_condition: false }
                }
            });
        }
        Ok(pins)
    }

    /// One function: its reads and writes as cells.
    fn function(view: &ShapeView<'_>, specification: &FunctionSpecification<'_>) -> Result<FunctionReading, String> {
        let writes = specification.writes.iter().map(|typed| Self::written(view, typed)).collect::<Result<Vec<_>, _>>()?;
        let discrete = !specification.writes.is_empty() && specification.writes.iter().all(|typed| Self::writes_a_pin(typed.write));
        Ok(FunctionReading {
            name: specification.name.into(),
            discrete,
            reads: Self::cells(view, &specification.reads)?,
            read_lengths: specification.reads.iter().map(|read| read.byte_length as usize).collect(),
            writes,
            write_lengths: specification.writes.iter().map(|write| write.byte_length as usize).collect(),
            partials: specification.partials.len(),
        })
    }

    /// Whether a write is a pin's.
    fn writes_a_pin(write: Write) -> bool {
        matches!(write.aspect(), Aspect::DiscretePinValue | Aspect::EventPinFired)
    }

    /// The cell a write names: a pin's value, or the firing of an event pin.
    fn written(view: &ShapeView<'_>, typed: &TypedWrite) -> Result<CellReading, String> {
        let (aspect, index) = (typed.write.aspect(), typed.write.index());
        let source = match aspect {
            Aspect::DiscretePinValue => CellSource::Pin { pin: Self::present(view, PinRow::Discrete(piperine_abi::shape::index::DiscretePinIndex::at(index)))?, part: part::VALUE },
            Aspect::EventPinFired => CellSource::Pin { pin: Self::present(view, PinRow::Event(piperine_abi::shape::index::EventPinIndex::at(index)))?, part: part::CHANGED },
            _ => CellSource::Nothing,
        };
        Ok(CellReading { source, element: 0 })
    }

    /// The cells a list of reads names.
    fn cells(view: &ShapeView<'_>, reads: &[TypedRead]) -> Result<Vec<CellReading>, String> {
        use piperine_abi::shape::index::{ContinuousPinIndex, DiscretePinIndex, EventPinIndex};
        let mut cells = Vec::with_capacity(reads.len());
        for typed in reads {
            let (aspect, index) = (typed.read.aspect(), typed.read.index());
            let pin = |row: PinRow, part: u32| Self::present(view, row).map(|pin| CellSource::Pin { pin, part });
            let source = match aspect {
                Aspect::ContinuousPinValue => pin(PinRow::Continuous(ContinuousPinIndex::at(index)), part::VALUE)?,
                Aspect::DiscretePinValue => pin(PinRow::Discrete(DiscretePinIndex::at(index)), part::VALUE)?,
                Aspect::DiscretePinPrevious => pin(PinRow::Discrete(DiscretePinIndex::at(index)), part::PREVIOUS)?,
                Aspect::DiscretePinChanged => pin(PinRow::Discrete(DiscretePinIndex::at(index)), part::CHANGED)?,
                Aspect::EventPinFired => pin(PinRow::Event(EventPinIndex::at(index)), part::CHANGED)?,
                other => ShapeView::ambient_constant(other).map_or(CellSource::Nothing, CellSource::Ambient),
            };
            cells.push(CellReading { source, element: typed.read.element_number() });
        }
        Ok(cells)
    }

    /// One commit site as the engine checks it.
    fn statement(view: &ShapeView<'_>, site: &piperine_abi::shape::specification::CommitSiteSpecification) -> Result<StatementReading, String> {
        use piperine_abi::shape::index::{DiscretePinIndex, EventPinIndex};
        let index = site.target.index();
        let pin = match site.target.aspect() {
            Aspect::DiscretePinValue => Self::present(view, PinRow::Discrete(DiscretePinIndex::at(index)))?,
            Aspect::EventPinFired => Self::present(view, PinRow::Event(EventPinIndex::at(index)))?,
            other => return Err(format!("a commit site on {other:?} is no pin")),
        };
        Ok(StatementReading { pin, offset: site.offset, length: site.length, replaces_pending: site.replaces_pending, minimum_delay: site.minimum_delay.max(0.0) })
    }
}
