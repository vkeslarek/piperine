# Python Host Design

**Spec:** [spec.md](spec.md). **Context:** [context.md](context.md). **Status:** Draft for review.
**Baseline:** `827a0f812` (MSL after code clarity).

Approved since the first draft: Q1-Q7 (2026-11-18), `piperine-python` → `piperine-api`, PyO3
(MD-87), branch ownership (MD-86), the paired-host requirement (MD-88), CPython 3.11+ with `abi3`,
the exact value contract, the packaging (outside `default-members`, opt-in feature, maturin) and
Python-side CSV/plot libraries (MD-89). Requested by the user on 2026-11-30: `piperine py init` for
project setup and a configured Python test for every bound API feature. Remaining proposals are the
exact `piperine py init` flags, the exact mapping-table and test-matrix rows, the detailed session
lifecycle and the documentation/example scope.

## Branch and Handoff Rule

All agent work takes place on `feature/python-host` or an explicitly assigned feature branch and
its dedicated worktree. `origin/main` is a read-only baseline: integrating it into the feature
branch is allowed, but updating either local or remote `main` is not. **Only the repository owner
merges into `main`** (MD-86). After verification, hand off the feature branch and evidence. Do not
merge the PR, enable auto-merge, or push any change to `main`.

## Scope: Pair the Current Host, Do Not Build Another

The Python host is a binding of the current `piperine-api`, not a second simulator API (MD-88).
This design does not modify the solver, device ABI, analyses, numerical behavior, run control or
transpiler. It also does not pretend that `host-iii` exists: force, release, waits, `run_until`,
continued transients, reads/probes at an instant and interruption of a running simulation are
deferred to `host-iii` and its solver owners.

If a current Rust host operation cannot be exposed without a solver or run-control change, stop:
that change belongs in its own feature and the Python binding follows after it lands. Rust-side
helpers in this design are plumbing for the same current behavior (request selection, structured
failure, diagnostic rendering), not a new host or simulation capability.

## Architecture

The Python process loads the extension. An MSL project still goes through the same Rust request,
elaboration, backend, solver and observation path as the Rust host. Python converts inputs and
results and schedules its callers; it never selects an analysis algorithm, decodes a device ABI
pin, or decides when a simulated event happened.

```text
Python script / notebook / pytest
    -> piperine (typed facade, NumPy, optional DataFrames/plots)
    -> piperine._piperine (PyO3, input/output conversion, session ownership)
    -> piperine-api (current host: Project, Session, Table, Record, Failure, Metadata, Verdict)
        <- piperine-cli (arguments, output destinations, exit status)
        -> existing project, MSL, backend and solver path
```

The only in-tree runtime dependency of `piperine-python` is `piperine-api`, as confirmed by the
user on 2026-11-30. The CLI, root Rust re-export, solver, compiler and device ABI do not depend on
Python. MD-20/MD-27 and MD-65 hold: Rust is canonical and tested first; after the binding is added,
a parity gate enforces MD-22 for the new host surface. MD-63/MD-66/MD-78 and MD-85 continue to
govern provisioned backends, observation, exact values and the workspace guards. MD-87 approves the
PyO3 annotations; MD-88 requires the hosts to stay paired.

| Approach for the same host contract | Trade-off | Decision |
| --- | --- | --- |
| In-process PyO3 with a private native mirror and a public facade | One build/package boundary and one live session; PyO3 annotations are confined to the extension. | Selected by Q1/Q2; PyO3 approved 2026-11-30 (MD-87). |
| CLI subprocess with a stateful protocol | A live session would need a new protocol, process lifecycle and lossless typed serialization; not implemented or planned. | Rejected by Q1; no CLI interface added. |
| C host ABI plus cffi | Another lifetime, type and error contract separate from `piperine-api`. | Rejected by Q1; the device ABI is not a host API. |

## Host Parity Contract

The mapping table is the review sheet, not an informal promise. The Rust host is the reference; the
Python facade is its Python spelling.

