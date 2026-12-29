//! The chains of derivatives a transient refuses (§17.2 Resolution "a derivative of a derivative", Appendix C.2),
//! found from the matrix pattern alone.
//!
//! The pattern's rows are matched to its unknowns (Hopcroft and Karp) and split into strongly connected
//! blocks (Tarjan): a block's unknowns are solved together, after the blocks they read. A `TIME_DERIVATIVE`
//! term **integrates** when some unknown its state reads is solved in one of its rows' blocks: its derivative
//! takes part in solving its own state, as a capacitor's on a node does. Otherwise it **differentiates**: its state
//! is known before its derivative, as a `ddt` of a drive is. A differentiating term whose state reads, through any
//! block it reads, a row another differentiating term adds its derivative to is a **chain**: it would differentiate a
//! derivative, which a transient refuses before its first step. Every term keeps TR-BDF2's companion.
//!
//! A `ddt` whose value **enters no equation** is no part of a chain: its rows and every block they feed, transitively, solve
//! only flows (and kept outputs) that nothing reads, so no solved potential and nothing the run shows holds its number. What
//! the devices watch and what the host prints or records ([`HostReads`]) counts as a read.
//!
//! A term that names no pin and keeps a history has an output that other terms read (ABI §6.1). It stands in the pattern as the row and
//! the unknown it would have as a node: its row reads its own unknown and what its value reads, and the readers of its output read
//! that unknown. So a chain through it is found as any other.

use std::collections::{BTreeMap, BTreeSet};

use piperine_abi::shape::specification::TermOperator;

use crate::netlist::{AnalogReference, AnalogVariable, BranchIdentifier};

use super::plan::{DevicePlanSource, DeviceInstancePlan, HeldRead, TermPlan};

/// What the host of a run prints or records of the analog solve, beside what the devices watch.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HostReads {
    /// The branches whose flow is printed.
    pub flows: Vec<BranchIdentifier>,
    /// The flow terms printed or recorded, each by instance path and term name.
    pub terms: Vec<(String, String)>,
}

/// The unknowns something reads besides the equations.
#[derive(Debug, Default)]
struct ReadUnknowns {
    /// Per unknown that is a flow or a kept output, whether nothing outside the equations reads it.
    silent: BTreeSet<usize>,
}

impl ReadUnknowns {
    /// The flows and kept outputs of `instances` that neither a watch of a device, a reaction (`sampled`) nor the host (`host`)
    /// reads.
    fn of(instances: &[DeviceInstancePlan], outputs: &OutputUnknowns, sampled: &[Option<usize>], host: &HostReads) -> ReadUnknowns {
        let mut silent: BTreeSet<usize> = outputs.unknowns.values().copied().collect();
        let mut read: BTreeSet<usize> = sampled.iter().flatten().copied().collect();
        for (i, inst) in instances.iter().enumerate() {
            let columns = inst.terms.iter().flat_map(|term| term.direct.iter().map(|(_, column)| column)).chain(inst.limits.iter().flat_map(|limit| &limit.columns));
            let ends = inst.terms.iter().flat_map(|term| [&term.plus, &term.minus]).flatten();
            for reference in columns.chain(ends) {
                Self::flow(reference, host, &mut silent, &mut read);
            }
            let watched = inst.variables.iter().chain(&inst.traces).chain(inst.step_bounds.iter().map(|bound| &bound.watch)).filter_map(|watch| watch.value);
            for at in watched.chain(inst.crossings.iter().filter_map(|crossing| crossing.value)) {
                for source in inst.sources_of(at) {
                    match source {
                        DevicePlanSource::Unknown(unknown) => {
                            read.insert(unknown);
                        }
                        DevicePlanSource::TermOutput(term) => read.extend(outputs.unknowns.get(&(i, term))),
                        DevicePlanSource::LimitValue(limit) => read.extend(inst.limits[limit].columns.iter().filter_map(AnalogReference::index)),
                        _ => {}
                    }
                }
            }
        }
        for (path, name) in &host.terms {
            if let Some((i, inst)) = instances.iter().enumerate().find(|(_, inst)| inst.path == *path) {
                Self::printed(i, inst, name, outputs, &mut read);
            }
        }
        silent.retain(|unknown| !read.contains(unknown));
        ReadUnknowns { silent }
    }

