# Python Host Contract: the tree against the design

Checked at `827a0f812` (`origin/main`), the baseline named by `spec.md` and `design.md`.
Every location the design cites was read at `HEAD`; every signature below is the public item the
Python binding must cover, with the file and line where the tree declares it.

## Method and baseline

- The worktree is `/home/keslarek/Git/piperine-python-host` on `feature/python-host`; `HEAD` is
  the documentation commit `3d3065a0` over `827a0f812`. No source file is changed by T1.
- The feature binds the current `piperine-api` (MD-88). Nothing under `piperine-solver`,
  `piperine-analog-solver`, `piperine-digital-solver`, the device ABI, the analyses, the
  transpiler or run control is touched.
- T4 and T5 are the only host-layer Rust helpers: T4 moves the uncoloured diagnostic report into
  `piperine-api`; T5 moves the environment/backend/settings selection into `piperine-api`.
- The Python crate does not exist at this baseline. T2 creates
  `crates/piperine-python`; T3 establishes the Python and installed-package gates.

## Design citations at HEAD

| Design citation | Status at `HEAD` |
| --- | --- |
| `piperine-api/src/project.rs` `ApiProject::{at,file,runs,check,request}` | confirmed: `project.rs:56,68,86,120,137,167` |
| `piperine-api/src/request/run_table.rs` types the keys | confirmed: `RequestSource::{run,key}` at `run_table.rs:28,56` |
| `piperine-api/src/request/overrides.rs` merges flags | confirmed: `Keys::with` at `overrides.rs:99` |
| `piperine-cli/src/commands/run.rs` selects backend/settings before `Session::open_announced` | confirmed: `RunCommand::attempt` calls `RunCommand::backend`, `Settings::from_environment` and `Session::open_announced` at `run.rs:172-180` |
| `piperine-api/src/session.rs` opening elaborates with structural bindings, then builds/binds | confirmed: `Session::open_announced` at `session.rs:385` |
| `piperine-api/src/session.rs:715-723` thread-local sinks | **stale**: `session.rs:715` is `Session::run`; the run takes an `Rc<RefCell<dyn RecordSink>>` and builds a `RecordDelivery` (`session.rs:721-722`). There are no thread-local sinks. The design's concern (one owner, no callback in a solver iteration) still applies; the mechanism is the sink handed to `run` and `RecordDelivery` in `record.rs`. |
| `piperine-api/src/host.rs` `drive`, `drive_pattern`, `set_at`, `set_text`, `subscribe` | confirmed: `host.rs:63,82,112,155,194` |
| `piperine-api/src/source.rs` `NodeSource`, `source`, `source_at` | confirmed: `source.rs:26,170,190` |
| `piperine-api/src/table.rs:20-49` exact and absent cells | confirmed: `TableCell` at `table.rs:20`, `Absent` at `table.rs:39` |
| `piperine-api/src/number_cell.rs:53-105` exact numbers | confirmed: `FloatCell` at `number_cell.rs:55`, `WideCell` at `100` |
| `Table::expanded` and `Plot::of` are CLI presentation | confirmed as public API helpers: `table.rs:141`, `plot.rs:219`; the Python facade uses its own CSV/plot presentation (MD-89) |
| `piperine-cli/src/render/{csv,number,diagnostic,svg}.rs` hold the CLI presentation; `Failure::Display` omits excerpts | confirmed: `render/diagnostic.rs:16` writes the report, `failure.rs:198` is `Failure::Display` |
| `piperine-transpile/src/{settings,rustc}.rs` compiler selection and provisioning | confirmed: `Settings::{from_environment,resolve}` at `settings.rs:21,29`; `Rustc::{locate,locate_with}` at `rustc.rs:58,63`; linker checked first |
| `piperine-cli/tests/twins.rs` names the seven historical twins | confirmed: `BEFORE_THE_LONG_RUN` at `twins.rs:54` |
| `tests/scenarios.rs` holds the ngspice comparison | confirmed: the root target opens `tests/scenarios.rs:1` |
| `piperine-repository-guards` `ItemScan` has no visibility | confirmed: `ScannedItem` at `item_scan.rs:68` carries no visibility field |

No citation changes a task. The one stale location (`session.rs:715-723`) is a mechanism
description, not a required location: T6/T19 use the sink and the session's own owner, not a
thread-local.

## Public host surface to cover

### Project, request and run selection

