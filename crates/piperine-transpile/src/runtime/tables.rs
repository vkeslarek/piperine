//! The table file of a device library (`tables.bin`, design.md §6.2): the rows of a design that grow with it, kept
//! out of the Rust source and read here and in `runtime/shape_table.rs` by safe code. Little-endian, every word a `u32`:
//!
//! ```text
//! header     magic "PIPT", format version, section count
//! index      per section: owner, kind, row width, row count, offset (low word, high word), length in bytes
//! byte area  its length in bytes, then length-prefixed runs (names, origins, units, initial values), padded to 4
//! rows       the cells of each section, row after row
//! ```
//!
//! A section is addressed by its owner (a body or a unit ordinal) and its kind, never by an offset in the source, so
//! the source does not change when a count does. A short file, a foreign magic or version, an unknown section, a cell
//! past a row or a reference past the byte area is a `Fault` naming the section and the offset; there is no default row.

use piperine_abi::device::Fault;
use piperine_abi::raw::{List, ShapeField, ShapeLayout, Str, status};
use piperine_abi::shape::builder::ShapeBuilder;
use piperine_abi::shape::specification::{DiscretePinSpecification, Linkage};

/// The words of the format the writer and the readers share.
#[derive(Debug)]
pub struct TableFormat;

impl TableFormat {
    /// The first four bytes of a table file.
    pub const MAGIC: [u8; 4] = *b"PIPT";
    /// The version of the format this runtime reads.
    pub const VERSION: u32 = 1;
    /// The words of the header: magic, version, section count.
    pub const HEADER_WORDS: usize = 3;
    /// The words of an index entry: owner, kind, width, rows, offset low, offset high, length.
    pub const INDEX_WORDS: usize = 7;
    /// The reference that names no run of the byte area (a pin without an initial value).
    pub const ABSENT: u32 = u32::MAX;
}

/// The address of a section: its owner (a body or a unit ordinal) and its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TableSection {
    owner: u32,
    kind: u32,
}

impl TableSection {
    /// The discrete pins of a body, one [`PinRow`] each.
    pub const PINS: u32 = 1;
    /// The layouts the pins of a body name: size, align, first field, field count.
    pub const LAYOUTS: u32 = 2;
    /// The fields of those layouts: name, leaf, offset, count.
    pub const FIELDS: u32 = 3;

    /// The rows of a run of definitions of a fused unit (`DEFINITIONS<k>`), one per member: the places it reads, then
    /// the place it writes. A run's section is of the kind `TableSection::run(DEFINITIONS, k)`.
    pub const DEFINITIONS: u32 = 4;
    /// The rows of a run of event heads of a fused unit (`EVENTS<k>`), as `DEFINITIONS`.
    pub const EVENTS: u32 = 5;
    /// The rows of a run of member reactions of a fused unit (`REACTIONS<k>`): the ordinal, the trigger byte, the
    /// places read, then where each statement goes.
    pub const REACTIONS: u32 = 6;
    /// The guards of a run of definitions in the tracked form (`GUARDS<k>`), one per row of `DEFINITIONS<k>`: the
    /// range of its write, then the range of each read.
    pub const GUARDS: u32 = 7;

