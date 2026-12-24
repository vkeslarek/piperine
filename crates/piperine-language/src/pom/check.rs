//! `Design::check`: the invariants the lowering promises, verified over the
//! arenas. Every id a node holds is in range, every owner exists, every
//! resolved link points at a declaration, parent and child links agree, and
//! each declaration is reachable from a file root exactly once.

use std::collections::BTreeSet;

use super::body::{BodyArgument, BodyExpressionKind, BodyFieldInitializer, GenericArgumentNode, GenericArgumentsNode, BodyPatternKind, PathNode, BodyStatementKind, BodyTypeKind};
use super::body::BlockNode;
use super::declaration::{
    DeclarationKind, GenerationElseNode, GenerationData, GenericParamData, NamespaceOrigin,
};
use super::Design;
use super::ids::{CrateId, DeclarationId, BodyExpressionId, PatternId, PathId, BodyStatementId, BodyTypeId};
use super::meta::{AttributeArgumentNode, AttributeInputNode, PomMetadata};
use super::resolution::{CallClass, PomResolution, StructClass};

/// Every arena id and resolved link one node or declaration holds.
#[derive(Default)]
pub(super) struct Refs {
    expressions: Vec<BodyExpressionId>,
    statements: Vec<BodyStatementId>,
    patterns: Vec<PatternId>,
    types: Vec<BodyTypeId>,
    paths: Vec<PathId>,
    declarations: Vec<DeclarationId>,
    /// Declarations that resolved names point at.
    resolved: Vec<DeclarationId>,
}

impl Refs {
    /// The one expression `expression`.
    pub(super) fn of_expression(expression: BodyExpressionId) -> Refs {
        Refs { expressions: vec![expression], ..Refs::default() }
    }

    /// The one declaration `declaration`.
    pub(super) fn of_declaration(declaration: DeclarationId) -> Refs {
        Refs { declarations: vec![declaration], ..Refs::default() }
    }

    /// Every path written at or under what this holds, each once, in source order: those of types, patterns, generic arguments and
    /// the items of a block included.
    pub(super) fn paths_under(mut self, design: &Design) -> Vec<PathId> {
        let mut found: Vec<PathId> = Vec::new();
        // a pattern names its bindings and a binding its pattern, so a declaration is entered once
        let mut entered = BTreeSet::new();
        while self.holds_a_node() {
            let mut inside = Refs::default();
            self.expressions.iter().for_each(|expression| inside.expression(&design.expression_node(*expression).kind));
            self.statements.iter().for_each(|statement| inside.statement(&design.statement_node(*statement).kind));
            self.patterns.iter().for_each(|pattern| inside.pattern(&design.pattern_node(*pattern).kind));
            self.types.iter().for_each(|written| inside.value_type(&design.type_node(*written).kind));
            self.paths.iter().for_each(|path| inside.path(design.path_node(*path)));
            for declaration in self.declarations.iter().filter(|declaration| entered.insert(**declaration)) {
                let data = design.declaration_data(*declaration);
                inside.declaration(&data.kind);
                inside.declarations.extend(&data.children);
            }
            found.extend(&self.paths);
            self = inside;
        }
        found.sort_by_key(|path| (design.path_node(*path).span.start, *path));
        found.dedup();
        found
    }

    /// Whether a node is left to enter; a link to a declaration written elsewhere is none.
    fn holds_a_node(&self) -> bool {
        !(self.expressions.is_empty() && self.statements.is_empty() && self.patterns.is_empty() && self.types.is_empty() && self.paths.is_empty() && self.declarations.is_empty())
    }

    /// Records a resolved declaration link for range checking.
    fn resolution(&mut self, r: &PomResolution) {
        if let PomResolution::Declaration(d) = r {
            self.resolved.push(*d);
        }
    }

    /// Records the statements held by a block.
    fn block(&mut self, b: &BlockNode) {
        self.statements.extend(&b.statements);
    }

