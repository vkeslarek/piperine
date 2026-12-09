//! The levelized order of the discrete functions (ABI §9.1): every
//! function after the writers of what it reads, a strongly connected group of
//! functions that passes through a `RELAX` net as one relaxation step, any
//! other cycle refused.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::net::{DigitalNetId, DigitalNetKind, DigitalNetSpec};
use crate::plan::FnNode;
use crate::error::DigitalError;

/// One step of the order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DagStep {
    /// A function with no cycle through it: index into `Dag::function`.
    Run(usize),
    /// A cycle through `RELAX` nets: its functions in (instance, function)
    /// order and the `RELAX` nets its edges pass through.
    Relax {
        /// Function indices in instance and function order.
        functions: Vec<usize>,
        /// Relaxation nets through which the cycle passes.
        nets: Vec<DigitalNetId>,
    },
}

/// The discrete functions and their levelized evaluation order.
#[derive(Clone, Debug)]
pub struct Dag {
    functions: Vec<FnNode>,
    order: Vec<DagStep>,
    readers: Vec<Vec<usize>>,
    /// Per function, the position in `order` of the step that runs it.
    positions: Vec<u32>,
}

impl Dag {
    /// Orders `functions`; the result does not depend on the order they are given in.
    pub fn build(functions: &[FnNode], nets: &[DigitalNetSpec]) -> Result<Dag, DigitalError> {
        // a stable numbering: (instance, function), ties by input position
        let mut functions: Vec<FnNode> = functions.to_vec();
        functions.sort_by_key(|f| (f.instance, f.function_index));

        let mut readers: Vec<Vec<usize>> = vec![Vec::new(); nets.len()];
        for (i, f) in functions.iter().enumerate() {
            for r in &f.reads {
                readers[r.0 as usize].push(i);
            }
        }
        // an edge goes from a function to every function that reads a part of a net it writes: elements of one array
        // net that one function writes and another reads are an edge only when they share an element
        let edges: Vec<Vec<usize>> = functions.iter().map(|f| Self::successors(&functions, &readers, f, |_| true)).collect();

        Self::refuse_loops_through_event_nets(&functions, &readers, nets, &edges)?;
        Self::refuse_cycles_outside_relax(&functions, &readers, nets)?;

        let comps = Self::components(&edges);
        let steps = Self::group_steps(&functions, &readers, nets, &comps, &edges)?;
        let order = Self::order_groups(&comps, &edges, steps);
        let positions = Self::positions(functions.len(), &order);
        Ok(Dag { functions, order, readers, positions })
    }

    /// ABI §9.1: a dependency loop is legal only through nets flagged `RELAXED_LOOP_ALLOWED`, which an event net can
    /// never be: a loop in which a function writes an event net that a function of the same loop reads is refused,
    /// the `event loop` bind error naming the loop's functions and the event net, even when the loop also passes
    /// through a relax net.
    fn refuse_loops_through_event_nets(functions: &[FnNode], readers: &[Vec<usize>], nets: &[DigitalNetSpec], edges: &[Vec<usize>]) -> Result<(), DigitalError> {
        for members in Self::components(edges) {
            let cyclic = members.len() > 1 || edges[members[0]].contains(&members[0]);
            let through = members.iter().flat_map(|member| &functions[*member].writes).find(|written| {
                nets[written.0 as usize].kind == DigitalNetKind::Event && readers[written.0 as usize].iter().any(|reader| members.contains(reader))
            });
            if let (true, Some(event)) = (cyclic, through) {
                let mut what: Vec<String> = members.iter().map(|member| functions[*member].name.clone()).collect();
                what.push(format!("through the event net `{}`", nets[event.0 as usize].name));
                return Err(DigitalError::Bind { rule: "event loop", what });
            }
        }
        Ok(())
    }

