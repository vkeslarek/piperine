# Front End Scaling Design

**Spec**: `.specs/features/front-end-scaling/spec.md`
**Status**: Draft, refined 2026-12-10 by an agent while the user was away. Read on
`feature/digital-performance-refine` at `6a8d37489`; T1 re-takes every path on the `main` that holds
`spice-models` phases 0 and 9.

## 1. The shape of the work

The compile path is `Session::open` (`crates/piperine-api/src/session.rs`):

```
Design::load            read, parse, POM, name resolution              linear today
Types::check_model      the whole model                                 passes 1, 3, 5
Types::check(top)       the top's tree                                  passes 1, 3, 5
Elaborator::run_with    POM to Ir                                       passes 1, 2, 4, 6
Transpiler::new         Ir::check, BodyPlan per body, FusedUnits::of    passes 7 to 10
Transpiler::source      the Rust text                                   passes 7, 12, 13 (its size)
Cache, rustc, load      key, build, dlopen, shape check                 passes 12, 13
PlanNetlist::circuit    the bind into a circuit                         passes 7, 8, 11
```

The pass numbers are those of the spec's table. Three kinds of change close them:

1. **A keyed lookup where a scan stands** (passes 1 to 4, 6 to 11). The data and the answers stay; a side table
   built once answers in O(1) or O(log n). No output changes.
2. **Data out of the Rust source** (passes 12, 13). What grows with the design leaves the text `rustc` parses,
   type-checks and optimizes, and becomes bytes the library reads. The generated code changes form; what it
   computes does not.
3. **Bytes per element** (FS-P6). What the host holds per element comes down to 3 KiB. Amended 2026-12-11
   (spec A18): FS-P6 holds the measured bound under 16 GiB on the 24 GB laptop; 3 KiB and 5 GiB are
   `front-end-memory`'s (§7.1).

The order is: measure (Phase 1), the front end (Phase 2), the plan and the bind (Phase 3), the generated code
(Phase 4), then two rounds of profile-and-close at 100 000 and 1 000 000 (Phases 5 and 6). The rounds exist
because each wall hides the next: the measurement of this refinement found pass 3 only after an experiment
removed pass 1, and pass 10 only at 100 000. Phase 7 is the compact model (§12, amended 2026-12-10): one large
analog device on the same path, with one kind of change more: **a bound on what one generated function holds**.

## 2. Rules every index follows

- **A side table, never the POM.** An index over the POM is a field of `Design` beside `Design::tables()`
  (`pom/design.rs`, a `OnceLock`), or a table in `pom/index.rs` ("computed once at the end of the build"). It
  holds ids, never a copy of an authored node; nothing in the module and instance tree is written. This is the
  UNBREAKABLE rule of `CLAUDE.md`.
- **Built from a frozen design.** An index is built on first use after resolution. A design that can still
  grow (the standard library loading a module on demand, `spice-models` T11) either builds its index after the
  last load or extends it in the loader; a stale index is a defect. T1 reads which of the two the merged tree
  needs and writes it in T8's entry.
- **Same answers, same order.** A keyed table maps to a `Vec` in declaration order (or the order the scan it
  replaces visits). A test compares the index with the scan over the specification corpus and the standard
  library; the scan stays as a private method of the test fixture's reader, not in the product.
- **Sorted where the order reaches output.** `BTreeMap`, or a `Vec` indexed by a typed id. A `HashMap` is
  allowed only for a lookup whose iteration order is never read.
- **A complexity claim has a counter.** Where an acceptance criterion says "once in total" or "one lookup", the
  type exposes a documented counter a test reads (the pattern of `Queue::journal_len` in
  `digital-performance`), never behind `#[cfg(test)]`.
- **One purpose per type.** Each index is a type named for what it answers (`ImplementationIndex`,
  `LineTable`, `HandedCarriers`, `ChildIndex`, `PlaceIndex`); no `utils`, no free function.

## 3. The front end (`piperine-language`)

### 3.1 `ImplementationIndex` (pass 1, FS-04)

`Design::impls_of(target)` scans `Design::declarations()` and compares each impl's resolved self type. It is
reached through `Design::is_resolved_nature`, called by `NatureRules::of`
(`types/analog/nature_rules.rs`), `CarrierTyping::discrete_carrier_type`, `ExpressionTyping::lower_type`,
`Checker::declaration`, `Types::is_one_driver`, `DigitalLowering::lower_carrier`, and directly by
`pom/resolve/members.rs`, `pom/reflect/{nature,handle}.rs` and `pom/resolve/shape.rs`.

