//! The owning [`Design`] and the builder that makes it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::Design;
use super::body::{BodyArgument, BodyExpressionKind, ExpressionNode, Literal, LiteralKind, PatternNode, PathNode, PathSegment, StatementNode, TypeNode};
use super::declaration::{DeclarationData, DeclarationKind, FnParamData, NamespaceData, NamespaceOrigin};
use super::crates::{CrateData, CrateGraph, DependencyData};
use super::ids::{CrateId, DeclarationId, BodyExpressionId, FileId, PatternId, PathId, BodyStatementId, BodyTypeId};
use super::index::ImplementationIndex;
use super::language_items::{LanguageItem, LanguageItems};
use super::resolution::PomResolution;
use super::lower::Lowerer;
use super::source::{DiskSources, MemorySources, SourceProvider};
use super::standard_library::StandardLibraryReach;
use crate::msl::Span;
use super::meta::PomMetadata;
use crate::msl::{self, Diagnostic, ast};

/// A source file as the design stores it: its text and the retained syntax
/// tree. The tree is not part of the serialized form; it is rebuilt from the
/// text (see [`SourceFileRepr`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "SourceFileRepr", into = "SourceFileRepr")]
pub struct SourceFileData {
    /// As registered, or the file name on disk.
    pub name: String,
    /// The path it was read from (virtual or on disk).
    pub path: Option<PathBuf>,
    /// The crate the file belongs to.
    pub crate_id: CrateId,
    /// Source text as loaded.
    pub text: String,
    /// Parsed syntax tree retained for this file.
    pub ast: ast::File,
    /// The file's `Namespace` declaration.
    pub root: DeclarationId,
}

/// The serialized shape of a [`SourceFileData`]: every field but the tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceFileRepr {
    /// Registered name or file name on disk.
    pub name: String,
    /// Virtual or disk path, if present.
    pub path: Option<PathBuf>,
    /// Crate containing the file.
    pub crate_id: CrateId,
    /// Source text used to rebuild the syntax tree.
    pub text: String,
    /// The file's namespace declaration.
    pub root: DeclarationId,
}

impl SourceFileData {
    /// The tree the parser returned, as a copy whose lists are as long as their contents: the parser's own tree holds
    /// the capacity its lists grew by (a list of one path segment holds four), about twice the bytes of the copy for a
    /// module of many short items. The parser's tree is dropped here, before the file is lowered.
    pub(crate) fn compact(parsed: ast::File) -> ast::File {
        parsed.clone()
    }
}

impl From<SourceFileRepr> for SourceFileData {
    fn from(r: SourceFileRepr) -> Self {
        let ast = msl::parser::SourceParser::parse(&r.text).file;
        SourceFileData { name: r.name, path: r.path, crate_id: r.crate_id, text: r.text, ast, root: r.root }
    }
}

impl From<SourceFileData> for SourceFileRepr {
    fn from(d: SourceFileData) -> Self {
        SourceFileRepr { name: d.name, path: d.path, crate_id: d.crate_id, text: d.text, root: d.root }
    }
}

/// A diagnostic and the file it was found in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesignDiagnostic {
    /// File containing the diagnostic's spans.
    pub file: FileId,
    /// The diagnostic reported for the file.
    pub diagnostic: Diagnostic,
}

/// The sorted by-name tables behind `Design::module` and `Module::signal`:
/// built from the finished arenas on first use, so a design read from JSON
/// has them too, and never part of the serialized form or of equality.
#[derive(Default)]
pub(super) struct NameTables(OnceLock<Tables>);

/// Declaration ids in arena (source) order under each key.
pub(super) struct Tables {
    /// Every named declaration, by its name.
    pub by_name: BTreeMap<String, Vec<DeclarationId>>,
    /// Ports, params and signals, by the module they belong to (through
    /// generation) and their name.
    pub members: BTreeMap<(DeclarationId, String), Vec<DeclarationId>>,
}

/// The [`LanguageItems`] of a design, found once: not part of the serialized form or of equality, as they follow
/// from the declarations.
#[derive(Default, Clone)]
pub(super) struct LanguageItemCell(OnceLock<LanguageItems>);

impl std::fmt::Debug for LanguageItemCell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LanguageItemCell")
    }
}

