# Loop Gain Design

**Spec**: `.specs/features/loop-gain/spec.md`
**Status**: Draft. Written on the recommended answer of each open question (Q1 to Q12); no tasks until the user answers.

Read at `origin/all-join-round-5` (`46aa42f21`). Paths are from the repository root.

---

## Architecture Overview

One more host analysis in the family of `tf`, `pz` and `sp` (§16.3): an operating point, the sweep's own linearization,
and the host's stimulus in place of `ac_stim`. The solver gives numbers; `piperine-api` gives the table, the outcome
and the checks. Nothing in the language, the IR, the ABI or the transpiler changes: the probe is an ordinary module.

```mermaid
sequenceDiagram
    participant H as host (cli / api / python)
    participant S as Session (piperine-api)
    participant L as LoopGainSolver (piperine-solver)
    participant C as LinearizedCircuit
    H->>S: RunSpec analysis = loop, probe, grid, path, limits
    S->>S: resolve probe (NamedFlow) and path nodes, E0801 / P0010
    S->>L: Solver::loop_gain(LoopGainOptions)
    L->>C: around_operating_point(AnalysisAc)
    L->>L: LoopRegion: discrete return path? refuse unless `constant`
    loop each frequency
        L->>C: system(f): matrix, ac_stim dropped
        L->>L: two right sides, one matrix: ProbeTwoPort, T
    end
    L->>L: LoopMargins: crossings refined by more solves
    L->>L: PhaseBudget at the worst crossing, bypass test per node
    L->>C: pencil roots, or RootCount with a delay
    L-->>S: LoopGainResult
    S->>S: Table::loop_gain, RunOutcome.loop_gain, checks records
    S-->>H: table, outcome, Verdict
```

### The numbers

**`T`.** The probe is a 0 V source from terminal `s` to terminal `r`, with flow `i` from `s` to `r`. Seen from the two
terminals the rest of the circuit is a two-port, flows into it: `[Is; Ir] = Y·[Vs; Vr]`. The loop gain is

```
T = (Y12 + Y21) / (Y11 + Y22)
```

For a one-way loop (a source of unloaded gain `-A` and impedance `Zs` driving `Zr`) this is `A·Zr / (Zs + Zr)`, the
loaded loop gain; in general it is the return ratio for both transfer admittances removed, the same whichever way the
probe points. Two right sides give `Y` at each frequency:

| Right side | What is solved | Equations |
| ---------- | -------------- | --------- |
| series potential: 1 on the probe's branch row | `Vs, Vr, i` (subscript `v`) | `-i_v = Y11·Vs_v + Y12·Vr_v`, `i_v = Y21·Vs_v + Y22·Vr_v` |
| flow: 1 into the node of `s` | `V, i` (subscript `c`, `Vs = Vr = V`) | `1 - i_c = (Y11 + Y12)·V_c`, `i_c = (Y21 + Y22)·V_c` |

Two 2×2 solves give the four entries (their determinant is `-V_c`, zero only when the node is an AC ground: refused by
name). A scratch model of random two-ports confirmed that this equals Tian's published closed form
(`-1/(1 - 1/(2(I1·V2 - V1·I2) + V1 + I2))`, flow injection at `r`, `V` read at `r`, `1` the potential run and `2` the
flow run, `I` counted from `r` to `s`) and does not change with the side the flow is injected at.

**The budget does not close on `T` by itself.** Under the series potential the node ratios along `path` (from `r`
around to `s`) telescope to `Vs_v / Vr_v = -Tv`, with `Tv = (Y12 + Y22) / (Y11 + Y21)`, Middlebrook's voltage ratio.
For the one-way loop `Tv = A + Zs/Zr`, so `T / Tv = A·Zr² / ((Zs + Zr)·(A·Zr + Zs))`: 1 when `Zs` is far below `Zr`,
and a real share of the phase when the probe sits between comparable impedances (at crossover `abs(A)` is about
`(Zs + Zr)/Zr`, so `Zs/Zr` is not small beside it). The budget is therefore:

```
rows:      H_k = V(n_k) / V(n_k-1)   under the series potential, k = 1..m   (each block loaded by the next, in place)
loading:   T / Tv                    "probe-point loading"
inversion: the odd multiple of 180 degrees left over
sum of phases = arg T, exactly
```

Each ratio already holds the loading between blocks, because it is measured in the closed circuit: a Miller capacitor
shows as lag in the row of the stage it loads. What the ratios cannot show is a path **around** a node (feedforward).
That is tested, not guessed: the row of the node's equation is replaced by `x = 0` (as `LinearizedCircuit::separate`
does for a loop it removes), `T` is solved again at the crossover frequency alone, and a `T` that survives merges the
two rows (LGN-06 AC 4). One solve per interior node.