`ImplementationIndex` maps a resolved type's declaration to its impls, in declaration order, built by one pass
over the declarations after resolution, held by `Design` in a `OnceLock`. `impls_of` reads it.
`is_resolved_nature` keeps its logic and now costs the impls of one type. `pom/resolve/shape.rs` calls
`impls_of` during resolution, before self types are resolved: it keeps a scan of its own, named for that
(`impls_while_resolving`), and is the only caller of it.

After `spice-models` phase 0 an `alias` is a declaration kind: the index resolves an alias to its target once,
when it is built (an alias chain is walked once per alias, never per placement), and `aliasflops` holds it.

### 3.2 `LineTable` (pass 2, FS-05)

`Locator::origin` counts `'\n'` in `text[..offset]` per origin. `LineTable` holds the offsets of the line
starts of one file, built once per file; a line is a binary search, a column the distance to the line start in
characters, as today. `Locator` holds one `LineTable` per file it meets.

The same table closes row V29 of the scale spike (about 80 % of the elaboration of the 3 000-`let` model): no
second fix. `GATE FS-P7.1 elaborate` holds it on that model.

`IrOrigin.file` is a `String` cloned per origin. It becomes shared text only if `memory.md` (T33) names it;
the change crosses `piperine-ir`'s printer and parser and is not made for time.

### 3.3 `HandedCarriers` (pass 3, FS-06)

`CarrierTyping::driven_coverage` walks `state.carriers.book.handed`, a list of every carrier handed to a child,
for each carrier it checks. The book keeps the list (its order is read elsewhere) and gains `HandedCarriers`,
the elements handed per carrier, filled as the list is. `initial_values_under_element_definitions` builds a set
of defined carriers per call: it reads the same kind of table for `undelayed_elements`.

### 3.4 `DriveLoops` by strongly connected components (pass 4, FS-07)

`DriveLoops::faults` takes, for each one-driver net, the closure of the nets it reads and asks whether the net
is in it: O(N) per net, O(N²) on a chain. The replacement computes the strongly connected components of the
read graph once, with an iterative Tarjan (no recursion: a chain of 1 000 000 nets is one path). A net is on a
loop when its component has more than one net or it reads itself. The faults are then produced as today: in
net order, one fault per loop, each naming the drives the closure names. The two definitions agree: a net is
in its own closure exactly when its component is non-trivial. The existing loop fixtures hold the text and the
order; a new test compares the two algorithms over generated graphs (chains, rings, a ring with a tail, two
rings sharing a net, self-loops). An Opus task: the fault grouping must be the same, not only the yes or no.

### 3.5 What the rounds will name (passes 5, 6, FS-08)

Known after the experiment that removed passes 1 and 2, at flops 30000: `Checker::declaration` 9 % self,
`ModuleTyping::check_handle_uses` 2 %, `Design::leaf_owner`, a clone of `DeclarationData`. The generation `for`
(pass 6) is not profiled. T12 takes the profile at 100 000 with 3.1 to 3.4 in; T13 and T14 close what it names
in `types/**` and in `elaboration/**`, by the rules of §2. The checker running twice (pass 5) is merged only
if that profile holds it over 3 % (spec A9): `Session::elaborate` would then check once and hand the result to
the elaborator, with the diagnostics of the two passes in today's order.

## 4. The plan and the bind (`piperine-plan`, `piperine-ir`)

| Pass | Today | After |
| ---- | ----- | ----- |
| 7 | `DerivePlan::of` finds each child by `children().iter().position(name)`; `Compiled::bind`, the derive printer and `PlanNetlist` each compute a `DerivePlan` | `ChildIndex` per body (name to position); `Transpiler` computes one `DerivePlan` and hands it to the three |
| 8 | `PlanDigital::is_port`, `carrier_pins`; `Body::child_carriers`, `Body::is_reached` scan carriers and bodies | The body plan builder computes the port set and the pins per carrier once; `Ir` reading answers `is_reached` from a set built on first use |
| 9 | `FusionCandidates::binds_an_array_net` scans the declarer's carriers per net; `DomainGrouping::group` asks `offenders.iter().any` per member | A set of array nets per declarer, built once per candidate pass; offenders as a set |
| 11 | `PlanNetlist::refuse_unbound_forms`, `instance_ports` scan per instance | Read the tables of 8 |

