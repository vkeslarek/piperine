//! The places of a fused unit by key (`PlaceIndex`, FS-P3 AC 2 and 3): each place a member's read, write, statement
//! or trigger asks is found by one lookup that scans one entry, in a unit of a hundred members as in one of ten
//! thousand, and is the place the scan of the unit's slots, edges, members, sites and triggers finds; a design printed
//! twice is the same bytes; a unit the transpiler plans again after a refusal is printed from an index of its own plan.

use piperine_ir::InstanceId;
use piperine_parity::digital_cases::CompileSeries;
use piperine_plan::{BoundarySource, FusedDomainPlan, FusedNet, FusedSites, MemberReaction, SlotWriter};
use piperine_transpile::print::fused::{NetPlace, PlaceIndex};

use crate::fused_source::FusedDesign;

/// The scan of a unit's plan the index is held to: what `MemberPlaces` searched before the index.
struct PlaceScan<'a> {
    domain: &'a FusedDomainPlan,
}

impl PlaceScan<'_> {
    /// The place of `net`: a register slot, a definition slot, a boundary input, a boundary output, the first of each.
    fn net_place(&self, net: &FusedNet) -> Option<NetPlace> {
        let (state, boundary) = (&self.domain.state, &self.domain.boundary);
        if let Some(k) = state.registers.iter().position(|slot| slot.net == *net) {
            return Some(NetPlace::Register(k));
        }
        if let Some(k) = state.derived.iter().position(|slot| slot.net == *net) {
            return Some(NetPlace::Derived(k));
        }
        if let Some(k) = boundary.inputs.iter().position(|input| input.source == BoundarySource::Net(*net)) {
            return Some(NetPlace::Input(k));
        }
        boundary.outputs.iter().position(|output| output.net == *net).map(NetPlace::Output)
    }

    /// Every net the unit's plan names: its slots, its `changed` bytes and its edges.
    fn nets(&self) -> Vec<FusedNet> {
        let (state, boundary) = (&self.domain.state, &self.domain.boundary);
        let mut nets: Vec<FusedNet> = state.registers.iter().chain(&state.derived).chain(&state.register_previous).map(|slot| slot.net).collect();
        nets.extend(state.changed.iter().map(|byte| byte.about));
        nets.extend(boundary.inputs.iter().filter_map(|input| if let BoundarySource::Net(net) = input.source { Some(net) } else { None }));
        nets.extend(boundary.outputs.iter().map(|output| output.net));
        nets
    }

    /// Asks `index` every place of the unit and holds each answer to the scan; the lookups it asked.
    fn ask(&self, index: &PlaceIndex) -> u64 {
        let (state, boundary) = (&self.domain.state, &self.domain.boundary);
        let mut asked = 0;
        for net in self.nets() {
            assert_eq!(index.net_place(&net), self.net_place(&net), "{net:?}");
            assert_eq!(index.previous(&net), state.register_previous.iter().find(|slot| slot.net == net).map(|slot| slot.offset), "{net:?}");
            assert_eq!(index.changed(&net), state.changed.iter().find(|byte| byte.about == net).map(|byte| byte.offset), "{net:?}");
            asked += 3;
        }
        for (k, member) in self.domain.domain.members.iter().enumerate() {
            assert_eq!(index.ordinal(*member), Some(k as u32));
            asked += 1;
        }
        for byte in &state.triggers {
            assert_eq!(index.trigger(byte.about), state.triggers.iter().find(|held| held.about == byte.about).map(|held| held.offset));
            asked += 1;
        }
        for site in &self.domain.sites.sites {
            assert_eq!(index.site(site.member, site.reaction, site.member_statement), Some(site.statement));
            asked += 1;
        }
        for (k, input) in boundary.inputs.iter().enumerate() {
            if let BoundarySource::Param { instance, param } = input.source {
                assert_eq!(index.param(instance, param), boundary.inputs.iter().position(|held| held.source == input.source));
                assert!(index.param(instance, param) <= Some(k));
                asked += 2;
            }
        }
        for (k, site) in self.domain.sites.commits.iter().enumerate() {
            assert_eq!(index.site(site.member, site.reaction, site.member_statement), Some(FusedSites::FAULT + 1 + k as u32), "a statement of the unit of its own");
            assert_eq!(boundary.outputs[site.output].writer, SlotWriter::Register);
            asked += 1;
        }
        assert_eq!(index.ordinal(InstanceId(u32::MAX)), None, "an instance that is no member");
        assert_eq!(index.trigger(MemberReaction { instance: InstanceId(u32::MAX), reaction: 0 }), None);
        asked + 2
    }
}

