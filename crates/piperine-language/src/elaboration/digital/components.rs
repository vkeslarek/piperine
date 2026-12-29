//! The read graph of the undelayed drives and its strongly connected components: computed once, by an
//! iterative Tarjan, so a chain of a million nets is one path and never a recursion; a net is on a loop when its
//! component holds more than one net or it reads itself.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::IrNetId;

/// For each net, the nets its undelayed drives read, each with a label for the drive that reads. A net is told by a `Net`: its
/// id, or the part of it a graph keeps apart; the check asks the same of the carriers a module defines, by their declarations.
pub(crate) struct ReadGraph<Net = IrNetId> {
    /// The reads of each net that has an undelayed drive.
    reads: BTreeMap<Net, Vec<(Net, String)>>,
    /// The nets the last search visited (see [`ReadGraph::net_visits`]).
    visits: Cell<usize>,
}

/// One net of the depth-first search: its place in the order of discovery, the lowest place it reaches, and the next of
/// its reads to follow.
struct SearchFrame<Net> {
    /// The net.
    net: Net,
    /// The next read of the net to follow.
    next: usize,
}

/// What the search knows of the nets it found: the order of discovery, the lowest reached, the stack of open nets.
struct SearchState<Net> {
    /// The place of each net found, in the order of discovery.
    index: BTreeMap<Net, usize>,
    /// The lowest place each open net reaches.
    lowest: BTreeMap<Net, usize>,
    /// The nets found whose component is not closed yet, in order.
    open: Vec<Net>,
    /// Whether a net is on `open`.
    on_open: BTreeSet<Net>,
    /// The components closed so far, each in the order its nets left `open`.
    components: Vec<Vec<Net>>,
}

impl<Net> Default for SearchState<Net> {
    fn default() -> SearchState<Net> {
        SearchState { index: BTreeMap::new(), lowest: BTreeMap::new(), open: Vec::new(), on_open: BTreeSet::new(), components: Vec::new() }
    }
}

impl<Net> Default for ReadGraph<Net> {
    fn default() -> ReadGraph<Net> {
        ReadGraph { reads: BTreeMap::new(), visits: Cell::new(0) }
    }
}

impl<Net: Copy + Ord> ReadGraph<Net> {
    /// Record that the undelayed drive `label` of `target` reads each of `sources`.
    pub(crate) fn add(&mut self, target: Net, sources: impl IntoIterator<Item = Net>, label: &str) {
        self.reads.entry(target).or_default().extend(sources.into_iter().map(|source| (source, label.to_string())));
    }

    /// The reads of `net`, each with the label of its drive.
    pub(in crate::elaboration) fn reads_of(&self, net: Net) -> &[(Net, String)] {
        self.reads.get(&net).map_or(&[], Vec::as_slice)
    }

    /// Whether `net` has reads recorded.
    pub(in crate::elaboration) fn holds(&self, net: Net) -> bool {
        self.reads.contains_key(&net)
    }

    /// The count of nets the last call of [`ReadGraph::loops`] visited: each net is entered once and left once, whatever
    /// the shape of the graph.
    pub(in crate::elaboration) fn net_visits(&self) -> usize {
        self.visits.get()
    }

    /// The components that hold a loop (more than one net, or a net that reads itself), each as its nets in order, the
    /// components in the order of their first net.
    pub(crate) fn loops(&self) -> Vec<Vec<Net>> {
        self.visits.set(0);
        let mut discovery = SearchState::<Net>::default();
        for start in self.reads.keys().copied() {
            if !discovery.index.contains_key(&start) {
                self.search(start, &mut discovery);
            }
        }
        // each net is entered once and closed once: the search is linear in the nets
        debug_assert!(self.net_visits() <= 2 * discovery.index.len(), "a net was searched twice");
        let mut loops: Vec<Vec<Net>> = discovery
            .components
            .into_iter()
            .map(|mut component| {
                component.sort();
                component
            })
            .filter(|component| component.len() > 1 || self.reads_of(component[0]).iter().any(|(source, _)| *source == component[0]))
            .collect();
        loops.sort_by_key(|component| component[0]);
        loops
    }

    /// The depth-first search from `start`, without recursion: Tarjan's rule closes a component when a net's lowest
    /// reached place is its own.
    fn search(&self, start: Net, discovery: &mut SearchState<Net>) {
        let mut stack = vec![self.enter(start, discovery)];
        while let Some(frame) = stack.last_mut() {
            let net = frame.net;
            if let Some((source, _)) = self.reads_of(net).get(frame.next) {
                let source = *source;
                frame.next += 1;
                if !discovery.index.contains_key(&source) {
                    stack.push(self.enter(source, discovery));
                } else if discovery.on_open.contains(&source) {
                    let reached = discovery.index[&source].min(discovery.lowest[&net]);
                    discovery.lowest.insert(net, reached);
                }
                continue;
            }
            stack.pop();
            if let Some(parent) = stack.last() {
                let reached = discovery.lowest[&net].min(discovery.lowest[&parent.net]);
                discovery.lowest.insert(parent.net, reached);
            }
            if discovery.lowest[&net] == discovery.index[&net] {
                self.close(net, discovery);
            }
        }
    }

    /// Enter `net`: give it the next place, open it and count the visit.
    fn enter(&self, net: Net, discovery: &mut SearchState<Net>) -> SearchFrame<Net> {
        self.visits.set(self.visits.get() + 1);
        let place = discovery.index.len();
        discovery.index.insert(net, place);
        discovery.lowest.insert(net, place);
        discovery.open.push(net);
        discovery.on_open.insert(net);
        SearchFrame { net, next: 0 }
    }

