//! Calls of functions and closures. A call is typed from the declared signature of its callee
//! after each argument is checked against its parameter; a closure takes its parameter types
//! from the function type of the parameter it is passed to. One binder (`bind_arguments`, §3.2)
//! binds the arguments of a function, a method, a constructor, a core primitive and a placement.

use std::ops::ControlFlow;

use crate::refusal::forms::ValueForm;
use crate::refusal::RefusedForm;
use crate::msl::Span;
use crate::msl::ast::Literal;
use crate::pom::{BodyArgument, BodyTypeKind, CallClass, DeclarationId, DeclarationKind, DeferReason, BodyExpressionId, BodyExpressionKind, Design, ExpressionNode, FileId, LanguageItem, BodyPatternKind, PomResolution};
use crate::types::generics::GenericsSolver;

use crate::types::check::TypeCheckContext;
use crate::types::module::tables::OpenPlacement;
use crate::types::stage::{FunctionBodyPositions, StagedArguments};
use super::ExpressionTyping;
use super::flow::ExitFrame;
use crate::types::{Builtin, Callee, Capture, CheckedType, Instantiation, MethodCandidates};

impl ExpressionTyping<'_, '_> {
    /// What a callee path names, if the callee is a plain path.
    pub(in crate::types) fn callee_resolution(&self, callee: BodyExpressionId) -> Option<PomResolution> {
        match &self.state.design.expression_node(callee).kind {
            BodyExpressionKind::Path(path) => self.state.design.path_node(*path).segments.last().map(|s| s.resolution),
            _ => None,
        }
    }

    /// The type of a call that its callee's declaration settles (a trait default, a parameter's decode, a probe), `None` when
    /// the callee settles nothing.
    fn call_by_declaration(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, args: &[BodyArgument]) -> Option<Option<CheckedType>> {
        if let Some(found) = self.trait_typing().default_call(expr, callee, args) {
            return Some(found);
        }
        if let Some(found) = self.generics().parameter_decode(expr, callee, args) {
            return Some(found);
        }
        if let Some(found) = self.primitive_owned_call(expr, callee, args) {
            return Some(found);
        }
        self.state.design.call_is_probe(expr).then(|| self.analog().probe(expr, false))
    }

    /// The call `expr`: a call of a function, or of a name whose type is a function type. A call that returns a reference has
    /// the type a read of it gives (`references.rs`).
    pub(super) fn call(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        let found = self.call_of(expr)?;
        Some(self.read_of_returned_reference(expr, found))
    }

    /// [`ExpressionTyping::call`], before a returned reference is read.
    fn call_of(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        let node = self.state.design.expression_node(expr).clone();
        let file = self.file_of_expression(expr);
        let BodyExpressionKind::Call { callee, arguments: args, params, class } = &node.kind else { return None };
        if params.is_some() && !matches!(class, CallClass::Instance { module: Some(_), .. }) {
            self.mismatch_text(file, node.span, "a module or a template, whose params a block binds (§8.4.4)", "a call with a param block");
            return None;
        }
        if self.refuse_forward(file, *callee, args) { return None; }
        if let Some(found) = self.call_by_declaration(expr, *callee, args) {
            return found;
        }
        match class {
            CallClass::Function => {}
            CallClass::Instance { module: Some(module), .. } => return self.modules().placement(expr, *module),
            CallClass::Instance { module: None, via: None } if let Some(found) = self.intrinsic_placement(expr, *callee) => return found,
            // §3.8.6: a value of a type parameter bound by `Fn(A) -> R` is called as a function; the POM
            // reads the call as a placement because a module parameter has the same bound
            CallClass::Instance { module: None, .. } if let Some(parameter) = self.generics().callable_parameter(*callee) => return self.generics().call_through_bound(expr, parameter, args),
            // the `Fn` bound of the param names a type that failed (its refusal is reported where the type is written): the call has
            // nothing left to say
            CallClass::Instance { module: None, .. } if self.generics().fn_bound_failed(*callee) => {
                for arg in args {
                    self.infer(arg.value);
                }
                return None;
            }
            // any other head is a value called by its type: a function, else `E0180` (§1.5)
            CallClass::Instance { module: None, .. } => return self.value_call(expr, *callee, args),
            CallClass::Unclassified => {
                self.broken_invariant(file, node.span, "a call the resolver did not classify reached the checker");
                return None;
            }
        }
        match self.callee_resolution(*callee) {
            Some(resolution) if self.names_primitive(resolution) => self.builtin_call(expr, *callee, args),
            Some(PomResolution::Declaration(decl)) => match &self.state.design.declaration_data(decl).kind {
                DeclarationKind::Fn(_) => self.function_call(expr, *callee, decl, args),
                // A local that is no function and hides the function of its name is `E0180` (§3.5.4); a closure still waiting
                // for its first call is a function, and this call types it.
                DeclarationKind::FnParam(_) | DeclarationKind::Binding(_) if self.hidden_function(decl).is_some() && !self.state.values.pending_closures.contains_key(&decl) && !self.state.values.pending_functions.contains_key(&decl) && matches!(self.infer(*callee), Some(ty) if !matches!(ty, CheckedType::Fn(..))) => self.hidden_function_call(expr, *callee, decl, args),
                DeclarationKind::FnParam(_) | DeclarationKind::Binding(_) => self.local_call(expr, decl, args),
                DeclarationKind::Struct(_) | DeclarationKind::Variant(_) => self.constructor_call(expr, decl, args),
                DeclarationKind::Param(_) | DeclarationKind::Const(_) | DeclarationKind::Let(_) if self.hidden_function(decl).is_some() => self.hidden_function_call(expr, *callee, decl, args),
                // a `const`, a `let` item or a param that holds a function value is called as any value is, by its type: calling it
                // calls the function it holds (§1.2.10, §3.9); a value of another type is `E0180` (§1.5)
                DeclarationKind::Param(_) | DeclarationKind::Const(_) | DeclarationKind::Let(_) => self.value_call(expr, *callee, args),
                other => {
                    let what = RefusedForm::declaration_name(other);
                    let names_nothing = matches!(other, DeclarationKind::Namespace(_) | DeclarationKind::Use(_) | DeclarationKind::Trait(_));
                    self.not_callable(expr, *callee, args, what, names_nothing)
                }
            },
            // the callee is an expression, not a name (Part III `callee ::= path | call | '(' expr ')'`)
            _ => self.value_call(expr, *callee, args),
        }
    }

