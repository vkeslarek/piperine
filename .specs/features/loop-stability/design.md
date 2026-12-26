# Loop Stability Design

**Spec**: `.specs/features/loop-stability/spec.md`
**Status**: Draft. Written on the recommended answer of each open question (S1 to S12, and Q1 to Q12 of `loop-gain`); no tasks until the user answers.

Read at `origin/all-join-round-5` (`46aa42f21`). Paths are from the repository root. It builds on the types
`loop-gain/design.md` names and repeats none of them.

---

## Architecture Overview

Three additions, each beside something that exists, and no new engine:

1. **The grid is a batch.** A `loop` request with `sweeps` (or `mc`) is already a `Batch`; each point's `PointResult`
   carries `outcome.loop_gain` and a `Verdict` with the checks. A sink, `LoopSpread`, gathers one row per point. The
   batch engine does not change, but for one new axis kind (the option `temp`, S2).
2. **Instants are one session.** With `instants`, the `loop` run of a session goes on after its operating point: a
   transient of the bench, stopped at each instant, where the solver computes the loop gain as it computes an `ac`
   there today (`LiveTransient::analyze`, §16.4 rule 2).
3. **A burst is a pair of transients** of the same session's design: one with the probe's source silent, one with it
   switched on and off by two timed `set`s. Their difference at the watched node is the response.

```mermaid
sequenceDiagram
    participant H as host
    participant B as Batch::Sweep (unchanged)
    participant P as point: Session (loop run)
    participant X as LoopSpread (BatchSink)
    H->>B: RunSpec analysis = loop, sweeps, instants, burst
    loop each point of the grid
        B->>P: open, write the point's values, run
        P->>P: loop gain at the operating point (loop-gain)
        opt instants
            P->>P: transient to t1; loop gain there; go on to t2; ...
            P->>P: judge the tail (settles)
        end
        P->>P: StabilityClass of the rest point and of each instant
        opt burst, and a mark that is not clear
            P->>P: reference transient, then one burst transient per amplitude
            P->>P: BurstVerdict: survived, sustained, undecided
        end
        P-->>B: PointResult { outcome.loop_gain, verdict }
        B-->>X: point(index, values, result)
    end
    X-->>H: spread table, spread plot, the limits
```

### Why an instant only raises suspicion

At an instant of a transient the circuit is not at rest: its Jacobian there is that of a system whose coefficients
are moving, and the roots of a frozen Jacobian do not decide whether such a system is stable (each frozen system can
be stable while the moving one is not, and the reverse). So an instant gets a loop gain and margins, because they
show how near the critical point the circuit passes, and nothing more: no roots, no count, no check (LST-03 AC 5,
LST-04). The class of an instant is `clear` or `suspect`, never `fail`.

### The decay test

The response is `d(t) = watch(burst run) - watch(reference run)` on the common print grid (`print_step` is the period
over `points_per_period`, and both runs are forced to it, so the times are the same by construction). After the burst
is removed, cycle `k` has the amplitude `a_k`, half the peak-to-peak of `d` over that period, and the decrement is the
least-squares slope of `-ln a_k` over the watched cycles.

The integrator's own decrement is not a constant written twice: `TrBdf2::amplitude_loss(points_per_period)` gives
`1 - abs(R(j·2π/N))^N` from the scheme's stability function at `TrBdf2::GAMMA`:

```
R(z) = [ (1 + γz/2)/(1 - γz/2) / (γ(2-γ))  -  (1-γ)² / (γ(2-γ)) ]  /  (1 - z(1-γ)/(2-γ))
N = 20: 7.0e-4     N = 50: 4.58e-5     N = 100: 5.7e-6     (per cycle; it falls as N⁻³)
```

The coordinator's figure (4.6e-5 at 50 points) is right. The band is ten times that loss at the points per period of
the frequency **measured in the tail** (zero crossings of `d`), since an oscillation at three times the suspect
frequency is integrated at a third of the points. Decrement above the band: survived. At or below: sustained, because
the scheme is L-stable and adds no amplitude of its own. Under 10 points per period: undecided. What the test must
assume is the spec's section "What the decay test assumes"; the one item that reading could not settle is whether the
default `reltol` keeps a nonlinear lossless tank inside the band (LST-07 AC 6 measures it and fixes the constant).

---

## The user-facing example (not runnable yet)

The bench of `loop-gain/design.md`, with its load made a step so that the transient has somewhere to go:

```rust
    let load = Ipulse { low: 1m, high: 100m, delay: 1m, rise: 1u }(r#out, gnd);   // an illustration
```

