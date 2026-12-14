//! Stage 6: classification. Reads the resolved paths and fills the
//! classification slots: the kind of each port, the bundle flag of each
//! struct, the class of each call and of each `Name { .. }` expression, the
//! names of arguments and fields, and each module's instance index. The
//! helpers on [`Design`] (`declared_type`, `nature_of`) are plain reads of the
//! resolved tree, shared with the reflection handles.

use std::collections::{BTreeMap, BTreeSet};

use super::super::builtin::BuiltinRole;
use super::super::body::{BodyArgument, BodyExpressionKind, BodyFieldInitializer, BodyPatternKind, QuantityRole, BodyStatementKind, BodyTypeKind};
use super::super::declaration::{DeclarationKind, FnParamData, GenericParamData, Name};
use super::super::Design;
use super::super::ids::{DeclarationId, BodyExpressionId, FileId, PatternId, PathId, BodyTypeId};
use super::super::language_items::LanguageItem;
use super::super::resolution::{CallClass, NatureKind, PortKind, PomResolution, StructClass};
use crate::msl::Diagnostic;

/// One call, classified: the class, and what its named arguments and param
/// bindings name, by position.
pub(super) struct CallFacts {
    pub expression: BodyExpressionId,
    pub class: CallClass,
    pub arguments: Vec<(usize, PomResolution)>,
    pub params: Vec<(usize, PomResolution)>,
}

/// One `Name { .. }` expression, classified.
pub(super) struct StructFacts {
    pub expression: BodyExpressionId,
    pub class: StructClass,
    pub fields: Vec<(usize, PomResolution)>,
}

/// What classification computed, not yet written into the design.
#[derive(Default)]
pub(super) struct Classified {
    pub port_kinds: Vec<(DeclarationId, PortKind)>,
    pub bundles: Vec<(DeclarationId, bool)>,
    pub calls: Vec<CallFacts>,
    pub structs: Vec<StructFacts>,
    /// `(pattern, field index, the field it names)` for each field of a struct pattern.
    pub pattern_fields: Vec<(PatternId, usize, PomResolution)>,
    /// `(module, call)` for every instance, in source order.
    pub instances: Vec<(DeclarationId, BodyExpressionId)>,
    pub diagnostics: Vec<(FileId, Diagnostic)>,
    /// `(path, segment, what it names)`: the callee of an access call.
    pub segments: Vec<(PathId, usize, PomResolution)>,
    /// `(alias, the param each name of its block names)`: the block of an alias is a param block of its module (§8.6.3).
    pub alias_bindings: Vec<(DeclarationId, Vec<(usize, PomResolution)>)>,
}

impl Design {
    /// The declared type of a port, param, signal, field, constant or
    /// function parameter; none for any other declaration.
    pub(crate) fn declared_type(&self, id: DeclarationId) -> Option<BodyTypeId> {
        match &self.declaration_data(id).kind {
            DeclarationKind::Port(p) => Some(p.value_type),
            DeclarationKind::Param(p) => Some(p.value_type),
            DeclarationKind::Signal(s) => Some(s.value_type),
            DeclarationKind::Field(f) => Some(f.value_type),
            DeclarationKind::Const(c) => Some(c.value_type),
            DeclarationKind::FnParam(FnParamData::Named { value_type: ty } | FnParamData::Variadic { value_type: ty }) => Some(*ty),
            // `self` of a function in an `impl` has the type the `impl` is written for (§3.1.5)
            DeclarationKind::FnParam(FnParamData::SelfValue) => {
                let function = self.declaration_data(id).parent?;
                match &self.declaration_data(self.declaration_data(function).parent?).kind {
                    DeclarationKind::Impl(owner) => Some(owner.self_value_type),
                    _ => None,
                }
            }
            DeclarationKind::GenericParam(GenericParamData::Const { value_type: ty, .. }) => Some(*ty),
            _ => None,
        }
    }

    /// The type under arrays and `flip`: the element a carrier type is made of.
    pub(crate) fn peel_type(&self, mut ty: BodyTypeId) -> BodyTypeId {
        loop {
            match &self.type_node(ty).kind {
                BodyTypeKind::Array { element: elem, .. } | BodyTypeKind::Flip(elem) => ty = *elem,
                _ => return ty,
            }
        }
    }

