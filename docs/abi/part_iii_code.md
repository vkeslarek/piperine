# Part III. Code and aspects, entry points, execution rules

This part is normative. The words MUST, MUST NOT, MAY and SHOULD are used as in RFC 2119. "The solver" means the three solver crates together; "the producer" is whoever built a library or a shape; "the caller" is the code that calls an entry point. A section is cited as `ABI §n.m`.

## 7. Code, reads, writes and aspects

```rust
#[repr(C)] pub struct Read    { pub aspect: u32 /* @0 */, pub index: u32 /* @4 */, pub element: u64 /* @8 */ }  // size 16
#[repr(C)] pub struct Write   { pub aspect: u32 /* @0 */, pub index: u32 /* @4 */ }                              // size 8
#[repr(C)] pub struct Partial { pub write: u32, pub write_offset: u32, pub read: u32, pub read_offset: u32 }     // size 16

#[repr(C)] pub struct Function {
    pub name: Str,              // @0
    pub origin: Str,            // @16
    pub flags: u32,             // @32  function_flag::OWNS_LIMIT_CORRECTION 1
    pub reads: List<Read>,      // @40
    pub writes: List<Write>,    // @64
    pub partials: List<Partial>,// @88      size 112
}

#[repr(C)] pub struct Reaction {
    pub name: Str,                      // @0
    pub origin: Str,                    // @16
    pub flags: u32,                     // @32  reaction_flag::IRREVERSIBLE 1
    pub triggering_events: List<u32>,   // @40  indices into event_pins
    pub reads: List<Read>,              // @64
    pub commit_sites: List<CommitSite>, // @88      size 112
}

#[repr(C)] pub struct CommitSite {
    pub target: Write,          // @0   aspect DISCRETE_PIN_VALUE or EVENT_PIN_FIRED
    pub offset: u32,            // @8   the first byte commits through the site may write
    pub length: u32,            // @12  the number of such bytes; an event pin has none
    pub flags: u32,             // @16  commit_site_flag::REPLACES_PENDING 1
    pub minimum_delay: u32,     // @20  a discrete pin holding a real at byte 0, or NO_LEAST_DELAY      size 24
}
```

**7.1 Aspects.** An aspect is one facet of the entries of one table. *Reading* an aspect gives the
facet's present state, and *writing* it sets that state; an aspect never names two facets. Every aspect
names at most one table: eight aspects name none, the seven of the call environment and the step bound. `Read.index` and
`Write.index` index the aspect's table; for an aspect with no table the index MUST be 0.

`Read.element` chooses an element of an array and is taken only by the three aspects of a discrete pin;
it MUST be 0 elsewhere. It is 0 for a single value. For an array it is a constant element below the
element count, or `WHOLE_ARRAY` (`u64::MAX`), in which case the read holds an `ArrayView` (8.6). `WHOLE_ARRAY` is valid for `DISCRETE_PIN_VALUE` and
`DISCRETE_PIN_PREVIOUS` alone: the view answers `CHANGED` for each element, so a whole-array read of
`DISCRETE_PIN_CHANGED` adds nothing and is refused (V4(e), section 10).

