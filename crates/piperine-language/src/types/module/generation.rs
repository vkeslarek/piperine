//! Generation in a module body (part III §8.2.7, §8.2.23, §8.2.24): a `for` or an `if` over module items,
//! run at elaboration. The checker types the range or the condition as a const expression (`E0340` when it reads a
//! carrier, a node or a probe), refuses a param inside generation (`E0322`) and gives each item declared in a `for` the
//! array type of its element, one level per generation `for` around it, outermost first (§8.2.23). A reader inside the
//! `for` sees the current element: the tables hold the whole array, a read peels the levels its own position is inside.

use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, GenerationData, BodyPatternKind, BodyTypeId, PomResolution};

use crate::types::check::TypeCheckContext;
use super::ModuleTyping;
use crate::evaluation::ConstPosition;
use crate::types::{ConstTerm, Length, CheckedType};

impl ModuleTyping<'_, '_> {
    /// The items `items` of a body with the items written inside their generations in place of each generation, nested ones
    /// included, in source order.
    pub(in crate::types) fn generated_items(&self, items: &[DeclarationId]) -> Vec<DeclarationId> {
        let mut found = Vec::new();
        for item in items.iter().copied() {
            match &self.state.design.declaration_data(item).kind {
                DeclarationKind::Generation(_) => found.extend(self.generated_items(&self.state.design.module_items(&self.state.design.declaration_data(item).children))),
                _ => found.push(item),
            }
        }
        found
    }

    /// The number of iterations of the generation `for` `generation`: a length when both bounds fold or it runs over an array, else what it
    /// runs over, which the elaborator counts over the instance's params.
    fn loop_length(&mut self, generation: DeclarationId) -> Length {
        let DeclarationKind::Generation(GenerationData::For { iter, .. }) = &self.state.design.declaration_data(generation).kind else { return Length::Fixed(0) };
        if let BodyExpressionKind::Range { low: Some(lo), high: Some(hi), inclusive } = &self.state.design.expression_node(*iter).kind
            && let (Some(low), Some(high)) = (self.expressions().fold_integer(*lo, ConstPosition::RangeIndexBound), self.expressions().fold_integer(*hi, ConstPosition::RangeIndexBound))
        {
            return Length::Fixed(u64::try_from(high.saturating_sub(low) + u128::from(*inclusive)).unwrap_or(u64::MAX));
        }
        // over an array, one iteration per element
        if let Some(CheckedType::Array(_, length)) = self.state.result.expressions[iter.index()].clone() {
            return length;
        }
        Length::Generic(ConstTerm::Expression(*iter))
    }

    /// `element` as the array a generation `for` around `decl` makes of it, nested once for each (§8.2.23).
    pub(in crate::types) fn generated_type(&mut self, decl: DeclarationId, element: CheckedType) -> CheckedType {
        self.generated_below(decl, 0, element)
    }

    /// [`Self::generated_type`] to a name inside the `inside` outermost of the `for`s around `decl`: the array of the others.
    pub(in crate::types) fn generated_below(&mut self, decl: DeclarationId, inside: usize, element: CheckedType) -> CheckedType {
        self.state.design.generation_loops(decl).into_iter().skip(inside).rev().fold(element, |inner, generation| CheckedType::Array(Box::new(inner), self.loop_length(generation)))
    }

    /// Refuses the type `ty` of the signal `decl`, written at `written`, when it reads the index of a generation `for` around the signal: what a
    /// loop declares is an array, whose elements have one type (§8.2.23, `E0188`).
    pub(super) fn refuse_type_over_an_index(&mut self, decl: DeclarationId, written: BodyTypeId, ty: &CheckedType) {
        let design = self.state.design;
        let loops = design.generation_loops(decl);
        if loops.is_empty() {
            return;
        }
        let is_of_the_signal = |index: &DeclarationId| {
            let index = design.declaration_data(*index);
            loops.iter().map(|generation| design.declaration_data(*generation)).any(|around| around.file == index.file && around.span.start <= index.span.start && index.span.end <= around.span.end)
        };
        let Some(index) = ty.const_terms().iter().flat_map(|term| term.generation_indexes(design)).find(is_of_the_signal) else { return };
        let name_of = |named: DeclarationId| design.declaration_data(named).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let message = format!("the type of `{}` reads `{}`, which each iteration gives another value: what a generation `for` declares is an array, whose elements have one type (§8.2.23)", name_of(decl), name_of(index));
        self.coded(design.declaration_data(decl).file, "E0188", design.type_node(written).span, message, "not one type for every iteration");
    }

