# host-iii: the contract read against the code

The solver's half, read on the branch `h3-solver` over `bc56ec437`. The API's half follows it, read on `h3-api`
over `87c335754`: the join of the siblings (`sw-join`) with the solver contract `f9dfcb67f`.

## Findings of the solver's half

| # | The design says | The code has | What the contract does |
| - | --------------- | ------------ | ---------------------- |
| 1 | `NetPlace` | `piperine-transpile` declares a `NetPlace` already, and a bare type name is declared once | the type is `HostPlace` |
| 2 | `AcSweepOptions`, `NoiseReportResult` | `AcSweepAnalysisOptions`, `NoiseAnalysisResult` | the names of the code |
| 3 | `DigitalWatch`, `HostCrossing`, `PausedAt` named, not given | - | `DigitalWatch { place, condition: DigitalWatchCondition }`; `HostCrossing { plus, minus, level, direction }`; `PausedAt { time, tick, microstep, reason: PauseReason }` |
| 4 | the engine reports a stop to the adapter | `EngineOutcome` has no such field | `EngineOutcome::host_stop: Option<EngineHostStop>` |
| 5 | `stop_first_microstep` on the seam alone | the adapter needs the engine's | `EngineDigital::stop_first_microstep` |
| 6 | `LiveInstant::microstep` at a stop, an end and a finish | the seam does not say which microstep ran last | `DigitalSide::last_microstep`, over `EngineDigital::last_microstep` |
| 7 | `HostHands<'h>` lends its boxes for one call | the protocol held its observer as `'static` | `Protocol<'s, ..>` and `StepView::observe` take an observer of the lifetime of the sink |
| 8 | `LiveTransient` holds `parts: RunParts` | a run that has not begun has no parts | `parts: Option<RunParts>`; the engine is in `circuit.abi.digital` until the first call and in `parts.digital` from then on |
| 9 | - | `StepEnd::ALL` lists every end | it holds `Landing(HostStop)` too, and its unit tests are re-pinned; `HostCancel` later, as the design of the cancel asks |

## Where each lane finds what it calls

| Lane | Types | File |
| ---- | ----- | ---- |
| digital | `HostWatch`, `WatchCondition`, `EngineHostStop`, `EngineDigital::{watch_host, stop_first_microstep, host_force, host_release}` | `crates/piperine-digital-solver/src/host_watch.rs` |
| digital | the adapter's side of the seam, which already forwards the four calls | `crates/piperine-solver/src/analyses/adapters/digital.rs` |
| node | `CircuitInstance::forceable` | `crates/piperine-solver/src/circuit/instance.rs` |
| last-instant | `LiveTransient::analyze`, `InstantAnalysis`, `InstantResult` | `crates/piperine-solver/src/analyses/last_instant.rs` |
| last-instant | `RunParts` | `crates/piperine-solver/src/analyses/transient/live.rs` |
| api | the types of a live run, all in the prelude | `crates/piperine-solver/src/analyses/transient/live.rs` |

`act` with `ForceNode` commits `$force:<node>` with the voltage in bytes 0 to 7 and `on` in byte 8, zeros after it to the size of the net.

`Send`: no `Rc` is left in a type a live transient holds. `HostHooks` keeps its `Rc`s and lives inside a call; the strategies of a `ConvergencePlan` are `Send + Sync` by their traits, and `DeviceHandle` is `Send` (ABI §12).

## Findings of the API's half

