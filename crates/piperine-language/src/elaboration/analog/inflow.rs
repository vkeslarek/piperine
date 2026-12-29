//! `p.inflow()` (part III §6 rule 5, G.59): the flow entering the module at its port `p`, its
//! children's branches included, measured by an ammeter.
//!
//! A module that reads `p.inflow()` gets an inside node `p.inflow` (role `Signal`) and a branch
//! `(p, p.inflow)` that carries the constant potential 0. Every end of a branch and every child
//! connection the module writes on `p` is the inside node (`Frame::nodes` maps `p` to it), so all
//! the flow the module and its children draw at `p` goes through the ammeter. The read is the
//! flow of that branch: `Expr::Flow`, which differentiates like any probe. The branch is made here,
//! not written in the source, so the merge of zero-potential branches (`structural.rs`) never
//! sees it: its flow is read.
//!
//! The instance of a module with a result joins the body that places it (`hoist.rs`): its ammeter stands between the caller's
//! terminal and an inside node of the instance's own. An array of ports has an ammeter per element.

use super::AnalogLowering;
use piperine_ir::{Addend, Branch, BranchKind, TypeConstant, ExpressionId as LoweredExpr, Inflow, NodeRole, Operator, IrOrigin, QuantityRole, IrReal, Statement, StatementId as LoweredStmt, Terminal, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use super::selectors::ContributionRecord;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, PomResolution};
use crate::types::Builtin;

/// The ammeter of a node port, or of an element of an array port, whose `inflow()` the module reads.
#[derive(Clone, Copy)]
pub(in crate::elaboration) struct Ammeter {
    /// The frame of the instance.
    frame: usize,
    /// The port.
    port: DeclarationId,
    /// What the port is connected to: a node of the body, or the caller's terminal.
    outside: Terminal,
    /// The node every end the module writes on the port is.
    inside: Terminal,
    /// The zero-potential branch from `outside` to `inside`; `None` until the `analog` code of the body opens it.
    branch: Option<u32>,
}

impl Ammeter {
    /// Whether `branch` is the one that measures the flow.
    pub(in crate::elaboration) fn measures_by(&self, branch: u32) -> bool {
        self.branch == Some(branch)
    }

    /// Whether this is the ammeter whose inside node a port of the frame `frame` is, `inside`.
    pub(in crate::elaboration) fn measures_from(&self, frame: usize, inside: Terminal) -> bool {
        self.frame == frame && self.inside == inside
    }

