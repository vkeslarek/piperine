//! Modules: params, ports and signals as typed nodes, module-body `let`s, and the placement of
//! one module in another (§8.1): node arguments by nature and count, param block by type.

use std::collections::{BTreeMap, BTreeSet};

use crate::msl::{Diagnostic, Span};
use crate::pom::{BodyArgument, DeclarationId, DeclarationKind, Direction, BodyExpressionId, BodyExpressionKind, BodyFieldInitializer, FileId, LetData, ParamData, BodyPatternKind, PatternId, PortData, PomResolution, SignalData, StructClass, BodyTypeId};

use crate::types::check::TypeCheckContext;
use crate::types::stage::MisplacedPlacement;
use super::ModuleTyping;
use super::tables::OpenPlacement;
use crate::types::carrier::initial_values::UnstartedPort;
use crate::types::traits::derives::DerivedTrait;
use crate::types::analog::nature_rules::NatureRules;
use crate::types::{Callee, Substitution, CheckedType};
use crate::types::value::call::CallParameters;
use crate::types::generics::bounds::BoundCheck;
use crate::types::generics::constant_reads::ConstantReads;

impl ModuleTyping<'_, '_> {
    /// Whether `ty` is what a port or a signal records as its carrier type: a carrier, or an array of carriers, of nodes, or of a
    /// nature parameter (the parameter is a node of the nature a placement gives it, read under its substitution).
    pub(in crate::types) fn is_carrier_port_type(&mut self, ty: &CheckedType) -> bool {
        match ty {
            CheckedType::Carrier { .. } => true,
            CheckedType::Array(..) => ty.is_carrier_element() || self.is_nature_parameter(ty.innermost()),
            _ => false,
        }
    }

    /// `dir name: Nature;` — a node, or a carrier of `Bit<T>` that takes a direction (`E0310`).
    /// A default is the first commit of an `out` carrier or of a resolved one, and what an `in` port of the top starts at
    /// (`E0210`); on any other port it is `E0311`.
    pub(in crate::types) fn port(&mut self, decl: DeclarationId, port: &PortData, file: FileId) {
        let ty = self.listed_port_type(decl, port, file);
        if let Some(carrier) = ty.clone().filter(|t| self.is_carrier_port_type(t)) {
            self.state.result.carriers.insert(decl, carrier);
        }
        let span = self.state.design.type_node(port.value_type).span;
        self.carriers().port_direction(ty.as_ref(), port.direction, file, span);
        let Some(default) = port.default.filter(|default| !self.judged_over_its_bundle(decl, ty.as_ref(), *default)) else { return };
        match (&ty, port.direction) {
            // the initial value of a resolved port is the module's first drive of it, of the driven type (§5.2.3), and that of an
            // array of them the first drive of each element
            (Some(resolved), None) if self.is_resolved(resolved) => self.analog().resolved_initial(decl, resolved, default),
            // an array of carriers takes an array of values: `[x; K]` or `[a, b, c]` (§5.1.8)
            (Some(array @ CheckedType::Array(..)), Some(crate::msl::ast::Direction::Out | crate::msl::ast::Direction::In)) if array.is_carrier_element() && matches!(array.innermost(), CheckedType::Carrier { .. }) => {
                let value = self.initial_value_type(decl, array.read_value());
                self.state.positions.note(default, 10, "the initial value of a port");
                self.array_initial_value(default, &value);
            }
            (Some(value), _) if !matches!(value.innermost(), CheckedType::Node(_) | CheckedType::Carrier { .. }) && !self.is_nature_parameter(value.innermost()) => {
                let span = self.state.design.expression_node(default).span;
                self.carriers().misplaced_initial_value(UnstartedPort::ValueInput, file, span);
                self.state.positions.note_refused_input(decl);
                self.expressions().infer(default);
            }
            // An `in` port of a top level starts at its written value too (§3.3.4, §23.1 rule 9).
            (Some(CheckedType::Carrier { value, .. }), Some(crate::msl::ast::Direction::Out | crate::msl::ast::Direction::In)) => {
                self.state.positions.note(default, 10, "the initial value of a port");
                self.within(TypeCheckContext::Const, |this| this.expressions().check_as(default, value, "E0210"));
            }
            (Some(node), _) if !matches!(node.innermost(), CheckedType::Carrier { .. }) => {
                let span = self.state.design.expression_node(default).span;
                self.carriers().misplaced_initial_value(UnstartedPort::Node, file, span);
                self.expressions().infer(default);
            }
            // a carrier with the wrong direction (`E0310`) or a type that did not resolve is refused already
            _ => {
                self.expressions().infer(default);
            }
        }
    }

    /// Whether `ty` is a carrier of a nature that combines drives, or an array of them.
    fn is_resolved(&self, ty: &CheckedType) -> bool {
        matches!(ty.innermost(), CheckedType::Carrier { nature, value } if NatureRules::of_carrier(&self.state.traits, *nature, value).resolved)
    }

    /// `name: T = default where cond;`: `T` is a value type a param may hold (§8.1.15), a number, `bool`, an enum, `str`, a module (its value a template `Name { params }`) or a struct, tuple, array or `Option` of them, or a function type; `where` is `bool` (`E0318`).
    pub(in crate::types) fn param(&mut self, decl: DeclarationId, param: &ParamData) {
        let ty = self.expressions().lower_type(param.value_type).and_then(|ty| match ty {
            // a `str` param is an elaboration value: its text is fixed at elaboration (§8.1.19)
            CheckedType::F64 | CheckedType::Bool | CheckedType::Str | CheckedType::Module(_) => Some(ty),
            // a param of a function type (`f: fn(f64) -> f64`) holds a closure or a function, as one bounded by `Fn(..)` does
            CheckedType::Fn(..) => Some(ty),
            // an array of templates (`pair: [Cell; 2]`, §8.4.1): each element a template, the param structural as one template is
            CheckedType::Array(ref element, _) if matches!(**element, CheckedType::Module(_)) => Some(ty),
            // An integer, enum, `Option` or composite param (PI-01 to PI-03, CV-18).
            plain if self.expressions().is_param_type(&plain) => Some(plain),
            // a param of a type parameter (`reset: T`, §8.1.15): typed under the parameter's bounds
            CheckedType::Param(parameter) if self.expressions().is_value_type_parameter(parameter) => Some(CheckedType::Param(parameter)),
            // a param of a type parameter bound by `Fn(P)` (`cell: C`, §8.4.1) holds a template of a module that fits `P`
            CheckedType::Param(parameter) if self.generics().callable_of(parameter).is_some() => Some(CheckedType::Param(parameter)),
            other => {
                let node = self.state.design.type_node(param.value_type).clone();
                let file = self.state.design.declaration_data(node.owner).file;
                let found = other.name(self.checker.state.design).to_string();
                self.checker.mismatch_text(file, node.span, "a value type a param may hold, no node, carrier, event, range or iterator and no function value in a part (§8.1.15)", &found);
                None
            }
        });
        if let (Some(ty), Some(default)) = (&ty, param.default) {
            // a param of a type parameter that has a default type takes a default value of that type (§8.4.3)
            let expected = match ty {
                CheckedType::Param(parameter) => self.generics().type_default_of(*parameter).unwrap_or_else(|| ty.clone()),
                _ => ty.clone(),
            };
            self.state.positions.note(default, 7, "the default of a param");
            self.state.positions.note_default_owner(default, decl);
            self.within(TypeCheckContext::Const, |this| this.expressions().check(default, &expected));
            self.default_reads_later_param(decl, default);
        }
        // the value nothing binds is folded from the body of `omitted` (§8.1.17), so the check reaches it
        if let (Some(ty), None) = (&ty, param.default)
            && let Some(omitted) = self.expressions().omission(ty)
        {
            self.reach(omitted.item);
        }
        if let Some(cond) = param.where_ {
            self.state.positions.note(cond, 9, "the `where` of a param");
            self.within(TypeCheckContext::Const, |this| this.expressions().check_as(cond, &CheckedType::Bool, "E0318"));
            self.where_reads_later_param(decl, cond);
        }
    }