impl PartialEq for LanguageItemCell {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// The [`ImplementationIndex`] of a resolved design, built on first use after resolution: a side table, not part of the
/// serialized form or of equality, as it follows from the declarations.
#[derive(Default)]
pub(super) struct ImplementationCell(OnceLock<ImplementationIndex>);

impl Clone for ImplementationCell {
    fn clone(&self) -> Self {
        ImplementationCell::default()
    }
}

impl std::fmt::Debug for ImplementationCell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ImplementationCell")
    }
}

impl PartialEq for ImplementationCell {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Clone for NameTables {
    fn clone(&self) -> Self {
        NameTables::default()
    }
}

impl std::fmt::Debug for NameTables {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NameTables")
    }
}

impl PartialEq for NameTables {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Design {
    /// The path literal of `expr` when it is a call of `std`'s `include_str` (§20): `include_str("path")`.
    pub fn included_path(&self, expr: BodyExpressionId) -> Option<&Literal> {
        let BodyExpressionKind::Call { callee, arguments: args, .. } = &self.expression_node(expr).kind else { return None };
        let BodyExpressionKind::Path(path) = &self.expression_node(*callee).kind else { return None };
        let Some(PomResolution::Declaration(function)) = self.path_node(*path).segments.last().map(|segment| segment.resolution) else { return None };
        if self.language_items().item(function) != Some(LanguageItem::IncludeStr) {
            return None;
        }
        match args.as_slice() {
            [BodyArgument { name: None, forward: false, value, .. }] => match &self.expression_node(*value).kind {
                BodyExpressionKind::Literal(literal) if matches!(literal.kind, LiteralKind::Str { .. }) => Some(literal),
                _ => None,
            },
            _ => None,
        }
    }

    /// The declarations of `std` the compiler gives a meaning to, each found once by its `std` path.
    pub fn language_items(&self) -> &LanguageItems {
        self.language_items.0.get_or_init(|| LanguageItems::of(self))
    }

    /// Whether `declaration` is written in the crate `std`.
    pub fn is_declared_in_std(&self, declaration: DeclarationId) -> bool {
        self.file_data(self.declaration_data(declaration).file).crate_id == self.std_crate
    }

    /// Whether `declaration` is a function of a trait `impl` written in `std`: when it is `extern "intrinsic"` the engine gives
    /// its body, its signature being all there is to check (§3.7.7, P1.11).
    pub fn is_function_of_a_trait_impl_in_std(&self, declaration: DeclarationId) -> bool {
        let data = self.declaration_data(declaration);
        let Some(parent) = data.parent.filter(|_| self.is_declared_in_std(declaration)) else { return false };
        matches!(&self.declaration_data(parent).kind, DeclarationKind::Impl(implementation) if implementation.trait_.is_some())
    }

    /// Whether `declaration` is a core function or a core module of `std` (§14): one the compiler knows by the identity of its
    /// declaration. What it declares of stages is read from its `#[stage]` and nowhere else.
    pub fn is_core_primitive(&self, declaration: DeclarationId) -> bool {
        self.language_items().item(declaration).is_some_and(|item| item.is_core_function() || item.is_core_module())
    }

    /// Whether the declaration `declaration` is `outer` or is declared inside it, at any depth.
    pub fn is_declared_within(&self, declaration: DeclarationId, outer: DeclarationId) -> bool {
        std::iter::successors(Some(declaration), |at| self.declaration_data(*at).parent).any(|at| at == outer)
    }

    /// Whether `name` is the name of the declaration of the language item `item` (a method call `x.encode()` names
    /// `Repr::encode` so, the receiver's type deciding which `impl` it calls).
    pub fn is_library_name(&self, name: &str, item: LanguageItem) -> bool {
        self.language_items().declaration(item).and_then(|declaration| self.declaration_data(declaration).name.as_ref()).is_some_and(|declared| declared.text == name)
    }

    /// Whether the path segment `member` names the member `item` of a library trait (`Repr::WIDTH`): it resolved to
    /// the item's declaration, or - after a built-in type, whose members are left for inference (`u8::WIDTH`) - it
    /// is written with the name that declaration has.
    pub fn is_library_member(&self, member: &PathSegment, item: LanguageItem) -> bool {
        match member.resolution {
            PomResolution::Deferred(_) => self.is_library_name(&member.name.text, item),
            resolution => self.language_items().names(resolution, item),
        }
    }

