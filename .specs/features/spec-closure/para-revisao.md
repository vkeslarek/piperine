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

# The marks written `PARA REVISÃO`

Moved after those above, as they are: the section, the words the mark stood after, and its reason where it gave one.

## `docs/spec/appendix_b_grammar.md`

- **B.2.1 Positions** What stands at a position is judged by its content stage (P2.6): its stage, and for a value that holds a function value (a closure, a function named as a value, one chosen by a selector or held in an aggregate) what a call of that value reads, the closure's parameters taken as `const`; so a closure over params is a param value and one that probes is not (`E0321`, §8.1.19).
- **B.2.1 Positions** `ddx`, `ac_stim` and `bound_step` stand wherever the module computes a run-time value, and only a reaction body (row 22) refuses them, `E0450`, since no small-signal sweep exists at an event instant
- **B.2.1 Positions** Row 15 holds the `max` of `delay` beside its `td`: either sizes the delay line once per analysis (§14.6.2).
- **B.2.2 What follows from the table** Placing `at` in an `analog` block is a placement like any other there; in a reaction body it is `E0350`; in the body of a `fn` whose result is `Event` it is placed where the `fn` is called
- **B.2.2 What follows from the table** > **Amendment.** (question 18, decided 2026-12-24 by delegation) B.2.2 rule 2: the rule follows §14.2.1.
- **B.3.3 Reading the grammar** The two parenthesized forms give the one message "expected a place", whether the statement stands in a module body or in a block. (amended at the end of `spec-closure`; a tuple index was no place.)
- **B.3.3 Reading the grammar** > **Amendment.** (question 19, decided 2026-12-24 by delegation) B.3.3 rules 9 and 12 and B.3.7 rule 11: rules 9 (question 41), 12 (question 19) and 11 of B.3.7 (question 20) state what §8.1.7 and B.3.2 give.

## `docs/spec/appendix_c_implementation.md`

- **C.2 Reference implementation** `SettleMotion`, which keeps in the checkpoint by how much the last settle phase changed each value)
- **C.2 Reference implementation** `reltol` 1e-3, default potential `abstol` 1 µV, flow `abstol` 1 pA, `gmin` 1e-12 S; no damping of the Newton update (a device that needs it limits its own inputs, `LIMIT`); an iterate that is back, within the tolerances, at the one two before it goes on from halfway between the last two, and the convergence test reads the whole step
- **C.2 Reference implementation** `Session::read` of a current not printed that would be such a chain is `E0512`
- **C.2 Reference implementation** The **type limit** bounds the parts of one type: the type itself, each of its type and const arguments and the types of its fields, an array counting its element once; passing it is `E0106` where the type is made, naming the function or the module when it is an instance that makes it
- **C.2.1 Defaults in one place** e reference implementation: a call of `delay`, `convolve`, `limit`, `ac_stim` or `bound_step` in a closure that is called through its value is `P0001` (question 57, L122; bound outside the closure and read in it, it runs); and a parent reading an operand of a module that a child places, where the operand reads a flow the child contributes to, is `E0353` (question 59, L125; bound to a `pub let` of the child, it runs).
- **C.2.1 Defaults in one place** P3.8 | | parts of one type | 65 536; one with more is `E0106`
- **C.2.1 Defaults in one place** p is tested with the first-order estimate, retaken at an eighth | §15.2.6 | | charge tolerance `chgtol` | 1e-14 | §17.2 Resolution | | step to the stop or to a scheduled time | a step whose end lies within two ticks short of the stop, or of the next scheduled time (§17.2), ends there (the remainder would be a step of a tick or two, integrated as noise); the smallest `CAP` of the last accepted solution still bounds it (the scheduled time)
- **C.2.1 Defaults in one place** > **Amendment.** (question 81, decided 2026-12-24 by delegation) C.2.1: a commit at run-time indexes that choose among more than 4 096 elements of one value is refused (`P0001`, L121), and an analysis holds at most 10 000 000 points or rows.

## `docs/spec/appendix_d_gallery_analog.md`

- **D.5 Sampling at a clock edge: delta-sigma modulator** `ac` and `noise` at a transient's last instant follow §16.4 rule 2: they are not singular there.

## `docs/spec/appendix_f_gallery_mixed.md`

- **F.1 SAR ADC** > **Amendment.** (question 34, decided 2026-12-24 by delegation) F.1: the microsteps follow §15.2 rule 4.
- **F.2 Charge-pump PLL** `ac` and `noise` at a transient's last instant follow §16.4 rule 2: they are not singular there.

## `docs/spec/appendix_h_library.md`

