//! `Transpiler::compile` end to end: the cache and its racing builds, locating and running `rustc` and downloading the pinned toolchain, loading a library through `piperine_abi_1`, an external module's library opened by content address and its descriptor held to the module's interface, the compiled design as modules and a circuit, the embedded ABI sources, a session that never calls the compiler, and an `Ir` that fails `check()`. Each former target is a module of this one.

mod abi_source;
mod cache;
mod compile;
mod circuits;
mod compiled;
mod descriptor_check;
mod external_library;
mod linker;
mod load;
mod reject;
mod rustc;
mod session;
mod toolchain;