| `aspect::` | Value | Table | Bytes | Read | Written |
| --- | --- | --- | --- | --- | --- |
| `CONTINUOUS_PIN_VALUE` | 1 | `continuous_pins` | 8 | the iterate; in a reaction, the accepted solution of its instant | — |
| `DISCRETE_PIN_VALUE` | 2 | `discrete_pins` | the layout | its bytes | its new bytes |
| `DISCRETE_PIN_PREVIOUS` | 3 | `discrete_pins` | the layout | its bytes before its latest change | — |
| `DISCRETE_PIN_CHANGED` | 4 | `discrete_pins` | 1 | 1 when it changed in this microstep | — |
| `EVENT_PIN_FIRED` | 5 | `event_pins` | 1 | 1 when it fired in this microstep | nonzero fires it |
| `TERM_VALUE` | 6 | `terms` | 8 | — | the term's value |
| `TERM_DELAY` | 7 | `terms` | 8 | — | the delay, in seconds, of a `DELAY` term |
| `LIMIT_VALUE` | 8 | `limits` | 8 | `x̂` | `x̂` |
| `LIMIT_PREVIOUS` | 9 | `limits` | 8 | the value held before this iteration | — |
| `LIMIT_AGE` | 10 | `limits` | 1 | 0 none held; 1 from the last accepted solution; 2 from the previous iteration, or held by the previous point of a sweep that this one starts from | — |
| `LIMIT_PROPOSED` | 11 | `limits` | 8 | — | `x` |
| `SMALL_SIGNAL_SOURCE_VALUE` | 12 | `small_signal_sources` | 8 | 0 | — |
| `SMALL_SIGNAL_SOURCE_STRENGTH` | 13 | `small_signal_sources` | 8 for `NOISE`, 16 for `STIMULUS` | — | the strength (6.3) |
| `CROSSING_VALUE` | 14 | `crossings` | 8 | — | the value |
| `OPERATING_POINT_VARIABLE_VALUE` | 15 | `operating_point_variables` | the layout | — | the value |
| `TRACE_RECORD` | 16 | `traces` | the layout | — | the record |
| `TIME` | 17 | — | 8 | the time of the solve or instant, in seconds; 0 where time does not exist | — |
| `FREQUENCY` | 18 | — | 8 | the frequency of the sweep point; else 0 | — |
| `EQUILIBRIUM` | 19 | — | 1 | 1 in an equilibrium solve, or an instant of one | — |
| `MINIMUM_CONDUCTANCE` | 20 | — | 8 | the continuation conductance; at rest, the session's | — |
| `SOURCE_SCALE` | 21 | — | 8 | the continuation scale of the independent sources; at rest, 1 | — |
| `TICK` | 22 | — | 8 (`I64`) | the last tick not after the instant | — |
| `HORIZON` | 23 | — | 8 (`I64`) | the last tick through which nothing that triggers the reaction, or that it reads, can change | — |
| `STEP_BOUND` | 24 | — | 8 | — | a **step bound**: the next transient step is at most this many seconds |
| `TERM_KERNEL_LAG` | 25 | `terms` | 8 | the lag, in seconds, at which the solver asks for the kernel of a `CONVOLUTION` term | — |
| `TERM_KERNEL_VALUE` | 26 | `terms` | 8 | — | the second integral `K` of the kernel at that lag (6.1.1) |
| `TERM_STEADY_GAIN` | 27 | `terms` | 8 | — | the integral of the kernel, its gain for a constant value (6.1.1) |
| `TERM_RESPONSE` | 28 | `terms` | 16 | — | the kernel's frequency response at `FREQUENCY`: the real part, then the imaginary (6.1.1) |
| `TERM_OUTPUT` | 29 | `terms` | 8 | what the operator of a term that names no pin gives at the solution (6.1.3) | — |

Aspects are numbered in the order they were added, and grouped by name, not by range. The
**facets** are named `<TABLE>_<FACET>`: aspects 1 to 16, the four facets of a `CONVOLUTION` term,
25 to 28 (6.1.1), and the output of a term that names no pin, 29 (6.1.3). The **call environment** is `TIME`, `FREQUENCY`, `EQUILIBRIUM`,
`MINIMUM_CONDUCTANCE`, `SOURCE_SCALE`, `TICK` and `HORIZON` (17 to 23): the values
that belong to one call and to no net. `TIME`, `FREQUENCY`, `MINIMUM_CONDUCTANCE`, `SOURCE_SCALE` and
`EQUILIBRIUM` are the language's `now()`, `freq()`, `gmin()`, `source_scale()` and `is_static()`. The language has no analysis `Static`: the equilibrium solve is `is_static()`.
`EQUILIBRIUM` is also what tells a `LAST_ACCEPTED` term's function whether a point has been accepted
(6.1.2 rule 2); no aspect is added for it.
The environment of an instant is not that of a solve: in an instant the two continuation values are at
rest.

