//! The order the unknowns of a sparse matrix are eliminated in: the approximate minimum degree of the pattern of `A + A^T`
//! (P. R. Amestoy, T. A. Davis and I. S. Duff, 1996 and 2004).
//!
//! The steps and the ties between equal degrees are those of SuiteSparse AMD (Copyright (c) 1996-2022 Timothy A. Davis,
//! Patrick R. Amestoy and Iain S. Duff, BSD 3-clause), so the orders are those it gives. What differs is the storage: each
//! node owns its list, so there is no shared workspace to compact and no list can be read past its end.
//!
//! It is here because `faer` 0.23.2 compares the lists of two variables to the length of the first one even after their
//! lengths were found to differ, which reads stale or uninitialised memory and panics on it.

// The algorithm, its names of the steps and its tie-breaking are translated from AMD of SuiteSparse.
//
// AMD, Copyright (c) 1996-2022, Timothy A. Davis, Patrick R. Amestoy, and Iain S. Duff. All Rights Reserved.
// BSD 3-clause license:
// Redistribution and use in source and binary forms, with or without modification, are permitted provided that the
// following conditions are met: redistributions of source code must retain the above copyright notice, this list of
// conditions and the following disclaimer; redistributions in binary form must reproduce the above copyright notice, this
// list of conditions and the following disclaimer in the documentation and/or other materials provided with the
// distribution; neither the name of the organizations to which the authors are affiliated, nor the names of its
// contributors may be used to endorse or promote products derived from this software without specific prior written
// permission.
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES,
// INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
// DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDERS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY,
// OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA,
// OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
// LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF
// ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

/// The elimination order of a sparse pattern.
pub struct MinimumDegreeOrder;

impl MinimumDegreeOrder {
    /// The unknown eliminated at each position, for the matrix of order `size` with `entries`, each a row and a column below
    /// `size`, in any order and repeated or not.
    pub fn of(size: usize, entries: impl Iterator<Item = (usize, usize)>) -> Vec<usize> {
        let mut graph = EliminationGraph::new(SymmetricPattern::of(size, entries).neighbours());
        while graph.eliminated < size {
            graph.eliminate_next();
        }
        graph.into_assembly_tree().order()
    }
}

/// The entries of a matrix, by column.
struct SymmetricPattern {
    /// Per column its rows, ascending and each once.
    columns: Vec<Vec<usize>>,
}

impl SymmetricPattern {
    /// The pattern of order `size` that `entries` fill.
    fn of(size: usize, entries: impl Iterator<Item = (usize, usize)>) -> Self {
        let mut columns = vec![Vec::new(); size];
        for (row, column) in entries {
            columns[column].push(row);
        }
        for rows in &mut columns {
            rows.sort_unstable();
            rows.dedup();
        }
        Self { columns }
    }

    /// Per unknown those it is joined to in `A + A^T`, itself left out, each once. Their order breaks ties further on: an
    /// entry above the diagonal is met column by column, and the entries below it in a column as far as the column reached.
    fn neighbours(&self) -> Vec<Vec<usize>> {
        let size = self.columns.len();
        let mut neighbours = vec![Vec::new(); size];
        // per column, how many of its rows are already joined
        let mut joined = vec![0; size];
        for column in 0..size {
            let above = self.columns[column].partition_point(|&row| row < column);
            for &row in &self.columns[column][..above] {
                Self::join(&mut neighbours, row, column);
                self.join_below(row, column, &mut joined, &mut neighbours);
            }
            joined[column] = self.columns[column].partition_point(|&row| row <= column);
        }
        for (column, rows) in self.columns.iter().enumerate() {
            for &row in &rows[joined[column]..] {
                Self::join(&mut neighbours, row, column);
            }
        }
        neighbours
    }

