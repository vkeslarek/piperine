//! Analog forms: probes (`v(a, b)`, `potential`), contributions (`+>`) and the core primitives
//! `std/core.msl` declares (the core modules `ddt`, `limit`, `cross`, .., the functions `ac_stim`, `bound_step` and the
//! environment functions of §14.4).

use crate::refusal::forms::AnalogForm;
use crate::msl::Span;
use crate::pom::{BodyArgument, CoreFunctionClass, DeclarationId, DeclarationKind, DeferReason, BodyExpressionId, BodyExpressionKind, FileId, LanguageItem, QuantityRole, PomResolution};

use crate::types::check::TypeCheckContext;
use crate::types::module::tables::OpenPlacement;
use super::AnalogTyping;
use super::nature_rules::NatureRules;
use crate::types::{Callee, CheckedType};

impl AnalogTyping<'_, '_> {
    /// The statement `lhs +> rhs;`: `lhs` is a probe of a branch (`E0410`), `rhs` is an `f64`
    /// (`E0417`).
    pub(in crate::types) fn contribution(&mut self, file: crate::pom::FileId, span: crate::msl::Span, lhs: BodyExpressionId, rhs: BodyExpressionId) {
        if self.state.values.context() != TypeCheckContext::Analog {
            self.refuse(file, span, AnalogForm::ContributionOutsideAnalogBlock);
            return;
        }
        let target = self.state.design.expression_node(lhs).clone();
        let is_probe = matches!(&target.kind, BodyExpressionKind::Call { class: crate::pom::CallClass::Probe, .. });
        if is_probe {
            self.state.result.expressions[lhs.index()] = self.probe(lhs, true);
        } else {
            let message = "the left side of `+>` is not a potential or flow probe of a branch".to_string();
            self.coded(file, "E0410", target.span, message, "not a probe");
        }
        self.expressions().check_as(rhs, &CheckedType::F64, "E0417");
    }

