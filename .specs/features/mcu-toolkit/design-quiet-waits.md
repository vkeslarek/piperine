# A wait that nothing interrupts should cost no time point (design)

Base: `v060/mcu-toolkit` (2d9004b00). Nothing here is built or measured by me; the numbers of the case are the
coordinator's. The step-control rules of the solver are not touched.

## The case, and the cause in the contract's words

A firmware polls `delay_ns(100)` while its UART waits for a start bit on RX: about 50 time points in each 5 µs, 110 000
rows in 21.5 ms, each the price of a whole analog step (`step-cost.md`).

1. The core's reaction `run` carries `IRREVERSIBLE` (`shape.rs`): its thread cannot be undone. ABI §8.5: the solver
   never runs it ahead of the accepted analog time. Annex D, "A transient step": an instant that fires an
   `IRREVERSIBLE` reaction is a **landing**, so the analog step must end on it. Every firing of `run` is a time point.
2. The firmware clock yields at every stop while any pad is watched (`clock.rs`, `advance`: `interruptible`, and
   `window()` gives the firmware time as the horizon). Its own rule says why: "no crossing is older than the firmware
   that is told of it". So each poll is a `wake` commit, a firing and a landing.
3. With no pad watched the same firmware runs ahead by `lookahead` (1 ms) and lands once a millisecond. The cost is the
   watch, not the delay.

## The rule: a watcher says how long after a crossing it needs nothing and shows nothing

The firmware does not read the RX pad. The UART does, and between a start edge and the centre of the start bit, half a
bit later, the UART needs no input and the firmware can see no change of it. A crossing told up to half a bit "late" in
firmware time is therefore told in time: nothing the firmware did in between could have been different. This is the
lookahead of a conservative discrete-event simulation, and it is exact.

**Each peripheral gives, with the pads it watches, a *latency*: the least time from a crossing of those pads to the
first instant at which it needs an input or changes anything a driver can read. While pads are watched the firmware's
horizon is the last meeting with the solver plus the least latency of the watchers, and never more than `lookahead`.**

- Latency 0 is today's behaviour, and it is the default: an edge interrupt, a capture, a break input, a quadrature
  decoder, an I2C or SPI target (its next need is the next edge), a conversion that is waited for.
- UART receiver, idle: half a bit (4.34 µs at 115 200 baud, 52 µs at 9 600). CAN, idle: from the edge of the start of
  frame to its sample point. Inside a frame neither watches a pad: it asks for instants, as now.
- The firmware runs its polls up to the horizon in one resume, with no solver call, and parks with one `wake` there.
  A crossing before it fires `crossed` as now; the peripheral is run with the instant of the crossing, which is behind
  the firmware time by less than its latency, and every instant it then asks for lies ahead.

Nothing of the ABI changes: fewer commits on `wake`, the same sites, flags and reads. What the toolkit asks of the
solver is unchanged.

## A wrong result in silence

The argument is exact only if each latency is true. Three locks:

- A peripheral run for a crossing that then asks for an instant not after the firmware time is already a fault of the
  run (`run_round`: "asked ... to run at tick ..., which is not after it"). A latency too long for the *needs* of a
  peripheral stops the run by name.
- A peripheral run for a crossing behind the firmware time may write no output before the firmware time: the bus of
  such a run refuses it (new fault, same form).
- For what a driver can *read*, no lock can be general, so each stock peripheral with a latency above 0 has one test:
  the same bench with every latency forced to 0 gives the same records and the same pad levels, tick for tick, for
  three phases of the start edge against the polls. A peripheral written by a user keeps 0 unless it says otherwise.

## Expected gain

Polls stop making time points: at most one landing per latency while the firmware only waits. In the case above,
215 000 polls become at most 4 954 landings at 115 200 baud (413 at 9 600), beside the circuit's own points. The rows
and the time of the run should fall to near those of the same board with the receiver off; T1 measures both ends before
anything is changed, and each task reports its own gain. Not helped, and said so: a firmware that reads a *pin level*
in its loop lands at every read, because it asks for the circuit at that instant (`mcu-cosim` SYNC-07, risk R1).

## The other road, recorded and not proposed now: no landing at all

To land at no poll, the solver would take its natural step past the wake and fire `run` afterwards, at its instant,
on the accepted solution. That is item 5 of `device-plugins/idea.md` ("cheaper wakes"). It needs an amendment of Annex
D (an `IRREVERSIBLE` firing that reads no continuous pin lands only when its commits do), and an answer for a firmware
that then writes a pad at an instant the analog step already passed: restore and retake the step without calling the
reaction again, with its commits replayed. The retaken, shorter step may locate a crossing the longer one did not, and
the replay is then of reads that no longer hold. It is a change of the owner's protocol with an edge that is hard to
close, for the landings the rule above leaves (one per latency).

## Risks

| Risk | Answer |
| ---- | ------ |
| A latency declared too long | The three locks above; 0 is the default |
| The firmware wrote outputs ahead and then its supply falls or it is reset before them | The same case exists today under `lookahead` with no pad watched; `reset.rs` removes the pending commits. One test with a watched pad |
| A handler or an `async` task waits for the same pad as the UART | The least latency rules: any watcher of 0 gives today's lockstep |
| Time points move, so analog values move in their last digits | Expected and within tolerance; the Book's outputs of chapters 31 and 32 that hold a UART are read again, and re-pinned exactly if they move |
| Isolated firmware (`isolated: true`) | The yield carries the same wake; one run of the exactness test in that mode |

## Tasks (Sonnet writes, Opus verifies; fewest tests for the most behaviours)

| Task | What | Test or measure |
| ---- | ---- | --------------- |
| T1 | The case as a bench (`test = false`): a 24-pad chip, UART idle at 115 200 baud, a loop of `delay_ns(100)`, 21.5 ms; firings of `run` by cause, rows, time; and the same with the receiver off | the numbers, in `step-cost.md`; no assertion |
| T2 | `Attention` gains the latency of its pads (0 by default); the UART receiver and the CAN controller give theirs; every other stock peripheral is read and stays 0, with the reason in its doc comment | one table test: the attention of each stock peripheral when idle |
| T3 | Clock: the horizon with pads watched is the last meeting plus the least latency, at most `lookahead`; a crossing behind the firmware time runs the peripherals with its own instant; the bus of such a run refuses an output before the firmware time | clock tests in the style of those there: polls under a latency of 100 ticks meet once per 100; a crossing at tick 37 with the firmware at 100 starts its frame at 37; latency 0 gives today's sequence of yields, tick for tick |
| T4 | Reaction: commits accepted up to that horizon; a resume whose instant is behind the firmware time | the exactness test: UART bench, latencies as declared against all forced to 0, three phases of the start edge, also once isolated and once with a reset while outputs are pending |
| T5 | Measure again (T1's bench), the requirement lines below without their mark, CHANGELOG 0.6.0, one sentence in the Book's chapter 32 where the three ways of waiting are compared | the gain, per task and whole, in `step-cost.md` |

## For the user

1. The rule itself: a peripheral's latency as part of the lockstep contract (exact, in the toolkit, no ABI change).
2. Whether the other road (no landing at all: an amendment of Annex D and of the owner's protocol) is wanted later.
   My advice is no, until a measured case remains after this one.
3. The Book's outputs with a UART may move in their last digits.
