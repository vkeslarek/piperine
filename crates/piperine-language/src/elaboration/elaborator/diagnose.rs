//! What the run reports: the diagnostic of a position, a refusal by form, and the faults of the constant evaluator turned into the diagnostic of the position they sit in.

use crate::elaboration::constants::ConstFault;
use super::Elaboration;
use crate::elaboration::value::state::OuterCall;
use crate::msl::{Diagnostic, ForeignLabel};
use crate::refusal::{Refusal, RefusedForm};
use crate::msl::Span;
use crate::pom::{BodyExpressionId, DesignDiagnostic, FileId};
use crate::types::{CheckedType, RangeLength};

impl<'d, 't> Elaboration<'d, 't> {
    /// The name of the `const` item `fault` sits in and what is wrong with it, when the fault is
    /// one §3.9.2 makes `E0188`: a `const` initializer that reads a run value, a `const` that
    /// depends on itself, or a `const` without a value outside a trait.
    fn const_item_fault(&self, fault: &ConstFault) -> Option<(String, String)> {
        let named = |decl: crate::pom::DeclarationId| self.state.design.declaration_data(decl).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        match fault {
            ConstFault::NoValue { declaration: decl } if !self.state.constants.is_trait_item(*decl) => Some((named(*decl), "it has no value".to_string())),
            ConstFault::Cyclic { constant, chain, .. } => Some((named(*constant), format!("it depends on itself, {} (§3.9.5)", chain.spelled(self.state.design)))),
            ConstFault::NotConstant { constant, what, .. } => Some((named(*constant), format!("it reads {what}"))),
            _ => None,
        }
    }

    /// Report `fault`, found while folding `position` (`"a param default"`, `"a node's initial
    /// value"`): anything that needs a run is `E0321`, a panic
    /// (an integer division by zero) is `E0104` (§1 rule 11), a read of a param no value is bound to is a broken invariant
    /// (`P0004`), and a value with no constant at
    /// elaboration (the argument of a function that has none) is `E0321` like any other value only a run gives.
    ///
    /// A fault found inside the initializer of a `const` item is `E0188` naming the `const`
    /// (§3.9.2): a read of something only a run gives, a `const` without a value outside a trait,
    /// a `const` that depends on itself. A param default keeps `E0321`.
    pub(in crate::elaboration) fn const_fault(&mut self, fault: &ConstFault, position: &str) {
        let (file, span) = match fault {
            ConstFault::NoValue { declaration: decl } => {
                let data = self.state.design.declaration_data(*decl);
                (data.file, data.span)
            }
            other => {
                let expr = other.expression().map(|e| self.state.design.expression_node(e));
                let span = expr.map_or_else(Default::default, |e| e.span);
                let file = expr.map_or(crate::pom::FileId(0), |e| self.state.design.declaration_data(e.owner).file);
                (file, span)
            }
        };
        if let Some((name, reason)) = self.const_item_fault(fault) {
            let message = format!("the `const` `{name}` is not a const expression: {reason}");
            self.report(file, Diagnostic::new("E0188", message, span, "not a const expression"));
            return;
        }
        match fault {
            // Reported above as E0188.
            ConstFault::Cyclic { .. } | ConstFault::NotConstant { .. } => {}
            // §20: the file of an `include_str!` has no text.
            ConstFault::File { fault, .. } => self.report(file, Diagnostic::new(fault.code(), fault.message(), span, "the file named here")),
            // a fault with a code of its own: a parsed text (§22.6.4, `E0614`, `E0706`), an item no `impl` of the instance writes (`E0161`)
            ConstFault::Coded { code, message, label, .. } => self.report(file, Diagnostic::new(code, message.clone(), span, *label)),
            ConstFault::UnboundParam { .. } => self.broken_invariant(file, span, &format!("{position} reads a param no value is bound to")),
            ConstFault::Dynamic { what, .. } => {
                let message = format!("{position} is not an expression over params and constants: it reads {what}");
                self.report(file, Diagnostic::new("E0321", message, span, "not constant"));
            }
            ConstFault::NoValue { .. } => self.broken_invariant(file, span, &format!("{position} reads a `const` without a value")),
            ConstFault::Ungenerated { message, .. } => self.report(file, Diagnostic::new("E0342", message.clone(), span, "no such generated item")),
            ConstFault::Waiting { .. } => self.broken_invariant(file, span, &format!("{position} reads an item of an instance whose value was never found")),
            ConstFault::Leaves { .. } => self.broken_invariant(file, span, &format!("{position} leaves a loop or a function it does not stand in")),
            ConstFault::Internal { what, .. } => self.report(file, Diagnostic::new("P0004", format!("internal error: {what}"), span, "this is a bug in the elaborator, not in the model")),
            ConstFault::Panic { what, .. } => {
                let message = format!("{position} panics while it is evaluated at elaboration: {what}");
                self.report(file, Diagnostic::new("E0104", message, span, "panics"));
            }
        }
    }

