# Annex E. The Rust authoring surface and the attributes

This annex is **normative for two crates**: `piperine-abi` (the builder, the specifications, the
traits and the lenses of a device written in Rust) and `piperine-abi-macros` (the attributes that
write the bookkeeping of such a device). It is **informative for the binary contract**: a device in
any other language ignores it, and nothing here adds a field, a constant or a rule to chapters 1 to
13. Every statement of the contract that the surface rests on is cited as `ABI §n.m`.

## E.1 The shape of the surface

A device written in Rust has three parts, and the surface gives each one a type.

| Part | Type of the surface | What the author writes |
| --- | --- | --- |
| The shape: the pins and the analog tables | `ShapeBuilder`, one specification per table | one specification per entry, added in order |
| The code: functions and reactions | `FunctionSpecification`, `ReactionSpecification`, the lenses | the specification of what each reads, writes and commits, and the method that computes it |
| The device | `DeviceImplementation` or `DeviceFactory` | `default_shape`, `create`, `evaluate`, `react` |

The author's code never touches a `#[repr(C)]` struct: `ShapeBuilder::freeze` builds the raw shape
(ABI §3) and validates it (ABI §10), the lenses read and write a call's frames (ABI §8), and the
thunks of `Thunk` are the `extern "C"` entries that call the device through them. The raw layout is
`piperine_abi::raw`, and `unsafe` lives only in `raw`, `thunk` and `caller`.

## E.2 The builder and the specifications

`ShapeBuilder::new()` starts an empty shape. Each of its methods takes one specification, appends
one entry to one table and returns the typed index of the entry. The order of the calls is the
order of the table, and a position is an entry's identity (ABI §1.3).

| Method | Specification | Index it returns |
| --- | --- | --- |
| `continuous_pin` | `ContinuousPinSpecification::new(name, linkage)` | `ContinuousPinIndex` |
| `discrete_pin` | `DiscretePinSpecification::new(name, layout, linkage)` | `DiscretePinIndex` |
| `event_pin` | `EventPinSpecification::new(name, linkage)` | `EventPinIndex` |
| `term` | `TermSpecification::new(name, operator, positive, negative)` | `TermIndex` |
| `limit` | `LimitSpecification::new(name)` | `LimitIndex` |
| `small_signal_source` | `SmallSignalSourceSpecification::new(name, kind)` | `SmallSignalSourceIndex` |
| `crossing` | `CrossingSpecification::new(name, event_pin)` | `CrossingIndex` |
| `operating_point_variable` | `OperatingPointVariableSpecification::new(name, layout)` | `OperatingPointVariableIndex` |
| `trace` | `TraceSpecification::new(name, layout)` | `TraceIndex` |
| `function` | `FunctionSpecification::new(name)` | `FunctionIndex` |
| `reaction` | `ReactionSpecification::new(name)` | `ReactionIndex` |

`ShapeBuilder::freeze` returns the `SharedShape`, or the `ShapeRefused` that says which rule was
broken: a typed read or write whose Rust type has not the byte length of its aspect (ABI §7.1), or
a rule of the validator (ABI §10). A shape is complete when it is frozen (ABI §3.1); a shape that
does not freeze is never handed to a solver.

A specification is built by chaining. Every specification takes `origin(text)`, the place the
entry was declared (ABI §1.5), and then the methods of its own table:

| Specification | Methods after `new` |
| --- | --- |
| `ContinuousPinSpecification` | `unit`, `hold_potential`, `potential_tolerance`, `flow_tolerance` |
| `DiscretePinSpecification` | `unit`, `flag(DiscretePinFlag)`, `initial_value(bytes)`, `element_count` |
| `TermSpecification` | `state_tolerance(ToleranceSource)`, `maximum_delay(ToleranceSource)`, `compaction_relative_tolerance(ToleranceSource)`, `compaction_absolute_tolerance(ToleranceSource)`, `interpolation(DelayInterpolation)` |
| `CrossingSpecification` | `time_tolerance(ToleranceSource)`, `value_tolerance(ToleranceSource)` |
| `FunctionSpecification` | `read::<T>`, `read_array`, `read_bytes`, `write::<T>`, `write_bytes`, `partial`, `partial_at`, `owns_limit_correction` |
| `ReactionSpecification` | `triggered_by`, `read::<T>`, `read_array`, `read_bytes`, `commit_site`, `irreversible` |

