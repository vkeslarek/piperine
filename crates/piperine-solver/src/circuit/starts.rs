//! What a net, some elements of an array net or a node starts an analysis at when no pin says it: a declaration by names, as the
//! builder and the recipe keep it, and the same once it is bound. A start at a param reads the param when an analysis starts, so a
//! host's write of the param moves the start of the next one, and an instance bound again starts at the value its param was given.

use std::collections::{BTreeSet, HashMap, HashSet};

use piperine_analog_solver::error::{AnalogError, SolverDomain};
use piperine_analog_solver::netlist::AnalogReference;
use piperine_digital_solver::array::{ArrayInitialValue, ElementRunInitialValue};
use piperine_digital_solver::engine::EngineDigital;
use piperine_digital_solver::net::DigitalNetId;

use crate::circuit::bind::{BindBound, Hold, NetName};
use crate::circuit::result::Result;

/// What starts at a declared value.
#[derive(Clone, Debug, PartialEq)]
pub enum StartItem {
    /// The discrete net of this name, every element of an array net.
    Net(NetName),
    /// Some consecutive elements of an array net, in place of what the net starts them at.
    Elements {
        /// The name of the array net.
        net: NetName,
        /// The first element.
        first: u64,
        /// How many elements.
        length: u64,
    },
    /// An analog node.
    Node(AnalogReference),
}

/// An item that starts at the value the param `param` of the instance at `instance` holds when an analysis starts.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StartDeclaration {
    /// What starts there.
    pub item: StartItem,
    /// The path of the instance.
    pub instance: String,
    /// The param.
    pub param: String,
}

impl StartDeclaration {
    /// The error `why` of this declaration.
    fn error(&self, why: &str) -> AnalogError {
        let item = match &self.item {
            StartItem::Net(net) => format!("the net `{net}`"),
            StartItem::Elements { net, first, length } => format!("the elements {first}..+{length} of the net `{net}`"),
            StartItem::Node(_) => "a node".to_string(),
        };
        AnalogError::simple(SolverDomain::Device, format!("{item} starts at the param `{}.{}`: {why}", self.instance, self.param))
    }
}

/// Where a start's value goes when an analysis starts.
#[derive(Clone, Debug, PartialEq)]
enum BoundItem {
    /// The initial commit of the net.
    Net(DigitalNetId),
    /// The initial commit of the `length` elements of the net from `first` on.
    Elements { net: DigitalNetId, first: u64, length: u64 },
    /// Newton's start at the node, held through a transient's operating point.
    Node(AnalogReference),
}

/// A bound [`StartDeclaration`].
#[derive(Clone, Debug, PartialEq)]
struct BoundStart {
    /// Where the value goes.
    item: BoundItem,
    /// The net of the param.
    param: DigitalNetId,
    /// The bytes the param was bound with.
    seed: Vec<u8>,
}

impl BoundStart {
    /// `declared` over the nets of `bound`. A name no net or param has, a net a pin starts already and a value of another size than
    /// the item's are refused.
    fn bind(bound: &BindBound, declared: &StartDeclaration) -> Result<BoundStart> {
        let plan = bound.digital.plan();
        let held = bound.names.params.get(&(declared.instance.clone(), declared.param.clone()));
        let param = *held.ok_or_else(|| declared.error("no device pin holds that param"))?;
        let seed = plan.nets[param.0 as usize].initial_value.clone();
        let named = |name: &str| plan.net_by_name(name).map(|net| (net, &plan.nets[net.0 as usize])).ok_or_else(|| declared.error("no net has that name"));
        let item = match &declared.item {
            StartItem::Node(node) if seed.len() == 8 => BoundItem::Node(node.clone()),
            StartItem::Node(_) => return Err(declared.error("a node starts at a real")),
            StartItem::Net(name) => {
                let (net, spec) = named(name)?;
                if !spec.initial_value.is_empty() {
                    return Err(declared.error("a pin of the net gives it an initial value as well"));
                }
                // an array net starts at one element's bytes or at every one's
                let (size, element) = (seed.len() as u64, u64::from(spec.size));
                if size != element && (spec.count == 0 || size != element * spec.count) {
                    return Err(declared.error("the value is of another size than the net"));
                }
                BoundItem::Net(net)
            }
            StartItem::Elements { net: name, first, length } => {
                let (net, spec) = named(name)?;
                if first.checked_add(*length).is_none_or(|end| end > spec.count) || seed.len() as u64 != length * u64::from(spec.size) {
                    return Err(declared.error("the value is of another size than the elements"));
                }
                BoundItem::Elements { net, first: *first, length: *length }
            }
        };
        Ok(BoundStart { item, param, seed })
    }

    /// The bytes the param holds: the write of `written` to it, else those it was bound with.
    fn value<'a>(&'a self, written: &HashMap<DigitalNetId, &'a [u8]>) -> &'a [u8] {
        written.get(&self.param).copied().unwrap_or(&self.seed)
    }
}