    /// Records `diagnostic`, once: a construct lowered more than once (a guard and its arm's body)
    /// reports the same refusal at the same place twice, which is one finding.
    pub(in crate::elaboration) fn report(&mut self, file: FileId, diagnostic: Diagnostic) {
        // said once, whether or not an earlier saying of it was labelled with the call that reached it
        let said = self.state.diagnostics.iter().any(|seen| seen.file == file && Diagnostic { foreign: Vec::new(), ..seen.diagnostic.clone() } == diagnostic);
        if !said {
            self.state.diagnostics.push(DesignDiagnostic { file, diagnostic });
        }
    }

    /// Labels `site` on each diagnostic of `file` reported since there were `before`: the user's call that reaches
    /// that file.
    pub(in crate::elaboration) fn label_call(&mut self, before: usize, file: FileId, site: Option<OuterCall>) {
        let Some(site) = site else { return };
        let label = self.call_label(site);
        for found in self.state.diagnostics.iter_mut().skip(before).filter(|found| found.file == file && found.diagnostic.foreign.is_empty()) {
            found.diagnostic.foreign.push(label.clone());
        }
    }

    /// Labels with `site`, the call that left the file of `caller`, each diagnostic of another file reported since there were `before`:
    /// the function it reaches is lowered once, where its first call stands. A call further in labelled it first; the outermost, the
    /// user's, replaces that label.
    pub(in crate::elaboration) fn label_first_call(&mut self, before: usize, caller: FileId, site: OuterCall) {
        let label = self.call_label(site);
        for found in self.state.diagnostics.iter_mut().skip(before).filter(|found| found.file != caller) {
            let foreign = &mut found.diagnostic.foreign;
            if foreign.iter().all(|held| held.label == label.label) {
                *foreign = vec![label.clone()];
            }
        }
    }

    /// The label of the call `site` in its own file.
    pub(in crate::elaboration) fn call_label(&self, site: OuterCall) -> ForeignLabel {
        let data = self.state.design.file_data(site.file);
        ForeignLabel { name: data.name.clone(), text: data.text.clone(), span: site.span, label: "reached from this call".to_string() }
    }

    /// Whether `ty`, written or read at `span`, holds an array past the limit of Appendix C.2.1: `E0104` naming its length. The
    /// checker refuses a length it knows; this is one the generic arguments or the params of the instance give.
    pub(in crate::elaboration) fn refuse_array_past_limit(&mut self, file: FileId, span: Span, ty: &CheckedType) -> bool {
        let Some(message) = ty.array_past_limit() else { return false };
        self.report(file, Diagnostic::new("E0104", message, span, "too many elements"));
        true
    }

    /// Refuses the value or the name at `span`, whose type `checked` no run holds a value of: `E0112` for a type of nodes or of
    /// templates (§3.1.5, §8.4.6), `E0104` for one that holds an array past the limit of Appendix C.2.1 in this instance, `E0188` for one
    /// written over a constant that has no value in it. A value the
    /// checker gave no type is an internal error, for elaboration runs over a checked design alone.
    pub(in crate::elaboration) fn refuse_type_with_no_value(&mut self, file: FileId, span: Span, checked: Option<&CheckedType>) {
        match checked {
            Some(ty) if self.refuse_array_past_limit(file, span, ty) => {}
            Some(ty) if let Some(constant) = ty.constant_left_open() => self.refuse_constant_with_no_value(constant),
            Some(ty) => {
                let message = format!("a value of type `{}` is held where the code runs, and a run holds none: a node is named and a template is placed (§3.1.5, §8.4.6)", ty.name(self.state.design));
                self.report(file, Diagnostic::new("E0112", message, span, "a type with no value at run time"));
            }
            None => self.broken_invariant(file, span, "a value the type checker gave no type reaches elaboration"),
        }
    }