    /// A call of the path `callee` that names a declaration nothing calls, `what` in words: `E0161` when the path names no
    /// thing a value position takes (`names_nothing`: a namespace, a trait), else `E0180`, a value that is no function (§1.5).
    /// The arguments are typed all the same.
    fn not_callable(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, args: &[BodyArgument], what: &str, names_nothing: bool) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(callee).span;
        let written = match &self.state.design.expression_node(callee).kind {
            BodyExpressionKind::Path(path) => self.state.design.path_node(*path).segments.iter().map(|segment| segment.name.text.as_str()).collect::<Vec<_>>().join("::"),
            _ => String::new(),
        };
        if names_nothing {
            self.coded(file, "E0161", span, format!("`{written}` names no function: it is a {what} (§1.5)"), "names no function");
        } else {
            self.coded(file, "E0180", span, format!("mismatched types: expected a function, found `{written}`, a {what}"), "a call of what is no function");
        }
        for argument in args {
            self.infer(argument.value);
        }
        None
    }

    /// Whether a callee resolved to a type the checker holds as its own (`bool`, `u8`, `UInt`) or to `gnd`: no function.
    fn names_primitive(&self, resolution: PomResolution) -> bool {
        matches!(resolution, PomResolution::Ground) || self.state.design.language_items().primitive(resolution).is_some()
    }

    /// A call of a primitive type or of `gnd` (`u8(1)`): no function, so a value that is no function is called, `E0180` naming it as
    /// written (§1.5); the arguments are typed all the same.
    fn builtin_call(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, args: &[BodyArgument]) -> Option<CheckedType> {
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        let written = match &self.state.design.expression_node(callee).kind {
            BodyExpressionKind::Path(path) => self.state.design.path_node(*path).segments.last().map_or_else(String::new, |segment| segment.name.text.clone()),
            _ => String::new(),
        };
        let help = if matches!(self.callee_resolution(callee), Some(PomResolution::Ground)) { String::new() } else { format!(": a conversion is written `x as {written}` (§1.4.5)") };
        let message = format!("mismatched types: expected a function, found `{written}`, which is no function{help}");
        self.report(file, crate::msl::Diagnostic::new("E0180", message, span, "a type called as a function"));
        for argument in args {
            self.infer(argument.value);
        }
        None
    }

    /// A placement of an `extern "intrinsic"` module (§8.5.17), `None` when the callee names no such module: a core module of
    /// `std/core.msl` (§14), whose body the simulator provides, is placed as any module is; any other is `P0001`, the
    /// simulator giving it no body.
    fn intrinsic_placement(&mut self, expr: BodyExpressionId, callee: BodyExpressionId) -> Option<Option<CheckedType>> {
        let Some(PomResolution::Declaration(module)) = self.callee_resolution(callee) else { return None };
        if !matches!(&self.state.design.declaration_data(module).kind, DeclarationKind::Module(data) if data.is_intrinsic()) {
            return None;
        }
        match self.state.design.language_items().item(module).filter(|item| item.is_core_module()) {
            Some(_) => Some(self.modules().placement(expr, module)),
            None => {
                let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
                self.refuse_with(file, span, ValueForm::ExternModule, [format!("\"{}\"", Literal::INTRINSIC_ABI)]);
                Some(None)
            }
        }
    }

    /// A call whose callee is an expression that names nothing (`(f)(x)` aside, which is a name: `make()(x)`, `(|y: f64| y)(x)`,
    /// `(if c { f } else { g })(x)`): its value is called by the type it has (§1.5). A function type takes the arguments; any other
    /// type is `E0180`. A callee that did not type has its own diagnostic.
    fn value_call(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, args: &[BodyArgument]) -> Option<CheckedType> {
        if let Some(closure) = self.closure_expression(callee).filter(|closure| self.has_open_parameter(*closure)) {
            return self.closure_called_where_written(callee, closure, args);
        }
        let callee_type = match self.infer(callee) {
            // a value of a type parameter bound by `Fn(A) -> R` is called through the bound, a field or a local alike (§3.8.6)
            Some(CheckedType::Param(param)) => self.generics().callable_of(param).inspect(|callable| self.record_callable(callee, callable)).or(Some(CheckedType::Param(param))),
            other => other,
        };
        match callee_type {
            Some(CheckedType::Fn(params, result, _)) => {
                self.apply_function_value(expr, "the function value".to_string(), &params, args)?;
                Some(*result)
            }
            found => {
                if let Some(found) = found {
                    let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(callee).span);
                    let message = format!("the callee's type `{}` is no function and no template (§1.5)", found.name(self.state.design));
                    self.coded(file, "E0180", span, message, "a call of a value that is not a function");
                }
                for arg in args {
                    self.infer(arg.value);
                }
                None
            }
        }
    }

    /// The callee `callee`, a value of a type parameter bounded by `Fn`, has the function type `callable` its bound gives where it
    /// is called, through parentheses: the elaborator reads the value that holds the function by that type.
    fn record_callable(&mut self, callee: BodyExpressionId, callable: &CheckedType) {
        self.state.result.expressions[callee.index()] = Some(callable.clone());
        if let BodyExpressionKind::Parenthesized(inner) = self.state.design.expression_node(callee).kind {
            self.record_callable(inner, callable);
        }
    }

    /// `(|x| q(x))(a)`: a closure called where it is written, a parameter of it with no written type, takes its parameters'
    /// types from the arguments of this call, as a closure bound by `let` takes them from its first call (§1.4.4): the
    /// arguments are typed first, then the closure's body against them. The callee `callee`, the closure through parentheses
    /// or a block, has the closure's type; the call has its result.
    fn closure_called_where_written(&mut self, callee: BodyExpressionId, closure: BodyExpressionId, args: &[BodyArgument]) -> Option<CheckedType> {
        let given: Vec<Option<CheckedType>> = args.iter().map(|argument| self.infer(argument.value)).collect();
        let declared: Vec<CheckedType> = given.into_iter().collect::<Option<_>>()?;
        let result = self.closure_typed(closure, &declared, None)?;
        let typed = self.state.result.expressions[closure.index()].clone();
        self.state.result.expressions[callee.index()] = typed;
        Some(result)
    }

    /// A call of a function of the reachable set: arguments against the declared parameters,
    /// the declared result as the type.
    pub(in crate::types) fn function_call(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, function: DeclarationId, args: &[BodyArgument]) -> Option<CheckedType> {
        // `W::f(..)`, `Self::f(..)`, `S::f(..)` of a trait's function with no `self`: the lookup a trait's constant is read by
        // (`associated_items.rs`), which leaves the function a named type's one `impl` writes, or the call it types itself
        let function = match self.trait_item_call(expr, callee, function, args) {
            ControlFlow::Break(typed) => return typed,
            ControlFlow::Continue(function) => function,
        };
        self.require_visible_at(callee, function);
        self.function_arguments_fit(callee, function)?;
        if let Some(typed) = self.method_as_the_dot(expr, callee, function, args) {
            return typed;
        }
        // `include_str` is typed by its own rules, not as a call of its declaration (§20)
        if self.state.design.language_items().item(function) == Some(LanguageItem::IncludeStr) {
            return self.include_str(expr, args);
        }
        if let Some(item) = self.state.design.language_items().item(function).filter(|item| item.reads_a_carrier()) {
            return self.analog().carrier_call(expr, function, item, args);
        }
        // a core function is typed by its declared signature, its bounds held by its arguments (`ddx<P: Probe>`)
        if let Some(item) = self.core_function(function) {
            return if item == LanguageItem::AnalysisFunction { self.analog().analysis_call(expr, args) } else { self.declared_call(expr, callee, function, args) };
        }
        // the function a path to a trait function reaches is the impl's own, chosen by the receiver (`trait_path_call`), not
        // the trait's, whose signature may name `Self::WIDTH`
        if !self.state.design.is_trait_function(function) {
            self.reach(function);
        }
        self.modules().emitting_call(expr, function);
        if self.state.design.is_trait_function(function) {
            return self.trait_path_call(expr, callee, function, args);
        }
        // `emit` is typed as any function with a named variadic, then held to the rules of a record site (§19)
        if self.state.design.language_items().item(function) == Some(LanguageItem::Emit) {
            let typed = self.generics().generic_call(expr, callee, function, args);
            self.modules().emit_call(expr, args);
            return typed;
        }
        if self.state.design.declaration_data(function).generics_span.is_some() {
            let typed = self.generics().generic_call(expr, callee, function, args);
            self.check_text_reader_call(expr, function, args, typed.as_ref());
            return typed;
        }
        if let Some(owner) = self.generic_impl_of(function) {
            return self.associated_call(expr, callee, function, owner, args);
        }
        let (params, ret) = self.signature(function)?;
        self.finish_call(expr, callee, function, params, ret, args)
    }

    /// The core function of `std/core.msl` (§14) the declaration `function` is, `None` for any other function.
    fn core_function(&self, function: DeclarationId) -> Option<LanguageItem> {
        self.state.design.language_items().item(function).filter(|item| item.is_core_function())
    }

    /// The call `expr` of a function typed by the signature it declares, with no argument of its type parameters looked for. A
    /// result of a type parameter no parameter writes is a value the function never gives (`panic<T>`).
    fn declared_call(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, function: DeclarationId, args: &[BodyArgument]) -> Option<CheckedType> {
        let (params, result) = self.declared_signature(function)?;
        let diverges = matches!(result, CheckedType::Param(_)) && !params.contains(&result);
        let typed = self.finish_call(expr, callee, function, params, result, args)?;
        if diverges { self.generics().diverging_result(expr, function, &typed) } else { Some(typed) }
    }

    /// Whether the generic arguments a call writes after the function's name (`f::<..>(x)`) fit its list: more than it takes,
    /// none at all for a function with no list, is `E0187` (§3.8.7); `None` after the refusal.
    fn function_arguments_fit(&mut self, callee: BodyExpressionId, function: DeclarationId) -> Option<()> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(callee).kind else { return Some(()) };
        let segment = self.state.design.path_node(*path).segments.last();
        let written = GenericsSolver::angle_arguments(segment.and_then(|segment| segment.arguments.clone())).len();
        let (file, span) = (self.file_of_expression(callee), self.state.design.expression_node(callee).span);
        self.generics().written_arguments_fit(function, written, file, span).then_some(())
    }

    /// The typing of a call of `function` once its parameter types and result are known (a generic
    /// function's are the substituted ones): the callee recorded, the arguments bound to the
    /// parameters by the one binder (§3.2), the result the call's type.
    pub(in crate::types) fn finish_call(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, function: DeclarationId, params: Vec<CheckedType>, ret: CheckedType, args: &[BodyArgument]) -> Option<CheckedType> {
        let core = self.core_function(function);
        self.state.result.callees.insert(expr, core.map_or(Callee::Function(function), Callee::Core));
        if core.is_none() {
            self.state.result.expressions[callee.index()] = Some(CheckedType::Fn(params.clone(), Box::new(ret.clone()), Capture::nothing()));
        }
        let parameters = CallParameters::declared(self, function, 0, &params);
        // a core function's result depends directly on its arguments: a `let` that reads itself in one is judged by §8.3.6
        if core.is_some() {
            self.state.modules.begin_placement(OpenPlacement::DirectCore);
        }
        let bound = self.bind_and_check(expr, &parameters, &params, args, None);
        if core.is_some() {
            self.state.modules.end_placement();
        }
        let bound = bound?;
        // an argument at a parameter `std` declares `#[stage(const)]` (the text `parse_table` reads, ..) is a position of row 5
        let design = self.state.design;
        StagedArguments::note(&mut self.state.positions, design, function, &bound);
        Some(ret)
    }

    /// The one argument rule of every call (§3.2): `args` bound to `parameters` by [`Self::bind_arguments`], each
    /// bound argument checked against the type of its parameter in `types`, and the binding recorded with `receiver` (a
    /// method's `self`) in the first slot. `None` after a binding error.
    pub(in crate::types) fn bind_and_check(&mut self, expr: BodyExpressionId, parameters: &CallParameters, types: &[CheckedType], args: &[BodyArgument], receiver: Option<BodyExpressionId>) -> Option<Vec<Option<BodyExpressionId>>> {
        let binding = self.bind_arguments(expr, parameters, args);
        for (value, slot) in &binding.bound {
            // an argument checked against a `P: Probe` bound is the reference to its branch, and anywhere else a probe call is
            // its `f64` value (§14.2.2)
            if matches!(types[*slot], CheckedType::Param(parameter) if self.generics().is_probe_bounded(parameter)) {
                self.analog().probe_bound_argument(*value);
            // an argument binds a bare type parameter as it is: nothing is lifted into it (§3.2.3)
            } else if parameters.bare[*slot] && !matches!(types[*slot], CheckedType::Carrier { .. }) {
                self.check_without_lift(*value, &types[*slot]);
            } else {
                self.check_argument(*value, &types[*slot]);
            }
        }
        self.record_binding(expr, binding, receiver)
    }

    /// Records the binding of the call `expr` once it fits, `receiver` (a method's `self`) in the first slot so that the slots
    /// are the callee's parameters in order, and the `omitted` function of each slot left out: what the elaborator reads (§3.2). `None`, and nothing recorded, when it does not fit.
    pub(in crate::types) fn record_binding(&mut self, expr: BodyExpressionId, binding: ArgumentBinding, receiver: Option<BodyExpressionId>) -> Option<Vec<Option<BodyExpressionId>>> {
        if !binding.fits {
            return None;
        }
        let offset = usize::from(receiver.is_some());
        for (slot, omission) in binding.omitted.into_iter().enumerate() {
            if let Some(omission) = omission {
                self.reach(omission.item);
                self.state.result.omissions.insert((expr, slot + offset), omission);
            }
        }
        let slots: Vec<Option<BodyExpressionId>> = receiver.map(Some).into_iter().chain(binding.slots).collect();
        self.state.result.bindings.insert(expr, slots.clone());
        Some(slots)
    }

    /// §3.2: the one binder of a function, a method written `x.f(..)` or `T::f(x, ..)`, a constructor, a core
    /// primitive and a placement. Arguments bind positionally, then the optional parameters (the maximal trailing run
    /// `parameters` counts as optional) by name or left out, a named argument skipping earlier optional ones. A second
    /// argument for one slot, a named one for a required parameter or one that names no parameter is `E0140`; a required
    /// parameter left unbound or an argument past the last is the wrong count of `parameters` (`E0141`, or `E0312` for the
    /// connections of a module with no result). The arguments are not typed against their parameters: the caller does that
    /// ([`Self::bind_and_check`] for an ordinary call, a probe by the natures of its nodes, a placement by its ports).
    pub(in crate::types) fn bind_arguments(&mut self, expr: BodyExpressionId, parameters: &CallParameters, args: &[BodyArgument]) -> ArgumentBinding {
        let file = self.file_of_expression(expr);
        let name = parameters.callee.as_str();
        let mut binding = ArgumentBinding { slots: vec![None; parameters.count], bound: Vec::new(), fits: true, omitted: Vec::new() };
        for (arg, place) in args.iter().zip(parameters.places(args)) {
            // a named argument that does not bind is reported at its name
            let at = arg.name.as_ref().map_or(arg.span, |written| written.span);
            match place {
                ArgumentPlace::Slot(slot) => {
                    binding.slots[slot] = Some(arg.value);
                    binding.bound.push((arg.value, slot));
                    continue;
                }
                ArgumentPlace::NamedRequired(slot) => {
                    let parameter = parameters.name_of(slot);
                    let message = format!("no optional parameter `{parameter}` in `{name}`: a required parameter, or an optional one followed by a required one, is passed by position, not by name (§3.2.7)");
                    self.coded(file, "E0140", at, message, "positional only");
                    binding.slots[slot] = Some(arg.value);
                    binding.bound.push((arg.value, slot));
                    binding.fits = false;
                    continue;
                }
                ArgumentPlace::AlreadyBound(slot) => {
                    let message = format!("the parameter `{}` of `{name}` is already bound", parameters.name_of(slot));
                    self.coded(file, "E0140", at, message, "already bound");
                }
                // a callee whose parameters no argument names: the argument holds its place, refused by name
                ArgumentPlace::Named(slot, callee) => {
                    callee.refuse_named(self, file, at, name);
                    if let Some(slot) = slot {
                        binding.slots[slot] = Some(arg.value);
                    }
                }
                ArgumentPlace::Nowhere => {
                    if let Some(written) = &arg.name {
                        let message = format!("no optional parameter `{}` in `{name}`", written.text);
                        self.coded(file, "E0140", at, message, "not an optional parameter");
                    }
                }
            }
            binding.fits = false;
            self.infer(arg.value);
        }
        let unbound = binding.slots[..parameters.required].iter().any(Option::is_none);
        // an argument past the last parameter is a positional one: a named one that binds nothing has its own `E0140`
        let positional = args.iter().filter(|arg| arg.name.is_none()).count();
        if unbound || positional > parameters.count {
            let span = self.state.design.expression_node(expr).span;
            parameters.wrong_count(self, file, span, args.len());
            binding.fits = false;
        }
        binding.omitted = binding.slots.iter().zip(&parameters.omitted).map(|(slot, omission)| slot.is_none().then(|| omission.clone()).flatten()).collect();
        binding
    }

    /// The function of the name of `hider` (a param, a `let` or a `const` that is not a function)
    /// that `hider` hides: a `fn` of that name among the children of an enclosing namespace
    /// (Part I §3.5.4).
    fn hidden_function(&self, hider: DeclarationId) -> Option<DeclarationId> {
        let name = &self.state.design.declaration_data(hider).name.as_ref()?.text;
        let mut scope = self.state.design.declaration_data(hider).parent;
        while let Some(namespace) = scope {
            let data = self.state.design.declaration_data(namespace);
            let hidden = data.children.iter().copied().find(|child| {
                let child_data = self.state.design.declaration_data(*child);
                matches!(child_data.kind, DeclarationKind::Fn(_)) && child_data.name.as_ref().is_some_and(|candidate| candidate.text == *name)
            });
            if hidden.is_some() {
                return hidden;
            }
            scope = data.parent;
        }
        None
    }

    /// `E0180` "expected a function, found `<type>`" for a call whose callee is a value that
    /// hides the function of its name, with a note at that function's declaration (Part I
    /// §3.5.4, L20). The arguments are still inferred, so the one mistake is one diagnostic.
    fn hidden_function_call(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, hider: DeclarationId, args: &[BodyArgument]) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(callee).span;
        let found = self.infer(callee).map_or_else(|| "a value".to_string(), |ty| ty.name(self.state.design));
        let name = self.state.design.declaration_data(hider).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let mut diagnostic = crate::msl::Diagnostic::new("E0180", format!("expected a function, found `{found}`"), span, format!("`{name}` is a `{found}` here, not the function"));
        if let Some(function) = self.hidden_function(hider) {
            let declaration = self.state.design.declaration_data(function);
            if declaration.file == file {
                diagnostic = diagnostic.with_label(declaration.name.as_ref().map_or(declaration.span, |name| name.span), format!("the function `{name}` is hidden by the {} of the same name", RefusedForm::declaration_name(&self.state.design.declaration_data(hider).kind)));
            }
        }
        self.report(file, diagnostic);
        for arg in args {
            self.infer(arg.value);
        }
        None
    }

    /// `E0141` (Part I §3.2.6): a call that takes `expected` arguments (a count, or a range
    /// spelled `1 to 2`) and has the arguments of `args`. Every argument is still inferred, so
    /// one wrong count is one diagnostic.
    pub(in crate::types) fn arity_mismatch(&mut self, file: FileId, span: Span, expected: impl std::fmt::Display, args: &[BodyArgument]) {
        let found = args.len();
        self.coded(file, "E0141", span, format!("expected {expected} argument(s), found {found}"), "wrong number of arguments");
        for arg in args {
            self.infer(arg.value);
        }
    }

    /// Check each argument against its parameter, in order: the rows of the language that take their arguments by position. A
    /// declared callable and a function value bind by the one binder (`bind_arguments`).
    pub(in crate::types) fn apply(&mut self, expr: BodyExpressionId, params: &[CheckedType], args: &[BodyArgument]) -> Option<()> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        if args.len() != params.len() {
            self.arity_mismatch(file, span, params.len(), args);
            return None;
        }
        for (arg, ty) in args.iter().zip(params) {
            self.check_argument(arg.value, ty);
        }
        Some(())
    }

    /// A method call: a built-in the stdlib's own item stands for (`prev`, `cast`, ..), or
    /// a `Deferred` or `Unresolved` one resolved against the Appendix H catalogue on the type of
    /// its receiver, the row recorded. Every other method is `P0001` naming it.
    pub(super) fn method_call(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        let node = self.state.design.expression_node(expr).clone();
        let file = self.file_of_expression(expr);
        let BodyExpressionKind::MethodCall { receiver: recv, method, arguments: args, .. } = &node.kind else { return None };
        if self.refuse_forward(file, *recv, args) {
            return None;
        }
        // a call that returns a reference is known for one once it is typed, so a receiver of a carrier method is typed first
        if self.is_call(*recv) && self.carrier_trait_declaring(expr, method.text.as_str()).is_some() {
            self.receiver_once(*recv)?;
        }
        // §3.7.8: the carrier methods are trait functions of `std`, found by the one lookup beside every other candidate; the
        // engine that reads one is chosen by the identity of the declaration the lookup gave
        let carrier_method = match self.carrier_lookup(expr, &node) {
            ControlFlow::Break(()) => return None,
            ControlFlow::Continue(CarrierCall::NoCarrier) => None,
            ControlFlow::Continue(CarrierCall::Found(builtin)) => Some(builtin),
            ControlFlow::Continue(CarrierCall::Missed(builtin)) => return self.carrier_method_missed(expr, *recv, args, builtin),
        };
        // `c0.cs.abs()`: the receiver's type is the concrete item's, which nothing here gives (§8.4.8)
        if self.modules().untyped_template_receiver(*recv, args) {
            return None;
        }
        let builtin = match self.method_builtin(expr, &node, carrier_method) {
            ControlFlow::Continue(builtin) => builtin,
            ControlFlow::Break(ty) => return ty,
        };
        // `r.changed()` and `r.prev()` on a param (§5.3.1): the param's history, not a carrier's.
        if matches!(carrier_method, Some(Builtin::Changed | Builtin::Prev)) && self.modules().param_receiver(*recv).is_some() {
            return self.modules().param_history(expr, carrier_method == Some(Builtin::Changed), *recv, args);
        }
        if builtin == Some(Builtin::Prev) {
            return self.carriers().prev_read(expr, *recv, args);
        }
        if builtin == Some(Builtin::Changed) {
            return self.carriers().changed_read(expr, *recv, args);
        }
        if let Some(bundle) = self.modules().bundle_named_type(*recv) {
            return self.bundle_method_call(expr, &node, bundle, file);
        }
        // §3.1.7: a method of a carrier is looked up as the carrier, then as the value it reads (§3.7.8)
        let recv_ty = match self.full_range_receiver(&node) {
            Some(found) => found?,
            None => self.method_receiver(*recv)?,
        };
        let declared = self.modules().carrier_named(*recv).unwrap_or_else(|| recv_ty.clone());
        self.method_on_value(expr, &node, declared, recv_ty, file)
    }

    /// The type of the receiver of `(..).contains(x)`, the range with neither bound: it holds every value of the type of the
    /// value sought, which is its element type (§1.5.11). `None` for any other call; `Some(None)` after a diagnostic.
    fn full_range_receiver(&mut self, node: &ExpressionNode) -> Option<Option<CheckedType>> {
        let BodyExpressionKind::MethodCall { receiver, method, arguments, .. } = &node.kind else { return None };
        let [sought] = arguments.as_slice() else { return None };
        let range = self.state.design.inside_parentheses(*receiver);
        let contains = self.state.design.language_items().declaration(LanguageItem::RangeContains).and_then(|declaration| self.state.design.declaration_data(declaration).name.as_ref());
        if contains.is_none_or(|contains| contains.text != method.text) || !matches!(self.state.design.expression_node(range).kind, BodyExpressionKind::Range { low: None, high: None, .. }) {
            return None;
        }
        Some(self.infer(sought.value).map(|element| {
            let found = CheckedType::Range { element: Box::new(element), iterable: false };
            self.state.result.expressions[range.index()] = Some(found.clone());
            self.state.result.expressions[receiver.index()] = Some(found.clone());
            found
        }))
    }

    /// §7 rule 13: a function of a bundle, called on a bundle carrier or on a bundle handle (`references.rs`): the bundle's
    /// own `impl` functions and no others (`E0161`).
    fn bundle_method_call(&mut self, expr: BodyExpressionId, node: &ExpressionNode, bundle: CheckedType, file: FileId) -> Option<CheckedType> {
        let BodyExpressionKind::MethodCall { receiver: recv, method, arguments: args, .. } = &node.kind else { return None };
        self.state.result.expressions[recv.index()] = Some(bundle.clone());
        let Some((function, _)) = self.method_of(expr, &bundle, method.text.as_str()) else {
            // §7 rule 12: a carrier method applies to a field of the bundle, not to the bundle
            if self.carrier_trait_declaring(expr, method.text.as_str()).is_some() {
                let message = format!("the carrier method `{}` is applied to the bundle `{}`: it applies to a field of it (§7 rule 12, §5.1)", method.text, bundle.name(self.state.design));
                self.coded(file, "E0211", method.span, message, "call it on a field");
                return None;
            }
            let message = format!("no method `{}` on `{}`", method.text, bundle.name(self.state.design));
            self.coded(file, "E0161", method.span, message, "a bundle has the functions of its `impl` and no others");
            return None;
        };
        self.method_call_of(expr, *recv, &bundle, function, args)
    }

    /// What the call `expr` of a method on a carrier reaches, by the one lookup of §3.7.8 on the carrier it is written on (an
    /// array of carriers is looked up as its element, so the carrier method misapplied to it is told apart from an unknown
    /// name). `Found` with the engine of the function the lookup gave; `Missed` when no rank gives the name and a carrier
    /// trait declares it (the receiver has no impl of that trait); `NoCarrier` for any other receiver or name. `Break` after
    /// the `E0164` of two candidates of one rank, or the `E0211` of an array. A call on a param (§5.3.1) looks the name up in
    /// `Changes`, which the engine gives every param (§3.7.7).
    fn carrier_lookup(&mut self, expr: BodyExpressionId, node: &ExpressionNode) -> ControlFlow<(), CarrierCall> {
        let BodyExpressionKind::MethodCall { receiver: recv, method, .. } = &node.kind else { return ControlFlow::Continue(CarrierCall::NoCarrier) };
        let name = method.text.as_str();
        // §5.1.7: a part of a carrier's value has the history of `Changes` too, which the engine gives it
        let is_history = self.state.design.language_items().declaration(LanguageItem::ChangesChanged).and_then(|function| self.state.design.declaration_data(function).parent).is_some_and(|changes| self.state.traits.item(changes, name).is_some());
        if self.modules().param_receiver(*recv).is_some() || (is_history && self.modules().is_carrier_part(*recv)) {
            let changes = self.state.design.language_items().declaration(LanguageItem::ChangesChanged).and_then(|function| self.state.design.declaration_data(function).parent);
            let found = changes.and_then(|changes| self.state.traits.item(changes, name)).and_then(|function| self.carrier_builtin_of(function));
            return ControlFlow::Continue(found.map_or(CarrierCall::NoCarrier, CarrierCall::Found));
        }
        if self.modules().bundle_named_type(*recv).is_some() {
            return ControlFlow::Continue(CarrierCall::NoCarrier);
        }
        // `gnd` is a node and no port: a method of the carrier traits on it is refused by its own row (`gnd.inflow()` is `E0243`)
        let ground = matches!(self.callee_resolution(*recv), Some(PomResolution::Ground)).then_some(CheckedType::AnyNode);
        let Some(mut carrier) = self.modules().carrier_named(*recv).or(ground) else { return ControlFlow::Continue(CarrierCall::NoCarrier) };
        let mut on_array = false;
        while let CheckedType::Array(element, _) = carrier {
            carrier = *element;
            on_array = true;
        }
        let lookup = std::rc::Rc::clone(&self.state.lookup);
        let calling_crate = lookup.crate_of(self.state.design.expression_node(expr).owner);
        for receiver in crate::types::traits::reference_ranks::ReferenceRanks::of(&carrier) {
            match crate::types::generics::bounds::BoundCheck::new(self).method_candidates(&receiver, name, calling_crate) {
                MethodCandidates::One(_) if on_array => {
                    self.array_of_carriers_method(expr, method);
                    return ControlFlow::Break(());
                }
                MethodCandidates::One(function) => return ControlFlow::Continue(self.carrier_builtin_of(function).map_or(CarrierCall::NoCarrier, CarrierCall::Found)),
                MethodCandidates::Ambiguous(functions) => {
                    self.ambiguous_method(expr, &receiver, name, &functions);
                    return ControlFlow::Break(());
                }
                MethodCandidates::None => {}
            }
        }
        let missed = self.carrier_trait_declaring(expr, name);
        if on_array && missed.is_some() {
            self.array_of_carriers_method(expr, method);
            return ControlFlow::Break(());
        }
        // a parameter bounded by `Changes<V>` alone has the two methods of its history, one by `Shared<V>` alone `others()` (§3 rule 9)
        ControlFlow::Continue(match missed {
            Some(builtin @ (Builtin::Changed | Builtin::Prev)) if self.carriers().history_of_parameter(&carrier).is_some() => CarrierCall::Found(builtin),
            Some(Builtin::Others) if self.carriers().shared_value(&carrier).is_some() => CarrierCall::Found(Builtin::Others),
            Some(builtin) => CarrierCall::Missed(builtin),
            None => CarrierCall::NoCarrier,
        })
    }

    /// The engine of the carrier trait that declares `name` among the traits the code of the call `expr` sees: on a miss of
    /// the lookup, the trait the receiver has no impl of, whose own row gives the refusal (`E0230`, `E0224`, `E0243`).
    /// `None` when no carrier trait declares it.
    fn carrier_trait_declaring(&mut self, expr: BodyExpressionId, name: &str) -> Option<Builtin> {
        let lookup = std::rc::Rc::clone(&self.state.lookup);
        let calling_crate = lookup.crate_of(self.state.design.expression_node(expr).owner);
        lookup.declared_by_traits(name, calling_crate).into_iter().find_map(|function| self.carrier_builtin_of(function))
    }

    /// The refusal of the carrier method `builtin` called on `recv`, which has no impl of the trait that declares it (§3.7.8):
    /// on a carrier of a nature parameter it is a capability no bound gives (`E0187`, §4 rule 11); else the method's own row,
    /// `E0230` for `changed` and `prev` (a node has no past), `E0224` for `others` (a one-driver carrier has no other drive),
    /// `E0243` for `inflow` (no port of a nature with a flow). Always `None`.
    pub(super) fn carrier_method_missed(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, args: &[BodyArgument], builtin: Builtin) -> Option<CheckedType> {
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        let declared = self.carriers().declared_port(recv).map(|(_, ty)| ty);
        if builtin == Builtin::Inflow {
            return self.analog().inflow_read(expr, recv, args);
        }
        let (name, trait_name, code) = match builtin {
            Builtin::Changed => ("changed", "Changes<V>", "E0230"),
            Builtin::Prev => ("prev", "Changes<V>", "E0230"),
            Builtin::Others | Builtin::Inflow => ("others", "Shared<V>", "E0224"),
        };
        if let Some(parameter) = declared.as_ref().and_then(|ty| self.nature_parameter_receiver(ty)) {
            let message = format!("`{name}()` needs an impl of `{trait_name}`, and no bound of the nature parameter `{}` gives one (§4 rule 11)", parameter.name(self.state.design));
            self.coded(file, "E0187", span, message, "an unsatisfied bound");
            return None;
        }
        match (builtin, declared) {
            (Builtin::Others, _) if self.carriers().others_on_one_driver(expr, recv, args) => None,
            (Builtin::Changed | Builtin::Prev, Some(CheckedType::Node(_))) => {
                self.coded(file, "E0230", span, format!("`{name}()` applies to a discrete carrier: a node has no past (§5.3.2)"), "a carrier method of a history on a node");
                None
            }
            (_, declared) => self.carriers().no_carrier_impl((file, span), name, trait_name, code, declared),
        }
    }

    /// The nature parameter `ty` is a carrier, a node or an element of (`w: W`, `ws: [W; 4]`), as a type parameter.
    fn nature_parameter_receiver(&mut self, ty: &CheckedType) -> Option<CheckedType> {
        match ty.innermost() {
            CheckedType::Carrier { nature, .. } | CheckedType::Node(nature) if matches!(self.state.design.declaration_data(*nature).kind, DeclarationKind::GenericParam(_)) => Some(CheckedType::Param(*nature)),
            parameter @ CheckedType::Param(_) if self.modules().is_nature_parameter(parameter) => Some(parameter.clone()),
            _ => None,
        }
    }

    /// `E0211` at the method `method` of the call `expr` when the lookup on the element of an array of carriers found
    /// `function`: a function of a carrier applies to one carrier, so the call is written on an element, `lines[k].f()` (§5.1.7).
    fn array_of_carriers_method(&mut self, expr: BodyExpressionId, method: &crate::pom::Name) {
        let file = self.file_of_expression(expr);
        let message = format!("the carrier method `{}` is applied to an array of carriers: it is written on an element, `lines[k].{}()` (§5.1.7)", method.text, method.text);
        self.coded(file, "E0211", method.span, message, "index the array first");
    }

    /// A method call on an expression of type `declared` that reads a value of type `recv_ty` (the same but for a carrier): the methods the bounds of a type parameter give, then those of an
    /// `impl` for the type (the project's, and `std`'s intrinsic ones of Appendix H).
    fn method_on_value(&mut self, expr: BodyExpressionId, node: &ExpressionNode, declared: CheckedType, recv_ty: CheckedType, file: FileId) -> Option<CheckedType> {
        let BodyExpressionKind::MethodCall { receiver: recv, method, arguments: args, .. } = &node.kind else { return None };
        let name = method.text.as_str();
        // §3 rule 9: a value of a type parameter has the methods its bounds give
        if let CheckedType::Param(param) = recv_ty {
            // the ranks of the reference that reads it come first (§3.7.8)
            if declared != recv_ty && let Some(function) = self.method_on(expr, &declared, name) {
                return self.found_method_call(expr, (*recv, &declared), function, args);
            }
            return self.generics().parameter_method(param, name, method.span, args, file, (expr, *recv));
        }
        // §3.1.7, §3.7.8: the methods of an inherent `impl` or a trait for the receiver's type: the project's on a struct or an
        // enum, and the methods `std` declares (Appendix H, the iterator methods of a range among them)
        // a float literal's width in the receiver is read as every choice reads it, and the one float type that has the method
        // settles it (`method_of_open_float`); the methods every float has (`impl<const N: usize> Float<N>`) leave it open
        // the receiver as found, before a choice reads its widths: a `let`-defaulted width is still a variable in it
        let as_found = declared.clone();
        let Ok(declared) = self.method_of_open_float(expr, &declared, name, args) else {
            for arg in args {
                self.infer(arg.value);
            }
            return None;
        };
        let found = self.param_name_method(expr, *recv, name, None).or_else(|| self.method_of(expr, &declared, name));
        // the derive, or the parts, of the type is a candidate too, and the argument chooses (H.8)
        let found = found.filter(|(function, receiver)| self.function_by_parts(*function, receiver, args).is_none());
        let Some((function, receiver)) = found else {
            // a type that has the trait by its derive or its parts, with no `impl` to look up (H.8)
            if let Some(function) = self.structural_function(name)
                && let Some(called) = self.structural_method_call(expr, (*recv, &declared), function, args)
            {
                return called;
            }
            // a method the receiver's `let`-defaulted width keeps out is a later use that needs another float type
            if self.refused_by_a_let_default(*recv, &as_found, |this| this.method_taking(expr, &as_found, name)) {
                for arg in args {
                    self.infer_refused_argument(arg.value);
                }
                return None;
            }
            return self.method_not_found(expr, &declared);
        };
        // an `Event` whose method `bool` gave is read as that `bool` (§13 rule 2)
        if declared == CheckedType::Event && receiver == CheckedType::Bool {
            let read = self.carriers().event_read_as_bool(*recv);
            self.state.result.expressions[recv.index()] = Some(read);
        }
        self.found_method_call(expr, (*recv, &receiver), function, args)
    }

    /// The type of the receiver `recv` of a method call. An `Event` where events are read (a guard, a reaction body) stays
    /// an `Event` here, so the lookup tries its own ranks before those of the `bool` it reads as (§3.7.8, §13 rule 2).
    fn method_receiver(&mut self, recv: BodyExpressionId) -> Option<CheckedType> {
        if let Some(found) = self.typed_reference_call(recv) {
            return Some(found);
        }
        if !self.carriers().reads_events() {
            return self.infer(recv);
        }
        let saved = self.state.values.event_slot;
        self.state.values.event_slot = Some(recv);
        let found = self.infer(recv);
        self.state.values.event_slot = saved;
        found
    }

    /// The type of `recv`, typed here unless it is a call that returns a reference and was typed already: a call is typed once.
    pub(in crate::types) fn receiver_once(&mut self, recv: BodyExpressionId) -> Option<CheckedType> {
        self.typed_reference_call(recv).or_else(|| self.infer(recv))
    }

    /// The type a read of `recv` gives, when it is a call, through parentheses, that returns a reference and has been typed.
    fn typed_reference_call(&self, recv: BodyExpressionId) -> Option<CheckedType> {
        match self.state.design.expression_node(recv).kind {
            BodyExpressionKind::Parenthesized(inner) => self.typed_reference_call(inner),
            _ if self.state.values.reference_calls.contains_key(&recv) => self.state.result.expressions[recv.index()].clone(),
            _ => None,
        }
    }

    /// Whether `expr`, through parentheses, is a call.
    fn is_call(&self, expr: BodyExpressionId) -> bool {
        match self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.is_call(inner),
            ref kind => matches!(kind, BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. }),
        }
    }

    /// The built-in a stdlib item resolved to, or the built-in row of the language: `Continue` with it (`None` for a method
    /// typed from a signature or from the catalogue), or `Break` with the type of a call that is read or refused here.
    fn method_builtin(&mut self, expr: BodyExpressionId, node: &ExpressionNode, carrier_method: Option<Builtin>) -> ControlFlow<Option<CheckedType>, Option<Builtin>> {
        let BodyExpressionKind::MethodCall { receiver: recv, arguments: args, resolution: res, .. } = &node.kind else { return ControlFlow::Continue(None) };
        let recv = *recv;
        let builtin = match res {
            // a method of the carrier traits of `std::core`: its value is read from what the receiver is declared as
            _ if let Some(method) = carrier_method.filter(|_| self.modules().param_receiver(recv).is_none()) => match method {
                Builtin::Prev => Some(Builtin::Prev),
                Builtin::Changed => Some(Builtin::Changed),
                Builtin::Inflow => return ControlFlow::Break(self.analog().inflow_read(expr, recv, args)),
                Builtin::Others => return ControlFlow::Break(self.carriers().others_read(expr, recv, args)),
            },
            // a method written in an `impl` or a trait, the project's or `std`'s, is typed from its signature
            PomResolution::Declaration(f) if self.is_project_method(*f) => None,
            PomResolution::Deferred(DeferReason::ReceiverTypeUnknown) | PomResolution::Unresolved => None,
            // what the name resolved to is no method
            PomResolution::Declaration(_) | PomResolution::PreludeFamily { .. } | PomResolution::Ground | PomResolution::Deferred(_) => {
                if let Some(receiver) = self.infer(recv) {
                    self.method_not_found(expr, &receiver);
                }
                return ControlFlow::Break(None);
            }
        };
        ControlFlow::Continue(builtin)
    }

    /// The receiver type the method `name` is looked up on, `declared` read by the one choice of a float width
    /// (`LiteralVariables::choose`): a width a `let` defaulted is `f64` (§1.4.2), so only an `f64` receiver's methods reach it.
    /// The alternatives are the `impl`s that give `name`: the one that takes the receiver settles the widths it fixes and
    /// leaves those it keeps generic open (`impl<T> P2<T, T>` ties them); two are `E0181` at the call naming them (§1.4.4):
    /// `Err` after it; none leaves the default `f64` for `E0161`.
    pub(super) fn method_of_open_float(&mut self, expr: BodyExpressionId, declared: &CheckedType, name: &str, args: &[BodyArgument]) -> Result<CheckedType, ()> {
        let Some(lookups) = self.state.literals.lookups(declared) else { return Ok(self.state.literals.read_for_choice(declared)) };
        let lookup = std::rc::Rc::clone(&self.state.lookup);
        let calling_crate = lookup.crate_of(self.state.design.expression_node(expr).owner);
        let mut candidates: Vec<(DeclarationId, DeclarationId)> = Vec::new();
        for reading in &lookups {
            candidates.extend(crate::types::generics::bounds::BoundCheck::new(self).member_entries(reading, crate::types::AssociatedName::function(name), calling_crate));
        }
        let receiving = self.impls_taking_receiver(declared, &candidates);
        let values: Vec<BodyExpressionId> = args.iter().map(|arg| arg.value).collect();
        let refusal = super::methods::OpenReceiverRefusal { named: format!("the method `{name}` is given to"), label: "more than one impl gives the method" };
        self.open_receiver_choice(expr, declared, receiving, &values, &refusal)
    }

    /// A method no rank of the lookup (§3.7.8) gives the type of its receiver, whatever the type: `E0161` naming it, with the
    /// arguments typed all the same. The call `expr` is written by the dot or by the method's path.
    pub(super) fn method_not_found(&mut self, expr: BodyExpressionId, recv_ty: &CheckedType) -> Option<CheckedType> {
        let (name, span, args) = self.called_name(expr)?;
        let (name, file) = (name.as_str(), self.file_of_expression(expr));
        // the type as its source writes it (`P`, `G<f32>`), quoted once
        let type_name = recv_ty.source_name(self.state.design);
        // a method the language took out (§1.4.6, §3.3) is no method of any type: the help names what replaced it
        let removed_help = if self.state.lookup.project_defines(name) { None } else { crate::msl::diagnostic::RemovedNames::method_help(name) };
        let message = format!("no method `{name}` on `{type_name}`");
        let diagnostic = crate::msl::Diagnostic::new("E0161", message, span, format!("`{type_name}` has no such method (Appendix H)"));
        self.report(file, removed_help.map_or(diagnostic.clone(), |help| diagnostic.with_help(help)));
        for arg in args {
            self.infer_refused_argument(arg.value);
        }
        return None;
    }

    /// A closure passed where `expected` is the declared type of the parameter. Anywhere else
    /// it is `P0001`: the subset has no type variable to infer its parameters with.
    pub(super) fn closure(&mut self, expr: BodyExpressionId, expected: &CheckedType) -> Option<CheckedType> {
        let CheckedType::Fn(declared, result, _) = expected else { return self.closure_value(expr) };
        self.closure_typed(expr, declared, Some(result))?;
        // the closure's own type, whose capture meets the one expected (§1.2.11)
        self.state.result.expressions[expr.index()].clone()
    }

    /// A closure whose parameters take `declared`: its body is checked against `result`, or
    /// inferred when `result` is `None` (the rows of Appendix H.3 and H.4 that take a closure,
    /// whose result type is the body's). Gives the type of the body.
    pub(in crate::types) fn closure_typed(&mut self, expr: BodyExpressionId, declared: &[CheckedType], result: Option<&CheckedType>) -> Option<CheckedType> {
        let node = self.state.design.expression_node(expr).clone();
        let file = self.file_of_expression(expr);
        let BodyExpressionKind::Closure { params, return_type: ret, body, .. } = &node.kind else { return None };
        if params.len() != declared.len() {
            let message = format!("expected a closure of {} parameter(s), found {}", declared.len(), params.len());
            self.report(file, crate::msl::Diagnostic::new("E0180", format!("mismatched types: {message}"), node.span, message));
            return None;
        }
        for (param, ty) in params.iter().zip(declared) {
            if let Some((annotation, written)) = self.written_closure_type(param.value_type, Some(ty))
                && !self.state.literals.takes(&written, ty)
            {
                let span = self.state.design.type_node(annotation).span;
                self.mismatch(file, span, ty, &written);
            }
            let pat = self.state.design.pattern_node(param.pattern).clone();
            let BodyPatternKind::Identifier { sub: None, binding, resolution: PomResolution::Unresolved, .. } = &pat.kind else {
                // §1.6.11: a closure parameter takes an irrefutable pattern
                self.patterns().irrefutable_pattern(file, param.pattern, ty, "a closure parameter");
                self.note_closure_handles(param.pattern);
                continue;
            };
            let ty = self.resolved(ty);
            let ty = self.parameter_in_the_body(*binding, ty);
            self.state.result.locals.insert(*binding, ty);
            self.note_closure_handles(param.pattern);
        }
        let written = self.written_closure_type(*ret, result);
        if let (Some(result), Some((annotation, written))) = (result, &written)
            && !self.state.literals.takes(written, result)
        {
            let span = self.state.design.type_node(*annotation).span;
            self.mismatch(file, span, result, written);
        }
        FunctionBodyPositions::note_closure(&mut self.state.positions, *body);
        let outer = std::mem::replace(&mut self.state.values.context, TypeCheckContext::Function);
        self.state.values.places.enter_closure(node.span);
        let given = result.or(written.as_ref().map(|(_, ty)| ty));
        let enclosing = self.state.values.flow.enter_body(ExitFrame::new(given.cloned(), given.is_none()));
        let found = match given {
            Some(result) => {
                self.check(*body, result);
                Some(result.clone())
            }
            None => self.infer(*body),
        };
        let frame = self.state.values.flow.leave_body(enclosing);
        self.state.values.context = outer;
        self.state.values.places.leave_closure();
        let found = self.settle_frame((*body, file, node.span), found?, frame);
        self.settle_open_annotation(file, *ret, result, &found);
        self.record_closure(expr);
        let captures = self.state.values.closures.get(&expr).is_some_and(|info| !info.captures.is_empty());
        self.state.result.expressions[expr.index()] = Some(CheckedType::Fn(declared.to_vec(), Box::new(found.clone()), Capture::of_closure(captures)));
        Some(found)
    }

    /// Records each name the closure parameter `pattern` binds to a node or a carrier as a handle, as a function's parameter is
    /// (§3 rule 7).
    fn note_closure_handles(&mut self, pattern: crate::pom::PatternId) {
        for binding in self.state.design.pattern_bindings(pattern) {
            if let Some(ty) = self.state.result.locals.get(&binding).cloned() {
                self.modules().note_handle(binding, &ty);
            }
        }
    }

    /// The result type of the closure written at `closure`, its body, file and span, whose body gave `found`, settled from its exit
    /// `frame` (`settle_result`), with each `?` the body met while the result was inferred given the `impl` it calls for that result.
    pub(in crate::types) fn settle_frame(&mut self, closure: (BodyExpressionId, FileId, Span), found: CheckedType, frame: Option<super::flow::ExitFrame>) -> CheckedType {
        let (returned, deferred) = frame.map_or((None, Vec::new()), |frame| (frame.returned, frame.deferred));
        let found = self.settle_result(closure, found, returned);
        for pending in deferred {
            self.record_try(&pending, Some(&found));
        }
        found
    }

    /// The result type of a closure whose result was inferred: its body's, `found`, or, when a `return` gave one, the type of the first
    /// `return`, which the value of the body takes as every other `return` does: a literal of either is of the type of the other
    /// (§1.4.4), and another type is a mismatch. A body that never completes gives none of its own (§1.5.16).
    fn settle_result(&mut self, (body, file, span): (BodyExpressionId, FileId, Span), found: CheckedType, returned: Option<CheckedType>) -> CheckedType {
        match returned {
            Some(returned) if found == CheckedType::Never => self.resolved(&returned),
            Some(returned) => {
                let returned = self.resolved(&returned);
                if self.generics().compatible(body, &found, &returned) {
                    self.settle_checked(body, Some(found), &returned);
                } else {
                    self.mismatch(file, span, &returned, &found);
                }
                self.resolved(&returned)
            }
            None => found,
        }
    }
}

