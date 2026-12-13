# Front End Scaling: the ground of the compact model (T43)

Taken 2026-12-10 on `feature/front-end-scaling` at `25d6ab5da` (Phase 6 closed), the release test binary of
`source_execution` of that tree (`cargo test --release -p piperine-parity --test source_execution --no-run`), on the
24 GB machine with 12 cores, alone (load 0.5 to 1.3). No Rust was changed; every experiment below ran on copies in
`/var/tmp` and is removed.

## The spike on the tree

| Name | State |
|---|---|
| `crates/piperine-parity/tests/source_execution/scale.rs` | kept (`test-suite-speed` did not move it); `ScaleFixture`, `ScaleMeasurement`, `StageLedger`, `ScaleRun` |
| `crates/piperine-parity/tests/scale/compact.msl` | kept: the 30-chain model (3 000 `let`s of the `analog` block, 900 params, 4 selectors of 60 body `let`s) |
| `PIPERINE_SCALE_SPIKE_CHAINS` | kept: one number of chains today (T44 makes it a list); the `Run compactmodel` line is right |
| `GAPS.md` V27 to V30 | kept, the figures of `spice-models` T17 (debug, before phase 2): V27 `rustc` 100 `let`s 20 s and 400 MB, 300 147 s and 1.4 GB, 1 000 above 8 GB, 3 000 above 17 GB; V28 a chain read twice 20 links 49 s and 2.5 GB; V29 `Locator::origin` 80 % of a 125 s elaboration; V30 192 s of print |
| `MarginalCost` | `crates/piperine-api/tests/compile_bench/marginal.rs` (T44 moves it) |

## The stage table, release (processor seconds; peaks in MiB)

The model's run through every stage (`ScaleDesign`), one per size. 1 and 3 chains ran alone; 10 and 30 chains ran
in `systemd-run --user --scope -p MemoryMax=12G -p MemorySwapMax=0 -p OOMPolicy=continue`.

| Chains (`let`s) | elaborate | plan | print | compile (`rustc`, processor) | compile peak | process peak (plan) | analyses |
|---|---|---|---|---|---|---|---|
| 1 (100) | 0.092 | 0.005 | 0.003 | 2.4 | 293 | 36 | each under 0.01 s |
| 3 (300) | 0.122 | 0.040 | 0.045 | 50.4 (45.9 s wall) | 1 418 | 72 | each under 0.02 s |
| 10 (1 000) | 0.368 | 0.443 | 1.289 | killed at 12 GiB after 4 min 43 s | above 12 288 | 312 | not run |
| 30 (3 000) | 1.108 | 1.840 | 6.000 | killed at 12 GiB after 26 s | above 12 288 | 1 185 | not run |

What moved since `spice-models` T17: Phase 2 (T8 to T14, `LineTable` closing V29) made the front end linear:
elaborate 125 s debug is 1.1 s release, and its marginal ratio over 300, 1 000, 3 000 is 1.0 (plan 1.23, print 1.32),
all under FS-P7.1's 1.5. What has not: `rustc` (V27, V28), and the plan's peak at 3 000 (1 185 MiB, over the 512 MiB
of FS-P7.3).

## The profiles at 30 chains (gdb stack sampling)

`perf` is refused on this machine; the method is T12's: gdb stack samples of the test's thread, the model's front end
only (`ScaleDesign::front_end`), each sample a stopped process, so the seconds under the sampler are not used, the
shares are. gdb on the release binary with its debug information takes about 6 s an attach, so the profile holds 5
samples of the elaboration, 11 of the plan and 34 of the print.

| Stage | Share | Site |
|---|---|---|
| elaborate | 80 % | `Ir::check` (`TypeCheck::body_code`, `Owner::of_body`: a `HashSet` of expression ids per body): linear, 1.1 s |
| plan | 64 % | `Body::body_dependencies` through `BodyPlan::reads_temperature` (`DependencyWalk::body`, hash tables of `SourceValue` by expression): the walk of the whole block's dependencies, and its 1 185 MiB |
| print | 65 % | `AnalogPrinter::lifted`: `TypeItems::new(ir)`, which walks every expression type of the IR, for each param the `terms` call reads, twice (at the iterate and at 0): 900 params times the IR, a site no task named; **new task T55** |
| print | 30 % | `ExpressionPrinter::names` (`Text::identifier`, `Text::spelled`): V30, T45 |