    /// The place of each cell a fused unit's `evaluate` reads, but the pin `replay`: one word per row.
    pub const EVALUATE_READS: u32 = 8;
    /// The place of each cell a fused unit's `evaluate` writes: one word per row.
    pub const EVALUATE_WRITES: u32 = 9;
    /// The place of each cell a fused unit's `events` reads: one word per row.
    pub const EVENTS_READS: u32 = 10;
    /// The place of each cell a fused unit's `react` reads: one word per row.
    pub const REACT_READS: u32 = 11;
    /// The blocks of a fused unit whose initial write it marks (`BlockPlace`).
    pub const BLOCKS: u32 = 12;
    /// The `changed` bytes of the slots of a fused unit (`ChangePlace`).
    pub const CHANGES: u32 = 13;
    /// The trigger byte of each member reaction of a fused unit, with its run of `FIRED` (`TriggerPlace`).
    pub const TRIGGERS: u32 = 14;
    /// The fired bytes the triggers of a fused unit read, one word per row.
    pub const FIRED: u32 = 15;
    /// The register slots of a fused unit (`RegisterSlot`).
    pub const SLOTS: u32 = 16;
    /// The register slots a member reads the `PREVIOUS` of (`RegisterSlot`).
    pub const PREVIOUS_SLOTS: u32 = 17;
    /// The ranges the tracked form of a fused unit compares (`TrackedRange`).
    pub const TRACKED_RANGES: u32 = 18;
    /// The tracked ranges a definition writes, one word per row.
    pub const WRITTEN_RANGES: u32 = 19;
    /// What a later pass of a closed domain moves: one row (`LaterPlaces`).
    pub const LATER: u32 = 20;
    /// The `CHANGED` byte of each boundary input of a closed domain, one word per row.
    pub const LATER_INPUTS: u32 = 21;
    /// Each boundary output of a closed domain (`OutputPlace`).
    pub const LATER_OUTPUTS: u32 = 22;

    /// The rows that build the shape of a body or a unit (`runtime/shape_table.rs`), one word each.
    pub const SHAPE: u32 = 23;

    /// The kind of the section of the `index`-th run of `kind` (`DEFINITIONS`, `EVENTS`, `REACTIONS` or `GUARDS`):
    /// the kind in the high byte, the run's index below it.
    pub const fn run(kind: u32, index: u32) -> u32 {
        (kind << 24) | index
    }

    /// The owners at and past this are fused units: unit `k` is `UNIT + k`; every owner below is a body's index.
    pub const UNIT: u32 = 1 << 31;

    /// The owner of fused unit `k`.
    pub const fn unit_owner(k: u32) -> u32 {
        TableSection::UNIT + k
    }

    /// The section of `kind` owned by `owner`.
    pub const fn new(owner: u32, kind: u32) -> TableSection {
        TableSection { owner, kind }
    }

    /// The body or unit ordinal that owns the section.
    pub const fn owner(&self) -> u32 {
        self.owner
    }

    /// What the section holds.
    pub const fn kind(&self) -> u32 {
        self.kind
    }
}

impl std::fmt::Display for TableSection {
    /// `section (owner 3, kind 1)`: how a fault names it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "section (owner {}, kind {})", self.owner, self.kind)
    }
}

/// One entry of the index: where a section's rows are.
#[derive(Clone, Copy, Debug)]
struct IndexEntry {
    section: TableSection,
    width: u32,
    rows: u32,
    offset: u64,
    length: u32,
}

/// The table file of a library, its header and index checked.
#[derive(Debug)]
pub struct LibraryTables<'a> {
    bytes: &'a [u8],
    entries: Vec<IndexEntry>,
    /// The byte area's runs, after its length word.
    area: &'a [u8],
    /// The offset of the byte area's first run in the file.
    area_at: usize,
}

