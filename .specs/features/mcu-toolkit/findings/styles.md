# Lane `styles`: findings

T49 to T55. This file says what was decided where the plan was open, what the other lanes and the joint build must know, and what was not run.

## Agreements with the kernel lane

- `FirmwareClock::deliver` runs begin, handler, end at the firmware time, at no cost, with no borrow held while a handler runs; nothing when the firmware is released or unwinds. The clock calls it at the end of `call` and in `block_until` at each instant it stops at, never in `touch` nor `on_bus`. The outermost end of a critical section calls it too.
- `FirmwarePort::set_interrupt` is called by `deliver`; the message of a hang holds `inside the handler of the interrupt {source:?}`.
- The one yield is `SectionLock::lent(|| port.yield_until_resumed(..))`. While a section is lent, no handler and no other task of the same core runs; only another core of the library may.
- **At the merge `critical_section.rs` of this lane wins whole**: the kernel's is a stub that passes through.
- `wake_on` wakers are called at the raise, enabled or not, before the handlers, with no borrow held; each raise forgets them, so a future leaves its waker again at every poll.
- A crossing in the microstep a pad is first watched in changes the level and not the count: `ArmedEdge` takes a changed level with an unmoved count as one edge.
- `block_until` and `call` return at once on a released firmware, `done` possibly false: every loop here leaves.

## What the lane expects of others

- pins: `SimulatedInput::handle()` is over an `EdgeDetector` that is idle until `start` and after `stop`, `take` giving each edge once.
- wires (agreed): `received()` counts faults as well as bytes, so that an awaited read ends at a fault; `split` halves share one port. `UartEnd(tx, rx, vdd, vss, host_tx, host_count, received, count) { baud }` sends a frame at each change of `host_count`, only pulls `rx` low, and records `rx { byte, framed, parity_ok }`.
- converters (agreed): `cancel` accepts a finished request; `is_done` implies that `take` gives the round.
- buses: `start` raises the bus's source at its end; `abort` releases every line at the firmware time and drops the transaction.

- `EdgeDetector::start` through `handle().change(..)` arms at the level the firmware last met the circuit with: after running ahead, call `clock.catch_up()` (`pub(crate)`, `interrupts.rs`) first, as `asynch/gpio.rs` does. Pins asked to have this checked at the joint build.

## PARA REVISÃO

1. An enabled interrupt with no handler fails the run at its delivery, naming the source and the tick. On a chip it is a hard fault or a silent default handler.
2. A cause of a source that is not enabled is dropped. So an alarm already reached, or an edge before `enable`, is lost: enable first.
3. An interrupt armed on a pad makes every call a meeting with the solver: exact, and slower while it is armed.
4. Several devices on a shared SPI bus: a task that finds it held waits for its turn, in no guaranteed order (the first polled takes it).
5. An awaited conversion after the end of the run gives 0, as the blocking one does; nothing it drives reaches the circuit.
6. The polled `FullDuplex::read` with no word written is `ErrorKind::Other` and not `WouldBlock`, which would never end.
7. The random source has one seed for every core: two cores draw the same bytes.
8. A task of Embassy in a `static` stays spawned after the run: a second transient of one process gives `SpawnError::Busy`, which is loud. `isolated: true` clears it. This is a limit of Embassy's storage, not of the clock.
9. `embassy-time` must keep its rate of 1 MHz: another `tick-hz` feature stops the build.
10. A watchdog runs out at the instant of its timeout, before the firmware acts there; the tick before is the last to feed it on.

## Type-checked, and not run

`cargo check -p piperine-mcu -p piperine-mcu-embassy -p piperine-mcu-fixtures -p piperine-api --tests --examples` over the seven lanes merged: no warning. The MSL module of the session test passed `piperine check`. No test, no guard and no firmware ran.

Tests beyond the ones `tasks.md` lists: `an_awaited_edge_and_an_awaited_level_end_at_their_instants`, `an_awaited_transaction_moves_the_pads_as_a_blocking_one`, `a_dropped_transaction_lets_the_bus_go`, `a_task_that_waits_for_a_bus_gets_its_turn`, `a_watchdog_fed_on_its_last_tick_does_not_reset`, `a_calendar_counts_simulated_seconds_and_raises_its_alarm`.

## Commits

The trailer of 3865fd0b9 (T49) names Opus 5.6 and not 5.5. It was already pushed, so it stays.