/// The parameters of one callee as the one argument binder reads them (§3.2): how many, how many lead the
/// trailing optional run, how an argument names one, and what a wrong count is.
#[derive(Clone, Debug)]
pub(in crate::types) struct CallParameters {
    /// The callee as the diagnostics name it.
    callee: String,
    /// How an argument names its parameter.
    naming: ParameterNaming,
    /// Every parameter of the callee.
    count: usize,
    /// The leading parameters a call must bind: all but the maximal trailing run of optional ones (§3.2.7).
    required: usize,
    /// What a call with a wrong count of arguments is.
    counting: ArgumentCounting,
    /// The `omitted` function of each parameter whose type implements `Omittable` (§3.2.2), the value it takes when left
    /// out; `None` for a parameter whose type does not.
    omitted: Vec<Option<Instantiation>>,
    /// Whether each parameter is declared with a bare type parameter for its type, which no `Lift` is tried for (§3.2.3).
    bare: Vec<bool>,
}

impl CallParameters {
    /// The parameters of the declared callable `declaration` (a function, a method, a core primitive, a module) from its
    /// `offset`-th parameter or port on, one per type of `types`: each named as it is declared, the trailing run of those
    /// whose type implements `Omittable` optional (§3.2.2), a wrong count `E0141`.
    pub(in crate::types) fn declared(typing: &mut ExpressionTyping<'_, '_>, declaration: DeclarationId, offset: usize, types: &[CheckedType]) -> CallParameters {
        let omitted: Vec<Option<Instantiation>> = types.iter().map(|ty| typing.omission(&ty.optional_read(typing.state.design))).collect();
        Self::declared_with(typing.state.design, declaration, offset, omitted)
    }