`fusion/grouping.rs` (union-find, `NetIndex`), `fusion/order.rs` (Kahn's order with a heap) are already
near-linear (N log N) and iterative. `FusedUnits::of` re-plans after a refused unit; each re-plan is a full
pass. The 100 000 profile decides whether that loop needs a bound; no case of the bench refuses a unit.

## 5. The layout of a fused unit (`piperine-transpile/src/print/fused/`)

`MemberPlaces` answers, for each row of each schedule table, where a member's net lives in the unit's work
area: `net_place` searches `state.registers`, `derived`, `boundary.inputs` and `boundary.outputs` by
`position`; `ordinal` searches `members`; `statement` and `trigger` search by `find`. At 100 000 members that
is 93 % of 53 s.

`PlaceIndex` is built once per unit from the unit's layout: net to place (register slot, derived slot, boundary
input, boundary output, in that priority, as `net_place` resolves them today), member to ordinal, (member,
function) to statement site, (member, event) to trigger. `MemberPlaces` keeps its methods and reads the index.
The lookups in `print/fused/unit.rs` (`:138`, `:412`, `:439`) and `FusedUnitPrinter::tracked_text` read it too.
`PlaceIndex` counts its lookups and scanned entries (FS-P3 AC 2). When `FusedUnits::of` re-plans, the index is
built again for the new plan.

Determinism is held by a test that prints a unit twice and by the transpile goldens: the index changes how a
place is found, never which place.

## 6. Tables as bytes (passes 12, 13, FS-12 to FS-15)

### 6.1 What leaves the source

| Today in the Rust source | Rows | After |
| ------------------------ | ---- | ----- |
| `s.discrete_pin(DiscretePinSpecification::new(...))`, one statement per pin, in each body's `shape()` | one per signal and port: 2 N in `Top` | pin rows; `shape()` calls the runtime's `PinRows` reader |
| `EVENTSk`, `REACTIONSk`, `DEFINITIONSk`, `GUARDSk`: `static [[u32; W]; M]` per (member kind, function) | one per member | schedule rows |
| `TRIGGERS`, `SLOTS`, `BLOCKS`, `CHANGES`, `TRACKED_RANGES`, `WRITTEN_RANGES`, the read lists | one per member or per net | place rows |

What stays in the source: the kernels (one per body and function), the constants of a unit (`WORK_SIZE`,
`REGISTERS_SIZE`, `MASK`), the device types. After the change the source of a design depends on its distinct
modules and on the kinds of its fused members, never on their count (FS-P4 AC 1).

### 6.2 The format

One file, `tables.bin`, beside `design.rs` in the cache entry. Little-endian, 4-byte aligned:

```
header   magic "PIPT", format version (u32), section count (u32)
index    per section: owner (u32: body or unit ordinal), kind (u32), row width (u32), row count (u32),
         offset (u32 pairs for a 64-bit offset), length
names    one string area: pin names, length-prefixed UTF-8
rows     the sections, each a run of u32
```

