//! Stage 5: every path with a lexical scope stack. A walk visits each
//! declaration once, keeps the generics and `Self` of the declarations around
//! it, and resolves each path it meets; the answers go to the [`Output`].
//!
//! Lookup order for a single-segment name: the scope stack (innermost first),
//! then the items and imports of the enclosing namespace, the prelude
//! sources and last the built-in table. A multi-segment path resolves segment
//! by segment through `ResolveContext::walk`.

use std::collections::BTreeSet;

use super::super::body::{BehaviorKind, BlockNode, BodyExpressionKind, GenericArgumentNode, GenericArgumentsNode, BodyPatternKind, BodyStatementKind, BodyTypeKind};
use super::super::declaration::{AliasData, DeclarationKind, FnParamData, GenerationData, GenericParamData};
use super::super::declaration::BehaviorData;
use super::super::ids::{DeclarationId, BodyExpressionId, PatternId, PathId, BodyStatementId, BodyTypeId};
use super::super::resolution::PomResolution;
use super::behaviors::BehaviorBinding;
use std::collections::HashMap;

use super::imports::{Prefer, Visit, WalkError};
use super::{ResolveContext, Output};

/// One level of the scope stack.
#[derive(Debug, Clone)]
enum NameFrame {
    /// The generic parameters that are children of this declaration.
    Generics(DeclarationId),
    /// What `Self` names here, the trait the `impl` it is written in implements (none in a trait or an inherent `impl`), and that
    /// `impl` (none in a trait).
    SelfType(PomResolution, Option<PomResolution>, Option<DeclarationId>),
    /// The members of this module: its ports, params, signals and body `let`s.
    Module(DeclarationId),
    /// Names bound one after another (a block's `let`s, a binder's pattern,
    /// a function's parameters): the latest of a repeated name wins.
    Locals(LocalNames),
    /// The items written in one block: visible in the whole block.
    Items(Vec<(String, DeclarationId)>),
    /// The names the `use` items of one block bring in: visible in the whole
    /// block like its other items. A glob keeps the declaration it names.
    Imports { named: Vec<(String, PomResolution)>, globs: Vec<DeclarationId>, errored: Vec<String> },
    /// An item nested in a block does not see the locals and generics around
    /// it, only the items of the blocks it sits in.
    Barrier,
}

/// The names of one `Locals` frame, each with the declarations bound under it in the order they were bound: a name read costs
/// the declarations of that name alone, whatever else the frame binds.
#[derive(Debug, Clone, Default)]
struct LocalNames {
    by_name: HashMap<String, Vec<DeclarationId>>,
}

impl LocalNames {
    /// The frame that binds `names`, in order.
    fn of(names: Vec<(String, DeclarationId)>) -> Self {
        let mut frame = LocalNames::default();
        frame.bind(names);
        frame
    }

    /// Binds `names` after what the frame binds, in order.
    fn bind(&mut self, names: Vec<(String, DeclarationId)>) {
        for (name, declaration) in names {
            self.by_name.entry(name).or_default().push(declaration);
        }
    }

    /// The declarations bound under `name`, the latest last: the latest one a reader accepts is the one `name` means.
    fn bound(&self, name: &str) -> &[DeclarationId] {
        self.by_name.get(name).map_or(&[], Vec::as_slice)
    }
}

/// The walk that resolves the paths of one declaration tree.
pub(super) struct Names<'c, 'a> {
    context: &'c ResolveContext<'a>,
    out: &'c mut Output,
    frames: Vec<NameFrame>,
    /// The namespace the walk is inside.
    namespace: DeclarationId,
    /// Inside this many behavior blocks bound to no module: a name read
    /// there that finds nothing is not reported (the block already is).
    quiet: u32,
    /// The identifier patterns that are paths (they bind nothing).
    path_patterns: BTreeSet<PatternId>,
    /// The module whose params the block of the alias being walked binds, inside a value of that block.
    bound_module: Option<DeclarationId>,
}

impl Names<'_, '_> {
    /// Resolve every path of every declaration.
    pub(super) fn resolve_all(ctx: &ResolveContext, out: &mut Output) {
        for i in 0..ctx.design.declaration_count() {
            let id = DeclarationId(i as u32);
            let data = ctx.design.declaration_data(id);
            if data.parent.is_none() {
                let mut names = Names { context: ctx, out: &mut *out, frames: Vec::new(), namespace: id, quiet: 0, path_patterns: BTreeSet::new(), bound_module: None };
                names.declaration(id);
            }
        }
    }

