//! The Rust side of abi.md §7: the `Device` trait and the borrow-checked
//! lenses `DeviceEval` and `DeviceReact` over a call's frame. The lenses hold slices the
//! thunk has already cut to each cell's length (`RawShape::cell_lens`, computed from the
//! shape entry), so nothing here is `unsafe`.

use std::fmt;
use std::ops::Deref;

pub use crate::raw::PlainOldData;
use crate::raw::{ArrayView, ShapeCell, List, RawShape, status};
use crate::shape::ShapeRef;
pub use crate::validate::Access;
use crate::validate::{CellBytes, Validator};

/// A device written in Rust. `module::<D>` turns it into the C entry points.
pub trait Device: Sized + Send + 'static {
    /// The shape at default values (abi.md §2, `Module.prototype`).
    fn prototype() -> &'static RawShape<'static>;
    /// An instance and its shape for these param values.
    fn create(values: &DeviceValues<'_>) -> Result<(Self, ShapeRef), Fault>;
    /// Runs function `k`.
    fn eval(&self, k: u32, cx: &mut DeviceEval<'_>) -> Result<(), Fault>;
    /// Runs reaction `k`. A device with no reaction needs not write this: the default continues.
    fn react(&self, _k: u32, _cx: &mut DeviceReact<'_>) -> Result<DeviceFlow, Fault> {
        Ok(DeviceFlow::Continue)
    }
}

/// A device whose module carries data: `create` reads a value (the factory)
/// instead of a type, so one Rust type serves many modules (an interpreter's
/// bodies, one factory each). `thunk::module_with` turns a `&'static` factory
/// into the C entry points; the factory is the module's `data`.
pub trait Factory: Sized + Send + Sync + 'static {
    /// What `create` makes; `destroy` drops it.
    type Instance: Send + 'static;
    /// The shape at default values (abi.md §2, `Module.prototype`).
    fn prototype(&self) -> &RawShape<'_>;
    /// An instance and its shape for these param values.
    fn create(&self, values: &DeviceValues<'_>) -> Result<(Self::Instance, ShapeRef), Fault>;
    /// Runs function `k` of `instance`.
    fn eval(instance: &Self::Instance, k: u32, cx: &mut DeviceEval<'_>) -> Result<(), Fault>;
    /// Runs reaction `k` of `instance`.
    fn react(instance: &Self::Instance, k: u32, cx: &mut DeviceReact<'_>) -> Result<DeviceFlow, Fault>;
}

/// What a reaction asks of the analysis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceFlow {
    /// Continue the analysis after this reaction.
    Continue,
    /// End the analysis after this instant (status `FINISH`).
    Finish,
}

/// A device's error: status `FAULT` with `code` and `message` in the note, or
/// `RESHAPE` when these param values need another shape (abi.md §9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    /// Device-chosen fault code.
    pub code: u32,
    /// Diagnostic text for the caller.
    pub message: String,
    /// Whether the parameter values require another shape.
    pub reshape: bool,
}

impl Fault {
    /// A `FAULT` with a device-chosen code.
    pub fn new(code: u32, message: impl Into<String>) -> Fault {
        Fault { code, message: message.into(), reshape: false }
    }

    /// A `RESHAPE`: these param values need another shape.
    pub fn reshape(message: impl Into<String>) -> Fault {
        Fault { code: 0, message: message.into(), reshape: true }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (code {})", self.message, self.code)
    }
}

impl std::error::Error for Fault {}

/// The initial param values `create` receives: `PARAM` pins of the prototype,
/// each in its layout.
#[derive(Clone, Debug, Default)]
pub struct DeviceValues<'a> {
    entries: Vec<(u32, &'a [u8])>,
}

impl<'a> DeviceValues<'a> {
    /// Collects prototype parameter pin indices and their initial bytes for device creation.
    pub fn new(entries: Vec<(u32, &'a [u8])>) -> DeviceValues<'a> {
        DeviceValues { entries }
    }

    /// The bytes given for `pin`, if any.
    pub fn get(&self, pin: u32) -> Option<&'a [u8]> {
        self.entries.iter().find(|(p, _)| *p == pin).map(|(_, b)| *b)
    }

    /// The `F64` at byte 0 of the bytes given for `pin`, if any.
    pub fn f64(&self, pin: u32) -> Option<f64> {
        let b = self.get(pin)?;
        Some(f64::from_le_bytes(b.get(..8)?.try_into().ok()?))
    }
}

impl RawShape<'_> {
    /// The byte length of each cell of `cells` under `access`, from the shape
    /// entry that lists them: what a frame's buffer for that cell holds. `None`
    /// when a cell breaks a rule `Validator::validate` checks.
    pub fn cell_lens(&self, cells: &List<ShapeCell>, access: Access) -> Option<Vec<usize>> {
        self.cell_lens_of(cells, &List::empty(), access)
    }

    /// [`RawShape::cell_lens`] for cells with `elements`: the entry's `elements` list, empty or one per cell. A `WHOLE`
    /// read of an array pin holds an [`ArrayView`](crate::raw::ArrayView), so its buffer is that struct's size.
    pub fn cell_lens_of(&self, cells: &List<ShapeCell>, elements: &List<u64>, access: Access) -> Option<Vec<usize>> {
        cells
            .iter()
            .enumerate()
            .map(|(i, c)| {
                Validator::new(self).cell_bytes(c, elements.get(i).copied().unwrap_or(0), access).ok().map(|b| match b {
                    CellBytes::F64 | CellBytes::I64 => 8,
                    CellBytes::Byte => 1,
                    CellBytes::Layout(l) => l.size as usize,
                    CellBytes::View => size_of::<crate::raw::ArrayView>(),
                })
            })
            .collect()
    }
}

/// The read cells of a call, shared by both lenses.
#[derive(Debug)]
pub struct DeviceReads<'a> {
    input: Vec<&'a [u8]>,
}

