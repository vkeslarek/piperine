//! The digital side of a body: carriers, drives, events, reactions and streams.

mod net_windows;

use serde::{Deserialize, Serialize};

use crate::ids::{ExpressionId, StatementId};
use crate::model::{TypeConstant, Local, IrOrigin, Projection, ValueType};

/// A discrete carrier of a body: `in clk: Bit`, `out hs: Bit = false`, `signal count: Bit<u9> = 0`.
/// Its index in the body's list is its identity; a read of it (`Expression::Carrier`) has the type
/// `value_type`: a carrier holds a value from `(0, 0)` on (§3.3.4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Carrier {
    /// The carrier's name in the body.
    pub name: String,
    /// The type of the value read from the carrier.
    pub value_type: ValueType,
    /// The carrier's role and binding behavior.
    pub role: CarrierRole,
    /// The declared initial value, if any.
    pub initial_value: Option<TypeConstant>,
    /// The carrier's source origin.
    pub origin: IrOrigin,
    /// `Some(k)`: an array of `k` carriers of type `value_type`, one array net stored sparsely (§5.1.8); `None`: one
    /// carrier. An element form (`Expression::CarrierElement` and the rest) names an array carrier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u64>,
}

/// An array of nodes (`signal bl: [Electrical; 4]`): `count` consecutive `BodyNode`s from `first` named `bl[0]`,
/// `bl[1]`, ..., kept as one name for the host and the printer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeArray {
    /// The array's name.
    pub name: String,
    /// The body index of element 0.
    pub first: u32,
    /// The number of consecutive node slots.
    pub count: u32,
    /// The array's source origin.
    pub origin: IrOrigin,
}

/// An array declared with no element (`signal none: [Bit<u8>; 0]`, §1.2.3): it holds no carrier and no node, so this
/// record is all the body keeps of it, for a host that names it (`--print` shows `[]`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmptyArray {
    /// The array's name as the host addresses it: the frame's prefix, then the declared name (`p.none` for one of a hoisted
    /// placement `p`).
    pub name: String,
    /// Where the array is declared in the source.
    pub origin: IrOrigin,
}

/// How the elements of an array of carriers are named, for an array whose element `k` is not `name[k]`: one of several levels
/// (`g[1][0]`), or one a generation made with a gap (`q[3]` where iteration 1 elaborated none, §8.2.7). The body stores the
/// elements one after another; this record is what a host reads their names by.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElementNames {
    /// The array's name, the name of its carrier.
    pub name: String,
    /// The length of each level, outermost first.
    pub lengths: Vec<u64>,
    /// The places the stored elements have in the array of `lengths`, row-major and ascending, one per element of the carrier;
    /// `None` when every place has its element.
    pub held: Option<Vec<u64>>,
    /// The array's source origin.
    pub origin: IrOrigin,
}

impl ElementNames {
    /// The number of places of the array: the product of its lengths.
    pub fn places(&self) -> u64 {
        self.lengths.iter().product()
    }

    /// The indexes that name the stored element `stored`, outermost first; `None` past the last element.
    pub fn indexes(&self, stored: u64) -> Option<Vec<u64>> {
        let place = match &self.held {
            Some(held) => *held.get(usize::try_from(stored).ok()?)?,
            None => stored,
        };
        if place >= self.places() {
            return None;
        }
        let mut rest = place;
        let mut below = self.places();
        let mut indexes = Vec::with_capacity(self.lengths.len());
        for length in &self.lengths {
            below /= length;
            indexes.push(rest / below);
            rest %= below;
        }
        Some(indexes)
    }

    /// The stored element the indexes `indexes` name, one per level; `None` for a place the array has not or holds nothing at.
    pub fn stored(&self, indexes: &[u64]) -> Option<u64> {
        if indexes.len() != self.lengths.len() || indexes.iter().zip(&self.lengths).any(|(index, length)| index >= length) {
            return None;
        }
        let place = indexes.iter().zip(&self.lengths).fold(0u64, |place, (index, length)| place * length + index);
        match &self.held {
            Some(held) => held.binary_search(&place).ok().and_then(|stored| u64::try_from(stored).ok()),
            None => Some(place),
        }
    }
}