| Item | Signature and location |
| --- | --- |
| `ApiProject` | `pub struct ApiProject` — `project.rs:40` |
| `ApiProject::discover` | `pub fn discover(start: &Path) -> Result<ApiProject, Failure>` — `project.rs:56` |
| `ApiProject::at` | `pub fn at(dir: &Path) -> Result<ApiProject, Failure>` — `project.rs:68` |
| `ApiProject::file` | `pub fn file(path: &Path) -> Result<ApiProject, Failure>` — `project.rs:86` |
| `ApiProject::name` | `pub fn name(&self) -> &str` — `project.rs:109` |
| `ApiProject::directory` | `pub fn directory(&self) -> &Path` — `project.rs:114` |
| `ApiProject::runs` | `pub fn runs(&self) -> &[RunSpec]` — `project.rs:120` |
| `ApiProject::faults` | `pub fn faults(&self) -> Vec<Failure>` — `project.rs:125` |
| `ApiProject::check` | `pub fn check(&self) -> Result<Checked, Vec<Failure>>` — `project.rs:137` |
| `ApiProject::request` | `pub fn request(&self, name: Option<&str>, overrides: &RequestOverrides) -> Result<RunSpec, Failure>` — `project.rs:167` |
| `ApiProject::design` | `pub fn design(&self, spec: &RunSpec) -> Result<Design, Failure>` — `project.rs:194` |
| `Checked` | fields `package: String`, `crates: usize`, `runs: usize`, `typed: bool` — `project.rs:25-35` |
| `RunSpec` | fields `name: String`, `bench: Option<PathBuf>`, `top: Option<String>`, `analysis: RequestAnalysis`, `print: Vec<String>`, `streams: Vec<String>`, `params: Vec<(String,f64)>`, `param_texts: Vec<(String,String)>`, `backend: Option<String>`, `csv: Option<PathBuf>`, `records: Option<PathBuf>`, `plot: Option<PathBuf>`, `all_checks: bool`, `options: RequestOptions` — `request.rs:133-161` |
| `RunSpec::{read,from_flags,merged}` | `read(text: &str, file: &Path) -> Result<Vec<RunSpec>, Vec<Failure>>` (`request.rs:252`); `from_flags(name: &str, overrides: &RequestOverrides) -> Result<RunSpec, Failure>` (`request.rs:277`); `merged(&self, overrides: &RequestOverrides) -> Result<RunSpec, Failure>` (`request.rs:283`) |
| `RequestAnalysis` | `Op`, `Dc{sweep,from,to,step}`, `Ac{from,to,grid}`, `Transient{stop,max_step,print_step,from}`, `Tf{input,output}`, `Pz{input,output}`, `Sensitivity{with_respect_to}`, `Noise{output,input,from,to,grid}`, `Pss{period,tstab,max_step,print_step}` — `request.rs:25-107` |
| `RequestAnalysis::{NAMES,name}` | `NAMES: [&str; 9]` and `fn name(&self) -> &'static str` — `request.rs:108,116` |
| `RequestGrid` | `PerDecade(u32)`, `Points(u32)`; `steps(&self, from: f64, to: f64) -> usize` — `request/grid.rs:5,15` |
| `RequestOptions` | `reltol`, `abstol`, `vntol`, `trtol`, `temp`, `resolution`, `maxrounds`, `maxmicro`, `max_steps`, `nodeset`, `session_parameters`, `time_point_rule` — `request/options.rs:8-37` |
| `RequestOverrides` | every flag field from `bench` through `simparam` — `request/overrides.rs:10-85` |
| `ParamPath` / `ParamTarget` | `ParamPath{instance,param}` with `resolve,label,is_structural,refuse_structural,derived` (`session.rs:130-174`); `ParamTarget{param,leaf}` with `resolve,resolve_text,label` (`session.rs:195-251`) |

### Session, backend and lifecycle