The **step bound**, `STEP_BOUND` (24), is not part of the environment. It is a result of an analog function, like a
term's value, that needs no table because the solver keeps nothing for it but the smallest: the
language's `bound_step(dt)`. A function MAY write it more than once, each write with its own buffer. At
an accepted solution the solver takes the smallest of every step bound that the kept results of the
functions hold. Positive infinity bounds nothing; any other value MUST be finite and positive, and the
fault names the function.

**7.2 The two kinds of function.** A function is **digital** when it writes a pin and **analog** when it
writes none. A function MUST NOT write both a pin and an analog table or `STEP_BOUND`. The kind is not
stored: it is this definition, and `piperine-abi` implements it once for every consumer.

Every analog function a shape declares is called: its presence decides, not its writes. One that writes
nothing, or only traces (6.6), gives a solve no value, but its fault ends the run and its records reach
the host, so every solve needs it. A producer that has no such code to run declares no function, and
the device costs nothing.

| | Analog function | Digital function |
| --- | --- | --- |
| Called by | the analog solver | the digital solver |
| Called when | a solve needs one of its writes other than a trace, or it has none, and the bytes it reads differ from those of its last call: at most once per Newton iteration | at a microstep, in dependency order, when something it reads changed; once at the first instant of an analysis from initial values; and on the shadow store |
| Partials wanted | those against continuous pins, limits, small-signal sources and outputs, but those against a noise response, in an equation that is not a noise response's own, only in an analysis that injects noise; every one in a sensitivity analysis | none; every one in a sensitivity analysis |
| Statuses | `OK`, `FAULT` | `OK`, `FAULT`, and `RESHAPE` under 9.3 |
| A fault is reported with | the instance path, the function's name and origin | the tick and the instance path |

A **noise response** is a private continuous pin, or the output of a term that names no pin, whose equation reads only
the values of small-signal sources of kind `NOISE` and noise responses. A pin's equation is what the terms that count it
give; an output's is its term (6.1.3).

**Partials of a sensitivity along a trajectory.** A build that computes gradients (MSL §23.3) declares,
beside the partials against continuous pins, limits and small-signal sources, those against the discrete
pins through which a function reads a gradient param the run asks for, or a param derived from one; against
those through which it reads a real carrier; and against `TIME` where it reads it. Every function of such a
build declares them for what it reads of these, a function no asked param reaches too: an event moves the
time and what it commits for the whole circuit. A read that moves and has no declared partial is differenced
by the solver at the accepted values, or the run fails naming it; it is never taken as 0. A build for no
gradient declares none of these, and its code, its values and its cache key are those without them.

*A real rounded inside the code.* A difference reads a cast to a narrower float as a step: 0 for a small
move, with no diagnostic. The solver sees an `F32` that a digital function or a reaction writes to a net,
and refuses its derivative by name. It does not see an `f16` or an `f128`: a layout holds them as `U16` and
`U64`, integers to the solver, and an integer has the derivative 0. An author whose code rounds a real that
way knows that a gradient through it is 0, and says so to its users.

**7.3 Who may use an aspect.** A read, a write or a commit target outside this table is refused (rule
V8).

| Aspect | Analog function | Digital function | Reaction |
| --- | --- | --- | --- |
| `CONTINUOUS_PIN_VALUE` | read | — | read |
| `DISCRETE_PIN_VALUE` | read | read, write | read; commit target |
| `DISCRETE_PIN_PREVIOUS` | read | read | read |
| `DISCRETE_PIN_CHANGED` | — | read, under condition 1 | read |
| `EVENT_PIN_FIRED` | — | read, under condition 1; write | read; commit target |
| `TERM_VALUE`, `LIMIT_PROPOSED`, `SMALL_SIGNAL_SOURCE_STRENGTH`, `CROSSING_VALUE`, `OPERATING_POINT_VARIABLE_VALUE`, `TRACE_RECORD`, `STEP_BOUND` | write | — | — |
| `TERM_DELAY` | write, on a term whose operator is `DELAY` | — | — |
| `TERM_KERNEL_LAG` | read, under condition 4 | — | — |
| `TERM_KERNEL_VALUE`, `TERM_STEADY_GAIN`, `TERM_RESPONSE` | write, on a term whose operator is `CONVOLUTION`, under condition 4 | — | — |
| `TERM_OUTPUT` | read, under condition 6 | — | read, under condition 6 |
| `LIMIT_VALUE` | read, write | — | — |
| `LIMIT_PREVIOUS`, `LIMIT_AGE`, `SMALL_SIGNAL_SOURCE_VALUE` | read | — | — |
| `TIME`, `EQUILIBRIUM` | read | — | read |
| `FREQUENCY` | read | — | — |
| `MINIMUM_CONDUCTANCE`, `SOURCE_SCALE` | read | read | read |
| `TICK`, `HORIZON` | — | — | read |

