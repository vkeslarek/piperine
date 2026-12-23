# Python Host Specification

**Approved**: 2026-11-18 - user: "Sobre as open questions, vou de aceito todas ok?" (Q1-Q7 take their recommended option); the 2026-11-30 refinement rows are approved as recorded in the Assumptions table and MD-86 to MD-89; execution and merge authorized 2026-12-03 - user: "terminou a feature, faz merge na main e manda para upstream."

**Status:** Refined draft, 2026-11-30. Baseline: `origin/main` at `827a0f812`.
Approved since the first draft: Q1-Q7 (2026-11-18); `piperine-python` depends on `piperine-api`;
PyO3 (MD-87); branch ownership (MD-86); the paired-host requirement (MD-88); CPython 3.11+ with
`abi3`; the value contract below; packaging as a workspace member outside `default-members` with
an opt-in Cargo feature and maturin; and Python-side CSV/plot libraries (MD-89). Requested by the
user on 2026-11-30: `piperine py init` for project setup and a Python test for every bound API
feature. Still proposals: the exact `piperine py init` flags, the exact mapping-table rows, the
detailed session lifecycle and the documentation/example scope.

**Order:** Item 12 of `ROADMAP.md`. The user chose Rust first; no feature waits on Python.
`host-iii` is not being done now, so its force, release, waits, `run_until`, continued transients
and interruption facilities are **not** in this feature. They remain with `host-iii` and its
solver owners. This feature binds the current Rust host and does not modify the solver.

**Size:** Large: packaging, a native binding, a typed Python facade and a mechanical parity gate.
Live sequencing is deferred.

## Non-Negotiable: Main Is Maintainer-Owned

Work stays in the assigned feature branch and its worktree (MD-86). An agent may use `origin/main`
as a read-only baseline and integrate it into the feature branch. **Only the repository owner may
merge into `main`.** Agents must never check out `main` for work, change either the local or remote
`main` ref, push to it, or merge or enable auto-merge on a pull request into it. A passing
verification is a handoff, not permission to merge.

## Non-Negotiable: Paired Rust and Python Hosts

The Rust host (`piperine-api`) is the contract. Python is its Python spelling, not a second
simulator API (MD-88, PYH-16).

- The same concepts, operations, defaults, validation, ordering, precision, failure classification
  and outcomes exist in both hosts.
- Pythonic adaptation is allowed only in shape: `snake_case`, properties, keyword arguments,
  exceptions instead of `Result`, context managers and iterables. It must not change semantics,
  numeric values, ordering or error codes. Each adaptation and exception is documented and tested.
- There is no Python-only simulation capability, and no current Rust host capability may silently
  disappear from Python. Every exception is explicit, reviewed and kept current.
- A Rust host change and its Python counterpart land in the same feature or branch. The parity gate
  fails when the mapping is missing or stale (PYH-07, PYH-16).

## Non-Negotiable: Bind Only the Existing Rust Host

This feature does not modify the solver, device ABI, analyses, numerical behavior, run control or
transpiler. It calls `piperine-api` as it exists. If an operation would require a solver or run-control
change, it belongs to another owner and is not simulated or faked in Python.

`force`, `release`, waits, `run_until`, continued transients, reads/probes at an instant and
interruption of a running simulation are deferred to `host-iii` and its owners. `host-iii` is not
being done now, so these capabilities are not exposed by this feature.

## Problem Statement

Piperine's current MSL toolchain exposes a CLI and a Rust host, but nothing a Python script or
notebook can import (B4 in `GAPS.md`). The Part VIII and buck Python examples are sketches. A host
should be able to use the same runs, values and diagnostics from Python without starting the CLI
as a subprocess or learning a second simulator API.

## Goals

