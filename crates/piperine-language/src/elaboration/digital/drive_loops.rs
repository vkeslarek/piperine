//! Loops of definitions through elements (part III §8.2.3): a drive that depends on itself with no reaction and no
//! `after` in between is a loop, and one that passes through a one-driver carrier is an error, `E0339` naming its
//! drives. The checker finds the loops among definitions of whole carriers; a definition of an element, one written in
//! generation, and a read at a run-time element are known only here, where every element is folded: the drives of the
//! body form a graph (a drive reaches the drives that read what it writes), and every cycle through a one-driver carrier
//! is reported, once, at its first drive, naming each element (`b[1]`, `b[2]`) as the source writes it. The value of a one-driver
//! carrier is followed level by level: a definition that writes `st.m` and reads `st.n` depends on the definitions of `st.n` alone,
//! and a read of the whole of `st` on all of them. The drive of the IR writes a whole value, so the fields of such a carrier are
//! told apart where they are composed (`field_definitions.rs`).

use super::DigitalLowering;
use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{Expression, ExpressionId as LoweredExpr};

use super::components::ReadGraph;
use super::drive_overlaps::{DriveSite, ElementReach};
use crate::msl::Diagnostic;
use crate::pom::DeclarationId;
use crate::types::CheckedType;

/// What one drive writes or reads of one carrier of the body: an element, or the whole carrier (a read at a run-time
/// element may be any of them), and in it a part of its value.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct CarrierPart {
    /// The carrier of the body.
    pub(super) carrier: u32,
    /// The element; `None` for the whole carrier.
    pub(super) element: Option<u64>,
    /// The fields and the constant element indexes from the value to the part, outermost first; none for the whole value.
    pub(super) levels: Vec<u32>,
}

impl CarrierPart {
    /// The whole value of the element `element` of `carrier`.
    fn whole(carrier: u32, element: Option<u64>) -> CarrierPart {
        CarrierPart { carrier, element, levels: Vec::new() }
    }

    /// Whether a write of this part reaches a read of `read`, which is of the same value: one of the two is in the other.
    fn feeds(&self, read: &CarrierPart) -> bool {
        self.levels.iter().zip(&read.levels).all(|(written, read)| written == read)
    }
}

/// One undelayed drive of the body.
struct UndelayedDrive {
    /// What it writes.
    written: CarrierPart,
    /// What its value reads.
    reads: BTreeSet<CarrierPart>,
}

/// A point of the graph of the undelayed drives of a body: a drive, or a part of a carrier some drive reads, each by its place. A drive
/// reads parts, and a part reads the drives that write it, so the edges are as many as the reads and the writes and not as the pairs of
/// drives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum LoopPoint {
    /// The drive, by its place among the undelayed ones.
    Drive(usize),
    /// The part read, by its place among the parts read.
    Part(usize),
}

/// The undelayed drives of a body, by the value they write.
struct UndelayedDrivesByValue<'drives> {
    /// The drives.
    drives: &'drives [UndelayedDrive],
    /// The drives that write each carrier or element, or a part of it, in order.
    of_value: BTreeMap<(u32, Option<u64>), Vec<usize>>,
    /// The drives that write each carrier, whole or an element of it, in order.
    of_carrier: BTreeMap<u32, Vec<usize>>,
}

