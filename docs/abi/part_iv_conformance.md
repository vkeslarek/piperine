# Part IV. Conformance: validation, versioning, threading, error reporting

This part is normative. The words MUST, MUST NOT, MAY and SHOULD are used as in RFC 2119. "The solver" means the three solver crates together; "the producer" is whoever built a library or a shape; "the caller" is the code that calls an entry point. A section is cited as `ABI §n.m`.

## 10. Validation

A shape MUST pass every rule below before the solver interprets it. The rules are checked in this
order, so that no list is walked before it is known to be readable and no constant is interpreted
before it is known. Each rule is one sort of defect, and the right column lists every case of it.

| # | Rule | A shape is refused when |
| --- | --- | --- |
| V1 | `UnreadableList` | a list's stride is under the element's size, breaks its alignment, or its pointer is misaligned |
| V2 | `UnrecognizedConstant` | a constant is outside the group its field allows, or a flag or presence bit is not defined |
| V3 | `IndexOutOfRange` | an index is past the end of what it indexes: (a) a table; (b) the elements of an array, which includes `WHOLE_ARRAY` on a single value; (c) the bytes of a layout, for a field or for the byte range of a commit site |
| V4 | `NotApplicable` | something is set where the listing says it MUST be zero: (a) an optional field whose presence bit is clear; (b) `Read.element` on an aspect that is not of a discrete pin; (c) an index on an aspect that names no table; (d) `port_position` on a linkage that is not `PORT`; (e) `WHOLE_ARRAY` in a `Read.element` of `DISCRETE_PIN_CHANGED` |
| V5 | `LinkageNotAllowed` | a linkage kind is used in a table that the table of section 5 does not give it |
| V6 | `LinkageRepeated` | (a) the port positions are not the integers from 0, each once; (b) two parameters have one name |
| V7 | `ValueNotAsRequired` | bytes do not have the form their use requires: (a) a partial's write or read byte is not the start of a real; (b) a tolerance or bound of a term (its state tolerance, maximum delay or two compaction tolerances) or of a crossing names a discrete pin without a real at byte 0; (c) a `WHERE_CONDITION` pin has no boolean at byte 0; (d) an initial value is not the length of one element, or, on an array pin, of every element; (e) an element count is 0 |
| V8 | `AccessNotAllowed` | a read, a write or a commit target is outside the table and the six conditions of 7.3, which include the one writer of each kernel aspect of a `CONVOLUTION` term (condition 5); or a function writes both a pin and an analog table (7.2); or a function write or a commit site targets a pin of linkage `PARAMETER` (5.2) |
| V9 | `LimitCorrection` | a function writes a limit and a term (a) without `OWNS_LIMIT_CORRECTION`, or (b) with it and a partial against that limit |

That is nine rules. Eight of them have twenty-four cases between them, counting the three of V1 and the
three of V2; the ninth, V8, is the table of 7.3, of sixteen rows and six conditions, one
sentence of 7.2 and one of 5.2.

Before V1, a shape whose `size` is under the size of the `Shape` the reader knows is refused as V1 (there is no
table to walk), and a function or reaction frame whose `size` is under the frame the device reads is answered
`FAULT` with no message, as 11.3 does for `Library` and as `CommitQueue` is checked.

**Checks that need more than one shape** are made elsewhere:

- at load, before the first instance of a device type is created: its default shape passes V1 to V9, once;
- by the caller when `create` returns: the parameters of the created shape against those of the default
  shape (3.3, 8.2);
- at bind: one writer per net; one writer per written facet of an analog table (a term's value and delay, a
  strength of a small-signal source, a crossing value, an operating-point variable, a limit's value and proposed
  value, a kernel aspect), each by one function, the second refused naming the table, the entry and the two
  functions; the
  discrete pins read by the kernel, steady-gain and response functions of a `CONVOLUTION` term in the
  parameter cone (7.3, condition 4); equal layouts on a net; an array
  pin on an array net of the same element count, and on a window of its own length (5.1); loops only
  through nets flagged `RELAXED_LOOP_ALLOWED`; the encodability of session nets (5.3).

### Checking a library from outside

This part of the chapter is informative. The command `piperine abi-check <library>` opens a device library as the solver does, makes
instances of each device type, calls their entries at drawn points, and prints one line per check, with the section it holds.

