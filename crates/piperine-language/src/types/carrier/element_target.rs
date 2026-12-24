//! The target of a commit or a definition that names an element of an array of carriers or a part of a carrier's value (part II §5.2.4): `bits[3] <- x`, `mem[a] <- d`, `st.n <- 3`, `word[2] <- true`,
//! `mem[a].f <- v`, `bits[0] = a`. The carrier is the root of the place; the first indexes, one for each level of the
//! array of carriers, name the element; every step after names levels of that element's value. The type of the target
//! is the type of those levels (§12.1.9). One drive per element: the book tells a definition of one element from the
//! commits of another (`E0221` only when they share an element).

use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, PomResolution};

use super::CarrierTyping;
use crate::evaluation::ConstPosition;
use crate::types::checked_type::Length;
use crate::types::CheckedType;

/// The element of a carrier a drive reaches, for the rule that a carrier has one drive (§5.2.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::types) enum Element {
    /// The carrier itself, no element named.
    Whole,
    /// The element a constant index names (row-major for nested arrays).
    At(u64),
    /// A run of consecutive elements a sub-array names: `(first, length)`.
    Run(u64, u64),
    /// An element decided at run time: any of them.
    Any,
    /// An element an index names that the checker cannot fold yet but that reads nothing over time (a generic length, a
    /// param or a generation `for` index), or any drive written inside generation or of a carrier declared there, which
    /// exists only in the iterations and arms elaboration takes (§8.2.23, §8.2.24). The elaborator folds it per instance,
    /// so it reaches the elements it names there, and judges its overlaps there (`elab/drive_overlaps.rs`).
    Unfolded,
}

impl Element {
    /// Whether two drives reach one element as the checker can tell: an element decided at run time may be any of them;
    /// an element only the elaborator folds is judged there, per instance (§8.2.20, `elab/drive_overlaps.rs`).
    pub(in crate::types) fn overlaps(self, other: Element) -> bool {
        if self == Element::Any || other == Element::Any {
            return true;
        }
        if self == Element::Unfolded || other == Element::Unfolded {
            return false;
        }
        match (self.span(), other.span()) {
            (Some((first, end)), Some((other_first, other_end))) => first < other_end && other_first < end,
            _ => true,
        }
    }

    /// The subscript that names this element for a person (`[2]`, `[2..4]`, row-major flat), empty when it names no constant
    /// element.
    pub(in crate::types) fn subscript(self) -> String {
        match self {
            Element::At(at) => format!("[{at}]"),
            Element::Run(first, length) => format!("[{first}..{}]", first + length),
            Element::Whole | Element::Any | Element::Unfolded => String::new(),
        }
    }

    /// The elements `[first, end)` a constant element or a run covers; `None` for the whole carrier or any element.
    fn span(self) -> Option<(u64, u64)> {
        match self {
            Element::At(at) => Some((at, at + 1)),
            Element::Run(first, length) => Some((first, first + length)),
            Element::Whole | Element::Any | Element::Unfolded => None,
        }
    }
}

/// How one drive reaches a carrier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::types) enum DriveKind {
    /// `place = value;`.
    Definition,
    /// `place <- value;`.
    Commit,
}

/// A target resolved: the carrier, the type of the levels it names and the element.
#[derive(Clone, Debug)]
pub(in crate::types) struct DriveTarget {
    /// The port or signal that is the root of the place.
    pub(in crate::types) carrier: DeclarationId,
    /// The type of the levels the place names: what the written value has.
    pub(in crate::types) held: CheckedType,
    /// The element the place names.
    pub(in crate::types) element: Element,
    /// The levels of the array of carriers the place leaves unnamed: 0 for one carrier or one element; `None` when it names a
    /// part of a carrier's value.
    pub(in crate::types) levels: Option<usize>,
    /// Whether the place is a `pub` resolved signal of a child (`inst.name`), which this module holds a drive of; the
    /// module's own bookkeeping of definitions and commits does not apply to it.
    pub(in crate::types) reached: bool,
}

impl CarrierTyping<'_, '_> {
    /// The target of an element or field place `place` (`what`: "commit" or "definition"); `None` after reporting a
    /// target that is no carrier of this module's.
    pub(super) fn projected_target(&mut self, place: BodyExpressionId, what: &str) -> Option<DriveTarget> {
        let (root, steps) = self.place_steps(place);
        self.target_of_steps(place, (root, &steps), what)
    }

    /// Whether the place `place` is an element of a `let` of an array of carriers (`r[k]`), which stands for the arrays its
    /// initializer names.
    pub(super) fn names_through_a_let(&self, place: BodyExpressionId) -> bool {
        let (root, steps) = self.place_steps(place);
        !steps.is_empty() && self.array_binding(root).is_some()
    }

