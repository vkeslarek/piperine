//! The named `let`s of a body the host reads by path (§21 rule 5): one entry per host name, with
//! the expression of its last binding, read at the accepted solution; an `analog` `let` that shadows an item of its module is
//! listed under `analog.<name>`.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::ids::{BodyId, ExpressionId, NatureId};
use crate::model::observed_mirrors::ObservedMirrors;
use crate::model::body::BodyData;
use crate::model::{Ir, IrOrigin};

/// Where a named value is written in its module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObservableScope {
    /// At the top level of the module body.
    Body,
    /// At the top level of an `analog` block of the module.
    Analog,
    /// No `let`: an explicit node of the module (Part II §6 rule 19), a `signal` of this nature whose value is the expression contributed
    /// to it.
    Signal(NatureId),
}

/// A named `let` of a body, at the top level of the body or of its `analog` block, of a type with `Repr`, or an explicit node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Observable {
    /// The name of the `let`, the last component of the path the host names.
    pub name: String,
    /// Where the `let` is written.
    pub scope: ObservableScope,
    /// The expression whose value, at the accepted solution, is the value of the `let`: that of its last binding.
    pub expression: ExpressionId,
    /// Source location of the `let` (of the last binding).
    pub origin: IrOrigin,
    /// Whether a host asked for the value (`Ir::with_observed`): the device library writes an operating-point variable for an
    /// observed `let` only, so a design no host reads a `let` of pays nothing for it (§21 rule 6: the host reads by path).
    #[serde(default)]
    pub observed: bool,
    /// Whether the `let` is an `analog` one that has the name of a param, a port, a signal or a body `let` of its module: the
    /// item keeps the path `<instance>.<name>`, and the host reads this `let` at `<instance>.analog.<name>` alone (§21 rule 5).
    #[serde(default)]
    pub shadowed: bool,
}

impl Observable {
    /// The component `analog` of the path of an `analog` `let` (§21 rule 5): a keyword, so it never names an item.
    pub const ANALOG_COMPONENT: &'static str = "analog";

    /// The nature of the signal this is, when it is an explicit node; `None` for a `let`.
    pub fn signal_nature(&self) -> Option<NatureId> {
        match self.scope {
            ObservableScope::Signal(nature) => Some(nature),
            ObservableScope::Body | ObservableScope::Analog => None,
        }
    }

    /// The name the host reads the `let` under below its instance, which is also the name of its operating-point variable: its
    /// own name, or `analog.<name>` for a shadowed `analog` `let` (§21 rule 5).
    pub fn host_name(&self) -> String {
        if self.shadowed { format!("{}.{}", Self::ANALOG_COMPONENT, self.name) } else { self.name.clone() }
    }
}

/// A named `let` the body does not list, because its value places a primitive or a module: listing it would lower that placement a
/// second time, at the solution, beside the one the body runs. The host that names it is refused by name, not answered "names nothing".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnlistedObservable {
    /// The name of the `let`.
    pub name: String,
    /// What the value places.
    pub placement: UnlistedPlacement,
    /// Source location of the `let`.
    pub origin: IrOrigin,
}

/// What the value of an unlisted `let` places, which decides why the host cannot read it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnlistedPlacement {
    /// A primitive (a `ddt`, a `delay`, a `convolve`): listing the `let` would add a site to every design that never reads it.
    Primitive,
    /// The module of this name, which has a result and is placed inside the expression: the placement is inlined into its placer
    /// with no instance of its own, so the result has no path to be read at.
    Module(String),
}

/// Where each name stands among the named `let`s of one body, kept beside the list so that listing one costs no scan of the
/// others. It reads what was added to the body since the last call: every list it reads is only appended to.
#[derive(Debug, Default)]
pub(crate) struct ObservableIndex {
    /// The names of the params, ports, signals and arrays of the body.
    reserved: BTreeSet<String>,
    /// How many params, nodes, carriers, node arrays and empty arrays of the body `reserved` holds the names of.
    reserved_from: [usize; 5],
    /// The places in the list of the entries under each host name: the first of them is the one a listing replaces.
    by_host_name: BTreeMap<String, BTreeSet<usize>>,
    /// The places of the `analog` entries of each name.
    analog: BTreeMap<String, BTreeSet<usize>>,
    /// The names of the body `let`s listed.
    body: BTreeSet<String>,
    /// How many listed entries the listings read.
    entries_read: usize,
}