    /// A default reads the params declared before its own only: one that reads `decl` itself or a param of the same module declared
    /// after it is `E0321` naming the param read, once (§8.1.16), whether an instance is placed or not.
    fn default_reads_later_param(&mut self, decl: DeclarationId, default: BodyExpressionId) {
        let design = self.state.design;
        let own = design.declaration_data(decl);
        let mut read = Vec::new();
        crate::pom::BodyWalk::new(design).descendants_depth_first(default, &mut read);
        let later = read.into_iter().filter_map(|expression| design.path_declaration(expression)).find(|read| {
            let other = design.declaration_data(*read);
            matches!(other.kind, DeclarationKind::Param(_)) && other.parent == own.parent && other.span.start >= own.span.start
        });
        let Some(later) = later else { return };
        let name = design.declaration_data(later).name.as_ref().map_or("?", |name| name.text.as_str());
        let message = format!("a param default is not an expression over params and constants declared before it: it reads `{name}`, which is not declared before this param (§8.1.16)");
        self.coded(own.file, "E0321", design.expression_node(default).span, message, "reads a param not declared before it");
    }

    /// A `where` may read its own param and earlier ones only: a read of a param of the same
    /// module declared after `decl` is `E0318` naming it (§8.1.1).
    fn where_reads_later_param(&mut self, decl: DeclarationId, expr: BodyExpressionId) {
        let node = self.state.design.expression_node(expr).clone();
        if let BodyExpressionKind::Path(path) = &node.kind
            && let Some(PomResolution::Declaration(read)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution)
        {
            let (own, other) = (self.state.design.declaration_data(decl), self.state.design.declaration_data(read));
            if matches!(other.kind, DeclarationKind::Param(_)) && other.parent == own.parent && other.span.start > own.span.start {
                let name = other.name.as_ref().map_or("?", |n| n.text.as_str()).to_string();
                let file = self.file_of_expression(expr);
                let message = format!("a `where` reads the param `{name}`, declared after it (§8.1.1)");
                self.report(file, Diagnostic::new("E0318", message, node.span, format!("`{name}` is declared later")));
            }
        }
        for child in crate::pom::BodyWalk::new(self.state.design).expression_children(&node.kind) {
            self.where_reads_later_param(decl, child);
        }
    }

    /// The type of the initial value of an array of nodes: an array of its shape with an `f64` for each node.
    fn potentials_of(nodes: &CheckedType) -> CheckedType {
        match nodes {
            CheckedType::Array(element, length) => CheckedType::Array(Box::new(Self::potentials_of(element)), length.clone()),
            _ => CheckedType::F64,
        }
    }

    /// `E0187` and `true` for the signal `decl` whose type, or whose element type in an array, is a value type: a signal is
    /// a carrier of a nature (§5.1.4), and a value is held by `Bit<T>`. A struct of value fields is a value type; a struct
    /// of carriers is a bundle, whose fields are the signals judged here.
    fn refused_plain_signal(&mut self, decl: DeclarationId, written: BodyTypeId, found: &CheckedType) -> bool {
        let element = found.innermost();
        let nature = match element {
            CheckedType::Node(_) | CheckedType::Carrier { .. } => true,
            CheckedType::Param(parameter) => self.state.design.is_nature_generic(*parameter) || self.is_nature_parameter(element),
            _ => false,
        };
        if nature {
            return false;
        }
        let file = self.state.design.declaration_data(decl).file;
        let span = self.state.design.type_node(written).span;
        let name = self.state.design.declaration_data(decl).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let element = element.source_name(self.state.design);
        let message = format!("`{element}` does not implement `Nature`: the signal `{name}` is a carrier of a nature (§5.1.4), and a discrete signal that holds a `{element}` is a `Bit<{element}>`");
        self.coded(file, "E0187", span, message, "no nature");
        true
    }

    /// `signal name: Nature = init;` — a node whose initial value is an `f64`, or a carrier of
    /// `Bit<T>` whose initial value is a `T`; either is `E0210` when the type differs or the
    /// value reads a carrier or a probe (§5.1.5).
    pub(in crate::types) fn signal(&mut self, decl: DeclarationId, signal: &SignalData) {
        let ty = self.carriers().port_type(signal.value_type);
        if let Some(found) = ty.as_ref()
            && self.refused_plain_signal(decl, signal.value_type, found)
        {
            return;
        }
        // the type of a bundle is judged at its signal, once for all its fields (`bundle_item`)
        if let Some(found) = ty.as_ref().filter(|_| self.state.design.leaf_owner(decl).is_none()) {
            self.refuse_type_over_an_index(decl, signal.value_type, found);
        }
        if let Some(carrier) = ty.clone().filter(|t| self.is_carrier_port_type(t)) {
            let held = self.generated_type(decl, carrier);
            self.state.result.carriers.insert(decl, held);
        }
        // a generated node is an array of nodes, one level for each generation `for` around it (§8.2.23)
        if let Some(node @ CheckedType::Node(_)) = ty.as_ref()
            && !self.state.design.generation_loops(decl).is_empty()
        {
            let held = self.generated_type(decl, node.clone());
            self.state.result.carriers.insert(decl, held);
        }
        if let Some(condition) = signal.where_ {
            let generated = !self.state.design.generation_loops(decl).is_empty();
            self.carriers().signal_where(decl, ty.as_ref(), generated, condition);
        }
        if let (Some(ty), Some(init)) = (ty, signal.initial_value)
            && !self.judged_over_its_bundle(decl, Some(&ty), init)
        {
            self.signal_initial_value(decl, &ty, init);
        }
    }

    /// Whether the initial value `init` of `decl` is that of a field of a bundle and reads a parameter of its `struct`
    /// (`in a: Bit<T> = T::default()`, `in a: [Bit<u8>; N] = [1; N]`, §7 rule 10): it is then of the type the field writes whatever the
    /// parameter is given, and is judged over the parameter. A length of it the arguments decide is compared where they have their values
    /// (`carrier_arrays.rs`). What the default of the type `ty` of `decl` reads is reached from here.
    fn judged_over_its_bundle(&mut self, decl: DeclarationId, ty: Option<&CheckedType>, init: BodyExpressionId) -> bool {
        let Some(field) = self.state.design.field_of_leaf(decl) else { return false };
        if !ConstantReads::of(self.state.design, init).reads_a_generic_parameter() {
            return false;
        }
        if let Some(CheckedType::Carrier { value, .. }) = ty.map(CheckedType::innermost) {
            self.reach_written_defaults(value);
        }
        self.field_initial_value(field);
        true
    }

    /// The initial value the field `field` of a bundle writes, against the type the field writes, over the parameters of its `struct`.
    pub(in crate::types) fn field_initial_value(&mut self, field: DeclarationId) {
        let DeclarationKind::Field(written) = &self.state.design.declaration_data(field).kind else { return };
        let (ty, Some(init)) = (written.value_type, written.initial_value) else { return };
        if let Some(carrier) = self.carriers().port_type(ty) {
            self.signal_initial_value(field, &carrier, init);
        }
    }

    /// The initial value `init` of the signal `decl`, or of the field `decl` of a bundle, of the type `ty` (Appendix B.2.1, row 10): a
    /// value of what it carries, an `f64` for a node (§5.1.5).
    pub(in crate::types) fn signal_initial_value(&mut self, decl: DeclarationId, ty: &CheckedType, init: BodyExpressionId) {
        if self.is_resolved(ty) {
            return self.analog().resolved_initial(decl, ty, init);
        }
        let value = match ty {
            CheckedType::Carrier { value, .. } => (**value).clone(),
            // an array of carriers: the array of their values (`[0; 8]`); an array of nodes: an array of `f64`
            array @ CheckedType::Array(..) if matches!(array.innermost(), CheckedType::Carrier { .. }) => array.read_value(),
            array @ CheckedType::Array(..) => Self::potentials_of(array),
            _ => CheckedType::F64,
        };
        let value = self.initial_value_type(decl, value);
        self.state.positions.note(init, 10, "the initial value of a signal");
        if matches!(ty, CheckedType::Array(..)) {
            return self.array_initial_value(init, &value);
        }
        self.within(TypeCheckContext::Const, |this| this.expressions().check_as(init, &value, "E0210"));
    }

