//! Records: the layout of a stream and its record and trace pins.

use piperine_abi::raw::{ShapeField, ShapeLayout, List, Str, leaf};
use piperine_abi::shape::specification::{DiscretePinFlag, DiscretePinSpecification, Linkage, TraceSpecification};
use piperine_ir::{Body, Ir, Stream, ValueType};

use crate::error::PlanError;
use crate::pin::PinLayout;
use crate::plan::PlanShape;
use crate::digital::{CarrierLayout, PlanDigital, TraceLog};

/// The layout of a stream's `RECORD` pin: each value field laid out as a pin of its type
/// (`PinLayout`: a carrier's scalar layout, or a composite's), in the stream's order, at the
/// next offset its alignment allows; the size rounded up to the largest alignment.
#[derive(Clone, Debug)]
pub struct RecordLayout {
    /// Size of the record in bytes, including trailing alignment padding.
    pub size: u32,
    /// Required alignment of the record in bytes.
    pub align: u32,
    /// Per value field of the stream: its offset and the layout it is laid out as.
    pub fields: Vec<(u32, PinLayout)>,
    /// Every leaf of the layout as an ABI field.
    pub(super) leaves: Vec<RecordLeaf>,
}

/// One ABI field of a record layout: a scalar leaf of a value field, named by the field.
#[derive(Clone, Debug)]
pub(super) struct RecordLeaf {
    /// The path of the leaf in the record.
    pub(super) name: String,
    /// The `leaf::*` constant of the scalar.
    pub(super) leaf: u32,
    /// Its byte offset in the record.
    pub(super) offset: u32,
    /// How many elements of the leaf it holds: 1 for a scalar, more for a number wider than 64 bits.
    pub(super) count: u32,
}

impl RecordLayout {
    /// The layout of `stream`'s pin; `None` when a field holds a type no carrier holds
    /// (`check()` refuses it). A composite field needs the type arena: use [`in_ir`](Self::in_ir).
    pub fn of(stream: &Stream) -> Option<RecordLayout> {
        Self::laid_out(stream, |ty| CarrierLayout::of(ty).map(PinLayout::Scalar))
    }

    /// [`of`](Self::of) in the design `ir`: a field holding an enum without fields is laid out as
    /// its tag, a composite field as its leaves.
    pub fn in_ir(ir: &Ir, stream: &Stream) -> Option<RecordLayout> {
        Self::laid_out(stream, |ty| PinLayout::in_ir(ir, ty))
    }

    /// The layout of `stream`'s pin with each field laid out as `pin` gives for its type.
    fn laid_out(stream: &Stream, pin: impl Fn(&ValueType) -> Option<PinLayout>) -> Option<RecordLayout> {
        let (mut end, mut align) = (0u32, 1u32);
        let mut fields = Vec::with_capacity(stream.fields.len());
        let mut leaves = Vec::new();
        for f in &stream.fields {
            let layout = pin(&f.value_type)?;
            let offset = end.next_multiple_of(layout.align());
            leaves.extend(Self::leaves_of(&f.name, offset, &layout)?);
            end = offset + layout.size();
            align = align.max(layout.align());
            fields.push((offset, layout));
        }
        Some(RecordLayout { size: end.next_multiple_of(align), align, fields, leaves })
    }

    /// The ABI fields of the value field `name` laid out as `layout` at `offset`: the leaf of a
    /// scalar is named by the field, a composite's leaves by the field and their own path.
    fn leaves_of(name: &str, offset: u32, layout: &PinLayout) -> Option<Vec<RecordLeaf>> {
        match layout {
            PinLayout::Scalar(scalar) => {
                let v = scalar.fields.get(0)?;
                Some(vec![RecordLeaf { name: name.to_string(), leaf: v.leaf, offset, count: v.count }])
            }
            PinLayout::Composite(composite) => Some(
                composite
                    .leaves()
                    .iter()
                    .map(|l| RecordLeaf {
                        name: if l.name.is_empty() { name.to_string() } else if l.name.starts_with('[') { format!("{name}{}", l.name) } else { format!("{name}.{}", l.name) },
                        leaf: l.leaf,
                        offset: offset + l.offset,
                        count: l.count,
                    })
                    .collect(),
            ),
        }
    }