| Item | Signature and location |
| --- | --- |
| `Session` | `pub struct Session` — `session.rs:82` |
| `Session::open` | `pub fn open(project: &ApiProject, spec: &RunSpec, settings: &Settings) -> Result<Session, Failure>` — `session.rs:378` |
| `Session::open_announced` | `pub fn open_announced(project: &ApiProject, spec: &RunSpec, settings: &Settings, compiling: &mut dyn FnMut(&str)) -> Result<Session, Failure>` — `session.rs:385` |
| `Session::run` | `pub fn run(&mut self, sink: Rc<RefCell<dyn RecordSink>>) -> Result<Table, Failure>` — `session.rs:715` |
| `Session::metadata` | `pub fn metadata(&self) -> Metadata` — `session.rs:840` |
| `Session::describe` | `pub fn describe(project: &ApiProject, spec: &RunSpec, settings: &dyn Fn() -> Result<Settings, Failure>) -> Result<(String, Metadata), Failure>` — `session.rs:853` |
| `Session::plot` | `pub fn plot(&self) -> Result<Plot, Failure>` — `session.rs:888` |
| `Session::statistics` | `pub fn statistics(&self) -> Option<&TransientStatistics>` — `session.rs:624` |
| `Session::context` | `pub fn context(&self) -> &AnalysisContext` — `session.rs:629` |
| `Session::noise_probe` / `noise_report` | `-> Option<&NoiseProbe>` / `-> Option<&NoiseReport>` — `session.rs:661,667` |
| `Session::top` / `backend` / `ir` / `spec` / `probes` / `built` / `circuit` | `top(&self) -> &str` (`672`), `backend(&self) -> Backend` (`677`), `ir(&self) -> &Ir` (`682`), `spec(&self) -> &RunSpec` (`687`), `probes(&self) -> &[Probe]` (`693`), `built(&self) -> SessionBuilt` (`698`), `circuit(&mut self) -> Option<&mut CircuitInstance>` (`708`) |
| `SessionBuilt` | `Compiled{source}`, `Cached{source}`, `Interpreted` — `session.rs:65-77` |
| `Backend` | `Interpreter`, `Rust`; `ALL`, `name`, `parse`, `choose(flag,variable,key)` — `backend.rs:9-42` |

### Host actions and sources

| Item | Signature and location |
| --- | --- |
| `Session::drive` | `pub fn drive(&mut self, port: &str, value: ParamValue, at: f64) -> Result<(), Failure>` — `host.rs:63` |
| `Session::drive_pattern` | `pub fn drive_pattern(&mut self, port: &str, pattern: &str, at: f64) -> Result<(), Failure>` — `host.rs:82` |
| `Session::set_at` | `pub fn set_at(&mut self, path: &str, value: f64, at: f64) -> Result<(), Failure>` — `host.rs:112` |
| `Session::set_text` | `pub fn set_text(&mut self, path: &str, text: &str) -> Result<(), Failure>` — `host.rs:155` |
| `Session::subscribe` | `pub fn subscribe(&mut self, streams: &[&str]) -> Result<(), Failure>` — `host.rs:194` |
| `Session::source` | `pub fn source(&mut self, port: &str, source: NodeSource) -> Result<(), Failure>` — `source.rs:170` |
| `Session::source_at` | `pub fn source_at(&mut self, port: &str, value: f64, at: f64) -> Result<(), Failure>` — `source.rs:190` |
| `NodeSource` | `dc: f64`, `ac: Option<(f64,f64)>`, `corners: Vec<(f64,f64)>`; `dc`, `with_ac`, `with_corners` — `source.rs:26-63` |
| `ParamValue` | `Real(f64)`, `Integer(i64)`, `Bool(bool)`, `Bytes(Vec<u8>)`, `Shared(String)` — `piperine-solver/src/circuit/bind.rs:67`, re-exported at `piperine-api/src/lib.rs:60` |
| `LogicPattern` | re-exported from `piperine-language` — `piperine-api/src/lib.rs:35` |

### Results, typed values and records