    /// The type the written initial value of `decl`, whose values are of the type `value`, has: `value` itself, and for a field of
    /// an array of bundles the field's own type, the array without its element levels. The value is the field declaration's
    /// (§7 rule 10), so every element starts at it.
    fn initial_value_type(&self, decl: DeclarationId, mut value: CheckedType) -> CheckedType {
        for _ in 0..self.state.design.element_levels(decl) {
            let CheckedType::Array(element, _) = value else { break };
            value = *element;
        }
        value
    }

    /// The initial value `init` of an array of carriers or of nodes, of the type `value` (§5.1.5). A length of it that a param gives is
    /// compared where the param has its value, and one that differs is `E0210` there as here.
    fn array_initial_value(&mut self, init: BodyExpressionId, value: &CheckedType) {
        self.within(TypeCheckContext::Const, |this| this.expressions().check_as(init, value, "E0210"));
        self.generics().meet_as_initial_value(init);
    }

    /// Types the `let` item `decl` of a module body once: in the body's order, or earlier where a read of its name needs its
    /// type (§8.2: the items of a body appear in any order, and every name is visible in the whole body).
    pub(in crate::types) fn type_module_let(&mut self, decl: DeclarationId) {
        if !self.state.modules.lets_typed.insert(decl) {
            return;
        }
        let DeclarationKind::Let(data) = self.state.design.declaration_data(decl).kind.clone() else { return };
        // typed as the body types it, whatever position reads it first (a param default, a `where`)
        self.state.positions.note(data.value, 20, "a body `let`");
        self.within(crate::types::check::TypeCheckContext::Module, |this| this.modules().module_let(decl, &data));
    }

    /// The type of the local `binding`, the one entry every read of a local goes through: a module-body `let` read before its
    /// text position is typed here first (§8.2: the items of a body appear in any order), so no site depends on text order.
    pub(in crate::types) fn binding_type(&mut self, binding: DeclarationId) -> Option<CheckedType> {
        self.type_module_let_read(binding);
        self.state.result.locals.get(&binding).cloned()
    }

    /// Types the module-body `let` that binds `binding` when a read of it comes before it in the body (§8.2: items appear in any
    /// order); nothing for a binding typed already, one being typed (a self read, §8.2.16) or any other name.
    pub(super) fn type_module_let_read(&mut self, binding: DeclarationId) {
        if !self.state.result.locals.contains_key(&binding)
            && !self.state.modules.lets_open.contains_key(&binding)
            && let Some(item) = self.untyped_module_let(binding)
        {
            self.type_headers_around(item);
            self.type_module_let(item);
        }
    }

    /// The `let` item of a module body that binds `binding` and is not typed yet, one inside a generation included: the type of a signal of
    /// the loop reads it before the `let`s are typed.
    pub(super) fn untyped_module_let(&self, binding: DeclarationId) -> Option<DeclarationId> {
        let item = self.state.design.declaration_data(binding).parent?;
        let DeclarationKind::Let(_) = self.state.design.declaration_data(item).kind else { return None };
        let mut owner = self.state.design.declaration_data(item).parent?;
        while let DeclarationKind::Generation(_) = self.state.design.declaration_data(owner).kind {
            owner = self.state.design.declaration_data(owner).parent?;
        }
        (matches!(self.state.design.declaration_data(owner).kind, DeclarationKind::Module(_)) && !self.state.modules.lets_typed.contains(&item)).then_some(item)
    }

    /// `let x = value;` in a module body: the binding takes the type of the value (a placement
    /// gives it the placed module). Any other pattern takes the value apart as every `let` does, and is
    /// irrefutable (§1.6.11).
    pub(super) fn module_let(&mut self, decl: DeclarationId, data: &LetData) {
        let pat = self.state.design.pattern_node(data.pattern).clone();
        let file = self.state.design.declaration_data(pat.owner).file;
        let BodyPatternKind::Identifier { sub: None, binding, resolution: PomResolution::Unresolved, .. } = &pat.kind else {
            self.patterns().let_pattern(file, data.pattern, None, Some(data.value), None);
            self.hold_generated_names(decl, data.pattern);
            return;
        };
        // `let g = idf;` of a generic function waits for its first call, as in a body (§1.4.4)
        if self.expressions().generic_function_named(data.value).is_some() {
            self.state.values.wait_for_first_call(*binding, data.value);
            return;
        }
        self.state.modules.lets_open.insert(*binding, data.value);
        let reported = self.state.diagnostics.count();
        self.note_bundle_position(data.value);
        let ty = self.carriers().infer_event_position(data.value);
        self.state.modules.lets_open.remove(binding);
        // a template whose value was refused (a choice of two modules, `E0180`) holds no template to place: its reads and
        // calls add nothing to that diagnostic
        let ty = match ty {
            Some(CheckedType::Module(_)) if self.state.diagnostics.count() > reported && !self.binds_an_instance(*binding) => None,
            other => other,
        };
        if let Some(closure) = self.expressions().closure_expression(data.value) {
            self.state.values.bind_closure(*binding, closure);
        }
        match ty {
            // a `str` is bound as any value: its reads stand for its text (§20 rule 1, T607)
            Some(ty) => {
                self.hold_accepted_feedback(file, pat.span, *binding, &ty);
                // inside a generation `for` the binding is the array of its element (§8.2.23)
                self.note_bundle_binding(*binding, &ty);
                // a bundle is named inside the iteration that binds it, never held as an array of them
                let held = if self.is_bundle_type(&ty) { ty } else { self.generated_type(decl, ty) };
                self.wait_for_template_use(*binding, data.value);
                self.state.result.locals.insert(*binding, held);
            }
            None => {
                self.state.values.poison(*binding);
            }
        }
    }

    /// Each name the pattern `pattern` of the `let` `decl` took out of the value of one iteration is, in the tables, the array of
    /// them over the generation `for`s around the `let` (§8.2.23), as a plain name is.
    fn hold_generated_names(&mut self, decl: DeclarationId, pattern: PatternId) {
        for binding in self.state.design.pattern_bindings(pattern) {
            let Some(element) = self.state.result.locals.get(&binding).cloned() else { continue };
            if !self.is_bundle_type(&element) {
                let held = self.generated_type(decl, element);
                self.state.result.locals.insert(binding, held);
            }
        }
    }

