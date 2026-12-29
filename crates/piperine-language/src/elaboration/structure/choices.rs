//! The reduction of a condition that chooses structure (`evaluation/conditional.rs`): the arm a `const` condition takes,
//! and the placements of the arms it does not take, which place no instance (§8.3.14). A condition that reads anything but
//! constants and the params `bindings` holds reduces nothing.
//!
//! The arms of a `match` are tried as the evaluator tries them, a guard and a pattern that tests a part included
//! (`ConstEval::taken_arm`), and an `if let` as the `match` of one pattern it is. The names the pattern of the taken arm binds are
//! constants of that arm: its placements and its code read what they hold ([`ReducedArm`]), the condition of a choice inside it too.

use super::chosen_arms::Evaluating;
use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::TypeConstant;

use super::structural::StructuralParamReads;
use super::function_reads::{FunctionReads, ReadStep};
use super::StructureLowering;
use crate::elaboration::constants::{ArmValue, Bindings, ConstTree};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::evaluation::ConditionalPosition;
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId};
use crate::types::CheckedType;

/// The arm a condition known at elaboration takes.
#[derive(Default)]
pub(in crate::elaboration) struct ReducedArm {
    /// Its position among the arms (`ConditionalPosition::arms`). An `if` with no `else` whose condition is false takes position 1,
    /// which holds no arm.
    pub(in crate::elaboration) position: usize,
    /// The names its pattern binds, each with its constant.
    pub(in crate::elaboration) names: Bindings,
    /// The text of each of them that is a `str`.
    texts: BTreeMap<DeclarationId, String>,
}

/// What a scope held before it entered a taken arm.
pub(in crate::elaboration) struct OutsideArm {
    /// The constants its names stood for.
    unrolled: Bindings,
    /// The texts its names stood for.
    texts: BTreeMap<DeclarationId, String>,
}

impl ReducedArm {
    /// The arm at `position`, whose pattern binds no name.
    pub(in crate::elaboration) fn at(position: usize) -> ReducedArm {
        ReducedArm { position, ..ReducedArm::default() }
    }

    /// The names of the arm bound in `scope`, for the code of the arm; what `scope` held before, for [`OutsideArm::restore`].
    pub(in crate::elaboration) fn enter(self, scope: &mut ElaboratorScope) -> OutsideArm {
        let outside = OutsideArm { unrolled: scope.values.unrolled.clone(), texts: scope.digital.texts.clone() };
        scope.values.unrolled = scope.values.unrolled.overlaid(&self.names);
        scope.digital.texts.extend(self.texts);
        outside
    }
}

impl OutsideArm {
    /// Gives `scope` back what it held.
    pub(in crate::elaboration) fn restore(self, scope: &mut ElaboratorScope) {
        scope.values.unrolled = self.unrolled;
        scope.digital.texts = self.texts;
    }
}

/// What the conditions of a module that are known at elaboration leave of its structure.
#[derive(Default)]
pub(in crate::elaboration) struct ReducedChoices {
    /// The placements in the arms not taken.
    pub(in crate::elaboration) pruned: BTreeSet<BodyExpressionId>,
    /// The names the patterns of the taken arms bind, each with its constant.
    pub(in crate::elaboration) names: Bindings,
}