/// The part of an array of carriers a child's port is given: a run of `length` elements from `first`, or one
/// element as a scalar when `length` is `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarrierWindow {
    /// The first element of the parent carrier array.
    pub first: u64,
    /// The number of elements, or `None` for a scalar element.
    pub length: Option<u64>,
}

/// What a commit or a definition names inside its carrier: an element of an array of carriers, then
/// projections into the element's value (a field, an element of a value array). Empty is the whole carrier.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CommitTarget {
    /// The element of an array carrier, an integer expression.
    pub element: Option<ExpressionId>,
    /// The steps into the value, outermost first.
    pub path: Vec<Projection>,
}

/// The role of a carrier in a body and its bindings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CarrierRole {
    /// An input port carrier.
    In,
    /// An output port carrier.
    Out,
    /// A carrier declared within the body.
    Signal,
    /// A carrier of a child the body reads (`inst.name`): read only, like an `in` port, bound to
    /// the child instance's net (`IrBuilder::bind_reached_net`).
    Reached,
    /// A carrier of a resolved nature (`signal sda: Sda`, part II §5.2): it reads the net's resolved value, of the
    /// carrier's `value_type` (the nature's `V`), and a definition or a commit of it is the body's own drive, of type `driven`
    /// (the `X` of the `impl Resolve<X, V>` the body's drives pick, §5.2.15). A body that only reads the carrier picks no
    /// `impl`: its `driven` is `None`, it holds no drive of the net, and the net's `X` is its drivers'. `Expression::Others` reads what the other drives resolve to. A `Reach` of the
    /// body may name it: the body then holds a drive of a child's `pub` resolved signal, bound to the child's net. `port` says
    /// the carrier is a port of the module, which a parent binds to its own net (`false` for a signal and for a reached carrier).
    Resolved {
        /// The type of this body's drive into the resolved net; `None` when the body does not drive it.
        driven: Option<ValueType>,
        /// Whether this carrier is a port bound by the parent.
        port: bool,
    },
    /// A signal the elaborator makes for its own use, which the source never names (the mirror of an element of an
    /// array of carriers the `analog` block reads): a signal to the solver, never listed to the user (no default probe,
    /// no metadata, no host write).
    Internal,
}

impl CarrierRole {
    /// The name of the internal carrier that mirrors the element `at` of the array of carriers `array` for analog code
    /// (ABI §7.3 condition 3): `$` is in no name of the source, so no item collides with it.
    pub fn analog_mirror_name(array: &str, at: u64) -> String {
        format!("{array}$analog[{at}]")
    }
}

/// A definition of a carrier: `sample = count == 0;` or, delayed, `g = x after tpd;`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Drive {
    /// The index of the target carrier in the body.
    pub carrier: u32,
    /// The expression defining the driven value.
    pub value: ExpressionId,
    /// The delay expression, if the definition is delayed.
    pub after: Option<ExpressionId>,
    /// The definition's source origin.
    pub origin: IrOrigin,
    /// The element of an array carrier the definition names (`bits[0] = a;`); `None` for the whole carrier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element: Option<u64>,
    /// The steps into the value (a field, an element of a value array) the definition names inside the carrier or
    /// its element; empty for all of it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<Projection>,
}

/// An event of a body (§13): what fires it, and a `bool` read at the microstep that must hold
/// for it to fire. `clk.rise()` is `Changed(clk)` guarded by a read of `clk`; `above(e)` is
/// `Cross(e)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    /// The condition that can trigger the event.
    pub source: EventSource,
    /// The optional boolean condition that must hold when triggered.
    pub guard: Option<ExpressionId>,
    /// The event's source origin.
    pub origin: IrOrigin,
}