| Rust host | Python facade | Allowed adaptation |
| --- | --- | --- |
| `ApiProject` (`discover`, `at`, `file`, `runs`, `check`, `request`) | `Project.open`, `.runs`, `.check()`, `.session(...)` | Constructors/properties; `ExceptionGroup` for multiple check failures. |
| `RunSpec`, `RequestOverrides` | `Session(path, ...)`, keyword overrides | Keyword spelling; documented aliases such as `time_resolution` → `resolution`. |
| `Session` (`open_announced`, `run`, `metadata`, `statistics`, `built`, `backend`, `top`) | `Session`, `.run()`, `.metadata()`, `.statistics`, `.built`, `.backend`, `.top` | One-shot `run`; properties; no CLI output paths. |
| `Session::drive`, `drive_pattern`, `set_at`, `set_text`, `subscribe`; `NodeSource`/`source` | `.drive`, `.drive_pattern`, `.set_at`, `.set_text`, `.subscribe`; `NodeSource`/`.source` | Same defaults, validation, ordering and refusals. |
| `Table`, `TableCell`, `CompositeCell`, `FloatCell`, `WideCell` | `Table`, `Column` arrays, typed objects, `ABSENT` | NumPy shapes and Python value spellings; exact bits preserved. |
| `Record`, `ApiRecordField`, `RecordSink` | `Record`, `session.records`, typed field values | The sink is internal; Python sees the delivered order. |
| `Failure` variants | `Failure` subclasses (`PackageError`, `DiagnosticsError`, `RequestError`, `NoRunError`, `HostError`, `BackendError`, `SolverError`, `IoError`) | Exceptions; keep stage, message and supplied codes. |
| `Metadata`, `ParamInfo`, `PortInfo`, `StreamInfo` | `Metadata`, typed info objects | Same fields and `where` text. |
| `ApiVerdict` | `Verdict`/`session.verdict()` | Same pass/fail, checks, fatal and target margins. |
| `Backend`, `SessionBuilt` | `Backend`, `Built` | Same names and selection rules. |
| `Plot` (CLI SVG) | `table.plot()` | Python Matplotlib over table columns; CLI SVG is separate (MD-89). |

The exact table will be completed in Tasks from the current exported API. The rules it must obey:

1. **Same concepts and operations.** A Python user must not meet a renamed simulator, a second
   project model, or a Python-only result shape. Method names follow Python spelling, but the
   concept and operation stay Rust's.
2. **Same outcome.** Defaults, validation, ordering, precision, error classification, codes and
   results match. A Pythonic exception replaces a Rust `Result`; it does not change the condition.
   CSV, DataFrames and plots are Python-side presentation; their text need not match CLI bytes.
3. **Pythonic shape only.** `snake_case`, properties, keyword arguments, context managers,
   iterables and exceptions are allowed. They are listed with their Rust counterpart and tested.
4. **No silent absence or addition.** A current Rust host capability missing from Python needs an
   explicit reviewed exception; a Python-only simulation capability is not allowed.
5. **Same-change pairing.** A Rust host change and its Python counterpart land in the same feature
   or branch. The gate fails on a missing, changed or stale row.
6. **No wildcard exceptions.** Every exception names an exact Rust item and has a reason. Rows that
   no longer match fail, so the table cannot rot.

## Current Reuse and Missing Seams