```toml
[run.stability]
bench = "ldo.msl"
analysis = "loop"
probe = "probe"
from = 1.0
to = 1e8
per_decade = 20
path = ["fb", "gate", "out", "sense"]
sweeps = [
    { param = "load.low", from = 1e-4, to = 1e-1, points = 4, scale = "log" },
    { option = "temp", values = [-40.0, 27.0, 125.0] },
]
instants = { from = 1.0e-3, to = 1.2e-3, count = 5 }
burst = { amplitudes = [0.01, 0.03, 0.1, 0.3] }
plot = "spread.svg"
```

```
$ piperine test stability --jobs 4
run stability: loop, top LdoBench, probe LdoBench.probe, 12 points, 4 at once
 #  load.low  temp  kind           f [Hz]   gain [dB]  phase   PM     GM [dB]  min|1+T|  class    most lag
 0  1.0e-4    -40   rest           7.2e4    -1.9       -161.0  22.4   9.1      0.33      fail     fb -> gate
 0  1.0e-4    -40   instant 1.05ms 9.8e4    -0.8       -168.2  12.9   6.0      0.21      suspect  fb -> gate
 1  1.0e-4    27    rest           6.9e4    -2.4       -151.3  33.0   11.8     0.47      fail     fb -> gate
 ...
 9  1.0e-1    -40   rest           2.1e5    -6.0       -118.9  61.2   19.4     0.86      clear
 ...
bursts at LdoBench.probe (10 cycles, watched 20, 50 points per period; the integrator removes 4.6e-5 per cycle)
 0  rest  72 kHz   10 mV survived (0.31 per cycle)   30 mV survived (0.29)   100 mV sustained
 1  rest  69 kHz   survives 300 mV
spread: 12 points, 3 fail, 2 suspect, 7 clear        plot: spread.svg
limits: points at rest were judged; an instant only raises suspicion; neither shows stability under a large signal.
        a burst tries the amplitudes and the frequency above and no other.
checks: 4 failed of 31   LdoBench.probe.margins (points 0, 1, 2)   LdoBench.probe.survives (point 0)
```

Every figure and the layout are an illustration.

---

## Code Reuse Analysis

### Existing Components to Leverage

| Component | Location | How to Use |
| --------- | -------- | ---------- |
| `Batch`, `Sweep`, `MonteCarlo`, `BatchSink::point`, `PointResult`, `BatchRunner` | `crates/piperine-api/src/batch.rs`, `batch/{sweep,monte_carlo,runner,point}.rs` | the grid and the draws, as they are; `LoopSpread` is a `BatchSink` |
| `SweepAxis`, `SweepGrid`, the axis keys | `batch.rs`, `batch/axis.rs`, `request/batch_keys.rs` (`AXIS_KEYS`) | one variant and one key more (`option`), S2 |
| `LiveTransient::analyze`, `InstantAnalysis`, `RunAside` | `crates/piperine-solver/src/analyses/last_instant.rs` | `InstantAnalysis::Loop(LoopGainOptions)`; the state set aside and put back is the existing code |
| `AcSolver::at_point`, `LinearizedCircuit::at` | `analyses/{ac,small_signal}.rs` | the linearization at a solved instant; `LoopGainSolver::at_point` of `loop-gain` |
| `Session::set(path, value, At)`, `TimedSet` | `crates/piperine-api/src/session/host.rs` | the burst on and off: two timed sets of `amplitude` |
| `Session::continue_to`, the live transient | `session/live.rs`, `session/transient.rs` | the bench's transient taken instant by instant |
| `Verdict`, `Streams::simulator_record`, the `checks` writer of `loop-gain` | `verdict.rs`, `record.rs` | `survives`, `settles`, the warnings |
| `Plot`, `plot/family.rs` | `crates/piperine-api/src/plot*` | axes, marks and colours of a swept plot |
| `TrBdf2` | `crates/piperine-analog-solver/src/math/integration.rs` | `GAMMA`; the new `amplitude_loss` |
| `CompiledDesign` and the design cache | `compiled_design.rs`, `batch/design_cache.rs` | the reference and burst runs are sessions of the point's own design: nothing compiles again |

### Integration Points

