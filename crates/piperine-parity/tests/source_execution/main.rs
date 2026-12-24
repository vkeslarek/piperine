//! Execution run from MSL source: commit semantics, events and the settle commit, the landing of a located crossing, time and timers, records, the rules of Part V, the trace of §15.1, the values that read params alone, the compact-model scale spike, and the stack an analysis needs. Each former target is a module of this one.


mod block_chunks;
mod commits;
mod events;
mod from_source;
#[cfg(unix)]
mod landings;
mod named_values;
mod params_once;
mod part_v_rules;
mod records;
mod scale;
mod thread_stack;
mod time;
mod trace_15_1;
