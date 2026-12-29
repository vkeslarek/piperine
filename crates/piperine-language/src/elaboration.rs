//! # Elaboration of the supported subset
//!
//! A type-checked [`Design`](crate::pom::Design) and the name of a top module in, an
//! [`Ir`](piperine_ir::Ir) out (or the reasons there is none). The design is only borrowed: every
//! result is a side table or the IR, never a write into the object model (the POM navigability
//! rule).
//!
//! Three passes, each writing through [`IrBuilder`](piperine_ir::IrBuilder): natures, bodies
//! (first-reach order, each function variant lowered when a call first reaches it), then the
//! instance tree. Any diagnostic means no `Ir`.
mod structure;
mod digital;
mod analog;
mod functions;
mod value;



mod constants;


mod elaborator;







pub use constants::{Bindings, CompositeKind, ConstEval, ConstFault, ConstTree, FaultExit, GivenInput, ProbedTag};
pub use {value::files::{FileFault, IncludedFiles}, value::link::{ExternalLinkFault, LinkTarget}, value::tables::{HexText, TableFault, TableText}};
pub use elaborator::{DocumentedItem, Elaborator, RunStatistics, WrittenCarrierType};
pub use analog::host_sources::HostSourceParam;
pub(crate) use analog::core_sites::CoreSite;
pub(crate) use structure::function_reads::{FunctionReads, ReadStep};
pub(crate) use analog::probe_choices::ProbeChoices;
pub(crate) use digital::components::ReadGraph;
pub use {structure::override_text::LiteralText, structure::structural::StructuralOverrides};
