//! The functions over a carrier (Part IV §14 rule 3a): `ddt`, `delay`, `convolve` and `last_accepted` read the past of the
//! potential of a branch, which the solver keeps for the carrier; `cross` compares its last two solutions and `limit` its last two
//! iterates. The first parameter and `b` name the branch as a probe's nodes do; a value has no past, so an `f64` in the place of a
//! carrier is an unsatisfied bound (`E0187`, §5.3.12). The other arguments are expressions, bound and staged as those of a core
//! module are. A call places nothing: it stands wherever a probe stands, and the `Event` of a `cross` is judged where it stands
//! as the one of an edge is (§13 rule 22).

use crate::pom::{BodyArgument, BodyExpressionId, BodyExpressionKind, DeclarationId, FileId, LanguageItem, PomResolution, ProbeRole};
use crate::types::module::tables::OpenPlacement;
use crate::types::stage::{AnalysisArguments, ConstArguments, ContinuousInputs, CrossToleranceArguments, DelayArguments};
use crate::types::value::call::CallParameters;
use crate::types::{Callee, CheckedType};

use super::probe_functions::ProbeVerdict;
use super::AnalogTyping;

impl AnalogTyping<'_, '_> {
    /// A call of `function`, a function over a carrier: its result, once its carriers are nodes of one nature that satisfies the
    /// bounds of its first parameter and its other arguments fit their parameters. `None` after a diagnostic.
    pub(in crate::types) fn carrier_call(&mut self, expr: BodyExpressionId, function: DeclarationId, item: LanguageItem, args: &[BodyArgument]) -> Option<CheckedType> {
        self.state.result.callees.insert(expr, Callee::Core(item));
        let (declared, result) = self.expressions().declared_signature(function)?;
        // the kernel of `convolve` and the `f` of `limit` are parameters bounded by `Fn(P) -> R`: each takes a function or a closure of that type (§3.8.6)
        let params: Vec<CheckedType> = declared.into_iter().map(|ty| match ty {
            CheckedType::Param(parameter) => self.generics().callable_of(parameter).unwrap_or(ty),
            ty => ty,
        }).collect();
        let parameters = CallParameters::declared(&mut self.expressions(), function, 0, &params);
        let binding = self.expressions().bind_arguments(expr, &parameters, args);
        let carriers = self.state.design.carrier_parameters(function);
        self.state.modules.begin_placement(OpenPlacement::DirectCore);
        for (value, slot) in binding.bound.clone() {
            if !carriers.contains(&slot) {
                self.expressions().check_argument(value, &params[slot]);
            }
        }
        let bound = self.expressions().record_binding(expr, binding, None);
        let read = bound.as_ref().is_some_and(|slots| self.reads_carriers(expr, function, &carriers, slots));
        self.state.modules.end_placement();
        let mut operands = bound?;
        if !read {
            return None;
        }
        carriers.iter().for_each(|slot| operands[*slot] = None);
        self.note_operands(function, item, &operands);
        Some(result)
    }

    /// Records the arguments `operands` of a call of `function` other than its carriers, one entry per parameter, as the positions
    /// their parameters make them (Appendix B.2.1, rows 1, 15, 17, 19 and 20).
    fn note_operands(&mut self, function: DeclarationId, item: LanguageItem, operands: &[Option<BodyExpressionId>]) {
        let (design, context) = (self.state.design, self.state.values.context());
        ConstArguments::note(&mut self.state.positions, design, function, operands);
        AnalysisArguments::note(&mut self.state.positions, design, function, operands);
        CrossToleranceArguments::note(&mut self.state.positions, design, function, operands);
        if item == LanguageItem::Delay {
            let state = &mut self.state;
            DelayArguments::note(&mut state.positions, design, state.analog.bindings(), (&state.result.expressions, &state.result.callees), operands);
        }
        ContinuousInputs::note(&mut self.state.positions, design, context, function, operands);
    }