    /// Records the type and expression references in generic arguments.
    fn generic_arguments(&mut self, g: &GenericArgumentsNode) {
        match g {
            GenericArgumentsNode::Angle { arguments: args, .. } => {
                for a in args {
                    match a {
                        GenericArgumentNode::Type(t) => self.types.push(*t),
                        GenericArgumentNode::Const(e) => self.expressions.push(*e),
                    }
                }
            }
            GenericArgumentsNode::Parenthesized { inputs, output, .. } => {
                self.types.extend(inputs);
                self.types.extend(output);
            }
        }
    }

    /// Records call argument values and their resolved declarations.
    fn arguments(&mut self, args: &[BodyArgument]) {
        for a in args {
            self.expressions.push(a.value);
            self.resolution(&a.resolution);
        }
    }

    /// Records initializer values and their resolved declarations.
    fn initializers(&mut self, fields: &[BodyFieldInitializer]) {
        for f in fields {
            self.expressions.push(f.value);
            self.resolution(&f.resolution);
        }
    }

    /// Records paths and expressions referenced by attributes.
    fn meta(&mut self, meta: &PomMetadata) {
        for a in &meta.attributes {
            self.paths.push(a.path);
            match &a.input {
                AttributeInputNode::None => {}
                AttributeInputNode::Eq(e) => self.expressions.push(*e),
                AttributeInputNode::List(args) => {
                    for arg in args {
                        if let AttributeArgumentNode::Path(p) = arg {
                            self.paths.push(*p);
                        }
                    }
                }
            }
        }
    }

    /// Records generic arguments and resolved declarations from path segments.
    fn path(&mut self, p: &PathNode) {
        for s in &p.segments {
            if let Some(a) = &s.arguments {
                self.generic_arguments(a);
            }
            self.resolution(&s.resolution);
        }
    }

    /// Records the arena references and resolved links held by an expression.
    fn expression(&mut self, kind: &BodyExpressionKind) {
        match kind {
            BodyExpressionKind::Literal(_) | BodyExpressionKind::Continue | BodyExpressionKind::Error => {}
            BodyExpressionKind::Path(p) => self.paths.push(*p),
            BodyExpressionKind::Unary { expression: expr, .. } | BodyExpressionKind::Parenthesized(expr) | BodyExpressionKind::Try(expr) => self.expressions.push(*expr),
            BodyExpressionKind::Binary { left: lhs, right: rhs, .. } | BodyExpressionKind::Assign { left: lhs, right: rhs, .. } => self.expressions.extend([*lhs, *rhs]),
            BodyExpressionKind::Cast { expression: expr, value_type: ty } => {
                self.expressions.push(*expr);
                self.types.push(*ty);
            }
            BodyExpressionKind::Call { callee, arguments: args, params, class } => {
                self.expressions.push(*callee);
                self.arguments(args);
                if let Some(p) = params {
                    self.initializers(p);
                }
                match class {
                    CallClass::Instance { module, via } => self.resolved.extend(module.iter().chain(via)),
                    CallClass::Unclassified | CallClass::Function => {}
                }
            }
            BodyExpressionKind::MethodCall { receiver: recv, generics, arguments: args, resolution: res, .. } => {
                self.expressions.push(*recv);
                if let Some(g) = generics {
                    self.generic_arguments(g);
                }
                self.arguments(args);
                self.resolution(res);
            }
            BodyExpressionKind::Field { expression: expr, resolution: res, .. } => {
                self.expressions.push(*expr);
                self.resolution(res);
            }
            BodyExpressionKind::Index { expression: expr, index } => self.expressions.extend([*expr, *index]),
            BodyExpressionKind::Range { low: lo, high: hi, .. } => self.expressions.extend(lo.iter().chain(hi)),
            BodyExpressionKind::Tuple(items) | BodyExpressionKind::Array(items) => self.expressions.extend(items),
            BodyExpressionKind::ArrayRepeat { element: elem, len } => self.expressions.extend([*elem, *len]),
            BodyExpressionKind::Struct { path, fields, class } => {
                self.paths.push(*path);
                self.initializers(fields);
                if let StructClass::Template(d) = class {
                    self.resolved.push(*d);
                }
            }
            BodyExpressionKind::Block(b) | BodyExpressionKind::Loop { body: b } => self.block(b),
            BodyExpressionKind::If { condition: cond, then, else_ } => {
                self.expressions.push(*cond);
                self.block(then);
                self.expressions.extend(else_);
            }
            BodyExpressionKind::Let { pattern: pat, expression: expr } => {
                self.patterns.push(*pat);
                self.expressions.push(*expr);
            }
            BodyExpressionKind::Match { scrutinee, arms } => {
                self.expressions.push(*scrutinee);
                for a in arms {
                    self.meta(&a.meta);
                    self.patterns.push(a.pattern);
                    self.expressions.extend(a.guard.iter().chain([&a.body]));
                }
            }
            BodyExpressionKind::While { condition: cond, body } => {
                self.expressions.push(*cond);
                self.block(body);
            }
            BodyExpressionKind::For { pattern: pat, iter, body } => {
                self.patterns.push(*pat);
                self.expressions.push(*iter);
                self.block(body);
            }
            BodyExpressionKind::Break(v) | BodyExpressionKind::Return(v) => self.expressions.extend(v),
            BodyExpressionKind::Closure { params, return_type: ret, body, .. } => {
                for p in params {
                    self.patterns.push(p.pattern);
                    self.types.extend(p.value_type);
                }
                self.types.extend(ret);
                self.expressions.push(*body);
            }
        }
    }