impl<'a> LibraryTables<'a> {
    /// The tables of `bytes`: the header names this format and version, the index and the byte area are inside the
    /// file. A section's own rows are checked when it is read.
    pub fn open(bytes: &'a [u8]) -> Result<LibraryTables<'a>, Fault> {
        if bytes.len() < 4 || bytes[..4] != TableFormat::MAGIC {
            return Err(LibraryTables::fault(format!("the table file's header at offset 0 is not `PIPT` ({} bytes)", bytes.len())));
        }
        let version = LibraryTables::word(bytes, 4, "the header's version")?;
        if version != TableFormat::VERSION {
            return Err(LibraryTables::fault(format!("the table file's header at offset 4 names format version {version}; this library reads {}", TableFormat::VERSION)));
        }
        let count = LibraryTables::word(bytes, 8, "the header's section count")? as usize;
        let mut entries = Vec::new();
        for ordinal in 0..count {
            entries.push(LibraryTables::entry(bytes, ordinal)?);
        }
        let area_length_at = 4 * (TableFormat::HEADER_WORDS + count * TableFormat::INDEX_WORDS);
        let area_length = LibraryTables::word(bytes, area_length_at, "the byte area's length")? as usize;
        let area_at = area_length_at + 4;
        let area = bytes.get(area_at..area_at + area_length).ok_or_else(|| LibraryTables::short(bytes, "the byte area", area_at, area_length))?;
        Ok(LibraryTables { bytes, entries, area, area_at })
    }

    /// The index entry `ordinal`, read where the index holds it.
    fn entry(bytes: &[u8], ordinal: usize) -> Result<IndexEntry, Fault> {
        let at = 4 * (TableFormat::HEADER_WORDS + ordinal * TableFormat::INDEX_WORDS);
        let mut words = [0u32; TableFormat::INDEX_WORDS];
        for (k, word) in words.iter_mut().enumerate() {
            *word = LibraryTables::word(bytes, at + 4 * k, &format!("index entry {ordinal}"))?;
        }
        let [owner, kind, width, rows, low, high, length] = words;
        Ok(IndexEntry { section: TableSection::new(owner, kind), width, rows, offset: u64::from(low) | (u64::from(high) << 32), length })
    }

    /// The little-endian word at `at`, or a fault naming `what` and the offset.
    fn word(bytes: &[u8], at: usize, what: &str) -> Result<u32, Fault> {
        let word = bytes.get(at..at + 4).ok_or_else(|| LibraryTables::short(bytes, what, at, 4))?;
        Ok(u32::from_le_bytes([word[0], word[1], word[2], word[3]]))
    }

    /// The fault of a read past the end of the file.
    fn short(bytes: &[u8], what: &str, at: usize, length: usize) -> Fault {
        LibraryTables::fault(format!("the table file is short: {what} at offset {at} needs {length} bytes, the file holds {}", bytes.len()))
    }

    /// A fault of the table file.
    fn fault(message: String) -> Fault {
        Fault::new(status::FAULT, message)
    }

    /// The sections the index holds, in its order.
    pub fn sections(&self) -> Vec<TableSection> {
        self.entries.iter().map(|entry| entry.section).collect()
    }

    /// The rows of `section`, decoded once into words.
    pub fn rows(&self, section: TableSection) -> Result<RowTable, Fault> {
        let entry = self.entries.iter().find(|entry| entry.section == section).ok_or_else(|| LibraryTables::fault(format!("the table file holds no {section}")))?;
        let words = u64::from(entry.width) * u64::from(entry.rows);
        if u64::from(entry.length) != 4 * words {
            return Err(LibraryTables::fault(format!("the {section} at offset {} holds {} bytes for {} rows of {} words", entry.offset, entry.length, entry.rows, entry.width)));
        }
        let at = usize::try_from(entry.offset).map_err(|_| LibraryTables::fault(format!("the {section} starts at offset {}, past the address space", entry.offset)))?;
        let length = entry.length as usize;
        let cells = self.bytes.get(at..at + length).ok_or_else(|| LibraryTables::short(self.bytes, &section.to_string(), at, length))?;
        let cells = cells.chunks_exact(4).map(|word| u32::from_le_bytes([word[0], word[1], word[2], word[3]])).collect();
        Ok(RowTable { section, offset: at, width: entry.width as usize, cells })
    }

    /// The run of the byte area that `reference` names, for a cell at `cell` of `section`.
    pub fn bytes_at(&self, reference: u32, section: TableSection, cell: usize) -> Result<&'a [u8], Fault> {
        let at = reference as usize;
        let past = || LibraryTables::fault(format!("the {section} at offset {cell} names byte run {reference}, past the byte area of {} bytes at offset {}", self.area.len(), self.area_at));
        let length = self.area.get(at..at + 4).ok_or_else(past)?;
        let length = u32::from_le_bytes([length[0], length[1], length[2], length[3]]) as usize;
        self.area.get(at + 4..at + 4 + length).ok_or_else(past)
    }

