//! Loops of undelayed definitions across instances (part III §8.2.3). The checker finds the loops one
//! module writes (`E0339`); a loop only the placed tree closes is found here, on the finished IR: the nets are the places of a
//! graph and each drive without an `after` is an edge from the places it reads to the one it writes (a drive of a resolved
//! carrier writes its holder's drive net, and the resolver of a net reads its drive nets). An array of carriers is one net
//! and each element a carrier, so its places are the runs of elements one drive writes: an element that follows its
//! neighbour is no loop. A loop that passes through a one-driver net is `E0339` naming its drives; a loop among resolved
//! nets is left to relaxation (§8.2.3).

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{CarrierRole, CarrierWindow, DependencyTarget, Holder, InstanceHandle, Ir, IrNetId, NetWindows};

use super::components::ReadGraph;

/// One loop of undelayed drives through a one-driver net: the paths of the instances that hold its drives and the carriers
/// they write, in net order.
pub(in crate::elaboration) struct LoopFault {
    /// `Top.a.y`: the instance and the carrier of each drive of the loop.
    pub(in crate::elaboration) drives: Vec<String>,
}

/// A place of the drive graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct DrivenPlace {
    /// The net.
    net: IrNetId,
    /// The first element of a run of an array net; 0 for any other net.
    first: u64,
    /// `None` for what the drives write; the end of a run that is read and that several drives write. It stands for all
    /// of them, so each reader of the run is one edge, and the run itself one edge per drive.
    gathered_until: Option<u64>,
}

impl DrivenPlace {
    /// The place of the whole net `net`, which is no array.
    fn whole(net: IrNetId) -> DrivenPlace {
        DrivenPlace { net, first: 0, gathered_until: None }
    }
}

/// The runs of elements of each array net the undelayed drives write, each the first element and the one after the last, in
/// order and apart from each other.
#[derive(Default)]
struct DrivenRuns {
    /// The runs of each net.
    runs: BTreeMap<IrNetId, Vec<(u64, u64)>>,
}

impl DrivenRuns {
    /// Records that a drive writes the elements `bounds` of `net`.
    fn add(&mut self, net: IrNetId, bounds: (u64, u64)) {
        self.runs.entry(net).or_default().push(bounds);
    }

    /// Puts the runs in order, two that share an element as one.
    fn settle(&mut self) {
        for runs in self.runs.values_mut() {
            runs.sort_unstable();
            runs.dedup_by(|next, held| {
                let shares = next.0 < held.1;
                if shares {
                    held.1 = held.1.max(next.1);
                }
                shares
            });
        }
    }

    /// The runs of `net` that hold an element of `bounds`.
    fn sharing(&self, net: IrNetId, bounds: (u64, u64)) -> &[(u64, u64)] {
        let runs = self.runs.get(&net).map_or(&[][..], Vec::as_slice);
        let start = runs.partition_point(|run| run.1 <= bounds.0);
        let end = runs.partition_point(|run| run.0 < bounds.1);
        &runs[start..end.max(start)]
    }
}

/// The drive graph of one elaborated design.
pub(in crate::elaboration) struct DriveLoops<'ir> {
    ir: &'ir Ir,
    /// The part of its array net each carrier stands for.
    windows: NetWindows,
    /// What the undelayed drives write of each array net.
    driven: DrivenRuns,
    /// For each place, the places its undelayed drives read, with a label for the drive that reads.
    reads: ReadGraph<DrivenPlace>,
}

impl<'ir> DriveLoops<'ir> {
    /// Every loop through a one-driver net of `ir`, in net order.
    pub(in crate::elaboration) fn run(ir: &'ir Ir) -> Vec<LoopFault> {
        let mut graph = DriveLoops { ir, windows: NetWindows::of(ir), driven: DrivenRuns::default(), reads: ReadGraph::default() };
        if graph.windows.has_arrays() {
            graph.collect_driven();
        }
        graph.collect();
        graph.faults()
    }

    /// The nets the machinery of a resolved net owns: its drive nets and its others nets, which are never one-driver.
    fn internal_nets(&self) -> BTreeSet<IrNetId> {
        self.ir.nets().filter_map(|net| net.resolution()).flat_map(|resolution| resolution.drives.iter().copied().chain(resolution.others.iter().map(|(_, net)| *net))).collect()
    }

    /// The elements of array nets the undelayed drives write.
    fn collect_driven(&mut self) {
        for instance in self.ir.instances() {
            for drive in instance.body().drives().iter().filter(|drive| drive.after.is_none()) {
                let Some(net) = self.written_net(instance, drive.carrier).filter(|net| self.windows.is_array(*net)) else { continue };
                let bounds = self.bounds(instance, drive.carrier, drive.element);
                self.driven.add(net, bounds);
            }
        }
        self.driven.settle();
    }

