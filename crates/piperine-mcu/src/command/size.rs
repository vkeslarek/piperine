//! `piperine-mcu size`: the memory an ELF built for a chip takes, against the chip's limits.
//!
//! A section that is loaded takes flash; one that is written to, or has no bytes in the file, takes RAM, and so does one
//! that the chip copies to instruction RAM (`iram`, `rwtext` in its name). A section that only holds an address range
//! (`dummy` or `gap` in its name) takes nothing.

use std::path::Path;

use object::{Object, ObjectSection, SectionFlags, elf};

/// The limits files of the chips known here, each shipped by its support crate and built into the program: this crate
/// depends on none of them.
const SHIPPED: [&str; 1] = [include_str!("../../../piperine-embedded-esp32/limits.txt")];

/// What a limits file says of a chip that `size` holds an ELF to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ChipMemory {
    /// The chip's name.
    name: &'static str,
    /// Bytes of flash, when known.
    flash_bytes: Option<u32>,
    /// Bytes of RAM, when known.
    ram_bytes: Option<u32>,
}

impl ChipMemory {
    /// The chip of a limits file: lines `key = value`, a `#` one a comment. The keys are `name`, `flash_bytes`,
    /// `ram_bytes`, `stack_bytes` and `core_hertz`, of which the last two are not of an ELF's sections.
    fn read(file: &'static str) -> Result<ChipMemory, String> {
        let (mut name, mut flash_bytes, mut ram_bytes) = (None, None, None);
        for line in file.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')) {
            let (key, value) = line.split_once('=').map(|(key, value)| (key.trim(), value.trim())).ok_or_else(|| format!("no `=` in the line `{line}`"))?;
            let number = || value.parse::<u32>().map_err(|_| format!("`{value}` is no number of `{key}`"));
            match key {
                "name" => name = Some(value),
                "flash_bytes" => flash_bytes = Some(number()?),
                "ram_bytes" => ram_bytes = Some(number()?),
                "stack_bytes" | "core_hertz" => drop(number()?),
                _ => return Err(format!("no key `{key}` of a limits file")),
            }
        }
        let name = name.ok_or("a limits file with no `name`")?;
        Ok(ChipMemory { name, flash_bytes, ram_bytes })
    }
}

/// The sections of an ELF as the memories of a chip.
pub struct ElfSize;

impl ElfSize {
    /// The table of `elf` against the limits of the chip `chip`; an unknown name is an error that lists the known ones.
    pub fn table(elf: &Path, chip: &str) -> Result<String, String> {
        let chips = SHIPPED.iter().map(|file| ChipMemory::read(file)).collect::<Result<Vec<ChipMemory>, String>>()?;
        let Some(memory) = chips.iter().find(|memory| memory.name == chip) else {
            let known: Vec<&str> = chips.iter().map(|memory| memory.name).collect();
            return Err(format!("no chip `{chip}`; the known ones are: {}", known.join(", ")));
        };
        let bytes = std::fs::read(elf).map_err(|error| format!("cannot read {}: {error}", elf.display()))?;
        let (flash, ram) = ElfSize::of_bytes(&bytes).map_err(|reason| format!("{}: {reason}", elf.display()))?;
        Ok(format!("{}\n{}{}", memory.name, ElfSize::row("flash", flash, memory.flash_bytes), ElfSize::row("ram", ram, memory.ram_bytes)))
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
