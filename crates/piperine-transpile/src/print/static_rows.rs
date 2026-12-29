//! [`StaticRows`]: a long list of statements that differ only in the numbers they name, printed as a `static` of those numbers
//! and one loop. `rustc` checks and builds a body at a cost that grows faster than its branches, and each statement of such a
//! list is one (an early return): the lists of a device of a thousand reads, tens of thousands long, are tables, whose cost is
//! their data. A function prints a list as statements up to the bound of the printer (`BlockChunks::BOUND`), as it prints its
//! block, so the text of a small device is its statements.

use crate::print::Text;

/// The rows of one table, each of `W` numbers.
pub(crate) struct StaticRows<const W: usize> {
    /// The rows, in the order the loop takes them.
    rows: Vec<[u32; W]>,
}

impl<const W: usize> StaticRows<W> {
    /// The rows a line of the table holds.
    const PER_LINE: usize = 8;

    /// The table of `rows`.
    pub(crate) fn new(rows: Vec<[u32; W]>) -> StaticRows<W> {
        StaticRows { rows }
    }

    /// Whether it has no row.
    pub(crate) fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Its first row.
    pub(crate) fn first(&self) -> Option<[u32; W]> {
        self.rows.first().copied()
    }

    /// Writes `static <name>: [[u32; W]; n] = [...];`.
    pub(crate) fn declare(&self, t: &mut Text, name: &str) {
        t.line(&format!("static {name}: [[u32; {W}]; {}] = [", self.rows.len()));
        t.indented(|t| {
            for line in self.rows.chunks(Self::PER_LINE) {
                let rows: Vec<String> = line.iter().map(|row| format!("[{}],", row.map(|number| number.to_string()).join(", "))).collect();
                t.line(&rows.join(" "));
            }
        });
        t.line("];");
    }

    /// Writes the table and the loop that runs `body` for each row, its numbers bound to `names`, in a block of its own.
    pub(crate) fn run(&self, t: &mut Text, names: [&str; W], body: impl FnOnce(&mut Text)) {
        t.line("{");
        t.indented(|t| {
            self.declare(t, "ROWS");
            t.line(&format!("for &[{}] in &ROWS {{", names.join(", ")));
            t.indented(body);
            t.line("}");
        });
        t.line("}");
    }
}
