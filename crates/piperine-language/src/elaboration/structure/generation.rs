//! Generation in a module body (part III §8.2.7, §8.2.23, §8.2.24): `for` and `if` over module items, run
//! at elaboration. [`GeneratedItems`] is what one body's generation unrolls into: for each item written inside a generation,
//! the iterations that elaborate it, each with the constant its loop variables stand for and the ordinal it has in every
//! `for` around it. A `for` over an empty range elaborates its items never (an empty array); an `if` elaborates the items of
//! the arm its condition selects and none of the others (a reference to one is `E0342`).
//!
//! Every item a generation holds is lowered: a placement is one child per iteration (`name[k]`), a node or a carrier an array
//! of one element per iteration, a definition one drive per iteration, a hoisted placement one frame per iteration, and a
//! `let` read outside its loops the array of its values. A name read inside its loops is the iteration's element. An array
//! holds the elements that were elaborated: one an `if` leaves out of some iterations is a gap (`generated_arrays.rs`).

use super::StructureLowering;
use super::generated_arrays::{AbsentElement, GeneratedPlaces};
use std::collections::BTreeMap;

use piperine_ir::{TypeConstant, Expression, ExpressionId as LoweredExpr, IrOrigin, ValueType};

use crate::elaboration::constants::{Bindings, ConstFault, CountedRange};
use crate::evaluation::{EvaluationEnvironment, Evaluator};
use crate::elaboration::digital::carrier_arrays::ArrayShape;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, GenerationElseNode, GenerationData, PatternId, PomResolution};

/// The most iterations one generation `for` unrolls into.
const TRIPS: i128 = 1 << 24;

/// One elaboration of an item written in generation: the loop variables bound to their constants and the ordinal of the
/// iteration in each `for` around the item, outermost first.
#[derive(Debug, Clone, Default)]
pub(in crate::elaboration) struct Iteration {
    /// Each name the patterns of the `for`s around bind and its constant: that of a `str` is the index of its text, a composite's an entry
    /// of the IR's arena.
    pub(in crate::elaboration) values: Vec<(DeclarationId, TypeConstant)>,
    /// The generation `for` and the iteration's ordinal in it.
    pub(in crate::elaboration) ordinals: Vec<(DeclarationId, u32)>,
}

/// The items of the body being lowered that are written inside generation, and how each unrolls.
#[derive(Debug, Default)]
pub(in crate::elaboration) struct GeneratedItems {
    /// The iterations of each item written in generation; none for an item of an arm that was not elaborated.
    iterations: BTreeMap<DeclarationId, Vec<Iteration>>,
    /// The bundle signal of `iterations` each field of one is of: a field is elaborated with its bundle.
    bundles: BTreeMap<DeclarationId, DeclarationId>,
    /// The places of the array each item is, for those asked for (`generated_arrays.rs`).
    pub(super) places: BTreeMap<DeclarationId, GeneratedPlaces>,
    /// Every item met outside a generation or inside one, with its iteration, in the order the generation unrolls them: source
    /// order, a `for` iteration by iteration (§12.1.2).
    sequence: Vec<(DeclarationId, Iteration)>,
    /// The frame whose module's generation this is: the frame its array lengths and conditions fold over.
    pub(in crate::elaboration) frame: usize,
}

impl GeneratedItems {
    /// The iterations of `item`, those of its bundle for a field of one; `None` when it is written outside generation.
    pub(in crate::elaboration) fn of(&self, item: DeclarationId) -> Option<&Vec<Iteration>> {
        self.iterations.get(self.bundles.get(&item).unwrap_or(&item))
    }

    /// Every item of the body met in unrolling order, with the iteration it is elaborated in: an item outside generation
    /// once, with no loop variable; an item inside generation once for each iteration that elaborates it.
    pub(in crate::elaboration) fn unrolled(&self) -> &[(DeclarationId, Iteration)] {
        &self.sequence
    }