The other specifications have no method beyond `origin`. A **linkage** is a constructor of
`Linkage`: `private()`, `port(position)`, `parameter()`, the eleven session nets (`temperature()`,
`temperature_given()`, `resolution()`, `analysis_dc()`, `analysis_transient()`, `analysis_ac()`,
`analysis_noise()`, `start()`, `settle()`, `session_parameter()`, `analysis_dc_sweep()`), and the method `optional()`
after any of them (ABI §5). A **term operator** is `TermOperator::Direct`, `TimeDerivative`, `Delay` or `Convolution`
(ABI §6.1). A **term end** is `TermEnd::Pin(index)` or `TermEnd::Ground`; a
**tolerance source** is `ToleranceSource::SessionDefault` or `ToleranceSource::Pin(index)`.

A read is `Read::<aspect>(index)` and a write is `Write::<aspect>(index)`, one constructor per
aspect that ABI §7.3 allows; `Read::element(n)` and `Read::whole_array()` choose an element of an
array. The call environment is read with `Read::time()`, `frequency()`, `equilibrium()`,
`minimum_conductance()`, `source_scale()`, `tick()` and `horizon()`, and the step bound is written
with `Write::step_bound()`. The kernel of a `CONVOLUTION` term is read with `Read::term_kernel_lag(term)`
and written with `Write::term_kernel_value(term)`, `Write::term_steady_gain(term)` and
`Write::term_response(term)` (ABI §6.1.1); the response is written as `[f64; 2]`, the real part first. `FunctionSpecification::read::<T>` returns the `ReadPosition` of the
read and `write::<T>` the `WritePosition` of the write; `partial(write, read)` declares one entry of
`partials` (ABI §7.4), and `partial_at` the same between bytes inside a layout. A commit site is a
`CommitSiteSpecification` (`new(target, offset, length)`, `discrete_pin(pin, offset, length)`,
`event_pin(pin)`, then `replaces_pending()` and `minimum_delay(pin)`, the discrete pin that holds the least delay; ABI §7.5), and
`ReactionSpecification::commit_site` returns its `CommitSiteIndex`.

The type of a typed read or write is `PlainOldData`: a value of fixed size and no pointer, copied
by value because a frame gives no alignment (ABI §8.1.3). The shipped layouts are the statics of
`piperine_abi::layout` (`BIT`, `BYTE`, `F64`, `NONE`).

## E.3 The traits, the lenses and the thunks

`DeviceImplementation` is a device that has its own type: `default_shape()` is the shape at default
values, frozen once; `create(values)` makes an instance and its shape for the `ParameterValues` the
caller gave (ABI §8.2); `evaluate(function, frame)` runs the function at an index (ABI §8.4);
`react(reaction, frame)` runs a reaction (ABI §8.5) and, by default, returns `FAULT`. `DeviceFactory` is
the same contract over a `&'static` value instead of a type, so that one Rust type serves many
device types: its `create`, `evaluate` and `react` take the factory or the instance it made.
`Thunk::implemented::<D>(name)` and `Thunk::made(name, &factory)` turn either into the
`RawDeviceType` whose four entries are the `extern "C"` thunks, and `RawLibrary::revised` collects the
device types into the library that exports `piperine_abi_1` (ABI §2), naming the revision a loader requires
(ABI §11.5).

A device reports an error as a `Fault`: `Fault::new(code, message)` is a `FAULT`, and
`Fault::reshape(message)` (also `needs_another_shape`) is the status `RESHAPE` (ABI §9.3).
`Fault::unknown_function` and `Fault::unknown_reaction` are the fault of an index the shape does
not have, which the dispatch returns instead of a panic. A panic never crosses the boundary: the
thunks catch it (ABI §8.1.1). A reaction returns a `ReactionOutcome`, `Continue` or `Finish`.