impl ObservableIndex {
    /// Reserves the names of the items `body` gained since the last call.
    pub(crate) fn reserve(&mut self, body: &BodyData) {
        let [params, nodes, carriers, node_arrays, empty_arrays] = self.reserved_from;
        self.reserved.extend(body.params[params..].iter().map(|param| param.name.clone()));
        self.reserved.extend(body.nodes[nodes..].iter().map(|node| node.name.clone()));
        self.reserved.extend(body.carriers[carriers..].iter().map(|carrier| carrier.name.clone()));
        self.reserved.extend(body.node_arrays[node_arrays..].iter().map(|array| array.name.clone()));
        self.reserved.extend(body.empty_arrays[empty_arrays..].iter().map(|array| array.name.clone()));
        self.reserved_from = [body.params.len(), body.nodes.len(), body.carriers.len(), body.node_arrays.len(), body.empty_arrays.len()];
    }

    /// Lists `observable` in `listed`: an entry already listed under the same host name takes the new expression (the last
    /// binding wins); an `analog` `let` that has the name of a reserved item or of a body `let` is listed shadowed, under
    /// `analog.<name>` (§21 rule 5), and so is an `analog` `let` listed before a body `let` of its name. Returns whether the
    /// `let` is listed under its own name.
    pub(crate) fn list(&mut self, listed: &mut Vec<Observable>, mut observable: Observable) -> bool {
        match observable.scope {
            ObservableScope::Analog => observable.shadowed = self.reserved.contains(&observable.name) || self.body.contains(&observable.name),
            ObservableScope::Body | ObservableScope::Signal(_) => {
                for place in self.analog.get(&observable.name).into_iter().flatten().copied() {
                    let entry = &mut listed[place];
                    self.entries_read += 1;
                    if !entry.shadowed {
                        Self::remove_place(&mut self.by_host_name, &entry.host_name(), place);
                        entry.shadowed = true;
                        self.by_host_name.entry(entry.host_name()).or_default().insert(place);
                    }
                }
            }
        }
        let shown = !observable.shadowed;
        let key = observable.host_name();
        let place = self.by_host_name.get(&key).and_then(|places| places.first().copied());
        let place = match place {
            Some(place) => {
                self.entries_read += 1;
                place
            }
            None => {
                self.by_host_name.entry(key).or_default().insert(listed.len());
                listed.len()
            }
        };
        match observable.scope {
            ObservableScope::Analog => {
                self.analog.entry(observable.name.clone()).or_default().insert(place);
            }
            ObservableScope::Body | ObservableScope::Signal(_) => {
                self.body.insert(observable.name.clone());
            }
        }
        match listed.get_mut(place) {
            Some(entry) => *entry = observable,
            None => listed.push(observable),
        }
        shown
    }

    /// How many listed entries the listings read.
    pub(crate) fn entries_read(&self) -> usize {
        self.entries_read
    }

    /// Takes `place` out from under the host name `key`.
    fn remove_place(by_host_name: &mut BTreeMap<String, BTreeSet<usize>>, key: &str, place: usize) {
        if let Some(places) = by_host_name.get_mut(key) {
            places.remove(&place);
        }
    }
}

impl Ir {
    /// This design with the named `let`s `wanted` marks observed (`Observable::observed`), each named by its body and its
    /// index in `Body::observables`, and every other one not: the design a host that reads those `let`s compiles. The marks
    /// change, and each element of an array of carriers a wanted `let` reads gets its mirror (`ObservedMirrors`), added after
    /// the carriers, the nets and the expressions there are, so every handle of the design still names what it named.
    pub fn with_observed(&self, wanted: &[(BodyId, usize)]) -> Ir {
        let mut design = self.clone();
        for (b, body) in design.bodies.iter_mut().enumerate() {
            for (k, observable) in body.observables.iter_mut().enumerate() {
                observable.observed = wanted.iter().any(|(id, at)| id.index() == b && *at == k);
            }
        }
        for (body, at) in wanted {
            ObservedMirrors::observe(&mut design, *body, *at);
        }
        design
    }
}
