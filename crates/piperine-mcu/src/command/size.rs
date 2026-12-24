//! `piperine-mcu size`: the memory an ELF built for a chip takes, against the chip's limits.

use std::path::Path;

/// The sections of an ELF as the memories of a chip.
pub struct ElfSize;

impl ElfSize {
    /// The table of `elf` against the limits of the chip `chip`; an unknown name is an error that lists the known ones.
    pub fn table(_elf: &Path, _chip: &str) -> Result<String, String> {
        panic!("not built yet (mcu-toolkit T63): the size of an ELF")
    }
}