impl<'a> DeviceReads<'a> {
    /// Returns the bytes of read cell `i`, panicking if it does not exist.
    fn cell(&self, i: usize) -> &'a [u8] {
        match self.input.get(i) {
            Some(b) => b,
            None => panic!("read {i} does not exist: the call has {} reads", self.input.len()),
        }
    }

    /// Copies the first `N` bytes of read `i`, panicking if they are unavailable.
    fn fixed<const N: usize>(&self, i: usize, what: &str) -> [u8; N] {
        let b = self.cell(i);
        match b.get(..N) {
            Some(head) => head.try_into().expect("N bytes"),
            None => panic!("read {i} holds {} bytes, too few for {what}", b.len()),
        }
    }

    /// Read `i`, a `WHOLE` read of an array pin, as the array it views. Panics (a `FAULT`) when the cell holds no
    /// view.
    pub fn array(&self, i: usize) -> ArrayView {
        match ArrayView::from_bytes(self.cell(i)) {
            Some(view) => view,
            None => panic!("read {i} holds {} bytes, too few for an array view", self.cell(i).len()),
        }
    }

    /// The number of reads.
    pub fn reads(&self) -> usize {
        self.input.len()
    }

    /// The bytes of read `i`.
    pub fn bytes(&self, i: usize) -> &'a [u8] {
        self.cell(i)
    }

    /// The `F64` at byte 0 of read `i`. Panics (a `FAULT`) when it is shorter.
    pub fn f64(&self, i: usize) -> f64 {
        f64::from_le_bytes(self.fixed(i, "an F64"))
    }

    /// The byte 0 of read `i`.
    pub fn u8(&self, i: usize) -> u8 {
        self.fixed::<1>(i, "a U8")[0]
    }

    /// Whether byte 0 of read `i` is nonzero.
    pub fn bool(&self, i: usize) -> bool {
        self.u8(i) != 0
    }

    /// The `I64` at byte 0 of read `i`.
    pub fn i64(&self, i: usize) -> i64 {
        i64::from_le_bytes(self.fixed(i, "an I64"))
    }

    /// Read `i` as a `T`; `None` when `T` does not fit its bytes.
    pub fn get<T: PlainOldData>(&self, i: usize) -> Option<&'a T> {
        T::from_bytes(self.input.get(i)?)
    }
}

/// The lens of `eval`.
#[derive(Debug)]
pub struct DeviceEval<'a> {
    reads: DeviceReads<'a>,
    output: Vec<&'a mut [u8]>,
    seed: &'a [u8],
    jacobian: &'a mut [f64],
}

