//! `TableListing`: the table file of a design (`tables.bin`) decoded as text, a section after another: each pin of a
//! pin section with every field the shape takes, and every other section row by row. What the golden of a design's
//! tables pins (`tests/golden/<name>.tables.txt` of `piperine-transpile`), so a reader still sees each pin.

use piperine_abi::device::Fault;
use piperine_abi::shape::specification::{DiscretePinSpecification, Linkage, LinkageKind};
use piperine_transpile::runtime::tables::{TableSection, LibraryTables};

/// The decoded tables of a design as text.
#[derive(Debug)]
pub struct TableListing;

impl TableListing {
    /// The listing of `bytes`; a table the runtime cannot read is the runtime's fault.
    pub fn text(bytes: &[u8]) -> Result<String, Fault> {
        let tables = LibraryTables::open(bytes)?;
        let mut text = String::new();
        for section in tables.sections() {
            let rows = tables.rows(section)?;
            text.push_str(&format!("{section}: {} rows of {} words\n", rows.count(), rows.width()));
            match section.kind() {
                TableSection::PINS => {
                    let pins = tables.pins(section.owner())?;
                    let mut ordinal = 0;
                    pins.visit(&mut |pin| {
                        text.push_str(&TableListing::pin(ordinal, &pin));
                        ordinal += 1;
                    });
                }
                TableSection::LAYOUTS | TableSection::FIELDS => {}
                _ => {
                    for index in 0..rows.count() {
                        text.push_str(&format!("  row {index}: {:?}\n", rows.row(index)?));
                    }
                }
            }
        }
        Ok(text)
    }

    /// One pin as a line: name, origin, unit, layout with its fields, linkage, flags, initial value, element count.
    fn pin(ordinal: usize, pin: &DiscretePinSpecification<'_>) -> String {
        let fields: Vec<String> = pin.layout.fields.iter().map(|field| format!("{} leaf {} at {} x{}", field.name.as_str(), field.leaf, field.offset, field.count)).collect();
        let linkage = TableListing::linkage(pin.linkage);
        format!(
            "  pin {ordinal} `{}` @ {} unit `{}` layout {}/{} [{}] linkage {linkage} flags {} initial {:?} elements {:?}\n",
            pin.name,
            pin.origin,
            pin.unit,
            pin.layout.size,
            pin.layout.align,
            fields.join(", "),
            pin.flags,
            pin.initial_value,
            pin.element_count
        )
    }

    /// A linkage as its kind, its port position when it is a port, and `optional` when it is.
    fn linkage(linkage: Linkage) -> String {
        let port = if linkage.kind() == LinkageKind::Port { format!(" {}", linkage.port_position()) } else { String::new() };
        let optional = if linkage.is_optional() { " optional" } else { "" };
        format!("{:?}{port}{optional}", linkage.kind())
    }
}
