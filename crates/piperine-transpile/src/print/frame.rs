//! `FrameAccess`: how generated code reads and writes its frame through the lens of the authoring surface
//! (`FunctionFrameLens`, `ReactionFrameLens`): each read by its `ReadPosition`, each write by its `WritePosition`,
//! each partial given alone and only when wanted. A read or a write the lens refuses is the function's fault (`?`).

/// The Rust text of one frame access, for a lens named `cx` (`cx_` in the generated code).
pub struct FrameAccess;

impl FrameAccess {
    /// The real the read at `i` holds.
    pub fn real(cx: &str, i: usize) -> String {
        format!("{cx}.read::<f64>(ReadPosition::at({i}))?")
    }

    /// The `I64` the read at `i` holds.
    pub fn integer(cx: &str, i: usize) -> String {
        format!("{cx}.read::<i64>(ReadPosition::at({i}))?")
    }

    /// The `BOOL` the read at `i` holds: any byte but 0 is true. Printed as the initializer of a `let`.
    pub fn flag(cx: &str, i: usize) -> String {
        format!("{cx}.read::<u8>(ReadPosition::at({i}))? != 0")
    }

    /// The byte the read at `i` holds.
    pub fn byte(cx: &str, i: usize) -> String {
        format!("{cx}.read::<u8>(ReadPosition::at({i}))?")
    }

    /// The value of Rust type `rust` decoded from the pin bytes of the read at `i`.
    pub fn pin(rust: &str, cx: &str, i: usize) -> String {
        format!("{cx}.with_bytes(ReadPosition::at({i}), <{rust} as runtime::Carried>::from_pin)?")
    }

    /// Whether the drive bytes of the read at `i`, a drive of a resolved carrier of Rust type `rust`, are present.
    pub fn driving(rust: &str, cx: &str, i: usize) -> String {
        format!("{cx}.with_bytes(ReadPosition::at({i}), <{rust} as runtime::Carried>::is_driving)?")
    }

    /// What `decode`, a closure over the bytes `pin_`, makes of the bytes of the read at `i`.
    pub fn decoded(cx: &str, i: usize, decode: &str) -> String {
        format!("{cx}.with_bytes(ReadPosition::at({i}), |pin_| {decode})?")
    }

    /// The view of the whole-array read at `i`.
    pub fn array(cx: &str, i: usize) -> String {
        format!("{cx}.array(ReadPosition::at({i}))?")
    }

    /// The statement that writes the place, the call or the array literal `value` to the write at `j`.
    pub fn write(j: usize, value: &str) -> String {
        format!("cx_.write(WritePosition::at({j}), &{value})?;")
    }

    /// The statement that writes what the operation `value` gives to the write at `j`: `&` takes the whole of it.
    pub fn write_operation(j: usize, value: &str) -> String {
        Self::write(j, &format!("({value})"))
    }

    /// The statement that lends the bytes of the write at `j` to `encode`, a closure body over the bytes `out_`.
    pub fn write_bytes(j: usize, encode: &str) -> String {
        format!("cx_.with_write_bytes(WritePosition::at({j}), |out_| {encode})?;")
    }

    /// The statement that gives partial `p` the value `value` when the caller wants it, computed only then.
    pub fn partial(p: usize, value: &str) -> String {
        format!("if cx_.wanted({p}) {{\n    cx_.partial({p}, {value})?;\n}}")
    }
}

/// `SlotAccess`: how the kernel of a fused member reads its reads (design.md §8.3): read `i` of the member's function or
/// reaction is the bytes of the unit's flat state `work_` at the offset its row `row_` holds in column `base + i`, so one
/// kernel serves every member of its body, each through its own row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotAccess {
    /// The column of the row that holds read 0.
    pub base: usize,
}

impl SlotAccess {
    /// The place of read `i` in `work_`.
    fn at(&self, i: usize) -> String {
        format!("row_[{}] as usize", self.base + i)
    }

