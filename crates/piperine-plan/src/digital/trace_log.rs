//! [`TraceLog`]: the one trace of a body whose loops write records.
//!
//! A trace is one buffer per call of its function (ABI §6.6), so a site in a loop has no buffer for each of its records. Such a
//! body declares one trace for all its sites. Its record is the log of the evaluation: a list, in the order the block wrote the
//! records, held in columns. The column `site` gives the site of each record, counted from 1, and its first zero ends the list;
//! every leaf of a stream the block writes has a column of its own, whose element `k` belongs to record `k`. A field a site leaves
//! out is zero, as in the trace of one site.

use std::collections::BTreeMap;

use piperine_abi::raw::{ShapeField, Str, leaf};
use piperine_ir::Body;

use crate::digital::RecordLayout;

/// The layout of the log of one evaluation's records, and how a record is read back from it.
#[derive(Clone, Debug)]
pub struct TraceLog {
    /// Size of the log in bytes, trailing padding included.
    pub size: u32,
    /// Required alignment of the log in bytes.
    pub align: u32,
    /// The stream of each trace site, by site.
    sites: Vec<u32>,
    /// Each stream a trace writes, by its index in the body.
    streams: BTreeMap<u32, LoggedStream>,
}

/// One stream a log holds records of.
#[derive(Clone, Debug)]
struct LoggedStream {
    /// The size of the trace of one record of the stream ([`RecordLayout::trace_size`]).
    record_size: u32,
    /// The column of each leaf of the record.
    columns: Vec<TraceColumn>,
}

/// The column of one leaf of a stream's record.
#[derive(Clone, Debug)]
pub struct TraceColumn {
    /// `<stream>.<leaf>`, the leaf named by its path in the record.
    name: String,
    /// The `leaf::*` constant of the scalar.
    leaf: u32,
    /// How many elements of the leaf one record holds.
    count: u32,
    /// Where the leaf starts in the trace of one record, its presence byte included.
    pub from: u32,
    /// The bytes of the leaf in one record.
    pub size: u32,
    /// Where the column starts in the log.
    pub start: u32,
}

impl TraceLog {
    /// The most records one evaluation of the `analog` block of one instance writes (Appendix C.2.1); one more is a panic.
    pub const CAPACITY: u32 = 4096;

    /// The name of the trace in its instance.
    pub const NAME: &'static str = "trace:log";

    /// The bytes of one element of the column `site`, a `U32`.
    const SITE_SIZE: u32 = 4;

    /// The log of `body`; `None` for a body whose sites each write one record at most, and for one `check()` refuses.
    pub fn of(body: Body<'_>) -> Option<TraceLog> {
        if !body.repeats_traces() {
            return None;
        }
        let sites: Vec<u32> = body.traces().iter().map(|site| site.stream).collect();
        let mut log = TraceLog { size: Self::CAPACITY * Self::SITE_SIZE, align: Self::SITE_SIZE, sites, streams: BTreeMap::new() };
        for stream in log.sites.clone() {
            if log.streams.contains_key(&stream) {
                continue;
            }
            let declared = body.streams().get(stream as usize)?;
            let record = RecordLayout::in_ir(body.ir(), declared)?;
            let logged = log.logged(&declared.name, &record)?;
            log.streams.insert(stream, logged);
        }
        log.size = log.size.next_multiple_of(log.align);
        Some(log)
    }

    /// The columns of the stream `name`, whose records are laid out as `record`, after what the log holds so far.
    fn logged(&mut self, name: &str, record: &RecordLayout) -> Option<LoggedStream> {
        let mut columns = Vec::with_capacity(record.leaves.len());
        for field in &record.leaves {
            let element = u32::try_from(ShapeField::leaf_size(field.leaf)?).ok()?;
            let size = element * field.count;
            let start = self.size.next_multiple_of(element);
            self.size = start + size * Self::CAPACITY;
            self.align = self.align.max(element);
            columns.push(TraceColumn { name: format!("{name}.{}", field.name), leaf: field.leaf, count: field.count, from: record.trace_start() + field.offset, size, start });
        }
        Some(LoggedStream { record_size: record.trace_size(), columns })
    }

    /// The columns that hold the records of site `site`; none for a site the body does not have.
    pub fn columns(&self, site: u32) -> &[TraceColumn] {
        self.logged_at(site).map_or(&[], |stream| stream.columns.as_slice())
    }

    /// The stream of site `site`.
    fn logged_at(&self, site: u32) -> Option<&LoggedStream> {
        self.streams.get(self.sites.get(site as usize)?)
    }

    /// The ABI fields of the layout: the column `site`, then every column of every stream.
    pub(crate) fn abi_fields(&self) -> Vec<ShapeField<'_>> {
        let sites = ShapeField { name: Str::from_str("site"), leaf: leaf::U32, offset: 0, count: Self::CAPACITY };
        let columns = self.streams.values().flat_map(|stream| &stream.columns);
        let columns = columns.map(|column| ShapeField { name: Str::from_str(&column.name), leaf: column.leaf, offset: column.start, count: column.count * Self::CAPACITY });
        std::iter::once(sites).chain(columns).collect()
    }

    /// The records the log `bytes` holds, in the order they were written: the site of each, and the bytes its trace would hold in a
    /// body with no loop, the presence byte first. `None` when `bytes` is not a log of this layout.
    pub fn records(&self, bytes: &[u8]) -> Option<Vec<(u32, Vec<u8>)>> {
        if bytes.len() != self.size as usize {
            return None;
        }
        let mut records = Vec::new();
        for (row, number) in bytes[..(Self::CAPACITY * Self::SITE_SIZE) as usize].chunks_exact(Self::SITE_SIZE as usize).enumerate() {
            let number = u32::from_le_bytes(number.try_into().ok()?);
            let Some(site) = number.checked_sub(1) else { break };
            let stream = self.logged_at(site)?;
            let mut record = vec![0u8; stream.record_size as usize];
            record[0] = 1;
            for column in &stream.columns {
                let (from, size) = (column.from as usize, column.size as usize);
                let at = column.start as usize + row * size;
                record[from..from + size].copy_from_slice(&bytes[at..at + size]);
            }
            records.push((site, record));
        }
        Some(records)
    }
}
