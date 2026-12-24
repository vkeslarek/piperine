//! `TableWriter`: the table file of a design (`tables.bin`, design.md §6.2), written beside its Rust source. The
//! format is the runtime's (`runtime/tables.rs`, `TableFormat`): sections addressed by owner and kind, one byte area
//! of length-prefixed runs, rows of `u32`, little-endian. Sections are written in the order of their address and a
//! run of the byte area is written once, where it was first asked for: the same calls give the same bytes.

use std::collections::{BTreeMap, HashMap};

use piperine_abi::raw::{ShapeField, ShapeLayout};
use piperine_abi::shape::builder::ShapeBuilder;
use piperine_abi::shape::specification::DiscretePinSpecification;

use crate::runtime::tables::{PinRow, TableFormat, TableSection};

/// The rows of one section: its row width and its cells, row after row.
#[derive(Clone, Debug, PartialEq, Eq)]
struct WrittenSection {
    width: u32,
    cells: Vec<u32>,
}

/// A layout as the table holds it: size, align, and each field's name, leaf, offset and count.
type LayoutKey = (u32, u32, Vec<(String, u32, u32, u32)>);

/// The rows of one section, as a printer hands them to the table file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionRows {
    /// Where the rows go.
    pub section: TableSection,
    /// The words of a row.
    pub width: u32,
    /// The rows, one after the other.
    pub cells: Vec<u32>,
}

/// The table file of a design, built section by section.
#[derive(Debug, Default)]
pub struct TableWriter {
    sections: BTreeMap<TableSection, WrittenSection>,
    /// The byte area: length-prefixed runs, each written once.
    area: Vec<u8>,
    /// Where each run already written starts in the byte area; only looked up, never iterated.
    runs: HashMap<Vec<u8>, u32>,
}

impl TableWriter {
    /// A table with no section.
    pub fn new() -> TableWriter {
        TableWriter::default()
    }

    /// How many sections the table holds.
    pub fn section_count(&self) -> usize {
        self.sections.len()
    }

    /// The reference of `run` in the byte area, written there the first time it is asked for.
    pub fn bytes(&mut self, run: &[u8]) -> u32 {
        if let Some(&at) = self.runs.get(run) {
            return at;
        }
        let at = self.area.len() as u32;
        self.area.extend_from_slice(&(run.len() as u32).to_le_bytes());
        self.area.extend_from_slice(run);
        self.runs.insert(run.to_vec(), at);
        at
    }

    /// The reference of `text` in the byte area.
    pub fn text(&mut self, text: &str) -> u32 {
        self.bytes(text.as_bytes())
    }

    /// Writes `section` as rows of `width` words; `cells` holds whole rows, row after row. A section written again
    /// replaces the one before.
    pub fn rows(&mut self, section: TableSection, width: u32, cells: Vec<u32>) {
        debug_assert!(width == 0 && cells.is_empty() || width > 0 && cells.len() % width as usize == 0, "whole rows of {width} words");
        self.sections.insert(section, WrittenSection { width, cells });
    }

    /// Writes each of `rows` as its section.
    pub fn sections(&mut self, rows: &[SectionRows]) {
        for written in rows {
            self.rows(written.section, written.width, written.cells.clone());
        }
    }

