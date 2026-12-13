//! Differentiators and the derivatives they hand on (§17.2 Resolution "a derivative of a derivative",
//! Appendix C.2), found from the matrix pattern alone.
//!
//! The pattern's rows are matched to its unknowns (Hopcroft and Karp) and split into strongly connected
//! blocks (Tarjan): a block's unknowns are solved together, after the blocks they read. A `TIME_DERIVATIVE`
//! term **differentiates into** one of its rows when no unknown its state reads is solved in that row's block:
//! its state is known before its derivative, as a `ddt` of a drive is. It **integrates** when some unknown its
//! state reads is solved in one of its rows' blocks: its derivative takes part in solving its own state, as a
//! capacitor's on a node does, and the companion is the integration method there. A block that holds the row
//! of an integrating term with a state unknown in it is a block of states; any other block **carries** the
//! derivatives of the terms that differentiate into its rows and those the blocks it reads carry. A term whose
//! state reads an unknown of a carrying block reads those derivatives.
//!
//! A term that differentiates into every one of its rows (a differentiator) and whose derivative is read by a
//! chain of `k ≥ 1` more differentiations takes the polynomial through its last `k + 3` values; a differentiator
//! that reads derivatives has its first sample at the row of a motion from which every derivative it reads is
//! formed in full. Every other term keeps the companion alone, so a circuit with no derivative read by a `ddt`
//! is unchanged.

use std::collections::HashMap;

use piperine_abi::shape::specification::TermOperator;

use super::plan::{DeviceInstancePlan, HeldRead, TermPlan};

/// How a `TIME_DERIVATIVE` term takes its derivative.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DerivativeRule {
    /// The values of the polynomial whose derivative it takes; 0 for TR-BDF2's companion.
    pub points: usize,
    /// The row of a motion (the restart point is row 0) its first sample is: 0 for a state continuous
    /// across a restart; for a state that reads derivatives, the first row at which every derivative it
    /// reads is formed in full, since the restart point holds the operating point's or the jump's
    /// derivative and the rows after it a derivative formed from fewer values than its rule takes.
    pub first_sample: usize,
}

/// The rows a matching gives each column and the column it gives each row; `None` where none.
#[derive(Debug)]
struct Matching {
    /// Per row, its column.
    column_of_row: Vec<Option<usize>>,
    /// Per column, its row.
    row_of_column: Vec<Option<usize>>,
}