| Item | Signature and location |
| --- | --- |
| `Table` | `columns: Vec<String>`, `rows: Vec<Vec<TableCell>>` — `table.rs:45-49` |
| `Table` host methods | `plotted`, `expanded`, `operating_point`, `point`, `transfer`, `roots`, `sensitivities`, `sweep`, `frequency`, `noise`, `summary`, `transient`, `transient_with`, `on_grid` — `table.rs:124,141,187,198,220,230,243,263,279,315,337,347,352,388` |
| `TableCell` | `Real(f64)`, `Bool(bool)`, `Integer(i128)`, `Float(FloatCell)`, `Wide(WideCell)`, `Text(String)`, `Composite(Box<CompositeCell>)`, `Absent` — `table.rs:20-39` |
| `TableCell::{decode_param,decode}` | `decode_param(ty: &ValueType, bytes: &[u8]) -> Result<TableCell, Failure>` (`table.rs:54`); `decode(ty: &ValueType, bytes: &[u8]) -> Result<TableCell, Failure>` (`table.rs:84`) |
| `CompositeCell` | `Scalar`, `Struct{name,form,fields}`, `Tuple`, `Array`, `Variant{enum_name,variant,form,fields}`, `Option(Option<Box<CompositeCell>>)`; `literal`, `json`, `leaves`, `leaf` — `composite.rs:345-460` |
| `CellShape` / `VariantShape` | shapes and the fields read from the type arena — `composite.rs:17-58` |
| `FloatFormat` | `Half`, `Single`, `Quad`; `of`, `binary`, `bytes` — `number_cell.rs:18-51` |
| `FloatCell` | `format: FloatFormat`, `bits: u128`; `from_bytes`, `to_bytes`, `parse`, `text`, `is_finite`, `nearest_f64` — `number_cell.rs:55-95` |
| `WideCell` | `signed: bool`, `width: u32`, `limbs: Vec<u64>`; `limb_count`, `from_bytes`, `masked`, `to_bytes`, `parse`, `text`, `nearest_f64` — `number_cell.rs:100-185` |
| `Probe` | `Node`, `Net`, `Shaped`, `Flow`, `Param`, `Term`, `Empty`; `resolve`, `resolve_all`, `defaults`, `label`, `column`, `column_with` — `probe.rs:16-70,133,223,314,325,339,366` |
| `Column` | `Unknown`, `Net`, `Shaped`, `Array`, `Param`, `Held`, `Empty` — `probe.rs:79-125` |
| `Record` | `time: f64`, `instance: String`, `stream: String`, `fields: Vec<(String,ApiRecordField)>`, `iteration: Option<u32>`, `analysis: Option<SideAnalysisKind>`; `holds` — `record.rs:30-51` |
| `ApiRecordField` | `Real`, `Bool`, `Integer`, `Float`, `Wide`, `Text`, `Variant`, `Composite` — `record.rs:56-79` |
| `RecordSink` | `fn record(&mut self, record: &Record)` — `record.rs:71` |
| `Streams` | `of`, `paths`, `keep`, `decode`, `finish_of` — `record.rs:83-199` |
| `ApiHeld` | `path`, `value_type`, `new`, `value_at`, `cell_at`, `bytes_at` — `held.rs:13-49` |

### Metadata, verdicts, noise and statistics

| Item | Signature and location |
| --- | --- |
| `Metadata` | `params: Vec<ParamInfo>`, `ports: Vec<PortInfo>`, `streams: Vec<StreamInfo>` — `metadata.rs:52-58` |
| `ParamInfo` | `path`, `name`, `value_type`, `value: TableCell`, `check: Option<String>`, `structural: bool` — `metadata.rs:14-27` |
| `PortInfo` | `name`, `direction: &'static str`, `value_type` — `metadata.rs:32-38` |
| `StreamInfo` | `path`, `fields: Vec<(String,String)>` — `metadata.rs:43-47` |
| `ApiVerdict` | `new`, `judge`, `passed`, `fatal`, `targets`, `checks`, `failed`, `is_fatal`; `RecordSink` — `verdict.rs:15-71` |
| `NoiseProbe` / `NoiseOutput` | `label`, `output`, `input`; `resolve`, `unit` — `noise.rs:13-45` |
| `NoiseReport` | `frequencies`, `output`, `input`, `output_total`, `input_total`, `groups`, `unit`; `of` — `noise.rs:108-128` |
| `TransientStatistics` | `new`, `steps()`, `analog()` — `statistics.rs:10-28` |
| `Plot` and its parts | `Rectangle`, `PlotTick`, `Axis`, `Series`, `Lane`, `Panel`, `Plot`; `plot.rs:31-129,219` — CLI-style presentation; Python plots with Matplotlib (MD-89) |

### Failure and diagnostics

