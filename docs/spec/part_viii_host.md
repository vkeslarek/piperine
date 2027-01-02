# Part VIII. The host

A model describes hardware. Everything that drives, sequences and judges a model from outside
lives in the host. This part states what the language requires of a host and what a host may
rely on. It does not specify a host API: the names in the Python sketches belong to the host
library, not to the language.

**Terms defined here:** host, session, bench, testbench, host action, `set`, host drive, `force`,
`release`, suspended transient, wait, objective, constraint, sensitivity, gradient, saltation correction, grazing
crossing.

**Error codes.** This part owns `E08xx`. Their phase is *host* (§0.3): they are reported to
the host program, not written to a stream, and the analysis continues. Two exceptions: `E0811` is
of the *elaboration* phase (the top is an operator, whose operands no run can drive), and `E0810`
refuses the analysis (a run needs a host source for every node port of the top, rule 1).

---

## 23. Testbenches and optimization

The **host** is a program, in Rust or Python, that elaborates a design, sets its params,
drives its top ports, runs analyses and reads everything. A **session** is the host's handle
on one elaborated design, with its options. A **bench** is a module without ports, written in
MSL, that places the design with its sources, its stimulus and its monitors; the host picks it
as the top and asks the analysis. A **testbench** is host code that drives, sequences and
judges a design from outside it, doing what a bench cannot write. The host is outside the
language: no model construct refers to it.

Session options this specification refers to:

| Option (run key) | Read by | Default |
| --- | --- | --- |
| time resolution | §15 T1 | 1 fs |
| `reltol`, `trtol` | §17.1, §17.2 | Appendix C.2 |
| crossing time tolerance (`ttol`): the `ttol` of a `cross` that gives none | §17.3 rule 2 | 1 ps, Appendix C.2 |
| minimum transient step (`dt_min`) | §17.2 | Appendix C.2.1 |
| fast step of a transient (`fast_step`, `fast`) | §17.2 | none: the transient is not fast |
| bounds on microsteps per time and rounds per operating point | §15 I7, §16 step 4 | Appendix C.2 |
| nodesets, by path | §16 step 3, §18 | none |
| threads that evaluate the analog devices (`threads`), the results the same for any number | §23.1 | one, for a run and for a point of a batch |
| analysis temperature | `temperature()` (§14) | none: the model reads `None` and chooses; the recommended fallback is `AMBIENT_TEMPERATURE` (300.15 K, 27 degrees C), `temperature().unwrap_or(AMBIENT_TEMPERATURE)` |
| the loops over runs: a sweep over several axes, a Monte Carlo run and the params it draws, an optimization, and how many points run at once (the run keys listed in Appendix C.2.1) | §23.1.5, §23.2 | none: one run |
| which params a run is differentiated by | §23.3 | none: no derivative is computed |
| which params are excluded from gradients | §23.3 | none |

An option has a **run key**, the name it has in the `[run]` table of the manifest (Part I,
§3.6), on the command line and in the host library's request: `reltol`, `abstol`, `vntol`,
`trtol`, `temp`, `resolution`, `maxrounds`, `maxmicro`, `nodeset`, `max_steps`, `threads`, `ttol`
and
`dt_min`. `ttol` gives the session's crossing time tolerance, the one a `cross` that writes no
`ttol` has (§14.9; the `ttol` a `cross` writes is a `param` value and wins), and `dt_min` gives
the smallest step the transient takes (§17.2, the step floor of Appendix C.2.1). A value that
is not finite and positive is refused by the host before the run, naming the key.

`fast_step` gives a transient its fast step, in seconds (§17.2): the shortest time whose detail the run keeps.
`fast = true` gives the stop time divided by 1000 when `fast_step` is not given. The two belong to the analysis
`transient` alone and do not go with `gradients`: any other run refuses them with `P0010`, as it refuses every key it
does not read. `fast = false` beside a `fast_step` in one place (the run table, or the request) is refused too: they say opposite
things. Given in two places, the one nearer the run wins, as for every key: a `fast_step` of the command line makes a
run fast whose table says `fast = false`, and a `fast = false` there drops the table's `fast_step`. A fast step that is not
finite and positive, is under `dt_min`, or is above the largest step of the run (`max_step`, else the stop time divided
by 100) is refused before the run with `P0010`, naming the key; two steps within half a tick of each other are one.

Whatever shows a result of a fast run says that it is fast and at which step. Its outcome carries a **fast report**:
the fast step; how many of the accepted steps were accepted untested and the share of the run's time they cover; how
many accepted steps were taken under a `bound_step` cap that was raised to the fast step; how many time points lie
closer to the one before than the fast step, with the shortest such distance; and how many **pulses** were shorter
than the fast step, with the time and the node of the first. A pulse is a node that left a value and came back within
one fast step, by more than a twentieth of the range it has covered; an edge goes and stays, and is none. Where the
report has a pulse, the command and the Python host warn: once for a run, and once for a batch of runs, naming how
many of its points show one and the first of them. The count is one-sided. It is taken from the points the run landed on, so it tells
of a pulse the discrete side commanded and the analog side could not follow. It tells nothing of what no point saw:
an oscillation of four or five fast steps a period loses its size and leaves no pulse. No pulse is therefore no
statement that the run is right.

Some run keys name what one analysis the host builds reads (§16.3). The analysis `sp`, the
scattering matrix over a frequency sweep, reads `ports`, the nodes of the top that are its
ports, and `z0`, their reference impedance (50 Ω when not given, one number for every port or
one per port). A `transient` or a `pss` run reads `fourier`, a fundamental in hertz, and with
it `harmonics` (9 when not given, at most 99): the host then gives, beside the rows of the run,
a Fourier table of each analog signal it prints over the last period of the fundamental. A table's
`thd`, `hd2` and `hd3` are in percent of the fundamental. Each **MUST** be `NaN`, never 0, when
there is nothing to take it from: no fundamental, or no listed harmonic that it needs (`thd` and
`hd2` need `harmonics` of 2 or more, `hd3` of 3 or more).
The fundamental of a `pss` run is a whole multiple of the frequency of the orbit, `1 / period`,
within the relative tolerance of the run (`reltol`); any other is refused (`P0010`), naming that
frequency. The sums of a `pss` table run over the **whole orbit**, so harmonic `k` of a fundamental
`n` times the orbit's frequency is harmonic `n k` of the orbit. Where the orbit holds a component
that is no multiple of the fundamental, above `reltol` of its largest one and no higher than the
last listed harmonic, the host **MUST** warn, giving its frequency, its size and the frequency of
the orbit, for no row and not the `thd` counts it.
Appendix C.2.1 lists the defaults.

