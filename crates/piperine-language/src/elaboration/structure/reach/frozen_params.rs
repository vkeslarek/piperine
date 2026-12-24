//! The params of a child a read of its items took the value of while the design was elaborated (§8.2.8): a reach frame holds a
//! literal or a default param as a constant, so a host's later write of it reaches the child and not the read. The IR lists
//! them for the body that reads, and the host refuses that write. A host's run param reaches the read through the fold, which needs
//! the path of the reader: the top has one, and an instance below it that reads such a param has a body of its own (`BodyKey::host`).
//! A param at its default was computed from the params the default reads, so those are listed with it (§8.1.16): a write of one
//! recomputes the default in the child and not in the read.

use std::collections::BTreeSet;

use crate::elaboration::structure::StructureLowering;
use crate::msl::Diagnostic;
use crate::pom::{BodyExpressionId, BodyWalk, DeclarationId, DeclarationKind, PomResolution};

use super::placed_lengths::PlacedInstanceReading;

impl StructureLowering<'_, '_, '_> {
    /// Records the params of the child of the reach frame `frame` that the value of its item `item` depends on and that the
    /// frame holds as constants.
    pub(in crate::elaboration) fn record_frozen_params(&mut self, frame: usize, item: DeclarationId) {
        // a published `let` is computed by the child, under its own params
        if !self.state.structure.frames[frame].is_reached() || self.state.structure.nested_demands.publishes(item) {
            return;
        }
        let params = self.params_an_item_depends_on(item);
        self.freeze_params(frame, params);
    }

    /// Records the params of the child of the reach frame `frame` that `expressions`, of its `analog` code lowered in the reader for a
    /// derivative, are made from and that the frame holds as constants.
    pub(super) fn record_params_read_by(&mut self, frame: usize, expressions: &[BodyExpressionId]) {
        let mut inside = Vec::new();
        for root in expressions {
            BodyWalk::new(self.state.design).descendants_depth_first(*root, &mut inside);
        }
        let named: BTreeSet<DeclarationId> = self.params_and_lets_named_in(inside).into_iter().collect();
        for item in named {
            let params = self.params_an_item_depends_on(item);
            self.freeze_params(frame, params);
        }
    }

    /// Lists those of `params` that the reach frame `frame` holds as constants among the ones the body took.
    fn freeze_params(&mut self, frame: usize, params: BTreeSet<DeclarationId>) {
        if !self.state.structure.frames[frame].is_reached() {
            return;
        }
        let instance = self.state.structure.frames[frame].prefix.trim_end_matches('.').to_string();
        let mut pending: Vec<DeclarationId> = params.into_iter().collect();
        let mut next = 0;
        while let Some(param) = pending.get(next).copied() {
            next += 1;
            if !self.state.structure.frames[frame].params.contains_key(&param) {
                continue;
            }
            if self.list_frozen_param(&instance, param) {
                self.refuse_unread_leaves(frame, param);
                self.freeze_what_gives(frame, param);
                if self.state.structure.frames[frame].defaulted_params.contains(&param) {
                    pending.extend(self.params_its_default_reads(param));
                }
            }
        }
    }

    /// Lists the param `param` of the instance at `path` among those the body took; whether it was not there yet.
    fn list_frozen_param(&mut self, path: &str, param: DeclarationId) -> bool {
        let name = self.state.design.declaration_data(param).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let frozen = piperine_ir::FrozenParam { instance: path.to_string(), param: name };
        let is_new = !self.state.digital.structure.frozen_params.contains(&frozen);
        if is_new {
            self.state.digital.structure.frozen_params.push(frozen);
        }
        is_new
    }

    /// Lists the params of `instance` the constant its item `item` is was computed from.
    pub(super) fn freeze_params_of_the_instance(&mut self, instance: &PlacedInstanceReading, item: DeclarationId) {
        let mut pending: Vec<DeclarationId> = self.params_an_item_depends_on(item).into_iter().collect();
        let mut next = 0;
        while let Some(param) = pending.get(next).copied() {
            next += 1;
            if instance.params.get(param).is_some() && self.list_frozen_param(&instance.path, param) && instance.defaulted.contains(&param) {
                pending.extend(self.params_its_default_reads(param));
            }
        }
    }

    /// The params the default of `param` reads, all of its own module.
    fn params_its_default_reads(&self, param: DeclarationId) -> Vec<DeclarationId> {
        let DeclarationKind::Param(declared) = &self.state.design.declaration_data(param).kind else { return Vec::new() };
        declared.default.map_or_else(Vec::new, |default| self.params_a_fold_reads(default))
    }

    /// `E0802` for a leaf the host gave of the param `param` of the child of the reach frame `frame` that the frame cannot hold.
    fn refuse_unread_leaves(&mut self, frame: usize, param: DeclarationId) {
        // a leaf of a key param is refused where the child is placed (`with_host_leaves`)
        if self.state.structure.keys.is_key(self.state.structure.frames[frame].module, param) {
            return;
        }
        let Some(path) = self.host_path(&self.state.structure.frames[frame].prefix) else { return };
        let Some(value) = self.state.structure.frames[frame].params.get(&param).copied() else { return };
        let data = self.state.design.declaration_data(param);
        let (file, span) = (data.file, data.span);
        let name = data.name.as_ref().map_or_else(String::new, |name| name.text.clone());
        if let Some((leaf, why)) = self.unread_leaf(&path, &name, param, value) {
            let message = format!("`{path}.{name}{leaf}` is read while the design is elaborated and refuses the value the host gave: {why}");
            self.report(file, Diagnostic::new("E0802", message, span, "the value a host gave"));
        }
    }

    /// Lists the params of the instance between the reader and the child of the reach frame `frame` that the value its placement gives
    /// `param` is made from: a write of one reaches the child through its placement, and the read no more than a write of `param`.
    fn freeze_what_gives(&mut self, frame: usize, param: DeclarationId) {
        let Some((placer, call)) = self.state.structure.reach_frames.iter().find(|(_, made)| **made == frame).map(|((placer, key), _)| (*placer, key.call)) else { return };
        if !self.state.structure.frames[placer].is_reached() {
            return;
        }
        let module = self.state.structure.frames[frame].module;
        let given = self.placement_fields(call, module).into_iter().find(|field| field.resolution == PomResolution::Declaration(param)).map(|field| field.value);
        self.record_params_read_by(placer, given.as_slice());
    }

    /// The instance path of the child whose reach frame has the prefix `prefix`, when the body being lowered is of one instance: the
    /// top's, or one lowered for the values the host gives below it.
    pub(in crate::elaboration) fn host_path(&self, prefix: &str) -> Option<String> {
        let top = *self.state.types.reached().first()?;
        let lowering = self.state.structure.lowering.as_ref()?;
        if let Some(path) = &lowering.host {
            return Some(format!("{path}.{}", prefix.trim_end_matches('.')));
        }
        if lowering.module != top || lowering.instance.is_some() {
            return None;
        }
        let name = &self.state.design.declaration_data(top).name.as_ref()?.text;
        Some(format!("{name}.{}", prefix.trim_end_matches('.')))
    }

    /// Every param the value of the item `item` of a module reads, through the `let`s it reads.
    fn params_an_item_depends_on(&mut self, item: DeclarationId) -> BTreeSet<DeclarationId> {
        let sliced = self.state.design.analog_let_block(item);
        let mut params = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut pending = vec![item];
        while let Some(declaration) = pending.pop() {
            if !seen.insert(declaration) {
                continue;
            }
            if matches!(self.state.design.declaration_data(declaration).kind, DeclarationKind::Param(_)) {
                params.insert(declaration);
                continue;
            }
            // the slice of `item` already holds what every other `let` of its block it names is computed by
            if declaration != item && sliced.is_some() && self.state.design.analog_let_block(declaration) == sliced {
                continue;
            }
            for root in self.expressions_that_value(declaration) {
                let mut inside = Vec::new();
                BodyWalk::new(self.state.design).descendants_depth_first(root, &mut inside);
                pending.extend(self.params_and_lets_named_in(inside));
            }
        }
        params
    }

    /// The params and the bindings the paths among `expressions` name.
    fn params_and_lets_named_in(&self, expressions: Vec<BodyExpressionId>) -> Vec<DeclarationId> {
        let design = self.state.design;
        expressions.into_iter().filter_map(|expression| design.path_declaration(expression)).filter(|named| matches!(design.declaration_data(*named).kind, DeclarationKind::Param(_) | DeclarationKind::Binding(_))).collect()
    }

    /// The expressions the value of the `let` `binding` is computed by: the slice of its `analog` block, else the value of a
    /// body `let`, a placement's param block included. None for any other declaration.
    fn expressions_that_value(&mut self, binding: DeclarationId) -> Vec<BodyExpressionId> {
        let design = self.state.design;
        if let Some(block) = design.analog_let_block(binding) {
            return self.state.structure.blocks.slice_of_let(design, block, binding).kept_expressions().to_vec();
        }
        self.body_let_source(binding).into_iter().collect()
    }
}