| Section | What of a device is checked |
| --- | --- |
| 2.2 | the default shape passes V1 to V9, and is the shape of an instance created with no value |
| 2.3 | the four entries of the device type are there |
| 2.5 | each parameter takes its default bytes in the forms allowed, and the instance is the one no value makes |
| 3.2 | the shape of an instance is the same after its entries ran and after another instance ended |
| 3.3 | the parameters of a created shape are those of the default shape |
| 8.1.1 | a call that fails comes back with `FAULT`; a device that ends the process instead ends the command, whose last line names the entry |
| 8.1.2 | an entry does not keep a pointer it was given |
| 8.1.3 | an entry reads and writes through pointers of any alignment, inside the length the shape gives |
| 8.1.4 | a message goes with a status that allows one, is UTF-8, and is no longer than its field |
| 8.2 | `create` answers `OK` with an instance and a valid shape, or `FAULT`, and keeps no pointer into the values |
| 8.3 | an instance destroyed takes nothing with it that another uses |
| 8.4 | a function gives the same bytes for the same reads, any NaN counting as any NaN, and its partials are its finite differences |
| 8.5 | a reaction gives the same commits for the same reads, each inside its site |
| 8.6 | a commit names an element its target has, and comes no earlier than its site promises |
| 12.2 | two instances made alike give the same, one after the other and at the same time on two threads |
| 12.5 | an instance called and destroyed on other threads than its own gives the same |
| 12.6 | `create` called from several threads gives the same instances |

A line ends in one of four verdicts: *passed*, *failed* with what was seen, *not applicable* when the device has nothing the section
speaks of, and *not exercised* when no call showed whether the section is kept. The last is no pass. A pass holds for the points tried.
A library built from MSL and one written by hand are judged alike.

These sections are never seen, and the command prints each as not exercised, with the reason:

| Section | Why no call shows it |
| --- | --- |
| 1.1 | a struct laid out otherwise is read as other values, so it shows as another failure or as none |
| 2.1 | the loader finds the symbol; that the library stays valid until the process ends is not seen |
| 11.3 | the loader refuses the library first |
| 11.5 | the loader refuses the library first |
| 12.3 | a commit made after its call returned reaches no queue the command still holds |
| 12.7 | state a library keeps shows only when a result depends on it, which 8.4, 8.5 and 12.2 judge |
| 12.8 | a thread that still runs after `destroy` leaves nothing to read |

The other rules bind the solver, or say what a word means. Whether a device computes the right physics is no rule of this document, and
no line speaks of it.

## 11. Versioning

**11.1** The major version is the suffix of the symbol `piperine_abi_1`. The minor version is
`Library.minor`. Until the first release the contract is unreleased: it is at major 1 and minor 0 and changes in
place. A compiled library can never be loaded against another contract than the
one it was built with: the sources of `piperine-abi` are hashed into the keys of the transpiler's cache, and a library is opened only if its bytes hash to what the cache recorded.

**11.2** After the first release, a minor version MAY append a field to a struct of the first two
classes below, add a constant to a group, and add a table at the end of `Shape`. It MUST NOT change
anything else.

| Class | Members | Rule |
| --- | --- | --- |
| Passed by pointer, with `size` | `Library`, `Shape`, `FunctionFrame`, `ReactionFrame`, `CommitQueue` | A reader MUST NOT read a field at or beyond `size`. A field not reached is absent, and the version that appends a field MUST state what its absence means. |
| Element of a `List` | every table entry, `DeviceType`, `Read`, `Partial`, `CommitSite`, `ParameterValue` | The producer's `stride` governs. A reader skips what lies beyond the element it knows, and MUST refuse a list whose stride is under that element (V1). |
| Embedded by value, without `size` | `Str`, `Bytes`, `List`, `Layout`, `Linkage`, `Write`, `Created`, `ArrayView` | Frozen. A change is a major version. |

**11.3** A loader MUST refuse a library whose `size` is under the `Library` it reads, or whose `minor`
is newer than its own. An unrecognized constant from a newer producer is refused by V2, naming it. An
older device never receives a constant it does not know, because everything it is given was declared by
its own shape.

**11.4 Two worked cases**, for a field appended to `CommitQueue` after a release.

