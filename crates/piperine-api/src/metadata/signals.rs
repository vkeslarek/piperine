//! The signals of a body as a host lists them (§21): whether the solver holds an unknown for one or follows its expression (Part II §6
//! rule 19) is no concern of the author, so a list that names the one names the other.

use std::sync::Arc;

use piperine_ir::{Body, BranchKind, Ir, IrOrigin, Merge, NatureId, NodeRole, Terminal};

/// A signal of a body, or an element of an array of them.
#[derive(Debug, Clone, Copy)]
pub(super) struct ListedSignal<'ir> {
    /// Its name below the instance.
    pub(super) name: &'ir str,
    /// Its nature.
    pub(super) nature: NatureId,
    /// Where it is declared.
    pub(super) origin: &'ir IrOrigin,
}

/// The place of a signal in the source: its declaration, then the array it is an element of and its indexes there.
type SourcePlace = (Arc<str>, u32, u32, String, Vec<u64>);

impl<'ir> ListedSignal<'ir> {
    /// The signals of `body` whose potential is their expression, which the body holds no node for.
    pub(super) fn explicit(body: Body<'ir>) -> impl Iterator<Item = ListedSignal<'ir>> {
        body.observables().iter().filter_map(|value| value.signal_nature().map(|nature| ListedSignal { name: &value.name, nature, origin: &value.origin }))
    }

    /// The signals the `analog` block of `body` defines, in the order of the source: those of a nature with no flow it contributes the
    /// potential of (§11 rule 11), whether the body holds a node for one or not. One an instance placed in the body defines is that
    /// instance's.
    pub(super) fn defined(ir: &Ir, body: Body<'ir>) -> Vec<ListedSignal<'ir>> {
        let mut signals: Vec<ListedSignal<'ir>> = Self::explicit(body).collect();
        let mut nodes = Self::nodes_defined(body);
        nodes.sort_unstable();
        nodes.dedup();
        let own = nodes.into_iter().filter_map(|index| body.nodes().get(index as usize)).filter(|node| {
            node.role == NodeRole::Signal && ir.nature(node.nature).flow().is_none() && !Self::is_of_an_operator(body, &node.name)
        });
        signals.extend(own.map(|node| ListedSignal { name: &node.name, nature: node.nature, origin: &node.origin }));
        signals.sort_by_cached_key(|signal| Self::source_place(signal.origin, signal.name));
        signals
    }

    /// The nodes of `body` its own `analog` block contributes a potential to, those it holds at zero included.
    fn nodes_defined(body: Body<'_>) -> Vec<u32> {
        let of_operators: std::collections::HashSet<u32> = body.hoisted().iter().flat_map(|operator| operator.branches.iter().copied()).collect();
        let own = body.branches().iter().enumerate().filter(|(index, branch)| branch.kind != BranchKind::Flow && !of_operators.contains(&(*index as u32)));
        let ends = own.map(|(_, branch)| (branch.plus, branch.minus)).chain(body.merges().iter().map(|Merge { plus, minus }| (*plus, *minus)));
        ends.filter_map(|(plus, minus)| match (plus, minus) {
            (Terminal::Node(index), _) | (Terminal::Ground, Terminal::Node(index)) => Some(index),
            _ => None,
        })
        .collect()
    }

    /// Whether the node `name` is one of an instance whose items joined `body`.
    fn is_of_an_operator(body: Body<'_>, name: &str) -> bool {
        body.hoisted().iter().any(|operator| name.strip_prefix(operator.name.as_str()).is_some_and(|rest| rest.starts_with('.')))
    }

    /// Where the item `name`, declared at `origin`, stands in a list: by its declaration, the elements of an array by their indexes.
    pub(super) fn source_place(origin: &IrOrigin, name: &str) -> SourcePlace {
        let array = name.split('[').next().unwrap_or(name).to_string();
        (origin.file.clone(), origin.line, origin.column, array, crate::probe::Probe::element_indexes(name))
    }
}