    /// Records the arena references held by a statement.
    fn statement(&mut self, kind: &BodyStatementKind) {
        match kind {
            BodyStatementKind::Let { pattern: pat, value_type: ty, initial_value: init, else_ } => {
                self.patterns.push(*pat);
                self.types.extend(ty);
                self.expressions.extend(init);
                if let Some(b) = else_ {
                    self.block(b);
                }
            }
            BodyStatementKind::Expression { expression: expr, .. } => self.expressions.push(*expr),
            BodyStatementKind::Item(d) | BodyStatementKind::Signal(d) | BodyStatementKind::Reaction(d) => self.declarations.push(*d),
            BodyStatementKind::Contribution { left: lhs, right: rhs } => self.expressions.extend([*lhs, *rhs]),
            BodyStatementKind::Commit { place, value, after } => {
                self.expressions.extend([*place, *value]);
                self.expressions.extend(after);
            }
            BodyStatementKind::Empty => {}
        }
    }

    /// Records the arena references held by a pattern, including its bindings.
    fn pattern(&mut self, kind: &BodyPatternKind) {
        match kind {
            BodyPatternKind::Wild | BodyPatternKind::Rest => {}
            BodyPatternKind::Identifier { sub, binding, .. } => {
                self.patterns.extend(sub);
                self.declarations.push(*binding);
            }
            BodyPatternKind::Literal(e) => self.expressions.push(*e),
            BodyPatternKind::Path(p) => self.paths.push(*p),
            BodyPatternKind::Tuple(items) | BodyPatternKind::Or(items) | BodyPatternKind::Array(items) => self.patterns.extend(items),
            BodyPatternKind::TupleStruct { path, patterns: pats } => {
                self.paths.push(*path);
                self.patterns.extend(pats);
            }
            BodyPatternKind::Struct { path, fields, .. } => {
                self.paths.push(*path);
                for f in fields {
                    self.patterns.extend(f.pattern);
                    self.declarations.extend(f.binding);
                }
            }
            BodyPatternKind::Range { low: lo, high: hi, .. } => self.expressions.extend(lo.iter().chain(hi)),
        }
    }

    /// Records the arena references held by a written value type.
    fn value_type(&mut self, kind: &BodyTypeKind) {
        match kind {
            BodyTypeKind::Path(p) => self.paths.push(*p),
            BodyTypeKind::Array { element: elem, len } => {
                self.types.push(*elem);
                self.expressions.push(*len);
            }
            BodyTypeKind::Flip(t) | BodyTypeKind::Optional(t) => self.types.push(*t),
            BodyTypeKind::Tuple(items) => self.types.extend(items),
            BodyTypeKind::FnPointer { params, return_type: ret } => {
                self.types.extend(params);
                self.types.extend(ret);
            }
            BodyTypeKind::Infer => {}
        }
    }

