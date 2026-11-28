//! `Design::check`: the invariants the lowering promises, verified over the
//! arenas. Every id a node holds is in range, every owner exists, every
//! resolved link points at a declaration, parent and child links agree, and
//! each declaration is reachable from a file root exactly once.

use std::collections::BTreeSet;

use super::body::{Arg, ExprKind, FieldInit, GenericArgNode, GenericArgsNode, PatKind, PathNode, StmtKind, TypeKind};
use super::body::BlockNode;
use super::decl::{
    DeclKind, GenElseNode, GenerationData, GenericParamData, NamespaceOrigin, NatureFieldNode,
};
use super::design::Design;
use super::ids::{CrateId, DeclId, ExprId, PatId, PathId, StmtId, TypeId};
use super::meta::{AttrArgNode, AttrInputNode, Meta};
use super::resolution::{CallClass, Resolution, StructClass};

/// Every arena id and resolved link one node or declaration holds.
#[derive(Default)]
struct Refs {
    exprs: Vec<ExprId>,
    stmts: Vec<StmtId>,
    pats: Vec<PatId>,
    types: Vec<TypeId>,
    paths: Vec<PathId>,
    decls: Vec<DeclId>,
    /// Declarations that resolved names point at.
    resolved: Vec<DeclId>,
}

impl Refs {
    fn res(&mut self, r: &Resolution) {
        if let Resolution::Decl(d) = r {
            self.resolved.push(*d);
        }
    }

    fn block(&mut self, b: &BlockNode) {
        self.stmts.extend(&b.stmts);
    }

    fn generic_args(&mut self, g: &GenericArgsNode) {
        match g {
            GenericArgsNode::Angle { args, .. } => {
                for a in args {
                    match a {
                        GenericArgNode::Type(t) => self.types.push(*t),
                        GenericArgNode::Const(e) => self.exprs.push(*e),
                    }
                }
            }
            GenericArgsNode::Paren { inputs, output, .. } => {
                self.types.extend(inputs);
                self.types.extend(output);
            }
        }
    }

    fn args(&mut self, args: &[Arg]) {
        for a in args {
            self.exprs.push(a.value);
            self.res(&a.res);
        }
    }

    fn inits(&mut self, fields: &[FieldInit]) {
        for f in fields {
            self.exprs.push(f.value);
            self.res(&f.res);
        }
    }

    fn meta(&mut self, meta: &Meta) {
        for a in &meta.attrs {
            self.paths.push(a.path);
            match &a.input {
                AttrInputNode::None => {}
                AttrInputNode::Eq(e) => self.exprs.push(*e),
                AttrInputNode::List(args) => {
                    for arg in args {
                        if let AttrArgNode::Path(p) = arg {
                            self.paths.push(*p);
                        }
                    }
                }
            }
        }
    }

    fn path(&mut self, p: &PathNode) {
        for s in &p.segments {
            if let Some(a) = &s.args {
                self.generic_args(a);
            }
            self.res(&s.res);
        }
    }

