//! Read-only questions of the design the lowerings of every concern ask: the expressions of a body, the lets a condition reads, what a frame binds and what a generation made.

use crate::elaboration::constants::{Bindings};
use crate::pom::{self, BlockNode, CallClass, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, GenerationData, BodyPatternKind, PomResolution, BodyStatementKind};
use crate::types::{Callee, CheckedType};
use crate::elaboration::value::operand_exits::HeldOperand;
use super::{Elaboration, ElaboratorScope};

impl<'d, 't> Elaboration<'d, 't> {
    /// `expr` without the parentheses around it.
    pub(in crate::elaboration) fn peel_parentheses(&self, mut expr: BodyExpressionId) -> BodyExpressionId {
        while let BodyExpressionKind::Parenthesized(inner) = &self.state.design.expression_node(expr).kind {
            expr = *inner;
        }
        expr
    }

    /// What names the node, the carrier or the function `expr` is in `scope`: `expr` without its parentheses, or the arm the run of its
    /// body took, when it is an operand that ran already (`value/operand_exits.rs`).
    pub(in crate::elaboration) fn named_place(&self, scope: &ElaboratorScope, expr: BodyExpressionId) -> BodyExpressionId {
        let mut at = self.peel_parentheses(expr);
        while let Some(HeldOperand::Place(place)) = scope.values.held.get(&at)
            && *place != at
        {
            at = self.peel_parentheses(*place);
        }
        at
    }

    /// Whether `ty` is the type of a bundle.
    pub(in crate::elaboration) fn is_bundle(&self, ty: Option<&CheckedType>) -> bool {
        matches!(ty, Some(CheckedType::Struct(nominal)) if self.state.design.is_bundle_struct(nominal.declaration))
    }

