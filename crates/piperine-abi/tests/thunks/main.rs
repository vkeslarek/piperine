//! The device calls of the ABI: the generic `extern "C"` thunks over the authoring surface, the solver-side
//! `DeviceHandle` that calls them, the factory path, the worked examples of ABI Annex E through both,
//! the failure message as a device left it, the `size` of a frame, the finite-difference verifier of declared
//! partials, the call objects, and the allocation-free calls. Each former target is a module of this one.

mod authored;
mod call_object;
mod caller;
mod eval_allocation;
mod examples;
mod factory;
mod failure_message;
mod frame_size;
mod frame_window;
mod thunks;
mod verify;