| Item | Signature and location |
| --- | --- |
| `Failure` | `Package(Vec<PackageError>)`, `Diagnostics{stage,design,found}`, `Request{diagnostic,file,text}`, `NoRun{asked,runs}`, `Host{code,message}`, `Backend(String)`, `Solver{analysis,error}`, `Io{path,error}` — `failure.rs:14-65` |
| `Failure::stage` | `pub fn stage(&self) -> &'static str` — `failure.rs:82` |
| `Failure::from_fault` | `pub fn from_fault(analysis: &'static str, error: AnalogError, time: Option<f64>, ir: &Ir) -> Failure` — `failure.rs:179` |
| `Failure::Display` | Display is the one-line summary only; it has no source excerpt — `failure.rs:198` |
| CLI report | `DiagnosticReport::write(failure: &Failure, err: &mut dyn Write) -> io::Result<()>` — `piperine-cli/src/render/diagnostic.rs:16`; this is what T4 moves into `piperine-api` |
| `PackageError::render` | `pub fn render(&self) -> String` — `piperine-project/src/error.rs:26` |
| `Diagnostic::render` | `pub fn render(&self, name: &str, src: &str) -> String` — `piperine-language/src/msl/diagnostic.rs:109` |
| `Design` source files | `design.files()` gives the `(name,text)` each diagnostic's span indexes; used by the CLI report |

### Infrastructure types the binding may leave to a reviewed exception

These are public in `piperine-api` but are build plumbing rather than host actions. T21 must name
each exact item if it is not bound: `Params` (`params.rs:198`), `Changed` (`119`), `LeafChange`
(`248`), `Derive`, `Evaluated` (`40`), `LeafInput` (`leaf_input.rs:14`), `ParamText` and
`ParamTextScalar` (`param_text.rs:20,40`), `NumberCell` (`number_cell.rs:191`), and the `Plot`
geometry. `CellShape` and `VariantShape` are exposed through `Probe::Shaped`/`Column::Shaped` but
are not themselves a host operation.

## CLI commands and selection

Eight commands, built from `COMMANDS` in `piperine-cli/src/cli.rs:120-291`:

| Command | Purpose | Gate-relevant arguments |
| --- | --- | --- |
| `check` | parse/resolve/type-check/elaborate, no backend | optional lone `.msl` |
| `build` | compile every selected run | run names, `--verbose` |
| `run` | one run or a lone `.msl` | the full flag set below |
| `test` | run and judge by checks | run names |
| `new` | create the RC project | required name |
| `clean` | remove target; `--cache` | `--cache` |
| `fmt` | format `.msl`; `--check` | files, `--check` |
| `info` | metadata without simulation | target run or file |

`run`'s flags are the `ArgumentRow` rows under `name: "run"` (`cli.rs:137-177`): `--bench`,
`--top`, `--analysis`, `--stop`, `--max-step`, `--print-step`, `--sweep`, `--from`, `--to`,
`--step`, `--per-decade`, `--points`, `--print` (repeatable), `--stream` (repeatable),
`--param` (repeatable, `<path>=<value>`), `--backend`, `--csv`, `--records`, `--plot`,
`--all-checks`, `--reltol`, `--abstol`, `--vntol`, `--trtol`, `--temp`, `--resolution`,
`--maxrounds`, `--maxmicro`, `--max-steps`, `--nodeset`, `--simparam`, `--input`, `--output`,
`--wrt` (repeatable), `--period`, `--tstab`, and `--project`.

Precedence that T5 must preserve:

1. **Backend**: a command-line `--backend` flag, then the `PIPERINE_BACKEND` variable, then the
   run table's `backend` key, then `rust` (`Backend::choose`, `backend.rs:37`). A flag that names
   no backend is a usage error; a variable or key that names none is `Failure::Host{P0010}`.
   `RunCommand::backend` (`run.rs:251-258`) is the CLI spelling; T5 moves this selection into the
   API.
2. **Request keys**: flags lie over the run table's keys in `Keys::with`
   (`request/overrides.rs:99`), then the rule check validates them (`request/rules.rs`).
3. **Settings**: `Settings::from_environment` (`settings.rs:21`) reads `PIPERINE_RUSTC` and the
   cache directory (`PIPERINE_CACHE_DIR`, else `XDG_CACHE_HOME/piperine`, else
   `HOME/.cache/piperine`, else `LOCALAPPDATA\piperine`); a failure is
   `Failure::Backend(message)` at `run.rs:179`. `Rustc::locate` (`rustc.rs:58`) uses a named
   compiler or refuses it, then `rustc` on `PATH`, then the pinned provisioner; the linker is
   checked first.

## The seven historical twins

The set is `BEFORE_THE_LONG_RUN` in `piperine-cli/tests/twins.rs:54`. Every twin's files are flat
under `tests/e2e/twins/`: `<name>.msl`, `<name>.cir`, `<name>.command`, `<name>.stdout`.

