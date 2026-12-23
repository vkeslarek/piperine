//! Execution run from MSL source: commit semantics, events and the settle commit, the landing of a located crossing, time and timers, records, the values that read params alone, and the compact-model scale spike. Each former target is a module of this one.


mod block_chunks;
mod commits;
mod events;
#[cfg(unix)]
mod landings;
mod named_values;
mod params_once;
mod records;
mod scale;
mod time;