The lenses are the copying views of a call's frame:

| Lens | Reads | Writes |
| --- | --- | --- |
| `FunctionFrameLens` | `read::<T>(position)`, `array(position)`, `with_bytes` | `write::<T>(position, &value)`, `with_write_bytes`, `partials(&gradient)`, `partial(n, value)`, `wanted(n)` |
| `ReactionFrameLens` | `read::<T>(position)`, `array(position)`, `with_bytes` | `commit_site(index)`, a `CommitSiteHandle` |
| `CommitSiteHandle` | | `commit(&value, after)`, `commit_bytes_at(offset, bytes, after)`, `fire(after)`, `element(n)` for an array |

A lens checks every position and every length against the frame and returns a `Fault` for what does
not fit; it never reads past a frame (ABI §8.1.5). `FunctionKind::of` is the kind of a function by
what it writes (ABI §7.2): defined once, for every consumer.

## E.4 The attributes

Seventeen attributes write the bookkeeping of a device from attributes beside the author's own
declarations: four **entries** that expand to code, and thirteen **helpers** that sit on a field or
a parameter and are read by an entry. An attribute is the shorthand of the builder calls of E.2
and of the frame unpacking of E.3, and its expansion is the author's code.

### E.4.1 Three rules

1. **An attribute adds inherent constants and methods to the author's own type, and nothing
   else.** No trait implementation, no new type, no `static`, no `unsafe`, no registration behind
   the author. The author's item is emitted unchanged, minus the helper attributes.
2. **The macro knows no catalogue of the ABI.** `#[read(continuous_pin_value(tables.p))]` expands
   to `Read::continuous_pin_value(tables.p)`. An aspect that does not exist, a linkage that does
   not exist, or an index of the wrong table is the compiler's own error on the author's token.
   The macro checks only what the compiler cannot: the shape of the declaration (E.4.4).
3. **Position is order.** The n-th `#[read]` parameter is `reads[n]`; the n-th `#[write]` is
   `writes[n]`; gradients fill `partials` in order, write by write. The n-th field of a table kind
   is entry n of that table. The n-th `#[function]` method is `functions[n]`, and the n-th
   `#[reaction]` method is `reactions[n]`.

### E.4.2 The table of the attributes

One row per attribute. The column *Keys* lists the closed set of its keys: a bare word is a flag
(`structural`), `key = …` is a field and `key(…)` is a list. `<aspect>(<index>)` stands for the
aspect form of a read, a write or a commit site: the aspect is the first argument and the index an
expression of the table's typed index. A key that is not in the set is error E10.

