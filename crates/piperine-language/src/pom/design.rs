//! The owning [`Design`] and the builder that makes it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Serialize};

use super::Design;
use super::body::{BodyArgument, BodyExpressionKind, ExpressionNode, PatternNode, PathNode, PathSegment, StatementNode, TypeNode};
use super::declaration::{DeclarationData, DeclarationKind, FnParamData, NamespaceData, NamespaceOrigin};
use super::crates::{CrateData, CrateGraph, DependencyData};
use super::ids::{CrateId, DeclarationId, BodyExpressionId, FileId, PatternId, PathId, BodyStatementId, BodyTypeId};
use super::index::{ImplementationIndex, IndexBuilder, PomIndex};
use super::language_items::{LanguageItem, LanguageItems};
use super::resolution::PomResolution;
use super::lower::Lowerer;
use super::source::{DiskSources, MemorySources, SourceProvider};
use super::standard_library::StandardLibraryReach;
use crate::msl::Span;
use super::meta::PomMetadata;
use crate::msl::{self, Diagnostic};

/// A source file as the design stores it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceFileData {
    /// As registered, or the file name on disk.
    pub name: String,
    /// The path it was read from (virtual or on disk).
    pub path: Option<PathBuf>,
    /// The crate the file belongs to.
    pub crate_id: CrateId,
    /// Source text as loaded.
    pub text: String,
    /// The file's `Namespace` declaration.
    pub root: DeclarationId,
}

/// A diagnostic and the file it was found in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesignDiagnostic {
    /// File containing the diagnostic's spans.
    pub file: FileId,
    /// The diagnostic reported for the file.
    pub diagnostic: Diagnostic,
}

/// A table derived from the design: built on first use, so a design read from JSON has it too, and never part of the
/// serialized form or of equality, as it follows from the declarations; a copy of a design builds its own.
pub(super) struct Derived<T>(OnceLock<T>);

impl<T> Default for Derived<T> {
    fn default() -> Self {
        Derived(OnceLock::new())
    }
}

impl<T> Clone for Derived<T> {
    fn clone(&self) -> Self {
        Derived::default()
    }
}

impl<T> std::fmt::Debug for Derived<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Derived")
    }
}

impl<T> PartialEq for Derived<T> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// Declaration ids in arena (source) order under each key: the by-name tables behind `Design::module` and of the signals
/// of a module.
pub(super) struct Tables {
    /// Every named declaration, by its name.
    pub by_name: BTreeMap<String, Vec<DeclarationId>>,
    /// Ports, params and signals, by the module they belong to (through
    /// generation) and their name.
    pub members: BTreeMap<(DeclarationId, String), Vec<DeclarationId>>,
    /// The params each declaration writes, and its generic parameters, each list in source order: a module with many
    /// declarations is asked for them once for each instance it places, so they are not found by a walk of its
    /// children each time. A declaration that writes none has no entry.
    pub params: BTreeMap<DeclarationId, Vec<DeclarationId>>,
    pub generic_params: BTreeMap<DeclarationId, Vec<DeclarationId>>,
}

impl Design {
    /// The path argument of `expr` when it is a call of `std`'s `include_str` (§20): `include_str(path)`, the path any
    /// expression of stage `const` (a literal, a `const`, ..), which the elaborator reads as a text.
    pub fn include_str_argument(&self, expr: BodyExpressionId) -> Option<BodyExpressionId> {
        let BodyExpressionKind::Call { callee, arguments: args, .. } = &self.expression_node(expr).kind else { return None };
        let BodyExpressionKind::Path(path) = &self.expression_node(*callee).kind else { return None };
        let Some(PomResolution::Declaration(function)) = self.path_node(*path).segments.last().map(|segment| segment.resolution) else { return None };
        if self.language_items().item(function) != Some(LanguageItem::IncludeStr) {
            return None;
        }
        match args.as_slice() {
            [BodyArgument { name: None, forward: false, value, .. }] => Some(*value),
            _ => None,
        }
    }

    /// The declarations of `std` the compiler gives a meaning to, each found once by its `std` path.
    pub fn language_items(&self) -> &LanguageItems {
        self.language_items.0.get_or_init(|| LanguageItems::of(self))
    }

    /// The reverse tables: who names, writes and places each declaration, built the first time a resolved design is asked.
    pub(crate) fn index(&self) -> &PomIndex {
        self.index.0.get_or_init(|| IndexBuilder::new(self).build())
    }

    /// The `let` statement of a block whose pattern binds the name `binding`; `None` for any other name.
    pub(crate) fn let_statement(&self, binding: DeclarationId) -> Option<BodyStatementId> {
        self.index().let_statement(binding)
    }