    /// The `impl` blocks of each type, found by one pass over the declarations the first time a resolved design is
    /// asked. Resolution, which writes the self types, asks [`Design::impls_while_resolving`] instead.
    pub fn implementations(&self) -> &ImplementationIndex {
        self.implementations.0.get_or_init(|| ImplementationIndex::of_design(self))
    }

    /// Forgets the index of the impls, so the next question builds it over the design as it stands: name resolution
    /// calls it once it has written the last resolution.
    pub(super) fn forget_implementations(&mut self) {
        self.implementations = ImplementationCell::default();
    }

    /// The by-name tables, built on first use.
    pub(super) fn tables(&self) -> &Tables {
        self.names.0.get_or_init(|| {
            let mut by_name: BTreeMap<String, Vec<DeclarationId>> = BTreeMap::new();
            let mut members: BTreeMap<(DeclarationId, String), Vec<DeclarationId>> = BTreeMap::new();
            for (i, d) in self.declarations.iter().enumerate() {
                let id = DeclarationId(i as u32);
                let Some(name) = &d.name else { continue };
                by_name.entry(name.text.clone()).or_default().push(id);
                if matches!(d.kind, DeclarationKind::Port(_) | DeclarationKind::Param(_) | DeclarationKind::Signal(_)) {
                    let mut owner = d.parent;
                    while let Some(p) = owner.filter(|p| matches!(self.declarations[p.index()].kind, DeclarationKind::Generation(_))) {
                        owner = self.declarations[p.index()].parent;
                    }
                    if let Some(m) = owner.filter(|m| matches!(self.declarations[m.index()].kind, DeclarationKind::Module(_))) {
                        members.entry((m, name.text.clone())).or_default().push(id);
                    }
                }
            }
            Tables { by_name, members }
        })
    }

    /// Starts a builder for the source files and crates of a design.
    pub fn builder() -> DesignBuilder {
        DesignBuilder::default()
    }

    /// Read the tree rooted at `root` from disk: `mod b;` follows Rust's
    /// layout. An unreadable root gives an empty root and one `E0161`.
    pub fn load(root: impl Into<PathBuf>) -> Design {
        Design::builder().root_file(root).build()
    }

    /// Read every crate of `graph` from disk, `std` last: each crate root and the files its `mod`
    /// items name. An unreadable root gives an empty crate and one `E0161`.
    pub fn load_crates(graph: CrateGraph) -> Design {
        Design::builder().crates(graph).build()
    }

    /// Read a design back from its JSON and validate it. The derived
    /// `Deserialize` accepts any well-formed JSON of the right shape and
    /// checks nothing; this is the entry point for text that did not come
    /// from [`DesignBuilder::build`] in this process. `Err` lists the problems:
    /// the text is not a design, or [`Design::check`] rejects what it holds.
    /// It never panics.
    pub fn from_json(text: &str) -> Result<Design, Vec<String>> {
        let design: Design = serde_json::from_str(text).map_err(|e| vec![format!("not a design: {e}")])?;
        let problems = design.check();
        if problems.is_empty() { Ok(design) } else { Err(problems) }
    }

    /// Every diagnostic of the build (parse diagnostics included), sorted by file, offset and code.
    pub fn diagnostics(&self) -> &[DesignDiagnostic] {
        &self.diagnostics
    }

    /// Returns the stored source file for an id belonging to this design.
    pub(crate) fn file_data(&self, id: FileId) -> &SourceFileData {
        &self.files[id.index()]
    }

    /// The `Namespace` declaration of a file.
    pub(crate) fn file_root(&self, id: FileId) -> DeclarationId {
        self.files[id.0 as usize].root
    }

    /// Adds a source file to the arena and returns its id.
    pub(crate) fn push_file(&mut self, data: SourceFileData) -> FileId {
        self.files.push(data);
        FileId(self.files.len() as u32 - 1)
    }