| System | Integration Method |
| ------ | ------------------ |
| Request keys | `instants` and `burst` tables on `RequestAnalysis::Loop`, read in `request/rules.rs`; `colour`, `watch`; flags by the rule of MD-65 |
| The session's run | `LoopRunner` (`loop-gain`) calls `StabilityRun` when either key is given |
| CLI | `piperine-cli` installs `LoopSpread` as the batch's sink for a `loop` request and prints its table and limits |
| Python | `host_surface.tsv`: the two keys, `LoopSpread` |
| Standard library | `std/stability.msl`: `LoopProbe` gains `amplitude`, `frequency`, `start` |
| Spec and Book | §23 (keys, the option axis), §22 (`LoopProbe`), the new warnings, §16.4 (the loop gain joins `Ac` and `Noise` in rule 2); a Book section |

---

## Components

### `LoopProbe` (MSL, extended)

- **Location**: `crates/piperine-language/std/stability.msl`
- **Interfaces**: `pub module LoopProbe(p: Electrical, n: Electrical) { amplitude: f64 = 0.0; frequency: f64 = 1.0; start: f64 = 0.0; }` with `analog for LoopProbe { v(p, n) +> amplitude * sin(2.0 * PI * frequency * (now() - start)); }`
- **Note**: with `amplitude = 0` it contributes 0 V in every solve and has no response in a sweep, so `loop-gain` is unchanged (LST-06 AC 6). The host sets three params by name on whatever instance `probe` names; it does not ask the instance's type.

### `StabilityRun`

- **Purpose**: what a `loop` run does after its operating point: the instants, the tail, the classes, the bursts.
- **Location**: `crates/piperine-api/src/stability/run.rs`
- **Interfaces**: `StabilityRun::new(run: AnalysisRun, rest: LoopReport, keys: &StabilityKeys)`; `visited(&mut self) -> Result<Vec<InstantReport>, Failure>`; `bursts(&mut self, marks: &[StabilityMark]) -> Result<Vec<BurstReport>, Failure>`
- **Dependencies**: the session's `CompiledDesign` (a second session of it for each transient), `LiveTransient::analyze`.

### `StabilityClass`

- **Purpose**: the rules of LST-04 and LST-05, in one place, from a `LoopReport` and the kind of point.
- **Location**: `crates/piperine-api/src/stability/class.rs`
- **Interfaces**: `StabilityClass::of(report: &LoopReport, kind: PointKind, verdict: &Verdict) -> StabilityClass`; `enum StabilityClass { Fail, Suspect(Vec<Suspicion>), Clear }`; `Suspicion::warning(&self) -> Record`

### `BurstStimulus`

- **Purpose**: the params and the two timed sets of one burst; the forced steps.
- **Location**: `crates/piperine-api/src/stability/burst.rs`
- **Interfaces**: `BurstStimulus::at(mark, amplitude, keys) -> BurstStimulus`; `apply(&self, session: &mut Session) -> Result<(), Failure>` (sets `frequency` and `start`, then `amplitude` at `start` and 0 at `start + cycles/frequency`); `stop(&self) -> f64`

### `BurstVerdict`

- **Purpose**: the response, its amplitudes per cycle, the decrement, the band, the outcome.
- **Location**: `crates/piperine-api/src/stability/decay.rs`
- **Interfaces**: `BurstVerdict::of(reference: &Table, burst: &Table, stimulus: &BurstStimulus) -> Result<BurstVerdict, Failure>`; `enum BurstOutcome { Survived { decrement: f64 }, Sustained { decrement: f64 }, Undecided { points_per_period: f64 } }`
- **Reuses**: `TrBdf2::amplitude_loss`. The rule lives here, in the api, where every rule of what a run judges lives.

### `LoopSpread`

- **Purpose**: one row per point and per instant; the table, the plot, the printed limits.
- **Location**: `crates/piperine-api/src/stability/spread.rs`, `crates/piperine-api/src/plot/spread.rs`
- **Interfaces**: `impl BatchSink for LoopSpread`; `table(&self) -> Table`; `plot(&self, colour: Option<&str>) -> Plot`; `limits(&self) -> Vec<String>`; `untried(&self) -> Vec<u32>`

### `SweepAxis::Option`

- **Purpose**: an axis over the session option `temp` (S2).
- **Location**: `crates/piperine-api/src/batch.rs`, `batch/axis.rs`, `batch/point.rs`, `request/batch_keys.rs`
- **Interfaces**: `SweepAxis::Option { option: String, values: Vec<f64> }`; `BatchPoint` writes it into the point's `RequestOptions` before the session opens. `temp` is the only name accepted; any other is `P0010`.

### `TrBdf2::amplitude_loss`