| Area | Found at the baseline | Design consequence |
| --- | --- | --- |
| Projects, requests | `piperine-api/src/project.rs`: `ApiProject::at`, `file`, `runs`, `check`, `request`. `request/run_table.rs` types keys; `request/overrides.rs` merges flags. CLI `commands/run.rs` selects the environment/backend and settings before `Session::open_announced`. | Share Rust validation and settings resolution. A Python keyword map is not a second run parser. |
| Session | `session.rs`: opening elaborates with structural bindings, then builds/binds. `run` takes the circuit after the initial input preflight and accepts `Rc<RefCell<dyn RecordSink>>`. `host.rs` has `drive`, `drive_pattern`, `set_at`, `set_text`, `subscribe`; `source.rs` has `NodeSource` and source writes. | Map existing methods and preserve refusal order. The one-shot `run` is not a resumable session; do not invent one. |
| Results | `table.rs`, `composite.rs`, `number_cell.rs`, `metadata.rs`, `record.rs`, `verdict.rs`, `noise.rs`. `Table::expanded` and `Plot::of` are CLI presentation; Python uses the typed table and Python libraries (MD-89). | Convert from Rust values, not from display text or raw device bytes. Keep exact numbers and absence. |
| Export and diagnostics | CLI `render/{csv,number,diagnostic,svg}.rs` hold the CLI presentation; `Failure::Display` alone omits source excerpts. | Keep CSV and SVG in the Python presentation layer (MD-89), using Python libraries. Share only the uncoloured diagnostic report needed for `str(error)` to match `piperine check`; no solver or CLI dependency from the extension. |
| Live execution | `host-ii` actions exist: drives, timed `set`s, source writes, subscriptions. `host-iii` waits, force/release, continuations and reads at an instant do not exist. | Bind the existing actions only; defer the rest. Do not add a Python stepping loop or solver hook. |
| Compiler | `piperine-transpile/src/{settings,rustc}.rs`: named compiler, else usable `PATH` compiler, else pinned toolchain on supported hosts; linker checked first. | Preserve its diagnostics, cache and fallback. Do not replace the provisioner or fall back to the interpreter. |
| Tests | `crates/piperine-cli/tests/twins.rs` marks the seven historical twins and compiled-only cases; `tests/scenarios.rs` owns the ngspice comparison. | Reuse the fixture commands as inputs to new host-parity tests, not new physical tolerances. |
| CLI commands | `piperine-cli` owns `check`, `run`, `test`, `new`, `fmt`, `clean`, package commands and the binary; `piperine-project` locates the package. | Add `py init` as a setup command, not a test runner; no solver or Python discovery. |
| Guards | `piperine-repository-guards` owns proof and source scans; `ItemScan` does not expose visibility. | The Python parity inventory and test matrix are dev-only helpers in the Python crate; do not change solver or guard rules. |

## Components and Interfaces

### 1. Package Boundary (PYH-01, PYH-07, PYH-16)

- **Location:** `crates/piperine-python/{Cargo.toml,pyproject.toml,src/lib.rs,python/piperine/}`.
  The facade and `_piperine.pyi` ship under `python/piperine/` with `py.typed`. Maturin builds a
  `cdylib` imported as `piperine._piperine` with `abi3` at the approved CPython 3.11 floor.
- The crate is a workspace member outside `default-members`. An opt-in Cargo feature activates the
  PyO3 dependency and extension module; maturin enables it. Ordinary workspace `--all-targets` and
  test builds leave it off, compile the pure Rust code that needs testing, and never discover or
  link Python. The package job builds, installs and tests the artifact with the feature on.
- `numpy` is a Python runtime requirement; pandas, Polars, Matplotlib and pytest are not imported
  eagerly or linked to Rust. Install from a full checkout that has workspace path dependencies.
  Document source-build Rust/linker prerequisites separately from the runtime compiler on first
  compiled simulation. Pin and test versions in the Python lane; publishing is out of scope.
- PyO3's `#[pyclass]`, `#[pymethods]`, `#[pyfunction]` and `#[pymodule]` are approved only here
  (MD-87). They do not create a general macro exception and do not touch generated device code.

### 2. Host Parity Gate (PYH-07, PYH-16)

- **Location:** a dev-only helper in `crates/piperine-python/tests/` plus the checked-in mapping
  table; no repository-guard or solver change. The helper reads the current public `piperine-api`
  host items (source/rustdoc inventory with visibility) and the installed `_piperine` module's
  types, methods, signatures, defaults and exception classes.
- Compare exact Rust item → Python member plus the documented adaptation. Fail on:
  a missing current Rust capability; a Python-only simulation capability; a changed
  name/signature/default/outcome; a stale exception; a wildcard exception. The test prints the
  complete missing/changed list, not just the first.