Six conditions belong to the same rule.

1. *A change produces only an occurrence.* A digital function that reads `DISCRETE_PIN_CHANGED` or
   `EVENT_PIN_FIRED` MUST write nothing but `EVENT_PIN_FIRED`. A change is visible for one microstep,
   so a value computed from it would outlive what it was computed from.
2. *Untracked nets.* No function reads any aspect of a discrete pin flagged `UNTRACKED` or
   `RECORD_STREAM`, and a reaction reads only its value.
3. *No arrays in analog code.* An analog function MUST NOT read a discrete pin that is an array.

4. *A kernel is constant during an analysis.* A function that writes `TERM_KERNEL_VALUE` writes
   nothing else, for one term, and reads only `TERM_KERNEL_LAG` of that term and `DISCRETE_PIN_VALUE`.
   A function that writes `TERM_STEADY_GAIN` writes nothing else, for one term, and reads only
   `DISCRETE_PIN_VALUE`. A function that writes `TERM_RESPONSE` writes nothing else, for one term, and
   reads only `FREQUENCY` and `DISCRETE_PIN_VALUE`. None of the three declares a partial. That the
   discrete pins they read lie in the parameter cone is a property of the circuit, not of the shape:
   it is checked at bind (Annex D).
5. *One kernel per convolution.* Every term whose operator is `CONVOLUTION` has exactly one function
   that writes its `TERM_KERNEL_VALUE`, one that writes its `TERM_STEADY_GAIN` and one that writes its
   `TERM_RESPONSE`; a term of another operator has none.
6. *Whose output.* A function or a reaction reads `TERM_OUTPUT` only of a term that names no pin. A function that writes
   only what no solve needs (`OPERATING_POINT_VARIABLE_VALUE`, the strength of a `NOISE` source, `TERM_VALUE` and
   `TERM_DELAY` of terms that name no pin and that no solve reads) reads the output at the solution; every other
   function reads it at the iterate. A reaction reads it at the accepted solution of its instant.

Condition 3 costs no capability. The front end never emits such a read: for each array element that an
`analog` block reads, or that an operating-point variable a host asked for reads (6.5), it makes a
single-valued mirror, defined as that element, and the analog code reads the mirror.

**7.4 Partials.** A partial declares that the function computes ∂ `writes[write]` at byte
`write_offset` / ∂ `reads[read]` at byte `read_offset`. Both bytes MUST be the start of a real. The
partials of a function are exact on the declared pattern. The solver reads the pattern at bind and
never again.

**7.5 Commit sites.** A reaction makes commits only through its commit sites. A site names its target
as a `Write` does, and gives the byte range that commits through it MAY write; the range lies inside
the target's bytes, so it is empty for an event pin. `REPLACES_PENDING`: each commit through the site
removes every pending commit of the site. A site's index is its position in the reaction's
`commit_sites`; the producer numbers them in the source order of the commits (9.2).