    /// Joins the entries of `column` below its diagonal and above row `limit` that have no twin above the diagonal; the one
    /// in row `limit`, whose twin was just met, is passed over.
    fn join_below(&self, column: usize, limit: usize, joined: &mut [usize], neighbours: &mut [Vec<usize>]) {
        while let Some(&row) = self.columns[column].get(joined[column]) {
            if row > limit {
                break;
            }
            joined[column] += 1;
            if row == limit {
                break;
            }
            Self::join(neighbours, row, column);
        }
    }

    /// Makes `first` and `second` neighbours.
    fn join(neighbours: &mut [Vec<usize>], first: usize, second: usize) {
        neighbours[first].push(second);
        neighbours[second].push(first);
    }
}

/// The variables of each approximate degree, the one filed last first.
struct DegreeLists {
    /// Per degree the first variable of its list.
    first: Vec<Option<usize>>,
    /// Per variable the one after it.
    after: Vec<Option<usize>>,
    /// Per variable the one before it.
    before: Vec<Option<usize>>,
    /// Per variable the degree it is filed under.
    degree_of: Vec<usize>,
    /// No list below this degree holds a variable.
    lowest: usize,
}

impl DegreeLists {
    /// Empty lists for `size` variables.
    fn new(size: usize) -> Self {
        Self { first: vec![None; size + 1], after: vec![None; size], before: vec![None; size], degree_of: vec![0; size], lowest: 0 }
    }

    /// Files `variable` under `degree`.
    fn file(&mut self, variable: usize, degree: usize) {
        let next = self.first[degree];
        if let Some(next) = next {
            self.before[next] = Some(variable);
        }
        self.after[variable] = next;
        self.before[variable] = None;
        self.first[degree] = Some(variable);
        self.degree_of[variable] = degree;
        self.lowest = self.lowest.min(degree);
    }

    /// Takes `variable` out of its list.
    fn remove(&mut self, variable: usize) {
        let (before, after) = (self.before[variable], self.after[variable]);
        if let Some(after) = after {
            self.before[after] = before;
        }
        match before {
            Some(before) => self.after[before] = after,
            None => self.first[self.degree_of[variable]] = after,
        }
    }

    /// Takes out a variable of the lowest degree filed.
    fn take_lowest(&mut self) -> Option<usize> {
        while self.lowest < self.first.len() {
            if let Some(variable) = self.first[self.lowest] {
                self.remove(variable);
                return Some(variable);
            }
            self.lowest += 1;
        }
        None
    }
}

/// The variable being eliminated.
struct Pivot {
    /// Its number, and that of the element it becomes.
    node: usize,
    /// The unknowns it stands for.
    weight: usize,
    /// The unknowns of its pattern: those its elimination joins to one another.
    external: usize,
}

/// The graph of the matrix as it is eliminated: variables not yet eliminated, and elements, each the pattern an eliminated
/// variable left.
struct EliminationGraph {
    /// Of a variable, the elements it is in followed by the variables it is joined to; of an element, its variables.
    lists: Vec<Vec<usize>>,
    /// Per variable, how many of its list are elements.
    elements: Vec<usize>,
    /// The unknowns a node stands for: negative while its variable is in the pivot's pattern, 0 once merged into another and
    /// for a dense one.
    weights: Vec<isize>,
    /// Per variable its approximate degree, per element the unknowns of its pattern.
    degrees: Vec<usize>,
    /// Per element the order of the front it is factored in.
    front_orders: Vec<usize>,
    /// The node each absorbed element and merged variable went into.
    parents: Vec<Option<usize>>,
    /// Per node a mark read against `flag`; 0 on an element that is no more.
    marks: Vec<usize>,
    flag: usize,
    /// The largest pattern a pivot has had.
    largest: usize,
    /// The unknowns eliminated so far.
    eliminated: usize,
    by_degree: DegreeLists,
    /// Per hash of a list, the variables that have it.
    alike: Vec<Vec<usize>>,
    /// Per variable of the pivot's pattern, the hash of its list.
    hash_of: Vec<usize>,
}

impl EliminationGraph {
    /// A variable of more neighbours than this many times the square root of the order is dense: it is left to the end.
    const DENSE: f64 = 10.0;

