# Module Libraries Design

Specification: `spec.md`. Read against `origin/all-join-round-4` at `2e9c801a9`. Every path below is of that
commit; T0 re-takes them on the `main` this feature starts on. Nothing here is implemented.

## 1. The shape of the work

Today: `Ir` → one `design.rs` + one `tables.bin` → one key → one `cdylib` → every body bound from it.

After: `Ir` → `LibraryPlan` (the units of the design) → per unit, one `unit.rs` + `tables.bin` → one key per
unit → one `cdylib` per unit, built at most once on the machine → every body bound from its own unit's
library.

A **unit** is what the solver binds as one device type: the body of an instance that runs as its own device,
or a fused domain. That border exists already: `Compiled` holds one `&'static RawDeviceType` per body
(`compiled.rs`, `modules`) and takes the ones of `extern` modules from other libraries
(`ExternalLibraries`). The solver, the netlist and the host read device types and never ask which file one
came from. The feature moves the border of the *crate* to where the border of the *device* is.

A library is found by the hash of what it was built from, as today. So the work is not a new notion of
identity: it is to print a unit so that its text holds nothing of the design around it, and to let the cache,
the build and the load handle many entries where they handled one.

## 2. What of a placement reaches a body today

Answered from the code and from two prints of `Bsim4` (`spec.md`, "Baseline").

| What | Where it goes | In the body's text? |
| ---- | ------------- | ------------------- |
| The module and its generic arguments | `BodyKey { module, instance }` (`elaboration/structure/structural.rs`): one body per pair | yes, it is the code |
| A key param's value (a structural param §8.1.2, a param an initial value reads) | `BodyKey::values`; the body is named `Name~p=v` and lowered with the value folded | yes, it is the code |
| Any other param: the options of a model card, `l`, `w`, `rgatemod` | a discrete pin of the shape; the value is given at `create` (ABI §2.5) and read from the frame | no |
| An `alias` the instance is placed through | `InstanceData::alias`, a derived record the back end does not read | no |
| The instance's name and path, the depth of the hierarchy, the number of instances | `InstanceData`, the flat table; the body has none of it | no |
| The nets an instance is bound to | `InstanceData::nodes`, `nets`; a pin's `Linkage` names a port by its place in the body | no |
| The width of an array of nets, a generated count | a generic argument or a key param | through the key |
| A function or a closure given as a param | interned beside the templates; the param holds its number and selects the body (`structure/callables.rs`). What the closure captured of settable params is params of the instance | the code of the function, yes; its number, see §3.4 |
| Instances above that stand for several copies | `BodyKey::multipliers`, `Name~copies=M` | through the key |
| A host value read as a constant below one instance | `BodyKey::host`, `Name~at=path`: a body for that instance alone | through the key; the path is in the name |
| A source position | `IrOrigin { file, line, column }`, printed `file:line:column` with the file's base name | yes: a position is part of what a pin and a fault say |
| A `str` value | a place in `Ir::texts`, the table of the whole design | yes, see §3.4 |

So the unit is **the IR body**: a module, its generic arguments and the values of its key params, as
`BodyKey` already makes it. Nothing new is keyed. The two prints confirm it for the heaviest case: the module
`bsim4` is the same 3.2 MB from two designs but for the two lines of §3.4 row 1.

## 3. The unit

### 3.1 `LibraryPlan` (`piperine-plan`)

A side table beside `FusionPlan`, built by `LibraryPlan::of(&Ir, &[Option<BodyPlan>], &FusionPlan, &DerivePlan)`.
It reads all four and writes none.

```
LibraryPlan { units: Vec<LibraryUnit>, of_body: Vec<Option<UnitId>>, of_domain: Vec<UnitId> }
LibraryUnit { root: UnitRoot, closure: UnitClosure }
UnitRoot    = Body(BodyId) | Domain(usize)
```

The rule, whole:

1. A body is a unit when an instance of it runs as its own device (it has a plan, it is not external, and
   the fusion plan leaves at least one of its instances out), or when it derives a param of a child
   (§5.2).
2. A fused domain is a unit.
3. Nothing else is.

Units are listed bodies first, in body order, then domains, in the fusion plan's order: the order of the
compile report and of the first error (ML-P3 AC 8, ML-P5 AC 6).

