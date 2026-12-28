//! The values of the conditions that choose an arm, already computed. What reads which params a module reads (`structural.rs`)
//! asks the same condition over the same bindings once for each thing that reads through it, and evaluating one that reads a
//! local of a body runs the flow of the body down to the read (`flow_reads.rs`). A value is served again only where everything
//! the condition may read is what it was: the generic arguments, every binding, and the params of the frame.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::hash::{Hash, Hasher};

use piperine_ir::TypeConstant;

use crate::pom::{BodyExpressionId, DeclarationId};
use crate::types::Substitution;

use super::{Bindings, ConstEval};

/// What a condition may read besides the design.
struct ChoiceContext {
    /// The generic arguments of the instance.
    substitution: Substitution,
    /// The level counts of the type parameters known by them alone.
    given_levels: BTreeMap<DeclarationId, u32>,
    /// The bindings the condition is evaluated over.
    bindings: Bindings,
    /// The params of the frame, which the lengths of types fold over.
    frame_params: Bindings,
}

impl ChoiceContext {
    /// Whether it is `other` without reading an entry: the same generic arguments over the very same tables.
    fn is(&self, other: &ChoiceContext) -> bool {
        self.bindings.is(&other.bindings) && self.frame_params.is(&other.frame_params) && self.substitution == other.substitution && self.given_levels == other.given_levels
    }

    /// A number that contexts which read the same share. The generic arguments are left to the comparison.
    fn digest(&self) -> u64 {
        let mut state = DefaultHasher::new();
        self.given_levels.hash(&mut state);
        self.bindings.hash_as_read(&mut state);
        self.frame_params.hash_as_read(&mut state);
        state.finish()
    }
}

impl PartialEq for ChoiceContext {
    fn eq(&self, other: &ChoiceContext) -> bool {
        self.substitution == other.substitution && self.given_levels == other.given_levels && self.bindings.reads_as(&other.bindings) && self.frame_params.reads_as(&other.frame_params)
    }
}

/// How many of the contexts asked last are known by the tables they are made of: those of the instance and of the frames open
/// in it.
const ASKED_KEPT: usize = 16;

/// The values of the choosing conditions computed so far.
#[derive(Default)]
pub(super) struct ChoiceMemo {
    /// The contexts that read differently, each once. A value is kept for the place of its context here.
    classes: Vec<ChoiceContext>,
    /// The places in `classes` by [`ChoiceContext::digest`].
    classes_by_hash: HashMap<u64, Vec<usize>>,
    /// The contexts asked last, the newest first, each with its place in `classes`.
    asked: VecDeque<(ChoiceContext, usize)>,
    /// Each value of an expression in a context.
    values: BTreeMap<(BodyExpressionId, usize), Option<TypeConstant>>,
    /// How many values were computed.
    evaluated: usize,
    /// How many times a context was read entry by entry, to hash it or to compare it.
    contexts_read: usize,
}

impl ChoiceMemo {
    /// The place of the class of `context`, a new one when it reads like no context before it. A context made of the tables of
    /// one asked before is not read.
    fn class_of(&mut self, context: ChoiceContext) -> usize {
        if let Some((_, class)) = self.asked.iter().find(|(asked, _)| asked.is(&context)) {
            return *class;
        }
        let digest = context.digest();
        self.contexts_read += 1;
        let ChoiceMemo { classes, classes_by_hash, contexts_read, .. } = self;
        let alike = classes_by_hash.entry(digest).or_default();
        let held = alike.iter().copied().find(|&class| {
            *contexts_read += 1;
            classes[class] == context
        });
        let class = held.unwrap_or(classes.len());
        if held.is_none() {
            alike.push(class);
            classes.push(ChoiceContext { substitution: context.substitution.clone(), given_levels: context.given_levels.clone(), bindings: context.bindings.clone(), frame_params: context.frame_params.clone() });
        }
        self.asked.truncate(ASKED_KEPT - 1);
        self.asked.push_front((context, class));
        class
    }
}

impl ConstEval<'_, '_> {
    /// The value of the choosing expression `expression` over `bindings`, `None` when it has none. It is evaluated past the
    /// params nothing binds ([`ConstEval::past_unbound`]), once for what it reads.
    pub(in crate::elaboration) fn choosing_value(&mut self, expression: BodyExpressionId, bindings: &Bindings) -> Option<TypeConstant> {
        // inside an evaluation the value also reads the locals, the `let`s open and the probe around it
        if !self.locals.is_empty() || !self.open_lets.is_empty() || self.probe.is_some() {
            return self.evaluated_choice(expression, bindings);
        }
        let context = ChoiceContext { substitution: self.substitution.clone(), given_levels: self.given_levels.clone(), bindings: bindings.clone(), frame_params: self.frame_params.clone() };
        let class = self.choice_memo.class_of(context);
        if let Some(value) = self.choice_memo.values.get(&(expression, class)) {
            return *value;
        }
        let value = self.evaluated_choice(expression, bindings);
        self.choice_memo.values.insert((expression, class), value);
        value
    }

    /// [`Self::choosing_value`], evaluated now.
    fn evaluated_choice(&mut self, expression: BodyExpressionId, bindings: &Bindings) -> Option<TypeConstant> {
        self.choice_memo.evaluated += 1;
        self.past_unbound(|constants| constants.value(expression, bindings)).ok()
    }

    /// How many values of choosing expressions were computed.
    pub(in crate::elaboration) fn choices_evaluated(&self) -> usize {
        self.choice_memo.evaluated
    }

    /// How many times a context of a choosing expression was read entry by entry.
    pub(in crate::elaboration) fn choice_contexts_read(&self) -> usize {
        self.choice_memo.contexts_read
    }
}