    /// The graph of `neighbours`, no variable eliminated but those joined to none and the dense ones, set aside.
    fn new(neighbours: Vec<Vec<usize>>) -> Self {
        let size = neighbours.len();
        let degrees = neighbours.iter().map(Vec::len).collect();
        let mut graph = Self {
            lists: neighbours,
            elements: vec![0; size],
            weights: vec![1; size],
            degrees,
            front_orders: vec![0; size],
            parents: vec![None; size],
            marks: vec![1; size],
            flag: 2,
            largest: 0,
            eliminated: 0,
            by_degree: DegreeLists::new(size),
            alike: vec![Vec::new(); size],
            hash_of: vec![0; size],
        };
        graph.file_all();
        graph
    }

    /// Files every variable under its degree, and sets aside those that need no elimination.
    fn file_all(&mut self) {
        let size = self.lists.len();
        let dense = ((Self::DENSE * (size as f64).sqrt()) as usize).max(16).min(size);
        for variable in 0..size {
            let degree = self.degrees[variable];
            if degree == 0 {
                self.front_orders[variable] = 1;
                self.marks[variable] = 0;
                self.eliminated += 1;
            } else if degree > dense {
                self.weights[variable] = 0;
                self.lists[variable].clear();
                self.eliminated += 1;
            } else {
                self.by_degree.file(variable, degree);
            }
        }
    }

    /// Eliminates a variable of the lowest approximate degree.
    fn eliminate_next(&mut self) {
        let node = self.by_degree.take_lowest().expect("a variable not eliminated is filed under its degree");
        let weight = self.weights[node] as usize;
        self.eliminated += weight;
        self.weights[node] = -self.weights[node];
        let mut pivot = Pivot { node, weight, external: 0 };
        let pattern = self.pattern_of(&mut pivot);
        self.front_orders[node] = pivot.weight + pivot.external;
        self.clear_flag();
        self.measure_outside(&pattern);
        for &variable in &pattern {
            self.update_variable(variable, &mut pivot);
        }
        self.degrees[node] = pivot.external;
        self.largest = self.largest.max(pivot.external);
        self.flag += self.largest;
        self.clear_flag();
        self.merge_alike(&pattern);
        self.close(pivot, pattern);
    }

    /// The variables of the element `pivot` becomes: its neighbours and those of its elements, which it absorbs.
    fn pattern_of(&mut self, pivot: &mut Pivot) -> Vec<usize> {
        let own = std::mem::take(&mut self.lists[pivot.node]);
        let (elements, variables) = own.split_at(self.elements[pivot.node]);
        let mut pattern = Vec::new();
        for &element in elements {
            let list = std::mem::take(&mut self.lists[element]);
            self.gather(&list, pivot, &mut pattern);
            self.absorb(element, pivot.node);
        }
        self.gather(variables, pivot, &mut pattern);
        pattern
    }

    /// Adds to `pattern` the variables of `list` not yet in it.
    fn gather(&mut self, list: &[usize], pivot: &mut Pivot, pattern: &mut Vec<usize>) {
        for &variable in list {
            let weight = self.weights[variable];
            if weight > 0 {
                pivot.external += weight as usize;
                self.weights[variable] = -weight;
                self.by_degree.remove(variable);
                pattern.push(variable);
            }
        }
    }

    /// Ends `element`, whose pattern that of `into` holds.
    fn absorb(&mut self, element: usize, into: usize) {
        self.parents[element] = Some(into);
        self.marks[element] = 0;
        self.lists[element].clear();
    }

    /// Brings every mark below `flag` again when it can grow no further.
    fn clear_flag(&mut self) {
        let limit = isize::MAX as usize - self.marks.len();
        if self.flag >= 2 && self.flag < limit {
            return;
        }
        for mark in self.marks.iter_mut().filter(|mark| **mark != 0) {
            *mark = 1;
        }
        self.flag = 2;
    }

