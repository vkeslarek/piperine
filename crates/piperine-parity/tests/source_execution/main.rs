//! Execution run from MSL source: commit semantics, events and the settle commit, the landing of a located crossing, time and timers, and records. Each former target is a module of this one.


mod commits;
mod events;
#[cfg(unix)]
mod landings;
mod records;
mod time;
