# Para revisao

The marks `PARA REVISAO` that stood in the text of `docs/spec/`, moved here before the tag `spec-v0.5.0`: each with its
section and the rule to be reviewed. The text of the specification did not change. A rule leaves this list when the user
has read it.

## `docs/spec/appendix_c_implementation.md`

- **C.2.1 Defaults in one place** A `max_step` and a stop time are each the nearest tick, and only zero ticks is refused

## `docs/spec/appendix_g_scope.md`

- **G.33 `is_static()` in an analysis without time at a transient's last instant** `is_static()` is false there, so nothing the operating point seeds is seeded over the state the transient built. `is_operating_point()` is false with it (2026-12-23)

## `docs/spec/part_ii_carriers.md`

- **5.1 Declaring and reading** A delayed definition (`code = x after d`) is checked when its value is computed, so a value the delay then cancels is judged too
- **5.1 Declaring and reading** After a host `set` of a param the `where` reads, the first commit of the analysis is checked like any commit: the initial value itself, committed at `(0, 0)` (rule 5)
- **6. Continuous carriers** What the host prints of it is worked out from that solution, its small-signal quantities from the expression linearized there, and changes nothing the solver holds, solves, steps or records

## `docs/spec/part_iii_structure.md`

- **8.2 The body** **Resolution.** §8.2.7: a value of an array type holds every element of the type, and a gap has none to give, so a gapped array is used by its elements. (`spec-closure` T324, ruled by the coordinator)
- **8.2 The body** **Resolution.** §8.2.23 and §8.1.15: a generation `for` is the one `for` of the language run at elaboration, and what a param may hold is one list, so neither has a form of its own to refuse. (`spec-closure` T326)
- **8.3 Instances inside expressions** The unit is applied at the two nodes and not through the instance, so the multiplicity of the input (§8.5.6) scales neither: the gain is per ampere that enters the circuit. (`spec-closure` T791)

## `docs/spec/part_v_execution.md`

- **Ticks** - **T8.** **An exact stop is not a tick, and its tick runs at it.** Where an analysis ends a transient at an **exact** time `x` (§16.3), T2 does not round `x`.
- **Ticks** **Resolution** The stop time of a transient and its largest step, `max_step`, are each the tick nearest the time given, by T2.
- **16.3 Analyses the host builds** 4. **What a period starts with is what it ends with** A shot solves for the unknowns and for what one accepted point determines, the charge of a `ddt` and the value `last_accepted` reads, not for the history of a `delay` or of a `convolve` nor for the queue
- **16.3 Analyses the host builds** **Resolution** The period `T` of a periodic steady state is exact: it is never rounded to a tick.
- **16.4 From one analysis to the next** Where the host gave no largest step, it is the new stop time over 100 from there on
- **16.4 From one analysis to the next** `analysis(kind)` answers for the analysis that runs, and `analysis(Analysis::Transient)` is false
- **16.4 From one analysis to the next** - Its microsteps start at 0 again, at every point it solves
- **16.4 From one analysis to the next** In a sweep that is the first point; each later one starts from the point before (§16.1 rule 5) and, when Newton does not converge from there, from the transient's final solution. The continuation methods of §16 step 3 come only after that
- **16.4 From one analysis to the next** A settle commit the transient made at its last instant is neither read nor applied in the analysis: it applies in the continued transient (§15 S6
- **16.4 From one analysis to the next** **What cannot be taken back is refused, before anything runs** : an operating point or a `Dc` sweep of a design with an `extern "cosim"` module (§8.5), whose reactions act outside the simulator, and a sweep of a structural param.
- **17.2 Steps** The history, the kernel, the gain and the response of a `convolve`, and the history of a `delay`, every call of which stands in such an arm, hold no input in that analysis, which nothing in it can tell

## `docs/spec/part_viii_host.md`

- **23.1 Testbenches** A param path is the instance's path and the param's name (`r1.r`), in full (`Top.r1.r`) or from the top; a param of the top itself is its bare name (`r`, the same param as `Top.r`), wherever a host reads a param path
- **23.1 Testbenches** A point of a sweep of the host, a draw or a candidate whose values a `where` refuses is **skipped**: it is not simulated, it is reported with `E0802`, a structural value as any other though its `where` is judged at elaboration, and the others go on
- **23.1 Testbenches** `E0317` is a `where` false for the values of the source or for a structural value of a single run; a point of a batch is reported with `E0802` in both cases
- **23.1 Testbenches** So `low = 5` and `high = 10` given together hold `low < high` in either order, whatever held before. Two `set` calls are two writes, each judged by itself
- **23.1 Testbenches** What runs on `settle` runs at that time point too, and the time of a located crossing is an analog value
- **23.1 Testbenches** At time 0 they are read once, when the operating point has settled: a wait for a value fires if the carrier took that value there and has it then, no edge fires, and one that fires is told before a `finish` of the same instant
- **23.1 Testbenches** The other waits do not: the solver lands there, and `settle` does not run for it
- **23.1 Testbenches** A host commit is made after the reactions of `(t, n)`, so on a carrier one of them also committed to for `(t, n + 1)` the host's value is the last (§12.1.2
- **23.1 Testbenches** Asked inside the operating point the transient begins with, that solve ends: nothing of the transient has happened, no record was written, and it is as if it had never been run, with everything the host said before it kept
- **23.1 Testbenches** An analysis at the transient's last instant is ended by the same request (§16.4 rule 3), and the transient can still go on
- **23.1 Testbenches** An action given before the run for a later time, which its `where` refuses only when the run begins, is one
- **23.1 Testbenches** **Resolution** What a `force` takes.
- **23.2 Optimization** Each candidate is one run, differentiated by every param of `vary` besides those the request names, and it keeps the stream `checks` whatever the request keeps, for the search alone: the host is shown the streams its request keeps
- **23.2 Optimization** **Resolution** Rule 8's sum of what is missed, its reserve, its line per instance, and its end with the diagnostic of rule 10 are choices of this specification
- **23.3 Gradients across events** - **2a.** A crossing in the step that reads a jump is not located (§15.2.4, §17.3 rule 7): its event is at the end of that step.
- **23.3 Gradients across events** An entry is known only to the rounding of the run
- **23.3 Gradients across events** Where the step does not resolve whether `e` touches its level, or `e` passes it and comes back inside the step, the diagnostic says that it cannot be told
- **23.3 Gradients across events** `E0807` applies as above where the crossing lies within its `ttol` of an extremum of `e` in the step
- **23.3 Gradients across events** - **A derivative the step does not resolve** (`E0808`
- **23.3 Gradients across events** Near an extremum of `e` its relative error is about `ttol` over the time to the extremum
- **23.3 Gradients across events** - **An expression that stands on its level** (`E0807`, `E0808`
- **23.3 Gradients across events** - Of a crossing that grazes or cannot be told, only the params that move something `e` reads lose the derivative
- **23.3 Gradients across events** - **A value on a corner or a jump** (`P0010`
- **23.3 Gradients across events** ... of carriers that hold a real, printed whole, when it is longer than the arrays the default table shows (1024 elements): the request is refused before the design is built, naming the array and its length. One of its elements is printed with its derivatives
- **23.3 Gradients across events** What is written there loses its derivative by each param that moves what is read, naming both, and by no other param: a cast nothing moves costs nothing
- **23.3 Gradients across events** A real that moves inside an `Option` is a real inside a variant of an `enum`: what reads it is refused by name (`P0010`), and never given 0
- **23.3 Gradients across events** **Resolution** `last_accepted(x)` carries along a trajectory the sensitivity of `x` at the previous accepted point (§14.15.10).
