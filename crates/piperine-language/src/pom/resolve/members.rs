//! Stage 7: members. `e.name` and `e.m()` are linked when the declarations
//! alone decide the type of `e`: an instance of a known module (its items), a
//! value of a declared struct or bundle type (its fields), a carrier (its
//! methods, in the order of §3.1.7). Anything else is `Deferred` and reports
//! nothing: a type checker fills it later.

use std::collections::BTreeMap;

use super::super::body::{BodyExpressionKind, BodyPatternKind, BodyStatementKind, BodyTypeKind};
use super::super::declaration::{BindingOrigin, DeclarationKind, FnParamData, GenericParamData};
use super::super::Design;
use super::super::ids::{DeclarationId, BodyExpressionId, FileId, BodyTypeId};
use super::super::resolution::{CallClass, DeferReason, PomResolution};
use crate::msl::Diagnostic;

/// What stage 7 computed, not yet written into the design.
#[derive(Default)]
pub(super) struct Members {
    /// `(field access or method call, what its member names)`.
    pub resolution: Vec<(BodyExpressionId, PomResolution)>,
    pub diagnostics: Vec<(FileId, Diagnostic)>,
}

/// What the type of a receiver is, as far as declarations say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MemberReceiver {
    /// An instance of this module: its items are the members.
    Instance(DeclarationId),
    /// A value of this struct (or bundle) type: its fields are the members.
    Struct(DeclarationId),
    /// A carrier of this nature; none for a generic bounded by `Nature`.
    Carrier(Option<DeclarationId>),
    /// An array of carriers, still `depth` indexes away from one carrier.
    CarrierArray(Option<DeclarationId>, usize),
    /// An array of values of this struct: its items are the struct's only after an index.
    StructArray(DeclarationId),
    /// An array of instances of this module: its items are the module's only after an index.
    InstanceArray(DeclarationId),
    /// The `analog` component of an instance of this module: its `analog` `let`s are the members (§8.2.8).
    AnalogLets(DeclarationId),
    /// Nothing declared tells.
    Unknown,
}

/// Resolves the members every field access and method call of a design names.
pub(super) struct MemberResolution<'a> {
    design: &'a Design,
    /// The annotated type of each `let` binding of a block.
    local_types: BTreeMap<DeclarationId, BodyTypeId>,
    /// Whether a trait is in scope for the code of a declaration (blanket methods need it).
    in_scope: InScope<'a>,
}

/// Is the trait (second) in scope for code owned by the declaration (first)?
pub(super) type InScope<'a> = &'a dyn Fn(DeclarationId, DeclarationId) -> bool;

impl<'a> MemberResolution<'a> {
    /// The resolution over `design`; `in_scope` tells whether a trait is in scope for a declaration.
    pub(super) fn new(design: &'a Design, in_scope: InScope<'a>) -> Self {
        MemberResolution { design, local_types: Self::local_types(design), in_scope }
    }

    /// What every field access and method call of the design names, and the errors found.
    pub(super) fn resolve(&self) -> Members {
        let design = self.design;
        let reader = self;
        let mut out = Members::default();
        let probe_operands = reader.probe_operands();
        for i in 0..design.expression_count() {
            let expr = BodyExpressionId(i as u32);
            if let BodyExpressionKind::MethodCall { receiver: recv, method, .. } = &design.expression_node(expr).kind {
                let res = reader.method(*recv, &method.text, design.expression_node(expr).owner);
                out.resolution.push((expr, res));
            }
            if let BodyExpressionKind::Field { expression: recv, name, .. } = &design.expression_node(expr).kind {
                let (res, error) = reader.field(expr, *recv, &name.text, design.expression_node(expr).owner);
                out.resolution.push((expr, res));
                if let Some((module, missing)) = error {
                    let owner = design.expression_node(expr).owner;
                    let module_name = design.declaration_data(module).name.as_ref().map_or("", |n| n.text.as_str());
                    let (code, message, label) = if missing && matches!(reader.receiver(*recv), MemberReceiver::AnalogLets(_)) {
                        ("E0343", format!("no `analog` `let` `{}` at the top level of an `analog` block of module `{module_name}`", name.text), "no such item")
                    } else if missing {
                        ("E0161", format!("no item `{}` in module `{module_name}`", name.text), "no such item")
                    } else if probe_operands.contains(&expr) {
                        // §6 rule 7: a probe or a contribution on a node the module cannot reach.
                        ("E0244", format!("the node `{}` of module `{module_name}` is not `pub`: the module cannot reach it (§6 rule 7)", name.text), "node out of reach")
                    } else {
                        ("E0343", format!("`{}` is not `pub` in module `{module_name}`", name.text), "not `pub`")
                    };
                    out.diagnostics.push((design.declaration_data(owner).file, Diagnostic::new(code, message, name.span, label)));
                }
            }
        }
        out
    }

