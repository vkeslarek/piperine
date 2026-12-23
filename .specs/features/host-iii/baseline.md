# host-iii: the contract read against the code

The solver's half, read on the branch `h3-solver` over `bc56ec437`. The API's half is added by its lane.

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