    /// Resolve a declaration's paths and children with its lexical frames in scope.
    fn declaration(&mut self, id: DeclarationId) {
        let design = self.context.design;
        let data = design.declaration_data(id);
        self.frames.push(NameFrame::Generics(id));
        self.derives(&data.meta, data.file);
        match &data.kind {
            DeclarationKind::Namespace(_) => {
                let saved = std::mem::replace(&mut self.namespace, id);
                self.children(id);
                self.namespace = saved;
            }
            DeclarationKind::Const(c) => {
                self.value_type(c.value_type);
                if let Some(v) = c.value {
                    self.expression(v);
                }
            }
            DeclarationKind::Fn(f) => {
                let mut params = Vec::new();
                for child in &data.children {
                    let d = design.declaration_data(*child);
                    if matches!(d.kind, DeclarationKind::GenericParam(_) | DeclarationKind::FnParam(_)) {
                        self.declaration(*child);
                    }
                    if let (DeclarationKind::FnParam(_), Some(name)) = (&d.kind, &d.name) {
                        params.push((name.text.clone(), *child));
                    }
                }
                if let Some(ret) = f.return_type {
                    self.value_type(ret);
                }
                self.frames.push(NameFrame::Locals(LocalNames::of(params)));
                if let Some(w) = f.where_ {
                    self.expression(w);
                }
                if let Some(body) = &f.body {
                    self.block(body);
                }
                self.frames.pop();
            }
            DeclarationKind::FnParam(FnParamData::Named { value_type: ty } | FnParamData::Variadic { value_type: ty }) => self.value_type(*ty),
            DeclarationKind::Field(f) => {
                self.value_type(f.value_type);
                self.optional_expression(f.initial_value);
            }
            DeclarationKind::Trait(t) => {
                for p in &t.supertraits {
                    self.path(*p, Prefer::Types);
                }
                self.frames.push(NameFrame::SelfType(PomResolution::Declaration(id), None, None));
                self.children(id);
                self.frames.pop();
            }
            DeclarationKind::Impl(i) => {
                let implemented = i.trait_.map(|t| self.path(t, Prefer::Types));
                let self_res = match &design.type_node(i.self_value_type).kind {
                    // an alias heads an `impl` as its module does (§8.6.11); in every other type position it is `E0382`
                    BodyTypeKind::Path(p) => self.path(*p, Prefer::Types),
                    _ => {
                        self.value_type(i.self_value_type);
                        PomResolution::Unresolved
                    }
                };
                self.frames.push(NameFrame::SelfType(self_res, implemented, Some(id)));
                self.children(id);
                self.frames.pop();
            }
            DeclarationKind::GenericParam(GenericParamData::Type { bounds, default }) => {
                for b in bounds {
                    self.path(*b, Prefer::Types);
                }
                if let Some(d) = default {
                    self.value_type(*d);
                }
            }
            DeclarationKind::GenericParam(GenericParamData::Const { value_type: ty, default }) => {
                self.value_type(*ty);
                if let Some(d) = default {
                    self.expression(*d);
                }
            }
            DeclarationKind::Nature(_) => self.children(id),
            DeclarationKind::Variant(v) => {
                self.children(id);
                if let Some(d) = v.discriminant {
                    self.expression(d);
                }
            }
            DeclarationKind::Module(m) => {
                self.frames.push(NameFrame::Module(id));
                self.children(id);
                if let Some(ret) = m.return_type {
                    self.value_type(ret);
                }
                self.optional_expression(m.where_);
                self.optional_expression(m.result);
                self.frames.pop();
            }
            DeclarationKind::Port(p) => {
                self.value_type(p.value_type);
                self.optional_expression(p.default);
            }
            DeclarationKind::Param(p) => {
                self.value_type(p.value_type);
                self.optional_expression(p.default);
                self.optional_expression(p.where_);
            }
            DeclarationKind::Signal(s) => {
                self.value_type(s.value_type);
                self.optional_expression(s.initial_value);
                self.optional_expression(s.where_);
            }
            DeclarationKind::Let(l) => {
                self.pattern(l.pattern);
                self.expression(l.value);
            }
            DeclarationKind::Definition(d) => {
                self.expression(d.place);
                self.expression(d.value);
                self.optional_expression(d.after);
            }
            DeclarationKind::Generation(GenerationData::For { pattern: pat, iter, .. }) => {
                self.expression(*iter);
                self.pattern(*pat);
                let mut names = Vec::new();
                self.bindings(*pat, &mut names);
                self.frames.push(NameFrame::Locals(LocalNames::of(names)));
                self.children(id);
                self.frames.pop();
            }
            DeclarationKind::Generation(GenerationData::If { condition: cond, .. }) => {
                self.expression(*cond);
                self.children(id);
            }
            DeclarationKind::Behavior(b) => self.behavior(id, b),
            DeclarationKind::Reaction(r) => {
                self.expression(r.event);
                self.block(&r.body);
            }
            DeclarationKind::Alias(a) => {
                self.children(id);
                self.alias(id, a);
            }
            DeclarationKind::Struct(_) | DeclarationKind::Enum(_) => self.children(id),
            DeclarationKind::Use(_)
            | DeclarationKind::FnParam(_)
            | DeclarationKind::Binding(_)
            | DeclarationKind::Error => {}
        }
        self.frames.pop();
    }

    /// The paths of the alias `id`: its target names a module or an alias in the type table; the values of its block are expressions
    /// of the namespace (§8.6.1), where a param of the module it binds is no name (§8.6.4).
    fn alias(&mut self, id: DeclarationId, alias: &AliasData) {
        let target = self.path(alias.target, Prefer::Types);
        self.alias_target(alias.target, target);
        self.bound_module = Some(self.context.module_behind(id));
        for binding in alias.bindings.iter().flatten() {
            self.expression(binding.value);
        }
        self.bound_module = None;
    }

