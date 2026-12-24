//! `TraitTable`: the one list of the traits a driver may ask for and the simulated handle that has each, read by the test
//! of the Rust side and by the documentation.

/// One trait and the handle that has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TraitRow {
    /// The crate and its version, as `embedded-hal 1.0`.
    pub library: &'static str,
    /// The trait, as `i2c::I2c<TenBitAddress>`.
    pub capability: &'static str,
    /// The handle of `piperine-mcu`.
    pub handle: &'static str,
}

/// The table.
pub struct TraitTable;

impl TraitTable {
    /// Every row, in the order of the crates.
    pub fn rows() -> &'static [TraitRow] {
        panic!("not built yet (mcu-toolkit T64): the table of the traits")
    }
}