    /// Writes the discrete pins of the body `owner`, in their order, with the layouts and fields they name.
    pub fn pins(&mut self, owner: u32, pins: &[DiscretePinSpecification<'_>]) {
        let mut layouts: Vec<LayoutKey> = Vec::new();
        let mut cells = Vec::with_capacity(pins.len() * PinRow::WIDTH);
        for pin in pins {
            let key = TableWriter::layout_key(pin.layout);
            let layout = layouts.iter().position(|known| *known == key).unwrap_or_else(|| {
                layouts.push(key);
                layouts.len() - 1
            });
            cells.extend(self.pin_row(pin, layout as u32));
        }
        self.rows(TableSection::new(owner, TableSection::PINS), PinRow::WIDTH as u32, cells);
        self.layouts(owner, &layouts);
    }

    /// Writes the discrete pins of the shape `builder` holds, owned by `owner`, when it has any: the rows the statement
    /// `ShapePrinter` prints for that shape declares.
    pub fn shape_pins(&mut self, owner: u32, builder: &ShapeBuilder) {
        let pins = builder.tables().discrete_pins;
        if !pins.is_empty() {
            self.pins(owner, &pins);
        }
    }

    /// The words of one pin row.
    fn pin_row(&mut self, pin: &DiscretePinSpecification<'_>, layout: u32) -> [u32; PinRow::WIDTH] {
        let mut row = [0u32; PinRow::WIDTH];
        row[PinRow::NAME] = self.text(pin.name);
        row[PinRow::ORIGIN] = self.text(pin.origin);
        row[PinRow::UNIT] = self.text(pin.unit);
        row[PinRow::LAYOUT] = layout;
        row[PinRow::LINKAGE] = pin.linkage.kind().value();
        row[PinRow::PORT] = pin.linkage.port_position();
        row[PinRow::OPTIONAL] = u32::from(pin.linkage.is_optional());
        row[PinRow::FLAGS] = pin.flags;
        row[PinRow::INITIAL_VALUE] = pin.initial_value.map_or(TableFormat::ABSENT, |bytes| self.bytes(bytes));
        if let Some(count) = pin.element_count {
            row[PinRow::ARRAY] = 1;
            row[PinRow::COUNT_LOW] = count as u32;
            row[PinRow::COUNT_HIGH] = (count >> 32) as u32;
        }
        row
    }

    /// A layout as the table holds it.
    fn layout_key(layout: &ShapeLayout<'_>) -> LayoutKey {
        let fields = layout.fields.iter().map(|field: &ShapeField<'_>| (field.name.as_str().to_string(), field.leaf, field.offset, field.count)).collect();
        (layout.size, layout.align, fields)
    }

    /// The layout and field sections of `owner`.
    fn layouts(&mut self, owner: u32, layouts: &[LayoutKey]) {
        let mut rows = Vec::with_capacity(layouts.len() * PinRow::LAYOUT_WIDTH);
        let mut fields = Vec::new();
        for (size, align, layout_fields) in layouts {
            rows.extend([*size, *align, (fields.len() / PinRow::FIELD_WIDTH) as u32, layout_fields.len() as u32]);
            for (name, leaf, offset, count) in layout_fields {
                fields.extend([self.text(name), *leaf, *offset, *count]);
            }
        }
        self.rows(TableSection::new(owner, TableSection::LAYOUTS), PinRow::LAYOUT_WIDTH as u32, rows);
        self.rows(TableSection::new(owner, TableSection::FIELDS), PinRow::FIELD_WIDTH as u32, fields);
    }

    /// The table file: the header, the index, the byte area padded to four bytes, then each section's rows.
    pub fn finish(&self) -> Vec<u8> {
        let mut header: Vec<u32> = vec![u32::from_le_bytes(TableFormat::MAGIC), TableFormat::VERSION, self.sections.len() as u32];
        let area_padded = self.area.len().div_ceil(4) * 4;
        let mut offset = (4 * (TableFormat::HEADER_WORDS + self.sections.len() * TableFormat::INDEX_WORDS) + 4 + area_padded) as u64;
        for (section, written) in &self.sections {
            let length = 4 * written.cells.len() as u64;
            header.extend([section.owner(), section.kind(), written.width, written.cells.len().checked_div(written.width as usize).unwrap_or(0) as u32]);
            header.extend([offset as u32, (offset >> 32) as u32, length as u32]);
            offset += length;
        }
        let mut bytes: Vec<u8> = header.iter().flat_map(|word| word.to_le_bytes()).collect();
        bytes.extend_from_slice(&(self.area.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&self.area);
        bytes.resize(bytes.len() + area_padded - self.area.len(), 0);
        for written in self.sections.values() {
            bytes.extend(written.cells.iter().flat_map(|word| word.to_le_bytes()));
        }
        bytes
    }
}