    /// The generation `for`s of `decl` the reader `expr` is not inside: the levels of its array the reader sees whole.
    pub(super) fn outside_loops(&self, decl: DeclarationId, expr: BodyExpressionId) -> Vec<DeclarationId> {
        let inside = self.generation_loops_at(self.state.design.expression_node(expr).owner);
        self.state.design.generation_loops(decl).into_iter().filter(|generation| !inside.contains(generation)).collect()
    }

    /// The generation `for`s a declaration `owner`, or a position inside it, is inside.
    fn generation_loops_at(&self, owner: DeclarationId) -> Vec<DeclarationId> {
        let mut loops = Vec::new();
        let mut at = Some(owner);
        while let Some(current) = at {
            let data = self.state.design.declaration_data(current);
            if matches!(data.kind, DeclarationKind::Generation(GenerationData::For { .. })) {
                loops.push(current);
            }
            at = data.parent;
        }
        loops
    }

    /// The value `read` a reader `expr` gets from the generated carrier or node `decl`: the element, wrapped in the levels
    /// of the generation `for`s the reader is not inside.
    pub(in crate::types) fn generated_read(&mut self, expr: BodyExpressionId, decl: DeclarationId, read: CheckedType) -> CheckedType {
        self.outside_loops(decl, expr).into_iter().rev().fold(read, |inner, generation| CheckedType::Array(Box::new(inner), self.loop_length(generation)))
    }

    /// Whether `decl` is a name the pattern of a generation `for` binds.
    fn is_generation_variable(&self, decl: DeclarationId) -> bool {
        let data = self.state.design.declaration_data(decl);
        matches!(data.kind, DeclarationKind::Binding(_)) && data.parent.is_some_and(|parent| matches!(self.state.design.declaration_data(parent).kind, DeclarationKind::Generation(_)))
    }

    /// The type a reader `expr` gets from the generated local `decl` (a `let`, an instance), whose table entry is the
    /// whole array: the levels of the generation `for`s the reader is inside are peeled.
    /// A variable of the generation's own pattern holds the element of its iteration, no array of them.
    pub(in crate::types) fn generated_local(&self, expr: BodyExpressionId, decl: DeclarationId, whole: CheckedType) -> CheckedType {
        if self.is_generation_variable(decl) {
            return whole;
        }
        let around = self.state.design.generation_loops(decl);
        let inside = self.generation_loops_at(self.state.design.expression_node(expr).owner);
        let mut ty = whole;
        for generation in around {
            if !inside.contains(&generation) {
                break;
            }
            ty = match ty {
                CheckedType::Array(element, _) => *element,
                other => other,
            };
        }
        ty
    }

    /// The generation `decl` of a module body in `phase`: its header in the declarations, then its items as the module's own.
    pub(in crate::types) fn generation(&mut self, decl: DeclarationId, declarations: bool, mut item: impl FnMut(&mut Self, DeclarationId)) {
        let data = self.state.design.declaration_data(decl).clone();
        let DeclarationKind::Generation(_) = &data.kind else { return };
        if declarations {
            self.generation_header(decl);
        }
        // a bundle signal is followed by the fields it stands for, as in the body itself
        for child in self.state.design.module_items(&data.children) {
            match self.state.design.declaration_data(child).kind {
                DeclarationKind::Param(_) => {
                    if declarations {
                        let child_data = self.state.design.declaration_data(child).clone();
                        let name = child_data.name.as_ref().map_or("", |n| n.text.as_str());
                        let message = format!("the param `{name}` is declared inside generation: a param is declared at the top level of the body (§8.1.20)");
                        self.coded(child_data.file, "E0322", child_data.span, message, "param inside generation");
                    }
                }
                _ => item(self, child),
            }
        }
    }