    /// The ports of the module `module` a placement connects, one per type of `ports` (`None` for a bundle port, which has
    /// no type of its own): [`Self::declared`] of its ports, read as connections when `connections` (a module with no result
    /// and no operand, whose wrong count is `E0312`).
    pub(in crate::types) fn ports(typing: &mut ExpressionTyping<'_, '_>, module: DeclarationId, ports: &[Option<CheckedType>], connections: bool) -> CallParameters {
        let omitted: Vec<Option<Instantiation>> = ports.iter().map(|port| port.as_ref().and_then(|ty| typing.omission(ty))).collect();
        let parameters = Self::declared_with(typing.state.design, module, 0, omitted);
        if connections { CallParameters { counting: ArgumentCounting::Connections, ..parameters } } else { parameters }
    }

    /// [`Self::declared`] with the `omitted` function of each parameter whose type implements `Omittable`, `None` for one
    /// whose type does not.
    fn declared_with(design: &Design, declaration: DeclarationId, offset: usize, omitted: Vec<Option<Instantiation>>) -> CallParameters {
        let declared: Vec<DeclarationId> = design
            .declaration_data(declaration)
            .children
            .iter()
            .copied()
            .filter(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::FnParam(_) | DeclarationKind::Port(_)))
            .skip(offset)
            .collect();
        let names: Vec<Option<String>> = declared
            .iter()
            .map(|child| design.declaration_data(*child).name.as_ref().map(|name| name.text.clone()))
            .chain(std::iter::repeat(None))
            .take(omitted.len())
            .collect();
        let bare: Vec<bool> = declared.iter().map(|child| Self::is_bare_type_parameter(design, *child)).chain(std::iter::repeat(false)).take(omitted.len()).collect();
        let callee = design.declaration_data(declaration).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let trailing = omitted.iter().rev().take_while(|omission| omission.is_some()).count();
        CallParameters { callee, naming: ParameterNaming::ByName(names), count: omitted.len(), required: omitted.len() - trailing, counting: ArgumentCounting::Arguments, omitted, bare }
    }

    /// Whether the parameter `parameter` is declared with a bare type parameter for its type (`a: T`), which its argument
    /// binds and no `Lift` is tried for (§3.2.3).
    fn is_bare_type_parameter(design: &Design, parameter: DeclarationId) -> bool {
        let Some(written) = design.declared_type(parameter) else { return false };
        let BodyTypeKind::Path(path) = &design.type_node(written).kind else { return false };
        matches!(design.path_node(*path).segments.last().map(|segment| segment.resolution), Some(PomResolution::Declaration(declaration)) if matches!(design.declaration_data(declaration).kind, DeclarationKind::GenericParam(_)))
    }

    /// The parameters of a callable no argument names: `count` of them, every one required (§3.2.4).
    pub(in crate::types) fn positional(callee: String, count: usize, kind: PositionalCallee) -> CallParameters {
        CallParameters { callee, naming: ParameterNaming::Positional(kind), count, required: count, counting: ArgumentCounting::Arguments, omitted: vec![None; count], bare: vec![false; count] }
    }

    /// Where each argument of `args` goes (§3.2): an unnamed one to the parameter of its position, a named one to
    /// the optional parameter of its name, an earlier argument keeping a slot it took. The rule alone, with no diagnostic:
    /// [`ExpressionTyping::bind_arguments`] reports what does not bind, and a placement that failed reads the slots as they are.
    pub(in crate::types) fn places(&self, args: &[BodyArgument]) -> Vec<ArgumentPlace> {
        let mut taken = vec![false; self.count];
        let mut places = Vec::with_capacity(args.len());
        for (position, arg) in args.iter().enumerate() {
            let wanted = match (&arg.name, &self.naming) {
                (None, _) => Some(position),
                (Some(written), ParameterNaming::ByName(names)) => names.iter().position(|candidate| candidate.as_deref() == Some(written.text.as_str())),
                (Some(_), ParameterNaming::Positional(callee)) => {
                    let slot = (position < self.count && !taken[position]).then_some(position);
                    if let Some(slot) = slot {
                        taken[slot] = true;
                    }
                    places.push(ArgumentPlace::Named(slot, *callee));
                    continue;
                }
            };
            let place = match wanted {
                Some(slot) if slot < self.count && taken[slot] => ArgumentPlace::AlreadyBound(slot),
                Some(slot) if slot < self.count && arg.name.is_some() && slot < self.required => ArgumentPlace::NamedRequired(slot),
                Some(slot) if slot < self.count => ArgumentPlace::Slot(slot),
                _ => ArgumentPlace::Nowhere,
            };
            if let ArgumentPlace::Slot(slot) | ArgumentPlace::NamedRequired(slot) = place {
                taken[slot] = true;
            }
            places.push(place);
        }
        places
    }

    /// The name of the parameter of the slot `slot` as the diagnostics write it: its declared name, else its position.
    fn name_of(&self, slot: usize) -> String {
        match &self.naming {
            ParameterNaming::ByName(names) => names.get(slot).cloned().flatten().unwrap_or_else(|| format!("{}", slot + 1)),
            ParameterNaming::Positional(_) => format!("{}", slot + 1),
        }
    }

    /// The slot each parameter takes from `args` by [`Self::places`], `None` where no argument binds it: the binding of a call
    /// that is read without its diagnostics.
    pub(in crate::types) fn slots(&self, args: &[BodyArgument]) -> Vec<Option<BodyExpressionId>> {
        let mut slots = vec![None; self.count];
        for (arg, place) in args.iter().zip(self.places(args)) {
            if let ArgumentPlace::Slot(slot) | ArgumentPlace::NamedRequired(slot) | ArgumentPlace::Named(Some(slot), _) = place {
                slots[slot] = Some(arg.value);
            }
        }
        slots
    }

    /// The arguments of `args` that take a slot by [`Self::places`], each beside the type in `types` of the parameter it
    /// binds: what the inference of a generic call learns from (§3.8.5), so that a named argument teaches the parameter it
    /// names and a left-out one teaches nothing.
    pub(in crate::types) fn aligned(&self, types: &[CheckedType], args: &[BodyArgument]) -> (Vec<CheckedType>, Vec<BodyArgument>) {
        args.iter()
            .zip(self.places(args))
            .filter_map(|(arg, place)| match place {
                ArgumentPlace::Slot(slot) | ArgumentPlace::NamedRequired(slot) | ArgumentPlace::Named(Some(slot), _) => types.get(slot).map(|ty| (ty.clone(), arg.clone())),
                ArgumentPlace::AlreadyBound(_) | ArgumentPlace::Named(None, _) | ArgumentPlace::Nowhere => None,
            })
            .unzip()
    }

    /// The wrong count of a call of these parameters that has `found` arguments, at `span`.
    fn wrong_count(&self, typing: &mut ExpressionTyping<'_, '_>, file: FileId, span: Span, found: usize) {
        let (name, required, count) = (&self.callee, self.required, self.count);
        match self.counting {
            ArgumentCounting::Arguments => {
                let message = if required == count { format!("`{name}` takes {required} argument(s), found {found}") } else { format!("`{name}` takes {required} to {count} arguments, found {found}") };
                typing.coded(file, "E0141", span, message, "wrong number of arguments");
            }
            ArgumentCounting::Connections => {
                let message = format!("`{name}` has {count} port(s), found {found} connection(s)");
                typing.coded(file, "E0312", span, message, "wrong number of connections");
            }
        }
    }
}