    /// `p.inflow()` (part III §6 rule 5): the flow entering the module at its port `p`, of a nature
    /// with `flow`, an `f64`. Anything else is `E0243`; it is a value, so on the left of `+>` it is
    /// `E0410` (`contribution`).
    pub(in crate::types) fn inflow_read(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, args: &[BodyArgument]) -> Option<CheckedType> {
        let node = self.state.design.expression_node(expr).clone();
        let file = self.file_of_expression(expr);
        if matches!(self.state.values.context(), TypeCheckContext::Function | TypeCheckContext::Const) {
            self.coded(file, "E0450", node.span, "`inflow()` is allowed in an `analog` block and a module body only".to_string(), "core primitive out of place");
        }
        self.expressions().apply(expr, &[], args)?;
        let measured = match self.carriers().declared_port(recv) {
            Some((decl, CheckedType::Node(nature))) => matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Port(_)) && NatureRules::of(self.state.design, nature).flow,
            _ => false,
        };
        if !measured {
            let message = "`inflow()` applies to a port of a nature with `flow`: it measures the flow entering the module there (§6 rule 5)".to_string();
            self.coded(file, "E0243", node.span, message, "not a port of a nature with `flow`");
            self.expressions().infer(recv);
            return None;
        }
        self.expressions().infer(recv);
        self.state.result.builtins.insert(expr, crate::types::Builtin::Inflow);
        Some(CheckedType::F64)
    }

    /// A probe `v(a)`, `v(a, b)`, `potential(a, b)` or `flow(a, b)`: its nodes have one nature
    /// (`E0240`). Read as a value only a potential is in the subset; a flow probe is a target.
    pub(in crate::types) fn probe(&mut self, expr: BodyExpressionId, target: bool) -> Option<CheckedType> {
        let node = self.state.design.expression_node(expr).clone();
        let file = self.file_of_expression(expr);
        let BodyExpressionKind::Call { callee, arguments: args, .. } = &node.kind else { return None };
        let (role, nature) = self.probe_access(*callee, args, node.span, file, target)?;
        if args.is_empty() || args.len() > 2 {
            self.expressions().arity_mismatch(file, node.span, "1 to 2", args);
            return None;
        }
        // `None` in the place of the second node is the branch to the reference (§14.1)
        let nodes: Vec<&BodyArgument> = args.iter().enumerate().filter(|(at, arg)| *at == 0 || !self.state.design.names_none(arg.value)).map(|(_, arg)| arg).collect();
        // a function probes through a handle (§3 rule 7, §3.1.5), the optional second node of a probe function among them; a
        // probe of anything else is out of place
        let operands: Vec<BodyExpressionId> = nodes.iter().map(|arg| arg.value).filter(|operand| !self.is_optional_handle(*operand)).collect();
        let through_handles = self.state.values.context() == TypeCheckContext::Function && (operands.is_empty() && !nodes.is_empty() || self.modules().probes_only_handles(&operands));
        if matches!(self.state.values.context(), TypeCheckContext::Function | TypeCheckContext::Const) && !through_handles {
            self.coded(file, "E0450", node.span, "a probe is allowed in an `analog` block and a module body only".to_string(), "core primitive out of place");
        }
        let natures = self.probe_natures(&nodes, file);
        // `i(y)` with `let y = t;`: the resolver named the one quantity of this access, the node's nature lacks it (§6 rule 10)
        if let (Some(declared), Some(first)) = (nature, natures.first().copied())
            && first != declared
            && let Some(name) = self.access_name(*callee)
            && self.access_role_in(first, &name).is_none()
        {
            self.missing_access(file, *callee, &name, target);
            return None;
        }
        if let Some(function) = self.written_probe(*callee)
            && let Some(first) = natures.first().copied()
            && !self.probe_function_reads(function, *callee, first, role, file, target)
        {
            return None;
        }
        if natures.windows(2).any(|w| w[0] != w[1]) || nature.is_some_and(|q| natures.iter().any(|n| *n != q)) {
            self.coded(file, "E0240", node.span, "the nodes of a probe have different natures".to_string(), "nodes of two natures");
            return None;
        }
        // §11 rule 11, §6 rule 10: a node of a nature without `flow` has no flow to contribute to
        // (`E0413`) or to probe (`E0206`).
        if role == QuantityRole::Flow && !natures.is_empty() && natures.iter().all(|n| !NatureRules::of(self.state.design, *n).flow) {
            if target {
                self.coded(file, "E0413", node.span, "a flow contribution needs a nature with a `flow`: a signal-flow node takes potential contributions only (§11 rule 11)".to_string(), "no flow on this nature");
            } else {
                self.coded(file, "E0206", node.span, "a flow probe needs a nature with a `flow`: the nature of this node declares none (§6 rule 10)".to_string(), "no flow on this nature");
            }
            return None;
        }
        // a flow probe is a value like a potential probe (§6 rule 5, SM-10): whether a solve gives it a value is elaboration's (`branch_flows.rs`)
        Some(CheckedType::F64)
    }

    /// The natures of the nodes `nodes` of a probe, in order, those a generic or optional handle leaves to its
    /// instantiation left out; an operand that is no node is a mismatch.
    fn probe_natures(&mut self, nodes: &[&BodyArgument], file: crate::pom::FileId) -> Vec<DeclarationId> {
        let mut natures = Vec::new();
        for arg in nodes {
            match self.expressions().infer(arg.value) {
                Some(CheckedType::Node(n)) => natures.push(n),
                Some(CheckedType::AnyNode) => {}
                // a handle generic over a nature: its nature is the instantiation's, known there
                Some(generic) if self.modules().is_nature_parameter(&generic) => {}
                // the optional second node of a probe function, `Option<N>`
                Some(CheckedType::Option(inner)) if matches!(*inner, CheckedType::Node(_)) || self.modules().is_nature_parameter(&inner) => {}
                Some(other) => {
                    let span = self.state.design.expression_node(arg.value).span;
                    self.checker.mismatch_text(file, span, "a node", &other.name(self.checker.state.design));
                }
                None => {}
            }
        }
        natures
    }

    /// The probe function written in MSL the callee `callee` names (`v`, a model's `volts`), `None` for `potential`, `flow`,
    /// the access name of a quantity, and any other name.
    fn written_probe(&self, callee: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(callee).kind else { return None };
        let resolution = self.state.design.path_node(*path).segments.last()?.resolution;
        match resolution {
            PomResolution::Declaration(function) if self.state.design.names_written_probe(resolution) => Some(function),
            _ => None,
        }
    }

    /// Whether the probe function `function` reads a node of `nature`: the nature satisfies the bounds of its first
    /// parameter, or, written with fields, declares the access the callee writes. Otherwise a flow contribution to a
    /// nature without `flow` is `E0413` (§11 rule 11) and any other probe `E0206` (§6 rule 10).
    fn probe_function_reads(&mut self, function: DeclarationId, callee: BodyExpressionId, nature: DeclarationId, role: QuantityRole, file: crate::pom::FileId, target: bool) -> bool {
        let super::probe_functions::ProbeVerdict::Refused(bound) = self.probe_function_admits(function, nature) else { return true };
        if let Some(name) = self.access_name(callee)
            && self.access_role_in(nature, &name).is_some()
        {
            return true;
        }
        let span = self.state.design.expression_node(callee).span;
        let written = self.access_name(callee).unwrap_or_default();
        let nature_name = self.state.design.declaration_data(nature).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        if target && role == QuantityRole::Flow && !NatureRules::of(self.state.design, nature).flow {
            let message = format!("a flow contribution needs a nature with a `flow`: `{nature_name}` has none, so `{written}` cannot be contributed to it (§11 rule 11)");
            self.coded(file, "E0413", span, message, "no flow on this nature");
        } else {
            let message = format!("the nature of the first argument declares no access `{written}`: `{written}` reads a node whose nature implements `{bound}`, and `{nature_name}` does not (§6 rule 10)");
            self.coded(file, "E0206", span, message, "not an access of that nature");
        }
        false
    }

    /// Judge the place the core primitive `name` is written in against `class`, the class of the namespace that declares
    /// it: a diagnostic of the place (`E0323`, `E0350`, `E0352` or `E0450`) when it may not stand there.
    fn judge_core_place(&mut self, name: &str, class: CoreFunctionClass, file: crate::pom::FileId, span: crate::msl::Span) {
        match (class, self.state.values.context()) {
            (CoreFunctionClass::Constant | CoreFunctionClass::Solve, TypeCheckContext::Const) => {
                let message = format!("`{name}` is an environment function and is not allowed in a const context");
                self.coded(file, "E0323", span, message, "environment function in a const context");
            }
            (CoreFunctionClass::Constant | CoreFunctionClass::Solve, _) | (CoreFunctionClass::Structure, TypeCheckContext::Analog | TypeCheckContext::Module) | (CoreFunctionClass::Analog, TypeCheckContext::Analog) => {}
            // §8.3: a core module placed in a reaction body is `E0350` as well.
            (CoreFunctionClass::Structure, TypeCheckContext::Reaction) => {
                let message = format!("`{name}` is a core module and cannot be placed in a reaction body");
                self.coded(file, "E0350", span, message, "placement in a reaction body");
            }
            // §14 errors (§8.3) and §8.3.4: `ddt` and `limit` are core modules, so a placement in
            // a `fn` or a closure is `E0350` and one in a const context is `E0352`.
            (CoreFunctionClass::Structure, TypeCheckContext::Function) => {
                let message = format!("`{name}` is a core module and cannot be placed in a `fn` or a closure");
                self.coded(file, "E0350", span, message, "placement in a `fn` or a closure");
            }
            (CoreFunctionClass::Structure, TypeCheckContext::Const) => {
                let message = format!("`{name}` is a core module and cannot be placed in a const context");
                self.coded(file, "E0352", span, message, "placement in a const context");
            }
            (CoreFunctionClass::Analog, context) => {
                let place = match context {
                    TypeCheckContext::Function => "a `fn` or a closure",
                    TypeCheckContext::Reaction => "a reaction body",
                    TypeCheckContext::Const => "a param default, a `where` or a `const`",
                    TypeCheckContext::Module => "a module body",
                    TypeCheckContext::Analog => "an `analog` block",
                };
                self.coded(file, "E0450", span, format!("`{name}` is not allowed in {place}"), "core primitive out of place");
            }
        }
    }

    /// The role (`potential` or `flow`) a probe `callee(args)` reads and the nature its name fixes, when the name fixes one:
    /// read off the quantity the callee names, a built-in access function or, for a name no nature owns, the node it holds
    /// (§6 rule 4). `None` once the probe was refused.
    fn probe_access(&mut self, callee: BodyExpressionId, args: &[BodyArgument], span: crate::msl::Span, file: crate::pom::FileId, target: bool) -> Option<(QuantityRole, Option<DeclarationId>)> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(callee).kind else { return None };
        let res = self.state.design.path_node(*path).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution);
        let result = match res {
            PomResolution::Declaration(q) => match &self.state.design.declaration_data(q).kind {
                DeclarationKind::Quantity(data) => (data.role, self.state.design.declaration_data(q).parent),
                _ => match self.state.design.probe_role(res) {
                    Some(role) => (role, None),
                    None => {
                        self.refuse(file, span, AnalogForm::ProbeThroughThisName);
                        return None;
                    }
                },
            },
            PomResolution::Builtin(_) => {
                self.refuse(file, span, AnalogForm::ProbeThroughThisName);
                return None;
            }
            // `v(bank.c0.sn)`: the nature of the item is the concrete module's, known at elaboration; a potential access
            // name is read as a potential probe until then
            PomResolution::Deferred(DeferReason::AmbiguousAccess) if self.reads_a_template_potential(callee, args) => {
                self.state.result.access_roles.insert(callee, QuantityRole::Potential);
                (QuantityRole::Potential, None)
            }
            // `v(y)` with `let y = x;`: the resolver names no nature for a local, the node it holds does (§6 rule 4); the role is
            // recorded for the elaborator, which reads a probe and a contribution target alike through it
            PomResolution::Deferred(DeferReason::AmbiguousAccess) => match self.access_of_operand(callee, args) {
                OperandAccess::Found(role, nature) => {
                    self.state.result.access_roles.insert(callee, role);
                    (role, Some(nature))
                }
                // `v(y)` with `let y = t;`, `t: Thermal`: what `v(t)` is at resolution (§6 rule 4, §6 rule 10, §11 rule 11)
                OperandAccess::Missing(name) => {
                    self.missing_access(file, callee, &name, target);
                    return None;
                }
                // an operand refused already (`E0133` for a chosen node, or a `let` of one) is no second diagnostic
                OperandAccess::NoNode if args.first().is_some_and(|arg| self.modules().operand_refused(arg.value)) => return None,
                OperandAccess::NoNode => {
                    self.refuse(file, span, AnalogForm::ProbeThroughAccessThatNamesSeveralNatures);
                    return None;
                }
            },
            PomResolution::Deferred(_) | PomResolution::Unresolved => {
                self.refuse(file, span, AnalogForm::ProbeThroughUnresolvedName);
                return None;
            }
        };
        Some(result)
    }

    /// A placement of a core module of `std/core.msl` (§14): where it may stand is the class of the namespace that declares
    /// it (`E0350`, `E0352`, `E0450`, `E0323`), a module with an `Event` result stands in an event position only (`E0443`,
    /// §13 rule 10), and its arguments bind to the ports its declaration writes (§3.2). The arguments of a core module are
    /// read through a result with a direct dependence (§8.3.6): a `let` that reads itself through one is a cycle with no
    /// unknown in it, except through `last_accepted`, whose result has none (§14.15.3).
    pub(in crate::types) fn core_module_call(&mut self, expr: BodyExpressionId, module: DeclarationId, item: LanguageItem, args: &[BodyArgument]) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let name = self.state.design.declaration_data(module).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let (params, result) = self.core_module_signature(module)?;
        if result == CheckedType::Event && self.state.values.event_slot() != Some(expr) {
            self.carriers().core_event_out_of_place(expr, &name, args);
            return None;
        }
        let class = self.core_class(module, &name, file, span)?;
        self.judge_core_place(&name, class, file, span);
        self.state.result.callees.insert(expr, Callee::CoreModule(item));
        let required = self.expressions().checked_required_arguments(file, span, &params, args)?;
        let named = self.expressions().named_parameters(args);
        // `last_accepted`'s result has no direct dependence on its input (§14.15.3); every other core module's has (§8.3.6)
        let placement = if item == LanguageItem::LastAccepted { OpenPlacement::AcceptedPast } else { OpenPlacement::DirectCore };
        self.state.modules.begin_placement(placement);
        let bound = self.expressions().bind_arguments(expr, &name, &params, required, args, &named);
        self.state.modules.end_placement();
        bound?;
        if item == LanguageItem::At {
            self.carriers().scheduled_time(args);
        }
        if item == LanguageItem::Convolve {
            self.convolution_content(expr, args);
        }
        if item == LanguageItem::LastAccepted {
            self.last_accepted_input(expr, args);
        }
        Some(result)
    }

    /// The types of the ports of the core module `module`, in order, and of its result. A port whose type is a parameter
    /// bounded by `Fn(P) -> R` (`limit`'s `f`) takes a function or a closure of that type (§3.8.6).
    fn core_module_signature(&mut self, module: DeclarationId) -> Option<(Vec<CheckedType>, CheckedType)> {
        let data = self.state.design.declaration_data(module).clone();
        let DeclarationKind::Module(m) = &data.kind else { return None };
        // the types of a generic module are its parameters (`CheckedType::Param`), as in a generic signature
        let outer = self.state.generics.replace_generic_item(data.generics_span.map(|_| module));
        let mut params = Some(Vec::new());
        for child in &data.children {
            let DeclarationKind::Port(port) = &self.state.design.declaration_data(*child).kind else { continue };
            let ty = match self.expressions().lower_type(port.value_type) {
                Some(CheckedType::Param(parameter)) => self.generics().callable_of(parameter),
                ty => ty,
            };
            params = params.zip(ty).map(|(mut params, ty)| {
                params.push(ty);
                params
            });
        }
        let result = match m.return_type {
            Some(ret) => self.expressions().lower_type(ret),
            None => Some(CheckedType::Unit),
        };
        self.state.generics.replace_generic_item(outer);
        params.zip(result)
    }

    /// The class of the core function or core module `declaration` (§14). Every core item sits in a classed namespace of
    /// `std/core.msl`, so a declaration with none is `P0004` (a defect of that `std`), never read as "allowed everywhere".
    fn core_class(&mut self, declaration: DeclarationId, name: &str, file: FileId, span: Span) -> Option<CoreFunctionClass> {
        let class = self.state.design.core_function_class(declaration);
        if class.is_none() {
            let message = format!("internal error: `{name}` is a core primitive with no class of namespace in the standard library");
            self.coded(file, "P0004", span, message, "this is a bug in the standard library, not in the model");
        }
        class
    }

    /// A call of a core function of `std/core.msl` (§14): where it may stand is the class of the namespace that declares
    /// it (`E0450`, `E0323`), and its arguments bind to the parameters its declaration writes (§3.2). `ddx` and
    /// `analysis` judge their argument themselves (`E0451`, `P0001`).
    pub(in crate::types) fn core_function_call(&mut self, expr: BodyExpressionId, function: DeclarationId, item: LanguageItem, args: &[BodyArgument]) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let name = self.state.design.declaration_data(function).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let class = self.core_class(function, &name, file, span)?;
        self.judge_core_place(&name, class, file, span);
        self.state.result.callees.insert(expr, Callee::CoreFunction(item));
        match item {
            LanguageItem::AnalysisFunction => return self.analysis_call(expr, args),
            LanguageItem::Ddx => return self.ddx_call(expr, args),
            _ => {}
        }
        let (params, result) = self.expressions().declared_signature(function)?;
        let required = self.expressions().checked_required_arguments(file, span, &params, args)?;
        let named = self.expressions().named_parameters(args);
        self.state.modules.begin_placement(OpenPlacement::DirectCore);
        let bound = self.expressions().bind_arguments(expr, &name, &params, required, args, &named);
        self.state.modules.end_placement();
        bound?;
        Some(result)
    }

    /// `ddx(e, probe)` (§14.2): `e` is an `f64`, and the second argument is a probe call of a
    /// potential or a flow of a branch of this module (`E0451`: `p.inflow()` is no probe call,
    /// and neither is a value or a handle). Both are read as `f64`; the result is an `f64`.
    fn ddx_call(&mut self, expr: BodyExpressionId, args: &[BodyArgument]) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let [value, variable] = args else {
            self.expressions().arity_mismatch(file, span, 2, args);
            return None;
        };
        self.expressions().check_argument(value.value, &CheckedType::F64);
        let probe_call = matches!(&self.state.design.expression_node(variable.value).kind, BodyExpressionKind::Call { class: crate::pom::CallClass::Probe, .. });
        if !probe_call {
            let at = self.state.design.expression_node(variable.value).span;
            self.coded(file, "E0451", at, "the second argument of `ddx` must be a probe call of a potential or a flow of a branch of this module (§14.2.2); `p.inflow()` is not accepted".to_string(), "not a probe call");
            self.expressions().infer(variable.value);
            return None;
        }
        self.state.result.expressions[variable.value.index()] = self.probe(variable.value, true);
        Some(CheckedType::F64)
    }

    /// `analysis(kind)` (§14.4): a `bool`. `Analysis::Dc`, `Analysis::Transient`, `Analysis::Ac` and `Analysis::Noise`
    /// tell which analysis runs (`is_static()` tells an equilibrium solve). Any other argument is `P0001` naming `analysis`.
    fn analysis_call(&mut self, expr: BodyExpressionId, args: &[BodyArgument]) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let [arg] = args else {
            self.expressions().arity_mismatch(file, span, 1, args);
            return None;
        };
        let resolution = match &self.state.design.expression_node(arg.value).kind {
            BodyExpressionKind::Path(path) => self.state.design.path_node(*path).segments.last().map(|s| s.resolution),
            _ => None,
        };
        let kind = match resolution {
            // the kind is read at elaboration: the argument is no value of the run, so it takes no type
            Some(PomResolution::Declaration(variant)) => {
                let analysis = self.state.design.language_items().declaration(LanguageItem::Analysis);
                analysis.is_some() && self.state.design.declaration_data(variant).parent == analysis && matches!(self.state.design.declaration_data(variant).kind, DeclarationKind::Variant(_))
            }
            _ => false,
        };
        if !kind {
            self.refuse(file, span, AnalogForm::AnalysisOfSomethingOtherThanAnAnalysisVariant);
            return None;
        }
        Some(CheckedType::Bool)
    }
}