/// The condition that can trigger a body's event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EventSource {
    /// `c.changed()`: carrier `c` of the body took a new value.
    Changed(u32),
    /// `cross(e, ttol, etol)`: the real `e` went from `<= 0` to `> 0`, located by the solver
    /// within the time tolerance `ttol` and the expression tolerance `etol`, each an `f64` that
    /// reads no probe, carrier or clock, or absent.
    Cross {
        /// The real expression watched for a positive crossing.
        expression: ExpressionId,
        /// The optional time tolerance expression.
        ttol: Option<ExpressionId>,
        /// The optional expression-value tolerance.
        etol: Option<ExpressionId>,
    },
    /// `at(t)`: simulation time `t`, an `f64` that reads no probe. The event
    /// fires once, when the clock reaches `t`; a later change of what `t` reads re-arms it.
    At(ExpressionId),
    /// `p.changed()` of a param `p` of the body (§5.3.1): fires when the param's pin changes, a
    /// host `set` during the run (a binding before the run is not a change).
    ParamChanged(u32),
    /// `settle` (§13 rule 17): fires once per time point, in the settle phase that closes the
    /// instant (§15 step 4), when its guard, if any, holds.
    Settle,
    /// `x[k].changed()`, `.rise()`, `.fall()` of element `element` of the array carrier `carrier`: the
    /// element took a new value; a constant element, so the plan gives it its own private event pin.
    ElementChanged {
        /// The index of the array carrier in the body.
        carrier: u32,
        /// The constant index of the watched element.
        element: u64,
    },
}

/// `on <events> { … }`: statements run when any of the events fires. Its `let`s bind `locals`,
/// its commits (`Statement::Commit`) write carriers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DigitalReaction {
    /// Indices into the body's events.
    pub on: Vec<u32>,
    /// The statements executed when an event fires.
    pub statements: Vec<StatementId>,
    /// The local slots bound by the reaction.
    pub locals: Vec<Local>,
    /// The reaction's source origin.
    pub origin: IrOrigin,
}

/// A record stream of a body (`emit("sim", …)`): its name and the value fields its sites write.
/// A site that leaves a field out carries the field's `Default` (§19 rule 11).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stream {
    /// The name its sites write. A dot in it is part of the name and addresses no instance (§19 rule 16).
    pub name: String,
    /// The place in the body of the operator whose code writes it (`l`); `None` for the code of the body itself.
    pub operator: Option<String>,
    /// The stream's value fields in first-written order.
    pub fields: Vec<StreamField>,
}

impl Stream {
    /// The name of the pin its records leave by, one for each operator and name. The parts of the name are joined by `:`, which no
    /// path holds, so no path and no other stream spells it.
    pub fn pin(&self) -> String {
        let name = self.name.replace('.', ":");
        self.operator.as_ref().map_or_else(|| name.clone(), |operator| format!("{operator}.{name}"))
    }

    /// The path of the instance whose code writes the stream, in the instance of the body at `instance`: an operator is one, though its
    /// code stands in the body of its placer.
    pub fn writer(&self, instance: &str) -> String {
        self.operator.as_ref().map_or_else(|| instance.to_string(), |operator| format!("{instance}.{operator}"))
    }

    /// The path a host names the stream by, in the instance of the body at `instance`: that of its writer, then its name.
    pub fn path(&self, instance: &str) -> String {
        format!("{}.{}", self.writer(instance), self.name)
    }
}

/// A value field of a stream, in the order a site first wrote it. Text never crosses the ABI and
/// is not a field: it stays on its site (`EmitField::Text`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamField {
    /// The field's name.
    pub name: String,
    /// `bool`, `f64` or an integer type.
    pub value_type: ValueType,
}

/// One `name = value` of an `emit` site.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EmitField {
    /// A value, written to field `field` of the stream (its index in `Stream::fields`).
    Value {
        /// The index of the field in the stream.
        field: u32,
        /// The expression producing the field value.
        value: ExpressionId,
    },
    /// A string literal: kept on the site, never sent.
    Text {
        /// The name assigned to the text at the site.
        name: String,
        /// The string literal retained at the site.
        text: String,
    },
}

impl CommitTarget {
    /// The index expressions the target holds: the element, then the projections' indices, outermost first.
    pub fn index_operands(&self) -> impl Iterator<Item = ExpressionId> + '_ {
        self.element.into_iter().chain(self.path.iter().filter_map(|step| match step {
            Projection::Index(index) => Some(*index),
            Projection::Field(_) => None,
        }))
    }
}
