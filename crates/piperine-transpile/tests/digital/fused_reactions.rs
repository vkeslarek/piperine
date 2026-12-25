//! A fused unit's reaction, one pass (design.md §8.3): every triggered member reaction runs on one snapshot, and only
//! then are their commits applied, in the engine's order, as one group: the `registers` commit (or the zero-length
//! marker when no register was committed), then the boundary commits and the records. The members' own reactions,
//! called on the same bytes, are the oracle; a member that faults names its ordinal through `fault` and keeps its text.

use std::collections::BTreeMap;

use piperine_abi::caller::{CallError, RequestedCommit};
use piperine_abi::device::ReactionOutcome;
use piperine_abi::raw::status;
use piperine_abi::shape::index::ReactionIndex;
use piperine_ir::InstanceId;
use piperine_plan::{FusedDomainPlan, FusedNet, FusedSites, PlanMode, PlanSource, PlanTarget, ReactionMode};

use crate::fused_source::FusedDesign;
use crate::fused_units::{NetSnapshot, Scenario, UnitLibrary, UnitRun};

/// One commit of a member reaction, as the engine orders them: by member statement, then call, then the order made.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct MemberCommit {
    statement: u32,
    call: u32,
    made: u32,
    bytes: Vec<u8>,
    target: CommitTarget,
}

/// Where a member's commit lands in the unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum CommitTarget {
    /// Register slot `k`.
    Register(usize),
    /// Statement `s` of the unit's reaction.
    Unit(u32),
}

/// The members' own reactions over a scenario: what the unit's pass must commit.
struct ReactionOracle<'a> {
    library: &'a UnitLibrary,
    domain: &'a FusedDomainPlan,
    snapshot: NetSnapshot,
    fired: BTreeMap<(InstanceId, u32), bool>,
}

