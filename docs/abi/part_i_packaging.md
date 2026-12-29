# Part I. Packaging: conventions, library and device type, the shape

This part is normative. The words MUST, MUST NOT, MAY and SHOULD are used as in RFC 2119. "The solver" means the three solver crates together; "the producer" is whoever built a library or a shape; "the caller" is the code that calls an entry point. A section is cited as `ABI §n.m`.

## 1. Conventions

**1.1 Layout.** Every struct of this part is `#[repr(C)]`, with its fields in the order listed. Sizes
and offsets are given for 64-bit targets and are pinned by a test of `piperine-abi`. A struct is shown
as its fields with the offset of each.

**1.2 Enumerations.** Every enumeration is a `u32` with named constants. The first constant of every
group is 1. Flags start at bit 0. A zero where an enumeration is expected is never valid.

**1.3 Indices.** An index is a `u32` position in a named table of the same shape, counted from 0.

**1.4 Absence.** There are two encodings, chosen by the type of the field and by nothing else.

- *A field that holds an index* is absent when it holds a named value that no index can equal: `GROUND`
  or `SESSION_DEFAULT` (section 6), or `NO_LEAST_DELAY` (section 7.5).
- *A field that holds a value* is absent when its bit of `present` is clear. Two structs have such
  fields, `ContinuousPin` and `DiscretePin`. Their optional fields are marked *optional 0*, *optional 1*
  and so on in the listing; bit *n* of `present: u32` set means that optional field *n* holds a value.
  When the bit is clear the field MUST be all zero (an empty `Bytes` for a byte field). A bit beyond the
  last optional field MUST be clear.

A descriptive field that says nothing is empty: an empty `unit` or `origin`, a null `DeviceType.data`.

**1.5 Names.** Every entry of a table begins with `name: Str` and `origin: Str`. `origin` is a source
position, `file:line:column`, and MAY be empty.

**1.6 Primitive views.** The pointer of a `Bytes` or a `List` whose length is 0 MAY be null; the `stride` of such a list still obeys V1. The primitive views are:

| Struct | Fields | Size |
| --- | --- | --- |
| `Str` | `pointer: *const u8` @0, `length: usize` @8. UTF-8, no terminator; the pointer is never null. | 16 |
| `Bytes` | `pointer: *const u8` @0, `length: usize` @8. Immutable bytes. | 16 |
| `List<T>` | `pointer: *const T` @0, `length: usize` @8, `stride: usize` @16. Element *i* is at `pointer + i·stride`. | 24 |
| `Layout` | `size: u32` @0, `alignment: u32` @4, `fields: List<Field>` @8 | 32 |
| `Field` | `name: Str` @0, `leaf: u32` @16, `offset: u32` @20, `count: u32` @24 | 32 |

`leaf` is one of `BOOL` 1, `U8` 2, `U16` 3, `U32` 4, `U64` 5, `I8` 6, `I16` 7, `I32` 8, `I64` 9, `F32`
10, `F64` 11, all little-endian, `TEXT` 12, text of one byte per element, and `TEXT_INDEX` 13, with
the size and alignment of a `U32` (1.7). A **real** is a field of leaf `F64`. A **boolean at byte 0** is a field
of leaf `BOOL` and offset 0. The crate ships the layouts `BIT`, `BYTE`, `F64` and `NONE`.

A field of leaf `TEXT` holds UTF-8 text: one byte per element, `count` the capacity in bytes, the bytes after the
text zero. A reader stops at the first zero byte, and a writer ends the text at the first zero inside the text it is given; a field with no zero byte holds text of its whole capacity. A
writer cuts the text at a character boundary to fit the capacity. Bytes up to the first zero that are not UTF-8
are an error for the reader, never a guess. The crate reads and writes such a field with `TextLeaf`.
*(PARA REVISÃO, pending user review)*

**1.7 Record layouts.** A **record layout** is the `Layout` of a pin flagged `RECORD_STREAM` or of a
trace. Its fields are the leaves of the record, each named by its path in the value (`st.Data.n`,
`bits[3]`, `t.0`), the names a host prints a column with. Two leaves have no number to give.

- **The text index.** A field of leaf `TEXT_INDEX` holds an unsigned index, `U32`, into the texts the producer
  kept for that field. The solvers and the owner deliver the index unchanged and read none of it. The
  texts are not in the shape (a shape depends on structure only, 3.2): a host reads them from the
  metadata the producer gave it, outside this contract. A record whose text is fixed has no `TEXT_INDEX` leaf
  and no field: the stream and field names carry it. The index is below the number of texts the
  producer kept; a value past it is a defect of the producer, and the host names the field. A field of
  leaf `TEXT_INDEX` MUST have `count` 1.
- **An enum without `Repr` as a field.** The record carries the **tag** of the
  variant, a field of the least unsigned leaf that holds the number of variants, at the field's own
  path, then one field per leaf of each variant, at the path `<field>.<Variant>.<leaf>`, each at an
  offset of its own. The leaves of the variant the tag names hold the payload; the leaves of the other
  variants are zero and are **absent**. A variant with no payload has the tag alone. An enum of one
  variant has no tag. A tag of more than 64 levels (`#[repr(uN)]`, `N` from 65 to 128, of an enum with `Repr` or
  without) is a field of leaf `U64` and `count` 2, the low word first, as an integer of that width is
  laid out; it holds the low `N` bits of the discriminant.