| Twin | Command in `<name>.command` | Fixture paths |
| --- | --- | --- |
| `divider` | `piperine run divider.msl --analysis op` | `tests/e2e/twins/divider.{msl,cir,command,stdout}` |
| `isrc_r` | `piperine run isrc_r.msl --analysis op` | `tests/e2e/twins/isrc_r.*` |
| `diode_series` | `piperine run diode_series.msl --analysis op` | `tests/e2e/twins/diode_series.*` |
| `diode_iv` | `piperine run diode_iv.msl --analysis dc --sweep v1.dc --from -1 --to 0.8 --step 0.05 --print 'i(v1)'` | `tests/e2e/twins/diode_iv.*` |
| `diode_rev` | `piperine run diode_rev.msl --analysis dc --sweep v1.dc --from -1 --to -20 --step -1 --print 'i(v1)'` | `tests/e2e/twins/diode_rev.*` |
| `ac_rc` | `piperine run ac_rc.msl --analysis ac --from 1e3 --to 10e6 --per-decade 10 --print out` | `tests/e2e/twins/ac_rc.*` |
| `tran_rc` | `piperine run tran_rc.msl --analysis transient --stop 10e-6 --max-step 1e-8 --print-step 1e-7 --print out` | `tests/e2e/twins/tran_rc.*` |

The corpus has sixteen twins; the other nine are not part of the historical seven. The Python
value-parity gate compares typed tables and records, never the CLI's rendered bytes (PYH-07.2,
MD-89).

## Existing Rust test targets and baseline counts

Counted with `CARGO_TARGET_DIR=/var/tmp/piperine-python-host-target`, `CARGO_INCREMENTAL=0`,
`CARGO_PROFILE_DEV_DEBUG=0`, at `3d3065a0`.

| Target | Tests passed | Notes |
| --- | --- | --- |
| `piperine-api` unittests (`src/lib.rs`) | 79 | |
| `piperine-api` `analyses` | 32 | |
| `piperine-api` `host` | 61 | |
| `piperine-api` `memory` | 2 | |
| `piperine-api` `params` | 39 | |
| `piperine-api` `records` | 26 | |
| `piperine-api` `session` | 71 | |
| `piperine-api` doc-tests | 0 | |
| **`cargo test -p piperine-api` total** | **310 passed, 0 failed** | `buck_long` is `test = false` |
| `piperine-cli` unittests (`src/lib.rs`) | 14 | |
| `piperine-cli` unittests (`src/main.rs`) | 0 | |
| `piperine-cli` `book` | 18 | |
| `piperine-cli` `commands` | 106 | |
| `piperine-cli` `twins` | 6 | |
| `piperine-cli` doc-tests | 0 | |
| **`cargo test -p piperine-cli` total** | **144 passed, 0 failed** | `buck` and `book_buck` are `test = false` |
| `piperine-repository-guards` unittests | 71 | |
| `piperine-repository-guards` `boundaries` | 20 | |
| `piperine-repository-guards` `documentation` | 2 | |
| `piperine-repository-guards` `naming` | 5 | |
| `piperine-repository-guards` `ownership` | 5 | |
| `piperine-repository-guards` `proof_ledger` | 4 | |
| `piperine-repository-guards` `structure` | 3 | |
| `piperine-repository-guards` `suite` | 29 | |
| `piperine-repository-guards` `worklists` | 4 of 5 | |
| **`cargo test -p piperine-repository-guards` total** | **143 passed, 1 failed** | known-red baseline below |

The guards baseline was **red before this feature**:
`every_unnamed_test_has_exactly_one_verdict` failed at
`crates/piperine-repository-guards/tests/worklists.rs:64` because
`.specs/features/code-clarity/uncited_tests.tsv` kept a row for
`piperine\ttests/book\te0180_is_an_emit_without_a_string_stream`, which no longer exists. T6
deleted that stale row and added the verdict rows for the tests this feature added, so the guards
pass at T6 (144 of 144; the last row is not part of the counts above, it is the before-state).

`cargo build --workspace --all-targets` passes with zero warnings at the baseline (56 s in the
shared target directory). `buck`, `book_buck` and the root `buck_scenarios`/`book_buck`/`buck`
targets are `test = false` and are run by name only, not by `cargo test`.