    /// Stores the syntax tree of `file` once the file is lowered. A file is pushed with an empty tree and lowered from
    /// its compact tree (`SourceFileData::compact`), which is then moved here: one tree of a file lives while the file
    /// is lowered (the lowering reads nothing of a file's stored tree).
    pub(crate) fn keep_syntax_tree(&mut self, file: FileId, tree: ast::File) {
        self.files[file.index()].ast = tree;
    }

    /// Records a diagnostic together with the file containing its spans.
    pub(crate) fn push_diagnostic(&mut self, file: FileId, diagnostic: Diagnostic) {
        self.diagnostics.push(DesignDiagnostic { file, diagnostic });
    }

    /// Adds a declaration to the arena and returns its id.
    pub(crate) fn push_declaration(&mut self, data: DeclarationData) -> DeclarationId {
        let id = DeclarationId(self.declarations.len() as u32);
        self.declarations.push(data);
        id
    }

    /// Adds an expression to the arena and returns its id.
    pub(crate) fn push_expression(&mut self, node: ExpressionNode) -> BodyExpressionId {
        self.expressions.push(node);
        BodyExpressionId(self.expressions.len() as u32 - 1)
    }

    /// Adds a statement to the arena and returns its id.
    pub(crate) fn push_statement(&mut self, node: StatementNode) -> BodyStatementId {
        self.statements.push(node);
        BodyStatementId(self.statements.len() as u32 - 1)
    }

    /// Adds a pattern to the arena and returns its id.
    pub(crate) fn push_pattern(&mut self, node: PatternNode) -> PatternId {
        self.patterns.push(node);
        PatternId(self.patterns.len() as u32 - 1)
    }

    /// Adds a type to the arena and returns its id.
    pub(crate) fn push_type(&mut self, node: TypeNode) -> BodyTypeId {
        self.types.push(node);
        BodyTypeId(self.types.len() as u32 - 1)
    }

    /// Adds a path to the arena and returns its id.
    pub(crate) fn push_path(&mut self, node: PathNode) -> PathId {
        self.paths.push(node);
        PathId(self.paths.len() as u32 - 1)
    }

    /// The expression with this id. Ids come from this design.
    pub fn expression_node(&self, id: BodyExpressionId) -> &ExpressionNode {
        &self.expressions[id.index()]
    }

    /// Returns the statement with an id from this design.
    pub fn statement_node(&self, id: BodyStatementId) -> &StatementNode {
        &self.statements[id.index()]
    }

    /// Returns the pattern with an id from this design.
    pub fn pattern_node(&self, id: PatternId) -> &PatternNode {
        &self.patterns[id.index()]
    }

    /// Returns the type with an id from this design.
    pub fn type_node(&self, id: BodyTypeId) -> &TypeNode {
        &self.types[id.index()]
    }

    /// Returns the path with an id from this design.
    pub fn path_node(&self, id: PathId) -> &PathNode {
        &self.paths[id.index()]
    }

    /// Returns the number of expressions in the design arena.
    pub fn expression_count(&self) -> usize {
        self.expressions.len()
    }

    /// Returns the number of statements in the design arena.
    pub fn statement_count(&self) -> usize {
        self.statements.len()
    }

    /// Returns the number of patterns in the design arena.
    pub fn pattern_count(&self) -> usize {
        self.patterns.len()
    }

    /// Returns the number of types in the design arena.
    pub fn type_count(&self) -> usize {
        self.types.len()
    }

    /// Returns the number of paths in the design arena.
    pub fn path_count(&self) -> usize {
        self.paths.len()
    }

    /// Order the diagnostics by file, then start offset, then code (stable
    /// for the rest).
    pub(super) fn sort_diagnostics(&mut self) {
        self.diagnostics.sort_by(|a, b| (a.file, a.diagnostic.span().start, &a.diagnostic.code).cmp(&(b.file, b.diagnostic.span().start, &b.diagnostic.code)));
    }