    /// `Module { param: value }(nodes)` or `Module(nodes) { param: value }`: the module is
    /// reached; each node argument has the nature of its port, their count is the port count
    /// (`E0312`), each param value the type of its param.
    pub(in crate::types) fn placement(&mut self, expr: BodyExpressionId, module: DeclarationId) -> Option<CheckedType> {
        let node = self.state.design.expression_node(expr).clone();
        let file = self.file_of_expression(expr);
        let BodyExpressionKind::Call { callee, arguments: args, params, .. } = &node.kind else { return None };
        let core = self.state.design.language_items().item(module).filter(|item| item.is_core_module());
        if core.is_some() && self.analog().core_module_is_misplaced(expr, module, args) {
            return None;
        }
        // §8.3.4: a function, a closure and a reaction body place no instance, nor does a const context: a placement in a
        // const position is the position's own row of T1 (Appendix B.2.1, "Places"), which the judge reports
        if core.is_none() && matches!(self.state.values.context(), TypeCheckContext::Function | TypeCheckContext::Reaction | TypeCheckContext::Const) {
            // a placement in a reaction body or a function body is a position of row 22 or 24 of T1, which the judge reports
            // (`E0350`); the module is recorded for it, since the callee may be a template value
            self.state.result.callees.insert(expr, Callee::Module(module));
            let context = self.state.values.context();
            MisplacedPlacement::note(&mut self.state.positions, context, expr);
            for arg in args {
                self.expressions().infer(arg.value);
            }
            return None;
        }
        let callee_node = self.state.design.expression_node(*callee).clone();
        let mut through_value = false;
        let fields: Vec<BodyFieldInitializer> = match &callee_node.kind {
            // through an alias, its chain's bindings come first and the block's replace them (§8.6.6)
            // `T { a } (c) { b }` is `T { a, b } (c)` (P5.5); a head that applies a value again reads it
            BodyExpressionKind::Struct { fields, class: StructClass::Template(m), .. } if *m == module => {
                if let Some(base) = self.state.design.template_base(*callee) {
                    self.expressions().template_base_type(*callee, base);
                    self.state.positions.note_template_head(*callee);
                    through_value = true;
                }
                let written = self.state.design.rebound_fields(fields, params.as_deref().unwrap_or(&[]));
                self.state.design.fields_through_alias(self.state.design.alias_named_by(*callee), &written)
            }
            BodyExpressionKind::Path(_) if matches!(self.state.design.declaration_data(module).kind, DeclarationKind::Module(_)) && self.callee_is(*callee, module) => self.state.design.fields_through_alias(self.state.design.alias_named_by(*callee), params.as_deref().unwrap_or(&[])),
            // `cell(c)`, `C1(c)` or `nch(l, w)(c)`: a call through a template value, a param, a `const` or a function's
            // result of module type (§8.4.4); the module's ports are connected, and a param block binds the template
            // further: `cell(c) { p }` is `cell { p } (c)` (P5.5)
            _ if self.callee_is_template_of(*callee, module) => {
                through_value = true;
                params.clone().unwrap_or_default()
            }
            // the head's value is no template of the module: a value of another type is a mismatch (§1.5); a head that has no
            // type was refused where it is typed, and the placement adds nothing to that
            _ => {
                if let Some(found) = self.state.result.expressions[callee.index()].clone() {
                    let message = format!("the head's type `{}` is no template of the module this call places (§8.4.4)", found.name(self.state.design));
                    self.coded(file, "E0180", node.span, message, "a placement through a value that is not a template");
                }
                for arg in args {
                    self.expressions().infer(arg.value);
                }
                return None;
            }
        };
        // the arguments of a generic module placed through a template value are the ones its type names, `G<2>` (§8.4.3)
        // a core module's type parameters are the function types its declaration bounds them by, so it has no argument to infer
        let generic = core.is_none() && self.state.design.declaration_data(module).generics_span.is_some();
        if !generic && core.is_none() {
            self.require_head_arguments(*callee, module);
        }
        let through_template = (generic && through_value).then(|| self.generics().template_substitution(*callee, module));
        // pushed before the arguments are typed: a `let` that feeds back through its own placement is judged by §8.3.5
        self.state.modules.begin_placement(OpenPlacement::of(module, core));
        // recorded before the arguments are typed, which infer the generic arguments: a feedback through the placement reads it
        self.state.result.callees.insert(expr, core.map_or(Callee::Module(module), Callee::Core));
        if core.is_none() {
            self.state.result.expressions[callee.index()] = Some(CheckedType::module(module));
        }
        let substitution = if through_template.is_some() {
            through_template
        } else if generic {
            let Some(given) = self.generics().generic_placement(expr, *callee, module, args, &fields) else {
                self.state.modules.placing.pop();
                self.keep_handed_after_failure(module, args);
                return None;
            };
            Some(given)
        } else {
            None
        };
        // a core module has no body to check: it is the simulator's (§8.5.17)
        if core.is_none() {
            self.reach(module);
        }
        let outer = self.state.generics.replace_placement_substitution(substitution.clone());
        let connected = self.connections(expr, module, args, file);
        self.state.generics.replace_placement_substitution(outer);
        self.state.modules.placing.pop();
        if let Some(item) = core {
            self.analog().note_core_inputs(module, item, args, &connected?);
        }
        self.param_block(&fields, substitution.as_ref());
        if let Some(substitution) = &substitution {
            self.note_instance(module, substitution.clone());
        }
        let placed = self.placement_type(module)?;
        Some(substitution.map_or(placed.clone(), |substitution| substitution.apply(&placed)))
    }

    /// The placement of `module` failed its generic arguments and typed no connection: the carriers it was to take at an `out`
    /// port stay handed over, so the failure is reported once, at the placement, and not again as a carrier nothing drives
    /// (§5.2.6; the placement's own diagnostic is the cause).
    fn keep_handed_after_failure(&mut self, module: DeclarationId, args: &[BodyArgument]) {
        let outs: Vec<Option<crate::msl::ast::Direction>> = self.state.design.declaration_data(module).children.iter().filter_map(|c| match &self.state.design.declaration_data(*c).kind {
            DeclarationKind::Port(p) => Some(p.direction),
            _ => None,
        }).collect();
        // the slots the one binder gives the connections (§3.2), read without its diagnostics: the placement has its own
        let slots = CallParameters::ports(&mut self.expressions(), module, &vec![None; outs.len()], true).slots(args);
        for (index, dir) in outs.into_iter().enumerate() {
            let Some(value) = slots.get(index).copied().flatten() else { continue };
            if dir != Some(crate::msl::ast::Direction::Out) {
                continue;
            }
            if let Some((decl, CheckedType::Carrier { .. })) = self.carriers().declared_port(value) {
                let (file, span) = (self.file_of_expression(value), self.state.design.expression_node(value).span);
                // a placement is typed once per path that reaches it: it hands the carrier over once
                if !self.state.carriers.is_handed_over_at(decl, span) {
                    self.state.carriers.hand_over(decl, crate::types::carrier::element_target::Element::Whole, span, file);
                }
            }
        }
    }

    /// Whether `callee` is a const expression whose value is a template of `module` (§8.4.4, §8.4.6): a param, a `const`, a
    /// function's result, a template written in place. A callee that reads a port, a signal or a probe is `E0362`.
    fn callee_is_template_of(&mut self, callee: BodyExpressionId, module: DeclarationId) -> bool {
        if !matches!(self.expressions().infer(callee), Some(CheckedType::Module(found)) if found.declaration == module) {
            return false;
        }
        self.state.positions.note_template_head(callee);
        // through the `let`s that hold it (`let t = if sel { .. } else { .. };`): a choice of templates the run makes is no
        // const expression either
        if let Some(read) = self.run_read(callee, &mut Vec::new()) {
            let (file, span) = (self.file_of_expression(callee), self.state.design.expression_node(callee).span);
            self.coded(file, "E0362", span, format!("a template is a const expression and this placement's head reads {read} (§8.4.6)"), "not a const expression");
        }
        true
    }