    /// Close the component whose first net found is `root`: the open nets down to it.
    fn close(&self, root: Net, discovery: &mut SearchState<Net>) {
        let mut component = Vec::new();
        while let Some(net) = discovery.open.pop() {
            discovery.on_open.remove(&net);
            self.visits.set(self.visits.get() + 1);
            component.push(net);
            if net == root {
                break;
            }
        }
        discovery.components.push(component);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use piperine_ir::IrNetId;

    use super::ReadGraph;

    /// The search the components replace, as a reader of the test: per net, the closure of the nets it reads, and the
    /// component of a net the nets of its closure that reach it back.
    struct ClosureSearch<'graph> {
        /// The graph searched.
        graph: &'graph ReadGraph,
    }

    impl ClosureSearch<'_> {
        /// The nets `start` is reached from, `start` included only when a cycle returns to it.
        fn closure(&self, start: IrNetId) -> BTreeSet<IrNetId> {
            let mut found = BTreeSet::new();
            let mut stack: Vec<IrNetId> = self.graph.reads_of(start).iter().map(|(source, _)| *source).collect();
            while let Some(net) = stack.pop() {
                if found.insert(net) {
                    stack.extend(self.graph.reads_of(net).iter().map(|(source, _)| *source));
                }
            }
            found
        }

        /// The loops, as `DriveLoops` found them before the components: in the order of their first written net.
        fn loops(&self, written: &[IrNetId]) -> Vec<Vec<IrNetId>> {
            let mut loops = Vec::new();
            let mut seen = BTreeSet::new();
            for start in written.iter().copied() {
                if seen.contains(&start) {
                    continue;
                }
                let reachable = self.closure(start);
                if !reachable.contains(&start) {
                    continue;
                }
                let component: Vec<IrNetId> = reachable.iter().copied().filter(|net| self.closure(*net).contains(&start)).collect();
                seen.extend(component.iter().copied());
                loops.push(component);
            }
            loops
        }
    }

    /// Graphs of drives, each written as `(target, sources)`.
    struct Graphs;

    impl Graphs {
        /// The graph of `edges`, and its written nets in order.
        fn of(edges: &[(u32, &[u32])]) -> (ReadGraph, Vec<IrNetId>) {
            let mut graph = ReadGraph::default();
            for (target, sources) in edges {
                graph.add(IrNetId(*target), sources.iter().map(|source| IrNetId(*source)), &format!("Top.d{target}"));
            }
            let written = edges.iter().map(|(target, _)| IrNetId(*target)).collect::<BTreeSet<_>>().into_iter().collect();
            (graph, written)
        }

        /// A chain of `n` nets: net `k + 1` reads net `k`.
        fn chain(n: u32) -> Vec<(u32, Vec<u32>)> {
            (1..n).map(|k| (k, vec![k - 1])).collect()
        }

        /// A ring of the nets `first .. first + n`.
        fn ring(first: u32, n: u32) -> Vec<(u32, Vec<u32>)> {
            (0..n).map(|k| (first + k, vec![first + (k + n - 1) % n])).collect()
        }

        /// The edges as the slices [`Graphs::of`] takes.
        fn slices(edges: &[(u32, Vec<u32>)]) -> Vec<(u32, &[u32])> {
            edges.iter().map(|(target, sources)| (*target, sources.as_slice())).collect()
        }
    }

    #[test]
    fn the_components_name_the_loops_the_closure_names() {
        let mut ring_with_tail = Graphs::ring(0, 4);
        ring_with_tail.extend([(4, vec![2]), (5, vec![4])]);
        let mut sharing = Graphs::ring(0, 3);
        sharing.extend([(3, vec![1]), (4, vec![3]), (1, vec![4])]);
        let mut self_loops = vec![(0, vec![0]), (1, vec![0]), (2, vec![2, 1])];
        self_loops.extend(Graphs::chain(5).into_iter().map(|(target, sources)| (target + 10, sources.into_iter().map(|s| s + 10).collect())));
        let mut two_rings = Graphs::ring(20, 3);
        two_rings.extend(Graphs::ring(5, 2));
        two_rings.push((9, vec![21, 6]));
        let shapes: [(&str, Vec<(u32, Vec<u32>)>); 6] = [
            ("a chain", Graphs::chain(50)),
            ("a ring", Graphs::ring(0, 7)),
            ("a ring with a tail", ring_with_tail),
            ("two rings sharing a net", sharing),
            ("self-loops", self_loops),
            ("two rings and a reader of both", two_rings),
        ];
        for (shape, edges) in shapes {
            let (graph, written) = Graphs::of(&Graphs::slices(&edges));
            let expected = ClosureSearch { graph: &graph }.loops(&written);
            assert_eq!(graph.loops(), expected, "{shape}");
        }
        let (graph, _) = Graphs::of(&Graphs::slices(&Graphs::ring(0, 3)));
        assert_eq!(graph.loops(), vec![vec![IrNetId(0), IrNetId(1), IrNetId(2)]], "a ring of three is one loop of its three nets");
    }

    #[test]
    fn a_chain_is_searched_in_linear_net_visits() {
        for n in [1_000, 10_000] {
            let (graph, _) = Graphs::of(&Graphs::slices(&Graphs::chain(n)));
            assert!(graph.loops().is_empty(), "a chain holds no loop");
            assert!(graph.net_visits() <= 4 * n as usize, "{n} nets: {} visits", graph.net_visits());
        }
        let deep = Graphs::chain(1_000_000);
        let (graph, _) = Graphs::of(&Graphs::slices(&deep));
        assert!(graph.loops().is_empty(), "a chain of a million nets is searched without recursion");
    }
}