    /// Records the arena references and resolved links held by a declaration payload.
    fn declaration(&mut self, kind: &DeclarationKind) {
        match kind {
            DeclarationKind::Namespace(_) | DeclarationKind::Struct(_) | DeclarationKind::Enum(_) | DeclarationKind::Error => {}
            DeclarationKind::Use(u) => self.paths.extend(u.imports.iter().map(|i| i.path)),
            DeclarationKind::Const(c) => {
                self.types.push(c.value_type);
                self.expressions.extend(c.value);
            }
            DeclarationKind::Fn(f) => {
                self.types.extend(f.return_type);
                self.expressions.extend(f.where_);
                if let Some(b) = &f.body {
                    self.block(b);
                }
            }
            DeclarationKind::FnParam(p) => {
                if let super::declaration::FnParamData::Named { value_type: ty } | super::declaration::FnParamData::Variadic { value_type: ty } = p {
                    self.types.push(*ty);
                }
            }
            DeclarationKind::Field(f) => {
                self.types.push(f.value_type);
                self.expressions.extend(f.initial_value);
            }
            DeclarationKind::Variant(v) => self.expressions.extend(v.discriminant),
            DeclarationKind::Trait(t) => self.paths.extend(&t.supertraits),
            DeclarationKind::Impl(i) => {
                self.paths.extend(i.trait_);
                self.types.push(i.self_value_type);
            }
            DeclarationKind::GenericParam(g) => match g {
                GenericParamData::Type { bounds, default } => {
                    self.paths.extend(bounds);
                    self.types.extend(default);
                }
                GenericParamData::Const { value_type: ty, default } => {
                    self.types.push(*ty);
                    self.expressions.extend(default);
                }
            },
            DeclarationKind::Nature(_) => {}
            DeclarationKind::Alias(a) => {
                self.paths.push(a.target);
                self.initializers(a.bindings.as_deref().unwrap_or(&[]));
            }
            DeclarationKind::Module(m) => {
                self.types.extend(m.return_type);
                self.expressions.extend(m.where_.iter().chain(&m.result));
                self.expressions.extend(&m.instances);
                self.resolved.extend(&m.behaviors);
            }
            DeclarationKind::Port(p) => {
                self.types.push(p.value_type);
                self.expressions.extend(p.default);
            }
            DeclarationKind::Param(p) => {
                self.types.push(p.value_type);
                self.expressions.extend(p.default.iter().chain(&p.where_));
            }
            DeclarationKind::Signal(s) => {
                self.types.push(s.value_type);
                self.expressions.extend(s.initial_value.into_iter().chain(s.where_));
            }
            DeclarationKind::Let(l) => {
                self.patterns.push(l.pattern);
                self.expressions.push(l.value);
            }
            DeclarationKind::Binding(b) => self.patterns.push(b.pattern),
            DeclarationKind::Definition(d) => {
                self.expressions.extend([d.place, d.value]);
                self.expressions.extend(d.after);
            }
            DeclarationKind::Generation(g) => match g {
                GenerationData::For { pattern: pat, iter, body } => {
                    self.patterns.push(*pat);
                    self.expressions.push(*iter);
                    self.declarations.extend(body);
                }
                GenerationData::If { condition: cond, then, else_ } => {
                    self.expressions.push(*cond);
                    self.declarations.extend(then);
                    match else_ {
                        Some(GenerationElseNode::Block(items)) => self.declarations.extend(items),
                        Some(GenerationElseNode::If(d)) => self.declarations.push(*d),
                        None => {}
                    }
                }
            },
            DeclarationKind::Behavior(b) => {
                self.paths.push(b.target);
                self.statements.extend(&b.body);
                self.resolved.extend(b.module);
            }
            DeclarationKind::Reaction(r) => {
                self.expressions.push(r.event);
                self.block(&r.body);
            }
        }
    }
}