    /// Whether the placement head is a path resolving to the module declaration, or to an alias whose module it is (§8.6.6).
    fn callee_is(&self, callee: BodyExpressionId, module: DeclarationId) -> bool {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(callee).kind else { return false };
        match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
            Some(PomResolution::Declaration(named)) if named == module => true,
            // a head that names an alias places the alias's module (§8.6.6)
            Some(PomResolution::Declaration(named)) => self.state.design.alias_module(named) == Some(module),
            _ => false,
        }
    }

    /// The arguments of a placement against the ports of the module: a node by nature, a
    /// carrier or a discrete expression at an `in` port, a carrier the parent may hand over at
    /// an `out` port, an expression of its type for a value input (§3.2). They bind to the ports by the one binder
    /// (§3.2): their count is the port count (`E0312`), or for a module with value inputs or a result, from the required
    /// ones to all of them, a trailing `Option` input being left out as `None` (`E0141`). The argument each port took, in order;
    /// `None` when they do not bind.
    fn connections(&mut self, expr: BodyExpressionId, module: DeclarationId, args: &[BodyArgument], file: FileId) -> Option<Vec<Option<BodyExpressionId>>> {
        let is_core = self.state.design.language_items().item(module).is_some_and(|item| item.is_core_module());
        let ports: Vec<(DeclarationId, BodyTypeId, Option<crate::msl::ast::Direction>)> = self.state.design.declaration_data(module).children.iter().filter_map(|c| match &self.state.design.declaration_data(*c).kind {
            DeclarationKind::Port(p) => Some((*c, p.value_type, p.direction)),
            _ => None,
        }).collect();
        // a bundle port has no type of its own: its fields are the leaves it stands for (`bundle.rs`)
        let kinds: Vec<Option<CheckedType>> = ports.iter().map(|(decl, ty, _)| if self.state.design.is_bundle_owner(*decl) { None } else if is_core { self.analog().core_port_type(module, *ty) } else { self.generics().port_type_under_placement(*ty) }).collect();
        let call_rule = matches!(&self.state.design.declaration_data(module).kind, DeclarationKind::Module(m) if m.return_type.is_some()) || ports.iter().any(|(d, _, _)| self.is_value_input(*d));
        // the connections bind as the arguments of every call do (§3.2): a trailing `Option` operand may be left out, and a
        // wrong count is `E0141`, or `E0312` for a module with no result and no operand
        let parameters = CallParameters::ports(&mut self.expressions(), module, &kinds, !call_rule);
        let binding = self.expressions().bind_arguments(expr, &parameters, args);
        if !binding.fits {
            for (value, _) in &binding.bound {
                self.expressions().infer(*value);
            }
            return None;
        }
        let slots = self.expressions().record_binding(expr, binding, None)?;
        for (index, kind) in kinds.iter().cloned().enumerate() {
            let (port_decl, written, dir) = ports[index];
            let Some(value) = slots.get(index).copied().flatten() else {
                // a value input left out: a position that holds only where it is `None` holds here
                if !is_core {
                    self.state.positions.note_given_input(expr, port_decl, None);
                }
                continue;
            };
            if self.state.design.is_bundle_owner(port_decl) {
                self.while_given(value, |this| this.connect_bundle(value, port_decl));
                continue;
            }
            if kind.as_ref().is_some_and(|k| self.is_carrier_port_type(k)) {
                self.discarded_port_value(value, port_decl);
            }
            // a length the port declares is read through this placement; the ports of a core module have the types its declaration gives
            let kind = if is_core { kind } else { kind.and_then(|_| self.generics().port_type_given(written, Some(value))) };
            self.note_given_terms(value, kind.as_ref());
            match kind {
                Some(carrier @ CheckedType::Carrier { .. }) => self.while_given(value, |this| this.connect_carrier(value, dir, &carrier)),
                Some(array @ CheckedType::Array(..)) if array.is_carrier_element() => self.while_given(value, |this| this.connect_array(value, dir, &array)),
                Some(expected @ CheckedType::Node(_)) => {
                    let Some(found) = self.expressions().infer(value) else { continue };
                    let name = self.state.design.declaration_data(port_decl).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
                    self.connect(value, &format!("the node port `{name}`"), &expected, &found);
                }
                // a nature parameter of the enclosing generic module, passed on to a placement: a node of that nature, or `gnd`
                Some(expected) if self.is_nature_parameter(&expected) => {
                    let Some(found) = self.expressions().infer(value) else { continue };
                    if found != expected && found != CheckedType::AnyNode {
                        let span = self.state.design.expression_node(value).span;
                        self.mismatch(file, span, &expected, &found);
                    }
                }
                // an input of a core module: the rows its declaration gives it are noted once every input is typed
                Some(operand) if is_core => self.expressions().check_argument(value, &operand),
                // A value input: any expression of its type, a probe included (§8.1.13).
                Some(operand) => self.while_given(value, |this| this.connect_value_input(expr, port_decl, value, &operand)),
                None => {
                    self.expressions().infer(value);
                }
            }
        }
        Some(slots)
    }

    /// `W0301` at the connection `value` of an `in` port written with `= value`: the connection gives the value and the
    /// written one is discarded (§8.1.7).
    fn discarded_port_value(&mut self, value: BodyExpressionId, port: DeclarationId) {
        let data = self.state.design.declaration_data(port);
        let DeclarationKind::Port(written) = &data.kind else { return };
        if written.direction != Some(crate::msl::ast::Direction::In) || written.default.is_none() {
            return;
        }
        let name = data.name.as_ref().map_or("", |n| n.text.as_str());
        let message = format!("the `= value` of the `in` port `{name}` is discarded: this connection gives its value (§8.1.7)");
        let file = self.file_of_expression(value);
        let span = self.state.design.expression_node(value).span;
        self.checker.warn(file, "W0301", span, message, "gives the port's value");
    }

    /// Notes the lengths `wanted`, the type of the param or the port `value` is given to, reads through the placement.
    fn note_given_terms(&mut self, value: BodyExpressionId, wanted: Option<&CheckedType>) {
        let terms = wanted.map_or_else(Vec::new, CheckedType::placed_terms);
        if !terms.is_empty() {
            self.state.result.given_terms.insert(value, terms);
        }
    }

    /// `check` with `given` as the value being given to a param or a port, whose lengths are compared where the module is placed.
    fn while_given(&mut self, given: BodyExpressionId, check: impl FnOnce(&mut Self)) {
        let outer = self.state.generics.replace_given(Some(given));
        check(self);
        self.state.generics.replace_given(outer);
    }

    /// The argument `value` of the placement `call` to the value input `port` of type `operand`: any expression of its type, a
    /// probe included (§8.1.13).
    fn connect_value_input(&mut self, call: BodyExpressionId, port: DeclarationId, value: BodyExpressionId, operand: &CheckedType) {
        self.expressions().check_argument(value, operand);
        // a limited position of the callee that reads the input makes the argument a position of its row
        // (a definition, row 12; an `at`, row 14; a tolerance, row 17; …): judged once every declaration is typed
        self.state.positions.note_given_input(call, port, Some(value));
        // in an `analog` block the argument is read by a statement of row 23, which admits `linearized` (§14.3.1)
        if self.state.values.context() != TypeCheckContext::Analog {
            self.state.positions.note(value, 20, "the argument of a value input");
        }
    }

    /// One node argument to the port `port` that `where_` names ("the node port `p`"): the nature of its port, or `gnd`
    /// (§8.1.10). A value (an expression that is not a node) at a continuous carrier port is `E0315` naming the port: only an
    /// `in` port takes an expression, and a node port is never one (§8.1.11).
    pub(in crate::types) fn connect(&mut self, arg: BodyExpressionId, where_: &str, port: &CheckedType, found: &CheckedType) {
        let file = self.file_of_expression(arg);
        let span = self.state.design.expression_node(arg).span;
        // A discrete carrier read as a value is typed by what it holds; the declaration tells.
        if let Some((_, CheckedType::Carrier { .. })) = self.carriers().declared_port(arg) {
            let message = format!("a discrete carrier is connected to a port of {} (§6.1)", port.name(self.state.design));
            self.coded(file, "E0250", span, message, "discrete carrier at a continuous port");
            return;
        }
        match (port, found) {
            (CheckedType::Node(p), CheckedType::Node(f)) if crate::types::carrier::nature_identity::NatureIdentity::compatible(self.state.design, *p, *f) => {}
            (_, CheckedType::AnyNode) => {}
            (CheckedType::Node(_), CheckedType::Node(_)) => {
                let message = format!("expected {}, found {}", port.name(self.state.design), found.name(self.state.design));
                self.coded(file, "E0251", span, format!("a node of another nature is connected: {message}"), &message);
            }
            (CheckedType::Node(_), _) => {
                let message = format!("an expression of type {} is connected to {where_}: only an `in` port of a discrete nature takes an expression (§8.1.11)", found.name(self.state.design));
                self.coded(file, "E0315", span, message, "expression at a node port");
            }
            _ => self.mismatch(file, span, port, found),
        }
    }

    /// The connection `arg` of a carrier, a node or an array of them to a discrete port of type `port` and direction `dir`,
    /// judged as [`ModuleTyping::connections`] judges it, for a placement whose generic arguments it left open.
    pub(in crate::types) fn connect_reference(&mut self, arg: BodyExpressionId, dir: Option<Direction>, port: &CheckedType) {
        match port {
            CheckedType::Carrier { .. } => self.connect_carrier(arg, dir, port),
            CheckedType::Array(..) if port.is_carrier_element() => self.connect_array(arg, dir, port),
            _ => {}
        }
    }

    /// One argument at a carrier port holding `value`. At an `in` port a carrier of the same
    /// type or a discrete expression (an anonymous definition, §8.2.9); at an `out` port a
    /// carrier the parent may hand to one driver, and nothing else (§8.1.11).
    fn connect_carrier(&mut self, arg: BodyExpressionId, dir: Option<crate::msl::ast::Direction>, port: &CheckedType) {
        let file = self.file_of_expression(arg);
        let span = self.state.design.expression_node(arg).span;
        let carrier = self.carriers().declared_port(arg);
        let found = self.expressions().infer(arg);
        if carrier.is_some() {
            self.carriers().note_chosen_elements(arg, "the index in a connection");
        }
        match (&carrier, dir) {
            (Some((_, CheckedType::Node(_))), _) => {
                self.coded(file, "E0250", span, "a node is connected to a port of a discrete nature (§6.1)".to_string(), "node at a discrete port");
            }
            (None, _) if found == Some(CheckedType::AnyNode) => {
                self.coded(file, "E0250", span, "`gnd` is connected to a port of a discrete nature (§6.1)".to_string(), "`gnd` at a discrete port");
            }
            (Some((decl, held @ CheckedType::Carrier { .. })), dir) => {
                if !self.generics().carriers_meet(arg, held, port) {
                    let message = format!("a carrier of `{}` is connected to a port of `{}`", held.name(self.state.design), port.name(self.state.design));
                    self.coded(file, "E0251", span, message, "carrier of another type");
                } else if dir == Some(crate::msl::ast::Direction::Out) {
                    self.hand_over(*decl, arg, span, file);
                }
            }
            // an array of carriers where one carrier goes: the shape differs (§8.1.10)
            (Some((_, held @ CheckedType::Array(..))), _) if held.is_carrier_element() => self.shape_mismatch(file, span, &held, port),
            (Some(_), _) => {}
            (None, Some(crate::msl::ast::Direction::Out)) => {
                let message = "an expression is connected to an `out` port: it takes only a carrier the parent may hand to one driver (§8.1.11)".to_string();
                self.coded(file, "E0314", span, message, "expression at an `out` port");
            }
            // the port joins what drives it with the others' drives, and an expression is no drive
            (None, _) if self.is_resolved(port) => self.expression_at_a_combined_port(file, span),
            (None, _) => {
                let CheckedType::Carrier { value, .. } = port else { return };
                self.state.positions.note(arg, 13, "an argument of an `in` port");
                self.expressions().check_as(arg, value, "E0337");
            }
        }
    }

    /// The parent hands the carrier `decl` to an `out` port of an instance: a signal of the
    /// parent or an `out` port of the parent (an `in` port is not the parent's to hand over,
    /// `E0314`). The drive is the instance's from here on, so a signal with a `where`, whose commits are
    /// the parent's to check, is not handed over (`E0318`, §5.1.11).
    pub(super) fn hand_over(&mut self, decl: DeclarationId, arg: BodyExpressionId, span: Span, file: FileId) {
        if matches!(&self.state.design.declaration_data(decl).kind, DeclarationKind::Signal(s) if s.where_.is_some()) {
            let message = "a signal with a `where` is connected to an `out` port: its `where` is checked at the commits of the module that declares it, so that module drives it (§5.1.11)".to_string();
            self.coded(file, "E0318", span, message, "a signal with a `where` at an `out` port");
            self.state.carriers.refuse_hand_over(decl);
            return;
        }
        if matches!(&self.state.design.declaration_data(decl).kind, DeclarationKind::Port(p) if p.direction == Some(crate::msl::ast::Direction::In)) {
            let message = "an `in` port of the parent is connected to an `out` port: the parent may not hand over what it does not drive (§8.1.11)".to_string();
            self.coded(file, "E0314", span, message, "an `in` port at an `out` port");
            return;
        }
        if self.is_field_of_a_bundle_reference(arg) {
            self.written_through_a_bundle(arg);
            return;
        }
        let named = self.carriers().element_named_by(arg);
        let element = self.carriers().judged_element(arg, decl, named);
        self.state.carriers.hand_over(decl, element, span, file);
    }

    /// The connection `arg` to an input of an `Fn(P)` bound (§8.4.5). `P` writes the type of a carrier and no direction: the module
    /// each instance places has it, and at an `out` port the carrier's drive is that instance's (§5.2.6). So the carrier is handed
    /// over as one only elaboration knows the elements of, and what follows from it (`E0187`, `E0223`, `E0220`) is judged per
    /// instance; what may not be handed over (an `in` port, a signal with a `where`, a field read through a bundle handle) is judged
    /// there too, where a port is `out`.
    pub(in crate::types) fn hand_over_by_instance(&mut self, arg: BodyExpressionId) {
        let Some((decl, held)) = self.carriers().declared_port(arg) else { return };
        let kept = match &self.state.design.declaration_data(decl).kind {
            DeclarationKind::Port(port) => port.direction == Some(Direction::In),
            DeclarationKind::Signal(signal) => signal.where_.is_some(),
            _ => true,
        };
        if self.is_field_of_a_bundle_reference(arg) {
            self.state.result.bundle_handle_connections.insert(arg);
            return;
        }
        if kept || !matches!(held.innermost(), CheckedType::Carrier { .. }) {
            return;
        }
        let (file, span) = (self.file_of_expression(arg), self.state.design.expression_node(arg).span);
        self.state.carriers.hand_over(decl, crate::types::carrier::element_target::Element::Unfolded, span, file);
    }

    /// [`ModuleTyping::hand_over`] of the elements `element` of a carrier no expression names: a field of a bundle given whole
    /// (`s.valid`), or of an element of an array of bundles (`lanes[k]` hands the element `k` of the leaf `lanes.a`). `place` is
    /// the expression that names the bundle: one written inside generation reaches the carrier in the iterations elaboration
    /// takes only.
    pub(super) fn hand_over_element(&mut self, decl: DeclarationId, element: crate::types::carrier::element_target::Element, place: BodyExpressionId, span: Span, file: FileId) {
        if matches!(&self.state.design.declaration_data(decl).kind, DeclarationKind::Port(p) if p.direction == Some(crate::msl::ast::Direction::In)) {
            let message = "an `in` port of the parent is connected to an `out` port: the parent may not hand over what it does not drive (§8.1.11)".to_string();
            self.coded(file, "E0314", span, message, "an `in` port at an `out` port");
            return;
        }
        let element = self.carriers().judged_element(place, decl, element);
        self.state.carriers.hand_over(decl, element, span, file);
    }

    /// One argument at an array port (§8.1.10): an array of carriers (or of nodes) of the port's shape, or a part of
    /// a nested one that has it. Another length or shape is `E0313` naming both; another element type `E0251`.
    pub(super) fn connect_array(&mut self, arg: BodyExpressionId, dir: Option<crate::msl::ast::Direction>, port: &CheckedType) {
        let file = self.file_of_expression(arg);
        let span = self.state.design.expression_node(arg).span;
        // an empty array written in place, `[]`, takes its element type from the port, whose length is known (§1.4.4)
        if matches!(&self.state.design.expression_node(arg).kind, BodyExpressionKind::Array(items) if items.is_empty()) {
            self.expressions().check(arg, port);
            return;
        }
        if matches!(port.innermost(), CheckedType::Node(_)) && self.state.design.goes_through_a_range(arg) {
            let message = "a range of elements is connected to a port of nodes: a range index is an array of values (§1.5.9), and a node port takes nodes, by name or in `[a, b]` (§8.1.11)".to_string();
            self.coded(file, "E0315", span, message, "names no nodes");
            return;
        }
        let carrier = self.carriers().declared_port(arg);
        let found = self.expressions().infer(arg);
        if carrier.is_some() {
            self.carriers().note_chosen_elements(arg, "the index in a connection");
        }
        match carrier {
            Some((decl, held)) if held.is_carrier_element() => {
                if !self.same_shape(&held, port) {
                    self.shape_mismatch(file, span, &held, port);
                } else if !self.generics().carriers_meet(arg, held.innermost(), port.innermost()) {
                    let message = format!("an array of `{}` is connected to a port of `{}`", held.name(self.state.design), port.name(self.state.design));
                    self.coded(file, "E0251", span, message, "array of another type");
                } else if dir == Some(crate::msl::ast::Direction::Out) {
                    self.hand_over(decl, arg, span, file);
                }
            }
            Some((_, held)) => self.shape_mismatch(file, span, &held, port),
            None if dir == Some(crate::msl::ast::Direction::Out) => {
                let message = "an expression is connected to an `out` port: it takes only a carrier the parent may hand to one driver (§8.1.11)".to_string();
                self.coded(file, "E0314", span, message, "expression at an `out` port");
            }
            None => {
                if let Some(found) = found.filter(|f| f.is_carrier_element()) {
                    // an array of nodes written in place, `[a, b]`, connects element by element (§8.1.10)
                    if !self.same_shape(&found, port) {
                        self.shape_mismatch(file, span, &found, port);
                    } else if !self.generics().carriers_meet(arg, found.innermost(), port.innermost()) {
                        let message = format!("an array of `{}` is connected to a port of `{}`", found.name(self.state.design), port.name(self.state.design));
                        self.coded(file, "E0251", span, message, "array of another type");
                    }
                } else if self.is_resolved(port) {
                    self.expression_at_a_combined_port(file, span);
                } else {
                    self.state.positions.note(arg, 13, "an argument of an `in` port");
                    self.expressions().check_as(arg, &port.read_value(), "E0337");
                }
            }
        }
    }

    /// `E0315`: an expression at a port of a resolved nature, which takes no direction: it joins a carrier whose drives combine
    /// (§8.1.5), and an expression is none.
    fn expression_at_a_combined_port(&mut self, file: FileId, span: Span) {
        let message = "an expression is connected to a port of a resolved nature: only an `in` port takes an expression (§8.1.12)".to_string();
        self.coded(file, "E0315", span, message, "expression at a port that is no `in` port");
    }

    /// Whether `found` and `port` are arrays of the same lengths at every level (a generic length agrees until the
    /// item is instantiated).
    fn same_shape(&self, found: &CheckedType, port: &CheckedType) -> bool {
        match (found, port) {
            (CheckedType::Array(found, found_length), CheckedType::Array(wanted, wanted_length)) => found_length.fits(wanted_length) && self.same_shape(found, wanted),
            (CheckedType::Array(..), _) | (_, CheckedType::Array(..)) => false,
            _ => true,
        }
    }

    /// Whether `found`, the type of the carrier or the array the connection `at` names, is the type `port`: of the same levels, and its
    /// innermost elements of the port's nature ([`GenericsSolver::carriers_meet`](crate::types::generics::GenericsSolver::carriers_meet)).
    pub(super) fn reference_meets(&mut self, at: BodyExpressionId, found: &CheckedType, port: &CheckedType) -> bool {
        self.same_shape(found, port) && self.generics().carriers_meet(at, found.innermost(), port.innermost())
    }

    /// Whether the innermost elements of two arrays of one shape may be the same carrier or are compatible nodes.
    pub(super) fn same_elements(&self, found: &CheckedType, port: &CheckedType) -> bool {
        match (found.innermost(), port.innermost()) {
            (CheckedType::Node(f), CheckedType::Node(p)) => crate::types::carrier::nature_identity::NatureIdentity::compatible(self.state.design, *p, *f),
            (found, port) => found.fits_by(port, &|term| term.is_known_in_a_body(self.state.design)),
        }
    }

    /// `E0313`: a connection of another array shape, naming both.
    fn shape_mismatch(&mut self, file: FileId, span: Span, found: &CheckedType, port: &CheckedType) {
        let message = format!("`{}` is connected to a port of `{}`: the lengths or the shape differ (§8.1.10)", found.name(self.state.design), port.name(self.state.design));
        self.coded(file, "E0313", span, message, "another array shape");
    }

    /// A carrier handed to an `out` port has one drive, the instance's: a second hand-over, or
    /// a definition or a commit of this module, is `E0220`. An initial value is the value of the elements no `out` port
    /// holds (§5.2.6, §8.2.21), so it is `E0223` only once every element is handed (`handed_initial_values`).
    pub(in crate::types) fn handed_drives(&mut self) {
        let handed = self.state.carriers.take_handed();
        let mut given = crate::types::carrier::book::GivenElements::default();
        let mut clean: Vec<(DeclarationId, crate::types::carrier::element_target::Element, Span, FileId)> = Vec::new();
        for (decl, element, span, file) in handed {
            // the element as the source names it: `mem[2]`, `lanes[1].a` for a field of an array of bundles
            let name = self.state.design.element_naming(decl).name(&element.subscript());
            // a resolved carrier has as many drives as modules hand it down or define it (§5.2.1): nothing here is a second one
            if matches!(self.state.result.carriers.get(&decl).map(CheckedType::innermost), Some(CheckedType::Carrier { nature, value }) if NatureRules::of_carrier(&self.state.traits, *nature, value).resolved) {
                continue;
            }
            let twice = given.give(decl, element);
            // an element only the elaborator folds is judged there against the whole-carrier drives too (`elab/drive_overlaps.rs`)
            let whole_drive = element != crate::types::carrier::element_target::Element::Unfolded && self.state.carriers.drives_whole(decl);
            let driven_here = whole_drive || self.state.carriers.drives_element(decl, element);
            let nature = match self.state.result.carriers.get(&decl).map(CheckedType::innermost) {
                Some(CheckedType::Carrier { nature, .. }) => self.state.design.declaration_data(*nature).name.as_ref().map_or_else(String::new, |n| n.text.clone()),
                _ => String::new(),
            };
            if twice {
                self.coded(file, "E0220", span, format!("`{name}` is handed to a second `out` port: a carrier of `{nature}` has one drive, since `{nature}` has no `impl Resolve` to combine two (§5.2.1)"), "a second drive");
            } else if driven_here {
                self.coded(file, "E0220", span, format!("`{name}` is handed to an `out` port and driven by this module too: a carrier of `{nature}` has one drive, since `{nature}` has no `impl Resolve` to combine two (§5.2.6)"), "a second drive");
            } else {
                clean.push((decl, element, span, file));
            }
        }
        self.handed_initial_values(&clean);
    }

    /// `E0223` for a carrier with an initial value that `out` ports hold every element of: the initial value would apply
    /// to no element, the instance holds the drive (§5.2.6). With an element no `out` port holds, the initial value is
    /// that element's. A length not known yet leaves the judgement to the elaborator of each instance.
    fn handed_initial_values(&mut self, handed: &[(DeclarationId, crate::types::carrier::element_target::Element, Span, FileId)]) {
        let mut judged = BTreeSet::new();
        let mut handed_of: BTreeMap<DeclarationId, Vec<crate::types::carrier::element_target::Element>> = BTreeMap::new();
        for (decl, element, _, _) in handed {
            handed_of.entry(*decl).or_default().push(*element);
        }
        for (decl, _, span, file) in handed {
            // a leaf of a bundle starts at the default of its field, which the instance that holds the drive repeats: no second initial value
            if !judged.insert(*decl) || !self.carriers().has_initial(*decl) || self.state.design.leaf_owner(*decl).is_some() {
                continue;
            }
            let Some(held) = self.state.result.carriers.get(decl).cloned() else { continue };
            let mut coverage = self.carriers().coverage_of(*decl, &held);
            for element in handed_of.get(decl).into_iter().flatten() {
                coverage.cover(*element);
            }
            if coverage.is_deferred() {
                self.state.result.deferred_coverage.handed_initial.insert(*decl);
            } else if coverage.is_complete() {
                let name = self.state.design.declaration_data(*decl).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
                self.coded(*file, "E0223", *span, format!("`{name}` has an initial value and every element is handed to an `out` port: the instance holds the drive, so the declaring module may give none (§5.2.6)"), "initial value without the drive");
            }
        }
    }

    /// Every carrier of this module that has a value from `(0, 0)` on (§3.3.4): a `signal` or an `out` port of a
    /// one-driver nature with no initial value needs a value type that implements `Default`, else `E0187` at the
    /// declaration naming the carrier and `Default` (once per declaration). The one driver may specify the value
    /// instead: an undelayed definition of the carrier, or an `out` port of a child instance it is handed to (§3.3.4); a delayed definition does not. An array of carriers is judged per element: the message
    /// names the elements no driver names (`coverage.rs`). An `in` port is driven by its caller.
    pub(in crate::types) fn missing_initial_values(&mut self, children: &[DeclarationId]) {
        for decl in children.iter().copied() {
            let item = self.state.design.declaration_data(decl).clone();
            let is_carrier = match &item.kind {
                DeclarationKind::Signal(_) => true,
                DeclarationKind::Port(port) => port.direction == Some(crate::msl::ast::Direction::Out),
                _ => false,
            };
            let Some(held) = self.state.result.carriers.get(&decl).cloned() else { continue };
            // an array of carriers has the rule of its elements: every element starts at the `Default` of the carried type
            let Some(CheckedType::Carrier { nature, value }) = (match held.innermost() {
                carrier @ CheckedType::Carrier { .. } => Some(carrier.clone()),
                _ => None,
            }) else {
                continue;
            };
            if NatureRules::of_carrier(&self.state.traits, nature, &value).resolved {
                self.analog().missing_resolved_initial_value(decl);
                continue;
            }
            // an array with no element holds nothing to start
            if held.has_fixed_zero_length() {
                continue;
            }
            // a carrier with no initial value starts at its `Default`: a hand-written one is a function the elaborator folds
            if !self.carriers().has_initial(decl) {
                self.reach_written_defaults(&value);
            }
            if !is_carrier || self.state.carriers.is_hand_over_refused(decl) || self.carriers().has_initial(decl) || !NatureRules::of_carrier(&self.state.traits, nature, &value).one_driver || self.trait_typing().implements(&value, DerivedTrait::Default) {
                continue;
            }
            // each element needs its own driver: the elements no driver names have neither value nor initial value (§3.3.4, §8.2.20)
            let name = item.name.as_ref().map_or("", |n| n.text.as_str()).to_string();
            let coverage = self.carriers().driven_coverage(decl, &held);
            if coverage.is_deferred() {
                self.state.result.deferred_coverage.missing_initial.insert(decl);
                continue;
            }
            let Some(unnamed) = coverage.unnamed(&self.state.design.element_naming(decl)) else { continue };
            let found = value.name(self.state.design);
            let message = format!("`{unnamed}` has no initial value and its type `{found}` does not implement `Default`: a carrier has a value from (0, 0) on (§3.3.4)");
            // a bundle port takes no initial value (§7 rule 10): the field's own declaration gives it, written with the direction the
            // `struct` writes (`in ready: Bit = false` for a `flip` consumer that drives `ready`)
            let help = match self.state.design.leaf_field(decl) {
                Some((field, dir)) => {
                    let written = match dir {
                        Some(Direction::In) => "in ",
                        Some(Direction::Out) => "out ",
                        None => "",
                    };
                    format!("write `= value` after the type of the field `{written}{field}` in its `struct` (the initial value of the carrier on the side that drives the field, §7 rule 10), or carry an `Option<{found}>`")
                }
                None => format!("write `= value` after the type of `{name}`, or carry an `Option<{found}>`"),
            };
            self.report(item.file, Diagnostic::new("E0187", message, item.span, "no initial value").with_help(help));
        }
    }

    /// `{ name: value }` of a placement or a template (`placement` tells which): each value against the declared type of its param.
    pub(super) fn param_block(&mut self, fields: &[BodyFieldInitializer], substitution: Option<&Substitution>) {
        // a length of the placed module over its const params is judged under the arguments the placement gives them
        let under = substitution.map_or_else(Vec::new, Substitution::const_terms);
        let outer = self.state.generics.replace_length_under(under);
        self.param_fields(fields, substitution);
        self.state.generics.replace_length_under(outer);
    }

    /// The fields of [`ModuleTyping::param_block`], each against the declared type of its param.
    fn param_fields(&mut self, fields: &[BodyFieldInitializer], substitution: Option<&Substitution>) {
        for field in fields {
            let param = match field.resolution {
                PomResolution::Declaration(d) => match &self.state.design.declaration_data(d).kind {
                    DeclarationKind::Param(p) => Some(p.value_type),
                    _ => None,
                },
                _ => None,
            };
            // a length the param declares is read through this placement, and a param of a generic module's type `T` takes the type
            // the placement gave `T`
            let wanted = param.and_then(|t| self.expressions().lower_type(t)).map(|ty| ty.wanted_of(self.state.design, field.value));
            let declared = wanted.map(|ty| substitution.map_or(ty.clone(), |given| self.generics().substitute(given, &ty)));
            // a value of a block is a position of row 8, a placement's, an alias's and a template's (§8.1.19); a template bound
            // there is judged by its own block, and a block in a function body has the stage its caller gives it
            if self.state.values.context() != TypeCheckContext::Function && !matches!(declared, Some(CheckedType::Module(_))) {
                self.state.positions.note(field.value, 8, "a bound param value");
            }
            self.note_given_terms(field.value, declared.as_ref());
            let outer = self.state.generics.replace_given(Some(field.value));
            match declared {
                Some(ty @ (CheckedType::F64 | CheckedType::Bool | CheckedType::Str | CheckedType::Module(_) | CheckedType::Fn(..))) => self.expressions().check(field.value, &ty),
                // a value of the block is an argument of the one rule: one that does not unify is lifted (§3.2.3, §8.1.18, PI-03 AC 2)
                Some(plain) if self.expressions().is_param_type(&plain) => self.expressions().check_argument(field.value, &plain),
                _ => {
                    self.expressions().infer(field.value);
                }
            }
            self.state.generics.replace_given(outer);
        }
    }
}

