//! Loops of definitions through elements (part III §8.2.3): a drive that depends on itself with no reaction and no
//! `after` in between is a loop, and one that passes through a one-driver carrier is an error, `E0339` naming its
//! drives. The checker finds the loops among definitions of whole carriers; a definition of an element, one written in
//! generation, and a read at a run-time element are known only here, where every element is folded: the drives of the
//! body form a graph (a drive reaches the drives that read what it writes), and every cycle through a one-driver carrier
//! is reported, once, at its first drive, naming each element (`b[1]`, `b[2]`) as the source writes it.

use super::DigitalLowering;
use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{Expression, ExpressionId as LoweredExpr};

use super::components::ReadGraph;
use super::drive_overlaps::ElementReach;
use crate::msl::Diagnostic;
use crate::pom::DeclarationId;

/// What one drive writes or reads of one carrier of the body: an element, or the whole carrier (a read at a run-time
/// element may be any of them).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct CarrierPart {
    /// The carrier of the body.
    carrier: u32,
    /// The element; `None` for the whole carrier.
    element: Option<u64>,
}

/// A point of the graph of the undelayed drives of a body: a drive, or a part of a carrier some drive reads. A drive reads parts, and a
/// part reads the drives that write it, so the edges are as many as the reads and the writes and not as the pairs of drives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum LoopPoint {
    /// The drive, by its place among the undelayed ones.
    Drive(usize),
    /// The part read.
    Part(CarrierPart),
}

/// The undelayed drives of a body, by what they write.
#[derive(Default)]
struct WrittenParts {
    /// The drives that write each part, in order.
    of_part: BTreeMap<CarrierPart, Vec<usize>>,
    /// The drives that write each carrier, whole or an element of it, in order.
    of_carrier: BTreeMap<u32, Vec<usize>>,
}

impl WrittenParts {
    /// The drive at `drive` writes `written`.
    fn add(&mut self, drive: usize, written: CarrierPart) {
        self.of_part.entry(written).or_default().push(drive);
        self.of_carrier.entry(written.carrier).or_default().push(drive);
    }

    /// The drives a read of `read` depends on: those of the whole carrier and, for an element, those of that element; every one of the
    /// carrier for a read of the whole, or of an element only the run knows.
    fn feeding(&self, read: CarrierPart) -> Vec<LoopPoint> {
        let whole = CarrierPart { carrier: read.carrier, element: None };
        let found = match read.element {
            None => [self.of_carrier.get(&read.carrier), None],
            Some(_) => [self.of_part.get(&whole), self.of_part.get(&read)],
        };
        found.into_iter().flatten().flatten().map(|drive| LoopPoint::Drive(*drive)).collect()
    }
}