impl StructureLowering<'_, '_, '_> {
    /// The arm that the condition of `choice` takes over `bindings`, where an arm of it makes structure.
    pub(in crate::elaboration) fn reduced_arm(&mut self, bindings: &Bindings, choice: BodyExpressionId) -> Option<ReducedArm> {
        if !ConditionalPosition::new(self.state.design, self.state.types).makes_structure(choice) && !self.chooses_by_held_param(choice) {
            return None;
        }
        let matched = match &self.state.design.expression_node(choice).kind {
            BodyExpressionKind::Match { scrutinee, .. } => Some(*scrutinee),
            BodyExpressionKind::If { condition, .. } => match self.state.design.expression_node(*condition).kind {
                BodyExpressionKind::Let { expression, .. } => Some(expression),
                _ => None,
            },
            _ => None,
        };
        // what an optional node chooses binds names of nodes, which are no constants (`analog/optional_nodes.rs`)
        if matched.is_some_and(|matched| self.holds_optional_node(self.typed(matched).as_ref())) {
            return None;
        }
        match self.state.design.expression_node(choice).kind.clone() {
            BodyExpressionKind::If { condition, .. } => match self.state.design.expression_node(condition).kind {
                BodyExpressionKind::Let { pattern, expression } => {
                    let alone = if self.state.design.reads_the_variant_alone(pattern) { vec![ReadStep::Variant] } else { Vec::new() };
                    if !self.reads_known(bindings, (expression, &alone)) {
                        return None;
                    }
                    let taken = self.state.constants.past_unbound(|constants| constants.taken_let(pattern, expression, bindings))?;
                    Some(self.arm_with_names(expression, taken.position, taken.names))
                }
                _ => match self.constant_of(bindings, condition)? {
                    TypeConstant::Bool(holds) => Some(ReducedArm::at(usize::from(!holds))),
                    _ => None,
                },
            },
            BodyExpressionKind::Match { scrutinee, arms } => {
                let part = FunctionReads::new(self.state.design, self.state.types).scrutinee_part(&arms);
                if !self.reads_known(bindings, (scrutinee, &part)) {
                    return None;
                }
                let taken = self.state.constants.past_unbound(|constants| constants.taken_arm(scrutinee, &arms, bindings))?;
                Some(self.arm_with_names(scrutinee, taken.position, taken.names))
            }
            _ => None,
        }
    }

    /// Whether the `match` or the `if let` `choice` matches a param that holds a template or a `str` in a part, or a part of one: a value
    /// of the elaboration, which no run holds to match.
    fn chooses_by_held_param(&self, choice: BodyExpressionId) -> bool {
        let matched = match &self.state.design.expression_node(choice).kind {
            BodyExpressionKind::If { condition, .. } => match &self.state.design.expression_node(*condition).kind {
                BodyExpressionKind::Let { expression, .. } => *expression,
                _ => return false,
            },
            BodyExpressionKind::Match { scrutinee, .. } => *scrutinee,
            _ => return false,
        };
        self.is_part_of_held_param(matched)
    }

    /// The arm at `position` with what the `names` of its pattern hold as constants, `at` the expression matched. A name whose value
    /// has no constant form is left out, so a read of it is refused by name.
    pub(in crate::elaboration) fn arm_with_names(&mut self, at: BodyExpressionId, position: usize, names: Vec<(DeclarationId, ArmValue)>) -> ReducedArm {
        let mut arm = ReducedArm::at(position);
        for (name, value) in names {
            if let ArmValue::Text(text) = &value {
                arm.texts.insert(name, text.to_string());
            }
            if let Some(constant) = self.constant_of_name(at, name, value) {
                self.bind_param(&mut arm.names, name, constant);
            }
        }
        arm
    }

    /// The constant that stands for `value`, what the name `name` of a pattern holds, `at` the expression matched: a `str` as the index
    /// of its text, a composite as an entry of the IR's arena. `None` for a value with no constant form.
    pub(super) fn constant_of_name(&mut self, at: BodyExpressionId, name: DeclarationId, value: ArmValue) -> Option<TypeConstant> {
        let tree = match value {
            ArmValue::Text(text) => return Some(self.intern_text(&text)),
            ArmValue::Constant(tree) => tree,
        };
        let held = self.typed_local(name);
        match (tree, held) {
            (ConstTree::Scalar(value), held) if !matches!(held, Some(CheckedType::Enum(_))) => Some(value),
            // a value with a template or a `str` in a part is a constant of the elaboration (`templates.rs`)
            (tree, Some(held)) if self.is_held_type(&held) => {
                let tree = self.with_interned_texts(&tree);
                Some(self.held_constant(tree))
            }
            (tree, held) => {
                let ty = held.and_then(|held| self.value_type(&held))?;
                self.values().import_tree(at, &tree, &ty).ok()
            }
        }
    }

    /// [`Self::reduced_arm`] over what the frame of `scope` holds, its params and the loop variables an unrolling bound.
    pub(in crate::elaboration) fn reduced_arm_of(&mut self, scope: &ElaboratorScope, choice: BodyExpressionId) -> Option<ReducedArm> {
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        self.reduced_arm(&bindings, choice)
    }

    /// What the conditions of `module` reduced over `bindings` leave: the placements that sit in an arm not taken, and the names the
    /// arms taken bind. A condition inside a taken arm that reads one of those names is reduced over it, however deep.
    pub(in crate::elaboration) fn reduced_choices(&mut self, module: DeclarationId, bindings: &Bindings) -> ReducedChoices {
        let mut reduced = ReducedChoices::default();
        let mut open = self.structural_choices(module);
        loop {
            let known = bindings.overlaid(&reduced.names);
            let before = open.len();
            let mut later = Vec::new();
            for choice in open {
                let Some(taken) = self.reduced_arm(&known, choice) else {
                    later.push(choice);
                    continue;
                };
                let position = ConditionalPosition::new(self.state.design, self.state.types);
                for (at, arm) in position.arms(choice).iter().enumerate() {
                    if at != taken.position {
                        reduced.pruned.extend(position.placements(arm));
                    }
                }
                reduced.names = reduced.names.overlaid(&taken.names);
            }
            if later.is_empty() || later.len() == before {
                return reduced;
            }
            open = later;
        }
    }

    /// The `if`s and `match`es of `module` that have an arm that makes structure, found once.
    fn structural_choices(&mut self, module: DeclarationId) -> Vec<BodyExpressionId> {
        if let Some(known) = self.state.structure.structural_choices.get(&module) {
            return known.clone();
        }
        let expressions = self.module_expressions(module);
        let position = ConditionalPosition::new(self.state.design, self.state.types);
        let found: Vec<BodyExpressionId> = expressions.into_iter().filter(|expression| position.makes_structure(*expression)).collect();
        self.state.structure.structural_choices.insert(module, found.clone());
        found
    }

    /// The value of `expression` over `bindings`, when it reads only constants and params `bindings` holds.
    fn constant_of(&mut self, bindings: &Bindings, expression: BodyExpressionId) -> Option<TypeConstant> {
        if !self.reads_known(bindings, (expression, &[])) {
            return None;
        }
        self.state.constants.past_unbound(|constants| constants.value(expression, bindings)).ok()
    }

    /// Whether the part `part` of `expression` reads only constants, and parts of params and names of taken arms `bindings`
    /// holds.
    pub(super) fn reads_known(&mut self, bindings: &Bindings, (expression, part): (BodyExpressionId, &[ReadStep])) -> bool {
        let state = &mut self.state;
        let decisions = Evaluating::new(&mut state.constants);
        let read = StructuralParamReads::new(state.design, state.types).knowing(bindings).choosing(&decisions, bindings).of_part(expression, part);
        read.is_some_and(|read| read.are_known_to(bindings))
    }
}