    /// Fill the parent and statement tables from the nodes: the one child
    /// enumeration, inverted.
    pub(super) fn fill_parents(&mut self) {
        let n = self.expressions.len();
        let mut parent = vec![None; n];
        let mut stmt = vec![None; n];
        for (i, node) in self.expressions.iter().enumerate() {
            for c in crate::pom::BodyWalk::new(self).expression_children(&node.kind) {
                parent[c.index()] = Some(BodyExpressionId(i as u32));
            }
        }
        for i in 0..self.statements.len() {
            let id = BodyStatementId(i as u32);
            for e in crate::pom::BodyWalk::new(self).statement_own_expressions(id) {
                stmt[e.index()] = Some(id);
            }
        }
        self.expression_parent = parent;
        self.expression_statement = stmt;
    }

    /// Bind a behavior block to its module, both ways.
    pub(super) fn bind_behavior(&mut self, behavior: DeclarationId, module: DeclarationId) {
        if let DeclarationKind::Behavior(b) = &mut self.declarations[behavior.index()].kind {
            b.module = Some(module);
        }
        if let DeclarationKind::Module(m) = &mut self.declarations[module.index()].kind {
            m.behaviors.push(behavior);
        }
    }

    /// Store the kind of a port.
    pub(super) fn set_port_kind(&mut self, port: DeclarationId, kind: super::resolution::PortKind) {
        if let DeclarationKind::Port(p) = &mut self.declarations[port.index()].kind {
            p.kind = kind;
        }
    }

    /// Store the bundle flag of a struct.
    pub(super) fn set_bundle(&mut self, decl: DeclarationId, bundle: bool) {
        if let DeclarationKind::Struct(s) = &mut self.declarations[decl.index()].kind {
            s.bundle = Some(bundle);
        }
    }

    /// Store the class of a call expression and what each of its named
    /// arguments and param bindings names.
    pub(super) fn set_call(&mut self, expr: BodyExpressionId, class_: super::resolution::CallClass, args: &[(usize, super::resolution::PomResolution)], params: &[(usize, super::resolution::PomResolution)]) {
        if let super::body::BodyExpressionKind::Call { class, arguments: written, params: block, .. } = &mut self.expressions[expr.index()].kind {
            *class = class_;
            for (i, res) in args {
                if let Some(a) = written.get_mut(*i) {
                    a.resolution = *res;
                }
            }
            for (i, res) in params {
                if let Some(f) = block.as_mut().and_then(|b| b.get_mut(*i)) {
                    f.resolution = *res;
                }
            }
        }
    }

    /// Store the class of a `Name { .. }` expression and what each field names.
    pub(super) fn set_struct(&mut self, expr: BodyExpressionId, class_: super::resolution::StructClass, names: &[(usize, super::resolution::PomResolution)]) {
        if let super::body::BodyExpressionKind::Struct { class, fields, .. } = &mut self.expressions[expr.index()].kind {
            *class = class_;
            for (i, res) in names {
                if let Some(f) = fields.get_mut(*i) {
                    f.resolution = *res;
                }
            }
        }
    }

    /// Store what the member of a field access or a method call names.
    pub(super) fn set_member(&mut self, expr: BodyExpressionId, res_: super::resolution::PomResolution) {
        match &mut self.expressions[expr.index()].kind {
            super::body::BodyExpressionKind::Field { resolution: res, .. } | super::body::BodyExpressionKind::MethodCall { resolution: res, .. } => *res = res_,
            _ => {}
        }
    }

    /// Record an instance in the index of its module.
    pub(super) fn push_instance(&mut self, module: DeclarationId, expr: BodyExpressionId) {
        if let DeclarationKind::Module(m) = &mut self.declarations[module.index()].kind {
            m.instances.push(expr);
        }
    }

    /// Store what segment `index` of `path` names.
    pub(super) fn set_segment_resolution(&mut self, path: PathId, index: usize, res: super::resolution::PomResolution) {
        if let Some(segment) = self.paths[path.index()].segments.get_mut(index) {
            segment.resolution = res;
        }
    }

    /// Store the field a struct pattern's `index`th field names.
    pub(super) fn set_pattern_field(&mut self, pat: PatternId, index: usize, res_: super::resolution::PomResolution) {
        if let super::body::BodyPatternKind::Struct { fields, .. } = &mut self.patterns[pat.index()].kind {
            if let Some(f) = fields.get_mut(index) {
                f.resolution = res_;
            }
        }
    }

