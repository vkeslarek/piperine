//! Analog forms: probes (`v(a, b)`, `potential`), contributions (`+>`) and the core primitives
//! `std/core.msl` declares (the core modules `ddt`, `limit`, `cross`, .., the functions `ac_stim`, `bound_step` and the
//! environment functions of §14.4).

use crate::refusal::forms::AnalogForm;
use crate::pom::{BodyArgument, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, FnParamData, LanguageItem, ProbeRole, PomResolution};

use crate::types::check::TypeCheckContext;
use crate::types::stage::{AnalysisArguments, ConstArguments, ContinuousInputs, CrossToleranceArguments, DelayArguments, MisplacedPlacement, PlacementClass, StageContract};
use crate::types::module::tables::OpenPlacement;
use super::AnalogTyping;
use super::nature_rules::NatureRules;
use crate::types::generics::generics::{GenericBound, GenericSignature};
use crate::types::{Callee, CheckedType};
use crate::types::value::call::CallParameters;

impl AnalogTyping<'_, '_> {
    /// The statement `lhs +> rhs;`: `lhs` is a probe of a branch (`E0410`), `rhs` is an `f64`
    /// (`E0417`).
    pub(in crate::types) fn contribution(&mut self, file: crate::pom::FileId, span: crate::msl::Span, lhs: BodyExpressionId, rhs: BodyExpressionId) {
        if self.state.values.context() != TypeCheckContext::Analog {
            self.refuse(file, span, AnalogForm::ContributionOutsideAnalogBlock);
            return;
        }
        let target = self.state.design.expression_node(lhs).clone();
        let is_probe = self.state.design.call_is_probe(lhs);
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
        self.expressions().apply(expr, &[], args)?;
        let measured = match self.carriers().declared_port(recv) {
            Some((decl, CheckedType::Node(nature))) => matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Port(_)) && NatureRules::of(self.state.design, nature).flow,
            // a port of a nature parameter: the definition is judged by its bounds (§6 rule 10)
            Some((decl, parameter @ CheckedType::Param(_))) if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Port(_)) && self.modules().is_nature_parameter(&parameter) => {
                return self.inflow_of_parameter(expr, recv, &parameter, file);
            }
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

    /// `p.inflow()` on a port `p` of the nature parameter `parameter`: an `f64` when a bound of the parameter gives
    /// `Conservative`, else `E0187` (an unsatisfied bound, §6 rule 10).
    fn inflow_of_parameter(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, parameter: &CheckedType, file: crate::pom::FileId) -> Option<CheckedType> {
        let span = self.state.design.expression_node(expr).span;
        self.expressions().infer(recv);
        // the trait that gives `inflow`, `Conserved`, which a nature parameter implements when it is `Conservative`
        let owner = self.state.design.language_items().declaration(LanguageItem::ConservedInflow).and_then(|function| self.state.design.declaration_data(function).parent);
        let bound = owner.map(|declaration| GenericBound::Trait { declaration, arguments: Vec::new() });
        if !bound.is_some_and(|bound| crate::types::generics::bounds::BoundCheck::new(&mut *self.checker).satisfies(parameter, &bound)) {
            let message = format!("`inflow()` applies to a port of a nature that implements `Conserved` (a `Conservative` nature), and `{}` does not satisfy that bound (§6 rule 10)", parameter.name(self.state.design));
            self.coded(file, "E0187", span, message, "an unsatisfied bound");
            return None;
        }
        self.state.result.builtins.insert(expr, crate::types::Builtin::Inflow);
        Some(CheckedType::F64)
    }

    /// A probe `v(a)`, `v(a, b)`, `potential(a, b)` or `flow(a, b)`: its nodes have one nature
    /// (`E0240`). Read as a value only a potential is in the subset; a flow probe is a target.
    pub(in crate::types) fn probe(&mut self, expr: BodyExpressionId, target: bool) -> Option<CheckedType> {
        let node = self.state.design.expression_node(expr).clone();
        let file = self.file_of_expression(expr);
        let BodyExpressionKind::Call { callee, arguments: args, .. } = &node.kind else { return None };
        let role = self.probe_access(*callee, node.span, file)?;
        let slots = self.probe_slots(expr, *callee, args)?;
        // `None` in the place of the second node is the branch to the reference (§14.1)
        let nodes: Vec<BodyExpressionId> = slots.iter().enumerate().filter_map(|(at, slot)| slot.filter(|value| at == 0 || !self.state.design.names_none(*value))).collect();
        // a function body admits what its call site admits (Appendix B.2.1, row 24): a probe there is no fault in itself, and
        // a call that reads it where a position admits less is that position's code, at the call
        let typed = self.probe_natures(&nodes, file);
        let natures: Vec<DeclarationId> = typed.iter().filter_map(|operand| match operand {
            CheckedType::Node(nature) => Some(*nature),
            _ => None,
        }).collect();
        // the bounds of the probe's first parameter judge the first operand, a node of a nature or a nature parameter of the
        // definition (§6 rule 10): a miss is an unsatisfied bound, `E0187`
        if let Some(function) = self.probe_function(*callee)
            && let Some(first) = typed.first()
            && !self.probe_function_reads(function, *callee, first, role, file, target)
        {
            return None;
        }
        if natures.windows(2).any(|w| w[0] != w[1]) {
            self.coded(file, "E0240", node.span, "the nodes of a probe have different natures".to_string(), "nodes of two natures");
            return None;
        }
        // a flow probe is a value like a potential probe (§6 rule 5, SM-10): whether a solve gives it a value is elaboration's (`branch_flows.rs`)
        Some(CheckedType::F64)
    }