The run key `gradients` lists the params, by path, that a run differentiates by, and
`exclude_gradients` those the session gives no gradient (§23.3). `gradients` belongs to the
analyses `op`, `dc` and `transient`: any other refuses it with `P0010`, as it refuses every key
it does not read. Every analysis takes `exclude_gradients`. A param that `gradients`, or the `wrt`
of a `sens` run, names twice is refused (`P0010`).

These are not model text (§8.1.3).

### 23.1 Testbenches

A bench writes in MSL what happens inside one run: its stimulus, as reactions and timers, and
its monitors and checks. The host keeps what acts on the design from outside or spans many
runs.

| In the model (a bench) | In the host |
| --- | --- |
| stimulus written as reactions and timers: `at`, `every`, a carrier that counts the steps of a sequence (§12.2) | `force` and `release` on a carrier or a node, recorded on `sim` |
| checks at an instant: `require`, `cover`, `target` | constrained random stimulus, scoreboards, coverage models |
| monitors for temporal properties (§22.5) | interactive sequences that wait on the running design (W1 to W10) |
| timing checks on history | regression, sweeps, Monte Carlo draws, optimization, time resolution, nodesets, which params are varied |

A **host action** is something the host does to a running or about-to-run design at a time it
names: a `set`, a host drive, a `force`, a `release`, a read or a probe. A **`set`** assigns a
param by path. A param path is the instance's path and the param's name (`r1.r`), in full (`Top.r1.r`) or from
the top; a param of the top itself is its bare name (`r`, the same param as `Top.r`), wherever a host reads a
param path. A **host drive** writes one of the drives the host holds (rule 1).

**Semantics.**

1. The host drives the top module's `in` ports as their one driver, and holds one drive of
   each top-level resolved carrier. It drives each node port of the top with one **host
   source**: a potential source between the port and `gnd` that holds a DC value, an optional
   AC stimulus (magnitude and phase) and a piecewise-linear waveform whose corners are
   strictly increasing in time. A run needs a host source for every node port of the top
   (`E0810`). A top that is a module with a result has operands with no host source and is refused at elaboration
   (`E0811`); a top with no result has none (`E0324`).
2. The host **MAY** suspend a transient at an instant it waits for, read any carrier and probe
   any node there (§21), act, and go on (W1 to W10). Reading never changes the result, except that
   a probe at a scheduled time makes it a time point (§17.2.6).
3. A **`force`** overrides a carrier until its **`release`**. It is outside model semantics
   and recorded on `sim` (§19 rule 2). A `force` of what is forced replaces the value, and one
   `release` ends it. A `release` of what is not forced, with no `force` of it due by then, is
   refused.
4. Made before the run, a host drive is an initial value like the model's own, and a `set`
   binds the param without a change (§16 step 2). Made during the run, either happens at a
   scheduled time: a drive is a commit that enters that instant at step 2 of §15; a `set`
   is a host commit due at `(t, 0)`, collected at step 2 of §15 (§15.2). The row at the instant of a
   `set` shows the param's new value, whether or not a device holds the param; a quantity the solver had accepted at that instant
   keeps the value it was accepted with. A probe is a path, `i(<instance>)`, `i(<end>, <end>)` (§8.3) or `v(<node>)`, wherever a probe is read. `v(<node>)` is the
   potential of a node and `v(<node>, <node>)` the potential of the first against the second, in `print` as in the `output` of a
   `noise` run and a wait on a crossing; in an `ac` run it is the difference of the two phasors, and in a `sens` run of the two
   derivatives. A node the solver holds no unknown for is read against `gnd` alone (`E0801`). A column printed as `v(<node>)` is
   named by the node's path, one of a difference `v(<path>,<path>)`. `gnd` is a node like any other: `gnd`, `v(gnd)` and
   `v(gnd, gnd)` read 0 in every analysis (0 + 0j in `ac`), and `gnd` may stand on either side of a difference.
5. Monte Carlo is a host loop. It assigns a distribution to any param by path, draws per
   instance or globally, and sets the values before the run: a structural value before
   elaboration, and any other as a `set` of rule 4. A spread given as a share of the value
   (`rel`) around a value of 0 draws nothing: an entry every param of which is 0 is refused
   (`P0010`), and where only some are the run goes on and **MUST** name those that do not vary.
   No candidate of a search for a yield is refused so, for nothing varies there and its yield is
   defined; the search names them once. A point of a sweep of the host, a draw
   or a candidate whose values a `where` refuses is **skipped**: it is not simulated, it is
   reported with `E0802`, a structural value as any other though its `where` is judged at
   elaboration, and the others go on. A sweep point of a `Dc` analysis (§16.1)
   is part of one run: a `where` its value makes false ends the analysis with `E0802`. A value the type of its param
   does not hold, and a param that is not set (one a placement gives), is an error of the request,
   given before any point runs; so is the param a `Dc` sweep of the same run steps, given again as
   an axis, a draw or a searched param. A judged batch that simulated nothing does not pass.
   A batch always runs and gives what it ran. A **yield** is the share of the draws it is told of
   that pass, and it exists when the design of at least one of those draws holds something that can
   fail it (a `require`, a `fatal`, a `finish` that may fail, any other check but a `cover` and a
   `target`, or an extern device), or when `constraints` names a target; a `target` alone reports
   and does not judge. This is decided over the designs built for those draws, after they ran.
   Where nothing was judged there is no yield, neither 100 % nor 0 %: the host says so in its place.
   In a Monte Carlo run at every point of a sweep each point tells its own yield, or that it has
   none. A judged Monte Carlo run or sweep fails for this only when no point of it was judged; where
   some were and some were not it passes or fails by those that were, and says how many points had
   nothing to judge. A search for a yield is refused (`P0010`) when its first candidate that runs
   has no yield, for the search has no objective; a later candidate that has none is not ranked and
   is reported with that reason. In a yield, a draw that reaches no check passes, as one whose checks
   all hold does, for a check may be written only for a violation; the host **MUST** say how many
   draws reached no check wherever it says the yield, that of the best candidate of a search
   included.
   A point is judged on all the records of its run: the streams the request keeps choose what
   else the host is shown, never what a check, a target or a `fatal` says. What fails a verdict, a
   `fatal` and a check that does not pass, is shown whatever streams the request keeps.
