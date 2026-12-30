# Appendix C. Implementation

This appendix is informative. It describes how the language is lowered to AIR v2 (C.1) and how the Piperine solver meets Part V (C.2).
A conforming implementation meets Parts I–VIII. It need not use AIR, nor the algorithms or numbers given here.

> **Resolution.** The design does not state the status of this appendix. It is informative, because Part V is defined as "what every simulator guarantees" and this appendix as how one implementation meets it.

Where the reference implementation does not yet meet a guarantee, the row says so and cites Appendix G.6, which lists only what `GAPS.md` lists.

## C.1 Lowering to AIR

Structure is resolved at elaboration. A call is a residual call, lowered as written, unless its signature has an elaboration-value type, and then it is specialised (C.1.1). AIR v2 therefore sees flat instances, core primitives, and the functions the program calls.

### C.1.1 What elaboration removes

| Language construct | Resolved by | Section |
| --- | --- | --- |
| bundles | expansion into their carriers | §7 |
| templates, aliases, binning functions | evaluation: a template is a module with some params bound (§8.4); an alias is a named template stored as written, its chain to its module a derived walk | §8.4, §8.6 |
| generics, const generics | one specialisation per tuple of type and const arguments (P3.3, third class); a length is the value an expression evaluates to at an instantiation | §8.1, §3.8 |
| generation `for` / `if` | unrolling over params and constants | §8.2 |
| operands, results, named expressions | a placement of a module with a result or an operand is an instance or is inlined into its placer, as C.1.2 says; its result is a named value that the placer may read any number of times, each read the same value (P5.4) | §8.2, §8.3 |
| functions and closures | the partial evaluator of P3: a call whose signature has an elaboration-value type is specialised once per tuple of its type and const arguments and the leaf sets of its elaboration-value arguments, and the specialisation is memoised and called; every other call is a residual call | §3, §3.9 |
| an explicit node (a signal-flow node whose one driver does not read it) | the substitution of its driver's expression at each read; one history for the node, kept as a term; no unknown | §6 rule 19 |

> **Note (informative).** An implementation may inline a call, an operand or an instance into its placer. Inlining is a choice of the plan, not a fact of the language: no rule of the specification depends on it, and a known value is never substituted outside a required evaluation (P3.3, P3.10).
| the standard library | it is ordinary source: lowered like user code | §22 |

### C.1.2 The lowering table

| Language | AIR v2 | Status |
| --- | --- | --- |
| param with `where` | param metadata, checked in `setup` | |
| live `set`, `on p.changed()` | `live` param, `on change` region | |
| `signal x: Bit<T> = v;` | digital state with `v`, or `Default::default()`, committed at `(0, 0)` | |
| a carrier whose nature implements `Resolve` | one state slot per drive and a combinational cell calling `resolve` | |
| `prev()` | one previous value per carrier, allocated on first commit | |
| node, `= v` | internal node; Newton's starting value, and a hold during a transient's operating point | |
| `=` defining a discrete carrier | a combinational cell, evaluated in topological order; a loop among resolved drives is one strongly connected component, relaxed from empty | |
| `=` with `after`, `<-` with `after` | a delayed commit in a transport queue per statement and level | |
| `let` and operands | an instance with its own path whose result is a named value the placer reads, fused into the code of its placer or not by the plan: the path, the params and the branches are kept in the metadata (§8.3). A body `let` an `analog` block reads twice or more whose value cannot fault, holds no site and reads no continuous value (a `let` of a chain, below, may read one, not a branch flow) is one `let` local at the top of the block; every other body `let` is inlined at each read, except that a value with no local of its own (a definition, a `ddt` state, a closure's body, an operating-point variable) binds in a block of its own each `let` of a chain: one whose value reads a `let`, cannot fault and is read twice or more by the `let`s of the body | |
| `analog for M` | `iter` region | |
| `+>` | `+=` contribution, split into resistive and reactive parts | |
| switch branch | a branch whose kind is chosen per solve | |
| the jump (§15.2) | no solve of its own: the transient step that reads the change | |
| `limit(a, f, seed)` | limited probe with previous-iteration state, seed and RHS correction; a user `f` is a closure that the evaluator specialises | |
| reaction, `<-` | sequential `on` region, commit | |
| `settle` | the region of that name; its commits are queued for microstep 0 of the next accepted time point (§15) | |
| `at`, `cross` | scheduled and located events | |
| event times as integer ticks (§15) | integer time in the event queue | |
| `bound_step` | step-control operation | |
| `emit` | stream emit | |
| `extern "osdi" module` | foreign (OSDI) instance | |
| `extern "cosim" module` | a digital region that calls the foreign step function | |

A row carries a status only when `GAPS.md` lists the refusal. Five of the six rows that said "gap (G.6)" run, and each is held by a test: `Tran` on nets of a `Resolve<Driven>` nature by `source_carriers` of `piperine-parity` (the resolved drives); a switch branch by the `switch` target of `source_behavior` (`a_switch_changes_kind_at_the_step_after_the_instant`); a `limit` with a user `f` by the `source_behavior` target of `piperine-parity` (`the_limexp_diode_series_twin_agrees_with_ngspice`, whose `limexp` is a `limit` over a closure `f`, run against ngspice); a landing that is located again by `source_execution`'s `landings` target (`a_crossing_whose_landing_does_not_cross_is_located_again_and_fires`); event times as integer ticks by `buck_closed_loop`, which counts them. The sixth, `let` and operands, runs for every placement: its path, params and branches are kept whatever the plan fuses (`piperine-plan`'s `circuit` target, `sm11_ac2_keep_path_branch_currents_instance_value_input`, and the `elab_structure` target of `piperine-language`, `call03_ac1_m_conns_block_written_statement_bound_let`).

