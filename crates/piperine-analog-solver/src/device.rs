//! The device assembly (ABI §7, §8.2, §8.3, Annex D): the
//! analog half of bind (`plan`) and, per solve, the evaluation of a device's
//! analog functions and the rows its terms and partials make. Devices are
//! called through `piperine_abi::caller::DeviceHandle`; nothing here is `unsafe`.

mod analysis_mark;
pub mod assembly;
pub mod workers;
mod slot_mark;
mod equal_slots;
mod cell;
mod convolution;
mod crossing_motion;
mod ddt;
mod delay;
mod dependence;
mod differentiation;
pub(crate) mod flow;
mod force;
mod history_period;
mod history_tangent;
mod limit;
mod noise_response;
mod read_motion;
mod read_table;
mod slot_view;
mod small_signal;
mod tangent;
mod watch;
pub mod plan;

pub use analysis_mark::AnalysisMark;
pub use slot_mark::SlotMark;
pub use workers::Workers;
pub use assembly::{SolveEnvironment, Assembly, AssemblySnapshot, CrossingPlace, Rising};
pub use convolution::CompactionTolerances;
pub use crossing_motion::{CrossingMotion, CrossingSlope};
pub use delay::Delayed;
pub use differentiation::HostReads;
pub use dependence::{Dependence, TranscendentalEntry};
pub use ddt::{JumpPosition, DdtStage};
pub use force::ForceRow;
pub use history_period::PeriodRepeat;
pub use history_tangent::HistoryTangents;
pub use limit::LimitState;
pub use small_signal::{ComplexStamps, NoiseColumn, StimulusColumn, TermLinearization};
pub use tangent::{LeafTangent, ObservedValue, PointTangent, ReadTangents, SolvedTangent, StageTangent, StepMotion, TermCorner};
pub use watch::{RestTolerances, WatchAccepted, TraceRecord, RunWarning, VariableValue};
pub use plan::{AnalogBinding, AnalogInstance, AnalogPlan};