    /// The items no iteration and no arm elaborated, in declaration order.
    pub(super) fn never_elaborated(&self) -> impl Iterator<Item = DeclarationId> + '_ {
        self.iterations.iter().filter(|(_, iterations)| iterations.is_empty()).map(|(item, _)| *item)
    }

    /// The items elaborated at least once, in declaration order.
    pub(in crate::elaboration) fn elaborated(&self) -> impl Iterator<Item = DeclarationId> + '_ {
        self.iterations.iter().filter(|(_, iterations)| !iterations.is_empty()).map(|(item, _)| *item)
    }

    /// The items of the arms that were not elaborated.
    pub(in crate::elaboration) fn untaken(&self) -> impl Iterator<Item = DeclarationId> + '_ {
        self.iterations.iter().filter(|(_, iterations)| iterations.is_empty()).map(|(item, _)| *item)
    }
}

/// The ordinals an iteration has in the generation `for`s around one item, outermost first.
struct GeneratedLevels(Vec<u32>);

impl GeneratedLevels {
    /// The ordinals of `iteration` in `loops`, outermost first.
    fn new(loops: &[DeclarationId], iteration: &Iteration) -> GeneratedLevels {
        GeneratedLevels(loops.iter().filter_map(|generation| iteration.ordinals.iter().find(|(held, _)| held == generation).map(|(_, ordinal)| *ordinal)).collect())
    }

    /// Whether the outermost ordinals are `fixed`.
    fn starts_with(&self, fixed: &[u32]) -> bool {
        self.0.starts_with(fixed)
    }

    /// The ordinal at `level`.
    fn at(&self, level: usize) -> Option<u32> {
        self.0.get(level).copied()
    }
}

/// The `for` of a generation that is being unrolled: what `expand_range` and `expand_elements` need of it besides the iteration it
/// sits in.
#[derive(Clone, Copy)]
struct GenerationLoop<'a> {
    /// The generation `for` item.
    generation: DeclarationId,
    /// The items each iteration elaborates.
    body: &'a [DeclarationId],
    /// The pattern each element is bound to.
    pattern: PatternId,
    /// What the `for` runs over.
    iterable: BodyExpressionId,
}

/// A `let` of the body that is written in generation, read at one place: where `generated_let_level` finds what the
/// iterations that reach it gave the `let`.
#[derive(Clone, Copy)]
struct GeneratedLet<'a> {
    /// The name read.
    binding: DeclarationId,
    /// The generation `for`s around the `let`, outermost first.
    loops: &'a [DeclarationId],
    /// Where the read is written.
    origin: &'a IrOrigin,
}

