//! `piperine-mcu size`: the memory an ELF built for a chip takes, against the chip's limits.
//!
//! A section that is loaded takes flash; one that is written to, or has no bytes in the file, takes RAM, and so does one
//! that the chip copies to instruction RAM (`iram`, `rwtext` in its name). A section that only holds an address range
//! (`dummy` or `gap` in its name) takes nothing.

use std::path::Path;

use object::{Object, ObjectSection, SectionFlags, elf};
use piperine_embedded::description::ChipDescription;
use piperine_embedded_esp32::description::ESP32_WROOM_32E;

/// The chips whose limits are known here.
const CHIPS: [&ChipDescription; 1] = [&ESP32_WROOM_32E];

/// The sections of an ELF as the memories of a chip.
pub struct ElfSize;

impl ElfSize {
    /// The table of `elf` against the limits of the chip `chip`; an unknown name is an error that lists the known ones.
    pub fn table(elf: &Path, chip: &str) -> Result<String, String> {
        let Some(description) = CHIPS.iter().find(|description| description.name == chip) else {
            let known: Vec<&str> = CHIPS.iter().map(|description| description.name).collect();
            return Err(format!("no chip `{chip}`; the known ones are: {}", known.join(", ")));
        };
        let bytes = std::fs::read(elf).map_err(|error| format!("cannot read {}: {error}", elf.display()))?;
        let (flash, ram) = ElfSize::of_bytes(&bytes).map_err(|reason| format!("{}: {reason}", elf.display()))?;
        let limits = description.limits;
        Ok(format!("{}\n{}{}", description.name, ElfSize::row("flash", flash, limits.flash_bytes), ElfSize::row("ram", ram, limits.ram_bytes)))
    }

    /// The bytes of flash and of RAM of the ELF `bytes`.
    fn of_bytes(bytes: &[u8]) -> Result<(u64, u64), String> {
        let file = object::File::parse(bytes).map_err(|error| format!("not an ELF: {error}"))?;
        if file.format() != object::BinaryFormat::Elf {
            return Err("not an ELF".to_string());
        }
        let (mut flash, mut ram) = (0, 0);
        for section in file.sections() {
            let SectionFlags::Elf { sh_flags } = section.flags() else { continue };
            let name = section.name().map_err(|error| format!("a section with no name: {error}"))?;
            if sh_flags & u64::from(elf::SHF_ALLOC) == 0 || name.contains("dummy") || name.contains("gap") {
                continue;
            }
            let in_file = section.file_range().is_some();
            if in_file {
                flash += section.size();
            }
            if !in_file || sh_flags & u64::from(elf::SHF_WRITE) != 0 || name.contains("iram") || name.contains("rwtext") {
                ram += section.size();
            }
        }
        Ok((flash, ram))
    }

    /// One memory: what is taken, the limit and what it leaves.
    fn row(memory: &str, taken: u64, limit: Option<u32>) -> String {
        match limit {
            None => format!("{memory:<6} {taken:>10} bytes, no limit known\n"),
            Some(limit) => {
                let margin = i128::from(limit) - i128::from(taken);
                let over = if margin < 0 { "  OVER" } else { "" };
                format!("{memory:<6} {taken:>10} bytes of {limit:>10}, margin {margin}{over}\n")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use object::write::Object;
    use object::{Architecture, BinaryFormat, Endianness, SectionKind};

    use super::ElfSize;

    #[test]
    fn the_sections_of_an_elf_are_held_to_the_limits() {
        let mut object = Object::new(BinaryFormat::Elf, Architecture::Arm, Endianness::Little);
        let mut add = |name: &str, kind: SectionKind, size: usize| {
            let section = object.add_section(Vec::new(), name.as_bytes().to_vec(), kind);
            if kind == SectionKind::UninitializedData {
                object.append_section_bss(section, size as u64, 4);
            } else {
                object.append_section_data(section, &vec![0; size], 4);
            }
        };
        add(".text", SectionKind::Text, 1_000);
        add(".rodata", SectionKind::ReadOnlyData, 200);
        add(".data", SectionKind::Data, 40);
        add(".bss", SectionKind::UninitializedData, 600_000);
        add(".comment", SectionKind::Metadata, 5_000);
        let directory = std::env::temp_dir().join(format!("piperine-mcu-size-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("a directory for the ELF");
        let path = directory.join("firmware.elf");
        std::fs::write(&path, object.write().expect("a 32-bit ELF")).expect("it is written");
        let table = ElfSize::table(&path, "ESP32-WROOM-32E");
        let unknown = ElfSize::table(&path, "ATmega328P");
        std::fs::remove_dir_all(&directory).expect("the directory is removed");
        // Flash: .text 1000 + .rodata 200 + .data 40 = 1240 of 4 MiB = 4194304, leaving 4193064. RAM: .data 40 + .bss
        // 600000 = 600040 of 520 KiB = 532480, leaving -67560. `.comment` is not loaded.
        let table = table.expect("a table");
        assert!(table.contains("flash        1240 bytes of    4194304, margin 4193064\n"), "{table}");
        assert!(table.contains("ram        600040 bytes of     532480, margin -67560  OVER\n"), "{table}");
        assert_eq!(unknown, Err("no chip `ATmega328P`; the known ones are: ESP32-WROOM-32E".to_string()));
    }
}