impl<'drives> UndelayedDrivesByValue<'drives> {
    /// The values `drives` write.
    fn new(drives: &'drives [UndelayedDrive]) -> UndelayedDrivesByValue<'drives> {
        let mut values = UndelayedDrivesByValue { drives, of_value: BTreeMap::new(), of_carrier: BTreeMap::new() };
        for (place, drive) in drives.iter().enumerate() {
            values.of_value.entry((drive.written.carrier, drive.written.element)).or_default().push(place);
            values.of_carrier.entry(drive.written.carrier).or_default().push(place);
        }
        values
    }

    /// The drives whose value `read` is of: those of the whole carrier and, for an element, those of that element; every one of the
    /// carrier for a read of the whole, or of an element only the run knows.
    fn of_read(&self, read: &CarrierPart) -> impl Iterator<Item = usize> {
        let found = match read.element {
            None => [self.of_carrier.get(&read.carrier), None],
            Some(_) => [self.of_value.get(&(read.carrier, None)), self.of_value.get(&(read.carrier, read.element))],
        };
        found.into_iter().flatten().flatten().copied()
    }

    /// The loops among the drives and the count of points the search visited: each loop the places of its drives in order, the loops in
    /// the order of their first drive. A write of the value of a read reaches it when `reaches` says so.
    fn loops(&self, reaches: impl Fn(&CarrierPart, &CarrierPart) -> bool) -> (Vec<Vec<usize>>, usize) {
        let mut parts: BTreeMap<&CarrierPart, usize> = BTreeMap::new();
        let mut reads: ReadGraph<LoopPoint> = ReadGraph::default();
        for (place, drive) in self.drives.iter().enumerate() {
            for read in &drive.reads {
                let next = parts.len();
                let part = *parts.entry(read).or_insert(next);
                reads.add(LoopPoint::Drive(place), [LoopPoint::Part(part)], "");
            }
        }
        for (read, part) in parts {
            reads.add(LoopPoint::Part(part), self.of_read(read).filter(|drive| reaches(&self.drives[*drive].written, read)).map(LoopPoint::Drive), "");
        }
        // the drives come before the parts in the order of the points, so a loop starts at its first drive
        let drives_of = |points: Vec<LoopPoint>| points.into_iter().filter_map(|point| if let LoopPoint::Drive(drive) = point { Some(drive) } else { None }).collect();
        let loops = reads.loops().into_iter().map(drives_of).collect();
        (loops, reads.net_visits())
    }
}

impl DigitalLowering<'_, '_, '_> {
    /// `E0339` for each loop of the undelayed drives of the body through a one-driver carrier, as the instance `instance`
    /// elaborates them. A loop whose drives the checker judged already (whole carriers only) never reaches here. The answer is the
    /// values, a carrier or an element of one, whose fields depend on one another without a loop: their drives are loops of whole
    /// values, so each field needs a carrier of its own (`compose_field_definitions`).
    pub(in crate::elaboration) fn judge_drive_loops(&mut self, instance: &str) -> BTreeSet<(u32, Option<u64>)> {
        let one_driver = self.one_driver_carriers();
        let drives: Vec<UndelayedDrive> = self
            .state.digital.structure
            .drives
            .iter()
            .filter(|drive| drive.after.is_none())
            .map(|drive| {
                // `resolve` reads the whole of each drive, so a resolved value depends on every level of it
                let levels = if one_driver.contains_key(&drive.carrier) { self.named_levels(&drive.path) } else { Vec::new() };
                UndelayedDrive { written: CarrierPart { carrier: drive.carrier, element: drive.element, levels }, reads: self.parts_read(drive.value, &one_driver) }
            })
            .collect();
        let written = UndelayedDrivesByValue::new(&drives);
        let (loops, visits) = written.loops(CarrierPart::feeds);
        self.state.statistics.loop_steps += visits;
        for cycle in loops {
            // a loop among drives of resolved carriers only settles by relaxation (§8.2.3)
            if !cycle.iter().any(|k| one_driver.contains_key(&drives[*k].written.carrier)) {
                continue;
            }
            let names: Vec<String> = cycle.iter().map(|k| format!("`{}`", self.part_name(&one_driver, &drives[*k].written))).collect();
            self.report_loop(&drives[cycle[0]].written, &one_driver, &names, instance);
        }
        if drives.iter().all(|drive| drive.written.levels.is_empty()) {
            return BTreeSet::new();
        }
        let (of_values, visits) = written.loops(|_, _| true);
        self.state.statistics.loop_steps += visits;
        of_values.into_iter().flatten().map(|k| &drives[k].written).filter(|written| !written.levels.is_empty()).map(|written| (written.carrier, written.element)).collect()
    }

