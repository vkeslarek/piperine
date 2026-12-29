# Findings of the lane `behavior`

One section per finding: the item, the smallest program, what the rule says, what happens. The case stays as the rule says.

## Low (loud): an `ac` run without `print` is refused when the top has a discrete carrier

Item: no rule of Part IV; the host's default selection (Part VIII). Program:

```msl
module Top() { signal a: Electrical; signal gain: Bit<f64> = 2.0; }
analog for Top { v(a) +> gain * ac_stim(1.0); }
```

Run: `ac` from 1 kHz to 10 kHz, one point a decade, no `print`. Expected: the sweep of the nodes and flows, the carrier having no phasor. Seen: `E0801`,
"`Top.gain` is a discrete net or a param: an `ac` run prints nodes and flows, which have a phasor": the default selection takes the carrier and the run
then refuses its own choice (`Probe::defaults`, `Session::probes_of`). `cases/behavior/14_3_2_small_signal_sweep.msl` names its `print` entries.

## Open, waits for the user: `ddx` differentiates through the result of an instance (14.2.3, 14.14.4)

```msl
module Squared(x: Electrical) -> f64 { v(x) * v(x) }
module Top() { signal g: Electrical; signal o: Electrical; let squarer = Squared(g); }
analog for Top { v(g) +> 3.0; v(o) +> ddx(squarer + v(g), v(g)); }
```

§14.2.3: "the result of any other instance are constant", so `v(o)` = 1. Seen: 7, and `ddx(Squared(g), v(g))` = 6, `op`, no diagnostic. The sentence would give 0 for
a value that moves, against "No form yields a silent 0" of the same rule and against §8.3.16. The coordinator's ruling: no compiler change, neither value pinned.
Recommendation: a result that reads the caller's nodes carries their tangent; a result with memory (`idt`, `delay`, `convolve`) stays constant to `ddx`. What
was seen follows that division: a result that places a module and one read through two levels carry the tangent; the results of `idt`, `delay` and `convolve`
are constant; `delay` by zero carries it; a `ddt` result is `E0459`.

## Closed, a clash of wording for the user: a `cross` written only in a reaction body or a guard (13/22)

Reported as never located; wrong. The crossing is located (a time point stands at its instant). The read in `on settle()` is false because Part V §15 says
that in the settle phase the only primitive event that has fired is `settle`; in a reaction of the crossing's microstep it is true, written there, through a
`fn` that gives an `Event`, in a loop and in a guard. `13_22_crossing_written_in_a_reaction.msl` holds both. For the user: §13 rule 22 says "the read is true
exactly at the instants that crossing is located", and the settle phase of such an instant reads it false (§15).

## Low: a `cross` under a guard that is false is located all the same (13/5, Part V §17.3 rule 5)

Case: `13_05_guard_of_a_discrete_carrier.msl`, red. `on cross(x) && shut` with `shut` false: a time point stands at the crossing. §13 rule 5: "A guard made
only of discrete carriers also tells the solver not to locate the crossing while the guard is false". The cost is a time point; no value differs. §13 rule 22
("located by the solver whether or not an `on` waits on it") pulls the other way for a crossing written under such a guard.

## Loud: a named event of a child's `analog` block in a head is an internal error (13/22)

`module Child(x: Electrical) {}  analog for Child { let c = cross(x); }`, and in the parent `on child.analog.c { ... }`: `P0004` "internal error: this call as
an event reached lowering". The same with `let t = at(2n);`. The `let` alone is accepted.

## Loud: a record written under a condition that reads `now()` does not build (11/20)

Case: `11_20_trace_under_a_condition_on_the_time.msl`, red. `analog for Top { v(a) +> 1.0; if now() > 0.0 { emit("late"); } }` checks, and a transient fails in
`rustc`: `E0425 cannot find value time_ in this scope` and `E0308` in the generated `terms_block`.

## Low (loud): the flow of a branch with no contribution, read in a module that has no `analog` block

`module Flowing(x: Electrical) -> f64 { i(x) }`, placed: `E0353` "no unknown holds the flow here". §11 rule 4: a branch with no contribution has zero flow.

## Low: a function value with one known leaf is called like the function it is (14.2.1)

`let slope = |x: f64| ddx(x * v(a), v(a)) + k as f64;` made and called in a `while` of the run is accepted (the value is right), and so is a `ddx`-holding
recursion through `let again = recurse;`. §14.2.1 gives `E0416` and `E0126` for function values; whether a directly called local is one is for the text.