| Attribute | Kind | On | Keys | Generates |
| --- | --- | --- | --- | --- |
| `shape_tables` | entry | a struct whose fields are typed indices | | `declare(shape: &mut ShapeBuilder) -> Self`, one builder call per field |
| `continuous_pin` | helper | a field `ContinuousPinIndex` | `name = …`, `linkage = …`, `unit = …`, `hold_potential = …`, `potential_tolerance = …`, `flow_tolerance = …` | one `ShapeBuilder::continuous_pin` in `declare` |
| `discrete_pin` | helper | a field `DiscretePinIndex` | `name = …`, `linkage = …`, `layout = …`, `unit = …`, `initial_value = …`, `element_count = …`, `untracked`, `record_stream`, `relaxed_loop_allowed`, `structural`, `where_condition` | one `ShapeBuilder::discrete_pin`; each flag is a `DiscretePinFlag` |
| `event_pin` | helper | a field `EventPinIndex` | `name = …`, `linkage = …` | one `ShapeBuilder::event_pin` |
| `term` | helper | a field `TermIndex` | `name = …`, `operator = …`, `positive = …`, `negative = …`, `state_tolerance = …`, `maximum_delay = …`, `compaction_relative_tolerance = …`, `compaction_absolute_tolerance = …`, `interpolation = …` | one `ShapeBuilder::term` |
| `limit` | helper | a field `LimitIndex` | `name = …` | one `ShapeBuilder::limit` |
| `small_signal_source` | helper | a field `SmallSignalSourceIndex` | `name = …`, `kind = …` | one `ShapeBuilder::small_signal_source` |
| `crossing` | helper | a field `CrossingIndex` | `name = …`, `event_pin = …`, `time_tolerance = …`, `value_tolerance = …` | one `ShapeBuilder::crossing` |
| `operating_point_variable` | helper | a field `OperatingPointVariableIndex` | `name = …`, `layout = …` | one `ShapeBuilder::operating_point_variable` |
| `trace` | helper | a field `TraceIndex` | `name = …`, `layout = …` | one `ShapeBuilder::trace` |
| `device_code` | entry | an inherent `impl` block | `tables = …` | one index constant per function and reaction, `declare_code`, `evaluate_function`, `run_reaction` |
| `function` | entry | a method | `name = …`, `owns_limit_correction` | `<method>_specification`, `<method>_from_frame` |
| `reaction` | entry | a method | `triggering_events(…)`, `irreversible` | `<method>_specification`, `<method>_from_frame` |
| `read` | helper | a parameter, by value | `<aspect>(<index>)`, `element = …`, `whole_array` | one `read::<T>` of the specification and one `read::<T>(n)` of the frame |
| `write` | helper | a parameter `&mut T` | `<aspect>(<index>)` | one `write::<T>` of the specification and one `write(n, &value)` of the frame |
| `partials` | helper | a parameter `&mut [f64; N]` | `of = …`, `against(…)` | N `partial` calls: the gradient of one write; one `partials(&gradient)` of the frame |
| `commit_site` | helper | a parameter `CommitSiteHandle` | `<aspect>(<index>)`, `offset = …`, `length = …`, `minimum_delay = …`, `replaces_pending` | one `commit_site` of the specification and one `commit_site(n)` of the frame |

### E.4.3 What each entry does

**`#[shape_tables]`** is on a struct with named fields, each of a typed index and each with
exactly one table attribute (the nine of the table). It adds `declare`, which adds the entry of
each field to the builder in field order and returns the struct with the indices it got back. The
field's name is the entry's `name` unless `name = "…"` is written, and the entry's `origin` is the
field's `file:line:column`. A key that names another entry (`positive`, `negative`, `event_pin`,
and a tolerance source that is a pin) names a field **declared above** the one that writes it;
`GROUND` and `SESSION_DEFAULT` are written as the constants they are. A pin names its `linkage`,
which is the constructor of `Linkage` of the same name (`port(0)`, `parameter`, `private`, and a
method after it: `port(2).optional()`); a discrete pin, an operating-point variable and a trace
name their `layout`, a term its `operator` (`direct`, `time_derivative`, `delay`, `convolution`) and a
small-signal source its `kind` (`noise`, `stimulus`), each a word in snake case for the variant of
the same name. `initial_value` is a constant expression whose bytes the entry holds.

**`#[device_code(tables = T)]`** is on an inherent `impl` block of the device. It expands each
`#[function]` and `#[reaction]` method of the block, so that their specifications take the
`tables: &T` that the index expressions are written against, and adds to the same block:

- one **index constant** per function and per reaction, in source order, named for the method in
  capitals (`CURRENT` for `current`): its position in `functions` or in `reactions`;
- `declare_code(shape, tables)`, which adds every specification to the builder, functions and
  reactions in source order;
- `evaluate_function(&self, function, frame)` and `run_reaction(&self, reaction, frame)`, which call
  the unpacking of the code at an index; an index that names none is `Fault::unknown_function` or
  `Fault::unknown_reaction`, never a panic.

A device whose shape is fixed may leave `tables` out: the specifications then take no parameter and
the index expressions name associated constants of the device.

