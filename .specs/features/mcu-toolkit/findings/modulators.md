# Findings of the lane `modulators` (T29 to T34)

`cargo check --tests --examples` of `piperine-mcu`, `piperine-mcu-fixtures` and `piperine-api` ends with no error and no warning. No
test of the lane has run: the expected values were worked out by hand. The buck's analog stage, and the correction the
firmware makes, were tried with the trunk binary and ideal gate drives (below).

## PARA REVISÃO

**PWM**
- The counts of a period are the clock over the frequency, rounded down: the real period is `counts / clock`.
- A plain timer is prescaled by the least divider that keeps the counts at 65535 or under. A power timer was
  given none and refused a frequency under clock / 65536; the join gave it the same rule, for the chip's own driver has it.
- The "next boundary" is strictly after the write. A duty written before an output first runs is in force at once.
- The duty is compared continuously: one updated in mid-period acts on the rest of that period.
- `set_frequency` keeps the duties in counts, not in per cent.
- The timers' counters start at the first `configure`. The key of the shared `PwmTimer` is k for `Timer` k and `timers + k` for
  `PowerTimer` k (`Simulated::pwm_timer`), agreed with the lane `converters`.

**Power PWM**
- The dead time in ticks is rounded up, and always delays the side that turns on, at enable too. A pulse shorter than its dead
  time does not appear.
- An idle level that is high waits for its dead time too, also after a break: at the break's tick both sides would be on.
  With the default idle levels, both low, both sides are off at the tick of the break.
- A compare event at or past the period is a panic of the firmware.
- The interrupt of an event is raised only once `trigger` or `source` was asked for it, since each costs a meeting with the
  solver. An `InterruptSource::Pwm` built by hand and never asked of the driver is not raised.

**Break**
- With no filter, a pulse that rises and falls within one instant trips.
- `clear` with the input still active trips again at the same instant, with its interrupt.
- A level already active when `break_input` is called trips at once, whatever the filter.

**Timers, capture, encoder**
- `PeriodicTimer::wait` forgets an end that came before the call: it waits for the end of the present period.
- The capture's counter counts from tick 0 of the run, not from the call, and wraps at 2^32.
- The high counts are the count of the fall less that of the rise, so with a prescale both are rounded down first.
- `break_input`, `capture` and `encoder` first wait for the solver to reach the firmware time (`Simulated::meet_solver`): the
  level they start from is the present one. No firmware time passes.

**The buck (T33)**
- The stage is the test's own, not the listing's `SynchronousBuck` of `msl-check-trunk/src/power.msl`: that one has no diode
  across its switches, so in the dead time the inductor's current has nowhere to go.
- The soft start is 4 counts a period for 60 periods; then one correction each 32 periods, a count for each step of the 8 high
  bits. A correction of one count each 8 periods (40 µs) was tried first: after a fast start it falls into step with the
  output filter's swing (136 µs) and the duty goes between 257 and 258 without end.

## Tried with the trunk binary

- The loop of the firmware in MSL on the same stage: the duty settles at 257 at 1.6 ms, and the codes from 2.0 ms on are 1540
  and 1541 (the set point is 1536 to 1551).
- The stage behind the tree's `Mcu`, its firmware a module in MSL: with 50 ns of dead time the input's peak is the inductor's,
  1.05 A; with none it is 60 A. The comparator trips at 2.5 A, the pad is high 7.0 ns later, and the peak is 2.506 A.
- The transient behind `Mcu` takes about 45 s for 1 ms here (68 steps a period), so the run of 2.6 ms is about 2 minutes. That
  is an estimate: the test itself has not run.

## Faults and limits met

- A small capacitance on a pad that drives makes the transient very slow. `Mcu` driving pad 1 and pad 2 into 1 pF, 50 ns of dead
  time, `max_step` 200 ns: about 250 steps of 1.6 ps after each change of a gate, 660 a period; without the capacitance 68. 1 nF
  is slower still. The cause was not looked for. The stage of the test has no gate capacitance for this reason.
- An `Mcu` whose ADC inputs are left unconnected fails at the first solve with `E0503`, a non-finite value at `Top.mcu.adc[1]`. The
  test ties each unused input to the ground by 10 kΩ.
- `Bench::set_level` sets a level and not the count of edges, so it does not wake a peripheral that watches the pad. The tests of
  this lane use tied pads.

## For the merge

- New types: `CountClock`, `EventSchedule`, `PwmSide`, `SideRequest`, `SideRun`, `SideEdge`, `SideState`, `PwmPeriods`,
  `PwmProgram`, `DutyPlan`, `DrivenOutput`, `ChannelTimer`, `SteadyPad`, `BreakWatch`. The guards have not run: a word of
  these that is not in the glossary has to be added there (`capture`, `duty`, `steady`, `countdown` are the likely ones).
- `CountClock` and `SteadyPad` are private submodules of `peripherals/pwm_timer/`, used by the timer, the capture and the
  decoder too: `peripherals.rs` was not the lane's to edit. They would sit better beside it.