    /// `let x: T = ..;` in a block: the binding `x` and its type.
    fn local_types(design: &Design) -> BTreeMap<DeclarationId, BodyTypeId> {
        let mut types = BTreeMap::new();
        for i in 0..design.statement_count() {
            let BodyStatementKind::Let { pattern: pat, value_type: Some(ty), .. } = &design.statement_node(super::super::ids::BodyStatementId(i as u32)).kind else { continue };
            if let BodyPatternKind::Identifier { binding, sub: None, .. } = &design.pattern_node(*pat).kind {
                types.insert(*binding, *ty);
            }
        }
        types
    }

    /// The nodes named by the arguments of every probe call (`v(c.x)`, `i(a, c.x)`, `potential(..)`)
    /// as the expression of the node: what a probe or a contribution reads or drives (§6 rule 7).
    fn probe_operands(&self) -> std::collections::BTreeSet<BodyExpressionId> {
        let mut operands = std::collections::BTreeSet::new();
        for i in 0..self.design.expression_count() {
            let BodyExpressionKind::Call { callee, arguments: args, .. } = &self.design.expression_node(BodyExpressionId(i as u32)).kind else { continue };
            let BodyExpressionKind::Path(path) = &self.design.expression_node(*callee).kind else { continue };
            if self.design.path_node(*path).segments.last().is_some_and(|segment| self.design.names_probe(segment.resolution)) {
                operands.extend(args.iter().map(|arg| self.design.inside_parentheses(arg.value)));
            }
        }
        operands
    }

    /// The member `name` of the receiver expression: what it names, and the
    /// module whose item it is when the item is not `pub` or does not exist
    /// (`true`): `E0343` for the first, `E0161` for the second (§8.2.8). `inst.analog`, written as the base of a further field and naming no item of its
    /// module, is the path component of the module's `analog` `let`s and no value of its own (§8.2.8).
    fn field(&self, expr: BodyExpressionId, recv: BodyExpressionId, name: &str, owner: DeclarationId) -> (PomResolution, Option<(DeclarationId, bool)>) {
        let deferred = (PomResolution::Deferred(DeferReason::ReceiverTypeUnknown), None);
        match self.receiver(recv) {
            // a member the result has is that member, before any item of the module (§8.2.14)
            MemberReceiver::Instance(module) if let Some(field) = self.field_of_result(module, name) => (PomResolution::Declaration(field), None),
            MemberReceiver::Instance(module) => match self.member_of(module, name) {
                Some(item) if self.visible(item) || self.written_in_impl_of(owner, module) => (PomResolution::Declaration(item), None),
                _ if self.result_may_have(module, name) => deferred,
                Some(item) => (PomResolution::Declaration(item), Some((module, false))),
                None if name == Design::ANALOG_COMPONENT && self.design.is_field_base(expr) => deferred,
                None => (PomResolution::Unresolved, Some((module, true))),
            },
            MemberReceiver::AnalogLets(module) => match self.design.analog_let_named(module, name) {
                Some(binding) => (PomResolution::Declaration(binding), None),
                None => (PomResolution::Unresolved, Some((module, true))),
            },
            MemberReceiver::Struct(s) => match self.child_field(s, name) {
                Some(f) => (PomResolution::Declaration(f), None),
                None => (PomResolution::Unresolved, None),
            },
            // The fields of a carrier come from its value type, which needs inference.
            MemberReceiver::Carrier(_) | MemberReceiver::CarrierArray(..) | MemberReceiver::StructArray(_) | MemberReceiver::InstanceArray(_) | MemberReceiver::Unknown => deferred,
        }
    }