- The facade's Pythonic shapes are explicit rows (for example `Project.check` raising
  `ExceptionGroup`, `Table.columns` as a property, `Session.run` one-shot, `Failure` exceptions).
  A row must name the Rust owner and the test that proves the adaptation. The test matrix in
  component 7 uses the same Rust-item/Python-member keys.
- Value parity for the seven historical twins compares the typed Python table and records with the
  Rust host, not rendered CSV/SVG text. The textual goldens and ngspice tolerances are untouched;
  Python CSV/plot output is presentation (MD-89).

### 3. Request and Failure Adapter (PYH-02, PYH-03, PYH-06, PYH-08, PYH-14)

- **Location:** binding `src/project.rs`, `src/request.rs`, `src/failure.rs`; small shared Rust
  entry points under `piperine-api/src/{request,session,failure}`. `Project.open(PathLike | str)`
  adapts `ApiProject::at` or `ApiProject::file`; `Project.runs`, `.check()` and `.session(...)`
  expose Rust selection/checking. The session constructor is a facade alias for that path.
- Convert Python mappings and scalars to owned input values at the boundary. Use the Rust run-key
  types/validation and `ApiProject::request` merge. Move only the CLI's reusable environment and
  settings selection into an API helper. Keep CLI flags/usage/announcements in the CLI; no
  synthetic TOML parser or CPython dependency in Rust host logic. A Python-specific request input
  may lack a source span; its structured `P0010` is a `RequestError`, independent of the Rust
  `Failure::Host` mapping for run/host operations. Explicit backend selection stays above the
  environment and the manifest. Keep output routing (`csv`, `records`, `plot` paths and
  `all_checks`) CLI-specific rather than making `session.run()` write files.
- In a request, floats use Rust numeric bindings; textual values use its typed parameter-text path.
  For integer inputs outside lossless ordinary numeric transport, pass an exact literal accepted by
  `ParamText` (for example its radix form), not a narrowed value. Apply bindings in the Rust
  request before elaboration; live writes are separate actions. Metadata is a typed view over
  `Metadata`, including the `where` clause text, not a Python implementation of bounds or
  parameter default recomputation.
- Rust presents a structured failure snapshot: variant, stage, message, supplied code(s),
  diagnostics with source, and variant-specific data such as `asked` and `runs`. `code` is absent
  if Rust supplies no code or there is more than one diagnostic; keep individual codes in the
  diagnostic list. Exhaustive matches make a new Rust `Failure` variant a binding review. The CLI
  and Python use the same uncoloured diagnostic writer, not the CLI process or a regex over its
  message. Multi-failure `check` preserves independent failures as an `ExceptionGroup`.

### 4. Session Owner (PYH-03, PYH-05, PYH-08, PYH-10.1, PYH-13.1, PYH-14)

- **Location:** binding `src/session.rs` and an owner/transport module if required. The native
  session owns an exclusive command handle to a Rust worker. Construct, use and drop the Rust
  `Session`, live circuit and `RecordSink` on that worker. The project's immutable request inputs
  and owned requests/replies are the only data that cross the channel. No Python references,
  solver pointers, borrowed `StepView`, or `Rc<RefCell<...>>` cross threads. Compile-check the
  `Send` bounds of the actual DTOs; do not declare `unsafe impl Send` for a circuit.
- Per session there is at most one in-flight native operation. Calls which reenter while busy fail
  before a command is sent. The existing actions dispatch to the relevant Rust method: `set_text`,
  `set_at`, `drive`/`drive_pattern`, `source`/`source_at`, `subscribe`. `run()` uses the Rust
  one-shot rule: a preflight refusal before consuming the circuit remains repairable where Rust
  permits it; a consumed run is not replayed. Normal transient stop, model `finish`, model failure
  and transport `Closed` are distinct. `close()` when idle releases the worker and state once;
  idle close or drop never invalidates returned snapshots.
- The worker feeds a Rust-owned record collector and Rust verdict logic. Replies carry committed
  records and owned results, not a Python callback; maintain subscription, order and failure
  semantics. Keep only Rust result rows and selected records, not copies of accepted solver steps
  or hidden unbounded histories. `ApiVerdict` decides verdicts, including `fatal` and targets.