- Install from the checkout, open an MSL project, run an analysis and work with typed NumPy columns and records.
- Keep the Rust and Python host APIs paired: same look and feel, with only the documented Pythonic shape adaptations.
- Preserve Rust's configuration, numbers, ordering, verdicts and diagnostics. Compare the typed tables and records of the historical seven twins with the Rust host; CSV and plots are Python presentation.
- Build `piperine-python` directly over `piperine-api`, its only in-tree runtime dependency. Keep the core, CLI and solver independent of Python; test the package from an installed wheel, not the checkout.
- Leave every `host-iii` capability with `host-iii`; this feature ships no stub, no fallback and no solver change.
- Give a new project one setup command, `piperine py init`, that creates the venv, installs the local Python package with pytest and writes a starting test script.
- Cover every current host feature exposed to Python with a configured pytest test, tracked by a matrix that fails on a missing or stale row.

## Out of Scope

| Excluded | Reason |
| --- | --- |
| Solver, device ABI, analysis algorithms, numerical behavior, run control or transpiler changes | Other owners. Python only calls the current `piperine-api`; no solver work is done here. |
| `force`, `release`, waits, `run_until`, continued transients, `read`/`probe` at an instant, interrupt of a running simulation | `host-iii` is not being done now. These stay with `host-iii` and its solver owners; no Python stub or fake. |
| Buck S1, S1b and S2-S10 Python scenarios | The live waits they need are `host-iii`; the scenarios stay with `buck-scenarios`. |
| S-parameters, Fourier, distortion, operating-point variables, multi-axis sweeps, Monte Carlo, optimization, gradients and live defaults | Their Rust host features have not landed. Bind them when they do, in the same change (PYH-16); not now. |
| MSL, Python devices/plugins, embedded Python, old Verilog-AMS/PHDL Python API, a CLI Python REPL or Python discovery by `piperine test` | Python is an external host process, not a language extension or CLI mode. |
| A new compiler installer, automatic backend fallback, PyPI publication, standalone source distributions or a new OS/architecture port | Reuse the current backend provisioner. Source install from the checkout is the deliverable; publishing is a release decision. |
| Notebook widgets, GUI, off-process sessions, distributed execution, PyPy, subinterpreters or free-threaded CPython | Not required for this release. Jupyter uses the ordinary Python API. |
| Python-only simulation algorithms or signal processing | Python adapts Rust host results; user scripts may compute over them. |
| Byte-identical Python CSV/SVG output | CSV and plots are Python-side presentation using Python libraries (MD-89); value parity is tested on typed tables and records, not rendered files. |
| A Python test runner or test discovery inside `piperine` (`piperine py test`) | Q7 remains: pytest is the runner. `piperine py init` only scaffolds the venv and a test file; it does not run or discover tests. |

## Requirements and Acceptance

The names below are the public Python facade unless marked native. Tied `WHEN` clauses are current
requirements, not permission to skip tests or ship stubs.

### P1: Install, Open and Run

**User story:** As a designer in a notebook, I can open and run the same MSL project I use with the CLI.

- **PYH-01.1** WHEN a clean virtual environment on a tested host has supported CPython and the workspace build prerequisites, THEN `pip install ./crates/piperine-python` SHALL install `piperine` and its native extension. Import from outside the checkout SHALL succeed; `numpy` is installed, and plotting and DataFrame dependencies are not needed for import. The wheel SHALL carry a CPython stable-ABI tag for the selected platform and floor.
- **PYH-01.2** WHEN the default Rust build, `cargo build --workspace --all-targets` or the Rust tests run without Python tooling, THEN the Python extension SHALL not be required to build, link or run. Python tests run separately through `pytest`; `piperine test` still runs MSL only.
- **PYH-02.1** WHEN `Project.open(path)` is given a package directory or a lone `.msl` file, THEN it SHALL open that input by Rust's rules. `project.runs` SHALL list the package's run names in manifest order, or be empty for a lone file. A file under the package `src/` is not a standalone bench.
- **PYH-03.1** WHEN `project.session(run=None, **overrides)` is called, THEN it SHALL select the named run or the sole package run using the Rust selection rule; for a lone file there is no run table and `analysis` must be specified. An unknown package run name, or an omitted name when there are zero or multiple package runs, SHALL raise `NoRunError` with the available names. `Session(path, ...)` is shorthand for opening a project and selecting a run.
- **PYH-03.2** WHEN a run key is overridden, THEN the accepted value, precedence, units and validation SHALL be those of `piperine-api` (including `backend` keyword, environment, run table, default, in that order). Invalid keys or keyword values SHALL raise `RequestError` with `P0010` and the offending key, with no analysis started. The convenience alias `time_resolution` means `resolution`; passing both SHALL be refused as an ambiguous request.
- **PYH-03.3** WHEN the initial analysis runs successfully, THEN `session.run()` SHALL return a `Table` and SHALL not print or create CLI output files. Destination options in a manifest describe CLI output, not Python I/O. A second call to the one-shot `run()` SHALL return the Rust refusal, not implicitly rebuild, restart or continue. Continued transients are not available before `host-iii`.