impl<'a> ReactionOracle<'a> {
    /// The oracle of `scenario`: the members' event heads run on its snapshot.
    fn of(library: &'a UnitLibrary, domain: &'a FusedDomainPlan, scenario: &Scenario) -> ReactionOracle<'a> {
        let snapshot = scenario.defined_snapshot(library, domain);
        let mut fired = BTreeMap::new();
        for member in &domain.domain.members {
            let plan = Self::plan(library, *member);
            for (k, function) in plan.functions().iter().enumerate() {
                if let PlanMode::Event(e) = function.mode {
                    fired.insert((*member, e), snapshot.run(library, *member, k as u32)[0][0] != 0);
                }
            }
        }
        ReactionOracle { library, domain, snapshot, fired }
    }

    /// The plan of `member`'s body.
    fn plan(library: &UnitLibrary, member: InstanceId) -> &piperine_plan::BodyPlan {
        library.design.plans()[library.ir().instance(member).body().id().index()].as_ref().expect("a member's plan")
    }

    /// Whether reaction `r` of `member` is triggered: an event of its `on` fired.
    fn triggered(&self, member: InstanceId, r: u32) -> bool {
        let ReactionMode::Reaction(own) = Self::plan(self.library, member).reactions()[r as usize].mode else { return false };
        self.library.ir().instance(member).body().reactions()[own as usize].on.iter().any(|e| self.fired.get(&(member, *e)).copied().unwrap_or(false))
    }

    /// Where statement `s` of reaction `r` of `member` lands in the unit.
    fn target(&self, member: InstanceId, r: u32, s: u32) -> CommitTarget {
        let ir = self.library.ir();
        match Self::plan(self.library, member).reactions()[r as usize].statements[s as usize].target {
            PlanTarget::Carrier(c) => {
                let net = FusedNet::of(ir.instance(member), c);
                if let Some(k) = self.domain.state.registers.iter().position(|slot| slot.net == net) {
                    return CommitTarget::Register(k);
                }
                let outputs = &self.domain.boundary.outputs;
                let k = outputs.iter().position(|o| o.net == net).unwrap_or_else(|| panic!("{} commits a net the unit does not hold", ir.instance(member).path()));
                let site = self.domain.sites.commits.iter().find(|site| (site.output, site.member, site.reaction, site.member_statement) == (k, member, r, s)).expect("the site of a commit");
                CommitTarget::Unit(site.statement)
            }
            PlanTarget::Record(_) => {
                let site = self.domain.sites.sites.iter().find(|site| site.member == member && site.reaction == r && site.member_statement == s).expect("the site of a record");
                CommitTarget::Unit(site.statement)
            }
            other => panic!("a member statement to {other:?}"),
        }
    }

    /// Runs reaction `r` of `member` (its own module) on the snapshot; returns what it returned and its commits.
    fn run(&self, member: InstanceId, r: u32) -> (Result<ReactionOutcome, CallError>, Vec<RequestedCommitBytes>) {
        let ir = self.library.ir();
        let reads = Self::plan(self.library, member).reactions()[r as usize].reads.clone();
        let mut handle = self.library.member(member);
        let lengths = handle.frame_lengths().and_then(|l| l.reaction_read_lengths_of(ReactionIndex::at(r))).expect("reaction read lengths").to_vec();
        let input: Vec<Vec<u8>> = reads
            .iter()
            .zip(&lengths)
            .map(|(source, length)| {
                let mut bytes = match source {
                    PlanSource::Fired(e) => Some(vec![u8::from(self.fired.get(&(member, *e)).copied().unwrap_or(false))]),
                    other => self.snapshot.cell(ir, member, *other),
                }
                .unwrap_or_default();
                bytes.resize(*length, 0);
                bytes
            })
            .collect();
        let cells: Vec<&[u8]> = input.iter().map(Vec::as_slice).collect();
        let mut made = Vec::new();
        let returned = handle.react(r, &cells, &mut |commit: RequestedCommit<'_>| {
            assert_eq!((commit.offset, commit.after), (0, 0.0), "a fused member commits whole, undelayed");
            made.push(RequestedCommitBytes { site: commit.commit_site, bytes: commit.bytes.to_vec() });
            status::OK
        });
        (returned, made)
    }

    /// The group the unit's pass must commit: the members' commits in the engine's order, applied to `registers`.
    fn group(&self, registers: &[u8]) -> (Vec<(u32, Vec<u8>)>, bool) {
        let mut commits = Vec::new();
        let mut call = 0;
        let mut finished = false;
        for run in &self.domain.schedule.reactions {
            for member in &run.rows {
                if !self.triggered(*member, run.kernel) {
                    continue;
                }
                call += 1;
                let (returned, made) = self.run(*member, run.kernel);
                finished |= returned.unwrap_or_else(|e| panic!("{}: {e}", self.library.ir().instance(*member).path())) == ReactionOutcome::Finish;
                for (k, commit) in made.into_iter().enumerate() {
                    commits.push(MemberCommit { statement: commit.site, call, made: k as u32, target: self.target(*member, run.kernel, commit.site), bytes: commit.bytes });
                }
            }
        }
        commits.sort();
        (self.applied(registers, &commits), finished)
    }

    /// `commits` applied to `registers` (its mask cleared): each register slot's bytes, its previous slot keeping the old
    /// bytes when they move, its mask bit set; then the group: `registers` (or none) and the unit's other commits.
    fn applied(&self, registers: &[u8], commits: &[MemberCommit]) -> Vec<(u32, Vec<u8>)> {
        let state = &self.domain.state;
        let mut next = registers.to_vec();
        next[state.mask.0 as usize..(state.mask.0 + state.mask.1) as usize].fill(0);
        let mut unit = Vec::new();
        for commit in commits {
            match commit.target {
                CommitTarget::Register(k) => {
                    let slot = &state.registers[k];
                    let range = slot.offset as usize..(slot.offset + slot.length) as usize;
                    if next[range.clone()] != commit.bytes[..] {
                        if let Some(previous) = state.register_previous.iter().find(|p| p.net == slot.net) {
                            let old = next[range.clone()].to_vec();
                            next[previous.offset as usize..(previous.offset + previous.length) as usize].copy_from_slice(&old);
                        }
                        next[range].copy_from_slice(&commit.bytes);
                    }
                    next[state.mask.0 as usize + k / 8] |= 1 << (k % 8);
                }
                CommitTarget::Unit(statement) => unit.push((statement, commit.bytes.clone())),
            }
        }
        let any = next[state.mask.0 as usize..(state.mask.0 + state.mask.1) as usize].iter().any(|b| *b != 0);
        let mut group = vec![(FusedSites::REGISTERS, if any { next } else { Vec::new() })];
        group.extend(unit);
        group
    }
}

/// A commit a member's own reaction asked for.
struct RequestedCommitBytes {
    site: u32,
    bytes: Vec<u8>,
}

/// The designs only these tests run.
struct ReactionSources;

impl ReactionSources {
    /// The free-running clock, never fused.
    const CLOCK: &'static str = "module Osc(out clk: Bit = false) {\n    f: f64 = 100M where f > 0.0;\n}\n\
digital for Osc {\n    on clk.changed() {\n        clk <- !clk after 0.5 / f;\n    }\n}\n\n";