    /// Takes in what the flow of the term `name` of instance `i`, which the host prints, holds: the output it keeps and those it
    /// reads, transitively.
    fn printed(i: usize, inst: &DeviceInstancePlan, name: &str, outputs: &OutputUnknowns, read: &mut BTreeSet<usize>) {
        let mut pending: Vec<usize> = inst.terms.iter().enumerate().filter(|(_, term)| term.name == name).map(|(t, _)| t).collect();
        let mut seen = BTreeSet::new();
        while let Some(t) = pending.pop() {
            if !seen.insert(t) {
                continue;
            }
            read.extend(outputs.unknowns.get(&(i, t)));
            // the rate of a `ddt` the term adds is a column it reads
            read.extend(DerivativeClassification::columns(inst, &inst.terms[t]));
            pending.extend(inst.terms[t].via.iter().filter_map(|(_, held)| match held {
                HeldRead::Output(output) => Some(*output),
                HeldRead::Limit(_) | HeldRead::Source(_) => None,
            }));
        }
    }

    /// Takes the unknown of `reference` in when it is a flow: silent, or read when the host prints it.
    fn flow(reference: &AnalogReference, host: &HostReads, silent: &mut BTreeSet<usize>, read: &mut BTreeSet<usize>) {
        let (Some(unknown), AnalogVariable::Branch(branch)) = (reference.index(), reference.variable().as_ref()) else { return };
        silent.insert(unknown);
        if host.flows.contains(branch) {
            read.insert(unknown);
        }
    }
}

/// The rows a matching gives each column and the column it gives each row; `None` where none.
#[derive(Debug)]
pub(super) struct Matching {
    /// Per row, its column.
    pub(super) column_of_row: Vec<Option<usize>>,
    /// Per column, its row.
    pub(super) row_of_column: Vec<Option<usize>>,
}

impl Matching {
    /// A maximum matching of the rows of `adjacency` (the columns of each row) to `columns` columns, by
    /// Hopcroft and Karp's shortest augmenting paths after a greedy start.
    pub(super) fn maximum(adjacency: &[Vec<usize>], columns: usize) -> Matching {
        let mut matching = Matching { column_of_row: vec![None; adjacency.len()], row_of_column: vec![None; columns] };
        for (row, adjacent) in adjacency.iter().enumerate() {
            if let Some(&column) = adjacent.iter().find(|column| matching.row_of_column[**column].is_none()) {
                matching.join(row, column);
            }
        }
        let mut layers = vec![usize::MAX; adjacency.len()];
        while matching.layer(adjacency, &mut layers) {
            let mut next = vec![0usize; adjacency.len()];
            for row in 0..adjacency.len() {
                if matching.column_of_row[row].is_none() {
                    matching.augment(adjacency, row, &mut layers, &mut next);
                }
            }
        }
        matching
    }

    /// Matches `row` to `column`.
    fn join(&mut self, row: usize, column: usize) {
        self.column_of_row[row] = Some(column);
        self.row_of_column[column] = Some(row);
    }

    /// The breadth-first layers from the free rows; `true` when a free column is reachable.
    fn layer(&self, adjacency: &[Vec<usize>], layers: &mut [usize]) -> bool {
        let mut queue = std::collections::VecDeque::new();
        for (row, layer) in layers.iter_mut().enumerate() {
            *layer = if self.column_of_row[row].is_none() { 0 } else { usize::MAX };
            if *layer == 0 {
                queue.push_back(row);
            }
        }
        let mut free = false;
        while let Some(row) = queue.pop_front() {
            for &column in &adjacency[row] {
                match self.row_of_column[column] {
                    None => free = true,
                    Some(other) if layers[other] == usize::MAX => {
                        layers[other] = layers[row] + 1;
                        queue.push_back(other);
                    }
                    Some(_) => {}
                }
            }
        }
        free
    }

    /// One augmenting path from the free row `start` along the layers, depth first without recursion;
    /// `next` is where each row's search stands.
    fn augment(&mut self, adjacency: &[Vec<usize>], start: usize, layers: &mut [usize], next: &mut [usize]) {
        let mut path = vec![start];
        while let Some(&row) = path.last() {
            let Some(&column) = adjacency[row].get(next[row]) else {
                layers[row] = usize::MAX;
                path.pop();
                continue;
            };
            next[row] += 1;
            match self.row_of_column[column] {
                None => {
                    for &taken in path.iter().rev() {
                        self.join(taken, adjacency[taken][next[taken] - 1]);
                    }
                    return;
                }
                Some(other) if layers[other] == layers[row].wrapping_add(1) => path.push(other),
                Some(_) => {}
            }
        }
    }
}