*The least delay.* `minimum_delay` names a discrete pin holding a real at byte 0, the least delay in
seconds, or holds `NO_LEAST_DELAY`, which is `u32::MAX − 2` and promises nothing. The pin is a promise
that every commit through the site has a delay of at least the number of seconds it holds when the
commit is made. Its value MUST be constant during an analysis but for a host write: its net is a
parameter net or a session net, or is written by a function of the parameter cone, or is written by
nothing and linked by no `PORT` (it keeps its initial value). Bind refuses a pin that is none of these
(Annex D), and a shape that names a row past `discrete_pins` or a pin without a real at byte 0 is not
valid. A promise is kept while the value of the pin is at least one tick of the session; under one tick,
zero, a negative value and a NaN included, it promises nothing. A commit that breaks a kept promise is a
fault. The solver reads the pin from the store, so a host write that changes it changes the promise of
the commits made after the functions that compute it have run, in the instant of the write; the due time
of a commit already pending does not move.

## 8. Entry points

```rust
#[repr(C)] pub struct FunctionFrame {
    pub size: u32,                      // @0
    pub reads: *const *const u8,        // @8   one pointer per read
    pub writes: *const *mut u8,         // @16  one pointer per write
    pub wanted: *const u8,              // @24  one byte per partial: 1 when the caller wants it
    pub partials: *mut f64,             // @32  one real per partial, zeroed
    pub message: *mut FailureMessage,   // @40      size 48
}

#[repr(C)] pub struct ReactionFrame {
    pub size: u32,                          // @0
    pub reads: *const *const u8,            // @8
    pub commit_queue: *const CommitQueue,   // @16
    pub commit_queue_context: *mut c_void,  // @24
    pub message: *mut FailureMessage,       // @32      size 40
}

#[repr(C)] pub struct CommitQueue {
    pub size: u32,                      // @0
    pub commit: CommitFunction,         // @8       size 16
}

#[repr(C)] pub struct ArrayView {
    pub context: *const c_void,         // @0
    pub element_count: u64,             // @8
    pub element_size: u32,              // @16
    pub read: ArrayReadFunction,        // @24      size 32
}
```

| Type | Signature |
| --- | --- |
| `CreateFunction` | `unsafe extern "C" fn(*const DeviceType, List<ParameterValue>, *mut FailureMessage) -> Created` |
| `DestroyFunction` | `unsafe extern "C" fn(*mut Instance)` |
| `EvaluateFunction` | `unsafe extern "C" fn(*mut Instance, index: u32, *const FunctionFrame) -> u32` |
| `ReactFunction` | `unsafe extern "C" fn(*mut Instance, index: u32, *const ReactionFrame) -> u32` |
| `CommitFunction` | `unsafe extern "C" fn(context: *mut c_void, commit_site: u32, element: u64, offset: u32, length: u32, bytes: *const u8, after: f64) -> u32` |
| `ArrayReadFunction` | `unsafe extern "C" fn(context: *const c_void, element: u64, aspect: u32) -> *const u8` |

The statuses are `OK` 1, `FAULT` 2, `RESHAPE` 3 and `FINISH` 4.

The device has five entries (`piperine_abi_1`, `create`, `destroy`, `evaluate`, `react`) and the solver
two (`commit`, `ArrayView.read`). The struct `CommitQueue` is the reaction's handle on the run-time
area of the same name (annex C); the two share the name on purpose.

### 8.1 Rules common to every entry

**8.1.1** No entry may let a panic or an exception cross the boundary, in either direction.

**8.1.2** Every pointer of a frame is valid for the duration of the call only. The device MUST NOT
keep one.

**8.1.3** `reads[i]` and `writes[j]` carry **no alignment guarantee**. The device MUST read and write
through them by copy. `wanted` and `partials` are aligned arrays of `u8` and `f64`. Each read and write
buffer has exactly the byte length that the shape gives its aspect.

**8.1.4** The caller sets `code` and `length` of `message` to 0 before the call; the bytes of `text` beyond
`length` are undefined (the caller does not clear the 248 bytes on a hot path). The device writes `message` only
when it returns `FAULT` or `RESHAPE`: a code of its own choosing, and up to 248 bytes of UTF-8 text, its `length`
the number of bytes it wrote.

**8.1.5** A reader of a frame or of a `CommitQueue` MUST NOT read a field at or beyond its `size`
(section 11).

### 8.2 `create`