## Gate commands for this feature

The Rust gates are the existing ones. The Python gates are established by T3, not assumed here:

- Build: `cargo build --workspace --all-targets` (zero warnings), then
  `cargo test -p piperine-repository-guards`.
- Quick API: `cargo test -p piperine-api`.
- Quick CLI: `cargo test -p piperine-cli`.
- Python (T3 onward; established by T3): the exact commands that work in this worktree are:

  ```sh
  # build the wheel (the extension is never imported from the source directory)
  cd /home/keslarek/Git/piperine-python-host
  VIRTUAL_ENV=/var/tmp/piperine-python-venv \
  CARGO_TARGET_DIR=/var/tmp/piperine-python-host-target \
  TMPDIR=/var/tmp/piperine-python-host-tmp CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  /var/tmp/piperine-python-venv/bin/maturin build --profile dev \
    --manifest-path crates/piperine-python/Cargo.toml --features python \
    --out /var/tmp/piperine-python-host-wheels
  /var/tmp/piperine-python-venv/bin/pip install --no-deps \
    /var/tmp/piperine-python-host-wheels/piperine-0.4.0-cp311-abi3-*.whl
  cd /var/tmp
  /var/tmp/piperine-python-venv/bin/pytest \
    /home/keslarek/Git/piperine-python-host/crates/piperine-python/tests
  ```

  `maturin develop` in maturin 1.16 installs the facade as editable (a `.pth` to
  `crates/piperine-python/python`), so the gate above builds a wheel and installs that instead:
  the import must resolve from `site-packages`, not from the checkout. The feature venv has
  CPython 3.13.5, maturin 1.16.0 and pytest 9.2.0; the wheel is `cp311-abi3`, and PyO3 0.23.5 is
  the cached binding.

  `--profile dev` is not optional: `[tool.maturin] profile` names the `wheel` profile, which a user's install takes,
  and the plain command builds it for about 11 minutes.

- Installed-package gate (fresh venv, import from outside the checkout; T3):

  ```sh
  python3 -m venv /var/tmp/piperine-python-install-venv
  cd /home/keslarek/Git/piperine-python-host
  CARGO_TARGET_DIR=/var/tmp/piperine-python-host-target \
  TMPDIR=/var/tmp/piperine-python-host-tmp CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  /var/tmp/piperine-python-install-venv/bin/pip install "./crates/piperine-python[all]" pytest
  cd /var/tmp
  # installed from a directory, so `test_setup.py` is told which wheel to set a project up with: the one built above
  PIPERINE_WHEEL="$(ls /var/tmp/piperine-python-host-wheels/piperine-*.whl)" \
  /var/tmp/piperine-python-install-venv/bin/pytest \
    /home/keslarek/Git/piperine-python-host/crates/piperine-python/tests
  ```

  `CARGO_TARGET_DIR` must be set on the `pip install` too: the build backend runs maturin and
  cargo in a subprocess. The environment's own `CARGO_TARGET_DIR` points at a stale file, so an
  invocation without the override fails in the wheel build, not in the package.

## T6 guard reconciliation

T6 also reconciled the repository guards with the approved binding: `#[pymodule]` is now a
permitted ABI export (`FreeFunctionPermit::PythonModule`), `piperine-python` is in the dependency
arrow table, the `_piperine` initializer has its test-only-item verdict, and the new Rust tests
have their `uncited_tests.tsv` rows. These are test infrastructure; no product behavior outside
`piperine-python` and the T4/T5 host helpers changed. The one stale row the T1 baseline
recorded was deleted, so the guards are green rather than known-red.

## Test count ledger