**Independent test:** Install in a virtual environment, open `examples/rc` and see `("op", "step")`,
override `stop` in `step`, and compare its time column and a malformed request with the matching Rust runs.

### P1: The Hosts Are Paired

**User story:** As a host user, I get the same API in Python as in Rust, with only the spelling
Python expects, so I do not learn a second model or guess whether the hosts agree.

**Why P1:** This is the user's explicit requirement (MD-88); drift between the hosts is the defect
this feature must prevent.

- **PYH-16.1** WHEN a public host concept or operation exists in `piperine-api`, THEN the Python facade SHALL expose the same concept and operation with the same defaults, validation, ordering, precision, failure classification and outcome, unless an explicit reviewed exception says why it is infrastructure, CLI-only or not Python-relevant.
- **PYH-16.2** Pythonic spelling SHALL differ only where Python usage requires it: `snake_case`, properties, keyword arguments, exceptions instead of `Result`, context managers and iterables. Every such adaptation SHALL be listed with its Rust counterpart and SHALL not change semantics, numeric values, ordering or error codes.
- **PYH-16.3** The Python host SHALL have no simulation capability that Rust lacks, and SHALL not silently omit a current Rust host capability. A missing current capability without an exception SHALL fail the parity gate.
- **PYH-16.4** WHEN a public Rust host operation is added, changed or removed, THEN the same feature or branch SHALL update the Python binding or the reviewed exception table. The parity gate SHALL fail on a missing, stale or unreviewed mapping.
- **PYH-16.5** The mapping table SHALL be the review sheet: every adaptation has a reason and a test, and every exception names an exact Rust item, never a wildcard.

**Independent test:** Review the checked-in mapping table, then remove one native binding and add
one unbound Rust host member; each must fail the gate. The documented Pythonic adaptations must
still pass their typed-value and outcome tests.

### P1: Typed Results, Records and Verdicts

**User story:** As a designer, I can analyse the values Python gives me without losing type or precision.

- **PYH-04.1** WHEN a result is returned, THEN `table.columns` SHALL preserve names and order and `table[name]` SHALL return a one-dimensional read-only NumPy snapshot in row order. Empty columns are empty arrays. Missing or ambiguous names SHALL raise `KeyError`; `table.column(index)` addresses columns by position. Conversion SHALL follow the value contract below. A previously obtained result or array SHALL remain valid after closing its session.
- **PYH-04.2** WHEN `table.to_csv(path)` is called, THEN it SHALL write the table's columns and rows with Python's CSV support, preserving column order, typed values, composite expansion and absence, without rerunning the analysis. A write failure SHALL raise `IoError` naming the path. The text is Python-side presentation and is not required to match the CLI CSV byte for byte (MD-89).
- **PYH-04.3** WHEN `to_pandas()` or `to_polars()` is called with that dependency installed, THEN the result SHALL preserve column order and values without narrowing; object columns preserve typed objects. If the target container cannot represent the table losslessly (for example duplicate names in Polars), the conversion SHALL refuse with `ValueError`, not rename or drop data. Without the dependency, it SHALL raise `ImportError` naming the missing package.
- **PYH-05.1** WHEN the Rust sink delivers a record, THEN `session.records` SHALL expose it in the same order, with its `time`, `instance`, `stream`, ordered fields, `iteration` and `analysis`. The selection is the current Rust subscription, not the CLI's display filter. On analysis failure the already delivered records remain available but no partial table is returned. Reading a snapshot does not consume the records. This is a facade view over the records delivered to the Rust `RecordSink`; it adds no rule.
- **PYH-05.2** WHEN a run ends with a table, THEN `session.verdict()` SHALL report `piperine.Verdict`'s outcome, check count, failed checks, first fatal record and last margin per target. This is the documented facade convenience over Rust's `ApiVerdict::judge(records)`; it adds no rule. In particular a negative target does not turn a passing `require` into a failure. Before a completed run there is no verdict; the call SHALL refuse rather than report a pass. A model `fatal` record is not turned into a Python exception when Rust delivers it as a verdict.

