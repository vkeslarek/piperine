//! Names in a const expression: a path read as a param, a `const` item, a `let` of the body or a variant, and the trait items it reaches (§3.9).

use super::generated::GeneratedRead;
use super::{Bindings, ConstEval, ConstFault};
use crate::elaboration::constants::{CompositeKind, HeldConstant};
use piperine_ir::TypeConstant;
use crate::pom::{Design, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, BodyPatternKind, PatternId, PomResolution};
use crate::types::{ConstTerm, GenericValue};
use crate::elaboration::value::compound::EnumLayout;

/// A module-body `let` whose pattern takes its names out of one whole value.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TakenLet {
    /// The `let` item, which every name of the pattern shares.
    pub(crate) item: DeclarationId,
    /// The pattern.
    pub(crate) pattern: PatternId,
    /// The whole value.
    pub(crate) whole: BodyExpressionId,
}

impl ConstEval<'_, '_> {
    /// A name as the constant it is bound to (a `const`, a param, a binding of the call), or the
    /// level count of a `T::WIDTH`; a built-in name is dynamic.
    pub(super) fn path(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        // `T::WIDTH`: the level count of `T`, which the checker recorded (§2, §22.1)
        if let Some(levels) = self.types.width(expr).or_else(|| self.parameter_levels(expr)) {
            return Ok(TypeConstant::Integer(i128::from(levels)));
        }
        let BodyExpressionKind::Path(path) = &self.design.expression_node(expr).kind else {
            return Err(ConstFault::without_row(expr, "a name"));
        };
        let res = self.design.path_node(*path).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution);
        // `W::GIVEN`: the constant of the `impl` the type `W` stands for chooses, or its trait's default for that `impl` (§3.7.1);
        // `u8::MAX`: the constant of an inherent `impl`, through a type no declaration names
        if let Some(read) = self.associated_item(expr)? {
            return self.associated_value(expr, read);
        }
        let PomResolution::Declaration(decl) = res else {
            return Err(ConstFault::Dynamic { expression: expr, what: "a built-in name".to_string() });
        };
        match &self.design.declaration_data(decl).kind {
            DeclarationKind::Const(_) => self.constant_name(expr, decl),
            DeclarationKind::GenericParam(_) => self.generic_parameter_name(expr, decl, bindings),
            DeclarationKind::Param(_) => self.param_name(expr, decl, bindings),
            // a module's bare name is the template `Name {}`, every param at its default (§8.4.1 amendment)
            DeclarationKind::Module(_) => self.template_literal(expr, decl, &[], bindings),
            // an alias's bare name is the template `Alias {}` of its module, bound by its chain (§8.6.9)
            DeclarationKind::Alias(_) if let Some(module) = self.design.alias_module(decl) => self.template_literal(expr, module, &self.design.fields_through_alias(Some(decl), &[]), bindings),
            // A unit struct, and a unit variant of an enum with fields, are held with their parts (`composite.rs`).
            DeclarationKind::Struct(_) | DeclarationKind::Variant(_) if let Some(value) = self.unit_value(decl) => Ok(value),
            // A unit variant is its tag (§2 rule 5).
            DeclarationKind::Variant(_) => EnumLayout::variant_tag(self.design, decl).map(|tag| TypeConstant::Integer(tag)).ok_or(ConstFault::internal(expr, "a variant outside its enum reached lowering")),
            DeclarationKind::FnParam(_) | DeclarationKind::Binding(_) => self.local_name(expr, decl, bindings),
            DeclarationKind::Port(_) | DeclarationKind::Signal(_) => self.port_or_signal_name(expr, decl, bindings),
            _ => Err(ConstFault::mistyped(expr, "this name in a const expression")),
        }
    }

    /// A `const` item read at `expr`: its folded value, cyclic when it is being folded, `E0188` when a non-trait one has no value.
    fn constant_name(&mut self, expr: BodyExpressionId, decl: DeclarationId) -> Result<TypeConstant, ConstFault> {
        if let Some(chain) = crate::evaluation::DemandChain::closed_by(&self.open_demands, decl) {
            return Err(ConstFault::Cyclic { expression: expr, constant: decl, chain });
        }
        self.fold_constant(decl).map_err(|fault| match fault {
            // A trait's `const` without a value is outside the subset; anywhere else it is `E0188`.
            ConstFault::NoValue { declaration: decl } if self.is_trait_item(decl) => ConstFault::mistyped(expr, "a `const` without a value"),
            other => other,
        })
    }

    /// The value of the constant `read` names at `expr`, its value folded under the substitution the read gives it.
    pub(in crate::elaboration) fn associated_value(&mut self, expr: BodyExpressionId, read: super::dispatch::AssociatedItem) -> Result<TypeConstant, ConstFault> {
        let outer = self.set_substitution(read.substitution);
        let value = self.constant_name(expr, read.item);
        self.set_substitution(outer);
        value
    }

    /// A generic parameter read at `expr`: bound to its argument by the call or by the instance being evaluated (§3.8.3).
    fn generic_parameter_name(&self, expr: BodyExpressionId, decl: DeclarationId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        match (bindings.get(decl), self.substitution.get(decl)) {
            (Some(bound), _) => Ok(bound),
            (None, Some(GenericValue::Const(ConstTerm::Value(count)))) => Ok(TypeConstant::Integer(*count)),
            (None, Some(GenericValue::Const(ConstTerm::Bool(flag)))) => Ok(TypeConstant::Bool(*flag)),
            _ => Err(ConstFault::UnboundParam { expression: expr, param: decl }),
        }
    }

    /// A param of the module read at `expr`: the constant the caller bound it to.
    fn param_name(&mut self, expr: BodyExpressionId, decl: DeclarationId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        match bindings.get(decl) {
            // a composite param is an IR constant, which this evaluator's composites are not (`composite.rs`)
            Some(TypeConstant::Aggregate(_)) => match bindings.tree(decl).cloned() {
                Some(tree) => Ok(self.adopt(&tree)),
                None => Err(ConstFault::without_row(expr, "a composite param in a const expression")),
            },
            Some(value) => Ok(self.passed_callable(decl, value)),
            // of a param structural by its variant the variant is known, and what it carries is a value of the run
            None if self.probing() && let Some(held) = bindings.variant(decl) => {
                let carried = ConstFault::Dynamic { expression: expr, what: "a value the run gives".to_string() };
                let parts = (0..held.fields).map(|_| self.unknown_from(carried.clone())).collect();
                Ok(self.make(CompositeKind::Variant(held.position), parts))
            }
            // a probe reads an unbound param as an unknown, and reports it (`presence.rs`)
            None if self.probing() => Ok(self.unknown_from(ConstFault::UnboundParam { expression: expr, param: decl })),
            None => Err(ConstFault::UnboundParam { expression: expr, param: decl }),
        }
    }

    /// What the operand `expr` is when it ran before this evaluation (`Bindings::held`); `None` for one that did not.
    pub(super) fn held_operand(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Option<Result<TypeConstant, ConstFault>> {
        let held = bindings.held(expr)?.clone();
        Some(self.held_value(expr, held))
    }

    /// The value `held` is in this evaluation, for the read at `expr`.
    pub(super) fn held_value(&mut self, expr: BodyExpressionId, held: HeldConstant) -> Result<TypeConstant, ConstFault> {
        match held {
            HeldConstant::Known(constant) => Ok(constant),
            HeldConstant::Composite(tree) => Ok(self.adopt(&tree)),
            HeldConstant::AtRun => Err(ConstFault::Dynamic { expression: expr, what: "a value the run gives".to_string() }),
        }
    }

    /// A function parameter or a binding read at `expr`.
    fn local_name(&mut self, expr: BodyExpressionId, decl: DeclarationId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        match (self.locals.get(&decl).copied(), bindings.get(decl)) {
            (Some(value), _) => Ok(value),
            // the loop variable of an unrolled analog loop, or the parameter of an unrolled
            // recursion, bound to its constant for this iteration or call (`unroll.rs`)
            // a composite bound from outside is an IR constant, which this evaluator's composites are not: it reads the tree bound
            // with it (`bind_text`, a name of an arm taken at elaboration)
            (None, Some(TypeConstant::Aggregate(_))) => match bindings.tree(decl).cloned() {
                Some(tree) => Ok(self.adopt(&tree)),
                None => Err(ConstFault::without_row(expr, "a composite value bound from outside the evaluation")),
            },
            (None, Some(value)) => Ok(value),
            // a parameter of a function expanded where it is called stands for the argument (`presence.rs`)
            (None, None) if self.probing() && matches!(self.design.declaration_data(decl).kind, DeclarationKind::FnParam(_)) => Ok(self.unknown_input(expr, decl)),
            // a probe reads a local of a body as the flow left it (`flow_reads.rs`)
            (None, None) if self.probing() && Self::body_let_source(self.design, decl).is_none() => self.probed_local(expr, decl, bindings),
            (None, None) => self.body_let(expr, decl, bindings),
        }
    }

    /// A port or a signal read at `expr`: a value input the caller binds to a constant (`structural.rs`), else dynamic.
    fn port_or_signal_name(&mut self, expr: BodyExpressionId, decl: DeclarationId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let is_port = matches!(self.design.declaration_data(decl).kind, DeclarationKind::Port(_));
        match bindings.get(decl) {
            Some(TypeConstant::Aggregate(_)) if is_port => Err(ConstFault::without_row(expr, "a composite value input in a const expression")),
            // a signal is bound only where its `where` judges a value (§5.1.11)
            Some(value) => Ok(value),
            // a value input no caller bound is an unknown of a probe (`presence.rs`)
            None if is_port && self.probing() && self.types.carrier(decl).is_none() => Ok(self.unknown_input(expr, decl)),
            _ if self.types.carrier(decl).is_some() => Err(ConstFault::Dynamic { expression: expr, what: "a carrier".to_string() }),
            _ => Err(ConstFault::Dynamic { expression: expr, what: "a node".to_string() }),
        }
    }

    /// The value of the module-body `let` name `decl` read at `expr`: its value expression evaluated
    /// over the same params (§8.1.19), so a param value may name a `let` that computes it. A `let`
    /// that reads a carrier, a probe, the environment or the result of an instance has no constant
    /// value: the fault names the `let`. A `let` that reads itself is one too.
    pub(super) fn body_let(&mut self, expr: BodyExpressionId, decl: DeclarationId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        self.body_let_element(expr, decl, &[], bindings)
    }

    /// [`Self::body_let`] of the element `indexes` name of a `let` written in generation (`generated.rs`); no index reads the whole.
    pub(super) fn body_let_element(&mut self, expr: BodyExpressionId, decl: DeclarationId, indexes: &[i128], bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let Some(value) = Self::body_let_source(self.design, decl) else {
            // a `let` of a behaviour block is one of these: it may be assigned, so it is no constant
            let what = self.design.declaration_data(decl).name.as_ref().map_or_else(|| "a name with no value yet".to_string(), |n| format!("the local `{}`, which is neither a param nor a constant", n.text));
            return Err(ConstFault::Dynamic { expression: expr, what });
        };
        let name = self.design.declaration_data(decl).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        if self.open_lets.contains(&decl) {
            return Err(ConstFault::Dynamic { expression: expr, what: format!("the `let` `{name}`, which reads itself") });
        }
        let read = self.let_read(decl, indexes, bindings);
        if self.let_depth == 0 {
            self.let_values.clear();
        } else if let Some(known) = self.let_values.get(&read) {
            return Ok(*known);
        }
        if let Some(known) = self.remembered_let(&read, bindings) {
            return known;
        }
        self.open_lets.push(decl);
        self.let_depth += 1;
        let outer = std::mem::take(&mut self.locals);
        // a `let` written in generation: the iteration's value, or the array of them outside its loops (`generated.rs`)
        // a link of a chain of `let`s is read inside the one after it, as deep as the chain is long
        let result = crate::stack::Stack::deep(|| self.generated_let(&GeneratedRead { expression: expr, binding: decl, value, indexes }, bindings));
        self.locals = outer;
        self.let_depth -= 1;
        self.open_lets.pop();
        if let Err(fault) = &result {
            self.remember_let_panic(read.clone(), bindings, fault);
        }
        let result = result.map(|found| {
            // a composite of this evaluation may belong to a region that ends inside the read: a probe builds it again
            if self.composite_of(found).is_none() {
                self.let_values.insert(read.clone(), found);
            }
            self.remember_let(read, bindings, found)
        });
        result.map_err(|fault| match fault {
            ConstFault::Dynamic { what, .. } => ConstFault::Dynamic { expression: expr, what: format!("the `let` `{name}`, which reads {what}") },
            other => other,
        })
    }

    /// The value a module-body `let` binding stands for: the whole value of an identifier pattern,
    /// the matching component of a tuple pattern over a tuple expression.
    pub(crate) fn body_let_value(design: &Design, binding: DeclarationId) -> Option<BodyExpressionId> {
        let data = design.declaration_data(binding);
        let DeclarationKind::Binding(b) = &data.kind else { return None };
        if b.origin != crate::pom::BindingOrigin::BodyLet {
            return None;
        }
        let DeclarationKind::Let(l) = &design.declaration_data(data.parent?).kind else { return None };
        match &design.pattern_node(l.pattern).kind {
            BodyPatternKind::Identifier { binding: bound, sub: None, .. } if *bound == binding => Some(l.value),
            BodyPatternKind::Tuple(items) => {
                let at = items.iter().position(|p| matches!(&design.pattern_node(*p).kind, BodyPatternKind::Identifier { binding: bound, sub: None, .. } if *bound == binding))?;
                let whole = design.inside_parentheses(l.value);
                match &design.expression_node(whole).kind {
                    BodyExpressionKind::Tuple(values) if values.len() == items.len() => Some(values[at]),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The module-body `let` whose pattern takes `binding` out of a whole value: no component written in the `let` is its value
    /// ([`Self::body_let_value`]), as in `let (r, f) = pair(x);`. `None` for any other name.
    pub(crate) fn taken_from(design: &Design, binding: DeclarationId) -> Option<TakenLet> {
        let data = design.declaration_data(binding);
        let DeclarationKind::Binding(bound) = &data.kind else { return None };
        if bound.origin != crate::pom::BindingOrigin::BodyLet || Self::body_let_value(design, binding).is_some() {
            return None;
        }
        let item = data.parent?;
        let DeclarationKind::Let(l) = &design.declaration_data(item).kind else { return None };
        Some(TakenLet { item, pattern: l.pattern, whole: l.value })
    }

    /// The expression a module-body `let` name is computed from: its value, or the whole its pattern takes it out of.
    pub(crate) fn body_let_source(design: &Design, binding: DeclarationId) -> Option<BodyExpressionId> {
        Self::body_let_value(design, binding).or_else(|| Self::taken_from(design, binding).map(|taken| taken.whole))
    }

    /// The value the module-body `let` name `binding` has where `source`, its [`Self::body_let_source`], is evaluated over `bindings`.
    pub(super) fn body_let_part(&mut self, binding: DeclarationId, source: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let folded = self.fold(source, bindings)?;
        match Self::taken_from(self.design, binding) {
            None => Ok(folded),
            Some(taken) => self.taken_part(binding, taken.pattern, folded, source, bindings),
        }
    }

    /// Whether `decl` is declared in a `trait` (the one place a `const` has no value, §3.9.2).
    pub fn is_trait_item(&self, decl: DeclarationId) -> bool {
        self.design.declaration_data(decl).parent.is_some_and(|parent| matches!(self.design.declaration_data(parent).kind, DeclarationKind::Trait(_)))
    }
}