    /// Whether the code of `owner` is written in an `impl` on the module type `module` (§3.1.4): `self.vth0` reads a param the
    /// module declares without `pub`, which is the module's own business.
    fn written_in_impl_of(&self, owner: DeclarationId, module: DeclarationId) -> bool {
        let mut at = Some(owner);
        while let Some(decl) = at {
            if let DeclarationKind::Impl(data) = &self.design.declaration_data(decl).kind {
                return self.design.type_resolution(data.self_value_type) == PomResolution::Declaration(module);
            }
            at = self.design.declaration_data(decl).parent;
        }
        false
    }

    /// The method `name` of the receiver: the `impl`s of its nature or bundle, then those of the value it reads. The
    /// methods the carrier traits of `std::core` give (`changed`, `prev`, `others`, `inflow`) are no business of the
    /// resolution: they are `impl`s with a bound (`N: Discrete<V>`), found by the checker's one method lookup (§3.7.8).
    fn method(&self, recv: BodyExpressionId, name: &str, owner: DeclarationId) -> PomResolution {
        let design = self.design;
        let in_impls = |target: DeclarationId| design.impls_while_resolving(target).into_iter().find_map(|i| self.child_fn(i, name)).map(PomResolution::Declaration);
        let carrier_method = |nature: Option<DeclarationId>| -> Option<PomResolution> {
            nature.and_then(|nature| in_impls(nature).or_else(|| {
                let ty = design.discrete_value_while_resolving(nature)?.written;
                match design.type_resolution(ty) {
                    PomResolution::Declaration(value) => in_impls(value),
                    _ => None,
                }
            }))
            // Last: a blanket `impl<T: Repr> Tr for T`, which every carrier satisfies (§4).
            .or_else(|| self.blanket_method(name, owner).map(PomResolution::Declaration))
        };
        let found = match self.receiver(recv) {
            MemberReceiver::Carrier(nature) => carrier_method(nature),
            MemberReceiver::CarrierArray(..) | MemberReceiver::StructArray(_) | MemberReceiver::InstanceArray(_) | MemberReceiver::Unknown => return PomResolution::Deferred(DeferReason::ReceiverTypeUnknown),
            MemberReceiver::Struct(s) => in_impls(s),
            MemberReceiver::Instance(_) | MemberReceiver::AnalogLets(_) => None,
        };
        found.unwrap_or(PomResolution::Unresolved)
    }

    /// The method `name` of a trait that a blanket `impl<T: B> Tr for T` gives every carrier, in the traits in scope for the
    /// code of `owner`. The impls are read in declaration order (two visible ones: the first wins, G.67); no bound is
    /// solved here, so the `impl` found is a candidate the type checker's one method lookup confirms or overrules (§3.7.8): the
    /// methods of `Changes`, `Shared` and `Conserved` are such impls, with a bound a nature meets or does not.
    fn blanket_method(&self, name: &str, owner: DeclarationId) -> Option<DeclarationId> {
        let design = self.design;
        (0..design.declaration_count()).map(|i| DeclarationId(i as u32)).find_map(|imp| {
            let DeclarationKind::Impl(i) = &design.declaration_data(imp).kind else { return None };
            let BodyTypeKind::Path(self_path) = &design.type_node(i.self_value_type).kind else { return None };
            let Some(PomResolution::Declaration(generic)) = design.path_node(*self_path).segments.last().map(|s| s.resolution) else { return None };
            let DeclarationKind::GenericParam(GenericParamData::Type { .. }) = &design.declaration_data(generic).kind else { return None };
            if design.declaration_data(generic).parent != Some(imp) {
                return None;
            }
            let Some(PomResolution::Declaration(tr)) = i.trait_.and_then(|t| design.path_node(t).segments.last().map(|s| s.resolution)) else { return None };
            if !matches!(design.declaration_data(tr).kind, DeclarationKind::Trait(_)) {
                return None;
            }
            if !(self.in_scope)(owner, tr) {
                return None;
            }
            self.child_fn(tr, name)
        })
    }