    /// The carriers of the body of a one-driver nature, each with the declaration it is (frame 0 first).
    pub(super) fn one_driver_carriers(&self) -> BTreeMap<u32, DeclarationId> {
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
    fn parts_read(&self, value: LoweredExpr, one_driver: &BTreeMap<u32, DeclarationId>) -> BTreeSet<CarrierPart> {
        let mut parts = BTreeSet::new();
        let mut stack = vec![value];
        while let Some(at) = stack.pop() {
            match self.part_named(at, one_driver) {
                Some(part) => {
                    parts.insert(part);
                    // the index of an element is read beside it; the path of a field holds nothing else
                    if let Some(Expression::CarrierElement { index, .. } | Expression::ElementPrevious { index, .. } | Expression::ElementChanged { index, .. }) = self.state.builder.expression_kind(at) {
                        stack.push(*index);
                    }
                }
                None => stack.extend(self.operands_of(at)),
            }
        }
        parts
    }

    /// The operands of the lowered expression `at` and of its statements.
    pub(super) fn operands_of(&self, at: LoweredExpr) -> Vec<LoweredExpr> {
        let Some(kind) = self.state.builder.expression_kind(at) else { return Vec::new() };
        let mut operands = kind.operands();
        operands.extend(kind.statements().iter().filter_map(|statement| self.state.builder.statement_kind(*statement)).flat_map(|statement| statement.operands()));
        operands
    }

    /// The part of a carrier the lowered expression `at` is a read of: a carrier, an element of one, or a field or a constant
    /// element of the value of one of `one_driver`. `None` for any other expression, whose operands may read some.
    pub(super) fn part_named(&self, at: LoweredExpr, one_driver: &BTreeMap<u32, DeclarationId>) -> Option<CarrierPart> {
        match self.state.builder.expression_kind(at)? {
            Expression::Carrier(carrier) | Expression::Previous(carrier) => Some(CarrierPart::whole(*carrier, None)),
            Expression::CarrierElement { carrier, index } | Expression::ElementPrevious { carrier, index } | Expression::ElementChanged { carrier, index } => Some(CarrierPart::whole(*carrier, self.constant_index(*index))),
            Expression::Field { expression, index } => self.part_below(*expression, *index, one_driver),
            Expression::Index { expression, index } => {
                let level = self.constant_index(*index).and_then(|at| u32::try_from(at).ok())?;
                self.part_below(*expression, level, one_driver)
            }
            _ => None,
        }
    }

    /// The part `level` of the part `whole` reads. `None` where the levels of the value are not told apart: a carrier that is not of
    /// `one_driver`, an array of carriers read whole, a value of the past.
    fn part_below(&self, whole: LoweredExpr, level: u32, one_driver: &BTreeMap<u32, DeclarationId>) -> Option<CarrierPart> {
        let mut part = self.part_named(whole, one_driver)?;
        let told_apart = match self.state.builder.expression_kind(whole)? {
            Expression::Carrier(carrier) => self.state.digital.structure.carriers[*carrier as usize].count.is_none(),
            Expression::CarrierElement { .. } => part.element.is_some(),
            Expression::Field { .. } | Expression::Index { .. } => true,
            _ => false,
        };
        if !told_apart || !one_driver.contains_key(&part.carrier) {
            return None;
        }
        part.levels.push(level);
        Some(part)
    }

    /// The name of `part` as the source writes it: `b[1]`, `g[1][0]`, `st.n`, or the carrier's own name.
    fn part_name(&mut self, carriers: &BTreeMap<u32, DeclarationId>, part: &CarrierPart) -> String {
        let fallback = self.state.digital.structure.carriers[part.carrier as usize].name.clone();
        let Some(decl) = carriers.get(&part.carrier) else { return fallback };
        let value = match part.element {
            Some(at) => self.shared_element_name(*decl, ElementReach::Run(at, at + 1)),
            None => self.state.design.declaration_data(*decl).name.as_ref().map_or(fallback, |n| n.text.clone()),
        };
        format!("{value}{}", self.levels_name(*decl, &part.levels))
    }

    /// The fields and the elements `levels` of the value the carrier `decl` holds, as the source writes them: `.n`, `.word[1]`.
    fn levels_name(&self, decl: DeclarationId, levels: &[u32]) -> String {
        let carrier = self.state.constants.typed_carrier(decl).or_else(|| self.state.constants.typed_carrier_array(decl));
        let mut held = match carrier.as_ref().map(CheckedType::innermost) {
            Some(CheckedType::Carrier { value, .. }) => (**value).clone(),
            _ => return String::new(),
        };
        let mut name = String::new();
        for level in levels {
            let at = *level as usize;
            let below = match &held {
                CheckedType::Struct(nominal) => self.state.types.instance_fields(nominal.declaration, nominal).into_iter().nth(at).map(|field| (format!(".{}", field.name.unwrap_or_else(|| at.to_string())), field.value_type)),
                CheckedType::Tuple(parts) => parts.get(at).map(|part| (format!(".{at}"), part.clone())),
                CheckedType::Array(element, _) => Some((format!("[{at}]"), (**element).clone())),
                _ => None,
            };
            let Some((written, below)) = below else { break };
            name.push_str(&written);
            held = below;
        }
        name
    }

    /// `E0339` at the first drive of a loop that writes `first`, naming every drive of it.
    fn report_loop(&mut self, first: &CarrierPart, carriers: &BTreeMap<u32, DeclarationId>, names: &[String], instance: &str) {
        let reach = ElementReach::of_element(first.element.is_some(), first.element);
        let of_value = |site: &&DriveSite| site.carrier == first.carrier && site.reach == reach && (first.levels.is_empty() || site.fields == first.levels);
        let site = self.state.digital.structure.drive_sites.iter().find(of_value).map(|site| (site.file, site.span));
        let (file, span) = match (site, carriers.get(&first.carrier)) {
            (Some(site), _) => site,
            (None, Some(decl)) => (self.state.design.declaration_data(*decl).file, self.state.design.declaration_data(*decl).span),
            (None, None) => return,
        };
        let message = format!("undelayed definitions of {} in `{instance}` depend on each other: a loop through one-driver carriers (§8.2.3)", names.join(", "));
        self.report(file, Diagnostic::new("E0339", message, span, "a loop of definitions"));
    }
}