    /// Stores what an identifier pattern names when it is a path rather than a binder.
    pub(super) fn set_pattern_resolution(&mut self, pat: PatternId, res: super::resolution::PomResolution) {
        if let super::body::BodyPatternKind::Identifier { resolution: slot, .. } = &mut self.patterns[pat.index()].kind {
            *slot = res;
        }
    }

    /// Returns a mutable declaration from this design during construction.
    pub(crate) fn declaration_mut(&mut self, id: DeclarationId) -> &mut DeclarationData {
        &mut self.declarations[id.index()]
    }

    /// The position of the variant `name` among the variants of the enum `declaration`, in declaration order.
    pub fn variant_position(&self, declaration: DeclarationId, name: &str) -> Option<u32> {
        let mut variants = self.declaration_data(declaration).children.iter().copied().filter(|child| matches!(self.declaration_data(*child).kind, DeclarationKind::Variant(_)));
        variants.position(|variant| self.declaration_data(variant).name.as_ref().is_some_and(|written| written.text == name)).map(|at| at as u32)
    }

    /// The declaration with this id. Ids come from this design.
    pub fn declaration_data(&self, id: DeclarationId) -> &DeclarationData {
        &self.declarations[id.index()]
    }

    /// The named variadic parameter `function` declares (§3.2.11), `None` for a function that declares none.
    pub fn named_variadic(&self, function: DeclarationId) -> Option<DeclarationId> {
        self.declaration_data(function).children.iter().copied().find(|child| matches!(self.declaration_data(*child).kind, DeclarationKind::FnParam(FnParamData::Variadic { .. })))
    }

    /// Returns the number of declarations in the design arena.
    pub fn declaration_count(&self) -> usize {
        self.declarations.len()
    }

    /// The root crate's root namespace declaration.
    pub(crate) fn root_id(&self) -> DeclarationId {
        self.crates[self.root_crate.index()].root
    }

    /// Returns the stored crate for an id belonging to this design.
    pub(crate) fn crate_data(&self, id: CrateId) -> &CrateData {
        &self.crates[id.index()]
    }

    /// One line per declaration, depth first, roots in file order: indent
    /// (two spaces per level), kind, name (`-` when none), `start..end`.
    pub fn dump(&self) -> String {
        let mut out = String::new();
        for (i, d) in self.declarations.iter().enumerate() {
            if d.parent.is_none() {
                self.dump_declaration(DeclarationId(i as u32), 0, &mut out);
            }
        }
        out
    }

    /// Appends a declaration and its children to the indented design dump.
    fn dump_declaration(&self, id: DeclarationId, depth: usize, out: &mut String) {
        let d = self.declaration_data(id);
        let name = d.name.as_ref().map_or("-", |n| n.text.as_str());
        out.push_str(&format!(
            "{}{} {} {}..{}\n",
            "  ".repeat(depth),
            d.kind.label(),
            name,
            d.span.start,
            d.span.end
        ));
        for c in &d.children {
            self.dump_declaration(*c, depth + 1, out);
        }
    }

    /// Returns the number of source files stored in the design.
    pub(crate) fn file_count(&self) -> usize {
        self.files.len()
    }
}

/// Collects sources, then builds the [`Design`]. `build` never fails.
#[derive(Debug, Clone, Default)]
pub struct DesignBuilder {
    graph: CrateGraph,
    std_sources: Vec<(String, String)>,
    sources: Vec<(String, String)>,
    root_file: Option<PathBuf>,
}

impl DesignBuilder {
    /// A virtual file of the standard library, replacing the embedded one: the first is its root,
    /// the others are found by the `mod` items of the files that name them. The `pub` items of the
    /// namespace `prelude` of the root are visible in every file.
    pub fn std_source(mut self, path: impl Into<String>, text: impl Into<String>) -> Self {
        self.std_sources.push((path.into(), text.into()));
        self
    }

    /// A virtual source file. The first one is the root; the others are found
    /// by the `mod` items of the files that name them.
    pub fn source(mut self, path: impl Into<String>, text: impl Into<String>) -> Self {
        self.sources.push((path.into(), text.into()));
        self
    }

    /// The crates to build, the first being the root crate. Each crate root is read from the
    /// virtual sources when any `source` was given, else from disk; a graph replaces `root_file`.
    /// An empty graph is no graph.
    pub fn crates(mut self, graph: CrateGraph) -> Self {
        self.graph = graph;
        self
    }

