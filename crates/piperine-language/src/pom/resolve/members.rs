//! Stage 7: members. `e.name` and `e.m()` are linked when the declarations
//! alone decide the type of `e`: an instance of a known module (its items), a
//! value of a declared struct or bundle type (its fields), a carrier (its
//! methods, in the order of §3.1.7). Anything else is `Deferred` and reports
//! nothing: a type checker fills it later.

use std::collections::BTreeMap;

use super::super::body::{BodyExpressionKind, BodyPatternKind, BodyStatementKind, BodyTypeKind};
use super::super::builtin::BuiltinId;
use super::super::declaration::{DeclarationKind, FnParamData, GenericParamData, NatureFieldNode};
use super::super::Design;
use super::super::ids::{DeclarationId, BodyExpressionId, FileId, PathId, BodyTypeId};
use super::super::language_items::LanguageItem;
use super::classify::Classifier;
use super::super::resolution::{CallClass, DeferReason, PomResolution};
use crate::msl::Diagnostic;

/// What stage 7 computed, not yet written into the design.
#[derive(Default)]
pub(super) struct Members {
    /// `(field access or method call, what its member names)`.
    pub resolution: Vec<(BodyExpressionId, PomResolution)>,
    /// `(path, segment, what it names)`: the callee of an access call whose first node is a reached
    /// item (`v(c.mid)`), which classification could not give a nature (stage 6 leaves it ambiguous).
    pub segments: Vec<(PathId, usize, PomResolution)>,
    pub diagnostics: Vec<(FileId, Diagnostic)>,
}

