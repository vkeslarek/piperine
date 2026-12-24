//! The state of module bodies: the `let`s, placements, template reads and `emit` sites being checked.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::pom::{DeclarationId, BodyExpressionId, LanguageItem};

use super::handles::OwnedNodes;
use super::record::Records;

/// What checking module bodies (§8) is in the middle of: the `let`s being typed, the placements being connected, the
/// reads through templates, the node choices left to judge, and the `emit` sites.
#[derive(Default)]
pub(in crate::types) struct ModuleTables {
    /// The bindings of the module-body `let`s whose values are being typed, each with its value (a
    /// read of one is a feedback, `ModuleTyping::self_read`).
    pub(super) lets_open: BTreeMap<DeclarationId, BodyExpressionId>,
    /// The `let`s of module bodies already typed: a `let` is typed where it is first read, whatever its place in the body
    /// (§8.2: the items of a body appear in any order), and once.
    pub(super) lets_typed: BTreeSet<DeclarationId>,
    /// The generations of module bodies whose range or condition is typed already: one is typed where the body reaches it, or earlier where a
    /// `let` inside it is read, and once.
    pub(super) headers_typed: BTreeSet<DeclarationId>,
    /// The placements whose arguments are being typed, innermost last.
    pub(super) placing: Vec<OpenPlacement>,
    /// The module-body `let`s read in their own value through an instance (§8.3.5, §14.15.3), each read typed as an `f64`:
    /// the `let`'s own type is held to it once typed.
    pub(super) accepted_feedback: BTreeSet<DeclarationId>,
    /// The reads of an item of a child only a folded template names (`reach/fields.rs`), typed as a node until a context wants a value
    /// of them (`template_items.rs`).
    pub(super) template_reads: BTreeSet<BodyExpressionId>,
    /// The reads through a template made through an instance whose `let` was being typed, to that `let`: a node connection, and
    /// a read of the `let` itself when a context wants a value of it (§8.2.16).
    pub(super) open_template_reads: BTreeMap<BodyExpressionId, DeclarationId>,
    /// The `let`s with no type bound to a read through a template, by binding: the first use that wants a value types them.
    pub(super) template_locals: BTreeMap<DeclarationId, BodyExpressionId>,
    /// The const expressions of the declaration being checked that count something (a length, a width, a const argument) and that the
    /// elaborator folds, settled when the rest of the declaration is typed (`ModuleTyping::settle_counts`).
    pub(in crate::types) counts: Vec<BodyExpressionId>,
    /// The components of the tuples a `let` takes apart name by name, each with the tuple and its place in it.
    pub(super) template_components: BTreeMap<BodyExpressionId, (BodyExpressionId, usize)>,
    /// The `if`s, `match`es and blocks refused for choosing a node (`E0133`, `handles.rs`): an operand that is one is no second
    /// diagnostic.
    pub(super) chosen_nodes: BTreeSet<BodyExpressionId>,
    /// The `if`s and `match`es whose result is a node, judged once the whole design is typed (`judge_node_choices`).
    pub(super) node_choices: Vec<BodyExpressionId>,
    /// The expressions that stand where a bundle is named as a reference (`bundle_references.rs`).
    pub(super) bundle_positions: BTreeSet<BodyExpressionId>,
    /// The expressions and statements of each declaration, indexed at the first function whose handle uses are checked
    /// (`handles.rs`).
    pub(super) owned_nodes: Option<Rc<OwnedNodes>>,
    /// Whether a bundle `struct` is being named as the type of a handle (`references.rs`), where it is no refusal.
    pub(super) naming_bundle: bool,
    /// The bundle ports and signals whose type is refused: their fields are typed by nothing.
    pub(super) refused_bundles: BTreeSet<DeclarationId>,
    /// The instances of generic modules written so far, whose carriers' `Default`s are reached (`instance_defaults.rs`).
    pub(super) instances: Vec<super::instance_defaults::PlacedInstance>,
    /// The `emit` sites seen so far.
    pub(in crate::types) records: Records,
}

/// A placement whose arguments are being typed: what a `let` read in them feeds back through (§8.3.5).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::types) enum OpenPlacement {
    /// A core module or core function, whose result depends directly on its inputs (§8.3.6).
    DirectCore,
    /// A placement of this module.
    Module(DeclarationId),
}

impl OpenPlacement {
    /// The placement of `module`, which is the core module `core` when it is one: the result of a core module depends directly on its
    /// inputs (§8.3.6), and a module written in MSL says its own.
    pub(super) fn of(module: DeclarationId, core: Option<LanguageItem>) -> OpenPlacement {
        match core {
            Some(_) => OpenPlacement::DirectCore,
            None => OpenPlacement::Module(module),
        }
    }
}

/// What checking module bodies keeps of the declaration being checked, set aside while another is checked ahead of the
/// queue and put back after.
pub(in crate::types) struct SavedModules {
    /// The `let`s whose values were being typed.
    lets_open: BTreeMap<DeclarationId, BodyExpressionId>,
    /// The placements whose arguments were being typed.
    placing: Vec<OpenPlacement>,
    /// The counts left to settle.
    counts: Vec<BodyExpressionId>,
}

impl ModuleTables {
    /// Whether the value of the module-body `let` named `binding` is being typed.
    pub(in crate::types) fn is_open_let(&self, binding: DeclarationId) -> bool {
        self.lets_open.contains_key(&binding)
    }

    /// The module placed by the innermost placement whose arguments are being typed; `None` when there is none or it is a core module.
    pub(in crate::types) fn innermost_placement(&self) -> Option<DeclarationId> {
        match self.placing.last() {
            Some(OpenPlacement::Module(module)) => Some(*module),
            _ => None,
        }
    }

    /// The placement `placement` has its arguments typed.
    pub(in crate::types) fn begin_placement(&mut self, placement: OpenPlacement) {
        self.placing.push(placement);
    }

    /// The placement whose arguments were typed is connected.
    pub(in crate::types) fn end_placement(&mut self) {
        self.placing.pop();
    }

    /// Whether a bundle `struct` is being named as the type of a handle.
    pub(in crate::types) fn naming_bundle(&self) -> bool {
        self.naming_bundle
    }

    /// Set whether a bundle `struct` is being named as the type of a handle, and give what it was.
    pub(in crate::types) fn replace_naming_bundle(&mut self, naming: bool) -> bool {
        std::mem::replace(&mut self.naming_bundle, naming)
    }

    /// The streams of every function that writes one.
    pub(in crate::types) fn emitting(&self) -> BTreeMap<DeclarationId, BTreeSet<super::record::WrittenStream>> {
        self.records.emitting()
    }

    /// Take the `let`s, placements and counts of the declaration being checked.
    pub(in crate::types) fn save(&mut self) -> SavedModules {
        SavedModules { lets_open: std::mem::take(&mut self.lets_open), placing: std::mem::take(&mut self.placing), counts: std::mem::take(&mut self.counts) }
    }

    /// Put back what [`ModuleTables::save`] took.
    pub(in crate::types) fn restore(&mut self, saved: SavedModules) {
        self.lets_open = saved.lets_open;
        self.placing = saved.placing;
        self.counts = saved.counts;
    }
}