    /// The targets of a commit written at `place` to what `named` names, an element of a `let` of an array of carriers or an array of
    /// them written in place: that element of each array the `let` stands for, every element for an array named whole. `None` when
    /// one of them is not known where it is written; a target that may not be driven is reported.
    pub(super) fn targets_through_a_let(&mut self, place: BodyExpressionId, named: BodyExpressionId, what: &str) -> Option<Vec<DriveTarget>> {
        let mut targets = Vec::new();
        let (root, steps) = self.place_steps(named);
        for reached in self.places_named(ReachedPlace { root, steps, opened: 0 })? {
            if let Some(target) = self.target_of_steps(place, (reached.root, &reached.steps), what) {
                let element = self.judged_element(place, target.carrier, target.element);
                targets.push(DriveTarget { element, levels: target.levels.map(|levels| levels + reached.opened), ..target });
            }
        }
        Some(targets)
    }

    /// The `let` of an array of carriers the root `root` of a place names, when it does.
    fn array_binding(&self, root: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(root).kind else { return None };
        let Some(PomResolution::Declaration(binding)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) else { return None };
        let bound = self.state.result.handles.contains(&binding) && matches!(self.state.design.declaration_data(binding).kind, DeclarationKind::Binding(_));
        (bound && matches!(self.state.result.locals.get(&binding), Some(CheckedType::Array(..)))).then_some(binding)
    }

    /// `place` itself where its root is a carrier; where it is a `let` of an array of carriers or an array of them written in place, those
    /// of each array or element it stands for, the steps of `place` after them. `None` when one is not known where it is written.
    fn places_named(&mut self, place: ReachedPlace) -> Option<Vec<ReachedPlace>> {
        let given: Vec<ReachedPlace> = match (self.items_at(place.root, place.steps.first()), self.array_binding(place.root)) {
            (Some(items), _) => {
                let opened = place.opened + usize::from(place.steps.is_empty());
                items.into_iter().map(|item| ReachedPlace { root: item, steps: place.steps.iter().skip(1).copied().collect(), opened }).collect()
            }
            (None, Some(binding)) => self.modules().referenced_places(binding)?.into_iter().map(|array| ReachedPlace { root: array, ..place.clone() }).collect(),
            (None, None) => return Some(vec![place]),
        };
        let mut named = Vec::new();
        for ReachedPlace { root, steps, opened } in given {
            for written in self.modules().named_places(root)? {
                let (root, mut before) = self.place_steps(written);
                before.extend(steps.iter().copied());
                named.extend(self.places_named(ReachedPlace { root, steps: before, opened })?);
            }
        }
        Some(named)
    }

    /// Whether `expr` is an array written in place, `[x, y]` or `[x; N]`.
    pub(super) fn is_written_array(&self, expr: BodyExpressionId) -> bool {
        matches!(self.state.design.expression_node(expr).kind, BodyExpressionKind::Array(_) | BodyExpressionKind::ArrayRepeat { .. })
    }

    /// The elements the step `step` names of the array `array`, when it is one written in place: the one at an index that folds, any of
    /// them at another, each with no step. `None` for any other expression.
    fn items_at(&mut self, array: BodyExpressionId, step: Option<&ElementTargetStep>) -> Option<Vec<BodyExpressionId>> {
        let items = match &self.state.design.expression_node(array).kind {
            BodyExpressionKind::Array(items) => items.clone(),
            BodyExpressionKind::ArrayRepeat { element, .. } => return Some(vec![*element]),
            _ => return None,
        };
        let Some(ElementTargetStep::Index(index)) = step.copied() else { return Some(items) };
        if self.modules().runtime_read(index).is_some() {
            return Some(items);
        }
        let at = self.expressions().fold_integer(index, ConstPosition::RangeIndexBound).and_then(|at| usize::try_from(at).ok());
        Some(at.and_then(|at| items.get(at)).map_or(items.clone(), |item| vec![*item]))
    }