    /// The real the read at `i` holds: eight bytes, little-endian.
    pub fn real(&self, i: usize) -> String {
        format!("runtime::FlatState::real(work_, {})", self.at(i))
    }

    /// The `I64` the read at `i` holds.
    pub fn integer(&self, i: usize) -> String {
        format!("runtime::FlatState::integer(work_, {})", self.at(i))
    }

    /// The `BOOL` the read at `i` holds: any byte but 0 is true.
    pub fn flag(&self, i: usize) -> String {
        format!("work_[{}] != 0", self.at(i))
    }

    /// The value of Rust type `rust` decoded from the pin bytes of the read at `i`.
    pub fn pin(&self, rust: &str, i: usize) -> String {
        format!("<{rust} as runtime::Carried>::from_pin(&work_[{}..])", self.at(i))
    }

    /// The statement that writes the pin bytes of `value` to the place column `column` of the row holds.
    pub fn write_pin(column: usize, value: &str) -> String {
        format!("runtime::Carried::write_pin({value}, &mut work_[row_[{column}] as usize..]);")
    }

    /// The statement that writes the byte `value` to the place column `column` of the row holds.
    pub fn write_byte(column: usize, value: &str) -> String {
        format!("work_[row_[{column}] as usize] = {value};")
    }
}

/// Where generated code reads its reads from: the frame of its own call (`FrameAccess`, through the lens `cx`), or the
/// flat state of a fused unit (`SlotAccess`). A read form the flat state does not hold is `None`.
#[derive(Clone, Copy, Debug)]
pub enum ReadAccess<'a> {
    /// The frame, through the lens of this name.
    Frame(&'a str),
    /// The flat state of a fused unit, through the member's row.
    Slots(SlotAccess),
}

impl ReadAccess<'_> {
    /// The real the read at `i` holds.
    pub fn real(&self, i: usize) -> String {
        match self {
            ReadAccess::Frame(cx) => FrameAccess::real(cx, i),
            ReadAccess::Slots(slots) => slots.real(i),
        }
    }

    /// The `I64` the read at `i` holds.
    pub fn integer(&self, i: usize) -> String {
        match self {
            ReadAccess::Frame(cx) => FrameAccess::integer(cx, i),
            ReadAccess::Slots(slots) => slots.integer(i),
        }
    }

    /// The `BOOL` the read at `i` holds.
    pub fn flag(&self, i: usize) -> String {
        match self {
            ReadAccess::Frame(cx) => FrameAccess::flag(cx, i),
            ReadAccess::Slots(slots) => slots.flag(i),
        }
    }

    /// The value of Rust type `rust` decoded from the pin bytes of the read at `i`.
    pub fn pin(&self, rust: &str, i: usize) -> String {
        match self {
            ReadAccess::Frame(cx) => FrameAccess::pin(rust, cx, i),
            ReadAccess::Slots(slots) => slots.pin(rust, i),
        }
    }

    /// Whether the drive bytes of the read at `i` are present: a frame's read only (a resolved carrier is never fused).
    pub fn driving(&self, rust: &str, i: usize) -> Option<String> {
        match self {
            ReadAccess::Frame(cx) => Some(FrameAccess::driving(rust, cx, i)),
            ReadAccess::Slots(_) => None,
        }
    }

    /// What `decode` makes of the bytes of the read at `i`: a frame's read only (a session parameter is never fused).
    pub fn decoded(&self, i: usize, decode: &str) -> Option<String> {
        match self {
            ReadAccess::Frame(cx) => Some(FrameAccess::decoded(cx, i, decode)),
            ReadAccess::Slots(_) => None,
        }
    }

    /// The view of the whole-array read at `i`: a frame's read only (an array of carriers is never fused).
    pub fn array(&self, i: usize) -> Option<String> {
        match self {
            ReadAccess::Frame(cx) => Some(FrameAccess::array(cx, i)),
            ReadAccess::Slots(_) => None,
        }
    }
}