    /// The target of an alias names a module or another alias (§8.6.2): anything else it resolved to is `E0380` at the path.
    /// A target that did not resolve was reported where it was walked.
    fn alias_target(&mut self, path: PathId, target: PomResolution) {
        let design = self.context.design;
        let kind = match target {
            PomResolution::Unresolved => return,
            PomResolution::Declaration(d) => match &design.declaration_data(d).kind {
                DeclarationKind::Module(module) if !module.is_intrinsic() => return,
                DeclarationKind::Alias(_) => return,
                // a core module is no target (§8.6.2): its body is the simulator's and it has no params a block binds
                DeclarationKind::Module(_) => "core module".to_string(),
                other => crate::refusal::RefusedForm::declaration_name(other).to_string(),
            },
            _ => "built-in name".to_string(),
        };
        let node = design.path_node(path);
        let message = format!("the target of an alias is a module or an alias, and `{}` is a {kind} (§8.6.2)", node.segments.iter().map(|s| s.name.text.as_str()).collect::<Vec<_>>().join("::"));
        self.out.diagnostics.push((design.declaration_data(node.owner).file, crate::msl::Diagnostic::new("E0380", message, node.span, "not a module or an alias")));
    }

    /// An alias is no type (§8.6.11): a type position that names one is `E0382` at the path.
    fn no_alias_as_type(&mut self, path: PathId, named: PomResolution) {
        let design = self.context.design;
        let PomResolution::Declaration(d) = named else { return };
        if self.quiet > 0 || !matches!(design.declaration_data(d).kind, DeclarationKind::Alias(_)) {
            return;
        }
        let node = design.path_node(path);
        let name = design.declaration_data(d).name.as_ref().map_or("", |n| n.text.as_str());
        let message = format!("`{name}` is an alias, not a type: a type position names the module (§8.6.11)");
        self.out.diagnostics.push((design.declaration_data(node.owner).file, crate::msl::Diagnostic::new("E0382", message, node.span, "an alias in a type position")));
    }

    /// The names of `#[derive(..)]` resolve like a bound (App. H): to a
    /// built-in or a user trait; any other name is `E0161` at the name.
    fn derives(&mut self, meta: &crate::pom::meta::PomMetadata, file: crate::pom::FileId) {
        use crate::pom::meta::{AttributeArgumentNode, AttributeInputNode};
        let design = self.context.design;
        for attr in &meta.attributes {
            let AttributeInputNode::List(args) = &attr.input else { continue };
            if !matches!(design.path_node(attr.path).segments.as_slice(), [only] if only.name.text == crate::msl::words::AttributeWord::DERIVE) {
                continue;
            }
            for arg in args {
                let AttributeArgumentNode::Path(p) = arg else { continue };
                let node = design.path_node(*p);
                let found = self.path(*p, Prefer::Types);
                let is_trait = match found {
                    PomResolution::Declaration(d) => matches!(design.declaration_data(d).kind, DeclarationKind::Trait(_)),
                    _ => continue,
                };
                if !is_trait {
                    let name = node.segments.last().map_or("", |s| s.name.text.as_str());
                    self.out.diagnostics.push((
                        file,
                        crate::msl::Diagnostic::new("E0161", format!("`{name}` is not a trait that can be derived"), node.span, "not a trait")
                            .with_help("derive one of the traits of Appendix H, `Repr`, or a trait you declare"),
                    ));
                }
            }
        }
    }

    /// Resolve each child declaration in the current scope.
    fn children(&mut self, id: DeclarationId) {
        for child in &self.context.design.declaration_data(id).children {
            self.declaration(*child);
        }
    }

    /// Resolve paths and expressions nested in a written type.
    fn value_type(&mut self, id: BodyTypeId) {
        match &self.context.design.type_node(id).kind {
            BodyTypeKind::Path(p) => {
                let named = self.path(*p, Prefer::Types);
                self.no_alias_as_type(*p, named);
            }
            BodyTypeKind::Array { element: elem, len } => {
                self.value_type(*elem);
                self.expression(*len);
            }
            BodyTypeKind::Flip(inner) | BodyTypeKind::Optional(inner) => self.value_type(*inner),
            BodyTypeKind::Tuple(items) => {
                for t in items {
                    self.value_type(*t);
                }
            }
            BodyTypeKind::FnPointer { params, return_type: ret } => {
                for t in params.iter().chain(ret) {
                    self.value_type(*t);
                }
            }
            BodyTypeKind::Infer => {}
        }
    }

    /// Resolve type and constant arguments in a generic argument list.
    fn generic_arguments(&mut self, args: &GenericArgumentsNode) {
        match args {
            GenericArgumentsNode::Angle { arguments: args, .. } => {
                for a in args {
                    match a {
                        GenericArgumentNode::Type(t) => self.value_type(*t),
                        GenericArgumentNode::Const(e) => self.expression(*e),
                    }
                }
            }
            GenericArgumentsNode::Parenthesized { inputs, output, .. } => {
                for t in inputs.iter().chain(output) {
                    self.value_type(*t);
                }
            }
        }
    }

    /// Can `res` start a longer path (`prefer` is `Head`: only a type-namespace item can)?
    fn in_head(&self, prefer: Prefer, res: PomResolution) -> bool {
        match res {
            PomResolution::Declaration(d) if prefer == Prefer::Head => self.context.design.declaration_data(d).kind.occupies().0,
            _ => true,
        }
    }