    /// The arguments of the probe `expr` in the slots of the parameters of the function its callee names: a probe is first a
    /// call of that function, so its arguments bind as those of every call do (`E0140`, `E0141`, §3.2), and the probe reads
    /// its nodes in the order of the parameters. `None` after a binding error.
    fn probe_slots(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, args: &[BodyArgument]) -> Option<Vec<Option<BodyExpressionId>>> {
        let function = self.probe_function(callee)?;
        let (params, _) = self.expressions().declared_signature(function)?;
        let parameters = CallParameters::declared(&mut self.expressions(), function, 0, &params);
        let binding = self.expressions().bind_arguments(expr, &parameters, args);
        self.expressions().record_binding(expr, binding, None)
    }

    /// The function a probe's callee `callee` names: `potential`, `flow` or a probe function written in MSL.
    fn probe_function(&self, callee: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(callee).kind else { return None };
        match self.state.design.path_node(*path).segments.last()?.resolution {
            PomResolution::Declaration(function) => Some(function),
            _ => None,
        }
    }

    /// The type of each node `nodes` of a probe, in order: a node of its nature, or a nature parameter of the definition
    /// (checked once, against its bounds). An operand that stands for no known nature (`gnd`, a handle generic over a nature
    /// left to its caller, the optional second node) is left out; one that is no node is a mismatch.
    fn probe_natures(&mut self, nodes: &[BodyExpressionId], file: crate::pom::FileId) -> Vec<CheckedType> {
        let mut natures = Vec::new();
        for (place, value) in nodes.iter().enumerate() {
            match self.expressions().infer(*value) {
                Some(node @ CheckedType::Node(_)) => natures.push(node),
                Some(CheckedType::AnyNode) => {}
                Some(generic) if self.modules().is_nature_parameter(&generic) => natures.push(generic),
                // the optional second node of a probe function: a value that may be left out, over a node
                Some(optional) if self.is_optional_node(&optional) => {}
                // a value in the place of the carrier, the first node, does not satisfy the bound that says what is read (§5.3.12); an
                // array is a mistake of shape, and a value in the place of `b` is no node: both are mismatches
                Some(found) if place == 0 && !matches!(found, CheckedType::Array(..)) => self.refuse_value_as_carrier(*value, &found, file),
                Some(other) => {
                    let span = self.state.design.expression_node(*value).span;
                    self.checker.mismatch_text(file, span, "a node", &other.name(self.checker.state.design));
                }
                None => {}
            }
        }
        natures
    }

    /// `E0187` for `value`, of the type `found`, in the place of the carrier a probe reads (§5.3.12): the help names the signal
    /// that replaces the expression.
    fn refuse_value_as_carrier(&mut self, value: BodyExpressionId, found: &CheckedType, file: crate::pom::FileId) {
        let design = self.state.design;
        let span = design.expression_node(value).span;
        let written = design.file_data(file).text.get(span.range()).unwrap_or("expr");
        let message = format!("a probe reads a carrier, and this is a value of type `{}`: a value has no potential and no flow, so it does not satisfy the bound of the probe (§5.3.12)", found.name(design));
        let help = format!("give the value a carrier: `signal q: Tracked; potential(q) +> {written};`, then read `q`");
        self.report(file, crate::msl::Diagnostic::new("E0187", message, span, "a value in the place of a carrier").with_help(help));
    }