/// What the node a probe's first operand holds says of an access name the resolver left ambiguous.
enum OperandAccess {
    /// The nature has a quantity of that access: its role, and the nature.
    Found(QuantityRole, DeclarationId),
    /// The nature declares no access of that name, which is named.
    Missing(String),
    /// The operand is no node of a nature.
    NoNode,
}

impl AnalogTyping<'_, '_> {
    /// The quantity an access name `callee` (`v`) names in the nature of the node its first operand holds: a `let` bound to a node
    /// keeps the node's nature, so `v(y)` reads the potential of `y`'s nature.
    fn access_of_operand(&mut self, callee: BodyExpressionId, args: &[BodyArgument]) -> OperandAccess {
        let Some(first) = args.first() else { return OperandAccess::NoNode };
        let Some(CheckedType::Node(nature)) = self.expressions().infer(first.value) else { return OperandAccess::NoNode };
        let Some(name) = self.access_name(callee) else { return OperandAccess::NoNode };
        match self.access_role_in(nature, &name) {
            Some(role) => OperandAccess::Found(role, nature),
            None => OperandAccess::Missing(name),
        }
    }

    /// The access name the callee `callee` of a probe writes (`v`, `i`).
    fn access_name(&self, callee: BodyExpressionId) -> Option<String> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(callee).kind else { return None };
        self.state.design.path_node(*path).segments.last().map(|segment| segment.name.text.clone())
    }

    /// The role of the quantity of `nature` that declares the access `name`, `None` when it declares none.
    fn access_role_in(&self, nature: DeclarationId, name: &str) -> Option<QuantityRole> {
        self.state.design.declaration_data(nature).children.iter().find_map(|child| match &self.state.design.declaration_data(*child).kind {
            DeclarationKind::Quantity(quantity) if self.is_accessed_as(quantity, name) => Some(quantity.role),
            _ => None,
        })
    }

    /// The diagnostic of the access `name` (the callee `callee`) that the nature of the probed node lacks, as resolution gives it for
    /// a node named directly: a flow access contributed to on a nature without `flow` is `E0413`, any other is `E0206`.
    fn missing_access(&mut self, file: crate::pom::FileId, callee: BodyExpressionId, name: &str, target: bool) {
        let span = self.state.design.expression_node(callee).span;
        let flow = (0..self.state.design.declaration_count()).any(|index| match &self.state.design.declaration_data(DeclarationId(index as u32)).kind {
            DeclarationKind::Quantity(quantity) => quantity.role == QuantityRole::Flow && self.is_accessed_as(quantity, name),
            _ => false,
        });
        if target && flow {
            let message = format!(
                "a flow contribution needs a nature with a `flow`: the nature of the first argument declares none, so `{name}` cannot be contributed to it (§11 rule 11)"
            );
            self.coded(file, "E0413", span, message, "no flow on this nature");
        } else {
            let message = format!("the nature of the first argument declares no access `{name}`");
            self.coded(file, "E0206", span, message, "not an access of that nature");
        }
    }

    /// Whether the quantity `quantity` declares the access name `name` (`access: v`).
    fn is_accessed_as(&self, quantity: &crate::pom::QuantityData, name: &str) -> bool {
        quantity.attributes.iter().filter(|attribute| attribute.name.text == "access").any(|attribute| self.names_as_path(attribute.value, name))
    }

    /// Whether `expr` is a path whose last segment is `name`.
    fn names_as_path(&self, expr: BodyExpressionId, name: &str) -> bool {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Path(path) => self.state.design.path_node(*path).segments.last().is_some_and(|segment| segment.name.text == name),
            _ => false,
        }
    }

    /// Whether the probe `callee(args)` reads a potential through a template (`v(c0.sn)`, or a `let` bound to it): an access name
    /// that names only potentials, whatever nature elaboration finds the node to have.
    fn reads_a_template_potential(&mut self, callee: BodyExpressionId, args: &[BodyArgument]) -> bool {
        let Some(first) = args.first() else { return false };
        self.names_only_potentials(callee) && self.reads_through_callable(first.value)
    }

    /// Whether every quantity the access name of `callee` stands for is a potential: the nature does not change the role.
    fn names_only_potentials(&self, callee: BodyExpressionId) -> bool {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(callee).kind else { return false };
        let Some(segment) = self.state.design.path_node(*path).segments.last() else { return false };
        let mut found = false;
        for i in 0..self.state.design.declaration_count() {
            let decl = DeclarationId(i as u32);
            let DeclarationKind::Quantity(quantity) = &self.state.design.declaration_data(decl).kind else { continue };
            if self.is_accessed_as(quantity, &segment.name.text) {
                if quantity.role != QuantityRole::Potential {
                    return false;
                }
                found = true;
            }
        }
        found
    }

    /// Whether `operand` (through indexes) is an item `inst.name` of an instance placed through a callable param, or a `let` bound
    /// to one.
    fn reads_through_callable(&mut self, operand: BodyExpressionId) -> bool {
        let mut at = operand;
        while let BodyExpressionKind::Index { expression: inner, .. } = &self.state.design.expression_node(at).kind {
            at = *inner;
        }
        // the read itself, or a `let` bound to it (`let y = c0.sn; v(y)`, `template_items.rs`)
        self.modules().template_read_of(at).is_some()
    }
}