    /// The text of the byte area's run `reference` names, for a cell at `cell` of `section`.
    pub fn text_at(&self, reference: u32, section: TableSection, cell: usize) -> Result<&'a str, Fault> {
        let run = self.bytes_at(reference, section, cell)?;
        std::str::from_utf8(run).map_err(|_| LibraryTables::fault(format!("the {section} at offset {cell} names byte run {reference}, which is not UTF-8")))
    }

    /// The discrete pins of the body `owner`, their layouts and their texts resolved.
    pub fn pins(&self, owner: u32) -> Result<PinRows<'a>, Fault> {
        PinRows::read(self, owner)
    }
}

/// The rows of one section, decoded into words: what a kernel takes as `&[u32]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowTable {
    section: TableSection,
    /// The offset of the section's first cell in the file.
    offset: usize,
    width: usize,
    cells: Vec<u32>,
}

impl RowTable {
    /// The section the rows are of.
    pub fn section(&self) -> TableSection {
        self.section
    }

    /// The words of a row.
    pub fn width(&self) -> usize {
        self.width
    }

    /// How many rows the section holds.
    pub fn count(&self) -> usize {
        if self.width == 0 { 0 } else { self.cells.len() / self.width }
    }

    /// Every cell, row after row.
    pub fn cells(&self) -> &[u32] {
        &self.cells
    }

    /// Row `index`, or a fault naming the section and the offset the row would start at.
    pub fn row(&self, index: usize) -> Result<&[u32], Fault> {
        let start = index * self.width;
        self.cells.get(start..start + self.width).filter(|_| index < self.count()).ok_or_else(|| {
            LibraryTables::fault(format!("row {index} of the {section} at offset {} is past its {} rows", self.offset + 4 * start, self.count(), section = self.section))
        })
    }

    /// The rows, in order, each `width` words: what a kernel takes as `row_`.
    pub fn rows(&self) -> std::slice::ChunksExact<'_, u32> {
        self.cells.chunks_exact(self.width.max(1))
    }

    /// The cell `column` of row `index`, or a fault naming the section and the offset.
    pub fn cell(&self, index: usize, column: usize) -> Result<u32, Fault> {
        let row = self.row(index)?;
        row.get(column).copied().ok_or_else(|| {
            LibraryTables::fault(format!("cell {column} of row {index} of the {section} at offset {} is past its {} words", self.cell_offset(index, column), self.width, section = self.section))
        })
    }

    /// The offset in the file of cell `column` of row `index`.
    pub fn cell_offset(&self, index: usize, column: usize) -> usize {
        self.offset + 4 * (index * self.width + column)
    }
}

/// The run tables of a fused unit, read once from the table file: each the rows of one section the unit owns, at the
/// position the unit's source names it by.
#[derive(Debug)]
pub struct UnitRows {
    tables: Vec<RowTable>,
}

impl UnitRows {
    /// The sections of kinds `kinds` owned by `owner`, in that order, the rows of each `widths` words wide (what the
    /// unit's loops take them as); a section the file does not hold, holds short, or holds as rows of another width is
    /// the fault that names it.
    pub fn read(tables: &LibraryTables<'_>, owner: u32, kinds: &[u32], widths: &[u32]) -> Result<UnitRows, Fault> {
        if kinds.len() != widths.len() {
            return Err(LibraryTables::fault(format!("a unit of owner {owner} names {} sections and {} widths", kinds.len(), widths.len())));
        }
        let mut read = Vec::with_capacity(kinds.len());
        for (kind, width) in kinds.iter().zip(widths) {
            let rows = tables.rows(TableSection::new(owner, *kind))?;
            if rows.width() != *width as usize {
                return Err(LibraryTables::fault(format!("the {} holds rows of {} words where the unit reads {width}", rows.section(), rows.width())));
            }
            read.push(rows);
        }
        Ok(UnitRows { tables: read })
    }

    /// The table at `position`. The unit's source names only the positions it read, so a position past them is a
    /// printing defect.
    pub fn table(&self, position: usize) -> &RowTable {
        &self.tables[position]
    }
}

/// The words of a pin row, in order.
#[derive(Debug)]
pub struct PinRow;