**Confirmation.** With no transcendental entry the natural frequencies of the closed circuit are the finite roots of
its pencil: `LinearizedCircuit::pencil` then `DescriptorPencil::finite_roots`, as `pz` computes its poles. With a
`delay` the pencil is refused today (`LinearizedCircuit::transcendental`). Then `det Y(s) = p0(s) + Σ pj(s)·exp(-s·σj)`,
which has no pole, and `p0` is the determinant with the delay entries removed, whose roots the pencil gives (`Z0` of
them with positive real part). Where every `pj` is of lower degree than `p0`, `R(jw) = det Y(jw) / det Y0(jw)` tends
to 1 and

```
roots with positive real part = Z0 - (1/π) · (change of arg R(jw) from 0 to the end of the sweep)
```

`R = det(I + Y0⁻¹·E)` over the few delay entries `E` (Sylvester's identity), so it costs one more factorization (of
`Y0`) and one solve per delay entry at each frequency, and no determinant of a sparse LU. The phase is tracked with
more solves wherever it moves by more than a fixed step between two points. The count is refused (LGN-09 AC 3) when
`abs(R - 1)` has not settled at `to`, when `R` passes through 0, or when a `convolve` is present (its `response(freq())`
is known on the axis only). **This paragraph is worked out on paper and on the closed forms of LGN-09 AC 4 and 5; it
has no code behind it yet and is the first thing a spike must confirm.**

**The refusal.** In a sweep a discrete carrier is constant (§16.2), so a return path through the discrete side carries
no signal and `T` reads as if that path were cut. The loop is refused when all three hold, built from tables that exist
at bind level:

| Edge | Read from |
| ---- | --------- |
| unknown → reaction | `ReactionSpecification.reads` with `Aspect::ContinuousPinValue` (`piperine-abi/src/shape/specification.rs`); a crossing through `Assembly::crossings()` and `crossing_reads` (`piperine-analog-solver/src/device/assembly/reached.rs`), then `EventReaders::of_net` (`piperine-digital-solver/src/plan.rs`) |
| reaction → carrier → reaction or function | the shape's `commit_sites`, `triggering_events` and `reads`; `Dag::readers` and `FnNode.reads/writes` for functions |
| carrier → equation | `Assembly::equations_reached(unknowns, slots)` with `NameMap.slot_nets` (`piperine-solver/src/circuit/bind.rs`); not the wider flag `DigitalNetSpec.analog_reads` |

The **region** is every unknown tied to a probe terminal in the matrix pattern (`Dependence::of` over the adjacency of
`LinearizedCircuit::system`, both directions). A carrier is on the loop when a reaction or crossing that reads an
unknown of the region reaches it and an equation of the region reads it. "Partly digital" needs no rule of its own:
the pattern cannot tell an analog loop from a passive net, because a resistor couples both ways, so one discrete path
beside an analog one is refused like a loop that is discrete throughout (LGN-04 AC 5), and the key `constant` is how
the user says a carrier really is constant (a lockout, a mode bit). Whether a carrier is clocked is not asked: the ABI
has no conclusive mark of a time-driven reaction (`ReactionMode::Arm` and a `Start` linkage are hints), and a
hysteretic loop is as invisible to the sweep as a clocked one.

---

## The user-facing example (not runnable yet)

```rust
// ldo.msl: an illustration; `ErrorAmplifier` and `PassDevice` are the user's own modules
use std::stability::LoopProbe;

module LdoBench() {
    signal vin: Electrical;  signal vref: Electrical;  signal gate: Electrical;
    signal r#out: Electrical;  signal sense: Electrical;  signal fb: Electrical;
    let supply = Vsource { dc: 3.3 }(vin, gnd);
    let reference = Vsource { dc: 0.6 }(vref, gnd);
    let amplifier = ErrorAmplifier { gm: 200u }(vref, fb, gate);
    let pass = PassDevice {}(vin, gate, r#out);
    let upper = Resistor { r: 100k }(r#out, sense);
    let lower = Resistor { r: 100k }(sense, gnd);
    let probe = LoopProbe {}(sense, fb);            // a wire in every other analysis
    let cout = Capacitor { c: 1u }(r#out, gnd);
    let load = Isource { dc: 10m }(r#out, gnd);
}
```

