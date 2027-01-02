//! The Piperine device ABI (ABI Parts I to III): the `#[repr(C)]` contract a device links against (`raw`), the
//! shipped layouts with their byte rules (`layout`), the shape's authoring surface, builder and reading view
//! (`shape`), the shape-local checks (`validate`) and the Rust side of the entries: the authoring traits
//! (`device`), the kind of a function by what it writes (`function_kind`), the copying lenses over a call's frame
//! (`lens`) and the generic `extern "C"` thunks over them (`thunk`), the solver-side call path (`caller`) and the
//! finite-difference verifier of declared partials (`verify`), and the writing of a time for a person (`seconds`). `difference` is a tool of the host and no part of the contract. The crate depends on no other crate; `unsafe` lives
//! only in `raw`, `thunk` and `caller`.
//!
//! Data path: `ShapeBuilder` → `Validator` → `Thunk` → `DeviceHandle`: a device is described by a shape, checked,
//! exported by the thunks generic over its `DeviceImplementation`, and called from the solver's side.

#![deny(missing_docs)]

pub mod caller;
pub mod device;
pub mod difference;
pub mod function_kind;
pub mod layout;
pub mod lens;
pub mod raw;
pub mod seconds;
pub mod shape;
pub mod thunk;
pub mod validate;
pub mod verify;