- **No live pause or cancellation.** `force`, `release`, waits, `run_until`, continued transients,
  reads/probes at an instant and interruption of a running simulation require `host-iii` or solver
  work. This feature does not add them and does not expose a Python substitution. While a native
  build or run is in progress, other Python threads may run because the binding releases the GIL.
  Python cannot interrupt that native call before it returns without a solver cancellation point;
  this feature does not add one, and it documents the limitation instead of claiming cancellation.

### 5. Results and Export (PYH-04, PYH-05, PYH-06, PYH-12)

- **Location:** binding `src/{table,record,value}.rs`; facade `python/piperine/{table,values}.py`.
  A native result owns the Rust `Table` and resolved analysis descriptor; snapshots can outlive the
  session. The only recursive conversion is from the typed Rust tree, shared by result, metadata and
  record bindings. Preserve option tags, enum names/payloads and `ABSENT` separately. Use
  sign-extended exact integer bytes from `WideCell::to_bytes` to make Python `int`; do not go
  through `f64` or the decimal digit limit of Python integer parsing. Carry binary128 format and
  bits; only plotting uses Rust's rounding to plotting coordinates.
- Produce requested homogeneous numeric columns lazily as contiguous owned buffers; load them with
  NumPy `frombuffer` using the matching dtype and explicit byte order. Safe Python-owned `bytes` or
  equivalent back the read-only view; no unsafe borrow into `Vec<Vec<TableCell>>` or promise of
  zero-copy from the solver. Object columns use the same scalar adapter; populate the
  one-dimensional array by cell so a tuple is not mistaken for an extra array dimension. Lazy
  materialization avoids boxing every numeric cell just to read one column. Python DataFrame
  conversion uses explicit object dtypes for exact/mixed objects, or refuses when lossless
  representation is unavailable. Neither mutates the source table.
- **CSV, DataFrames and plots are Python presentation (MD-89).** `table.to_csv(path)` uses
  Python's CSV support over the typed table; `to_pandas()`/`to_polars()` use those libraries when
  installed; `table.plot()` uses Matplotlib over the table's numeric columns. They preserve
  columns, values and absence and do not rerun the analysis. Their text is not required to match
  the CLI CSV/SVG bytes; the Rust host remains canonical for values and ordering. No CSV/SVG
  extraction from the CLI is required. A missing optional dependency is detected at the call, not
  at import; an unplottable table raises `ValueError`.
- **Diagnostics stay shared.** `str(error)` must match `piperine check` for the same single
  failure. Extract or expose the uncoloured diagnostic report writer in the host layer, with the
  existing CLI output as the regression oracle. This is host plumbing, not solver or numerical
  behavior; no CLI dependency from the extension.

### 6. CLI Python Setup (PYH-17)

- **Location:** `crates/piperine-cli/src/commands/py.rs` (or the CLI's command module for the
  `py` submenu), using `piperine-project` to locate the project. `piperine py init [DIR]` is a
  setup command; `piperine py` with no subcommand prints its help.
- Resolve the Python interpreter from `--python`, then `PYTHON`, then the platform's `python3`/
  `python`. Resolve the package source from `--source`, `PIPERINE_PYTHON_SOURCE`, or a
  `crates/piperine-python/pyproject.toml` found upward from the target project/current directory.
  A missing interpreter, pip, venv or source fails loud naming the step; no silent fallback.
- Create or reuse `DIR/.venv` with the standard library `venv`, install the local package and
  pytest into it, then write `DIR/tests/test_piperine.py` unless it exists without `--force`. The
  generated test imports `piperine`, opens the project and, when `--run NAME` is given, runs that
  run. If the project has no runs, the test only opens the project. Do not modify `Piperine.toml`.
- The command does not run pytest, discover tests or invoke the solver. Its only side effects are
  the venv, installed packages and the test file. A failed install leaves no test file that claims
  success. This is a runtime CLI convenience, not a new build dependency; the Rust build stays
  Python-free.

### 7. Python API Test Matrix (PYH-18)