/// Where one argument of a call goes, by the one rule of [`CallParameters::places`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::types) enum ArgumentPlace {
    /// The parameter of this slot.
    Slot(usize),
    /// The required parameter of this slot, which a name does not bind (§3.2.8, `E0140`).
    NamedRequired(usize),
    /// The parameter of this slot, which an earlier argument took (`E0140`).
    AlreadyBound(usize),
    /// A named argument to a callee no argument names: the slot of its position, if it has one.
    Named(Option<usize>, PositionalCallee),
    /// No parameter: past the last one, or a name that is no parameter (`E0140`).
    Nowhere,
}

/// How the arguments of a call name its parameters (§3.2.4).
#[derive(Clone, Debug)]
pub(in crate::types) enum ParameterNaming {
    /// By the name each parameter is declared with, in the order of the parameters (`None` for one with no name).
    ByName(Vec<Option<String>>),
    /// No argument names a parameter of this callee.
    Positional(PositionalCallee),
}

/// A callee whose parameters no argument names (§3.2.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::types) enum PositionalCallee {
    /// A struct's or a variant's constructor, whose fields are its parameters.
    Constructor,
    /// A function value: a `fn` pointer, a value bounded by `Fn`, a closure (§3.2.16).
    FunctionValue,
}

impl PositionalCallee {
    /// `E0140` at `span` for a named argument to this callee, named `callee`: it has no parameter names (§3.2.4).
    fn refuse_named(self, typing: &mut ExpressionTyping<'_, '_>, file: FileId, span: Span, callee: &str) {
        let what = match self {
            PositionalCallee::Constructor => "a constructor",
            PositionalCallee::FunctionValue => "a function value",
        };
        let message = format!("`{callee}` is {what}, which has no parameter names: its arguments are positional (§3.2.4)");
        typing.coded(file, "E0140", span, message, "a named argument with no parameter of that name");
    }
}

