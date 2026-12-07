//! The authoring surface of a shape (ABI §3 to §7): the specifications an author hands the builder, the typed
//! indices it returns, the shape it writes in the raw layout of the specification at `freeze`, and the reading view
//! a consumer reads any shape through.

pub mod builder;
pub mod index;
mod kept;
pub mod present_frames;
pub mod specification;
pub mod view;
mod written;
