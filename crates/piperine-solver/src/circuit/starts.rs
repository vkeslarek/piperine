//! What a net, some elements of an array net or a node starts an analysis at when no pin says it: a declaration by names, as the
//! builder and the recipe keep it, and the same once it is bound. A start at a param reads the param when an analysis starts, so a
//! host's write of the param moves the start of the next one, and an instance bound again starts at the value its param was given.

use std::collections::{BTreeMap, HashMap, HashSet};

use piperine_analog_solver::error::{AnalogError, SolverDomain};
use piperine_analog_solver::netlist::AnalogReference;
use piperine_digital_solver::engine::EngineDigital;
use piperine_digital_solver::net::{DigitalNetId, DigitalNetSpec};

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
    /// The bytes of the net's initial commit from `offset` on.
    Elements { net: DigitalNetId, offset: usize },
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
                let size = spec.size as usize;
                if first.checked_add(*length).is_none_or(|end| end > spec.count) || seed.len() as u64 != length * u64::from(spec.size) {
                    return Err(declared.error("the value is of another size than the elements"));
                }
                BoundItem::Elements { net, offset: *first as usize * size }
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
    /// Those of whole nets and of nodes, then those of elements.
    starts: Vec<BoundStart>,
    /// What a pin starts each array net at of which some elements have a start: one element's bytes, every one's or none.
    pins: HashMap<DigitalNetId, Vec<u8>>,
}

impl BoundStarts {
    /// Whether a param among `written` starts something.
    fn follows(&self, written: &HashSet<DigitalNetId>) -> bool {
        self.starts.iter().any(|start| written.contains(&start.param))
    }

    /// The initial commit of each net with a start over `nets`, the params holding what `written` says they were written.
    fn commits(&self, nets: &[DigitalNetSpec], written: &HashMap<DigitalNetId, &[u8]>) -> BTreeMap<DigitalNetId, Vec<u8>> {
        let mut commits: BTreeMap<DigitalNetId, Vec<u8>> = BTreeMap::new();
        for start in &self.starts {
            let value = start.value(written);
            match &start.item {
                BoundItem::Net(net) => {
                    commits.insert(*net, value.to_vec());
                }
                BoundItem::Elements { net, offset } => {
                    let whole = commits.remove(net).or_else(|| self.pins.get(net).cloned()).unwrap_or_default();
                    let mut whole = BoundStarts::every_element(whole, &nets[net.0 as usize]);
                    whole[*offset..*offset + value.len()].copy_from_slice(value);
                    commits.insert(*net, whole);
                }
                BoundItem::Node(_) => {}
            }
        }
        commits
    }

    /// The bytes of every element of the array net `spec` that starts at `bytes`: one element's, every one's or none for zeros.
    fn every_element(bytes: Vec<u8>, spec: &DigitalNetSpec) -> Vec<u8> {
        let (element, count) = (spec.size as usize, spec.count as usize);
        match bytes.len() {
            0 => vec![0; element * count],
            length if length == element => bytes.repeat(count),
            _ => bytes,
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
        let mut starts = declared.iter().map(|start| BoundStart::bind(self, start)).collect::<Result<Vec<_>>>()?;
        // an element's start stands in place of what the net starts it at, whichever was declared first
        starts.sort_by_key(|start| matches!(start.item, BoundItem::Elements { .. }));
        let nets = &self.digital.plan().nets;
        let pins = starts.iter().filter_map(|start| match start.item {
            BoundItem::Elements { net, .. } => Some((net, nets[net.0 as usize].initial_value.clone())),
            _ => None,
        });
        self.starts = BoundStarts { pins: pins.collect(), starts };
        self.place_starts()
    }

    /// The bytes of the host's write of each net it wrote.
    fn written(&self) -> HashMap<DigitalNetId, &[u8]> {
        self.host_writes.iter().map(|(net, bytes)| (*net, bytes.as_slice())).collect()
    }

    /// Makes the next analysis of `digital`, the engine of this binding, start each net with a start at its value now.
    pub(crate) fn start_engine(&self, digital: &mut EngineDigital) {
        if self.starts.starts.is_empty() {
            return;
        }
        for (net, bytes) in self.starts.commits(&digital.plan().nets, &self.written()) {
            digital.set_initial_value(net, &bytes);
        }
    }

    /// After a host's writes of the nets `written`: what starts at a param among them starts at its value.
    pub(crate) fn follow_starts(&mut self, written: &HashSet<DigitalNetId>) -> Result<()> {
        if self.starts.follows(written) { self.place_starts() } else { Ok(()) }
    }

    /// Puts each net with a start at its value now in the idle engine and in the analog copy, but one the host wrote itself, whose
    /// write stands in place of its initial value.
    fn place_starts(&mut self) -> Result<()> {
        let commits = self.starts.commits(&self.digital.plan().nets, &self.written());
        let host: HashSet<DigitalNetId> = self.host_writes.iter().map(|(net, _)| *net).collect();
        for (net, bytes) in commits {
            self.digital.set_initial_value(net, &bytes);
            if host.contains(&net) {
                continue;
            }
            for (slot, held) in self.slots_starting_at(net, &bytes)? {
                self.analog.set_discrete(slot, &held);
            }
        }
        Ok(())
    }

    /// The analog slots that hold `net`, or elements of it, each with its bytes when the net starts at `bytes`.
    fn slots_starting_at(&self, net: DigitalNetId, bytes: &[u8]) -> Result<Vec<(u32, Vec<u8>)>> {
        let spec = &self.digital.plan().nets[net.0 as usize];
        let slots: Vec<u32> = match spec.count {
            0 => self.names.slots.get(&net).copied().into_iter().collect(),
            count => self.names.array_slots(net, count).into_iter().map(|(slot, _, _)| slot.0).collect(),
        };
        slots.into_iter().map(|slot| self.names.slot_bytes(slot, &spec.name, bytes, spec.size).map(|held| (slot, held))).collect()
    }

    /// The nodes with an initial value, each at the constant of its pin or at the value it starts at now.
    pub(crate) fn start_holds(&self) -> Vec<Hold> {
        let mut holds = self.holds.clone();
        holds.extend(self.starts.holds(&self.written()));
        holds
    }
}
