//! `inst.name` through a child, and through children of children at any depth (§8.2.8, §8.4.8): the frames a body reads a placed
//! child through, the params a placement binds in them, and the demands a read through a child of a child makes of the bodies on
//! its path.
//!
//! * `fields.rs`: the reach frame of a placement and a field read through it (a node, a carrier, a param, a `let`).
//! * `child_events.rs`: the event a `let` of a child names, read by its parent.
//! * `block_dependencies.rs`, `analog_slice.rs`: the def-use table of an `analog` block, and the slice of it a parent's read of its
//!   `let`s lowers.
//! * `signal_copies.rs`: the value a module contributes to a signal, computed again for a derivative.
//! * `port_nodes.rs`: the node a port of a child is, the one its placement connects.
//! * `published_lets.rs`: the `analog` `let`s a reader cannot compute, which their module gives it as potentials.
//! * `placement_params.rs`: the params a placement binds in its module, shared with the hoisted frame (`hoist.rs`).
//! * `placed_lengths.rs`, `instance_items.rs`: the lengths and the constants a module reads through its instances, known before its
//!   body is lowered.
//! * `demands.rs`: what a read through a child of a child asks of each body on its path.
//! * `slots.rs`: the slot of the child's body each reached node or carrier is bound to, found by name once the bodies are built.
//! * `seed.rs`: the demands the text names, found before the first run.

pub(in crate::elaboration) mod analog_reads;
pub(in crate::elaboration) mod analog_slice;
pub(in crate::elaboration) mod block_dependencies;
mod child_events;
pub(in crate::elaboration) mod demands;
pub(in crate::elaboration) mod fields;
pub(in crate::elaboration) mod frozen_params;
pub(in crate::elaboration) mod instance_items;
pub(in crate::elaboration) mod live_siblings;
mod placed_lengths;
pub(in crate::elaboration) mod placement_params;
pub(in crate::elaboration) mod port_nodes;
pub(in crate::elaboration) mod published_lets;
pub(in crate::elaboration) mod seed;
pub(in crate::elaboration) mod signal_copies;
pub(in crate::elaboration) mod slots;