impl Matching {
    /// A maximum matching of the rows of `adjacency` (the columns of each row) to `columns` columns, by
    /// Hopcroft and Karp's shortest augmenting paths after a greedy start.
    fn maximum(adjacency: &[Vec<usize>], columns: usize) -> Matching {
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

/// The rules of a circuit's `TIME_DERIVATIVE` terms.
pub(crate) struct DerivativeClassification;

impl DerivativeClassification {
    /// Gives every `TIME_DERIVATIVE` term of `instances` its rule: the companion alone unless it is a
    /// differentiator whose derivative is read by a `ddt` or which reads a derivative. Returns whether
    /// any term took another rule.
    pub fn classify(instances: &mut [DeviceInstancePlan]) -> bool {
        let derivatives = Self::derivatives(instances);
        if derivatives.len() < 2 {
            return false;
        }
        let (adjacency, unknowns) = Self::adjacency(instances);
        let rules = Self::rules(&derivatives, &adjacency, unknowns);
        let differentiates = rules.iter().any(|rule| *rule != DerivativeRule::default());
        for (d, rule) in derivatives.iter().zip(rules) {
            instances[d.at.0].terms[d.at.1].derivative = rule;
        }
        differentiates
    }

    /// The rule of each of `derivatives` in the pattern `adjacency` (the columns of each row) over `unknowns`
    /// unknowns.
    fn rules(derivatives: &[DerivativeTerm], adjacency: &[Vec<usize>], unknowns: usize) -> Vec<DerivativeRule> {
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
        let carried = Self::carried(derivatives, &integrates, &blocks, &readers, &matching);
        let consumed: Vec<Vec<usize>> = derivatives
            .iter()
            .enumerate()
            .map(|(k, d)| {
                let mut read: Vec<usize> = d.columns.iter().filter_map(|c| block_of_column(*c)).flat_map(|b| carried[b].iter().copied()).filter(|other| *other != k).collect();
                read.sort_unstable();
                read.dedup();
                read
            })
            .collect();
        ChainRules::of(&integrates, &consumed)
    }

    /// Every `TIME_DERIVATIVE` term with a row: its rows and the unknowns its state reads, directly or
    /// through a limit's proposed value.
    fn derivatives(instances: &[DeviceInstancePlan]) -> Vec<DerivativeTerm> {
        let mut out = Vec::new();
        for (i, inst) in instances.iter().enumerate() {
            for (t, term) in inst.terms.iter().enumerate().filter(|(_, term)| term.operator == TermOperator::TimeDerivative) {
                let rows: Vec<usize> = [&term.plus, &term.minus].into_iter().flatten().filter_map(|end| end.index()).collect();
                if !rows.is_empty() {
                    out.push(DerivativeTerm { at: (i, t), rows, columns: Self::columns(inst, term) });
                }
            }
        }
        out
    }

    /// The unknowns the value of `term` reads: its own partials' columns and those of the limits it reads.
    fn columns(inst: &DeviceInstancePlan, term: &TermPlan) -> Vec<usize> {
        let limits = term.via.iter().filter_map(|(_, held)| match held {
            HeldRead::Limit(limit) => Some(&inst.limits[*limit]),
            HeldRead::Source(_) => None,
        });
        let mut columns: Vec<usize> =
            term.direct.iter().map(|(_, c)| c).chain(limits.flat_map(|limit| limit.partial.iter().map(|(_, c)| c))).filter_map(|c| c.index()).collect();
        columns.sort_unstable();
        columns.dedup();
        columns
    }

    /// The matrix pattern as the columns of each row, and the number of unknowns.
    fn adjacency(instances: &[DeviceInstancePlan]) -> (Vec<Vec<usize>>, usize) {
        let mut entries = Vec::new();
        for inst in instances {
            for term in &inst.terms {
                let columns = Self::columns(inst, term);
                for row in [&term.plus, &term.minus].into_iter().flatten().filter_map(|end| end.index()) {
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

    /// Per block, the terms whose derivative it carries: none in a block that holds an integrating term's
    /// row; else the terms that add their derivative to one of its rows and what the blocks it reads carry.
    fn carried(derivatives: &[DerivativeTerm], integrates: &[bool], blocks: &Blocks, readers: &[Vec<usize>], matching: &Matching) -> Vec<Vec<usize>> {
        let mut states = vec![false; blocks.count];
        let mut own: Vec<Vec<usize>> = vec![Vec::new(); blocks.count];
        for (k, d) in derivatives.iter().enumerate() {
            for row in &d.rows {
                let block = blocks.of_row[*row];
                if integrates[k] && d.columns.iter().any(|c| matching.row_of_column[*c].map(|r| blocks.of_row[r]) == Some(block)) {
                    states[block] = true;
                } else {
                    own[block].push(k);
                }
            }
        }
        let mut members: Vec<Vec<usize>> = vec![Vec::new(); blocks.count];
        for (row, block) in blocks.of_row.iter().enumerate() {
            members[*block].push(row);
        }
        let mut carried: Vec<Vec<usize>> = vec![Vec::new(); blocks.count];
        for block in (0..blocks.count).rev() {
            if states[block] {
                continue;
            }
            let mut set = std::mem::take(&mut own[block]);
            set.append(&mut carried[block]);
            set.sort_unstable();
            set.dedup();
            if set.is_empty() {
                continue;
            }
            for row in &members[block] {
                let Some(column) = matching.column_of_row[*row] else { continue };
                for reader in &readers[column] {
                    let next = blocks.of_row[*reader];
                    if next != block {
                        carried[next].extend(set.iter().copied());
                    }
                }
            }
            carried[block] = set;
        }
        for (block, state) in states.iter().enumerate() {
            if *state {
                carried[block].clear();
            }
        }
        carried
    }
}

/// The rules the consumption relation gives: heights and first samples of the differentiators.
struct ChainRules<'a> {
    /// Per term, whether it integrates.
    integrates: &'a [bool],
    /// Per term, the terms whose derivatives its state reads.
    consumed: &'a [Vec<usize>],
    /// Per term, the terms that read its derivative.
    consumers: Vec<Vec<usize>>,
    /// Per term, its height once known.
    heights: HashMap<usize, usize>,
    /// Per term, its first sample once known.
    first_samples: HashMap<usize, usize>,
}

impl ChainRules<'_> {
    /// The rule of each term.
    fn of(integrates: &[bool], consumed: &[Vec<usize>]) -> Vec<DerivativeRule> {
        let mut consumers = vec![Vec::new(); consumed.len()];
        for (k, read) in consumed.iter().enumerate() {
            for other in read {
                consumers[*other].push(k);
            }
        }
        let mut rules = ChainRules { integrates, consumed, consumers, heights: HashMap::new(), first_samples: HashMap::new() };
        (0..consumed.len())
            .map(|k| {
                if integrates[k] {
                    return DerivativeRule::default();
                }
                let height = rules.height(k, consumed.len());
                DerivativeRule { points: if height == 0 { 0 } else { height + 3 }, first_sample: rules.first_sample(k, consumed.len()) }
            })
            .collect()
    }

    /// How many differentiations still follow term `k`'s derivative: 0 when no term reads it, else one
    /// more than the most that follow a reader's (none after an integrating reader). `budget` bounds the
    /// chain, which has no cycle (a cycle would make its terms integrate).
    fn height(&mut self, k: usize, budget: usize) -> usize {
        if let Some(height) = self.heights.get(&k) {
            return *height;
        }
        let readers = self.consumers[k].clone();
        let height = readers
            .into_iter()
            .map(|reader| 1 + if self.integrates[reader] || budget == 0 { 0 } else { self.height(reader, budget - 1) })
            .max()
            .unwrap_or(0);
        self.heights.insert(k, height);
        height
    }

    /// The row of a motion term `k`'s first sample is: 0 when its state reads no derivative; else the
    /// latest row at which a derivative it reads is formed in full ([`settled`](Self::settled)).
    fn first_sample(&mut self, k: usize, budget: usize) -> usize {
        if let Some(first) = self.first_samples.get(&k) {
            return *first;
        }
        let read = self.consumed[k].clone();
        let first = read.into_iter().map(|other| self.settled(other, budget)).max().unwrap_or(0);
        self.first_samples.insert(k, first);
        first
    }

    /// The row of a motion from which term `k`'s derivative is formed in full: its first sample plus the
    /// rows its formula reads back (`points − 1`); 2 for a term that keeps the companion, whose
    /// restarted trapezoidal stage is backward Euler.
    fn settled(&mut self, k: usize, budget: usize) -> usize {
        if self.integrates[k] || budget == 0 {
            return 2;
        }
        let height = self.height(k, budget);
        let first = self.first_sample(k, budget - 1);
        first + if height == 0 { 2 } else { height + 2 }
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

    /// The rules of the derivatives `(rows, columns)` in the pattern `rows` (the columns of each row).
    struct Pattern;

    impl Pattern {
        /// The rules of `derivatives` over the pattern `rows`.
        fn rules(rows: &[&[usize]], derivatives: &[(&[usize], &[usize])]) -> Vec<DerivativeRule> {
            let adjacency: Vec<Vec<usize>> = rows.iter().map(|columns| columns.to_vec()).collect();
            let derivatives: Vec<DerivativeTerm> =
                derivatives.iter().enumerate().map(|(k, (rows, columns))| DerivativeTerm { at: (0, k), rows: rows.to_vec(), columns: columns.to_vec() }).collect();
            DerivativeClassification::rules(&derivatives, &adjacency, rows.len())
        }
    }

    #[test]
    fn a_ddt_of_a_ddt_of_a_drive_differentiates_twice() {
        // unknowns: 0 = v(a), 1 = the source's branch, 2 = the inner rate, 3 = v(o), 4 = the output's branch. Rows:
        // 0 (KCL a) reads 1; 1 (branch a) reads 0; 2 (rate) reads 2 and the inner state's 0; 3 (KCL o) reads 4; 4
        // (branch o) reads 3 and the outer state's 2.
        let rows: [&[usize]; 5] = [&[1], &[0], &[0, 2], &[4], &[2, 3]];
        let rules = Pattern::rules(&rows, &[(&[2], &[0]), (&[4], &[2])]);
        assert_eq!(rules, vec![DerivativeRule { points: 4, first_sample: 0 }, DerivativeRule { points: 0, first_sample: 3 }]);
    }

    #[test]
    fn a_ddt_of_a_ddt_of_its_own_node_integrates() {
        // x''/w^2 + 2z x'/w + x = u: 0 = v(x), 1 = the rate. Row 0 reads 0, 1 (the outer state, the inner rate) and
        // the inner state 0 again; row 1 (rate) reads 1 and 0. One block: both terms keep the companion.
        let rows: [&[usize]; 2] = [&[0, 1], &[0, 1]];
        let rules = Pattern::rules(&rows, &[(&[1], &[0]), (&[0], &[1]), (&[0], &[0])]);
        assert!(rules.iter().all(|rule| *rule == DerivativeRule::default()), "{rules:?}");
    }

    #[test]
    fn a_ddt_that_reads_a_node_of_an_rc_keeps_the_companion() {
        // 0 = the RC node (its row reads itself: the capacitor and the resistor), 1 = the reader's node (its row reads
        // itself and the reader's state, which reads 0). The RC's term integrates, so its block carries nothing.
        let rows: [&[usize]; 2] = [&[0], &[0, 1]];
        let rules = Pattern::rules(&rows, &[(&[0], &[0]), (&[1], &[0])]);
        assert!(rules.iter().all(|rule| *rule == DerivativeRule::default()), "{rules:?}");
    }

    #[test]
    fn a_chain_of_differentiators_takes_heights_and_first_samples() {
        // three differentiators in a chain: 0 is read by 1, 1 by 2.
        let rules = ChainRules::of(&[false, false, false], &[vec![], vec![0], vec![1]]);
        // 0 takes five points and is formed in full four rows into a motion, where 1's samples start; 1 takes
        // four and is formed in full three rows later, where 2's start.
        assert_eq!(rules[0], DerivativeRule { points: 5, first_sample: 0 });
        assert_eq!(rules[1], DerivativeRule { points: 4, first_sample: 4 });
        assert_eq!(rules[2], DerivativeRule { points: 0, first_sample: 7 });
        // an integrating reader keeps the companion and leaves its source one height.
        let rules = ChainRules::of(&[false, true], &[vec![], vec![0]]);
        assert_eq!(rules, vec![DerivativeRule { points: 4, first_sample: 0 }, DerivativeRule::default()]);
    }
}