The second print (V30's "printed twice") is real: after the print stage the compile stage prints again before
`rustc` starts (`Transpiler::compile_announced` calls `printed()`; `Session::open` calls `source()` first): T46.

`rustc` at 3 chains, `-Ztime-passes` (`RUSTC_BOOTSTRAP=1` on the stable 1.100.1, the toolchain has no nightly): see
§ The split experiment, last table.

## Why a `let` prints 36 lines

108 074 lines of `terms_block` for 3 000 `let`s is the average, not a `let`'s own text: a `let` of the block prints
one line (`let c0_3 = ...;`, five forms of one to three lines), and one in five (`link % 5 == 2`) reads a body `let`
of its selector (`mobmod_k`, `k` up to 59) in its `else` arm. A body `let` is inlined at each read (V28), and each
body `let` reads the one before it, so the read prints the whole chain `mobmod_k .. mobmod_0`: `k + 1` nested
three-way `if`s on the selector, seven lines each. At 10 chains the generic function holds 33 674 lines; the same
source with each inlined chain replaced by one param read (what T47 and T48 leave: the chain bound once, computed
in `f64` and read as an input) holds 1 871. The inlining is 94 % of the function. T47 alone binds the chain once per
function (the 20 reads of `mobmod_k` of a chain read one local); T48 takes it out of the generic function.

## The split experiment

On the printed source of 3, 10 and 30 chains (`design.rs`, `runtime.rs`, `runtime/`, `tables.bin` copied from the
staging directory as `rustc` started; the same `rustc` command line: `--edition 2024 -C opt-level=2 -C debuginfo=1
--crate-type cdylib`), `terms_block` of `Compact` rewritten by a script: its top-level statements in runs of `B`, each
run an `#[inline(never)] fn terms_block_<k><R: RuntimeReal>(a_: &TermsInputs<R>, f_: &mut TermsFrame<R>)`, the
locals a later run reads written to the frame, `terms_block` building the inputs and the frame and calling the
runs. Each build in a 12 GiB scope, `/usr/bin/time`: processor (user) seconds and peak resident MiB.

The source as it is (body `let`s inlined):

| Source | Unsplit | Split at 200 |
|---|---|---|
| 3 chains | 50.4 s, 1 418 MiB (the spike's run) | |
| 10 chains | killed above 12 GiB | 615 s, 4 062 MiB |

Splitting alone does not bound the inlined source: each run of 200 statements still holds about 6 000 lines.

The source as T47 and T48 leave it (each inlined chain replaced by one `f64` input; `approx.py`):

| Source (`terms_block` lines unsplit) | Unsplit | `B` = 50 | `B` = 200 | `B` = 800 |
|---|---|---|---|---|
| 3 chains (611) | 5.7 s, 475 MiB | | 5.0 s, 359 MiB | (one run: unsplit) |
| 10 chains (1 871) | 43.4 s, 1 967 MiB | 11.5 s, 538 MiB | 14.2 s, 578 MiB | 31.3 s, 1 385 MiB |
| 30 chains (5 600) | above 4.7 GiB after 3 min, not finished: the machine froze during this build (hard reset); not run again | 25.0 s, 751 MiB | 34.1 s, 829 MiB | 96.7 s, 1 655 MiB |

`-C codegen-units` at `B` = 200, 30 chains: the default (16 for `opt-level=2` without incremental) 34.1 s and 829 MiB;
`codegen-units=1` 50.2 s and 807 MiB; `codegen-units=64` 41.0 s and 799 MiB. The default is the cheapest: the flags
stay as they are.

So the unsplit function is what grows faster than the block (10 to 30 chains: 43 s to past minutes and gigabytes),
and the split one grows with it (14 s to 34 s at `B` = 200, 1.6 to 2.4 times the `let`s' 3). `BOUND` = 200: within
a few seconds of 50 at every size, and over every block a device of the tree prints today, so no code moves under
it (A13); 800 already costs three times as much.

`rustc -Ztime-passes` (`RUSTC_BOOTSTRAP=1`, the stable 1.100.1 has no nightly) on the 3-chain source as printed
today: 45.5 s in all, 44.2 s of it `LLVM_thinlto` under `finish_ongoing_codegen` (the code generation of the one
large function), 0.6 s `LLVM_passes`, everything of the front of `rustc` (parse, type check, borrow check, MIR)
under 0.2 s each; peak 665 MiB in that pass. The cost is LLVM on one function, which is what a split bounds.

## The fault rule

The operations of the runtime that can fault (raise a `Panic` or a `Fault` while an expression is evaluated):
integer `/` and `%` by zero (`integer division by zero`, `integer remainder by zero`, every width), `rem_euclid` by
zero, `clamp` with crossed bounds or a NaN bound (every number type), a shift by a negative amount, `unwrap` and
`expect` of `None` (`Unwrap`), an index out of range (`Index`, a carrier element), a field of the wrong variant
(`VariantField`), a loop past its trips and a recursion past its depth (`Loop`, `While`, `ForRange`, a call), a
`table_model` outside its table under the `E` extrapolation (`E0705`), and anything a called function does. `E0418`
is a fault of a contribution, never of an expression. Real arithmetic (`exp`, `ln`, `sqrt` of anything, a real `/`)
gives a NaN or an infinity and never faults.

The rule T47 takes (the cheapest that holds FS-P7 AC 10; design §12.2 corrected): a body `let` is bound only when its
lowered expression is built of forms that cannot fault and hold no site: constants, params, probes, the environment,
carriers, flows, unary operators, a binary operator but an integer `/`, `%`, `<<`, `>>`, `if`, a block without
statements, the math functions, a cast to `f64`, the methods but `clamp`, `rem_euclid`, `pow` and the integer `abs`,
the aggregate forms, and locals T47 itself bound. Any other form (a call, a loop, an index, an `unwrap`, a site: `ddt`,
`delay`, `limit`, a noise source, a stimulus) and any expression that reads a continuous value or needs a statement
of its own is lowered at each read, as today, so it is evaluated exactly where a read is. With no fault possible, the
binding goes to the top of the function, immediately before the top-level statement that holds the first read: the
innermost block of design §12.2 gives the same values and costs a placement table over the POM blocks.

## The diagnostics raised while a body `let` is lowered

Whatever `lower_expression` reports for the `let`'s value: the refusals of the value forms (`P0001` by form), `E0342`
for a `let` of an arm a generation did not elaborate (a generated `let`, which T47 leaves alone), and the diagnostics
of a placement read (a placement `let` is not bound). `Elaboration::report` keeps a diagnostic once by file and text
(`diagnose.rs`), and the span is the `let`'s own: every one is raised once today, however often the `let` is read, and
stays raised once. A read whose lowering fails binds nothing, so the next read lowers it again and the diagnostic
stays the one.

## The pinned texts that read a body `let` twice in one function

None found. The pinned IR texts are `crates/piperine-language/tests/fixtures/elab/*.txt` (the twins `divider`,
`diode_iv`, `diode_series`, `ac_rc`, `tran_rc`, `isrc_r`, and `buck`, `diode_rev`), the written-out design of
`elab_structure/alias.rs`, and the source tests of `piperine-parity` that print IR; the pinned Rust texts are the five
transpile goldens (hand-built IR, no elaborator) and the printed functions of `tests/print/**`. A scan of every MSL
source under `tests/e2e/`, `examples/` and the standard library for module-body `let`s finds three, all in the
standard library (`convert.msl` `driving`, `analog.msl` `lo`, `start`, `acc`), none read twice in one function by a
twin. T47 re-pins nothing; a text that moves under it stops the task.