- **Location:** `crates/piperine-python/tests/` plus a checked-in test matrix (for example
  `tests/api_cases.tsv`). It shares the exact Rust-item/Python-member keys with the parity mapping
  table and adds a test name and the asserted outcome.
- Every current host operation exposed by Python has at least one pytest test that calls it and
  asserts its specified success; validation/refusal/edge behavior gets its own case. Current
  analyses (`op`, `dc`, `ac`, `transient`, `noise`, `tf`, `pz`, `sens`, `pss`), project/session
  lifecycle, backend selection, typed tables/records/verdicts, metadata, parameters, existing host
  actions, CSV/DataFrame/plot presentation and the seven-twin value checks are covered.
- The gate runs in the Python test lane from the installed package: every matrix row names an
  existing test; every bound operation has a row; a stale row, missing test or bound operation with
  no test fails. Rust-only infrastructure may have a reviewed exception, but not a wildcard.
- This is feature-local test infrastructure. It does not change the Cargo proof-ledger rules or
  make the Rust gate execute Python.

## Deferred Host-iii and Future Host Features

The following are not implemented, stubbed or emulated in this design:

- `force`, `release`, waits, `run_until`, continued transients, reads/probes at an instant, async
  sequencing and interruption of a running simulation (`host-iii` and its solver owners).
- Buck S1, S1b and S2-S10 Python scenarios (they need the live waits; `buck-scenarios` owns them).
- S-parameters, Fourier, distortion, operating-point variables, multi-axis sweeps, Monte Carlo,
  optimization, gradients and live parameter defaults (their Rust host features do not exist yet).

When one lands, the same feature/branch adds its Python counterpart and mapping rows, with the same
parity gate. This feature ships no placeholder class, no `NotImplementedError` path pretending to
be the feature, and no solver hook.

## Error Handling

| Situation | Python observation |
| --- | --- |
| Read/open/check or request fails | `Failure` subclass with stage, message, supplied code and structured source detail. Invalid kwargs use `RequestError(P0010)`, with no fabricated source location; invalid Python call shape can use `TypeError`. |
| Backend preparation fails | `BackendError` preserving `rustc`, linker, cache or provisioner cause; no retry with a different backend. |
| Run fails after observations | Mapped Rust `Failure`, already delivered records survive, no result table. A model's `fatal` delivered in Rust's normal result is judged by `ApiVerdict`. |
| Busy or closed session, no verdict yet | `HostError` naming the state, `code=None`, no command silently queued. A consumed one-shot session is not replayed. |
| A run is in progress and the user interrupts | No cancellation or result table is promised before `host-iii`/solver support. The limitation is documented; Python does not kill a worker or fake a stop. |
| Absent column, optional dependency, CSV path failure | `KeyError` (missing or ambiguous name), `ImportError` (named dependency/extra), or `IoError` (path and I/O cause), respectively. |

## Planned Proofs

Each row will be pinned to named Rust or pytest tests in the Tasks phase, not claimed as existing
evidence. Unit and integration tests assert the specified outcomes, independent of the binding's
implementation. The final verifier re-derives coverage, including checks that distinguish a
missing binding, precision loss, a stale mapping and a lost record from a passing run.