    /// Marks each element a variable of `pattern` is in with `flag` plus the unknowns it has outside the pattern.
    fn measure_outside(&mut self, pattern: &[usize]) {
        for &variable in pattern {
            let weight = self.weights[variable].unsigned_abs();
            for &element in &self.lists[variable][..self.elements[variable]] {
                let mark = self.marks[element];
                if mark >= self.flag {
                    self.marks[element] = mark - weight;
                } else if mark != 0 {
                    self.marks[element] = self.degrees[element] + self.flag - weight;
                }
            }
        }
    }

    /// Rewrites the list of a variable of the pivot's pattern and bounds its degree; a variable joined to nothing outside
    /// that pattern is eliminated with the pivot.
    fn update_variable(&mut self, variable: usize, pivot: &mut Pivot) {
        let own = std::mem::take(&mut self.lists[variable]);
        let (elements, variables) = own.split_at(self.elements[variable]);
        let mut list = vec![pivot.node];
        let (mut degree, mut hash) = (0, 0_usize);
        for &element in elements {
            if self.marks[element] == 0 {
                continue;
            }
            let outside = self.marks[element] - self.flag;
            if outside > 0 {
                degree += outside;
                hash = hash.wrapping_add(element);
                list.push(element);
            } else {
                self.absorb(element, pivot.node);
            }
        }
        let kept_elements = list.len() - 1;
        for &other in variables {
            if self.weights[other] > 0 {
                degree += self.weights[other] as usize;
                hash = hash.wrapping_add(other);
                list.push(other);
            }
        }
        if list.len() == 1 {
            self.eliminate_with(variable, pivot);
        } else {
            self.keep(variable, list, kept_elements, degree, hash);
        }
    }

    /// Eliminates `variable` as part of `pivot`.
    fn eliminate_with(&mut self, variable: usize, pivot: &mut Pivot) {
        let weight = self.weights[variable].unsigned_abs();
        self.parents[variable] = Some(pivot.node);
        self.weights[variable] = 0;
        pivot.external -= weight;
        pivot.weight += weight;
        self.eliminated += weight;
    }

    /// Stores the list of `variable`: the pivot, its `kept_elements` elements and its variables, the first of each moved last.
    fn keep(&mut self, variable: usize, mut list: Vec<usize>, kept_elements: usize, degree: usize, hash: usize) {
        let (elements, variables) = list[1..].split_at_mut(kept_elements);
        for part in [elements, variables] {
            if !part.is_empty() {
                part.rotate_left(1);
            }
        }
        self.lists[variable] = list;
        self.elements[variable] = kept_elements + 1;
        self.degrees[variable] = self.degrees[variable].min(degree);
        let hash = hash % self.lists.len();
        self.hash_of[variable] = hash;
        self.alike[hash].push(variable);
    }

    /// Merges the variables of `pattern` that have the same list: they stay of equal degree until eliminated.
    fn merge_alike(&mut self, pattern: &[usize]) {
        for &variable in pattern {
            if self.weights[variable] >= 0 {
                continue;
            }
            let mut candidates = std::mem::take(&mut self.alike[self.hash_of[variable]]);
            candidates.reverse();
            while candidates.len() > 1 {
                let kept = candidates.remove(0);
                for &node in &self.lists[kept][1..] {
                    self.marks[node] = self.flag;
                }
                candidates.retain(|&other| !self.merge_if_alike(kept, other));
                self.flag += 1;
            }
        }
    }

    /// Merges `other` into `kept`, whose list is marked, if the two lists hold the same nodes; says whether it did.
    fn merge_if_alike(&mut self, kept: usize, other: usize) -> bool {
        let alike = self.lists[other].len() == self.lists[kept].len()
            && self.elements[other] == self.elements[kept]
            && self.lists[other][1..].iter().all(|&node| self.marks[node] == self.flag);
        if alike {
            self.parents[other] = Some(kept);
            self.weights[kept] += self.weights[other];
            self.weights[other] = 0;
            self.lists[other].clear();
        }
        alike
    }