A section is addressed by (owner, kind): the generated code names its sections by constants the printer
writes (`runtime::TableSection::new(owner, kind)`), never by an offset in the source, so the source does not
change when a count does. A pin row is fixed-width (name offset, layout, width, linkage, position, the initial
value's offset in a value area); the exact fields are those `DiscretePinSpecification::new` takes today, read
by T1 on the merged tree.

### 6.3 The readers (the embedded runtime)

`runtime::Tables` wraps `&'static [u8]` from `include_bytes!("tables.bin")`. On first use (a `OnceLock`, as
the shapes are held today) it checks the header and decodes each section a unit or a body asks for into a
`Vec<u32>` with `u32::from_le_bytes`; a kernel receives `row_: &[u32]` exactly as today, so the hot path of a
run reads the same slices it reads now. Safe code only: `chunks_exact`, checked ranges. A short file, a
foreign version or a section out of bounds is a `Fault` naming the section and the offset (FS-P4 AC 4); there
is no default row. `include_bytes!` is the compiler's own macro, as `format!` is in the generated code today;
no macro is defined (code rule 7).

The decoded rows double the table's memory in a run (64 MB at 1 000 000 fused members). `memory.md` weighs it;
reading rows in place from the bytes (a row view that decodes on read) is the alternative if it matters, and
costs the kernels a decode per read.

### 6.4 The cache

`piperine-transpile`'s cache keys an entry by the SHA-256 of the source, the runtime, `rustc -vV`, the flags
and the ABI files. The table bytes join the key. The entry holds `design.rs`, `tables.bin`, the library and
the manifest; the manifest records the hash of `tables.bin` beside the library's. `rustc` runs with the entry
directory as the base of the `include_bytes!` path (the source and the table are written before it starts).
The library embeds the bytes: after the build, the entry's `tables.bin` is a record, and the loaded library
needs no second file. The flags do not change.

Measured: `rustc` holds 19 bytes per byte of an included file and takes 0.02 s per MiB. A fused flop is about
64 bytes of rows (four u32 in each of `EVENTS`, `REACTIONS`, a trigger and a slot) and a pin about 32: about
100 MB at 1 000 000 elements, so about 2 GB and 2 s of `rustc`. With the host at 3 GiB (FS-P6 AC 5) the open
holds 5 GiB.

### 6.5 Alternatives

- **A side file handed by the host** (spec A4 option b): the loader calls a private export with the bytes of
  `tables.bin` after `dlopen`, as it calls `piperine_derive_3`. `rustc` never sees the tables; a design whose
  code is the same and whose tables differ reuses the built library. It makes `default_shape` depend on a
  call the ABI does not specify, so a library is no longer a device on its own (`docs/abi` part I §2). Not
  taken. It is the next step if `GATE FS-P6.2` fails on `rustc`'s memory: that decision goes to the user with
  the figures.
- **Text tables in a string literal**: one file, no cache change, readable goldens; three times the bytes
  (decimal), so three times `rustc`'s memory. Not taken.
- **Statements split into many small functions**: linear for `rustc` at about 0.2 ms per line: 400 s for
  2 000 000 pins. Not taken.
- **Pins inline up to a bound** (spec A5 option b): no golden moves; two forms to test and a constant to
  tune. Not taken; the fallback if the user wants the goldens untouched.

### 6.6 What holds the change

- `Compiled::bind` compares every body's and every unit's loaded shape with its plan (`ShapeCheck`), on every
  load: a wrong pin row is refused at the first open.
- `Run fusion` compares the fused run with the event engine, case by case.
- The five transpile goldens (`capacitor`, `diode`, `isource`, `resistor`, `vsource`) are re-pinned once, in
  the pin task; their tables are held by a new golden of the decoded rows as text
  (`tests/golden/<name>.tables.txt`, printed by a `TableListing` of the test fixtures), so a reader still sees
  each pin.
- `digital_bench` at 1 000 and 10 000 holds the run time (FS-P4 AC 8).

## 7. Memory (FS-19)

The budget at 1 000 000: 3 KiB per element in the host at the end of the open, 2 GiB for `rustc` while it
runs. Today: 12 kB per element for a flat module (1.06 GB at 100 000 before the plan), 3 kB for `grid`.
`rustc` and the host overlap in time, so what the host can drop before the build (the token list, the source
text of the generated Rust once written) counts.

T33 measures bytes per element per stage at 100 000 with `HeapCounter` (`piperine-heap-fixtures`) and writes
`memory.md`: each stage's delta, and for the three largest holders the type that holds them. Candidates the
refinement saw, none measured: the token vector of a file kept after the parse; `IrOrigin.file` as a `String`
per origin; `ScheduleTable.rows` as `Vec<Vec<u32>>` (an allocation per row), which becomes one flat `Vec<u32>`
with a row width when the tables are written as bytes (T23 does this for the writer); the generated source as
one `String`. The POM itself is not thinned: it mirrors the source, and a tool reads it. What a stage needs
only while it runs is dropped when it ends; what the POM guide (`docs/pom/`) documents stays.

### 7.1 The FS-P6 amendment (2026-12-11, spec A18)

T38 measured what Phase 6 left: at 5 GiB `flops1000000` is killed in the load and `genflops1000000` in the bind;
`grid1000x1000` completes and keeps 4 227 bytes per element. The user's decision ("Ajustar ao laptop de 24 GB")
moves FS-P6 to the 24 GB laptop, under a 16 GiB limit, and splits what is left:

| What | Measured (`profile-1m.md`, `gains.md` § The FS-P6 amendment) | Where it goes |
| ---- | ------------------------------------------------------------ | ------------- |
| `flops1000000`, `grid1000x1000` under 16 GiB | completes; the gate run is made in a 13 GiB scope, inside 16 GiB | FS-P6.2, this feature |
| The resident bytes per element at the end of the open | re-measured on the two cases, pinned as the worst rounded up to 512 bytes | FS-P6.5, `GateSeries::RESIDENT_BYTES_PER_ELEMENT` |
| `genflops1000000` (13.6 GB group peak, 9.2 kB per element at the bind: one device per flop of an array of carriers) | the unfused path | `fusion-widening` (`GAPS.md` V20) |
| Back to 5 GiB and 3 KiB per element: M4 (the syntax tree and the arenas the POM keeps, 5.6 kB per element of `flops` at 1 000 000), M5 (the bound circuit, 1.8 kB per element of `grid`), `rustc` on the table (3 GB on the 150 MB table of `flops`), the pages glibc keeps | measured, not closed | `front-end-memory` (`ROADMAP.md`) |

The marginal rule of an open (FS-P5.1, FS-P6.3) is resolved: a lower decade that added less than 15 % of the open
at its upper size (the worst spread of an open over the runs of record) is taken as that resolution over the
decade, and the `FIGURE` line says so (`MarginalCost::resolved_to`, `OPEN_RELATIVE_RESOLUTION`). The stage
gates keep the clock's resolution: a quadratic stage is still judged by FS-P2.1 and FS-P3.1, unresolved.

## 8. The bench (`compile_bench`, FS-01 to FS-03)

- **`CompileTiming`** (`piperine-api/src/compile_timing.rs`): the duration of each stage of the open that made
  a `Session`, read by `Session::compile_timing()`. `Session::open` already calls the stages in order; each
  call is stamped. The build stage carries what `CompiledReport` reports (`cache_hit`, `rustc_invocations`).
  Rust-only, as `RunTiming` is: exception rows in `crates/piperine-python/tests/host_surface.tsv`.
- **Series** (`crates/piperine-parity/src/digital_cases.rs`): `SeriesKind` gains `Grid` (rows of a `Row` module
  of 1 000 T flops, each row on the shared clock), `Generated` (one `for k in 0..N` placing a flop on
  `q[k]` of an array signal) and, after `spice-models` phase 0, `Aliased` (each flop placed through an
  `alias` of the leaf). `digital_bench` keeps its three series and sizes: the new kinds are selected by
  `compile_bench` alone.
- **`compile_bench`** (`crates/piperine-api/tests/compile_bench/`, `test = false`, on demand, registered in
  `ON_DEMAND_TARGETS`, `data/target_plan.tsv` and a `--no-run` line of `examples/buck/README.md`): per case, a
  cold open in an empty cache directory that already holds the ABI crate's build, then a warm open; one
  `COMPILE` line; then the gates. Selection by `COMPILE_BENCH=<names>`; `COMPILE_BENCH_HEAVY=1` admits 100 000,
  `COMPILE_BENCH_MILLION=1` admits 1 000 000; `COMPILE_BENCH_BUDGET_S` bounds a case; `COMPILE_BENCH_GATE=1`
  makes a `FAIL` fail the target.
- **The gate arithmetic** is one type, `MarginalCost`: `m(a, b) = (T(b) - T(a)) / (b - a)`, the ratio
  `m(10k, 100k) / m(1k, 10k)`, the floor of 0.1 s under which a stage passes. Unit-tested on fixed figures:
  a linear series passes, `T = c n²` fails, a fixed cost is ignored.
- **Memory**: the gate reads `memory.max` and `memory.peak` of the control group the process runs in
  (`/proc/self/cgroup`, cgroup v2). `Run compilemillion` starts the target in a scope with a 13 GiB limit and
  no swap (inside the 16 GiB of FS-P6.2, amended 2026-12-11; 5 GiB before); outside a limited group the gate
  prints `SKIPPED (no memory limit)`.

The bench binary is built by a `--no-run` line before a measured run: a release build of `piperine-api` with
LTO needs its own memory scope and must not run inside the scope of the run.

## 9. Overlap with `spice-models`

Phases 0 and 9 land first. What they add, where the two features edit the same files, and how this one adapts:

| `spice-models` task (its numbering) | What it adds | Files this feature also edits | Adaptation |
| ------------------- | ------------ | ----------------------------- | ---------- |
| T3: `alias` in the lexer, parser, AST, printer | a new item | none (the parse is linear and stays untouched) | This feature's T7 (the baseline) measures that the parse is still linear with the new production |
| T4: POM item kind `Alias`; the instance head as written | a declaration kind; a longer instance node | `pom/design.rs`, `pom/index.rs` | `ImplementationIndex` and every table over declarations handle the kind; memory per instance is measured on the merged tree |
| T5: resolution and typing of an alias (`pom/resolve/**`, `types/{module,generics}/**`) | a chain to follow per use | `pom/resolve/classify.rs`, `types/module/**` | An alias resolves to its target once and the result is kept; `aliasflops` and `GATE FS-NN.3` hold that a placement through an alias costs what a direct one costs |
| T6: elaboration (`elaboration/structure/{placement,children,templates}.rs`), the param origin beside an instance in `piperine-ir` | data per instance in the IR | `elaboration/structure/**`, `piperine-ir/src/**` | The param origin counts toward the 3 KiB per element; the generation and placement paths are profiled on the merged tree (T12) |
| T7: metadata and host | host items | `piperine-api`, `host_surface.tsv` | `CompileTiming`'s rows are added beside whatever that task added |
| T11: the standard library loads on demand | a design that grows after its first resolution | `pom/{design.rs,standard_library.rs}`, `pom/resolve/**` | The freeze rule of §2: an index is built after the last load or extended by the loader. T11's own guard holds the fixed cost of the library; this feature's gates are marginal and ignore it |
| T12, T17: `std::spice`, the scale spike | library text | none | This feature's baseline (its T7) is taken with it |
| T84 to T88: `convolve` (`std/core.msl`, `types/analog`, `elaboration/analog`, `piperine-ir`, `piperine-plan/src/plan/**`, `piperine-transpile/src/print/**`, `piperine-abi` `Term` 56 to 64 bytes) | an analog operator, its history in the plan and the printer | `piperine-plan/src/plan/**`, `piperine-transpile/src/print/**` (above all `print/shape.rs`) | The pin tables replace the discrete pins alone; analog terms and their history stay printed as code. T1 reads `print/shape.rs` as phase 9 leaves it and corrects T25's entry. The ABI files are part of the cache key already |

If the order changes and this feature runs first, the adaptation runs the other way: `spice-models` T4 to T6
add the `Alias` kind to `ImplementationIndex`, and T86 keeps the pin table form. Nothing in this design blocks
either order.

## 10. Risks

| Risk | What limits it |
| ---- | -------------- |
| An index answers differently from its scan in a case no fixture has | The differential test over the specification corpus and the standard library (§2); the full suite at the end |
| A diagnostic changes order (the loop faults, the checker merged) | Existing fixtures unedited; the checker is merged only on a measured need |
| The table form slows a run | The rows are decoded once into the slices the kernels read today; `Run bench` before the phase closes |
| The flat 1 000 000 case does not fit 5 GiB | Measured first (T33), then closed by holder; a `FAIL` goes to the user with the figures, the gate stays. It failed (T38); the user moved FS-P6 to 16 GiB on the 24 GB laptop (§7.1) |
| `rustc` holds more than 19 bytes per table byte on real tables | T26 measures it at 100 000; §6.5's side file is the next step, a user decision |
| A later wall appears at 1 000 000 that no smaller size shows | Phase 6 is a profile round of its own |
| The bench is noisy on a laptop | One core pinned, the rule of spec A8, the 0.1 s floor |
| `rustc` is super-linear in the count of functions too, or in the frame's size | T43 measures three bounds on the printed source by hand before T51 is written; §12.6 holds the fallbacks, each a user decision |
| A bound `let` is evaluated where no read was, and faults | The binding rule of §12.2: a faulting expression is bound only where a read is certain; T43 lists the operations that fault; FS-P7 AC 10 |
| A bound `let` changes a value in the last bit | It cannot: the same operations in the same order, once; FS-P7 AC 9 compares bit for bit with the inlined twin |
| A split function slows a run | A block under the bound prints the bytes it prints today; the spike's analyses are bounded by `GATE FS-P7.4` |
| The budgets of spec A12 are not met by a linear compile (20 s of `rustc` per 100 `let`s is 600 s at 3 000) | The figures go to the user; the gate stays. T43 reads why a `let` prints 36 lines |

## 11. Documents the close updates

`GAPS.md` (V19 closed; rows for the cost per module definition and for the analog path if super-linear),
`ROADMAP.md`, `ARCHITECTURE.md` (the compile path's side tables, `tables.bin` in the cache entry),
`.specs/STATE.md` (one MD entry: the table file and the index rule; one for a body `let` bound once and the
split `analog` function), `docs/spec/appendix_c_implementation.md` (the two informative rows of spec A14, in
T47), `examples/buck/README.md`
(`compile_bench`), `docs/pom/` only if a POM index becomes readable by a tool (none is planned). No change to
the normative parts of `docs/spec/`, to `docs/abi/` or to the Book.

## 12. The compact model (FS-P7, amended 2026-12-10)

The rows are those of the scale spike (`spice-models` T17), called V27 to V30 as in the spec. Read on `main`
at `8d1e3b9ae` and on `feature/spice-models`; T43 re-takes every path, figure and bound on the merged tree.

| Row | Choice |
| --- | ------ |
| V27 | The `analog` function is printed as bounded functions over a frame (§12.1) |
| V28 | A body `let` is bound once per function that reads it (§12.2); a `let` that reads params alone is computed in `f64` once per load, outside the generic function (§12.3) |
| V29 | `LineTable` (§3.2, T9): already in this feature |
| V30 | The names of the locals from one count of the printed names; the source printed once per open (§12.4) |
| the plan | One profile, then keyed lookups by the rules of §2 (§12.5) |

### 12.1 `BlockChunks`: the `analog` function in bounded functions (V27, FS-24)

`AnalogPrinter::terms_block` prints the backward slice of the block as one `fn terms_block<R: RuntimeReal>`:
108 074 lines at 3 000 `let`s, instantiated for each real `terms` runs it at. `rustc` grows faster than the
function (6 times the time and 3.5 times the memory for 3 times the block).

`BlockChunks` (`print/analog/chunks.rs`) partitions the lines the block prints today (the states of the `ddt`
and delay sites, the slice's top-level statements, the outputs) into runs of at most `BOUND` statements, in
order. For each run it computes what it reads from an earlier run and what a later run reads from it. Those
locals, and the sums of the structured form, become the fields of one generated struct per function,
`TermsFrame<R>`; a local read inside its own run alone stays a `let`. Each run prints as
`#[inline(never)] fn terms_block_<k><R: RuntimeReal>(frame_: &mut TermsFrame<R>, <the reads it uses>)`, and
`terms_block` creates the frame, calls the runs in order and builds the terms array. A run that can raise
`E0418` returns `Result<(), Fault>` and `terms_block` passes it on. A top-level `if` is one statement; an arm
over the bound is partitioned the same way and its runs are called inside the arm (T53).

- **Under the bound, nothing changes** (spec A13): a block of at most `BOUND` statements is one run and prints
  the text it prints today. No golden moves, no existing device's code moves.
- **`BOUND` is one constant of `BlockChunks`**, 200 statements, set by T43 from a measurement of three values (50, 200,
  800) on the spike's printed source (`compact-ground.md` § The split experiment), and read by a test through `Settings` so the split and unsplit forms of one body can be
  compared (FS-P7 AC 6). It is not a user setting.
- **Same arithmetic.** A run holds the statements of today in their order; a field is read and written where
  a `let` was. No expression is reordered, so the records are equal bit for bit.
- `#[inline(never)]` is an attribute of the language, as `#[repr(C)]` is; no macro is defined.
- **The cut is for `rustc`'s front end, not for the run** (`derivative-writer-design.md` §2): a run kept out of line costs a
  call that takes and gives back every value alive across the cut. The runs of the written blocks
  (`terms_partials_block`, `terms_affine_block`), called in `f64` alone, are `#[inline(always)]`; `rustc` checks each
  function at its bounded size and LLVM makes them one. The runs of `terms_block`, which the dual numbers call too, and
  of `prepared_block` stay `#[inline(never)]`: their dual instances as one function were not measured.

### 12.2 `NamedValues`: a body `let` bound once per function (V28, FS-25)

Today the elaborator lowers the expression of a body `let` again at every read. A chain whose links read the
one before twice doubles per link; the same chain written as `let`s of the block is linear, because a block
`let` is a local.

`NamedValues` (`elaboration/named_values.rs`) is the elaborator's table for the function being lowered: body
`let` (and the instance path it is read under) to the local that holds it. On the first read in a function
the expression is lowered once into a new local of that function, bound by a `let` statement placed by the
rule below; every later read in that function reads the local. A `let` its function reads once is lowered in
place, as today, so the IR of every design without a repeated read is unchanged. Binding is per function: the
`analog` block, each drive, each event guard and each `where` bind for themselves.

**Where the binding goes** (corrected by T43, `compact-ground.md` § The fault rule). At the top of the function,
immediately before the top-level statement that holds the first read. Only an expression that cannot fault is bound:
one built of constants, params, probes, the environment, carriers, flows, operators (not an integer `/`, `%`, `<<`,
`>>`), `if`, the math functions, a cast to `f64`, the methods but `clamp`, `rem_euclid`, `pow` and the integer `abs`,
aggregates and the locals bound before it, with no site (`ddt`, `delay`, `limit`, noise, a stimulus), no statement of
its own and no continuous value. Such an expression writes nothing, raises nothing and has no events (§8.2), so
evaluating it where no read runs is not observable. Every other `let` is lowered at each read, as before, so a
faulting expression is evaluated exactly where a read is (FS-P7 AC 10). The reads are counted on the source before
the function is lowered (a read under a loop or in a closure counts twice). The function that binds is the `analog`
block; a drive, an event guard and a `where` are lowered in scopes with no local of their own and keep the inlining.

**The semantics do not move.** §8.2: "Wherever the name is read, the expression is evaluated there." Within one
evaluation of a function every read sees the same params, probes and carriers, so one evaluation gives every
read its value. §8.2.15 (a placement in a `let` is made once) and §8.2.16 (no self-read) are untouched; the
POM is not written. What moves: the IR text and the generated Rust of a design that reads a body `let` twice in
a function, and the wording of Appendix C.1.1 and C.1.2 ("inlined at each read"), informative. Both are spec
A14, a decision for the user. A diagnostic raised while lowering the expression keeps its code, text and
position; T43 reads whether any is raised once per read today and, if so, T47 raises it per read still.

### 12.3 Param-only `let`s in `f64` (V28, FS-26)

A body `let` whose backward slice reads params and constants alone has the same value for every evaluation of
a load, and a zero derivative. Today it is printed inside `terms_block<R>` and computed as a dual number at
every evaluation. `AnalogPrinter` prints these bindings in `terms` itself, which is not generic: in `f64`,
once per load, before the first evaluation, handed to `terms_block` as `f64` reads and lifted where a real is
asked (`RealLift`). The value is the value part the dual computed: the same operations in the same order. The
generic function no longer grows with the size- and temperature-dependent part of a model, the larger part of
a BSIM.

Not taken now: a private discrete pin written by a digital function when a param changes (`docs/abi` Annex A,
"setup code"), which computes the value once per param change, not once per load. It changes a device's shape
and gains run time alone, which the spike shows is not the problem. It stays open in `gains.md` if T54's
figures name the load.

### 12.4 The names of the locals, and one print (V30, FS-27)

`ExpressionPrinter::names` spells every local again for each local, to learn whether two print the same.
The replacement spells each local once, counts the printed names in a `BTreeMap`, and gives a local the
generated `<name>_<index>_` when its count is over one or `reserved` (a `BTreeSet`) holds it: the pairwise
rule's answers, held by a differential test against the pairwise rule kept in the test.

`Transpiler` prints the design to key the cache and prints it again before `rustc`. It keeps the first text
and hands it to the build; a counter of prints is the test's reading (§2).

### 12.5 The plan of a large block (FS-28)

32 s and 1.1 GB at 3 000 `let`s, 300 times for 30 times the block, not profiled: the block could not be
compiled. T49 profiles the plan of the 3 000-`let` model (time and bytes by holder) and writes
`profile-compact.md`; T50 closes what it names by the rules of §2. Passes 7 and 8 (T16, T17) may already have
closed part of it: T49 is taken after them.

### 12.6 Alternatives

- **A non-generic `f64` function and a dual one**: twice the text, each still one function of the block's
  size. Not taken.
- **`opt-level=1` or `0` for a body over a bound**: `rustc` holds a large function at a lower level; every
  run of that device slows. The first fallback if `GATE FS-P7.2` fails after T53; a user decision.
- **The block as data, run by a small evaluator in the library**: bounded `rustc` whatever the block, and an
  an evaluator's run speed for the largest models. Not taken.
- **One codegen unit per run, by flags**: `rustc` already splits a crate by functions once the block is
  several; T43 measures whether `-C codegen-units` matters and T51 follows it. The flags are part of the cache
  key already.
- **Keep inlining body `let`s and refuse past a bound** (spec A14 option b): the compact models cannot be
  written in their natural form. Not taken.

### 12.7 What holds the change

- The split and unsplit forms of one body, compared record by record, bit for bit (`Run source`).
- A design with repeated reads against its inlined twin, bit for bit (`Run source`).
- The transpile goldens, the twins and the integrated tests, unedited except the texts spec A14 names.
- `Run compactmodel`: the spike at 300, 1 000 and 3 000 `let`s with its gates. Opt-in, heavy, never in
  `cargo test --workspace`: without `PIPERINE_SCALE_SPIKE_CHAINS` the test prints `SKIP`.
- The gate arithmetic is `MarginalCost` of §8, moved by T44 from the bench's files to `piperine-parity`'s
  library so `compile_bench` and the scale test read one type.
