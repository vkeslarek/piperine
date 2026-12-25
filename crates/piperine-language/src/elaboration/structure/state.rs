//! The state of structure lowering (§8): [`StructureTables`], the bodies, their plans and variants, and the frames and
//! reads of the placed tree.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{BodyId, Child};

use super::anonymous::WrittenPlacements;
use super::body::{ModulePlan, ParamPlans};
use super::children::ChildPlan;
use crate::elaboration::digital::carriers::CarrierFrame;
use crate::elaboration::constants::Bindings;
use super::generation::GeneratedItems;
use super::hoist::PlacementKey;
use crate::elaboration::functions::instances::FunctionInstance;
use super::reach::block_dependencies::BlockTables;
use super::reach::demands::{ItemNames, NestedDemands};
use super::reach::instance_items::SettledInstance;
use super::structural::{BodyKey, BodyVariants, KeyParams};
use crate::pom::{DeclarationId, BodyExpressionId};

/// What one run knows of the module bodies and the tree they are placed in: the body each module gets, its plan and
/// key params, the body being lowered with its frames and generated items, and the reads through children.
pub(in crate::elaboration) struct StructureTables {
    /// The body each reached module will get: bodies are built in first-reach order, so a
    /// placement can name its child's body before that body exists.
    pub(in crate::elaboration) body_ids: BTreeMap<DeclarationId, BodyId>,
    /// The plan of every body lowered, by module and values of its key params.
    pub(in crate::elaboration) plans: BTreeMap<BodyKey, ModulePlan>,
    /// The params of each reached module with a body, planned before any body is lowered.
    pub(super) param_plans: BTreeMap<DeclarationId, ParamPlans>,
    /// The params of each instance of a generic module requested so far, planned under its arguments (`generic_bodies.rs`).
    pub(super) instance_param_plans: BTreeMap<FunctionInstance, ParamPlans>,
    /// How deep each body requested so far sits in the chain of module instances that asked for it (`generic_bodies.rs`).
    pub(super) body_depths: BTreeMap<BodyKey, usize>,
    /// The top module: the one no instance connects.
    pub(in crate::elaboration) top: Option<DeclarationId>,
    /// The body being lowered.
    pub(in crate::elaboration) lowering: Option<BodyKey>,
    /// The key params of each reached module with a body (`structural.rs`).
    pub(in crate::elaboration) keys: KeyParams,
    /// The variants of keyed bodies requested so far.
    pub(in crate::elaboration) body_variants: BodyVariants,
    /// The frames of the body being lowered: frame 0 is its own module.
    pub(in crate::elaboration) frames: Vec<CarrierFrame>,
    /// The index each instance of a module with no result takes among the children of the body being lowered, by the frame that
    /// places it and its placement, one iteration of a generation each (`children.rs`).
    pub(super) child_indices: BTreeMap<(usize, PlacementKey), u32>,
    /// The index the next child of the body being lowered takes.
    pub(super) next_child: u32,
    /// The children of the body being lowered, by index: those its own module places and those the operators in it do.
    pub(super) placed_children: BTreeMap<u32, (Child, ChildPlan)>,
    /// The items of the body being lowered that are written inside generation, and how each unrolls (`generation.rs`).
    pub(in crate::elaboration) generated: GeneratedItems,
    /// The values of the key params of the body being lowered: what its initial values fold over.
    pub(in crate::elaboration) body_keys: Bindings,
    /// Every param of the body being lowered at the value the body fixes it at or at its default, found once for the defaults a host
    /// recomputes and once for the initial values it moves (`body.rs`): each of them reads the whole table.
    pub(super) body_defaults: Option<Bindings>,
    /// The reach frame of each child a frame reads, by the frame that reads it and the placement (`reach/fields.rs`).
    pub(super) reach_frames: BTreeMap<(usize, PlacementKey), usize>,
    /// What the design reads through a child of a child, by module (`reach/demands.rs`).
    pub(in crate::elaboration) nested_demands: NestedDemands,
    /// The modules whose placement as an operator never ends, refused once (`hoist.rs`).
    pub(in crate::elaboration) refused_modules: BTreeSet<DeclarationId>,
    /// The operators being opened, by the frame that places each: an argument that reads the instance it places meets one
    /// (`hoist.rs`).
    pub(super) operators_opening: BTreeSet<(usize, PlacementKey)>,
    /// The `if`s and `match`es of each module whose arms make structure, found once (`choices.rs`).
    pub(super) structural_choices: BTreeMap<DeclarationId, Vec<BodyExpressionId>>,
    /// The path component of each placement of a module as its source writes it, found once (`anonymous.rs`).
    pub(super) written_placements: BTreeMap<DeclarationId, WrittenPlacements>,
    /// The `where` of each param a hoisted placement defers, by the frame of the placement: a condition that does not fold, checked
    /// when the run starts (`hoist.rs`, `PlacementParams::deferred_conditions`).
    pub(in crate::elaboration) deferred_conditions: Vec<(usize, super::deferred_where::DeferredCondition)>,
    /// Those of the body being lowered as each instance of it judges them (`deferred_where.rs`).
    pub(super) placed_conditions: Vec<super::deferred_where::PlacedCondition>,
    /// The explicit nodes of each module asked about, found once (`explicit_nodes.rs`).
    pub(in crate::elaboration) explicit_signals: BTreeMap<DeclarationId, std::rc::Rc<Vec<crate::elaboration::analog::explicit_nodes::ExplicitSignal>>>,
    /// How many expressions the searches for them read.
    pub(in crate::elaboration) explicit_steps: usize,
    /// The signals each module asked about contributes, found once (`contributed_signals.rs`).
    pub(in crate::elaboration) contributed_signals: BTreeMap<DeclarationId, std::rc::Rc<crate::elaboration::analog::contributed_signals::ContributedSignals>>,
    /// What the field reads of the design name, gathered once (`explicit_nodes.rs`).
    pub(in crate::elaboration) reached_items: Option<std::rc::Rc<crate::elaboration::analog::explicit_nodes::ReachedItems>>,
    /// The def-use table and the slices of each `analog` block a parent reads `let`s of (`reach/block_dependencies.rs`).
    pub(in crate::elaboration) blocks: BlockTables,
    /// The items of each module by name, indexed at the first name asked of it (`reach/demands.rs`).
    pub(super) item_names: ItemNames,
    /// What each instance of the body being lowered reads of the instances it places, by its path (`reach/instance_items.rs`).
    pub(super) settled_instances: BTreeMap<String, SettledInstance>,
}