    fn expr(&mut self, kind: &ExprKind) {
        match kind {
            ExprKind::Lit(_) | ExprKind::Continue | ExprKind::Error | ExprKind::IncludeStr(_) => {}
            ExprKind::Path(p) => self.paths.push(*p),
            ExprKind::Unary { expr, .. } | ExprKind::Paren(expr) | ExprKind::Try(expr) => self.exprs.push(*expr),
            ExprKind::Binary { lhs, rhs, .. } | ExprKind::Assign { lhs, rhs, .. } => self.exprs.extend([*lhs, *rhs]),
            ExprKind::Cast { expr, ty } => {
                self.exprs.push(*expr);
                self.types.push(*ty);
            }
            ExprKind::Call { callee, args, params, class } => {
                self.exprs.push(*callee);
                self.args(args);
                if let Some(p) = params {
                    self.inits(p);
                }
                match class {
                    CallClass::Instance { module, via } => self.resolved.extend(module.iter().chain(via)),
                    CallClass::Unclassified | CallClass::Function | CallClass::Probe => {}
                }
            }
            ExprKind::MethodCall { recv, generics, args, res, .. } => {
                self.exprs.push(*recv);
                if let Some(g) = generics {
                    self.generic_args(g);
                }
                self.args(args);
                self.res(res);
            }
            ExprKind::Field { expr, res, .. } => {
                self.exprs.push(*expr);
                self.res(res);
            }
            ExprKind::Index { expr, index } => self.exprs.extend([*expr, *index]),
            ExprKind::Range { lo, hi, .. } => self.exprs.extend(lo.iter().chain(hi)),
            ExprKind::Tuple(items) | ExprKind::Array(items) => self.exprs.extend(items),
            ExprKind::ArrayRepeat { elem, len } => self.exprs.extend([*elem, *len]),
            ExprKind::Struct { path, fields, class } => {
                self.paths.push(*path);
                self.inits(fields);
                if let StructClass::Template(d) = class {
                    self.resolved.push(*d);
                }
            }
            ExprKind::Block(b) | ExprKind::Loop { body: b } => self.block(b),
            ExprKind::If { cond, then, else_ } => {
                self.exprs.push(*cond);
                self.block(then);
                self.exprs.extend(else_);
            }
            ExprKind::Let { pat, expr } => {
                self.pats.push(*pat);
                self.exprs.push(*expr);
            }
            ExprKind::Match { scrutinee, arms } => {
                self.exprs.push(*scrutinee);
                for a in arms {
                    self.meta(&a.meta);
                    self.pats.push(a.pat);
                    self.exprs.extend(a.guard.iter().chain([&a.body]));
                }
            }
            ExprKind::While { cond, body } => {
                self.exprs.push(*cond);
                self.block(body);
            }
            ExprKind::For { pat, iter, body } => {
                self.pats.push(*pat);
                self.exprs.push(*iter);
                self.block(body);
            }
            ExprKind::Break(v) | ExprKind::Return(v) => self.exprs.extend(v),
            ExprKind::Closure { params, ret, body, .. } => {
                for p in params {
                    self.pats.push(p.pat);
                    self.types.extend(p.ty);
                }
                self.types.extend(ret);
                self.exprs.push(*body);
            }
            ExprKind::Emit { fields, .. } => self.inits(fields),
        }
    }

    fn stmt(&mut self, kind: &StmtKind) {
        match kind {
            StmtKind::Let { pat, ty, init, else_ } => {
                self.pats.push(*pat);
                self.types.extend(ty);
                self.exprs.extend(init);
                if let Some(b) = else_ {
                    self.block(b);
                }
            }
            StmtKind::Expr { expr, .. } => self.exprs.push(*expr),
            StmtKind::Item(d) | StmtKind::Signal(d) | StmtKind::Reaction(d) => self.decls.push(*d),
            StmtKind::Contribution { lhs, rhs } => self.exprs.extend([*lhs, *rhs]),
            StmtKind::Commit { place, value, after } => {
                self.exprs.extend([*place, *value]);
                self.exprs.extend(after);
            }
            StmtKind::Empty => {}
        }
    }

    fn pat(&mut self, kind: &PatKind) {
        match kind {
            PatKind::Wild | PatKind::Rest => {}
            PatKind::Ident { sub, binding, .. } => {
                self.pats.extend(sub);
                self.decls.push(*binding);
            }
            PatKind::Lit(e) => self.exprs.push(*e),
            PatKind::Path(p) => self.paths.push(*p),
            PatKind::Tuple(items) | PatKind::Or(items) | PatKind::Array(items) => self.pats.extend(items),
            PatKind::TupleStruct { path, pats } => {
                self.paths.push(*path);
                self.pats.extend(pats);
            }
            PatKind::Struct { path, fields, .. } => {
                self.paths.push(*path);
                for f in fields {
                    self.pats.extend(f.pat);
                    self.decls.extend(f.binding);
                }
            }
            PatKind::Range { lo, hi, .. } => self.exprs.extend(lo.iter().chain(hi)),
        }
    }

    fn ty(&mut self, kind: &TypeKind) {
        match kind {
            TypeKind::Path(p) => self.paths.push(*p),
            TypeKind::Array { elem, len } => {
                self.types.push(*elem);
                self.exprs.push(*len);
            }
            TypeKind::Flip(t) => self.types.push(*t),
            TypeKind::Tuple(items) => self.types.extend(items),
            TypeKind::FnPtr { params, ret } => {
                self.types.extend(params);
                self.types.extend(ret);
            }
            TypeKind::Infer => {}
        }
    }