    /// What the path of a type names, under arrays and `flip`.
    pub(crate) fn type_resolution(&self, ty: BodyTypeId) -> PomResolution {
        match &self.type_node(self.peel_type(ty)).kind {
            BodyTypeKind::Path(p) => self.path_node(*p).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution),
            _ => PomResolution::Unresolved,
        }
    }

    /// The nature a type is made of, through arrays and `flip`.
    pub(crate) fn nature_of(&self, ty: BodyTypeId) -> Option<DeclarationId> {
        match self.type_resolution(ty) {
            PomResolution::Declaration(d) if matches!(self.declaration_data(d).kind, DeclarationKind::Nature(_)) => Some(d),
            _ => None,
        }
    }

    /// The resolution of the last segment of a bound path.
    fn bound_resolution(&self, bound: PathId) -> PomResolution {
        self.path_node(bound).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution)
    }

    /// Is `decl` a generic parameter bounded by the core `Nature`, or by a trait that has it among its supertraits
    /// (`N: Continuous`, §3.4.2, §4)? The bound counts by what it resolved to, not by how it is spelled.
    pub(crate) fn is_nature_generic(&self, decl: DeclarationId) -> bool {
        let DeclarationKind::GenericParam(GenericParamData::Type { bounds, .. }) = &self.declaration_data(decl).kind else { return false };
        bounds.iter().any(|b| self.bound_gives_nature(*b))
    }

    /// Is `decl` a generic parameter with a bound that resolved to nothing?
    /// What it carries is not known then.
    pub(super) fn has_unresolved_bound(&self, decl: DeclarationId) -> bool {
        let DeclarationKind::GenericParam(GenericParamData::Type { bounds, .. }) = &self.declaration_data(decl).kind else { return false };
        bounds.iter().any(|b| self.bound_resolution(*b) == PomResolution::Unresolved)
    }

    /// Is a type a carrier: a nature or a `Nature`-bounded generic, under arrays and `flip`?
    pub(super) fn is_carrier_type(&self, ty: BodyTypeId) -> bool {
        match self.type_resolution(ty) {
            PomResolution::Declaration(d) => matches!(self.declaration_data(d).kind, DeclarationKind::Nature(_)) || self.is_nature_generic(d),
            _ => false,
        }
    }

    /// Every `impl` block, in source order.
    pub(crate) fn impls_in_order(&self) -> Vec<DeclarationId> {
        (0..self.declaration_count()).map(|i| DeclarationId(i as u32)).filter(|id| matches!(self.declaration_data(*id).kind, DeclarationKind::Impl(_))).collect()
    }

    /// The `impl` blocks whose self type names `target`, in source order, read from the design's
    /// [`ImplementationIndex`](crate::pom::ImplementationIndex): asked only once resolution has finished.
    pub(crate) fn impls_of(&self, target: DeclarationId) -> Vec<DeclarationId> {
        self.implementations().of(target).to_vec()
    }

    /// The `impl` blocks whose self type names `target`, in source order, found by a scan of every declaration: what
    /// resolution asks while it still writes the self types, before the index of [`Design::impls_of`] may be built.
    pub(crate) fn impls_while_resolving(&self, target: DeclarationId) -> Vec<DeclarationId> {
        (0..self.declaration_count())
            .map(|i| DeclarationId(i as u32))
            .filter(|id| match &self.declaration_data(*id).kind {
                DeclarationKind::Impl(i) => self.type_resolution(i.self_value_type) == PomResolution::Declaration(target),
                _ => false,
            })
            .collect()
    }

    /// Whether `nature` is resolved: some `impl Resolve<X, V> for nature` exists (§4 rule 8), the
    /// one fact that tells a one-driver discrete nature from a resolved one.
    pub(crate) fn is_resolved_nature(&self, nature: DeclarationId) -> bool {
        self.implements_resolve(self.impls_of(nature))
    }

    /// [`Design::is_resolved_nature`] while resolution still writes the self types: the impls found by a scan.
    pub(crate) fn is_resolved_nature_while_resolving(&self, nature: DeclarationId) -> bool {
        self.implements_resolve(self.impls_while_resolving(nature))
    }

    /// Whether one of `impls` is an `impl Resolve<X, V> for ..` block.
    fn implements_resolve(&self, impls: Vec<DeclarationId>) -> bool {
        self.capability_count(&impls, LanguageItem::Resolve) > 0
    }

    /// How many of `impls` are `impl <item><..> for ..` blocks of the language item `item`.
    fn capability_count(&self, impls: &[DeclarationId], item: LanguageItem) -> usize {
        impls
            .iter()
            .filter(|decl| match &self.declaration_data(**decl).kind {
                DeclarationKind::Impl(data) => data.trait_.and_then(|path| self.path_node(path).segments.last().map(|segment| segment.resolution)).is_some_and(|res| self.language_items().names(res, item)),
                _ => false,
            })
            .count()
    }

    /// The kind of `nature`, once resolution has finished: the kind its fields gave, or for a nature with no body the kind its impls give.
    pub fn nature_kind(&self, nature: DeclarationId) -> NatureKind {
        self.nature_kind_of_impls(nature, self.impls_of(nature))
    }

    /// [`Design::nature_kind`] while resolution still writes the self types: the impls found by a scan.
    pub(crate) fn nature_kind_while_resolving(&self, nature: DeclarationId) -> NatureKind {
        self.nature_kind_of_impls(nature, self.impls_while_resolving(nature))
    }

    /// The kind `nature` has, reading `impls` when it was declared with no body (§4 rule 2): one `Discrete<V>` is discrete, one
    /// `Potential<Q>` is signal-flow and with one `Flow<Q>` conservative; both kinds, neither, two of one, or a `Flow` alone are invalid.
    fn nature_kind_of_impls(&self, nature: DeclarationId, impls: Vec<DeclarationId>) -> NatureKind {
        let DeclarationKind::Nature(data) = &self.declaration_data(nature).kind else { return NatureKind::Invalid };
        if data.kind != NatureKind::ByCapability {
            return data.kind;
        }
        let counts = (
            self.capability_count(&impls, LanguageItem::DiscreteCapability),
            self.capability_count(&impls, LanguageItem::PotentialCapability),
            self.capability_count(&impls, LanguageItem::FlowCapability),
        );
        match counts {
            (1, 0, 0) => NatureKind::Discrete,
            (0, 1, 0) => NatureKind::SignalFlow,
            (0, 1, 1) => NatureKind::Conservative,
            _ => NatureKind::Invalid,
        }
    }
}

/// What an access call's callee decided.
enum Probed {
    /// A probe: the callee names this.
    Probe(PathId, PomResolution),
    /// The first argument's declared nature declares no such access: the
    /// callee stays unresolved and the call is no probe (`E0206`).
    WrongNature(PathId),
}

/// Classifies the paths, calls and structs of one resolved design.
pub(super) struct Classifier<'design> {
    design: &'design Design,
}

