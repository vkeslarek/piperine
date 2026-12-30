# Python Host Tasks

## Execution Protocol (MANDATORY — do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its
Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is
the source of truth for the full flow (per-task cycle, sub-agent delegation, adequacy review,
Verifier, discrimination sensor).

**If the skill cannot be activated, STOP and tell the user — do not proceed without it.**

---

**Design**: `.specs/features/python-host/design.md`
**Spec**: `.specs/features/python-host/spec.md`
**Status**: Approved
**Approved**: 2026-12-03 - user: "o outro modelo estava fazendo a feature python-host [...] Eu gostaria que dispare um agent para fazer um audit se o código do outro modelo está bom, como um verifier independente. [...] terminou a feature, faz merge na main e manda para upstream."
**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-parity --test buck_whole --test buck_dpwm --test buck_control --test buck_boundary --test buck_power --test buck_supervisor --test buck_closed_loop --no-run 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-api --test buck_long --no-run 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-cli --test buck --test book_buck --no-run 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine --test buck_scenarios --test book_buck --no-run 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`
**Run py**: `rm -f /var/tmp/piperine-python-host-wheels/*.whl && CARGO_TARGET_DIR=/var/tmp/piperine-python-host-target CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 /var/tmp/piperine-python-venv/bin/maturin build --profile dev --manifest-path /home/keslarek/Git/piperine-python-host/crates/piperine-python/Cargo.toml --features python -o /var/tmp/piperine-python-host-wheels && /var/tmp/piperine-python-venv/bin/pip install --force-reinstall --no-deps /var/tmp/piperine-python-host-wheels/*.whl && cd /var/tmp && CARGO_TARGET_DIR=/var/tmp/piperine-python-host-target CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 /var/tmp/piperine-python-venv/bin/pytest -v -p no:cacheprovider --ignore=/home/keslarek/Git/piperine-python-host/crates/piperine-python/tests/test_setup.py /home/keslarek/Git/piperine-python-host/crates/piperine-python/tests`
**Run setup**: `cd /var/tmp && CARGO_TARGET_DIR=/var/tmp/piperine-python-host-target CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 /var/tmp/piperine-python-venv/bin/pytest -v -p no:cacheprovider /home/keslarek/Git/piperine-python-host/crates/piperine-python/tests/test_setup.py`
**Run api**: `cargo test -p piperine-api --lib`
**Run cli**: `cargo test -p piperine-cli --test commands`
**Run clibook**: `cargo test -p piperine-cli --test book`
**Run guards**: `cargo test -p piperine-repository-guards`
**Run book**: `cargo test -p piperine --test book host::`

### Rules every task follows

- **Branch ownership (MD-86).** Work only on `feature/python-host` and its worktree. Never check
  out, commit to, push to or merge into `main`; only the repository owner merges.
- **Current host only.** This feature binds `piperine-api` as it exists. It does not modify the
  solver, device ABI, analyses, numerical behavior, run control or transpiler. T4 and T5 are the
  only host-layer Rust helpers; no solver change.
- **No host-iii.** `force`, `release`, waits, `run_until`, continued transients, reads/probes at an
  instant and cancellation are not implemented, stubbed or faked. They stay with `host-iii`.
- **Values are canonical; presentation is Python.** CSV, DataFrames and plots use Python libraries.
  They do not need to match CLI CSV/SVG bytes; typed tables and records are the parity oracle
  (MD-89).
- **Tests are in the task.** Every task that creates or changes a tested layer writes its tests in
  the same task. No test is deferred, removed, weakened or skipped. The API test matrix names a
  real pytest test for every bound operation.
- **Fail loud.** No silent fallback, no guessed value, no swallowed error. PyO3/ABI exports and
  `#[test]` functions are the only free-function exceptions allowed by the project rules.
- **Zero warnings, documented items, no lint escapes.** No file-scope `#![allow]`; no
  `unwrap`/`expect` on a user-input path.
- **Build hygiene.** Use the worktree's `CARGO_TARGET_DIR` under `/var/tmp`; never share a target
  directory with another worktree; do not run `cargo clean`.
- **One atomic commit per task.** Commit locally with the message given. Do not push or merge unless
  the user explicitly asks. Record the test count before and after in `contract.md`; a decrease is
  a failure.
- **Python installed-package gate.** Python tests run from the installed package, not only from the
  checkout. A test-only code path is not acceptable.

---

## Test Coverage Matrix

> Generated from the repository guidelines and the feature spec — confirm before Execute.
> Guidelines found: `CLAUDE.md` (zero warnings, no free functions, doc comments, MD-28, MD-38),
> `AGENTS.md` (same), `crates/piperine-language/tests/suite_hygiene.rs` (test target hygiene),
> and the existing tests of record of `piperine-api`, `piperine-cli`, `piperine-parity`.
> The Python host has no baseline crate; this feature creates its test suite.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Contract and design records | none | Build gate only | `.specs/features/python-host/` | Build gate |
| Package manifests / workspace config | none | Build gate only | `crates/piperine-python/{Cargo.toml,pyproject.toml}`, root `Cargo.toml` | Build gate |
| Rust host helpers (`piperine-api`) | unit + integration | Every branch; positive and refusal paths; existing CLI output byte-identical for diagnostics | inline `#[cfg(test)]` and `crates/piperine-api/tests/*.rs` | `cargo test -p piperine-api` |
| CLI existing commands (diagnostics, backend/settings) | e2e | Existing output and precedence unchanged; the new host helper is exercised | `crates/piperine-cli/tests/commands/*.rs` | `cargo test -p piperine-cli` |
| Installed native extension and Python facade | e2e | Every bound operation; every current analysis; refusal/edge cases; installed package | `crates/piperine-python/tests/*.py` | Python gate |
| Python presentation (CSV, DataFrames, plot) | e2e | Columns, typed values, absence, labels; optional dependencies present/absent; no CLI byte claim | `crates/piperine-python/tests/*.py` | Python gate |
| CLI `piperine py init` | e2e | Happy path, idempotency, `--force`, missing source/interpreter, failed install, no test run | `crates/piperine-cli/tests/commands/py.rs` | `cargo test -p piperine-cli` |
| Parity and API test matrix | integration / e2e | Every bound operation has a test row; missing/stale row fails; installed package | `crates/piperine-python/tests/` | Python gate |
| Book and README Python examples | e2e | Every current-host example runs; deferred sketches are marked | `crates/piperine-python/tests/` | Python gate |
| Feature records and docs | none | Build gate and repository guards | `.specs/`, `GAPS.md`, `ROADMAP.md`, `CLAUDE.md`, `AGENTS.md` | Build gate |

## Gate Check Commands

> Generated from the repository — confirm before Execute. The Python gate is established by T3.

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick — API | After T4 or T5 | `cargo test -p piperine-api` |
| Quick — CLI | After T4, T5, T23 or T24 | `cargo test -p piperine-cli` |
| Quick — Python | After every Python binding, facade or matrix task | Python gate below |
| Build | After T1-T3, T26 and any config/docs-only task | `cargo build --workspace --all-targets` (zero warnings), then `cargo test -p piperine-repository-guards` |
| Full | T27 and the final feature gate | Build gate, `cargo test -p piperine-api`, `cargo test -p piperine-cli`, installed-package Python gate, then `cargo test --workspace` |

**Python gate** (the venv is created once, by T3, under `/var/tmp`; adapt the path to the worktree):

```sh
python3 -m venv /var/tmp/piperine-python-venv
/var/tmp/piperine-python-venv/bin/pip install maturin pytest numpy pandas polars matplotlib
CARGO_TARGET_DIR=/var/tmp/piperine-python-target CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  /var/tmp/piperine-python-venv/bin/maturin develop --profile dev --manifest-path crates/piperine-python/Cargo.toml --features python
# an editable install has no wheel: `test_setup.py` takes one built with `maturin build --profile dev --out <dir>`
PIPERINE_WHEEL=<dir>/<the wheel> /var/tmp/piperine-python-venv/bin/pytest crates/piperine-python/tests
```

**Installed-package gate** (fresh venv, import from outside the checkout):

```sh
python3 -m venv /var/tmp/piperine-python-install-venv
/var/tmp/piperine-python-install-venv/bin/pip install "./crates/piperine-python[all]" pytest
cd /var/tmp
# installed from a directory, so `test_setup.py` is told which wheel to set a project up with
PIPERINE_WHEEL=<a wheel of `maturin build --profile dev`> /var/tmp/piperine-python-install-venv/bin/pytest /home/keslarek/Git/piperine-python-host/crates/piperine-python/tests
```

The paths above are the planned worktree; adjust them to the actual worktree at Execute. The
Python gate must use the installed wheel/extension, not an import from the source directory.

---

## Execution Plan

Phases are ordered and run sequentially — each phase completes before the next begins, and tasks
within a phase execute in order.

**Batches** (~7 tasks, whole phases; sub-agent offer happens at Execute):
B1 = Phases 1-2 (T1-T6, 6 tasks), B2 = Phases 3-4 (T7-T14, 7 tasks; T10 merged into T9),
B3 = Phases 5-6 (T15-T22, 8 tasks), B4 = Phases 7-8 (T23-T27, 5 tasks).

### Phase 1: Contract and package foundation

Create the evidence base, the package layout and the importable extension.

```
T1 → T2 → T3
```

### Phase 2: Host helpers and typed failures

The two host-layer Rust helpers, then the Python exception surface that uses them.

```
T1 → T4
T1 → T5
T3 → T6
T4 → T6
```

### Phase 3: Project and session

Open a project, select a run, open a session and return typed results once.

```
T5 → T7
T6 → T7
T7 → T8 → T9
```

### Phase 4: Presentation and verdicts

Python CSV/DataFrames/plots and verdicts over the typed result.

```
T9 → T11
T9 → T12
T9 → T13
T9 → T14
```

### Phase 5: Metadata, analyses and host actions

Metadata and params, node sources, every current analysis and the host actions Rust already has.

```
T9 → T15 → T16
T9 → T17
T9 → T18
T16 → T18
```

### Phase 6: Runtime boundaries and gates

GIL/responsiveness, backend errors, the parity mapping and the API test matrix.

```
T9 → T19
T18 → T19
T5 → T20
T9 → T20
T19 → T21
T20 → T21
T21 → T22
```

### Phase 7: CLI Python setup

The `py` submenu and the scaffold command.

```
T3 → T23 → T24
T3 → T24
```

### Phase 8: Documents and closure

The Book, the scope documents and the full feature gate.

```
T22 → T25 → T26 → T27
```

---

## Task Breakdown

### T1: Contract: the tree against the design

**What**: Read every location `design.md` cites at `HEAD` and write `contract.md`: the exact
public `piperine-api` host items and signatures, the CLI commands and settings selection, the
existing Rust test targets, the seven-twin commands and fixture paths, and the baseline test
counts. A citation that no longer holds is reported before T2.

**Where**: `.specs/features/python-host/contract.md`
**Depends on**: None
**Reuses**: `.specs/features/host-ii/contract.md` (the form)
**Requirement**: PYH-16, PYH-18

**Tools**:
- MCP: NONE
- Skill: NONE (Execute uses `tlc-spec-driven`)

**Done when**:
- [x] `contract.md` lists every current public host type, method, field and enum the Python binding must cover, with its file and signature
- [x] The seven historical twin commands and fixture paths are recorded
- [x] Baseline counts for `cargo test -p piperine-api`, `cargo test -p piperine-cli` and the repository guards are recorded
- [x] No source file is changed

**Tests**: none
**Gate**: build

**Commit**: `docs(specs): python-host - contract of the tree against the design`

---

### T2: Package scaffold

**What**: Create `crates/piperine-python` with the maturin mixed layout, an optional `python`
feature, `abi3-py311`, a `cdylib`, `pyproject.toml`, `python/piperine/__init__.py`,
`python/piperine/py.typed` and a first `.pyi`. Add it as a workspace member but not a default
member. The ordinary Rust build must not require Python.

**Where**: `crates/piperine-python/{Cargo.toml,pyproject.toml,python/piperine/}`, root `Cargo.toml`
**Depends on**: T1
**Reuses**: The workspace layout and `piperine-api` dependency rules
**Requirement**: PYH-01

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] `crates/piperine-python` is a workspace member outside `default-members`
- [x] The `python` feature enables PyO3; the default build does not
- [x] `pyproject.toml` names `piperine._piperine`, the Python source directory and the feature
- [x] `cargo build --workspace --all-targets` passes with no Python toolchain
- [x] The package does not yet expose host behavior

**Tests**: none
**Gate**: build

**Commit**: `feat(python): package scaffold for the Python host`

---

### T3: Importable extension and Python gate

**What**: Add the minimal `#[pymodule] _piperine` and the public `piperine` facade import; build,
install into the feature venv and import from outside the checkout. Establish the Python and
installed-package gates and record their commands in `contract.md`.

**Where**: `crates/piperine-python/src/lib.rs`, `crates/piperine-python/python/piperine/__init__.py`,
`crates/piperine-python/tests/test_import.py`
**Depends on**: T2
**Reuses**: `piperine-api` package metadata
**Requirement**: PYH-01, PYH-07

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] `import piperine` succeeds from a directory outside the checkout
- [x] `piperine.__version__` and `piperine._piperine` exist and are tested
- [x] `pytest` collects and passes the import test in the installed-package lane
- [x] The Python gate and installed-package gate commands are recorded in `contract.md`
- [x] Test count: the new import tests pass; no existing test removed

**Tests**: e2e
**Gate**: quick (Python)

**Commit**: `feat(python): importable piperine extension`

---

### T4: Failure report in the host layer

**What**: Move the uncoloured diagnostic report out of the CLI-only renderer and expose it from
`piperine-api`; the CLI calls it. The bytes of `piperine check` stay identical. No solver or
numerical change.

**Where**: `crates/piperine-api/src/failure.rs` (or a new `failure/report.rs`), `crates/piperine-cli/src/render/diagnostic.rs`, tests
**Depends on**: T1
**Reuses**: `Diagnostic::render` and `PackageError::render`; existing CLI report tests
**Requirement**: PYH-06

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] `Failure` exposes one host-level report/render entry point for Python and the CLI
- [x] `piperine check` output is byte-identical on the existing one-error fixture
- [x] The new unit/integration tests cover a language diagnostic, a package error and a request error
- [x] `cargo test -p piperine-api` and `cargo test -p piperine-cli` pass
- [x] Test count: the new tests pass; no existing test removed

**Tests**: unit + integration + e2e
**Gate**: quick (API + CLI)

**Commit**: `feat(api): render a failure report for every host`

---

### T5: Runtime settings selection in the host layer

**What**: Move only the reusable environment/backend/settings selection out of the CLI command
into `piperine-api`; the CLI and the Python binding use it. The CLI flags, messages and precedence
stay as they are.

**Where**: `crates/piperine-api/src/{backend,session,settings}.rs`, `crates/piperine-cli/src/commands/run.rs`, tests
**Depends on**: T1
**Reuses**: `Backend::choose`, `Settings::from_environment`, `Session::open`;
`compile_commands/run.rs` precedence
**Requirement**: PYH-03, PYH-14

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] One API helper resolves the selected backend and settings with the current precedence
- [x] The CLI calls the helper; its existing tests and output are unchanged
- [x] New tests cover flag/variable/key/default and a named-compiler failure
- [x] `cargo test -p piperine-api` and `cargo test -p piperine-cli` pass
- [x] Test count: the new tests pass; no existing test removed

**Tests**: unit + integration + e2e
**Gate**: quick (API + CLI)

**Commit**: `feat(api): one runtime settings selection for every host`

---

### T6: Typed failures and diagnostics in Python

**What**: Map every `Failure` variant to a Python exception subclass with stage, message, supplied
code and structured diagnostics; a failure list keeps its order and individual codes; `str(error)`
uses T4's report. The library prints nothing. The `Project.check` binding and its `ExceptionGroup`
behavior arrive in T7.

**Where**: `crates/piperine-python/src/failure.rs`, `crates/piperine-python/python/piperine/errors.py`,
`crates/piperine-python/tests/test_errors.py`
**Depends on**: T3, T4
**Reuses**: T4 report; `piperine_api::Failure`
**Requirement**: PYH-06

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] Every current `Failure` variant has a Python exception class and a test
- [x] Codes, stages and diagnostic order survive; a failure list keeps its individual codes
- [x] `str(error)` equals the `piperine check` report for the same single failure
- [x] Python gate passes
- [x] Test count: the new tests pass; no existing test removed

**Tests**: e2e
**Gate**: quick (Python)

**Commit**: `feat(python): typed failures and diagnostics`

---

### T7: Open and inspect a project

**What**: Bind `ApiProject::at`, `file`, `runs` and `check` to `piperine.Project.open`,
`.runs` and `.check()`. Preserve package/lone-file rules and run order.

**Where**: `crates/piperine-python/src/project.rs`, `crates/piperine-python/python/piperine/project.py`,
`crates/piperine-python/tests/test_project.py`
**Depends on**: T5, T6
**Reuses**: `ApiProject`, `Checked`, `Failure`
**Requirement**: PYH-02, PYH-03

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] A package directory and a lone `.msl` file open by Rust's rules
- [x] `project.runs` follows manifest order and is empty for a lone file
- [x] A failing `check` raises the mapped exception; multiple failures use `ExceptionGroup`
- [x] Python gate passes
- [x] Test count: the new tests pass; no existing test removed

**Tests**: e2e
**Gate**: quick (Python)

**Commit**: `feat(python): open and inspect a project`

---

### T8: Select a run and open a session

**What**: Bind `Project.session`, `Session(path, ...)`, keyword overrides and the `time_resolution`
alias. Preserve Rust selection, `NoRunError`, `P0010` validation, backend precedence and the
lone-file analysis rule.

**Where**: `crates/piperine-python/src/request.rs`, `crates/piperine-python/src/session.rs`,
`crates/piperine-python/python/piperine/session.py`, `crates/piperine-python/tests/test_session.py`
**Depends on**: T7
**Reuses**: `ApiProject::request`, `RequestOverrides`, `RunSpec`, T5 settings helper
**Requirement**: PYH-03, PYH-08

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] Named/sole/zero/multiple runs select exactly as Rust
- [x] Unknown keys and bad values raise `RequestError(P0010)` before a run
- [x] `Session(path, ...)` is the documented facade alias and both aliases are tested
- [x] Python gate passes
- [x] Test count: the new tests pass; no existing test removed

**Tests**: e2e
**Gate**: quick (Python)

**Commit**: `feat(python): select a run and open a session`

---

### T9: Run once and return typed results

**What**: Bind `Session.run` with an owned Rust record collector and the `Table`/`TableCell`
conversion: columns, NumPy snapshots, exact `f16`/`f32`/`f128`, wide integers, text, composites,
`Option`, `ABSENT`, NaN, empty/missing/ambiguous columns, and lifetime after `session.close()`.
Expose `session.records` in delivery order; preserve partial records on failure and the one-shot
refusal; do not write CLI output files.

**Where**: `crates/piperine-python/src/session.rs`, `crates/piperine-python/src/record.rs`,
`crates/piperine-python/src/table.rs`, `crates/piperine-python/src/value.rs`,
`crates/piperine-python/python/piperine/session.py`, `crates/piperine-python/python/piperine/table.py`,
`crates/piperine-python/tests/test_run.py`, `crates/piperine-python/tests/test_table.py`
**Depends on**: T8
**Reuses**: `Session::run`, `RecordSink`, `Record`, `Table`, `TableCell`, `CompositeCell`,
`FloatCell`, `WideCell`, `ABSENT`
**Requirement**: PYH-03, PYH-04, PYH-05

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] A successful run returns the same typed table the Rust host returns
- [x] A second `run()` raises the Rust refusal; no implicit rebuild or replay
- [x] Records remain in delivery order; a failed run keeps the prefix and returns no table
- [x] `csv`/`records`/`plot` manifest destinations create no files from Python
- [x] The typed fixture asserts every value contract row and its dtype
- [x] A value past `2**53`, a wide signed integer and exact binary128 bits survive
- [x] `None`, `Some(None)`, `ABSENT` and NaN stay distinct
- [x] Empty, missing and ambiguous columns behave as specified; arrays outlive `close()`
- [x] Python gate passes
- [x] Test count: the new tests pass; no existing test removed

**Tests**: e2e
**Gate**: quick (Python)

**Commit**: `feat(python): run a session and return typed results`

---

### T11: CSV export with Python libraries

**What**: Implement `table.to_csv(path)` with Python's `csv` support over the typed table. Preserve
columns, values, composite expansion and absence; no analysis rerun; `IoError` on write failure.
Do not claim CLI byte parity.

**Where**: `crates/piperine-python/python/piperine/table.py`, `crates/piperine-python/tests/test_csv.py`
**Depends on**: T9
**Reuses**: The typed table and its composite leaves
**Requirement**: PYH-04.2

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] A round-trip parse of the CSV gives the same typed cells
- [x] Composite and absent values are written as specified; no analysis reruns
- [x] A write failure raises `IoError` naming the path
- [x] The test states explicitly that CLI CSV byte parity is not claimed
- [x] Python gate passes
- [x] Test count: the new tests pass; no existing test removed

**Tests**: e2e
**Gate**: quick (Python)

**Commit**: `feat(python): CSV export with Python libraries`

---

### T12: DataFrame conversions

**What**: Implement `to_pandas()` and `to_polars()` when installed; preserve column order and typed
objects; refuse losslessly impossible containers with `ValueError`; missing dependency raises
`ImportError`.

**Where**: `crates/piperine-python/python/piperine/table.py`, `crates/piperine-python/tests/test_dataframes.py`
**Depends on**: T9
**Reuses**: The typed table
**Requirement**: PYH-04.3

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] pandas and Polars conversions pass when installed and fail with the named `ImportError` when not
- [x] Object columns keep exact types; duplicate-name refusal is tested
- [x] Neither conversion mutates the table
- [x] Python gate passes
- [x] Test count: the new tests pass; no existing test removed

**Tests**: e2e
**Gate**: quick (Python)

**Commit**: `feat(python): DataFrame conversions`

---

### T13: Plot with Matplotlib

**What**: Implement `table.plot()` using Matplotlib over the table's numeric columns. Preserve
labels and values; missing `piperine[plot]` gives `ImportError`; an unplottable table gives
`ValueError`. No CLI SVG byte claim.

**Where**: `crates/piperine-python/python/piperine/table.py`, `crates/piperine-python/tests/test_plot.py`
**Depends on**: T9
**Reuses**: The typed table
**Requirement**: PYH-12

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] The RC transient plot has the expected labels and series values
- [x] Missing Matplotlib and an unplottable table fail distinctly
- [x] The test states explicitly that CLI SVG byte parity is not claimed
- [x] Python gate passes
- [x] Test count: the new tests pass; no existing test removed

**Tests**: e2e
**Gate**: quick (Python)

**Commit**: `feat(python): plot a table with Matplotlib`

---

### T14: Verdicts from the Rust host

**What**: Bind `ApiVerdict`/`session.verdict()`: pass/fail, check count, failed checks, fatal record
and target margins. Before a completed run it refuses; a negative target does not fail a passing
`require`; a model `fatal` is a verdict, not an exception.

**Where**: `crates/piperine-python/src/verdict.rs`, `crates/piperine-python/python/piperine/verdict.py`,
`crates/piperine-python/tests/test_verdict.py`
**Depends on**: T9
**Reuses**: `ApiVerdict::judge`, `Record`
**Requirement**: PYH-05.2

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] Passing, failing, fatal and target-margin cases match Rust
- [x] `session.verdict()` before a completed run refuses
- [x] A negative target remains a pass when every `require` passes
- [x] Python gate passes
- [x] Test count: the new tests pass; no existing test removed

**Tests**: e2e
**Gate**: quick (Python)

**Commit**: `feat(python): verdicts from the Rust host`

---

### T15: Metadata and parameters

**What**: Bind `Session::metadata` and pre-elaboration `params`/`param_texts`; expose the `where`
clause text, structural flags, port and stream information. Exact integers and textual values do
not go through `f64`.

**Where**: `crates/piperine-python/src/metadata.rs`, `crates/piperine-python/python/piperine/metadata.py`,
`crates/piperine-python/tests/test_metadata.py`
**Depends on**: T9
**Reuses**: `Metadata`, `ParamInfo`, `PortInfo`, `StreamInfo`, `RequestOverrides`
**Requirement**: PYH-08

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] A structural bind before elaboration changes the selected shape
- [x] An exact wide input and its out-of-range rejection match Rust
- [x] Metadata keeps parameter order, `where` text and structural flags
- [x] Python gate passes
- [x] Test count: the new tests pass; no existing test removed

**Tests**: e2e
**Gate**: quick (Python)

**Commit**: `feat(python): metadata and parameters`

---

### T16: Node sources

**What**: Bind `NodeSource` (DC, optional AC magnitude/phase, piecewise-linear corners) and the
source actions. Preserve the missing-source refusal; there is no implicit voltage source.

**Where**: `crates/piperine-python/src/source.rs`, `crates/piperine-python/python/piperine/source.py`,
`crates/piperine-python/tests/test_source.py`
**Depends on**: T15
**Reuses**: `NodeSource`, `Session::source`, `Session::source_at`
**Requirement**: PYH-08.2, PYH-10.1

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] DC, AC and PWL sources produce the Rust request and result
- [x] A missing source for a node port raises the Rust refusal
- [x] No implicit voltage source exists
- [x] Python gate passes
- [x] Test count: the new tests pass; no existing test removed

**Tests**: e2e
**Gate**: quick (Python)

**Commit**: `feat(python): node sources`

---

### T17: Every current analysis

**What**: Bind `op`, `dc`, `ac`, `transient`, `noise`, `tf`, `pz`, `sens` and `pss` through the
current session. Return Rust's table/report in the same order and units; keep the sweep axis and
noise report.

**Where**: `crates/piperine-python/src/analyses.rs`, `crates/piperine-python/python/piperine/session.py`,
`crates/piperine-python/tests/test_analyses.py`
**Depends on**: T9
**Reuses**: `Session::run`, `Table`, `NoiseReport`, `RequestAnalysis`
**Requirement**: PYH-09.1

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] Each current analysis has at least one positive test and its own table/report assertion
- [x] The DC sweep axis is first; noise exposes the report, not only the table
- [x] `sens_divider` and the sweep axis match the Rust host
- [x] Python gate passes
- [x] Test count: the new tests pass; no existing test removed

**Tests**: e2e
**Gate**: quick (Python)

**Commit**: `feat(python): every current analysis`

---

### T18: Host actions Rust already has

**What**: Bind `drive`, `drive_pattern`, `set_at`, `set_text`, `source`, `source_at` and `subscribe`.
Preserve Rust validation, ordering and refusals. Do not expose `force`, `release`, waits,
`read`/`probe` at an instant or `run_until`.

**Where**: `crates/piperine-python/src/host.rs`, `crates/piperine-python/python/piperine/session.py`,
`crates/piperine-python/tests/test_host_actions.py`
**Depends on**: T9, T16
**Reuses**: `Session::drive`, `drive_pattern`, `set_at`, `set_text`, `subscribe`, `source`, `source_at`
**Requirement**: PYH-10.1

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] A driven/`set_at` mixed run matches the Rust request and result
- [x] Every current action's refusal path is tested; a refused action changes nothing
- [x] `force`, `release`, waits, read-at-instant and `run_until` are absent from the installed module
- [x] Python gate passes
- [x] Test count: the new tests pass; no existing test removed

**Tests**: e2e
**Gate**: quick (Python)

**Commit**: `feat(python): the host actions Rust already has`

---

### T19: Responsive native calls

**What**: Release the GIL while a native build or run works, and keep one in-flight operation per
session. Other Python threads execute; no user callback enters a solver iteration. No cancellation
promise is added.

**Where**: `crates/piperine-python/src/session.rs`, `crates/piperine-python/tests/test_runtime.py`
**Depends on**: T9, T18
**Reuses**: PyO3 detach; the session worker boundary
**Requirement**: PYH-13.1

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] A second Python thread executes while a native run is in progress
- [x] A second in-flight operation on one session is refused; a closed session is refused
- [x] No user Python callback is invoked from the solver
- [x] The documentation states that cancellation remains with `host-iii`
- [x] Python gate passes
- [x] Test count: the new tests pass; no existing test removed

**Tests**: e2e
**Gate**: quick (Python)

**Commit**: `feat(python): responsive native calls`

---

### T20: Backend errors keep their cause

**What**: Expose explicit backend selection and map missing compiler, linker, cache or provisioner
failures to `BackendError` with the Rust cause. No automatic fallback; explicit `interp` works for
its supported subset.

**Where**: `crates/piperine-python/src/backend.rs`, `crates/piperine-python/python/piperine/backend.py`,
`crates/piperine-python/tests/test_backend.py`
**Depends on**: T5, T9
**Reuses**: T5 helper, `Backend`, `Failure::Backend`
**Requirement**: PYH-14

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] `backend="rust"`/`"interp"` and environment precedence match Rust
- [x] A deliberately invalid compiler path raises `BackendError` naming the cause
- [x] No fallback backend is attempted; explicit `interp` runs its supported model
- [x] Python gate passes
- [x] Test count: the new tests pass; no existing test removed

**Tests**: e2e
**Gate**: quick (Python)

**Commit**: `feat(python): backend errors keep their cause`

---

### T21: Host surface parity gate

**What**: Add the checked-in Rust→Python mapping table and the installed-module inventory gate.
Every current public host item is mapped or has an exact reviewed exception; missing, changed or
stale rows fail. The host pairing rules of MD-88/PYH-16 are enforced.

**Where**: `crates/piperine-python/tests/host_surface.tsv`, `crates/piperine-python/tests/test_host_surface.py`
**Depends on**: T19, T20
**Reuses**: `contract.md`, all binding tasks T3-T9 and T11-T20
**Requirement**: PYH-07, PYH-16

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] The mapping table covers every current public host operation the Python binding exposes
- [x] Every Pythonic adaptation and exception names its Rust item and reason; no wildcard
- [x] Removing one native binding and adding one unbound Rust host member each fail the gate
- [x] The gate inspects the installed module, not only the `.pyi`
- [x] Python gate passes
- [x] Test count: the new gate tests pass; no existing test removed

**Tests**: e2e
**Gate**: quick (Python)

**Commit**: `test(python): host surface parity gate`

---

### T22: API test matrix gate

**What**: Add the Python API test matrix keyed to the same Rust items as T21. Every bound operation
has at least one pytest test; every row names an existing test; missing, removed or stale rows
fail. The matrix covers every current analysis, host action, typed result, metadata and
presentation path.

**Where**: `crates/piperine-python/tests/api_cases.tsv`, `crates/piperine-python/tests/test_api_matrix.py`
**Depends on**: T21
**Reuses**: T21 keys; all Python tests from T3-T9 and T11-T20
**Requirement**: PYH-18

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] Every bound operation has a row and each row names a real pytest test
- [x] Removing a test row, removing a test, or adding a bound operation with no test fails
- [x] Tests run from the installed package and cover backend selection and the seven-twin value comparison
- [x] Python gate passes
- [x] Test count: the new matrix tests pass; no existing test removed

**Tests**: e2e
**Gate**: quick (Python)

**Commit**: `test(python): every bound host feature has a Python test`

---

### T23: CLI `py` submenu

**What**: Add the `py` submenu to the command tree with `init` and its flags (`--source`,
`--python`, `--venv`, `--run`, `--force`). `piperine py` with no subcommand prints help. No
Python test runner or discovery is added.

**Where**: `crates/piperine-cli/src/cli.rs`, `crates/piperine-cli/src/commands/py.rs`,
`crates/piperine-cli/tests/commands/py.rs`, `crates/piperine-cli/tests/commands/main.rs`
**Depends on**: T3
**Reuses**: The clap builder command tree; `piperine-project`; Q7's pytest runner
**Requirement**: PYH-17

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] `piperine py --help` lists `init`; `piperine py` alone prints help
- [x] The flags parse and invalid values fail with a usage error
- [x] `piperine py test` is not a command
- [x] The command module is registered in the `commands` target with its `//!` scope header
- [x] `cargo test -p piperine-cli` passes
- [x] Test count: the new CLI tests pass; no existing test removed

**Tests**: e2e
**Gate**: quick (CLI)

**Commit**: `feat(cli): py submenu for Python setup`

---

### T24: `piperine py init`

**What**: Implement the scaffold: resolve source/interpreter, create/reuse `.venv`, install the
local package and pytest, write `tests/test_piperine.py`, support `--run` and `--force`, and keep
`Piperine.toml` untouched. Fail loud on a missing project/source/interpreter or failed install;
never run pytest or discover tests.

**Where**: `crates/piperine-cli/src/commands/py.rs`, `crates/piperine-cli/tests/commands/py.rs`,
`crates/piperine-python/tests/test_setup.py`
**Depends on**: T23, T3
**Reuses**: T23 command tree; local `piperine-python`; standard-library `venv`; pytest
**Requirement**: PYH-17

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] A temp project gets `.venv` and `tests/test_piperine.py`; `Piperine.toml` is unchanged
- [x] A second run reuses the venv and leaves the test; `--force` replaces it
- [x] Missing `Piperine.toml`, source, interpreter or failed install fails naming the step
- [x] The generated test opens the project and, with `--run`, runs that run; no test is run by the CLI
- [x] `cargo test -p piperine-cli` and the Python installed-package lane pass
- [x] Test count: the new CLI/Python tests pass; no existing test removed

**Tests**: e2e
**Gate**: full

**Commit**: `feat(cli): py init creates the Python host environment`

---

### T25: The Book's run examples and the host library chapter

**What**: Teach the reader to run what they learn three ways, the `piperine` command from bash, the
Python host and the Rust host, in the chapter where each thing is learned, and keep one in-depth
chapter as the reference of the host library (PYH-15.2). Only the current host is shown.

- Run examples, spread through the Book: chapter 1 (the first program, with `piperine py init` and the
  Rust dependency, each line explained), 5 (a lone file, flags, records), 8 (the waveform as a
  DataFrame and a plot), 9 (the verdict), 10 (one stream and a measurement), 11 (a param and a sweep),
  12 (open and check a project), 14 (a failure and its diagnostics), 15 (CSV, metadata, `py init`, and a
  table that maps shell, Python and Rust per task). Each is a tab group of bash, Python and Rust with one
  shared output; the first occurrence explains every line, later ones show only what is new (a Rust
  listing is a whole program in the source and shows the lines `data-host-lines` selects).
- Chapter 23, "The host library", is reference only: one library in two languages and the naming
  differences, setup (`piperine py init` and its arguments, the Rust dependency), the project, every
  request key in its three spellings, the life of a session and the before-run actions, the table and the
  typed values, records, the verdict, metadata, the eight failure kinds, backends and threads, and what
  is not in the library yet (the `host-iii` work, named and not shown as runnable).

Amended twice on 2026-12-03. First, user: "eu preciso que incorpore no python-host incluir exemplos de
código de host tanto python quanto rust para os usuários. Precisamos mostrar que dá para eles usarem as
ferramentas", then "Não fio, só no book... Precisa colocar os exemplos de run via bash/host python/host
rust...". The first delivery put all of it in one chapter of five scenarios; the user refused it: "Ficou
uma merda. Eu achei que tu ia espalhar os exemplos para o user aprender conforme lê o livro e tenha uma
melhor leitura e ter apenas o detalhe do detalhe do que existe no host no capítulo do in depth. [...]
Lembrando que o livro precisa ser didatico". This is the shape above. The examples live in the Book only.

**Where**: `docs/book/content.html` (the chapters above), `docs/book/build.py` and `docs/book/template.html` (Python highlighting, the tab groups, `data-host-lines`), `crates/piperine-python/tests/test_book.py`, `tests/book/host.rs`, `tests/book/inventory.tsv`
**Depends on**: T22
**Reuses**: The installed package; the Book's CLI listing layout (`data-cli-project`, `cli-file` marks)
**Requirement**: PYH-15

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] The run examples stand in the chapters that teach each thing, as bash, Python and Rust, and grow gradually; no chapter of Part 1 lists the whole API
- [x] Chapter 23 is the in-depth reference of the host library and repeats no tutorial
- [x] The Book uses only the delivered current host; `force`, `release`, waits, `run_until`, continued transients and cancellation are named as not in the library and never shown as runnable
- [x] Every Python listing is run by installed-package pytest (`test_book.py`) in the directory the Book describes and prints the Book's output block
- [x] Every Rust listing is built as a user of the crate `piperine` and run by `tests/book/host.rs`, and prints the same output block
- [x] Every bash output listing is held by the Book's CLI listing test
- [x] Every new block and every value sentence has its row in `tests/book/inventory.tsv`; the Book builds
- [x] Python gate passes
- [x] Test count: the Book-example tests pass; no existing test removed or weakened

**Tests**: e2e
**Gate**: quick (Python)

**Commit**: `docs(book): the Python host of the current API`

---

### T26: Scope documents and B4

**What**: Update `GAPS.md`, `ROADMAP.md`, `CLAUDE.md`, `AGENTS.md` and the spec traceability to say
what is delivered and what remains with `host-iii`: no Python test discovery, no solver change, no
byte-identical CSV/SVG claim. Close only the current-host part of B4.

**Where**: `GAPS.md`, `ROADMAP.md`, `CLAUDE.md`, `AGENTS.md`, `.specs/features/python-host/spec.md`
**Depends on**: T25
**Reuses**: T25 examples and the existing repository records
**Requirement**: PYH-15

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] B4 is closed only for the current host; `host-iii` capabilities remain named
- [x] No document claims force/release/waits, async sequencing, solver changes or CSV/SVG byte parity
- [x] `cargo build --workspace --all-targets` and `cargo test -p piperine-repository-guards` pass
- [x] Existing repository records are updated, not deleted

**Tests**: none
**Gate**: build

**Commit**: `docs: python host scope and deferred host-iii`

---

### T27: Full feature gate and handoff

**What**: Run the full feature gate, record the final test counts and traceability, and hand off
the branch. Do not merge, do not mark the feature verified before the independent Verifier.

**Where**: `.specs/features/python-host/contract.md`, `.specs/features/python-host/tasks.md`
**Depends on**: T26
**Reuses**: Every task above
**Requirement**: PYH-15

**Tools**:
- MCP: NONE
- Skill: NONE

**Done when**:
- [x] Build gate passes with zero warnings
- [x] `cargo test -p piperine-repository-guards` passes
- [x] `cargo test -p piperine-api` and `cargo test -p piperine-cli` pass
- [x] Installed-package Python gate and the API test matrix pass
- [x] `cargo test --workspace` passes once for the feature (or the documented known-red baseline is reported, not hidden)
- [x] Final test counts and the branch handoff are recorded; no merge into `main`

**Tests**: none
**Gate**: full

**Commit**: `test: python-host full feature gate`

---

## Checks

**C1** - The installed distribution is a CPython 3.11 stable-ABI wheel, imports from outside the checkout, and a fresh venv installs it from the source directory. (PYH-01.1)
Proof: run py | test_import.py::test_the_facade_imports_the_native_extension PASSED
Proof: run py | test_import.py::test_the_wheel_carries_the_stable_abi_tag_of_the_floor PASSED
Proof: run py | test_import.py::test_the_package_is_imported_from_the_installation_not_the_checkout PASSED
Proof: run setup | test_setup.py::test_init_creates_the_environment_and_the_test PASSED

**C2** - The extension is outside the default members, so the default build and the Rust tests need no Python. (PYH-01.2)
Proof: run guards | default_members_are_the_green_crates ... ok
Proof: run guards | the_python_binding_library_stays_optional_behind_the_python_feature ... ok
Proof: run guards | only_the_python_crate_manifest_names_the_python_library ... ok

**C3** - A package directory opens with its runs in manifest order, a lone file with none, and a file under `src/` is refused. (PYH-02.1)
Proof: run py | test_project.py::test_a_package_opens_and_lists_its_runs_in_manifest_order PASSED
Proof: run py | test_project.py::test_a_lone_file_opens_with_no_run_table PASSED
Proof: run py | test_project.py::test_a_file_under_the_package_src_is_refused PASSED

**C4** - A named or sole run is selected; zero, several or an unknown name is `NoRunError`; a lone file needs an analysis; `Session(path)` is the alias. (PYH-03.1)
Proof: run py | test_session.py::test_a_named_run_is_selected PASSED
Proof: run py | test_session.py::test_the_sole_run_is_selected_without_a_name PASSED
Proof: run py | test_session.py::test_no_name_with_several_runs_is_no_run_error PASSED
Proof: run py | test_session.py::test_an_unknown_run_name_is_no_run_error PASSED
Proof: run py | test_session.py::test_a_lone_file_needs_an_analysis PASSED
Proof: run py | test_session.py::test_session_path_is_the_project_session_alias PASSED

**C5** - An unknown key or a bad value is `RequestError` P0010 before a run, `time_resolution` is `resolution` and both together are refused, and the backend precedence is the Rust one. (PYH-03.2)
Proof: run py | test_session.py::test_an_unknown_keyword_is_request_error_p0010 PASSED
Proof: run py | test_session.py::test_a_bad_keyword_value_is_request_error_p0010 PASSED
Proof: run py | test_session.py::test_time_resolution_is_the_resolution_alias PASSED
Proof: run py | test_session.py::test_the_backend_keyword_then_environment_then_key_then_rust PASSED
Proof: run py | test_session.py::test_a_bad_backend_keyword_and_a_bad_environment_value_are_p0010 PASSED
Proof: run py | test_python_edges.py::test_an_unknown_backend_name_is_the_request_error_p0010 PASSED
Proof: run py | test_python_edges.py::test_a_command_line_output_key_is_refused_not_ignored PASSED
Proof: run py | test_book.py::test_a_keyword_the_library_refuses_is_a_request_error PASSED
Proof: run api | the_selected_backend_is_the_flag_then_the_variable_then_the_key_then_rust ... ok
Proof: run py | test_request_keys.py::test_a_tolerance_reaches_the_design[reltol-0.0001] PASSED
Proof: run py | test_request_keys.py::test_a_tolerance_reaches_the_design[abstol-1e-13] PASSED
Proof: run py | test_request_keys.py::test_a_tolerance_reaches_the_design[vntol-2e-06] PASSED
Proof: run py | test_request_keys.py::test_a_tolerance_reaches_the_design[trtol-5.0] PASSED
Proof: run py | test_request_keys.py::test_a_tolerance_changes_the_transient PASSED
Proof: run py | test_request_keys.py::test_simparam_entries_are_read_by_name PASSED
Proof: run py | test_request_keys.py::test_a_nodeset_selects_the_operating_point_of_a_bistable_node PASSED
Proof: run py | test_request_keys.py::test_a_round_count_is_a_positive_whole_number[maxrounds] PASSED
Proof: run py | test_request_keys.py::test_a_round_count_is_a_positive_whole_number[maxmicro] PASSED
Proof: run py | test_request_keys.py::test_streams_replace_the_streams_the_run_records PASSED
Proof: run py | test_metadata.py::test_a_bool_is_no_number_for_a_real_param PASSED

**C6** - `run()` returns the table, prints nothing and creates no output file; a second `run()` is the Rust refusal (`BackendError`). (PYH-03.3)
Proof: run py | test_run.py::test_manifest_output_destinations_create_no_files PASSED
Proof: run py | test_run.py::test_a_second_run_is_the_rust_refusal PASSED
Proof: run py | test_errors.py::test_the_library_prints_nothing PASSED
Proof: run py | test_book.py::test_a_second_run_is_a_host_error_and_a_refused_keyword_is_a_request_error_of_the_host_stage PASSED

**C7** - Every public Rust host item is bound or an exact reviewed exception, with the same parameters, defaults, fields and variants. (PYH-16.1)
Proof: run py | test_host_surface.py::test_the_checked_in_table_covers_the_installed_host_surface PASSED
Proof: run py | test_host_surface.py::test_a_changed_signature_fails_the_gate PASSED
Proof: run py | test_host_surface.py::test_a_changed_default_or_shape_fails_the_gate PASSED
Proof: run py | test_host_surface.py::test_a_reordered_parameter_list_fails_the_gate PASSED
Proof: run py | test_host_surface.py::test_a_default_that_is_not_none_fails_the_gate_unless_reviewed PASSED

**C8** - Every Pythonic adaptation of a signature is listed with its Rust counterpart and its reason, and names a bound row. (PYH-16.2)
Proof: run py | test_host_surface.py::test_every_signature_adaptation_names_a_bound_row PASSED

**C9** - A current Rust capability with no binding and no exception fails the parity gate, and a removed native binding fails it too. (PYH-16.3)
Proof: run py | test_host_surface.py::test_a_missing_binding_and_an_unbound_rust_member_each_fail PASSED
Proof: run py | test_host_surface.py::test_a_removed_native_binding_fails_the_gate PASSED
Proof: run py | test_request_keys.py::test_every_rust_request_key_is_a_python_keyword_or_a_reviewed_exception PASSED

**C10** - A stale, changed or unreviewed mapping row fails the gate. (PYH-16.4)
Proof: run py | test_host_surface.py::test_a_stale_row_a_wildcard_and_a_changed_member_each_fail PASSED

**C11** - The mapping table never holds a wildcard and every exception names an exact Rust item. (PYH-16.5)
Proof: run py | test_host_surface.py::test_a_stale_row_a_wildcard_and_a_changed_member_each_fail PASSED
Proof: run py | test_host_surface.py::test_every_signature_adaptation_names_a_bound_row PASSED

**C12** - Columns keep names and order; `table[name]` is a read-only 1-D snapshot; empty, missing and ambiguous columns behave as specified; a table outlives its session; values follow the value contract. (PYH-04.1)
Proof: run py | test_table.py::test_columns_preserve_names_and_order PASSED
Proof: run py | test_table.py::test_arrays_are_read_only_snapshots PASSED
Proof: run py | test_table.py::test_empty_missing_and_ambiguous_columns PASSED
Proof: run py | test_table.py::test_the_table_and_its_arrays_outlive_close PASSED
Proof: run py | test_table.py::test_each_value_contract_row_has_its_exact_value_and_dtype PASSED
Proof: run py | test_table.py::test_the_remaining_value_contract_rows_have_their_exact_dtype PASSED
Proof: run py | test_python_edges.py::test_a_negative_column_index_counts_from_the_last_column PASSED

**C13** - `to_csv` keeps column order, typed values, composite expansion and absence without rerunning, and a write failure is `IoError` naming the path. (PYH-04.2)
Proof: run py | test_csv.py::test_csv_expands_composites_keeps_types_and_never_reruns PASSED
Proof: run py | test_csv.py::test_a_write_failure_is_io_error_naming_the_path PASSED

**C14** - `to_pandas` and `to_polars` keep order, values and typed objects, refuse a duplicate name in Polars with `ValueError`, raise `ImportError` without the package, and never mutate the table. (PYH-04.3)
Proof: run py | test_dataframes.py::test_pandas_preserves_column_order_dtypes_and_typed_objects PASSED
Proof: run py | test_dataframes.py::test_polars_preserves_column_order_dtypes_and_typed_objects PASSED
Proof: run py | test_dataframes.py::test_pandas_keeps_duplicate_names_and_polars_refuses_them PASSED
Proof: run py | test_dataframes.py::test_a_missing_dataframe_dependency_is_import_error PASSED
Proof: run py | test_dataframes.py::test_neither_conversion_mutates_the_table PASSED

**C15** - `session.records` keeps delivery order and every record field, survives a failed run as a prefix with no table, is not consumed by reading, and uses the value contract. (PYH-05.1)
Proof: run py | test_run.py::test_records_keep_delivery_order_and_source_fields PASSED
Proof: run py | test_run.py::test_record_fields_use_the_value_contract PASSED
Proof: run py | test_run.py::test_a_record_snapshot_never_consumes_the_records PASSED
Proof: run py | test_run.py::test_a_failed_run_keeps_the_delivered_prefix_and_returns_no_table PASSED
Proof: run py | test_run.py::test_records_remain_after_close PASSED

**C16** - `session.verdict()` reports checks, failures, the first fatal and the last margin per target; a negative target does not fail a pass; a fatal is a verdict, not an exception; no verdict before a completed run. (PYH-05.2)
Proof: run py | test_verdict.py::test_a_passing_run_reports_its_checks PASSED
Proof: run py | test_verdict.py::test_a_failing_check_is_reported_verbatim PASSED
Proof: run py | test_verdict.py::test_a_model_fatal_is_a_verdict_not_an_exception PASSED
Proof: run py | test_verdict.py::test_targets_keep_the_last_margin_and_never_fail_a_run PASSED
Proof: run py | test_verdict.py::test_a_negative_target_does_not_fail_a_passing_require PASSED
Proof: run py | test_verdict.py::test_a_verdict_before_a_completed_run_refuses PASSED
Proof: run py | test_verdict.py::test_a_failed_run_has_no_verdict PASSED

**C17** - Each Rust failure variant maps to its exception class keeping stage, message and code; one check failure is one exception and several are an `ExceptionGroup` in order. (PYH-06.1)
Proof: run py | test_errors.py::test_every_failure_variant_has_its_exception PASSED
Proof: run py | test_project.py::test_one_check_failure_raises_its_mapped_exception PASSED
Proof: run py | test_project.py::test_several_check_failures_are_one_exception_group PASSED

**C18** - `str(error)` is the report `piperine check` writes for the same failure, byte for byte, and the library prints nothing. (PYH-06.2)
Proof: run py | test_errors.py::test_the_cli_report_is_the_exception_text PASSED
Proof: run api | a_language_diagnostic_has_its_code_file_line_excerpt_and_stage ... ok
Proof: run cli | check_writes_the_host_report_byte_for_byte ... ok
Proof: run py | test_errors.py::test_a_diagnostics_error_carries_the_structured_diagnostics_in_order PASSED

**C19** - The gate enumerates the Rust surface and the installed native surface and fails naming a missing, changed or stale member. (PYH-07.1)
Proof: run py | test_host_surface.py::test_the_checked_in_table_covers_the_installed_host_surface PASSED
Proof: run py | test_host_surface.py::test_the_gate_inspects_the_installed_module_not_only_the_stub PASSED

**C20** - The seven twins give the same typed columns, rows and records as the Rust host, with an oracle that resolves the reverse currents. (PYH-07.2)
Proof: run py | test_seven_twins.py::test_a_twin_matches_the_rust_host_values[divider] PASSED
Proof: run py | test_seven_twins.py::test_a_twin_matches_the_rust_host_values[isrc_r] PASSED
Proof: run py | test_seven_twins.py::test_a_twin_matches_the_rust_host_values[diode_series] PASSED
Proof: run py | test_seven_twins.py::test_a_twin_matches_the_rust_host_values[diode_iv] PASSED
Proof: run py | test_seven_twins.py::test_a_twin_matches_the_rust_host_values[diode_rev] PASSED
Proof: run py | test_seven_twins.py::test_a_twin_matches_the_rust_host_values[ac_rc] PASSED
Proof: run py | test_seven_twins.py::test_a_twin_matches_the_rust_host_values[tran_rc] PASSED
Proof: run py | test_seven_twins.py::test_the_oracle_resolves_the_reverse_currents_a_loose_tolerance_would_hide PASSED

**C21** - Every bound operation has a matrix row naming a real test that calls it. (PYH-18.1)
Proof: run py | test_api_matrix.py::test_every_bound_operation_has_a_matrix_row_and_a_real_test PASSED
Proof: run py | test_api_matrix.py::test_a_row_whose_test_does_not_call_the_member_fails_the_matrix PASSED

**C22** - A missing row, a missing test and a stale row fail the matrix. (PYH-18.2)
Proof: run py | test_api_matrix.py::test_removing_a_row_or_a_test_fails_the_matrix PASSED
Proof: run py | test_api_matrix.py::test_a_stale_row_and_an_uncovered_bound_operation_fail PASSED

**C23** - The matrix uses the surface keys, registers the seven twins and runs from the installed package. (PYH-18.3)
Proof: run py | test_api_matrix.py::test_the_matrix_uses_the_surface_keys_and_registers_the_seven_twins PASSED
Proof: run py | test_api_matrix.py::test_the_matrix_runs_from_the_installed_package PASSED

**C24** - `params` bind before elaboration (a structural param changes the design), exact and wide integers keep their digits, and an out-of-range value is the Rust E0802. (PYH-08.1)
Proof: run py | test_metadata.py::test_a_structural_param_text_selects_its_shape_before_elaboration PASSED
Proof: run py | test_metadata.py::test_an_exact_integer_and_a_wide_integer_keep_their_digits PASSED
Proof: run py | test_metadata.py::test_an_out_of_range_param_text_is_the_rust_e0802 PASSED

**C25** - `metadata()` lists params in order with `where` text and structural flags, ports and streams without running an analysis; node sources are DC, AC and PWL, and an undriven node port is E0810. (PYH-08.2)
Proof: run py | test_metadata.py::test_metadata_keeps_parameter_order_where_text_and_structural_flags PASSED
Proof: run py | test_metadata.py::test_metadata_lists_ports_and_streams PASSED
Proof: run py | test_metadata.py::test_metadata_runs_no_analysis_and_the_run_still_works PASSED
Proof: run py | test_source.py::test_a_dc_source_sets_the_operating_point PASSED
Proof: run py | test_source.py::test_an_ac_source_sets_the_stimulus PASSED
Proof: run py | test_source.py::test_a_pwl_source_lands_on_every_corner PASSED
Proof: run py | test_source.py::test_an_undriven_node_port_is_e0810_and_there_is_no_implicit_source PASSED

**C26** - Each of the nine analyses returns the Rust table in its order (the dc axis first) and noise also exposes its report. (PYH-09.1)
Proof: run py | test_analyses.py::test_op_returns_signal_and_value_in_print_order PASSED
Proof: run py | test_analyses.py::test_dc_puts_the_swept_axis_first PASSED
Proof: run py | test_analyses.py::test_ac_returns_frequency_magnitude_and_phase PASSED
Proof: run py | test_analyses.py::test_transient_returns_time_then_the_printed_signals PASSED
Proof: run py | test_analyses.py::test_noise_has_its_table_and_the_rust_report PASSED
Proof: run py | test_analyses.py::test_tf_returns_quantity_and_value PASSED
Proof: run py | test_analyses.py::test_pz_lists_poles_then_zeros PASSED
Proof: run py | test_analyses.py::test_sens_has_one_row_per_with_respect_to PASSED
Proof: run py | test_analyses.py::test_pss_returns_one_period_from_tstab PASSED

**C27** - `piperine py init` creates or reuses the venv, installs the source and pytest, writes the test and leaves `Piperine.toml` unchanged. (PYH-17.1)
Proof: run cli | py_init_creates_the_venv_and_the_test ... ok
Proof: run setup | test_setup.py::test_init_creates_the_environment_and_the_test PASSED
Proof: run setup | test_setup.py::test_init_leaves_the_manifest_unchanged PASSED

**C28** - A missing source, tool or failed install fails loud naming the step, an unknown `--run` lists the available runs and a missing `Piperine.toml` is named (whole messages), and the source flags parse. (PYH-17.2)
Proof: run cli | py_init_names_the_failing_step ... ok
Proof: run cli | py_init_flags_parse ... ok
Proof: run cli | an_invalid_py_flag_is_a_usage_error ... ok

**C29** - The generated test imports `piperine`, opens the project and runs the named run and passes in its environment; a rerun keeps the test until `--force`; `piperine py` prints its help; pytest is never run by the command. (PYH-17.3)
Proof: run cli | py_init_run_writes_a_test_that_runs_it ... ok
Proof: run cli | py_init_a_second_run_keeps_the_venv_and_the_test_until_forced ... ok
Proof: run cli | py_alone_prints_its_help ... ok
Proof: run setup | test_setup.py::test_the_generated_test_passes_in_that_environment PASSED

**C30** - Drives, timed sets, `set_text`, node sources and subscriptions use the Rust methods with their refusals and event order, a refused action changes nothing, and `force`, `release`, waits and `run_until` are absent. (PYH-10.1)
Proof: run py | test_host_actions.py::test_a_drive_and_a_set_at_at_zero_mix_before_the_analysis PASSED
Proof: run py | test_host_actions.py::test_a_later_drive_fires_the_reaction_at_its_time PASSED
Proof: run py | test_host_actions.py::test_a_timed_set_applies_after_the_step_to_its_time PASSED
Proof: run py | test_host_actions.py::test_drive_pattern_drives_a_four_state_port PASSED
Proof: run py | test_host_actions.py::test_set_text_writes_a_logic_param PASSED
Proof: run py | test_host_actions.py::test_every_drive_and_set_refusal_is_the_rust_code PASSED
Proof: run py | test_host_actions.py::test_subscribe_narrows_the_streams PASSED
Proof: run py | test_host_actions.py::test_force_release_waits_read_and_run_until_are_absent PASSED
Proof: run py | test_source.py::test_source_refusals_leave_the_session_as_it_was PASSED
Proof: run py | test_source.py::test_a_timed_source_change_is_a_jump PASSED

**C31** - Another Python thread runs while a native call works, a second in-flight call and a closed session are refused, and no callback or cancellation is exposed. (PYH-13.1)
Proof: run py | test_runtime.py::test_other_python_threads_run_while_a_native_run_works PASSED
Proof: run py | test_runtime.py::test_a_second_in_flight_operation_is_refused PASSED
Proof: run py | test_runtime.py::test_a_closed_session_is_refused PASSED
Proof: run py | test_runtime.py::test_no_user_callback_or_cancellation_is_exposed PASSED

**C32** - A compiler or cache that cannot be used is a `BackendError` with the Rust cause and no fallback, and `Built` reports the build. (PYH-14.1)
Proof: run py | test_backend.py::test_an_invalid_compiler_is_backend_error_with_its_cause_and_no_fallback PASSED
Proof: run py | test_backend.py::test_an_unusable_cache_is_backend_error_naming_it PASSED
Proof: run py | test_backend.py::test_built_reports_the_compiled_source PASSED
Proof: run py | test_backend.py::test_backend_names_parse_and_session_type PASSED
Proof: run cli | a_named_compiler_that_cannot_run_is_a_backend_error ... ok

**C33** - `table.plot()` plots the numeric columns with their names and values, a missing extra is `ImportError` naming `piperine[plot]`, an unplottable table is `ValueError`, and the extras are declared. (PYH-12.1)
Proof: run py | test_plot.py::test_the_rc_transient_plot_has_the_expected_labels_and_values PASSED
Proof: run py | test_plot.py::test_a_missing_plot_extra_is_import_error_naming_it PASSED
Proof: run py | test_plot.py::test_an_unplottable_table_is_value_error PASSED
Proof: run py | test_extras.py::test_the_extras_the_error_messages_name_are_declared PASSED
Proof: run py | test_plot.py::test_a_plot_is_the_axes_of_every_numeric_column_against_the_first PASSED

**C34** - Every Python listing of the Book runs on the installed package and prints what the Book shows; the Book's host listings are held by its tests. The root README holds no Python example and the buck README's sketch, deferred until `host-iii`, is the Rust listing of S1. (PYH-15.1)
Proof: run py | test_book.py::test_every_python_listing_of_the_book_has_its_output PASSED
Proof: run py | test_book.py::test_the_listing_prints_what_the_book_shows[ PASSED
Proof: run book | the_python_listings_are_the_ones_the_installed_package_tests_run ... ok
Proof: run py | test_book.py::test_the_buck_readme_shows_the_rust_host_and_no_python_listing PASSED

**C35** - The Book shows each runnable thing in bash, Python and Rust, each listing held by its harness (the CLI listing test, installed-package pytest, the Rust build and run), and the host chapter holds the refusals it claims. (PYH-15.2)
Proof: run clibook | every_cli_listing_of_the_book_is_what_the_binary_prints ... ok
Proof: run book | the_rust_listings_build_and_print_what_the_book_shows ... ok
Proof: run book | every_host_listing_selects_lines_inside_its_block ... ok
Proof: run book | the_library_refuses_and_fails_as_the_chapter_says ... ok
Proof: run book | the_python_only_claims_are_held_by_the_installed_package_test ... ok
Proof: run book | the_python_outcome_claims_are_held_by_the_installed_package_test ... ok


---

## Phase Execution Map

Visual representation of task ordering. Phases run in sequence, and tasks within a phase run in
order.

```
Phase 1 → Phase 2 → Phase 3 → Phase 4 → Phase 5 → Phase 6 → Phase 7 → Phase 8

Phase 1:  T1 ──→ T2 ──→ T3
Phase 2:  T1 ──→ T4
          T1 ──→ T5
          T3 ──→ T6
          T4 ──→ T6
Phase 3:  T5 ──→ T7
          T6 ──→ T7 ──→ T8 ──→ T9
Phase 4:  T9 ──→ T11
          T9 ──→ T12
          T9 ──→ T13
          T9 ──→ T14
Phase 5:  T9 ──→ T15 ──→ T16
          T9 ──→ T17
          T9 ──→ T18
          T16 ──→ T18
Phase 6:  T9 ──→ T19
          T18 ──→ T19
          T5 ──→ T20
          T9 ──→ T20
          T19 ──→ T21
          T20 ──→ T21 ──→ T22
Phase 7:  T3 ──→ T23 ──→ T24
          T3 ──→ T24
Phase 8:  T22 ──→ T25 ──→ T26 ──→ T27
```

Execution is strictly sequential — there is no intra-phase parallelism. A phase is never split
across batches; batches run one after another.

---

## Task Granularity Check

| Task | Scope | Status |
| --- | --- | --- |
| T1: Contract | One record | ✅ Granular |
| T2: Package scaffold | One package configuration | ✅ Granular |
| T3: Importable extension | One module/import path | ✅ Granular |
| T4: Failure report | One host helper | ✅ Granular |
| T5: Settings helper | One host helper | ✅ Granular |
| T6: Typed failures | One exception surface | ✅ Granular |
| T7: Project | One facade component | ✅ Granular |
| T8: Session construction | One facade component | ✅ Granular |
| T9: Run and typed results | One result path | ✅ Granular |
| T11: CSV | One presentation function | ✅ Granular |
| T12: DataFrames | One presentation function pair | ✅ Granular |
| T13: Plot | One presentation function | ✅ Granular |
| T14: Verdict | One result component | ✅ Granular |
| T15: Metadata and params | One metadata component | ✅ Granular |
| T16: Node sources | One source component | ✅ Granular |
| T17: Analyses | One analysis binding family | ✅ Granular |
| T18: Host actions | One existing-action family | ✅ Granular |
| T19: Responsive calls | One runtime boundary | ✅ Granular |
| T20: Backend errors | One error path | ✅ Granular |
| T21: Parity gate | One gate | ✅ Granular |
| T22: API test matrix | One gate | ✅ Granular |
| T23: CLI submenu | One command tree change | ✅ Granular |
| T24: `py init` | One CLI command | ✅ Granular |
| T25: Book run examples and host chapter | One document | ✅ Granular |
| T26: Scope docs | One documentation update | ✅ Granular |
| T27: Final gate | One closure gate | ✅ Granular |

## Diagram-Definition Cross-Check

| Task | Depends On (task body) | Diagram Shows | Status |
| --- | --- | --- | --- |
| T1 | None | No arrow | ✅ Match |
| T2 | T1 | T1 → T2 | ✅ Match |
| T3 | T2 | T2 → T3 | ✅ Match |
| T4 | T1 | T1 → T4 | ✅ Match |
| T5 | T1 | T1 → T5 | ✅ Match |
| T6 | T3, T4 | T3 → T6, T4 → T6 | ✅ Match |
| T7 | T5, T6 | T5 → T7, T6 → T7 | ✅ Match |
| T8 | T7 | T7 → T8 | ✅ Match |
| T9 | T8 | T8 → T9 | ✅ Match |
| T11 | T9 | T9 → T11 | ✅ Match |
| T12 | T9 | T9 → T12 | ✅ Match |
| T13 | T9 | T9 → T13 | ✅ Match |
| T14 | T9 | T9 → T14 | ✅ Match |
| T15 | T9 | T9 → T15 | ✅ Match |
| T16 | T15 | T15 → T16 | ✅ Match |
| T17 | T9 | T9 → T17 | ✅ Match |
| T18 | T9, T16 | T9 → T18, T16 → T18 | ✅ Match |
| T19 | T9, T18 | T9 → T19, T18 → T19 | ✅ Match |
| T20 | T5, T9 | T5 → T20, T9 → T20 | ✅ Match |
| T21 | T19, T20 | T19 → T21, T20 → T21 | ✅ Match |
| T22 | T21 | T21 → T22 | ✅ Match |
| T23 | T3 | T3 → T23 | ✅ Match |
| T24 | T23, T3 | T23 → T24, T3 → T24 | ✅ Match |
| T25 | T22 | T22 → T25 | ✅ Match |
| T26 | T25 | T25 → T26 | ✅ Match |
| T27 | T26 | T26 → T27 | ✅ Match |

T21 requires every binding task T3-T9 and T11-T20 to be complete; the phase order and its
`T19, T20` dependencies enforce that no binding is skipped.

## Test Co-location Validation

| Task | Code Layer Created/Modified | Matrix Requires | Task Says | Status |
| --- | --- | --- | --- | --- |
| T1 | Contract/design record | none | none | ✅ OK |
| T2 | Package manifests/config | none | none | ✅ OK |
| T3 | Installed extension/facade | e2e | e2e | ✅ OK |
| T4 | Rust host helper + CLI diagnostic | unit + integration + e2e | unit + integration + e2e | ✅ OK |
| T5 | Rust host helper + CLI settings | unit + integration + e2e | unit + integration + e2e | ✅ OK |
| T6 | Python binding/facade | e2e | e2e | ✅ OK |
| T7 | Python binding/facade | e2e | e2e | ✅ OK |
| T8 | Python binding/facade | e2e | e2e | ✅ OK |
| T9 | Python binding/facade + typed results | e2e | e2e | ✅ OK |
| T11 | Python presentation | e2e | e2e | ✅ OK |
| T12 | Python presentation | e2e | e2e | ✅ OK |
| T13 | Python presentation | e2e | e2e | ✅ OK |
| T14 | Python binding/facade | e2e | e2e | ✅ OK |
| T15 | Python binding/facade | e2e | e2e | ✅ OK |
| T16 | Python binding/facade | e2e | e2e | ✅ OK |
| T17 | Python binding/facade | e2e | e2e | ✅ OK |
| T18 | Python binding/facade | e2e | e2e | ✅ OK |
| T19 | Python binding/facade | e2e | e2e | ✅ OK |
| T20 | Python binding/facade | e2e | e2e | ✅ OK |
| T21 | Parity gate | integration/e2e | e2e | ✅ OK |
| T22 | API test matrix | integration/e2e | e2e | ✅ OK |
| T23 | CLI submenu | e2e | e2e | ✅ OK |
| T24 | CLI `py init` + Python | e2e | e2e | ✅ OK |
| T25 | Book examples | e2e | e2e | ✅ OK |
| T26 | Docs/feature records | none | none | ✅ OK |
| T27 | Feature closure | none | none | ✅ OK |

**Approval:** Pending user approval. No task has been executed, no code was changed, and no test
was run for this plan.

## Handoff

The feature's live state, written as it happens.

**Progress:** T1 to T22 committed by the previous session (f122c009f); the tasks.md approval line was missing while they ran and was given by the user on 2026-12-03 (above). T23 committed (CLI `py` submenu; build commits 626ec7430, then lints for piperine-python). T24 committed (`piperine py init`; Python lane 120 passed on the installed package). Audit H1/H2 closed (b195a7b8a); PYH-15.2 amendment committed (5bd1fcbd6). T25 committed (Book chapter 23: bash, Python and Rust side by side). Audit fix round committed (11a8974ef, fc6cc8c6e, 2bc3aa13d, 5bc796ce7; M1 partial). T26 committed (scope docs). T27 gate run at ab2cf2bc9 (see contract.md); audit rows all closed; Book/binding mismatches fixed (968bc9341, ab2cf2bc9). Next: independent Verifier. The Book chapter is being rewritten on feature/python-host-book; do not edit the Book.
**Merge into main:** the user authorized it on 2026-12-03 for this feature, after verification (overrides MD-86 for this merge only; the orchestrator merges, never a worker).
**Status 2026-12-05:** verified (round 2, 6ce2fea32; R1/R2 closed; proofs 169/0 at 629733238). Book artifact published (1796460031-e59b). Book review done 2026-12-05 - user: "Eu revisei o book, gostei batante". Merge waits for code-clarity's merge into main, then a merge of main into this branch with the known conflicts resolved and the gate re-run.
**Dispatched:** audit of T1-T22 (Opus, read-only worktree `../piperine-python-audit` at f122c009f); batch T23-T27 (Sonnet, worktree `../piperine-python-host`); paused by the user 2026-12-03; Book rewrite merged 61489f756; resumed 2026-12-05 (Sonnet: open audit rows, Book/binding mismatches, T27). Verifier (Opus, fresh, worktree `../piperine-python-host` at f49328890), 2026-12-05.