Before rule 1 drops the unit of a body that only runs fused, the task reads every caller of
`Modules::module` (`piperine-plan/src/netlist.rs` lines 174 and 196 bind and count unfused instances;
`piperine-api/src/external_records.rs` reads an `extern` instance) and of `Compiled`'s module list. If a
caller needs the device type of a body no instance binds, that caller is the finding and ML-P4 AC 2 is
decided on it.

### 3.2 `UnitClosure` (`piperine-plan`)

What a unit's code reaches of the design-wide arenas, each in the order its root first reaches it:

- **types** (`Ir::types`): by the types of the body's params, pins, locals and expressions, and of the
  functions below;
- **functions** (`Ir::functions`): what `LibraryPrinter::reached` computes today for the whole design,
  taken per body;
- **aggregates**, **wide constants**, **texts**: the entries the body's constants and expressions name.

The order is that of one walk of the body (params, nodes, branches, locals, the `analog` block, drives,
events, reactions, the remaining sites in the order `BodyData` lists them), each function walked where it is
first called. It is a function of the body alone, so it is the same from any design (ML-P2 AC 5).

For a domain the root is its member bodies in the order of their first member; the walk is the same.

### 3.3 `UnitPrinter` (`piperine-transpile/src/print/unit.rs`)

Replaces `LibraryPrinter::source` and `LibraryPrinter::tables`. One unit becomes one crate:

```
// unit Bsim4, generated by piperine-transpile. Do not edit: edit the model.
use ...;                       // the imports the text names
<the types of the closure>     // TypeItems over the closure, not over the Ir
<the functions of the closure> // ExpressionPrinter::function, in closure order
pub mod bsim4 { ... }          // LibraryPrinter::body, unchanged
<the derive functions>         // §5.2
pub fn library_tables_() ...   // include_bytes!("tables.bin")
pub extern "C" fn piperine_abi_1() ...
```

`LibraryPrinter::body`, `AnalogPrinter`, `DigitalPrinter`, `ShapePrinter` and `ExpressionPrinter` are not
changed: they print one body's module from its plan today. What changes is what stands around the module.
ML-P2 AC 6 holds that by a diff against today's print.

`PrintedUnit { name, source, tables }` replaces `PrintedDesign`. `Transpiler::printed` returns one per unit;
`Transpiler::source` (one text for a design) goes, and the tests that read it read a unit's.

### 3.4 What names the design in a body's text today, and what becomes of each

| # | Leak | Seen where | After |
| - | ---- | ---------- | ----- |
| 1 | The body's index owns its section of the table file (`tables.shape_pins(body.id().index())`, `library_tables_().pins(3)`) | the two lines that differ between the two prints of `bsim4` | A body unit has one body: owner 0. In a domain's unit the owner is the member body's ordinal in the unit |
| 2 | The header and `RawLibrary::of(design, ...)` name the top and its position | lines 1, 2 and the last block of `design.rs` | They name the unit: the body's module name, or `fused` |
| 3 | Every type of the design is printed (`TypeItems::new(ir)`) | `OptionGstrE` is printed with `Bsim4`, which does not use it | The types of the closure |
| 4 | The functions are those the whole design reaches, in arena order | `is_some` comes before `or` in one print and after it in the other | The functions of the closure, in closure order |
| 5 | A module or struct name that clashes takes the body's index (`{snake}_{index}`) | `library.rs`, `Self::body` callers | The clash is resolved inside the unit: one body, so the generated suffix is fixed |
| 6 | A domain's device types are named `fused:<k>`, `k` its index in the design | `FusedUnitPrinter::device_name` | `fused` and `fused:tracked`; the bind takes them by their place in the unit's library |
| 7 | `piperine_derive_3(k, ...)` indexes the design's derive plan | `print/derive.rs` | §5.2 |
| 8 | A `str` value is its place in `Ir::texts`; a comparison of two texts in order, and a `panic` of a computed text, print the whole table (`ExpressionPrinter::held_text`) | `print/expression.rs` | Stays (Q4 (a)). The unit's closure lists the texts it names; when the list is not empty the report says "its text holds places of the design's text table" |
| 9 | The body's name when its key holds a number of the design (a function value) or a path (`~at=`) | `structural.rs`, `body_name` | Stays: the name is the device type's name, which messages print. Reported with row 8 |

