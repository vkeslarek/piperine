//! An owned shape (abi.md §3, design `shape`): Rust code builds a shape from
//! plain specs, and the `ShapeBuffer` keeps every string and list the raw
//! `Shape` points to. Each string and nested list lives in its own heap box,
//! and each top-level list's pointer is refreshed after every add, so the raw
//! view is valid at every moment; once frozen into a `ShapeRef` nothing is
//! added and nothing moves until the last clone is dropped.

pub mod builder;
pub mod index;
mod kept;
pub mod lowering;
pub mod present_numbering;
pub mod specification;
pub mod view;

use std::marker::PhantomData;
use std::sync::Arc;

use crate::raw::{
    Bytes, ShapeCell, ShapeField, ShapeFunction, Input, ShapeLayout, List, Partial, Pin, ShapeReaction, RawShape, ShapeStatement, Str, ShapeTerm, Watch,
    kind,
};

/// A frozen shape, shared by every instance of equal structure.
pub type ShapeRef = Arc<ShapeBuffer>;

/// One pin (abi.md §3.1). The layout is copied, names included.
#[derive(Clone, Copy, Debug)]
pub struct PinSpec<'a> {
    /// Pin name.
    pub name: &'a str,
    /// Source position, normally `file:line:col`.
    pub origin: &'a str,
    /// Carrier kind, a `raw::kind` constant.
    pub kind: u32,
    /// Pin role, a `raw::role` constant.
    pub role: u32,
    /// For a global pin, its `raw::global` constant.
    pub global: u32,
    /// `raw::pin_flag` bits.
    pub flags: u32,
    /// Carrier layout; copied into the shape along with its field names.
    pub layout: &'a ShapeLayout<'a>,
    /// Unit associated with the pin.
    pub unit: &'a str,
    /// With `HAS_INIT`, the initial commit, parameter default, or Newton start bytes.
    pub initial_value: &'a [u8],
    /// With `HAS_CHECK`, the index of a discrete `BOOL` pin controlling host writes.
    pub check: u32,
    /// Continuous unknown and row tolerances, respectively; zero selects the session default.
    pub abstol: [f64; 2],
    /// 0: one carrier; `>= 1`: an array pin of this many elements of `layout` (a `DISCRETE` pin).
    pub count: u64,
}

impl<'a> PinSpec<'a> {
    /// A continuous pin: one `F64` (`layout::F64`).
    pub fn continuous(name: &'a str, role: u32) -> Self {
        Self::with(name, kind::CONTINUOUS, role, &crate::layout::F64)
    }

    /// A discrete pin of the given layout.
    pub fn discrete(name: &'a str, role: u32, layout: &'a ShapeLayout) -> Self {
        Self::with(name, kind::DISCRETE, role, layout)
    }

    /// An event pin: no bytes (`layout::NONE`).
    pub fn event(name: &'a str, role: u32) -> Self {
        Self::with(name, kind::EVENT, role, &crate::layout::NONE)
    }

    /// Builds a pin specification with the given identity and layout and empty optional metadata.
    fn with(name: &'a str, kind: u32, role: u32, layout: &'a ShapeLayout) -> Self {
        PinSpec {
            name,
            origin: "",
            kind,
            role,
            global: 0,
            flags: 0,
            layout,
            unit: "",
            initial_value: &[],
            check: 0,
            abstol: [0.0, 0.0],
            count: 0,
        }
    }
}

/// One term.
#[derive(Clone, Copy, Debug)]
pub struct TermSpec<'a> {
    /// Term name.
    pub name: &'a str,
    /// Source position, normally `file:line:col`.
    pub origin: &'a str,
    /// Operator, a `raw::op` constant.
    pub op: u32,
    /// Positive continuous pin index, or `raw::GROUND`.
    pub plus: u32,
    /// Negative continuous pin index, or `raw::GROUND`.
    pub minus: u32,
    /// `DDT` state tolerance pin index, or `raw::DEFAULT`.
    pub abstol: u32,
    /// `DELAY` bound pin index, or `raw::DEFAULT`.
    pub max: u32,
}

/// One held input.
#[derive(Clone, Copy, Debug)]
pub struct InputSpec<'a> {
    /// Input name.
    pub name: &'a str,
    /// Source position, normally `file:line:col`.
    pub origin: &'a str,
    /// Held input kind, a `raw::input` constant.
    pub kind: u32,
}

/// One watch. The layout is copied, names included.
#[derive(Clone, Copy, Debug)]
pub struct WatchSpec<'a> {
    /// Watch name.
    pub name: &'a str,
    /// Source position, normally `file:line:col`.
    pub origin: &'a str,
    /// Watch kind, a `raw::watch` constant.
    pub kind: u32,
    /// Value layout for `VAR` and `TRACE`; `CROSS` and `CAP` use one `F64`.
    pub layout: &'a ShapeLayout<'a>,
    /// For `CROSS`, the index of the event pin it fires.
    pub event: u32,
    /// For `CROSS`, the time tolerance pin index, or `raw::DEFAULT`.
    pub ttol: u32,
    /// For `CROSS`, the expression tolerance pin index, or `raw::DEFAULT`.
    pub etol: u32,
}