    /// `E0188` for `constant`, an array length or a const argument of a type, which has no value in the body being lowered: the message
    /// says what it reads. A fault of the evaluation itself keeps its own code.
    fn refuse_constant_with_no_value(&mut self, constant: BodyExpressionId) {
        let constant = match RangeLength::of(self.state.design, constant) {
            Some(range) => match range.bounds().find(|bound| self.state.constants.integer(*bound).is_none()) {
                Some(bound) => bound,
                None => return self.refuse_range_outside(constant),
            },
            None => constant,
        };
        let params = self.state.constants.frame_params().clone();
        let reason = match self.state.constants.value(constant, &params) {
            Ok(_) => "it counts nothing".to_string(),
            Err(ConstFault::Dynamic { what, .. }) => format!("it reads {what}"),
            Err(ConstFault::UnboundParam { param, .. }) => {
                let name = self.state.design.declaration_data(param).name.as_ref().map_or("", |name| name.text.as_str());
                format!("it reads the param `{name}`, which has no value here")
            }
            Err(fault) => return self.const_fault(&fault, "the constant a type is written over"),
        };
        let node = self.state.design.expression_node(constant);
        let (file, span) = (self.state.design.declaration_data(node.owner).file, node.span);
        self.report(file, Diagnostic::new("E0188", format!("a length or a const argument of a type is a constant, and this expression is not one: {reason} (§1.2.5, §8.1.2)"), span, "not a constant"));
    }

    /// `E0104` for the range `range` of an array, whose bounds are numbers here and leave the array, or start after their end (§1.5.25).
    fn refuse_range_outside(&mut self, range: BodyExpressionId) {
        let node = self.state.design.expression_node(range);
        let (file, span) = (self.state.design.declaration_data(node.owner).file, node.span);
        let message = "the range is outside its array for these arguments, or starts after its end (§1.5.25)".to_string();
        self.report(file, Diagnostic::new("E0104", message, span, "range index out of bounds"));
    }

    /// What the builder gave back, or `P0004` for a body id it never handed out (a bug of the elaborator, not of the model);
    /// `None` after the diagnostic.
    pub(in crate::elaboration) fn built<T>(&mut self, result: Result<T, piperine_ir::BuildError>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(error) => {
                self.internal_error(&error.to_string());
                None
            }
        }
    }

    /// `P0004`: an invariant of the elaborator broken (a bug in it, not in the model), reported at the module of the body being
    /// lowered; the run then gives no `Ir`, as for an ill-formed one (`well_formed`).
    pub(in crate::elaboration) fn internal_error(&mut self, what: &str) {
        // every lowering runs with frame 0 set; before one, the body asked for (`lowering`) names the module
        let module = self.state.structure.frames.first().map(|frame| frame.module).or_else(|| self.state.structure.lowering.as_ref().map(|key| key.module));
        let (file, span) = match module {
            Some(module) => {
                let data = self.state.design.declaration_data(module);
                (data.file, data.name.as_ref().map_or(data.span, |n| n.span))
            }
            None => (FileId(0), Span::default()),
        };
        self.report(file, Diagnostic::new("P0004", format!("internal error: {what}"), span, "this is a bug in the elaborator, not in the model"));
    }

    /// `P0004` at `span`: elaboration runs only after a clean check, so `what` missing from its tables is a bug in the
    /// compiler, not in the model. After another diagnostic the missing answer is that fault, said once.
    pub(in crate::elaboration) fn broken_invariant(&mut self, file: FileId, span: Span, what: &str) {
        if self.state.diagnostics.is_empty() {
            self.report(file, Diagnostic::new("P0004", format!("internal error: {what}"), span, "this is a bug in the elaborator, not in the model"));
        }
    }

    /// [`internal_error`](Self::internal_error) for something that gave nothing while the run has reported nothing: what an earlier
    /// diagnostic explains is not reported again, and nothing vanishes silently.
    pub(in crate::elaboration) fn unexplained(&mut self, what: &str) {
        if self.state.diagnostics.is_empty() {
            self.internal_error(what);
        }
    }

    /// `P0001` at `span`, naming `form`: a construct inside the type-checked subset that elaboration does not lower.
    pub(in crate::elaboration) fn refuse(&mut self, file: FileId, span: Span, form: impl Into<RefusedForm>) {
        self.report(file, Refusal::of(form).diagnostic(span));
    }

    /// [`refuse`](Self::refuse) with `details` for the `{}` of the form's words.
    pub(in crate::elaboration) fn refuse_with(&mut self, file: FileId, span: Span, form: impl Into<RefusedForm>, details: impl IntoIterator<Item = String>) {
        let refusal = details.into_iter().fold(Refusal::of(form), Refusal::with_detail);
        self.report(file, refusal.diagnostic(span));
    }
}