## 2. Library and device type

```rust
#[repr(C)] pub struct Library {
    pub size: u32,                          // @0
    pub minor: u32,                         // @4
    pub name: Str,                          // @8
    pub build: Str,                         // @24
    pub device_types: List<DeviceType>,     // @40      size 64
}

#[repr(C)] pub struct DeviceType {
    pub name: Str,                          // @0
    pub default_shape: *const Shape,        // @16
    pub data: *const c_void,                // @24
    pub create: CreateFunction,             // @32
    pub destroy: DestroyFunction,           // @40
    pub evaluate: EvaluateFunction,         // @48
    pub react: ReactFunction,               // @56      size 64
}

#[repr(C)] pub struct ParameterValue { pub discrete_pin: u32 /* @0 */, pub bytes: Bytes /* @8 */ }   // size 24
#[repr(C)] pub struct Created { pub status: u32 /* @0 */, pub instance: *mut Instance /* @8 */,
                                pub shape: *const Shape /* @16 */ }                                // size 24
#[repr(C)] pub struct Instance { _opaque: [u8; 0] }
#[repr(C)] pub struct FailureMessage { pub code: u32 /* @0 */, pub length: u32 /* @4 */,
                                       pub text: [u8; 248] /* @8 */ }                              // size 256
```

**2.1** A library MUST export the symbol `piperine_abi_1`, a function of no argument, with the C calling convention
(`extern "C"`), that returns a pointer to a `Library`. The library, its device types and their default shapes MUST stay valid and
unwritten until the process ends. A library MAY export symbols of other contracts; the transpiler's
`piperine_derive_3` is one, and is not part of this specification.

**2.2** `default_shape` MUST be a valid shape (section 10). It is the shape of an instance created
with an empty list of values.

**2.3** The four entry fields MUST NOT be null. A device type that has no function, or no reaction,
points the entry at code that returns `FAULT`.

**2.4** `data` is the producer's own and is not interpreted by the solver.

**2.5** A `ParameterValue` gives initial bytes to one parameter. `discrete_pin` is the index of that
parameter in `discrete_pins` of the *default shape*. Its bytes MUST have the size of that pin's layout, which is **the
short form**; for an array parameter the bytes have one of two sizes. The short form is the size of one
element: every element starts with those bytes. **The long form** is the size of one element times
`element_count`: element *e* starts with the bytes from `e · size` to `(e + 1) · size`, in the order of the
elements. Any other size is refused by the caller before `create`, and the refusal names the parameter and the
sizes it would accept. A parameter's identity is its name
(3.3); `create` takes an index because both parties hold the default shape, where each name has one
index, and no string need be compared per call.

## 3. The shape

```rust
#[repr(C)] pub struct Shape {
    pub size: u32,                                                   // @0
    // pins
    pub continuous_pins: List<ContinuousPin>,                        // @8
    pub discrete_pins: List<DiscretePin>,                            // @32
    pub event_pins: List<EventPin>,                                  // @56
    // the analog tables
    pub terms: List<Term>,                                           // @80
    pub limits: List<Limit>,                                         // @104
    pub small_signal_sources: List<SmallSignalSource>,               // @128
    pub crossings: List<Crossing>,                                   // @152
    pub operating_point_variables: List<OperatingPointVariable>,     // @176
    pub traces: List<Trace>,                                         // @200
    // code
    pub functions: List<Function>,                                   // @224
    pub reactions: List<Reaction>,                                   // @248      size 272
}
```

**3.1** A shape MUST be complete: the byte length of every read and write, and the validity of every
index and partial, are decidable from the shape alone.

**3.2** A shape depends on structure only. A producer SHOULD return one shape to every instance of
equal structure. A shape other than a default shape MUST stay valid until the last instance created
with it is destroyed.

**3.3** A parameter is identified, within its device type, by its name. Every shape of a device type
MUST have, for each parameter of the default shape, exactly one parameter of equal name, equal layout
and equal element count, and no other parameter. The caller checks this when `create` returns (section
8.2).

**3.4 Contracts.** Every table has a one-sentence contract: what the solver MUST do for an entry of the
table. Entries with different contracts are in different tables.

| Table | The contract |
| --- | --- |
| `continuous_pins` | Solve the pin's unknown, and give code its value. |
| `discrete_pins` | Hold the net's bytes; change them only at a microstep; say what changed. |
| `event_pins` | Mark the microsteps in which the net fires, and run the reactions it triggers. |
| `terms` | Add the value, through the term's operator, to the equation of one unknown and subtract it from another's. |
| `limits` | Hold an iterate between Newton iterations, and do not converge while it differs from the device's proposal. |
| `small_signal_sources` | Read as zero in every solve; in the source's small-signal analysis, inject the strength through the declared partials. |
| `crossings` | When the value goes from non-positive to positive between accepted solutions, locate the instant and fire an event. |
| `operating_point_variables` | At each accepted solution, store the value for the host to read by name. |
| `traces` | Deliver every record that an evaluation wrote, whatever becomes of the step. |
| `functions` | Call the code when its kind's schedule requires, and never otherwise. |
| `reactions` | Call the code when an event that triggers it fires, and queue its commits. |

The field `linkage` of the three pin tables has its own contract: put the pin on the net the linkage
names (section 5).
