//! Calls of functions and closures. A call is typed from the declared signature of its callee
//! after each argument is checked against its parameter; a closure takes its parameter types
//! from the function type of the parameter it is passed to.

use std::ops::ControlFlow;

use crate::refusal::forms::ValueForm;
use crate::refusal::RefusedForm;
use crate::msl::Span;
use crate::pom::{Arg, BuiltinId, CallClass, DeclId, DeclKind, DeferReason, ExprId, ExprKind, ExprNode, FileId, LanguageItem, LitKind, PatKind, Resolution};

use crate::types::catalogue::{Catalogue, Lookup};
use crate::types::check::Context;
use super::ExpressionTyping;
use super::flow::ExitFrame;
use crate::types::{Builtin, Callee, IntrinsicBinding, Method, Ty};

/// The carrier methods of B.1: not rows of Appendix H, so a miss on them is not `E0161`.
const CARRIER_METHODS: &[&str] = &["changed", "prev", "rise", "fall", "others", "inflow"];

/// The methods the explicit model of unknowns took out (§3.3): a call is `E0161` with the help that names the three forms.
const REMOVED_FLAG_METHODS: &[&str] = &["known", "known_or", "is_known", "high", "level", "merge"];

impl ExpressionTyping<'_, '_> {
    /// What a callee path names, if the callee is a plain path.
    pub(in crate::types) fn callee_resolution(&self, callee: ExprId) -> Option<Resolution> {
        match &self.state.design.expr_node(callee).kind {
            ExprKind::Path(path) => self.state.design.path_node(*path).segments.last().map(|s| s.res),
            _ => None,
        }
    }

    /// The call `expr`: a call of a function, or of a name whose type is a function type.
    pub(super) fn call(&mut self, expr: ExprId) -> Option<Ty> {
        let node = self.state.design.expr_node(expr).clone();
        let file = self.file_of_expr(expr);
        let ExprKind::Call { callee, args, params, class } = &node.kind else { return None };
        if params.is_some() && !matches!(class, CallClass::Instance { module: Some(_), .. }) {
            self.refuse(file, node.span, ValueForm::ParamBlockOnCall);
            return None;
        }
        if self.refuse_forward(file, *callee, args) { return None; }
        if self.callee_resolution(*callee).is_some_and(|resolution| self.state.design.language_items().names(resolution, LanguageItem::OptionSome)) {
            return self.some(expr, args, None);
        }
        if let Some(found) = self.trait_typing().default_call(expr, *callee, args.len()) {
            return found;
        }
        if let Some(found) = self.generics().parameter_decode(expr, *callee, args) {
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
            CallClass::Probe => return self.analog().probe(expr, false),
            CallClass::Unclassified => {
                self.refuse(file, node.span, ValueForm::CallThatIsNotFunctionCall);
                return None;
            }
        }
        match self.callee_resolution(*callee) {
            Some(Resolution::Builtin(id)) => self.builtin_call(expr, id),
            Some(Resolution::Decl(decl)) => match &self.state.design.decl_data(decl).kind {
                DeclKind::Fn(_) => self.function_call(expr, *callee, decl, args),
                // A local that is no function and hides the function of its name is `E0180` (§3.5.4).
                DeclKind::FnParam(_) | DeclKind::Binding(_) if self.hidden_function(decl).is_some() && matches!(self.infer(*callee), Some(ty) if !matches!(ty, Ty::Fn(..))) => self.hidden_function_call(expr, *callee, decl, args),
                DeclKind::FnParam(_) | DeclKind::Binding(_) => self.local_call(expr, decl, args),
                DeclKind::Struct(_) | DeclKind::Variant(_) => self.constructor_call(expr, decl, args),
                DeclKind::Param(_) | DeclKind::Const(_) | DeclKind::Let(_) if self.hidden_function(decl).is_some() => self.hidden_function_call(expr, *callee, decl, args),
                _ => {
                    self.refuse(file, node.span, ValueForm::CallOfThisDeclaration);
                    None
                }
            },
            // the callee is an expression, not a name (Part III `callee ::= path | call | '(' expr ')'`)
            _ => self.value_call(expr, *callee, args),
        }
    }