    /// Whether `function` takes a handle: a parameter the checker found to be one, or a node that may be left out.
    pub(in crate::elaboration) fn takes_handle(&self, function: DeclarationId) -> bool {
        self.state.design.declaration_data(function).children.iter().any(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::FnParam(_)) && (self.state.types.handle(*child) || self.holds_optional_node(self.typed_local(*child).as_ref())))
    }

    /// What the assignments of the `let` `local` read, in the block that declares it: each value assigned and each condition around
    /// an assignment (an `if`, a `match`, a loop's condition or range, and every condition inside a loop around it), whose params
    /// a choice by `local` makes structural as it does those of the initializer (`structural.rs`).
    pub(in crate::elaboration) fn assignment_reads(&self, local: DeclarationId) -> Vec<BodyExpressionId> {
        let Some((stmts, from)) = self.block_declaring(local) else { return Vec::new() };
        let mut inside = Vec::new();
        for stmt in &stmts[from..] {
            for child in crate::pom::BodyWalk::new(self.state.design).statement_children(*stmt) {
                crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(child, &mut inside);
            }
        }
        let within = |outer: crate::msl::Span, inner: crate::msl::Span| outer.start <= inner.start && inner.end <= outer.end;
        let mut reads = Vec::new();
        for assignment in inside.iter().copied() {
            let BodyExpressionKind::Assign { left: lhs, right: rhs, .. } = &self.state.design.expression_node(assignment).kind else { continue };
            if !self.read_bindings(*lhs).contains(&local) {
                continue;
            }
            reads.push(*rhs);
            let at = self.state.design.expression_node(assignment).span;
            for around in inside.iter().copied().filter(|expr| within(self.state.design.expression_node(*expr).span, at)) {
                match &self.state.design.expression_node(around).kind {
                    BodyExpressionKind::While { .. } | BodyExpressionKind::Loop { .. } | BodyExpressionKind::For { .. } => {
                        let span = self.state.design.expression_node(around).span;
                        reads.extend(inside.iter().filter(|expr| within(span, self.state.design.expression_node(**expr).span)).flat_map(|expr| Self::conditions_of(&self.state.design.expression_node(*expr).kind)));
                    }
                    kind => reads.extend(Self::conditions_of(kind)),
                }
            }
        }
        reads
    }

    /// The bindings `expr` names, anywhere in it.
    pub(in crate::elaboration) fn read_bindings(&self, expr: BodyExpressionId) -> Vec<DeclarationId> {
        let node = self.state.design.expression_node(expr);
        match &node.kind {
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(decl)) if matches!(self.state.design.declaration_data(decl).kind, crate::pom::DeclarationKind::Binding(_)) => vec![decl],
                _ => Vec::new(),
            },
            kind => crate::pom::BodyWalk::new(self.state.design).expression_children(kind).into_iter().flat_map(|child| self.read_bindings(child)).collect(),
        }
    }

    /// The initializer of the `let` that binds `local` with a name, in a statement or a module's body.
    pub(in crate::elaboration) fn let_initializer(&self, local: DeclarationId) -> Option<BodyExpressionId> {
        if let Some(value) = self.body_let_value(local) {
            return Some(value);
        }
        (0..self.state.design.statement_count()).find_map(|index| match &self.state.design.statement_node(crate::pom::BodyStatementId(index as u32)).kind {
            BodyStatementKind::Let { pattern: pat, initial_value: Some(init), .. } if matches!(&self.state.design.pattern_node(*pat).kind, BodyPatternKind::Identifier { binding, sub: None, .. } if *binding == local) => Some(*init),
            _ => None,
        })
    }

    /// The integer the index `index` folds to over `bindings`: the index of an array of hardware, which names what it does at elaboration
    /// (`E0188`). A `let` of a block that no statement assigns is its initializer there, as in the choice of a node (§1.4.7), so
    /// `let other = 1 - end;` in an unrolled loop is the constant of the iteration. `None` when it does not fold.
    pub(in crate::elaboration) fn folded_index(&mut self, index: BodyExpressionId, bindings: &Bindings) -> Option<i128> {
        let mut known = bindings.clone();
        self.bind_block_lets(index, &mut known);
        match self.state.constants.value(index, &known) {
            Ok(piperine_ir::TypeConstant::Integer(at)) => Some(at),
            _ => None,
        }
    }

    /// Binds in `known` each `let` of a block that `expression` reads and no statement assigns to the constant of its initializer, the
    /// `let`s that one reads first; one that does not fold stays unbound, and so what reads it does not fold.
    fn bind_block_lets(&mut self, expression: BodyExpressionId, known: &mut Bindings) {
        for local in self.read_bindings(expression) {
            // the evaluator reads a `let` of a module's body itself
            if known.get(local).is_some() || self.state.types.is_assigned(local) || self.body_let_source(local).is_some() {
                continue;
            }
            let Some(initializer) = self.let_initializer(local) else { continue };
            self.bind_block_lets(initializer, known);
            if let Ok(value) = self.state.constants.value(initializer, known) {
                known.bind(local, value);
            }
        }
    }

    /// The quantity the call of `callee` reads or contributes: `std`'s `flow` and `potential`, or a probe function that
    /// passes on to one (`v`, `i`); `None` for anything else.
    pub(in crate::elaboration) fn quantity_role(&self, callee: BodyExpressionId) -> Option<pom::ProbeRole> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(callee).kind else { return None };
        let resolution = self.state.design.path_node(*path).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution);
        self.state.design.probe_role(resolution)
    }

    /// Every expression owned by `module` or by one of its behaviors.
    pub(in crate::elaboration) fn module_expressions(&self, module: DeclarationId) -> Vec<BodyExpressionId> {
        let DeclarationKind::Module(data) = &self.state.design.declaration_data(module).kind else { return Vec::new() };
        let behaviors = &data.behaviors;
        let inside = |mut owner: DeclarationId| loop {
            if owner == module || behaviors.contains(&owner) {
                return true;
            }
            match self.state.design.declaration_data(owner).parent {
                Some(parent) => owner = parent,
                None => return false,
            }
        };
        (0..self.state.design.expression_count() as u32).map(BodyExpressionId).filter(|e| inside(self.state.design.expression_node(*e).owner)).collect()
    }

    /// Every expression of `body`, nested ones included.
    pub(in crate::elaboration) fn body_expressions(&self, body: &BlockNode) -> Vec<BodyExpressionId> {
        let mut inside = Vec::new();
        for expr in crate::pom::BodyWalk::new(self.state.design).block_expressions(body) {
            crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(expr, &mut inside);
        }
        inside
    }

    /// The statements of the block that declares the `let` `local` with a name, and the index of its `let` among them: the body
    /// of a function, an `analog` block or a reaction, or a block of an expression of the same owner.
    pub(in crate::elaboration) fn block_declaring(&self, local: DeclarationId) -> Option<(Vec<crate::pom::BodyStatementId>, usize)> {
        let declares = |stmt: &crate::pom::BodyStatementId| matches!(&self.state.design.statement_node(*stmt).kind, BodyStatementKind::Let { pattern: pat, .. } if matches!(&self.state.design.pattern_node(*pat).kind, BodyPatternKind::Identifier { binding, sub: None, .. } if *binding == local));
        let statement = (0..self.state.design.statement_count() as u32).map(crate::pom::BodyStatementId).find(|stmt| declares(stmt))?;
        let owner = self.state.design.statement_node(statement).owner;
        let mut blocks: Vec<Vec<crate::pom::BodyStatementId>> = match &self.state.design.declaration_data(owner).kind {
            crate::pom::DeclarationKind::Fn(data) => data.body.iter().map(|body| body.statements.clone()).collect(),
            crate::pom::DeclarationKind::Behavior(data) => vec![data.body.clone()],
            crate::pom::DeclarationKind::Reaction(data) => vec![data.body.statements.clone()],
            _ => Vec::new(),
        };
        for index in 0..self.state.design.expression_count() as u32 {
            let node = self.state.design.expression_node(BodyExpressionId(index));
            if node.owner != owner {
                continue;
            }
            match &node.kind {
                BodyExpressionKind::Block(block) | BodyExpressionKind::If { then: block, .. } | BodyExpressionKind::While { body: block, .. } | BodyExpressionKind::Loop { body: block } | BodyExpressionKind::For { body: block, .. } => blocks.push(block.statements.clone()),
                _ => {}
            }
        }
        blocks.into_iter().find_map(|stmts| stmts.iter().position(declares).map(|from| (stmts, from)))
    }

    /// The conditions an expression of kind `kind` decides by: an `if`'s, a `match`'s scrutinee and guards, a `while`'s, a `for`'s
    /// range.
    pub(in crate::elaboration) fn conditions_of(kind: &BodyExpressionKind) -> Vec<BodyExpressionId> {
        match kind {
            BodyExpressionKind::If { condition: cond, .. } | BodyExpressionKind::While { condition: cond, .. } => vec![*cond],
            BodyExpressionKind::For { iter, .. } => vec![*iter],
            BodyExpressionKind::Match { scrutinee, arms } => std::iter::once(*scrutinee).chain(arms.iter().filter_map(|arm| arm.guard)).collect(),
            _ => Vec::new(),
        }
    }

    /// The values the params a frame's initial values may read take: the body's key params for the body's
    /// own module (frame 0, `body_keys`), the constants the placement bound for a hoisted module.
    pub(in crate::elaboration) fn frame_bindings(&self, frame: usize) -> Bindings {
        if frame == 0 {
            return self.state.structure.body_keys.clone();
        }
        let mut bindings = Bindings::new();
        for (param, value) in &self.state.structure.frames[frame].params {
            self.bind_param(&mut bindings, *param, *value);
        }
        bindings.hold_placed(self.state.structure.frames[frame].placed.clone());
        bindings.reading_the_instances_of(&self.state.structure.frames[frame].instance_items)
    }

    /// The bindings the evaluator reads a value of the code being lowered in `scope` over: the params of the scope's frame,
    /// the unrolled loop variables and, as `str` values (§1.2.9), the names a `str` param or `let` of the scope stands for.
    pub(in crate::elaboration) fn scope_bindings(&mut self, scope: &ElaboratorScope) -> Bindings {
        let mut bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        for (name, text) in &scope.digital.texts {
            self.state.constants.bind_text(&mut bindings, *name, std::sync::Arc::from(text.as_str()));
        }
        bindings
    }

    /// The ordinals of the iteration `ordinals` the code being lowered sits in, for the generation `for`s around `decl` it is
    /// inside (a prefix of them, outermost first).
    pub(in crate::elaboration) fn implicit_ordinals(&self, decl: DeclarationId, ordinals: &[(DeclarationId, u32)]) -> Vec<u64> {
        self.generation_loops(decl).iter().map_while(|generation| ordinals.iter().find(|(held, _)| held == generation).map(|(_, ordinal)| u64::from(*ordinal))).collect()
    }

    /// The module `call` places when its instance is an operator of the body: a module with a result. A call through a param of a
    /// generic type bounded by `Fn(..)` (`s(5.0)` with `s: C`) places the module of the template the param holds in the frame being lowered.
    pub(in crate::elaboration) fn hoisted_callee(&self, call: BodyExpressionId) -> Option<DeclarationId> {
        self.placed_module(call, self.state.constants.frame_params()).filter(|m| self.is_hoisted(*m))
    }

    /// The value a module-body `let` binding stands for: the whole value of an identifier
    /// pattern, the matching component of a tuple pattern over a tuple expression.
    pub(in crate::elaboration) fn body_let_value(&self, binding: DeclarationId) -> Option<BodyExpressionId> {
        crate::elaboration::constants::ConstEval::body_let_value(self.state.design, binding)
    }

    /// The expression a module-body `let` name is computed from: its value, or the whole its pattern takes it out of.
    pub(in crate::elaboration) fn body_let_source(&self, binding: DeclarationId) -> Option<BodyExpressionId> {
        crate::elaboration::constants::ConstEval::body_let_source(self.state.design, binding)
    }

    /// The generation `for`s around `decl`, outermost first.
    pub(in crate::elaboration) fn generation_loops(&self, decl: DeclarationId) -> Vec<DeclarationId> {
        let mut loops = Vec::new();
        let mut at = self.state.design.declaration_data(decl).parent;
        while let Some(current) = at {
            let data = self.state.design.declaration_data(current);
            if matches!(data.kind, DeclarationKind::Generation(GenerationData::For { .. })) {
                loops.push(current);
            }
            if matches!(data.kind, DeclarationKind::Module(_)) {
                break;
            }
            at = data.parent;
        }
        loops.reverse();
        loops
    }

    /// The module the placement `call` places: the one the checker names, else (a call of a callable param, `cell(a)` with
    /// `cell: C` and `C: Fn(..)`) the module of the template the param holds in `keys`. `None` for a call that places nothing, or a
    /// param no template is bound to.
    pub(in crate::elaboration) fn placed_module(&self, call: BodyExpressionId, keys: &Bindings) -> Option<DeclarationId> {
        if let Some(Callee::Module(module)) = self.state.types.callee(call) {
            return Some(module);
        }
        let BodyExpressionKind::Call { class: CallClass::Instance { module: None, via: Some(via) }, .. } = &self.state.design.expression_node(call).kind else { return None };
        if !self.is_module_param(*via) {
            return None;
        }
        keys.get(*via).and_then(|number| self.state.constants.templates().get(number)).map(|template| template.module)
    }

    /// The function value the name `name` holds where `scope` reads it: a param of a type parameter bounded by `Fn(..)`, bound to one by
    /// the placement, or a name the closure being lowered captured one under. `None` for a name that holds none.
    pub(in crate::elaboration) fn bound_callable(&self, scope: &ElaboratorScope, name: DeclarationId) -> Option<&crate::elaboration::structure::callables::CallableValue> {
        let held = scope.values.callables.get(&name).copied().or_else(|| match scope.values.frame {
            _ if !self.is_module_param(name) => None,
            0 => scope.values.keys.get(name),
            frame => self.state.structure.frames.get(frame).and_then(|frame| frame.params.get(&name).copied()),
        })?;
        self.state.constants.callable(held)
    }

    /// Whether a placement of `module` is an operator, its code lowered in the body that places it (Appendix C.1.1): the
    /// module declares a result. Every other module has a body of its own.
    pub(in crate::elaboration) fn is_hoisted(&self, module: DeclarationId) -> bool {
        matches!(&self.state.design.declaration_data(module).kind, DeclarationKind::Module(data) if data.return_type.is_some())
    }

    /// Whether `param` is declared with a module type, with a type parameter bounded by `Fn(..)` or with a function type: its value is a
    /// template or a function value.
    pub(in crate::elaboration) fn is_module_param(&self, param: DeclarationId) -> bool {
        let DeclarationKind::Param(declared) = &self.state.design.declaration_data(param).kind else { return false };
        let named = match self.state.design.type_resolution(declared.value_type) {
            PomResolution::Declaration(named) => matches!(self.state.design.declaration_data(named).kind, DeclarationKind::Module(_)) || crate::types::GenericSignature::is_callable(self.state.design, named),
            _ => false,
        };
        (named || matches!(self.typed_written(declared.value_type), Some(CheckedType::Fn(..)))) && self.template_array_length(param).is_none()
    }

    /// Whether `param` is declared with a type that holds a template or a `str` in a part ([`Self::is_held_type`]): it is structural,
    /// and its value is a tree of the elaboration (`structure/templates.rs`).
    pub(in crate::elaboration) fn is_held_param(&self, param: DeclarationId) -> bool {
        matches!(&self.state.design.declaration_data(param).kind, DeclarationKind::Param(declared) if self.typed_written(declared.value_type).is_some_and(|ty| self.is_held_type(&ty)))
    }

    /// Whether `expr` reads such a param ([`Self::is_held_param`]), a field or an element of one at any depth, or calls a method on one.
    pub(in crate::elaboration) fn is_part_of_held_param(&self, expr: BodyExpressionId) -> bool {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.is_part_of_held_param(*inner),
            BodyExpressionKind::Field { expression, .. } | BodyExpressionKind::Index { expression, .. } => self.is_part_of_held_param(*expression),
            BodyExpressionKind::MethodCall { receiver, .. } => self.typed(*receiver).is_some_and(|ty| self.is_held_type(&ty)) && self.is_part_of_held_param(*receiver),
            BodyExpressionKind::Path(path) => matches!(self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution), Some(PomResolution::Declaration(decl)) if self.is_held_param(decl)),
            _ => false,
        }
    }

    /// Whether a value of the composite type `ty` holds a template or a `str` in a part, so it has no form in the IR (P2.1). An array of
    /// templates alone does have one: the array of their numbers.
    pub(in crate::elaboration) fn is_held_type(&self, ty: &crate::types::CheckedType) -> bool {
        let numbers = matches!(ty, crate::types::CheckedType::Array(element, _) if matches!(**element, crate::types::CheckedType::Module(_)));
        !numbers && ty.is_composite() && crate::evaluation::ElaborationTypes::new(self.state.types).holds(ty)
    }

    /// Whether `decl` is a port of a value type: an operand of an operator (§8.3.1).
    pub(in crate::elaboration) fn is_operand(&self, decl: DeclarationId) -> bool {
        crate::elaboration::structure::structural::StructuralParamReads::new(self.state.design, self.state.types).is_operand(decl)
    }

    /// The length of the array of templates `param` is declared as, `None` for a param of any other type.
    pub(in crate::elaboration) fn template_array_length(&self, param: DeclarationId) -> Option<usize> {
        let DeclarationKind::Param(p) = &self.state.design.declaration_data(param).kind else { return None };
        match self.typed_written(p.value_type)? {
            crate::types::CheckedType::Array(element, crate::types::Length::Fixed(length)) if matches!(*element, crate::types::CheckedType::Module(_)) => usize::try_from(length).ok(),
            _ => None,
        }
    }
}
