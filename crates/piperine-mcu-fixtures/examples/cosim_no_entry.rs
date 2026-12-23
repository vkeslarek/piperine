//! The fixture library `cosim_no_entry`: a library that exports no `piperine_abi_1`, only a symbol of its own.

/// A symbol that is not the library's entry: the library holds code, and no `piperine_abi_1`.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_fixture_without_entry() -> u32 {
    1
}