| Requirement | Proof at execution |
| --- | --- |
| PYH-01 | Python-free Rust workspace build/test lane; separate package lane builds a wheel, installs into an isolated venv and imports from outside the repo. Confirm the ABI tag and CPython endpoints. No optional imports at startup. |
| PYH-02, PYH-03 | `examples/rc` run names and `step` grid with an override. Package run selection errors, lone file/required analysis, keyword validation, backend precedence, one-shot refusal and no implicit output files. |
| PYH-04, PYH-05 | Typed table and record fixture with exact binary and wide values, nested option and absences, empty/missing columns, lifetime after `close`, record order and partial failure prefix, failing check plus negative target and fatal verdict cases. CSV is parsed back to the same typed cells; optional DataFrame/plot adapters are covered with and without their packages. |
| PYH-06 | Match each `Failure` variant and diagnostics order; compare a one-failure `check` report byte for byte. Confirm encoded codes survive and no library output is printed. |
| PYH-07, PYH-16 | Checked-in mapping table review; installed-module inventory gate; remove one native binding and add one unbound Rust member, each fails. Typed adaptation and default-value tests pass. Compare the historical seven twins' typed tables and records with the Rust host for matching fixture requests. Check a compiled-only refusal on `interp` and a mixed run on `rust`. Existing textual goldens and ngspice tests unchanged. |
| PYH-08, PYH-09.1 | Structural bind, exact value and typed metadata, node source including refusal, representative analysis tables/reports and axes. Match the named `sens_divider` result and a DC sweep's axis against Rust. |
| PYH-10.1, PYH-13.1, PYH-14 | Existing drive/`set_at`/source/subscription actions match Rust validation and results; a second Python thread executes Python work while a native run is in progress, without a user callback entering the solver. Invalid named compiler and explicit supported interpreter smoke in separate process environments. |
| PYH-12 | Plot the RC transient with Matplotlib and verify labels and values from the typed table; optional extra absent and unplottable operating point fail distinctly. No CLI SVG byte comparison. |
| PYH-15 | Execute the current-host Book and README listings from the installed package; only then retire the current-host part of B4. A `host-iii`-dependent sketch must carry its deferred marker. Keep the Rust-only proof gates executable without Python. |
| PYH-17 | In a temporary project, `piperine py init` creates/reuses `.venv`, writes the test, leaves `Piperine.toml` unchanged, and handles `--force`, missing source, missing interpreter and failed install loudly. Use a recording test interpreter for the failure paths and one real end-to-end in the Python lane. |
| PYH-18 | The test matrix gate names a real pytest test for every bound host operation; remove a row, remove a test, or add a bound operation with no test and it fails. The installed-package suite covers every current analysis and host operation, including the seven-twin value comparison. |

**Parity inventory.** The Python crate's dev-only helper reads the current public host items and
their visibility, then inspects the installed `_piperine` module (not just the `.pyi`). It compares
types, signatures, defaults, field/variant mappings and declared exception classes with the mapping
table. A non-host exclusion is keyed by exact Rust item and reason; no wildcard or stale row. The
repository guards and solver are not modified by this gate.

**Test ownership.** The Python crate owns installed-package `pytest` coverage, including the API
test matrix, CSV, DataFrame and plot presentation. The CLI crate owns `piperine py init` tests in
temporary projects with a recording interpreter, plus one Python-lane end-to-end. The Rust API
owns request and value invariants; the CLI retains its output and golden tests. Book Python
listings are validated and executed in the Python lane; this feature does not change the Cargo
proof-ledger rules or make the Rust gate execute Python. The seven-twin value check uses the
existing fixture commands as input, not new numerical tolerances.

## Risks and Concerns

