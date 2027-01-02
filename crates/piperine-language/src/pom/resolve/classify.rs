//! Stage 6: classification. Reads the resolved paths and fills the
//! classification slots: the kind of each port, the bundle flag of each
//! struct, the class of each call and of each `Name { .. }` expression, the
//! names of arguments and fields, and each module's instance index. The
//! helpers on [`Design`] (`declared_type`, `nature_of`) are plain reads of the
//! resolved tree, shared with the reflection handles.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use super::named_children::NamedChildren;

use super::super::body::{BodyArgument, BodyExpressionKind, BodyFieldInitializer, BodyPatternKind, BodyTypeKind};
use super::super::declaration::{BindingOrigin, DeclarationKind, FnParamData, GenerationData, GenericParamData, Name};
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

    /// The nearest module around a declaration; a behavior block belongs to the
    /// module it is bound to.
    pub(crate) fn enclosing_module(&self, mut at: DeclarationId) -> Option<DeclarationId> {
        loop {
            let data = self.declaration_data(at);
            match &data.kind {
                DeclarationKind::Module(_) => return Some(at),
                DeclarationKind::Behavior(b) => return b.module,
                _ => at = data.parent?,
            }
        }
    }

    /// The param block `fields` of a placement of `module` written in `from`, each name linked to the param it names, with the
    /// diagnostics of the names that name none or repeat (`E0320`). For a placement the type of its head decides, whose block
    /// the POM links to nothing.
    pub(crate) fn linked_params(&self, module: DeclarationId, fields: &[BodyFieldInitializer], from: DeclarationId) -> (Vec<BodyFieldInitializer>, Vec<(FileId, Diagnostic)>) {
        let mut diagnostics = Vec::new();
        let mut linked = fields.to_vec();
        for (at, resolution) in Classifier::new(self).param_block(module, fields, from, &mut diagnostics) {
            linked[at].resolution = resolution;
        }
        (linked, diagnostics)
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
            BodyTypeKind::Path(p) => match self.path_node(*p).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution) {
                // an alias stands in a type position only as the head of an `impl` (§8.6.11), where it is its module: the walk
                // is derived here, the path stays linked to the alias
                PomResolution::Declaration(alias) if matches!(self.declaration_data(alias).kind, DeclarationKind::Alias(_)) => PomResolution::Declaration(self.alias_module(alias).unwrap_or(alias)),
                resolution => resolution,
            },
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

    /// The `impl Resolve<X, V> for ..` blocks of `nature`, whatever arguments of it each is written for.
    pub(crate) fn resolve_impls_of(&self, nature: DeclarationId) -> Vec<DeclarationId> {
        self.impls_of(nature).into_iter().filter(|implementation| self.capability_count(std::slice::from_ref(implementation), LanguageItem::Resolve) > 0).collect()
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

    /// The kind of `nature`, once resolution has finished: the kind its impls give.
    pub fn nature_kind(&self, nature: DeclarationId) -> NatureKind {
        self.nature_kind_of_impls(nature, self.impls_of(nature))
    }

    /// [`Design::nature_kind`] while resolution still writes the self types: the impls found by a scan.
    pub(crate) fn nature_kind_while_resolving(&self, nature: DeclarationId) -> NatureKind {
        self.nature_kind_of_impls(nature, self.impls_while_resolving(nature))
    }

    /// The kind `nature` has, reading its `impls` (§4 rule 1): one `Discrete<V>` is discrete, one `Potential<Q>` is
    /// signal-flow and with one `Flow<Q>` conservative; both kinds, neither, two of one, or a `Flow` alone are invalid.
    fn nature_kind_of_impls(&self, nature: DeclarationId, impls: Vec<DeclarationId>) -> NatureKind {
        if !matches!(self.declaration_data(nature).kind, DeclarationKind::Nature(_)) {
            return NatureKind::Invalid;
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

/// Classifies the paths, calls and structs of one resolved design.
pub(super) struct Classifier<'design> {
    design: &'design Design,
}

impl<'design> Classifier<'design> {
    /// A classifier over `design`.
    pub(super) fn new(design: &'design Design) -> Self {
        Self { design }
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
                        let links = self.param_block(module, data.bindings.as_deref().unwrap_or(&[]), id, &mut out.diagnostics);
                        out.alias_bindings.push((id, links));
                    }
                }
                _ => {}
            }
        }
        let templates = self.struct_expressions(&bundles, &mut out);
        self.struct_patterns(&mut out);
        self.call_expressions(&templates, &mut out);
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
            PomResolution::Declaration(_) | PomResolution::PreludeFamily { .. } | PomResolution::Ground => PortKind::ValueInput,
            PomResolution::Unresolved | PomResolution::Deferred(_) => match &self.design.type_node(self.design.peel_type(ty)).kind {
                // Tuples of values are values; `_` and a missing name tell nothing.
                BodyTypeKind::Tuple(_) => PortKind::ValueInput,
                // `t?` is `Option<t>` written short: a value that may be left out
                BodyTypeKind::Optional(_) => PortKind::ValueInput,
                _ => PortKind::Unknown,
            },
        }
    }


    // ---- `Name { .. }` expressions ----------------------------------------------------------------


    /// The names, quoted, of the children of `owner` of the kind `want`, entering generation.
    fn children_of_kind(&self, owner: DeclarationId, want: fn(&DeclarationKind) -> bool, names: &mut Vec<String>) {
        for child in &self.design.declaration_data(owner).children {
            let data = self.design.declaration_data(*child);
            if want(&data.kind) {
                names.extend(data.name.as_ref().map(|name| format!("`{}`", name.text)));
            }
            if matches!(data.kind, DeclarationKind::Generation(_)) {
                self.children_of_kind(*child, want, names);
            }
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
    fn missing_binding(&self, code: &'static str, owner: DeclarationId, (what, is_one): (&str, fn(&DeclarationKind) -> bool), name: &Name, from: DeclarationId) -> (FileId, Diagnostic) {
        let data = self.design.declaration_data(owner);
        let owner_name = data.name.as_ref().map_or("", |n| n.text.as_str());
        let message = format!("no {what} `{}` in `{owner_name}`", name.text);
        // the set is closed: the help is the set
        let mut held = Vec::new();
        self.children_of_kind(owner, is_one, &mut held);
        let help = if held.is_empty() { format!("`{owner_name}` has no {what}s") } else { format!("its {what}s are {}", held.join(", ")) };
        (self.design.declaration_data(from).file, Diagnostic::new(code, message, name.span, "not found").with_help(help))
    }


    /// The diagnostic for a name that an earlier entry of the same list already bound.
    fn repeated_binding(&self, code: &'static str, what: &str, name: &Name, from: DeclarationId) -> (FileId, Diagnostic) {
        let message = format!("{what} `{}` is given twice", name.text);
        (self.design.declaration_data(from).file, Diagnostic::new(code, message, name.span, "repeated"))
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
        // the expressions whose head names a value that may hold a template (`t { p: v }`, a template applied again,
        // P5.5): their module is known once the template the value holds is classified
        let mut applied: Vec<(BodyExpressionId, DeclarationId)> = Vec::new();
        for i in 0..self.design.expression_count() {
            let expr = BodyExpressionId(i as u32);
            let BodyExpressionKind::Struct { path, .. } = &self.design.expression_node(expr).kind else { continue };
            let res = self.design.path_node(*path).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution);
            let PomResolution::Declaration(written) = res else {
                out.structs.push(StructFacts { expression: expr, class: StructClass::Unclassified, fields: Vec::new() });
                continue;
            };
            // `Alias { .. }` is a template of the alias's module (§8.6.9): its fields name the module's params
            let target = match &self.design.declaration_data(written).kind {
                DeclarationKind::Alias(_) => self.design.alias_module(written).unwrap_or(written),
                DeclarationKind::Binding(_) | DeclarationKind::Param(_) | DeclarationKind::Const(_) => {
                    applied.push((expr, written));
                    continue;
                }
                _ => written,
            };
            self.struct_fields(expr, target, bundles, &mut classes, out);
        }
        // one applied template may be applied again, in any order of the text: until a pass classifies none
        loop {
            let waiting = applied.len();
            applied.retain(|(expr, value)| {
                let Some(module) = self.declaration_template(*value, &classes, 0) else { return true };
                self.struct_fields(*expr, module, bundles, &mut classes, out);
                false
            });
            if applied.len() == waiting {
                break;
            }
        }
        // a value that holds no template: the expression is no template
        for (expr, value) in applied {
            self.struct_fields(expr, value, bundles, &mut classes, out);
        }
        classes
    }


    /// The class of the struct expression `expr` whose head is `target`, and what each of its fields names: a param of a module,
    /// a field of a struct, variant or bundle.
    fn struct_fields(&self, expr: BodyExpressionId, target: DeclarationId, bundles: &BTreeSet<DeclarationId>, classes: &mut BTreeMap<BodyExpressionId, StructClass>, out: &mut Classified) {
        let BodyExpressionKind::Struct { fields, .. } = &self.design.expression_node(expr).kind else { return };
        let (class, want): (StructClass, fn(&DeclarationKind) -> bool) = match &self.design.declaration_data(target).kind {
            DeclarationKind::Module(_) => (StructClass::Template(target), Self::is_param),
            DeclarationKind::Struct(_) if bundles.contains(&target) => (StructClass::BundleLiteral, Self::is_field),
            DeclarationKind::Struct(_) | DeclarationKind::Variant(_) => (StructClass::StructLiteral, Self::is_field),
            _ => (StructClass::Unclassified, Self::is_field),
        };
        let from = self.design.expression_node(expr).owner;
        let mut named: Vec<(usize, PomResolution)> = Vec::new();
        let children = NamedChildren::of(self.design, target, want);
        let mut seen: HashSet<&str> = HashSet::new();
        for (k, f) in fields.iter().enumerate() {
            let found = children.get(&f.name.text);
            let repeated = !seen.insert(&f.name.text);
            match (found, class) {
                (Some(_), StructClass::Template(_)) if repeated => out.diagnostics.push(self.repeated_binding("E0320", "param", &f.name, from)),
                (Some(_), StructClass::BundleLiteral) if repeated => out.diagnostics.push(self.repeated_binding("E0263", "field", &f.name, from)),
                (Some(d), _) => named.push((k, PomResolution::Declaration(d))),
                (None, StructClass::Template(_)) => out.diagnostics.push(self.missing_binding("E0320", target, ("param", want), &f.name, from)),
                (None, StructClass::BundleLiteral) => out.diagnostics.push(self.missing_binding("E0263", target, ("field", want), &f.name, from)),
                (None, StructClass::Unclassified) => {}
                // A field a struct literal names that the type lacks (§1.3.3).
                (None, _) => out.diagnostics.push(self.missing_binding("E0186", target, ("field", want), &f.name, from)),
            }
        }
        if class == StructClass::BundleLiteral {
            self.fields_left_out(expr, target, &seen, out);
        }
        classes.insert(expr, class);
        out.structs.push(StructFacts { expression: expr, class, fields: named });
    }


    /// `E0263` at the bundle literal `expr` of `bundle` when it does not name every field of the `struct` (§7 rule 8):
    /// `named` are the field names it writes.
    fn fields_left_out(&self, expr: BodyExpressionId, bundle: DeclarationId, named: &HashSet<&str>, out: &mut Classified) {
        let left_out: Vec<String> = self
            .design
            .declaration_data(bundle)
            .children
            .iter()
            .map(|child| self.design.declaration_data(*child))
            .filter(|child| Self::is_field(&child.kind))
            .filter_map(|child| child.name.as_ref())
            .filter(|name| !named.contains(name.text.as_str()))
            .map(|name| format!("`{}`", name.text))
            .collect();
        if left_out.is_empty() {
            return;
        }
        let node = self.design.expression_node(expr);
        let bundle_name = self.design.declaration_data(bundle).name.as_ref().map_or("", |name| name.text.as_str());
        let message = format!("this bundle literal for `{bundle_name}` leaves out the field {} (§7 rule 8)", left_out.join(", "));
        out.diagnostics.push((self.design.declaration_data(node.owner).file, Diagnostic::new("E0263", message, node.span, "field left out")));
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
                    None => out.diagnostics.push(self.missing_binding("E0186", target, ("field", Self::is_field), &f.name, node.owner)),
                }
            }
        }
    }


    // ---- calls and instances ----------------------------------------------------------------------

    /// Is `generic` a generic parameter with an `Fn(..)` bound?
    fn is_fn_bounded(&self, generic: DeclarationId) -> bool {
        let DeclarationKind::GenericParam(GenericParamData::Type { bounds, .. }) = &self.design.declaration_data(generic).kind else { return false };
        bounds.iter().any(|b| self.design.language_items().names(self.design.bound_resolution(*b), LanguageItem::FnBound))
    }


    /// A call written through the value `value` (a param, value input, constant
    /// or template binding): an instance when the value is a template.
    fn through_value(&self, value: DeclarationId, templates: &BTreeMap<BodyExpressionId, StructClass>) -> CallClass {
        if let DeclarationKind::Binding(_) = &self.design.declaration_data(value).kind {
            // A body `let` whose value is a template: written in place, or held by another holder (§8.4.1, §8.4.4); or an element of the
            // array of templates a generation `for` runs over.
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


    /// The module of the template the body `let` name `binding` is bound to, or of each element the name of a generation `for` is;
    /// `None` for any other `let` (a placement names an instance, not a template). A chain of `let`s deeper than 64 names none.
    fn let_template(&self, binding: DeclarationId, templates: &BTreeMap<BodyExpressionId, StructClass>, depth: usize) -> Option<DeclarationId> {
        let (source, levels) = self.bound_source(binding)?;
        self.element_template(source, levels + 1, templates, depth + 1)
    }

    /// What the name `binding` of a module body is bound to, and at how many levels of it: the value of a `let` at none, an element
    /// of what a generation `for` runs over at one. `None` for a name inside a pattern of a `for`, and for one of a block.
    fn bound_source(&self, binding: DeclarationId) -> Option<(BodyExpressionId, usize)> {
        let declared = self.design.declaration_data(binding);
        let DeclarationKind::Binding(named) = &declared.kind else { return None };
        match &self.design.declaration_data(declared.parent?).kind {
            DeclarationKind::Let(data) if named.origin == BindingOrigin::BodyLet => Some((data.value, 0)),
            DeclarationKind::Generation(GenerationData::For { pattern, iter, .. }) => {
                matches!(self.design.pattern_node(*pattern).kind, BodyPatternKind::Identifier { binding: named, sub: None, .. } if named == binding).then_some((*iter, 1))
            }
            _ => None,
        }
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
            BodyExpressionKind::Path(_) => match self.design.resolution_named_by(expr) {
                PomResolution::Declaration(d) => self.declaration_template(d, templates, depth),
                _ => None,
            },
            BodyExpressionKind::Call { callee, .. } => match self.design.resolution_named_by(*callee) {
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
            BodyExpressionKind::Index { expression: array, .. } => self.array_template(*array, 1, templates, depth + 1),
            // a template held by a field or a part goes wherever a value goes (§8.4.1)
            BodyExpressionKind::Field { .. } => self.module_named_by(self.held_type(expr, depth)?),
            _ => None,
        }
    }

    /// The module the type `ty` names, through no array; `None` for any other type.
    fn module_named_by(&self, ty: BodyTypeId) -> Option<DeclarationId> {
        match (&self.design.type_node(ty).kind, self.design.type_resolution(ty)) {
            (BodyTypeKind::Path(_), PomResolution::Declaration(named)) if matches!(self.design.declaration_data(named).kind, DeclarationKind::Module(_)) => Some(named),
            _ => None,
        }
    }

    /// The type written for what the place `expr` holds: that of a param, a constant or a parameter, of a field of a struct, of a part
    /// of a tuple, of an element of an array, or the result of a function; a `let` holds what it is bound to. `None` when the text
    /// writes none.
    fn held_type(&self, expr: BodyExpressionId, depth: usize) -> Option<BodyTypeId> {
        if depth > 64 {
            return None;
        }
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.held_type(*inner, depth + 1),
            BodyExpressionKind::Path(_) => {
                let PomResolution::Declaration(named) = self.design.resolution_named_by(expr) else { return None };
                self.design.declared_type(named).or_else(|| match self.bound_source(named)? {
                    (source, 0) => self.held_type(source, depth + 1),
                    (sequence, _) => self.element_type(self.held_type(sequence, depth + 1)?),
                })
            }
            BodyExpressionKind::Call { callee, .. } => match self.design.resolution_named_by(*callee) {
                PomResolution::Declaration(function) => match &self.design.declaration_data(function).kind {
                    DeclarationKind::Fn(data) => data.return_type,
                    _ => None,
                },
                _ => None,
            },
            BodyExpressionKind::Index { expression, .. } => self.element_type(self.held_type(*expression, depth + 1)?),
            BodyExpressionKind::Field { expression, name, .. } => self.part_type(*expression, &name.text, depth + 1),
            _ => None,
        }
    }

    /// The type of the elements of the array type `ty`; `None` for any other type.
    fn element_type(&self, ty: BodyTypeId) -> Option<BodyTypeId> {
        match self.design.type_node(ty).kind {
            BodyTypeKind::Array { element, .. } => Some(element),
            _ => None,
        }
    }

    /// The type written for the part `name` of what `whole` holds: a part of a tuple by its position, a field of a struct by its name.
    fn part_type(&self, whole: BodyExpressionId, name: &str, depth: usize) -> Option<BodyTypeId> {
        let held = self.held_type(whole, depth);
        if let Some(BodyTypeKind::Tuple(parts)) = held.map(|ty| &self.design.type_node(ty).kind) {
            return parts.get(name.parse::<usize>().ok()?).copied();
        }
        let structure = match held.map(|ty| self.design.type_resolution(ty)) {
            Some(PomResolution::Declaration(named)) => named,
            _ => self.struct_written(whole, depth)?,
        };
        self.design.declared_type(self.child_named(structure, name, |kind| matches!(kind, DeclarationKind::Field(_)))?)
    }

    /// The struct whose value `expr` writes in place, itself or through the `let` it names; `None` for any other expression.
    fn struct_written(&self, expr: BodyExpressionId, depth: usize) -> Option<DeclarationId> {
        if depth > 64 {
            return None;
        }
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.struct_written(*inner, depth + 1),
            BodyExpressionKind::Struct { path, .. } => match self.design.path_node(*path).segments.last()?.resolution {
                PomResolution::Declaration(named) => Some(named),
                _ => None,
            },
            BodyExpressionKind::Path(_) => match self.design.resolution_named_by(expr) {
                PomResolution::Declaration(named) => match self.bound_source(named)? {
                    (source, 0) => self.struct_written(source, depth + 1),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        }
    }


    /// The module of the template a read of the declaration `named` gives: a module's or an alias's bare name, a `let`, a
    /// `const`, a param or a port of module type; `None` for any other declaration.
    fn declaration_template(&self, named: DeclarationId, templates: &BTreeMap<BodyExpressionId, StructClass>, depth: usize) -> Option<DeclarationId> {
        if depth > 64 {
            return None;
        }
        match &self.design.declaration_data(named).kind {
            DeclarationKind::Module(_) => Some(named),
            // an alias's bare name is the template `Alias {}` of its module (§8.6.9)
            DeclarationKind::Alias(_) => self.design.alias_module(named),
            DeclarationKind::Binding(_) => self.let_template(named, templates, depth),
            DeclarationKind::Param(_) | DeclarationKind::Port(_) | DeclarationKind::Const(_) => match self.design.type_resolution(self.design.declared_type(named)?) {
                PomResolution::Declaration(m) if matches!(self.design.declaration_data(m).kind, DeclarationKind::Module(_)) => Some(m),
                _ => None,
            },
            _ => None,
        }
    }


    /// The module of the elements of the type `ty` indexed at `levels` levels, `[M; N]` of a module `M` at one; `None` for any other
    /// type.
    fn array_type_template(&self, ty: BodyTypeId, levels: usize) -> Option<DeclarationId> {
        let mut element = ty;
        for _ in 0..levels {
            let BodyTypeKind::Array { element: inner, .. } = self.design.type_node(element).kind else { return None };
            element = inner;
        }
        match self.design.type_resolution(element) {
            PomResolution::Declaration(m) if matches!(self.design.declaration_data(m).kind, DeclarationKind::Module(_)) => Some(m),
            _ => None,
        }
    }

    /// The module of the template `item`, an element of an array indexed at `levels` levels, is or holds at the levels below; `item`
    /// itself at one.
    fn element_template(&self, item: BodyExpressionId, levels: usize, templates: &BTreeMap<BodyExpressionId, StructClass>, depth: usize) -> Option<DeclarationId> {
        match levels {
            1 => self.template_module(item, templates, depth),
            _ => self.array_template(item, levels - 1, templates, depth),
        }
    }

    /// The module every element of the array `expr`, indexed at `levels` levels, is a template of: an array written out, a repeated
    /// element, a `let` or a `const` holding one, the result of a function, or a name declared with the array type `[M; N]` of a
    /// module `M`; `None` for any other expression or elements of two modules.
    fn array_template(&self, expr: BodyExpressionId, levels: usize, templates: &BTreeMap<BodyExpressionId, StructClass>, depth: usize) -> Option<DeclarationId> {
        if depth > 64 {
            return None;
        }
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.array_template(*inner, levels, templates, depth),
            BodyExpressionKind::Index { expression: array, .. } => self.array_template(*array, levels + 1, templates, depth + 1),
            BodyExpressionKind::Array(items) => {
                let mut modules = items.iter().map(|item| self.element_template(*item, levels, templates, depth + 1));
                let chosen = modules.next()??;
                modules.all(|module| module == Some(chosen)).then_some(chosen)
            }
            BodyExpressionKind::ArrayRepeat { element: elem, .. } => self.element_template(*elem, levels, templates, depth + 1),
            BodyExpressionKind::Call { callee, .. } => match self.design.resolution_named_by(*callee) {
                PomResolution::Declaration(function) => match &self.design.declaration_data(function).kind {
                    DeclarationKind::Fn(data) => self.array_type_template(data.return_type?, levels),
                    _ => None,
                },
                _ => None,
            },
            BodyExpressionKind::Path(_) => match self.design.resolution_named_by(expr) {
                PomResolution::Declaration(d) => match &self.design.declaration_data(d).kind {
                    DeclarationKind::Binding(_) => {
                        let (source, outside) = self.bound_source(d)?;
                        self.array_template(source, levels + outside, templates, depth + 1)
                    }
                    DeclarationKind::Const(data) => data.value.and_then(|value| self.array_template(value, levels, templates, depth + 1)).or_else(|| self.array_type_template(data.value_type, levels)),
                    DeclarationKind::Param(_) | DeclarationKind::Port(_) => self.array_type_template(self.design.declared_type(d)?, levels),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        }
    }


    /// The module of the template the block `block` results in: its last statement, an expression with no `;`.
    fn block_template(&self, block: &super::super::body::BlockNode, templates: &BTreeMap<BodyExpressionId, StructClass>, depth: usize) -> Option<DeclarationId> {
        self.template_module(self.design.block_tail(block)?, templates, depth)
    }


    /// The class of a call by what its callee is, and the declaration whose
    /// parameters its named arguments name.
    fn callee_class(&self, callee: BodyExpressionId, templates: &BTreeMap<BodyExpressionId, StructClass>) -> (CallClass, Option<DeclarationId>) {
        match &self.design.expression_node(callee).kind {
            BodyExpressionKind::Parenthesized(inner) => self.callee_class(*inner, templates),
            BodyExpressionKind::Path(_) => match self.design.resolution_named_by(callee) {
                PomResolution::Declaration(d) => match &self.design.declaration_data(d).kind {
                    // a placement through an alias places the alias's module (§8.6.6); its head stays the alias as written
                    DeclarationKind::Alias(_) => match self.design.alias_module(d) {
                        Some(module) => (CallClass::Instance { module: Some(module), via: None }, Some(module)),
                        None => (CallClass::Function, None),
                    },
                    // an `extern "intrinsic"` module (`noise`, `cross`): the simulator provides its body, so the placement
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
            BodyExpressionKind::Call { callee: inner, .. } => match self.design.resolution_named_by(*inner) {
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
            BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::Block(_) | BodyExpressionKind::Index { .. } | BodyExpressionKind::Field { .. } => match self.template_module(callee, templates, 0) {
                Some(m) => (CallClass::Instance { module: Some(m), via: None }, Some(m)),
                None => (CallClass::Function, None),
            },
            _ => (CallClass::Function, None),
        }
    }



    /// What the named arguments of a call name: the port of a module or the parameter of a function of that name. Whether
    /// the name may bind it (an optional parameter no earlier argument bound, §3.2.9) is the checker's one binder's to judge
    /// (`E0140`), as for every callable; a name that names none is left unresolved for it, or is a field of the named
    /// variadic (§3.2.12).
    fn named_arguments(&self, owner: DeclarationId, args: &[BodyArgument]) -> Vec<(usize, PomResolution)> {
        let want: fn(&DeclarationKind) -> bool = if matches!(self.design.declaration_data(owner).kind, DeclarationKind::Module(_)) { Self::is_port } else { Self::is_fn_param };
        let children = NamedChildren::of(self.design, owner, want);
        args.iter()
            .enumerate()
            .filter_map(|(k, a)| a.name.as_ref().and_then(|name| children.get(&name.text)).map(|d| (k, PomResolution::Declaration(d))))
            .collect()
    }


    /// What the param block of an instance names: params of the module, each once.
    fn param_block(&self, module: DeclarationId, params: &[BodyFieldInitializer], from: DeclarationId, diagnostics: &mut Vec<(FileId, Diagnostic)>) -> Vec<(usize, PomResolution)> {
        let mut links = Vec::new();
        let children = NamedChildren::of(self.design, module, Self::is_param);
        let mut seen: HashSet<&str> = HashSet::new();
        for (k, f) in params.iter().enumerate() {
            let repeated = !seen.insert(&f.name.text);
            match children.get(&f.name.text) {
                Some(_) if repeated => diagnostics.push(self.repeated_binding("E0320", "param", &f.name, from)),
                Some(d) => links.push((k, PomResolution::Declaration(d))),
                None => diagnostics.push(self.missing_binding("E0320", module, ("param", Self::is_param), &f.name, from)),
            }
        }
        links
    }


    /// Classify every call expression: its class, the names its arguments and param bindings give, and its instance index.
    fn call_expressions(&self, templates: &BTreeMap<BodyExpressionId, StructClass>, out: &mut Classified) {
        for i in 0..self.design.expression_count() {
            let expr = BodyExpressionId(i as u32);
            let node = self.design.expression_node(expr);
            let BodyExpressionKind::Call { callee, arguments: args, params, .. } = &node.kind else { continue };
            let (class, target) = self.callee_class(*callee, templates);
            let from = node.owner;
            let facts = match target.map(|t| (t, &self.design.declaration_data(t).kind)) {
                Some((module, DeclarationKind::Module(_))) => CallFacts {
                    expression: expr,
                    class,
                    arguments: self.named_arguments(module, args),
                    params: self.param_block(module, params.as_deref().unwrap_or(&[]), from, &mut out.diagnostics),
                },
                Some((func, DeclarationKind::Fn(_))) => CallFacts { expression: expr, class, arguments: self.named_arguments(func, args), params: Vec::new() },
                _ => CallFacts { expression: expr, class, arguments: Vec::new(), params: Vec::new() },
            };
            if matches!(class, CallClass::Instance { .. }) {
                if let Some(module) = self.design.enclosing_module(node.owner) {
                    out.instances.push((module, expr));
                }
            }
            out.calls.push(facts);
        }
    }
}