impl PinRow {
    /// The byte-area reference of the pin's name.
    pub const NAME: usize = 0;
    /// The byte-area reference of its origin.
    pub const ORIGIN: usize = 1;
    /// The byte-area reference of its unit.
    pub const UNIT: usize = 2;
    /// The row of its layout in the body's layouts.
    pub const LAYOUT: usize = 3;
    /// The `linkage_kind::*` value of its linkage.
    pub const LINKAGE: usize = 4;
    /// The port position of its linkage.
    pub const PORT: usize = 5;
    /// 1 when the linkage is optional.
    pub const OPTIONAL: usize = 6;
    /// The `discrete_pin_flag::*` bits.
    pub const FLAGS: usize = 7;
    /// The byte-area reference of its initial value, or [`TableFormat::ABSENT`].
    pub const INITIAL_VALUE: usize = 8;
    /// 1 when the pin is an array.
    pub const ARRAY: usize = 9;
    /// The low word of its element count.
    pub const COUNT_LOW: usize = 10;
    /// The high word of its element count.
    pub const COUNT_HIGH: usize = 11;
    /// The words of a row.
    pub const WIDTH: usize = 12;
    /// The words of a layout row: size, align, first field, field count.
    pub const LAYOUT_WIDTH: usize = 4;
    /// The words of a field row: name, leaf, offset, count.
    pub const FIELD_WIDTH: usize = 4;
}

/// One decoded discrete pin, its texts and initial value borrowed from the file.
#[derive(Clone, Debug)]
struct DecodedPin<'a> {
    name: &'a str,
    origin: &'a str,
    unit: &'a str,
    layout: usize,
    linkage: Linkage,
    flags: u32,
    initial_value: Option<&'a [u8]>,
    element_count: Option<u64>,
}

/// One decoded layout: its size, its alignment and its fields.
#[derive(Clone, Debug)]
struct DecodedLayout<'a> {
    size: u32,
    align: u32,
    fields: Vec<ShapeField<'a>>,
}

/// The discrete pins of a body as the table holds them: what its `shape()` declares.
#[derive(Clone, Debug)]
pub struct PinRows<'a> {
    pins: Vec<DecodedPin<'a>>,
    layouts: Vec<DecodedLayout<'a>>,
}