/// The strongly connected blocks of the rows under a matching: row `k` follows row `i` when `k` reads the
/// column matched to `i`.
#[derive(Debug)]
struct Blocks {
    /// Per row, its block; blocks are numbered sinks first, so a block reads only blocks of larger numbers.
    of_row: Vec<usize>,
    /// The number of blocks.
    count: usize,
}

impl Blocks {
    /// The blocks of `adjacency` under `matching`, by Tarjan's algorithm without recursion; `readers` gives
    /// the rows that read each column.
    fn of(readers: &[Vec<usize>], matching: &Matching) -> Blocks {
        let rows = matching.column_of_row.len();
        let successors = |row: usize| -> &[usize] { matching.column_of_row[row].map_or(&[], |column| readers[column].as_slice()) };
        let mut index = vec![usize::MAX; rows];
        let mut low = vec![0usize; rows];
        let mut on_stack = vec![false; rows];
        let mut stack = Vec::new();
        let mut of_row = vec![usize::MAX; rows];
        let mut count = 0;
        let mut counter = 0;
        for root in 0..rows {
            if index[root] != usize::MAX {
                continue;
            }
            let mut frames: Vec<(usize, usize)> = vec![(root, 0)];
            index[root] = counter;
            low[root] = counter;
            counter += 1;
            stack.push(root);
            on_stack[root] = true;
            while let Some(&(row, position)) = frames.last() {
                if let Some(&next) = successors(row).get(position) {
                    if let Some(frame) = frames.last_mut() {
                        frame.1 += 1;
                    }
                    if index[next] == usize::MAX {
                        index[next] = counter;
                        low[next] = counter;
                        counter += 1;
                        stack.push(next);
                        on_stack[next] = true;
                        frames.push((next, 0));
                    } else if on_stack[next] {
                        low[row] = low[row].min(index[next]);
                    }
                    continue;
                }
                frames.pop();
                if let Some(&(parent, _)) = frames.last() {
                    low[parent] = low[parent].min(low[row]);
                }
                if low[row] == index[row] {
                    while let Some(member) = stack.pop() {
                        on_stack[member] = false;
                        of_row[member] = count;
                        if member == row {
                            break;
                        }
                    }
                    count += 1;
                }
            }
        }
        Blocks { of_row, count }
    }
}

/// One `TIME_DERIVATIVE` term as the classification reads it.
#[derive(Debug)]
struct DerivativeTerm {
    /// Its instance and term.
    at: (usize, usize),
    /// The rows it adds its derivative to.
    rows: Vec<usize>,
    /// The unknowns its state reads.
    columns: Vec<usize>,
}

/// A chain of derivatives a transient refuses before its first step (§17.2 Resolution "a derivative of a
/// derivative"): the differentiating term `reader` reads the derivative of the differentiating term `source`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ChainRefusal {
    /// The instance and term that differentiates a derivative.
    pub reader: (usize, usize),
    /// The instance and term whose derivative it differentiates.
    pub source: (usize, usize),
}

/// What the row of a branch unknown holds, as far as it tells whether the solver defines the unknown by that row: as what
/// one of its own operators (a `ddt`, a `delay`, a `last_accepted`, a convolution) gives of a value.
#[derive(Debug, Default)]
struct DefiningRow {
    /// A term of an operator of the solver is in the row.
    has_operator: bool,
    /// A `DIRECT` term that reads the unknown is in the row.
    has_own_term: bool,
    /// The row reads what a defining row does not.
    reads_more: bool,
}

impl DefiningRow {
    /// Adds a term of the row of `unknown` that applies `operator` to a value that reads `columns`.
    fn add(&mut self, operator: TermOperator, unknown: usize, columns: &[usize]) {
        match operator {
            TermOperator::TimeDerivative | TermOperator::Delay | TermOperator::Convolution | TermOperator::LastAccepted => {
                self.has_operator = true;
                self.reads_more |= columns.contains(&unknown);
            }
            TermOperator::Direct => {
                self.has_own_term |= columns.contains(&unknown);
                self.reads_more |= columns.iter().any(|column| *column != unknown);
            }
        }
    }