    /// A call of a built-in name (`u8(1)`): a built-in type or bound is no function, `P0001` naming it.
    fn builtin_call(&mut self, expr: ExprId, id: BuiltinId) -> Option<Ty> {
        let (file, span) = (self.file_of_expr(expr), self.state.design.expr_node(expr).span);
        self.refuse_with(file, span, ValueForm::PrimitiveWithNoSignatureRow, ["built-in".to_string(), id.name()]);
        None
    }

    /// A placement of an `extern "intrinsic"` module (§8.5.17), `None` when the callee names no such module: a core module of
    /// `std/core.msl` (§14), whose body the simulator provides, is typed against its ports; any other is `P0001`, the
    /// simulator giving it no body.
    fn intrinsic_placement(&mut self, expr: ExprId, callee: ExprId, args: &[Arg]) -> Option<Option<Ty>> {
        let Some(Resolution::Decl(module)) = self.callee_resolution(callee) else { return None };
        if !matches!(&self.state.design.decl_data(module).kind, DeclKind::Module(data) if data.is_intrinsic()) {
            return None;
        }
        match self.state.design.language_items().item(module).filter(|item| item.is_core_module()) {
            Some(item) => Some(self.analog().core_module_call(expr, module, item, args)),
            None => {
                let (file, span) = (self.file_of_expr(expr), self.state.design.expr_node(expr).span);
                self.refuse(file, span, ValueForm::ExternModule);
                Some(None)
            }
        }
    }