**Value contract:** NumPy `float64`, `float32`, `float16` and `bool` for homogeneous present
columns of those Rust cell kinds, preserving the corresponding floating-point bits. A homogeneous
column of ordinary integer cells uses `int64` if all values fit, else `uint64` if all are nonnegative
and fit, else `object`. Text, `f128`, wide integers, compounds, absent cells and mixed columns use
`object` (also the default for an empty column with no cell-kind metadata). In objects and records:

| Rust value | Python representation |
| --- | --- |
| Real, Boolean, integer, text | `float` for binary64, exact NumPy scalar for binary16/binary32, `bool`, exact `int` (including wide integers), or `str` respectively. |
| `f128` | An immutable exact value with `format` and `bits`, not `float` or platform-dependent `longdouble`. |
| Tuple, array or tuple struct; named struct | Tuple in source order; mapping of fields in source order, respectively. |
| Unit enum variant; payload variant | The variant name; a one-entry mapping from its name to its positional or named fields, respectively. |
| MSL `Option` vs absence | `None` and `Some(value)` preserve the option tag, including nested options. An absent table cell is the distinct singleton `ABSENT`; a real NaN remains a real NaN. No implicit unknown flag is introduced (MD-78). |

**Independent test:** A typed table/record fixture covers a value past `2**53`, a wide signed
integer, binary128 bits, a text label, `None`, `Some(None)`, `ABSENT`, NaN, an enum payload and
record order. Check these values and dtype, not only the existence of the objects.

### P1: Errors and Mechanical Parity

**User story:** As a host author, I can handle the same errors as in Rust and trust the two hosts to stay aligned.

- **PYH-06.1** WHEN Rust returns `Failure`, THEN the native adapter SHALL map the variant to a subclass of `piperine.Failure`: `PackageError`, `DiagnosticsError`, `RequestError`, `NoRunError`, `HostError`, `BackendError`, `SolverError` or `IoError`. The exception SHALL keep the Rust stage, message and code where supplied, not derive a code by scraping rendered text. Multiple diagnostics retain their order and individual codes. `Project.check()` raises a single exception for one failure or a Python `ExceptionGroup` for multiple failures, preserving each mapped failure. Python call-shape errors and session lifecycle refusals are identified as such; they do not invent MSL error codes.
- **PYH-06.2** WHEN a request fails in a language stage, THEN the exception SHALL carry structured source diagnostics and `str(error)` SHALL give the same uncoloured report as `piperine check` for the identical single failure, including code, source location and excerpt. The library SHALL not print it itself.
- **PYH-07.1** WHEN the Python host is installed, THEN a mechanical parity gate SHALL enumerate the current public Rust host surface and the installed native Python surface, and fail naming every missing, changed or stale member unless the reviewed mapping/exception table covers it.
- **PYH-07.2** WHEN `divider`, `isrc_r`, `diode_series`, `diode_iv`, `diode_rev`, `ac_rc` and `tran_rc` run with the same request from Python and the Rust host, THEN their typed tables and records SHALL have the same columns, row count, ordering and values, including discrete and record values. This is the historical seven-twin set of `crates/piperine-cli/tests/twins.rs`, not a claim that every current twin runs on both backends. Python CSV/plot text is presentation and is not the parity oracle. Test representative compiled-only and mixed cases without an interpreter fallback, and leave the existing Rust goldens and ngspice tolerances intact.