    /// The range of a generation `for`, or the condition of a generation `if`, as a const expression, and the pattern of the
    /// `for` bound to the element of the range: once, whether the body reaches the generation or a read of a `let` inside it does first.
    fn generation_header(&mut self, decl: DeclarationId) {
        let design = self.state.design;
        let DeclarationKind::Generation(generation) = &design.declaration_data(decl).kind else { return };
        if !self.state.modules.headers_typed.insert(decl) {
            return;
        }
        let file = design.declaration_data(decl).file;
        match generation {
            GenerationData::For { pattern: pat, iter, .. } => {
                self.state.positions.note(*iter, 3, "the range of a generation `for`");
                let element = self.const_position(*iter, "a generation range").then(|| self.within(TypeCheckContext::Const, |this| this.modules().generation_element(*iter))).flatten();
                match element {
                    Some(element) => {
                        self.patterns().irrefutable_pattern(file, *pat, &element, "a generation `for`");
                    }
                    None => self.poison_pattern(*pat),
                }
            }
            GenerationData::If { condition: cond, .. } => {
                self.state.positions.note(*cond, 3, "the condition of a generation `if`");
                if self.const_position(*cond, "a generation condition") {
                    self.within(TypeCheckContext::Const, |this| this.expressions().check(*cond, &CheckedType::Bool));
                }
            }
        }
    }

    /// Types the header of each generation around the item `item`, outermost first: the names its patterns bind have their types where `item`
    /// is typed before the body reaches it.
    pub(super) fn type_headers_around(&mut self, item: DeclarationId) {
        let design = self.state.design;
        let mut around = Vec::new();
        let mut at = design.declaration_data(item).parent;
        while let Some(owner) = at.filter(|owner| matches!(design.declaration_data(*owner).kind, DeclarationKind::Generation(_))) {
            around.push(owner);
            at = design.declaration_data(owner).parent;
        }
        for generation in around.into_iter().rev() {
            self.generation_header(generation);
        }
    }

    /// The element type of the range `iter` of a generation `for`.
    fn generation_element(&mut self, iter: BodyExpressionId) -> Option<CheckedType> {
        if matches!(self.state.design.expression_node(iter).kind, BodyExpressionKind::Range { low: Some(_), high: Some(_), .. }) { self.expressions().range_element(iter) } else { self.expressions().iteration_element(iter) }
    }

    /// Whether `expr` reads no carrier, node or probe; `E0340` naming `what` and the read when it does.
    fn const_position(&mut self, expr: BodyExpressionId, what: &str) -> bool {
        let Some(read) = self.runtime_read(expr) else { return true };
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        self.coded(file, "E0340", span, format!("{what} reads {read}: it is a const expression over params, constants and const generics (§8.2.7)"), "not a const expression");
        false
    }

    /// What `expr` reads that only exists over time: a port or a signal by name, or a probe.
    pub(in crate::types) fn runtime_read(&self, expr: BodyExpressionId) -> Option<String> {
        let node = self.state.design.expression_node(expr);
        match &node.kind {
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(decl)) if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_)) => {
                    Some(format!("`{}`", self.state.design.declaration_data(decl).name.as_ref().map_or("", |n| n.text.as_str())))
                }
                _ => None,
            },
            BodyExpressionKind::Call { .. } if self.state.design.call_is_probe(expr) => Some("a probe".to_string()),
            // the values a template's block binds choose no template: each is judged as a bound value (row 8, `E0321`)
            BodyExpressionKind::Struct { .. } if self.state.result.template_expression(expr).is_some() => None,
            kind => crate::pom::BodyWalk::new(self.state.design).expression_children(kind).into_iter().find_map(|child| self.runtime_read(child)),
        }
    }

    /// The names of the pattern `pat` of a generation `for` whose range did not type: poisoned, so the items that read them add
    /// nothing to the one diagnostic.
    fn poison_pattern(&mut self, pat: crate::pom::PatternId) {
        match self.state.design.pattern_node(pat).kind.clone() {
            BodyPatternKind::Identifier { binding, .. } => {
                self.state.values.poison(binding);
            }
            BodyPatternKind::Tuple(items) => items.into_iter().for_each(|item| self.poison_pattern(item)),
            _ => {}
        }
    }
}