/// The starts of a circuit, bound.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct BoundStarts {
    /// In the order they were declared: of two that start one element, the later stands (`ElementRuns::give`).
    starts: Vec<BoundStart>,
}

impl BoundStarts {
    /// Whether a param among `written` starts something.
    fn follows(&self, written: &HashSet<DigitalNetId>) -> bool {
        self.starts.iter().any(|start| written.contains(&start.param))
    }

    /// The nets that start at a param, whole or by some of their elements.
    fn nets(&self) -> BTreeSet<DigitalNetId> {
        let net = |start: &BoundStart| match &start.item {
            BoundItem::Net(net) | BoundItem::Elements { net, .. } => Some(*net),
            BoundItem::Node(_) => None,
        };
        self.starts.iter().filter_map(net).collect()
    }

    /// Makes the next analysis of `digital` start each net with a start at its value, the params holding what `written` says they were
    /// written.
    fn place(&self, digital: &mut EngineDigital, written: &HashMap<DigitalNetId, &[u8]>) {
        for start in &self.starts {
            let value = start.value(written);
            match &start.item {
                BoundItem::Net(net) => digital.set_initial_value(*net, value),
                BoundItem::Elements { net, first, length } => {
                    let size = digital.plan().nets[net.0 as usize].size;
                    digital.set_initial_elements(*net, *first, ElementRunInitialValue { length: *length, initial_value: ArrayInitialValue::of(value, size) });
                }
                BoundItem::Node(_) => {}
            }
        }
    }

    /// The hold of each node with a start, the params holding what `written` says they were written.
    fn holds(&self, written: &HashMap<DigitalNetId, &[u8]>) -> Vec<Hold> {
        let hold = |start: &BoundStart| match &start.item {
            BoundItem::Node(reference) => start.value(written).try_into().ok().map(|bytes| Hold { reference: reference.clone(), value: f64::from_le_bytes(bytes) }),
            BoundItem::Net(_) | BoundItem::Elements { .. } => None,
        };
        self.starts.iter().filter_map(hold).collect()
    }
}

impl BindBound {
    /// Binds each of `declared` over the nets bound so far, and starts the idle engine and the analog copy at them.
    pub(crate) fn declare_starts(&mut self, declared: &[StartDeclaration]) -> Result<()> {
        if declared.is_empty() {
            return Ok(());
        }
        let starts = declared.iter().map(|start| BoundStart::bind(self, start)).collect::<Result<Vec<_>>>()?;
        self.starts = BoundStarts { starts };
        self.place_starts()
    }

    /// The bytes of the host's write of each net it wrote.
    fn written(&self) -> HashMap<DigitalNetId, &[u8]> {
        self.host_writes.iter().map(|(net, bytes)| (*net, bytes.as_slice())).collect()
    }

    /// Makes the next analysis of `digital`, the engine of this binding, start each net with a start at its value now.
    pub(crate) fn start_engine(&self, digital: &mut EngineDigital) {
        self.starts.place(digital, &self.written());
    }

    /// After a host's writes of the nets `written`: what starts at a param among them starts at its value.
    pub(crate) fn follow_starts(&mut self, written: &HashSet<DigitalNetId>) -> Result<()> {
        if self.starts.follows(written) { self.place_starts() } else { Ok(()) }
    }

    /// Puts each net with a start at its value now in the idle engine and in the analog copy, but one the host wrote itself, whose
    /// write stands in place of its initial value.
    fn place_starts(&mut self) -> Result<()> {
        // the writes are read beside the engine they are placed in, so the two are borrowed apart
        let written: HashMap<DigitalNetId, &[u8]> = self.host_writes.iter().map(|(net, bytes)| (*net, bytes.as_slice())).collect();
        self.starts.place(&mut self.digital, &written);
        let host: BTreeSet<DigitalNetId> = written.into_keys().collect();
        for net in self.starts.nets().difference(&host) {
            for (slot, held) in self.slots_of(*net)? {
                self.analog.set_discrete(slot, &held);
            }
        }
        Ok(())
    }

    /// The analog slots that hold `net`, or elements of it, each with the bytes the net starts them at.
    fn slots_of(&self, net: DigitalNetId) -> Result<Vec<(u32, Vec<u8>)>> {
        let spec = &self.digital.plan().nets[net.0 as usize];
        let slots: Vec<u32> = match spec.count {
            0 => self.names.slots.get(&net).copied().into_iter().collect(),
            count => self.names.array_slots(net, count).into_iter().map(|(slot, _, _)| slot.0).collect(),
        };
        slots.into_iter().map(|slot| self.names.initial_slot_bytes(slot, spec).map(|held| (slot, held))).collect()
    }

    /// The nodes with an initial value, each at the constant of its pin or at the value it starts at now.
    pub(crate) fn start_holds(&self) -> Vec<Hold> {
        let mut holds = self.holds.clone();
        holds.extend(self.starts.holds(&self.written()));
        holds
    }
}