**Independent test:** A one-error `check` fixture, a named invalid override, and the seven paired
value runs. A removed native binding, an added unbound Rust host member and a stale mapping row must
each fail the parity gate.

### P1: Every Bound Host Feature Has a Python Test

**User story:** As the owner of the host, I want every API feature exposed to Python to have a
configured pytest test, so the binding is proven by behaviour and not only by the shape gate.

**Why P1:** This is the user's explicit requirement; the parity table proves that a member exists,
not that it works.

- **PYH-18.1** WHEN a current public host operation is exposed by the Python binding, THEN `crates/piperine-python/tests/` SHALL contain at least one test that calls it and asserts its specified success outcome; an operation with validation, refusal or edge behavior SHALL also test that case.
- **PYH-18.2** The Python test matrix SHALL key each exposed operation to its Rust item, Python member and test name. A bound operation with no row, a row whose test does not exist, or a stale row SHALL fail the gate.
- **PYH-18.3** The tests SHALL run from the installed package via pytest and SHALL cover every current analysis and host operation, including backend selection, the seven-twin value comparisons and the existing host actions. Rust-only infrastructure may be excluded only through the reviewed exception table.

**Independent test:** Run the installed-package pytest suite; remove a test row or a test, or add a
bound operation with no test, and the matrix gate fails.

### P1: Parameters, Metadata and Basic Analyses

**User story:** As a designer, I can configure, inspect and sweep a model in Python as I do in Rust.

- **PYH-08.1** WHEN `params={path: value}` supplies an input, THEN it SHALL use the Rust request's pre-elaboration parameter bindings, including structural parameters, not a late `set`. Exact integers and textual values accepted by Rust SHALL not be routed through `float64`. Invalid value or path yields the Rust diagnostic and no runnable session. Post-open writes keep the same validation and refusal semantics as Rust.
- **PYH-08.2** WHEN `session.metadata()` is called, THEN it SHALL return the current Rust `Metadata`: paths, types, parameter values, `where` clause text and structural flags, port information and streams. For node ports, Python SHALL expose Rust's `NodeSource` (DC, optional AC stimulus, piecewise-linear corners) and its missing-source failure; there is no implicit voltage source.
- **PYH-09.1** WHEN a request selects an analysis delivered today, THEN Python SHALL return the Rust result in the same order and units for `op`, `dc`, `ac`, `transient`, `noise`, `tf`, `pz`, `sens` and `pss`. A `dc` sweep's swept parameter is the first column; `noise` also exposes the Rust report, not just its table. Options are not dropped when a Python binding uses defaults.

**Independent test:** Bind a structural parameter before elaboration and prove the selected shape;
exercise one exact wide input and its out-of-range rejection. Match the named `sens_divider` result and a DC sweep's axis against their Rust counterparts.

### P2: Python Project Setup

**User story:** As a user starting a Python bench, I want one command to create the venv, install the
local package and generate a starting pytest script, so I do not assemble the environment by hand.

- **PYH-17.1** WHEN `piperine py init [DIR]` is run in a Piperine project, THEN it SHALL create or reuse `DIR/.venv`, install the local `piperine-python` source and pytest into it, and write `DIR/tests/test_piperine.py` (creating `tests/` if absent) without changing `Piperine.toml`.
- **PYH-17.2** The source SHALL be resolved from `--source`, `PIPERINE_PYTHON_SOURCE`, or the checkout found upward; a missing source, a missing Python/pip/venv, or a failed install SHALL fail loud naming the step. It SHALL not silently fall back to another environment.
- **PYH-17.3** The generated test SHALL import `piperine`, open the project and, when `--run NAME` is given, run that run. Rerunning without `--force` SHALL not overwrite an existing test. `piperine py` with no subcommand SHALL show its help. The command SHALL not run pytest or discover tests; Q7 remains pytest as the runner.