    /// A call whose callee is an expression that names nothing (`(f)(x)` aside, which is a name: `make()(x)`, `(|y: f64| y)(x)`,
    /// `(if c { f } else { g })(x)`): its value is called by the type it has (§1.5). A function type takes the arguments; any other
    /// type is `E0180`. A callee that did not type has its own diagnostic.
    fn value_call(&mut self, expr: ExprId, callee: ExprId, args: &[Arg]) -> Option<Ty> {
        match self.infer(callee) {
            Some(Ty::Fn(params, result)) => {
                self.apply(expr, &params, args)?;
                Some(*result)
            }
            found => {
                if let Some(found) = found {
                    let (file, span) = (self.file_of_expr(expr), self.state.design.expr_node(callee).span);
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
    fn function_call(&mut self, expr: ExprId, callee: ExprId, function: DeclId, args: &[Arg]) -> Option<Ty> {
        let function = self.overload_of(function, args);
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
        self.reach(function);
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
        if self.state.design.decl_data(function).generics_span.is_some() {
            return self.generics().generic_call(expr, callee, function, args);
        }
        if let Some(owner) = self.generic_impl_of(function) {
            return self.associated_call(expr, callee, function, owner, args);
        }
        let (params, ret) = self.signature(function)?;
        self.finish_call(expr, callee, function, params, ret, args, true)
    }

    /// The typing of a call of `function` once its parameter types and result are known (a generic
    /// function's are the substituted ones): the callee recorded, the arguments bound to the
    /// parameters, the result the call's type. `pointers` holds a closure that captures out of a
    /// parameter of function type, which is a function pointer; a parameter bounded by `Fn` is not one.
    pub(in crate::types) fn finish_call(&mut self, expr: ExprId, callee: ExprId, function: DeclId, params: Vec<Ty>, ret: Ty, args: &[Arg], pointers: bool) -> Option<Ty> {
        self.state.result.callees.insert(expr, Callee::Function(function));
        self.state.result.exprs[callee.index()] = Some(Ty::Fn(params.clone(), Box::new(ret.clone())));
        let name = self.state.design.decl_data(function).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let required = Self::required_arguments(&params);
        let named = self.named_parameters(args);
        self.bind_arguments(expr, &name, &params, required, args, &named)?;
        // a parameter of function type is a function pointer: a closure that captures is refused
        let slots = self.state.result.bindings.get(&expr).cloned().unwrap_or_default();
        for (slot, param) in slots.iter().zip(&params) {
            if let (true, Some(arg), Ty::Fn(..)) = (pointers, slot, param) {
                self.refuse_capturing_pointer(*arg);
            }
        }
        Some(ret)
    }

    /// How many of `params` a call must bind: all but the maximal trailing run of `Option` ones (§3.2).
    pub(in crate::types) fn required_arguments(params: &[Ty]) -> usize {
        params.len() - params.iter().rev().take_while(|ty| matches!(ty, Ty::Option(_))).count()
    }

    /// [`Self::required_arguments`] of `params` once `args` is known to fit: `E0141`, the arity mismatch, at `span`
    /// (and `None`) when it holds fewer than the required or more than the declared.
    pub(in crate::types) fn checked_required_arguments(&mut self, file: FileId, span: Span, params: &[Ty], args: &[Arg]) -> Option<usize> {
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
    pub(in crate::types) fn named_parameters(&self, args: &[Arg]) -> Vec<Option<usize>> {
        args.iter()
            .map(|arg| match (&arg.name, arg.res) {
                (Some(_), Resolution::Decl(param)) => self.state.design.decl_data(param).parent.and_then(|owner| {
                    self.state.design.decl_data(owner).children.iter().filter(|c| matches!(self.state.design.decl_data(**c).kind, DeclKind::FnParam(_) | DeclKind::Port(_))).position(|c| *c == param)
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
    pub(in crate::types) fn bind_arguments(&mut self, expr: ExprId, name: &str, params: &[Ty], required: usize, args: &[Arg], named: &[Option<usize>]) -> Option<()> {
        let file = self.file_of_expr(expr);
        let span = self.state.design.expr_node(expr).span;
        let mut slots: Vec<Option<ExprId>> = vec![None; params.len()];
        let mut bound: Vec<(ExprId, usize)> = Vec::new();
        let mut ok = true;
        for (i, arg) in args.iter().enumerate() {
            let slot = if arg.name.is_none() { Some(i) } else { named.get(i).copied().flatten() };
            match slot {
                Some(slot) if slot < params.len() && slots[slot].is_some() => {
                    let message = format!("the parameter {} of `{name}` is already bound", slot + 1);
                    self.coded(file, "E0140", arg.span, message, "already bound");
                    ok = false;
                    self.infer(arg.value);
                }
                Some(slot) if slot < params.len() => {
                    if arg.name.is_some() && slot < required {
                        let message = format!("`{name}`: a required parameter, or an `Option` one followed by a required one, is positional only, not bound by name (§3.2.8)");
                        self.coded(file, "E0140", arg.span, message, "positional only");
                        ok = false;
                    }
                    slots[slot] = Some(arg.value);
                    bound.push((arg.value, slot));
                }
                _ => {
                    // Past the last parameter, or a name that is no parameter.
                    if let Some(written) = &arg.name {
                        let message = format!("no optional parameter `{}` in `{name}`", written.text);
                        self.coded(file, "E0140", arg.span, message, "not an optional parameter");
                    }
                    ok = false;
                    self.infer(arg.value);
                }
            }
        }
        let unbound = slots[..required].iter().any(Option::is_none);
        if unbound || args.len() > params.len() {
            let found = args.len();
            let message = if required == params.len() { format!("`{name}` takes {required} argument(s), found {found}") } else { format!("`{name}` takes {required} to {} arguments, found {found}", params.len()) };
            self.coded(file, "E0141", span, message, "wrong number of arguments");
            ok = false;
        }
        for (value, slot) in bound {
            self.check_argument(value, &params[slot]);
        }
        if !ok {
            return None;
        }
        self.state.result.bindings.insert(expr, slots);
        Some(())
    }

    /// The function of the name of `hider` (a param, a `let` or a `const` that is not a function)
    /// that `hider` hides: a `fn` of that name among the children of an enclosing namespace
    /// (Part I §3.5.4).
    fn hidden_function(&self, hider: DeclId) -> Option<DeclId> {
        let name = &self.state.design.decl_data(hider).name.as_ref()?.text;
        let mut scope = self.state.design.decl_data(hider).parent;
        while let Some(namespace) = scope {
            let data = self.state.design.decl_data(namespace);
            let hidden = data.children.iter().copied().find(|child| {
                let child_data = self.state.design.decl_data(*child);
                matches!(child_data.kind, DeclKind::Fn(_)) && child_data.name.as_ref().is_some_and(|candidate| candidate.text == *name)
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
    fn hidden_function_call(&mut self, expr: ExprId, callee: ExprId, hider: DeclId, args: &[Arg]) -> Option<Ty> {
        let file = self.file_of_expr(expr);
        let span = self.state.design.expr_node(callee).span;
        let found = self.infer(callee).map_or_else(|| "a value".to_string(), |ty| ty.name(self.state.design));
        let name = self.state.design.decl_data(hider).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let mut diagnostic = crate::msl::Diagnostic::new("E0180", format!("expected a function, found `{found}`"), span, format!("`{name}` is a `{found}` here, not the function"));
        if let Some(function) = self.hidden_function(hider) {
            let declaration = self.state.design.decl_data(function);
            if declaration.file == file {
                diagnostic = diagnostic.with_label(declaration.name.as_ref().map_or(declaration.span, |name| name.span), format!("the function `{name}` is hidden by the {} of the same name", RefusedForm::declaration_name(&self.state.design.decl_data(hider).kind)));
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
    pub(in crate::types) fn arity_mismatch(&mut self, file: FileId, span: Span, expected: impl std::fmt::Display, args: &[Arg]) {
        let found = args.len();
        self.coded(file, "E0141", span, format!("expected {expected} argument(s), found {found}"), "wrong number of arguments");
        for arg in args {
            self.infer(arg.value);
        }
    }

    /// Check each argument against its parameter, in order. Only a function call binds by name
    /// (`bind_arguments`); the callers of this one take positional arguments.
    pub(in crate::types) fn apply(&mut self, expr: ExprId, params: &[Ty], args: &[Arg]) -> Option<()> {
        let file = self.file_of_expr(expr);
        let span = self.state.design.expr_node(expr).span;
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
    /// its receiver, the row recorded (DIG-02). Every other method is `P0001` naming it.
    pub(super) fn method_call(&mut self, expr: ExprId) -> Option<Ty> {
        let node = self.state.design.expr_node(expr).clone();
        let file = self.file_of_expr(expr);
        let ExprKind::MethodCall { recv, method, generics, args, .. } = &node.kind else { return None };
        let name = method.text.as_str();
        if self.refuse_forward(file, *recv, args) {
            return None;
        }
        if generics.is_some() {
            self.refuse_with(file, node.span, ValueForm::Method, [name.to_string()]);
            return None;
        }
        if name == "others" && self.carriers().others_on_one_driver(expr, *recv, args) {
            return None;
        }
        // `c0.cs.abs()`: the receiver's type is the concrete item's, which nothing here gives (§8.4.8)
        if self.modules().untyped_template_receiver(*recv, args) {
            return None;
        }
        let builtin = match self.method_builtin(expr, &node, file) {
            ControlFlow::Continue(builtin) => builtin,
            ControlFlow::Break(ty) => return ty,
        };
        // `r.changed()` and `r.prev()` on a param (§5.3.1): the param's history, not a carrier's.
        if matches!(name, "changed" | "prev") && self.modules().param_receiver(*recv).is_some() {
            return self.modules().param_history(expr, name == "changed", *recv, args);
        }
        if builtin == Some(Builtin::Prev) {
            return self.carriers().prev_read(expr, *recv, args);
        }
        if builtin == Some(Builtin::Changed) {
            return self.carriers().changed_read(expr, *recv, args);
        }
        // §7 rule 13: a function of a bundle, called on a bundle carrier or on a bundle handle (`bundle_handles.rs`)
        if let Some(bundle) = self.modules().bundle_named_type(*recv) {
            self.state.result.exprs[recv.index()] = Some(bundle.clone());
            let Some(function) = self.method_of(&bundle, name) else {
                let message = format!("no method `{name}` on `{}`", bundle.name(self.state.design));
                self.coded(file, "E0161", method.span, message, "a bundle has the functions of its `impl` and no others");
                return None;
            };
            return self.method_call_of(expr, *recv, &bundle, function, args);
        }
        // §3.1.7: a method of a carrier is the carrier's own (above), then the `impl`s of its nature, then the value's
        if let Some(carrier @ Ty::Carrier { .. }) = self.modules().carrier_named(*recv)
            && let Some(function) = self.method_of(&carrier, name)
        {
            self.infer(*recv)?;
            return self.method_call_of(expr, *recv, &carrier, function, args);
        }
        let recv_ty = self.infer(*recv)?;
        self.method_on_value(expr, &node, recv_ty, file)
    }

    /// A method call on a value whose type is `recv_ty`: the methods the bounds of a type parameter give, those of an `impl`
    /// for the type (the project's, and `std`'s intrinsic ones), then the rows of the Appendix H catalogue.
    fn method_on_value(&mut self, expr: ExprId, node: &ExprNode, recv_ty: Ty, file: FileId) -> Option<Ty> {
        let ExprKind::MethodCall { recv, method, args, .. } = &node.kind else { return None };
        let name = method.text.as_str();
        // §3 rule 9: a value of a type parameter has the methods its bounds give
        if let Ty::Param(param) = recv_ty {
            return self.generics().parameter_method(param, name, method.span, args, file, (expr, *recv));
        }
        // §3.1.7, §3.7.8: the methods of an inherent `impl` or a trait for the receiver's type: the project's on a struct or an
        // enum, and the intrinsic methods `std` declares for the numbers and `bool` (Appendix H.1 to H.3)
        if let Some(function) = self.method_of(&recv_ty, name) {
            return match self.state.design.language_items().item(function).and_then(IntrinsicBinding::method) {
                Some(row) if row.is_typed_by_contract() => self.payload_row(expr, row, &recv_ty, args),
                Some(row) => self.intrinsic_method_call(expr, *recv, &recv_ty, function, row, args),
                None => self.method_call_of(expr, *recv, &recv_ty, function, args),
            };
        }
        let (row, params, result) = match Catalogue::method(&recv_ty, name) {
            Lookup::Row(row, params, result) => (row, params, result),
            Lookup::Payload(row) => return self.payload_row(expr, row, &recv_ty, args),
            miss => return self.method_not_found(node, &recv_ty, miss, file),
        };
        // An argument of the receiver's type takes it when it is a literal (DIG-01 AC 2).
        self.apply(expr, &params, args)?;
        self.state.result.methods.insert(expr, row);
        Some(result)
    }

    /// The built-in a stdlib item resolved to, or the built-in row of the language: `Continue` with it (`None` for a method
    /// typed from a signature or from the catalogue), or `Break` with the type of a call that is read or refused here.
    fn method_builtin(&mut self, expr: ExprId, node: &ExprNode, file: FileId) -> ControlFlow<Option<Ty>, Option<Builtin>> {
        let ExprKind::MethodCall { recv, method, args, res, .. } = &node.kind else { return ControlFlow::Continue(None) };
        let (recv, name, span) = (*recv, method.text.as_str(), node.span);
        let builtin = match res {
            // a method written in an `impl` or a trait, the project's or `std`'s, is typed from its signature
            Resolution::Decl(f) if self.is_project_method(*f) => None,
            Resolution::Decl(_) => {
                self.refuse_with(file, span, ValueForm::Method, [name.to_string()]);
                return ControlFlow::Break(None);
            }
            Resolution::Builtin(id) => match id.info().name {
                "prev" => Some(Builtin::Prev),
                "changed" => Some(Builtin::Changed),
                "inflow" => return ControlFlow::Break(self.analog().inflow_read(expr, recv, args)),
                "others" => return ControlFlow::Break(self.carriers().others_read(expr, recv, args)),
                _ => {
                    self.refuse_with(file, span, ValueForm::Method, [name.to_string()]);
                    return ControlFlow::Break(None);
                }
            },
            Resolution::Deferred(DeferReason::ReceiverTypeUnknown) | Resolution::Unresolved => None,
            Resolution::Deferred(_) => {
                self.refuse_with(file, span, ValueForm::Method, [name.to_string()]);
                return ControlFlow::Break(None);
            }
        };
        ControlFlow::Continue(builtin)
    }

    /// A method that neither an `impl` nor a row of the catalogue gives the type of its receiver: `E0161` (or `P0001` for
    /// one the catalogue may still gain) naming it, with the arguments typed all the same.
    fn method_not_found(&mut self, node: &ExprNode, recv_ty: &Ty, miss: Lookup, file: FileId) -> Option<Ty> {
        let ExprKind::MethodCall { method, args, .. } = &node.kind else { return None };
        let name = method.text.as_str();
        let type_name = recv_ty.name(self.state.design);
        // `clone` is no method of any type (§1.4.6): a value is copied where it is used.
        let copy_method = name == "clone" && !self.project_defines(name);
        // a struct or an enum has the project's methods and no others (§3.1.7), so a miss is absent
        let own_only = matches!(recv_ty, Ty::Struct(_) | Ty::Enum(_));
        if copy_method || own_only || (matches!(miss, Lookup::Absent) && !self.project_defines(name) && !CARRIER_METHODS.contains(&name)) {
            let message = format!("no method `{name}` on `{type_name}`");
            let diagnostic = crate::msl::Diagnostic::new("E0161", message, method.span, format!("`{type_name}` has no such method (Appendix H)"));
            let help = if copy_method {
                Some(crate::msl::diag::COPY_HELP)
            } else if REMOVED_FLAG_METHODS.contains(&name) {
                Some(crate::msl::diag::UNKNOWN_HELP)
            } else {
                None
            };
            self.report(file, help.map_or(diagnostic.clone(), |help| diagnostic.with_help(help)));
        } else {
            self.refuse_with(file, method.span, ValueForm::MethodOn, [name.to_string(), type_name.to_string()]);
        }
        for arg in args {
            self.infer(arg.value);
        }
        return None;
    }

    /// A row of H.3 or H.4 that takes a closure, a message or a value of the payload's type:
    /// `expect`, `unwrap_or_else`, `map`, `and_then` on an `Option<T>`, `then` and `then_some` on
    /// a `bool`. A closure's parameter is the payload `T`; its body's type is the result's.
    fn payload_row(&mut self, expr: ExprId, row: Method, recv: &Ty, args: &[Arg]) -> Option<Ty> {
        if matches!(recv, Ty::Array(..) | Ty::Range { .. } | Ty::Iterator { .. }) {
            return self.sequence_row(expr, row, recv, args);
        }
        let node = self.state.design.expr_node(expr).clone();
        let file = self.file_of_expr(expr);
        let payload = match recv {
            Ty::Option(inner) => (**inner).clone(),
            _ => Ty::Unit,
        };
        if args.len() != 1 {
            self.arity_mismatch(file, node.span, 1, args);
            return None;
        }
        let value = args[0].value;
        let result = match row {
            Method::Expect => {
                if !matches!(&self.state.design.expr_node(value).kind, ExprKind::Lit(lit) if matches!(lit.kind, LitKind::Str { .. })) {
                    self.infer(value);
                    self.checker.refuse(file, self.checker.state.design.expr_node(value).span, ValueForm::ExpectWithMessageThatIsNotString);
                    return None;
                }
                self.check(value, &Ty::Str);
                payload
            }
            Method::ThenSome => Ty::Option(Box::new(self.infer(value)?)),
            Method::UnwrapOrElse => {
                self.check_argument(value, &Ty::Fn(vec![], Box::new(payload.clone())));
                payload
            }
            Method::Map | Method::AndThen | Method::Then => {
                if !matches!(self.state.design.expr_node(value).kind, ExprKind::Closure { .. }) {
                    self.infer(value);
                    self.checker.refuse_with(file, self.checker.state.design.expr_node(value).span, ValueForm::WithArgumentThatIsNotClosure, [match row { Method::Map => "map", Method::AndThen => "and_then", _ => "then" }.to_string()]);
                    return None;
                }
                let params: Vec<Ty> = if row == Method::Then { vec![] } else { vec![payload] };
                let body = self.closure_typed(value, &params, None)?;
                match row {
                    Method::AndThen if matches!(body, Ty::Option(_)) => body,
                    Method::AndThen => {
                        let span = self.state.design.expr_node(value).span;
                        self.checker.mismatch_text(file, span, "Option<_>", &body.name(self.checker.state.design));
                        return None;
                    }
                    _ => Ty::Option(Box::new(body)),
                }
            }
            _ => return None,
        };
        self.state.result.methods.insert(expr, row);
        Some(result)
    }

    /// A closure passed where `expected` is the declared type of the parameter. Anywhere else
    /// it is `P0001`: the subset has no type variable to infer its parameters with.
    pub(super) fn closure(&mut self, expr: ExprId, expected: &Ty) -> Option<Ty> {
        let Ty::Fn(declared, result) = expected else { return self.closure_value(expr) };
        self.closure_typed(expr, declared, Some(result))?;
        Some(expected.clone())
    }

    /// A closure whose parameters take `declared`: its body is checked against `result`, or
    /// inferred when `result` is `None` (the rows of Appendix H.3 and H.4 that take a closure,
    /// whose result type is the body's). Gives the type of the body.
    pub(super) fn closure_typed(&mut self, expr: ExprId, declared: &[Ty], result: Option<&Ty>) -> Option<Ty> {
        let node = self.state.design.expr_node(expr).clone();
        let file = self.file_of_expr(expr);
        let ExprKind::Closure { params, ret, body, .. } = &node.kind else { return None };
        if params.len() != declared.len() {
            let message = format!("expected a closure of {} parameter(s), found {}", declared.len(), params.len());
            self.report(file, crate::msl::Diagnostic::new("E0180", format!("mismatched types: {message}"), node.span, message));
            return None;
        }
        for (param, ty) in params.iter().zip(declared) {
            let pat = self.state.design.pat_node(param.pat).clone();
            let PatKind::Ident { sub: None, binding, res: Resolution::Unresolved, .. } = &pat.kind else {
                // §1.6.11: a closure parameter takes an irrefutable pattern
                self.patterns().irrefutable_pattern(file, param.pat, ty, "a closure parameter");
                continue;
            };
            if let Some(annotation) = param.ty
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
        let outer = std::mem::replace(&mut self.state.values.context, Context::Function);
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
        self.state.result.exprs[expr.index()] = Some(Ty::Fn(declared.to_vec(), Box::new(found.clone())));
        self.record_closure(expr);
        Some(found)
    }

    /// The result type of a closure whose result was inferred: its body's, or, when the body
    /// never completes, the type of its first `return`; a `return` of another type than the body's
    /// is a mismatch.
    fn settle_result(&mut self, file: crate::pom::FileId, span: crate::msl::Span, body: Ty, returned: Option<Ty>) -> Ty {
        match returned {
            Some(returned) if body == Ty::Never => returned,
            Some(returned) if body != returned => {
                self.mismatch(file, span, &returned, &body);
                returned
            }
            _ => body,
        }
    }
}
