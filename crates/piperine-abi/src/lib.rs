//! The Piperine device ABI (`.specs/features/device-abi/abi.md`): the
//! `#[repr(C)]` contract a device links against (`raw`), the shipped layouts
//! with their byte rules (`layout`), the owned shape builder (`shape`), the
//! shape-local checks of abi.md §9 (`validate`) and the Rust side of §7: the
//! `Device` trait and its lenses (`device`), the kind of a function by what it writes
//! (`function_kind`), the copying lenses over a call's frame (`lens`) and the generic `extern "C"`
//! thunks over it (`thunk`), the solver-side call path (`caller`) and the
//! finite-difference verifier of declared partials (`verify`). The
//! crate depends on no other crate; `unsafe` lives only in `raw`, `thunk` and `caller`.
//!
//! Data path: `ShapeBuilder` → `Validator` → `Thunk` → `CallInstance`: a device is described by a shape, checked, exported by
//! the thunks generic over its `Device`, and called from the solver's side.

#![deny(missing_docs)]

pub mod caller;
pub mod device;
pub mod function_kind;
pub mod layout;
pub mod lens;
pub mod raw;
pub mod shape;
pub mod thunk;
pub mod validate;
pub mod verify;