    /// Whether `declaration` is written in the crate `std`.
    pub fn is_declared_in_std(&self, declaration: DeclarationId) -> bool {
        self.file_data(self.declaration_data(declaration).file).crate_id == self.std_crate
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
        self.implementations = Derived::default();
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
            let mut params: BTreeMap<DeclarationId, Vec<DeclarationId>> = BTreeMap::new();
            let mut generic_params: BTreeMap<DeclarationId, Vec<DeclarationId>> = BTreeMap::new();
            for (i, d) in self.declarations.iter().enumerate() {
                for child in &d.children {
                    let table = match self.declarations[child.index()].kind {
                        DeclarationKind::Param(_) => &mut params,
                        DeclarationKind::GenericParam(_) => &mut generic_params,
                        _ => continue,
                    };
                    table.entry(DeclarationId(i as u32)).or_default().push(*child);
                }
            }
            Tables { by_name, members, params, generic_params }
        })
    }

    /// The params `declaration` writes, in source order.
    pub(crate) fn written_params(&self, declaration: DeclarationId) -> &[DeclarationId] {
        self.tables().params.get(&declaration).map_or(&[], Vec::as_slice)
    }

    /// The generic parameters `declaration` writes, in source order.
    pub(crate) fn written_generic_params(&self, declaration: DeclarationId) -> &[DeclarationId] {
        self.tables().generic_params.get(&declaration).map_or(&[], Vec::as_slice)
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

    /// Whether the grammar refused one of the files: the diagnostics of a design whose files all parse are of names,
    /// files and declarations.
    pub fn syntax_refused(&self) -> bool {
        self.syntax_refused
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

    /// Records a diagnostic together with the file containing its spans.
    pub(crate) fn push_diagnostic(&mut self, file: FileId, diagnostic: Diagnostic) {
        self.diagnostics.push(DesignDiagnostic { file, diagnostic });
    }

    /// Records a diagnostic of the grammar, as [`Design::push_diagnostic`] does.
    pub(crate) fn push_syntax_diagnostic(&mut self, file: FileId, diagnostic: Diagnostic) {
        self.syntax_refused = true;
        self.push_diagnostic(file, diagnostic);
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

    /// The source text of an expression of this design; empty for one no source writes.
    pub(crate) fn written_text(&self, id: BodyExpressionId) -> &str {
        let node = self.expression_node(id);
        self.file_data(self.declaration_data(node.owner).file).text.get(node.span.range()).unwrap_or_default()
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

    /// The expression `expr` is a direct child of, `None` for one that is the own expression of a statement or a declaration.
    pub fn parent_expression(&self, expr: BodyExpressionId) -> Option<BodyExpressionId> {
        self.expression_parent.get(expr.index()).copied().flatten()
    }

    /// The statement `expr` is an own expression of (the initial value of a `let`, the expression of an expression statement).
    pub fn enclosing_statement(&self, expr: BodyExpressionId) -> Option<BodyStatementId> {
        self.expression_statement.get(expr.index()).copied().flatten()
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
        if cfg!(debug_assertions) {
            self.reads.0.get_or_init(Default::default).fetch_add(1, Ordering::Relaxed);
        }
        &self.declarations[id.index()]
    }

    /// How many times a declaration of this design was read so far, in a build with debug assertions; 0 in any other. A
    /// count of the work the front end does, the same on every machine.
    pub fn declaration_reads(&self) -> usize {
        self.reads.0.get().map_or(0, |reads| reads.load(Ordering::Relaxed))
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
    whole_library: bool,
}

impl DesignBuilder {
    /// A virtual file of the standard library, replacing the embedded one: the first is its root,
    /// the others are found by the `mod` items of the files that name them. The `pub` items of the
    /// namespace `prelude` of the root are visible in every file.
    pub fn std_source(mut self, path: impl Into<String>, text: impl Into<String>) -> Self {
        self.std_sources.push((path.into(), text.into()));
        self
    }

    /// Read every file of the standard library, whether or not a file names its namespace (§3.6.2): what a tool
    /// that lists the library, or looks one of its items up by name, asks. A design read this way means what the same
    /// design read on demand means, and costs the reading of the whole library.
    pub fn whole_library(mut self) -> Self {
        self.whole_library = true;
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
        piperine_ir::CompileStack::run(|| self.build_on_its_stack())
    }

    /// [`build`](Self::build), on the stack of a compile.
    fn build_on_its_stack(self) -> Design {
        let mut reach = if self.whole_library { StandardLibraryReach::whole() } else { StandardLibraryReach::new() };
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
            syntax_refused: false,
            index: Derived::default(),
            expression_parent: Vec::new(),
            expression_statement: Vec::new(),
            bundle_leaves: Default::default(),
            constant_names: Default::default(),
            names: Derived::default(),
            language_items: Derived::default(),
            implementations: Derived::default(),
            reads: Derived::default(),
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
                design.add_crate(&node.name, &file_name, node.root.clone(), provider.read(&node.root), provider, node.dependencies.clone(), &mut reach);
            }
        } else if let Some(path) = &self.root_file {
            let bytes = DiskSources.read(path);
            let file_name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
            let name = CrateGraph::crate_name_of(path);
            design.add_crate(&name, &file_name, path.clone(), bytes, &DiskSources, Vec::new(), &mut reach);
        } else {
            let mut memory = MemorySources::new();
            for (path, text) in &self.sources {
                memory.insert(path, text.as_str());
            }
            let empty = (String::new(), String::new());
            let (name, text) = self.sources.first().unwrap_or(&empty);
            let crate_name = CrateGraph::crate_name_of(Path::new(name));
            design.add_crate(&crate_name, name, PathBuf::from(name), Some(text.clone().into_bytes()), &memory, Vec::new(), &mut reach);
        }
        design.add_std(&self.std_sources, reach);
        super::resolve::NameResolution::new(&mut design).run();
        design.language_items();
        design
    }
}

impl Design {
    /// Lower the standard library after every project file: `given` when not empty, else the
    /// embedded tree. Its own provider keeps its `mod` lookups apart from the project's. A file of
    /// it is read only when a file already read names its namespace (§3.6.2): the root, and the
    /// files [`StandardLibraryReach`] reaches from the project's files and the language items.
    fn add_std(&mut self, given: &[(String, String)], mut reach: StandardLibraryReach) {
        let files: Vec<(&str, &str)> =
            if given.is_empty() { super::standard_library::EMBEDDED.to_vec() } else { given.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect() };
        let mut memory = MemorySources::new();
        for (path, text) in &files {
            memory.insert(path, *text);
        }
        let (path, text) = files[0];
        reach.open(Path::new(path), text.as_bytes(), &memory);
        let id = CrateId(self.crates.len() as u32);
        let file = self.add_file(path, PathBuf::from(path), text.as_bytes(), id, &memory, &mut reach);
        let root = self.file_root(file);
        self.crates.push(CrateData { name: "std".to_string(), root_file: file, root, dependencies: Vec::new() });
        self.std_crate = id;
    }

    /// Lower the crate whose root file is `path`, registered as `file_name` (`bytes` is none when it cannot be read: the
    /// crate is then empty, with one `E0161`) and store it. Returns its id.
    fn add_crate(&mut self, name: &str, file_name: &str, path: PathBuf, bytes: Option<Vec<u8>>, provider: &dyn SourceProvider, dependencies: Vec<DependencyData>, reach: &mut StandardLibraryReach) -> CrateId {
        let id = CrateId(self.crates.len() as u32);
        let file = self.add_file(file_name, path.clone(), bytes.as_deref().unwrap_or_default(), id, provider, reach);
        if bytes.is_none() {
            let message = format!("cannot read the root file `{}`", path.display());
            self.push_diagnostic(file, Diagnostic::new("E0161", message, Span::new(0, 0), "unreadable file"));
        }
        let root = self.file_root(file);
        self.crates.push(CrateData { name: name.to_string(), root_file: file, root, dependencies });
        id
    }

    /// Parses and lowers a source file, records diagnostics and returns its id. A root of `std`
    /// is taken as `reach` parsed it when it read it; the names of a project's file are told to `reach`.
    fn add_file(&mut self, name: &str, path: PathBuf, bytes: &[u8], crate_id: CrateId, provider: &dyn SourceProvider, reach: &mut StandardLibraryReach) -> FileId {
        let id = FileId(self.files.len() as u32);
        let parsed = reach.take_parsed(&path, provider).unwrap_or_else(|| Arc::new(msl::parser::SourceParser::parse_bytes(bytes)));
        for diagnostic in &parsed.diagnostics {
            self.push_syntax_diagnostic(id, diagnostic.clone());
        }
        let tree = &parsed.file;
        let text = String::from_utf8_lossy(bytes).into_owned();
        reach.note_project_file(tree, &text);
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
            text,
            root,
        });
        Lowerer::lower_file(self, id, root, tree, provider, path, reach);
        id
    }
}