impl<'a> DeviceEval<'a> {
    /// A lens over already-cut cells. `seed` and `jac` have one entry per
    /// declared partial.
    pub fn new(input: Vec<&'a [u8]>, output: Vec<&'a mut [u8]>, seed: &'a [u8], jacobian: &'a mut [f64]) -> DeviceEval<'a> {
        assert_eq!(seed.len(), jacobian.len(), "one seed per partial");
        DeviceEval { reads: DeviceReads { input }, output, seed, jacobian }
    }

    /// Returns the writable bytes of cell `j`, panicking if it does not exist.
    fn out_cell(&mut self, j: usize) -> &mut [u8] {
        let n = self.output.len();
        match self.output.get_mut(j) {
            Some(b) => b,
            None => panic!("write {j} does not exist: the call has {n} writes"),
        }
    }

    /// The buffer of write `j`, pre-filled with its current bytes.
    pub fn out_bytes(&mut self, j: usize) -> &mut [u8] {
        self.out_cell(j)
    }

    /// Write `j` as a `T`; `None` when `T` does not fit its bytes.
    pub fn out<T: PlainOldData>(&mut self, j: usize) -> Option<&mut T> {
        T::from_bytes_mut(self.output.get_mut(j)?)
    }

    /// Writes `value` at byte 0 of write `j`. Panics (a `FAULT`) when it does not fit.
    pub fn set<T: PlainOldData>(&mut self, j: usize, value: T) {
        let bytes = value.as_bytes();
        let cell = self.out_cell(j);
        let len = cell.len();
        match cell.get_mut(..bytes.len()) {
            Some(head) => head.copy_from_slice(bytes),
            None => panic!("write {j} holds {len} bytes, too few for {} bytes", bytes.len()),
        }
    }

    /// Whether partial `p` is seeded.
    pub fn wanted(&self, p: usize) -> bool {
        self.seed.get(p).is_some_and(|s| *s != 0)
    }

    /// The partials, one per declared entry, pre-zeroed.
    pub fn jacobian(&mut self) -> &mut [f64] {
        self.jacobian
    }
}

impl<'a> Deref for DeviceEval<'a> {
    type Target = DeviceReads<'a>;
    fn deref(&self) -> &DeviceReads<'a> {
        &self.reads
    }
}

/// Queues one write of the calling reaction: `(statement, offset, bytes, after)` to a status; `offset` is relative to
/// the start of the statement's declared range.
pub type CommitSink<'a> = dyn FnMut(u32, u32, &[u8], f64) -> u32 + 'a;

/// Queues one write of the calling reaction to element `element` of an array pin: `(statement, element, offset,
/// bytes, after)` to a status.
pub type ElementSink<'a> = dyn FnMut(u32, u64, u32, &[u8], f64) -> u32 + 'a;

/// The lens of `react`.
pub struct DeviceReact<'a> {
    reads: DeviceReads<'a>,
    commit: &'a mut CommitSink<'a>,
    element: Option<&'a mut ElementSink<'a>>,
}

impl fmt::Debug for DeviceReact<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("React").field("reads", &self.reads).finish_non_exhaustive()
    }
}