**`#[function]`** is on a method that takes `&self` and returns `Result<(), Fault>`. Each parameter
after `&self` has exactly one of `#[read]`, `#[write]` and `#[partials]`. It adds
`<method>_specification`, which declares the reads and the writes in parameter order with their
Rust types and then each gradient's partials, and `<method>_from_frame`, which reads each read from
the frame by copy, gives each write and each gradient a buffer, calls the method, and stores the
writes and the partials. `name = "…"` is the function's name in the shape (the method's name by
default); `owns_limit_correction` is the flag of the function of the same name.

**`#[reaction]`** is on a method that takes `&self` and returns `Result<ReactionOutcome, Fault>`.
Each parameter has exactly one of `#[read]` and `#[commit_site]`. `triggering_events(a, b, …)`
names the event pins that trigger it, each an expression of `EventPinIndex`, and is required. It
adds the same two companions: the specification names the triggering events, then declares the
reads and the commit sites in parameter order, and the unpacking reads each read, takes each commit
site as a `CommitSiteHandle` and calls the method. `irreversible` is the flag of the same name.

**`#[read(<aspect>(<index>))]`** is on a parameter taken by value. The Rust type of the parameter
is the byte length the shape declares, checked at `freeze` against the aspect's (ABI §7.1).
`element = n` reads one element of an array, and `whole_array` reads all of it into an
`RawArrayView` parameter; the two are never written together.

**`#[write(<aspect>(<index>))]`** is on a `&mut T` parameter that the function fills; the frame
stores it after the call.

**`#[partials(of = w, against(r1, r2, …))]`** is on a `&mut [f64; N]` parameter, the gradient of
the write `w` against the N reads listed, in that order: N entries of `partials` (ABI §7.4). An
entry of `against` is a read parameter's name, or `name[byte_offset]` for a real inside a layout,
and `of = w[byte_offset]` likewise. The caller may want fewer than N of them and the function may
write all (ABI §8.4).

**`#[commit_site(<aspect>(<index>), …)]`** is on a `CommitSiteHandle` parameter. The reaction
commits by calling `commit` (after `element(n)` for an array target) or `fire` on it. A site on a
`discrete_pin_value` names `length = n`, the bytes it commits; `offset` is 0 by default.
`minimum_delay = <pin>` (the `DiscretePinIndex` of a pin holding the least delay in seconds) and `replaces_pending` are the promises of the site (ABI §7.5).

### E.4.4 The ten errors

An attribute that is misused in one of these ways stops the build with its message, at the span of
the offending token. Each is a variant of `AuthoringError`; everything else is the compiler's error.

| Number | Misuse | Message |
| --- | --- | --- |
| E1 | a parameter other than `&self` with no ABI attribute; a field of a `#[shape_tables]` struct with no table attribute | `` `p` is in no table: add #[continuous_pin(...)], #[discrete_pin(...)], #[event_pin(...)], #[term(...)], #[limit], #[small_signal_source(...)], #[crossing(...)], #[operating_point_variable(...)] or #[trace(...)] `` for a field; `` `vd` is neither read nor written: add #[read(...)], #[write(...)], #[partials(...)] or #[commit_site(...)] `` for a parameter |
| E2 | two ABI attributes on one parameter; two table attributes on one field | `` `vd` has two ABI attributes; a parameter is one entry of one list ``; `` `p` has two table attributes; a field is one entry of one table `` |
| E3 | a gradient naming something that is not a parameter of the right list of this function | `` `x` is not a #[write] parameter of `current` ``; `` `x` is not a #[read] parameter of `current` `` |
| E4 | a gradient whose array length differs from the number of reads it lists | `` the gradient of `i` lists 3 reads and its type holds 2 `` |
| E5 | a parameter taken in the wrong mode | ``a write is a `&mut T`: the function fills it``; `a read is taken by value: the frame gives no alignment (ABI §8.1)` |
| E6 | a commit site in a function, or a write or a gradient in a reaction | `a function writes, a reaction commits (ABI §7)` |
| E7 | a reaction with no `triggering_events(...)` | `a reaction names the event pins that trigger it: #[reaction(triggering_events(...))]` |
| E8 | a return type other than the one of the kind of method | `a function returns Result<(), Fault>`; `a reaction returns Result<ReactionOutcome, Fault>` |
| E9 | no `&self` receiver, or a generic, `async` or `unsafe` method | `an ABI function is a plain method taking &self` |
| E10 | a key or a helper that is not in the closed set of its attribute | `` unknown key `colour`; `limit` takes: name `` |

