//! Scope: the table file of a device library (FS-P4 AC 3 and 4, checks C27): what `TableWriter` writes, the runtime's
//! readers (`LibraryTables`, `PinRows`, `RowTable`) read back field for field, a pin of every layout the plan gives and rows of
//! widths 1 to 8; a file cut short at any section, a foreign magic or version is a `Fault` naming the section and the
//! offset; the same sections written twice are the same bytes; a unit's run table of another width than its loops take,
//! or one the file does not hold, is a `Fault` naming the section (`UnitRows`).

use piperine_abi::layout::{BIT, BYTE, F64, NONE};
use piperine_abi::raw::{List, ShapeField, ShapeLayout, Str, leaf};
use piperine_abi::shape::specification::{DiscretePinFlag, DiscretePinSpecification, Linkage};
use piperine_transpile::print::TableWriter;
use piperine_transpile::runtime::tables::{LibraryTables, TableFormat, TableSection, UnitRows};

/// The layouts of the pins the test writes, beside the shipped ones.
struct PinLayouts;

impl PinLayouts {
    const U16_FIELDS: [ShapeField<'static>; 1] = [ShapeField { name: Str::from_static("v"), leaf: leaf::U16, offset: 0, count: 1 }];
    const I8_FIELDS: [ShapeField<'static>; 1] = [ShapeField { name: Str::from_static("v"), leaf: leaf::I8, offset: 0, count: 1 }];
    const F128_FIELDS: [ShapeField<'static>; 2] =
        [ShapeField { name: Str::from_static("low"), leaf: leaf::U64, offset: 0, count: 1 }, ShapeField { name: Str::from_static("high"), leaf: leaf::U64, offset: 8, count: 1 }];
    const RECORD_FIELDS: [ShapeField<'static>; 3] = [
        ShapeField { name: Str::from_static("time"), leaf: leaf::F64, offset: 0, count: 1 },
        ShapeField { name: Str::from_static("code"), leaf: leaf::U32, offset: 8, count: 1 },
        ShapeField { name: Str::from_static("bytes"), leaf: leaf::U8, offset: 12, count: 4 },
    ];
    const U16: ShapeLayout<'static> = ShapeLayout { size: 2, align: 2, fields: List::from_slice(&PinLayouts::U16_FIELDS) };
    const I8: ShapeLayout<'static> = ShapeLayout { size: 1, align: 1, fields: List::from_slice(&PinLayouts::I8_FIELDS) };
    const F128: ShapeLayout<'static> = ShapeLayout { size: 16, align: 8, fields: List::from_slice(&PinLayouts::F128_FIELDS) };
    const RECORD: ShapeLayout<'static> = ShapeLayout { size: 16, align: 8, fields: List::from_slice(&PinLayouts::RECORD_FIELDS) };

    /// Pins of every layout the plan gives (the shipped `F64`, `BIT`, `BYTE`, `NONE`, an integer, a signed byte, an
    /// `f128`, a record), every linkage kind, an optional one, every flag, initial values and arrays.
    fn pins() -> Vec<DiscretePinSpecification<'static>> {
        const ONE: [u8; 8] = 1.5f64.to_le_bytes();
        const LEVEL: [u8; 1] = [1];
        const WORD: [u8; 2] = [0x34, 0x12];
        vec![
            DiscretePinSpecification::new("r", &F64, Linkage::parameter()).origin("devices.msl:6:5").initial_value(&ONE),
            DiscretePinSpecification::new("check:r", &BIT, Linkage::private()).origin("devices.msl:6:5").flag(DiscretePinFlag::WhereCondition),
            DiscretePinSpecification::new("clk", &BIT, Linkage::port(3)).origin("dff.msl:1:20").initial_value(&LEVEL),
            DiscretePinSpecification::new("mode", &BYTE, Linkage::port(0).optional()).origin("dff.msl:1:30").unit("state"),
            DiscretePinSpecification::new("done", &NONE, Linkage::start()).origin("dff.msl:2:1"),
            DiscretePinSpecification::new("count", &PinLayouts::U16, Linkage::private()).origin("dff.msl:2:5").initial_value(&WORD).flag(DiscretePinFlag::Untracked).flag(DiscretePinFlag::RelaxedLoopAllowed),
            DiscretePinSpecification::new("offset", &PinLayouts::I8, Linkage::temperature()).flag(DiscretePinFlag::Structural),
            DiscretePinSpecification::new("wide", &PinLayouts::F128, Linkage::session_parameter()).origin("w.msl:3:3"),
            DiscretePinSpecification::new("log", &PinLayouts::RECORD, Linkage::private()).flag(DiscretePinFlag::RecordStream),
            DiscretePinSpecification::new("taps", &PinLayouts::U16, Linkage::private()).element_count(5),
            DiscretePinSpecification::new("huge", &BIT, Linkage::private()).element_count((7u64 << 32) | 9),
            DiscretePinSpecification::new("given", &BIT, Linkage::temperature_given()),
            DiscretePinSpecification::new("resolution", &F64, Linkage::resolution()),
            DiscretePinSpecification::new("dc", &BIT, Linkage::analysis_dc()),
            DiscretePinSpecification::new("tran", &BIT, Linkage::analysis_transient()),
            DiscretePinSpecification::new("ac", &BIT, Linkage::analysis_ac()),
            DiscretePinSpecification::new("noise", &BIT, Linkage::analysis_noise()),
            DiscretePinSpecification::new("settle", &NONE, Linkage::settle()),
        ]
    }

    /// Every field of a pin as text, the field names of its layout included (which the pin's own equality leaves out).
    fn spelled(pin: &DiscretePinSpecification<'_>) -> String {
        let fields: Vec<String> = pin.layout.fields.iter().map(|f| format!("{}:{}:{}:{}", f.name.as_str(), f.leaf, f.offset, f.count)).collect();
        format!(
            "{} {} {} {}/{} [{}] {:?} {} {:?} {:?}",
            pin.name, pin.origin, pin.unit, pin.layout.size, pin.layout.align, fields.join(","), pin.linkage, pin.flags, pin.initial_value, pin.element_count
        )
    }
}

/// A table with the pins of two bodies, rows of widths 1 to 8 and an empty section.
struct WrittenTable;

impl WrittenTable {
    /// The rows of width `width`: `width + 1` rows of distinct words.
    fn cells(width: u32) -> Vec<u32> {
        (0..width * (width + 1)).map(|k| k * 7919 + width).collect()
    }

    /// The writer of the table, its sections added in the order given.
    fn writer(widths: impl Iterator<Item = u32>) -> TableWriter {
        let mut writer = TableWriter::new();
        writer.pins(0, &PinLayouts::pins());
        writer.pins(4, &PinLayouts::pins()[..3]);
        for width in widths {
            writer.rows(TableSection::new(9, 100 + width), width, WrittenTable::cells(width));
        }
        writer.rows(TableSection::new(9, 99), 3, Vec::new());
        writer
    }

    /// The bytes of the table.
    fn bytes() -> Vec<u8> {
        WrittenTable::writer(1..=8).finish()
    }
}

#[test]
fn what_the_writer_writes_the_readers_read() {
    // FS-P4 AC 3: each pin read back is the pin written, field for field (its layout's field names too), in order; each
    // section of rows reads back its width, its count and its cells; an empty section is there with no row
    let bytes = WrittenTable::bytes();
    let tables = LibraryTables::open(&bytes).unwrap_or_else(|f| panic!("{}", f.message));
    for (owner, written) in [(0, PinLayouts::pins()), (4, PinLayouts::pins()[..3].to_vec())] {
        let pins = tables.pins(owner).unwrap_or_else(|f| panic!("{}", f.message));
        assert_eq!(pins.count(), written.len(), "body {owner}");
        let mut read = Vec::new();
        pins.visit(&mut |pin| read.push((PinLayouts::spelled(&pin), pin == written[read.len()])));
        let expected: Vec<(String, bool)> = written.iter().map(|pin| (PinLayouts::spelled(pin), true)).collect();
        assert_eq!(read, expected, "body {owner}");
    }
    for width in 1..=8u32 {
        let rows = tables.rows(TableSection::new(9, 100 + width)).unwrap_or_else(|f| panic!("{}", f.message));
        assert_eq!((rows.width(), rows.count()), (width as usize, width as usize + 1), "width {width}");
        assert_eq!(rows.cells(), WrittenTable::cells(width), "width {width}");
        for index in 0..rows.count() {
            assert_eq!(rows.row(index).expect("a row inside the section"), &WrittenTable::cells(width)[index * width as usize..(index + 1) * width as usize]);
        }
        let past = rows.row(rows.count()).expect_err("a row past the section");
        assert!(past.message.contains(&format!("section (owner 9, kind {})", 100 + width)) && past.message.contains("at offset"), "{}", past.message);
    }
    let empty = tables.rows(TableSection::new(9, 99)).unwrap_or_else(|f| panic!("{}", f.message));
    assert_eq!((empty.width(), empty.count(), empty.cells().len()), (3, 0, 0));
    let absent = tables.rows(TableSection::new(9, 98)).expect_err("a section the file does not hold");
    assert!(absent.message.contains("section (owner 9, kind 98)"), "{}", absent.message);
    // every section is in the index, sorted by its address: two pin bodies of three sections each, nine of rows
    assert_eq!(tables.sections().len(), 2 * 3 + 9);
    assert!(tables.sections().windows(2).all(|pair| pair[0] < pair[1]));
}

/// The offsets of the sections of a table, read from its index.
struct SectionOffsets;

impl SectionOffsets {
    /// Each section with the offset and the length in bytes of its rows.
    fn of(bytes: &[u8]) -> Vec<(TableSection, usize, usize)> {
        let word = |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as usize;
        (0..word(8))
            .map(|k| {
                let at = 4 * (TableFormat::HEADER_WORDS + k * TableFormat::INDEX_WORDS);
                (TableSection::new(word(at) as u32, word(at + 4) as u32), word(at + 16), word(at + 24))
            })
            .collect()
    }
}

#[test]
fn a_short_or_foreign_table_is_a_fault_that_names_the_section() {
    // FS-P4 AC 4: a file cut at the start or inside the rows of any section still opens, and reading that section is
    // a fault naming it and the offset its rows start at; no row is read past the end and none is made up
    let bytes = WrittenTable::bytes();
    for (section, offset, length) in SectionOffsets::of(&bytes).into_iter().filter(|(_, _, length)| *length > 0) {
        for cut in [offset, offset + length - 1] {
            let short = &bytes[..cut];
            let tables = LibraryTables::open(short).unwrap_or_else(|f| panic!("cut at {cut}: {}", f.message));
            let fault = tables.rows(section).expect_err("a section past the end of the file");
            assert!(fault.message.contains(&section.to_string()) && fault.message.contains(&format!("at offset {offset}")), "cut at {cut}: {}", fault.message);
            if section.kind() == TableSection::PINS {
                assert!(tables.pins(section.owner()).is_err(), "the pins of a short file");
            }
        }
    }
    // a file cut inside its header, its index or its byte area does not open, and the fault names what it cut
    let area = 4 * (TableFormat::HEADER_WORDS + SectionOffsets::of(&bytes).len() * TableFormat::INDEX_WORDS);
    for (cut, what) in [(0, "header at offset 0"), (6, "version"), (10, "section count"), (20, "index entry 0"), (area - 2, "index entry"), (area + 2, "byte area's length"), (area + 9, "byte area at offset")] {
        let fault = LibraryTables::open(&bytes[..cut]).expect_err("a file cut short");
        assert!(fault.message.contains(what) && fault.message.contains("offset"), "cut at {cut}: {}", fault.message);
    }
    // a foreign magic or version
    let mut foreign = bytes.clone();
    foreign[0] = b'X';
    let fault = LibraryTables::open(&foreign).expect_err("a foreign magic");
    assert!(fault.message.contains("header at offset 0") && fault.message.contains("PIPT"), "{}", fault.message);
    let mut later = bytes.clone();
    later[4..8].copy_from_slice(&(TableFormat::VERSION + 1).to_le_bytes());
    let fault = LibraryTables::open(&later).expect_err("another version");
    assert!(fault.message.contains("at offset 4") && fault.message.contains(&format!("version {}", TableFormat::VERSION + 1)), "{}", fault.message);
}

#[test]
fn the_same_sections_written_twice_are_the_same_bytes() {
    // design.md §6.2: the bytes depend on the sections, not on the writer's run: twice the same calls, and the rows of
    // the sections added in the other order, give the same file
    let once = WrittenTable::bytes();
    assert_eq!(WrittenTable::bytes(), once);
    assert_eq!(WrittenTable::writer((1..=8).rev()).finish(), once, "sections added in the other order");
    assert_eq!(&once[..4], b"PIPT");
    assert_eq!(once.len() % 4, 0, "every part of the file is whole words");
}

// FS-P4 AC 4: a unit reads each run table as rows of the width its loops take; a section of rows of another width, or
// one the file does not hold, is a fault that names the section, never rows cut to the width.
#[test]
fn a_run_table_of_another_width_is_a_fault_that_names_it() {
    let owner = TableSection::unit_owner(0);
    let kind = TableSection::run(TableSection::EVENTS, 0);
    let mut writer = TableWriter::new();
    writer.rows(TableSection::new(owner, kind), 3, vec![1, 2, 3, 4, 5, 6]);
    let bytes = writer.finish();
    let tables = LibraryTables::open(&bytes).unwrap_or_else(|fault| panic!("{}", fault.message));
    let rows = UnitRows::read(&tables, owner, &[kind], &[3]).unwrap_or_else(|fault| panic!("{}", fault.message));
    assert_eq!(rows.table(0).cells(), [1, 2, 3, 4, 5, 6]);
    let wider = UnitRows::read(&tables, owner, &[kind], &[4]).expect_err("rows of 3 words read as 4");
    assert!(wider.message.contains(&TableSection::new(owner, kind).to_string()) && wider.message.contains("3 words") && wider.message.contains("reads 4"), "{}", wider.message);
    let absent = UnitRows::read(&tables, owner, &[TableSection::run(TableSection::EVENTS, 1)], &[3]).expect_err("no such section");
    assert!(absent.message.contains(&TableSection::new(owner, TableSection::run(TableSection::EVENTS, 1)).to_string()), "{}", absent.message);
}