Notes on single rows:

1. **Resolved carriers.** The drives are passed to `resolve` in instance-path order (§4 rule 2). The cell is re-evaluated in the microstep any drive changes (§5.2).
2. **Transport queue.** The queue is per statement and per level, because a commit removes only pending commits of the same statement to that level (§12.1.4).
3. **Contributions.** The reactive part of a contribution is what lies under `ddt`. Its argument is a state of the jump rule (§15.2.1).
4. **Switch branches.** When the selector depends on params only, the kind is fixed at elaboration and a zero-potential branch merges its nodes (§11 rule 3). Otherwise the branch keeps its flow as an unknown of the solve and the kind is chosen per solve.
5. **`settle` commits.** The solver reads them before it takes the step, so the solve that arrives at the next time point already uses them (§15).
6. **Records.** An `emit` record travels as a commit to a quiet pin: it is delivered stamped with the instant it was made and adds no microstep (§19 rule 1).
7. **Explicit nodes.** An explicit node (§6 rule 19) that a port of an instance compiled apart reads gets an unknown from the plan: the meaning is the same and the choice is the plan's, as fusion is, and a `ddx` through the node differentiates the value contributed to it (§14.2.3). So does one that the lowering cannot replace where it is read: read through a child (`c.q`), named as a value (a handle, the node of a `ddx`), given an initial value, contributed below the top level of its `analog` block (an element of an array of signals may be contributed in a `for` over a range there, one element in each iteration, unless a `break`, a `continue` or a `return` leaves the loop) or by an expression that places a module, a `limit` or a source, or contributed over a `let` of its block and read before the contribution or outside that block. The elements of an array of signals are judged one by one, at the indexes the unrolled loops give them; an array one of whose indexes does not fold where the nodes are chosen (the variable of a generation `for`), or whose name is given whole to something that needs a node, keeps the unknowns of all its elements. The reactive term of `ddt(q)` is the term the expression of `q` would give under `ddt` written on it (the `TIME_DERIVATIVE` term of ABI §6).

## C.2 Reference implementation

