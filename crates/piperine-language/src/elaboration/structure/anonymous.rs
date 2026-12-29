//! The path component of each instance (§21 rules 1 to 3): the `let` that places it, or its position as written among the
//! placements with no `let` whose head has the same name. Both are read from the source alone, so an instance keeps its path whatever
//! the values of the params and whatever an arm not taken prunes.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::InstancePathComponent;

use super::anonymous_heads::PlacementHead;
use super::StructureLowering;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyPatternKind, BodyStatementKind, BodyWalk, CallClass, DeclarationId, DeclarationKind, Design, PatternId};
use crate::types::Types;

/// The component of each placement of a module as its source writes it, the indexes of the loops around it aside.
#[derive(Debug, Clone, Default)]
pub(super) struct WrittenPlacements {
    components: BTreeMap<BodyExpressionId, InstancePathComponent>,
}

impl WrittenPlacements {
    /// The component of each placement `module` writes: those of its body first, then those of each behavior block in file order.
    fn of(design: &Design, types: &Types<'_>, module: DeclarationId) -> WrittenPlacements {
        let DeclarationKind::Module(data) = &design.declaration_data(module).kind else { return WrittenPlacements::default() };
        let mut blocks: BTreeMap<BodyExpressionId, usize> = BTreeMap::new();
        let mut lets = BTreeMap::new();
        let block_position = |block: DeclarationId| data.behaviors.iter().position(|written| *written == block).map_or(0, |position| position + 1);
        let instances = types.instances_of(module);
        for call in &instances {
            if let Some(block) = Self::block_around(design, *call) {
                blocks.insert(*call, block_position(block));
            }
        }
        if !blocks.is_empty() {
            for block in &data.behaviors {
                Self::block_lets(design, *block, &mut lets);
            }
        }
        let placed = instances.into_iter().filter(|call| Self::places_a_module(design, *call));
        let mut written: Vec<(usize, usize, BodyExpressionId)> = placed.map(|call| (blocks.get(&call).copied().unwrap_or(0), design.expression_node(call).span.start, call)).collect();
        written.sort_unstable();
        // a `let` of a block names its instance unless an item of the body, or an instance placed before it, has the name (§21 rule 3)
        let mut taken = if lets.is_empty() { BTreeSet::new() } else { Self::body_names(design, module) };
        let mut positions: BTreeMap<String, u32> = BTreeMap::new();
        let mut components = BTreeMap::new();
        for (block, _, call) in written {
            let name = match block {
                0 => Self::body_let(design, call),
                _ => lets.get(&call).and_then(|pattern| Self::identifier(design, *pattern)).filter(|name| taken.insert((*name).to_string())),
            };
            let component = match name {
                Some(name) => InstancePathComponent::Named { name: name.to_string(), loops: Vec::new() },
                None => {
                    let module = PlacementHead::of(design, types, call).name(design);
                    let next = positions.entry(module.clone()).or_insert(0);
                    let ordinal = *next;
                    *next += 1;
                    InstancePathComponent::Anonymous { module, ordinal, loops: Vec::new() }
                }
            };
            components.insert(call, component);
        }
        WrittenPlacements { components }
    }

    /// Whether the call `call` places a module that a design holds: a primitive the simulator provides (`ddt`) is no instance.
    fn places_a_module(design: &Design, call: BodyExpressionId) -> bool {
        !matches!(design.expression_node(call).kind, BodyExpressionKind::Call { class: CallClass::Instance { module: None, via: None }, .. })
    }

    /// The behavior block `call` is written in; `None` for a placement of a module body.
    pub(super) fn block_around(design: &Design, call: BodyExpressionId) -> Option<DeclarationId> {
        let mut at = Some(design.expression_node(call).owner);
        while let Some(declaration) = at {
            match design.declaration_data(declaration).kind {
                DeclarationKind::Behavior(_) => return Some(declaration),
                DeclarationKind::Module(_) => return None,
                _ => at = design.declaration_data(declaration).parent,
            }
        }
        None
    }

    /// The names of the items `module` declares.
    fn body_names(design: &Design, module: DeclarationId) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        let mut pending = design.declaration_data(module).children.clone();
        while let Some(declaration) = pending.pop() {
            let data = design.declaration_data(declaration);
            if matches!(data.kind, DeclarationKind::Behavior(_)) {
                continue;
            }
            names.extend(data.name.as_ref().map(|name| name.text.to_string()));
            pending.extend(&data.children);
        }
        names
    }

    /// The name of the `let` of a module body whose whole value is `call`, parentheses aside.
    fn body_let(design: &Design, call: BodyExpressionId) -> Option<&str> {
        match &design.declaration_data(design.expression_node(call).owner).kind {
            DeclarationKind::Let(written) if design.inside_parentheses(written.value) == call => Self::identifier(design, written.pattern),
            _ => None,
        }
    }

    /// The pattern of each `let` statement of the behavior `block`, by the call that is its whole value, parentheses aside.
    fn block_lets(design: &Design, block: DeclarationId, lets: &mut BTreeMap<BodyExpressionId, PatternId>) {
        let DeclarationKind::Behavior(behavior) = &design.declaration_data(block).kind else { return };
        for statement in BodyWalk::new(design).nested_statements(&behavior.body) {
            if let BodyStatementKind::Let { pattern, initial_value: Some(value), .. } = &design.statement_node(statement).kind {
                lets.insert(design.inside_parentheses(*value), *pattern);
            }
        }
    }

    /// The name `pattern` binds when it is one identifier.
    fn identifier(design: &Design, pattern: PatternId) -> Option<&str> {
        match &design.pattern_node(pattern).kind {
            BodyPatternKind::Identifier { name, sub: None, .. } => Some(name.text.as_str()),
            _ => None,
        }
    }
}

impl StructureLowering<'_, '_, '_> {
    /// The placement of `module` whose component, the indexes of the loops around it aside, is `component` (`gate`, `init#[0]`).
    pub(super) fn placement_named(&mut self, module: DeclarationId, component: &str) -> Option<BodyExpressionId> {
        let design = self.state.design;
        let types = self.state.types;
        let written = self.state.structure.written_placements.entry(module).or_insert_with(|| WrittenPlacements::of(design, types, module));
        written.components.iter().find(|(_, named)| named.to_string() == component).map(|(call, _)| *call)
    }

    /// The name of the instance the placement `call` of `module` makes in the instance of `module`, `loops` the index in each loop
    /// unrolled around it, outermost first.
    pub(super) fn instance_name(&mut self, module: DeclarationId, call: BodyExpressionId, loops: Vec<u64>) -> String {
        let design = self.state.design;
        let types = self.state.types;
        let written = self.state.structure.written_placements.entry(module).or_insert_with(|| WrittenPlacements::of(design, types, module));
        match written.components.get(&call).cloned() {
            Some(component) => component.within(loops).to_string(),
            None => {
                self.internal_error("a placement its module does not list reached elaboration");
                String::new()
            }
        }
    }
}