    /// Whether the row defines its unknown.
    fn defines(&self) -> bool {
        self.has_operator && self.has_own_term && !self.reads_more
    }
}

/// The unknown each term whose output is kept beside the solve would have as a node, by instance and term: numbered after every unknown
/// a term of the circuit names.
#[derive(Debug)]
struct OutputUnknowns {
    /// The unknown of each.
    unknowns: BTreeMap<(usize, usize), usize>,
}

impl OutputUnknowns {
    /// The unknowns of the outputs of `instances`.
    fn of(instances: &[DeviceInstancePlan]) -> OutputUnknowns {
        let named = |inst: &DeviceInstancePlan| {
            let ends = inst.terms.iter().flat_map(|term| [&term.plus, &term.minus]).flatten().filter_map(|end| end.index());
            let read = inst.terms.iter().flat_map(|term| DerivativeClassification::columns(inst, term));
            ends.chain(read).max().map_or(0, |unknown| unknown + 1)
        };
        let first = instances.iter().map(named).max().unwrap_or(0);
        let places = instances.iter().enumerate().flat_map(|(i, inst)| inst.output_order.iter().map(move |term| (i, *term)));
        OutputUnknowns { unknowns: places.enumerate().map(|(position, place)| (place, first + position)).collect() }
    }

    /// The rows `term`, at `place`, adds to: those of its ends, or the one of its output.
    fn rows(&self, place: (usize, usize), term: &TermPlan) -> Vec<usize> {
        let ends = [&term.plus, &term.minus].into_iter().flatten().filter_map(|end| end.index());
        ends.chain(self.unknowns.get(&place).copied()).collect()
    }

    /// The unknowns the value of `term`, of instance `instance`, reads, those of the outputs it reads among them.
    fn columns(&self, instance: usize, plan: &DeviceInstancePlan, term: &TermPlan) -> Vec<usize> {
        let mut columns = DerivativeClassification::columns(plan, term);
        columns.extend(term.via.iter().filter_map(|(_, held)| match held {
            HeldRead::Output(output) => self.unknowns.get(&(instance, *output)).copied(),
            HeldRead::Limit(_) | HeldRead::Source(_) => None,
        }));
        columns
    }
}

/// The matrix pattern matched and split into blocks.
struct SolvedPattern<'a> {
    /// Per unknown, the rows that read it.
    readers: &'a [Vec<usize>],
    matching: &'a Matching,
    blocks: &'a Blocks,
}

impl SolvedPattern<'_> {
    /// Whether what is added to `rows` reaches an unknown that is not `silent`: one the blocks of those rows solve, or the
    /// blocks that read what they solve, transitively.
    fn enters_an_equation(&self, rows: &[usize], silent: &BTreeSet<usize>) -> bool {
        let mut members = vec![Vec::new(); self.blocks.count];
        for (row, block) in self.blocks.of_row.iter().enumerate() {
            members[*block].push(row);
        }
        let mut seen = vec![false; self.blocks.count];
        let mut pending: Vec<usize> = rows.iter().map(|row| self.blocks.of_row[*row]).collect();
        while let Some(block) = pending.pop() {
            if std::mem::replace(&mut seen[block], true) {
                continue;
            }
            for &row in &members[block] {
                let Some(column) = self.matching.column_of_row[row] else { return true };
                if !silent.contains(&column) {
                    return true;
                }
                pending.extend(self.readers[column].iter().map(|reader| self.blocks.of_row[*reader]));
            }
        }
        false
    }
}

/// The classification of a circuit's `TIME_DERIVATIVE` terms.
pub(crate) struct DerivativeClassification;