Rows 1 to 7 are removed: the unit's text is then a function of the body and of what it reaches. Rows 8 and 9
stay and cost a build when the number moves, never a wrong library, because the number is in the text and
the text is the key. The corpus test (§3.5) holds `std::spice` free of both.

Positions (`file:line:column`) are not a leak: they are what a pin's `origin` and a fault print. They make a
module a new unit when its lines move (`spec.md`, "Edge Cases").

**If Q4 is answered (b).** The texts the standard library's modules write as values take the first places
of every design's table, in the order of their paths and positions. The list is computed from the embedded
`std` when it is first read and held by a test against the sources. A unit of the standard library then
names the same place in every design. It adds one table and one rule ("the standard library's texts come
first") and nothing in the generated code.

### 3.5 The corpus test

A target of `piperine-transpile`: for every module of `std::spice` that elaborates with its default params,
two tops are written by the test: the module alone; and the module under an `alias` with two params set,
placed twice inside a cell placed twice, beside a module that brings other types, functions and a text
record, in a file of another name. The test prints both and compares the unit's source and tables. A row
that differs prints the module and the first differing line.

It reads only the print (no compiler), so it runs in the time of two front-end passes per module. It is the
test that keeps a later change of a printer from bringing a design index back.

## 4. The cache

The layout stays and its unit of account changes from a design to a unit:

```
<cache>/rust/abi-<key>/libpiperine_abi.rlib
<cache>/rust/runtime-<key>/libpiperine_runtime.rlib           (§8.1)
<cache>/rust/<key>/{unit.rs, tables.bin, <dll prefix>unit<dll suffix>, manifest, warnings}
<cache>/rust/<key>.lock                                        (shared while held, as today)
<cache>/rust/<key>.build                                       (exclusive while building, §7.2)
<cache>/rust/external-<sha256>/<sha256>.<ext>
```

- **The key** is `Transpiler::cache_keys` applied to a unit: the unit's source, its `tables.bin`, the runtime
  files, `rustc -vV`, the flags, the ABI files. Nothing of it is new.
- **The manifest** gains one line, `unit: <name>`, so a listing of the cache and a refusal name what an
  entry holds. `CacheManifest::parse` refuses a manifest without it, so an entry of the old layout is not
  taken for a unit: its key could not be asked for anyway, since the text it was built from is no unit's.
- **A design has no key and no entry.** It is the list of its units' keys, computed at each open. Nothing
  is stored per design, so nothing per design can go stale.
- **The hash check** is the one of `Loaded::open`, per unit: the library's bytes against the manifest
  before the open; a failure removes the entry and builds once more (ML-P3 AC 6).
- An entry of the layout before this feature is an entry the bound removes when its turn comes. No
  migration.

## 5. What crosses the border of a module

| What | Today | With one library per unit |
| ---- | ----- | ------------------------- |
| **Fusion** | A domain is one module of the design's library: one kernel per member body, a schedule table per instance, two device types | The domain is a unit (§5.1). Its text is the design's own (its schedule is the design's nets), so it is built when the domain changes, as today |
| **Gradients, `sens`** | `BodyPlan::differentiated(body, &reads.body(id))`: a body's functions declare partials against the reads the request names in that body | A unit's text follows its own reads only (§5.3) |
| **Derived params** | `piperine_derive_3`, one function per binding of the design's `DerivePlan` | In the placer's unit (§5.2) |
| **The table file** | One `tables.bin`, a section per body by index and per domain | One per unit |
| **Shared types and functions** | Printed once for the design | Printed in each unit that reaches them. They are source, monomorphized where used: the same machine code in each library, no call across libraries |
| **Printed nodes, probes** | Read by name from the circuit the netlist builds and from each shape | Unchanged: a shape is a body's |
| **Records** | A stream is a pin of the body's shape; the host reads its layout from the shape and its texts from the `Ir` | Unchanged. The text index a record carries is a place in the design's table (§3.4 row 8) |
| **Faults and their positions** | The position is a text in the body's code; the solver names the instance; a member of a fused unit names itself from the unit's tables | Unchanged: all three are the unit's own or the solver's |
| **The shape check** | `Compiled::bind` compares each device type's default shape with the plan | Unchanged, per unit |
| **`extern` modules** | A library per path, copied by content hash | Unchanged |

No call crosses two libraries at run time. Two unfused bodies never called each other: each is called by the
solver through `DeviceType.evaluate` and `react`, function pointers already. What was one crate and is now
several shared only source that is generic or small and that each library compiles for itself.

### 5.1 The rule that decides fused or separate

There is no new rule. `FusionPlan` decides, per instance, whether it runs as a member of a domain or as its
own device (`FusionExclusion` says why for each one left out). `LibraryPlan` follows: the code of a member
is its kernel inside the domain's unit, where the compiler inlines it into the unit's loop; the code of an
instance left out is its body's unit. A digital design that fuses whole is one unit, one library, built as
it is today, with the same inlining. The Verilator-class path is untouched.

What changes for digital designs is a removal: a body all of whose instances are fused has no unit of its
own, so its standalone module (printed and compiled today beside the kernel, and never bound) is not built.

A domain's unit is the design's by nature, so a changed digital top rebuilds it. That is today's cost. The
kernels being a function of their bodies alone, a later feature could build them once; this one does not
(it would put a call across libraries inside the hot loop).

### 5.2 Derive functions belong to the placer

A derived param is `ChildValue::Expression`: an expression over the params of the *placer's body*, kept in
that body (`Body::child_params`). `DerivePlan` lists it per instance, and `DerivePrinter` prints one
function per instance binding today. The expression is the body's, so:

- `UnitPrinter` prints, in the unit of body `B`, one function per `(child, param)` of `B` that holds an
  expression, in that order, and the export `piperine_derive_4(k, params, out)` with `k` that order's place.
  The suffix is raised because `k` means another thing.
- `DeriveBinding` gains `unit: UnitId` and `function_index` becomes the place in that unit. The host's call
  (`Compiled::derive`) takes the binding, not a bare `k`.
- A body that runs nothing and derives a param (a top with params) is a unit with no device type (ML-P4
  AC 5). `LibraryPrinter` already prints a library with an empty module list.

One function per `(child, param)` of the body serves every instance of that body.

### 5.3 Gradients

`GradientReads::body(id)` is empty for a body the request names no read of, and `BodyPlan::differentiated`
with empty reads is `BodyPlan::of` to the byte (`transpiler.rs`, "With no read it is `new`, to the byte").
So the unit of such a body has the plain run's text and key. A gradient by `r` of a resistor builds the
resistor's differentiated unit and finds `Bsim4`; a gradient by `toxe` builds a second unit of `Bsim4`,
once per distinct set of reads. `sens` goes through the same reads.

## 6. Load and bind

`Compiled` holds `units: Vec<LoadedUnit>` in place of one `entry` and one `loaded`:

```
LoadedUnit { unit: UnitId, entry: CacheEntry, loaded: Loaded, report: UnitReport }
UnitReport { name: String, key: Key, outcome: Found | Built, compile: Duration, library_bytes: u64, notes: Vec<String> }
```

`Compiled::bind` walks the bodies as today and takes each device type from its unit's library (place 0; a
domain's two at places 0 and 1), then runs `ShapeCheck::first_difference` against the plan as today.
`modules`, `units`, `fusion`, `unit_plans`, `derived` and the `Modules` impl keep their types: nothing
downstream of `Compiled` changes.

`CompiledReport` keeps its totals and gains `units: Vec<UnitReport>`; `rustc_invocations` is their sum and
`cache_hit` is "no unit built". `Compiled::source_path` and `entry` (one path, one entry) become per unit;
`SessionBuilt` carries the list. `CompileTiming` (api) gains the rows. The announce callback of
`compile_announced` is called once, before the first build (A4).

A library is mapped once per path by the system loader, so two designs of one process share a unit's
mapping. `Loaded::open` leaks one handle per open today ("one per distinct design"); it becomes one per
distinct unit, which a long-lived host (a Python sweep, the test processes) holds far fewer of.

## 7. Building

### 7.1 `BuildPool` and `BuildBudget` (`piperine-transpile/src/build.rs`)

`Transpiler::compile` prints every unit, makes every key, looks every one up, and hands the absent ones to
the pool:

- sorted by source size, largest first (ML-P5 AC 3);
- a worker starts the next unit when fewer than `jobs` run and the running estimates plus its own fit
  `memory`, or when nothing runs (ML-P5 AC 2). The estimate is A5;
- on the first failure no new unit starts; the running ones finish; the error returned is the failing unit
  that is first in plan order (ML-P5 AC 6);
- the pool is scoped threads, one per running compiler, each blocked on its child. No new dependency.

`BuildBudget` reads `PIPERINE_BUILD_JOBS` and `PIPERINE_BUILD_MEMORY` through `Settings`, parsed as
`CacheLimit::parse` parses. The tests' fixtures set `PIPERINE_BUILD_JOBS=1`, as they set the cache
directory: a test binary already runs several designs at once.

The bound holds inside one process. Across processes the lock of §7.2 keeps two from building the same unit;
it does not bound their sum. A machine-wide bound would be a second mechanism (a token file per GiB); it is
left out and named in §13.

### 7.2 `BuildLock`: one builder per key

Today two processes that miss the same key both build, and `Cache::place` discards the loser's copy. With
shared units that is the common case: every process of a test run needs `Resistor` first.

`Cache::build` takes `<key>.build` exclusively (`File::lock`, as `ProvisionLock` does for a toolchain)
before it stages, and looks for the entry again once it holds the lock: a process that waited finds it and
builds nothing (ML-P5 AC 4). The system releases the lock when its holder ends, so a builder that dies frees
the next one to build (AC 5). The lock file is removed with the others by `Cache::sweep`.

Inside one process, two threads that need one unit meet on the same lock.

### 7.3 Eviction

`Cache::fit_the_bound` is unchanged: least recently used entries no process holds, until the entries fit.
The unit of account is smaller and shared, which changes two things: a model used by many designs is marked
used by each of them, so it stays; and a design holds a shared lock on every unit it loaded, as it held its
one entry.

## 8. The fixed cost of a library

### 8.1 The runtime as a library built once

The runtime (`runtime.rs` and 27 files, 525 kB, among them `piperine-numbers`) is written into every entry
and compiled inside every library: 1.82 s when nothing of it is used. It names nothing of the design
(`crate::runtime::` and `super::` only), so it builds as a crate of its own:

- `Cache::runtime(key, make)`, the twin of `Cache::abi`: `runtime-<key>/libpiperine_runtime.rlib`, keyed by
  the runtime files, the ABI key, `rustc -vV` and the flags;
- a unit is built with `--extern runtime=...` and does not declare `pub mod runtime;`; the unit's text names
  `runtime::` as before;
- the runtime's own key replaces the runtime files in a unit's key.

Measured on the resistor design: 4.90 s to 2.54 s per library; the runtime library costs 11.9 s once.

What it may cost is speed: a runtime function that is neither generic nor small was inlined inside the one
crate and is a call across crates now. The values cannot change (no fast-math, no contraction: the same
operations in the same order). So the task measures `digital_bench` and the buck first and marks `#[inline]`
on what the profile names; ML-P7 AC 2 withdraws the change if a gate still fails.

This keeps the arrow of `CLAUDE.md`: generated code links `piperine-abi` and the embedded runtime. The
runtime is still embedded source, built by the transpiler; only when it is compiled changes.

### 8.2 Debug information

`Rustc::FLAGS` gains `-C strip=debuginfo` and loses `-C debuginfo=1` (Q3 (a)); `PIPERINE_DEBUG_INFO=1` puts
the line tables back and is part of the flags, so of the key. Sizes are in `spec.md`. The 256 MiB stack for
the compiler (`RUST_MIN_STACK`), needed for the scopes of debug information, is kept: T18 measures whether
it is still needed without them and says so.

## 9. Measurement and expected gains

`compile_bench` gains the series `models` (ML-P1); `gains.md` gets a section per task that lands.

| Case | Today (measured, processor time) | Expected after phase 1 | Why |
| ---- | -------------------------------- | ---------------------- | --- |
| `bsim4top`, cold | 129.4 s | 125 to 135 s (two more libraries, 1.9 s each until §8.1) | the same code is compiled |
| `bsim4top`, warm | 11.6 s | 11.6 s | the front end |
| A value of the top changed | 11.6 s (the text of the design is the same: found) | 11.6 s | no change |
| An instance of a module already built added | 11.6 s (found) | 11.6 s | no change |
| A module not yet built added to the top (a resistor) | 129 s: `Bsim4` again | 11.6 s + 2.5 to 4.9 s | only the resistor's unit is built |
| `bsim4card` after `bsim4top` | 129 s | 11.6 s + the resistor | `Bsim4` is found |
| The same model in every test of a suite | built once per design | built once | |
| Run time, buck and digital | baseline | within 3 % | no call path changes |

The first two edit rows show where today's cache already works: a design whose printed text is the same.
Checked: the baseline's top with both sources at another value, the transistor at another `l`, `w` and
`rgatemod`, and a second transistor and a third source added, prints the same `design.rs` and `tables.bin`
and has the baseline's key. The gain is every edit that adds or changes a module (the user's own module
beside a model is the common one), and every other design on the machine.

With `sc-lazy-faults` the 105 s of `Bsim4` becomes about 53 s; this feature then removes that 53 s from
every build but the first.

The 11.6 s that remain are the front end (8.9 s) and the plan and print (1.9 s) of a 4 600-line model, in a
`dev` binary with the front end optimized. T1 takes it with a release binary and by stage. It is the floor
of this feature and the subject of Q5.

## 10. Phase 2: shipped units (ML-P8)

Phase 1 leaves a library that is self-contained, found by a hash, checked by a hash before it is opened and
by its shape after. Shipping one is then three additions.

**The key in two parts.** A unit's key hashes its *content* (source, tables, runtime, ABI sources, flags)
and its *builder* (`rustc -vV`). The local cache keeps the whole key. The shipped units are found by the
content part and the host's target: the user's compiler, which may be absent, has no say in it.

**The bundle.** `piperine bundle` (Q7) elaborates a top per placeable module of a package, takes its units
from `LibraryPlan`, builds them and writes `bundle/<target>/<content key><dll suffix>` and a manifest: unit
name, content key, target, SHA-256 of the library, the compiler, and the notice files of the package. Which
units: every module that elaborates with its defaults, and each value of a key param whose type has at most
16 values (an enum, a `bool`). A unit outside the bundle (other generic arguments, a differentiated unit, a
fused domain) is built on the user's machine.

**The lookup.** Local cache; then the manifest the binary embeds; on a hit there, the file is fetched from
the release (or the mirror, as `PIPERINE_TOOLCHAIN_MIRROR` works for the toolchain), hashed, compared with
the manifest, and placed in the local cache as an entry whose manifest says who built it. Then it is an
entry like any other. A mismatch removes the file, warns with both hashes and builds locally.

| Topic | Decision | Reason |
| ----- | -------- | ------ |
| Platform | one bundle per target of `Toolchain::PINNED` | the targets the pinned toolchain exists for |
| CPU | the target's baseline, as a local build has (no `target-cpu` in `Rustc::FLAGS`) | a shipped unit is what the user's machine would build with the same compiler |
| C library | built against an old glibc, as the Python wheels are (manylinux) | a library built on a new glibc does not load on an older one |
| Size | 0.4 to 3.4 MB per unit without debug information, 0.66 MB for `Bsim4` compressed; about 25 to 40 MB per target for `std::spice` | measured on two units; the total is an estimate until the bundle exists |
| Fetched or packaged | fetched on first use (Q6 (a)) | a wheel that carries 40 MB for the one model a user places is the worse trade |
| Trust | SHA-256 per file, embedded in the binary | the model `toolchain.rs` has; a signature adds a key to manage and protects nothing the hash in the binary does not |
| Fallback | the compiler, by the phase 1 path | a missing or refused file never stops a run that a compiler can serve |
| Licence | the bundle holds `std/spice/NOTICE` verbatim; `piperine info` names it | ngspice's Modified BSD licence, clause 2: binary redistribution reproduces the notice |
| What still needs `rustc` | a user's module with behavior; a module at arguments or key values not bundled; a gradient; a fused domain; a top with behavior or derived params | their code does not exist before the user writes the design |
| The last bit | the same as a unit built by the pinned compiler; a transcendental still calls the user's `libm` at run time | Appendix C.2.4: exposure 2 is unchanged, exposure 3 (a literal folded by the compiler) becomes the release's compiler |

A design of standard models under a top without behavior then needs no compiler: no 200 MB toolchain, no
first build. That is the product reason for phase 2.

## 11. Documents

| Document | Change |
| -------- | ------ |
| `docs/abi/part_i_packaging.md` §2.1 | "the transpiler's `piperine_derive_3` is one" names `piperine_derive_4`. One sentence added, informative: the device types of one circuit may come from any number of libraries |
| `docs/abi/part_iv_conformance.md` §11.1 | "hashed into the keys of the transpiler's cache": the key is a unit's. No rule changes |
| `docs/abi/part_iv_conformance.md` §11.5 | Phase 2 only: a library the transpiler builds writes `piperine-abi r<N>` in `Library.build`, so a shipped library is checked by 11.5 like any Rust producer's; the sentence on the transpiler's build string goes |
| `docs/abi/annex_d_solver_phases.md` | "For a compiled design, the transpiler compares the default shape of every device type": unchanged in meaning; "of each of its libraries" |
| `docs/spec/appendix_c_implementation.md` C.2.4 | Item 2: the key is a unit's. Phase 2: item 3 names the release's compiler for a shipped unit. Informative; no normative part moves |
| `docs/book/` | No listing moves (A4). The paragraph that says a design is compiled and cached gains one sentence: each module is compiled once. Phase 2 adds a short section on shipped models. Both go through the Book review gate |
| `README.md` | "A design becomes Rust, then machine code, cached by the hash of its source": per module |
| `ARCHITECTURE.md` | The `transpile` row and "The compile path at scale": a unit, its library, `LibraryPlan` in the side-table list |
| `CLAUDE.md`, `ROADMAP.md`, `GAPS.md` | The orchestrator's, at the close: the pipeline picture, the cache sentence of "Build and test", the row of V31 |

## 12. Alternatives

| Alternative | Why not |
| ----------- | ------- |
| Key a library by the module's source and arguments, not by its printed text | It would skip the front end too, and it is wrong the day a printer, the plan or the std changes without the source changing. The printed text is what the compiler sees; hashing it cannot be stale |
| One library per design, with `rustc`'s incremental compilation | Incremental state is per crate and per compiler session, is not shared between designs, is large, and does nothing for a second design |
| One `rlib` per module, linked into one `cdylib` per design | The link of a design would still run on every changed top, the units could not be shipped as loadable files, and a design could not share a mapping with another |
| A threshold: only large modules get a library | A constant to tune and a second path to test; small modules would still be rebuilt together (Q1) |
| Kernels built once per body and called from the fused unit | A call across libraries in the hot loop of a digital run |
| A process-wide table of texts shared by every library | It fixes §3.4 row 8 by changing what a `str` value is on the host's side, in every reader of a record and a param |

## 13. Risks

| Risk | Sign | Answer |
| ---- | ---- | ------ |
| A design of many distinct unfused modules pays the fixed cost many times | `distinct100` fails ML-P6 AC 7 | §8.1 takes the fixed cost to about 0.1 s; if the gate still fails the figures go to the user with Q1 (b) |
| A printer brings a design index back into a unit | the corpus test fails naming the line | §3.5 |
| The runtime as a library slows a run | `digital_bench` or the buck | ML-P7 AC 2 |
| Many compilers at once exhaust memory | the group peak of `primitives10` | the budget of §7.1; two processes are bounded each, not together |
| The cache fills ten times faster in entries | the bound removes units in use by tomorrow's run | §8.2 makes an entry a tenth of the size; the bound and its setting are unchanged |
| Tests that pin `design.rs`, the cache layout or `rustc_invocations` | red at the first build | re-pinned exactly, each listed in the task that moves it |
| `sc-lazy-faults` and this feature edit `print/analog/**` and `library.rs` | a conflict at the merge | this feature starts after it lands (T0) |
| A stale `.build` lock left by a crash on a file system without locks | a build that waits for ever | `File::lock` failing is `TranspileError::Cache`; the wait prints the unit and the lock file after 10 s |

## 14. What the feature removes

- `design.rs` as the crate of a design, `PrintedDesign`, `LibraryPrinter::design`, `design_with_derive_plan`
  and `printed*`; `Transpiler::source` for a whole design.
- The design as a cache entry and the design's key.
- The print of every type of the design in every library, and of functions in arena order.
- The body index as the owner of a table section; the generated names that carry a body index.
- The standalone module of a body that only runs fused.
- The second build of a unit by a process that lost the race, and the copy it threw away.
- The 525 kB copy of the runtime's source in every cache entry (§8.1), and 7.6 MB of the standard library's
  debug information in every library (§8.2).
- The design index in `piperine_derive_3`, and one derive function per instance where one per placement of
  the body serves.
- For a design of standard models under phase 2: the compiler.

## 15. First cut of the tasks

Sizes: S is a change of one type with its tests; M a new type or a change across one crate; L a change
across crates with pinned texts to move. The order is the order of dependence; tasks on one line of a phase
may run in parallel lanes.

| # | Task | Size | Needs |
| - | ---- | ---- | ----- |
| **Phase 0: ground** | | | |
| T0 | Re-take every path and figure of this design on the starting `main` (after `spec-closure` and `sc-lazy-faults`) | S | |
| T1 | `compile_bench` series `models` and the `EDIT` lines; `baseline.md` under `quiet.sh` with a release build, per stage | M | T0 |
| T2 | Run baselines: `buck_closed_loop`, `buck_long`, `digital_bench`; the raw records of three twins kept for ML-P6 AC 2 | S | T0 |
| **Phase 1: a closed unit** | | | |
| T3 | `UnitClosure`: types, functions, aggregates, wides, texts a body reaches, in its own order | M | T0 |
| T4 | `LibraryPlan`: the units of a design; the readers of `Modules::module` checked (ML-P4 AC 2) | M | T3 |
| T5 | `UnitPrinter` for a body: header, closure items, module, tables with owner 0, `piperine_abi_1`; the diff test of ML-P2 AC 6 | L | T3 |
| T6 | Derive functions per placer body, `piperine_derive_4`, `DeriveBinding::unit`; the host's call | M | T5 |
| T7 | The fused domain as a unit: member ordinals, `fused` and `fused:tracked` by place | M | T5 |
| T8 | The corpus test over `std::spice`; the count of units that hold a text place or a callable number (Q4) | M | T5 |
| **Phase 2: many libraries** | | | |
| T9 | The cache entry of a unit: `unit.rs`, the manifest's `unit:` line, `Cache::owns` | S | T5 |
| T10 | `BuildLock`: one builder per key; the two-process test | M | T9 |
| T11 | `BuildBudget` and `BuildPool`; the settings; the admission tests | M | T9 |
| T12 | `Transpiler::compile` over units; `Compiled` over `LoadedUnit`s; bind and shape check per unit; `CompiledReport::units` | L | T4, T6, T7, T10, T11 |
| T13 | The api and the cli: `CompileTiming` rows, `SessionBuilt`, what `piperine build` prints | S | T12 |
| T14 | Remove `LibraryPrinter::design*`, `PrintedDesign`, `Transpiler::source`; move the tests that read them; re-pin the pinned texts exactly | M | T12 |
| T15 | The counting test of ML-P3 AC 2 to 4 and ML-P4 AC 6 with a stand-in compiler | S | T12 |
| **Phase 3: the fixed cost** | | | |
| T16 | The runtime as a library built once (`Cache::runtime`), behind the run-time measurement; `#[inline]` where the profile names it | M | T12, T2 |
| T17 | No debug information by default, `PIPERINE_DEBUG_INFO`; the size assertions | S | T12 |
| T18 | Whether the 256 MiB compiler stack is still needed; the memory estimate of A5 checked on five units | S | T17 |
| **Phase 4: the close** | | | |
| T19 | The gates of ML-P6 under `quiet.sh`; `gains.md`; the suite measurement of AC 9 | M | T16, T17 |
| T20 | The documents of §11 but the Book; the Book's sentence, its artifact and the user's review | S | T19 |
| T21 | The full gate, once; the independent Verifier | M | T20 |
| **Phase 5: shipped units (only if Q6 is yes; its own approval)** | | | |
| T22 | The key in two parts; the lookup order; no compiler looked for when nothing is to build | M | T21 |
| T23 | `piperine bundle`: the units of a package, the manifest, the notices | M | T22 |
| T24 | Fetch on first use, the hash check, `--offline`, the mirror; the fallback and its warning | M | T22 |
| T25 | The release job per target on an old glibc; the manifest embedded; the guard of ML-P8 AC 9 | M | T23 |
| T26 | The parity twins on shipped units against units built locally (ML-P8 AC 8); `Library.build` with the revision; ABI §11.5 | S | T24, T25 |
| T27 | The Book's section and the README; the user's review | S | T26 |

Phases 0 to 4 are 22 tasks: 8 S, 12 M, 2 L. T3, T1 and T2 start together; T5 is the one long pole before
T12; T10 and T11 are independent of the printers and can be written while T5 to T8 are.
