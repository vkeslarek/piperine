//! The lengths a module reads through the instances it places (`n` of `t: [f64; n]` in `c.t`, §8.2.8), folded before its body is
//! lowered: each under the params and the generic arguments its placement gives, whatever module it is of, the one that reads it
//! included. A placement in generation is one instance per iteration, and a read of any of them has one length only when they agree.

use crate::elaboration::constants::{Bindings, GivenParams, PlacedLength, PlacedLengths};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::structure::StructureLowering;
use crate::elaboration::structure::generation::Iteration;
use crate::elaboration::structure::templates::TemplateValue;
use crate::pom::{BodyArgument, BodyExpressionId, BodyExpressionKind, BodyFieldInitializer, DeclarationId, PomResolution};
use crate::types::{ConstTerm, PlacedTerm, Substitution};

/// What the params and the generic arguments of one instance stand for.
struct InstanceReading {
    /// The module placed.
    module: DeclarationId,
    /// The value of each param that folds.
    params: Bindings,
    /// The generic arguments.
    substitution: Substitution,
}

impl StructureLowering<'_, '_, '_> {
    /// Folds the lengths wanted of what a placement gives, its block `fields` and its `arguments`, or of the arguments alone when it goes
    /// through the template `through`: the frame being lowered knows them while it folds and lowers those values. `substitution` is
    /// that of the module placed, `caller` what the caller's names stand for.
    pub(in crate::elaboration::structure) fn hold_wanted_lengths(&mut self, (fields, arguments): (&[BodyFieldInitializer], &[BodyArgument]), through: Option<&TemplateValue>, substitution: &Substitution, caller: &Bindings) -> PlacedLengths {
        let values = fields.iter().map(|field| field.value).chain(arguments.iter().map(|argument| argument.value));
        if values.clone().all(|value| self.state.types.given_terms(value).is_empty()) {
            return PlacedLengths::new();
        }
        // a template that does not fold has its own diagnostic
        let known = through.and_then(|template| self.state.constants.template_bindings(template).ok()).unwrap_or_default();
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

    /// The value of each length `module`, whose body is being lowered, reads through an instance; none for an instance of an arm the
    /// elaboration does not take.
    pub(in crate::elaboration::structure) fn placed_lengths(&mut self, module: DeclarationId) -> PlacedLengths {
        let terms = self.state.types.placed_terms(module).to_vec();
        terms.into_iter().filter_map(|placed| self.placed_length(&placed).map(|length| (placed, length))).collect()
    }

    /// Folds the lengths `module`, the module of the frame `frame`, reads through its instances: the frame's bindings hold them.
    pub(in crate::elaboration::structure) fn hold_placed_lengths(&mut self, frame: usize, module: DeclarationId) {
        if self.state.types.placed_terms(module).is_empty() {
            return;
        }
        let lengths = self.placed_lengths(module);
        if frame == 0 {
            self.state.structure.body_keys.hold_placed(lengths.clone());
        }
        self.state.structure.frames[frame].placed = lengths;
    }

    /// [`hold_placed_lengths`](Self::hold_placed_lengths) of the reach frame `frame`, whose generation is not the one being unrolled.
    pub(super) fn hold_reached_lengths(&mut self, frame: usize, module: DeclarationId) {
        if !self.state.types.placed_terms(module).is_empty() {
            self.with_generation_of(frame, module, |this, _| this.hold_placed_lengths(frame, module));
        }
    }

    /// The value of `placed` in the body being lowered.
    fn placed_length(&mut self, placed: &PlacedTerm) -> Option<PlacedLength> {
        let instances = self.named_instances(placed.placement());
        let mut found: Option<PlacedLength> = None;
        for instance in &instances {
            let read = match placed.term() {
                // a length the placed module reads through an instance of its own (`p.x` of `let x = c.t;`)
                ConstTerm::Placed(inner) => self.with_generation_under(&instance.params, &instance.substitution, instance.module, |this| this.placed_length(inner))?,
                term => PlacedLength::One(self.functions().term_under(term, &instance.params, &instance.substitution)?),
            };
            match found {
                Some(length) if length != read => return Some(PlacedLength::Several),
                _ => found = Some(read),
            }
        }
        found
    }

    /// The instances `receiver` names: the placement a `let` binds, or an item of an instance that is one (`p.c0`), at any depth. An
    /// index that does not fold here names each of them.
    fn named_instances(&mut self, receiver: BodyExpressionId) -> Vec<InstanceReading> {
        let mut at = self.peel_parentheses(receiver);
        let mut indexes = Vec::new();
        while let BodyExpressionKind::Index { expression, index } = self.state.design.expression_node(at).kind.clone() {
            indexes.push(self.known_ordinal(index));
            at = self.peel_parentheses(expression);
        }
        indexes.reverse();
        match self.state.design.expression_node(at).kind.clone() {
            BodyExpressionKind::Field { expression, resolution: PomResolution::Declaration(binding), .. } => {
                let parents = self.named_instances(expression);
                parents.iter().flat_map(|parent| self.with_generation_under(&parent.params, &parent.substitution, parent.module, |this| this.instances_of(binding, &indexes))).collect()
            }
            BodyExpressionKind::Path(path) => match self.state.design.path_node(path).segments.last().map(|segment| segment.resolution) {
                Some(PomResolution::Declaration(binding)) => self.instances_of(binding, &indexes),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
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
    /// (the outermost `for` first, `None` for any).
    fn instances_of(&mut self, binding: DeclarationId, ordinals: &[Option<u64>]) -> Vec<InstanceReading> {
        let Some(call) = self.body_let_value(binding).map(|value| self.peel_parentheses(value)) else { return Vec::new() };
        let owner = self.state.design.expression_node(call).owner;
        let iterations = self.state.structure.generated.of(owner).cloned().unwrap_or_else(|| vec![Iteration::default()]);
        let mut instances = Vec::new();
        for iteration in iterations {
            let held = self.iteration_ordinals(owner, &iteration);
            if ordinals.iter().zip(held).all(|(named, held)| named.is_none_or(|named| named == held)) {
                instances.extend(self.instance_reading(call, &iteration));
            }
        }
        instances
    }

    /// What the placement `call` gives in the iteration `iteration` of its generation. `None` when no module is placed there.
    fn instance_reading(&mut self, call: BodyExpressionId, iteration: &Iteration) -> Option<InstanceReading> {
        let mut keys = self.state.structure.body_keys.clone();
        for (variable, value) in &iteration.values {
            keys.bind(*variable, piperine_ir::TypeConstant::Integer(*value));
        }
        let module = self.placed_module(call, &keys)?;
        let mut scope = ElaboratorScope::new(self.state.design.declaration_data(self.state.design.expression_node(call).owner).file);
        scope.values.keys = keys;
        let substitution = if self.is_generic_module(module) {
            let instance = self.placement_instance(&scope, call, module)?;
            self.instance_substitution(instance.item, &instance.arguments)
        } else {
            self.state.constants.substitution().clone()
        };
        let folded = self.reach_frame_params(&scope, call, module, &substitution, None)?;
        let mut params = Bindings::new();
        for (param, value) in folded.values {
            self.bind_param(&mut params, param, value);
        }
        Some(InstanceReading { module, params, substitution })
    }
}