impl DerivativeClassification {
    /// The first chain of `instances`, if any: a differentiating term whose state reads the derivative of another
    /// differentiating term. A term whose value enters no equation and that neither `sampled` reactions, a watch nor `host`
    /// reads is no part of one.
    pub fn chain(instances: &[DeviceInstancePlan], sampled: &[Option<usize>], host: &HostReads) -> Option<ChainRefusal> {
        let outputs = OutputUnknowns::of(instances);
        let derivatives = Self::derivatives(instances, &outputs, host);
        if derivatives.len() < 2 {
            return None;
        }
        let (adjacency, unknowns) = Self::adjacency(instances, &outputs);
        let observed = ReadUnknowns::of(instances, &outputs, sampled, host);
        let printed: Vec<bool> = derivatives.iter().map(|d| Self::is_printed(instances, host, d.at)).collect();
        Self::first_chain(&derivatives, &adjacency, unknowns, &|k, pattern| printed[k] || pattern.enters_an_equation(&derivatives[k].rows, &observed.silent)).map(|(reader, source)| ChainRefusal { reader: derivatives[reader].at, source: derivatives[source].at })
    }

    /// The unknowns of `instances` that the solver defines by their own equation (§17.1 rule 1), sorted: each branch
    /// unknown `u` whose row is `u = op(x)` for an operator of the solver (`ddt`, `delay`, `last_accepted`, a convolution).
    /// Its `DIRECT` terms read `u` alone, it has a term of an operator, and no such value reads `u`. The flow of a branch
    /// is none: its row reads the potential of the branch, or what its contribution reads.
    pub fn defined_unknowns(instances: &[DeviceInstancePlan]) -> BTreeSet<usize> {
        let mut rows: BTreeMap<usize, DefiningRow> = BTreeMap::new();
        for inst in instances {
            for term in &inst.terms {
                let ends = || [&term.plus, &term.minus].into_iter().flatten().filter(|end| end.is_branch()).filter_map(|end| end.index());
                if ends().next().is_none() {
                    continue;
                }
                let columns = Self::columns(inst, term);
                for unknown in ends() {
                    rows.entry(unknown).or_default().add(term.operator, unknown, &columns);
                }
            }
        }
        rows.into_iter().filter(|(_, row)| row.defines()).map(|(unknown, _)| unknown).collect()
    }