**Independent test:** In a temporary project, `piperine py init` creates `.venv` and
`tests/test_piperine.py`; a second run reuses the venv and keeps the test; `--force` replaces it;
missing source or Python fails loud; `Piperine.toml` is unchanged.

### P2: Existing Host Actions, Responsiveness and Compiler Errors

**User story:** As a host user, I can schedule the actions Rust already supports, keep Python
responsive and receive the backend's real cause when compilation cannot run.

- **PYH-10.1** WHEN a session schedules a drive of a top input, a parameter `set_at`, a `set_text`, a node source/`source_at` or a stream subscription, THEN Python SHALL use the corresponding existing Rust method and preserve its validation, event order and refusals. `force`, `release`, waits, `read`/`probe` at an instant and `run_until` are not exposed before `host-iii`. A refused action changes nothing as specified by its Rust owner.
- **PYH-13.1** WHILE a native build or simulation call runs, other Python threads SHALL be able to execute; no user Python callback runs inside a solver iteration. This feature does not add an interrupt of a running solver call; `host-iii`/the solver owners own cancellation.
- **PYH-14.1** IF the selected compiled backend cannot use or provision a compiler or link a device, THEN Python SHALL raise `BackendError` with the Rust cause and the relevant compiler/linker or provisioning setting. Absence from `PATH` alone is not a failure if the existing provisioner succeeds. Python SHALL not try another backend. Explicit `backend="interp"` runs a supported analog model without calling the compiler; unsupported forms return the existing refusal.

**Independent test:** A driven/`set_at` mixed run matches the Rust request and result; a second
Python thread executes Python work while a native run is in progress. Exercise a deliberately
invalid `PIPERINE_RUSTC` in an isolated process and the explicit interpreter path on the same
supported design.

### P3: Plots and Examples

- **PYH-12.1** WHEN `table.plot()` is called for a plottable result with `piperine[plot]` installed, THEN it SHALL plot the table's numeric columns with Matplotlib, using the column names as labels and preserving the table's values. A missing extra SHALL give `ImportError` naming `piperine[plot]`; an unplottable table SHALL give `ValueError`. This is Python-side presentation (MD-89); it does not need to match the CLI SVG.
- **PYH-15.1** WHEN the feature is delivered, THEN the Book's Python chapter and every README Python example that uses the current host SHALL be runnable and held to installed-package `pytest` tests. Existing sketches that require `force`, `release`, waits, `run_until` or continuations SHALL be marked deferred to `host-iii` and not claimed as runnable, until `host-iii` gives them: the buck README's sketch is then the Rust listing of S1. Close B4 only for the current host surface; the `host-iii`-dependent part remains with `host-iii`.

- **PYH-15.2** WHEN the Book teaches something a reader can run (the first project, a lone file and its records, a waveform, a bench with verdicts, a measurement from a stream, a param and a sweep, checking a project, reading an error, CSV export, metadata), THEN the chapter that teaches it SHALL show how to run it three ways, side by side: the CLI from bash (`piperine ...`), the Python host and the Rust host, introduced gradually (the first occurrence explains each line, later ones show only what is new). The Book SHALL keep one in-depth chapter on the host library that holds only reference detail (sessions, request keys, typed values, records, verdicts, metadata, failures, responsiveness, `piperine py init`, the naming differences between Python and Rust, what is deferred to `host-iii`) and repeats no tutorial. Each listing SHALL be held by a test like every other Book listing: the bash listings by the Book's CLI listing test, the Python listings by installed-package `pytest`, the Rust listings compiled and run by the Book's test harness. Only the current host is shown; nothing from `host-iii`. The examples live in the Book only: no separate examples directory or crate. (Amended 2026-12-03, user, on the first delivery that put every example in one chapter: "Eu achei que tu ia espalhar os exemplos para o user aprender conforme lê o livro [...] e ter apenas o detalhe do detalhe do que existe no host no capítulo do in depth. [...] o livro precisa ser didatico".)