```
$ piperine run ldo.msl --analysis loop --probe probe --from 1 --to 1e8 --per-decade 20 \
      --path fb --path gate --path out --path sense
run ldo: loop, top LdoBench, probe LdoBench.probe
freq          mag(T)        phase(T)
1.000000e0    7.94e3        -0.4
...
loop LdoBench.probe
  phase margin     31.2 deg  at 81.4 kHz     limit 45      FAIL
  gain margin      14.8 dB   at 412 kHz
  min |1 + T|      0.52      at 96.0 kHz     limit 0.5     ok
  budget at 81.4 kHz         gain      phase
    fb -> gate               38.1 dB   -92.6    <- spends the most
    gate -> out              -31.9 dB  -41.0
    out -> sense             -6.0 dB   -0.1
    probe-point loading      -0.2 dB   -15.1
    total                    0.0 dB    -148.8   (one inversion removed)
  roots: none with a positive real part (11 finite)          stable
  limits: the margins are of this loop with every other loop closed; the roots are of the whole circuit;
          budget rows are voltage ratios in place. time-dependent, taken at t = 0: LdoBench.load
checks: 1 failed of 2   LdoBench.probe.margins
```

The same request as a run table (`[run.loop]` with `analysis = "loop"`, `probe = "probe"`, `path = [...]`), and under
`piperine test` the failed `margins` check fails the run. Every figure and the layout above are an illustration.

---

## Code Reuse Analysis

### Existing Components to Leverage

| Component | Location | How to Use |
| --------- | -------- | ---------- |
| `LinearizedCircuit` (`around_operating_point`, `system`, `pencil`, `evaluated_at`) | `crates/piperine-solver/src/analyses/small_signal.rs` | the operating point, the matrix at a frequency with `ac_stim` returned apart, `G` and `C` |
| `TransferInput::Voltage`, `ResolvedTransferInput::rows` | `.../analyses/transfer_input.rs` | the two right sides: the probe's branch row, and a flow into one node |
| `AcSolver` / `AcSystem` and `NewtonRaphsonSolver::solve_linear` | `.../analyses/ac.rs` | the pattern of a complex sweep; `SpSolver::solve_driven` (`sp.rs`) for several right sides at one frequency |
| `DescriptorPencil::finite_roots` | `.../analyses/pencil.rs` | the roots of the closed circuit |
| `Dependence`, `TranscendentalEntry`, `Assembly::transcendental_entries`, `equations_reached`, `crossings` | `crates/piperine-analog-solver/src/device/{dependence.rs,assembly.rs,assembly/reached.rs}` | the region, the delay entries, the carrier → equation edge |
| `AcSweepAnalysisOptions`, `RequestGrid` | `ac.rs`, `crates/piperine-api/src/request/grid.rs` | the grid keys, unchanged |
| `NamedFlow::of` and the `Transfer` resolution of `tf`/`pz` | `crates/piperine-api/src/session.rs` (`small_signal_of`) | `probe` is resolved as `input` is: a private flow unknown is a potential source |
| `SmallSignalRunner`, `AnalysisRun` | `crates/piperine-api/src/session/{small_signal.rs,run.rs}` | one more method beside `poles_and_zeros` |
| `Streams::simulator_record` | `crates/piperine-api/src/record.rs` | the `sim` warning; a sibling writes the `checks` records |
| `Verdict`, `TargetMargin`, `RunOutcome`, `Table`, `Plot` | `crates/piperine-api/src/{verdict.rs,outcome.rs,table.rs,plot.rs}` | read the records and draw the phasor table as they are |
| `Sweep`, `MonteCarlo`, `Optimize`, `PointResult` | `crates/piperine-api/src/batch*` | unchanged: a point's `Verdict` already carries targets and requires |

### Integration Points