impl<'a> PinRows<'a> {
    /// The pins of `owner`: its pin, layout and field sections read and every reference checked.
    fn read(tables: &LibraryTables<'a>, owner: u32) -> Result<PinRows<'a>, Fault> {
        let layouts = PinRows::layouts(tables, owner)?;
        let rows = tables.rows(TableSection::new(owner, TableSection::PINS))?;
        PinRows::width(&rows, PinRow::WIDTH)?;
        let mut pins = Vec::with_capacity(rows.count());
        for index in 0..rows.count() {
            pins.push(PinRows::pin(tables, &rows, index, layouts.len())?);
        }
        Ok(PinRows { pins, layouts })
    }

    /// A section whose rows are not `width` words wide is a fault naming it.
    fn width(rows: &RowTable, width: usize) -> Result<(), Fault> {
        if rows.width() == width || rows.count() == 0 {
            return Ok(());
        }
        Err(LibraryTables::fault(format!("the {} at offset {} has rows of {} words; it is read as rows of {width}", rows.section(), rows.cell_offset(0, 0), rows.width())))
    }

    /// Row `index` of the pin section.
    fn pin(tables: &LibraryTables<'a>, rows: &RowTable, index: usize, layouts: usize) -> Result<DecodedPin<'a>, Fault> {
        let cell = |column: usize| rows.cell(index, column);
        let text = |column: usize| tables.text_at(rows.cell(index, column)?, rows.section(), rows.cell_offset(index, column));
        let layout = cell(PinRow::LAYOUT)? as usize;
        if layout >= layouts {
            return Err(LibraryTables::fault(format!("the {} at offset {} names layout {layout} of {layouts}", rows.section(), rows.cell_offset(index, PinRow::LAYOUT))));
        }
        let linkage = PinRows::linkage(cell(PinRow::LINKAGE)?, cell(PinRow::PORT)?, cell(PinRow::OPTIONAL)? == 1)
            .ok_or_else(|| LibraryTables::fault(format!("the {} at offset {} names no linkage kind", rows.section(), rows.cell_offset(index, PinRow::LINKAGE))))?;
        let initial = cell(PinRow::INITIAL_VALUE)?;
        let initial_value = if initial == TableFormat::ABSENT { None } else { Some(tables.bytes_at(initial, rows.section(), rows.cell_offset(index, PinRow::INITIAL_VALUE))?) };
        let element_count = (cell(PinRow::ARRAY)? == 1).then_some(u64::from(cell(PinRow::COUNT_LOW)?) | (u64::from(cell(PinRow::COUNT_HIGH)?) << 32));
        Ok(DecodedPin { name: text(PinRow::NAME)?, origin: text(PinRow::ORIGIN)?, unit: text(PinRow::UNIT)?, layout, linkage, flags: cell(PinRow::FLAGS)?, initial_value, element_count })
    }

    /// The linkage of `kind` (a `linkage_kind::*` value), at `port` when it is a port; `None` for a kind the contract
    /// does not have.
    pub(super) fn linkage(kind: u32, port: u32, optional: bool) -> Option<Linkage> {
        let made = match kind {
            1 => Linkage::private(),
            2 => Linkage::port(port),
            3 => Linkage::parameter(),
            4 => Linkage::temperature(),
            5 => Linkage::temperature_given(),
            6 => Linkage::resolution(),
            7 => Linkage::analysis_dc(),
            8 => Linkage::analysis_transient(),
            9 => Linkage::analysis_ac(),
            10 => Linkage::analysis_noise(),
            11 => Linkage::start(),
            12 => Linkage::settle(),
            13 => Linkage::session_parameter(),
            14 => Linkage::analysis_dc_sweep(),
            _ => return None,
        };
        Some(if optional { made.optional() } else { made })
    }

    /// The layouts of `owner`, each with its fields.
    fn layouts(tables: &LibraryTables<'a>, owner: u32) -> Result<Vec<DecodedLayout<'a>>, Fault> {
        let rows = tables.rows(TableSection::new(owner, TableSection::LAYOUTS))?;
        let fields = tables.rows(TableSection::new(owner, TableSection::FIELDS))?;
        PinRows::width(&rows, PinRow::LAYOUT_WIDTH)?;
        PinRows::width(&fields, PinRow::FIELD_WIDTH)?;
        let mut layouts = Vec::with_capacity(rows.count());
        for index in 0..rows.count() {
            let (first, count) = (rows.cell(index, 2)? as usize, rows.cell(index, 3)? as usize);
            let mut decoded = Vec::with_capacity(count);
            for field in first..first + count {
                let name = tables.text_at(fields.cell(field, 0)?, fields.section(), fields.cell_offset(field, 0))?;
                decoded.push(ShapeField { name: Str::from_str(name), leaf: fields.cell(field, 1)?, offset: fields.cell(field, 2)?, count: fields.cell(field, 3)? });
            }
            layouts.push(DecodedLayout { size: rows.cell(index, 0)?, align: rows.cell(index, 1)?, fields: decoded });
        }
        Ok(layouts)
    }

    /// How many pins the body declares.
    pub fn count(&self) -> usize {
        self.pins.len()
    }

    /// Hands `visit` each pin's specification, in the order of the rows.
    pub fn visit(&self, visit: &mut dyn FnMut(DiscretePinSpecification<'_>)) {
        for pin in &self.pins {
            let layout = &self.layouts[pin.layout];
            let shape = ShapeLayout { size: layout.size, align: layout.align, fields: List::from_slice(&layout.fields) };
            visit(DiscretePinSpecification {
                name: pin.name,
                origin: pin.origin,
                unit: pin.unit,
                layout: &shape,
                linkage: pin.linkage,
                flags: pin.flags,
                initial_value: pin.initial_value,
                element_count: pin.element_count,
            });
        }
    }

    /// Declares every pin into `shape`, in the order of the rows: the discrete pin indices are the rows'.
    pub fn declare(&self, shape: &mut ShapeBuilder) {
        self.visit(&mut |pin| {
            shape.discrete_pin(pin);
        });
    }
}
