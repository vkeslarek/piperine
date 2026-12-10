# Interpreter Removal Design

**Spec**: `.specs/features/interpreter-removal/spec.md`
**Status**: Draft (refined 2026-12-10; decisions A1 to A13 of the spec are AFK decisions for the user's review)

Every path and line below was read at `f7aed7c08` (`feature/digital-performance-refine`). T1 re-takes them after
the rebase onto `main`.

---

## Architecture Overview

After the feature the path of a design has one step between the plan and the ABI.

```mermaid
flowchart LR
    SRC[".msl source"] --> POM["Design (POM)"] --> TY["Types"] --> EL["Elaborator"] --> IR["Ir"]
    IR --> PLAN["BodyPlan / FusionPlan / DerivePlan"]
    PLAN --> TR["Transpiler: Rust, rustc, cached cdylib"]
    TR --> ABI["piperine_abi_1"]
    ABI --> SOL["Protocol (solver)"]
    SOL --> API["Session"]
    API --> CLI["piperine"]
    API --> PY["piperine (Python)"]
    TR -. "piperine_derive_3" .-> API
```

Removed: the node `Interpreter` between the plan and the ABI; the choice in `Session::bind`; the selection
`flag > PIPERINE_BACKEND > run key > rust` in `RuntimeSelection`; the walk `Evaluated` used by `Session::describe`.

The order of the work keeps every commit building and green:

1. Tests leave the interpreter first: each closed-form test moves to the plan or to the compiled modules, each
   differential test is removed, each test that ran on both keeps its compiled leg (phases 2 to 4).
2. Then the surfaces stop offering the choice, outermost first: the command line, the Python host (phases 5, 6).
3. Then the host library loses the types, and the crate is deleted (phases 7, 8).
4. Then prose, the Book's remaining sections and the documents of record (phases 9, 10), the full gate, the
   artifact and the user's Book review (phase 11).

---

## Every use of the interpreter and where it goes

### Production

| Use | Location | Goes to |
| --- | -------- | ------- |
| `Backend::Interpreter` arm of `Session::bind`: `Interpreter::new`, "the interpreter cannot run this design (use --backend rust)" | `piperine-api/src/session.rs:457-481` | Deleted. `bind` returns `(CircuitInstance, Compiled)`; `Session.compiled` is a `Compiled` |
| `Evaluated` over `InterpreterWalk`, `InterpreterDual`, `WalkValue` | `piperine-api/src/params.rs:10, 35-79`; `session.rs:929-933` (`describe`) | Deleted (A1). `describe` uses the compiled design's `Derive`, as a compiled request does today |
| `derive: Option<&dyn Derive>` and its `None` arm "the interpreter does not recompute them, use --backend rust" | `params.rs:397-483`; `session.rs` (8 methods), `session/host.rs`, `session/sweep.rs` | `&dyn Derive` (A13). The `None` arm is deleted; `describe` passes `Underived` when it compiled nothing |
| `Backend`, `Backend::choose`, `parse` (`P0010` "unknown backend") | `piperine-api/src/backend.rs` | File deleted |
| `RuntimeSelection`, `SelectionError`, `BACKEND_VARIABLE` | `piperine-api/src/settings.rs` | Deleted (A5). The module keeps the re-export of `Settings`; a settings failure stays `Failure::Backend` at each caller, as `build.rs`, `test.rs` and `info.rs` already map it |
| `RunSpec.backend`, `Keys.backend`, `RequestOverrides.backend`, `"backend"` in `RUN_KEYS` (36 keys) | `request.rs:150, 209, 244`, `request/rules.rs:88`, `request/run_table.rs:90`, `request/overrides.rs:44, 126` | Deleted. `RUN_KEYS` has 35 keys; the key is then an unknown key (`run_table.rs:111`, `P0010`) with no special arm (A4) |
| `Session::backend()`, field `backend` | `session.rs:94, 700-703` | Deleted |
| `SessionBuilt::Interpreted` | `session.rs:83, 726` | Deleted (A11) |
| `FusionOff::Interpreter`, `FusionDecision::of(options, backend, ir)` | `fusion.rs:22-53` | Variant deleted; `of(options, ir)`. `FusionRunReport::of` keeps its `Option`s only if `digital_bench` builds a report without a plan; T28 reads it and decides |
| `--backend` row, `backend: text("backend")` | `piperine-cli/src/cli.rs:161, 406` | Deleted. The flag falls under the unknown-argument rule (exit 2) |
| Header `run …, backend {}`; `info …, backend {}` | `cli/src/commands/run.rs:179`, `info.rs:63` | `run <name>: <analysis>, top <Top>`; `info <name>: top <Top>` (A3) |
| `RunCommand::selected`, `RunCommand::backend`, `CommandRunStop::Usage` from a bad flag | `commands/run.rs:232-251`, `build.rs:72-77`, `test.rs:106-111`, `info.rs:60` | `Settings::from_environment()` mapped to `Failure::Backend`; `Usage` stays for the other usage errors |
| `built <name>: interp, nothing to compile` | `commands/build.rs:82` | Deleted |
| Python: `_Backend`, `Backend`, `Session.backend`, keyword `backend`, `Built.kind == "interpreted"` | `piperine-python/src/{backend,request,session,lib}.rs`, `python/piperine/{backend,session,__init__}.py`, `_piperine.pyi` | Deleted. `python/piperine/backend.py` is renamed `built.py` and keeps `Built` |
| "the interpreter backend needs no compiler / no linker" | `piperine-transpile/src/error.rs:128, 136` | The two clauses are deleted; the texts keep what is missing and how to provide it |
| `piperine-interpreter` in manifests | root `Cargo.toml:10, 27`, `piperine-api`, `piperine-parity` (`[dependencies]`), `piperine-transpile`, `piperine-plan` (`[dev-dependencies]`) | Removed as each crate's last use leaves; the directory last |

### `Underived`

A unit type in `params.rs`:

```rust
/// The `Derive` of a design that was not compiled: `Session::describe` holds it when the request sets no
/// param or the plan has no binding, so no derive is ever asked of it.
pub struct Underived;
impl Derive for Underived { fn derive(&self, k: u32, ..) -> Result<Vec<u8>, String> { Err(format!("the design was not compiled, so it has no derive function {k}")) } }
```

`Params::changes_from` wraps a `Derive` error as `E0802` naming the derived param (existing code), which is
IR-P3 AC 4. `describe` chooses: the request sets a param and `table.plan().bindings()` is not empty, then compile
and pass `&compiled`; otherwise pass `&Underived` and build nothing (IR-P3 AC 2). This is today's rule for a
compiled request with the walk taken out; no expression evaluator is added anywhere (A1).

### Test harness and tests

| Use | Location | Goes to |
| --- | -------- | ------- |
| `Bench` (`load`, `load_file` default to the interpreter), `BackendSelection`, `OperatingPoint::compare`, `HostRun::new(.., backend)`, `Point.backend`, `with_backend` | `piperine-parity/src/{bench,backend,operating_point,host,contract}.rs` | `Bench::load(fixture)` compiles. `load_on`, `load_file_on`, `compare_on`, `BackendSelection` and module `backend` are deleted; `HostRun::new(twin, analysis)`; `Point` loses `backend` and the `backend:` line of its panic. No tolerance of `contract.rs` moves |
| `scenario.backends()`, `COMPILED_ONLY` | root `tests/scenarios.rs` | Each scenario runs once, compiled |
| `Both` (five M1 bodies on both) | `piperine-transpile/tests/analog/backend_pair.rs` | `CompiledBodies` in `compiled_bodies.rs`: the compiled half, same accessors |
| `InterpreterDual as Reference` | `piperine-transpile/src/runtime/real.rs:507` | The reference test is removed; the dual rule tests of `piperine-interpreter/src/dual.rs` move onto `RealDual` |
| `Interpreter` as `Supplier` of modules | `piperine-plan/tests/circuit/shared.rs` | The netlist test moves to `piperine-transpile/tests/compile/compiled.rs` over a `Compiled` that withholds bodies; `piperine-plan` loses the dev-dependency |
| `piperine_on(dir, "interp", ..)`, `BOTH`, `COMPILED_ONLY` | `piperine-cli/tests/commands/process.rs`, `twins.rs` | Deleted; the twins print their goldens once |
| `backend: Some("interp")` as a session without `rustc` (about 45 tests) | `piperine-api/tests/{analyses,records,session,params}/`, `src/session.rs` unit test, `test_request_keys.py` | The compiled design, through one cache directory per test target (the pattern `piperine-parity/src/compile_cache.rs` and the `rust` helpers of the same files already use) |

---

## Oracle coverage

Rule (A6): a test that asserts a value derived by hand or a rule of the spec keeps its assertion on what remains.
A test that asserts "the two agree" is removed, and the row says what still holds the behaviour. A test whose
only subject is the interpreter or the choice is removed. `coverage.tsv` (T1) holds one row per `#[test]`; this
table is its summary and the tasks fill the rows.

### Interpreter against compiled (differential): removed

| Test | Asserted | Still covered by |
| ---- | -------- | ---------------- |
| `piperine-transpile/analog::differential::every_core_function_gives_the_interpreters_bytes` | 13 functions of the five M1 bodies, bit-equal values and partials at 3 + 300 bias points, every arm of `pnjlim` | Closed forms moved from the interpreter (`terms`, `limit`, `stimulus`: T6 to T8), `every_compiled_function_passes_verify_partials` (kept), the five goldens (`golden.rs`), `residue.rs` (bit-exact resistor and source rows), ngspice twins `divider`, `diode_series`, `diode_iv`, `diode_rev`, `diode_rs`, `ac_rc`, `tran_rc`, `tran_dq`. **Hole**: no second implementation checks bit equality at 300 random points; the `pnjlim` arms keep the hand-written `pnjlim` of `limit.rs` at its points. Named in `GAPS.md` U9 |
| `…::differential::msl_names_that_equal_generated_names_give_the_interpreters_bytes` | The printed names (kept) and bit equality of three functions | The name assertions stay; the functions are held by the partials verifier, which the test now runs on the two bodies |
| `…::differential::a_non_finite_value_is_written_as_is` | NaN and inf on both, same cells | Kept on the compiled module with the values written by hand: `+inf` flow at 100 V, NaN for a NaN `is` (ABI §9.5) |
| `piperine-transpile/lib::runtime::real::tests::dual_gives_the_interpreters_values_and_tangents` | `RealDual` equals `InterpreterDual` | The nine rule tests of `dual.rs` moved onto `RealDual` (T9); `the_differentiable_rows_agree_with_finite_differences` (kept) |
| `piperine-transpile/compile::compiled::modules_come_through_the_symbol_and_bind_like_the_interpreter` | Same bodies have a module on both | Kept: a body with behaviour has a module, a body with nothing to run has none, against the plan |
| `…::compiled::the_compiled_divider_solves` | 7.5 V to 1e-12, and equal to the interpreter | Kept against 7.5 V at 1e-12 |
| `piperine-transpile/digital::fused_library::the_interpreter_has_no_unit` | The interpreter fuses nothing | Removed: only subject |
| `piperine-plan/circuit::shared::the_interpreter_and_the_plan_crate_share_one_body_plan` | One `BodyPlan` type; plan shape equals the served shape | `piperine-transpile/compile::compiled::loaded_shapes_equal_the_plans_entry_by_entry` (kept) |
| `piperine-parity/parity::backends::both_backends_agree_on_the_core_circuits` | Bit-equal operating points, AC and transient of four twins | The same four twins against ngspice (`op.rs`, `ac.rs`, `tran.rs`). **Hole**: bit equality between two implementations; U9 |
| `piperine-cli/twins::the_two_backends_print_the_same_bytes` | Equal stdout | `every_twin_prints_the_bytes_it_printed_before_the_long_run` and `…before_the_move` (kept, compiled, against the goldens) |
| `piperine-cli/twins::the_three_op_twins_run_on_both_backends`, `the_sweep_and_transient_twins_run_on_both_backends` | Header and a table on each | Renamed without "on both backends", kept on the compiled design with the new header |
| `piperine-api/analyses` (9 tests looping `["interp", "rust"]`), `records::grid` (3 tests) | Closed forms on each | Kept on the compiled design, every assertion; names lose "on_both_backends" |

### The interpreter's own tests (`piperine-interpreter`)

| File (tests) | What it asserts | Fate |
| ------------ | --------------- | ---- |
| `tests/interpreter/shape.rs` (14) | The shape `BodyPlan` gives a body: pin order, terms, sites, dependency sets, origins, validity, the `where` check pin | Moved to `piperine-plan/tests/shape/` over `BodyPlan::build(body).shape()`; the two tests that evaluate (`a_value_of_the_wrong_layout_faults_naming_the_param`, `a_where_declares_a_check_pin_and_function`) move to `piperine-transpile/tests/analog/` (T3, T8) |
| `tests/interpreter/terms.rs` (11) | The `terms` function by hand: signs, seeded partials, environment reads, non-finite, the affine fold bit for bit, one ulp on a constant | Moved onto the compiled modules (T8, Opus). `an_undeclared_read_never_steers_the_walk` asserts a property of the walk (C45): moved if the compiled function has the same declared-reads contract, else `removed: only subject`, decided and recorded by T8 |
| `tests/interpreter/limit.rs` (3) | `PROPOSED`, `LIMITED`, `old` by `AGE`/`STATIC`, the seed floor, against a hand-written `pnjlim` | Moved onto the compiled diode (T6) |
| `tests/interpreter/stimulus.rs` (1) | `RE = mag·cos`, `IM = mag·sin`, exact with no phase | Moved (T7) |
| `tests/interpreter/partials.rs` (1) | Every function passes the partials verifier at three points | `every_compiled_function_passes_verify_partials` holds it at the same points: `removed: differential`, replacement named |
| `tests/interpreter/circuit.rs` (12) | `Interpreter::new` rejects an unchecked IR; no process, no file; divider 7.5 V, diode at the Shockley point, RC at -3 dB, held node; binding of instances, nodes, params; a `where` refuses a set | The four circuits, the binding, the default and the `where` refusal move onto `Compiled` (T10); `an_ir_that_fails_check_is_rejected` is held by `piperine-transpile/compile::reject`; `the_crate_spawns_nothing_and_reads_no_file` and `a_checked_ir_is_accepted`: `removed: only subject` |
| `tests/interpreter/frozen.rs` (15) | The interpreter refuses each form by name | `removed: only subject` (the commit says so) |
| `src/dual.rs` (9) | Sum, product, quotient, negation, `exp`/`ln`/`sqrt`, chain, `abs`, constants | Moved onto `RealDual` (T9); `constants_allocate_no_tangent` is the interpreter's representation: `removed: only subject` |
| `src/walk.rs` (5) | IEEE division by zero, short circuit, unread values, call binding, a fault with its origin | T9 reads `piperine-transpile/tests/print/` and `tests/analog/`: a rule of the language with no compiled test is moved; the rest is `removed: only subject` |

### Parity with ngspice

22 tests of `piperine-parity/tests/parity/` (op 4, dc 2, ac 1, tran 2, temp 3, tf 2, pz 2, sensitivity 2, grid 3,
deviation 1) and 3 of `boundary/run_errors.rs` loop over both backends, each against ngspice or a named error.
Dropping the interpreter leg leaves the compiled leg in the same test with the same contract. The four tests of
`tests/harness/bench.rs` run on the interpreter only (through the defaults of `Bench::load`); they move to the
compiled design (T12). `deviation.rs` loses `COMPILED_ONLY` and keeps the 17-twin table. Root `tests/scenarios.rs`
(23 scenarios) does the same. No twin loses a parity test (IR-P4 AC 4).

### Tests about the choice itself: removed, only subject

`piperine-api`: `backend.rs` (1), `settings.rs` (3 of 5; the two settings tests stay on `Settings`), `params.rs`
`the_interpreter_refuses_a_set_others_derive_from`, `tests/session/session.rs` (3 interpreter refusals),
`tests/host/derived.rs::the_interpreter_refuses_a_set_a_method_call_placement_derives_from`, the interpreter
case of `fusion.rs::each_reason_a_run_is_not_fused_is_named`. `piperine-cli`:
`a_bad_backend_exits_2_for_the_flag_and_1_otherwise` (replaced by the refusal tests of IR-P2 AC 3, 4), the
`interp` halves of `build_prints_one_line_per_run` and `verbose_prints_a_source_path_that_exists`.
`piperine-parity/parity::backend` (3 of 4; `the_rust_bench_runs_loaded_modules` keeps its compiled half).
Python: `test_backend_names_parse_and_session_type`, `test_the_backend_keyword_then_environment_then_key_then_rust`,
`test_a_bad_backend_keyword_and_a_bad_environment_value_are_p0010`, `test_an_unknown_backend_name_is_the_request_error_p0010`,
the `interp` halves of two more. Two tests assert a text that names the interpreter and keep everything else:
`a_missing_rustc_names_rustc_and_the_interpreter` (api) and `a_missing_compiler_is_named_and_the_interpreter_is_offered`
(transpile); each is renamed and keeps the assertion that `rustc` is named.

### Holes that stay, as decisions

1. **No second implementation** (A6). Bit equality of every analog function between two implementations is no
   longer checked. What holds the compiled path: ngspice parity on 23 twins, the partials verifier, closed
   forms, goldens, the buck. `GAPS.md` U9 is rewritten to say so; owner `conformance`.
2. **Digital and mixed** never had the interpreter (U2). U2 is reworded: no second implementation; a fused run
   has the event engine as its oracle (MD-91); owner `conformance`.
3. **`pnjlim` at 300 random points** is covered at the points of `limit.rs` and by the diode twins, not at
   random points.

---

## Guards

| Guard file | Change | Task |
| ---------- | ------ | ---- |
| `tests/boundaries/dependency_graph.rs` | Rows of `piperine-api`, `piperine-parity`, `piperine-plan`, `piperine-transpile` lose the crate; the row `piperine-interpreter` leaves | With each manifest change; the last in T34 |
| `tests/boundaries/workspace_shape.rs` (`DEFAULT_MEMBERS`, `KEPT_CRATES`), `tests/structure.rs` (`ARCHITECTURE_STEPS`, 12 to 11) with `ARCHITECTURE.md`, `src/unnamed_tests.rs` (`JUDGED_CRATES`, 15 to 14), `data/target_plan.tsv`, `worklists/long_functions.tsv` (3 rows), `worklists/duplicate_tests.tsv` (2 rows) | The crate leaves | T34 |
| `tests/suite/suite_report.rs` + `.specs/features/code-clarity/suite-report.md` | The after table is the census; the row `piperine-interpreter` stays at zeros because the before table holds `piperine-interp`; the difference row is after minus before | Each `test(guards)` task re-pins exactly |
| `.specs/features/code-clarity/uncited_tests.tsv`, `worklists/test_only_items.tsv`, `single_implementor_traits.tsv` | Rows of moved and removed tests; `Derive`/`Modules` get a `kept:` row only if the guard lists them (A13 is the reason) | Each `test(guards)` task |
| `data/parity_oracles.tsv` | Five rows leave with their tests and two follow a rename (A8) | T14, T19 |
| `allowances/proof_ledger.tsv` | The planned proofs of this feature are listed until their tests land; each task deletes its rows | Listed with the planning commit |
| Proofs of other features | `repoint` maps under `.specs/features/interpreter-removal/repoints/`, one per task that moves or removes a test: `replace <old> <new>` for a moved test, `move` for a moved target, `retire <test> <reason>` otherwise. The tool appends to `.specs/features/code-clarity/retired.tsv` and marks the check "(retired by code-clarity <stem>: …)"; the file stem is the task id the note cites, so maps are named `interpreter-removal-T<n>.tsv`. About 62 proofs name the interpreter's target (44 in `ir-interp`, 18 in thirteen other files); more name the removed tests of other targets | Each task that moves or removes a test |

A guard re-pin is its own `test(guards)` commit after the code commit of the phase, as the repository does today.

---

## Documents

| Document | Change | Task |
| -------- | ------ | ---- |
| `docs/spec/` | None. It defines no backend choice (§3.6.1). `index.md:460` is a revision note about the past and stays | - |
| `docs/abi/` | None | - |
| Book `cli` | 11 run headers and the `info` header; the run-table listing (`backend = "rust"`), the key/flag row, "What a run prints", the section "Two backends" becomes "Always compiled" (the compiler, the first-run message, the cache), `check`/`build` prose, the `build` output | T21 (headers), T22 |
| Book, other chapters | 39 run headers (welcome 5, language 4, types 3, generics 1, values 5, natures 1, modules 1, analog 1, digital 2, mixed 2, simulation 4, packages 1, cli buck 1, solver 8) | T21 |
| Book `welcome`, `cheatsheet`, `abi`, `device-authoring`, `solver` | Six sentences or lines | T37 |
| Book `compiler`, `structure` | Status callout, the stages diagram, "Two backends" becomes one path, the crate diagram and table lose the interpreter; claims `compiler~931761f9` and `structure~f9cbf76a` keep their sentences | T37 |
| Book `host` | The `backend` key row, the selection paragraph, `RuntimeSelection` (claim `host~4e546992`), the failures row (claim `host~fde46ee9`), the section "Backends, the compiler and threads" loses the `interp` scenario (host#4 to #7, the last blocks of the Book) and keeps the compiler and the threads | T24 (scenario), T38 |
| `tests/book/inventory.tsv` | 51 block fingerprints (T21); cli#7, cli#48, cheatsheet#12; rows 1012 to 1015 removed; claims 763, 990, 1007 rewritten with their citing tests | With each Book task |
| `README.md`, `.github/workflows/release.yml` | The listing header, two sentences; the smoke check greps `run step: transient, top Step` | T21, T39 |
| `CLAUDE.md`, `ARCHITECTURE.md` | The pipeline, the owner list, the crate table, "what both backends share" | T34 (`ARCHITECTURE.md`, held by `structure`), T39 |
| `GAPS.md` | §1 rows `backends`, `analyses from a host`, `digital and mixed-signal`; §4.7 loses the interpreter bullet and is renamed "The compiled design"; V21 loses "and on the interpreter"; U2 and U9 rewritten; the counts line | T40 |
| `ROADMAP.md`, `.specs/STATE.md` | The feature's row and state; MD-92 (or the next free number): a design is always compiled, supersedes R1 and the interpreter sentences of MD-63 and MD-69 | T2, T40 |

The Book changes, so the feature ends with the Book artifact republished and the user's Book review before the
merge (T42). The Spec and ABI artifacts are not republished: their sources do not change.

---

## Code Reuse Analysis

| Component | Location | How to Use |
| --------- | -------- | ---------- |
| `impl Derive for Compiled` | `piperine-api/src/params.rs:29` | The only production `Derive` |
| The compiled rule of `Session::describe` | `session.rs:922-928` | Kept as it is, minus the backend match |
| Unknown key, unknown flag, unknown keyword rules | `request/run_table.rs:111`, `cli/tests/commands/usage.rs:77`, `test_session.py:84` | They refuse `backend` with no new code |
| `View` (a shape as plain values) | `piperine-device-fixtures/src/shapes.rs` | The moved shape tests compare through it, as `shared.rs` does |
| `Devices`, `HandCircuits` | `piperine-ir-fixtures` | The IR of the moved tests; unchanged |
| `VerifyVerdict::of_partials` | `piperine-abi` | Already run on every compiled function |
| `repoint` | `crates/piperine-repository-guards/src/bin/repoint.rs` | Repoints and retires proofs; never by hand |
| Shared compile cache of a test target | `piperine-parity/src/compile_cache.rs` | The tests that leave the interpreter compile once per design |

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| -------------- | -------- | ----------- |
| `--backend` given | The unknown-argument rule | Usage error, exit 2 |
| `backend` key in a run | The unknown-key rule | `P0010` at the key's span, listing the 35 keys |
| `backend=` keyword in Python | The unknown-keyword rule | `RequestError` `P0010` |
| `rustc` or the linker missing | `TranspileError`, as today, without the interpreter clause | `Failure::Backend` / `BackendError` naming what is missing |
| A derive asked of `Underived` | `E0802` naming the param: "the design was not compiled" | Unreachable from `describe`; loud if a caller breaks the rule |

---

## Risks & Concerns

| Concern | Location | Impact | Mitigation |
| ------- | -------- | ------ | ---------- |
| About 45 api tests and 4 parity harness tests use the interpreter because it needs no `rustc` | `piperine-api/tests/{analyses,session,params,records}/` | Test run time grows; a test may meet a form the interpreter and the compiled design treat differently | One cache per target; T15 to T18 report the run time of each target before and after, and the census records it. A different number on the compiled design stops the task: it is a finding, never a re-pin |
| The four harness tests never ran compiled against ngspice | `piperine-parity/tests/harness/bench.rs` | A twin could leave its contract | They use `divider` only, which `op.rs` already passes compiled. If not: stop, report, no retune (A7) |
| The api type removal is one compile unit across four crates | `piperine-api`, `-cli`, `-python`, tests | A large commit | Phases 5 and 6 first stop every caller from using the types; T26 removes `backend: Some("rust")` from every test; T27 to T30 then touch `piperine-api` and the rows the gate forces |
| `host_surface.tsv` fails on a Rust item with no row and on a stale row | `piperine-python/tests/` | The Python task and the api task each break the gate if done alone | T25 turns the rows of `Backend*`, `RuntimeSelection*`, `SelectionError`, `Session::backend` into `exception` rows with the reason "leaves in interpreter-removal T29/T30"; T29 and T30 delete them |
| `test_a_changed_default_or_shape_fails_the_gate` injects `Backend::Future` | `test_host_surface.py:516` | Fails once `Backend` is not bound | T25 switches it to another bound enum with the same assertion |
| `RUN_KEYS` indices are read by slice | `request.rs:630` (`RUN_KEYS[20..30]`) | Off by one after the key leaves | T30 re-takes the slice from the key names and keeps the test's assertion |
| The retired note says "retired by code-clarity" | `repoint.rs:388` | Wording of another feature in this one's retirements | Kept: changing the tool and its guard is out of scope; the stem `interpreter-removal-T<n>` says where it came from |
| The 51 headers are held byte for byte | `piperine-cli/tests/book.rs` | The header change and the listings must land together | T21 is one commit: the two format strings, the listings, their fingerprints, `README.md`, the workflow |
| `digital-performance` and `front-end-scaling` edit the same files | `session.rs`, `fusion.rs`, guards, `suite-report.md` | Rebase conflicts; stale line numbers | T1 re-takes every path after the rebase and corrects `tasks.md` before any code |
| The twin sources name the interpreter in a `//!` header | `tests/e2e/twins/{delay_tline,noise_rc,noise_diode,noise_switch}.msl` | A byte pin of the corpus, if one exists | T36 rewords the comment only and runs `msl_corpus`, `msl_format`, the twins and parity for the four; a pin that moves is re-pinned exactly, and a golden never moves |

---

## Tech Decisions

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Owner of derived-param evaluation | The compiled design (`Compiled::derive`), nothing else | A1: no second evaluator |
| `Derive` argument | `&dyn Derive`, with `Underived` for "nothing was compiled" | Removes an `Option` from 14 signatures and the arm that named the interpreter |
| Where the shape tests live | `piperine-plan` (they are properties of `BodyPlan`) | No `rustc`, and the plan is what they always tested |
| Where the closed-form function tests live | `piperine-transpile/tests/analog/` over `CompiledBodies` | The compiled module is the only thing that computes them |
| Order | Tests, then command line, then Python, then api, then the crate | Every commit builds and its gate is green |
| A "moved" test | Leaves the interpreter crate in the commit that adds it elsewhere, with a `replace` row | No duplicate for the `duplicate_tests` guard, and the proofs follow |
| Project decision | MD-92 in `.specs/STATE.md` (T2): a design is always compiled | Supersedes R1 and two sentences of MD-63 and MD-69 |