    fn decl(&mut self, kind: &DeclKind) {
        match kind {
            DeclKind::Namespace(_) | DeclKind::Struct(_) | DeclKind::Enum(_) | DeclKind::Error => {}
            DeclKind::Use(u) => self.paths.extend(u.imports.iter().map(|i| i.path)),
            DeclKind::Const(c) => {
                self.types.push(c.ty);
                self.exprs.extend(c.value);
            }
            DeclKind::Fn(f) => {
                self.types.extend(f.ret);
                self.exprs.extend(f.where_);
                if let Some(b) = &f.body {
                    self.block(b);
                }
            }
            DeclKind::FnParam(p) => {
                if let super::decl::FnParamData::Named { ty } | super::decl::FnParamData::Variadic { ty } = p {
                    self.types.push(*ty);
                }
            }
            DeclKind::Field(f) => self.types.push(f.ty),
            DeclKind::Variant(v) => self.exprs.extend(v.discriminant),
            DeclKind::Trait(t) => self.paths.extend(&t.supertraits),
            DeclKind::Impl(i) => {
                self.paths.extend(i.trait_);
                self.types.push(i.self_ty);
            }
            DeclKind::GenericParam(g) => match g {
                GenericParamData::Type { bounds, default } => {
                    self.paths.extend(bounds);
                    self.types.extend(default);
                }
                GenericParamData::Const { ty, default } => {
                    self.types.push(*ty);
                    self.exprs.extend(default);
                }
            },
            DeclKind::Nature(n) => {
                for f in &n.fields {
                    match f {
                        NatureFieldNode::Quantity(d) => self.decls.push(*d),
                        NatureFieldNode::Value { meta, ty, .. } => {
                            self.meta(meta);
                            self.types.push(*ty);
                        }
                    }
                }
            }
            DeclKind::Quantity(q) => self.inits(&q.attrs),
            DeclKind::Module(m) => {
                self.types.extend(m.ret);
                self.exprs.extend(m.where_.iter().chain(&m.result));
                self.exprs.extend(&m.instances);
                self.resolved.extend(&m.behaviors);
            }
            DeclKind::Port(p) => {
                self.types.push(p.ty);
                self.exprs.extend(p.default);
            }
            DeclKind::Param(p) => {
                self.types.push(p.ty);
                self.exprs.extend(p.default.iter().chain(&p.where_));
            }
            DeclKind::Signal(s) => {
                self.types.push(s.ty);
                self.exprs.extend(s.init);
            }
            DeclKind::Let(l) => {
                self.pats.push(l.pat);
                self.exprs.push(l.value);
            }
            DeclKind::Binding(b) => self.pats.push(b.pat),
            DeclKind::Definition(d) => {
                self.exprs.extend([d.place, d.value]);
                self.exprs.extend(d.after);
            }
            DeclKind::Generation(g) => match g {
                GenerationData::For { pat, iter, body } => {
                    self.pats.push(*pat);
                    self.exprs.push(*iter);
                    self.decls.extend(body);
                }
                GenerationData::If { cond, then, else_ } => {
                    self.exprs.push(*cond);
                    self.decls.extend(then);
                    match else_ {
                        Some(GenElseNode::Block(items)) => self.decls.extend(items),
                        Some(GenElseNode::If(d)) => self.decls.push(*d),
                        None => {}
                    }
                }
            },
            DeclKind::Behavior(b) => {
                self.paths.push(b.target);
                self.stmts.extend(&b.body);
                self.resolved.extend(b.module);
            }
            DeclKind::Reaction(r) => {
                self.exprs.push(r.event);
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
        if self.expr_parent.len() != self.exprs.len() || self.expr_stmt.len() != self.exprs.len() {
            problems.push(format!("the parent tables hold {} and {} entries for {} expressions", self.expr_parent.len(), self.expr_stmt.len(), self.exprs.len()));
            return;
        }
        for i in 0..self.exprs.len() {
            if let Some(p) = self.expr_parent[i].filter(|p| p.index() >= self.exprs.len()) {
                problems.push(format!("expression {i} names expression {} as its parent, which does not exist", p.0));
            }
            if let Some(st) = self.expr_stmt[i].filter(|st| st.index() >= self.stmts.len()) {
                problems.push(format!("expression {i} names statement {} as its statement, which does not exist", st.0));
            }
        }
        if !problems.is_empty() {
            return;
        }
        for (i, node) in self.exprs.iter().enumerate() {
            let id = ExprId(i as u32);
            for c in crate::pom::BodyWalk::new(self).expression_children(&node.kind) {
                if self.expr_parent[c.index()] != Some(id) {
                    problems.push(format!("expression {} is a child of expression {i} but names {:?} as its parent", c.0, self.expr_parent[c.index()]));
                }
            }
            if let Some(p) = self.expr_parent[i] {
                if !crate::pom::BodyWalk::new(self).expression_children(&self.exprs[p.index()].kind).contains(&id) {
                    problems.push(format!("expression {i} names expression {} as its parent, which does not list it", p.0));
                }
            }
            if let Some(s) = self.expr_stmt[i] {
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
            if self.crates[n - 1].name != "std" {
                problems.push(format!("the last crate is named `{}`: it must be `std`", self.crates[n - 1].name));
            }
        }
        for (i, f) in self.files.iter().enumerate() {
            if f.krate.index() >= n {
                problems.push(format!("file {i}: crate {} does not exist ({n} crates)", f.krate.0));
            }
        }
        for (i, c) in self.crates.iter().enumerate() {
            let me = CrateId(i as u32);
            if c.root.index() >= self.decls.len() {
                problems.push(format!("crate {i} ({}): root declaration {} does not exist", c.name, c.root.0));
            }
            if c.root_file.index() >= self.files.len() {
                problems.push(format!("crate {i} ({}): root file {} does not exist", c.name, c.root_file.0));
            } else {
                let file = &self.files[c.root_file.index()];
                if file.krate != me {
                    problems.push(format!("crate {i} ({}): its root file {} belongs to crate {}", c.name, c.root_file.0, file.krate.0));
                }
                if file.root != c.root {
                    problems.push(format!("crate {i} ({}): root declaration {} is not the root namespace {} of its root file", c.name, c.root.0, file.root.0));
                }
            }
            if let Some(d) = self.decls.get(c.root.index()) {
                if !matches!(d.kind, DeclKind::Namespace(_)) {
                    problems.push(format!("crate {i} ({}): root declaration {} is not a namespace", c.name, c.root.0));
                }
            }
            for dep in &c.dependencies {
                if !super::crates::CrateGraph::is_crate_name(&dep.name) {
                    problems.push(format!("crate {i} ({}): the dependency name `{}` is no identifier, or a keyword, or `std`", c.name, dep.name));
                }
                if dep.krate.index() >= n {
                    problems.push(format!("crate {i} ({}): dependency `{}` names crate {}, which does not exist ({n} crates)", c.name, dep.name, dep.krate.0));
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
                let to = dep.krate.index();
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
        for (i, d) in self.decls.iter().enumerate() {
            let id = DeclId(i as u32);
            if d.file.index() >= self.files.len() {
                problems.push(format!("{id:?}: file {:?} does not exist", d.file));
            } else if d.span.start > d.span.end || d.span.end > self.files[d.file.index()].text.len() {
                problems.push(format!("{id:?}: span {}..{} is outside its file", d.span.start, d.span.end));
            }
            if let DeclKind::Namespace(n) = &d.kind {
                if let NamespaceOrigin::External { file: Some(f) } = n.origin {
                    if f.index() >= self.files.len() {
                        problems.push(format!("{id:?}: loaded file {} does not exist", f.0));
                    }
                }
            }
            if let DeclKind::Nature(n) = &d.kind {
                for f in &n.fields {
                    if let NatureFieldNode::Quantity(q) = f {
                        if !matches!(self.decls.get(q.index()).map(|c| &c.kind), Some(DeclKind::Quantity(_))) {
                            problems.push(format!("{id:?}: nature field {q:?} is not a quantity"));
                        }
                    }
                }
            }
            match d.parent {
                Some(p) if p.index() >= self.decls.len() => problems.push(format!("{id:?}: parent {p:?} does not exist")),
                // a leaf of a bundle port or signal is no child: it is reached through its owner (`bundles.rs`)
                Some(p) if !self.decls[p.index()].children.contains(&id) && self.leaf_owner(id).is_none() => {
                    problems.push(format!("{id:?}: not listed among the children of its parent {p:?}"))
                }
                _ => {}
            }
            for c in &d.children {
                match self.decls.get(c.index()) {
                    None => problems.push(format!("{id:?}: child {c:?} does not exist")),
                    Some(child) if child.parent != Some(id) => {
                        problems.push(format!("{id:?}: child {c:?} names another parent"))
                    }
                    Some(_) => {}
                }
            }
        }
        for (i, f) in self.files.iter().enumerate() {
            if f.root.index() >= self.decls.len() {
                problems.push(format!("file {i}: root {:?} does not exist", f.root));
            }
        }
    }

    /// Every id and every resolved link of every node and declaration.
    fn check_nodes(&self, problems: &mut Vec<String>) {
        let mut each = |what: String, owner: Option<DeclId>, refs: Refs| {
            if let Some(o) = owner {
                if o.index() >= self.decls.len() {
                    problems.push(format!("{what}: owner decl {} does not exist", o.0));
                }
            }
            let mut bad = |kind: &str, id: u32, len: usize| {
                if id as usize >= len {
                    problems.push(format!("{what}: {kind} {id} is out of range"));
                }
            };
            for x in &refs.exprs {
                bad("expression", x.0, self.exprs.len());
            }
            for x in &refs.stmts {
                bad("statement", x.0, self.stmts.len());
            }
            for x in &refs.pats {
                bad("pattern", x.0, self.pats.len());
            }
            for x in &refs.types {
                bad("type", x.0, self.types.len());
            }
            for x in &refs.paths {
                bad("path", x.0, self.paths.len());
            }
            for x in &refs.decls {
                bad("decl", x.0, self.decls.len());
            }
            for x in &refs.resolved {
                if x.index() >= self.decls.len() {
                    problems.push(format!("{what}: resolution points at decl {}, which does not exist", x.0));
                }
            }
        };
        for (i, n) in self.exprs.iter().enumerate() {
            let mut r = Refs::default();
            r.expr(&n.kind);
            each(format!("expression {i}"), Some(n.owner), r);
        }
        for (i, n) in self.stmts.iter().enumerate() {
            let mut r = Refs::default();
            r.meta(&n.meta);
            r.stmt(&n.kind);
            each(format!("statement {i}"), Some(n.owner), r);
        }
        for (i, n) in self.pats.iter().enumerate() {
            let mut r = Refs::default();
            r.pat(&n.kind);
            each(format!("pattern {i}"), Some(n.owner), r);
        }
        for (i, n) in self.types.iter().enumerate() {
            let mut r = Refs::default();
            r.ty(&n.kind);
            each(format!("type {i}"), Some(n.owner), r);
        }
        for (i, n) in self.paths.iter().enumerate() {
            let mut r = Refs::default();
            r.path(n);
            each(format!("path {i}"), Some(n.owner), r);
        }
        for (i, d) in self.decls.iter().enumerate() {
            let mut r = Refs::default();
            r.decl(&d.kind);
            r.meta(&d.meta);
            each(format!("decl {i}"), None, r);
        }
    }

    /// Each declaration is reached from a file root through `children`
    /// exactly once.
    fn check_reachability(&self, problems: &mut Vec<String>) {
        let mut seen = BTreeSet::new();
        let mut stack: Vec<DeclId> =
            (0..self.decls.len()).filter(|i| self.decls[*i].parent.is_none()).map(|i| DeclId(i as u32)).collect();
        for root in &stack {
            seen.insert(*root);
        }
        while let Some(d) = stack.pop() {
            for c in &self.decls[d.index()].children {
                if c.index() >= self.decls.len() {
                    continue;
                }
                if !seen.insert(*c) {
                    problems.push(format!("decl {} is reachable twice (again under decl {})", c.0, d.0));
                } else {
                    stack.push(*c);
                }
            }
        }
        for i in 0..self.decls.len() {
            // a leaf of a bundle is reached through its owner's table, and its owner is reachable
            let reached_through_owner = self.leaf_owner(DeclId(i as u32)).is_some_and(|owner| seen.contains(&owner));
            if !seen.contains(&DeclId(i as u32)) && !reached_through_owner {
                problems.push(format!("decl {i} is not reachable from any root"));
            }
        }
    }
}