impl<'design> Classifier<'design> {
    /// A classifier over `design`.
    pub(super) fn new(design: &'design Design) -> Self {
        Self { design }
    }

    /// The quantities that declare each access name (`v`, `i`, ..), in source order.
    pub(super) fn access_table(&self) -> BTreeMap<String, Vec<DeclarationId>> {
        let mut table: BTreeMap<String, Vec<DeclarationId>> = BTreeMap::new();
        for i in 0..self.design.declaration_count() {
            let id = DeclarationId(i as u32);
            let DeclarationKind::Quantity(q) = &self.design.declaration_data(id).kind else { continue };
            let Some(access) = q.attributes.iter().find(|a| a.name.text == "access") else { continue };
            let BodyExpressionKind::Path(p) = &self.design.expression_node(access.value).kind else { continue };
            if let [one] = self.design.path_node(*p).segments.as_slice() {
                table.entry(one.name.text.clone()).or_default().push(id);
            }
        }
        table
    }

    /// Classify a design whose names are resolved.
    pub(super) fn run(&self) -> Classified {
        let bundles = self.bundle_structs();
        let mut out = Classified::default();
        for i in 0..self.design.declaration_count() {
            let id = DeclarationId(i as u32);
            match &self.design.declaration_data(id).kind {
                DeclarationKind::Port(_) => out.port_kinds.push((id, self.port_kind(id, &bundles))),
                DeclarationKind::Struct(_) => out.bundles.push((id, bundles.contains(&id))),
                DeclarationKind::Alias(data) => {
                    // a target that is no module, or a chain that depends on itself, was reported by name resolution
                    if let Some(module) = self.design.alias_module(id) {
                        let links = self.param_block(module, data.bindings.as_deref().unwrap_or(&[]), id, &mut out);
                        out.alias_bindings.push((id, links));
                    }
                }
                _ => {}
            }
        }
        let templates = self.struct_expressions(&bundles, &mut out);
        self.struct_patterns(&mut out);
        self.call_expressions(&templates, &self.access_table(), &mut out);
        out
    }


    /// The structs with a carrier field, directly or through a bundle field: the
    /// least fixpoint, so a cycle of structs ends and a carrier anywhere on it
    /// makes every member a bundle.
    fn bundle_structs(&self) -> BTreeSet<DeclarationId> {
        let structs: Vec<DeclarationId> = (0..self.design.declaration_count()).map(|i| DeclarationId(i as u32)).filter(|d| matches!(self.design.declaration_data(*d).kind, DeclarationKind::Struct(_))).collect();
        let mut bundles = BTreeSet::new();
        loop {
            let before = bundles.len();
            for s in &structs {
                if bundles.contains(s) {
                    continue;
                }
                let has_carrier = self.design.declaration_data(*s).children.iter().filter_map(|c| self.design.declared_type(*c)).any(|ty| {
                    self.design.is_carrier_type(ty) || matches!(self.design.type_resolution(ty), PomResolution::Declaration(d) if bundles.contains(&d))
                });
                if has_carrier {
                    bundles.insert(*s);
                }
            }
            if bundles.len() == before {
                return bundles;
            }
        }
    }


    /// The kind of one port: carrier, bundle, value input or unknown.
    fn port_kind(&self, port: DeclarationId, bundles: &BTreeSet<DeclarationId>) -> PortKind {
        let Some(ty) = self.design.declared_type(port) else { return PortKind::Unknown };
        if self.design.is_carrier_type(ty) {
            return PortKind::Carrier;
        }
        match self.design.type_resolution(ty) {
            PomResolution::Declaration(d) if bundles.contains(&d) => PortKind::Bundle,
            PomResolution::Declaration(d) if self.design.has_unresolved_bound(d) => PortKind::Unknown,
            PomResolution::Declaration(_) | PomResolution::Builtin(_) => PortKind::ValueInput,
            PomResolution::Unresolved | PomResolution::Deferred(_) => match &self.design.type_node(self.design.peel_type(ty)).kind {
                // Tuples of values are values; `_` and a missing name tell nothing.
                BodyTypeKind::Tuple(_) => PortKind::ValueInput,
                _ => PortKind::Unknown,
            },
        }
    }


    // ---- `Name { .. }` expressions ----------------------------------------------------------------