    /// The target the steps `steps` name from the root `root`, written at `place`.
    fn target_of_steps(&mut self, place: BodyExpressionId, (root, steps): (BodyExpressionId, &[ElementTargetStep]), what: &str) -> Option<DriveTarget> {
        let file = self.file_of_expression(place);
        let span = self.state.design.expression_node(place).span;
        if let Some(target) = self.reached_element_target(place, root, steps) {
            return Some(target);
        }
        let Some(decl) = self.carrier_root(root) else {
            self.coded(file, "E0222", span, format!("the target of a {what} is not a discrete carrier of this module (§8.2.10)"), "not a carrier");
            self.expressions().infer(place);
            return None;
        };
        let port_ty = match &self.state.design.declaration_data(decl).kind {
            DeclarationKind::Port(p) => p.value_type,
            DeclarationKind::Signal(s) => s.value_type,
            _ => return None,
        };
        // a carrier declared inside generation is the array of its elements to a place outside its loops (§8.2.23)
        let declared = self.port_type(port_ty).map(|declared| self.modules().generated_read(root, decl, declared))?;
        if let Some(why) = self.drive_owner(decl, Some(&declared)).refusal() {
            return self.not_drivable(file, span, what, why);
        }
        // one index for each level of the array of carriers names the element; fewer name a sub-array, whose elements the drive
        // reaches each (§5.1.8)
        let mut levels = 0;
        let mut at = &declared;
        while let CheckedType::Array(element, _) = at {
            levels += 1;
            at = element;
        }
        let element = self.element_reached(declared.clone(), &steps[..steps.len().min(levels)]);
        let held = self.expressions().infer(place)?;
        Some(DriveTarget { carrier: decl, held, element, levels: levels.checked_sub(steps.len()), reached: false })
    }

    /// The target of an element or a sub-array of `inst.name`, an array of resolved carriers of a child (§5.2.2): the module that
    /// names one holds a drive of it, as of a resolved signal of the child. `None` when `root` is no such item.
    fn reached_element_target(&mut self, place: BodyExpressionId, root: BodyExpressionId, steps: &[ElementTargetStep]) -> Option<DriveTarget> {
        let BodyExpressionKind::Field { resolution: PomResolution::Declaration(item), .. } = self.state.design.expression_node(root).kind else { return None };
        let whole = self.modules().reached_drive_target(root, item)?;
        let levels = whole.levels?.checked_sub(steps.len()).filter(|_| steps.iter().all(|step| matches!(step, ElementTargetStep::Index(_))))?;
        let held = self.expressions().infer(place)?;
        Some(DriveTarget { held, levels: Some(levels), ..whole })
    }

