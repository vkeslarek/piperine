//! `_piperine`: the private native extension of the Python host. The public facade is
//! `python/piperine/`; this crate owns the PyO3 boundary only, and the `python` feature enables
//! it. A build with the feature off leaves the ordinary Rust workspace free of Python.
//!
//! The extension exposes no host behavior yet; T3 adds the module entry point, T6 the typed
//! failures, and the later tasks the project, session and result bindings.

#![deny(missing_docs)]