*Preconditions.* `device_type` is a live device type. Every value names a parameter of the default
shape and has the byte length of 2.5.

*Postconditions.* On `OK`, `instance` is non-null and `shape` is a valid shape that obeys 3.3. The
device has kept no pointer into the values. On `FAULT` the caller reads neither field and destroys nothing.

*Statuses.* `OK`, `FAULT`. A device type that cannot build an instance for these values returns
`FAULT`. `create` never returns `RESHAPE`: it returns the shape that fits the values.

*The caller's checks.* The caller (`DeviceHandle::create`) MUST refuse a value of another size than those of 2.5
before the call. It MUST validate the returned shape (chapter 10) and MUST check it against the default
shape as 3.3 requires, before any other call on the instance. These checks are the caller's, so that they
hold for a library written in any language; the Rust thunk on the device's side MAY repeat them to fail
earlier.

### 8.3 `destroy`

*Precondition.* No call on the instance is in progress, and none follows. *Postcondition.* The
instance is freed and its reference to its shape released.

### 8.4 `evaluate`

`evaluate(instance, index, frame)` runs `functions[index]`.

*Preconditions.* `index` is in range. The frame holds one read pointer per entry of `reads`, filled
with the bytes of that aspect; one write pointer per entry of `writes`; and `wanted` and `partials`
with one entry per entry of the function's `partials`. A write buffer holds the bytes that the last
call left in it, or the present state of the facet for a pin. There is one exception: the buffer of a
`TRACE_RECORD` is all zero at every call (6.6).

*Postconditions.* On `OK` the function has written every write buffer in full, but for a pin it does not change, which keeps
the present state of the facet, and `partials[p]` holds the
exact derivative for every `p` with `wanted[p] = 1`; an unwanted entry MAY be left zero.

*Purity.* The writes and the partials MUST depend only on the bytes read, except that where one of them is a NaN
another call of the same reads MAY give a NaN of another sign or payload: IEEE 754 leaves both to the operation
that makes it, and a caller MUST NOT depend on them. Every other value, the sign of a zero included, is the same
bit for bit. An instance MAY keep scratch and caches that nothing can observe. The solver relies on this to skip a call whose read bytes did not
change, to call twice, to call on a copy of its storage, and to call in any order. What a function depends on that is
not a pin (the time, the environment, a limit's held value, an operator's output) is a read like any other, so a
skipped call is exact for every device *(PARA REVISÃO)*.

*Statuses.* `OK` and `FAULT`; and `RESHAPE` from a digital function, under the two conditions of 9.3.

*Callers.* The analog solver calls the analog functions, inside solves and at accepted solutions. The
digital solver calls the digital functions, at instants and on the shadow store. The sensitivity
analysis calls both, with every partial wanted.
Section 7.2 has the schedule of each.

### 8.5 `react`

`react(instance, index, frame)` runs `reactions[index]`.

*Preconditions.* An event of `triggering_events` fired in the present microstep. The reads are those
of a snapshot taken before any reaction of the microstep ran. `commit_queue` and its context are valid
for this call only.

*Postconditions.* The reaction's only effect is the commits it made. It MUST be a function of its
reads: it carries nothing from one call to the next, except through discrete pins it reads and
commits to.

*Repetition.* The solver MAY call a reaction more than once in one microstep, with a smaller `HORIZON`
each time. Only the commits of the last call stand. A solver that differentiates a trajectory (MSL
§23.3) MAY also call it again with reads moved along the motion of the instant and a commit queue of its
own, whose commits never apply, are never observed and reach no log: the reaction, a function of its
reads, gives from them the sensitivity of what it committed. It does not do so to a reaction that carries
`IRREVERSIBLE`.

*Statuses.* `OK`; `FAULT`; `FINISH`, which ends the analysis after the present instant.

*`IRREVERSIBLE`.* A reaction whose effect the solver cannot undo, because it touches state outside the
run-time data areas, MUST carry this flag. The solver then never runs it ahead of the accepted analog
time, gives it an exact horizon, and calls it once.

