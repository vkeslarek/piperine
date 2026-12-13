//! The device assembly (ABI §7, §8.2, §8.3, Annex D): the
//! analog half of bind (`plan`) and, per solve, the evaluation of a device's
//! analog functions and the rows its terms and partials make. Devices are
//! called through `piperine_abi::caller::DeviceHandle`; nothing here is `unsafe`.

pub mod assembly;
mod cell;
mod convolution;
mod ddt;
mod delay;
mod differentiation;
pub(crate) mod flow;
mod limit;
mod slot_view;
mod small_signal;
mod watch;
pub mod plan;

pub use assembly::{SolveEnvironment, Assembly, AssemblySnapshot, ChainJump, ChainRounding, Rising};
pub use convolution::CompactionTolerances;
pub use ddt::{JumpPosition, DdtStage, ValueJump};
pub use limit::LimitState;
pub use small_signal::{ComplexStamps, NoiseColumn, StimulusColumn, TermLinearization};
pub use watch::{WatchAccepted, TraceRecord};
pub use plan::{AnalogBinding, AnalogInstance, AnalogPlan};