    /// Whether the probe function `function` reads a node of the type `operand` (a node or a nature parameter): it satisfies the
    /// bounds of the function's first parameter. A miss is `E0187`, an unsatisfied bound (§6 rule 10); a flow contribution to a
    /// nature without `flow` is `E0413` (§11 rule 11).
    fn probe_function_reads(&mut self, function: DeclarationId, callee: BodyExpressionId, operand: &CheckedType, role: ProbeRole, file: crate::pom::FileId, target: bool) -> bool {
        let super::probe_functions::ProbeVerdict::Refused(bound) = self.probe_function_admits(function, operand) else { return true };
        let span = self.state.design.expression_node(callee).span;
        let written = match &self.state.design.expression_node(callee).kind {
            BodyExpressionKind::Path(path) => self.state.design.path_node(*path).segments.last().map_or_else(String::new, |segment| segment.name.text.clone()),
            _ => String::new(),
        };
        let nature_name = operand.name(self.state.design);
        let lacks_flow = matches!(operand, CheckedType::Node(nature) if !NatureRules::of(self.state.design, *nature).flow);
        if target && role == ProbeRole::Flow && lacks_flow {
            let message = format!("a flow contribution needs a nature with a `flow`: `{nature_name}` has none, so `{written}` cannot be contributed to it (§11 rule 11)");
            self.coded(file, "E0413", span, message, "no flow on this nature");
        } else {
            let message = format!("`{written}` reads a node whose nature implements `{bound}`, and `{nature_name}` does not satisfy that bound (§6 rule 10)");
            self.coded(file, "E0187", span, message, "an unsatisfied bound");
        }
        false
    }

    /// Record the placement of a core module as a position when `class` says it places instances: in a reaction body, a `fn` or
    /// a closure it is a position of row 22 or 24 of T1, which the judge reports (`E0350`). What a core primitive's stage
    /// exceeds is the stage of the position it stands in, which the judge reports too (`E0450`, rows 20, 22 and 24).
    fn note_core_placement(&mut self, class: PlacementClass, expr: BodyExpressionId) {
        if class == PlacementClass::Structure {
            let context = self.state.values.context();
            MisplacedPlacement::note(&mut self.state.positions, context, expr);
        }
    }

