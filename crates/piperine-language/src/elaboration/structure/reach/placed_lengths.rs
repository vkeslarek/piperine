//! The lengths a module reads through the instances it places (`n` of `t: [f64; n]` in `c.t`, §8.2.8), folded before its body is
//! lowered: each under the params and the generic arguments its placement gives, whatever module it is of, the one that reads it
//! included. A placement in generation is one instance per iteration, and a read of any of them has one length only when they agree.

use std::collections::{BTreeMap, BTreeSet};

use crate::elaboration::constants::{Bindings, ConstFault, GivenParams, PlacedLength, PlacedLengths};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::structure::StructureLowering;
use crate::elaboration::structure::generation::Iteration;
use crate::elaboration::structure::hoist::PlacementKey;
use crate::elaboration::structure::templates::TemplateValue;
use crate::pom::{BodyArgument, BodyExpressionId, BodyExpressionKind, BodyFieldInitializer, DeclarationId, PomResolution};
use crate::types::{ConstTerm, PlacedTerm, Substitution};

/// What the params and the generic arguments of one instance stand for.
pub(super) struct PlacedInstanceReading {
    /// The path of the instance below the one of the body being lowered (`p.mid.c[1]`).
    pub(super) path: String,
    /// The iteration of each generation `for` around the placements on the path, outermost first.
    pub(super) ordinals: Vec<u64>,
    /// The module placed.
    pub(super) module: DeclarationId,
    /// The value of each param that folds.
    pub(super) params: Bindings,
    /// Those of them nothing binds, each at its default.
    pub(super) defaulted: BTreeSet<DeclarationId>,
    /// Why each other param does not.
    unfolded: BTreeMap<DeclarationId, ConstFault>,
    /// The generic arguments.
    pub(super) substitution: Substitution,
}

impl PlacedInstanceReading {
    /// Why the param `param` has no value: a default over a param with none has the reason of that one.
    pub(super) fn fault_of(&self, param: DeclarationId) -> Option<ConstFault> {
        let mut fault = self.unfolded.get(&param)?;
        for _ in 0..self.unfolded.len() {
            let ConstFault::UnboundParam { param: read, .. } = fault else { break };
            let Some(earlier) = self.unfolded.get(read) else { break };
            fault = earlier;
        }
        Some(fault.clone())
    }

    /// This instance, read through the instance `parent`.
    fn below(mut self, parent: &PlacedInstanceReading) -> PlacedInstanceReading {
        self.ordinals.splice(0..0, parent.ordinals.iter().copied());
        self
    }
}

