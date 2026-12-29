//! The digital engine of the device ABI: byte nets (`net`, `store`, `array`), a commit queue (`queue`) whose commits hold their bytes inline when few (`commit_bytes`), a levelized function
//! order (`dag`, `plan`), the instant (`instant`, `run`) and the time advance (`advance`, `tick`) of the engine (`engine`),
//! the commits of the settle phase (`settle`) and whether they continue a motion (`settle_motion`, private), by how much each value changes (`change_measure`), why a look-ahead stops (`landing`), what the host watches and forces (`host_watch`), the bytes under a force (`force_overlay`, private), what the engine observes (`observe`), its
//! caps (`limits`) and its loud failures (`error`), and the table of a fused unit (`fused`) with the replay of its failed evaluation in the order unfused (`replay`, private); a shape's pins are held by table (`pin_tables`), and the params of an instance in one net (`param_block`), whose bytes equal instances share (`shared_bytes`); the derivatives a run with gradients carries (`tangent`). The `journal` of changes behind `mark`/`rewind` and the values an instant
//! passes through (`passing`), the reading of a device shape through the view (`reading`), the plan of each function call taken from it at bind (`call_plan`) and the writers of a net that P1 judges (`writers`) are private. It names no analog concept and depends on no crate of the workspace but
//! `piperine-abi`.
//!
//! Data path: `DigitalPlan` → `EngineDigital` (the instants and ticks it runs) → `ObservationBuffer`, whose failures are a
//! `DigitalError`.

#![deny(missing_docs)]

pub mod array;
pub(crate) mod call_plan;
pub mod change_measure;
pub mod commit_bytes;
pub mod dag;
pub mod engine;
pub use engine::{advance, instant};
pub mod error;
pub(crate) mod force_overlay;
pub mod fused;
pub mod host_watch;
pub(crate) mod journal;
pub mod landing;
pub mod limits;
pub mod net;
pub mod observe;
pub mod param_block;
pub(crate) mod passing;
pub mod pin_tables;
pub mod plan;
pub mod queue;
pub(crate) mod reading;
pub(crate) mod replay;
pub mod run;
pub mod settle;
pub mod shared_bytes;
mod settle_motion;
pub mod store;
pub mod tangent;
pub mod tick;
pub(crate) mod writers;