    /// The declaration `name` is through the globs of one block: `Err` when two globs bring different ones (ambiguous).
    fn glob_hit(&self, globs: &[DeclarationId], name: &str, prefer: Prefer, visiting: &mut Vec<Visit>) -> Result<Option<DeclarationId>, ()> {
        let mut found = None;
        for target in globs {
            match (self.context.glob_member(*target, name, prefer, self.namespace, visiting), found) {
                (Some(hit), None) => found = Some(hit),
                (Some(hit), Some(first)) if hit != first => {
                    self.context.ambiguous.set(true);
                    return Err(());
                }
                _ => {}
            }
        }
        Ok(found)
    }

    /// A single name seen from here.
    fn lookup(&self, name: &str, prefer: Prefer, visiting: &mut Vec<Visit>) -> Option<PomResolution> {
        let mut hidden = false;
        for frame in self.frames.iter().rev() {
            match frame {
                NameFrame::Barrier => hidden = true,
                NameFrame::Items(items) => {
                    if let Some((_, d)) = items.iter().find(|(n, d)| n == name && (prefer != Prefer::Head || self.context.design.declaration_data(*d).kind.occupies().0)) {
                        return Some(PomResolution::Declaration(*d));
                    }
                }
                NameFrame::Imports { named, globs, .. } => {
                    if let Some((_, res)) = named.iter().find(|(n, res)| n == name && *res != PomResolution::Unresolved && self.in_head(prefer, *res)) {
                        return Some(*res);
                    }
                    match self.glob_hit(globs, name, prefer, visiting) {
                        Ok(Some(found)) => return Some(PomResolution::Declaration(found)),
                        Ok(None) => {}
                        Err(()) => return None,
                    }
                }
                _ if hidden => {}
                // A local is a value, but for a generic parameter: only a generic starts a longer path.
                NameFrame::Locals(names) => {
                    let head_ok = |d: &DeclarationId| prefer != Prefer::Head || matches!(self.context.design.declaration_data(*d).kind, DeclarationKind::GenericParam(_));
                    if let Some(d) = names.bound(name).iter().rev().find(|d| head_ok(d)) {
                        return Some(PomResolution::Declaration(*d));
                    }
                }
                NameFrame::Module(module) => {
                    let members = self.context.scopes.members.get(module);
                    if let Some(d) = members.and_then(|m| m.get(name)).filter(|d| prefer != Prefer::Head || self.context.design.declaration_data(*d).kind.occupies().0) {
                        return Some(PomResolution::Declaration(d));
                    }
                }
                NameFrame::Generics(owner) => {
                    if let Some(c) = self.context.scopes.generics.get(owner).and_then(|g| g.get(name)) {
                        return Some(PomResolution::Declaration(c));
                    }
                }
                NameFrame::SelfType(res, ..) if name == crate::msl::words::PathWord::SELF_TYPE => {
                    return (*res != PomResolution::Unresolved).then_some(*res);
                }
                NameFrame::SelfType(..) => {}
            }
        }
        if name == crate::msl::words::PathWord::SELF_TYPE {
            return None;
        }
        self.context.scope_lookup(self.namespace, name, prefer, visiting)
    }

    /// Every name that could be written here: what the frames bind, and the namespace's own.
    fn visible_names(&self) -> BTreeSet<String> {
        let mut names = self.context.names_seen_in(self.namespace, self.namespace);
        for frame in &self.frames {
            match frame {
                NameFrame::Items(items) => names.extend(items.iter().map(|(name, _)| name.clone())),
                NameFrame::Imports { named, .. } => names.extend(named.iter().map(|(name, _)| name.clone())),
                NameFrame::Locals(locals) => names.extend(locals.by_name.keys().cloned()),
                NameFrame::Module(module) => names.extend(self.context.scopes.members.get(module).into_iter().flatten().map(|(name, _)| name.clone())),
                NameFrame::Generics(owner) => names.extend(self.context.scopes.generics.get(owner).into_iter().flatten().map(|(name, _)| name.clone())),
                NameFrame::SelfType(..) | NameFrame::Barrier => {}
            }
        }
        names
    }

    /// Is `name` bound here by a `use` that reported `E0163`: in a block, or in the namespace?
    fn names_errored_import(&self, name: &str) -> bool {
        self.frames.iter().any(|f| matches!(f, NameFrame::Imports { errored, .. } if errored.iter().any(|n| n == name))) || self.context.errored_import(self.namespace, name)
    }

    /// Resolve one path: record each segment, report the first problem. The
    /// answer is the last segment's.
    fn path(&mut self, id: PathId, prefer: Prefer) -> PomResolution {
        let ctx = self.context;
        let node = ctx.design.path_node(id);
        let mut walked = {
            let this = &*self;
            ctx.walk(&node.segments, this.namespace, prefer, &mut Vec::new(), &mut |_, name, prefer, visiting| this.lookup(name, prefer, visiting))
        };
        // `Self::NAME` in an `impl` of a trait: the `impl`'s own item first, then what the type gives (its inherent items first),
        // then the trait's (§3.7.2)
        if let [head, member] = node.segments.as_slice()
            && head.name.text == crate::msl::words::PathWord::SELF_TYPE
            && walked.resolution.len() == 2
        {
            let own = self.own_implementation_item(&member.name.text);
            let implemented = matches!(walked.error, Some(WalkError::Missing { at: 1 })).then(|| self.implemented_item(&member.name.text)).flatten();
            if let Some(item) = own.or(implemented) {
                walked.resolution[1] = PomResolution::Declaration(item);
                walked.error = None;
            }
        }
        for (i, res) in walked.resolution.iter().enumerate() {
            self.out.segments.push((id, i, *res));
        }
        if let (Some(error), 0) = (walked.error, self.quiet) {
            if matches!(error, WalkError::Missing { at: 0 }) && self.names_errored_import(&node.segments[0].name.text) {
                for segment in &node.segments {
                    if let Some(args) = &segment.arguments {
                        self.generic_arguments(args);
                    }
                }
                return PomResolution::Unresolved;
            }
            let file = ctx.design.declaration_data(node.owner).file;
            let param = matches!(error, WalkError::Missing { at: 0 }).then(|| self.param_read_by_an_alias(&node.segments[0].name.text, node.span)).flatten();
            let diagnostic = param.unwrap_or_else(|| ctx.unresolved(error, &walked.resolution, node, &|| self.visible_names()));
            self.out.diagnostics.push((file, diagnostic));
        }
        for segment in &node.segments {
            if let Some(args) = &segment.arguments {
                self.generic_arguments(args);
            }
        }
        walked.resolution.last().copied().unwrap_or(PomResolution::Unresolved)
    }
}