- **H.2 Float types** `e · x.powf(e - 1.0) · dx + ln(x) · x.powf(e) · de`; the first term is 0 where `e` is 0, and the second is present only when `de` is not identically 0
- **H.2 Float types** `e · x.powi(e - 1) · dx`, 0 where `e` is 0
- **H.7 Iterator adaptors** > **Amendment.** (question 23, decided 2026-12-24 by delegation) H.7 rule 3: a `rev` with no impl is `E0161`, as every method no impl gives.
- **H.8 Traits** `Option<P>` has a `Repr` only when `P` has one (§2 rule 3).
- **H.8 Traits** `sum` on an element type without `Add` is `E0187` too.

## `docs/spec/index.md`

- **0.3 Conformance** > **Amendment.** (question 27, decided 2026-12-24 by delegation) §0.3 rule 4: which token of the construct a diagnostic marks is the implementation's choice.
- **0.9 Glossary index** `force`, `release`, suspended transient, wait | [§23.1](part_viii_host.md#231-testbenches) | | stage, position | [§3](part_i_values.md#3-functions) | | generation | [§8.2.7](part_iii_structure.md#82-the-body) | | generic MCU, `GenericMcu`, `McuIo` | [§22.15](part_vii_stdlib.md#2215-the-generic-mcu)

## `docs/spec/part_i_values.md`

- **1. Value types** `E0106` | a required evaluation passes the step limit of Appendix C.2, one function passes its specialisation limit, or a type has more parts than its limit
- **1.1 Scalar types** > **Amendment.** (question 36, decided 2026-12-24 by delegation) §1.1.8: within one session, elaboration and a run give the same bits, the sign and payload of a NaN included, for the same operation (P3.10).
- **1.4 Typing, inference and conversion** A literal whose width is joined to a const parameter of the caller (`Int<N>` in a generic body) is `E0180` when it is also fixed to a concrete type, and `E0909` when its value does not fit the width of an instance
- **1.5 Expressions** A captured reference (§3 rule 7) stays the reference it is, and the closure does not carry a node out of the call that was given it: returning that closure is `E0133`
- **1.5 Expressions** `place op= value` evaluates, in this order, the indices of `place`, the old value of `place` and `value`, and then writes `old op value` to `place`, for the operators of level 15; each index is evaluated once.
- **1.5 Expressions** A range with a bound left out has the same type, `Range<T>`, and is passed as any range is; where the missing bound is needed it is `E0180`, at that use.
- **1.6 Patterns** > **Amendment.** (question 78, decided 2026-12-24 by delegation) §1.6.2: the pattern of a `let` in the body of a module is read as any pattern is: a name of a constant in scope, `inf` among them, is that constant and no new name, and a float constant as a pattern is refused (`E0180`).
- **2. `Repr`** The levels are the ones `encode` gives the whole value: a field of such a value has no levels of its own, so a commit or a definition whose place names one is `E0112`.
- **2. `Repr`** `encode` gives the levels of this table and `decode` reads them, `None` when a part's `decode` gives `None`.
- **3. Functions** The body is also checked once at its definition, with each type parameter and each const parameter opaque (inside the body `Int<N>` is never a fixed-width integer;
- **3.1 `impl`** An index the run computes names an element of an array of references as it names one of an array of carriers, an inner array whole included (`w[n]` of `[[x, y], m]`): it is evaluated once, where the reference is bound or the commit written, and a commit to that array is one of each of its elements ([§5.1.8](part_ii_carriers.md#51-declaring-and-reading)). (2026-12-23: the rule for one element, said of the inner array.)
- **3.1 `impl`** A tuple or a struct holds no reference, and none is carried or committed (`E0112`).
- **3.3 Uncertainty and absence** > **Amendment.** (question 22, decided 2026-12-24 by delegation) §3.3.6: a position with a code of its own keeps it: a `Logic` on the right of `+>` is `E0417`.
- **3.3 Uncertainty and absence** > **Amendment.** (question 77, decided 2026-12-24 by delegation) §3.3.4: a `Default::default()` that has to stand as an initial value and panics when it is evaluated is an error at elaboration (`E0104`), never a zero.
- **3.6 Packages** A namespace of `std` marked `#[on_demand]` (`std::complex`, §22.14) is re-exported by the prelude, so its items are reached with no path: its file is also read when a file writes the name of one of its `pub` items, and the prelude's re-export of it writes no name that reads it. (6i fix round 1, 2026-12-23: every design read `complex.msl`, about a fifth more memory and time to read a design.)
- **3.6 Packages** The library keeps every implementation in such a file on a type the file declares, so a file not read gives no meaning to anything a design can write.
- **3.8 Generics and bounds** > **Amendment.** (question 62, decided 2026-12-24 by delegation) §3.8.5: a constant where a type parameter stands, and a type where a const parameter stands, are `E0187`; a const argument that reads a value of the run is `E0188` (Appendix B.2.1, row 1).
- **3.8 Generics and bounds** A param read there is structural (§8.1.2, Appendix B.2.1, rows 1 and 2).
- **3.8 Generics and bounds** `zi_nd(x, p) { num: [0.5, 0.5], den: [] }` infers `N` and `D` from the two arrays.
- **3.9 Constants** The index of a generation `for` is known at elaboration, as a param is: a const expression written inside the loop may read it, and it is its value in that iteration, `for i in 1..3 { let m = M::<{ i }>(p[i]); }`
- **3.9 Constants** > **Amendment.** (question 45, decided 2026-12-24 by delegation) §3.7.9: an inherent method of any type is called by the path of its type, `f64::sqrt(2.0)` as `P::norm(p)`.

## `docs/spec/part_ii_carriers.md`

- **4. Natures** `E0204` is judged for every nature that a carrier of the design has; a nature no carrier has is not judged.
- **5.1 Declaring and reading** In a part named by an index (`v[k].changed()`), the index may be chosen during the run: each element the index can name has a history of its own, and the read takes the history of the element the index names when it is read.

## `docs/spec/part_iii_structure.md`

- **8.1 Ports and params** A node or `gnd` among the elements of an array connected to a port of carriers is `E0250`, as at a single port.
- **8.1 Ports and params** `E0304` is only the `where` of a module that is no `bool` expression over const generics and params.
- **8.1 Ports and params** > **Amendment.** (question 39, decided 2026-12-24 by delegation) §8.1.11: a range of an array (§1.5.9) is a value: it connects to an `in` port, is `E0314` at an `out` port and is `E0315` at a port of nodes.
- **8.1 Ports and params** The index of a generation `for` may stand in each of these positions too, as its value in the iteration (§3.9.2); what the loop declares is an array, whose elements have one type (§8.2.23)
- **8.1 Ports and params** A param read through an instance (`g.n`, §8.2.8) in such a position is structural in the module of `g`, as one read there is (2026-12-23)
- **8.1 Ports and params** A position that reads what the variant carries makes the param structural whole.
- **8.1 Ports and params** Of a param whose variant alone is structural (§8.1.2), a `set` that keeps the variant is a `set` of a value and is taken; one that changes it (a value for a param that was not given, `None` for one that was) is refused as a `set` of a structural param.
- **8.2 The body** > **Amendment.** (question 24, decided 2026-12-24 by delegation) §8.2.14: the `E0180` of a pattern that is no identifier is confirmed.
- **8.2 The body** G.48), one a member hides included. (question 31, decided 2026-12-24 by delegation)
- **8.2 The body** `for i in 1..3 { signal s: Bit<UInt<{ i }>> = 0; }`
- **8.2 The body** Of an instance whose module has a result, the name reads the result (§8.2.14); a member the result's type does not have is a `pub` item of the module
- **8.2 The body** Where a constant is needed (Appendix B.2.1, rows 1 and 8), a param or a named expression of a placed instance is one: it has the value the placement gives it, in any order of the source; items that need one another are `E0332`, and one that reads a value of the run is refused with the code of the row, `E0188` for row 1 and `E0321` for row 8 (2026-12-23)
- **8.2 The body** The one item read without `pub` is a named `let` at the top level of an `analog` block of the child, at `inst.analog.name` (§11 rule 6; (SM-29)
- **8.2 The body** A value the reader computes, and a public param or named expression it reads, takes a literal or a default param of the child at its value at elaboration, so a host write of such a param after the session opened is `E0803` naming the reader, as is one of a param of an instance between the two that the placement of the child passes on; a run param of either, or of one leaf of it, reaches every reader, at any depth (SM-29)
- **8.2 The body** > **Amendment.** (question 52, decided 2026-12-24 by delegation) §8.2.8: a bound param value that reads a value of the run is `E0321`, the code of row 8 of Appendix B.2.1; a const argument is `E0188`, the code of row 1.
- **8.2 The body** > **Amendment.** (question 4, decided 2026-12-24 by delegation) §8.2.3: the dependencies of drives through a struct are per field, and per element known at elaboration, so `st.m = st.n + 1; st.n = x;` is no loop and `st.m = st.n; st.n = st.m;` is `E0339`.
- **8.2 The body** `E0333` | the name of an instance without a result used as a value (§8.2.14) | elaboration | | §1.2 | the type of a signal declared in a generation `for` that reads the index of the loop (`E0188`, §8.2.23)
- **8.2 The body** `E0333` | the name of an instance without a result used as a value (§8.2.14) | elaboration | | §1.2 | the type of a signal declared in a generation `for` that reads the index of the loop (`E0188`, §8.2.23) | elaboration | | §1.5 | a `let` of a placement whose pattern is not an identifier (`E0180`, §8.2.14)
- **8.2 The body** `E0460` | a read of `inst.analog.name` whose value the instance alone computes and which has a part that is no `f64` (§8.2.8)
- **8.3 Instances inside expressions** For a module with a result, an instance whose first terminal the placer connects to `gnd` or to the node of the second, and that has more than one branch there, is `E0801`: its branches join the placer's body, where they are not told apart.
- **8.3 Instances inside expressions** When a branch the module writes has an end on a port of the module, only the branches that do are taken; a node a potential contribution of constant zero makes one with a port ([§11](part_iv_behavior.md) rule 3) is that port here, and `gnd` is no port.
- **8.3 Instances inside expressions** The params of an instance of a module with a result are fixed when the design is elaborated: a `set` or a sweep of one is `E0803`, and the host gives it a new value through the param of the placer its block reads (spec-closure T310)
- **8.3 Instances inside expressions** One arm alone is placed by a generation `if` over a structural param at the statement level of the body (row 3, §8.2.7, §8.2.24) (2026-12-22)
- **8.3 Instances inside expressions** A `let` whose value holds the instance and more, `let y = 2.0 * idt(f(y));`, reads itself as an `f64`, and a value of another type is `E0180` (spec-closure T313)
- **8.4 Templates and swappable modules** Fn(P)` holds for every module whose port list has the types `P`, in order; the bound writes no direction, and each placement is judged against the directions of the module bound (§8.1.11) *(question 71, decided 2026-12-24 by delegation,
- **8.5 Run settings and extern modules** *(The row of `noise` and `E0321` for a `count` are (spec-closure T479.)
- **8.5 Run settings and extern modules** With no `model`, the artifact **MUST** hold one model; one that holds several is `E0372`, naming them, and so is a `model` the artifact does not hold.
- **8.5 Run settings and extern modules** A module carries one `#[link]`: a second one is `E0372`, naming both files, and so is a file written as the empty string.
- **8.5 Run settings and extern modules** A descriptor param the body does not list keeps its foreign default and is no param of the design: §21 lists the params of the body, so a host path to it names no param (`E0801`) and the host reaches it only by listing it in the body.
- **8.5 Run settings and extern modules** The first difference is `E0373`.
- **8.5 Run settings and extern modules** A carrier with no direction is refused as in every module: an undirected port is `E0310` (§8.1.5) and an undirected bundle field `E0261` (§7 rule 2).
- **8.5 Run settings and extern modules** Every reaction of the descriptor carries `IRREVERSIBLE` (ABI §8.5); one that does not is `E0373`
- **8.5 Run settings and extern modules** `#[link]` missing or repeated, or its file or model cannot be loaded | elaboration; a file or model that cannot be loaded, when the host opens the design, at the extern module
- **8.5 Run settings and extern modules** `E0373` | ports or params that do not match the foreign descriptor (§8.5.10), or a reaction that is not `IRREVERSIBLE` | elaboration (when the host opens the design, at the extern module)
- **8.6 Aliases** After `alias F8 = Fifo::<u8>;`, `impl Tr for F8 { .. }` is `impl Tr for Fifo<u8> { .. }`: it holds for every instance of `Fifo<u8>`, placed through `F8` or not, and overlaps an `impl` written on that type (`E0187`). (the coordinator's ruling of 2026-12-23.)
- **9. Quantities** In case C, the commit costs no restart while `r` changes at every time point by about as much as at the one before (§15 S3); a flag that toggles at every time point is followed too, at the cost of short steps and within the truncation tolerance of the run (0.7 mV of 1 V, in 2 813 steps, on an RC of 1 µs over 5 µs).

## `docs/spec/part_iv_behavior.md`

- **10. Behavior blocks** A header that declares a name (a bound, `const`) is `E0403` too.
- **10. Behavior blocks** A parent reads a top-level `let` of a child's `analog` block at `inst.analog.name` (§8.2.8; (SM-29)
- **11. Analog** An operand that reads what the variant carries decides nothing: that param would be structural by its value, one body for each, and no `set` of it.
- **11. Analog** `r.is_some()` depends on `r` only.
- **11. Analog** Of a composite, only the part that is read counts: with `let card = Card { rate: rate, area: area };`, `card.rate` depends on `rate` only, and so does `f(card)` where the body of `f` reads `card.rate` alone.
- **11. Analog** Of a composite, only the part that is read counts: with `let card = Card { rate: rate, area: area };`, `card.rate` depends on `rate` only, and so does `f(card)` where the body of `f` reads `card.rate` alone. - Of an `if` or a `match` whose selector the params decide, only the arm those params choose counts for what a name depends on, through `let`s and called functions.
- **11. Analog** How smooth the model is there is the author's business. - **§11 rule 6** Every named `let` of an `analog` block is an **operating-point variable**: the host reads it by path after an analysis, at `<instance>.analog.<name>` and, when it shadows no item of its module, at `<instance>.<name>` too (§21 rule 5; (SM-24)
- **11. Analog** A parent reads the same variable at `inst.analog.name` (§8.2.8; (SM-29)
- **11. Analog** The index of an array of nodes folds in each copy (`E0188`): it reads the variables of the loop, params, constants and the `let`s of these that no statement assigns, `let other = 1 - end;` among them.
- **11. Analog** > **Amendment.** (question 58, decided 2026-12-24 by delegation) §11 rule 12: an `ac_stim` in a loop with no constant trip count is `E0416`, as any other site; a `bound_step` there is allowed, and the cap is the smallest step the passes ask for (§14.10.2).
- **11.1 One block, every analysis** False at every point of a DC sweep, in a transient step, a jump and a small-signal sweep; so `is_static() && !is_operating_point()` is a point of a DC sweep run alone, the solve where ngspice's models report 0 for what they report at `.op` (SC28, 2026-12-22; the last instant, 2026-12-23)
- **12.1 Reactions** An `at`, a `changed()` and a `settle()` make no time point (§17.2 rule 2).
- **13. Events** `at` is an intrinsic module with an `Event` result, placed where a module is placed (T1; §8.3.4): in a module body, in a `let`, in an expression, in an `analog` block and in the body of a `fn` whose result is `Event`, which places it where it is called; a call of such a `fn` from a body that admits no placement is `E0350`, as is an `at` written in a reaction body
- **13. Events** A `let` of an `analog` block that holds nothing but a `cross` names its event, as it names that of an `at`
- **13. Events** > **Amendment.** (question 64, decided 2026-12-24 by delegation) §13 rule 22: a `settle` reaction is the exception to the last sentence: a `cross` read there is false (Part V §15).
- **14. Core primitives** Over a node that a run-time condition chooses, each call reads the past of the node chosen, as a probe of it reads that node's potential
- **14. Core primitives** A `linearized` read in a definition is `E0336` (Appendix B.2.1, row 12). (the reaction is the one position kept, SM-23, user-approved 2026-12-22)
- **14. Core primitives** `E0459` | the first argument of `ddx` depends on the probe through a call of a `fn` pointer or through a `ddt`, or through a value of an instance that reads a branch flow or places a module, or the `ddx` forms a derivative of an order above 8 (§14.2.3) (the `ddt`, the signal and the order)
- **14.2 `ddx`** The stage list alone decides: a reaction body admits at most `continuous` (row 22), so one written or reached there is `E0450`, because a reaction runs at an event instant on a solution already solved and no small-signal sweep exists there (the one position kept)
- **14.2 `ddx`** One made in a loop whose trip count is not a constant, where it captures a value of the run or is called by an earlier pass, is `E0416`; a function whose body calls it through its value is `E0126` (§3 rule 12).
- **14.2 `ddx`** Where the value is made from a flow the statement of the `ddx` contributes to, neither comes first: `E0353` (§11 rule 1).
- **14.2 `ddx`** A `delay` by zero is its operand and carries its tangent.
- **14.2 `ddx`** A `delay` by more than zero and an `idt` are values of the past, constant to `ddx`.
- **14.2 `ddx`** An operand is the placer's expression, read where the instance reads it, so it is differentiated as written. - *Time derivatives.* The `ddt` of a value that depends on the probe has no derivative against the probe's present value alone, so a `ddx` through one is `E0459`; the `ddt` of any other value is constant.
- **14.2 `ddx`** A callee that is an elaboration value is dispatched first (P2.3) and each leaf has its `f'`; so is one chosen at run time among functions of which one at least is a closure, whose leaves are known (P2.2), and a function that a call gives to another function.
- **14.2 `ddx`** An order above 8 is `E0459` at the first `ddx` that forms it; the message gives the order and, in an unrolled loop, the pass.
- **14.2 `ddx`** > **Amendment.** (question 65, decided 2026-12-24 by delegation) §14.2.1: a closure that holds a `ddx`, bound to a local and called where it stands, in a loop of the run included, is the function written there and is accepted.
- **14.2 `ddx`** > **Amendment.** (question 1, decided 2026-12-24 by delegation) §14.2.3 and Appendix H.2: a float of another width is differentiated in that width, so a value that passes through `f32` keeps its derivative.
- **14.3 `ac_stim`** `phase` is in radians; left out or `None`, it is 0, an `Option` only the run settles included
- **14.6 `delay`** `b` is last and is passed by name, `delay(a, td, b: n)` (`order` stands before `b`)
- **14.6 `delay`** An argument later than its parameter admits is `E0188` (Appendix B.2.1, row 5); the message names the chain.
- **14.6 `delay`** `Mixed` that quadratic unless its value leaves the range of the three values, the line then (ngspice's `LTRAquadInterp`, `LTRAlinInterp`, `ltraload.c`; (the rule of `Mixed` as the LTRA model's author states it, 2026-12-22)
- **14.7 `limit`** A `let` no code reads makes no site, and one whose value can fault the run is evaluated only where it is read.
- **14.14 `convolve`** `ddx(Squared(g), v(g))` is the true derivative of the module's result, and only a result with memory is constant.
- **14.14 `convolve`** A jump elsewhere in the design does not change `y`.

## `docs/spec/part_v_execution.md`

- **Solves** **jump solve** | the transient step that reads a jump: the first step after the time point that made it, or the step that arrives at the next time point after a settle commit that is a jump (§15 S3)
- **The settle commit** A reaction that samples a moving quantity at every time point is thus an explicit lag of one step that costs no restart (§9, example C).
- **15.2 The jump** A settle commit is a change due before the solve of `t_next` (§15 S3): the step that arrives at the next time point reads it, and rule 6 sizes and tests that step likewise unless the commit continues a motion.
- **15.2 The jump** A change due before the solve that a settle commit makes (S2, S3), unless it continues a motion, is a jump like any other: the step that reads it retakes by this rule.
- **15.2 The jump** **The integrator restarts when a step reads a change.** Four steps restart the integrator: the first step after the operating point (H2), the first step after a time point whose instant changed a carrier or a param that `analog` reads (a landing at which nothing `analog` reads changed restarts nothing), the step that arrives at a time point after a settle commit that is a jump (S3)
- **15.2 The jump** of the last accepted step and the time from `t` to the next scheduled time point, and never larger than the controller's proposal; the first stage is first order, whose error grows with the square of the step.** A step that reads only a jump that settle commits made (S3), right after a step that read a jump, is not cut again: the controller sizes it, so that carriers that jump at every time point do not stop the run.
- **16. The operating point** When the tied circuit does not converge, the start values are the first iterate alone.
- **16.2 Every primitive in every solve** `ddx(e, probe)` | the partial derivative at the iterate | the same | the same | the response of that value: the derivative of the partial derivative, times the response of what it reads (rule 5)
- **16.2 Every primitive in every solve** `bound_step` may read a `noise`, which is 0 outside a noise analysis, as any expression does.
- **16.2 Every primitive in every solve** A charge written `ddx(energy, v)` has its capacitance in `Ac`, as it has in `Transient`.
- **16.4 From one analysis to the next** > **Amendment.** (question 66, decided 2026-12-24 by delegation) §16.4: the row of `transition` and `inertial` holds with a rise or fall time, or a delay, above 0; a `transition` with no time to take follows its input.
- **17.1 Convergence** The flow of a branch is one of the unknowns, the flow of a branch that takes a potential contribution in one solve and a flow contribution in another included.
- **17.1 Convergence** The solve is one Newton iteration, so it is the attempt that fails: an equilibrium goes on with the next stage of its plan, from the last solution reached or the first guess, a transient with a smaller step, and the run fails with the first `E0507` only when none converges.
- **17.1 Convergence** A stage with a step behind it that has not converged after ten iterations did not start beside its solution, as one that reads a jump the run is not told of (a contribution that selects on the time), and is judged by the largest term from there on.
- **17.1 Convergence** A potential is held to its own tolerance.
- **17.1 Convergence** A rate that does not fit its state leaves its own row unbalanced, which rule 2 refuses.
- **17.2 Steps** A delay that reads anything else (a carrier, a potential, the time, another local of the code around the commit) is not known to advance time
- **17.2 Steps** It is worked out from the accepted history now.
- **17.2 Steps** A value enters no equation when nothing it is added to is read: its branch has both ends on one net, or it feeds only unknowns (the current of an ideal source, a kept output) that no equation, crossing, step bound or host reads.
- **18. Limiting** The solve around the start values of §16 step 3 and the one that lets them go are one equilibrium solve: a site takes its seed at the first iteration of the first, and goes into the second with the value it holds.
- **18. Limiting** The answer is always one of the circuit's own; in a circuit with several operating points the nodeset chooses among them, and it comes before the `seed` of a `limit` (and so before the `off` of a device of `std::spice`).

## `docs/spec/part_vi_io.md`

- **19. Streams and checks** A closure written in a definition that emits is `E0601` whether it is called or not.
- **19. Streams and checks** > **Amendment.** (question 30, decided 2026-12-24 by delegation) §19 rule 10 and Appendix B.2.1 row 22: in a reaction, `emit` stands in its body and not in its guard: an `emit` in a guard, or reached from one through a `fn`, is `E0601`.
- **19. Streams and checks** `piperine run` ends with code 0 and `piperine test` judges the record.
- **21. Metadata** When an item of the module body, or the instance of an earlier `let` of a block, already has the name, the instance is anonymous: a path names one instance (spec-closure T315)
- **21. Metadata** `analog` is a keyword, so the component names no item, and a path under it that names no such `let`, a body `let` among them, is `E0801` (the coordinator's ruling of 2026-12-22, SM-24)
- **21. Metadata** A parent module reads the same `analog` `let` at `inst.analog.name`, the one path it shares with the host (§8.2.8; (SM-29)
- **21. Metadata** A named `let` is an item and no statement here: its `///` text is metadata, listed under the name it binds, one at the top level of an `analog` block included (the coordinator's ruling of 2026-12-24)
- **21. Metadata** `list`, probe | | every node, branch, carrier, drive and instance | the elaborated netlist | probe and record by path, read-only | | operating-point variables | every named `let` at the top level of the body or of the `analog` block (§11 rule 6), of a type with `Repr`, a `let` of the `analog` block also under `analog` (rule 5); every signal the `analog` block defines, since a `print` reads it (the coordinator's ruling of 2026-12-24)
- **21. Metadata** `get` after an analysis | | streams and checks | every `emit` site, with field names and types (§19); a stream is one for the design, and the metadata lists it once for each instance that writes it, by the path of the instance and the name of the stream (`Top.p.beat`), which tells the host who can write it *(question 63, decided 2026-12-24 by delegation,
- **21. Metadata** `print` names it or an element of it.
- **21. Metadata** > **Amendment.** (question 44, decided 2026-12-24 by delegation) §21 rule 6: the panic of a body `let` that only the host reads fails that read, not the run.
- **21. Metadata** > **Amendment.** (question 76, decided 2026-12-24 by delegation) §21 rule 6: a `let` of the body read at the instant of a host `set` is computed with the new param; a signal read there keeps the value it held.

## `docs/spec/part_vii_stdlib.md`

- **22.1.7 `every`** The session parameter `resolution` (§14.4) gives the tick.
- **22.2.8 `idt`** > **Amendment.** (question 50, decided 2026-12-24 by delegation) §22.2.1 rule 2 and §22.2.8 rule 6: the row of a state is the row of its node, so the potential `abstol` applies, not the flow `abstol`.
- **22.2.12 `zi_nd`** > **Amendment.** (question 8, decided 2026-12-24 by delegation) §22.2.12: a filter with no pole, `den: []`, is legal: the printed definition writes `ys[0]` only when `D > 0`.
- **22.6.1 `Severity`, `log`** > **Amendment.** (question 21, decided 2026-12-24 by delegation) §22.6.1 rule 5: the simulator writes `sim`.
- **22.6.3 `check`, `require`, `cover`, `target`** > **Amendment.** (question 6, decided 2026-12-24 by delegation) §22.6.3 rule 7: a margin that is not finite meets nothing, so a division by zero is never an optimum.
- **22.12 The methods of the numbers and `bool`** `Int<N>::MIN` is `-1 << (N - 1)`, which holds at `N = 1`.
- **22.13 The SPICE model library** `ic-vds` and `ic-vgs` are `icvds` and `icvgs`, the diode's and the VDMOS's model `m` is `mj`, the MESA's and the HFETs' is `m_knee`, the level-6 MOS model's `ps` is `ps_sat`, the VBIC model's `dtemp` is `dtemp_model` (the instance has a `dtemp` of another meaning), the MESA's model `d` (the depth, which would take the name of its port `d`) is `d_active`
- **22.13 The SPICE model library** A model that reads a temperature calls `device_kelvin` and never `temperature()`.
- **22.13 The SPICE model library** `HisimHv1Substrate`, `HisimHv1SubstrateSelfHeating`, `HisimHv2`, `HisimHv2SelfHeating`, `HisimHv2Substrate`, `HisimHv2SubstrateSelfHeating`, `Jfet`, `Jfet2`, `Mesa`, `Mesfet`, `Mos1`, `Mos2`, `Mos3`, `Mos6`, `Mos9`, `Soi3`, `Soi3Body`, `Soi3BodySelfHeating`, `Vbic`, `VbicSelfHeating`, `Vdmos`, `VdmosSelfHeating` | no | the model folds `m` into its own equations and its reported quantities, in ngspice's order (rule 4) (spec-closure: each may adopt it when its twins at `m` other than 1 hold)
- **22.13 The SPICE model library** A closure of an `analog` block reads what its call site admits (Appendix B.2.1, row 24).
- **22.14 Complex numbers** >
- **22.14 Complex numbers** >
- **22.15 The generic MCU** 

## `docs/spec/part_viii_host.md`

- **23.1 Testbenches** `gnd`, `v(gnd)` and `v(gnd, gnd)` read 0 in every analysis (0 + 0j in `ac`), and `gnd` may stand on either side of a difference.
- **23.1 Testbenches** Where only the variant of a param is structural, the refusal is of a `set` that changes the variant; the metadata lists the param as settable and says that its variant is fixed
- **23.1 Testbenches** A signal whose value follows from others is waited on as any node is: its value is worked out at the accepted points and at those the search of the crossing asks for, and the wait adds no unknown (question 43,
- **23.1 Testbenches** It is suspended after the step it is taking; a design with no analog unknown is suspended after the first instant that runs after the request: the instant the request was made in is not that one (question 40, decided 2026-12-24 by delegation)
- **23.1 Testbenches** An enum with no payload reads as the name of its variant, not its tag; the names live in the module's metadata, and the bytes of a net do not change.
- **23.1 Testbenches** WIDTH]` with level 0 first and the leaves `[k]`, alone or as a part of another value: the host runs no `decode`, so levels that `decode` rejects read as they are and never as a value of the type, and a text for a param of such a type is refused with `E0802`.
- **23.1 Testbenches** A `Dc` analysis may step one leaf (`--sweep Top.m.p.0`) by the rule of a param of one value, and a leaf of a param that selects structure is refused as the whole param is
- **23.1 Testbenches** `P0010` is the code of a request the run cannot serve, a `fourier` that `finish` ends in its first period included.
- **23.2 Optimization** The candidate is kept, and the search ends.
- **23.3 Gradients across events** > **Amendment.** (question 1, decided 2026-12-24 by delegation) §23.3: a gradient passes a cast to `f16`, `f32` or `f128` inside an `analog` block, where it was refused with `P0010`.

## `docs/abi/part_i_packaging.md`

- **1. Conventions** The crate reads and writes such a field with `TextLeaf`.

## `docs/abi/part_ii_tables.md`

- **6. The analog tables** > **Amendment.** (question 43, decided 2026-12-24 by delegation) Before, a term that names no pin kept its history and was tested against the truncation tolerance, and what it gave could be read only through an unknown of its own.
- **6. The analog tables** > **Amendment.** (2026-12-27, the user's design of unknowns that define themselves) Before, a function of a solve read no output, and a definition a solve reads had a private pin, a `DIRECT` term and a term of its operator.

## `docs/abi/part_iii_code.md`

- **8.4 `evaluate`** What a function depends on that is not a pin (the time, the environment, a limit's held value, an operator's output) is a read like any other, so a skipped call is exact for every device
- **9. Execution rules** A host write that changes the variant is therefore refused by 9.4, whoever the host is; the owner that knows the design refuses it before that, naming the param (MSL §23.1 rule 7).

## `docs/abi/part_iv_conformance.md`

- **11. Versioning** A loader MUST refuse a library whose build string names another revision than its own, naming both, and one whose build string names none, naming the string and its own revision: while the contract changes in place, a library that does not say which one it was built against cannot be read (an element of an older `List` may be long enough for V1 and mean something else).
- **12. Threading** A device MUST NOT keep for an instance anything that only one thread can use, such as a thread-local value or a lock held from one call to the next.
- **12. Threading** What `data` of a device type points to is reached by those calls at the same time, so it is held to 12.2 and 12.4 as the device type is.
- **12. Threading** State that belongs to one instance is kept by the instance.
- **12. Threading** That thread makes no call to the solver (12.3), and `destroy` MUST leave none that still reads the instance.
