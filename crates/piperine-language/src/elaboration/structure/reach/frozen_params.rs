//! The params of a child a read of its items took the value of while the design was elaborated (§8.2.8): a reach frame holds a
//! literal or a default param as a constant, so a host's later write of it reaches the child and not the read. The IR lists
//! them for the body that reads, and the host refuses that write; a host's run param reaches the read through the fold, where
//! the reader is the top, and an `analog` `let` read below it is computed by the child (`published_lets.rs`).

use std::collections::BTreeSet;

use crate::elaboration::structure::StructureLowering;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyWalk, DeclarationId, DeclarationKind, PomResolution};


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
        let named: BTreeSet<DeclarationId> = inside.into_iter().filter_map(|expression| self.declaration_named_by(expression)).collect();
        for item in named {
            let params = self.params_an_item_depends_on(item);
            self.freeze_params(frame, params);
        }
    }

    /// Lists those of `params` that the reach frame `frame` holds as constants among the ones the body took.
    fn freeze_params(&mut self, frame: usize, params: BTreeSet<DeclarationId>) {
        let instance = self.state.structure.frames[frame].prefix.trim_end_matches('.').to_string();
        for param in params {
            if !self.state.structure.frames[frame].params.contains_key(&param) {
                continue;
            }
            let name = self.state.design.declaration_data(param).name.as_ref().map_or_else(String::new, |name| name.text.clone());
            let frozen = piperine_ir::FrozenParam { instance: instance.clone(), param: name };
            if !self.state.digital.structure.frozen_params.contains(&frozen) {
                self.state.digital.structure.frozen_params.push(frozen);
            }
        }
    }

    /// Whether the host gives before the run a value to a param the `analog` `let` `binding` of the child of the reach frame `frame` is made
    /// from, which that frame does not hold: any one below the top, whose readers share a body, and a leaf of one.
    pub(super) fn is_made_from_a_run_param(&mut self, frame: usize, binding: DeclarationId) -> bool {
        if !self.state.structure.frames[frame].is_reached() {
            return false;
        }
        let of_the_top = self.host_path(&self.state.structure.frames[frame].prefix).is_some();
        let params = self.params_an_item_depends_on(binding);
        params.into_iter().any(|param| self.state.design.declaration_data(param).name.as_ref().is_some_and(|name| self.state.overrides.may_give(&name.text, of_the_top)))
    }

    /// The instance path of the child whose reach frame has the prefix `prefix`, when the body being lowered is the top's, the
    /// one body whose instance path is known.
    pub(in crate::elaboration) fn host_path(&self, prefix: &str) -> Option<String> {
        let top = *self.state.types.reached().first()?;
        let lowering = self.state.structure.lowering.as_ref()?;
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
                pending.extend(inside.into_iter().filter_map(|expression| self.declaration_named_by(expression)));
            }
        }
        params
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

    /// The param or binding the path `expression` names.
    fn declaration_named_by(&self, expression: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(expression).kind else { return None };
        let PomResolution::Declaration(declaration) = self.state.design.path_node(*path).segments.last()?.resolution else { return None };
        matches!(self.state.design.declaration_data(declaration).kind, DeclarationKind::Param(_) | DeclarationKind::Binding(_)).then_some(declaration)
    }
}