How the Piperine solver meets Part V. Every number is a default; the host may change those that have a run key (the run keys of §23: `reltol`, `abstol`, `vntol`, `trtol`, `temp`, `resolution`, `maxrounds`, `maxmicro`, `max_steps`, `threads`, `ttol`, `dt_min`, and a transient request's `max_step`, `fast` and `fast_step`, which are run keys too; `z0` and `harmonics` are run keys of the `sp` analysis and of the Fourier table); the other numbers are fixed by the implementation and are listed in C.2.1 for the reader, not as a promise.

The device contract the solver runs against is the device ABI of [`docs/abi/`](../abi/index.md).

| Part V guarantee | Piperine algorithm | Status |
| --- | --- | --- |
| microstep loop (§15) | two-phase delta cycle: combinational cells in topological order, then sequential evaluation over one snapshot; commits sorted by (instant made, source index); at most 1000 microsteps per instant; relaxation passes per loop of resolved drives bounded by its drive count plus one | |
| the jump (§15.2) | no solve of its own: the solver lands exactly on the time of the change (`Protocol::transient`, steps 1 and 2); the step that arrives there solves on the value before the instant (the left value, `AnalogSide::attempt`), reads no change and is an ordinary step, tested for truncation error like any other (`TransientSolver::assess_step`); once that step is accepted, what is due there, the zero-delay microsteps that follow from it and the reactions that read the solution at that time run (`run_whole_instant`, to quiescence), and what they changed reaches the analog side with `Restart::Integrator` (`AnalogSide::deliver`); the first step after it reads the change (`StepKind::ReadsJump`), is sized by rule 6 (at most a tenth of the last step and of the time to the next scheduled time point) and is tested with the first-order estimate (see the truncation-error row); a settle commit is delivered at the end of the settle phase of its time point, so the step that arrives at the next time point reads it, as a jump unless the commits continue a motion (§15 S3; `SettleMotion`, which keeps in the checkpoint by how much the last settle phase changed each value) *(PARA REVISÃO)*; a host `set` lands the solver on its time (the protocol's landing marks only digital events and breakpoints), applies after that step is accepted, and the next step reads it as the step that reads a jump (`StepKind::ReadsJump`), tested with the first-order estimate | |
| operating point (§16) | Newton; then gmin stepping (a shunt on every node from 0.1 S down, a decade per converged solve, adaptive factor); then source stepping (scale from 0 to 1, first step 0.1 growing ×1.5 up to 0.25, halved on failure, a 1 µS knee shunt ramped out at the end); at most 20 mixed rounds | |
| held nodes (§16) | a 10¹² S clamp from each node with `= value` to that value through every solve of a transient's operating point, removed before the first step | |
| convergence (§17.1) | `reltol` 1e-3, default potential `abstol` 1 µV, flow `abstol` 1 pA, `gmin` 1e-12 S; no damping of the Newton update (a device that needs it limits its own inputs, `LIMIT`); an iterate that is back, within the tolerances, at the one two before it goes on from halfway between the last two, and the convergence test reads the whole step *(PARA REVISÃO)*; stamps may be reused while the inputs move less than the tolerance (SPICE bypass), never while limiting | |
| truncation error (§17.2) | TR-BDF2 (a trapezoidal stage over `γh`, then BDF2 over `(1 − γ)h`, `γ = 2 − √2`); error by Milne's device over the `ddt` states (§15.2 rule 1), the distance of each state's `q_{n+1}` from the line through `q_n` and `q_{n+γ}` (second order in the step where the method's own error is third, `GAPS.md` V43), each normalized as ngspice's `CKTterr` does (the largest of the step times `abstol + reltol·max|i|`, `reltol·max|q|` and the floor of the state, which is the `ABSTOL` of the nature of its carrier and, where that is `1e-14`, `reltol·chgtol`), the worst against `trtol` 7, with no component skipped for the asymmetry of its two differences; a circuit with no state has no truncation limit; a step that ends on a landing and reads no jump is tested like any other; the step that reads a jump is tested with a first-order estimate taken from its own two backward-Euler stages (`jump_lte`), against the same `trtol`, and a step that fails is rejected and retaken at an eighth | |
| where a stage starts (§17.2) | each of the two solves of a step starts from the straight line through the two solutions before it: the first stage from the last step's intermediate point and its end, the second from the step's start and its first stage. The update of the first iteration is then of the order of the step squared, so a stage that passes the convergence test (§17.1) in one iteration keeps the rule's second order on a nonlinear charge. The second stage moves along its line only the unknowns that the line of the first stage left at less than half of their change over that stage; an unknown that jumps where the step starts, as a node that holds a sample does, has no line across the jump and starts from its value at the first stage. A step that restarts the integrator (§15.2 rule 6), and a step retried after a rejection, start both stages from the last solution | |
| a derivative of a derivative (§17.2) | when the plan is bound, `DerivativeClassification::chain` matches the rows of the circuit's matrix pattern to its unknowns (Hopcroft and Karp) and splits them into strongly connected blocks (Tarjan), solved after the blocks they read. A `ddt` integrates when its state reads an unknown solved in the block of a row it writes, and differentiates otherwise; a differentiating `ddt` whose state reads, through the blocks it reads, transitively, a row another differentiating `ddt` writes is a chain (`ChainRefusal`). `TransientSolver::solve` refuses a circuit with a chain before its operating point (`E0512`, `Assembly::chain_refusal`, naming both `ddt`s by instance and source position); the small-signal analyses and every other circuit run as without this row, each `ddt` keeping TR-BDF2's companion. The unknowns nothing reads are left out before the test, and what the host prints or records counts as read (`HostReads`); `Session::read` of a current not printed that would be such a chain is `E0512` (PARA REVISÃO) | |
| step control (§17.2) | PI controller, `h · (1/lte)^p`, `p = kp + ki · (lte − lte_prev)/lte`, `kp` 0.7, `ki` 0.4, growth clamped to \[0.2, 1.5\]; a rejected step is divided by 8; a step that falls to `min_time_step` after a larger attempt failed (Newton or the error test) is retaken there once; Newton failing at an attempt already at `min_time_step` ends the run with `E0508` (`E0504` when the step reads a delivery), and the error test failing there accepts the step and counts it | |
| time points (§17.2) | a reachability set computed once at elaboration marks the reactions that can touch the analog side; the look-ahead runs each scheduled instant under a sub-checkpoint and lands on it only when a carrier `analog` reads changed or a firing reaction reads a continuous pin (the dynamic test); in a design with a reaction on `settle`, a host waiter or a host probe at that time it lands on every time point rule 2 gives (the reachability set), as does the solver's reference mode (`TimePointRule::Declared`); as-if: no model can observe a landing that is skipped | |
| restart (§15.2) | the previous derivative is dropped for one trapezoidal stage (`prev_time_step = 0` in `device_deliver`; `TrBdf2::stage_coefficients`: backward Euler over the `γh` sub-step; the step that reads a delivered jump (`StepKind::reads_jump`) also runs its second stage as backward Euler over the whole step (`TrBdf2::jump_coefficients`: `(1/h, 0, −1/h)`), and the trapezoidal stage of the step after it subtracts the stored derivative of that step (`History::current_back(1)`) instead of re-deriving it with the BDF2 coefficients, as ngspice runs the step after a breakpoint at order 1 (`dctran.c`)) in the step that reads a delivered change (`Restart::Integrator`: the first step after an instant that changed a carrier or a param `analog` reads, and `Restart::IntegratorSettled`: the step that arrives after a settle commit that is a jump), after an applied host `set` (`Restart::IntegratorSmall`), and in the first step after the operating point (`prev_time_step` starts at 0) (rule 6's four restarts, and no other); a landing at which nothing `analog` reads changed restarts nothing; the step that reads a delivered change or a host `set` is at most `0.1·min(last step, gap to the next scheduled time point)`, first order (ngspice `dctran.c`), except a step that reads a settle jump right after a step that read a jump (`StepKind::ReadsJumpInTurn`), which the controller sizes; the step size restarts at a tenth of the last step (`HOST_RESTART_FRACTION` 0.1), floored at the minimum step, after a host `set` only; every other case keeps the controller's proposal (`propose_time_step`) | |
| rollback (§17.2) | one event queue (scheduled commits restored, `at` times and breakpoints re-polled, step bounds and crossings discarded and re-emitted), with the digital state, device state and analog history checkpointed per step | |
| crossings (§17.3) | after a converged step that reads no jump, each `cross` that went from `≤ 0` to `> 0` is within tolerance when `e < etol` or the step's end exceeds its estimated crossing by at most `ttol`; the estimate is the secant of the step's last two attempts past the crossing when it falls inside the bracket, else the secant of the bracketing pair; otherwise the step is retaken to the earliest estimate rounded up to a tick, and a retake that lands before the crossing is accepted as an ordinary step. A step of a few ticks can move no state by half a unit in the last place (at 1 fs, 25 µA into 1 mF moves 0.9 V by 2.5e-17 V a tick), so a landing one tick after a missed one can miss again with the same solution, step after step: from a landing that missed again, a crossing of a watch it was meant for whose estimate lies within that watch's `ttol` of it is landed at the latest tick within `ttol` of the estimate, which §17.3's guarantee allows. A design with a `cross` steps on the tick grid | |
| limiting (§18) | ngspice `pnjlim`, `fetlim`, `limvds`; an instance is active while `abs(x̂ − x) > 1e-6 + 1e-4 · abs(x)`; when a limited branch potential becomes node potentials, the minus node moves and the plus node stays, unless the minus node is `gnd` | |
| analyses the host builds (§16.3, §16.4) | a transient suspended by the host or continued keeps its event queue, histories and step controller as they stand, and nothing is computed again (`LiveTransient`); an analysis at its last instant works on a copy of the state it changes, and the original is put back; periodic steady state by shooting over continued transients, from the unknowns and what one accepted point determines; an orbit whose `delay` or `convolve` histories do not repeat is refused (`E0513`) | the periodic small-signal and noise linearization is not implemented (G.6, G.37) |
| temperature | none: the model reads `None` and chooses; the recommended fallback is `AMBIENT_TEMPERATURE` (300.15 K, 27 degrees C), `temperature().unwrap_or(AMBIENT_TEMPERATURE)` | |
| integer width limit (§1 rule 5) | the width of `UInt<N>` and `Int<N>` is any const expression `1 <= N <= 2^32 - 1`: the width is held in 32 bits by the IR and the ABI (`count` of a `U64` field, `ceil(N/64)`). A wider integer is `E0103` naming this limit. The limit bounds the representation, not the stack: an `Int<1000000>` value is 125 KiB | |
| a required evaluation ends (§1.2, P3.8) | four limits, held in one `EvaluationLimits { steps, specialisations, type_parts, instance_depth }`. A **step** is one call of a function or one iteration of a loop inside a required evaluation; the **step limit** bounds the steps of one required evaluation, and the **specialisation limit** bounds the specialisations of one function; passing either is `E0106`, naming the evaluation or the function. The **type limit** bounds the parts of one type: the type itself, each of its type and const arguments and the types of its fields, an array counting its element once; passing it is `E0106` where the type is made, naming the function or the module when it is an instance that makes it *(PARA REVISÃO)*. The **instance depth** bounds the nesting of instances; passing it is `E0341`. A recursion that makes no structure (in `analog` or elsewhere) is a residual recursive function and is not bounded by these limits; one that makes structure and whose depth is not `const` is `E0126`. The call depth of C.2.1 bounds a chain of environments (P2.2). A panic in a required evaluation is `E0104`, in a run `E0105` | |
| `table_model` splines (§22.2.15 rule 8, G.64) | the coefficients are computed once per table. Control `3`: a cubic spline with the not-a-knot end conditions (the third derivative is continuous at the second and the last-but-one sample, so the first two segments, and the last two, are one cubic). Control `2`: a quadratic spline whose first segment is the parabola through the first three samples, each later segment taking the value and the slope of the one before at their shared sample. The derivative at a sample is the slope of the segment on its right; at the last sample, the slope of the segment on its left | |

### C.2.1 Defaults in one place

> **Amendment.** (question 57, decided 2026-12-24 by delegation) C.2: two forms are limits of the reference implementation: a call of `delay`, `convolve`, `limit`, `ac_stim` or `bound_step` in a closure that is called through its value is `P0001` (question 57, L122; bound outside the closure and read in it, it runs); and a parent reading an operand of a module that a child places, where the operand reads a flow the child contributes to, is `E0353` (question 59, L125; bound to a `pub let` of the child, it runs). *(PARA REVISÃO)*

| Quantity | Default | Guarantee it serves |
| --- | --- | --- |
| time resolution (tick) | 1 fs | §15 |
| microsteps per instant | 1000 | §15: a loop that never goes quiet is an error |
| iterations of one loop in one evaluation | 2^24 (16 777 216); the next iteration is a panic. An iteration is also a step (below), so under the default step limit a loop that never ends is cut by `E0106` first; this limit binds where the host raises the step limit | §1 rule 11 |
| call depth | 1 024; the next nested call is a panic | §1 rule 11 |
| records of one evaluation of the `analog` block of one instance, when a loop writes some of them | 4 096; the next record is a panic naming its `emit` | §19 rule 3 |
| steps in one required evaluation | 2^24 (16 777 216); the next step is `E0106` | §1.2, P3.8 |
| specialisations of one function | 1 024; the next is `E0106` | P3.8 |
| parts of one type | 65 536; one with more is `E0106` *(PARA REVISÃO)* | P3.8 |
| instance depth | 1 024; the next nesting is `E0341` | §8.2, P3.8 |
| elements of one array | 2^32 (4 294 967 296), for every array type and every `[x; N]`; a longer one is `E0104` | §1.2.3, §1.2.4 |
| nodes of one module's body, an array of nodes counting each element | 2^32 - 1 (4 294 967 295); an array of nodes that goes past it is `E0104` | §1.2.3 |
| relaxation passes per loop | drive count + 1 | §8.2.3 |
| mixed rounds of an operating point | 20 | §16 step 4 |
| `reltol` | 1e-3 | §17.1 |
| potential `ABSTOL`, flow `ABSTOL` | 1 µV, 1 pA; a nature's own values take precedence | §17.1, §4 rule 5 |
| `gmin` | 1e-12 S | §16 step 3 |
| hold conductance | 10¹² S | §16 |
| `trtol` | 7 | §17.2.1 |
| default `ttol` of `cross` | 1 ps; the run key is `ttol` | §17.3 rule 2 |
| default `etol` of `cross` | the `ABSTOL` of the potential of the nature of the operand; where that is the default 1 µV, the session's `vntol` | §17.3 rule 2 |
| step controller | `kp` 0.7, `ki` 0.4, growth in \[0.2, 1.5\], rejection ÷ 8 | §17.2 |
| restart step after a delivered change or a host `set` | at most 0.1 of the smaller of the last step and the gap to the next scheduled time point, but for a settle jump read right after a step that read a jump (§15 S3), which keeps the controller's size; after a host `set` also a tenth of the last step, floored at the minimum step; the step is tested with the first-order estimate, retaken at an eighth | §15.2.6 |
| charge tolerance `chgtol` | 1e-14 | §17.2 Resolution |
| step to the stop or to a scheduled time | a step whose end lies within two ticks short of the stop, or of the next scheduled time (§17.2), ends there (the remainder would be a step of a tick or two, integrated as noise); the smallest `CAP` of the last accepted solution still bounds it *(PARA REVISÃO: the scheduled time)* | §17.2.2 |
| step at the floor | one retake at `min_time_step` after a larger attempt failed; Newton failing at the floor, `E0508`; the error test failing at the floor, accepted and counted | §17.2 |
| limiting activity | `abs(x̂ − x) > 1e-6 + 1e-4 · abs(x)` | §18 rule 5 |
| iterations of Newton's method in one solve | 500; the run key is none. The next iteration ends the solve with `E0505` at an operating point and `E0508` in a step | §16 step 4, §17.1 |
| minimum time step | 1 fs; the run key is `dt_min` | §17.2 |
| maximum time step | the stop time divided by 100, rounded to the nearest tick and never below one; the run key is `max_step`, read by a transient request. A `max_step` and a stop time are each the nearest tick, and only zero ticks is refused (PARA REVISAO) | §15, §17.2 |
| fast step | none: the run is not fast. The run key is `fast_step`, seconds, from the minimum time step to the maximum time step of the run; with `fast = true` and no `fast_step`, the stop time divided by 1000 | §17.2, §23 |
| step control in a fast transient | the controller of the rows above, its proposal never under the fast step; a step no longer than the fast step is not tested and gives the controller an error of at most 1; a step rejected for its truncation error is retaken at the larger of an eighth of it and the fast step; a step rejected by Newton is divided by 8 with no floor but the minimum time step; the restart step after a delivered change or a host `set` is not under the fast step | §17.2 |
| pulses a fast transient counts | a node whose potential, at the accepted points of the last fast step, went from a value to another and came back, each way by more than a twentieth of the range the node has covered in the run and by more than `reltol` of its largest magnitude plus `vntol`; read only at a point whose step was shorter than the fast step; at most one a node in one fast step | §23 |
| budget of transient steps | 2 000 000 attempts; the run key is `max_steps`. A transient that spends it stops and says where it was | §17.2 |
| threads that evaluate the analog devices | one, for a run and for a point of a batch; the run key is `threads`, a whole number of at least 1. A circuit that one thread evaluates in under 400 µs stays on one. The results are the same bits for any number | §23.1 |
| ports of an `sp` run | none, required; the run key is `ports`, a list of nodes of the top, numbered by their place from 1. Each port is a node to `gnd` terminated in its `z0`, at the operating point too | §16.3 |
| reference impedance of a port | 50 Ω; the run key is `z0`, one number for every port or one per port, each above 0 | §16.3 |
| fundamental of a Fourier table | none: no table is computed; the run key is `fourier`, in hertz, read by a `transient` and a `pss` run | §16.3 |
| harmonics of a Fourier table | 9; the run key is `harmonics`, a whole number from 1 to 99, read with `fourier` | §16.3 |
| `temperature` | none: the model reads `None` and chooses; the recommended fallback is `AMBIENT_TEMPERATURE` (300.15 K, 27 degrees C), `temperature().unwrap_or(AMBIENT_TEMPERATURE)` | §14 |
| a sweep over several axes | none: one run; the run key is `sweeps`, a list of axes, the outermost first, each a `param` with `from`, `to` and `step`, or with `values`, or with `from`, `to`, `points` and `scale = "log"`. One param is one axis, and the param a `dc` run sweeps is none (`P0010`) | §23.1 rule 1 |
| a Monte Carlo run | none; the run key is `mc`, a table of `draws` (at least 1), `seed` (0 when not given) and `constraints` | §23.1 rule 5 |
| the params a Monte Carlo run draws | none, required with `mc`; the run key is `vary`, a list of entries, each a `param` (a path, or `Module::param`), a `dist` (`normal` or `uniform`), its spread (`rel`, `sigma`, or `lo` with `hi`) and `per` (`instance` or `global`) | §23.1 rule 5 |
| an optimization | none; the run key is `optimize`, a table of `vary`, `objectives`, `constraints`, `combine` (`worst` or `sum`), `method` (`nelder-mead` or `gradient`, which refuses `objective = "yield"`), `objective` (`targets` or `yield`) and `max_iterations` (200 for each varied param; a `gradient` search counts its candidates, the start included) | §23.2 |
| points of a sweep, draws or candidates run at once | one for each core, and one alone for a design that places a firmware; the run key is `jobs`, a whole number of at least 1, of which at most 256 are used. The results do not depend on it | §23.1 |
| the params a run is differentiated by | none; the run key is `gradients`, a list of param paths, read by `op`, `dc` and `transient` | §23.3 |
| the params with no gradient in this run | none; the run key is `exclude_gradients`, a list of param paths | §23.3 rule 6 |

> **Amendment.** (question 81, decided 2026-12-24 by delegation) C.2.1: a commit at run-time indexes that choose among more than 4 096 elements of one value is refused (`P0001`, L121), and an analysis holds at most 10 000 000 points or rows. *(PARA REVISÃO)*

### C.2.2 What the defaults may not change

1. Continuation methods never change the answer: the last solve of an operating point is the unmodified circuit (§16 step 3).
2. Bypass never applies while a `limit` site is active (§17.1.3).
3. A rejected step leaves carriers, pending events, instance state and the analog history unchanged (§17.2.3).
4. The step floor follows ngspice's `dctran.c` exactly ("Timestep too small"): a failed attempt whose smaller step would be at or under `min_time_step` is retaken at `min_time_step` once; an attempt already at `min_time_step` that fails Newton ends the run with `E0508` (`E0504` when the step reads a delivery), with no retry when the controller's proposal reached the floor by itself. An attempt at `min_time_step` that converges but fails the truncation error is accepted and counted (`floor_accepts`): nothing smaller is allowed, and ngspice's own estimator, which does not rise as the step falls, accepts the discontinuities this one cannot lower (a source computed from the time, a hard step across a capacitor), so failing them would fail circuits ngspice completes. The floor is the only place §17.2.1 is relaxed, and it is reported.

### C.2.3 Conformance set

The standard library and the galleries are parsed, resolved, type-checked and elaborated, and every fence of Appendices D, E and F runs (Appendix G.38). Each item below says what runs and names the tests that hold it. The ledger `per_item.tsv` of `piperine-language`'s target `spec_structure` lists one row per test, and a guard checks that each test exists.

| Item | Exercises | What runs | Held by |
| --- | --- | --- | --- |
| `transition` (§22.2.11) | `after` in a definition, `at` re-arming, `is_static()` seeding, tie order (§12.1.2) | **Runs**: the buck's gate driver is definitions with `after`, and the ramps of its power switch are instances of `transition` | `the_gate_driver_delays_and_interlocks` and `the_power_switch_ramps_its_conductance_in_switching_time`, target `buck_power` of `piperine-parity` |
| `zi_nd` (§22.2.12) | `settle` commits, a switch branch selected by the environment, `delay` in small-signal | **Runs** in a transient, against its difference equation; the `zi_*` form given by poles refuses an unpaired one | `the_zi_family_follows_its_difference_equation` and `an_unpaired_zi_pole_is_refused`, target `source_stdlib` of `piperine-parity` |
| `inertial` (§22.5.8) | `at` re-armed by a carrier, generic results | **Runs**; a type with no `Default` is refused (`E0187`) | `inertial_delays_and_swallows_short_pulses` and `inertial_at_a_type_without_default_is_refused`, target `source_stdlib` of `piperine-parity` |
| `Tran` on nets of a `Resolve<Driven>` nature (§22.3.7) | relaxation of loops among resolved drives (§8.2.3) | **Runs**: one pass switch, two in parallel and a ring of three | `tran_drives_each_side_with_the_others_of_the_other` and `two_parallel_trans_carry_a_strong_level_and_stay_two_carriers`, target `source_carriers` of `piperine-parity` |
| the trace of §15.1 | the instants, the applied values and the reactions, in the order of §15.1 | **Runs** from source | `proof03_ac3_trace_15_1_runs_source_records_list`, target `source_execution` of `piperine-parity` |

### C.2.4 Where elaboration and a run may differ in the last bit

A result at elaboration must equal the result of the same expression in a run, bit for bit (P3.10). `f64` goes through the `float_row` path of the other float formats, which calls the platform's routines, the same ones the generated code calls, so on one machine equality is the expected case. Only `f16` and `f128` are correctly rounded. A known `f64` is never substituted outside a required evaluation, so a mismatch can touch only const contexts. Three exposures remain, named here:

1. **`powi`**: the specification gives its result within one unit in the last place (H.2 rule 6), and the precision of the routine is unspecified, so two builds of the platform library may differ.
2. **A cached device library reused under another `libm`**: the cache of C.2 is keyed by the hash of what decides the generated source (the elaborated design, what is asked of it and the version of the code that writes it), the runtime, the ABI and the compiler, not by the system's math library, so a library built under one `libm` and loaded under another gives the run the other's last bit, while a const context computed now gives this one's.
3. **The compiler folding a literal argument**: `rustc` may compute `x.sin()` of a literal at compile time with its own routine, which can differ from the platform's.

### C.2.5 The second opinion of each area

There is one implementation of every function and of every rule, so a test that compares the implementation with itself shows nothing. Each area has a second opinion: a program that was written by others, a calculation that shares no code with the one it judges, or a second path through the implementation. Each row names one test in which the two meet.

| Area | Second opinion | One test of it |
| --- | --- | --- |
| operating points and `dc` sweeps | ngspice, run live on a twin deck | `dc::diode_iv`, target `parity` of `piperine-parity` |
| transients | ngspice, run live on a twin deck | `tran::tran_rc`, target `parity` of `piperine-parity` |
| `ac` | ngspice, run live on a twin deck | `ac::ac_rc`, target `parity` of `piperine-parity` |
| `noise` | ngspice, run live on a twin deck | `noise::noise_diode`, target `parity` of `piperine-parity` |
| the device models of `std::spice` | ngspice, over a matrix of cards and biases | `spice::bsim::the_bsim3_transistor_matches_ngspice_in_the_covering_set_of_its_matrix`, target `parity` of `piperine-parity` |
| derivatives of a compiled device | the finite differences of the values it gives | `tables::the_table_diode_passes_the_partials_verifier`, target `source_io` of `piperine-parity` |
| digital designs | Verilator, by the recorded results of a Verilog twin | `oracle_digital::uart_equals_its_record`, target `conformance` of `piperine-conformance` |
| designs that are analog and digital | XSPICE, the digital part of ngspice, run live on a twin deck | `oracle_mixed::delta_sigma_agrees_with_xspice`, target `conformance` of `piperine-conformance` |
| values, operators and methods | elaboration against the run, over drawn expressions | `expressions::elaboration_equals_the_run`, target `conformance` of `piperine-conformance` |
| `f128` and `f16` | exact rational arithmetic | `quad::f128_arithmetic_and_square_root_are_correctly_rounded`, target `floats` of `piperine-numbers` |
| fused digital logic | the event-driven run of the same design | `differential::every_design_runs_the_same_fused_and_unfused`, target `fusion` of `piperine-parity` |
| the rest: rules of order, of time and of refusal | a closed form, or the outcome the rule states | `cases::execution_hold`, target `conformance` of `piperine-conformance` |