    /// A counter that counts only while `en`, an input of the design.
    fn gated() -> FusedDesign {
        let source = format!(
            "{}module G(in clk: Bit, in en: Bit, out q: Bit<u32> = 0) {{}}\ndigital for G {{\n    on clk.rise() {{\n        if en {{\n            q <- q + 1;\n        }}\n    }}\n}}\n\n\
             module Top() {{\n    signal clk: Bit;\n    signal en: Bit = false;\n    signal q: Bit<u32>;\n    let osc = Osc(clk);\n    let g = G(clk, en, q);\n}}\n",
            ReactionSources::CLOCK
        );
        FusedDesign::of("gated", &source, "Top")
    }

    /// A counter (member 0) and a divider of 100 by an input (member 1).
    fn divider() -> FusedDesign {
        let source = format!(
            "{}module Src(in clk: Bit, out q: Bit<u32> = 0) {{}}\ndigital for Src {{\n    on clk.rise() {{\n        q <- q + 1;\n    }}\n}}\n\n\
             module D(in clk: Bit, in d: Bit<u32>, out q: Bit<u32> = 0) {{}}\ndigital for D {{\n    on clk.rise() {{\n        q <- 100 / d;\n    }}\n}}\n\n\
             module Top() {{\n    signal clk: Bit;\n    signal d: Bit<u32> = 0;\n    signal n: Bit<u32>;\n    signal q: Bit<u32>;\n    let osc = Osc(clk);\n    let src = Src(clk, n);\n    let div = D(clk, d, q);\n}}\n",
            ReactionSources::CLOCK
        );
        FusedDesign::of("divider", &source, "Top")
    }

    /// A toggle flop watched by `Never`: one `require` record at each rising edge.
    fn checked() -> FusedDesign {
        let source = format!(
            "{}module T(in clk: Bit, out q: Bit = false) {{}}\ndigital for T {{\n    on clk.rise() {{\n        q <- !q;\n    }}\n}}\n\n\
             module Top() {{\n    signal clk: Bit;\n    signal t: Bit;\n    let osc = Osc(clk);\n    let flop = T(clk, t);\n    let watch = Never(clk, t);\n}}\n",
            ReactionSources::CLOCK
        );
        FusedDesign::of("checked", &source, "Top")
    }

    /// The scenario of a rising edge of the domain's first input, `registers` at the start values and unchanged.
    fn rising(library: &UnitLibrary, domain: &FusedDomainPlan, inputs: &[(usize, Vec<u8>)]) -> Scenario {
        let registers = domain.state.initial_registers();
        let mut quiet = Scenario::quiet_inputs(library, domain, 3);
        quiet[0] = (vec![1], vec![0], true);
        for (k, bytes) in inputs {
            quiet[*k] = (bytes.clone(), bytes.clone(), false);
        }
        Scenario { before: registers.clone(), after: registers, changed: false, inputs: quiet }
    }
}

#[test]
fn a_reaction_kernel_commits_what_its_reaction_commits() {
    // every scenario that triggers a member, on the bench cases (`dpwm` holds `Never`, `pipeline100_require` a record
    // per stage): the unit's one group is what the members' own reactions commit, applied in the engine's order
    for name in ["counter64", "fsm", "dpwm", "pipeline100_require", "flops100", "pipeline100", "chain100"] {
        UnitLibrary::bench(name, |library| {
            for (k, domain) in library.design.fusion.domains.iter().enumerate() {
                let mut unit = library.unit(k);
                let mut triggered = 0;
                for (i, scenario) in UnitRun::scenarios(library, domain).iter().enumerate() {
                    if !UnitRun::fires(&unit, domain, scenario) {
                        continue;
                    }
                    triggered += 1;
                    let (expected, finished) = ReactionOracle::of(library, domain, scenario).group(&scenario.after);
                    let (returned, made) = UnitRun::cells(&unit, domain, scenario).react(&mut unit);
                    let outcome = returned.unwrap_or_else(|e| panic!("{name}: scenario {i}: {e}"));
                    assert_eq!(made, expected, "{name}: scenario {i}: the group");
                    assert_eq!(outcome == ReactionOutcome::Finish, finished, "{name}: scenario {i}: the outcome");
                }
                assert!(triggered > 0, "{name}: a scenario triggers a member");
            }
        });
    }
}