    /// The first `(reader, source)` among `derivatives` in the pattern `adjacency` (the columns of each row) over
    /// `unknowns` unknowns: `reader` differentiates and one of the blocks its state reads, or a block they read
    /// transitively, holds a row of the differentiating term `source`.
    fn first_chain(derivatives: &[DerivativeTerm], adjacency: &[Vec<usize>], unknowns: usize, counts: &dyn Fn(usize, &SolvedPattern<'_>) -> bool) -> Option<(usize, usize)> {
        let mut readers = vec![Vec::new(); unknowns];
        for (row, columns) in adjacency.iter().enumerate() {
            for &column in columns {
                readers[column].push(row);
            }
        }
        let matching = Matching::maximum(adjacency, unknowns);
        let blocks = Blocks::of(&readers, &matching);
        let block_of_column = |column: usize| matching.row_of_column[column].map(|row| blocks.of_row[row]);
        let integrates: Vec<bool> = derivatives
            .iter()
            .map(|d| d.rows.iter().any(|row| d.columns.iter().any(|column| block_of_column(*column) == Some(blocks.of_row[*row]))))
            .collect();
        let read = Self::block_reads(adjacency, &blocks, &block_of_column);
        let pattern = SolvedPattern { readers: &readers, matching: &matching, blocks: &blocks };
        let differentiating: Vec<usize> = (0..derivatives.len()).filter(|k| !integrates[*k] && counts(*k, &pattern)).collect();
        differentiating.iter().find_map(|&reader| {
            let start: Vec<usize> = derivatives[reader].columns.iter().filter_map(|c| block_of_column(*c)).collect();
            let upstream = Self::upstream_blocks(&start, &read, blocks.count);
            differentiating
                .iter()
                .find(|&&source| source != reader && derivatives[source].rows.iter().any(|row| upstream[blocks.of_row[*row]]))
                .map(|&source| (reader, source))
        })
    }

    /// Per block, the other blocks its rows read.
    fn block_reads(adjacency: &[Vec<usize>], blocks: &Blocks, block_of_column: &dyn Fn(usize) -> Option<usize>) -> Vec<Vec<Option<usize>>> {
        let mut read: Vec<Vec<Option<usize>>> = vec![Vec::new(); blocks.count];
        for (row, columns) in adjacency.iter().enumerate() {
            let block = blocks.of_row[row];
            for column in columns {
                let other = block_of_column(*column);
                if other != Some(block) {
                    read[block].push(other);
                }
            }
        }
        for list in &mut read {
            list.sort_unstable();
            list.dedup();
        }
        read
    }

    /// Per block of `count`, whether it is one of `start` or a block they read, transitively.
    fn upstream_blocks(start: &[usize], read: &[Vec<Option<usize>>], count: usize) -> Vec<bool> {
        let mut seen = vec![false; count];
        let mut stack: Vec<usize> = start.to_vec();
        while let Some(block) = stack.pop() {
            if std::mem::replace(&mut seen[block], true) {
                continue;
            }
            stack.extend(read[block].iter().flatten().copied());
        }
        seen
    }

    /// Whether the host prints the flow of the term at `at`, the positions of its instance and of itself.
    fn is_printed(instances: &[DeviceInstancePlan], host: &HostReads, (instance, term): (usize, usize)) -> bool {
        host.terms.iter().any(|(path, name)| *path == instances[instance].path && *name == instances[instance].terms[term].name)
    }

    /// Every `TIME_DERIVATIVE` term with a row, or whose flow the host prints: its rows and the unknowns its state reads,
    /// directly or through a limit's proposed value.
    fn derivatives(instances: &[DeviceInstancePlan], outputs: &OutputUnknowns, host: &HostReads) -> Vec<DerivativeTerm> {
        let mut out = Vec::new();
        for (i, inst) in instances.iter().enumerate() {
            for (t, term) in inst.terms.iter().enumerate().filter(|(_, term)| term.operator == TermOperator::TimeDerivative) {
                let rows = outputs.rows((i, t), term);
                if !rows.is_empty() || Self::is_printed(instances, host, (i, t)) {
                    out.push(DerivativeTerm { at: (i, t), rows, columns: outputs.columns(i, inst, term) });
                }
            }
        }
        out
    }

    /// The unknowns the value of `term` reads: its own partials' columns and those of the limits it reads.
    pub(super) fn columns(inst: &DeviceInstancePlan, term: &TermPlan) -> Vec<usize> {
        let limits = term.via.iter().filter_map(|(_, held)| match held {
            HeldRead::Limit(limit) => Some(&inst.limits[*limit]),
            HeldRead::Source(_) | HeldRead::Output(_) => None,
        });
        let mut columns: Vec<usize> =
            term.direct.iter().map(|(_, c)| c).chain(limits.flat_map(|limit| &limit.columns)).filter_map(|c| c.index()).collect();
        columns.sort_unstable();
        columns.dedup();
        columns
    }

    /// The matrix pattern as the columns of each row, and the number of unknowns.
    fn adjacency(instances: &[DeviceInstancePlan], outputs: &OutputUnknowns) -> (Vec<Vec<usize>>, usize) {
        let mut entries: Vec<(usize, usize)> = outputs.unknowns.values().map(|unknown| (*unknown, *unknown)).collect();
        for (i, inst) in instances.iter().enumerate() {
            let defined = inst.terms.iter().filter_map(|term| term.defined.as_ref()?.index());
            entries.extend(defined.map(|unknown| (unknown, unknown)));
            for (t, term) in inst.terms.iter().enumerate() {
                let columns = outputs.columns(i, inst, term);
                for row in outputs.rows((i, t), term) {
                    entries.extend(columns.iter().map(|column| (row, *column)));
                }
            }
        }
        let unknowns = entries.iter().map(|(row, column)| row.max(column) + 1).max().unwrap_or(0);
        let mut adjacency = vec![Vec::new(); unknowns];
        for (row, column) in entries {
            adjacency[row].push(column);
        }
        for columns in &mut adjacency {
            columns.sort_unstable();
            columns.dedup();
        }
        (adjacency, unknowns)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_matching_reaches_every_row_of_a_nonsingular_pattern() {
        // rows 0..3 over columns: 0 -> {1}, 1 -> {0, 1}, 2 -> {0, 2}: the greedy start leaves row 1 without a
        // column, the augmenting path moves row 2 off column 0.
        let adjacency = vec![vec![1], vec![0, 1], vec![0, 2]];
        let matching = Matching::maximum(&adjacency, 3);
        assert!(matching.column_of_row.iter().all(Option::is_some), "{matching:?}");
        let mut columns: Vec<usize> = matching.column_of_row.iter().flatten().copied().collect();
        columns.sort_unstable();
        assert_eq!(columns, vec![0, 1, 2]);
    }

    #[test]
    fn blocks_follow_what_each_row_solves() {
        // a source row 0 solves column 0; rows 1 and 2 read each other's columns (a loop); row 3 reads column 1.
        let adjacency = vec![vec![0], vec![0, 1, 2], vec![1, 2], vec![1, 3]];
        let mut readers = vec![Vec::new(); 4];
        for (row, columns) in adjacency.iter().enumerate() {
            for column in columns {
                readers[*column].push(row);
            }
        }
        let matching = Matching::maximum(&adjacency, 4);
        let blocks = Blocks::of(&readers, &matching);
        assert_eq!(blocks.of_row[1], blocks.of_row[2], "the loop is one block");
        assert_ne!(blocks.of_row[0], blocks.of_row[1]);
        assert!(blocks.of_row[0] > blocks.of_row[1] && blocks.of_row[1] > blocks.of_row[3], "sinks first: {:?}", blocks.of_row);
    }

    /// The first chain of the derivatives `(rows, columns)` in the pattern `rows` (the columns of each row).
    struct Pattern;

    impl Pattern {
        /// The first `(reader, source)` of `derivatives` over the pattern `rows`.
        fn chain(rows: &[&[usize]], derivatives: &[(&[usize], &[usize])]) -> Option<(usize, usize)> {
            let adjacency: Vec<Vec<usize>> = rows.iter().map(|columns| columns.to_vec()).collect();
            let derivatives: Vec<DerivativeTerm> =
                derivatives.iter().enumerate().map(|(k, (rows, columns))| DerivativeTerm { at: (0, k), rows: rows.to_vec(), columns: columns.to_vec() }).collect();
            DerivativeClassification::first_chain(&derivatives, &adjacency, rows.len(), &|_, _| true)
        }
    }

    #[test]
    fn what_is_added_to_a_row_enters_an_equation_unless_it_feeds_silent_unknowns_alone() {
        // unknowns: 0 = a node, 1 = a flow read by row 0, 2 = a rate only its own row reads
        let adjacency = [vec![0, 1], vec![0], vec![2]];
        let readers = vec![vec![0, 1], vec![0], vec![2]];
        let matching = Matching::maximum(&adjacency, 3);
        let blocks = Blocks::of(&readers, &matching);
        let pattern = SolvedPattern { readers: &readers, matching: &matching, blocks: &blocks };
        let silent = BTreeSet::from([1, 2]);
        assert!(!pattern.enters_an_equation(&[2], &silent), "a rate nothing reads");
        assert!(!pattern.enters_an_equation(&[0], &silent), "the flow of a source that holds a node");
        assert!(pattern.enters_an_equation(&[0], &BTreeSet::new()), "a printed flow");
        assert!(pattern.enters_an_equation(&[1], &silent), "a node");
    }

    #[test]
    fn a_row_that_gives_its_unknown_by_an_operator_defines_it_and_a_branch_row_does_not() {
        // whether a row of the terms (operator, columns) defines unknown 0
        let defines = |terms: &[(TermOperator, &[usize])]| {
            let mut row = DefiningRow::default();
            terms.iter().for_each(|(operator, columns)| row.add(*operator, 0, columns));
            row.defines()
        };
        let (direct, state) = (TermOperator::Direct, TermOperator::TimeDerivative);
        assert!(defines(&[(direct, &[0]), (state, &[1, 2])]), "u = ddt(x)");
        assert!(!defines(&[(direct, &[1]), (state, &[0])]), "an inductor: v = ddt(l i)");
        assert!(!defines(&[(direct, &[0, 1]), (state, &[2])]), "a branch: v = r i + ddt(x)");
        assert!(!defines(&[(direct, &[0]), (state, &[0])]), "a shorted inductor with resistance: r i + ddt(l i) = 0");
        assert!(!defines(&[(direct, &[1])]), "a source: v = e");
        assert!(defines(&[(direct, &[0]), (TermOperator::Delay, &[1])]), "u = delay(x)");
        assert!(defines(&[(direct, &[0]), (TermOperator::LastAccepted, &[1])]), "u = last_accepted(x)");
        assert!(defines(&[(direct, &[0]), (TermOperator::Convolution, &[1])]), "u = convolve(x)");
        assert!(defines(&[(direct, &[0]), (state, &[1]), (TermOperator::Delay, &[2])]), "u = ddt(x) + delay(y)");
        assert!(!defines(&[(TermOperator::Delay, &[1]), (direct, &[2, 3])]), "a source: v = delay(x)");
        // the flow of a switch branch in its flow kind, as `idt` writes it: f = ddt(y) - x reads x beside itself
        assert!(!defines(&[(direct, &[0, 1]), (state, &[2])]), "a flow that reads another unknown is held");
    }

    #[test]
    fn a_ddt_of_a_ddt_of_a_drive_is_a_chain() {
        // unknowns: 0 = v(a), 1 = the source's branch, 2 = the inner rate, 3 = v(o), 4 = the output's branch. Rows:
        // 0 (KCL a) reads 1; 1 (branch a) reads 0; 2 (rate) reads 2 and the inner state's 0; 3 (KCL o) reads 4; 4
        // (branch o) reads 3 and the outer state's 2. The outer term differentiates the inner one's derivative.
        let rows: [&[usize]; 5] = [&[1], &[0], &[0, 2], &[4], &[2, 3]];
        assert_eq!(Pattern::chain(&rows, &[(&[2], &[0]), (&[4], &[2])]), Some((1, 0)));
    }

    #[test]
    fn a_ddt_of_a_ddt_of_its_own_node_integrates() {
        // x''/w^2 + 2z x'/w + x = u: 0 = v(x), 1 = the rate. Row 0 reads 0, 1 (the outer state, the inner rate) and
        // the inner state 0 again; row 1 (rate) reads 1 and 0. One block: every term integrates, no chain.
        let rows: [&[usize]; 2] = [&[0, 1], &[0, 1]];
        assert_eq!(Pattern::chain(&rows, &[(&[1], &[0]), (&[0], &[1]), (&[0], &[0])]), None);
    }

    #[test]
    fn a_ddt_that_reads_a_node_of_an_rc_is_no_chain() {
        // 0 = the RC node (its row reads itself: the capacitor and the resistor), 1 = the reader's node (its row reads
        // itself and the reader's state, which reads 0). The RC's term integrates, so the reader reads no derivative
        // of a differentiating term.
        let rows: [&[usize]; 2] = [&[0], &[0, 1]];
        assert_eq!(Pattern::chain(&rows, &[(&[0], &[0]), (&[1], &[0])]), None);
    }

    #[test]
    fn a_ddt_of_a_ddt_of_an_rc_node_is_a_chain() {
        // 0 = the RC node, 1 = the inner rate (its row reads 1 and the inner state's 0), 2 = v(o), 3 = the output's
        // branch (reads 2 and the outer state's 1). The inner term differentiates the node, the outer its derivative.
        let rows: [&[usize]; 4] = [&[0], &[0, 1], &[3], &[1, 2]];
        assert_eq!(Pattern::chain(&rows, &[(&[0], &[0]), (&[1], &[0]), (&[3], &[1])]), Some((2, 1)));
    }

    #[test]
    fn a_differentiator_read_by_a_capacitor_is_no_chain() {
        // 0 = v(a), 1 = the source's branch, 2 = v(m), 3 = the differentiator's branch (reads 2 and its state's 0),
        // 4 = the node n of the capacitor from m (rows 2 and 4 read 2 and 4) and the resistor to ground. The
        // capacitor integrates, so it differentiates nothing.
        let rows: [&[usize]; 5] = [&[1], &[0], &[2, 3, 4], &[0, 2], &[2, 4]];
        assert_eq!(Pattern::chain(&rows, &[(&[3], &[0]), (&[2, 4], &[2, 4])]), None);
    }

    #[test]
    fn a_ddt_of_a_node_a_capacitor_integrates_from_a_derivative_is_a_chain() {
        // the pattern of the test above, and a differentiator of n: 5 = v(o), 6 = its branch (reads 5 and its
        // state's 4). n is solved from the derivative of v(m), which the first differentiator forms.
        let rows: [&[usize]; 7] = [&[1], &[0], &[2, 3, 4], &[0, 2], &[2, 4], &[6], &[4, 5]];
        assert_eq!(Pattern::chain(&rows, &[(&[3], &[0]), (&[2, 4], &[2, 4]), (&[6], &[4])]), Some((2, 0)));
    }
}