## E.5 A resistor, by hand and by attribute

The two forms below are the same device. The second is the first with the bookkeeping written by
the attributes; the golden expansion of the second is the first, in shape and in bytes.

By hand:

```rust
impl ResistorTables {
    /// Adds the pins and the term of a resistor to `shape`.
    fn declare(shape: &mut ShapeBuilder) -> ResistorTables {
        let p = shape.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = shape.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let r = shape.discrete_pin(
            DiscretePinSpecification::new("r", &F64, Linkage::parameter()).initial_value(PlainOldData::as_bytes(&1.0e3_f64)),
        );
        let i = shape.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Pin(n)));
        ResistorTables { p, n, r, i }
    }
}

impl Resistor {
    /// What `current` reads, writes and differentiates.
    fn current_specification(tables: &ResistorTables) -> FunctionSpecification<'static> {
        let mut specification = FunctionSpecification::new("current");
        let p = specification.read::<f64>(Read::continuous_pin_value(tables.p));
        let n = specification.read::<f64>(Read::continuous_pin_value(tables.n));
        let r = specification.read::<f64>(Read::discrete_pin_value(tables.r));
        let i = specification.write::<f64>(Write::term_value(tables.i));
        specification.partial(i, p);
        specification.partial(i, n);
        specification.partial(i, r);
        specification
    }

    /// Unpacks the frame of `current`, calls it and stores its results.
    fn current_from_frame(&self, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let p = frame.read::<f64>(ReadPosition::at(0))?;
        let n = frame.read::<f64>(ReadPosition::at(1))?;
        let r = frame.read::<f64>(ReadPosition::at(2))?;
        let mut i = f64::default();
        let mut gradient = [0.0_f64; 3];
        self.current(p, n, r, &mut i, &mut gradient)?;
        frame.write(WritePosition::at(0), &i)?;
        frame.partials(&gradient)
    }
}
```

By attribute:

```rust
/// Where each entry of a resistor's shape is.
#[shape_tables]
pub struct ResistorTables {
    #[continuous_pin(linkage = port(0))]
    p: ContinuousPinIndex,
    #[continuous_pin(linkage = port(1))]
    n: ContinuousPinIndex,
    #[discrete_pin(linkage = parameter, layout = F64, initial_value = 1.0e3_f64)]
    r: DiscretePinIndex,
    #[term(operator = direct, positive = p, negative = n)]
    i: TermIndex,
}

#[device_code(tables = ResistorTables)]
impl Resistor {
    /// The current through the resistor and its gradient against `p`, `n` and `r`.
    #[function]
    fn current(
        &self,
        #[read(continuous_pin_value(tables.p))] p: f64,
        #[read(continuous_pin_value(tables.n))] n: f64,
        #[read(discrete_pin_value(tables.r))] r: f64,
        #[write(term_value(tables.i))] i: &mut f64,
        #[partials(of = i, against(p, n, r))] gradient: &mut [f64; 3],
    ) -> Result<(), Fault> {
        let v = p - n;
        *i = v / r;
        *gradient = [1.0 / r, -1.0 / r, -v / (r * r)];
        Ok(())
    }
}
```

In both forms the rest of the device is the author's code, which the attributes never touch: the
function that builds the shape (`ResistorTables::declare`, then `declare_code`, then `freeze`) and
the `DeviceImplementation` whose `evaluate` calls `evaluate_function`.