impl StructureLowering<'_, '_, '_> {
    /// Folds the lengths wanted of what a placement gives, its block `fields` and its `arguments`, when it goes through the
    /// template `through` over what that binds: the frame being lowered knows them while it folds and lowers those values. `substitution` is
    /// that of the module placed, `caller` what the caller's names stand for.
    pub(in crate::elaboration::structure) fn hold_wanted_lengths(&mut self, (fields, arguments): (&[BodyFieldInitializer], &[BodyArgument]), through: Option<&TemplateValue>, substitution: &Substitution, caller: &Bindings) -> PlacedLengths {
        let values = fields.iter().map(|field| field.value).chain(arguments.iter().map(|argument| argument.value));
        if values.clone().all(|value| self.state.types.given_terms(value).is_empty()) {
            return PlacedLengths::new();
        }
        let known = through.map_or_else(Bindings::new, |template| self.state.constants.block_bindings(template, fields));
        let lengths = self.state.constants.wanted_lengths(values, &GivenParams { fields, known: &known, substitution, caller });
        self.state.constants.hold_placed(lengths.clone());
        lengths
    }

    /// The frame `frame` reads `lengths` whenever a value its hoisted placement gives is lowered in it. The iterations of a generation
    /// share the value, so one with different lengths there has none.
    pub(in crate::elaboration::structure) fn keep_wanted_lengths(&mut self, frame: usize, lengths: PlacedLengths) {
        let mut kept = PlacedLengths::new();
        for (placed, length) in lengths {
            let before = self.state.structure.frames[frame].placed.get(&placed).copied();
            kept.insert(placed, if before.is_none_or(|before| before == length) { length } else { PlacedLength::Several });
        }
        if frame == 0 {
            self.state.structure.body_keys.hold_placed(kept.clone());
        }
        self.state.constants.hold_placed(kept.clone());
        self.state.structure.frames[frame].placed.extend(kept);
    }

    /// The value of each length `module`, whose instances are named under `prefix`, reads through one; none for an instance of an arm the
    /// elaboration does not take.
    fn placed_lengths(&mut self, module: DeclarationId, prefix: &str) -> PlacedLengths {
        let terms = self.state.types.placed_terms(module).to_vec();
        terms.into_iter().filter_map(|placed| self.placed_length(&placed, prefix).map(|length| (placed, length))).collect()
    }

    /// Folds the lengths `module`, the module of the frame `frame`, reads through its instances: the frame's bindings hold them.
    pub(in crate::elaboration::structure) fn hold_placed_lengths(&mut self, frame: usize, module: DeclarationId) {
        if self.state.types.placed_terms(module).is_empty() {
            return;
        }
        let prefix = self.state.structure.frames[frame].prefix.clone();
        let lengths = self.placed_lengths(module, &prefix);
        if frame == 0 {
            self.state.structure.body_keys.hold_placed(lengths.clone());
        }
        self.state.structure.frames[frame].placed = lengths;
    }

    /// [`hold_instance_items`](Self::hold_instance_items) and [`hold_placed_lengths`](Self::hold_placed_lengths) of the reach frame `frame`, whose generation is not the one being unrolled.
    pub(super) fn hold_reached_lengths(&mut self, frame: usize, module: DeclarationId) {
        if !self.state.types.placed_terms(module).is_empty() || !self.state.types.instance_reads(module).is_empty() {
            self.with_generation_of(frame, module, |this| {
                this.hold_instance_items(frame, module);
                this.hold_placed_lengths(frame, module);
            });
        }
    }

    /// The value of `placed` in the module being read, whose instances are named under `prefix`.
    fn placed_length(&mut self, placed: &PlacedTerm, prefix: &str) -> Option<PlacedLength> {
        let instances = self.named_instances(placed.placement(), prefix);
        let mut found: Option<PlacedLength> = None;
        for instance in &instances {
            let read = match placed.term() {
                // a length the placed module reads through an instance of its own (`p.x` of `let x = c.t;`)
                ConstTerm::Placed(inner) => {
                    let (params, below) = (self.params_with_instances(instance), format!("{}.", instance.path));
                    self.with_generation_under(&params, &instance.substitution, instance.module, |this| this.placed_length(inner, &below))?
                }
                term => {
                    let params = self.params_with_instances(instance);
                    PlacedLength::One(self.functions().term_under(term, &params, &instance.substitution)?)
                }
            };
            match found {
                Some(length) if length != read => return Some(PlacedLength::Several),
                _ => found = Some(read),
            }
        }
        found
    }

    /// The instances `receiver` names, those of the module being read under `prefix`: the placement a `let` binds, or an item of an
    /// instance that is one (`p.c0`), at any depth. An index that does not fold here names each of them.
    pub(super) fn named_instances(&mut self, receiver: BodyExpressionId, prefix: &str) -> Vec<PlacedInstanceReading> {
        let mut at = self.state.design.inside_parentheses(receiver);
        let mut indexes = Vec::new();
        while let BodyExpressionKind::Index { expression, index } = self.state.design.expression_node(at).kind.clone() {
            indexes.push(self.known_ordinal(index));
            at = self.state.design.inside_parentheses(expression);
        }
        indexes.reverse();
        match self.state.design.expression_node(at).kind.clone() {
            BodyExpressionKind::Field { expression, name, resolution } => {
                let parents = self.named_instances(expression, prefix);
                parents.iter().flat_map(|parent| self.instances_below(parent, (&name.text, resolution), &indexes)).collect()
            }
            BodyExpressionKind::Path(path) => match self.state.design.path_node(path).segments.last().map(|segment| segment.resolution) {
                Some(PomResolution::Declaration(binding)) => self.instances_of(binding, &indexes, prefix),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// The instances the item `name` of the instance `parent` is, `resolution` what the check found it to be: one placed through a
    /// template is known by its name alone (§8.4.8).
    fn instances_below(&mut self, parent: &PlacedInstanceReading, (name, resolution): (&str, PomResolution), indexes: &[Option<u64>]) -> Vec<PlacedInstanceReading> {
        let binding = match resolution {
            PomResolution::Declaration(binding) => Some(binding),
            _ => self.visible_item(parent.module, name),
        };
        let Some(binding) = binding else { return Vec::new() };
        let (params, prefix) = (self.params_with_instances(parent), format!("{}.", parent.path));
        let below = self.with_generation_under(&params, &parent.substitution, parent.module, |this| this.instances_of(binding, indexes, &prefix));
        below.into_iter().map(|instance| instance.below(parent)).collect()
    }

    /// The ordinal `index` folds to over the params of the body, when it does.
    fn known_ordinal(&mut self, index: BodyExpressionId) -> Option<u64> {
        let params = self.state.structure.body_keys.clone();
        match self.state.constants.value(index, &params) {
            Ok(piperine_ir::TypeConstant::Integer(ordinal)) => u64::try_from(ordinal).ok(),
            _ => None,
        }
    }

    /// The instances of the placement the `let` binding `binding` of the module being read is, one for each iteration `ordinals` names
    /// (the outermost `for` first, `None` for any), its path under `prefix`.
    fn instances_of(&mut self, binding: DeclarationId, ordinals: &[Option<u64>], prefix: &str) -> Vec<PlacedInstanceReading> {
        let Some(call) = self.body_let_value(binding).map(|value| self.state.design.inside_parentheses(value)) else { return Vec::new() };
        let name = self.state.design.declaration_data(binding).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let owner = self.state.design.expression_node(call).owner;
        let iterations = self.state.structure.generated.of(owner).cloned().unwrap_or_else(|| vec![Iteration::default()]);
        let mut instances = Vec::new();
        for iteration in iterations {
            let held = self.iteration_ordinals(owner, &iteration);
            if ordinals.iter().zip(&held).all(|(named, held)| named.is_none_or(|named| named == *held)) {
                let key = PlacementKey { call, iteration: held };
                let path = format!("{prefix}{name}{}", key.subscripts());
                instances.extend(self.instance_reading(key, &iteration, path));
            }
        }
        instances
    }

    /// What the placement `call`, the instance at `path`, gives in the iteration `iteration` of its generation, a value the host gives
    /// before the run included. `None` when no module is placed there.
    fn instance_reading(&mut self, PlacementKey { call, iteration: ordinals }: PlacementKey, iteration: &Iteration, path: String) -> Option<PlacedInstanceReading> {
        let mut keys = self.state.structure.body_keys.clone();
        self.bind_iteration(&mut keys, iteration);
        let module = self.placed_module(call, &keys)?;
        let mut scope = ElaboratorScope::new(self.state.design.declaration_data(self.state.design.expression_node(call).owner).file);
        scope.values.keys = keys;
        self.bind_iteration(&mut scope.values.unrolled, iteration);
        let substitution = if self.is_generic_module(module) {
            let instance = self.placement_instance(&scope, call, module)?;
            self.instance_substitution(instance.item, &instance.arguments)
        } else {
            self.state.constants.substitution().clone()
        };
        let host = self.host_path(&path);
        let folded = self.reach_frame_params(&scope, call, module, &substitution, host.as_deref())?;
        let mut params = Bindings::new();
        for (param, value) in folded.values {
            self.bind_param(&mut params, param, value);
        }
        Some(PlacedInstanceReading { path, ordinals, module, params, defaulted: folded.defaulted, unfolded: folded.unfolded, substitution })
    }
}
