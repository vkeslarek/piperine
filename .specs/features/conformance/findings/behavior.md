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