    /// What the path of an expression names, last segment.
    fn path_resolution(&self, expr: BodyExpressionId) -> PomResolution {
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Path(p) => self.design.path_node(*p).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution),
            BodyExpressionKind::Parenthesized(inner) => self.path_resolution(*inner),
            _ => PomResolution::Unresolved,
        }
    }


    /// The first declaration of kind `want` named `name` among the children of
    /// `owner`, entering generation.
    fn child_named(&self, owner: DeclarationId, name: &str, want: fn(&DeclarationKind) -> bool) -> Option<DeclarationId> {
        for c in &self.design.declaration_data(owner).children {
            let d = self.design.declaration_data(*c);
            if want(&d.kind) && d.name.as_ref().is_some_and(|n| n.text == name) {
                return Some(*c);
            }
            if matches!(d.kind, DeclarationKind::Generation(_)) {
                if let Some(found) = self.child_named(*c, name, want) {
                    return Some(found);
                }
            }
        }
        None
    }


    /// The diagnostic `code` for a name written for something `owner` does not
    /// have: a port, a param, a field or a function parameter.
    fn missing_binding(&self, code: &'static str, owner: DeclarationId, what: &str, name: &Name, from: DeclarationId) -> (FileId, Diagnostic) {
        let owner_name = self.design.declaration_data(owner).name.as_ref().map_or("", |n| n.text.as_str());
        let message = format!("no {what} `{}` in `{owner_name}`", name.text);
        (self.design.declaration_data(from).file, Diagnostic::new(code, message, name.span, "not found"))
    }


    /// The diagnostic for a name that an earlier entry of the same list already bound.
    fn repeated_binding(&self, code: &'static str, what: &str, name: &Name, from: DeclarationId) -> (FileId, Diagnostic) {
        let message = format!("{what} `{}` is given twice", name.text);
        (self.design.declaration_data(from).file, Diagnostic::new(code, message, name.span, "repeated"))
    }


    /// Is a declaration's type written `Option<..>`, the enum of `std/option.msl` (§3.2.7)?
    fn is_written_option(&self, decl: DeclarationId) -> bool {
        let Some(ty) = self.design.declared_type(decl) else { return false };
        match &self.design.type_node(ty).kind {
            BodyTypeKind::Path(p) => self.design.path_node(*p).segments.last().is_some_and(|s| self.design.language_items().names(s.resolution, LanguageItem::Option)),
            _ => false,
        }
    }


    /// The declarations whose position a call counts by: the ports of a module,
    /// the parameters of a function, in order.
    fn positional_slots(&self, owner: DeclarationId) -> Vec<DeclarationId> {
        let want: fn(&DeclarationKind) -> bool = if matches!(self.design.declaration_data(owner).kind, DeclarationKind::Module(_)) { Self::is_port } else { Self::is_fn_param };
        self.design.declaration_data(owner).children.iter().copied().filter(|c| want(&self.design.declaration_data(*c).kind)).collect()
    }


    /// Is the declaration kind a module parameter?
    fn is_param(k: &DeclarationKind) -> bool {
        matches!(k, DeclarationKind::Param(_))
    }


    /// Is the declaration kind a port?
    fn is_port(k: &DeclarationKind) -> bool {
        matches!(k, DeclarationKind::Port(_))
    }


    /// Is the declaration kind a field?
    fn is_field(k: &DeclarationKind) -> bool {
        matches!(k, DeclarationKind::Field(_))
    }


    /// Is the declaration kind a function parameter?
    fn is_fn_param(k: &DeclarationKind) -> bool {
        matches!(k, DeclarationKind::FnParam(_))
    }


    /// Classify every struct expression; the answers by expression, for the call pass.
    fn struct_expressions(&self, bundles: &BTreeSet<DeclarationId>, out: &mut Classified) -> BTreeMap<BodyExpressionId, StructClass> {
        let mut classes = BTreeMap::new();
        for i in 0..self.design.expression_count() {
            let expr = BodyExpressionId(i as u32);
            let BodyExpressionKind::Struct { path, fields, .. } = &self.design.expression_node(expr).kind else { continue };
            let res = self.design.path_node(*path).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution);
            let PomResolution::Declaration(written) = res else {
                out.structs.push(StructFacts { expression: expr, class: StructClass::Unclassified, fields: Vec::new() });
                continue;
            };
            // `Alias { .. }` is a template of the alias's module (§8.6.9): its fields name the module's params
            let target = match &self.design.declaration_data(written).kind {
                DeclarationKind::Alias(_) => self.design.alias_module(written).unwrap_or(written),
                _ => written,
            };
            let (class, want): (StructClass, fn(&DeclarationKind) -> bool) = match &self.design.declaration_data(target).kind {
                DeclarationKind::Module(_) => (StructClass::Template(target), Self::is_param),
                DeclarationKind::Struct(_) if bundles.contains(&target) => (StructClass::BundleLiteral, Self::is_field),
                DeclarationKind::Struct(_) | DeclarationKind::Variant(_) => (StructClass::StructLiteral, Self::is_field),
                _ => (StructClass::Unclassified, Self::is_field),
            };
            let from = self.design.expression_node(expr).owner;
            let mut named: Vec<(usize, PomResolution)> = Vec::new();
            let mut seen: Vec<&str> = Vec::new();
            for (k, f) in fields.iter().enumerate() {
                let found = self.child_named(target, &f.name.text, want);
                let repeated = seen.contains(&f.name.text.as_str());
                seen.push(&f.name.text);
                match (found, class) {
                    (Some(_), StructClass::Template(_)) if repeated => out.diagnostics.push(self.repeated_binding("E0320", "param", &f.name, from)),
                    (Some(_), StructClass::BundleLiteral) if repeated => out.diagnostics.push(self.repeated_binding("E0263", "field", &f.name, from)),
                    (Some(d), _) => named.push((k, PomResolution::Declaration(d))),
                    (None, StructClass::Template(_)) => out.diagnostics.push(self.missing_binding("E0320", target, "param", &f.name, from)),
                    (None, StructClass::BundleLiteral) => out.diagnostics.push(self.missing_binding("E0263", target, "field", &f.name, from)),
                    (None, StructClass::Unclassified) => {}
                    // A field a struct literal names that the type lacks (§1.3.3).
                    (None, _) => out.diagnostics.push(self.missing_binding("E0186", target, "field", &f.name, from)),
                }
            }
            classes.insert(expr, class);
            out.structs.push(StructFacts { expression: expr, class, fields: named });
        }
        classes
    }


    /// The fields a struct pattern names: each links to the field of the struct or
    /// variant its path names; one that does not exist is `E0186`, as in a literal (§1.3.3).
    fn struct_patterns(&self, out: &mut Classified) {
        for i in 0..self.design.pattern_count() {
            let id = PatternId(i as u32);
            let node = self.design.pattern_node(id);
            let BodyPatternKind::Struct { path, fields, .. } = &node.kind else { continue };
            let PomResolution::Declaration(target) = self.design.path_node(*path).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution) else { continue };
            if !matches!(self.design.declaration_data(target).kind, DeclarationKind::Struct(_) | DeclarationKind::Variant(_)) {
                continue;
            }
            for (k, f) in fields.iter().enumerate() {
                match self.child_named(target, &f.name.text, Self::is_field) {
                    Some(d) => out.pattern_fields.push((id, k, PomResolution::Declaration(d))),
                    None => out.diagnostics.push(self.missing_binding("E0186", target, "field", &f.name, node.owner)),
                }
            }
        }
    }


    // ---- calls and instances ----------------------------------------------------------------------

    /// The nearest module around a declaration; a behavior block belongs to the
    /// module it is bound to.
    fn enclosing_module(&self, mut at: DeclarationId) -> Option<DeclarationId> {
        loop {
            let data = self.design.declaration_data(at);
            match &data.kind {
                DeclarationKind::Module(_) => return Some(at),
                DeclarationKind::Behavior(b) => return b.module,
                _ => at = data.parent?,
            }
        }
    }


    /// Is `generic` a generic parameter with an `Fn(..)` bound?
    fn is_fn_bounded(&self, generic: DeclarationId) -> bool {
        let DeclarationKind::GenericParam(GenericParamData::Type { bounds, .. }) = &self.design.declaration_data(generic).kind else { return false };
        bounds.iter().any(|b| matches!(self.design.bound_resolution(*b), PomResolution::Builtin(t) if t.role() == BuiltinRole::FnBound))
    }


    /// A call written through the value `value` (a param, value input, constant
    /// or template binding): an instance when the value is a template.
    fn through_value(&self, value: DeclarationId, templates: &BTreeMap<BodyExpressionId, StructClass>) -> CallClass {
        if let DeclarationKind::Binding(_) = &self.design.declaration_data(value).kind {
            // A body `let` whose value is a template: written in place, or held by another holder (§8.4.1, §8.4.4).
            let template = self.let_template(value, templates, 0);
            return match template {
                Some(m) => CallClass::Instance { module: Some(m), via: Some(value) },
                None => CallClass::Function,
            };
        }
        let Some(ty) = self.design.declared_type(value) else { return CallClass::Function };
        match self.design.type_node(ty).kind {
            BodyTypeKind::Path(p) => match self.design.path_node(p).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(t)) if matches!(self.design.declaration_data(t).kind, DeclarationKind::Module(_)) => CallClass::Instance { module: Some(t), via: Some(value) },
                Some(PomResolution::Declaration(t)) if self.is_fn_bounded(t) => CallClass::Instance { module: None, via: Some(value) },
                _ => CallClass::Function,
            },
            _ => CallClass::Function,
        }
    }


    /// The module of the template the body `let` name `binding` is bound to, `None` for any other `let` (a placement names an
    /// instance, not a template). A chain of `let`s deeper than 64 names none.
    fn let_template(&self, binding: DeclarationId, templates: &BTreeMap<BodyExpressionId, StructClass>, depth: usize) -> Option<DeclarationId> {
        let parent = self.design.declaration_data(binding).parent?;
        let DeclarationKind::Let(data) = &self.design.declaration_data(parent).kind else { return None };
        self.template_module(data.value, templates, depth + 1)
    }


    /// The module of the template `expr` is: one written in place (`Cell { .. }`), a module's bare name (`Cell`, the template
    /// `Cell {}`, §8.4.1 amendment), a `const`, a param or a value input of module type, a `let` bound to one, or the result of a
    /// function that returns a module type; `None` for any other expression.
    fn template_module(&self, expr: BodyExpressionId, templates: &BTreeMap<BodyExpressionId, StructClass>, depth: usize) -> Option<DeclarationId> {
        if depth > 64 {
            return None;
        }
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.template_module(*inner, templates, depth),
            BodyExpressionKind::Struct { .. } => match templates.get(&expr) {
                Some(StructClass::Template(m)) => Some(*m),
                _ => None,
            },
            BodyExpressionKind::Path(_) => match self.path_resolution(expr) {
                PomResolution::Declaration(d) => match &self.design.declaration_data(d).kind {
                    DeclarationKind::Module(_) => Some(d),
                    // an alias's bare name is the template `Alias {}` of its module (§8.6.9)
                    DeclarationKind::Alias(_) => self.design.alias_module(d),
                    DeclarationKind::Binding(_) => self.let_template(d, templates, depth),
                    DeclarationKind::Param(_) | DeclarationKind::Port(_) | DeclarationKind::Const(_) => match self.design.type_resolution(self.design.declared_type(d)?) {
                        PomResolution::Declaration(m) if matches!(self.design.declaration_data(m).kind, DeclarationKind::Module(_)) => Some(m),
                        _ => None,
                    },
                    _ => None,
                },
                _ => None,
            },
            BodyExpressionKind::Call { callee, .. } => match self.path_resolution(*callee) {
                PomResolution::Declaration(f) => match &self.design.declaration_data(f).kind {
                    DeclarationKind::Fn(data) => match self.design.type_resolution(data.return_type?) {
                        PomResolution::Declaration(m) if matches!(self.design.declaration_data(m).kind, DeclarationKind::Module(_)) => Some(m),
                        _ => None,
                    },
                    _ => None,
                },
                _ => None,
            },
            // a choice of templates of one module (§8.4.6: folded at elaboration; the checker refuses one the run makes, `E0362`)
            BodyExpressionKind::If { then, else_, .. } => {
                let chosen = self.block_template(then, templates, depth + 1)?;
                (self.template_module((*else_)?, templates, depth + 1)? == chosen).then_some(chosen)
            }
            BodyExpressionKind::Match { arms, .. } => {
                let mut modules = arms.iter().map(|arm| self.template_module(arm.body, templates, depth + 1));
                let chosen = modules.next()??;
                modules.all(|module| module == Some(chosen)).then_some(chosen)
            }
            BodyExpressionKind::Block(block) => self.block_template(block, templates, depth + 1),
            // one element of an array of templates of one module (§8.4.1, GAPS L88)
            BodyExpressionKind::Index { expression: array, .. } => self.array_template(*array, templates, depth + 1),
            _ => None,
        }
    }


    /// The module every element of the array `expr` is a template of: an array written out, a repeated element, a `let` or a `const`
    /// holding one, or a name declared with the array type `[M; N]` of a module `M`; `None` for any other expression or elements
    /// of two modules.
    fn array_template(&self, expr: BodyExpressionId, templates: &BTreeMap<BodyExpressionId, StructClass>, depth: usize) -> Option<DeclarationId> {
        if depth > 64 {
            return None;
        }
        let element_type = |ty: BodyTypeId| match self.design.type_node(ty).kind {
            BodyTypeKind::Array { element: elem, .. } => match self.design.type_resolution(elem) {
                PomResolution::Declaration(m) if matches!(self.design.declaration_data(m).kind, DeclarationKind::Module(_)) => Some(m),
                _ => None,
            },
            _ => None,
        };
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.array_template(*inner, templates, depth),
            BodyExpressionKind::Array(items) => {
                let mut modules = items.iter().map(|item| self.template_module(*item, templates, depth + 1));
                let chosen = modules.next()??;
                modules.all(|module| module == Some(chosen)).then_some(chosen)
            }
            BodyExpressionKind::ArrayRepeat { element: elem, .. } => self.template_module(*elem, templates, depth + 1),
            BodyExpressionKind::Path(_) => match self.path_resolution(expr) {
                PomResolution::Declaration(d) => match &self.design.declaration_data(d).kind {
                    DeclarationKind::Binding(_) => {
                        let parent = self.design.declaration_data(d).parent?;
                        let DeclarationKind::Let(data) = &self.design.declaration_data(parent).kind else { return None };
                        self.array_template(data.value, templates, depth + 1)
                    }
                    DeclarationKind::Const(data) => data.value.and_then(|value| self.array_template(value, templates, depth + 1)).or_else(|| element_type(data.value_type)),
                    DeclarationKind::Param(_) | DeclarationKind::Port(_) => element_type(self.design.declared_type(d)?),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        }
    }


    /// The module of the template the block `block` results in: its last statement, an expression with no `;`.
    fn block_template(&self, block: &super::super::body::BlockNode, templates: &BTreeMap<BodyExpressionId, StructClass>, depth: usize) -> Option<DeclarationId> {
        match &self.design.statement_node(*block.statements.last()?).kind {
            BodyStatementKind::Expression { expression: expr, semi: false } => self.template_module(*expr, templates, depth),
            _ => None,
        }
    }


    /// The class of a call by what its callee is, and the declaration whose
    /// parameters its named arguments name.
    fn callee_class(&self, callee: BodyExpressionId, templates: &BTreeMap<BodyExpressionId, StructClass>) -> (CallClass, Option<DeclarationId>) {
        match &self.design.expression_node(callee).kind {
            BodyExpressionKind::Parenthesized(inner) => self.callee_class(*inner, templates),
            BodyExpressionKind::Path(_) => match self.path_resolution(callee) {
                PomResolution::Declaration(d) => match &self.design.declaration_data(d).kind {
                    // a placement through an alias places the alias's module (§8.6.6); its head stays the alias as written
                    DeclarationKind::Alias(_) => match self.design.alias_module(d) {
                        Some(module) => (CallClass::Instance { module: Some(module), via: None }, Some(module)),
                        None => (CallClass::Function, None),
                    },
                    // an `extern "intrinsic"` module (`ddt`, `cross`): the simulator provides its body, so the placement
                    // places no module of the design; its ports name the arguments
                    DeclarationKind::Module(m) if m.is_intrinsic() => (CallClass::Instance { module: None, via: None }, Some(d)),
                    DeclarationKind::Module(_) => (CallClass::Instance { module: Some(d), via: None }, Some(d)),
                    DeclarationKind::Fn(_) => (CallClass::Function, Some(d)),
                    DeclarationKind::Param(_) | DeclarationKind::Port(_) | DeclarationKind::Const(_) | DeclarationKind::FnParam(_) | DeclarationKind::Binding(_) => {
                        let class = self.through_value(d, templates);
                        let module = match class {
                            CallClass::Instance { module, .. } => module,
                            _ => None,
                        };
                        (class, module)
                    }
                    _ => (CallClass::Function, None),
                },
                _ => (CallClass::Function, None),
            },
            // `Name { .. }(connections)`: the template written in place.
            BodyExpressionKind::Struct { .. } => match templates.get(&callee) {
                Some(StructClass::Template(m)) => (CallClass::Instance { module: Some(*m), via: Some(*m) }, Some(*m)),
                _ => (CallClass::Function, None),
            },
            // `pick(..)(connections)`: a function that returns a module type.
            BodyExpressionKind::Call { callee: inner, .. } => match self.path_resolution(*inner) {
                PomResolution::Declaration(f) => match &self.design.declaration_data(f).kind {
                    DeclarationKind::Fn(data) => {
                        let module = data.return_type.and_then(|r| match self.design.type_resolution(r) {
                            PomResolution::Declaration(m) if matches!(self.design.declaration_data(m).kind, DeclarationKind::Module(_)) => Some(m),
                            _ => None,
                        });
                        match module {
                            Some(m) => (CallClass::Instance { module: Some(m), via: Some(f) }, Some(m)),
                            None => (CallClass::Function, None),
                        }
                    }
                    _ => (CallClass::Function, None),
                },
                _ => (CallClass::Function, None),
            },
            // `(if c { R { .. } } else { R { .. } })(connections)`, `(match ..)(..)`, `({ .. })(..)`: a choice of templates of one module
            // written as the head (§8.4.6), placed through no declaration; any other expression is a value called by its type
            BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::Block(_) | BodyExpressionKind::Index { .. } => match self.template_module(callee, templates, 0) {
                Some(m) => (CallClass::Instance { module: Some(m), via: None }, Some(m)),
                None => (CallClass::Function, None),
            },
            _ => (CallClass::Function, None),
        }
    }


    /// The nature of an expression read from a declaration: a path to something
    /// with a declared type, through indexes and parentheses.
    fn nature_of_expression(&self, mut expr: BodyExpressionId) -> Option<DeclarationId> {
        loop {
            match &self.design.expression_node(expr).kind {
                BodyExpressionKind::Parenthesized(inner) | BodyExpressionKind::Index { expression: inner, .. } => expr = *inner,
                BodyExpressionKind::Path(_) => {
                    let PomResolution::Declaration(d) = self.path_resolution(expr) else { return None };
                    return self.design.nature_of(self.design.declared_type(d)?);
                }
                _ => return None,
            }
        }
    }


    /// A call of a probe (`potential`, `flow`, or a function whose body is one call of a probe over its parameters, as
    /// `v` and `i` are, §14.1), or of the access name of a quantity of a nature written with fields: what this call decides
    /// about the callee. A declaration in scope with that name already resolved the path and wins, but the access name of
    /// the first argument's nature, written with fields, names its quantity before a probe function of the prelude. An
    /// access never falls back to a quantity of another nature.
    fn probe_callee(&self, callee: BodyExpressionId, first: Option<BodyExpressionId>, access: &BTreeMap<String, Vec<DeclarationId>>) -> Option<Probed> {
        let BodyExpressionKind::Path(path) = &self.design.expression_node(callee).kind else { return None };
        let node = self.design.path_node(*path);
        let [segment] = node.segments.as_slice() else { return None };
        match segment.resolution {
            resolution if self.design.names_written_probe(resolution) => {
                let nature = first.and_then(|e| self.nature_of_expression(e));
                let by_nature = nature.and_then(|n| access.get(&segment.name.text)?.iter().copied().find(|q| self.design.declaration_data(*q).parent == Some(n)));
                Some(Probed::Probe(*path, by_nature.map_or(resolution, PomResolution::Declaration)))
            }
            resolution if self.design.names_probe(resolution) => Some(Probed::Probe(*path, segment.resolution)),
            PomResolution::Unresolved if segment.arguments.is_none() => {
                let candidates = access.get(&segment.name.text)?;
                let nature = first.and_then(|e| self.nature_of_expression(e));
                let by_nature = nature.and_then(|n| candidates.iter().copied().find(|q| self.design.declaration_data(*q).parent == Some(n)));
                let res = match (by_nature, nature, candidates.as_slice()) {
                    (Some(q), _, _) => PomResolution::Declaration(q),
                    (None, Some(_), _) => return Some(Probed::WrongNature(*path)),
                    (None, None, &[q]) => PomResolution::Declaration(q),
                    _ => PomResolution::Deferred(super::super::resolution::DeferReason::AmbiguousAccess),
                };
                Some(Probed::Probe(*path, res))
            }
            _ => None,
        }
    }


    /// What the named arguments of a call name: an optional parameter (a port or a
    /// function parameter written `Option<..>`) that no earlier argument bound.
    /// Any other name is `E0140` and its slot stays unresolved (§3.2.9).
    fn named_arguments(&self, owner: DeclarationId, args: &[BodyArgument], from: DeclarationId, out: &mut Classified) -> Vec<(usize, PomResolution)> {
        let is_module = matches!(self.design.declaration_data(owner).kind, DeclarationKind::Module(_));
        let (what, want): (&str, fn(&DeclarationKind) -> bool) = if is_module { ("port", Self::is_port) } else { ("parameter", Self::is_fn_param) };
        let positional = args.iter().filter(|a| a.name.is_none()).count();
        let mut bound: Vec<DeclarationId> = self.positional_slots(owner).into_iter().take(positional).collect();
        let mut links = Vec::new();
        for (k, a) in args.iter().enumerate() {
            let Some(name) = &a.name else { continue };
            let owner_name = self.design.declaration_data(owner).name.as_ref().map_or("", |n| n.text.as_str());
            match self.child_named(owner, &name.text, want).filter(|d| self.is_written_option(*d)) {
                Some(d) if !bound.contains(&d) => {
                    bound.push(d);
                    links.push((k, PomResolution::Declaration(d)));
                }
                Some(_) => {
                    let message = format!("the {what} `{}` of `{owner_name}` is already bound", name.text);
                    out.diagnostics.push((self.design.declaration_data(from).file, Diagnostic::new("E0140", message, name.span, "already bound")));
                }
                // a name that binds no optional parameter is a field of the named variadic (§3.2.12); T116 types it
                None if self.design.named_variadic(owner).is_some() => {}
                None => {
                    let message = format!("no optional {what} `{}` in `{owner_name}`", name.text);
                    out.diagnostics.push((self.design.declaration_data(from).file, Diagnostic::new("E0140", message, name.span, "not an optional parameter")));
                }
            }
        }
        links
    }


    /// What the param block of an instance names: params of the module, each once.
    fn param_block(&self, module: DeclarationId, params: &[BodyFieldInitializer], from: DeclarationId, out: &mut Classified) -> Vec<(usize, PomResolution)> {
        let mut links = Vec::new();
        for (k, f) in params.iter().enumerate() {
            match self.child_named(module, &f.name.text, Self::is_param) {
                Some(_) if params[..k].iter().any(|e| e.name.text == f.name.text) => out.diagnostics.push(self.repeated_binding("E0320", "param", &f.name, from)),
                Some(d) => links.push((k, PomResolution::Declaration(d))),
                None => out.diagnostics.push(self.missing_binding("E0320", module, "param", &f.name, from)),
            }
        }
        links
    }


    /// The nature of the first argument of the call `node`, when it names a declared node.
    fn arguments_first_nature(&self, node: &super::super::body::ExpressionNode) -> Option<DeclarationId> {
        let BodyExpressionKind::Call { arguments: args, .. } = &node.kind else { return None };
        self.nature_of_expression(args.first()?.value)
    }


    /// The left-hand sides of the contributions of the design: the calls a `+>` writes to.
    fn contribution_targets(&self) -> BTreeSet<BodyExpressionId> {
        (0..self.design.statement_count())
            .filter_map(|i| match &self.design.statement_node(crate::pom::BodyStatementId(i as u32)).kind {
                BodyStatementKind::Contribution { left: lhs, .. } => Some(*lhs),
                _ => None,
            })
            .collect()
    }


    /// Whether the nature `nature` declares a `flow` quantity.
    fn declares_flow(&self, nature: DeclarationId) -> bool {
        self.design.declaration_data(nature).children.iter().any(|c| matches!(&self.design.declaration_data(*c).kind, DeclarationKind::Quantity(q) if q.role == QuantityRole::Flow))
    }


    /// Whether the access `name` is that of a flow quantity of some nature.
    fn is_flow_access(&self, access: &BTreeMap<String, Vec<DeclarationId>>, name: &str) -> bool {
        access.get(name).is_some_and(|quantities| quantities.iter().any(|q| matches!(&self.design.declaration_data(*q).kind, DeclarationKind::Quantity(data) if data.role == QuantityRole::Flow)))
    }


    /// Classify every call expression: its class, the names its arguments and param bindings give, and its instance index.
    fn call_expressions(&self, templates: &BTreeMap<BodyExpressionId, StructClass>, access: &BTreeMap<String, Vec<DeclarationId>>, out: &mut Classified) {
        let targets = self.contribution_targets();
        for i in 0..self.design.expression_count() {
            let expr = BodyExpressionId(i as u32);
            let node = self.design.expression_node(expr);
            let BodyExpressionKind::Call { callee, arguments: args, params, .. } = &node.kind else { continue };
            match self.probe_callee(*callee, args.first().map(|a| a.value), access) {
                Some(Probed::Probe(path, res)) => {
                    out.segments.push((path, 0, res));
                    out.calls.push(CallFacts { expression: expr, class: CallClass::Probe, arguments: Vec::new(), params: Vec::new() });
                    continue;
                }
                Some(Probed::WrongNature(path)) => {
                    let segment = &self.design.path_node(path).segments[0];
                    // §11 rule 11, RN-08 AC 4: a flow access written as the target of a contribution to a
                    // node of a nature without `flow` is a flow contribution (`E0413`); read, or any other
                    // access the nature lacks, it is a probe of something it does not declare (`E0206`).
                    let first_nature = self.arguments_first_nature(node);
                    let flow_contribution = targets.contains(&expr) && self.is_flow_access(access, &segment.name.text) && first_nature.is_some_and(|n| !self.declares_flow(n));
                    let diagnostic = if flow_contribution {
                        let message = format!("a flow contribution needs a nature with a `flow`: the nature of the first argument declares none, so `{}` cannot be contributed to it (§11 rule 11)", segment.name.text);
                        Diagnostic::new("E0413", message, segment.name.span, "no flow on this nature")
                    } else {
                        let message = format!("the nature of the first argument declares no access `{}`", segment.name.text);
                        Diagnostic::new("E0206", message, segment.name.span, "not an access of that nature")
                    };
                    out.diagnostics.push((self.design.declaration_data(node.owner).file, diagnostic));
                    out.calls.push(CallFacts { expression: expr, class: CallClass::Function, arguments: Vec::new(), params: Vec::new() });
                    continue;
                }
                None => {}
            }
            let (class, target) = self.callee_class(*callee, templates);
            let from = node.owner;
            let facts = match target.map(|t| (t, &self.design.declaration_data(t).kind)) {
                Some((module, DeclarationKind::Module(_))) => CallFacts {
                    expression: expr,
                    class,
                    arguments: self.named_arguments(module, args, from, out),
                    params: self.param_block(module, params.as_deref().unwrap_or(&[]), from, out),
                },
                Some((func, DeclarationKind::Fn(_))) => CallFacts { expression: expr, class, arguments: self.named_arguments(func, args, from, out), params: Vec::new() },
                _ => CallFacts { expression: expr, class, arguments: Vec::new(), params: Vec::new() },
            };
            if matches!(class, CallClass::Instance { .. }) {
                if let Some(module) = self.enclosing_module(node.owner) {
                    out.instances.push((module, expr));
                }
            }
            out.calls.push(facts);
        }
    }
}
