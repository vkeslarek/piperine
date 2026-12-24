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

## High (silent): a `cross` written only in a reaction body or a guard is never located (13/22, §14.9)

Cases: `13_22_crossing_written_in_a_reaction.msl`, red. `on settle() { if cross(later) { ... } }`, the same through a `fn` that gives an `Event`, and
`on settle() && cross(x)`, in a transient with `max_step` 1 ns and the crossing at 6.5 ns: no time point stands there and the read is never true. The rule:
every crossing written in a design is located whether or not an `on` waits on it. Given to the solver lane.

## Loud: a record written under a condition that reads `now()` does not build (11/20)

Case: `11_20_trace_under_a_condition_on_the_time.msl`, red. `analog for Top { v(a) +> 1.0; if now() > 0.0 { emit("late"); } }` checks, and a transient fails in
`rustc`: `E0425 cannot find value time_ in this scope` and `E0308` in the generated `terms_block`.

## Low (loud): the flow of a branch with no contribution, read in a module that has no `analog` block

`module Flowing(x: Electrical) -> f64 { i(x) }`, placed: `E0353` "no unknown holds the flow here". §11 rule 4: a branch with no contribution has zero flow.

## Low: a function value with one known leaf is called like the function it is (14.2.1)

`let slope = |x: f64| ddx(x * v(a), v(a)) + k as f64;` made and called in a `while` of the run is accepted (the value is right), and so is a `ddx`-holding
recursion through `let again = recurse;`. §14.2.1 gives `E0416` and `E0126` for function values; whether a directly called local is one is for the text.