### 8.6 `CommitQueue.commit` and `ArrayView.read`

`commit(context, commit_site, element, offset, length, bytes, after)` asks for a commit through
`commit_sites[commit_site]` of the calling reaction.

*Preconditions.* It is called inside the `react` call that received this queue. `offset` and `length`
lie inside the site's declared range. `element` is 0 for a single value and for an event pin, and below the
element count for an array. `after` is not NaN, and is at least the site's kept least delay (7.5).

*Effect.* With `after ≤ 0`, or a delay that rounds to no tick, the commit is due at the next microstep.
Otherwise it is due at microstep 0 of the tick nearest to the present time plus `after`. Positive
infinity is never due.

*Statuses.* `OK`, `FAULT`. A refused commit fails the reaction even when the device ignores the status.

`read(context, element, aspect)` returns the bytes of one element of an array, as the call's snapshot
has it, for `DISCRETE_PIN_VALUE`, `DISCRETE_PIN_PREVIOUS` or `DISCRETE_PIN_CHANGED`
(one byte). The pointer is valid until the call that holds the view returns.

## 9. Execution rules

**9.1 Order.** Digital functions run in dependency order, when something they read changed, and once
at the first instant of an analysis from initial values. A dependency loop is legal only through
nets flagged `RELAXED_LOOP_ALLOWED`. The order of the reactions of one microstep MUST NOT
be observable.

**9.2 Commits.** Commits to the same bytes that apply in one microstep are ordered by (the instant
each was made, the index of the reaction in `reactions`, the index of its commit site, the order of
the calls); the last is the value. The index of a commit site is its position in `commit_sites` of the
reaction, and a producer lists the reactions of a body, and the sites of each reaction, **in the order
of the commits in the source of the body**: two reactions that commit to one signal at one instant give
the value of the last reaction in source order. A commit
site stands for one commit statement of the source: a producer that runs the bodies of several instances
as one device MUST give each statement of each instance a site of its own. A commit
removes the pending commits of its own site, to overlapping bytes of the same element, that are due at
or after its own due instant. One writer is allowed per net, and per element of an array net: the
digital function that writes it, or the instance whose commit sites name it, or else the host.

**9.3 `RESHAPE` and `STRUCTURAL`.** There are two ways for a parameter to require another shape. A
parameter is `STRUCTURAL` when every change of it selects a shape; the producer knows this statically,
and the owner re-creates the instances on each accepted write without asking the device. A digital
function answers `RESHAPE` when one particular value of an ordinary parameter, or of a session net,
does not fit the present shape; only the device can tell.

`RESHAPE` is legal when two conditions hold together:

1. the function lies inside the parameter cone;
2. the call is made on the shadow store, to try a host write.

In every other call, and from any other entry, `RESHAPE` is a fault that names the function. Because
every host write to a parameter net or a session net is tried on the shadow first, a write that would
need another shape is found there. The owner refuses such a write inside a transient; between analyses
it destroys, re-creates and re-binds the instances.

A parameter of which only one part selects the shape (MSL §8.1.2: which variant an enum holds) is an ordinary
parameter and is not flagged `STRUCTURAL`. The producer declares a **where condition** (4.2, 9.4) that holds while
the parameter has the variant its shape was built for, named `variant of <parameter>`. A host write that changes the
variant is therefore refused by 9.4, whoever the host is; the owner that knows the design refuses it before that,
naming the param (MSL §23.1 rule 7). *(PARA REVISÃO)*

**9.4 Host writes and where conditions.** Before the solver accepts a host write to a parameter net or
a session net, it MUST run the parameter cone downstream of that net on a copy of the discrete store
and then read **every where condition of every instance** of the design. If any does not hold, the
write is refused, nothing changes, and the refusal names the instance and the condition's pin.

**9.5 Finite values.** A value that is not finite, in anything the present solve reads (a term, a
delay, a limit, a wanted partial, a kernel value, a steady gain, a response), fails the solve with the
instance, the entry and its origin. A
crossing value that is not finite fails nothing: it does not fire and the solver warns (`W0501`).