| Concern | Baseline evidence | Mitigation |
| --- | --- | --- |
| Lossy conversion or instance lifetime leaks | `piperine-api/src/table.rs:20-49`, `number_cell.rs:53-105` distinguish exact and absent cells; the session owns loaded modules. | Owned result snapshots and explicit dtype/bit tests; no raw views from a live device. |
| Host parity drifts | The current Python sketches already use names the Rust host does not have. | PYH-16 mapping table plus a mechanical gate; a Rust host change and its Python counterpart land together. |
| No live waits, force, release or continuation | `host-iii` is not being done; the current host has only scheduled drive/`set_at`/source/subscribe and one-shot runs. | Bind only what exists; defer the rest; no stub, fake or solver change. Buck S1 waits with `host-iii`. |
| GIL deadlock or racing simulation state | Thread-local sinks in `session.rs:715-723`; a native call can be long. | One owner and one command in flight; release the GIL while the worker runs; no user callback enters a solver iteration; no worker cancellation. |
| Python CSV/plot presentation differs from CLI | MD-89 makes those Python libraries presentation, not a byte clone; the CLI SVG is not reused. | Test typed table/record values and the Python presentation behavior; document the boundary. No byte-parity claim. |
| Diagnostic text drifts from `piperine check` | `Failure::Display` alone omits source excerpts; the CLI writer has them. | Share or expose the uncoloured diagnostic writer in the host layer; byte-test one failure against `piperine check`. |
| `piperine py init` touches external Python/pip/venv | External processes can fail or leave a partial venv; a generated test can be overwritten. | Fail loud, never write the test after a failed install, require `--force` to overwrite, and test in temp projects with a recording interpreter plus one real run. |
| Python test matrix drifts | A bound operation can exist without a test, or a test can be renamed. | Key the matrix to the parity mapping; fail on a missing/stale row or a test that does not collect. |
| Packaging/runtime compiler failures or hidden downloads | `piperine-transpile/src/rustc.rs:51-76` and `settings.rs` define build/prerequisite lookup. | Keep the pinned existing mirror/check/cache policy, surface causes, isolate fixture compiler tests, and test offline installed imports without running a compiled device. No additional network service. |
| Rule conflicts | `CLAUDE.md` bans proc-macro codegen; MD-87 is the narrow PyO3 approval. Repository guards pin members, docs, dependency edges and proof locations. | Keep the binding annotations only in `piperine-python`; keep named/typed owners, docs and `deny(missing_docs)`; do not add allow rows to hide unrelated violations. |
| Dependencies moving underneath the design | Roadmap item 11 precedes item 12; the current host surface may change before execution. | Re-read exact exports, errors and test oracles before estimating tasks. Do not bind a capability that has not landed; `host-iii` stays deferred. |

## Technical Decisions and Research

| Decision | Choice and rationale |
| --- | --- |
| Packaging and typed facade | Use the approved split and the approved `abi3-py311` floor. No NumPy C-API linkage: Python-side typed buffers avoid a second native ABI. The [maturin mixed layout](https://www.maturin.rs/project_layout.html) supports private native submodules and a `py.typed` package. [CPython's status table](https://devguide.python.org/versions/) shows 3.10 has ended support and 3.11 remains supported. |
| Binding annotations | PyO3 `#[pyclass]`, `#[pymethods]`, `#[pyfunction]` and `#[pymodule]` are approved only in `piperine-python` (MD-87). They do not change the no-macro rule for the core, generated devices, language or solver. |
| Host pairing | The Rust host is the contract. The Python facade mirrors it with only documented Pythonic shape adaptations; a mechanical gate fails missing, changed or stale mappings (MD-88, PYH-16). |
| Thread boundary | Keep the non-sendable run state on its owning worker and return plain Rust results. [PyO3 detachment](https://docs.rs/pyo3/latest/pyo3/marker/struct.Python.html) releases the GIL while native work runs. Do not promise cancellation or signal polling inside the run; that needs `host-iii`/solver support. |
| Values vs presentation | The Rust host is canonical for values, ordering, verdicts and diagnostic text. CSV, DataFrames and plots use Python libraries and are presentation (MD-89), not a byte-identical CLI clone. Only the uncoloured diagnostic report is shared or reproduced for `str(error)`. |
| No solver changes | This feature binds the current host. `force`, `release`, waits, `run_until`, continuations, reads at an instant and cancellation remain with `host-iii` and its solver owners. |
| Python setup | Use the standard-library `venv`, install the local source and pytest into it, and write a synchronous started test. No `uv` dependency, no `piperine py test` runner and no test discovery (Q7). |
| Python test matrix | A checked-in matrix shares the parity keys and names a real pytest test per bound operation; the gate runs in the Python lane and does not change Cargo proof rules. |
| Decision records | MD-86 records the maintainer-only merge rule; MD-87 the PyO3 and packaging approval; MD-88 the paired-host and no-solver boundary; MD-89 the Python-side presentation boundary. No unapproved exception is entered. The lesson store has no confirmed entries for this design. |

**Before Tasks:** Review the exact `piperine py init` flags and behavior, the exact mapping-table
and test-matrix rows, the session lifecycle and the documentation scope; freeze the shared Rust
surface against the current host and the deferred boundary. The compatibility floor, value
contract, packaging and Python-side presentation are approved. No feature tasks, implementation or
validation results are produced by this design pass.
