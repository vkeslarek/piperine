//! `ContributionSums`: how a structured `terms_block` accumulates the contributions to each
//! branch (analog-structure, design mechanisms 1 and 2).
//!
//! A body whose `analog` block holds a contribution under an `if`, in a `match` arm or in a
//! nested block, or that has a switch branch, prints its block as written, with one mutable
//! accumulator per quantity a branch receives, each contribution adding to its branch's sum where
//! it stands. An arm not taken adds nothing, so a branch whose contributions are all skipped has
//! zero flow (§11 rule 4). A switch branch also keeps one flag per quantity, set where a
//! contribution of that quantity runs: the flags decide which equation the branch has in this
//! solve and detect both kinds enabled (§11 rule 2, `E0418`). A body with neither a nested
//! contribution nor a switch branch does not use this form: its text is what it was.

use std::collections::{BTreeSet, HashSet};

use piperine_ir::{Body, BranchKind, Expression, ExpressionId, Ir, Operator, IrOrigin, QuantityRole, StatementId, Terminal};

use crate::print::{Text, ExpressionPrinter};

/// A statement with the statements its expressions hold in blocks.
pub(crate) struct StatementTree;

impl StatementTree {
    /// Whether `wanted` says yes of statement `root` or of one a block in its expressions holds.
    pub(crate) fn holds(ir: &Ir, root: StatementId, mut wanted: impl FnMut(StatementId) -> bool) -> bool {
        let mut stmts = vec![root];
        let mut seen: HashSet<ExpressionId> = HashSet::new();
        while let Some(s) = stmts.pop() {
            if wanted(s) {
                return true;
            }
            let mut exprs = ir.statement(s).operands();
            while let Some(e) = exprs.pop() {
                if !seen.insert(e) {
                    continue;
                }
                match ir.expression(e) {
                    Expression::Block { statements: inner, value } => {
                        stmts.extend(inner);
                        exprs.extend(value);
                    }
                    other => ExpressionPrinter::children(ir, other, &mut exprs),
                }
            }
        }
        false
    }
}

/// What a branch receives in the `analog` block.
#[derive(Clone, Copy, Debug, Default)]
struct ContributionReceived {
    /// A contribution to the branch's potential is written.
    potential: bool,
    /// A contribution to the branch's flow is written.
    flow: bool,
    /// A potential contribution has a direct addend: the branch has a potential sum.
    potential_sum: bool,
    /// A flow contribution has a direct addend: the branch has a flow sum.
    flow_sum: bool,
    /// An addend of any contribution is a `ddt`: the branch has a charge sum.
    charge: bool,
}

/// The accumulators of the branches of one body.
#[derive(Clone, Debug)]
pub struct ContributionSums {
    /// Per body branch: its kind and what it receives.
    branches: Vec<(BranchKind, ContributionReceived)>,
    /// Per body branch: how its `v(a, b)` and its `i(a, b)` read in a comment.
    access: Vec<(String, String)>,
}

impl ContributionSums {
    /// Whether `body` prints in the structured form: a contribution that is not a top-level
    /// statement of the `analog` block, or a switch branch.
    pub fn needed(body: Body<'_>) -> bool {
        let top: HashSet<StatementId> = body.analog().unwrap_or(&[]).iter().copied().collect();
        body.branches().iter().any(|b| b.kind == BranchKind::Switch) || body.contributions().iter().any(|c| !top.contains(&c.statement))
    }

    /// The accumulators of `body`'s branches, from the contributions its block holds.
    pub fn of(body: Body<'_>) -> ContributionSums {
        let mut branches: Vec<(BranchKind, ContributionReceived)> = body.branches().iter().map(|b| (b.kind, ContributionReceived::default())).collect();
        for contribution in body.contributions() {
            let Some((_, received)) = branches.get_mut(contribution.branch as usize) else { continue };
            match contribution.quantity {
                QuantityRole::Potential => received.potential = true,
                QuantityRole::Flow => received.flow = true,
            }
            for addend in contribution.addends {
                match (addend.operator, contribution.quantity) {
                    (Operator::Ddt, _) => received.charge = true,
                    (Operator::Direct, QuantityRole::Potential) => received.potential_sum = true,
                    (Operator::Direct, QuantityRole::Flow) => received.flow_sum = true,
                }
            }
        }
        let access = (0..body.branches().len() as u32)
            .map(|b| (Self::branch_text(body, b, QuantityRole::Potential), Self::branch_text(body, b, QuantityRole::Flow)))
            .collect();
        ContributionSums { branches, access }
    }