    /// Whether the slots `carriers` of the call `call` of `function` hold nodes of one nature (`E0240`) that satisfies the bounds of the
    /// first parameter (`E0187`); a value in the place of the carrier is `E0187`, and one in the place of `b` is no node, `E0180`,
    /// as is a node written `None` or `Some(..)` (§3.2.8).
    fn reads_carriers(&mut self, call: BodyExpressionId, function: DeclarationId, carriers: &[usize], slots: &[Option<BodyExpressionId>]) -> bool {
        if self.expressions().refuse_optional_nodes(carriers.iter().filter_map(|slot| slots[*slot])) {
            return false;
        }
        let file = self.file_of_expression(call);
        let named: Vec<(usize, BodyExpressionId)> = carriers.iter().filter_map(|slot| Some((*slot, slots[*slot]?))).collect();
        let mut natures = Vec::new();
        let mut fits = true;
        for (slot, value) in named {
            match self.expressions().infer(value) {
                Some(CheckedType::AnyNode) => {}
                Some(node) if matches!(node, CheckedType::Node(_)) || self.modules().is_nature_parameter(&node) => natures.push(node),
                Some(optional) if self.is_optional_node(&optional) => {}
                Some(found) if slot == 0 => {
                    self.refuse_value_for_a_carrier(function, value, &found, file);
                    fits = false;
                }
                Some(found) => {
                    let (design, at) = (self.state.design, self.state.design.expression_node(value).span);
                    self.checker.mismatch_text(file, at, "a node", &found.name(design));
                    fits = false;
                }
                None => fits = false,
            }
        }
        if !fits {
            return false;
        }
        let span = self.state.design.expression_node(call).span;
        if let Some(first) = natures.first()
            && let ProbeVerdict::Refused(bound) = self.probe_function_admits(function, first)
        {
            let message = format!("`{}` reads a carrier whose nature implements `{bound}`, and `{}` does not satisfy that bound (§6 rule 10)", self.function_name(function), first.name(self.state.design));
            self.coded(file, "E0187", span, message, "an unsatisfied bound");
            return false;
        }
        if natures.windows(2).any(|pair| pair[0] != pair[1]) {
            let message = format!("the nodes of the branch `{}` reads have different natures", self.function_name(function));
            self.coded(file, "E0240", span, message, "nodes of two natures");
            return false;
        }
        true
    }

    /// `E0187` for `value`, of the type `found`, in the place of the carrier of a call of `function`, a probe function or a
    /// function over a carrier (§5.3.12): the help names the signal that replaces the expression.
    pub(super) fn refuse_value_for_a_carrier(&mut self, function: DeclarationId, value: BodyExpressionId, found: &CheckedType, file: FileId) {
        let design = self.state.design;
        let name = self.function_name(function);
        let span = design.expression_node(value).span;
        let written = design.file_data(file).text.get(span.range()).unwrap_or("expr");
        let (read, lacking) = if design.probe_role(PomResolution::Declaration(function)).is_some() { ("a node", "is no carrier") } else { ("the past of a carrier", "has no past") };
        let message = format!("`{name}` reads {read}, and this is a value of type `{}`: a value {lacking}, so it does not satisfy `Continuous` (§5.3.12)", found.name(design));
        let help = match self.probed_nodes(value) {
            Some(nodes) => format!("name the branch the probe reads: `{name}({nodes})`"),
            None => format!("give the value a carrier: `signal q: Tracked; potential(q) +> {written};`, then `{name}(q)`"),
        };
        self.report(file, crate::msl::Diagnostic::new("E0187", message, span, "a value in the place of a carrier").with_help(help));
    }

    /// The nodes the potential probe `value` names, as written; `None` for any other expression.
    fn probed_nodes(&self, value: BodyExpressionId) -> Option<String> {
        let design = self.state.design;
        let BodyExpressionKind::Call { callee, arguments, .. } = &design.expression_node(value).kind else { return None };
        let BodyExpressionKind::Path(path) = &design.expression_node(*callee).kind else { return None };
        let resolution = design.path_node(*path).segments.last()?.resolution;
        if design.probe_role(resolution) != Some(ProbeRole::Potential) {
            return None;
        }
        let text = &design.file_data(self.file_of_expression(value)).text;
        let nodes: Option<Vec<&str>> = arguments.iter().map(|argument| text.get(design.expression_node(argument.value).span.range())).collect();
        nodes.map(|nodes| nodes.join(", "))
    }

    /// The name the function `function` is declared with.
    fn function_name(&self, function: DeclarationId) -> String {
        self.state.design.declaration_data(function).name.as_ref().map_or_else(String::new, |name| name.text.clone())
    }
}
