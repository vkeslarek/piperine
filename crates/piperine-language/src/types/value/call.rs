//! Calls of functions and closures. A call is typed from the declared signature of its callee
//! after each argument is checked against its parameter; a closure takes its parameter types
//! from the function type of the parameter it is passed to.

use std::ops::ControlFlow;

use crate::refusal::forms::ValueForm;
use crate::refusal::RefusedForm;
use crate::msl::Span;
use crate::pom::{BodyArgument, CallClass, DeclarationId, DeclarationKind, DeferReason, BodyExpressionId, BodyExpressionKind, ExpressionNode, FileId, LanguageItem, BodyPatternKind, PomResolution};
use crate::types::generics::GenericsSolver;

use crate::types::check::TypeCheckContext;
use super::ExpressionTyping;
use super::flow::ExitFrame;
use crate::types::{Builtin, Callee, Capture, IntrinsicBinding, CheckedType, MethodCandidates};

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
        if let Some(found) = self.trait_typing().default_call(expr, callee, args.len()) {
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

    /// The call `expr`: a call of a function, or of a name whose type is a function type.
    pub(super) fn call(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        let node = self.state.design.expression_node(expr).clone();
        let file = self.file_of_expression(expr);
        let BodyExpressionKind::Call { callee, arguments: args, params, class } = &node.kind else { return None };
        if params.is_some() && !matches!(class, CallClass::Instance { module: Some(_), .. }) {
            self.refuse(file, node.span, ValueForm::ParamBlockOnCall);
            return None;
        }
        if self.refuse_forward(file, *callee, args) { return None; }
        if self.callee_resolution(*callee).is_some_and(|resolution| self.state.design.language_items().names(resolution, LanguageItem::OptionSome)) {
            return self.some(expr, args, None);
        }
        if let Some(found) = self.call_by_declaration(expr, *callee, args) {
            return found;
        }
        match class {
            CallClass::Function => {}
            CallClass::Instance { module: Some(module), .. } => return self.modules().placement(expr, *module),
            CallClass::Instance { module: None, via: None } if let Some(found) = self.intrinsic_placement(expr, *callee, args) => return found,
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
                self.refuse(file, node.span, ValueForm::CallThatIsNotFunctionCall);
                return None;
            }
        }
        match self.callee_resolution(*callee) {
            Some(resolution) if self.names_primitive(resolution) => self.builtin_call(expr, *callee),
            Some(PomResolution::Declaration(decl)) => match &self.state.design.declaration_data(decl).kind {
                DeclarationKind::Fn(_) => self.function_call(expr, *callee, decl, args),
                // A local that is no function and hides the function of its name is `E0180` (§3.5.4).
                DeclarationKind::FnParam(_) | DeclarationKind::Binding(_) if self.hidden_function(decl).is_some() && matches!(self.infer(*callee), Some(ty) if !matches!(ty, CheckedType::Fn(..))) => self.hidden_function_call(expr, *callee, decl, args),
                DeclarationKind::FnParam(_) | DeclarationKind::Binding(_) => self.local_call(expr, decl, args),
                DeclarationKind::Struct(_) | DeclarationKind::Variant(_) => self.constructor_call(expr, decl, args),
                DeclarationKind::Param(_) | DeclarationKind::Const(_) | DeclarationKind::Let(_) if self.hidden_function(decl).is_some() => self.hidden_function_call(expr, *callee, decl, args),
                _ => {
                    self.refuse(file, node.span, ValueForm::CallOfThisDeclaration);
                    None
                }
            },
            // the callee is an expression, not a name (Part III `callee ::= path | call | '(' expr ')'`)
            _ => self.value_call(expr, *callee, args),
        }
    }

    /// Whether a callee resolved to a type the checker holds as its own (`bool`, `u8`, `UInt`) or to `gnd`: no function.
    fn names_primitive(&self, resolution: PomResolution) -> bool {
        matches!(resolution, PomResolution::Ground) || self.state.design.language_items().primitive(resolution).is_some()
    }

    /// A call of a primitive type or of `gnd` (`u8(1)`): no function, `P0001` naming it as written.
    fn builtin_call(&mut self, expr: BodyExpressionId, callee: BodyExpressionId) -> Option<CheckedType> {
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        let written = match &self.state.design.expression_node(callee).kind {
            BodyExpressionKind::Path(path) => self.state.design.path_node(*path).segments.last().map_or_else(String::new, |segment| segment.name.text.clone()),
            _ => String::new(),
        };
        self.refuse_with(file, span, ValueForm::PrimitiveWithNoSignatureRow, ["built-in".to_string(), written]);
        None
    }

    /// A placement of an `extern "intrinsic"` module (§8.5.17), `None` when the callee names no such module: a core module of
    /// `std/core.msl` (§14), whose body the simulator provides, is typed against its ports; any other is `P0001`, the
    /// simulator giving it no body.
    fn intrinsic_placement(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, args: &[BodyArgument]) -> Option<Option<CheckedType>> {
        let Some(PomResolution::Declaration(module)) = self.callee_resolution(callee) else { return None };
        if !matches!(&self.state.design.declaration_data(module).kind, DeclarationKind::Module(data) if data.is_intrinsic()) {
            return None;
        }
        match self.state.design.language_items().item(module).filter(|item| item.is_core_module()) {
            Some(item) => Some(self.analog().core_module_call(expr, module, item, args)),
            None => {
                let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
                self.refuse(file, span, ValueForm::ExternModule);
                Some(None)
            }
        }
    }

    /// A call whose callee is an expression that names nothing (`(f)(x)` aside, which is a name: `make()(x)`, `(|y: f64| y)(x)`,
    /// `(if c { f } else { g })(x)`): its value is called by the type it has (§1.5). A function type takes the arguments; any other
    /// type is `E0180`. A callee that did not type has its own diagnostic.
    fn value_call(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, args: &[BodyArgument]) -> Option<CheckedType> {
        match self.infer(callee) {
            Some(CheckedType::Fn(params, result, _)) => {
                self.apply(expr, &params, args)?;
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
        // `include_str` is typed by its own rules, not as a call of its declaration (§20)
        if self.state.design.language_items().item(function) == Some(LanguageItem::IncludeStr) {
            return self.include_str(expr, args);
        }
        if let Some(intrinsic) = self.intrinsic_of(function) {
            return self.intrinsic_call(expr, function, intrinsic, args);
        }
        if let Some(item) = self.state.design.language_items().item(function).filter(|item| item.is_core_function()) {
            return self.analog().core_function_call(expr, function, item, args);
        }
        // the function a path to a trait function reaches is the impl's own, chosen by the receiver (`trait_path_call`), not
        // the trait's, whose signature may name `Self::WIDTH`
        if !self.is_trait_function(function) {
            self.reach(function);
        }
        self.refuse_outside_class(expr, function);
        self.modules().emitting_call(expr, function);
        self.check_call_class(expr, function);
        if self.is_trait_function(function) {
            return self.trait_path_call(expr, function, args);
        }
        // `emit` is typed as any function with a named variadic, then held to the rules of a record site (§19)
        if self.state.design.language_items().item(function) == Some(LanguageItem::Emit) {
            let typed = self.generics().generic_call(expr, callee, function, args);
            self.modules().emit_call(expr, args);
            return typed;
        }
        if self.state.design.declaration_data(function).generics_span.is_some() {
            return self.generics().generic_call(expr, callee, function, args);
        }
        if let Some(owner) = self.generic_impl_of(function) {
            return self.associated_call(expr, callee, function, owner, args);
        }
        let (params, ret) = self.signature(function)?;
        self.finish_call(expr, callee, function, params, ret, args)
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
    /// parameters, the result the call's type.
    pub(in crate::types) fn finish_call(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, function: DeclarationId, params: Vec<CheckedType>, ret: CheckedType, args: &[BodyArgument]) -> Option<CheckedType> {
        self.state.result.callees.insert(expr, Callee::Function(function));
        self.state.result.expressions[callee.index()] = Some(CheckedType::Fn(params.clone(), Box::new(ret.clone()), Capture::nothing()));
        let name = self.state.design.declaration_data(function).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let required = Self::required_arguments(&params);
        let named = self.named_parameters(args);
        self.bind_arguments(expr, &name, &params, required, args, &named)?;
        Some(ret)
    }

    /// How many of `params` a call must bind: all but the maximal trailing run of `Option` ones (§3.2).
    pub(in crate::types) fn required_arguments(params: &[CheckedType]) -> usize {
        params.len() - params.iter().rev().take_while(|ty| matches!(ty, CheckedType::Option(_))).count()
    }

    /// [`Self::required_arguments`] of `params` once `args` is known to fit: `E0141`, the arity mismatch, at `span`
    /// (and `None`) when it holds fewer than the required or more than the declared.
    pub(in crate::types) fn checked_required_arguments(&mut self, file: FileId, span: Span, params: &[CheckedType], args: &[BodyArgument]) -> Option<usize> {
        let required = Self::required_arguments(params);
        if args.len() < required || args.len() > params.len() {
            let expected = if required == params.len() { required.to_string() } else { format!("{required} to {}", params.len()) };
            self.arity_mismatch(file, span, expected, args);
            return None;
        }
        Some(required)
    }

    /// The parameter each argument of a call names (`name: value`, §3.2.4), by its position among the parameters of the
    /// function or the ports of the core module that declares them; `None` for a positional argument and for a name that
    /// is no parameter.
    pub(in crate::types) fn named_parameters(&self, args: &[BodyArgument]) -> Vec<Option<usize>> {
        args.iter()
            .map(|arg| match (&arg.name, arg.resolution) {
                (Some(_), PomResolution::Declaration(param)) => self.state.design.declaration_data(param).parent.and_then(|owner| {
                    self.state.design.declaration_data(owner).children.iter().filter(|c| matches!(self.state.design.declaration_data(**c).kind, DeclarationKind::FnParam(_) | DeclarationKind::Port(_))).position(|c| *c == param)
                }),
                _ => None,
            })
            .collect()
    }

    /// §3.2: binds the arguments of a call of `name` to its parameters. The first `required`
    /// parameters are required, the rest optional (a function's maximal trailing run of
    /// `Option<T>` ones, §3.2.7); positional arguments bind in order, a named one binds the
    /// parameter `named[i]` it names (`None`: it names no parameter, `E0140`; for a function the
    /// POM has reported that already), a named one for a required parameter is `E0140`
    /// (§3.2.8), and a required parameter left unbound or an argument past the last parameter
    /// is `E0141`. An argument of type `T` for `Option<T>` is `Some` of it, one of type
    /// `Option<T>` is as it is (§3.2.3, §3.2.10). The binding, one slot per parameter, is kept
    /// per call.
    pub(in crate::types) fn bind_arguments(&mut self, expr: BodyExpressionId, name: &str, params: &[CheckedType], required: usize, args: &[BodyArgument], named: &[Option<usize>]) -> Option<()> {
        let binding = self.argument_slots(expr, name, ArgumentShape { parameters: params.len(), required }, args, named);
        for (value, slot) in &binding.bound {
            self.check_argument(*value, &params[*slot]);
        }
        if !binding.fits {
            return None;
        }
        self.state.result.bindings.insert(expr, binding.slots);
        Some(())
    }

    /// The slots of a call of `name` whose parameters `shape` counts, each argument in the slot of the parameter it binds,
    /// and its binding errors reported: a second argument for one slot, a named one for a required parameter or one that
    /// names no parameter is `E0140`, a required parameter left unbound or an argument past the last is `E0141` (§3.2).
    /// The arguments are not typed against their parameters: the caller does that (an ordinary call by
    /// [`Self::check_argument`], a probe by the natures of its nodes).
    pub(in crate::types) fn argument_slots(&mut self, expr: BodyExpressionId, name: &str, shape: ArgumentShape, args: &[BodyArgument], named: &[Option<usize>]) -> ArgumentBinding {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let mut binding = ArgumentBinding { slots: vec![None; shape.parameters], bound: Vec::new(), fits: true };
        for (i, arg) in args.iter().enumerate() {
            let slot = if arg.name.is_none() { Some(i) } else { named.get(i).copied().flatten() };
            match slot {
                Some(slot) if slot < shape.parameters && binding.slots[slot].is_some() => {
                    let message = format!("the parameter {} of `{name}` is already bound", slot + 1);
                    self.coded(file, "E0140", arg.span, message, "already bound");
                    binding.fits = false;
                    self.infer(arg.value);
                }
                Some(slot) if slot < shape.parameters => {
                    if arg.name.is_some() && slot < shape.required {
                        let message = format!("`{name}`: a required parameter, or an `Option` one followed by a required one, is positional only, not bound by name (§3.2.8)");
                        self.coded(file, "E0140", arg.span, message, "positional only");
                        binding.fits = false;
                    }
                    binding.slots[slot] = Some(arg.value);
                    binding.bound.push((arg.value, slot));
                }
                _ => {
                    // Past the last parameter, or a name that is no parameter.
                    if let Some(written) = &arg.name {
                        let message = format!("no optional parameter `{}` in `{name}`", written.text);
                        self.coded(file, "E0140", arg.span, message, "not an optional parameter");
                    }
                    binding.fits = false;
                    self.infer(arg.value);
                }
            }
        }
        let unbound = binding.slots[..shape.required].iter().any(Option::is_none);
        if unbound || args.len() > shape.parameters {
            let (required, found) = (shape.required, args.len());
            let message = if required == shape.parameters { format!("`{name}` takes {required} argument(s), found {found}") } else { format!("`{name}` takes {required} to {} arguments, found {found}", shape.parameters) };
            self.coded(file, "E0141", span, message, "wrong number of arguments");
            binding.fits = false;
        }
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

    /// Check each argument against its parameter, in order. Only a function call binds by name
    /// (`bind_arguments`); the callers of this one take positional arguments.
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
        let BodyExpressionKind::MethodCall { receiver: recv, arguments: args, .. } = &node.kind else { return None };
        if self.refuse_forward(file, *recv, args) {
            return None;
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
        let builtin = match self.method_builtin(expr, &node, file, carrier_method) {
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
        let recv_ty = self.method_receiver(*recv)?;
        let declared = self.modules().carrier_named(*recv).unwrap_or_else(|| recv_ty.clone());
        self.method_on_value(expr, &node, declared, recv_ty, file)
    }

    /// §7 rule 13: a function of a bundle, called on a bundle carrier or on a bundle handle (`bundle_handles.rs`): the bundle's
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
        if self.modules().param_receiver(*recv).is_some() {
            let changes = self.state.design.language_items().declaration(LanguageItem::ChangesChanged).and_then(|function| self.state.design.declaration_data(function).parent);
            let found = changes.and_then(|changes| self.state.traits.item(changes, name)).and_then(|function| self.carrier_builtin_of(function));
            return ControlFlow::Continue(found.map_or(CarrierCall::NoCarrier, CarrierCall::Found));
        }
        if self.modules().bundle_named_type(*recv).is_some() {
            return ControlFlow::Continue(CarrierCall::NoCarrier);
        }
        let Some(mut carrier) = self.modules().carrier_named(*recv) else { return ControlFlow::Continue(CarrierCall::NoCarrier) };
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
        ControlFlow::Continue(missed.map_or(CarrierCall::NoCarrier, CarrierCall::Missed))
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
            return self.generics().parameter_method(param, name, method.span, args, file, (expr, *recv));
        }
        // §3.1.7, §3.7.8: the methods of an inherent `impl` or a trait for the receiver's type: the project's on a struct or an
        // enum, and the intrinsic methods `std` declares (Appendix H); an integer range with both bounds also has the methods
        // of the iterator it is (H.6 rule 3)
        let found = match self.method_of(expr, &declared, name) {
            found @ Some(_) => found,
            None => recv_ty.range_iterator().and_then(|iterator| self.method_of(expr, &iterator, name)),
        };
        let Some((function, receiver)) = found else { return self.method_not_found(node, &declared, file) };
        // an `Event` whose method `bool` gave is read as that `bool` (§13 rule 2)
        if declared == CheckedType::Event && receiver == CheckedType::Bool {
            let read = self.carriers().event_read_as_bool(*recv);
            self.state.result.expressions[recv.index()] = Some(read);
        }
        match self.state.design.language_items().item(function).and_then(IntrinsicBinding::method) {
            Some(row) if row.is_typed_by_contract() => self.sequence_row(expr, function, row, &receiver, args),
            Some(row) => self.intrinsic_method_call(expr, *recv, &receiver, function, row, args),
            None => self.method_call_of(expr, *recv, &receiver, function, args),
        }
    }

    /// The type of the receiver `recv` of a method call. An `Event` where events are read (a guard, a reaction body) stays
    /// an `Event` here, so the lookup tries its own ranks before those of the `bool` it reads as (§3.7.8, §13 rule 2).
    fn method_receiver(&mut self, recv: BodyExpressionId) -> Option<CheckedType> {
        if !self.carriers().reads_events() {
            return self.infer(recv);
        }
        let saved = self.state.values.event_slot;
        self.state.values.event_slot = Some(recv);
        let found = self.infer(recv);
        self.state.values.event_slot = saved;
        found
    }

    /// The built-in a stdlib item resolved to, or the built-in row of the language: `Continue` with it (`None` for a method
    /// typed from a signature or from the catalogue), or `Break` with the type of a call that is read or refused here.
    fn method_builtin(&mut self, expr: BodyExpressionId, node: &ExpressionNode, file: FileId, carrier_method: Option<Builtin>) -> ControlFlow<Option<CheckedType>, Option<Builtin>> {
        let BodyExpressionKind::MethodCall { receiver: recv, arguments: args, resolution: res, .. } = &node.kind else { return ControlFlow::Continue(None) };
        let (recv, span) = (*recv, node.span);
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
            PomResolution::Declaration(_) | PomResolution::PreludeFamily { .. } | PomResolution::Ground => {
                self.refuse(file, span, ValueForm::MethodOutsideCatalogue);
                return ControlFlow::Break(None);
            }
            PomResolution::Deferred(DeferReason::ReceiverTypeUnknown) | PomResolution::Unresolved => None,
            PomResolution::Deferred(_) => {
                self.refuse(file, span, ValueForm::MethodOutsideCatalogue);
                return ControlFlow::Break(None);
            }
        };
        ControlFlow::Continue(builtin)
    }

    /// A method no rank of the lookup (§3.7.8) gives the type of its receiver, whatever the type: `E0161` naming it, with the
    /// arguments typed all the same.
    pub(super) fn method_not_found(&mut self, node: &ExpressionNode, recv_ty: &CheckedType, file: FileId) -> Option<CheckedType> {
        let BodyExpressionKind::MethodCall { method, arguments: args, .. } = &node.kind else { return None };
        let name = method.text.as_str();
        let type_name = recv_ty.name(self.state.design);
        // a method the language took out (§1.4.6, §3.3) is no method of any type: the help names what replaced it
        let removed_help = if self.state.lookup.project_defines(name) { None } else { crate::msl::diagnostic::RemovedNames::method_help(name) };
        let message = format!("no method `{name}` on `{type_name}`");
        let diagnostic = crate::msl::Diagnostic::new("E0161", message, method.span, format!("`{type_name}` has no such method (Appendix H)"));
        self.report(file, removed_help.map_or(diagnostic.clone(), |help| diagnostic.with_help(help)));
        for arg in args {
            self.infer(arg.value);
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
            let pat = self.state.design.pattern_node(param.pattern).clone();
            let BodyPatternKind::Identifier { sub: None, binding, resolution: PomResolution::Unresolved, .. } = &pat.kind else {
                // §1.6.11: a closure parameter takes an irrefutable pattern
                self.patterns().irrefutable_pattern(file, param.pattern, ty, "a closure parameter");
                continue;
            };
            if let Some(annotation) = param.value_type
                && let Some(written) = self.lower_type(annotation)
                && written != *ty
            {
                let span = self.state.design.type_node(annotation).span;
                self.mismatch(file, span, ty, &written);
            }
            self.state.result.locals.insert(*binding, ty.clone());
        }
        let written = ret.and_then(|annotation| self.lower_type(annotation).map(|ty| (annotation, ty)));
        if let (Some(result), Some((annotation, written))) = (result, &written)
            && written != result
        {
            let span = self.state.design.type_node(*annotation).span;
            self.mismatch(file, span, result, written);
        }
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
        let returned = self.state.values.flow.leave_body(enclosing).and_then(|frame| frame.returned);
        self.state.values.context = outer;
        self.state.values.places.leave_closure();
        let found = self.settle_result(file, node.span, found?, returned);
        self.record_closure(expr);
        let captures = self.state.values.closures.get(&expr).is_some_and(|info| !info.captures.is_empty());
        self.state.result.expressions[expr.index()] = Some(CheckedType::Fn(declared.to_vec(), Box::new(found.clone()), Capture::of_closure(captures)));
        Some(found)
    }

    /// The result type of a closure whose result was inferred: its body's, or, when the body
    /// never completes, the type of its first `return`; a `return` of another type than the body's
    /// is a mismatch.
    fn settle_result(&mut self, file: crate::pom::FileId, span: crate::msl::Span, body: CheckedType, returned: Option<CheckedType>) -> CheckedType {
        match returned {
            Some(returned) if body == CheckedType::Never => returned,
            Some(returned) if body != returned => {
                self.mismatch(file, span, &returned, &body);
                returned
            }
            _ => body,
        }
    }
}

/// How many parameters a call binds and how many of them it must: the shape [`ExpressionTyping::argument_slots`] binds to.
#[derive(Clone, Copy, Debug)]
pub(in crate::types) struct ArgumentShape {
    /// Every parameter of the callee.
    pub(in crate::types) parameters: usize,
    /// The leading parameters a call must bind: all but the trailing run of `Option` ones (§3.2.7).
    pub(in crate::types) required: usize,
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
