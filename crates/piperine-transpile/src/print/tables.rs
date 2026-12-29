//! `TableWriter`: the table file of a design (`tables.bin`, design.md §6.2), written beside its Rust source. The
//! format is the runtime's (`runtime/tables.rs`, `TableFormat`): sections addressed by owner and kind, one byte area
//! of length-prefixed runs, rows of `u32`, little-endian. Sections are written in the order of their address and a
//! run of the byte area is written once, where it was first asked for: the same calls give the same bytes.

use std::collections::{BTreeMap, HashMap};

use piperine_abi::raw::{ShapeField, ShapeLayout};
use piperine_abi::shape::builder::{AuthoredPin, ShapeBuilder};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, DiscretePinSpecification, FunctionSpecification, Linkage, Read, ReactionSpecification, TypedRead,
};

use crate::runtime::shape_table::ShapeRecord;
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

    /// Writes the shape `builder` holds, owned by `owner`: its discrete pins, when it has any, as the pin, layout and
    /// field sections, and every row as a record of its shape section (`ShapeRows`).
    pub fn shape(&mut self, owner: u32, builder: &ShapeBuilder) {
        let pins = builder.tables().discrete_pins;
        if !pins.is_empty() {
            self.pins(owner, &pins);
        }
        let cells = ShapeRows { writer: self, cells: Vec::new() }.of(builder);
        self.rows(TableSection::new(owner, TableSection::SHAPE), 1, cells);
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

/// The words of one shape section (`runtime/shape_table.rs` reads them), their texts put in the byte area of `writer`.
struct ShapeRows<'w> {
    writer: &'w mut TableWriter,
    cells: Vec<u32>,
}

impl ShapeRows<'_> {
    /// Every row of `builder`: the continuous and event pins in the order the plan made them, the discrete pins as one
    /// record, then each table in its order. A pin's index is its row in its own table, so declaring the discrete pins
    /// apart from the others gives every pin the index it had.
    fn of(mut self, builder: &ShapeBuilder) -> Vec<u32> {
        for pin in builder.pins() {
            match pin {
                AuthoredPin::Continuous(_, pin) => self.continuous_pin(&pin),
                AuthoredPin::Event(_, pin) => {
                    self.named(ShapeRecord::EVENT_PIN, pin.name, pin.origin);
                    self.linkage(pin.linkage);
                }
                AuthoredPin::Discrete(..) => {}
            }
        }
        if !builder.tables().discrete_pins.is_empty() {
            self.cells.push(ShapeRecord::DISCRETE_PINS);
        }
        for term in builder.terms() {
            self.named(ShapeRecord::TERM, term.name, term.origin);
            let tolerances = [term.state_tolerance, term.maximum_delay, term.compaction_relative_tolerance, term.compaction_absolute_tolerance];
            self.cells.extend([term.operator.value(), term.positive.value(), term.negative.value()]);
            self.cells.extend(tolerances.map(|source| source.value()));
            self.cells.push(term.interpolation.value());
        }
        for limit in builder.limits() {
            self.named(ShapeRecord::LIMIT, limit.name, limit.origin);
        }
        for source in builder.small_signal_sources() {
            self.named(ShapeRecord::SMALL_SIGNAL_SOURCE, source.name, source.origin);
            self.cells.push(source.kind.value());
        }
        for crossing in builder.crossings() {
            self.named(ShapeRecord::CROSSING, crossing.name, crossing.origin);
            self.cells.extend([crossing.event_pin.position(), crossing.time_tolerance.value(), crossing.value_tolerance.value()]);
        }
        for variable in builder.operating_point_variables() {
            self.named(ShapeRecord::OPERATING_POINT_VARIABLE, variable.name, variable.origin);
            self.layout(variable.layout);
        }
        for trace in builder.traces() {
            self.named(ShapeRecord::TRACE, trace.name, trace.origin);
            self.layout(trace.layout);
        }
        for function in builder.functions() {
            self.function(&function);
        }
        for reaction in builder.reactions() {
            self.reaction(&reaction);
        }
        self.cells
    }

    /// The opcode, name and origin that open a record.
    fn named(&mut self, record: u32, name: &str, origin: &str) {
        let (name, origin) = (self.writer.text(name), self.writer.text(origin));
        self.cells.extend([record, name, origin]);
    }

    /// A number of 64 bits, low word first.
    fn long(&mut self, value: u64) {
        self.cells.extend([value as u32, (value >> 32) as u32]);
    }

    /// How many of a list follow.
    fn count(&mut self, count: usize) {
        self.cells.push(count as u32);
    }

    /// A linkage: kind, port position, optional.
    fn linkage(&mut self, linkage: Linkage) {
        self.cells.extend([linkage.kind().value(), linkage.port_position(), u32::from(linkage.is_optional())]);
    }

    /// A continuous pin, with the settings the plan gave it.
    fn continuous_pin(&mut self, pin: &ContinuousPinSpecification<'_>) {
        self.named(ShapeRecord::CONTINUOUS_PIN, pin.name, pin.origin);
        let unit = self.writer.text(pin.unit);
        self.cells.push(unit);
        self.linkage(pin.linkage);
        let settings = [pin.hold_potential, pin.potential_tolerance, pin.flow_tolerance];
        self.cells.push(settings.iter().enumerate().map(|(at, setting)| u32::from(setting.is_some()) << at).sum());
        for value in settings.into_iter().flatten() {
            self.long(value.to_bits());
        }
    }

    /// A layout: size, alignment, then its fields.
    fn layout(&mut self, layout: &ShapeLayout<'_>) {
        self.cells.extend([layout.size, layout.align]);
        self.count(layout.fields.len());
        for field in layout.fields.iter() {
            let name = self.writer.text(field.name.as_str());
            self.cells.extend([name, field.leaf, field.offset, field.count]);
        }
    }

    /// A read: aspect, index, element.
    fn read(&mut self, read: Read) {
        self.cells.extend([read.aspect().value(), read.index()]);
        self.long(read.element_number());
    }

    /// The reads of a function or reaction, each with its byte length.
    fn reads(&mut self, reads: &[TypedRead]) {
        self.count(reads.len());
        for typed in reads {
            self.read(typed.read);
            self.cells.push(typed.byte_length);
        }
    }

    /// A function: what it reads, writes and declares.
    fn function(&mut self, function: &FunctionSpecification<'_>) {
        self.named(ShapeRecord::FUNCTION, function.name, function.origin);
        self.cells.push(u32::from(function.owns_limit_correction));
        self.reads(&function.reads);
        self.count(function.writes.len());
        for typed in &function.writes {
            self.cells.extend([typed.write.aspect().value(), typed.write.index(), typed.byte_length]);
        }
        self.count(function.partials.len());
        for partial in &function.partials {
            self.cells.extend([partial.write.position(), partial.write_offset, partial.read.position(), partial.read_offset]);
        }
    }

    /// A reaction: what triggers it, its reads and its commit sites.
    fn reaction(&mut self, reaction: &ReactionSpecification<'_>) {
        self.named(ShapeRecord::REACTION, reaction.name, reaction.origin);
        self.cells.push(u32::from(reaction.irreversible));
        self.count(reaction.triggering_events.len());
        for event in &reaction.triggering_events {
            self.cells.push(event.position());
        }
        self.reads(&reaction.reads);
        self.count(reaction.commit_sites.len());
        for site in &reaction.commit_sites {
            self.cells.extend([site.target.aspect().value(), site.target.index(), site.offset, site.length, u32::from(site.replaces_pending)]);
            self.cells.push(site.minimum_delay.value());
        }
    }
}