6. A `set` is checked against every `where` it reaches: the `where` of the param, the `where`
   of every param that reads it, and the `where` of the module whose params it reads (§8.1.1),
   for a scalar and for each leaf of a composite alike, immediate or scheduled. A `set` that
   makes any of them false is refused (`E0802`) and changes nothing: the value, what derives
   from it and the `where`s are as before. One condition has one code: a `where` a host `set`
   makes false is `E0802` in every path. `E0317` is a `where` false for the values of the source
   or for a structural value of a single run; a point of a batch is reported with `E0802` in
   both cases. After a `set` of a param that a signal's `where` reads, the
   first commit of the analysis is checked like any commit (`E0231`, §5.1.11). The params
   written together are one `set` and are judged together: the `--param` entries of one command
   line, the params of one run of the manifest, the values of a point of a sweep, of a draw or of a
   candidate, the params one host call gives, and every param derived or forwarded from them.
   Every value is put in place, then each `where` they reach is judged once over the final
   values; a false one writes none of them, and the refusal names the `where` and the entries
   that reach it. So `low = 5` and `high = 10` given together hold `low < high` in either order,
   whatever held before. Two `set` calls are two writes, each judged by itself.
7. A `set` of a structural param during a run is refused (`E0803`); the host re-elaborates
   (§8.1.2). Where only the variant of a param is structural, the refusal is of a `set` that changes the variant; the
   metadata lists the param as settable and says that its variant is fixed. So is a `set` of a param of an elaboration-value type (§8.1.19), at any time: such
   a param is fixed at elaboration, the metadata lists it as not settable, and the host that
   wants another value elaborates again. A `set` that would change the structure of an extern
   module (§8.5.10) is refused the same way, with `E0803`; in a `Dc` sweep that point
   re-elaborates the instance.
8. A `set` of a non-structural param during a run follows §9 rule 4.
9. A top-level `in` port starts as §3.3.4 says: its `= value`, else the value the host gave it
   before the analysis, else `Default::default()` of its type. When none of the three exists
   the analysis is refused with `E0187` naming the port. This is the order of the `in` row of
   the ownership table (§8.2.10): the `= value` of an `in` port is the value it has when no
   instance connects it, which is the case of the top alone; a connection at a placement
   discards it. The host's drive of a port that has an `= value` is a write over that start
   (rule 4), so the port holds the host's value from the first instant on. A port the host
   never wrote and nothing starts holds no unknown: it is `E0187` (Part VII, G.72).
10. At time 0, a reset held low by the host and one held low by `= false` inside the design
    are the same thing (rule 4; §13 rule 6).
11. Between two analyses, a host `set` or drive follows §16.4: at a transient's last instant
    it is a commit there (W6); otherwise it is an initial value of the next analysis.
12. The result of a session is a function of the source, the param values, the session
    options and the ordered host actions (§15 I1).