    /// ABI §9.1: every directed cycle passes through a RELAX net. Takes the edges through RELAX nets away; what
    /// remains must have no cycle, else the `cycle` bind error naming its functions.
    fn refuse_cycles_outside_relax(functions: &[FnNode], readers: &[Vec<usize>], nets: &[DigitalNetSpec]) -> Result<(), DigitalError> {
        let strict: Vec<Vec<usize>> = functions.iter().map(|f| Self::successors(functions, readers, f, |net| !nets[net.0 as usize].relax)).collect();
        for members in Self::components(&strict) {
            if members.len() > 1 || strict[members[0]].contains(&members[0]) {
                let what = members.iter().map(|m| functions[*m].name.clone()).collect();
                return Err(DigitalError::Bind { rule: "cycle", what });
            }
        }
        Ok(())
    }

    /// The step of each group of `comps`: a function that feeds nothing of its own group runs; a group of several
    /// functions, or one that feeds itself, is a cycle and relaxes the RELAX nets it writes and reads (none: the `cycle` error).
    fn group_steps(functions: &[FnNode], readers: &[Vec<usize>], nets: &[DigitalNetSpec], comps: &[Vec<usize>], edges: &[Vec<usize>]) -> Result<Vec<Option<DagStep>>, DigitalError> {
        let mut steps: Vec<Option<DagStep>> = Vec::with_capacity(comps.len());
        for members in comps {
            let cyclic = members.len() > 1 || edges[members[0]].contains(&members[0]);
            if !cyclic {
                steps.push(Some(DagStep::Run(members[0])));
                continue;
            }
            let mut relaxed: Vec<DigitalNetId> = Vec::new();
            let mut internal = false;
            for m in members {
                for w in &functions[*m].writes {
                    if readers[w.0 as usize].iter().any(|r| members.contains(r)) {
                        internal = true;
                        if nets[w.0 as usize].relax && !relaxed.contains(w) {
                            relaxed.push(*w);
                        }
                    }
                }
            }
            debug_assert!(internal);
            if relaxed.is_empty() {
                let what = members.iter().map(|m| functions[*m].name.clone()).collect();
                return Err(DigitalError::Bind { rule: "cycle", what });
            }
            relaxed.sort();
            steps.push(Some(DagStep::Relax { functions: members.clone(), nets: relaxed }));
        }
        Ok(steps)
    }

    /// The topological order of the groups, ties broken by the smallest member.
    fn order_groups(comps: &[Vec<usize>], edges: &[Vec<usize>], mut steps: Vec<Option<DagStep>>) -> Vec<DagStep> {
        let mut comp_of = vec![0usize; edges.len()];
        for (c, members) in comps.iter().enumerate() {
            for m in members {
                comp_of[*m] = c;
            }
        }
        let mut indegree = vec![0usize; comps.len()];
        let mut succ: Vec<Vec<usize>> = vec![Vec::new(); comps.len()];
        for (f, to) in edges.iter().enumerate() {
            for t in to {
                let (a, b) = (comp_of[f], comp_of[*t]);
                if a != b && !succ[a].contains(&b) {
                    succ[a].push(b);
                    indegree[b] += 1;
                }
            }
        }
        let mut ready: BinaryHeap<Reverse<(usize, usize)>> =
            (0..comps.len()).filter(|c| indegree[*c] == 0).map(|c| Reverse((comps[c][0], c))).collect();
        let mut order = Vec::with_capacity(comps.len());
        while let Some(Reverse((_, c))) = ready.pop() {
            order.push(steps[c].take().expect("each group is emitted once"));
            for s in &succ[c] {
                indegree[*s] -= 1;
                if indegree[*s] == 0 {
                    ready.push(Reverse((comps[*s][0], *s)));
                }
            }
        }
        order
    }