/// Where a carrier method was applied that is no carrier (`E0211`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Misapplied {
    /// The method is applied to a carrier, or to nothing a carrier method is refused on.
    Nowhere,
    /// The method is applied to an array of carriers.
    OnArray,
    /// The method is applied to this whole bundle.
    OnBundle(DeclarationId),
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
        let access = Classifier::new(design).access_table();
        let probe_operands = reader.probe_operands();
        for i in 0..design.expression_count() {
            let expr = BodyExpressionId(i as u32);
            if let Some(segment) = reader.reached_access(expr, &access) {
                out.segments.push(segment);
            }
            if let BodyExpressionKind::MethodCall { receiver: recv, method, .. } = &design.expression_node(expr).kind {
                let (res, misapplied) = reader.method(*recv, &method.text, design.expression_node(expr).owner);
                out.resolution.push((expr, res));
                let owner = design.expression_node(expr).owner;
                match misapplied {
                    Misapplied::Nowhere => {}
                    Misapplied::OnArray => {
                        let message = format!("the carrier method `{}` is applied to an array of carriers", method.text);
                        out.diagnostics.push((design.declaration_data(owner).file, Diagnostic::new("E0211", message, method.span, "index the array first")));
                    }
                    // §7 rule 12: carrier methods apply to a field, not to the bundle
                    Misapplied::OnBundle(bundle) => {
                        let name = design.declaration_data(bundle).name.as_ref().map_or("", |n| n.text.as_str());
                        let message = format!("the carrier method `{}` is applied to the bundle `{name}`: it applies to a field of it (§7 rule 12, §5.1)", method.text);
                        out.diagnostics.push((design.declaration_data(owner).file, Diagnostic::new("E0211", message, method.span, "call it on a field")));
                    }
                }
            }
            if let BodyExpressionKind::Field { expression: recv, name, .. } = &design.expression_node(expr).kind {
                let (res, error) = reader.field(*recv, &name.text, design.expression_node(expr).owner);
                out.resolution.push((expr, res));
                if let Some((module, missing)) = error {
                    let owner = design.expression_node(expr).owner;
                    let module_name = design.declaration_data(module).name.as_ref().map_or("", |n| n.text.as_str());
                    let (code, message, label) = if missing {
                        ("E0343", format!("no item `{}` in module `{module_name}`", name.text), "no such item")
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

    /// The callee of the access call `expr` (`v(c.mid)`) when classification left it ambiguous and
    /// its first node is a `pub` port or signal of a placed child: the quantity of that item's
    /// nature, which the declarations alone decide (§8.2.8). The segment to write and what it names.
    fn reached_access(&self, expr: BodyExpressionId, access: &BTreeMap<String, Vec<DeclarationId>>) -> Option<(PathId, usize, PomResolution)> {
        let BodyExpressionKind::Call { callee, arguments: args, .. } = &self.design.expression_node(expr).kind else { return None };
        let BodyExpressionKind::Path(path) = &self.design.expression_node(*callee).kind else { return None };
        let segment = self.design.path_node(*path).segments.last()?;
        if segment.resolution != PomResolution::Deferred(DeferReason::AmbiguousAccess) {
            return None;
        }
        // an element `c.tap[k]` of a `pub` array of nodes is read through the item `tap`
        let mut first = self.unparenthesized(args.first()?.value);
        while let BodyExpressionKind::Index { expression: array, .. } = &self.design.expression_node(first).kind {
            first = self.unparenthesized(*array);
        }
        let BodyExpressionKind::Field { expression: recv, name, .. } = &self.design.expression_node(first).kind else { return None };
        // the item of a placed child, or the field of a bundle (`v(d.p, d.n)`, §7 rule 12)
        let item = match self.receiver(*recv) {
            MemberReceiver::Instance(module) => self.member_of(module, &name.text)?,
            MemberReceiver::Struct(bundle) => self.child_field(bundle, &name.text)?,
            _ => return None,
        };
        let nature = self.design.nature_of(self.design.declared_type(item)?)?;
        let quantity = access.get(&segment.name.text)?.iter().copied().find(|q| self.design.declaration_data(*q).parent == Some(nature))?;
        Some((*path, self.design.path_node(*path).segments.len() - 1, PomResolution::Declaration(quantity)))
    }

    /// The nodes named by the arguments of every access call (`v(c.x)`, `i(a, c.x)`, `potential(..)`)
    /// as the expression of the node: what a probe or a contribution reads or drives (§6 rule 7).
    fn probe_operands(&self) -> std::collections::BTreeSet<BodyExpressionId> {
        let mut operands = std::collections::BTreeSet::new();
        for i in 0..self.design.expression_count() {
            let BodyExpressionKind::Call { callee, arguments: args, .. } = &self.design.expression_node(BodyExpressionId(i as u32)).kind else { continue };
            let BodyExpressionKind::Path(path) = &self.design.expression_node(*callee).kind else { continue };
            let is_access = match self.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Deferred(DeferReason::AmbiguousAccess)) => true,
                Some(PomResolution::Declaration(decl)) => matches!(self.design.declaration_data(decl).kind, DeclarationKind::Quantity(_)) || self.design.language_items().names_probe_function(PomResolution::Declaration(decl)),
                _ => false,
            };
            if is_access {
                operands.extend(args.iter().map(|arg| self.unparenthesized(arg.value)));
            }
        }
        operands
    }

    /// `expr` with its parentheses peeled.
    fn unparenthesized(&self, mut expr: BodyExpressionId) -> BodyExpressionId {
        while let BodyExpressionKind::Parenthesized(inner) = &self.design.expression_node(expr).kind {
            expr = *inner;
        }
        expr
    }

    /// The member `name` of the receiver expression: what it names, and the
    /// module whose item it is when the item is not `pub` or does not exist
    /// (`true`): both are `E0343` (§8.4.8).
    fn field(&self, recv: BodyExpressionId, name: &str, owner: DeclarationId) -> (PomResolution, Option<(DeclarationId, bool)>) {
        let deferred = (PomResolution::Deferred(DeferReason::ReceiverTypeUnknown), None);
        match self.receiver(recv) {
            MemberReceiver::Instance(module) => match self.member_of(module, name) {
                Some(item) if self.visible(item) || self.written_in_impl_of(owner, module) => (PomResolution::Declaration(item), None),
                Some(item) => (PomResolution::Declaration(item), Some((module, false))),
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

    /// The method `name` of the receiver: the carrier built-ins, then the
    /// `impl`s of its nature or bundle, then those of the value it reads. The
    /// second answer says whether a carrier method was applied to an array of carriers or to a whole bundle (`E0211`).
    fn method(&self, recv: BodyExpressionId, name: &str, owner: DeclarationId) -> (PomResolution, Misapplied) {
        let design = self.design;
        let in_impls = |target: DeclarationId| design.impls_while_resolving(target).into_iter().find_map(|i| self.child_fn(i, name)).map(PomResolution::Declaration);
        let carrier_method = |nature: Option<DeclarationId>| -> Option<PomResolution> {
            BuiltinId::method_named(name).map(PomResolution::Builtin).or_else(|| {
                let nature = nature?;
                in_impls(nature).or_else(|| {
                    let DeclarationKind::Nature(n) = &design.declaration_data(nature).kind else { return None };
                    let ty = n.fields.iter().find_map(|f| match f {
                        NatureFieldNode::Value { value_type: ty, .. } => Some(*ty),
                        _ => None,
                    })?;
                    match design.type_resolution(ty) {
                        PomResolution::Declaration(value) => in_impls(value),
                        _ => None,
                    }
                })
            })
            // Last: a blanket `impl<T: Repr> Tr for T`, which every carrier satisfies (§4).
            .or_else(|| self.blanket_method(name, owner).map(PomResolution::Declaration))
        };
        let found = match self.receiver(recv) {
            MemberReceiver::Carrier(nature) => carrier_method(nature),
            MemberReceiver::CarrierArray(nature, _) => {
                return match carrier_method(nature) {
                    Some(_) => (PomResolution::Unresolved, Misapplied::OnArray),
                    None => (PomResolution::Deferred(DeferReason::ReceiverTypeUnknown), Misapplied::Nowhere),
                };
            }
            MemberReceiver::Struct(s) => match in_impls(s) {
                Some(found) => Some(found),
                // a carrier method of the built-in catalogue on a whole bundle (§7 rule 12)
                None if matches!(&design.declaration_data(s).kind, DeclarationKind::Struct(data) if data.bundle == Some(true)) && BuiltinId::method_named(name).is_some() => {
                    return (PomResolution::Unresolved, Misapplied::OnBundle(s));
                }
                None => None,
            },
            MemberReceiver::Instance(_) => None,
            MemberReceiver::StructArray(_) | MemberReceiver::InstanceArray(_) | MemberReceiver::Unknown => return (PomResolution::Deferred(DeferReason::ReceiverTypeUnknown), Misapplied::Nowhere),
        };
        (found.unwrap_or(PomResolution::Unresolved), Misapplied::Nowhere)
    }

    /// The method `name` of a trait that a blanket `impl<T: B> Tr for T` gives every carrier, `B`
    /// absent or the core `Repr` (the value type of a nature is `Repr`). The impls are read in
    /// declaration order (two visible ones: the first wins, G.67); only a trait in scope for the
    /// code of `owner` counts; no trait is solved, so any other bound is left to a type checker.
    fn blanket_method(&self, name: &str, owner: DeclarationId) -> Option<DeclarationId> {
        let design = self.design;
        (0..design.declaration_count()).map(|i| DeclarationId(i as u32)).find_map(|imp| {
            let DeclarationKind::Impl(i) = &design.declaration_data(imp).kind else { return None };
            let BodyTypeKind::Path(self_path) = &design.type_node(i.self_value_type).kind else { return None };
            let Some(PomResolution::Declaration(generic)) = design.path_node(*self_path).segments.last().map(|s| s.resolution) else { return None };
            let DeclarationKind::GenericParam(GenericParamData::Type { bounds, .. }) = &design.declaration_data(generic).kind else { return None };
            let only_repr = bounds.iter().all(|b| design.path_node(*b).segments.last().is_some_and(|s| design.language_items().names(s.resolution, LanguageItem::Repr)));
            if !only_repr || design.declaration_data(generic).parent != Some(imp) {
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
                MemberReceiver::Instance(m) => self.member_of(m, &name.text).map_or(MemberReceiver::Unknown, |d| self.of_declaration(d)),
                MemberReceiver::Struct(s) => self.child_field(s, &name.text).map_or(MemberReceiver::Unknown, |d| self.of_declaration(d)),
                MemberReceiver::Carrier(_) | MemberReceiver::CarrierArray(..) | MemberReceiver::StructArray(_) | MemberReceiver::InstanceArray(_) | MemberReceiver::Unknown => MemberReceiver::Unknown,
            },
            _ => MemberReceiver::Unknown,
        }
    }

    /// What a declaration is a value of.
    fn of_declaration(&self, d: DeclarationId) -> MemberReceiver {
        let design = self.design;
        // A body `let` that places a module of a known declaration is an instance of it.
        if let DeclarationKind::Binding(_) = &design.declaration_data(d).kind {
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
                MemberReceiver::Unknown => MemberReceiver::Unknown,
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
                DeclarationKind::Let(_) => {
                    if let Some(b) = data.children.iter().find(|b| design.declaration_data(**b).name.as_ref().is_some_and(|n| n.text == name)) {
                        return Some(*b);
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
