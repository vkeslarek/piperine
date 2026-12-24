//! The circuit a host simulates: how a design binds to devices (`bind.rs`), the builder that assembles
//! it (`builder.rs`) and what a fused unit it places stands for (`fused.rs`), the node a host may hold at a voltage (`forceable.rs`), the instantiated circuit that owns the bound devices (`instance.rs`), the ground
//! net (`ground.rs`), OSDI-style introspection metadata (`introspect.rs`), the unified `CircuitNet`
//! naming layer (`net.rs`), and the analysis result containers handed back to hosts (`result.rs`).

pub mod bind;
pub mod builder;
pub mod forceable;
pub mod fused;
pub mod instance;
pub mod ground;
pub mod introspect;
pub mod net;
pub(crate) mod bind_pins;
pub mod result;
pub mod starts;