/// One function.
#[derive(Clone, Debug, Default)]
pub struct ShapeFunctionSpec<'a> {
    /// Function name.
    pub name: &'a str,
    /// Source position, normally `file:line:col`.
    pub origin: &'a str,
    /// `raw::fn_flag` bits.
    pub flags: u32,
    /// Cells read by the function, in call-frame order.
    pub reads: Vec<ShapeCell>,
    /// Cells written by the function, in call-frame order.
    pub writes: Vec<ShapeCell>,
    /// Declared derivatives of writes with respect to reads.
    pub partials: Vec<Partial>,
    /// Empty, or one element per read (`Function.elements`).
    pub elements: Vec<u64>,
}

/// One reaction.
#[derive(Clone, Debug, Default)]
pub struct ReactionSpec<'a> {
    /// Reaction name.
    pub name: &'a str,
    /// Source position, normally `file:line:col`.
    pub origin: &'a str,
    /// `raw::reaction_flag` bits.
    pub flags: u32,
    /// Indices of event pins that trigger the reaction.
    pub on: Vec<u32>,
    /// Cells read by the reaction, in call-frame order.
    pub reads: Vec<ShapeCell>,
    /// Declared statements through which the reaction commits writes.
    pub writes: Vec<ShapeStatement>,
    /// Empty, or one element per read (`Reaction.elements`).
    pub elements: Vec<u64>,
}

/// A shape and the storage of everything it points to.
#[derive(Debug)]
pub struct ShapeBuffer {
    // Every view below points into the boxes of this struct; the `'static`
    // never leaves it but as a borrow of `self` (`shape`).
    shape: RawShape<'static>,
    pins: Vec<Pin<'static>>,
    terms: Vec<ShapeTerm<'static>>,
    inputs: Vec<Input<'static>>,
    watches: Vec<Watch<'static>>,
    functions: Vec<ShapeFunction<'static>>,
    reactions: Vec<ShapeReaction<'static>>,
    strings: Vec<Box<str>>,
    bytes: Vec<Box<[u8]>>,
    fields: Vec<Box<[ShapeField<'static>]>>,
    cells: Vec<Box<[ShapeCell]>>,
    partials: Vec<Box<[Partial]>>,
    statements: Vec<Box<[ShapeStatement]>>,
    events: Vec<Box<[u32]>>,
    elements: Vec<Box<[u64]>>,
}

impl Default for ShapeBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl ShapeBuffer {
    /// The index the next entry of a list of `len` entries gets.
    fn index(len: usize) -> u32 {
        u32::try_from(len).expect("a shape list holds at most u32::MAX entries")
    }

    /// An empty shape.
    pub fn new() -> ShapeBuffer {
        ShapeBuffer {
            shape: RawShape {
                size: size_of::<RawShape>() as u32,
                pins: List::empty(),
                terms: List::empty(),
                inputs: List::empty(),
                watches: List::empty(),
                functions: List::empty(),
                reactions: List::empty(),
            },
            pins: Vec::new(),
            terms: Vec::new(),
            inputs: Vec::new(),
            watches: Vec::new(),
            functions: Vec::new(),
            reactions: Vec::new(),
            strings: Vec::new(),
            bytes: Vec::new(),
            fields: Vec::new(),
            cells: Vec::new(),
            partials: Vec::new(),
            statements: Vec::new(),
            events: Vec::new(),
            elements: Vec::new(),
        }
    }

    /// Stores a copy of text and returns a raw view backed by this buffer.
    fn str(&mut self, s: &str) -> Str<'static> {
        if s.is_empty() {
            return Str::EMPTY;
        }
        let owned: Box<str> = s.into();
        let raw = Str { pointer: owned.as_ptr(), len: owned.len(), life: PhantomData };
        self.strings.push(owned);
        raw
    }