**Amended**: 2026-12-03 - user: "eu preciso que incorpore no python-host incluir exemplos de código de host tanto python quanto rust para os usuários. Precisamos mostrar que dá para eles usarem as ferramentas" and, correcting where they live: "Não fio, só no book... Precisa colocar os exemplos de run via bash/host python/host rust..."

**Independent test:** Plot the RC transient and verify the label and coordinates, then run the
current-host installation and simulation listings in an isolated virtual environment. A
`host-iii`-dependent sketch must carry its deferred marker, not a passing claim.

## Edge Cases

- WHEN `.venv` already exists THEN `piperine py init` SHALL reuse it.
- WHEN `DIR` is not a Piperine project THEN the command SHALL fail naming the missing `Piperine.toml`; it SHALL create no venv and no test.
- WHEN the generated test already exists and `--force` is absent THEN the command SHALL report it and leave it unchanged.
- WHEN the package install fails THEN the command SHALL fail naming the step; it SHALL not write the test file as if setup had succeeded.
- WHEN `--run` names no run THEN the command SHALL fail with the available run names.
- WHEN the project has no runs THEN the generated test SHALL open the project and PASS; it SHALL not invent a run.
- WHEN the Python interpreter, pip or venv is missing THEN the command SHALL fail naming what it looked for.

## Deferred Requirements

These keep their IDs and evidence ownership, but are not part of this feature:

| ID | Capability | Owner |
| --- | --- | --- |
| PYH-09.2 | S-parameters, Fourier, distortion, operating-point variables, multi-axis sweeps, Monte Carlo, optimization, gradients, live defaults | The corresponding Rust host feature |
| PYH-10.2, PYH-10.3, PYH-10.4 | `run_until`, `read`/`probe` at an instant, waits, async sequencing, continued transients, force/release | `host-iii` and its solver owners |
| PYH-11.1 | Buck S1 live Python scenario | `host-iii` and `buck-scenarios` |
| PYH-13.2 | Interrupt a running simulation | `host-iii`/solver owners |

When one lands, the same feature/branch adds its Python counterpart and parity rows (PYH-16). No
stub, fallback or fake is shipped before then.

## Assumptions & Open Questions

| Decision | Default for this draft | Confirmation |
| --- | --- | --- |
| Q1-Q7 | PyO3/maturin `abi3`, native mirror plus typed facade, required NumPy, optional DataFrames and plots, local install, pytest. Q3's async waits remain the long-term direction but are deferred with `host-iii`. | Approved 2026-11-18; async deferral confirmed 2026-11-30. |
| Crate dependency | `piperine-python` depends directly on `piperine-api`; the imported package is `piperine`. | Confirmed by the user, 2026-11-30. |
| Binding annotations | PyO3 boundary annotations only in the extension; no project-wide macro exception. | Approved by the user, 2026-11-30; MD-87. |
| Branch ownership | Agents use the feature branch; only the owner merges into `main`. | Approved by the user, 2026-11-30; MD-86. |
| Paired hosts | Same look and feel; Pythonic shape only; no silent divergence. | Approved by the user, 2026-11-30; MD-88, PYH-16. |
| Bound interface | Only the current Rust host; no solver or run-control change; `host-iii` capabilities deferred. | Confirmed by the user, 2026-11-30. |
| Compatibility floor | GIL-enabled CPython 3.11+; validate the floor and newest supported CPython in the Python lane. | Approved by the user, 2026-11-30. |
| Exact result types | The value contract above; owned snapshots; explicit output paths. | Approved by the user, 2026-11-30. |
| Session lifecycle | One-shot `run`; idempotent close; no replay. | Follows the user decisions MD-66 and MD-78 and the current Rust API. |
| Packaging | Workspace member outside `default-members`; opt-in feature; maturin source install. | Approved by the user, 2026-11-30. |
| CSV/plot presentation | Python libraries; not byte-identical to CLI CSV/SVG. | Approved by the user, 2026-11-30; MD-89. |
| Mapping table | Reviewed, exact, stale-failing; every Pythonic adaptation named. | Implements PYH-16 (MD-88, approved 2026-11-30). |
| `piperine py init` | `piperine py init`; `.venv`, local source, pytest, `tests/test_piperine.py`; no test run; `--force` overwrites. | Requested by the user, 2026-11-30; exact flags are proposed. |
| Python test matrix | One configured test per bound host operation, keyed by Rust item, Python member and test name. | Requested by the user, 2026-11-30; exact matrix format is proposed. |