    /// The root file, read from disk with the files its `mod` items name. A
    /// root file replaces the virtual sources.
    pub fn root_file(mut self, path: impl Into<PathBuf>) -> Self {
        self.root_file = Some(path.into());
        self
    }

    /// Parse every file and assemble the design. Files are numbered the project's first (the root,
    /// then the files it loads), then the standard library's. A parse error never stops the build:
    /// the recovered tree is kept and each diagnostic is listed with its file.
    pub fn build(self) -> Design {
        let mut design = Design {
            files: Vec::new(),
            crates: Vec::new(),
            root_crate: CrateId(0),
            std_crate: CrateId(0),
            declarations: Vec::new(),
            expressions: Vec::new(),
            statements: Vec::new(),
            patterns: Vec::new(),
            types: Vec::new(),
            paths: Vec::new(),
            diagnostics: Vec::new(),
            index: Default::default(),
            expression_parent: Vec::new(),
            expression_statement: Vec::new(),
            bundle_leaves: Default::default(),
            names: NameTables::default(),
            language_items: LanguageItemCell::default(),
            implementations: ImplementationCell::default(),
        };
        if !self.graph.crates().is_empty() {
            let mut memory = MemorySources::new();
            for (path, text) in &self.sources {
                memory.insert(path, text.as_str());
            }
            let from_memory = !self.sources.is_empty();
            let provider: &dyn SourceProvider = if from_memory { &memory } else { &DiskSources };
            for node in self.graph.crates() {
                let file_name = if from_memory {
                    node.root.display().to_string()
                } else {
                    node.root.file_name().map_or_else(|| node.root.display().to_string(), |n| n.to_string_lossy().into_owned())
                };
                design.add_crate(&node.name, &file_name, node.root.clone(), provider.read(&node.root), provider, node.dependencies.clone());
            }
        } else if let Some(path) = &self.root_file {
            let bytes = DiskSources.read(path);
            let file_name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
            let (name, reserved) = CrateGraph::crate_name_of(path);
            let id = design.add_crate(&name, &file_name, path.clone(), bytes, &DiskSources, Vec::new());
            design.report_reserved_stem(id, reserved);
        } else {
            let mut memory = MemorySources::new();
            for (path, text) in &self.sources {
                memory.insert(path, text.as_str());
            }
            let empty = (String::new(), String::new());
            let (name, text) = self.sources.first().unwrap_or(&empty);
            let (crate_name, reserved) = CrateGraph::crate_name_of(Path::new(name));
            let id = design.add_crate(&crate_name, name, PathBuf::from(name), Some(text.clone().into_bytes()), &memory, Vec::new());
            design.report_reserved_stem(id, reserved);
        }
        design.add_std(&self.std_sources);
        super::resolve::NameResolution::new(&mut design).run();
        design.language_items();
        design
    }
}

impl Design {
    /// `E0171` at the root file of `id` when its stem was reserved (see `CrateGraph::crate_name_of`).
    fn report_reserved_stem(&mut self, id: CrateId, reserved: Option<String>) {
        let Some(stem) = reserved else { return };
        let file = self.crates[id.index()].root_file;
        let name = self.crates[id.index()].name.clone();
        let message = format!("the root file stem `{stem}` is no crate name: it is a keyword, `std` or `_`; the crate is named `{name}`");
        self.push_diagnostic(file, Diagnostic::new("E0171", message, Span::new(0, 0), "rename the file"));
    }

    /// Lower the standard library after every project file: `given` when not empty, else the
    /// embedded tree. Its own provider keeps its `mod` lookups apart from the project's. A file of
    /// it is read only when a file already read names its namespace (§3.6.2): the root, and the
    /// files [`StandardLibraryReach`] reaches from the project's files and the language items.
    fn add_std(&mut self, given: &[(String, String)]) {
        let files: Vec<(&str, &str)> =
            if given.is_empty() { super::standard_library::EMBEDDED.to_vec() } else { given.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect() };
        let mut memory = MemorySources::new();
        for (path, text) in &files {
            memory.insert(path, *text);
        }
        let (path, text) = files[0];
        let mut reach = StandardLibraryReach::new(self.files.iter().map(|file| (&file.ast, file.text.as_str())));
        reach.open(Path::new(path), text.as_bytes(), &memory);
        let id = CrateId(self.crates.len() as u32);
        let file = self.add_file(path, PathBuf::from(path), text.as_bytes(), id, &memory, Some(&mut reach));
        let root = self.file_root(file);
        self.crates.push(CrateData { name: "std".to_string(), root_file: file, root, dependencies: Vec::new() });
        self.std_crate = id;
    }