- *Older solver, newer device.* The solver passes a `CommitQueue` whose `size` stops before the new
  field. The device sees that `size` does not reach it and treats it as absent; a device that cannot
  work without it returns `FAULT` with a message.
- *Newer solver, older device.* The device was compiled with the shorter struct and never reads the
  new field. The solver MUST NOT depend on the device using it.

For a field appended to a table entry, an older solver reads a newer library by skipping the tail of
each element; a newer solver refuses an older library's list. This asymmetry is the rule.

**11.5 The revision.** While the contract is unreleased and changes in place (11.1), `piperine-abi` carries a
revision number, `REVISION`, raised at every change of the sources of its `raw` module; a test of the crate holds
the number to a digest of those sources, recorded beside each number. Every producer writes `piperine-abi r<N>` in
`Library.build`, `<N>` the `REVISION` it was built against: a Rust producer that links `piperine-abi` with
`RawLibrary::revised`, a producer in another language as the text itself. A loader MUST refuse a library whose
build string names another revision than its own, naming both, and one whose build string names none, naming the
string and its own revision: while the contract changes in place, a library that does not say which one it was
built against cannot be read (an element of an older `List` may be long enough for V1 and mean something else).
*(PARA REVISÃO, pending user review)*

## 12. Threading

**12.1** No two calls on one instance overlap. The caller serializes them.

**12.2** Calls on different instances MAY run on different threads at the same time. A library MUST
NOT have mutable global state.

**12.3** `commit` and `ArrayView.read` are called only inside the call that received them, on the
thread of that call.

**12.4** A shape, a library and a device type are immutable and MAY be read from any thread.

**12.5 Successive calls.** An instance is not bound to the thread that created it. Two successive calls on one
instance, `destroy` included, MAY come from two threads; the caller makes the end of the first happen before the
start of the second. A device MUST NOT keep for an instance anything that only one thread can use, such as a
thread-local value or a lock held from one call to the next.
*(PARA REVISÃO, pending user review)*

**12.6 Calls on no instance.** `piperine_abi_1` MAY be called, and `create` MAY be called for one device type,
from several threads at the same time. What `data` of a device type points to is reached by those calls at the
same time, so it is held to 12.2 and 12.4 as the device type is.
*(PARA REVISÃO, pending user review)*

**12.7 What a library may keep.** Mutable global state (12.2) is state of the library that one call leaves and
another call can find in its result. A library MAY keep the following, when access to it from several threads is
synchronized: a value built once and never changed; a cache whose entries depend on their key alone; and a count that no
result depends on beyond the text of a failure message. Code linked into a library, such as a firmware, is part of the library: its
static variables are shared by every instance, those of circuits that run at the same time included. State that
belongs to one instance is kept by the instance.
*(PARA REVISÃO, pending user review)*

**12.8 Threads of a device.** A device MAY start a thread for an instance. That thread makes no call to the
solver (12.3), and `destroy` MUST leave none that still reads the instance.
*(PARA REVISÃO, pending user review)*

## 13. Error reporting

| Where | What is reported |
| --- | --- |
| A shape refused by validation | the rule, the entry (table and name), its origin, and a detail |
| A shape refused against the default shape | the instance path, the parameter's name and what differs |
| `FAULT` from `create` | the build of the circuit fails with the device type, the code and the text of the message |
| `FAULT` from `evaluate`, on an analog function | the analysis fails with the instance path, the function's name and origin, the code and the text. A panic (below) of a function that writes operating-point variables and nothing else fails no analysis: those variables have no value at that solution, and the host's read of one fails with the text (6.5) |
| `FAULT` from `evaluate` on a digital function, or from `react` | the analysis fails with the tick, the instance path, the code and the text |
| A status that the entry or the context does not allow | a fault that names the instance, the entry and the status |
| A refused commit | the reaction fails with the instance path, the commit site and the reason |
| A non-finite value | error `E0507`, with the instance path, the entry and its origin |
| A `ParameterValue` of a size 2.5 does not allow | the instance path, the parameter's name and the two sizes it accepts |
| A refused host write | the instance path and the name of the where condition that does not hold; or the instance that would need another shape |

A device written in Rust with the crate's helpers meets 8.1.1 without effort: the generated entry
catches a panic and returns `FAULT` with code 0 and the panic's text.