/// The places of the unit of a flops case of `size` members: the lookups asked, and the entries scanned per lookup.
struct UnitPlaces;

impl UnitPlaces {
    /// The figures of the one unit of `flops<size>`.
    fn of(size: usize) -> (u64, f64) {
        let name = format!("flops{size}");
        let case = CompileSeries::named(&name).unwrap_or_else(|| piperine_parity::digital_cases::BenchCases::named(&name).unwrap_or_else(|| panic!("the case {name}")));
        let design = FusedDesign::of(&name, &case.source, case.top);
        let domain = design.fusion.domains.iter().max_by_key(|domain| domain.domain.members.len()).unwrap_or_else(|| panic!("{name}: a domain"));
        assert!(domain.domain.members.len() >= size, "{name}: the unit holds every flop");
        let index = PlaceIndex::of(domain);
        let asked = PlaceScan { domain }.ask(&index);
        assert_eq!(index.lookups(), asked, "{name}: every question is one lookup");
        (index.lookups(), index.scanned() as f64 / index.lookups() as f64)
    }
}

#[test]
fn a_place_is_found_by_one_lookup_whatever_the_unit_size() {
    let (small_lookups, small) = UnitPlaces::of(100);
    let (large_lookups, large) = UnitPlaces::of(10_000);
    assert!(large_lookups > 50 * small_lookups, "the large unit is asked far more: {small_lookups} then {large_lookups}");
    assert_eq!(small, 1.0, "one entry scanned per lookup in a unit of 100 members");
    assert_eq!(large, small, "the entries scanned per lookup do not grow with the unit");
}

#[test]
fn a_design_printed_twice_is_the_same_bytes() {
    for design in FusedDesign::bench_cases() {
        // two transpilers of one design, each printing for the first time: one transpiler memoizes its print, so the
        // same instance read twice would compare a text with itself
        let first = design.transpiler.printed().unwrap_or_else(|e| panic!("{}: {e}", design.name));
        let other = FusedDesign::bench(&design.name).transpiler.printed().unwrap_or_else(|e| panic!("{}: {e}", design.name));
        assert!(first.source == other.source, "{}: the source of one design is one text", design.name);
        assert!(first.tables == other.tables, "{}: the tables of one design are one byte string", design.name);
    }
}

/// A design whose first fusion plan holds a domain the printer refuses: `Sample` reads `prev()` of the net `Mix`
/// defines, so the domain is planned again without its members.
const REPLANNED: &str = "\
module Osc(out clk: Bit = false) { f: f64 = 100M where f > 0.0; }
digital for Osc { on clk.changed() { clk <- !clk after 0.5 / f; } }
module Counter(in clk: Bit, out n: Bit<u8> = 0) {}
digital for Counter { on clk.rise() { n <- n + 1; } }
module Mix(in a: Bit<u8>, out y: Bit<u8>) { y = a + 1; }
module Sample(in clk: Bit, in y: Bit<u8>) {}
digital for Sample { on clk.rise() { emit(\"previous\", prev: y.prev(), value: y); } }
module Top() {
    signal clk: Bit; signal n: Bit<u8>; signal y: Bit<u8>;
    let osc = Osc(clk);
    let counter = Counter(clk, n);
    let mix = Mix(n, y);
    let sample = Sample(clk, y);
}
";

#[test]
fn a_replanned_unit_has_an_index_of_its_own() {
    let design = FusedDesign::of("replanned", REPLANNED, "Top");
    let left: Vec<String> = design.fusion.report(design.ir()).left.iter().filter(|(_, why)| matches!(why, piperine_plan::FusionExclusion::UnprintedForm(_))).map(|(path, _)| path.clone()).collect();
    assert!(!left.is_empty(), "the first plan's domain was refused and planned again");
    let unprinted: Vec<InstanceId> = design.ir().instances().filter(|instance| left.contains(&instance.path().to_string())).map(|instance| instance.id()).collect();
    assert!(!design.fusion.domains.is_empty(), "the plan made again keeps a domain");
    for domain in &design.fusion.domains {
        let index = PlaceIndex::of(domain);
        PlaceScan { domain }.ask(&index);
        for member in &unprinted {
            assert_eq!(index.ordinal(*member), None, "a member of the refused domain is not in the index of the plan made again");
        }
    }
    let source = design.transpiler.source().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(source.matches("mod fused").count(), design.fusion.domains.len(), "one unit printed per domain of the plan made again");
}