impl Names<'_, '_> {
    /// `E0321` for the name `name`, written at `span` in a value an alias binds and found nowhere in scope, when it is a param of the
    /// module the alias binds: a namespace has no params, so a bound value never reads one (§8.6.4).
    fn param_read_by_an_alias(&self, name: &str, span: crate::msl::Span) -> Option<crate::msl::Diagnostic> {
        let design = self.context.design;
        let module = design.declaration_data(self.bound_module?);
        module.children.iter().map(|child| design.declaration_data(*child)).find(|child| matches!(child.kind, DeclarationKind::Param(_)) && child.name.as_ref().is_some_and(|written| written.text == name))?;
        let message = format!("the value of an alias reads the param `{name}`: a namespace has no params, so a bound value is a const expression over constants and the alias's const generics (§8.6.4)");
        Some(crate::msl::Diagnostic::new("E0321", message, span, "a param, not a constant"))
    }

    /// The function or constant `name` the `impl` of a trait around writes itself: what `Self::NAME` names there before any item
    /// of the type (§3.7.2). `None` outside an `impl` of a trait.
    fn own_implementation_item(&self, name: &str) -> Option<DeclarationId> {
        let (implemented, holder) = self.frames.iter().rev().find_map(|frame| match frame {
            NameFrame::SelfType(_, implemented, holder) => Some((*implemented, *holder)),
            _ => None,
        })?;
        implemented?;
        let design = self.context.design;
        design.declaration_data(holder?).children.iter().copied().find(|child| {
            let data = design.declaration_data(*child);
            matches!(data.kind, DeclarationKind::Fn(_) | DeclarationKind::Const(_)) && data.name.as_ref().is_some_and(|written| written.text == name)
        })
    }

    /// The item `name` of the trait the `impl` around implements, or of a trait it requires (§3.7.2, §3.7.3): what `Self::NAME`
    /// names in an `impl` of a trait when the type the `impl` is written for has no item of that name (`impl<T: P> A for T`, a
    /// trait's default). The link names the trait's declaration; which `impl` gives the item is the check's to judge.
    fn implemented_item(&self, name: &str) -> Option<DeclarationId> {
        let implemented = self.frames.iter().rev().find_map(|frame| match frame {
            NameFrame::SelfType(_, implemented, _) => Some(*implemented),
            _ => None,
        })??;
        let PomResolution::Declaration(trait_declaration) = implemented else { return None };
        self.context.through_supertraits(trait_declaration, name, &mut Vec::new())
    }
}

// ---- bodies: blocks, statements, expressions, patterns -----------------------------------------

impl Names<'_, '_> {
    /// Add names to the innermost `Locals` frame.
    fn declare(&mut self, names: Vec<(String, DeclarationId)>) {
        let frame = self.frames.iter_mut().rev().take_while(|f| !matches!(f, NameFrame::Barrier)).find_map(|f| match f {
            NameFrame::Locals(v) => Some(v),
            _ => None,
        });
        if let Some(v) = frame {
            v.bind(names);
        }
    }

    /// The names a pattern binds.
    fn bindings(&self, id: PatternId, out: &mut Vec<(String, DeclarationId)>) {
        match &self.context.design.pattern_node(id).kind {
            BodyPatternKind::Identifier { name, sub, binding, .. } => {
                if !self.path_patterns.contains(&id) {
                    out.push((name.text.clone(), *binding));
                }
                if let Some(s) = sub {
                    self.bindings(*s, out);
                }
            }
            BodyPatternKind::Tuple(items) | BodyPatternKind::Or(items) | BodyPatternKind::Array(items) | BodyPatternKind::TupleStruct { patterns: items, .. } => {
                for p in items {
                    self.bindings(*p, out);
                }
            }
            BodyPatternKind::Struct { fields, .. } => {
                for f in fields {
                    if let Some(b) = f.binding {
                        out.push((f.name.text.clone(), b));
                    }
                    if let Some(p) = f.pattern {
                        self.bindings(p, out);
                    }
                }
            }
            BodyPatternKind::Wild | BodyPatternKind::Rest | BodyPatternKind::Literal(_) | BodyPatternKind::Path(_) | BodyPatternKind::Range { .. } => {}
        }
    }