    /// Makes the pivot an element of what is left of its pattern, and files those variables under their new degrees.
    fn close(&mut self, pivot: Pivot, mut pattern: Vec<usize>) {
        let left = self.lists.len() - self.eliminated;
        pattern.retain(|&variable| self.weights[variable] < 0);
        for &variable in &pattern {
            let weight = self.weights[variable].unsigned_abs();
            self.weights[variable] = weight as isize;
            let degree = (self.degrees[variable] + pivot.external - weight).min(left - weight);
            self.degrees[variable] = degree;
            self.by_degree.file(variable, degree);
        }
        self.weights[pivot.node] = pivot.weight as isize;
        if pattern.is_empty() {
            self.marks[pivot.node] = 0;
        }
        self.lists[pivot.node] = pattern;
    }

    /// What elimination left: the tree the elements and the merged variables make.
    fn into_assembly_tree(self) -> AssemblyTree {
        AssemblyTree { parents: self.parents, weights: self.weights.iter().map(|weight| weight.unsigned_abs()).collect(), front_orders: self.front_orders }
    }
}

/// The elements of an elimination, each under the one that absorbed it, and the variables merged into them.
struct AssemblyTree {
    parents: Vec<Option<usize>>,
    /// The unknowns of each element; 0 for a variable merged into another and for a dense one.
    weights: Vec<usize>,
    front_orders: Vec<usize>,
}

impl AssemblyTree {
    /// The unknown at each position: the elements in postorder, each after the variables merged into it, then the dense
    /// variables.
    fn order(mut self) -> Vec<usize> {
        self.point_merged_at_elements();
        let size = self.parents.len();
        // per element, the next position in its block
        let mut next = vec![0; size];
        let mut placed = 0;
        for element in self.children_first() {
            next[element] = placed;
            placed += self.weights[element];
        }
        let mut order = vec![0; size];
        for variable in (0..size).filter(|&node| self.weights[node] == 0) {
            let position = match self.parents[variable] {
                Some(element) => &mut next[element],
                None => &mut placed,
            };
            order[*position] = variable;
            *position += 1;
        }
        for element in (0..size).filter(|&node| self.weights[node] > 0) {
            order[next[element]] = element;
        }
        order
    }

    /// Makes the parent of every merged variable the element it ended in.
    fn point_merged_at_elements(&mut self) {
        for variable in 0..self.parents.len() {
            if self.weights[variable] != 0 {
                continue;
            }
            let Some(mut element) = self.parents[variable] else { continue };
            while self.weights[element] == 0 {
                element = self.parents[element].expect("a merged variable went into a node");
            }
            let mut node = variable;
            while self.weights[node] == 0 {
                node = self.parents[node].replace(element).expect("a merged variable went into a node");
            }
        }
    }

    /// The children of each element, ascending but for the one of the largest front, which is last.
    fn children(&self) -> Vec<Vec<usize>> {
        let mut children = vec![Vec::new(); self.parents.len()];
        for (element, parent) in self.parents.iter().enumerate() {
            if let Some(parent) = parent.filter(|_| self.weights[element] > 0) {
                children[parent].push(element);
            }
        }
        for siblings in &mut children {
            if let Some(largest) = (0..siblings.len()).max_by_key(|&at| self.front_orders[siblings[at]]) {
                let child = siblings.remove(largest);
                siblings.push(child);
            }
        }
        children
    }

    /// The elements, every one after its children.
    fn children_first(&self) -> Vec<usize> {
        let mut children = self.children();
        let mut order = Vec::new();
        let roots = (0..self.parents.len()).filter(|&node| self.parents[node].is_none() && self.weights[node] > 0);
        for root in roots {
            let mut stack = vec![root];
            while let Some(&element) = stack.last() {
                if children[element].is_empty() {
                    order.push(element);
                    stack.pop();
                } else {
                    stack.extend(std::mem::take(&mut children[element]).into_iter().rev());
                }
            }
        }
        order
    }
}