impl DigitalLowering<'_, '_, '_> {
    /// `E0339` for each loop of the undelayed drives of the body through a one-driver carrier, as the instance `instance`
    /// elaborates them. A loop whose drives the checker judged already (whole carriers only) never reaches here.
    pub(in crate::elaboration) fn judge_drive_loops(&mut self, instance: &str) {
        let mut reads: ReadGraph<LoopPoint> = ReadGraph::default();
        let mut written = Vec::new();
        let mut writers = WrittenParts::default();
        let mut parts = BTreeSet::new();
        for drive in self.state.digital.structure.drives.iter().filter(|drive| drive.after.is_none()) {
            let of_drive = self.parts_read(drive.value);
            let part = CarrierPart { carrier: drive.carrier, element: drive.element };
            writers.add(written.len(), part);
            reads.add(LoopPoint::Drive(written.len()), of_drive.iter().map(|read| LoopPoint::Part(*read)), "");
            written.push(part);
            parts.extend(of_drive);
        }
        for part in parts {
            reads.add(LoopPoint::Part(part), writers.feeding(part), "");
        }
        let one_driver = self.one_driver_carriers();
        // the drives come before the parts in the order of the points, so a loop starts at its first drive and the loops are in the
        // order of theirs
        let loops = reads.loops();
        self.state.statistics.loop_steps += reads.net_visits();
        for points in loops {
            let cycle: Vec<CarrierPart> = points.into_iter().filter_map(|point| if let LoopPoint::Drive(drive) = point { Some(written[drive]) } else { None }).collect();
            // a loop among drives of resolved carriers only settles by relaxation (§8.2.3)
            if !cycle.iter().any(|part| one_driver.contains_key(&part.carrier)) {
                continue;
            }
            let names: Vec<String> = cycle.iter().map(|part| format!("`{}`", self.part_name(&one_driver, *part))).collect();
            self.report_loop(cycle[0], &one_driver, &names, instance);
        }
    }

    /// The carriers of the body of a one-driver nature, each with the declaration it is (frame 0 first).
    fn one_driver_carriers(&self) -> BTreeMap<u32, DeclarationId> {
        let mut found = BTreeMap::new();
        for frame in &self.state.structure.frames {
            for (decl, carrier) in &frame.carriers {
                if self.state.types.is_one_driver(*decl) {
                    found.entry(*carrier).or_insert(*decl);
                }
            }
        }
        found
    }

    /// The parts of carriers the lowered expression `value` reads, through every operand and statement.
    fn parts_read(&self, value: LoweredExpr) -> BTreeSet<CarrierPart> {
        let mut parts = BTreeSet::new();
        let mut stack = vec![value];
        while let Some(at) = stack.pop() {
            let Some(kind) = self.state.builder.expression_kind(at) else { continue };
            match kind {
                Expression::Carrier(carrier) | Expression::Previous(carrier) => {
                    parts.insert(CarrierPart { carrier: *carrier, element: None });
                }
                Expression::CarrierElement { carrier, index } | Expression::ElementPrevious { carrier, index } | Expression::ElementChanged { carrier, index } => {
                    let element = match self.state.builder.expression_kind(*index) {
                        Some(Expression::Integer(at)) => u64::try_from(*at).ok(),
                        _ => None,
                    };
                    parts.insert(CarrierPart { carrier: *carrier, element });
                }
                _ => {}
            }
            stack.extend(kind.operands());
            for stmt in kind.statements() {
                if let Some(stmt) = self.state.builder.statement_kind(*stmt) {
                    stack.extend(stmt.operands());
                }
            }
        }
        parts
    }

    /// The name of `part` as the source writes it: `b[1]`, `g[1][0]`, or the carrier's own name.
    fn part_name(&mut self, carriers: &BTreeMap<u32, DeclarationId>, part: CarrierPart) -> String {
        let fallback = self.state.digital.structure.carriers[part.carrier as usize].name.clone();
        match (carriers.get(&part.carrier), part.element) {
            (Some(decl), Some(at)) => self.shared_element_name(*decl, ElementReach::Run(at, at + 1)),
            (Some(decl), None) => self.state.design.declaration_data(*decl).name.as_ref().map_or(fallback, |n| n.text.clone()),
            (None, _) => fallback,
        }
    }

    /// `E0339` at the first drive of a loop that writes `first`, naming every drive of it.
    fn report_loop(&mut self, first: CarrierPart, carriers: &BTreeMap<u32, DeclarationId>, names: &[String], instance: &str) {
        let reach = ElementReach::of_element(first.element.is_some(), first.element);
        let site = self.state.digital.structure.drive_sites.iter().find(|site| site.carrier == first.carrier && site.reach == reach).map(|site| (site.file, site.span));
        let (file, span) = match (site, carriers.get(&first.carrier)) {
            (Some(site), _) => site,
            (None, Some(decl)) => (self.state.design.declaration_data(*decl).file, self.state.design.declaration_data(*decl).span),
            (None, None) => return,
        };
        let message = format!("undelayed definitions of {} in `{instance}` depend on each other: a loop through one-driver carriers (§8.2.3)", names.join(", "));
        self.report(file, Diagnostic::new("E0339", message, span, "a loop of definitions"));
    }
}