No unrecorded open question. The remaining proposals are explicit and do not block this draft
design; confirm them before deriving tasks.

**Implicit dimensions:** Bounds/validation: PYH-03, PYH-04, PYH-08. Failure/partial output: PYH-05,
PYH-06. Retry/duplicate handling: fresh session after consumption, idempotent close (PYH-03,
PYH-10.1). Auth/rate limits: N/A, a local library, no new service. Ordering and concurrency: PYH-05,
PYH-13.1. Lifecycle: PYH-04, PYH-10.1. Observability: PYH-05, PYH-06. External dependencies: PYH-01,
PYH-04.3, PYH-12, PYH-14. State transitions: PYH-03, PYH-10.1, PYH-13.1. Interactive waits/forces:
N/A in this feature, deferred with `host-iii`.

## Dependencies and Traceability

| Requirement | Owner/dependency at execution | Status |
| --- | --- | --- |
| PYH-01 | Workspace, `piperine-python` packaging (independent of release publishing) | In design |
| PYH-02, PYH-03 | `ApiProject`, request validation, `Session`, MD-65 | In design |
| PYH-04, PYH-05 | `Table`, exact and composite cells, `RecordSink`, `ApiVerdict`, MD-66/MD-78 | In design |
| PYH-06, PYH-07, PYH-16 | `Failure`, current public host surface, mapping gate and test corpus | In design |
| PYH-08, PYH-09.1 | Current `piperine-api` host actions and analyses (the `host-ii` surface) | In design |
| PYH-10.1, PYH-13.1, PYH-14 | Existing `host-ii` actions, native-call boundary, `piperine-transpile` provisioning | In design |
| PYH-12 | Python plotting libraries (Matplotlib optional) | In design |
| PYH-15 | Docs, three-way Book examples (bash, Python host, Rust host) and installed-package pytest tests; B4 current-host part (GAPS.md, ROADMAP.md, CLAUDE.md updated; AGENTS.md points to CLAUDE.md; Book chapter being rewritten on `feature/python-host-book`) | Scope documents delivered (T26) |
| PYH-17 | `piperine-cli`, `piperine-project`, Python 3.11+; no solver | In design |
| PYH-18 | `piperine-python` pytest suite and test matrix | In design |
| Deferred IDs | `host-iii`, later Rust host features and `buck-scenarios`; see Deferred Requirements | Not this feature |

**Coverage:** 18 requirement groups (PYH-01 to PYH-18); the current sub-IDs are those outside
Deferred Requirements, with 6 deferred sub-IDs named there (PYH-11 is entirely deferred); 0 mapped
to tasks. The design maps each current group to a component and a planned proof. This is not an
implementation or verification record.

## Success Criteria

- [ ] A source install runs `examples/rc`, returns typed results and does not require the CLI in `PATH`.
- [ ] The Rust build remains Python-free by default; the paired-host parity gate and the seven-twin value gate pass.
- [ ] CSV and plots use Python libraries as presentation, without a byte-identical CLI claim; the typed values stay parity-tested.
- [ ] The current host actions, GIL release and backend-error behaviour match Rust; no solver change is made.
- [ ] `piperine py init` creates a venv and a starting pytest script in a temporary project without running tests.
- [ ] Every bound host operation has a configured Python test, and the test-matrix gate fails on a missing or stale row.
- [ ] The Python examples that use the current host pass as installed-package tests; `host-iii` sketches are marked deferred, and B4 is closed only for the current host surface.