/// What a call with a wrong count of arguments is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArgumentCounting {
    /// The arguments of a call: `E0141` (§3.2.6).
    Arguments,
    /// The connections of a placement of a module with no result: `E0312` (§8.1.9).
    Connections,
}

/// The arguments of one call, bound to its parameters.
#[derive(Debug)]
pub(in crate::types) struct ArgumentBinding {
    /// The argument in the slot of each parameter, in the order of the parameters; `None` where none binds it.
    pub(in crate::types) slots: Vec<Option<BodyExpressionId>>,
    /// Each bound argument with its slot, in the order of the arguments.
    pub(in crate::types) bound: Vec<(BodyExpressionId, usize)>,
    /// Whether every argument found its slot and every required slot is bound.
    pub(in crate::types) fits: bool,
    /// The `omitted` function of each slot left out (§3.2.2), in the order of the parameters.
    pub(in crate::types) omitted: Vec<Option<Instantiation>>,
}

/// What the lookup of a method on a carrier reaches (§3.7.8): the engine that reads it, or the carrier trait whose impl the
/// receiver lacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CarrierCall {
    /// The receiver is no carrier, or the name is no method of the carrier traits.
    NoCarrier,
    /// The lookup gave a function of a carrier trait: the engine that reads it.
    Found(Builtin),
    /// The lookup gave nothing, and a carrier trait declares the name: the receiver has no impl of it.
    Missed(Builtin),
}