impl Design {
    /// The internal inconsistencies of the arenas, one message each; empty
    /// when the design is well formed.
    pub fn check(&self) -> Vec<String> {
        let mut problems = Vec::new();
        self.check_crates(&mut problems);
        self.check_links(&mut problems);
        self.index.check(self, &mut problems);
        self.check_nodes(&mut problems);
        self.check_reachability(&mut problems);
        // The parent table is read through the nodes, so it is checked once every id is known to be in range.
        if problems.is_empty() {
            self.check_parents(&mut problems);
        }
        problems
    }

    /// `parent()` is the inverse of `children()`: the tables have one entry
    /// per node, and an expression's parent lists it among its children.
    fn check_parents(&self, problems: &mut Vec<String>) {
        if self.expression_parent.len() != self.expressions.len() || self.expression_statement.len() != self.expressions.len() {
            problems.push(format!("the parent tables hold {} and {} entries for {} expressions", self.expression_parent.len(), self.expression_statement.len(), self.expressions.len()));
            return;
        }
        for i in 0..self.expressions.len() {
            if let Some(p) = self.expression_parent[i].filter(|p| p.index() >= self.expressions.len()) {
                problems.push(format!("expression {i} names expression {} as its parent, which does not exist", p.0));
            }
            if let Some(st) = self.expression_statement[i].filter(|st| st.index() >= self.statements.len()) {
                problems.push(format!("expression {i} names statement {} as its statement, which does not exist", st.0));
            }
        }
        if !problems.is_empty() {
            return;
        }
        for (i, node) in self.expressions.iter().enumerate() {
            let id = BodyExpressionId(i as u32);
            for c in crate::pom::BodyWalk::new(self).expression_children(&node.kind) {
                if self.expression_parent[c.index()] != Some(id) {
                    problems.push(format!("expression {} is a child of expression {i} but names {:?} as its parent", c.0, self.expression_parent[c.index()]));
                }
            }
            if let Some(p) = self.expression_parent[i] {
                if !crate::pom::BodyWalk::new(self).expression_children(&self.expressions[p.index()].kind).contains(&id) {
                    problems.push(format!("expression {i} names expression {} as its parent, which does not list it", p.0));
                }
            }
            if let Some(s) = self.expression_statement[i] {
                if !crate::pom::BodyWalk::new(self).statement_own_expressions(s).contains(&id) {
                    problems.push(format!("expression {i} names statement {} as its statement, which does not hold it", s.0));
                }
            }
        }
    }

    /// The crate table: every crate link in range, each crate rooted at a file of its own whose
    /// root declaration is the crate's, and no dependency cycle.
    fn check_crates(&self, problems: &mut Vec<String>) {
        let n = self.crates.len();
        for (what, id) in [("root crate", self.root_crate), ("std crate", self.std_crate)] {
            if id.index() >= n {
                problems.push(format!("the {what} {} does not exist ({n} crates)", id.0));
            }
        }
        if n > 0 {
            if self.root_crate.index() != 0 {
                problems.push(format!("the root crate is crate {}: it must be the first", self.root_crate.0));
            }
            if self.std_crate.index() != n - 1 {
                problems.push(format!("the std crate is crate {}: it must be the last of {n}", self.std_crate.0));
            }
            if self.crates[n - 1].name != crate::msl::words::SourceWord::STD_CRATE {
                problems.push(format!("the last crate is named `{}`: it must be `std`", self.crates[n - 1].name));
            }
        }
        for (i, f) in self.files.iter().enumerate() {
            if f.crate_id.index() >= n {
                problems.push(format!("file {i}: crate {} does not exist ({n} crates)", f.crate_id.0));
            }
        }
        for (i, c) in self.crates.iter().enumerate() {
            let me = CrateId(i as u32);
            if c.root.index() >= self.declarations.len() {
                problems.push(format!("crate {i} ({}): root declaration {} does not exist", c.name, c.root.0));
            }
            if c.root_file.index() >= self.files.len() {
                problems.push(format!("crate {i} ({}): root file {} does not exist", c.name, c.root_file.0));
            } else {
                let file = &self.files[c.root_file.index()];
                if file.crate_id != me {
                    problems.push(format!("crate {i} ({}): its root file {} belongs to crate {}", c.name, c.root_file.0, file.crate_id.0));
                }
                if file.root != c.root {
                    problems.push(format!("crate {i} ({}): root declaration {} is not the root namespace {} of its root file", c.name, c.root.0, file.root.0));
                }
            }
            if let Some(d) = self.declarations.get(c.root.index()) {
                if !matches!(d.kind, DeclarationKind::Namespace(_)) {
                    problems.push(format!("crate {i} ({}): root declaration {} is not a namespace", c.name, c.root.0));
                }
            }
            for dep in &c.dependencies {
                if !super::crates::CrateGraph::is_crate_name(&dep.name) {
                    problems.push(format!("crate {i} ({}): the dependency name `{}` is no identifier, or a keyword, or `std`", c.name, dep.name));
                }
                if dep.crate_id.index() >= n {
                    problems.push(format!("crate {i} ({}): dependency `{}` names crate {}, which does not exist ({n} crates)", c.name, dep.name, dep.crate_id.0));
                }
            }
        }
        self.check_cycles(problems);
    }