impl StructureTables {
    /// The empty tables of a run that knows `demands`, the reads through a child of a child found by the runs before it.
    pub(in crate::elaboration) fn new(demands: NestedDemands) -> Self {
        StructureTables {
            body_ids: BTreeMap::new(),
            plans: BTreeMap::new(),
            param_plans: BTreeMap::new(),
            instance_param_plans: BTreeMap::new(),
            body_depths: BTreeMap::new(),
            top: None,
            lowering: None,
            keys: KeyParams::default(),
            body_variants: BodyVariants::default(),
            frames: Vec::new(),
            child_indices: BTreeMap::new(),
            next_child: 0,
            placed_children: BTreeMap::new(),
            generated: GeneratedItems::default(),
            body_keys: Bindings::new(),
            body_defaults: None,
            reach_frames: BTreeMap::new(),
            nested_demands: demands,
            refused_modules: BTreeSet::new(),
            operators_opening: BTreeSet::new(),
            structural_choices: BTreeMap::new(),
            written_placements: BTreeMap::new(),
            deferred_conditions: Vec::new(),
            placed_conditions: Vec::new(),
            explicit_signals: BTreeMap::new(),
            explicit_steps: 0,
            contributed_signals: BTreeMap::new(),
            reached_items: None,
            blocks: BlockTables::default(),
            item_names: ItemNames::default(),
            settled_instances: BTreeMap::new(),
        }
    }
}