#[test]
fn a_pass_that_commits_no_register_opens_its_group_with_the_marker() {
    UnitLibrary::with("gated", ReactionSources::gated, |library| {
        let domain = library.domain(0);
        let mut unit = library.unit(0);
        let en = domain.boundary.inputs.iter().position(|input| input.name == "Top.en").expect("`en` is an input");
        let off = ReactionSources::rising(library, domain, &[(en, vec![0])]);
        let (returned, made) = UnitRun::cells(&unit, domain, &off).react(&mut unit);
        assert_eq!(returned.expect("the pass runs"), ReactionOutcome::Continue);
        assert_eq!(made, [(FusedSites::REGISTERS, Vec::new())], "`en` low: the member commits nothing, the group is the zero-length marker alone");
        let on = ReactionSources::rising(library, domain, &[(en, vec![1])]);
        let (_, made) = UnitRun::cells(&unit, domain, &on).react(&mut unit);
        assert_eq!(made.len(), 1, "`en` high: one `registers` commit");
        let q = &domain.state.registers[0];
        assert_eq!(made[0].0, FusedSites::REGISTERS);
        assert_eq!(made[0].1[q.offset as usize..q.offset as usize + 4], 1u32.to_le_bytes(), "`q` counted once");
        assert_eq!(made[0].1[domain.state.mask.0 as usize], 1, "its mask bit set");
    });
}

#[test]
fn a_fault_in_a_member_names_its_ordinal_and_keeps_its_text() {
    UnitLibrary::with("divider", ReactionSources::divider, |library| {
        let domain = library.domain(0);
        let paths: Vec<&str> = domain.domain.members.iter().map(|m| library.ir().instance(*m).path()).collect();
        assert_eq!(paths, ["Top.src", "Top.div"], "the ordinals: `src` 0, `div` 1");
        let mut unit = library.unit(0);
        let d = domain.boundary.inputs.iter().position(|input| input.name == "Top.d").expect("`d` is an input");
        let scenario = ReactionSources::rising(library, domain, &[(d, 0u32.to_le_bytes().to_vec())]);
        let (returned, made) = UnitRun::cells(&unit, domain, &scenario).react(&mut unit);
        let fault = returned.expect_err("100 / 0 faults");
        assert_eq!(made, [(FusedSites::FAULT, 1u32.to_le_bytes().to_vec())], "the ordinal of `div`, and no group");
        let oracle = ReactionOracle::of(library, domain, &scenario);
        let (own, _) = oracle.run(domain.domain.members[1], 0);
        let own = own.expect_err("the member's own reaction faults");
        assert_eq!((fault.status, fault.code, fault.message.as_str()), (own.status, own.code, own.message.as_str()), "the member's own fault, unchanged");
    });
}

#[test]
fn a_record_is_committed_once_through_its_site() {
    UnitLibrary::with("checked", ReactionSources::checked, |library| {
        let domain = library.domain(0);
        let sites: Vec<(u32, &str)> = domain.sites.sites.iter().map(|site| (site.statement, site.record_pin.as_str())).collect();
        assert_eq!(sites, [(2, "Top.watch.checks")], "one site: `Never`'s `require`");
        let mut unit = library.unit(0);
        let scenario = ReactionSources::rising(library, domain, &[]);
        let (_, made) = UnitRun::cells(&unit, domain, &scenario).react(&mut unit);
        let records: Vec<&Vec<u8>> = made.iter().filter(|(statement, _)| *statement == 2).map(|(_, bytes)| bytes).collect();
        assert_eq!(records.len(), 1, "one record per rising edge: {made:?}");
        let oracle = ReactionOracle::of(library, domain, &scenario);
        let (_, own) = oracle.run(domain.domain.members[1], 0);
        assert_eq!(own.iter().map(|c| &c.bytes).collect::<Vec<_>>(), records, "the bytes `Never` records itself");
    });
}

#[test]
fn one_edge_of_a_thousand_flops_is_one_registers_commit() {
    UnitLibrary::bench("flops1000", |library| {
        let domain = library.domain(0);
        assert_eq!(domain.state.registers.len(), 1001, "the counter and the thousand flops");
        let mut unit = library.unit(0);
        let scenario = ReactionSources::rising(library, domain, &[]);
        let (returned, made) = UnitRun::cells(&unit, domain, &scenario).react(&mut unit);
        returned.expect("the pass runs");
        assert_eq!(made.len(), 1, "one commit for the whole edge");
        let (statement, bytes) = &made[0];
        assert_eq!((*statement, bytes.len()), (FusedSites::REGISTERS, domain.state.registers_size as usize));
        let mask = &bytes[domain.state.mask.0 as usize..(domain.state.mask.0 + domain.state.mask.1) as usize];
        assert_eq!(mask.iter().map(|b| b.count_ones()).sum::<u32>(), 1001, "every slot's bit");
        let flop = &domain.state.registers[1];
        assert_eq!(bytes[flop.offset as usize], 1, "each flop toggled");
    });
}