    /// The role (`potential` or `flow`) a probe `callee(args)` reads: `potential`, `flow`, or the probe function the callee
    /// names (§6 rule 4). Which natures it reads is the bound of the probe function's first parameter, checked apart.
    /// `None` once the probe was refused.
    fn probe_access(&mut self, callee: BodyExpressionId, span: crate::msl::Span, file: crate::pom::FileId) -> Option<ProbeRole> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(callee).kind else { return None };
        let res = self.state.design.path_node(*path).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution);
        let form = match res {
            PomResolution::Declaration(_) => match self.state.design.probe_role(res) {
                Some(role) => return Some(role),
                None => AnalogForm::ProbeThroughThisName,
            },
            PomResolution::PreludeFamily { .. } | PomResolution::Ground => AnalogForm::ProbeThroughThisName,
            PomResolution::Deferred(_) | PomResolution::Unresolved => AnalogForm::ProbeThroughUnresolvedName,
        };
        self.refuse(file, span, form);
        None
    }

    /// A placement of a core module of `std/core.msl` (§14): where it may stand is the placement its declared stage gives
    /// it (`E0350`, `E0352`, `E0450`, `E0323`), a module with an `Event` result stands in an event position only (`E0443`,
    /// §13 rule 10), and its arguments bind to the ports its declaration writes (§3.2). The arguments of a core module are
    /// read through a result with a direct dependence (§8.3.6): a `let` that reads itself through one is a cycle with no
    /// unknown in it, except through `last_accepted`, whose result has none (§14.15.3).
    pub(in crate::types) fn core_module_call(&mut self, expr: BodyExpressionId, module: DeclarationId, item: LanguageItem, args: &[BodyArgument]) -> Option<CheckedType> {
        let name = self.state.design.declaration_data(module).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let (params, result) = self.core_module_signature(module)?;
        if result == CheckedType::Event && self.state.values.event_slot() != Some(expr) {
            // an event source in a reaction body or a function body is a placement there (`E0350`, rows 22 and 24 of T1); the
            // expression may be typed again outside that context, where it is already a position the judge reports
            let context = self.state.values.context();
            if MisplacedPlacement::note(&mut self.state.positions, context, expr) {
                for arg in args {
                    self.expressions().infer(arg.value);
                }
            } else if !self.state.positions.holds_misplaced(expr) {
                self.carriers().core_event_out_of_place(expr, &name, args);
            }
            return None;
        }
        let class = StageContract::of(self.state.design, module).placement();
        self.note_core_placement(class, expr);
        self.state.result.callees.insert(expr, Callee::CoreModule(item));
        let parameters = CallParameters::declared(&mut self.expressions(), module, 0, &params);
        // `last_accepted`'s result has no direct dependence on its input (§14.15.3); every other core module's has (§8.3.6)
        let placement = if item == LanguageItem::LastAccepted { OpenPlacement::AcceptedPast } else { OpenPlacement::DirectCore };
        self.state.modules.begin_placement(placement);
        let bound = self.expressions().bind_and_check(expr, &parameters, &params, args, None);
        self.state.modules.end_placement();
        let (design, bound, context) = (self.state.design, bound?, self.state.values.context());
        ConstArguments::note(&mut self.state.positions, design, module, &bound);
        AnalysisArguments::note(&mut self.state.positions, design, module, &bound);
        CrossToleranceArguments::note(&mut self.state.positions, design, module, &bound);
        if item == LanguageItem::At {
            self.carriers().scheduled_time(args);
        }
        if item == LanguageItem::Delay {
            DelayArguments::note(&mut self.state.positions, &bound);
        }
        ContinuousInputs::note(&mut self.state.positions, design, context, module, &bound);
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

    /// A call of a core function of `std/core.msl` (§14): where it may stand is the placement its declared stage gives
    /// it (`E0450`, `E0323`), and its arguments bind to the parameters its declaration writes (§3.2). `ddx` and
    /// `analysis` judge their argument themselves (`E0451`, `P0001`).
    pub(in crate::types) fn core_function_call(&mut self, expr: BodyExpressionId, function: DeclarationId, item: LanguageItem, args: &[BodyArgument]) -> Option<CheckedType> {
        let class = StageContract::of(self.state.design, function).placement();
        self.note_core_placement(class, expr);
        self.state.result.callees.insert(expr, Callee::CoreFunction(item));
        match item {
            LanguageItem::AnalysisFunction => return self.analysis_call(expr, args),
            _ => {}
        }
        let (params, result) = self.expressions().declared_signature(function)?;
        let parameters = CallParameters::declared(&mut self.expressions(), function, 0, &params);
        let probes = self.probe_bounded_slots(function);
        self.state.modules.begin_placement(OpenPlacement::DirectCore);
        let bound = self.bind_core_arguments(expr, &parameters, &params, args, &probes);
        self.state.modules.end_placement();
        let (design, bound) = (self.state.design, bound?);
        ConstArguments::note(&mut self.state.positions, design, function, &bound);
        Some(result)
    }

    /// The slots of the parameters of `function` whose type is a type parameter bounded by `Probe` (`ddx<P: Probe>`): an
    /// argument checked against such a bound is the reference to its branch, and anywhere else a probe call is its `f64`
    /// value (§14.2.2).
    fn probe_bounded_slots(&mut self, function: DeclarationId) -> Vec<usize> {
        let design = self.state.design;
        let signature = GenericSignature::of(design, function);
        let parameters = design.declaration_data(function).children.iter().copied().filter(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::FnParam(FnParamData::Named { .. })));
        let is_probe_bound = |bound: &GenericBound| matches!(bound, GenericBound::Trait { declaration, .. } if design.language_items().item(*declaration) == Some(LanguageItem::Probe));
        parameters
            .enumerate()
            .filter(|(_, parameter)| match design.declared_type(*parameter).map(|ty| design.type_resolution(ty)) {
                Some(PomResolution::Declaration(generic)) => signature.parameters().iter().any(|candidate| candidate.declaration == generic && candidate.bounds.iter().any(is_probe_bound)),
                _ => false,
            })
            .map(|(slot, _)| slot)
            .collect()
    }

    /// [`crate::types::value::ExpressionTyping::bind_arguments`] for a core function: the arguments of the slots `probes` are checked against their
    /// `P: Probe` bound, the others against their parameter's type in `params`.
    fn bind_core_arguments(&mut self, expr: BodyExpressionId, parameters: &CallParameters, params: &[CheckedType], args: &[BodyArgument], probes: &[usize]) -> Option<Vec<Option<BodyExpressionId>>> {
        let binding = self.expressions().bind_arguments(expr, parameters, args);
        for (value, slot) in &binding.bound {
            if probes.contains(slot) {
                self.probe_bound_argument(*value);
            } else {
                self.expressions().check_argument(*value, &params[*slot]);
            }
        }
        self.expressions().record_binding(expr, binding, None)
    }

    /// The argument `value` checked against a `P: Probe` bound: a probe call of a potential or a flow of a branch of this
    /// module is the reference to that branch, and anything else (`p.inflow()`, a value, a handle) is `E0451`.
    fn probe_bound_argument(&mut self, value: BodyExpressionId) {
        if self.state.design.call_is_probe(value) {
            self.state.result.expressions[value.index()] = self.probe(value, true);
            return;
        }
        let file = self.file_of_expression(value);
        let at = self.state.design.expression_node(value).span;
        self.coded(file, "E0451", at, "an argument checked against a `Probe` bound must be a probe call of a potential or a flow of a branch of this module (§14.2.2); `p.inflow()` is not accepted".to_string(), "not a probe call");
        self.expressions().infer(value);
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