13. The host writes a `Logic<N>`, for a top's `in` port of that type and for the drive it holds
    of a top's resolved port whose drive type is `Logic<N>`, as the pattern of §22.1.4: `N`
    characters of `0`, `1`, `x`, `z`, highest level first, the text it prints a cell as. A
    character outside the four, or a length other than `N`, is `E0702` (Part VII's code); a port that holds no
    `Logic<N>` is refused with `E0802`. A `Logic<N>` param (§8.1.15) is written as the same
    pattern, whole (`--param Top.pat=01zx`, or a `set` of the text), or by the path of one plane leaf
    (`Top.pat.binary`), at any `N`: the planes are written exactly, never through an `f64`.
    A whole number is written exactly too, at any width, or refused. The ends and the step of an axis (a
    `Dc` sweep's, or one of a batch) are `f64`, so a point of an integer param that no `f64` is, and an end or a
    step written with digits no `f64` holds, are `E0802`; the values an axis lists are read from their digits.

**Suspended transients.** A **suspended transient** is one that stopped at an instant `(t, n)`
before its end and can go on from there. A **wait** is what the host asks it to stop at.

- **W1.** Going on is the same transient: no accepted step is taken again, and nothing at `(t, n)`
  runs twice. A run suspended any number of times, with no host action, gives the discrete values
  and the records of the run that was never suspended, exactly, and its analog values within the
  tolerances of §17: a suspension that is a time point (W4) moves the steps after it, as a scheduled
  time does (§17.2). What runs on `settle` runs at that time point too, and the time of a located
  crossing is an analog value.
- **W2.** The host waits for any number of these at once. A model's own events have no path (§21)
  and are not waited for.

  | Wait | Fires at |
  | --- | --- |
  | a discrete carrier, or one element of an array of them, changes | the `(t, n)` at which its `changed()` fires, its initial value at `(0, 0)` included (§5.3) |
  | a `Bit<bool>` rises, or falls | the `(t, n)` at which it goes from false to true, or from true to false. An initial value is neither |
  | a carrier takes a value | the `(t, n)` at which it changes to that value. One that holds it already does not fire |
  | a record is written to a stream, by any instance | the `(t, n)` of the record, which the host is given |
  | a time `t` | `(t, 0)` |
  | `v(a)` or `v(a, b)` crosses a level, rising, falling or either | the `(t, 0)` of the crossing, located as a `cross` with the session's `ttol` (§17.3), and as there not in a step that reads a jump (§17.3 rule 7) |

  A signal whose value follows from others is waited on as any node is: its value is worked out at the accepted points and at those
  the search of the crossing asks for, and the wait adds no unknown (question 43).

- **W3.** The waits are read at the end of each microstep, after its reactions, and the transient is
  suspended at the first `(t, n)` at which one fires. Of several that fire there, the host is told
  the first in the order it gave them. At time 0 they are read once, when the operating point has
  settled: a wait for a value fires if the carrier took that value there and has it then, no edge
  fires, and one that fires is told before a `finish` of the same instant.
- **W4.** A wait for a time, a wait for a crossing and a stop (W5) make their instant a time point.
  The other waits do not: the solver lands there, and `settle` does not run for it.
- **W5.** The host **MAY** give a **stop** earlier than the end of the transient. The transient is
  suspended there after the whole instant, its settle phase included. A wait that fires at the time of
  the stop is told instead of it. Only a continuation (§16.4 rule 1) moves the end of the transient:
  a stop after it is refused, and so are a stop and a wait for a time already past (`E0806`). A
  refused wait or stop runs nothing and leaves the transient as it was.
- **W6.** A host action made at the instant the transient is suspended at is due at the next
  microstep, `(t, n + 1)`. Where the instant had ended, it is opened again there: it makes no second
  time point and no second settle phase. An instant that had nothing to run ended at microstep 0, so
  an action there is due at `(t, 1)`. A host commit is made after the reactions of `(t, n)`, so on a carrier one of them also
  committed to for `(t, n + 1)` the host's value is the last (§12.1.2).
- **W7.** When a wait fires in the settle phase, the phase is not run again on going on (PARA
  REVISAO).
- **W8.** The host **MAY** ask a running transient to suspend without naming an instant. It is
  suspended after the step it is taking; a design with no analog
  unknown is suspended after the first instant that runs after the request: the instant the request was made in is not that one
  (question 40, decided 2026-12-24 by delegation). Asked inside the operating point the
  transient begins with, that solve ends: nothing of the transient has happened, no record was
  written, and it is as if it had never been run, with everything the host said before it kept. An analysis at the transient's last instant
  is ended by the same request (§16.4 rule 3), and the transient can still go on.
- **W9.** A failure ends the transient for good. A refused wait, stop or action is
  no failure. An action given before the run for a later time, which its `where` refuses only when
  the run begins, is one.
- **W10.** What a session takes depends on its state. Whatever a state does not take is refused, and
  changes nothing.

  | State | It takes |
  | --- | --- |
  | **ready**: not run, or asked to suspend inside its operating point (W8) | host sources and subscriptions, the nodes to be forced, actions, a read of a param or of a carrier that has a value, the run |
  | **suspended** at `(t, n)` | reads, actions at `(t, n + 1)` or at a later time, going on. No action when the model finished the run at that instant and the wait was told first (W3) |
  | **finished** at its last instant | reads, actions, a continuation, and an analysis there (§16.4) when no action is still due at the instant. After a `finish` record, no action and no continuation |
  | **failed** | nothing: the refusal names the failure |

  An analysis that is no transient is never suspended: once run it is finished, and takes reads only.

**Rows as a run goes.** A host that watches a run is told the columns of the run's table once, before its first row,
and then each row of the table, once and in the table's order, as soon as no later change can reach it: a row told is
final. An analysis with points (`dc`, `ac`, `noise`, `sp`, `transient`) tells each row as it is made; `op`, `tf`, `pz`,
`sens` and `pss`, whose orbit is whole only once it is found, tell theirs when they end. Records are told as they are
written (§19). What the host was told and the table it reads afterwards are the same rows.

A run asked to stop (W8) keeps the rows it made. A transient is suspended and goes on from there: the table and the
records of the whole run are those of the run never suspended (W1), and no row is told twice. Any other analysis with
points ends at the point it was at, finished, with the rows of the points before it; it does not go on. A run that fails keeps the
rows it told, too. A transient
asked to stop inside the operating point it begins with is **ready** again (W10): it has told no row, and when it is
run again it tells its columns again.

  An analysis at the last instant names what it prints, as the same analysis run alone does, and an
  entry it cannot give is refused. Where it names nothing it prints the entries of the transient's
  `print` that it can give. A `let` is given there only if the transient's `print` names it (PARA
  REVISAO).

> **Amendment.** (user, 2026-12-29) Rows as a run goes, and the fast transient's keys and report. Until now only a
> transient told its rows while it ran, and a request to stop reached a transient alone.

> **Resolution.** A host action taken in response to an event the host observed at `(t, n)`,
> with no wait, is due at `(t, n + 1)`, like a commit with no delay (§15 T3). A host action
> scheduled for a time already past is refused (`E0806`). Both this note and the next add host
> semantics (G.63).

> **Resolution.** A `force` or `release` enters an instant as a host drive does (rule 4).
> While forced, a discrete carrier's value is the forced value, whatever its drives; a change
> fires `changed()`. The drives go on updating underneath and show again at the `release`.
> On a node, a `force` is a potential source to `gnd` applied by the host: its application
> and its release are each a time point and a jump, and a loop of potential contributions
> through it is singular (`E0503`).

> **Resolution**. What a `force` takes. On the discrete side, the whole value of one
> carrier, or of one element of an array of carriers; never a param, an event or a whole array. It
> applies after the commits of its microstep, which go underneath. Of several host actions on one
> carrier at one instant the last decides, the value changes once, and each is recorded. The rest of
> a loop of definitions through a forced carrier (§8.2.3) settles on the forced value. On the
> continuous side, a node the host named before the run, and never `gnd`: its source is part of the
> design from the start and carries no current while the node is not forced, so naming a node changes
> no result beyond rounding. A design that names none is solved as it is written.

> **Resolution.** A host source (rule 1) is a potential source to `gnd`, never a current source:
> a current source is an MSL module placed in a design. A transient lands on every corner of
> a piecewise-linear host source, each a time point (§15.2), and a host change of its value
> at a time is a jump there. An `ac` analysis takes the source's magnitude and phase as the
> port's stimulus. A port tied to `gnd` inside the design is still driven by the host or the
> run is refused (`E0810`).

> **Resolution.** Rule 9 and the refusal semantics of rules 6–7 (nothing changes) are stated
> here. Which module is the top is the host's choice (G.17).

> **Resolution.** A host reads a carried tuple, array, struct, enum or `Option`, and a record
> field of such a type, as a tree of its parts: the language's literal syntax in a text table,
> a record line and JSON Lines (a struct an object, a tuple and an array an array, a payload
> variant `{"Variant": {..}}`), and one column per dotted leaf in CSV and a plot (`st.n`,
> `bits[3]`, `t.0`; an enum a variant column and its payload leaves `st.Data.n`). An enum with no
> payload reads as the name of its variant, not its tag; the names live in the module's metadata,
> and the bytes of a net do not change. An `Option` is an enum here
> as everywhere: its column holds `None` or `Some` and its payload is the leaf `Some.0`; in JSON Lines `None` is `null` and
> `Some(x)` is `x`, save where `x` is an `Option` itself, written `{"Some": x}` (`Some(None)` is `{"Some":null}`). A host
> writes the variant of an enum or an `Option` by the leaf `tag` under its path, its discriminant (`0` for `None`, `1` for
> `Some`), and a printed `<path>.tag` reads the variant column; a tag that names no variant is refused with `E0802`.
> A value whose `Repr` is written by hand ([§2](part_i_values.md#2-repr) rule 2) reads as its levels, `[bool; WIDTH]` with level 0
> first and the leaves `[k]`, alone or as a part of another value: the host runs no `decode`, so levels that `decode` rejects read as
> they are and never as a value of the type, and a text for a param of such a type is refused with `E0802`.
> A printed path that names a leaf (`Top.st.n`,
> `Top.v[2]`) prints that leaf alone. A composite param is set by the path of one leaf
> (`Top.f.num[2]`, `Top.p.x`, `Top.t.0`), before the run; a scheduled
> write of a leaf is refused with `E0806`; the `where` of the param is checked on the whole value
> after the write and a false one is `E0802` (rule 6), a path that names no leaf `E0801`. A `Dc`
> analysis may step one leaf (`--sweep Top.m.p.0`) by the rule of a param of one value, and a leaf of
> a param that selects structure is refused as the whole param is.

> **Resolution.** A cell of a table is a value of its type, and a host that cannot read one fails
> with the cause: a row with no cell for a column, a plain value in a column of composite values,
> a real column that is not real at the next step. It never fills the cell in. The rows of an operating point are
> different signals, so its column `value` holds plain and composite values alike: in CSV and a plot the plain ones keep
> the column `value`, beside the leaf columns of the composite ones, and a row has absent cells where it has no value.
> Two cells have no
> value of their own, and they are **absent**, which is not an unknown value (no level of any type
> is missing): a leaf the type can hold and the value of this row does not (the payload of a
> `None`, a field of another variant), and a param no placement has given a value. An absent cell
> is an empty field in a text table and in CSV, `null` in JSON Lines, and nothing in a plot.

A sketch in Python, not normative:

```python
import piperine as pp

sim = pp.Session("uart.msl", top="UartRx", analysis="transient", stop=2e-3, params={"clks_per_bit": 87})
half = 50e-9                                     # half a period of the 10 MHz clock
bit = 87 * 2 * half

def schedule(byte, start):
    """The clock and one frame, given before the run."""
    for k in range(20_000):
        sim.drive("clk", k % 2 == 1, k * half)
    for k, level in enumerate([0] + [(byte >> i) & 1 for i in range(8)] + [1]):
        sim.drive("rx", level == 1, start + k * bit)

sim.drive("rx", True, pp.START)                  # the line is idle high
schedule(0xA5, 1e-6)
stop = sim.run_until(pp.Wait.rise("dv"), stop=1e-3)
assert stop.reason == "wait"                     # not the stop: a byte arrived
assert sim.read("byte") == 0xA5                  # read at the instant dv rose
sim.run()                                        # on to the end
```

Nodesets and Monte Carlo distributions are given by path in the same way:
`project.session("tran", nodeset={"x1.q": 0.6})`,
`project.monte_carlo("yield", draws=200, vary={"r1.r": pp.normal(rel=0.05)})`.

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0801` | A host operation names a path that is not in the metadata (§21). | host |
| `E0802` | A `set` gives a value of the wrong type, or one that fails the param's `where`. Refused. | host |
| `E0803` | A `set` of a structural param during a run, of a param of an elaboration-value type at any time (rule 7), or one that would change the structure of an extern module. Refused. | host |
| `E0804` | A host drive of a carrier of which the host holds no drive (rule 1). | host |
| `E0805` | A subscription to a stream after the run has started (§21). | host |
| `E0806` | A host action, a wait or a stop (W5) for a time already past, an action or a stop later than the end of the analysis, a continuation to a time that is not later than the last instant, or a scheduled write of a leaf of a composite param. | host |
| `E0810` | A run starts with a node port of the top that has no host source (rule 1). | host |
| `E0811` | The top module is a module with a result, whose operands the host cannot drive as a source (rule 1). | elaboration |

A path no node or carrier has is `E0801` in a wait, a `force` or a read as well, and a value or an
edge that does not fit the carrier is `E0802`. Four refusals are the implementation's own codes
(§0.3 rule 7):

| Code | Condition | Phase |
| --- | --- | --- |
| `P0010` | A `release` of what is not forced (rule 3); `gnd` named as a node to force; a wait or a stop given to an analysis that is no transient; a `fourier` run that ends before one period. | host |
| `P0012` | The state of the session does not take the call (W10). The message names the call, the state and, for a failed session, the failure. | host |
| `P0013` | A `force` of a node the host did not name before the run. | host |
| `P0014` | A wait on a carrier or a stream, or a `force` of a carrier, in a run that started with instances fused into one unit (ABI §9.2). A run that starts with a wait, a stop or a forced carrier fuses none. | host |

> **Amendment.** (question 42, decided 2026-12-24 by delegation) §23: `P0010` is the code of a request the run cannot serve, a `fourier` that `finish` ends in its first period included.

### 23.2 Optimization

The language already states an optimization problem; the host solves it.

| Piece | Where |
| --- | --- |
| variables and bounds | params with `where` (§8.1) |
| objectives | `target` margins (§19), maximized |
| constraints | `target` margins kept at or above zero; `require` as pass or fail |
| gradients | `∂(record)/∂p` and the sensitivities of the printed signals for every gradient param (§21), across events as in §23.3; a search follows them with `method = "gradient"` (rules 8 to 10) |
| yield | Monte Carlo draws (§23.1.5) |

1. An **objective** is a `target` the host maximizes. A **constraint** is a `target` the host
   keeps at or above zero, or a `require`. Which role a `target` plays is the host's choice;
   the model writes only the margin.
2. A target is one instance's: its path is the instance's, then its name. A bare name that
   several instances write means the worst of theirs, and a path names one.
   The host keeps each target's last record of a run (§22.6). That record is the value of the
   objective or constraint for the run.
3. A `require` record is a pass or a fail (§19): its `pass` field is a `bool`, and there is
   no third verdict.
4. A `fatal` record ends the run (§19).
5. The host reads a param's `where` as its bounds. A candidate that fails a `where` is never
   simulated (§23.1.6).
6. Varying a structural param re-elaborates (§8.1.2); it has no gradient (§23.3.6).
7. A candidate of a yield has its yield, the share of its draws that pass (§23.1.5), and is
   feasible when one of them does. A search whose best yield is 0 found no design, and fails.

   `method = "nelder-mead"` ends when every vertex of its simplex is within `1e-6` of the best in every coordinate, a
   coordinate being a param as a share of the distance between its two bounds, or else as a multiple of the magnitude of
   its start (of 1 for a start at 0). It then tries a ring of candidates around the best, and a new simplex from it. The
   new simplex makes progress only when its best candidate ranks above the one before and differs from it by more than
   `1e-6` in some coordinate: a better rank nearer than that is what the runs cannot tell apart. The candidate is kept,
   and the search ends.

8. **`method = "gradient"`** searches along the gradients of the margins (§23.3). It searches
   the box of `nelder-mead`, from the same start, and ranks candidates the same way: a feasible
   one above an infeasible one, and any that ran above one that did not; among feasible ones by
   the score `combine` gives, among infeasible ones by the sum of what their constraints miss.
   Each candidate is one run, differentiated by every param of `vary` besides those the request
   names, and it keeps the stream `checks` whatever the request keeps, for the search alone: the
   host is shown the streams its request keeps. At the best candidate so
   far the margin of each instance that writes a target is taken as a line, and the next
   candidate is the point of a region around it where the lines promise the highest score with
   every constraint met, or, where no point of the region meets them all, the smallest sum of
   what they miss. A constraint is held inside its line by a reserve learned from what the line
   last promised too much. A better candidate becomes the place of the next lines: the region
   doubles when it gained at least three quarters of what was promised, and halves otherwise. A
   candidate that is no better halves the region. The first region is 0.25 of each coordinate.
9. The search ends when the region is smaller than `1e-6` of each coordinate, or after
   `max_iterations` candidates, the start among them. What it finds may be a local optimum, as
   with `nelder-mead`. A start that does not run ends the search there. A search that judged no
   candidate but its start, where the score has no slope, ends `flat`, not `converged`: the lines
   cannot tell a least from a most there.
10. **What `method = "gradient"` refuses.** A param of `vary` that has no gradient is `E0809`
    before any candidate runs. `objective = "yield"`, a count of draws with no derivative, an
    analysis other than `op`, `dc` and `transient`, and a start whose margin or slope is no
    finite number are each `P0010`. So is a margin whose derivative the run does not carry,
    which ends the search at once. A candidate with no gradient (`E0807`, `E0808`) halves the
    region at the last candidate that had one; when the region reaches its smallest size there,
    or the start had none, the search ends with that diagnostic, even when an earlier candidate
    met every constraint.

> **Resolution**. Rule 8's sum of what is missed, its reserve, its line per
> instance, and its end with the diagnostic of rule 10 are choices of this specification.

> **Resolution.** Rules 3–4 state how a host counts records: each `require` is counted as a
> pass or a fail, and a `fatal` ends the run.

```python
best = project.optimize("size", vary=["w", "l"], objectives=["gain_db"], constraints=["ipk_lim"])
# derivative-free (`nelder-mead`); `method="gradient"` follows the gradients of the margins
```

### 23.3 Gradients across events

A mixed-signal trajectory is piecewise smooth in its params. A **sensitivity** is the
derivative of a quantity of the trajectory with respect to one gradient param `p` (§21). A
**gradient** is the sensitivity of a record's real field, `∂(record)/∂p`. A run computes them
for the params its key `gradients` names (§23), after an `op`, at each point of a `dc` sweep
and along a `transient`. Both are defined piece by piece:

1. **Between events**, sensitivities are those of the solver's equations, forward or adjoint.
   Along a transient they are forward: every accepted step is differentiated as it was
   computed, with the run's own steps and integration method, along the motion of everything it
   reads, the two ends of the step in time included.
2. **A located event moves with the params.** For a crossing of `e` at `t*`,
   `dt*/dp = −(∂e/∂p) / (de/dt)`, where `∂e/∂p` includes the state's own sensitivity. At `t*`
   the state's sensitivity jumps by the change of the right-hand side across the event, times
   `dt*/dp`: the **saltation correction**. Across a jump (§15.2) the sensitivities of the
   states are carried by the step that reads it, as the states are (§15.2.10). The step after
   an event starts at the moving time and takes the motion up whole: nothing of it is carried
   past that step. Several events of one instant move together when one caused the other, and
   their corrections apply in microstep order.
   - **2a.** A crossing in the step that reads a jump is not located (§15.2.4,
     §17.3 rule 7): its event is at the end of that step. Its `dt*/dp` is not taken there. It is
     `−(∂e/∂p) / (de/dt)` at the crossing itself, where the solution of the circuit that starts
     the step, with the jump taken, meets the level; `∂e/∂p` is at that time, held fixed, and
     counts the motion of the start of the step. Where the step is solved again with what that
     event changes in force from its start (§15.2.4), the sensitivities are those of an event at
     its own place in the step, and the saltation correction is taken there. A crossing that only
     the step solved again makes is an event of the same instant.
3. **A scheduled time moves by its own derivative.** An `at` or `after` time computed from
   params has `dt/dp` equal to the derivative of the expression that gives it. The end of the
   analysis, a time the host names and a point that step control chooses do not move.
4. **A commit of a real value carries the sensitivity of the expression committed, taken at
   the commit's instant.** Its slope times `dt*/dp` is added when that instant itself moves
   (rule 2). A value of any other type has none: it acts on a record only through the times
   of the events that change it. The same rule gives the periodic small-signal response of
   §16.3, with the perturbation in place of the param.
5. **Where no gradient exists**, the host gets a diagnostic naming the event instead of a
   number: a **grazing crossing**, or an event that appears, disappears or changes its order as
   a param moves.
6. **A param that only selects** (`match`, `if`, generation), or only feeds discrete values
   that are not real, has no gradient. The dependency analysis of §21 finds these, and the
   host is told which. Neither has a structural param, a param an initial value reads, itself or
   through a param derived from it, a param that is no `f64`, a param of an
   `extern "osdi"` instance, or one the session excludes (`exclude_gradients`). A run that asks
   for the derivative by such a param is refused before it starts (`E0809`, naming the param and
   the reason); an entry of `exclude_gradients` that names no param is `E0801`.

**What a run gives.** For each param of `gradients`: the gradient of every real field of every
record, and the sensitivity of every printed signal, at each point of `op` and `dc` and on each
row of a `transient`, where it is the derivative at the row's time, held fixed. In a composite
value each float leaf is one field. A table adds, for a signal and a param, a column
`d(<signal>)/d(<param>)`, both by their full names; the table of an `op`, whose rows are the
signals, adds `d(value)/d(<param>)`. Each point of a `dc` sweep has its own entries. A run of a
batch (`sweeps`, `mc`, `optimize`) takes `gradients` as a lone run does, and each of its points
gives its own. A `dc` run may differentiate by the param it sweeps: the derivative at each point
is that of a shift of the whole sweep, and a real carrier that keeps a value committed at an
earlier point keeps its sensitivity too. A field that holds no value (a `None`) has no
gradient, and that is not 0. A `sens` run gives the sensitivity of each printed node and flow by each param of
`wrt` at the operating point: the one `op` gives by the params of `gradients`, missing and refused where that one is.
A value that is not a float has none: it acts on a record through the times of
the events it causes. A param that reaches a device only through a param another instance
derives from it has the derivative of the whole chain. Where a derivative cannot be given, the
diagnostic stands in the place of the number, and it is never 0.

An entry is known only to the rounding of the run. Where a change of the param by
its own size would move a solved value by about the rounding of that value or less, the derivative of
the value may be noise of the solve, and it is printed as computed: a value the param does not move may
have one that is not 0. What is computed from the value carries that noise times its own slope, so a
margin that divides a small difference of such values by a small number may have a derivative far over
the rounding of the margin that is noise all the same. No mark tells it: compare the derivative of the
solved value, times the param, with the rounding of the value.

**Where the diagnostics apply.**

- **Grazing crossing** (`E0807`): a located `cross` of `e` whose `t*` lies within its `ttol` of
  an extremum of `e`, that is, `|de/dt| <= |d²e/dt²| · ttol` at `t*`.
- **Events** (`E0808`): an event that would appear or disappear, as when an extremum of the
  expression of a `cross` lies within what a relative change of `1e-6` of `p` moves it; two
  events that would change their order, as two commits due at one instant whose due times move
  differently; and a reaction whose commits change, in number, statement or a value that is not
  real, when its reads move with `p`.
- **A crossing in the step after a jump** (`E0808`): the first step after a jump, and the first of a
  run, is looked at as a whole, since no slope before it says how `e` bends. Where the step does not
  resolve whether `e` touches its level, or `e` passes it and comes back inside the step, the
  diagnostic says that it cannot be told. How far a wave may be from what the step
  shows of it is an estimate, not a bound. A crossing whose own reaction makes the jump keeps its
  derivative, also when the jump throws `e` back under its level and `e` is over it again at the end
  of the step. `E0807` applies as above where the crossing lies within its `ttol` of an extremum of
  `e` in the step. A wave that turns and turns back between two stages of one step leaves no trace in the
  values of the run, nor here.
- **A derivative the step does not resolve** (`E0808`): in the step after a jump,
  where the solver estimates that the error of `dt*/dp` (rule 2a), or of the motion the event gives a
  charge, is over `1e-4` of it. It is an estimate, not a bound: where the step is long beside a time
  constant of the circuit, as under loose tolerances, the error may be larger. Events that fire at the
  end of one such step are of one instant: a param that moves them apart has no derivative there.
- The derivative of a located crossing is taken where the event landed, up to `ttol` after the
  crossing. Near an extremum of `e` its relative error is about `ttol` over the time to the extremum.
- **An expression that stands on its level** (`E0807`, `E0808`) has no derivative of
  the time it leaves it, and what its event would write has none, even where the reaction would write
  nothing. `slew` (§22.2.10) waits for its output to meet its operand again, and their difference is 0
  while the output follows. So once the output of a `slew` has left its operand, what reads it has no
  derivative by any param that moves the two apart.
- Of a crossing that grazes or cannot be told, only the params that move something `e` reads lose the
  derivative.
- **A value on a corner or a jump** (`P0010`): what any body writes, a reaction, a
  definition or an `analog` block, where it jumps or turns a corner has no derivative by a param that
  moves what it reads, also when the param moves it by less than its rounding.
  - The number stays where the two sides have the same derivative, to `1e-6` of it, where the param
    does not move the value across the corner (a tie nothing moves, two values that meet and move
    alike), and in every result the corner does not reach.
  - In an `analog` block the sides are looked at along the motion of the whole solution, up to
    `1.6e-8` of the value of what moves: a corner that near is told as one the value stands on. A
    jump of less than `1e-6` of the value is not told, nor is a difference between the sides that is
    less than the rounding of the solve in every unknown.
  - On a row of a `transient` the loss is of that row, unless a term keeps the value for a later step
    (`ddt`, `delay`, `delay_within`, `convolve`, `last_accepted`): what that term gives then has none to the end of
    the run.
- A diagnostic replaces the number of every record and signal that depends on the named event,
  through whatever reads it, and of no other: the rest of the design keeps its numbers. The
  equations that a missing carrier or a missing event time reaches are those of its connected
  block.
- The `cross` or event a diagnostic names begins with the path of the instance whose body holds
  it; what follows the path is not guaranteed.

**What has no gradient yet.** Each is refused by name with `P0010`, and none is given as 0.

- An array of carriers that hold a real, printed whole, when it is longer than the arrays the
  default table shows (1024 elements): the request is refused before the design is built, naming the
  array and its length. One of its elements is printed with its derivatives.
- A reaction that carries `IRREVERSIBLE` (a firmware, ABI §8.5) and writes a real carrier that a
  gradient would cross: it cannot be called again to be differenced. The run goes on, and what the
  reaction writes when a value it reads moves has no derivative, naming the instance (**PARA
  REVISAO**).
- A real carrier of type `f16`, `f32` or `f128` that a sensitivity reaches, and a moving read that
  reaches a value of digital code through a cast to one of them. The cast itself carries the
  derivative (§14.2.3), but the run finds that of digital code by calling it again with what it reads
  moved a little, and there the cast rounds the move away. What is written there loses its derivative
  by each param that moves what is read, naming both, and by no other param: a cast nothing moves
  costs nothing.
  - This holds in a reaction, a definition, a `resolve`, a delay and the time of an `at`; for an operating-point
    variable; and, in an `analog` block, for the kernel of a convolution and
    `others()`. A param derived from the one asked through such a cast is refused before the first
    solve. A carrier that holds a real beside a float of another width moves as a whole.
  - Everywhere else in an `analog` block a value that follows a param, a potential, a flow, the time or
    a carrier through such a cast has the derivative it would have without the cast, computed in the
    precision of the cast: the slope of a contribution read through an `f32` agrees with that of the
    same contribution in `f64` to single precision.
  - A reaction or a definition that reads a value with no derivative loses all it writes by that
    param, since the value may choose what it does. A PWM controller that sets its gate from the
    output, and also commits an `f32` copy of the output, keeps the derivative of the gate; one that
    reads that copy back loses it.
  - A cast to an integer, a logic value or a condition is a true 0.
- `prev()` of a real carrier, or of one element of an array of them, in an `analog` block, once the
  carrier has moved with the param; and a param of `gradients` that reaches an `analog` block by
  its bits or by `prev()`.
- A value that jumps or turns a corner where the param is, whose derivatives on the two sides differ,
  in any body: a reaction, a definition or an `analog` block. No one number is the derivative there.
- A `limit` whose limiter proposes no value, when a param or a carrier moves its input.
- A real that moves inside a variant of an `enum`.
- A delay whose `td` moves with the unknowns of the circuit, or that is 0 and moves at a jump; and
  a param derived from the one asked that jumps, or has a corner, at the value it has.
- A real field of a `trace`, which no reaction commits: the diagnostic stands in its place.
- A `set` or a `replace` of a param, a `force`, a `release`, and an analysis at the transient's
  last instant that asks for gradients (§23.1): a param with two values in one run has no single
  derivative, and a force cuts what it holds from the params. A host source is changed by a `set`
  of its param, so that is refused too. A drive of a port is not: what the host gives is a
  constant, with derivative 0, at a time that does not move.

**What the run cannot see.** A device written by hand against the ABI says nothing of its own casts. One
that rounds a real to `f16` or `f128` inside its code has the derivative 0 there, with no diagnostic:
the ABI holds these two as unsigned integers, which have none (ABI §7.2). An `f32` that such a device
writes to a net is seen, by the type of the net. The same holds for the bits of an `f16`, or of another
float narrower than the value it rounds, sent over a net of an integer type: the net carries an integer,
and what is made of it on the other side has the derivative 0.

A run that suspends and goes on (W1) keeps its sensitivities: the pause changes them no more
than it changes the values.

**Rule 4 in detail.** Let a reaction at instant `(t*, n)` execute `q <- x`, with `x` of type
`f64` and `q` a discrete carrier of a real type.

| Symbol | Meaning |
| --- | --- |
| `∂x/∂p` | the derivative of `x` at the fixed instant, through every probe, param and real carrier `x` reads |
| `ẋ` | the time derivative of `x` along the solution the reaction reads (§15 step 3.3: the solution at `t`, solved in step 1) |
| `dt*/dp` | how the instant moves: rule 2 for a located crossing, rule 3 for a scheduled time, 0 for a fixed time |
| `s_q` | the sensitivity the carrier `q` holds |

- **4a.** The commit sets `s_q = ∂x/∂p + ẋ · dt*/dp`. A reaction is a function of its reads
  (ABI §8.5), so an implementation may take both terms at once, by a difference of the reaction along
  the motion of what it reads; the commits of those calls reach nothing.
- **4b.** `q` holds `s_q` with its value, from the instant the commit applies until the next
  commit to it applies. A discrete carrier is still constant during every solve and has no
  small-signal response around an operating point (§5.1.2).
- **4c.** Every reader differentiates through `q` with `s_q`. `analog` adds
  `(∂/∂q) · s_q` to the sensitivity of each contribution that reads `q`. A reaction's
  expression over `q` carries it by the chain rule into its own commits. A real-valued
  definition and a real-valued `impl Resolve` of a summing nature the model declares (`sum`, §22.3) carry it the same way.
- **4d.** A delayed commit `q <- x after d` carries the sensitivity taken at the instant the
  commit was made. Its due time moves by `dt*/dp + ∂d/∂p` (rule 3).
- **4e.** A settle commit (§15) carries `∂x/∂p` at its time point. The time point does not
  move with `p` unless it is an event time, so `dt*/dp` is 0 for a step chosen by step
  control. The step after an event takes its motion up whole (rule 2), so this holds at every
  later point.
- **4f.** A commit of a non-real value (`bool`, an integer, an `enum`) sets no sensitivity.
  Its effect on a record is the motion of the event times it causes, by rules 2 and 3.
  `bit <- v(x) > 0.0` carries none; the edges that `bit` later causes move.
- **4g.** A `Logic` or an `Option` carrier has no sensitivity. A `Logic` reaches a real
  expression through a function that returns an `f64` (§3.3.6), and that expression carries
  the sensitivity of what it reads. A real that moves inside an `Option` is a real inside a variant
  of an `enum`: what reads it is refused by name (`P0010`), and never given 0.
- **4h.** In a periodic small-signal or periodic noise analysis (§16.3) the same rules hold
  with the perturbation phasor in place of `dp`. A real carrier then carries the perturbation
  committed to it and event times move with it. `SampleHold` (§12.1) has its zero-order-hold
  response this way, with nothing written in the model.

> **Amendment.** Rule 6: an initial value moves with the params it reads (§5.1.9), and through it all that
> the run starts from: of a capacitor `c` that discharges into `r` from `= v0`, `d v(t)/d v0` is
> `exp(-t / (r * c))`. An implementation that computes the initial value at elaboration does not carry that
> motion, so a request for the derivative by such a param is refused (`E0809`), in every analysis, and never
> answered without that share, by `sens` as by `gradients`.
> Decided under the user's delegation, 2026-12-24; pending user review.

> **Resolution.** "Real type" in rule 4 is a float type (`Float<N>`). In a composite value,
> each float-typed leaf carries its own sensitivity and every other leaf carries none. Only
> `f64` carries one yet: the other float widths are refused above ("What has no gradient yet").

> **Resolution.** The side of `ẋ` in 4a is the one the reaction reads: for `n = 0` the left
> derivative at `t*`; after a jump, the derivative of the right value. Rules 4b–4g are stated
> here as consequences of rule 4 and of differentiation through the readers.

> **Resolution**. `last_accepted(x)` carries along a trajectory the sensitivity
> of `x` at the previous accepted point (§14.15.10). The refusals of "What has no gradient yet",
> and the thresholds of `E0807` and `E0808`, are choices of this specification.

**Dynamic semantics.** Computing sensitivities **MUST NOT** change the trajectory: values,
event times and records are those of the run without gradients. A run that names no param in
`gradients` computes none. What a run keeps for them grows with the number of params and the
live state of the design, never with the number of steps.

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0807` | No gradient: a grazing crossing, `t*` within `ttol` of an extremum of the crossed expression. The diagnostic names the `cross` and `t*`. | host |
| `E0808` | No gradient: an event appears, disappears or changes its order as the param moves, or the step after a jump does not resolve its motion. The diagnostic names the event. | host |
| `E0809` | A gradient is requested with respect to a param that has none (rule 6), or that the session excludes. | host |

`E0807` and `E0808` replace the number for the records that depend on the named event.
The implementation's own `P0010` covers what has no gradient yet.

> **Amendment.** (question 1, decided 2026-12-24 by delegation) §23.3: a gradient passes a cast to `f16`, `f32` or `f128` inside an `analog` block, where it was refused with `P0010`.

**Example.** For `Comparator` (§13) with `inn` at a threshold `vth`, the edge time solves
`v(inp)(t*) = vth`. So `dt*/dvth = 1 / v'(inp)(t*)`: the edge moves by the threshold change
over the slew rate (rule 2).

| Reader of the edge | Receives | Rule |
| --- | --- | --- |
| a `Bit<f64>` that samples `v(x)` at that edge | `∂v(x)/∂vth + v'(x)(t*) · dt*/dvth` | 4a |
| a node that the edge switches, through a `D2A` | the saltation correction at `t*` | 2 |
| a `Bit` set by the edge | nothing; later events it causes move by `dt*/dvth` | 4f |