| System | Integration Method |
| ------ | ------------------ |
| Request keys | `RequestAnalysis::Loop { probe, from, to, grid, path, limits, constant }`; `NAMES`, `RUN_KEYS`, `ANALYSIS_KEYS` in `request.rs`; a reader in `request/rules.rs` beside `transfer`; flags in `request/overrides.rs` and `piperine-cli` |
| Solver facade | `Solver::loop_gain(LoopGainOptions)` in `crates/piperine-solver/src/analyses/solver.rs`; `SolverDomain::Loop` for its errors |
| Standard library | `crates/piperine-language/std/stability.msl`, the namespace `std::stability`, read only when a path reaches it |
| Python | new rows of `crates/piperine-python/host_surface.tsv` |
| Parity | `crates/piperine-parity/tests/parity/loop.rs`, twins in `tests/e2e/twins/`, `ToleranceContract::LOOP_MARGIN` in `crates/piperine-parity/src/contract.rs` |
| Spec and Book | §16.3 (the table's first row names the loop gain), §19 rules 14 and 15 (a host analysis writes `checks`), §22 (`LoopProbe`), §23 (keys), Appendix C, the two codes; a Book chapter with rows in `tests/book/inventory.tsv` |

---

## Components

### `LoopProbe` (MSL)

- **Purpose**: the series break; a wire to every other analysis.
- **Location**: `crates/piperine-language/std/stability.msl`
- **Interfaces**: `pub module LoopProbe(p: Electrical, n: Electrical) {}` with `analog for LoopProbe { v(p, n) +> 0.0; }`
- **Dependencies**: none. The compiler and the host know nothing of its name (Q1 (a)); `loop-stability` adds two params to it.

### `LoopGainSolver`

- **Purpose**: the sweep: two right sides per frequency, `T`, and the solutions the budget reads.
- **Location**: `crates/piperine-solver/src/analyses/loop_gain.rs`
- **Interfaces**:
  - `LoopGainOptions { probe: BranchIdentifier, sweep: AcSweepAnalysisOptions, path: Vec<NodeIdentifier>, constant: Vec<String> }`
  - `LoopGainSolver::observed_by(circuit, context, options, host) -> Result<Self>`; `at_point(circuit, context, options, dc_point, time)` for `loop-stability`
  - `solve(&mut self) -> Result<LoopGainResult>`
- **Reuses**: `LinearizedCircuit`, `ResolvedTransferInput`, the linear solve of `AcSolver`.

### `ProbeTwoPort`

- **Purpose**: `Y` at the probe from the two solutions; `loop_gain()`, `voltage_ratio()` (`Tv`).
- **Location**: `crates/piperine-solver/src/analyses/loop_gain/two_port.rs`
- **Interfaces**: `ProbeTwoPort::of(series: ProbeResponse, flow: ProbeResponse) -> Result<ProbeTwoPort>`; `loop_gain(&self) -> Complex<f64>`

### `LoopRegion`

- **Purpose**: the probe's analog region and the discrete return paths through it; the refusal of LGN-04.
- **Location**: `crates/piperine-solver/src/analyses/loop_gain/region.rs`
- **Interfaces**: `LoopRegion::of(circuit, linearized, probe) -> Result<LoopRegion>`; `discrete_paths(&self) -> Vec<DiscretePath { carrier, writer, reader }>`; `refuse_unless(&self, constant: &[String]) -> Result<Vec<String>>`; `time_dependent(&self) -> Vec<String>` (functions whose reads hold `Aspect::Time`); `transcendental(&self) -> Vec<TranscendentalEntry>`
- **Dependencies**: the bound shapes (`CircuitInstance::bound`), `NameMap`, the digital plan. This is the one component that reads both sub-solvers' tables, which the owner crate may.

### `LoopMargins`

- **Purpose**: every crossing, the worst of each kind, `min abs(1 + T)`; refinement by more solves.
- **Location**: `crates/piperine-solver/src/analyses/loop_gain/margins.rs`
- **Interfaces**: `LoopMargins::of(curve, refine: &mut dyn FnMut(f64) -> Result<Complex<f64>>) -> Result<LoopMargins>`

### `PhaseBudget`

- **Purpose**: the rows, the loading row, the inversion, the bypass test.
- **Location**: `crates/piperine-solver/src/analyses/loop_gain/budget.rs`
- **Interfaces**: `PhaseBudget::at(frequency, path, series_solution, two_port, bypassed: &mut dyn FnMut(usize) -> Result<Complex<f64>>) -> PhaseBudget`; `largest_lag(&self) -> &BudgetRow`

### `RootCount`

- **Purpose**: the confirmation: pencil roots, or the count of LGN-09 AC 2, or why there is none.
- **Location**: `crates/piperine-solver/src/analyses/loop_gain/root_count.rs`
- **Interfaces**: `RootCount::of(linearized, circuit, region, sweep) -> Result<Confirmation>` with `enum Confirmation { Roots(Vec<Complex<f64>>), Counted { unstable: usize }, Unconfirmed(String) }`

### `LoopRunner` and `LoopReport`

- **Purpose**: the request turned into options, the result into a table, an outcome and records.
- **Location**: `crates/piperine-api/src/session/loop_gain.rs` (runner), `crates/piperine-api/src/loop_report.rs` (the outcome's type and its text)
- **Interfaces**: `LoopRunner::new(run).loop_gain() -> Result<Table, Failure>`; `Table::loop_gain(&LoopGainResult)`; `RunOutcome.loop_gain: Option<LoopReport>`; `LoopReport::checks(&self, limits) -> Vec<Record>`
- **Reuses**: `SmallSignalRunner`'s shape, `Streams::simulator_record`.

---

## Data Models

```rust
/// What a `loop` run gives beside its table.
pub struct LoopReport {
    pub probe: String,                         // full instance path
    pub phase_crossings: Vec<MarginAt>,        // each abs(T) = 1: frequency, phase margin in degrees
    pub gain_crossings: Vec<MarginAt>,         // each arg T = odd multiple of 180: frequency, gain margin in dB
    pub distance: MarginAt,                    // min abs(1 + T) and its frequency
    pub at_distance: Complex<f64>,             // T there: the mark of the spread graph of loop-stability
    pub budget: Option<PhaseBudget>,
    pub confirmation: Confirmation,
    pub held_constant: Vec<String>,
    pub time_dependent: Vec<String>,
    pub limits: LoopLimits,                    // phase_margin, distance, gain_margin: Option<f64>
}
```

**Relationships**: one per run, in `RunOutcome`; a point of a batch carries it in `PointResult.outcome`, which is what `loop-stability` reads.

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| -------------- | -------- | ----------- |
| `probe` or a `path` node not in the design; an instance with no potential source | `E0801` in `Session::small_signal_of`, before anything compiles | the name, and what the instance has |
| A key out of range, `print`/`gradients`/`raw` on the run, `path` not ending at the probe | `P0010` at the key | the key and what it accepts |
| A discrete return path | the new `E05nn` from `LoopRegion::refuse_unless` | the carrier, who writes it, who reads it, and the key that accepts it |
| No crossover before `to` | a failure of the run naming `to` | raise `to` |
| No confirmation possible | `sim` warning `W05nn`, no `stable` record | the margins still judge; the report says "unconfirmed" and why |
| A margin under its limit | `require` record `margins` with `pass = false` | fails `piperine test`; `piperine run` ends with 0 (§19, question 28) |

---

## Risks & Concerns

| Concern | Location | Impact | Mitigation |
| ------- | -------- | ------ | ---------- |
| One matrix, two right sides is a goal, not an existing facility: `sp` solves once per driven port | `analyses/sp.rs` (`solve_driven`), `NewtonRaphsonSolver::solve_linear` | twice the factorizations per frequency | correct either way; a first task measures it and adds a second right side to the linear solve only if the time matters |
| The argument-principle count is unproven in code | `RootCount` | a wrong "stable" | a spike on LGN-09 AC 5 before the tasks; if it does not hold, Q8 (b) stands and nothing else changes |
| The region is the whole connected analog net, supply included, so a lockout that reads the input supply is "on the loop" | `LoopRegion` | refusals the user finds too eager | the key `constant`; the message names the path so the user can judge |
| A fused domain may hide its internal nets from the tables the region reads | `crates/piperine-solver/src/circuit/fused.rs`, `bind.rs` | a discrete path not seen | not settled by reading: the first task checks whether a small-signal run binds fused and, if so, binds `loop` unfused (`RequestOptions::fusion`) |
| `pencil` is dense and cubic in the unknowns | `small_signal.rs`, `pencil.rs` | slow confirmation on a large circuit | the same cost `pz` has today; stated in the report's timing, not hidden |
| A time-driven analog loop is not detected | spec, "Limits the report states" | a margin of the circuit frozen at `t = 0` | stated in every report; the candidates are listed (LGN-10 AC 2) |
| The `checks` stream is written by code that is no model | `docs/spec/part_vi_io.md` §19 rules 14, 15 | a divergence from the spec if not amended | Q5 (a) carries the amendment; without the user's yes the records are not written and Q5 (b) is designed instead |

---

## Tech Decisions

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Where the analysis lives | a solver type beside `pz`, an api runner beside `SmallSignalRunner` | the split every host analysis has; no rule of what is printed or judged in the solver |
| `T` through the two-port, not through a pasted formula | `ProbeTwoPort` | the formula's sign conventions are easy to get wrong; the two-port is four linear equations and is tested against the formula and ngspice |
| Limits are run keys, not params of `LoopProbe` | keys | the host would otherwise read a std module's params by name |
| Crossings refined, never interpolated | more solves | each is one back-substitution on a small system; a margin must not depend on `per_decade` |
| The confirmation is part of the run, not a second analysis | always computed | a verdict that needs a second command is skipped |