| # | The design says | The code has | What the contract does |
| - | --------------- | ------------ | ---------------------- |
| 10 | `pub enum Direction { Rising, Falling, Either }` | `piperine-language` declares `Direction` (a port's), and the solver has `CrossDirection` with the same three cases | `Wait::Cross::direction` is the solver's `CrossDirection`, re-exported by `piperine_api` |
| 11 | `Wait` | `piperine-mcu` declared a private `Wait` | the mcu's is `FirmwareWait` |
| 12 | `SessionState` | `piperine-python` declared a private `SessionState` | the Python worker's is `WorkerState` |
| 13 | `Instant` | an alias of a tuple in `piperine-digital-solver/src/queue.rs` | both stand: the name guard counts structs, enums, unions and traits, not aliases |
| 14 | the session holds the circuit until the run | so does the code (`Session::circuit`) | `session/live.rs`: `RunStage::{Ready, Live(LiveRun), Over, Failed}` beside it; `Session::{bound_circuit, transient, transient_mut, digital_plan, stop_time}` read whichever holds it |
| 15 | the digital plan is read through `circuit.bound()` | a live transient holds the engine outside the circuit, whose plan is empty | `LiveTransient::{digital_plan, check_set}` (`transient/live/engine_reads.rs`) and `Probe::column_in(circuit, plan)` |
| 16 | the state table | - | `SessionState::refuse(call, &RunPast)`, reached by `Session::admit(SessionCall)`; its table is a unit test |
| 17 | `drive(port, HostValue, At)` | `drive(port, ParamValue, f64)` | the old one stands in the contract commit, and T18 replaces it |
| 18 | a second `run` | said "this session has already run" | `P0012`, whose text keeps "already run" |

## Where each API lane finds what it calls

| Lane | What | File |
| ---- | ---- | ---- |
| all | `SessionCall::not_written(task)` is the `P0001` of a method not written; a lane removes its own | `crates/piperine-api/src/run_control.rs` |
| session (T21) | `run_until`, `continue_to`, `table`, `RunStage`, `LiveRun` | `crates/piperine-api/src/session/live.rs` |
| session (T21) | `check_waits`, `host_waits` (T20) | `crates/piperine-api/src/session/waits.rs` |
| session (T21) | `forces_a_carrier` (T19), `FusionOff::Interactive` | `crates/piperine-api/src/session/force.rs`, `src/fusion.rs` |
| observe (T22) | `Recorder::{table, extend_stop, close, hand_settled}`; `RunSink::{row, progress}`, which `RecordFile` forwards; `CancelToken::reset`, written | `crates/piperine-api/src/recorder.rs`, `src/run_sink.rs`, `src/record_file.rs`, `src/cancel.rs` |
| surface (T23) | `Code`, `Failure::code`, `Advanced` | `crates/piperine-api/src/failure.rs`, `src/advanced.rs` |
| instant-api (T24, T25) | `analyze_here`; `read` | `crates/piperine-api/src/session/last_instant.rs`, `src/session/read.rs` |
| each | its test module, declared, with its header alone | `crates/piperine-api/tests/{host,records}/`, `crates/piperine-parity/tests/parity/last_instant.rs`, `tests/integrated/mode_sequence.rs` |

`terms_evaluated` and `evaluate_recorded_terms` are in `analyses/transient.rs` and `transient/attempt.rs`; the cancel flag is
read by `cancel_flag` of `analyses/transient.rs`.

**The warning record of `spec-closure` T366 is not on this head.** Its commit is `0f2e6c248` (`protocol/sink.rs` of the solver,
`record.rs` of the API), on a branch this one does not hold. T22's force record takes that path once the branch is joined; until then
T22 has no `sim` record made by the simulator to follow.

## Callers of the methods that go

By `git grep -nE` on the head of the contract, `.specs` left out.

- `set_at`
  - `crates/piperine-api/src/host_value.rs`: 53
  - `crates/piperine-api/src/session.rs`: 1190 1195
  - `crates/piperine-api/src/session/source.rs`: 176 179 197
  - `crates/piperine-api/tests/host/carrier_arrays.rs`: 109 113
  - `crates/piperine-api/tests/host/composites.rs`: 39 71 72 73 74 102 256 273
  - `crates/piperine-api/tests/host/derived.rs`: 149 163 171 191 192 208 223 258 272 273 287 288 327 338 351
  - `crates/piperine-api/tests/host/host_actions.rs`: 162 179 184 192 205 236 240 242
  - `crates/piperine-api/tests/host/host_patterns.rs`: 211 212 216
  - `crates/piperine-api/tests/root_surface/host_ii.rs`: 65
  - `crates/piperine-api/tests/session/aliases.rs`: 111 114
  - `crates/piperine-api/tests/session/bindings.rs`: 74 150 154
  - `crates/piperine-api/tests/session/cosim.rs`: 234 266
  - `crates/piperine-api/tests/session/session.rs`: 780
  - `crates/piperine-parity/src/scenario/stimulus.rs`: 29
  - `crates/piperine-python/python/piperine/session.py`: 169
  - `crates/piperine-python/src/session.rs`: 243
  - `crates/piperine-python/tests/test_host_actions.py`: 95 119 189 192 195 198
  - `crates/piperine-python/tests/test_metadata.py`: 217
  - `docs/book/content.html`: 12666 12680
  - `tests/book/host.rs`: 320 322
  - `tests/book/modules.rs`: 470 472
  - `tests/buck_scenarios.rs`: 116
- `set_text`
  - `crates/piperine-api/src/host_value.rs`: 54
  - `crates/piperine-api/tests/host/host_patterns.rs`: 165 168 169 180 181
  - `crates/piperine-api/tests/host/number_widths.rs`: 104 106 109 113 115 120
  - `crates/piperine-api/tests/session/cosim.rs`: 249
  - `crates/piperine-api/tests/session/session.rs`: 400 411 424 426 434 448 450 452 454 463 694 695 699 701 705 709 712 716 719 723 731 735 738 739
  - `crates/piperine-python/python/piperine/session.py`: 173
  - `crates/piperine-python/src/session.rs`: 244
  - `crates/piperine-python/tests/test_host_actions.py`: 156 161 164
- `drive_pattern`
  - `crates/piperine-api/tests/host/host_patterns.rs`: 117 128 139 151 152 153 155 156
  - `crates/piperine-python/python/piperine/session.py`: 165
  - `crates/piperine-python/src/session.rs`: 242
  - `crates/piperine-python/tests/test_host_actions.py`: 129 136 139 142 145 148
- `source_at`
  - `crates/piperine-api/tests/host/host_sources.rs`: 155 171
  - `crates/piperine-python/python/piperine/session.py`: 157
  - `crates/piperine-python/src/session.rs`: 240
  - `crates/piperine-python/tests/test_source.py`: 118 139 166
- `Session::circuit` and `Session::ir`
  - `crates/piperine-api/src/batch/monte_carlo.rs`: 64
  - `crates/piperine-api/src/batch/optimize.rs`: 118
  - `crates/piperine-api/src/session.rs`: 1194
  - `crates/piperine-api/tests/host/composites.rs`: 178
  - `crates/piperine-api/tests/params/options.rs`: 104
  - `crates/piperine-api/tests/records/grid.rs`: 48 164
  - `crates/piperine-api/tests/records/records.rs`: 150 182 393
  - `crates/piperine-api/tests/session/cosim.rs`: 132
  - `crates/piperine-api/tests/session/fusion.rs`: 59
  - `crates/piperine-api/tests/session/natures.rs`: 60 69 76 90 120 149
  - `crates/piperine-api/tests/session/probes.rs`: 142 143 159
  - `crates/piperine-api/tests/session/session.rs`: 130 175 195 196 778
  - `tests/scenarios.rs`: 342 348
- `Session::drive` with a `ParamValue`
  - `crates/piperine-api/tests/host/composites.rs`: 32 33 136 137 255
  - `crates/piperine-api/tests/host/derived.rs`: 222
  - `crates/piperine-api/tests/host/host_actions.rs`: 47 48 49 87 88 103 104 105 122 125 136 148 158 175 183
  - `crates/piperine-api/tests/root_surface/host_ii.rs`: 63 64
  - `crates/piperine-api/tests/session/session.rs`: 221
  - `crates/piperine-parity/src/scenario/run.rs`: 188 192
  - `crates/piperine-parity/src/scenario/stimulus.rs`: 28 176 177 191
  - `crates/piperine-python/python/piperine/session.py`: 161
  - `crates/piperine-python/src/session.rs`: 241
  - `crates/piperine-python/tests/test_host_actions.py`: 93 94 104 105 106 173 176 180 183 186 200 201 202 214 215 216
  - `crates/piperine-python/tests/test_python_edges.py`: 22 23 24
  - `tests/buck_scenarios.rs`: 113 206 207 208 209 210 222 227 235 236 237 243 248
  - `tests/integrated/pwm_filter.rs`: 25
  - `tests/integrated/state_machine.rs`: 27