    /// The functions that read a part of a net `f` writes, through the nets `through` admits, in increasing order.
    fn successors(functions: &[FnNode], readers: &[Vec<usize>], f: &FnNode, through: impl Fn(DigitalNetId) -> bool) -> Vec<usize> {
        let mut to: Vec<usize> = f
            .write_parts
            .iter()
            .filter(|written| through(written.net))
            .flat_map(|written| readers[written.net.0 as usize].iter().copied().filter(move |r| functions[*r].read_parts.iter().any(|read| read.overlaps(written))))
            .collect();
        to.sort_unstable();
        to.dedup();
        to
    }

    /// Per function of `count`, the position in `order` of the step that runs it.
    fn positions(count: usize, order: &[DagStep]) -> Vec<u32> {
        let mut positions = vec![0u32; count];
        for (position, step) in order.iter().enumerate() {
            match step {
                DagStep::Run(f) => positions[*f] = position as u32,
                DagStep::Relax { functions, .. } => functions.iter().for_each(|f| positions[*f] = position as u32),
            }
        }
        positions
    }

    /// The position in the order of the step that runs function `f`.
    pub fn position(&self, f: usize) -> usize {
        self.positions[f] as usize
    }

    /// The steps in the order they run.
    pub fn order(&self) -> &[DagStep] {
        &self.order
    }

    /// The number of functions.
    pub fn len(&self) -> usize {
        self.functions.len()
    }

    /// Whether there are no discrete functions to evaluate.
    pub fn is_empty(&self) -> bool {
        self.functions.is_empty()
    }

    /// The function behind an index of `Step`.
    pub fn function(&self, i: usize) -> &FnNode {
        &self.functions[i]
    }

    /// The functions that read `net`, in order.
    pub fn readers(&self, net: DigitalNetId) -> &[usize] {
        self.readers.get(net.0 as usize).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Per function, whether it reads, through any chain of functions, a net function `f` writes.
    pub fn reached_from(&self, f: usize) -> Vec<bool> {
        let mut reached = vec![false; self.functions.len()];
        let mut stack = vec![f];
        while let Some(g) = stack.pop() {
            for net in &self.functions[g].writes {
                for reader in self.readers(*net) {
                    if !std::mem::replace(&mut reached[*reader], true) {
                        stack.push(*reader);
                    }
                }
            }
        }
        reached
    }

    /// Tarjan's strongly connected components, iterative. Each component lists its
    /// members in increasing order.
    fn components(edges: &[Vec<usize>]) -> Vec<Vec<usize>> {
        let n = edges.len();
        let mut index = vec![usize::MAX; n];
        let mut low = vec![0usize; n];
        let mut on_stack = vec![false; n];
        let mut stack: Vec<usize> = Vec::new();
        let mut comps: Vec<Vec<usize>> = Vec::new();
        let mut next = 0usize;
        for root in 0..n {
            if index[root] != usize::MAX {
                continue;
            }
            // (node, position of the next edge to follow)
            let mut call: Vec<(usize, usize)> = vec![(root, 0)];
            index[root] = next;
            low[root] = next;
            next += 1;
            stack.push(root);
            on_stack[root] = true;
            while let Some(&(v, e)) = call.last() {
                if let Some(&w) = edges[v].get(e) {
                    call.last_mut().expect("non-empty").1 += 1;
                    if index[w] == usize::MAX {
                        index[w] = next;
                        low[w] = next;
                        next += 1;
                        stack.push(w);
                        on_stack[w] = true;
                        call.push((w, 0));
                    } else if on_stack[w] {
                        low[v] = low[v].min(index[w]);
                    }
                } else {
                    call.pop();
                    if let Some(&(parent, _)) = call.last() {
                        low[parent] = low[parent].min(low[v]);
                    }
                    if low[v] == index[v] {
                        let mut members = Vec::new();
                        loop {
                            let w = stack.pop().expect("v is on the stack");
                            on_stack[w] = false;
                            members.push(w);
                            if w == v {
                                break;
                            }
                        }
                        members.sort_unstable();
                        comps.push(members);
                    }
                }
            }
        }
        comps
    }
}
