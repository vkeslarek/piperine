//! The mode of a fused domain (`digital-performance` DP-P6, design.md §9): `FusionMode::Full` runs every definition of
//! the domain in its static order whenever the unit evaluates; `FusionMode::Tracked` runs a definition only when a
//! value it reads moved since the definitions last ran. `ModeRule` chooses one per domain, statically (spec Q4(a)): the
//! share of the domain's register slots that a member reaction commits unconditionally, a commit at the top level of
//! the reaction's block, outside any `if`, `match` or loop, so on every trigger of that reaction. At or above
//! `ModeRule::THRESHOLD` most of the state moves on every edge and tracking it costs more than it saves: `Full`. Below
//! it: `Tracked`. A domain with no register slot (a combinational one) has a share of 0.

use std::collections::BTreeSet;

use piperine_ir::{Ir, Statement};

use crate::fusion::grouping::FusedDomain;
use crate::fusion::nets::FusedNet;
use crate::fusion::state::FusedState;

/// How a fused unit runs its definitions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FusionMode {
    /// Every definition, in the static order, at every evaluation.
    Full,
    /// Only the definitions a value they read moved for since the definitions last ran.
    Tracked,
}

impl FusionMode {
    /// The mode's name, as the report prints it.
    pub fn text(self) -> &'static str {
        match self {
            FusionMode::Full => "full",
            FusionMode::Tracked => "tracked",
        }
    }
}

/// What a run asks of the mode of every fused domain: the rule's choice, or one mode forced on every domain
/// (spec DP-P6 AC 2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FusionModeRequest {
    /// Each domain runs in the mode its `ModeRule` chose.
    #[default]
    Chosen,
    /// Every domain runs `FusionMode::Full`.
    Full,
    /// Every domain runs `FusionMode::Tracked`.
    Tracked,
}

impl FusionModeRequest {
    /// The mode a domain whose rule chose `chosen` runs in under this request.
    pub fn mode(self, chosen: FusionMode) -> FusionMode {
        match self {
            FusionModeRequest::Chosen => chosen,
            FusionModeRequest::Full => FusionMode::Full,
            FusionModeRequest::Tracked => FusionMode::Tracked,
        }
    }
}

/// The mode the rule chose for one domain, with the figures it chose it by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DomainMode {
    /// The mode.
    pub mode: FusionMode,
    /// How many register slots a member reaction commits unconditionally.
    pub committed: usize,
    /// How many register slots the domain has.
    pub registers: usize,
}

impl DomainMode {
    /// The share of the register slots committed unconditionally; 0 with no register slot.
    pub fn share(&self) -> f64 {
        if self.registers == 0 { 0.0 } else { self.committed as f64 / self.registers as f64 }
    }

    /// The choice and its reason, as the report prints it.
    pub fn text(&self) -> String {
        let relation = if self.mode == FusionMode::Full { ">=" } else { "<" };
        format!(
            "mode {}: {} of {} registers committed on every trigger, share {:.2} {relation} threshold {:.2}",
            self.mode.text(),
            self.committed,
            self.registers,
            self.share(),
            ModeRule::THRESHOLD
        )
    }
}

/// The static rule that chooses a domain's mode (spec Q4(a)).
#[derive(Clone, Copy, Debug)]
pub struct ModeRule;

impl ModeRule {
    /// The share of unconditionally committed register slots at or above which a domain is `FusionMode::Full`. Set
    /// from the bench (diagnosis.md, "DP-P6 measured"): every case there commits two thirds of its registers or more
    /// on every edge and runs fastest `Full` (`Tracked` costs from 0.5 % on `flops1000` to 81 % on `pipeline100`),
    /// so the bound sits below the least of those shares; no case measured below it.
    pub const THRESHOLD: f64 = 0.5;

    /// The mode of `domain`, whose flat state is `state`, in the design `ir`.
    pub fn of(ir: &Ir, domain: &FusedDomain, state: &FusedState) -> DomainMode {
        let committed_nets = ModeRule::unconditional_commits(ir, domain);
        let registers = state.registers.len();
        let committed = state.registers.iter().filter(|slot| committed_nets.contains(&slot.net)).count();
        let share = if registers == 0 { 0.0 } else { committed as f64 / registers as f64 };
        let mode = if share >= ModeRule::THRESHOLD { FusionMode::Full } else { FusionMode::Tracked };
        DomainMode { mode, committed, registers }
    }

    /// The nets a member reaction of `domain` commits at the top level of its block: on every trigger of the reaction.
    fn unconditional_commits(ir: &Ir, domain: &FusedDomain) -> BTreeSet<FusedNet> {
        let mut nets = BTreeSet::new();
        for member in &domain.members {
            let instance = ir.instance(*member);
            for reaction in instance.body().reactions() {
                for statement in &reaction.statements {
                    if let Statement::Commit { carrier, .. } = ir.statement(*statement) {
                        nets.insert(FusedNet::of(instance, *carrier));
                    }
                }
            }
        }
        nets
    }
}