    /// A depth-first walk over the stored edges with a visited set: each crate is entered once, and
    /// an edge back to a crate on the current path is a cycle.
    fn check_cycles(&self, problems: &mut Vec<String>) {
        // 0 unvisited, 1 on the current path, 2 done.
        let mut state = vec![0u8; self.crates.len()];
        for start in 0..self.crates.len() {
            if state[start] != 0 {
                continue;
            }
            let mut path = vec![(start, 0usize)];
            state[start] = 1;
            while let Some(&(at, next)) = path.last() {
                let deps = &self.crates[at].dependencies;
                let Some(dep) = deps.get(next) else {
                    state[at] = 2;
                    path.pop();
                    continue;
                };
                path.last_mut().expect("the path is not empty").1 += 1;
                let to = dep.crate_id.index();
                if to >= self.crates.len() {
                    continue;
                }
                match state[to] {
                    0 => {
                        state[to] = 1;
                        path.push((to, 0));
                    }
                    1 => {
                        let from = path.iter().position(|(c, _)| *c == to).unwrap_or(0);
                        let mut names: Vec<&str> = path[from..].iter().map(|(c, _)| self.crates[*c].name.as_str()).collect();
                        names.push(self.crates[to].name.as_str());
                        problems.push(format!("dependency cycle: {}", names.join(" -> ")));
                    }
                    _ => {}
                }
            }
        }
    }

    /// Parent and child links, spans and files of the declarations.
    fn check_links(&self, problems: &mut Vec<String>) {
        for (i, d) in self.declarations.iter().enumerate() {
            let id = DeclarationId(i as u32);
            if d.file.index() >= self.files.len() {
                problems.push(format!("{id:?}: file {:?} does not exist", d.file));
            } else if d.span.start > d.span.end || d.span.end > self.files[d.file.index()].text.len() {
                problems.push(format!("{id:?}: span {}..{} is outside its file", d.span.start, d.span.end));
            }
            if let DeclarationKind::Namespace(n) = &d.kind {
                if let NamespaceOrigin::External { file: Some(f) } = n.origin {
                    if f.index() >= self.files.len() {
                        problems.push(format!("{id:?}: loaded file {} does not exist", f.0));
                    }
                }
            }
            match d.parent {
                Some(p) if p.index() >= self.declarations.len() => problems.push(format!("{id:?}: parent {p:?} does not exist")),
                // a leaf of a bundle port or signal is no child: it is reached through its owner (`bundles.rs`)
                Some(p) if !self.declarations[p.index()].children.contains(&id) && self.leaf_owner(id).is_none() => {
                    problems.push(format!("{id:?}: not listed among the children of its parent {p:?}"))
                }
                _ => {}
            }
            for c in &d.children {
                match self.declarations.get(c.index()) {
                    None => problems.push(format!("{id:?}: child {c:?} does not exist")),
                    Some(child) if child.parent != Some(id) => {
                        problems.push(format!("{id:?}: child {c:?} names another parent"))
                    }
                    Some(_) => {}
                }
            }
        }
        for (i, f) in self.files.iter().enumerate() {
            if f.root.index() >= self.declarations.len() {
                problems.push(format!("file {i}: root {:?} does not exist", f.root));
            }
        }
    }

