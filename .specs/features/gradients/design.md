# Gradients Design

**Spec**: `.specs/features/gradients/spec.md`
**Status**: Draft, 2026-12-23
**Written against**: `host-wave-base` (`e361d89ba`), with the differentiator of `origin/sc-g-sites-wip` read as the front end of the day

---

## The idea

A transient is a chain of steps. Each step is an equation the solver solved: its unknowns, the values it read, and its
own length. **Every accepted step is differentiated as it was computed, along the motion of everything it reads, its two
ends in time included.** There is one rule and no formula per event:

- between events the ends do not move, and the rule is the plain forward sensitivity of the solver's equations;
- at a located event the end moves by `dt*/dp`, which is the one number that keeps the crossed expression at zero;
- the step after it starts at a moving time, from the new right-hand side: the saltation correction of §23.3 rule 2 falls
  out, and §15.2.10 (the step that reads the jump carries the sensitivities) is the same sentence;
- a scheduled time moves by its own derivative (rule 3), and a commit takes its sensitivity at the moving instant (rule 4a).

What a device cannot differentiate itself (a reaction, a derived param, a convolution's kernel) is differenced **once along
the tangent, at the accepted values**. Nothing is ever solved again.

## What has a gradient

| Quantity | Analysis | How |
| -------- | -------- | --- |
| a record's float leaf | `op`, `dc` (each point), `transient` | the reaction's own difference, at its instant |
| a printed `v`, `i`, real carrier or operating-point variable | `op`, `dc` | the operating point's sensitivity |
| the same, per row | `transient` | column `d(<signal>)/d(<param>)`, at the row's fixed time |
| a signal of `ac`, `noise`, `sp`, `tf`, `pz`, `sens`, `pss` | - | refused, `P0010`, naming the analysis (R5) |
| a value that is not a float | all | none: it acts through event times (rule 4f) |

**Refused by name**: a param with no gradient or excluded (`E0809`); the derivative of what an `IRREVERSIBLE` reaction writes
(`P0010`, R8, in the place of the number: PARA REVISAO); an `extern "osdi"` instance (`E0809`, owner `foreign-models`); `objective = "yield"` with
`method = "gradient"` (`P0010`). **Given in place of a number**: `E0807` and `E0808`.

---

## The mathematics

### One step

Per param `p` the solver keeps, at the last accepted point: `D`, the *moving* derivative of each unknown (along the motion
of the point), `τ = dt/dp` of the point, and the moving derivatives of the charges and of their currents.
`τ` is 0 at every point but an event that moves.

For a step from `t_n` to `t_{n+1}` of length `h`, `ḣ = τ_{n+1} − τ_n`. Each stage solved `F(x, q(x), h, x_n, q_n, i_n; p, c, t) = 0`,
with `c` the real carriers. Its tangent is `J·D_stage = −(∂F/∂p + ∂F/∂c·s_c + ∂F/∂t·τ_stage + ∂F/∂h·ḣ + history terms)`:

- `J` is the Jacobian of that stage at its converged solution (assembled there, factored once, one back-substitution per param);
- the companion of a charge, `c0·Q + c1·Q₁ + c2·Q₂ − i_prev`, differentiates in its coefficients as well: each is `k/h`,
  so its derivative is `−(k/h)·ḣ/h`. The current is `CompanionHistory`'s, re-derived as `companion_current` does it;
- `τ_stage` is `τ_n + γ·ḣ` for the trapezoidal stage and `τ_{n+1}` for the BDF2 stage.

The equation is linear in `ḣ`, so the stage's tangent is `a + b·ḣ`. `b`, the **time direction**, does not depend on `p`: one more
back-substitution, in a step where a `ḣ` is not 0 and, in a circuit with a watch, in every step (D7).

### The rate of a solution

A step that holds a backward-Euler stage (it reads a jump, or it restarts: `prev_time_step <= 0`) has an error `c·h²`, and the
derivative of that in `h` is `2c·h`: **first order**. There `b` is no `ẋ`: the motion of an end through that step, taken by `b`, is off by
1 to 4 % in the row after a jump, and where a second event at a fixed time ends that step the error stays in the run
(`reference/rate.py`: 5.4e-2 at T/50, 1.4e-2 at T/200). So in such a step the end moves by the rate the circuit has there:

- three back-substitutions with the matrix of the last stage, already factored, `c0` its weight of the present charge:
  `(c0·C + G)·r1 = c0·i − F_t`, `(c0·C + G)·r2 = c0·C·r1 − F_t`, the same from `r2` to `r3`, and **`ẋ = 3·r1 − 3·r2 + r3`**. Each `r_k` is
  the rate `k` widths `1/c0` later, and the combination is the line back to the point. It is of the order of the rest, and a mode the step does not
  resolve is damped as in backward Euler, which `i/C` alone is not;
- the solution's tangent is `a + ẋ·ḣ`, and so are the charges the next step starts from. The derivative a charge ends with (its current) is the
  computed one, `a + b·ḣ`, because it is a difference of the step's own rows (`SolvedTangent`).

In every other step `ẋ` is `b`, which is of second order there. Against the closed form, row after row (`reference/rate.py`):

| step | the row after the jump, by `b` | by `ẋ` | after a timer inside that step, by `b` | by `ẋ` |
| ---- | --- | --- | --- | --- |
| T/50 | 3.8e-2 | 8.9e-4 | 2.2e-2 to 5.4e-2 | 1.6e-3 to 3.1e-3 |
| T/200 | 9.9e-3 | 5.8e-5 | 5.9e-3 to 1.4e-2 | 1.0e-4 to 1.9e-4 |
| T/800 | 2.5e-3 | 3.7e-6 | 1.5e-3 to 3.6e-3 | 6.3e-6 to 1.2e-5 |

### Where a step ends

| The end is | `τ_{n+1}` |
| ---------- | --------- |
| a crossing of `e` | `−(∂e/∂x·S + ∂e/∂p + ∂e/∂c·s_c) / (∂e/∂x·ẋ + ∂e/∂t)`: §23.3 rule 2. `S = a − ẋ·τ_n` is the derivative at the fixed end, `a` taken with `ḣ = 0` |
| an `at` or `after` time | the derivative its commit was queued with (rules 3, 4d) |
| an event whose motion is missing | 0, as a fixed end. The owner gives the instant it causes `SampleTangents.time = Missing(cause)` and marks missing the unknowns the block rule names; the other blocks go on with numbers |
| the stop, a print breakpoint, a host action, a point of step control | 0 |

A step after an event has `ḣ = τ_{n+1} − τ_n` and takes the motion up whole; nothing is carried past it, so §23.3 4e holds to the letter.
A zero-width solve ends where it starts: `ḣ = 0` and `τ` stays.

What an instant reads: `time = τ` and `samples = D`. Where the point does not move that is `time = 0` and the fixed-time derivative. A printed row
gets the fixed-time derivative `D − ẋ·τ` always.

Several events at one instant share `τ` when one caused the other. Two causes with different `τ` would change order as `p`
moves: `E0808` (R4). Events of one cause apply in microstep order (GRD-07 AC 4), because the tangents of commits travel in the queue
with the commits.

### A reaction (rule 4)

At instant `(t*, n)` a reaction read `u` and committed a list. With `u̇` the moving derivative of all its real reads (`TIME`
moves by `τ`), it is called twice more, at `u ± δ·P·u̇`, `δ = 1e-6`, into a list of its own, and
`s = (commit₊ − commit₋) / (2·δ·P)` for each float leaf and for each `after` time. `P` is the **scale** of the param: `|p|`, and for `p = 0`,
which has no size, `max|v| / max|D_v|` over the node voltages of the last point, the change that would move the circuit by its own size (1 where nothing moves). This is `∂x/∂p + ẋ·dt*/dp`:
rule 4a in one number. ABI §8.5 makes a reaction a function of its reads that may be called again; the lists of these calls
never reach the queue, the observer or the log.

- **Error**: truncation `δ²·|x'''|/6` relative (1e-12 scale), rounding `ε/δ` = 2e-10. A scratch check on `sin(3x)·e^{px}`
  gives 5e-10 at 1e-6 and 4e-8 at 1e-8. Both are far below the contract's 1e-4.
- **Two commits due at one instant** whose due times have different derivatives: `Missing(OrderChanges)`, which is `E0808`.
- **The lists differ** (another statement, another count, another byte of a non-float leaf): called again at `δ/100`. If
  they agree there, that number is used. Otherwise the commits get `E0808` naming the reaction. The second try exists because
  a crossing's own expression is stationary along the motion and changes only at second order.
- **Definitions and real resolvers** (rule 4c) are differenced the same way, over the cone a tangent reaches.

### No gradient

`Missing` travels as a number does. A commit that reads a missing tangent through a nonzero difference is missing; a missing
carrier or event time makes missing every unknown of its **connected block** of the Jacobian, no other. Records outside
keep their numbers (GRD-10 AC 4).

- **`E0807`**: at a fired crossing, `|ė| <= |ë|·ttol`, `ë` from the slopes at the two last accepted points: `t*` lies within `ttol` of the
  extremum. For `e = ε − a(t − t0)²` this is `sqrt(ε/a) <= ttol` exactly, which is the test.
- **`E0808`, appears or disappears**: when the slope of a watched `e` changes sign between two accepted points, the vertex `e_ext` of
  the parabola through them is within reach if `|e_ext| <= |de/dp|·1e-6·P`.

### The operating point

`J·D = −(∂F/∂p + ∂F/∂c·s_c)`. Where no reaction wrote a real carrier, `AdjointSolver` gives each output by one transpose solve for all
params, as today. Otherwise the owner's rounds (solve, react, solve) are followed forward, round by round. A transient's first
point is differentiated forward always: every unknown is needed. A `UIC` start has `D` equal to the derivative of the
initial value, which is 0 for a number.

**A defect fixed on the way (GRD-17).** `ParamStampCollector` moves only the analog slot of the named param. MSL devices declare no
param partial, so a param read only through a param another instance derives from it gets no stamp and a derivative of 0.
No host reaches it today (read in the code, not run: T1 writes the failing case first). The param's tangent cone, which `DerivePlan` already orders, is walked first and every reader is seeded with the derived tangent.

---

## Why not the adjoint (R1)

The task that ordered this plan asked for the adjoint through the TR-BDF2 steps. The user's Q19 of 2026-12-10 decided the
opposite, and the numbers agree:

| | Forward (chosen) | Adjoint |
| - | --------------- | ------- |
| Cost | 1 factorization per stage, `k` back-substitutions | 1 backward pass per record field |
| Memory | `k × live state` | every accepted step: solution, charges, carriers, commits, and `J` or its factors |
| A run of 2.16 million steps (`examples/buck`, `steady_state`), 100 unknowns, 500 Jacobian entries | `k × ~10 KB` | about 2.16e6 × 2 stages × 600 × 8 B = **21 GB**, or checkpoints and a second forward run |
| Events | forward jumps in run order | the commits undone in reverse, which no engine here does |
| Rows `d(signal)/d(param)` | free | one pass per row |

It wins only for many params and one final number. MD-66 (a run keeps its last step, not its trajectory) would have to change first.

**Live state per param**: the unknowns; per derivative site two histories of charge and current; the live samples of each delay
and convolution, for `last_accepted` one real; one real per float leaf of a carrier; one per float leaf and one time per pending commit.

---

## What a device exports, and its cost (R2)

ABI 1.0 already allows it: §7.4 lets a partial be against any real byte the function reads, and §7.2 asks for "every one in a
sensitivity analysis". What is missing is that `piperine-plan` declares none against params, carriers and `TIME`.

- **The request is part of the build.** `GradientReads` names, per body, the params, real carriers and time whose partials are wanted.
  With a request every body of the design is read, one that no param reaches too: an event moves the time and
  what it commits for the whole circuit. It is empty without `gradients`, and then the plan, the generated source and the cache key are today's bytes.
- **The code is one more instance of the block.** `terms_block<R: RuntimeReal>` is generic, and `terms` already passes each real param as
  `RealDual::<N>::constant(r)`. For a wanted partial `terms` calls `terms_block::<RealDual<1>>` with that read seeded. The value path is
  untouched, so the run's bytes are too (GRD-11). Three reads change form in such a build only: a value that reads a
  requested param is not prepared (D20); a real carrier is an `R`; `cross` and the limits' inputs do the same.
- **Cost in compile time**: one more monomorphic instance, of width 1, whatever the number of params, and one call and one shape row per wanted
  read. No line of the block is printed twice. T36 measures it; the budget is 1.6 × the `rustc` time of the same design without `gradients`.
- **Rejected: a direction in the tangent pass of `piperine-ir`.** It prints a tangent statement beside each value statement, 2 to 3 times the slice
  (`growth-diagnosis.md`). The pass is still what this feature stands on: it makes each `ddx` linear ordinary code, which the dual then
  differentiates again. Without that branch a SPICE model does not reach `rustc` at all.
- **A device with no declared param partial** (hand-written, foreign) is differenced at the accepted values, as `SensitivityEngine::StampPerturbation` does
  today, and the engine is reported.

---

## Owners

| Step | Owner type | File |
| ---- | ---------- | ---- |
| Which params have a gradient | `GradientReach` | `crates/piperine-plan/src/gradient.rs` (new) |
| What a build must differentiate | `GradientReads` | the same |
| Partials in the plan | `FunctionPlan` | `crates/piperine-plan/src/plan.rs` |
| Partials in Rust | `ReadTangent` | `crates/piperine-transpile/src/print/analog/read_tangent.rs` (new) |
| A stage's tangent | `StageTangent` | `crates/piperine-analog-solver/src/device/tangent.rs` (new) |
| Histories' tangents | `HistoryTangents` | `crates/piperine-analog-solver/src/device/history_tangent.rs` (new) |
| A crossing's slope and motion | `CrossingMotion` | `crates/piperine-analog-solver/src/device/crossing_motion.rs` (new) |
| Carriers' and commits' tangents | `CarrierTangents` | `crates/piperine-digital-solver/src/tangent.rs` (new) |
| A reaction's difference | `ReactionDifference` | `crates/piperine-digital-solver/src/tangent/reaction.rs` (new) |
| A run's sensitivities | `ForwardSensitivity` | `crates/piperine-solver/src/analyses/gradient.rs` (new) |
| Event times, order, what is missing | `EventMotion` | `crates/piperine-solver/src/protocol/transient/motion.rs` (new) |
| Request, result | `RunSpec`, `Gradients` | `crates/piperine-api/src/{request,gradients}.rs` |
| The search | `GradientSearch`, `LinearProgram` | `crates/piperine-api/src/batch/{gradient_search,linear_program}.rs` (new) |

The arrows hold: the two sub-solvers do not know each other. The owner carries tangents across the boundary with the values.

## The contract (phase 1)

A lane codes against these lines and nothing else. Doc comments are left out here and are required in the code.

```rust
// piperine-plan, src/gradient.rs
pub enum GradientObstacle { Selects, DiscreteOnly, Structural, NotFloat, Foreign }
pub struct GradientReach { /* per instance and param */ }
impl GradientReach {
    pub fn of(ir: &Ir) -> GradientReach;
    pub fn param(&self, instance: InstanceId, param: u32) -> Result<(), GradientObstacle>;
}
#[derive(Default)] pub struct GradientReads { /* per body */ }
impl GradientReads {
    pub fn of(ir: &Ir, params: &[(InstanceId, u32)]) -> GradientReads;   // closed over derived params; the carriers and the time every body reads
    pub fn body(&self, body: BodyId) -> BodyGradientReads;               // empty for every body only with the empty request
    pub fn is_empty(&self) -> bool;
}
#[derive(Clone, Default)] pub struct BodyGradientReads { pub params: BTreeSet<u32>, pub carriers: BTreeSet<u32>, pub time: bool }   // is_empty()

// piperine-transpile, src/transpiler.rs
impl Transpiler { pub fn differentiated(ir: Arc<Ir>, reads: GradientReads) -> Result<Transpiler, TranspileError>; }   // `new` passes the empty set
impl Transpiler { pub fn gradient_reads(&self) -> &GradientReads; }

// piperine-analog-solver, src/device/tangent.rs
#[derive(Clone, Copy)] pub struct StepMotion { pub start: f64, pub end: f64 }  // dt/dp of the ends
pub struct LeafTangent { pub byte: u32, pub value: f64 }                                               // the f64 at a byte of a value (ABI §7.4)
pub struct ReadTangents<'a> { pub slots: &'a [Vec<LeafTangent>], pub scale: f64 }                      // by discrete slot, params and carriers alike
pub struct SolvedTangent<'a> { pub computed: &'a [f64], pub kept: &'a [f64] }                          // the currents; the state
pub struct StageTangent<'a> { pub stage: DdtStage, pub solution: &'a [f64], pub ambient: SolveEnvironment, pub motion: StepMotion, pub reads: ReadTangents<'a> }
pub struct PointTangent<'a> { pub solution: &'a [f64], pub ambient: SolveEnvironment, pub time: f64, pub reads: ReadTangents<'a> }
pub enum ObservedValue<'a> { Flow { instance: &'a str, term: &'a str }, Variable { instance: &'a str, name: &'a str, byte: u32 } }
impl Assembly {
    // each is called where the solve stood: before `push_stage` or `accept` of the same point
    pub fn stage_tangent(&mut self, at: &StageTangent<'_>, history: &HistoryTangents, right_side: &mut [f64]) -> Result<SensitivityEngine, AnalogError>;
    pub fn keep_stage_tangent(&mut self, at: &StageTangent<'_>, unknowns: &SolvedTangent<'_>, history: &mut HistoryTangents) -> Result<(), AnalogError>;
    pub fn rate_right_side(&mut self, at: &StageTangent<'_>, before: Option<&[f64]>, right_side: &mut [f64]) -> Result<(), AnalogError>;
    pub fn keep_accepted_tangent(&mut self, at: &PointTangent<'_>, unknowns: &[f64], history: &mut HistoryTangents) -> Result<(), AnalogError>;
    pub fn start_tangent(&mut self, at: &PointTangent<'_>, unknowns: &[f64]) -> Result<HistoryTangents, AnalogError>;
    pub fn equilibrium_tangent(&mut self, at: &PointTangent<'_>, right_side: &mut [f64]) -> Result<SensitivityEngine, AnalogError>;
    pub fn observed_tangent(&mut self, observed: ObservedValue<'_>, at: &PointTangent<'_>, unknowns: &[f64], history: &HistoryTangents) -> Result<f64, AnalogError>;
    pub fn equations_reached(&self, unknowns: &[bool], slots: &[u32]) -> Result<Vec<usize>, AnalogError>;   // `unknowns`: one entry each
}
#[derive(Clone)] pub struct HistoryTangents { /* derivative, delay, convolution, last-accepted; one direction */ }
impl HistoryTangents { pub fn still(assembly: &Assembly) -> HistoryTangents; pub fn is_still(&self) -> bool; }
pub enum SensitivityEngine { .. }  // moves here from piperine-solver, which re-exports it

// piperine-analog-solver, src/device/crossing_motion.rs
pub struct CrossingSlope { pub time: f64, pub slope: f64 }
pub struct CrossingMotion { pub watch: (usize, usize), pub slope: f64, pub curvature: f64, pub value: f64, pub fixed: f64 }
impl CrossingMotion {
    pub fn time_tangent(&self) -> f64;                       // -fixed / slope
    pub fn grazes(&self, ttol: f64) -> bool;
    pub fn extremum_within(&self, param_change: f64) -> bool;
}
impl Assembly { pub fn crossing_motion(&mut self, watch: (usize, usize), at: &PointTangent<'_>, fixed: &[f64], rate: &[f64], before: Option<CrossingSlope>) -> Result<CrossingMotion, AnalogError>; }

// piperine-digital-solver, src/tangent.rs
pub enum TangentCause { Given(u32), CommitsChange { instance: u32, reaction: u32 }, OrderChanges { instance: u32, reaction: u32 } }   // `Given`: the index the owner gave a cause of its own
#[derive(Clone, Copy, PartialEq)] pub enum Tangent { Known(f64), Missing(TangentCause) }
pub struct TangentSeed { pub net: DigitalNetId, pub leaf: u32, pub value: f64 }         // `leaf`: a byte of the value, here and below
pub struct ParamSeeds { pub nets: Vec<TangentSeed> }                                    // the param's net by 1, and those of the params derived from it
pub struct SampleTangents { pub scales: Vec<f64>, pub time: Vec<Tangent>, pub samples: Vec<Vec<Tangent>> }    // by param; by param; by param and sample
pub struct CarrierTangents { /* per param, per float leaf; the pending commits' beside the queue */ }
impl CarrierTangents {
    pub fn new(params: &[ParamSeeds]) -> CarrierTangents;
    pub fn params(&self) -> usize;
    pub fn give_samples(&mut self, samples: SampleTangents);     // before each `run_instant`
    pub fn samples(&self) -> &SampleTangents;
    pub fn carrier(&self, param: usize, net: DigitalNetId, leaf: u32) -> Tangent;
    pub fn due(&self, param: usize) -> Option<Tangent>;      // dt/dp of the earliest commit
    pub fn records(&mut self) -> std::vec::Drain<'_, RecordTangent>;
}
pub struct RecordPlace { pub instance: u32, pub reaction: u32, pub statement: u32, pub made: Instant, pub earlier: u32 }
pub struct RecordTangent { pub record: RecordPlace, pub param: usize, pub leaf: u32, pub value: Tangent }
impl EngineDigital {
    pub fn carry_tangents(&mut self, tangents: CarrierTangents) -> Result<(), DigitalError>;   // refuses an `IRREVERSIBLE` reaction by name
    pub fn tangents(&self) -> Option<&CarrierTangents>;
    pub fn tangents_mut(&mut self) -> Option<&mut CarrierTangents>;
    pub fn drop_tangents(&mut self);
}

// piperine-solver, src/analyses/gradient.rs
pub struct ParamTangent { pub label: String, pub param: String, pub leaf: u32, pub value: f64 }
pub struct GradientParam { pub name: String, pub value: f64, pub moves: Vec<ParamTangent> }        // itself by 1, and each param derived from it
pub enum ObservedReal { Flow(FlowTerm), Variable { instance: String, name: String, leaf: u32 }, Net { net: NetId, leaf: u32 } }
pub struct GradientRequest { pub params: Vec<GradientParam>, pub observed: Vec<ObservedReal> }
pub struct ForwardSensitivity { /* .. */ }
impl ForwardSensitivity {
    pub fn new(request: GradientRequest) -> Result<ForwardSensitivity>;      // fails by name until T19
    pub fn request(&self) -> &GradientRequest;
    pub fn point(&self) -> &GradientView;
}
impl DcSolver<'_> { pub fn with_gradients(self, request: GradientRequest) -> Result<Self>; pub fn gradients(&self) -> Option<&GradientView>; }
// TransientAnalysisOptions { gradients: Option<GradientRequest> }, with_gradients(request)

// piperine-solver, src/protocol/gradient.rs, src/protocol/{step,sink}.rs
pub enum MissingGradient { Grazing { cross: String, time: f64 }, EventAppears { event: String } }
pub struct GradientView { /* .. */ }                                          // every derivative at the point's fixed time; None: not carried
impl GradientView {
    pub fn new(unknowns: Vec<Vec<Result<f64, u32>>>, observed: Vec<Vec<Result<f64, u32>>>, missing: Vec<MissingGradient>) -> GradientView;
    pub fn unknown(&self, param: usize, index: usize) -> Option<Result<f64, &MissingGradient>>;
    pub fn observed(&self, param: usize, position: usize) -> Option<Result<f64, &MissingGradient>>;   // position in the request's list
}
pub struct RecordGradient<'a> { pub param: usize, pub leaf: u32, pub value: Result<f64, &'a MissingGradient> }
impl StepView<'_> { pub fn gradients(&self) -> Option<&GradientView>; }
pub trait Sink { fn record_gradient(&mut self, _record: &SideObservation, _gradient: RecordGradient<'_>) {} /* the rest as today */ }

// piperine-solver, src/protocol/transient/motion.rs
pub(crate) enum MovedEnd<'a> { Event(&'a [Result<f64, u32>]), Fixed }   // a missing motion ends the step as a fixed time
pub(crate) struct EventMotion { /* dt/dp of the last accepted point, by param */ }
impl EventMotion {
    pub(crate) fn still(params: usize) -> EventMotion;
    pub(crate) fn after(&self, end: MovedEnd<'_>) -> EventMotion;
    pub(crate) fn times(&self) -> &[f64];
    pub(crate) fn at_fixed_time(&self, param: usize, moving: f64, rate: f64) -> f64;
}

// piperine-api, src/gradients.rs and src/request.rs (the approved API, B5)
pub struct Gradients { pub entries: Vec<GradientEntry>, pub signal_columns: Vec<String> }
pub struct GradientEntry { pub stream: String, pub instance: String, pub time: Option<f64>, pub point: Option<SweptPoint>, pub field: String, pub param: String, pub value: Result<f64, NoGradient> }   // stamp(), as Record's
pub enum NoGradient { Grazing { cross: String, time: f64 }, EventAppears { event: String }, NotCarried { what: String } }
pub enum GradientAvailability { Available, None(NoGradientReason) }
impl NoGradient { pub fn code(&self) -> &'static str; }                          // E0807, E0808, P0010; From<&MissingGradient>
pub enum NoGradientReason { Selects, DiscreteOnly, Structural, NotFloat, Excluded, Foreign }    // GradientAvailability: From<Result<(), GradientObstacle>>
// RunSpec { gradients: Vec<String>, exclude_gradients: Vec<String> }, ParamInfo { gradient }, RunOutcome { gradients: Option<Gradients> }
// DesignStructure { gradients: Vec<String> }: another set is another build; `gradients` is a key of op, dc and transient alone (P0010)
impl Gradients { pub(crate) fn refuse(spec: &RunSpec) -> Result<(), Failure>; }  // P0010 until T24, which removes it

// piperine-api, src/batch/linear_program.rs and src/batch/gradient_search.rs
pub(crate) struct LinearProgram { pub objective: Vec<f64>, pub rows: Vec<(Vec<f64>, f64)>, pub low: Vec<f64>, pub high: Vec<f64> }  // max c·x, a·x <= b
impl LinearProgram { pub(crate) fn solve(&self) -> Option<Vec<f64>>; }       // None: infeasible; written by T26
pub(crate) struct Slopes { pub rank: CandidateRank, pub objectives: Vec<(f64, Vec<f64>)>, pub constraints: Vec<(f64, Vec<f64>)> }
pub(crate) type SlopeJudge<'j> = dyn FnMut(&[f64]) -> Result<Result<Slopes, NoGradient>, Failure> + 'j;
pub(crate) struct GradientSearch { pub combine: Combine, pub limits: Vec<WhereBox>, pub max_iterations: u32 }
impl GradientSearch { pub(crate) fn run(&self, start: &[f64], judge: &mut SlopeJudge<'_>) -> Result<SearchEnd, Failure>; }
```

### What the contract changed in this design

Written while the contract was read against the tree of the day. **PARA REVISAO**: each line is a choice of the contract lane.

| # | Changed | Why |
| - | ------- | --- |
| D1 | the reason in `piperine-plan` is `GradientObstacle`; `NoGradientReason` is the type of `piperine-api` alone | a guard refuses one type name in two crates, and the name of the API is the approved one |
| D2 | `ReadTangents` is one table by discrete slot, of reals named by their byte; a leaf is a byte everywhere, on both sides | the slots of params and carriers are one space, a composite value holds several reals, and ABI §7.4 names a partial by its byte |
| D3 | `StageTangent` and `PointTangent` carry the solution and the environment, and the stage is walked again: `ForwardSensitivity` sets the assembly aside (`AnalysisMark`, of `host-iii`), puts back the mark from before the step, assembles, differentiates and pushes each stage, and puts the assembly back | after an acceptance the rings of charges have moved: the trapezoidal stage reads a row the ring no longer has |
| D4 | new: `keep_accepted_tangent`, `start_tangent`, `HistoryTangents::still` | delays, convolutions and `last_accepted` record at an acceptance, not at a stage; a run starts from tangents; the time direction starts from none |
| D5 | new: `observed_tangent`; the request lists the flows, variables and nets the host prints (`ObservedReal`), and `GradientView::observed` gives them by position | `i(r1)`, an operating-point variable and a net are printed and none is an unknown; what no one prints is not computed; the view is plain numbers, because the protocol may name no item of a sub-solver |
| D6 | new: `equations_reached` (at first `equations_reading`, of slots alone) | the owner has to know which equations a missing carrier reaches |
| D7 | `crossing_motion` takes the point and the slope before it (`CrossingSlope`); in a circuit with a watch the time direction is solved in every step | a curvature takes two slopes, and `E0808` is judged at every accepted point |
| D8 | `SampleTangents` is a value the owner gives before each instant, not a trait; the cause of a missing tangent travels in it (`TangentCause`), and `DigitalCause` is gone | nothing carried the trait to an instant, and a trait with one implementor needs a reason to exist |
| D9 | `carry_tangents(&mut self)` with a result, and `drop_tangents`, in place of `with_tangents(self)` | an `IRREVERSIBLE` reaction is refused there, and the engine lives inside a bound circuit |
| D10 | `CarrierTangents::new` takes `ParamSeeds`: the nets that move with each param, derived params included | the sub-solver, and the owner too, know nothing of `DerivePlan` |
| D11 | a record is named by its place (`RecordPlace`), not by a count; `Sink::record_gradient` is given the record, right after `observe` of it | a sink reads some streams only, so two counts of the same run differ |
| D12 | `GradientParam` gives each param's name, value and every real that moves with it (`moves`); `ParamRequest` stays as it is | only the host knows how params derive (`DerivePlan`); this is also what repairs GRD-17, one table for the param and what follows from it |
| D13 | the three points of entry take the request differently: `DcSolver::with_gradients` for `op` and each point of `dc`, `TransientAnalysisOptions::gradients` for a transient, a live one too | those are the places each already takes its options |
| D14 | `StepView::gradients` and the readers return `None` for what a run was not asked to carry | the host reports it by name; it is never read as 0 |
| D15 | `NoGradientReason` gains `Foreign` (**a user of the API sees it**) | the metadata lists every param, and none of the five approved reasons is true of a param of a foreign instance |
| D16 | `gradients` joins the keys that belong to an analysis: `op`, `dc` and `transient` read it, the seven others refuse it with `P0010` as they refuse any foreign key; `exclude_gradients` is taken by all | the rule exists already in `request/rules.rs`; T24 needs no refusal of its own |
| D17 | `GradientSearch` holds `limits: Vec<WhereBox>`, not `bounded: Vec<bool>` | it is what the simplex search holds, and it clips |
| D18 | the fixtures are a package of their own, `tests/e2e/gradients/` (`Piperine.toml`, one run per design), not files of `tests/e2e/integrated/` | the tests of `integrated` pin its six runs and its files exactly, and run them all in one batch |
| D19 | no fixture sets the key `gradients` in its run table: a test gives it as an override | the same design is run with and without it, and an override cannot take a key away |
| D20 | the values computed from params alone (`PreparedValues`, in the trunk since the plan): in a build with gradients **every param in `BodyGradientReads.params`, derived ones included, is not constant** for `PreparedValues`, so what reads it stays in the block, and every other value is prepared as before. The plan refuses by name a prepared function that reads one of them. `PreparedValues` replaces `param_only.rs`, which is gone | `terms` reads such values from the pin `prepared:values`. A partial against the param with that pin held (ABI §7.4) would leave out most of a transistor's derivative; one that moved the pin along would not be exact by the same clause; one call per prepared real would be hundreds of calls. The price is that Newton computes those values again in a run with gradients: T36 measures it. The pin is raw bytes and ends a tangent in silence, so the leak is stopped where it would be made, in the plan, and the digital side needs no pin it knows by name |
| D21 | the run's values stay the same bit for bit (GRD-11) only if a value prepared and the same value in the block are the same bits | `named_values` and `params_once` hold that for the trunk; T35 compares the ten fixtures with and without a request |
| D22 | the difference of an undeclared partial is made by the analog solver: it calls the function at `u ± δ·P·u̇`, moving only the `f64` leaves `ReadTangents` names, and the time. Definitions are carried once, by the digital side. `definitions_at` stays with `ParamStampCollector` (the adjoint) and is never used beside `ReadTangents` | the analog side cannot see the engine, and a definition that follows from the param is a carrier already: both together count it twice. A read that moves with no declared partial is differenced so or is an error that names it, never skipped |
| D23 | only an `f64` leaf carries a tangent. A tangent that reaches an `f16`, `f32` or `f128` carrier is refused by name, and so is a wanted read that reaches a written value through a cast to one of them inside a block (**a user of the API sees it**). A cast to an integer, a logic value or a condition is a true 0 | `LeafTangent` and `TangentSeed` name an `f64` by its byte (ABI §7.4), and a cast to another float leaves the dual |
| D24 | a run in pieces: `SolverParts` and `ProtocolParts` keep the state of the gradients over a pause (lane D). `set` or `replace` of a param, and a force, in a run with gradients are refused by name with `P0010`, and so is `analyze_here` with a request (lane E) (**a user of the API sees it**) | `host-iii` came after the plan. A param with two values in one run has no single derivative, and a force cuts what it holds from the params; neither is in the spec |
| D25 | a run with gradients says why it is not fused by a reason of its own, `FusionOff::Gradients` (lane E, `fusion.rs`) (**a user of the API sees it**) | `Asked` would say the host asked for no fusion, which it did not |
| D26 | a request with `exclude_gradients` alone is refused too until T24 | nothing reads the key yet |
| D27 | a point never carries a motion past the step after its event: `Controlled { backward_euler }` and the carried `τ` are gone, and a step that holds a backward-Euler stage moves its end by `ẋ` ("The rate of a solution") | the row after a jump was 1 to 4 % off without a word, and an event at a fixed time inside that step left the error in the run. The carried `τ` answered the first case for later rows only, and was wrong where a jump at a fixed time followed |
| D28 | `EventMotion` holds numbers; a missing motion ends its step as a fixed end | an `Err` there reached every unknown of every block (GRD-10 AC 4) |
| D29 | the scale of a difference is the owner's (`SampleTangents.scales`, `ReadTangents.scale`), not the param's value | a capacitance of 0 would move by 1 uF. A step from the relative moves of the reads, as the review proposes, takes its size from whichever read is near 0, and a sample at a crossing is; the largest voltage over its largest derivative has no such read |
| D30 | an operating-point variable has no declared partial: the analog side differences its function along the point's tangent | no lane declared one |
| D31 | a real field whose derivative is not carried is `NoGradient::NotCarried { what }`, code `P0010` (**a user of the API sees it**): the float fields of a `trace`, which no reaction commits | an entry left out breaks the pairing below, and a 0 is a wrong value |
| D32 | **the order of `Gradients::entries` is a guarantee**: the records in the order the run gives them, then the real fields, then the key. The gradient search pairs the entries of `checks` with the run's records of `checks` by position; a count or an instance that differs is an error | a target written twice, or by two instances, has no other link between its margin and its slope. T25 owes the test |
| D33 | a nonzero entry of `GradientParam.moves` that is not in the reads of its body is an error by name before the run | the plan and the host compute one set in two ways |
| D34 | R7: an infeasible place minimizes the **sum** of what is missed, not the largest | the rank of a candidate is the sum; a step that lowers the largest can raise the sum and would be refused for ever (lane F) |
| D35 | R7: each constraint keeps a reserve learnt from its last miss, which falls with the square of the region, and the linear program stays `1e-9` of a coordinate inside | with plain lines every step from the edge of a curved constraint lands outside, and the search claims a convergence it has not reached (lane F) |
| D36 | `GradientEntry` has `time: Option<f64>` and `point: Option<SweptPoint>`, as `Record` has, and `stamp()` (**a user of the API sees it**) | a point of a `dc` sweep has no time; the entries of two points could not be told apart |
| D37 | the words of the metadata are the `Display` of `GradientAvailability`: `yes`, `selects`, `discrete only`, `structural`, `not f64`, `excluded`, `foreign`; the command line and Python give the same text (**a user of the API sees it**) | one rule, in the API |
| D38 | a batch (`sweeps`, `mc`, `optimize`) takes `gradients`: each point is a run with its own entries, in `PointResult.outcome.gradients`. The host prints or gives them per point, never drops them | a point is a run, and its outcome is there already |
| D39 | `release` is refused beside `force`. `drive` of a port is allowed: what the host gives is a constant, with derivative 0, at a time that does not move (**a user of the API sees it**) | a driven value reads no param; a force cuts what it holds from the params |
| D40 | `gradients` may name the param a `dc` run sweeps: the derivative at each point is that of a shift of the whole sweep, so a real carrier that keeps its value from an earlier point keeps its tangent too (**a user of the API sees it**) | it is what the difference of two whole runs gives, and the points of one sweep continue each other (§16.1) |
| D41 | the columns: `d(<signal>)/d(<param>)`, full paths, in a `dc` and a `transient` table; in an `op` table, whose rows are the signals, `d(value)/d(<param>)`, one for each param (**a user of the API sees it**) | an `op` table has one row for each signal and a column `value` |
| D42 | `cross` and `event` of a missing gradient start with the path of the instance whose body holds the crossing or the reaction; what follows is no guarantee | the solver knows a watch by its instance, and by a number there |
| D43 | new: `FaerSparseLinearSystem::factor` and `FactoredMatrix`, `Assembly::crossings` (`CrossingPlace`) | one factorization serves every param, the time direction and the rounds of a rate; the owner asks every watch at every accepted point |
| D44 | new: `CarrierTangents::handed` and `passed` | the analog side holds a settle commit before it lands and a passing value for one solve: the net's own tangent is not that of either |
| D45 | new: `EngineDigital::lose_writes`. A crossing that does not fire and whose vertex is within reach takes the derivative of all that its reactions would write, until the next commit; one that fires within reach of its vertex has a time with no derivative | no commit carries a `Missing` where no reaction ran, and a record that holds such a carrier would be a silent 0 (found by lane I) |
| D46 | `TangentCause::OutputChanges` is of lane C and reads as `EventAppears` | a definition or a `resolve` can change a value that is not real |
| D47 | a transient that goes on from a captured step (`pss`, a re-entry), and one with a scheduled `set` of a param, are refused with a request | the captured step holds no tangent, and a param with two values has no one derivative |
| D48 | new: `Assembly::crossing_reads` and `observed_reads` | what is missing is told from the reads of a function: a mask of numbers is 0 where a partial is 0, where two unknowns cancel, and for the current of a charge (found by lane B) |
| D49 | new: `HistoryTangents::add_scaled` | every quantity of a step is linear in the length of the step, so a step whose end moves needs no second walk |
| D50 | new: `CarrierTangents::reseed` | at a point of `dc` a derived param moves by another number than at the point before, and the carriers go on |
| D51 | **replaced by D58 and D59**: a cast is no reason to refuse a run. It read: with a request, the planner refuses before the run (`P0010`, naming the read and the value written) every cast to `f16`, `f32` or `f128` on the way from what may move (a probe, the time, a carrier with an `f64`, an element of an array, `others()`, a param of the request) to a value the design writes (**a user of the API sees it**: a cast that nothing moves in that run is refused too). An empty request refuses nothing | the ABI holds an `f16` as `U16` and an `f128` as two `U64`, so the digital side cannot tell them from integers, and a difference of a rounded value is 0 or the step of the rounding |
| D52 | PARA REVISAO: every refusal of a derivative begins its text with `P0010: ` (the planner's is `TranspileError::WithoutGradient`), and an "internal error" has no code | the host reads the code of a solver's fault at the head of its text, as for the run codes |
| D53 | `equations_reached` takes marked unknowns as well as slots, and the owner closes over it and over the blocks of the matrix | the matrix has no entry for a value a term keeps for a later solve (the argument of a delay or a convolution, a last accepted value): a missing derivative at the input of a delay line did not reach its output |
| D54 | PARA REVISAO: a crossing that grazes its level, or does so for a small move of a param, has no derivative with respect to the params that may move it, and one of 0 with respect to the others. Whether a param may move it is told from the reads: the crossed expression reads a discrete value that moved with the param, or an unknown one reaches (**a user of the API sees it**) | the graze makes nothing uncertain for a param that leaves the expression as it is: the crossing stays at its time. A derivative of 0 at the graze is no proof of that, since a param that moves the curvature alone has it there; so a param that reaches the expression and happens not to move it is refused too |
| D55 | PARA REVISAO: the first step after a jump, and the first of a run, is looked at as a whole. The crossed expression is followed along the cubic through its values and slopes at the two stages, each value corrected by what its first-order solve left out. One that stays further from its level than it moves in the step is done with. For any other the step is solved twice more just after its start, at two widths of which one is twice the other: what goes on moves in proportion to the width, so the two give the value at the start itself (T35: one solve alone took the 1e-11 V a current moves by in its width for a jump). That gives a fifth value and tells whether the expression jumped there. Its extrema are then solved for on the quartic. The start is a turn where the value jumped, or where its slope turns round; an expression that goes on through its level, as at every crossing whose own reaction the step reads, is a crossing and no turn. A turn that a change of the param by 1e-6 takes across the level, by the derivative at the turn itself, is `E0808` (`EventAppears`). So is one nearer the level than the error of the interpolant, and a passage of the level the ends of the step do not show, where one of them is under the level, with a text that says it cannot be told (`EventUndecided`, new). Only params that may move the crossing lose the derivative (**a user of the API sees it**). The error is an estimate and no bound: how far the cubic and the quartic lie apart, with the correction of the stages. What neither holds is in no estimate: a wave that turns and turns back between two stages, which the run's values do not show either, and a ringing far faster than the step. Between two ends over the level the run sees no crossing, so a value its own reaction throws back under the level, and that is over it again at the end, keeps its derivatives: they are of the run as computed. The watch of the same expression turned round has both ends under the level there and stays refused, for that is what a missed event looks like | the coordinator took back the limit written here before: a near miss just after a jump gave a silent 0. The review then found that a comparator lost its derivatives at its own crossing (D2) and that the bound was none (D3). In such a step alone, three more solves over a matrix already factored; where the first look leaves a doubt, as at each crossing, one solve of the circuit more |
| D60 | a real of a discrete value that had a derivative and has none now is told to the devices with the value 0 | a device that reads its previous value refuses the derivative, where the empty list gave a silent 0 (B2 of the review) |
| D67 | PARA REVISAO: `RoundedPlace::Probes` and `Time`. An instance whose `analog` code rounds a potential, a flow or the output of a site loses all it writes by a param once an unknown it reads may move with the param, or an instant of the run did; one that rounds the time, once an instant did. A crossing such an instance feeds has no derivative of its time by any param that moves it, and neither has one that comes nearer its level than it moves in a step without rising. All with `P0010` (**a user of the API sees it**). What such an instance does is told from its reads alone, whatever its partials say, for the losses of others too | the Jacobian has 0 at the cast, so `dx/dt` lacks that way as `dx/dp` does: a crossing time divided by such a slope would be a wrong number by a param that never touches the cast. Unknowns count by what may move them, not by a number, which can be 0 at one point |
| D69 | in the equations of an instance that rounds a probe, an entry of exactly 0 joins no blocks (`TangentLinear::rounding`) | the planner declares a partial against a read a cast rounds, so the matrix has an entry of 0 for it, which made one block of a divider and the source that follows it in single precision: the divider lost its own derivative |
| D59 | D23 stays inside `analog`: a value that moves and reaches a term, a crossing or a site through a cast to `f16`, `f32` or `f128` is refused with `P0010`, never given a slope and never 0. A requested param is refused before the run; a carrier, the time and a probe only where they move | `ddx` and the Jacobian have the derivative 0 there: a conversion out of `f64` is a rounding function (§14.2.3, Appendix H.2), and a float of another width carries no tangent (`TangentShape::carries`). A slope would contradict them, and their 0 is what §23.3 forbids to give silently |
| D61 | PARA REVISAO: the planner tells the run where a cast rounds (`RoundedCast`, `CastPlace`), by body, and the host makes them `RoundedRead`s by instance path (`DesignCasts`), with the instances it looked through (`GradientRequest::described`). `RoundedPlace` gains `Probes` and `Time`: in an `analog` body a potential, a flow, the output of a site, the time or the lag of a kernel, whichever moves (**a user of the API sees it**) | a flow and a site have no row of their own to compare, and a body rounds one potential of several so seldom that naming the row is not worth a second place. A lag is a difference of two times of the run, so it moves once any instant did |
| D68 | PARA REVISAO, limit: a reaction or a definition that reads a value with no derivative, one rounded through an `f16` or an `f32` included, loses all it writes by that param, however far the value is from what the code compares it with (C4 of the review). A PWM controller that sets its gate from `v(out)` and also checks an `f32` copy of it loses the gate | whether a move of the value would change a branch cannot be told from a value that does not say how it moves. To lift it the owner would have to say of a missing real that it is only rounded, and to which type |
| | **The question D59, D61 and D68 hung on is decided** (question 1, 2026-12-24, by delegation): a conversion between floats passes the slope (§14.2.3). D59 is lifted, and D67 with it but for the lag of a kernel: a tangent passes the cast in `analog`. D61 and D68 stand for what the run differences: digital code, a derived param, a kernel, an element of an array and `others()` | a difference of code that rounds to `f32` keeps about 2 digits at the step of `CentralDifference`, and none for an `f16` |
| D56 | the reasons of a run hold one entry for each event and diagnostic, a graze with the time of the first | a long run does not grow with the number of its grazes |
| D57 | `AdjointOptions::new` takes `AdjointParam`, which is `moving` with what derives from the param or `alone`; `ParamStampCollector::collect` takes the moves | the circuit cannot tell that a param derives from another, so whoever asks must say it: an optional field left empty gave a silent 0 |
| D58 | new: `GradientRequest::rounded` (`RoundedRead`, `RoundedPlace`), `MissingGradient::Rounded`, and on the digital side `RoundedSite`, `RoundedCall` and `CarrierTangents::with_rounded`. PARA REVISAO: a cast to `f16`, `f32` or `f128` on a way the run follows by a difference takes the derivative only of a param that moves what is read there, with `P0010` in the place of the number (**a user of the API sees it**) | a cast nothing moves costs no param its gradient (the coordinator, on D51). A marked pin of an `analog` body marks its net: every body that reads the net loses the derivative by that param |
| D62 | PARA REVISAO: `MissingGradient::NoDerivative` (`P0010`): what an `IRREVERSIBLE` reaction writes, a jump or a corner met by a difference, an `f32` written by a device whose code nobody described, a real in a variant. `E0807` and `E0808` stay for crossings and commits whose list changes (**a user of the API sees it**) | no event appears or vanishes there, so `E0808` would say what is not so |
| D63 | a partial is declared against a read only when no write of the function loses it; else the run differences the read | a read declared against one write counts as moving no other, which gave a 0 for the write that loses it |
| D64 | the derivative of a derived param is found by `CentralDifference` over the value of the param, and at 0, which says nothing of a scale, over ever shorter ones; a param derived through a cast is refused by what the code says | one rule for a jump and a corner in the three places; a difference reads an `f16` as a true 0 (E1 of the review) |
| D65 | PARA REVISAO: `Gradients::lost`, one line for each param by which nothing asked for has a derivative, which `run` and a batch print before the table of gradients (**a user of the command line sees it**) | a run of codes alone reads as a result |
| D66 | new: `GradientRequest::immediate` (`ImmediateSite`), the commits with no `after`, which the planner reads from the code (`ImmediateCommit`); of an instance whose code nobody described, none | no shape says whether a commit site may delay (ABI §5), and a net written after one that may still land stays in doubt to the end of the run |
| D70 | PARA REVISAO (T35): a float made from levels loses the derivative of what chose the levels too, not only of what they hold (`ReadFlow::levels_as`) | the elaborator puts an integer together from the levels of a float by one choice for each level, so `cast::<u64, f64>(cast::<f64, u64>(x))` read as a true 0; a float made from an integer that a comparison alone chose is refused with it, by name |
| D74 | PARA REVISAO (T35): the output of a `slew` that has left its input has no derivative by a param that moves the two (`E0807` or `E0808`, naming `cross:0` of the filter). While it follows, `gap` is 0 and stands on the level of `cross(gap)`; at the corner nothing tells whether that watch touches it, and what its reaction would write is lost (`lose_writes`). The guard `mode != Track` makes the event write nothing, which only a call of the reaction would show | to give the number, `r (T - t1)` and what `t1` moves, either the solver calls a reaction for an event that did not fire and keeps none of its writes, or `slew` waits for the catch-up only while it limits. Both change more than this task: the first the protocol, the second the standard library. A test pins the refusal |
| D73 | PARA REVISAO (T35): a moving real inside an `Option` a carrier holds is refused by name (`P0010`), as in any other `enum`; what reads it had the derivative 0 (**a user of the API sees it**) | rule 4g of §23.3 says that an `Option` carrier has no sensitivity and does not say what its reader gets; the list of what is refused has "a real that moves inside a variant of an `enum`", and a value of any type but a real "has none", never 0. The payload of a record field keeps its derivative |
| D72 | PARA REVISAO (T35): a step retaken on what a crossing at its end changes (part V, 15.2.4) is differentiated with the edge at its own place in the step (`PassedEdge`, `pass_to_the_end`): the states move at the start by the rate they had there before the edge, and by the part of the shift between an edge at the start and one at the end that its place is; the step after it starts from the fixed time (`stand_still`). What is left is of the second order in the step, is estimated by charge, and is refused with `E0808` over 1e-4 of the derivative. A crossing only the retaken solution makes is one more cause of the instant: a param that moves it away is `E0808` | the retaken step holds the new values from its start on, so its plain derivative gives the second edge the motion of the first: half a derivative, or a silent 0. The rate at the end of the step instead of the start leaves an error of `L1/L2` times the step over the time constant, which has no bound; so does a next step whose start moves, by its truncation error |
| D71 | PARA REVISAO (T35): a crossing in a step that reads a jump is not located, and its event is at the end of the step. The circuit is solved again up to the crossing itself, in one to four first-order parts from the start of the step (`RiseMotions`), each solve gives `-(de/dp)/(de/dt)` at its own crossing, and the derivative is their extrapolation. `E0807` within `ttol` of an extremum there; `E0808` where one of three measures, taken of the derivative and of the slope, is too large: what the extrapolation of the first three changes by without the first (1e-4), the third power of what first order leaves out (1e-4), and what the fourth solve moves it by (1e-5). The 1e-4 is an estimate, not a bound: the stiff case of the verifier (`stiffp.py`) is 3.5e-4 off with `--abstol 1`, unrefused, and 2.4e-5 at the default tolerances | the slope at the end is that of another place; an interpolant through the stages has places where its own estimate is 0 and its error is not (2e-3 in silence), whatever is added to it. At the crossing itself nothing is interpolated, so an expression of the time and the params alone is exact however long the step is |

The reading of T8 was made by the lane that wrote T2 to T7, not by another Opus as the task asks, and nothing was compiled. T35 is the first proof that these signatures build.

## The run

1. The session resolves `gradients`, refuses what has none (`E0809`) and builds with `GradientReads` and `FusionChoice::Members` (R6; MD-91 holds the values).
2. The solver converges, tests and accepts a step as today. **Then** `ForwardSensitivity` assembles each stage at its solution, factors it, and solves the params.
   It writes only its own state, so no value, step size or iteration count can move.
3. `DeviceMark` and `TransientCheckpoint` hold the tangents of the point. A retaken, revoked or zero-width step returns to them with the rest.
4. The instant runs; reactions are differenced as they commit; the owner hands the changed carriers' tangents to the analog side with `DeliveredChange`.
5. `StepView::gradients` gives rows; `Sink::record_gradient` gives records. Rows are kept, never steps.

## The search (R7)

In the box SMO's search uses, from the same start: linearize every objective and constraint; solve `max t` with `t <= f_i + g_i·d` for
`worst`, or `max Σ g_i·d` for `sum`, under `c_j + a_j·d >= 0` and `|d| <= Δ`; judge the point. Better by `CandidateRank`: move, and double `Δ` when the
gain was at least 0.75 of the predicted one. Otherwise halve `Δ`. An infeasible program minimizes the sum of what is missed (D34), and each constraint keeps a reserve (D35). It ends at `Δ < 1e-6`
(SMO's convergence size) or `max_iterations`. `Δ` starts at 0.25. The candidate count is one run each, gradients included.

## Oracles

A closed form first; nothing reads the implementation's derivative.

| Case | Closed form | Holds |
| ---- | ----------- | ----- |
| divider `r1 = 1k`, `r2 = 3k`, ratio | `−r2/(r1+r2)²` = −1.875e-4 | GRD-04, 05 |
| `sens_divider`, 10 V | `dv/dr1` = −1.875e-3, `dv/dr2` = 6.25e-4, `dv/dv1` = 0.75; and ngspice `.sens` | GRD-13 |
| `cmp_edge`: ramp of slope `k` against `vth` | `1/k` | GRD-07 AC 2 |
| RC to a threshold | `dt*/dR = t*/R` = 9.162907319e-7 at R = 1k, C = 1u, 0.6 of 1 V | GRD-07 |
| the same, the source dropping at `t*` | `dx(T)/dR = x(T)·T/(R²C)` = 4.060058497e-4 at T = 2 ms; without saltation it is 76 % off | GRD-07 AC 3 |
| RC sampled at a fixed `ts` | `−VS·(ts/(R²C))·exp(−ts/(RC))` | GRD-09 |
| RC sampled at the crossing | 0 for `R` (the sample is the threshold), 1 for `vth` | GRD-09: `∂x/∂p` and `ẋ·dt*/dp` cancel |
| `at(d)`, `after d` | `dt/dd = 1` | GRD-08 |
| `last_accepted(x)` of a ramp `k·t`, `max_step` fixed | `t_{n−1}` for `k` | GRD-16 |
| `e = ε − a(t−t0)²` | `E0807` iff `sqrt(ε/a) <= ttol` | GRD-10 |

**The finite difference**, where no closed form exists (`gradient_buck.msl`): `g(Δ)` and `g(Δ/2)`, `Δ = 1e-3·p`, whole runs on
a grid pinned by `max_step`. Its own error is at most `4/3·|g(Δ) − g(Δ/2)|` (truncation, order `Δ²`) `+ 2·reltol·|x|/Δ` (Newton) `+ tick·|ẋ|/Δ` (landing). A test first
asserts that this bound is below a tenth of `GRADIENT`; an oracle that is not good enough fails as an oracle, not as a gradient.

**`ToleranceContract::GRADIENT`: relative 1e-4, absolute 0.** The tangent and the closed form differ by the integration error, 7.5e-6 at T/200 and below 1e-4 at T/50. The tests
run at T/200 or finer, which leaves a factor of 13. Absolute 0, since no test compares a zero: where the answer is 0 by structure the test asserts exactly 0, and
the two sampled-at-the-crossing cases compare `s_vth` with 1 and `s_R·R` with 0 against the scale `VS` by `DC_VOLTAGE`.

## Risks

| Risk | What happens | Answer |
| ---- | ------------ | ------ |
| The contract phase runs no cargo | a signature that does not compile shows only at T35 | T8, an Opus reading of the contract against the tree; the merge lane may amend a signature and says so here |
| `sc-g-sites-wip` is not merged or changes the block | the printer lane has another base | T1 stops the feature if `terms_block` is no longer generic over `RuntimeReal` |
| `host-iii` edits the same protocol files | conflicts in `protocol/transient.rs` | never at once; the second rebases before its phase 1 |
| The step after a jump lands on another event | that backward-Euler step must absorb `ḣ`: first order in a short step | it is still the derivative of the computed run; T31 has the case, with the oracle on the run itself |
| Two more calls per reaction per param | a digital-heavy run slows | only reactions a tangent reaches are called; T36 measures |
| A one-sided slope at a corner (`abs`, `min`) | one of two derivatives | `RealDual`'s stated rule; the Book says so |