    /// What a plain identifier pattern (no `mut`, `ref` or `@`) names when it
    /// names a constant, a unit variant, a unit struct or a built-in variant
    /// but `Some`: it is then a path, not a binder (§1). A name that resolves
    /// to nothing, to a local, to a function or to a variant with fields is a
    /// binder.
    fn constant_named(&self, id: PatternId) -> Option<PomResolution> {
        let design = self.context.design;
        let BodyPatternKind::Identifier { name, sub: None, .. } = &design.pattern_node(id).kind else { return None };
        let res = self.lookup(&name.text, Prefer::Values, &mut Vec::new())?;
        self.context.is_tested_by_a_pattern(res).then_some(res)
    }

    /// Resolve the paths a pattern mentions (constants, variants, struct
    /// names) and the names of plain identifier patterns that are paths.
    fn pattern(&mut self, id: PatternId) {
        match &self.context.design.pattern_node(id).kind {
            BodyPatternKind::Wild | BodyPatternKind::Rest => {}
            BodyPatternKind::Identifier { sub, .. } => {
                if let Some(res) = self.constant_named(id) {
                    self.path_patterns.insert(id);
                    self.out.patterns.push((id, res));
                }
                if let Some(s) = sub {
                    self.pattern(*s);
                }
            }
            BodyPatternKind::Literal(e) => self.expression(*e),
            BodyPatternKind::Path(p) => {
                self.path(*p, Prefer::Values);
            }
            BodyPatternKind::Tuple(items) | BodyPatternKind::Or(items) | BodyPatternKind::Array(items) => {
                for p in items {
                    self.pattern(*p);
                }
            }
            BodyPatternKind::TupleStruct { path, patterns: pats } => {
                self.path(*path, Prefer::Values);
                for p in pats {
                    self.pattern(*p);
                }
            }
            BodyPatternKind::Struct { path, fields, .. } => {
                self.path(*path, Prefer::Values);
                for f in fields {
                    if let Some(p) = f.pattern {
                        self.pattern(p);
                    }
                }
            }
            BodyPatternKind::Range { low: lo, high: hi, .. } => {
                for e in lo.iter().chain(hi) {
                    self.expression(*e);
                }
            }
        }
    }

    /// A binder: its pattern's paths, then its names enter the innermost
    /// `Locals` frame.
    fn binder(&mut self, id: PatternId) {
        self.pattern(id);
        let mut names = Vec::new();
        self.bindings(id, &mut names);
        self.declare(names);
    }

    /// `{ stmts }`: a scope of its own, names bound one after another, the
    /// items it holds visible throughout.
    fn block(&mut self, block: &BlockNode) {
        self.statement_list(&block.statements);
    }

    /// `E0162` at each item of a block that repeats a name of its table (D5): the
    /// block holds items as a namespace does.
    fn block_duplicates(&mut self, items: &[(String, DeclarationId)]) {
        if self.quiet > 0 {
            return;
        }
        let design = self.context.design;
        let span_of = |d: DeclarationId| {
            let data = design.declaration_data(d);
            data.name.as_ref().map_or(data.span, |n| n.span)
        };
        for (i, (name, decl)) in items.iter().enumerate() {
            let (types, values) = design.declaration_data(*decl).kind.occupies();
            let first = items[..i].iter().find(|(n, d)| {
                let (t, v) = design.declaration_data(*d).kind.occupies();
                n == name && ((t && types) || (v && values))
            });
            if let Some((_, first)) = first {
                let message = format!("`{name}` is defined more than once in this block");
                let diagnostic = crate::msl::Diagnostic::new("E0162", message, span_of(*decl), "defined again here").with_label(span_of(*first), "first defined here");
                self.out.diagnostics.push((design.declaration_data(*decl).file, diagnostic));
            }
        }
    }

    /// Statements as one scope.
    fn statement_list(&mut self, stmts: &[BodyStatementId]) {
        let design = self.context.design;
        let items = stmts
            .iter()
            .filter_map(|s| match &design.statement_node(*s).kind {
                BodyStatementKind::Item(d) => design.declaration_data(*d).name.as_ref().map(|n| (n.text.clone(), *d)),
                _ => None,
            })
            .collect::<Vec<(String, DeclarationId)>>();
        self.block_duplicates(&items);
        self.frames.push(NameFrame::Items(items));
        let imports_at = self.frames.len();
        self.frames.push(NameFrame::Imports { named: Vec::new(), globs: Vec::new(), errored: Vec::new() });
        self.block_uses(stmts, imports_at);
        self.frames.push(NameFrame::Locals(LocalNames::default()));
        for s in stmts {
            match &design.statement_node(*s).kind {
                BodyStatementKind::Let { pattern: pat, value_type: ty, initial_value: init, else_ } => {
                    if let Some(t) = ty {
                        self.value_type(*t);
                    }
                    if let Some(e) = init {
                        self.expression(*e);
                    }
                    if let Some(b) = else_ {
                        self.block(b);
                    }
                    self.binder(*pat);
                }
                BodyStatementKind::Expression { expression: expr, .. } => self.expression(*expr),
                BodyStatementKind::Item(d) => {
                    self.frames.push(NameFrame::Barrier);
                    self.declaration(*d);
                    self.frames.pop();
                }
                BodyStatementKind::Contribution { left: lhs, right: rhs } => {
                    self.expression(*lhs);
                    self.expression(*rhs);
                }
                BodyStatementKind::Commit { place, value, after } => {
                    self.expression(*place);
                    self.expression(*value);
                    if let Some(a) = after {
                        self.expression(*a);
                    }
                }
                // A `signal` statement is only ever misplaced (the parser reported it):
                // the declaration stays in the tree, but its name is in no scope.
                BodyStatementKind::Signal(d) => self.declaration(*d),
                BodyStatementKind::Reaction(d) => self.declaration(*d),
                BodyStatementKind::Empty => {}
            }
        }
        self.frames.pop();
        self.frames.pop();
        self.frames.pop();
    }