    /// The steps from the root of `place` to it, outermost last, and the root expression.
    fn place_steps(&self, place: BodyExpressionId) -> (BodyExpressionId, Vec<ElementTargetStep>) {
        let mut steps = Vec::new();
        let mut at = place;
        loop {
            match &self.state.design.expression_node(at).kind {
                BodyExpressionKind::Parenthesized(inner) => at = *inner,
                BodyExpressionKind::Index { expression: expr, index } => {
                    steps.push(ElementTargetStep::Index(*index));
                    at = *expr;
                }
                // a field of a bundle port or signal is the carrier its leaf stands for: the root of the place (`pom/bundles.rs`),
                // and the element of an array of bundles it is in names the first levels of that leaf (`rx[k].valid`)
                BodyExpressionKind::Field { .. } if let Some(place) = self.state.design.bundle_place(at).filter(|place| self.state.design.leaf_owner(place.declaration).is_some()) => {
                    steps.extend(place.elements.iter().rev().map(|index| ElementTargetStep::Index(*index)));
                    break;
                }
                // a port or a signal of an instance (`inst.name`) is the root of the place, whose elements the steps name
                BodyExpressionKind::Field { resolution: PomResolution::Declaration(item), .. } if matches!(self.state.design.declaration_data(*item).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_)) => break,
                BodyExpressionKind::Field { expression: expr, .. } => {
                    steps.push(ElementTargetStep::Field);
                    at = *expr;
                }
                _ => break,
            }
        }
        steps.reverse();
        (at, steps)
    }

    /// The port or signal a place is rooted at: a name, or the leaf a field of a bundle stands for.
    fn carrier_root(&self, root: BodyExpressionId) -> Option<DeclarationId> {
        if let Some(leaf) = self.state.design.bundle_field(root) {
            return Some(leaf);
        }
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(root).kind else { return None };
        match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
            Some(PomResolution::Declaration(decl)) if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_)) => Some(decl),
            _ => None,
        }
    }

    /// The elements the carrier argument `expr` (`x`, `x[k]`, `x[r]` of a nested array, `rx[k].valid`) hands to a port or reads:
    /// a constant element, a run for a sub-array, any element for an index that does not fold, else the whole carrier.
    pub(in crate::types) fn element_named_by(&mut self, expr: BodyExpressionId) -> Element {
        let (root, steps) = self.place_steps(expr);
        let Some(decl) = self.carrier_root(root).filter(|_| !steps.is_empty()) else { return Element::Whole };
        let port_ty = match &self.state.design.declaration_data(decl).kind {
            DeclarationKind::Port(p) => p.value_type,
            DeclarationKind::Signal(s) => s.value_type,
            _ => return Element::Whole,
        };
        let Some(declared) = self.port_type(port_ty).map(|declared| self.modules().generated_read(root, decl, declared)) else { return Element::Whole };
        self.element_reached(declared, &steps)
    }

    /// The elements of the leaf `decl` the element indexes `indexes` of an array of bundles name (`lanes[k]` given to a bundle
    /// port reaches the element `k` of each of its leaves, struct of arrays): the whole leaf when there is none.
    pub(in crate::types) fn element_of_indexes(&mut self, decl: DeclarationId, indexes: &[BodyExpressionId]) -> Element {
        if indexes.is_empty() {
            return Element::Whole;
        }
        let port_ty = match &self.state.design.declaration_data(decl).kind {
            DeclarationKind::Port(p) => p.value_type,
            DeclarationKind::Signal(s) => s.value_type,
            _ => return Element::Whole,
        };
        let Some(declared) = self.port_type(port_ty) else { return Element::Whole };
        let steps: Vec<ElementTargetStep> = indexes.iter().map(|index| ElementTargetStep::Index(*index)).collect();
        self.element_reached(declared, &steps)
    }

    /// The elements the index `steps` reach of a carrier declared `declared`: a constant element, a run for a sub-array, any
    /// element for an index that does not fold, else the whole carrier.
    fn element_reached(&mut self, declared: CheckedType, steps: &[ElementTargetStep]) -> Element {
        let mut at = declared;
        let mut levels = Vec::new();
        while let CheckedType::Array(element, length) = at {
            levels.push(length);
            at = *element;
        }
        if steps.len() > levels.len() {
            return Element::Whole;
        }
        let indexed = self.element_of(steps, &levels[..steps.len()]);
        let below: Option<u64> = levels[steps.len()..].iter().try_fold(1u64, |size, length| match length {
            Length::Fixed(count) => size.checked_mul(*count),
            _ => None,
        });
        match (indexed, below) {
            (Element::At(_), None) => Element::Unfolded,
            (Element::At(prefix), Some(size)) if steps.len() < levels.len() => Element::Run(prefix * size, size),
            (found, _) => found,
        }
    }

    /// The element a drive written at `place` reaches of the carrier `carrier`, `written` as its place names it: a drive
    /// written inside generation, or of a carrier declared there, is [`Element::Unfolded`], since which iterations and
    /// arms elaborate it, and so which elements it reaches, is known per instance only (§8.2.23, §8.2.24).
    pub(in crate::types) fn judged_element(&mut self, place: BodyExpressionId, carrier: DeclarationId, written: Element) -> Element {
        let owner = self.state.design.expression_node(place).owner;
        let generated = self.modules().inside_generation(owner) || self.modules().inside_generation(carrier);
        if generated && written != Element::Any { Element::Unfolded } else { written }
    }

    /// The element the first `indexes` name in an array of `levels`: a constant when every index folds, else any.
    fn element_of(&mut self, indexes: &[ElementTargetStep], levels: &[Length]) -> Element {
        let mut flat = 0u64;
        for (level, (step, length)) in indexes.iter().zip(levels).enumerate() {
            let ElementTargetStep::Index(index) = step else { return Element::Any };
            // the length of the outermost level scales nothing, so a generic one still names the element by its index
            let count = match length {
                Length::Fixed(count) => Some(*count),
                _ if level == 0 => Some(0),
                _ => None,
            };
            // an index the run computes is no constant, whatever else it reads
            if self.modules().runtime_read(*index).is_some() {
                return Element::Any;
            }
            let at = self.expressions().fold_integer(*index, ConstPosition::RangeIndexBound).and_then(|at| u64::try_from(at).ok());
            let (Some(at), Some(count)) = (at, count) else { return Element::Unfolded };
            flat = flat * count + at;
        }
        Element::At(flat)
    }
}

/// One step of a place from its root.
#[derive(Clone, Copy, Debug)]
enum ElementTargetStep {
    /// `[index]`.
    Index(BodyExpressionId),
    /// `.name` or `.0`.
    Field,
}

/// A place on the way from the one a commit writes to the carriers it may reach.
#[derive(Clone, Debug)]
struct ReachedPlace {
    /// The expression it starts at.
    root: BodyExpressionId,
    /// The steps from it, outermost last.
    steps: Vec<ElementTargetStep>,
    /// The levels of arrays written in place it names whole: each element of them takes its part of the value.
    opened: usize,
}