#[cfg(test)]
mod tests {
    use super::MinimumDegreeOrder;

    /// Structures drawn from a seed (xorshift), the same in every run.
    struct Structures {
        state: u64,
    }

    impl Structures {
        /// A number below `limit`.
        fn below(&mut self, limit: usize) -> usize {
            self.state ^= self.state << 13;
            self.state ^= self.state >> 7;
            self.state ^= self.state << 17;
            (self.state % limit as u64) as usize
        }

        /// The order and the entries of a structure: 1 to 200 unknowns, from empty to full, unsymmetric, some with a row
        /// and column filled, some with a row, or a row and a column, left empty.
        fn draw(&mut self) -> (usize, Vec<(usize, usize)>) {
            let largest = if self.below(2) == 0 { 30 } else { 200 };
            let size = 1 + self.below(largest);
            let per_thousand = match self.below(4) {
                0 => self.below(1001),
                1 => self.below(200),
                _ => (self.below(8) * 1000 / size).min(1000),
            };
            let (empty, full, shape) = (self.below(size), self.below(size), self.below(4));
            let mut entries = Vec::new();
            for row in 0..size {
                for column in 0..size {
                    let filled = self.below(1000) < per_thousand || (shape == 1 && (row == full || column == full));
                    if filled && !(shape >= 2 && (row == empty || (shape == 3 && column == empty))) {
                        entries.push((row, column));
                    }
                }
            }
            (size, entries)
        }

        /// Fails unless `order` holds each of `size` unknowns once.
        fn check_each_once(size: usize, order: &[usize]) {
            let mut sorted = order.to_vec();
            sorted.sort_unstable();
            assert!(sorted.iter().copied().eq(0..size), "{order:?} is no order of {size} unknowns");
        }
    }

    #[test]
    fn every_structure_is_ordered() {
        let mut structures = Structures { state: 0x9e37_79b9_7f4a_7c15 };
        for _ in 0..10_000 {
            let (size, entries) = structures.draw();
            Structures::check_each_once(size, &MinimumDegreeOrder::of(size, entries.into_iter()));
        }
    }

    /// The pattern, its meant rows on the diagonal, of the body network of the HiSIM HV cells of the parity suite
    /// (`hisim/hisim_hv1`, `nmos_ac_body_network`): `faer` 0.23.2 panics on it unless its scratch memory happens to be 0,
    /// and then gives this order.
    #[test]
    fn a_pattern_with_variables_of_one_hash_and_different_lengths_is_ordered() {
        let (size, listed) = include_str!("testdata/body_network_pattern.txt").trim().split_once(' ').expect("an order and entries");
        let index = |text: &str| text.parse::<usize>().expect("an index");
        let entries = listed.split(';').map(|entry| entry.split_once(',').expect("a row and a column")).map(|(row, column)| (index(row), index(column)));
        let order = MinimumDegreeOrder::of(index(size), entries);
        assert_eq!(order, [6, 15, 12, 0, 17, 8, 16, 14, 10, 1, 2, 3, 5, 7, 9, 11, 13, 4]);
    }

    #[test]
    fn a_chain_is_eliminated_from_one_end() {
        let entries = (0..6).flat_map(|node| [(node, node), (node, node + 1), (node + 1, node)]);
        assert_eq!(MinimumDegreeOrder::of(7, entries), [6, 5, 4, 3, 2, 0, 1]);
    }

    #[test]
    fn a_dense_row_is_eliminated_last() {
        let entries = (1..300).flat_map(|leaf| [(0, leaf), (leaf, leaf)]);
        let order = MinimumDegreeOrder::of(300, entries);
        Structures::check_each_once(300, &order);
        assert_eq!(order[299], 0);
    }

    #[test]
    fn unknowns_joined_to_none_are_ordered_too() {
        assert_eq!(MinimumDegreeOrder::of(3, std::iter::empty()), [0, 1, 2]);
        assert!(MinimumDegreeOrder::of(0, std::iter::empty()).is_empty());
    }
}