    /// Does the first segment of a block-level `use` path name both a dependency and an item or
    /// import of the block or of the enclosing namespace (§3.5 rule 5)?
    fn block_clash(&self, segments: &[crate::pom::PathSegment]) -> bool {
        let Some(head) = segments.first() else { return false };
        let name = head.name.text.as_str();
        if crate::msl::words::PathWord::is_relative_head(name) || !self.context.is_dependency_name(self.namespace, name) {
            return false;
        }
        let in_block = self.frames.iter().any(|f| match f {
            NameFrame::Items(items) => items.iter().any(|(n, d)| n == name && self.context.design.declaration_data(*d).kind.occupies().0),
            NameFrame::Imports { named, .. } => named.iter().any(|(n, res)| n == name && self.in_head(Prefer::Head, *res)),
            _ => false,
        });
        in_block || self.context.has_namespace_item(self.namespace, name)
    }

    /// The `use` items of one block, in source order: each path resolves
    /// from the namespace and the block items (never the locals), and its
    /// name joins the `Imports` frame at `at`, so a later `use` can build on
    /// an earlier one and every read in the block sees them all.
    fn block_uses(&mut self, stmts: &[BodyStatementId], at: usize) {
        let design = self.context.design;
        for s in stmts {
            let BodyStatementKind::Item(d) = &design.statement_node(*s).kind else { continue };
            let DeclarationKind::Use(u) = &design.declaration_data(*d).kind else { continue };
            for import in &u.imports {
                let node = design.path_node(import.path);
                if self.block_clash(&node.segments) {
                    let file = design.declaration_data(node.owner).file;
                    self.out.diagnostics.push((file, WalkError::CrateClash { at: 0 }.diagnostic(self.context.design, &node.segments, node.span)));
                    if !import.glob {
                        let last = node.segments.last().map(|seg| seg.name.text.clone()).unwrap_or_default();
                        let bound = import.alias.as_ref().map_or(last, |a| a.text.clone());
                        if let NameFrame::Imports { errored, .. } = &mut self.frames[at] {
                            errored.push(bound);
                        }
                    }
                    continue;
                }
                self.frames.push(NameFrame::Barrier);
                let res = self.path(import.path, Prefer::of_import(import.glob));
                self.frames.pop();
                let NameFrame::Imports { named, globs, .. } = &mut self.frames[at] else { continue };
                match (import.glob, res) {
                    (true, PomResolution::Declaration(target)) => globs.push(target),
                    (true, _) => {}
                    (false, res) => {
                        let last = design.path_node(import.path).segments.last().map(|seg| seg.name.text.clone()).unwrap_or_default();
                        named.push((import.alias.as_ref().map_or(last, |a| a.text.clone()), res));
                    }
                }
            }
        }
    }

    /// Resolve an expression when one was written.
    fn optional_expression(&mut self, e: Option<BodyExpressionId>) {
        if let Some(e) = e {
            self.expression(e);
        }
    }

    /// Resolve an expression using the deep-stack guard for recursive walks.
    fn expression(&mut self, id: BodyExpressionId) {
        crate::stack::Stack::deep(|| self.expression_inner(id))
    }