    /// Lower the crate whose root file is `path`, registered as `file_name` (`bytes` is none when it cannot be read: the
    /// crate is then empty, with one `E0161`) and store it. Returns its id.
    fn add_crate(&mut self, name: &str, file_name: &str, path: PathBuf, bytes: Option<Vec<u8>>, provider: &dyn SourceProvider, dependencies: Vec<DependencyData>) -> CrateId {
        let id = CrateId(self.crates.len() as u32);
        let file = self.add_file(file_name, path.clone(), bytes.as_deref().unwrap_or_default(), id, provider, None);
        if bytes.is_none() {
            let message = format!("cannot read the root file `{}`", path.display());
            self.push_diagnostic(file, Diagnostic::new("E0161", message, Span::new(0, 0), "unreadable file"));
        }
        let root = self.file_root(file);
        self.crates.push(CrateData { name: name.to_string(), root_file: file, root, dependencies });
        id
    }

    /// Parses and lowers a source file, records diagnostics and returns its id. A root of `std`
    /// is taken as `standard_library` parsed it when it read it.
    fn add_file(&mut self, name: &str, path: PathBuf, bytes: &[u8], crate_id: CrateId, provider: &dyn SourceProvider, mut standard_library: Option<&mut StandardLibraryReach>) -> FileId {
        let id = FileId(self.files.len() as u32);
        let read = standard_library.as_mut().and_then(|reach| reach.take_parsed(&path, provider));
        let parsed = read.unwrap_or_else(|| msl::parser::SourceParser::parse_bytes(bytes));
        for diagnostic in parsed.diagnostics {
            self.diagnostics.push(DesignDiagnostic { file: id, diagnostic });
        }
        let tree = SourceFileData::compact(parsed.file);
        let root = self.push_declaration(DeclarationData {
            kind: DeclarationKind::Namespace(NamespaceData { origin: NamespaceOrigin::Root }),
            name: None,
            parent: None,
            children: Vec::new(),
            file: id,
            span: tree.span.0,
            generics_span: None,
            public: true,
            meta: PomMetadata::default(),
        });
        self.files.push(SourceFileData {
            name: name.to_string(),
            path: Some(path.clone()),
            crate_id,
            text: String::from_utf8_lossy(bytes).into_owned(),
            ast: ast::File { inner_docs: Vec::new(), items: Vec::new(), span: tree.span },
            root,
        });
        Lowerer::lower_file(self, id, root, &tree, provider, path, standard_library);
        self.keep_syntax_tree(id, tree);
        id
    }
}

impl Design {
    /// The values of the arguments of the call `call`, in the order written; none for any other expression.
    pub(crate) fn written_arguments(&self, call: BodyExpressionId) -> Vec<BodyExpressionId> {
        match &self.expression_node(call).kind {
            BodyExpressionKind::Call { arguments, .. } | BodyExpressionKind::MethodCall { arguments, .. } => arguments.iter().map(|argument| argument.value).collect(),
            _ => Vec::new(),
        }
    }

    /// The slots of the call `call`, by position in `slots`, in the order they are evaluated (§3.2.17): one that no written argument
    /// binds (the receiver of a method) first, then the written arguments as written; a slot left out evaluates nothing and is last.
    pub(crate) fn evaluation_order(&self, call: BodyExpressionId, slots: &[Option<BodyExpressionId>]) -> Vec<usize> {
        let written = self.written_arguments(call);
        let mut order: Vec<usize> = (0..slots.len()).collect();
        order.sort_by_key(|slot| match slots[*slot] {
            Some(argument) => written.iter().position(|value| *value == argument).map_or(0, |position| position + 1),
            None => usize::MAX,
        });
        order
    }
}
