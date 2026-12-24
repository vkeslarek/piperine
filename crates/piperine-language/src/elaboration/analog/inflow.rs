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

use super::AnalogLowering;
use piperine_ir::{Addend, Branch, BranchKind, BodyNode, TypeConstant, ExpressionId as LoweredExpr, Inflow, Operator, IrOrigin, QuantityRole, IrReal, Statement, StatementId as LoweredStmt, Terminal, ValueType};

use crate::elaboration::structure::body::NodePlan;
use crate::elaboration::elaborator::ElaboratorScope;
use super::selectors::ContributionRecord;
use crate::refusal::forms::ValueForm;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionKind, PomResolution};
use crate::types::Builtin;

impl AnalogLowering<'_, '_, '_> {
    /// The ammeter of each port of `module` whose `inflow()` the module reads: its inside node and
    /// its zero-potential branch, added to the body, and the statements that drive the branches.
    /// Run right after the nodes are lowered, before any name is read.
    pub(in crate::elaboration) fn lower_ammeters(&mut self, scope: &mut ElaboratorScope, module: DeclarationId) -> Vec<LoweredStmt> {
        self.state.analog.ammeters.clear();
        let mut stmts = Vec::new();
        for port in self.ports_read_by_inflow(module) {
            let Some(Terminal::Node(port_node)) = self.state.structure.frames[0].nodes.get(&port).copied() else { continue };
            let (spec, plan) = {
                let outer = &self.state.digital.structure.nodes[port_node as usize];
                let name = format!("{}.inflow", outer.0.name);
                let origin = outer.0.origin.clone();
                let nature = outer.0.nature;
                (BodyNode { name: name.clone(), nature, role: piperine_ir::NodeRole::Signal, initial_value: None, origin: origin.clone() }, NodePlan { name, role: piperine_ir::NodeRole::Signal, nature, initial_value: None, origin })
            };
            let origin = spec.origin.clone();
            self.state.digital.structure.nodes.push((spec, plan));
            let inside = Terminal::Node(self.state.digital.structure.nodes.len() as u32 - 1);
            let zero = self.values().constant_expression(TypeConstant::Real(IrReal::new(0.0)), ValueType::F64, origin);
            let (branch, contribution) = self.contribute_across(scope, port, (Terminal::Node(port_node), inside), zero);
            stmts.push(contribution);
            self.state.digital.structure.inflows.push(Inflow { port: port_node, branch });
            self.state.structure.frames[0].nodes.insert(port, inside);
            self.state.analog.ammeters.insert(port, branch);
        }
        stmts
    }

    /// The contribution of `value` to the potential of `node` against the reference, for the declaration `from`.
    pub(in crate::elaboration) fn contribute_potential(&mut self, scope: &mut ElaboratorScope, from: DeclarationId, node: Terminal, value: LoweredExpr) -> LoweredStmt {
        self.contribute_across(scope, from, (node, Terminal::Ground), value).1
    }

    /// A branch from `plus` to `minus` the source does not write, made for the declaration `from`, and the contribution that gives it the
    /// potential `value` in every solve.
    fn contribute_across(&mut self, scope: &mut ElaboratorScope, from: DeclarationId, (plus, minus): (Terminal, Terminal), value: LoweredExpr) -> (u32, LoweredStmt) {
        let branch = scope.analog.branches.add(scope.values.frame, Branch { plus, minus, kind: BranchKind::Potential });
        let data = self.state.design.declaration_data(from);
        scope.analog.contributions.push(ContributionRecord { branch, quantity: QuantityRole::Potential, conditions: Vec::new(), file: data.file, span: data.span, called_from: None });
        (branch, self.statement(Statement::Contribute { branch, quantity: QuantityRole::Potential, addends: vec![Addend { operator: Operator::Direct, negated: false, value }] }))
    }

    /// `p.inflow()` as a value: the flow of the ammeter branch of `p`, into one copy of an instance that stands for several.
    pub(in crate::elaboration) fn lower_inflow(&mut self, scope: &mut ElaboratorScope, receiver: crate::pom::BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(receiver).span;
        let branch = match &self.state.design.expression_node(self.peel_parentheses(receiver)).kind {
            BodyExpressionKind::Path(path) if scope.values.frame == 0 => match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(port)) => self.state.analog.ammeters.get(&port).copied(),
                _ => None,
            },
            _ => None,
        };
        let Some(branch) = branch else {
            self.refuse(scope.values.file, span, ValueForm::InflowOfPortOfModuleThatIs);
            return None;
        };
        self.read_branch_flow(scope, 0, branch, origin)
    }

    /// The ports of `module` that an `inflow()` the module writes names, in first-read order.
    fn ports_read_by_inflow(&self, module: DeclarationId) -> Vec<DeclarationId> {
        let mut ports = Vec::new();
        for expr in self.module_expressions(module) {
            let BodyExpressionKind::MethodCall { receiver: recv, .. } = &self.state.design.expression_node(expr).kind else { continue };
            if self.state.types.builtin(expr) != Some(Builtin::Inflow) {
                continue;
            }
            let BodyExpressionKind::Path(path) = &self.state.design.expression_node(self.peel_parentheses(*recv)).kind else { continue };
            if let Some(PomResolution::Declaration(port)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution)
                && matches!(self.state.design.declaration_data(port).kind, DeclarationKind::Port(_))
                && !ports.contains(&port)
            {
                ports.push(port);
            }
        }
        ports
    }
}