- **Location**: `crates/piperine-analog-solver/src/math/integration.rs`
- **Interfaces**: `pub fn amplitude_loss(points_per_period: f64) -> f64`

---

## Data Models

```rust
/// One row of the spread.
pub struct StabilityMark {
    pub point: u32,
    pub values: Vec<(String, HostValue)>,       // the axes of the point
    pub kind: PointKind,                        // Rest, or Instant { time }
    pub report: Result<LoopReport, Failure>,    // loop-gain's
    pub class: StabilityClass,
    pub bursts: Vec<BurstReport>,               // empty when none ran
}

/// What `RunOutcome.loop_gain` grows by in this feature.
pub struct LoopVisited { pub instants: Vec<(f64, LoopReport)>, pub bursts: Vec<BurstReport>, pub settles: Option<TailVerdict> }
```

**Relationships**: a `PointResult.outcome` holds the rest report (`loop-gain`) and a `LoopVisited`; `LoopSpread` flattens them into marks.

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| -------------- | -------- | ----------- |
| A bad `instants` or `burst` key; a probe without the three params | `P0010` when the request is read or the session opens | the key or the param |
| A point fails (no operating point, a refused loop) | the row holds the code; the batch goes on (`BatchSink` already carries `Result`) | one row, not a dead batch |
| The transient fails before an instant | the instants reached are kept; the report names the rest | partial evidence, said as partial |
| The burst and reference grids differ | the point fails naming the first time | never an interpolated response |
| A suspicion | `sim` warning `W05nn` under the probe's path | shown; fails nothing |
| A sustained burst, a tail that does not settle | `require` records `survives`, `settles` with `pass = false` | fails `piperine test` |

---

## Risks & Concerns

| Concern | Location | Impact | Mitigation |
| ------- | -------- | ------ | ---------- |
| The API allows an analysis at an instant only once the transient is `Finished` (`P0012` otherwise); the solver's own check is weaker | `crates/piperine-api/src/run_control.rs`, `session/last_instant.rs` | the instants cannot be taken through `analyze_here` in one call | `StabilityRun` moves the stop with the code behind `continue_to` and analyses at each stop, so each instant is a finished transient; the old stop stays a time point (§16.4 rule 1), which is a few extra steps and no new state |
| `analyze_here` takes `op`, `dc`, `ac`, `noise` | `session/last_instant.rs`, `analyses/last_instant.rs` | the loop gain is not among them | one variant of `InstantAnalysis`; §16.4 rule 2 is amended to name it. It runs no reaction, so rule 4 (cosim) does not refuse it |
| A timed `set` is a jump solve | `session/host.rs`; §15.2 | the burst's first and last step are not smooth | the sine is 0 at both, so the potential is continuous; only its slope jumps |
| `reltol` at 1e-3 is above the integrator's loss | `AnalysisContext` tolerances | a nonlinear circuit could look sustained or damped by Newton's error | LST-07 AC 6 measures it; the burst run's `reltol` is tightened to the constant that case fixes |
| The bench's own events fall inside a burst window | the user's bench | a response that is the bench's step, not the burst's | the response is a difference of two runs with the same events; what remains is a burst on a moving circuit, which the report says |
| Cost: for each suspect, one reference and up to one transient per amplitude | `StabilityRun::bursts` | a grid of suspects is slow | the reference is shared by the amplitudes; the ladder stops at the first sustained; bursts run only when asked (S3) and the header prints how many will run |
| The option axis is a change to another feature's types | `batch.rs` | drift from `sweeps-montecarlo-optimization` | one variant behind the existing key shapes; if the user answers S2 (b) nothing of the batch changes at all |
| Frozen-time linearization at an instant holds the discrete side as the transient left it | §16.4 rule 2 | a loop with a discrete path is refused at an instant as at rest | the same `LoopRegion` refusal and the same key |

---

## Tech Decisions

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| No `analysis = "stability"` | keys of the `loop` run and the existing batch | the user's instruction: reuse what exists by then; a sweep already runs any analysis |
| The spread is a sink, not a field of `SweepReport` | `LoopSpread: BatchSink` | the batch stays ignorant of the analysis, and Monte Carlo is served by the same code |
| The response is a difference of two runs | reference and burst | a suspect at an instant has no settled value to subtract |
| The loss comes from the integrator's stability function, computed | `TrBdf2::amplitude_loss` | a change of `GAMMA` or of the scheme cannot leave a stale number in a test or a report |
| The decay rule lives in `piperine-api` | `stability/decay.rs` | every rule of what a run judges lives there (CLAUDE.md) |
