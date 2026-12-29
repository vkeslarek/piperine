//! The running engine of the digital crate (feature `solver-abi-digital`): the fixture devices, look-ahead
//! and `advance`, the commit queue, the discrete functions, reactions, the microstep loop and the settle
//! phase, host writes, forces and watches, the nets only the host reads, relaxation, checkpoint/restore, the observed slices, the passes and the sites of a fused unit, with the
//! regressions of the first verification round. Each former target is a module of this one.

mod advance;
mod call_plan;
mod checkpoint;
mod definition_tangents;
mod devices;
mod dirty_order;
mod doubt_tangents;
mod engine_binding;
mod fused_passes;
mod fused_sites;
mod fused_slices;
mod fired_nets;
mod force;
mod functions;
mod host;
mod host_watch;
mod instant;
mod least_delay;
mod microstep_environment;
mod observed_nets;
mod queue;
mod queue_slots;
mod reaction_call;
mod reactions;
mod relax;
mod tangents;
mod round1;
mod watch;