    /// `i(a, k)` or `v(p, n)`: what a contribution to `branch` writes, with its nature's access.
    pub(crate) fn branch_text(body: Body<'_>, branch: u32, quantity: QuantityRole) -> String {
        let Some(b) = body.branches().get(branch as usize) else { return format!("branch {branch}") };
        let node = |t: Terminal| match t {
            Terminal::Node(i) => body.nodes().get(i as usize),
            Terminal::Ground | Terminal::Own(_) => None,
        };
        let nature = node(b.plus).or_else(|| node(b.minus)).map(|n| body.ir().nature(n.nature));
        let access = nature.map_or_else(
            || if quantity == QuantityRole::Flow { "i".to_string() } else { "v".to_string() },
            |n| match quantity {
                QuantityRole::Flow => n.flow().filter(|q| !q.access.is_empty()).map_or_else(|| "flow".to_string(), |q| q.access.clone()),
                QuantityRole::Potential => Some(n.potential().access.clone()).filter(|access| !access.is_empty()).unwrap_or_else(|| "potential".to_string()),
            },
        );
        let name = |t: Terminal| match t {
            Terminal::Own(slot) => format!("own terminal {slot}"),
            _ => node(t).map_or_else(|| "gnd".to_string(), |n| n.name.clone()),
        };
        match b.minus {
            Terminal::Ground => format!("{access}({})", name(b.plus)),
            _ => format!("{access}({}, {})", name(b.plus), name(b.minus)),
        }
    }

    /// The top-level statements of `body`'s `analog` block that are, or hold, a contribution.
    pub fn holders(body: Body<'_>) -> BTreeSet<StatementId> {
        let ir = body.ir();
        let contributed: HashSet<StatementId> = body.contributions().iter().map(|c| c.statement).collect();
        body.analog().unwrap_or(&[]).iter().copied().filter(|id| StatementTree::holds(ir, *id, |statement| contributed.contains(&statement))).collect()
    }

    /// Whether a branch can fault: a switch branch that receives both quantities (`E0418`).
    pub fn faults(&self) -> bool {
        self.branches.iter().any(|(kind, r)| *kind == BranchKind::Switch && r.potential && r.flow)
    }

    /// The variable that sums what `branch` receives with `operator` and `quantity`: `b0_flow_` on
    /// a flow branch, `b0_potential_` on a potential branch (whose `b0_flow_` is its flow pin),
    /// and on a switch branch `b0_potential_` and `b0_flow_sum_`; `b0_charge_` for a `ddt`.
    pub fn sum(&self, branch: u32, quantity: QuantityRole, operator: Operator) -> String {
        if operator == Operator::Ddt {
            return Text::generated(&format!("b{branch}_charge"));
        }
        match self.branches.get(branch as usize).map(|(kind, _)| *kind) {
            Some(BranchKind::Potential) => Text::generated(&format!("b{branch}_potential")),
            Some(BranchKind::Switch) if quantity == QuantityRole::Potential => Text::generated(&format!("b{branch}_potential")),
            Some(BranchKind::Switch) => Text::generated(&format!("b{branch}_flow_sum")),
            _ => Text::generated(&format!("b{branch}_flow")),
        }
    }

    /// The flag set where a contribution of `quantity` to `branch` runs; only a switch branch has
    /// one.
    pub fn flag(&self, branch: u32, quantity: QuantityRole) -> Option<String> {
        let switch = self.branches.get(branch as usize).is_some_and(|(kind, _)| *kind == BranchKind::Switch);
        let name = if quantity == QuantityRole::Potential { "potential" } else { "flow" };
        switch.then(|| Text::generated(&format!("b{branch}_{name}_on")))
    }

    /// `// contribution to v(a), branch b0 @ file:line:col`, over a contribution at `at`.
    pub fn comment(&self, branch: u32, quantity: QuantityRole, at: &IrOrigin) -> String {
        let (potential, flow) = self.access.get(branch as usize).cloned().unwrap_or_default();
        let access = if quantity == QuantityRole::Potential { potential } else { flow };
        format!("// contribution to {access}, branch b{branch} @ {}:{}:{}", at.file, at.line, at.column)
    }

    /// The `let mut` lines that start every accumulator at zero and every flag of a switch branch
    /// at `false`, in branch order.
    pub fn declarations(&self) -> Vec<String> {
        self.declared()
            .into_iter()
            .map(|(name, rust_type)| match rust_type {
                // A flag every arm of an `if`/`else` sets (`if c { v +> 1.0 } else { v +> 2.0 }`) is never read at
                // `false`: the start value is still the one an untaken path reads.
                "bool" => format!("#[allow(unused_assignments)] let mut {name} = false;"),
                _ => format!("let mut {name} = R::constant(0.0);"),
            })
            .collect()
    }

    /// The mutable variables `declarations` declares, each with its Rust type (`R` for a sum, `bool` for a flag), in
    /// the order it declares them.
    pub fn declared(&self) -> Vec<(String, &'static str)> {
        let mut lines = Vec::new();
        for (b, (_, received)) in self.branches.iter().enumerate() {
            let b = b as u32;
            let sums = [
                (received.potential_sum, QuantityRole::Potential, Operator::Direct),
                (received.flow_sum, QuantityRole::Flow, Operator::Direct),
                (received.charge, QuantityRole::Flow, Operator::Ddt),
            ];
            for (held, quantity, operator) in sums {
                if held {
                    lines.push((self.sum(b, quantity, operator), "R"));
                }
            }
            for (held, quantity) in [(received.potential, QuantityRole::Potential), (received.flow, QuantityRole::Flow)] {
                if let Some(flag) = self.flag(b, quantity).filter(|_| held) {
                    lines.push((flag, "bool"));
                }
            }
        }
        lines
    }