    /// What the port is connected to, outside the ammeter.
    pub(in crate::elaboration) fn outside(&self) -> Terminal {
        self.outside
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// Puts an ammeter on each port of `module`, the module of the frame `scope.frame`, whose `inflow()` it reads: from here on the
    /// port names the inside node. Run right after the nodes are lowered, before any name is read.
    pub(in crate::elaboration) fn place_ammeters(&mut self, scope: &ElaboratorScope, module: DeclarationId) {
        let frame = scope.values.frame;
        for port in self.ports_read_by_inflow(scope, module) {
            let shape = self.state.structure.frames[frame].node_shapes.get(&port).cloned();
            let first = self.state.structure.frames[frame].nodes.get(&port).copied();
            match (shape, first) {
                (Some(shape), first) => {
                    let connected = self.state.structure.frames[frame].node_elements.get(&port).cloned();
                    let elements = connected.unwrap_or_else(|| match first {
                        Some(Terminal::Node(first)) => (0..shape.count() as u32).map(|at| Terminal::Node(first + at)).collect(),
                        _ => Vec::new(),
                    });
                    let inside: Option<Vec<Terminal>> = elements.into_iter().zip(0..).map(|(outside, at)| self.place_ammeter(frame, port, outside, &shape.subscripts(at))).collect();
                    let Some(inside) = inside else { continue };
                    self.state.structure.frames[frame].nodes.remove(&port);
                    self.state.structure.frames[frame].node_elements.insert(port, inside);
                }
                (None, Some(outside)) => {
                    let Some(inside) = self.place_ammeter(frame, port, outside, "") else { continue };
                    self.state.structure.frames[frame].nodes.insert(port, inside);
                }
                (None, None) => {}
            }
        }
    }

    /// The ammeter of the port `port` of the frame `frame`, or of its element written `subscripts`, connected to `outside`: its inside
    /// node, added to the body. `None` after a diagnostic.
    fn place_ammeter(&mut self, frame: usize, port: DeclarationId, outside: Terminal, subscripts: &str) -> Option<Terminal> {
        let written = self.state.design.declaration_data(port).name.as_ref().map_or("", |name| name.text.as_str());
        let name = format!("{}{written}{subscripts}.inflow", self.state.structure.frames[frame].prefix);
        let node = self.structure().lower_node_named(port, NodeRole::Signal, &name, frame)?;
        self.state.digital.structure.nodes.push(node);
        let inside = Terminal::Node(self.state.digital.structure.nodes.len() as u32 - 1);
        self.state.analog.ammeters.push(Ammeter { frame, port, outside, inside, branch: None });
        Some(inside)
    }

    /// Opens the branch of each ammeter placed so far that has none, in the `analog` code `scope` lowers: the statement that gives it
    /// the potential 0 is kept for the head of that code (`take_ammeter_statements`).
    pub(in crate::elaboration) fn open_ammeters(&mut self, scope: &mut ElaboratorScope) {
        for at in 0..self.state.analog.ammeters.len() {
            let Ammeter { frame, port, outside, inside, branch: None } = self.state.analog.ammeters[at] else { continue };
            let origin = self.state.locator.declaration(port);
            let zero = self.values().constant_expression(TypeConstant::Real(IrReal::new(0.0)), ValueType::F64, origin);
            let (branch, held) = self.contribute_across(scope, frame, port, (outside, inside), zero);
            self.state.analog.ammeter_statements.push(held);
            // the flow a host reads at a port is that of a port of the body itself
            if let (0, Terminal::Node(port)) = (frame, outside) {
                self.state.digital.structure.inflows.push(Inflow { port, branch });
            }
            self.state.analog.ammeters[at].branch = Some(branch);
        }
    }

    /// The statements that hold the ammeters of the body at the potential 0, for the head of its `analog` code; no ammeter is left for
    /// the next body.
    pub(in crate::elaboration) fn take_ammeter_statements(&mut self) -> Vec<LoweredStmt> {
        std::mem::take(&mut self.state.analog.ammeter_statements)
    }

    /// The contribution of `value` to the potential of `node` against the reference, for the declaration `from`.
    pub(in crate::elaboration) fn contribute_potential(&mut self, scope: &mut ElaboratorScope, from: DeclarationId, node: Terminal, value: LoweredExpr) -> LoweredStmt {
        self.contribute_across(scope, scope.values.frame, from, (node, Terminal::Ground), value).1
    }

    /// A branch from `plus` to `minus` the source does not write, made for the declaration `from`, and the contribution that gives it the
    /// potential `value` in every solve; the branch belongs to the module of the frame `frame`.
    fn contribute_across(&mut self, scope: &mut ElaboratorScope, frame: usize, from: DeclarationId, (plus, minus): (Terminal, Terminal), value: LoweredExpr) -> (u32, LoweredStmt) {
        let branch = scope.analog.branches.add(frame, Branch { plus, minus, kind: BranchKind::Potential });
        let data = self.state.design.declaration_data(from);
        scope.analog.contributions.push(ContributionRecord { branch, quantity: QuantityRole::Potential, conditions: Vec::new(), file: data.file, span: data.span, called_from: None });
        (branch, self.statement(Statement::Contribute { branch, quantity: QuantityRole::Potential, addends: vec![Addend { operator: Operator::Direct, negated: false, value }] }))
    }

    /// `p.inflow()` as a value: the flow of the ammeter branch of `p`, into one copy of an instance that stands for several.
    pub(in crate::elaboration) fn lower_inflow(&mut self, scope: &mut ElaboratorScope, receiver: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        // the ammeter of a placed child is of the child's body (`reach/published_lets.rs`)
        if self.state.structure.frames[scope.values.frame].is_reached() {
            if !self.structure().child_alone_computes(scope.values.frame) {
                let span = self.state.design.expression_node(receiver).span;
                self.refuse_unheld_flow(scope, span);
            }
            return None;
        }
        let inside = self.lower_terminal(scope, receiver)?;
        self.open_ammeters(scope);
        let ammeter = self.state.analog.ammeters.iter().find(|ammeter| ammeter.inside == inside).copied();
        let Some(Ammeter { frame, branch: Some(branch), .. }) = ammeter else {
            let span = self.state.design.expression_node(receiver).span;
            self.broken_invariant(scope.values.file, span, "`inflow()` of a port that has no ammeter reached lowering");
            return None;
        };
        self.read_branch_flow(scope, frame, branch, origin)
    }

    /// The ports of `module` that an `inflow()` the module writes names, in first-read order: a port, the array of the element
    /// read, or the leaf of a bundle port.
    fn ports_read_by_inflow(&mut self, scope: &ElaboratorScope, module: DeclarationId) -> Vec<DeclarationId> {
        let mut ports = Vec::new();
        for expr in self.module_expressions(module) {
            let BodyExpressionKind::MethodCall { receiver, .. } = self.state.design.expression_node(expr).kind else { continue };
            if self.state.types.builtin(expr) != Some(Builtin::Inflow) {
                continue;
            }
            let root = self.indexed_receiver(receiver).0;
            let named = match &self.state.design.expression_node(root).kind {
                BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                    Some(PomResolution::Declaration(port)) => Some(port),
                    _ => None,
                },
                _ => self.structure().bundle_leaf(scope, root).map(|place| place.declaration),
            };
            if let Some(port) = named
                && matches!(self.state.design.declaration_data(port).kind, DeclarationKind::Port(_))
                && !ports.contains(&port)
            {
                ports.push(port);
            }
        }
        ports
    }
}
