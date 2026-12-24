//! Analog forms: probes (`v(a, b)`, `potential`), contributions (`+>`) and the core primitives
//! `std/core.msl` declares (the core modules `limit`, `noise`, `cross`, .., the functions `ac_stim`, `bound_step` and the
//! environment functions of §14.4).

use crate::pom::{BodyArgument, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, BodyTypeId, LanguageItem, ProbeRole, PomResolution};

use crate::refusal::RefusedForm;
use crate::types::check::TypeCheckContext;
use crate::types::stage::{ConstArguments, ContinuousInputs, MisplacedPlacement, PlacementClass, StageContract};
use super::AnalogTyping;
use super::nature_rules::NatureRules;
use crate::types::generics::generics::GenericBound;
use crate::types::{Callee, CheckedType};
use crate::types::value::call::CallParameters;

impl AnalogTyping<'_, '_> {
    /// The statement `lhs +> rhs;`: `lhs` is a probe of a branch (`E0410`), `rhs` is an `f64`
    /// (`E0417`).
    pub(in crate::types) fn contribution(&mut self, file: crate::pom::FileId, span: crate::msl::Span, lhs: BodyExpressionId, rhs: BodyExpressionId) {
        if self.state.values.context() != TypeCheckContext::Analog {
            self.broken_invariant(file, span, "a contribution outside an `analog` block passed the placement check");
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
        let nodes: Vec<BodyExpressionId> = slots.into_iter().flatten().collect();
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
        let slots = self.expressions().record_binding(expr, binding, None)?;
        (!self.expressions().refuse_optional_nodes(slots.iter().copied().flatten())).then_some(slots)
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

    /// The role (`potential` or `flow`) a probe `callee(args)` reads: `potential`, `flow`, or the probe function the callee
    /// names (§6 rule 4). Which natures it reads is the bound of the probe function's first parameter, checked apart.
    /// `None` once the probe was refused.
    fn probe_access(&mut self, callee: BodyExpressionId, span: crate::msl::Span, file: crate::pom::FileId) -> Option<ProbeRole> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(callee).kind else { return None };
        let res = self.state.design.path_node(*path).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution);
        let role = self.state.design.probe_role(res);
        if role.is_none() {
            self.broken_invariant(file, span, "a probe through a name that is no probe function reached the checker");
        }
        role
    }

    /// Whether the placement `expr` of the core module `module` stands where none goes, once recorded for the judge (`E0350`,
    /// rows 22 and 24 of T1). `at`, whose result is an `Event`, is placed where a module is (§13 rule 10), and in an
    /// event position too, where the event is judged as any `Event` (`E0441`); the body of a function places one only when its result
    /// is an `Event`. A core module whose stage says it is structure is
    /// recorded, and its arguments are typed all the same: what its stage exceeds is the position's own row (`E0450`, row 22).
    pub(in crate::types) fn core_module_is_misplaced(&mut self, expr: BodyExpressionId, module: DeclarationId, args: &[BodyArgument]) -> bool {
        let context = self.state.values.context();
        let gives_event = self.modules().placement_type(module) == Some(CheckedType::Event);
        if gives_event && (self.state.values.event_slot() != Some(expr) || self.state.values.in_body_that_gives_no_event()) {
            // the expression may be typed again outside that context, where it is already a position the judge reports
            if MisplacedPlacement::note(&mut self.state.positions, context, expr) {
                for arg in args {
                    self.expressions().infer(arg.value);
                }
                return true;
            }
            return self.state.positions.holds_misplaced(expr);
        }
        if StageContract::of(self.state.design, module).placement() == PlacementClass::Structure {
            MisplacedPlacement::note(&mut self.state.positions, context, expr);
        }
        false
    }

    /// The type an argument of the core module `module` takes at a port declared `written`.
    pub(in crate::types) fn core_port_type(&mut self, module: DeclarationId, written: BodyTypeId) -> Option<CheckedType> {
        // the types of a generic module are its parameters (`CheckedType::Param`), as in a generic signature
        let generic_item = self.state.design.declaration_data(module).generics_span.map(|_| module);
        let outer = self.state.generics.replace_generic_item(generic_item);
        let declared = self.expressions().lower_type(written);
        self.state.generics.replace_generic_item(outer);
        declared
    }

    /// The arguments `slots` holds for the ports of the core module `module`, which is `item`, recorded as positions of the rows
    /// their declarations give them: a `#[stage(const)]` limit its own row, `at` row 14, any other input row 20 (Appendix B.2.1).
    pub(in crate::types) fn note_core_inputs(&mut self, module: DeclarationId, item: LanguageItem, args: &[BodyArgument], slots: &[Option<BodyExpressionId>]) {
        let (design, context) = (self.state.design, self.state.values.context());
        ConstArguments::note(&mut self.state.positions, design, module, slots);
        if item == LanguageItem::At {
            self.carriers().scheduled_time(args);
        }
        ContinuousInputs::note(&mut self.state.positions, design, context, module, slots);
    }

    /// The argument `value` checked against a `P: Probe` bound: a probe call of a potential or a flow of a branch of this
    /// module is the reference to that branch, and anything else (`p.inflow()`, a value, a handle) is `E0451`.
    pub(in crate::types) fn probe_bound_argument(&mut self, value: BodyExpressionId) {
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
    /// tell which analysis runs (`is_static()` tells an equilibrium solve). Any other argument is `E0180`.
    pub(in crate::types) fn analysis_call(&mut self, expr: BodyExpressionId, args: &[BodyArgument]) -> Option<CheckedType> {
        self.state.result.callees.insert(expr, Callee::Core(LanguageItem::AnalysisFunction));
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
            let at = self.state.design.expression_node(arg.value).span;
            let found = match resolution {
                Some(PomResolution::Declaration(declaration)) => {
                    let data = self.state.design.declaration_data(declaration);
                    let name = data.name.as_ref().map_or_else(String::new, |name| format!("{}, a ", name.text));
                    format!("{name}{}", RefusedForm::declaration_name(&data.kind))
                }
                _ => "another expression".to_string(),
            };
            self.mismatch_text(file, at, "a variant of `Analysis`, written by its name (§14.4)", &found);
            return None;
        }
        Some(CheckedType::Bool)
    }
}