    /// Stores a copy of bytes and returns a raw view backed by this buffer.
    fn bytes(&mut self, b: &[u8]) -> Bytes<'static> {
        if b.is_empty() {
            return Bytes::EMPTY;
        }
        let owned: Box<[u8]> = b.into();
        let raw = Bytes { pointer: owned.as_ptr(), len: owned.len(), life: PhantomData };
        self.bytes.push(owned);
        raw
    }

    /// Copies a layout and its field names into this buffer and returns its raw view.
    pub(crate) fn layout(&mut self, l: &ShapeLayout<'_>) -> ShapeLayout<'static> {
        assert!(l.fields.is_readable(), "ShapeBuffer: a layout whose field list is unreadable (stride {})", l.fields.stride());
        let fields: Vec<ShapeField<'static>> = l
            .fields
            .iter()
            .map(|f| ShapeField {
                name: self.str(f.name.as_str()),
                leaf: f.leaf,
                offset: f.offset,
                count: f.count,
            })
            .collect();
        let owned: Box<[ShapeField<'static>]> = fields.into();
        let list = List::detached(&owned);
        self.fields.push(owned);
        ShapeLayout { size: l.size, align: l.align, fields: list }
    }

    /// Copies items into owned storage and returns a raw list backed by that storage.
    fn list<T: Copy>(store: &mut Vec<Box<[T]>>, items: &[T]) -> List<'static, T> {
        let owned: Box<[T]> = items.into();
        let list = List::detached(&owned);
        store.push(owned);
        list
    }

    /// Adds a pin; returns its index.
    pub fn pin(&mut self, p: PinSpec<'_>) -> u32 {
        let pin = Pin {
            name: self.str(p.name),
            origin: self.str(p.origin),
            kind: p.kind,
            role: p.role,
            global: p.global,
            flags: p.flags,
            layout: self.layout(p.layout),
            unit: self.str(p.unit),
            initial_value: self.bytes(p.initial_value),
            check: p.check,
            abstol: p.abstol,
            count: p.count,
        };
        let i = Self::index(self.pins.len());
        self.pins.push(pin);
        self.shape.pins = List::detached(&self.pins);
        i
    }

    /// Adds a term; returns its index.
    pub fn term(&mut self, t: TermSpec<'_>) -> u32 {
        let term = ShapeTerm {
            name: self.str(t.name),
            origin: self.str(t.origin),
            op: t.op,
            plus: t.plus,
            minus: t.minus,
            abstol: t.abstol,
            max: t.max,
        };
        let i = Self::index(self.terms.len());
        self.terms.push(term);
        self.shape.terms = List::detached(&self.terms);
        i
    }

    /// Adds a held input; returns its index.
    pub fn input(&mut self, x: InputSpec<'_>) -> u32 {
        let input = Input { name: self.str(x.name), origin: self.str(x.origin), kind: x.kind };
        let i = Self::index(self.inputs.len());
        self.inputs.push(input);
        self.shape.inputs = List::detached(&self.inputs);
        i
    }

    /// Adds a watch; returns its index.
    pub fn watch(&mut self, w: WatchSpec<'_>) -> u32 {
        let watch = Watch {
            name: self.str(w.name),
            origin: self.str(w.origin),
            kind: w.kind,
            layout: self.layout(w.layout),
            event: w.event,
            ttol: w.ttol,
            etol: w.etol,
        };
        let i = Self::index(self.watches.len());
        self.watches.push(watch);
        self.shape.watches = List::detached(&self.watches);
        i
    }

    /// Adds a function; returns its index.
    pub fn function(&mut self, f: ShapeFunctionSpec<'_>) -> u32 {
        let function = ShapeFunction {
            name: self.str(f.name),
            origin: self.str(f.origin),
            flags: f.flags,
            reads: Self::list(&mut self.cells, &f.reads),
            writes: Self::list(&mut self.cells, &f.writes),
            partials: Self::list(&mut self.partials, &f.partials),
            elements: Self::list(&mut self.elements, &f.elements),
        };
        let i = Self::index(self.functions.len());
        self.functions.push(function);
        self.shape.functions = List::detached(&self.functions);
        i
    }

    /// Adds a reaction; returns its index.
    pub fn reaction(&mut self, r: ReactionSpec<'_>) -> u32 {
        let reaction = ShapeReaction {
            name: self.str(r.name),
            origin: self.str(r.origin),
            flags: r.flags,
            on: Self::list(&mut self.events, &r.on),
            reads: Self::list(&mut self.cells, &r.reads),
            writes: Self::list(&mut self.statements, &r.writes),
            elements: Self::list(&mut self.elements, &r.elements),
        };
        let i = Self::index(self.reactions.len());
        self.reactions.push(reaction);
        self.shape.reactions = List::detached(&self.reactions);
        i
    }

    /// Freezes the shape: nothing is added after this, and the raw view stays
    /// valid until the last clone of the returned `ShapeRef` is dropped.
    pub fn freeze(self) -> ShapeRef {
        Arc::new(self)
    }

    /// The raw shape. Valid while this `ShapeBuffer` neither moves nor changes;
    /// behind a `ShapeRef`, until its last clone is dropped.
    pub fn as_raw(&self) -> *const RawShape<'static> {
        &self.shape
    }

    /// The raw shape, borrowed.
    ///
    /// A copy of it cannot outlive this `ShapeBuffer` (or the last `ShapeRef`):
    ///
    /// ```compile_fail,E0597
    /// use piperine_abi::shape::ShapeBuffer;
    /// let shape = {
    ///     let frozen = ShapeBuffer::new().freeze();
    ///     *frozen.shape() // `frozen` does not live long enough
    /// };
    /// let _ = shape.pins.len();
    /// ```
    pub fn shape(&self) -> &RawShape<'_> {
        &self.shape
    }
}
