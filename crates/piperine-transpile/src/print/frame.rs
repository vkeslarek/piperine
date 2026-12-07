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

    /// The statement that writes `value` to the write at `j`: a value of more than one token is borrowed in
    /// parentheses, so `&` takes the whole of it; a name or an array literal is borrowed as it is.
    pub fn write(j: usize, value: &str) -> String {
        let whole = !value.contains(' ') || (value.starts_with('[') && value.ends_with(']'));
        let borrowed = if whole { format!("&{value}") } else { format!("&({value})") };
        format!("cx_.write(WritePosition::at({j}), {borrowed})?;")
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