impl ModuleTyping<'_, '_> {
    /// Brings every hand-written `impl Default` the default of `ty` reads into the check: the `default` function of a struct
    /// or an enum that writes one, and of the structs, tuples and arrays holding such a type.
    pub(in crate::types) fn reach_written_defaults(&mut self, ty: &CheckedType) {
        match ty {
            CheckedType::Struct(nominal) | CheckedType::Enum(nominal) => {
                // the impl whose self type takes `ty` (`impl Default for G<f32>` and one for `G<f64>`: a `G<f64>` reaches the second),
                // never the first of the head; a carrier's type is written, so at most one takes it
                let table = std::rc::Rc::clone(&self.state.traits);
                let design = self.state.design;
                let taking: Vec<DeclarationId> = table.library_functions(crate::pom::LanguageItem::DefaultFunction, ty).into_iter().filter(|function| design.declaration_data(*function).parent.is_some_and(|owner| BoundCheck::new(self.checker).impl_takes(owner, ty).is_some())).collect();
                if !taking.is_empty() {
                    taking.into_iter().for_each(|function| self.reach(function));
                } else if self.expressions().derives(nominal.declaration, crate::pom::LanguageItem::Default) {
                    let substitution = self.generics().nominal_substitution(nominal);
                    let fields: Vec<CheckedType> = self.expressions().fields_of(nominal.declaration).unwrap_or_default().into_iter().map(|field| self.generics().substitute(&substitution, &field.value_type)).collect();
                    fields.iter().for_each(|field| self.reach_written_defaults(field));
                }
            }
            CheckedType::Tuple(items) => items.iter().for_each(|item| self.reach_written_defaults(item)),
            CheckedType::Array(element, _) => self.reach_written_defaults(element),
            _ => {}
        }
    }
}