impl<'a> DeviceReact<'a> {
    /// A lens over already-cut read cells and the host's commit.
    pub fn new(input: Vec<&'a [u8]>, commit: &'a mut CommitSink<'a>) -> DeviceReact<'a> {
        DeviceReact { reads: DeviceReads { input }, commit, element: None }
    }

    /// A lens that also commits to the elements of array pins.
    pub fn with_elements(input: Vec<&'a [u8]>, commit: &'a mut CommitSink<'a>, element: &'a mut ElementSink<'a>) -> DeviceReact<'a> {
        DeviceReact { reads: DeviceReads { input }, commit, element: Some(element) }
    }

    /// Commits `bytes` to `element` of the array pin statement `statement` writes, due `after` seconds later
    /// (abi.md §6, arrays of carriers). A refusal, or a host with no element commits, is a `Fault`.
    pub fn commit_element(&mut self, statement: u32, element: u64, bytes: &[u8], after: f64) -> Result<(), Fault> {
        self.commit_element_at(statement, element, 0, bytes, after)
    }

    /// [`commit_element`](Self::commit_element) at `offset` inside the statement's declared range.
    pub fn commit_element_at(&mut self, statement: u32, element: u64, offset: u32, bytes: &[u8], after: f64) -> Result<(), Fault> {
        let Some(sink) = self.element.as_mut() else {
            return Err(Fault::new(status::FAULT, "the host has no element commits".to_string()));
        };
        match sink(statement, element, offset, bytes, after) {
            status::OK => Ok(()),
            s => Err(Fault::new(s, format!("commit of element {element} by statement {statement} refused with status {s}"))),
        }
    }

    /// Commits `bytes` through statement `statement`, due `after` seconds
    /// later (abi.md §6). A refusal is a `Fault` carrying the status as its code.
    pub fn commit(&mut self, statement: u32, bytes: &[u8], after: f64) -> Result<(), Fault> {
        self.commit_at(statement, 0, bytes, after)
    }

    /// Commits `bytes` at `offset` inside the range statement `statement` declares: one level of a composite or
    /// one element of a value array a statement over the whole range covers.
    pub fn commit_at(&mut self, statement: u32, offset: u32, bytes: &[u8], after: f64) -> Result<(), Fault> {
        match (self.commit)(statement, offset, bytes, after) {
            status::OK => Ok(()),
            s => Err(Fault::new(s, format!("commit of statement {statement} refused with status {s}"))),
        }
    }
}

impl<'a> Deref for DeviceReact<'a> {
    type Target = DeviceReads<'a>;
    fn deref(&self) -> &DeviceReads<'a> {
        &self.reads
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Eight bytes aligned for a `u64`, as abi.md §12 promises a buffer of a cell.
    #[repr(C, align(8))]
    struct Aligned([u8; 8]);

    #[test]
    fn reads_and_writes_through_the_eval_lens() {
        let v = 2.5f64.to_le_bytes();
        let flag = [1u8];
        let tick = (-7i64).to_le_bytes();
        let bit = [1u8, 1];
        let mut out0 = [0u8; 8];
        let mut out1 = Aligned([0u8; 8]);
        let seed = [1u8, 0];
        let mut jac = [0.0; 2];
        let mut cx = DeviceEval::new(vec![&v, &flag, &tick, &bit], vec![&mut out0, &mut out1.0], &seed, &mut jac);
        assert_eq!(cx.f64(0), 2.5);
        assert_eq!(cx.u8(1), 1);
        assert!(cx.bool(1));
        assert_eq!(cx.i64(2), -7);
        assert_eq!(cx.bytes(3), [1, 1]);
        assert_eq!(cx.reads(), 4);
        cx.set(0, 4.0f64);
        *cx.out::<u64>(1).expect("8 aligned bytes hold a u64") = 9;
        assert!(cx.wanted(0) && !cx.wanted(1) && !cx.wanted(2));
        cx.jacobian().copy_from_slice(&[1.5, -1.5]);
        cx.out_bytes(1)[7] = 0;
        drop(cx);
        assert_eq!(f64::from_le_bytes(out0), 4.0);
        assert_eq!(u64::from_le_bytes(out1.0), 9);
        assert_eq!(jac, [1.5, -1.5]);
    }

    #[test]
    fn typed_access_that_does_not_fit_is_none() {
        let small = [0u8; 4];
        let exact = 3.0f64.to_le_bytes();
        let mut out = [0u8; 2];
        let mut jac = [];
        let mut cx = DeviceEval::new(vec![&small, &exact], vec![&mut out], &[], &mut jac);
        assert!(cx.get::<f64>(0).is_none(), "8 bytes do not fit a 4-byte cell");
        assert!(cx.get::<[u8; 5]>(0).is_none());
        assert_eq!(cx.get::<[u8; 4]>(0), Some(&[0u8; 4]), "a type of the cell's size fits");
        assert_eq!(cx.get::<u8>(0), Some(&0u8));
        assert!(cx.get::<u8>(9).is_none(), "a read that does not exist");
        assert!(cx.out::<u32>(0).is_none(), "4 bytes do not fit a 2-byte write");
        assert!(cx.out::<u16>(3).is_none(), "a write that does not exist");
        assert!(cx.out::<[u8; 2]>(0).is_some());
    }

    #[test]
    fn react_lens_reads_and_commits() {
        let d = [1u8, 1];
        let mut seen = Vec::new();
        let mut sink = |s: u32, _offset: u32, b: &[u8], after: f64| {
            seen.push((s, b.to_vec(), after));
            if s == 9 { status::FAULT } else { status::OK }
        };
        let mut cx = DeviceReact::new(vec![&d], &mut sink);
        assert_eq!(cx.bytes(0), [1, 1]);
        let q = cx.bytes(0);
        assert_eq!(cx.commit(0, q, 0.0), Ok(()));
        assert_eq!(cx.commit(1, &[], 1e-9), Ok(()));
        let err = cx.commit(9, &[0], 0.0).expect_err("a refused commit");
        assert_eq!(err.code, status::FAULT);
        drop(cx);
        assert_eq!(seen, [(0, vec![1, 1], 0.0), (1, vec![], 1e-9), (9, vec![0], 0.0)]);
    }
}