    /// Where the record starts in a `TRACE` watch: after the `BOOL` presence byte, at the
    /// record's own alignment (ABI §6.6).
    pub fn trace_start(&self) -> u32 {
        1u32.next_multiple_of(self.align)
    }

    /// The size of a `TRACE` watch holding the record: the presence byte, then the record.
    pub fn trace_size(&self) -> u32 {
        (self.trace_start() + self.size).next_multiple_of(self.align)
    }

    /// The ABI fields of the layout: each value field's leaves, named after the stream's fields.
    pub(crate) fn abi_fields(&self) -> Vec<ShapeField<'_>> {
        self.leaves
            .iter()
            .map(|l| ShapeField { name: Str::from_str(&l.name), leaf: l.leaf, offset: l.offset, count: l.count })
            .collect()
    }
}

impl PlanDigital {
    /// Adds one `PRIVATE` `RECORD` pin per stream of `body`, named by the stream; returns their
    /// indices. The body passes `check()`, so every field holds `bool`, `f64` or an integer.
    pub(crate) fn record_pins(s: &mut PlanShape, body: Body<'_>) -> Result<Vec<u32>, PlanError> {
        let at = Self::at(body.origin());
        body.streams()
            .iter()
            .map(|stream| {
                let Some(record) = RecordLayout::in_ir(body.ir(), stream) else {
                    return Err(PlanError::new(body.name(), format!("stream {} holds a field no pin holds", stream.name)));
                };
                let fields = record.abi_fields();
                let layout = ShapeLayout { size: record.size, align: record.align, fields: List::from_slice(&fields) };
                let pin = DiscretePinSpecification::new(&stream.name, &layout, Linkage::private()).origin(&at);
                Ok(s.discrete_pin(pin.flag(DiscretePinFlag::RecordStream)))
            })
            .collect()
    }

    /// Adds one `TRACE` watch per trace site of the `analog` block, `trace:<k>`, after the `CAP`
    /// watches: its layout is a `BOOL` presence byte (0 for "not written in this evaluation", ABI
    /// §6.6) followed by the record layout of the site's stream, whose fields the site leaves out
    /// stay zero. A body whose loops write records has one watch in their place, the log of the evaluation
    /// ([`TraceLog`]). Returns each watch.
    pub(crate) fn trace_watches(s: &mut PlanShape, body: Body<'_>) -> Result<Vec<u32>, PlanError> {
        if body.repeats_traces() {
            return Self::trace_log(s, body);
        }
        body.traces()
            .iter()
            .enumerate()
            .map(|(k, site)| {
                let Some(stream) = body.streams().get(site.stream as usize) else {
                    return Err(PlanError::new(body.name(), format!("trace site {k} names stream {}, out of range", site.stream)));
                };
                let Some(record) = RecordLayout::in_ir(body.ir(), stream) else {
                    return Err(PlanError::new(body.name(), format!("stream {} holds a field no pin holds", stream.name)));
                };
                let start = record.trace_start();
                let mut fields = vec![ShapeField { name: Str::from_str("present"), leaf: leaf::BOOL, offset: 0, count: 1 }];
                fields.extend(record.abi_fields().into_iter().map(|f| ShapeField { offset: f.offset + start, ..f }));
                let layout = ShapeLayout { size: record.trace_size(), align: record.align, fields: List::from_slice(&fields) };
                let at = Self::at(&site.origin);
                Ok(s.trace(TraceSpecification::new(&format!("trace:{k}"), &layout).origin(&at)))
            })
            .collect()
    }

    /// Adds the one `TRACE` watch of a body whose loops write records, at the origin of its first site.
    fn trace_log(s: &mut PlanShape, body: Body<'_>) -> Result<Vec<u32>, PlanError> {
        let (Some(log), Some(first)) = (TraceLog::of(body), body.traces().first()) else {
            return Err(PlanError::new(body.name(), "a trace site names a stream out of range, or one with a field no pin holds".to_string()));
        };
        let fields = log.abi_fields();
        let layout = ShapeLayout { size: log.size, align: log.align, fields: List::from_slice(&fields) };
        let at = Self::at(&first.origin);
        Ok(vec![s.trace(TraceSpecification::new(TraceLog::NAME, &layout).origin(&at))])
    }
}