    /// The type of a receiver chain: paths, fields, indexes and parentheses
    /// down to a root with a declared type.
    fn receiver(&self, expr: BodyExpressionId) -> MemberReceiver {
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.receiver(*inner),
            // An index peels one array level; any other receiver is read as it is.
            BodyExpressionKind::Index { expression: inner, .. } => match self.receiver(*inner) {
                MemberReceiver::CarrierArray(nature, 1) => MemberReceiver::Carrier(nature),
                MemberReceiver::CarrierArray(nature, depth) => MemberReceiver::CarrierArray(nature, depth - 1),
                MemberReceiver::StructArray(s) => MemberReceiver::Struct(s),
                MemberReceiver::InstanceArray(m) => MemberReceiver::Instance(m),
                other => other,
            },
            BodyExpressionKind::Path(p) => match self.design.path_node(*p).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(d)) => self.of_declaration(d),
                _ => MemberReceiver::Unknown,
            },
            BodyExpressionKind::Field { expression: inner, name, .. } => match self.receiver(*inner) {
                MemberReceiver::Instance(m) => match self.field_of_result(m, &name.text).or_else(|| self.member_of(m, &name.text)) {
                    Some(item) => self.of_declaration(item),
                    None if name.text == Design::ANALOG_COMPONENT => MemberReceiver::AnalogLets(m),
                    None => MemberReceiver::Unknown,
                },
                MemberReceiver::AnalogLets(m) => self.design.analog_let_named(m, &name.text).map_or(MemberReceiver::Unknown, |d| self.of_declaration(d)),
                MemberReceiver::Struct(s) => self.child_field(s, &name.text).map_or(MemberReceiver::Unknown, |d| self.of_declaration(d)),
                MemberReceiver::Carrier(_) | MemberReceiver::CarrierArray(..) | MemberReceiver::StructArray(_) | MemberReceiver::InstanceArray(_) | MemberReceiver::Unknown => MemberReceiver::Unknown,
            },
            _ => MemberReceiver::Unknown,
        }
    }

    /// What a declaration is a value of.
    fn of_declaration(&self, d: DeclarationId) -> MemberReceiver {
        let design = self.design;
        // A body `let` that places a module of a known declaration is an instance of it; a `let` of a block inside its value
        // (`Vsource(a, gnd) { dc: { let g = S { .. }; g.v } }`) is a binding of its own.
        if let DeclarationKind::Binding(binding) = &design.declaration_data(d).kind
            && binding.origin == BindingOrigin::BodyLet
        {
            let placed = design.declaration_data(d).parent.and_then(|p| match &design.declaration_data(p).kind {
                DeclarationKind::Let(l) => match &design.expression_node(l.value).kind {
                    BodyExpressionKind::Call { class: CallClass::Instance { module: Some(m), .. }, .. } => Some(*m),
                    _ => None,
                },
                _ => None,
            });
            if let Some(m) = placed {
                return MemberReceiver::Instance(m);
            }
        }
        // `self` is a value of the type its `impl` is written for.
        if let DeclarationKind::FnParam(FnParamData::SelfValue) = &design.declaration_data(d).kind {
            let imp = design.declaration_data(d).parent.and_then(|f| design.declaration_data(f).parent);
            return match imp.map(|i| &design.declaration_data(i).kind) {
                Some(DeclarationKind::Impl(i)) => self.of_type(i.self_value_type),
                _ => MemberReceiver::Unknown,
            };
        }
        match self.local_types.get(&d).copied().or_else(|| design.declared_type(d)) {
            Some(ty) => self.of_type(ty),
            None => MemberReceiver::Unknown,
        }
    }

    /// What a declared type is a value of. An array of carriers is its own
    /// receiver: it reads as a carrier only after an index.
    fn of_type(&self, ty: BodyTypeId) -> MemberReceiver {
        match &self.design.type_node(ty).kind {
            BodyTypeKind::Flip(inner) => self.of_type(*inner),
            BodyTypeKind::Array { element: elem, .. } => match self.of_type(*elem) {
                MemberReceiver::Carrier(nature) => MemberReceiver::CarrierArray(nature, 1),
                MemberReceiver::CarrierArray(nature, depth) => MemberReceiver::CarrierArray(nature, depth + 1),
                MemberReceiver::Struct(s) | MemberReceiver::StructArray(s) => MemberReceiver::StructArray(s),
                MemberReceiver::Instance(m) | MemberReceiver::InstanceArray(m) => MemberReceiver::InstanceArray(m),
                MemberReceiver::AnalogLets(_) | MemberReceiver::Unknown => MemberReceiver::Unknown,
            },
            _ => match self.design.type_resolution(ty) {
                PomResolution::Declaration(t) => match &self.design.declaration_data(t).kind {
                    DeclarationKind::Struct(_) => MemberReceiver::Struct(t),
                    DeclarationKind::Module(_) => MemberReceiver::Instance(t),
                    DeclarationKind::Nature(_) => MemberReceiver::Carrier(Some(t)),
                    DeclarationKind::GenericParam(_) if self.design.is_nature_generic(t) => MemberReceiver::Carrier(None),
                    _ => MemberReceiver::Unknown,
                },
                _ => MemberReceiver::Unknown,
            },
        }
    }

    /// The port, param, signal or `let` name `name` of a module, entering generation.
    fn member_of(&self, module: DeclarationId, name: &str) -> Option<DeclarationId> {
        let design = self.design;
        for c in &design.declaration_data(module).children {
            let data = design.declaration_data(*c);
            match &data.kind {
                DeclarationKind::Port(_) | DeclarationKind::Param(_) | DeclarationKind::Signal(_) if data.name.as_ref().is_some_and(|n| n.text == name) => return Some(*c),
                DeclarationKind::Let(l) => {
                    if let Some((_, binding)) = design.names_defined_by(l.pattern).into_iter().find(|(bound, _)| bound == name) {
                        return Some(binding);
                    }
                }
                DeclarationKind::Generation(_) => {
                    if let Some(found) = self.member_of(*c, name) {
                        return Some(found);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// The field `name` of the struct the result of `module` is (§8.2.14).
    fn field_of_result(&self, module: DeclarationId, name: &str) -> Option<DeclarationId> {
        match self.of_type(self.result_type(module)?) {
            MemberReceiver::Struct(result) => self.child_field(result, name),
            _ => None,
        }
    }

    /// Whether only the checker can say that the result of `module` has the member `name`: a position of a tuple, or a member of a
    /// type that is a generic parameter.
    fn result_may_have(&self, module: DeclarationId, name: &str) -> bool {
        self.result_type(module).is_some_and(|result| {
            let named_through = match self.design.type_resolution(result) {
                PomResolution::Declaration(written) => matches!(self.design.declaration_data(written).kind, DeclarationKind::GenericParam(_)),
                _ => false,
            };
            named_through || name.parse::<usize>().is_ok()
        })
    }

    /// The type `module` declares for its result.
    fn result_type(&self, module: DeclarationId) -> Option<BodyTypeId> {
        match &self.design.declaration_data(module).kind {
            DeclarationKind::Module(data) => data.return_type,
            _ => None,
        }
    }

    /// Is an item of a module readable by its parent (§8.2.8)? A port is the
    /// module's interface and always is; a `let` name is as `pub` as its `let`.
    fn visible(&self, item: DeclarationId) -> bool {
        let data = self.design.declaration_data(item);
        match &data.kind {
            DeclarationKind::Port(_) => true,
            DeclarationKind::Binding(_) => data.parent.is_some_and(|p| self.design.declaration_data(p).public),
            _ => data.public,
        }
    }

    /// The field `name` of a struct.
    fn child_field(&self, owner: DeclarationId, name: &str) -> Option<DeclarationId> {
        self.design.declaration_data(owner).children.iter().copied().find(|c| {
            let d = self.design.declaration_data(*c);
            matches!(d.kind, DeclarationKind::Field(_)) && d.name.as_ref().is_some_and(|n| n.text == name)
        })
    }

    /// The function `name` written in an `impl` block.
    fn child_fn(&self, imp: DeclarationId, name: &str) -> Option<DeclarationId> {
        self.design.declaration_data(imp).children.iter().copied().find(|c| {
            let d = self.design.declaration_data(*c);
            matches!(d.kind, DeclarationKind::Fn(_)) && d.name.as_ref().is_some_and(|n| n.text == name)
        })
    }
}

impl Design {
    /// The `pub` item `name` of the module `module`, one written under a generation `for` or `if` included; a port is public.
    pub(crate) fn public_member(&self, module: DeclarationId, name: &str) -> Option<DeclarationId> {
        self.declaration_data(module).children.iter().find_map(|child| {
            let data = self.declaration_data(*child);
            let named = data.name.as_ref().is_some_and(|written| written.text == name);
            match &data.kind {
                DeclarationKind::Port(_) => named.then_some(*child),
                DeclarationKind::Param(_) | DeclarationKind::Signal(_) => (named && data.public).then_some(*child),
                DeclarationKind::Let(item) if data.public => self.names_defined_by(item.pattern).into_iter().find(|(bound, _)| bound == name).map(|(_, binding)| binding),
                DeclarationKind::Generation(_) => self.public_member(*child, name),
                _ => None,
            }
        })
    }
}