    /// Every id and every resolved link of every node and declaration.
    fn check_nodes(&self, problems: &mut Vec<String>) {
        let mut each = |what: String, owner: Option<DeclarationId>, refs: Refs| {
            if let Some(o) = owner {
                if o.index() >= self.declarations.len() {
                    problems.push(format!("{what}: owner decl {} does not exist", o.0));
                }
            }
            let mut bad = |kind: &str, id: u32, len: usize| {
                if id as usize >= len {
                    problems.push(format!("{what}: {kind} {id} is out of range"));
                }
            };
            for x in &refs.expressions {
                bad("expression", x.0, self.expressions.len());
            }
            for x in &refs.statements {
                bad("statement", x.0, self.statements.len());
            }
            for x in &refs.patterns {
                bad("pattern", x.0, self.patterns.len());
            }
            for x in &refs.types {
                bad("type", x.0, self.types.len());
            }
            for x in &refs.paths {
                bad("path", x.0, self.paths.len());
            }
            for x in &refs.declarations {
                bad("decl", x.0, self.declarations.len());
            }
            for x in &refs.resolved {
                if x.index() >= self.declarations.len() {
                    problems.push(format!("{what}: resolution points at decl {}, which does not exist", x.0));
                }
            }
        };
        for (i, n) in self.expressions.iter().enumerate() {
            let mut r = Refs::default();
            r.expression(&n.kind);
            each(format!("expression {i}"), Some(n.owner), r);
        }
        for (i, n) in self.statements.iter().enumerate() {
            let mut r = Refs::default();
            r.meta(&n.meta);
            r.statement(&n.kind);
            each(format!("statement {i}"), Some(n.owner), r);
        }
        for (i, n) in self.patterns.iter().enumerate() {
            let mut r = Refs::default();
            r.pattern(&n.kind);
            each(format!("pattern {i}"), Some(n.owner), r);
        }
        for (i, n) in self.types.iter().enumerate() {
            let mut r = Refs::default();
            r.value_type(&n.kind);
            each(format!("type {i}"), Some(n.owner), r);
        }
        for (i, n) in self.paths.iter().enumerate() {
            let mut r = Refs::default();
            r.path(n);
            each(format!("path {i}"), Some(n.owner), r);
        }
        for (i, d) in self.declarations.iter().enumerate() {
            let mut r = Refs::default();
            r.declaration(&d.kind);
            r.meta(&d.meta);
            each(format!("decl {i}"), None, r);
        }
    }

    /// Each declaration is reached from a file root through `children`
    /// exactly once.
    fn check_reachability(&self, problems: &mut Vec<String>) {
        let mut seen = BTreeSet::new();
        let mut stack: Vec<DeclarationId> =
            (0..self.declarations.len()).filter(|i| self.declarations[*i].parent.is_none()).map(|i| DeclarationId(i as u32)).collect();
        for root in &stack {
            seen.insert(*root);
        }
        while let Some(d) = stack.pop() {
            for c in &self.declarations[d.index()].children {
                if c.index() >= self.declarations.len() {
                    continue;
                }
                if !seen.insert(*c) {
                    problems.push(format!("decl {} is reachable twice (again under decl {})", c.0, d.0));
                } else {
                    stack.push(*c);
                }
            }
        }
        for i in 0..self.declarations.len() {
            // a leaf of a bundle is reached through its owner's table, and its owner is reachable
            let reached_through_owner = self.leaf_owner(DeclarationId(i as u32)).is_some_and(|owner| seen.contains(&owner));
            if !seen.contains(&DeclarationId(i as u32)) && !reached_through_owner {
                problems.push(format!("decl {i} is not reachable from any root"));
            }
        }
    }
}