| After | `piperine-api` | `piperine-cli` | `piperine-repository-guards` | Python pytest |
| --- | --- | --- | --- | --- |
| T1 baseline | 310 | 144 | 143/144 (known-red worklist row) | none yet |
| T2 scaffold | 310 | 144 | 143/144 | none yet |
| T3 import | 310 | 144 | 143/144 | 2 (feature venv and installed-package venv) |
| T4 report | 314 | 145 | 143/144 (not run; docs-only baseline unchanged) | 2 |
| T5 settings | 319 | 146 | 143/144 (not run; docs-only baseline unchanged) | 2 |
| T6 failures | 319 | 146 | 144/144 (stale worklist row deleted; new-item verdicts added) | 15 |
| T7 project | 319 | 146 | not run when recorded (the claim "no Rust change" was wrong: Rust files of piperine-python changed); unverified | 22 |
| T8 session | 319 | 146 | not run when recorded (the claim "no Rust change" was wrong: Rust files of piperine-python changed); unverified | 33 |
| T9 run and table | 319 | 146 | not run when recorded (the claim "no Rust change" was wrong: Rust files of piperine-python changed); unverified | 45 |
| T11 CSV export | 319 | 146 | not run when recorded (the claim "no Rust change" was wrong: Rust files of piperine-python changed); unverified | 47 |
| T12 DataFrames | 319 | 146 | not run when recorded (the claim "no Rust change" was wrong: Rust files of piperine-python changed); unverified | 52 |
| T13 plot | 319 | 146 | not run when recorded (the claim "no Rust change" was wrong: Rust files of piperine-python changed); unverified | 55 |
| T14 verdict | 319 | 146 | not run when recorded (the claim "no Rust change" was wrong: Rust files of piperine-python changed); unverified | 62 |
| T9 typed fixture completion | 319 | 146 | not run when recorded (the claim "no Rust change" was wrong: Rust files of piperine-python changed); unverified | 63 |
| Guard reconciliation | 319 | 146 | 144/144 (guards run after the rename and worklist refresh) | 63 |
| T15 metadata and params | 319 | 146 | not run when recorded; RED at the tip of T22 (audit H1) | 69 |
| T16 node sources | 319 | 146 | not run when recorded; RED at the tip of T22 (audit H1) | 75 |
| T17 every analysis | 319 | 146 | not run when recorded; RED at the tip of T22 (audit H1) | 84 |
| T18 host actions | 319 | 146 | not run when recorded; RED at the tip of T22 (audit H1) | 92 |
| T19 responsive native calls | 319 | 146 | not run when recorded; RED at the tip of T22 (audit H1) | 96 |
| T20 backend errors | 319 | 146 | not run when recorded; RED at the tip of T22 (audit H1) | 100 |
| T21 host surface parity gate | 319 | 146 | not run when recorded; RED at the tip of T22 (audit H1) | 104 |
| T22 API test matrix | 319 | 146 | not run when recorded; RED at the tip of T22 (audit H1) | 117 |
| Audit H1 fix | 319 | 146 | green: 11 binaries, 144 tests run (naming, module map and worklist rows fixed) | 117 |
| T23 py submenu | 319 | 152 | red at the T23 commit (naming, test-helper and unnamed-test rows); fixed in T24 | 117 |
| T24 py init | 319 | 156 | green: 11 binaries, 144 tests | 120 (installed-package lane, fresh venv) |
| T25 Book host chapter | 319 | 156 | green: 11 binaries, 144 tests (root `book` target 360 passed) | 126 (6 in `test_book.py`; installed-package lane re-run at the end of the fix round) |
| Audit fix round | 319 (+1 `twins` in the `host` target) | 156 | green: 11 binaries, 144 tests | 135 (installed wheel, excluding `test_setup.py` which needs a release build; 3.11.18: 116 + 8) |
| T25 amended: run examples through the Book, host library chapter | 319 | 156 | green: `cargo test -p piperine-repository-guards` (root `book` target 364 passed; CLI `book` 18; `spec_structure` 30) | 14 in `test_book.py` (12 listings; installed-package lane, `/var/tmp/piperine-book-venv`); the other Python test files not re-run in this round |
| T27 full feature gate (HEAD ab2cf2bc9) | `cargo test --workspace --no-fail-fast`: 4437 passed, 0 failed, 3 ignored (doctests) | included | green, zero warnings in `cargo build --workspace --all-targets`; buck `--no-run` lines compile | 140 (installed wheel: 137 + `test_setup.py` 3 run alone, release build 549 s); 8 twins |

The guards are part of every task gate from here on: a row records a run of `cargo test -p piperine-repository-guards`, never an inference from the diff.

**Note on b3abcd893 (buck `startup` repin, 2026-12-05).** Its message says the ngspice buck parity targets keep the move inside parity tolerance. That overstates the evidence: no buck target compares the `startup` run with ngspice. What holds: the regulated rows stay within SPEC section 2 (0.8 V +- 10 mV), checked by `buck_closed_loop`. What does not: the soft-start rows that moved (up to 0.75 %) have no ngspice or analytic reference. Repinning them is pending the user's Book review.