    /// The `if` lines that return `E0418` for each switch branch that receives both quantities,
    /// naming the branch as the potential access writes it, when `checked` (a Rust expression)
    /// holds.
    pub fn exclusivity_checks(&self, checked: &str) -> Vec<String> {
        let mut lines = Vec::new();
        for (b, (kind, received)) in self.branches.iter().enumerate() {
            if *kind != BranchKind::Switch || !(received.potential && received.flow) {
                continue;
            }
            let b = b as u32;
            let (potential, flow) = (self.flag(b, QuantityRole::Potential).unwrap_or_default(), self.flag(b, QuantityRole::Flow).unwrap_or_default());
            let name = self.access.get(b as usize).map(|(v, _)| v.clone()).unwrap_or_default();
            lines.push(format!("if {checked} && {potential} && {flow} {{"));
            lines.push(format!(
                "    return Err(Fault::new(418, \"E0418: branch {name} receives a potential and a flow contribution in one solve\"));"
            ));
            lines.push("}".to_string());
        }
        lines
    }

    /// The choice `equation` makes for the switch branch `branch` among the texts of its equations: of its potential, of
    /// its flow, and of no flow.
    pub(crate) fn switched(&self, branch: u32, potential: &str, flow: &str, open: &str) -> String {
        let received = self.branches.get(branch as usize).map(|(_, received)| *received).unwrap_or_default();
        let mut text = String::new();
        for (held, quantity, equation) in [(received.potential, QuantityRole::Potential, potential), (received.flow, QuantityRole::Flow, flow)] {
            if let Some(on) = self.flag(branch, quantity).filter(|_| held) {
                text.push_str(&format!("if {on} {{ {equation} }} else "));
            }
        }
        text.push_str(&format!("{{ {open} }}"));
        text
    }

    /// The value of branch `branch`'s equation term: `probe` is `x(plus) - x(minus)` and `flow`
    /// the variable of its flow pin. A potential branch is `probe - potential`; a switch branch
    /// selects, per solve, the potential equation, the flow equation `flow - Σ flow`, or zero
    /// flow (design mechanism 2).
    pub fn equation(&self, branch: u32, probe: &str, flow: &str) -> String {
        let Some((kind, received)) = self.branches.get(branch as usize) else { return probe.to_string() };
        let potential = self.sum(branch, QuantityRole::Potential, Operator::Direct);
        let potential_equation = if received.potential_sum { format!("{probe} - {potential}") } else { probe.to_string() };
        if *kind != BranchKind::Switch {
            return potential_equation;
        }
        let mut text = String::new();
        if received.potential {
            let on = self.flag(branch, QuantityRole::Potential).unwrap_or_default();
            text.push_str(&format!("if {on} {{ {potential_equation} }} else "));
        }
        if received.flow {
            let on = self.flag(branch, QuantityRole::Flow).unwrap_or_default();
            let flow_equation = if received.flow_sum {
                format!("{flow} - {}", self.sum(branch, QuantityRole::Flow, Operator::Direct))
            } else {
                flow.to_string()
            };
            text.push_str(&format!("if {on} {{ {flow_equation} }} else "));
        }
        text.push_str(&format!("{{ {flow} }}"));
        text
    }
}

#[cfg(test)]
mod tests {
    use piperine_ir::{BodySpec, Branch, BranchKind, InstanceSpec, IrBuilder, IrOrigin, QuantityRole, Terminal};

    use super::ContributionSums;

    /// A branch that ends on an own terminal, which `check()` keeps out of a branch, is labelled by it
    /// where the label used to panic.
    #[test]
    fn a_branch_on_an_own_terminal_is_labelled_not_a_panic() {
        let origin = IrOrigin { file: "own.msl".into(), line: 1, column: 1 };
        let mut builder = IrBuilder::new();
        let body = builder.body(BodySpec {
            name: "Top".into(),
            origin: origin.clone(),
            params: vec![],
            nodes: vec![],
            branches: vec![Branch { plus: Terminal::Own(0), minus: Terminal::Ground, kind: BranchKind::Flow }],
            limits: vec![],
            stimuli: vec![],
            locals: vec![],
            analog: None,
            children: vec![],
        });
        let top = builder.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body, parent: None, nodes: vec![], params: vec![], origin });
        let ir = builder.finish(top);
        let text = ContributionSums::branch_text(ir.body(body), 0, QuantityRole::Flow);
        assert_eq!(text, "i(own terminal 0)");
    }
}