impl StructureLowering<'_, '_, '_> {
    /// Unrolls the generation of `module`'s body, over the key params of the body being lowered.
    pub(super) fn expand_generation(&mut self, module: DeclarationId) {
        self.expand_generation_of(module, 0);
    }

    /// Unrolls the generation of `module`, the module of the frame `frame`, over the keys of the frame being lowered.
    pub(super) fn expand_generation_of(&mut self, module: DeclarationId, frame: usize) {
        self.state.structure.generated = GeneratedItems { frame, ..GeneratedItems::default() };
        let children = self.state.design.declaration_data(module).children.clone();
        self.expand_items(&children, None);
    }

    /// Unrolls the generation of the module of the reach frame `frame` (`reach/fields.rs`) the first time something of it is read,
    /// over the params and the generic arguments of the frame: what the child's own body unrolls. The state of the frame being
    /// lowered is put back after. Any other frame unrolled its own when it was opened.
    pub(super) fn expand_reached_generation(&mut self, frame: usize) {
        let structure = &self.state.structure;
        if structure.generated.frame == frame || structure.frames.get(frame).is_none_or(|held| !held.is_reached() || held.generated.frame == frame) {
            return;
        }
        let module = structure.frames[frame].module;
        let children = &self.state.design.declaration_data(module).children;
        if !children.iter().any(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::Generation(_))) {
            self.state.structure.frames[frame].generated.frame = frame;
            return;
        }
        let keys = self.frame_bindings(frame);
        let substitution = self.state.structure.frames[frame].substitution.clone();
        let outer_generated = std::mem::take(&mut self.state.structure.generated);
        let outer_keys = std::mem::replace(&mut self.state.structure.body_keys, keys.clone());
        let outer_params = self.state.constants.set_frame_params(keys);
        let outer_substitution = self.state.constants.set_substitution(substitution);
        self.expand_generation_of(module, frame);
        self.state.constants.set_substitution(outer_substitution);
        self.state.constants.set_frame_params(outer_params);
        self.state.structure.body_keys = outer_keys;
        self.state.structure.frames[frame].generated = std::mem::replace(&mut self.state.structure.generated, outer_generated);
    }

    /// The items `items` of a body or an arm, elaborated under `now` (`None` outside every `for`).
    fn expand_items(&mut self, items: &[DeclarationId], now: Option<&Iteration>) {
        for item in items {
            match &self.state.design.declaration_data(*item).kind {
                DeclarationKind::Generation(_) => self.expand_generation_item(*item, now),
                DeclarationKind::Binding(_) => {}
                _ => {
                    self.state.structure.generated.sequence.push((*item, now.cloned().unwrap_or_default()));
                    if let Some(now) = now {
                        self.known_iterations(*item).push(now.clone());
                    }
                }
            }
        }
    }

    /// The reactions of a `digital` block whose items are `items`, each with the iteration it is made for, in the order the
    /// generation unrolls them: a `for` around reactions makes one per iteration, iteration by iteration, inside the place of
    /// the `for` in source order (§12.1.2).
    pub(in crate::elaboration) fn digital_sequence(&mut self, items: &[DeclarationId]) -> Vec<(DeclarationId, Iteration)> {
        let outer = std::mem::take(&mut self.state.structure.generated.sequence);
        self.expand_items(items, None);
        std::mem::replace(&mut self.state.structure.generated.sequence, outer)
    }

    /// The generation `generation`, written under the iteration `now`.
    fn expand_generation_item(&mut self, generation: DeclarationId, now: Option<&Iteration>) {
        let data = self.state.design.declaration_data(generation).clone();
        let DeclarationKind::Generation(kind) = &data.kind else { return };
        let scope_values = self.iteration_bindings(now);
        let inherited = now.cloned().unwrap_or_default();
        match kind {
            GenerationData::For { pattern: pat, iter, body } => {
                let unrolled = GenerationLoop { generation, body, pattern: *pat, iterable: *iter };
                match self.state.design.expression_node(*iter).kind {
                    BodyExpressionKind::Range { low: Some(low), high: Some(high), inclusive } => self.expand_range(&unrolled, (low, high, inclusive), now, &scope_values),
                    _ => self.expand_elements(&unrolled, now, &scope_values),
                }
            }
            GenerationData::If { condition: cond, then, else_ } => match self.fold_generation(*cond, &scope_values, "a generation condition") {
                Some(TypeConstant::Bool(true)) => {
                    self.expand_items(then, Some(&inherited));
                    self.mark_untaken_else(else_);
                }
                Some(TypeConstant::Bool(false)) => {
                    self.mark_untaken(then);
                    match else_ {
                        Some(GenerationElseNode::Block(items)) => self.expand_items(items, Some(&inherited)),
                        Some(GenerationElseNode::If(next)) => self.expand_generation_item(*next, now),
                        None => {}
                    }
                }
                Some(_) => {
                    self.internal_error("a generation condition that is no `bool`, which is `E0180`, reached elaboration");
                    self.mark_untaken(then);
                    self.mark_untaken_else(else_);
                }
                None => {
                    self.mark_untaken(then);
                    self.mark_untaken_else(else_);
                }
            },
        }
    }

    /// The iterations of the `for` `unrolled` over `lo..hi` (`..=` when `inclusive`). Its pattern is irrefutable, so each name in it is the
    /// integer of the iteration.
    fn expand_range(&mut self, unrolled: &GenerationLoop<'_>, (lo, hi, inclusive): (BodyExpressionId, BodyExpressionId, bool), now: Option<&Iteration>, values: &Bindings) {
        let GenerationLoop { generation, body, pattern, .. } = *unrolled;
        let (Some(first), Some(last)) = (self.fold_generation(lo, values, "a generation range"), self.fold_generation(hi, values, "a generation range")) else {
            self.mark_untaken(body);
            return;
        };
        let counted = match self.state.constants.counted_range(lo, (first, last), inclusive) {
            Ok(CountedRange::Values(counted)) => counted,
            Ok(CountedRange::TooMany(count)) => {
                let data = self.state.design.declaration_data(generation);
                let message = format!("a generation `for` of {count} iterations: at most {TRIPS} are unrolled");
                self.report(data.file, crate::msl::Diagnostic::new("E0416", message, data.span, "too many iterations"));
                self.mark_untaken(body);
                return;
            }
            Err(fault) => {
                self.const_fault(&fault, "a generation range");
                self.mark_untaken(body);
                return;
            }
        };
        let names = self.state.design.pattern_bindings(pattern);
        self.expand_iterations(unrolled, now, counted.into_iter().map(|value| names.iter().map(|name| (*name, value)).collect()));
    }

    /// The iterations of the `for` `unrolled` over an array, a range held by a name or an iterator (§1.8.9): one per element, in order, the
    /// names of the pattern holding the parts of the element.
    fn expand_elements(&mut self, unrolled: &GenerationLoop<'_>, now: Option<&Iteration>, values: &Bindings) {
        let elements = match self.state.constants.bound_elements(unrolled.pattern, unrolled.iterable, values) {
            Ok(elements) => elements,
            Err(fault) => {
                self.const_fault(&fault, "a generation range");
                self.mark_untaken(unrolled.body);
                return;
            }
        };
        let mut iterations = Vec::with_capacity(elements.len());
        for element in elements {
            let mut names = Vec::with_capacity(element.len());
            for (name, value) in element {
                if let Some(constant) = self.constant_of_name(unrolled.iterable, name, value) {
                    names.push((name, constant));
                }
            }
            iterations.push(names);
        }
        self.expand_iterations(unrolled, now, iterations.into_iter());
    }

    /// One elaboration of the items of the `for` `unrolled` for each of `iterations`, what the names of its pattern hold in it.
    fn expand_iterations(&mut self, unrolled: &GenerationLoop<'_>, now: Option<&Iteration>, iterations: impl Iterator<Item = Vec<(DeclarationId, TypeConstant)>>) {
        let mut trips = 0u32;
        for names in iterations {
            let mut iteration = now.cloned().unwrap_or_default();
            iteration.values.extend(names);
            iteration.ordinals.push((unrolled.generation, trips));
            self.expand_items(unrolled.body, Some(&iteration));
            trips += 1;
        }
        if trips == 0 {
            self.mark_untaken(unrolled.body);
        }
    }

    /// The constant of `expr` over `values`, or `None` after a diagnostic.
    fn fold_generation(&mut self, expr: crate::pom::BodyExpressionId, values: &Bindings, what: &str) -> Option<TypeConstant> {
        let environment = EvaluationEnvironment::with_bindings(values.clone()).substituted(self.state.constants.substitution().clone());
        let known = Evaluator::over(&mut self.elaboration.state.constants).known(expr, &environment);
        match known.and_then(|known| known.scalar().ok_or_else(|| ConstFault::internal(expr, "a composite where generation asks a scalar"))) {
            Ok(value) => Some(value),
            Err(fault) => {
                self.const_fault(&fault, what);
                None
            }
        }
    }

    /// The keys of the body overlaid with what `now` fixes.
    pub(in crate::elaboration) fn iteration_bindings(&self, now: Option<&Iteration>) -> Bindings {
        let mut bindings = self.state.structure.body_keys.clone();
        if let Some(now) = now {
            self.bind_iteration(&mut bindings, now);
        }
        bindings
    }

    /// The iterations found so far of `item`, written in generation, which its fields have too when it is a bundle.
    fn known_iterations(&mut self, item: DeclarationId) -> &mut Vec<Iteration> {
        let design = self.state.design;
        let generated = &mut self.elaboration.state.structure.generated;
        if !generated.iterations.contains_key(&item) {
            generated.bundles.extend(design.bundle_leaves(item).iter().map(|leaf| (leaf.declaration, item)));
        }
        generated.iterations.entry(item).or_default()
    }

    /// The items of an arm that was not elaborated: each is known, and has no iteration.
    fn mark_untaken(&mut self, items: &[DeclarationId]) {
        for item in items {
            match self.state.design.declaration_data(*item).kind.clone() {
                DeclarationKind::Generation(GenerationData::For { body, .. }) => self.mark_untaken(&body),
                DeclarationKind::Generation(GenerationData::If { then, else_, .. }) => {
                    self.mark_untaken(&then);
                    self.mark_untaken_else(&else_);
                }
                DeclarationKind::Binding(_) => {}
                _ => {
                    self.known_iterations(*item);
                }
            }
        }
    }

    /// The items of the `else` of a generation `if` that was not elaborated.
    fn mark_untaken_else(&mut self, else_: &Option<GenerationElseNode>) {
        match else_ {
            Some(GenerationElseNode::Block(items)) => self.mark_untaken(items),
            Some(GenerationElseNode::If(next)) => self.mark_untaken(&[*next]),
            None => {}
        }
    }

    /// A read at `expr` of the `let` binding `binding` written in generation: inside the loops that declare it, the value of
    /// the iteration being lowered; outside some of them, the array of the values of their iterations, nested once for each,
    /// of the type `ty` the read has (§8.2.23). `E0342` for a `let` of an arm that was not elaborated, and for an array with a
    /// gap, which has no value as a whole. `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_generated_let(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, binding: DeclarationId, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        self.lower_generated_let_below(scope, expr, binding, &[], ty, origin)
    }

    /// [`Self::lower_generated_let`] of the element, or the part of the array, the ordinals `indexes` name of the levels the read
    /// is not inside.
    fn lower_generated_let_below(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, binding: DeclarationId, indexes: &[u64], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let item = self.state.design.declaration_data(binding).parent?;
        let span = self.state.design.expression_node(expr).span;
        let iterations = self.state.structure.generated.of(item)?.clone();
        let loops = self.state.design.generation_loops(item);
        if iterations.is_empty() && loops.is_empty() {
            self.refer_outside_generation(scope.values.file, span, binding, None);
            return None;
        }
        let mut fixed = self.implicit_ordinals(item, &scope.digital.ordinals);
        fixed.extend(indexes);
        self.check_let_run(scope, span, binding, &fixed)?;
        let fixed: Vec<u32> = fixed.into_iter().map(|ordinal| ordinal as u32).collect();
        let reached: Vec<Iteration> = iterations.into_iter().filter(|iteration| GeneratedLevels::new(&loops, iteration).starts_with(&fixed)).collect();
        self.generated_let_level(scope, &GeneratedLet { binding, loops: &loops, origin: &origin }, fixed.len(), &reached, ty)
    }

    /// The iteration that declares the `let` binding `binding` whose ordinals in the generation `for`s around it are `ordinals`. `None`
    /// after a diagnostic at `span`: `E0342` when no iteration does.
    pub(in crate::elaboration) fn iteration_of_let(&mut self, scope: &ElaboratorScope, span: crate::msl::Span, binding: DeclarationId, ordinals: &[u64]) -> Option<Iteration> {
        self.check_let_run(scope, span, binding, ordinals)?;
        let item = self.state.design.declaration_data(binding).parent?;
        let iterations = self.state.structure.generated.of(item).cloned().unwrap_or_default();
        let found = iterations.into_iter().find(|iteration| self.iteration_ordinals(item, iteration) == ordinals);
        if found.is_none() {
            self.broken_invariant(scope.values.file, span, "an element of a `let` written in generation that no iteration declares reached lowering");
        }
        found
    }

    /// `E0342` at `span` when an element of the array the `let` binding `binding` is, below the ordinals `fixed`, does not exist.
    fn check_let_run(&mut self, scope: &ElaboratorScope, span: crate::msl::Span, binding: DeclarationId, fixed: &[u64]) -> Option<()> {
        let item = self.state.design.declaration_data(binding).parent?;
        let frame = self.state.structure.generated.frame;
        let Some(places) = self.generated_places(item, frame) else { return Some(()) };
        let shape = ArrayShape { dims: places.trips().to_vec(), generated: Some(places.clone()) };
        match shape.run(fixed) {
            Ok(_) => Some(()),
            Err(absent) => {
                self.report_absent_element(scope.values.file, span, &places.naming(binding), &absent);
                None
            }
        }
    }

    /// The element `expr` reads of a `let` written in generation, outside loops of its own: `c[1]`, `c[i][j]`, `m.c[1]` of a placed
    /// child. `None` when `expr` is no such read, or reads a `let` whose iterations all declare it at an index the run computes,
    /// which the array of the values answers; `Some(None)` after a diagnostic.
    pub(in crate::elaboration) fn generated_let_element(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, origin: &IrOrigin) -> Option<Option<LoweredExpr>> {
        let (frame, binding, indexes) = self.indexed_let(scope, expr)?;
        let item = self.state.design.declaration_data(binding).parent?;
        let places = self.generated_places(item, frame)?;
        // the loops around the reader are none of a child's
        let reached = frame != self.state.structure.generated.frame;
        let fixed = if reached { Vec::new() } else { self.implicit_ordinals(item, &scope.digital.ordinals) };
        if fixed.len() + indexes.len() > places.levels() {
            return None;
        }
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        let folded: Option<Vec<u64>> = indexes
            .iter()
            .map(|index| match self.state.constants.value(*index, &bindings) {
                Ok(TypeConstant::Integer(at)) => u64::try_from(at).ok(),
                _ => None,
            })
            .collect();
        let ty = self.typed(expr).and_then(|ty| self.values().value_type(&ty))?;
        let Some(folded) = folded else {
            // the array of the values answers an index of an array with no gap
            places.held()?;
            return Some(self.gapped_let_element(scope, expr, (frame, binding, &indexes), &places.naming(binding), ty, origin));
        };
        let element = match reached {
            true => self.in_child(scope, frame, |this, scope| this.lower_generated_let_below(scope, expr, binding, &folded, ty, origin.clone())),
            false => self.lower_generated_let_below(scope, expr, binding, &folded, ty, origin.clone()),
        };
        Some(element)
    }

    /// The `let` written in generation whose array the chain of indexes `expr` reads, with the frame that holds it (the reader's, or
    /// that of a placed child) and the indexes from the outermost in.
    fn indexed_let(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<(usize, DeclarationId, Vec<BodyExpressionId>)> {
        let mut at = self.state.design.inside_parentheses(expr);
        let mut indexes = Vec::new();
        while let BodyExpressionKind::Index { expression, index } = self.state.design.expression_node(at).kind {
            if matches!(self.state.design.expression_node(index).kind, BodyExpressionKind::Range { .. }) {
                return None;
            }
            indexes.push(index);
            at = self.state.design.inside_parentheses(expression);
        }
        indexes.reverse();
        let (frame, binding) = match &self.state.design.expression_node(at).kind {
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last()?.resolution {
                PomResolution::Declaration(binding) => (self.state.structure.generated.frame, binding),
                _ => return None,
            },
            BodyExpressionKind::Field { .. } if self.names_child_item(at) => self.reached_item(scope, at)?,
            _ => return None,
        };
        self.body_let_source(binding)?;
        let written = self.state.design.declaration_data(binding).parent?;
        self.generation_of_frame(frame).of(written)?;
        Some((frame, binding, indexes))
    }

    /// The element of the `let` `binding`, an array of `places` with a gap, at the indexes `indexes` the run computes: the values
    /// that exist, read at the place the map gives. A part of the array (fewer indexes than levels) has no value: `E0342`.
    fn gapped_let_element(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, (frame, binding, indexes): (usize, DeclarationId, &[BodyExpressionId]), places: &GeneratedPlaces, ty: ValueType, origin: &IrOrigin) -> Option<LoweredExpr> {
        let item = self.state.design.declaration_data(binding).parent?;
        let loops = self.state.design.generation_loops(item);
        let reached = frame != self.state.structure.generated.frame;
        let mut lowered = Vec::with_capacity(loops.len());
        let fixed = if reached { Vec::new() } else { self.implicit_ordinals(item, &scope.digital.ordinals) };
        for ordinal in fixed {
            lowered.push(self.emit(Expression::Integer(i128::from(ordinal)), ValueType::UnsignedInteger(64), origin.clone()));
        }
        for index in indexes {
            lowered.push(self.values().lower_expression(scope, *index)?);
        }
        if lowered.len() < loops.len() {
            let absent = ArrayShape { dims: places.trips().to_vec(), generated: Some(places.clone()) }.run(&[]).err();
            let absent = absent.unwrap_or(AbsentElement::NotElaborated { ordinals: Vec::new(), named: false });
            self.report_absent_element(scope.values.file, self.state.design.expression_node(expr).span, places, &absent);
            return None;
        }
        let iterations = self.generation_of_frame(frame).of(item)?.clone();
        let site = GeneratedLet { binding, loops: &loops, origin };
        let mut parts = Vec::with_capacity(iterations.len());
        for iteration in &iterations {
            let level = |this: &mut Self, scope: &mut ElaboratorScope| this.generated_let_level(scope, &site, loops.len(), std::slice::from_ref(iteration), ty.clone());
            let part = match reached {
                true => self.in_child(scope, frame, level),
                false => level(self, scope),
            };
            parts.push(part?);
        }
        let count = parts.len() as u64;
        let array = self.emit(Expression::Array(parts), ValueType::Array(Box::new(ty.clone()), count), origin.clone());
        let place = self.digital().run_time_place(places, &lowered, origin);
        Some(self.emit(Expression::Index { expression: array, index: place }, ty, origin.clone()))
    }

    /// The values of the `let` over the iterations `reached`, from the level `level` of the generation `for`s
    /// `loops` on: one value at the innermost level, else the array of the values below each ordinal of this level. Every
    /// iteration below the level exists (`check_let_run`), so an ordinal none of `reached` has holds an array of no values: a `for`
    /// inside it runs no time.
    fn generated_let_level(&mut self, scope: &mut ElaboratorScope, site: &GeneratedLet<'_>, level: usize, reached: &[Iteration], ty: ValueType) -> Option<LoweredExpr> {
        let GeneratedLet { binding, loops, origin } = *site;
        if level == loops.len() {
            let iteration = reached.first()?;
            let place = match self.state.structure.frames[scope.values.frame].is_reached() {
                true => self.state.structure.generated.of(self.state.design.declaration_data(binding).parent?)?.iter().position(|each| each.ordinals == iteration.ordinals)?,
                false => 0,
            };
            return self.read_body_let(scope, (binding, place), (&ty, origin), |this, scope| this.generated_let_value(scope, binding, iteration));
        }
        let ValueType::Array(element, length) = &ty else {
            self.internal_error("a `let` written in generation read outside its loops at a type that is no array");
            return None;
        };
        let mut parts = Vec::new();
        for ordinal in 0..u32::try_from(*length).unwrap_or(u32::MAX) {
            let below: Vec<Iteration> = reached.iter().filter(|iteration| GeneratedLevels::new(loops, iteration).at(level) == Some(ordinal)).cloned().collect();
            parts.push(self.generated_let_level(scope, site, level + 1, &below, (**element).clone())?);
        }
        Some(self.emit(Expression::Array(parts), ty, origin.clone()))
    }

    /// The value of the `let` `binding` written in generation at the iteration `iteration`, computed where it is read.
    pub(in crate::elaboration) fn generated_let_value(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, iteration: &Iteration) -> Option<LoweredExpr> {
        let value = self.body_let_source(binding)?;
        let outer = (scope.values.unrolled.clone(), std::mem::take(&mut scope.digital.ordinals));
        self.enter_iteration(scope, iteration);
        let lowered = self.lower_body_let(scope, value).and_then(|whole| self.values().part_taken(scope, binding, whole));
        (scope.values.unrolled, scope.digital.ordinals) = outer;
        lowered
    }

    /// The position, among the iterations that elaborate the item `item`, of the one whose ordinals in the generation `for`s
    /// around it are `ordinals`, outermost first: the instance of a generated placement it is. `None` for one the
    /// generation never made.
    pub(super) fn iteration_position(&self, item: DeclarationId, ordinals: &[u64]) -> Option<usize> {
        let loops = self.state.design.generation_loops(item);
        let wanted: Vec<u32> = ordinals.iter().map(|ordinal| u32::try_from(*ordinal).unwrap_or(u32::MAX)).collect();
        self.state.structure.generated.of(item)?.iter().position(|iteration| GeneratedLevels::new(&loops, iteration).0 == wanted)
    }

    /// Whether the item `decl` of the frame `frame`, or the bundle it is a field of, exists: `None` after `E0342` at `span` for one of
    /// an arm of a generation `if` that was not elaborated (§8.2.24). One written in a generation `for` is an array, whose elements
    /// are judged one by one (`digital/generated_elements.rs`).
    pub(in crate::elaboration) fn elaborated_item(&mut self, frame: usize, decl: DeclarationId, file: crate::pom::FileId, span: crate::msl::Span) -> Option<()> {
        let item = self.state.design.leaf_owner(decl).unwrap_or(decl);
        let untaken = self.generation_of_frame(frame).of(item).is_some_and(Vec::is_empty);
        if untaken && self.state.design.generation_loops(item).is_empty() {
            self.refer_outside_generation(file, span, item, None);
            return None;
        }
        Some(())
    }

    /// Whether the item the path `expr`, or the bundle a field of which `expr` is, names in the frame of `scope` exists, as [`Self::elaborated_item`]; any other form names
    /// none to judge.
    pub(in crate::elaboration) fn elaborated_name(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<()> {
        let design = self.state.design;
        let named = design.path_declaration(expr).or_else(|| self.bundle_leaf(scope, expr).map(|leaf| leaf.declaration));
        let Some(decl) = named else { return Some(()) };
        self.elaborated_item(scope.values.frame, decl, scope.values.file, design.expression_node(expr).span)
    }

    /// `E0342` for a reference to `decl`, an item written in generation: whose arm was not elaborated, or whose array has no
    /// element at `index`.
    pub(in crate::elaboration) fn refer_outside_generation(&mut self, file: crate::pom::FileId, span: crate::msl::Span, decl: DeclarationId, index: Option<(u64, u64)>) {
        let name = self.state.design.declaration_data(decl).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
        let message = match index {
            Some((at, length)) => format!("the element {at} of the generated array `{name}` does not exist: it has {length} (§8.2.23)"),
            None => format!("`{name}` is declared in an arm of a generation that was not elaborated (§8.2.24)"),
        };
        self.report(file, crate::msl::Diagnostic::new("E0342", message, span, "no such generated item"));
    }
}