    /// Walk an expression's paths and children, introducing lexical scopes where needed.
    fn expression_inner(&mut self, id: BodyExpressionId) {
        let design = self.context.design;
        match &design.expression_node(id).kind {
            BodyExpressionKind::Literal(_) | BodyExpressionKind::Continue | BodyExpressionKind::Error => {}
            BodyExpressionKind::Path(p) => {
                self.path(*p, Prefer::Values);
            }
            BodyExpressionKind::Unary { expression: expr, .. } | BodyExpressionKind::Parenthesized(expr) | BodyExpressionKind::Try(expr) | BodyExpressionKind::Field { expression: expr, .. } => {
                self.expression(*expr)
            }
            BodyExpressionKind::Binary { left: lhs, right: rhs, .. } | BodyExpressionKind::Assign { left: lhs, right: rhs, .. } => {
                self.expression(*lhs);
                self.expression(*rhs);
            }
            BodyExpressionKind::Cast { expression: expr, value_type: ty } => {
                self.expression(*expr);
                self.value_type(*ty);
            }
            BodyExpressionKind::Call { callee, arguments: args, params, .. } => {
                self.expression(*callee);
                for a in args {
                    self.expression(a.value);
                }
                for f in params.iter().flatten() {
                    self.expression(f.value);
                }
            }
            BodyExpressionKind::MethodCall { receiver: recv, generics, arguments: args, .. } => {
                self.expression(*recv);
                if let Some(g) = generics {
                    self.generic_arguments(g);
                }
                for a in args {
                    self.expression(a.value);
                }
            }
            BodyExpressionKind::Index { expression: expr, index } => {
                self.expression(*expr);
                self.expression(*index);
            }
            BodyExpressionKind::Range { low: lo, high: hi, .. } => {
                self.optional_expression(*lo);
                self.optional_expression(*hi);
            }
            BodyExpressionKind::Tuple(items) | BodyExpressionKind::Array(items) => {
                for e in items {
                    self.expression(*e);
                }
            }
            BodyExpressionKind::ArrayRepeat { element: elem, len } => {
                self.expression(*elem);
                self.expression(*len);
            }
            BodyExpressionKind::Struct { path, fields, .. } => {
                self.path(*path, Prefer::Values);
                for f in fields {
                    self.expression(f.value);
                }
            }
            BodyExpressionKind::Block(b) | BodyExpressionKind::Loop { body: b } => self.block(b),
            BodyExpressionKind::If { condition: cond, then, else_ } => {
                self.frames.push(NameFrame::Locals(LocalNames::default()));
                self.expression(*cond);
                self.block(then);
                self.frames.pop();
                self.optional_expression(*else_);
            }
            BodyExpressionKind::Let { pattern: pat, expression: expr } => {
                self.expression(*expr);
                self.binder(*pat);
            }
            BodyExpressionKind::Match { scrutinee, arms } => {
                self.expression(*scrutinee);
                for arm in arms {
                    self.frames.push(NameFrame::Locals(LocalNames::default()));
                    self.binder(arm.pattern);
                    self.optional_expression(arm.guard);
                    self.expression(arm.body);
                    self.frames.pop();
                }
            }
            BodyExpressionKind::While { condition: cond, body } => {
                self.frames.push(NameFrame::Locals(LocalNames::default()));
                self.expression(*cond);
                self.block(body);
                self.frames.pop();
            }
            BodyExpressionKind::For { pattern: pat, iter, body } => {
                self.expression(*iter);
                self.frames.push(NameFrame::Locals(LocalNames::default()));
                self.binder(*pat);
                self.block(body);
                self.frames.pop();
            }
            BodyExpressionKind::Break(v) | BodyExpressionKind::Return(v) => self.optional_expression(*v),
            BodyExpressionKind::Closure { params, return_type: ret, body, .. } => {
                self.frames.push(NameFrame::Locals(LocalNames::default()));
                for p in params {
                    self.binder(p.pattern);
                    if let Some(t) = p.value_type {
                        self.value_type(t);
                    }
                }
                if let Some(t) = ret {
                    self.value_type(*t);
                }
                self.expression(*body);
                self.frames.pop();
            }
        }
    }
}

// ---- behavior blocks ---------------------------------------------------------------------------

impl Names<'_, '_> {
    /// A block reads the members of its module; the generic names it lists
    /// stand for the module's generics of the same name. A block bound to no
    /// module, or with the wrong names, reports no name error: it has one.
    fn behavior(&mut self, id: DeclarationId, block: &BehaviorData) {
        let design = self.context.design;
        let module = self.context.links.get(&id).copied();
        let mut pushed = 0;
        if let Some(m) = module {
            self.frames.push(NameFrame::Module(m));
            // Each name stands for the module's generic of that name, never the one
            // at its position; a name the module has no generic of stays unresolved.
            let names = block
                .names
                .iter()
                .filter_map(|n| {
                    let generic = design.declaration_data(m).children.iter().copied().find(|c| {
                        let d = design.declaration_data(*c);
                        matches!(d.kind, DeclarationKind::GenericParam(_)) && d.name.as_ref().is_some_and(|g| g.text == n.text)
                    });
                    generic.map(|g| (n.text.clone(), g))
                })
                .collect();
            self.frames.push(NameFrame::Locals(LocalNames::of(names)));
            pushed = 2;
        }
        // A block with no module, or with names that are not the module's, has its error already.
        let quiet = module.is_none_or(|m| !BehaviorBinding::new(self.context).names_match(block, m));
        if quiet {
            self.quiet += 1;
        }
        // The target is resolved by stage 4; its generic arguments are types of this scope.
        for segment in &design.path_node(block.target).segments {
            if let Some(args) = &segment.arguments {
                self.generic_arguments(args);
            }
        }
        if block.kind == BehaviorKind::Analog {
            self.statement_list(&block.body);
        } else {
            for child in &design.declaration_data(id).children {
                if matches!(design.declaration_data(*child).kind, DeclarationKind::Reaction(_) | DeclarationKind::Generation(_)) {
                    self.declaration(*child);
                }
            }
        }
        if quiet {
            self.quiet -= 1;
        }
        for _ in 0..pushed {
            self.frames.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LocalNames;
    use crate::pom::DeclarationId;

    #[test]
    fn a_name_read_visits_the_declarations_of_that_name_alone() {
        // 4000 `let`s of one block: a read of one of them examines one declaration, not the block
        let mut frame = LocalNames::of((0..4000).map(|i| (format!("x{i}"), DeclarationId(i))).collect());
        assert_eq!((0..4000).map(|i| frame.bound(&format!("x{i}")).len()).sum::<usize>(), 4000);
        // a name bound again keeps both, the latest last, which is the one a read takes
        frame.bind(vec![("x7".to_string(), DeclarationId(4000))]);
        assert_eq!(frame.bound("x7"), [DeclarationId(7), DeclarationId(4000)]);
        assert!(frame.bound("y").is_empty());
    }
}