    /// The edges of every undelayed drive of every instance.
    fn collect(&mut self) {
        for instance in self.ir.instances() {
            let body = instance.body();
            for (index, drive) in body.drives().iter().enumerate() {
                if drive.after.is_some() {
                    continue;
                }
                let Some(target) = self.written_place(instance, drive.carrier, drive.element) else { continue };
                let label = format!("{}.{}", instance.path(), body.carriers()[drive.carrier as usize].name);
                let read = DependencyTarget::Drive(index as u32);
                let mut sources = Vec::new();
                for carrier in body.carrier_reads(read) {
                    self.add_read(instance, (carrier, None), &mut sources);
                }
                if self.windows.has_arrays() {
                    for (carrier, element) in body.element_reads(read) {
                        self.add_read(instance, (carrier, Some(element)), &mut sources);
                    }
                }
                // a resolver reads the drive nets its `resolve` lists, and a holder's `others()` the other drives of its net
                sources.extend(body.resolve_drive_reads(read).into_iter().filter_map(|c| instance.net(c as usize).map(|net| DrivenPlace::whole(net.id()))));
                for carrier in body.others_reads(read) {
                    sources.extend(self.other_drives(instance, carrier).into_iter().map(DrivenPlace::whole));
                }
                self.reads.add(target, sources, &label);
            }
        }
    }

    /// The elements of its array net that `carrier` of `instance`, or the element `element` of it, is.
    fn bounds(&self, instance: InstanceHandle<'ir>, carrier: u32, element: Option<u64>) -> (u64, u64) {
        let window = match element {
            Some(element) => Some(self.windows.element(instance, carrier as usize, element)),
            None => self.windows.window(instance, carrier as usize),
        };
        window.map_or((0, u64::MAX), CarrierWindow::bounds)
    }

    /// The place a drive of `carrier` of `instance`, or of the element `element` of it, writes.
    fn written_place(&self, instance: InstanceHandle<'ir>, carrier: u32, element: Option<u64>) -> Option<DrivenPlace> {
        let net = self.written_net(instance, carrier)?;
        if !self.windows.is_array(net) {
            return Some(DrivenPlace::whole(net));
        }
        let run = self.driven.sharing(net, self.bounds(instance, carrier, element)).first()?;
        Some(DrivenPlace { net, first: run.0, gathered_until: None })
    }

    /// Adds to `sources` the place a read of the carrier of `read` of `instance`, or of the element it names, is of; none for
    /// elements no undelayed drive writes, which no loop passes through.
    fn add_read(&mut self, instance: InstanceHandle<'ir>, read: (u32, Option<u64>), sources: &mut Vec<DrivenPlace>) {
        let (carrier, element) = read;
        let Some(net) = instance.net(carrier as usize).map(|net| net.id()) else { return };
        if !self.windows.is_array(net) {
            sources.push(DrivenPlace::whole(net));
            return;
        }
        let bounds = self.bounds(instance, carrier, element);
        match self.driven.sharing(net, bounds) {
            [] => {}
            [run] => sources.push(DrivenPlace { net, first: run.0, gathered_until: None }),
            runs => {
                let gathered = DrivenPlace { net, first: bounds.0, gathered_until: Some(bounds.1) };
                if !self.reads.holds(gathered) {
                    self.reads.add(gathered, runs.iter().map(|run| DrivenPlace { net, first: run.0, gathered_until: None }), "");
                }
                sources.push(gathered);
            }
        }
    }

    /// The net a drive of `carrier` of `instance` writes: the carrier's net, or for a resolved carrier the drive net of the
    /// instance's holder.
    fn written_net(&self, instance: InstanceHandle<'ir>, carrier: u32) -> Option<IrNetId> {
        let net = instance.net(carrier as usize)?;
        if !matches!(instance.body().carriers()[carrier as usize].role, CarrierRole::Resolved { .. }) {
            return Some(net.id());
        }
        let resolution = net.resolution()?;
        let position = resolution.holders.iter().position(|holder| *holder == Some(Holder { instance: instance.id(), carrier }))?;
        resolution.drives.get(position).copied()
    }

    /// The drive nets of the net of the resolved `carrier` of `instance` but its own.
    fn other_drives(&self, instance: InstanceHandle<'ir>, carrier: u32) -> Vec<IrNetId> {
        let Some(net) = instance.net(carrier as usize) else { return Vec::new() };
        let Some(resolution) = net.resolution() else { return Vec::new() };
        let own = resolution.holders.iter().position(|holder| *holder == Some(Holder { instance: instance.id(), carrier }));
        resolution.drives.iter().enumerate().filter(|(position, _)| Some(*position) != own).map(|(_, drive)| *drive).collect()
    }

    /// The strongly connected components with a cycle, those through a one-driver net as faults, in net order.
    fn faults(&self) -> Vec<LoopFault> {
        let internal = self.internal_nets();
        let one_driver = |net: IrNetId| !internal.contains(&net) && self.ir.net(net).resolution().is_none();
        let mut faults = Vec::new();
        for component in self.reads.loops() {
            if !component.iter().any(|place| one_driver(place.net)) {
                continue;
            }
            let members: BTreeSet<DrivenPlace> = component.iter().copied().collect();
            let mut drives: BTreeSet<String> = BTreeSet::new();
            // a gathered run holds no drive of its own: the drives of a loop are those of the places it gathers
            for place in component.iter().filter(|place| place.gathered_until.is_none()) {
                drives.extend(self.reads.reads_of(*place).iter().filter(|(source, _)| members.contains(source)).map(|(_, label)| label.clone()));
            }
            faults.push(LoopFault { drives: drives.into_iter().collect() });
        }
        faults
    }
}
