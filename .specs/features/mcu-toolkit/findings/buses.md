# Lane `buses`: findings

Written: T35, T37, T38, T39, T40. T36 was written after them by the author of `styles`. Nothing was run: no test, no guard, no `piperine` run.

## T36

- `I2cPhase` says where a slot is: SCL low, rising, set up for a repeated start, high. The high time counts from the instant SCL reads high.
- `timeout_us` counts from the release of SCL to the instant it reads high, whatever keeps it low: a target, or a pull-up too weak for the
  capacitance. Past it the transaction is `Bus`, at the first tick after it, with both lines released.
- SDA read low where this controller released it (a bit sent, its own not-acknowledge, the set-up of a repeated start) is `ArbitrationLoss`,
  and so is SCL pulled low by another in a repeated start or a stop. Nothing is driven from that instant on.

## PARA REVISÃO

1. **A period under two ticks is a panic** naming the peripheral, the value and the resolution (`BusPeriod::of`), not a
   `ConfigError`: `OutOfRange` cannot name the resolution (HAL-02). A rate of 0 is `OutOfRange`.
2. **Bus timing** not fixed by the design. I2C: low time is the period's second half, SDA changes half way into it, a
   start holds for the high time, a repeated start sets up for a low time, the bus is free a low time after a stop. SPI:
   leading edge half a period into a bit, trailing edge at its end, done half a period after the last bit.
3. **A blocking SPI write returns when the transfer ended.** It waits by the clock (`SpiController::start_timed`,
   `ends_at`), so a write inside the window wakes for nothing. `start` (polled and async forms) also wakes once at the
   end, at the instant of the last edge or half a period after it.
4. **An unread pad is an error, not a 0.** SPI MISO that never decided: `ErrorKind::Other`. I2C: `ErrorKind::Bus`. CAN
   RXD: `Other`. SPI target MOSI: panic.
5. **Methods added** to the skeletons (none changed): `SpiController::{start_timed, ends_at}`,
   `CanController::{accepts, send_fault, withdraw, has_received}`.
6. **I2C target**: lets SCL go half of the last low time after it sets SDA; an empty reply and a reply with no read
   waiting panic; a reply used up asks for another (`Read` again) and stretches.
7. **SPI target**: words of 8 bits; a byte unfinished at the deselect is dropped.
8. **CAN**: no error frame, no resynchronisation inside a frame, no joining a frame half way, an unbounded receive queue
   (never `Overrun`), a data length code over 8 is 8 bytes. A blocking `transmit` gives the frame up at its first fault;
   through `nb` it is sent again for ever, the fault kept once while it is the last thing received.
9. **Addresses** over 7 or 10 bits panic.

PARA REVISÃO of T36:

- A. SCL that falls before the high time is over ends it: the clock of another controller. The bit is read at that instant.
- B. A start waits when a line is low, or after a lost arbitration, until both lines were high for one period of this controller. A line that
  stays as it is past `timeout_us` meanwhile is `Bus`; every change of a line starts that count again.
- C. A start on lines that both read high goes at once, and the levels are those the firmware last met the circuit with. A controller that comes
  to a bus in the middle of another's transaction, in a high time with SDA high, breaks it: watching the bus at rest would tell, but an idle
  bus would then stop the firmware from running ahead. The other controller reads `ArbitrationLoss`, so it is not silent.
- D. A clock line that never had a level (no pull-up) is `Bus` at its first release, not after the timeout.

## Open: the pull-up criterion of T47 (raised by `wires`)

A controller that waits for SCL high (I2C-05) runs slower on a 100 kOhm pull-up at 400 kHz and, as SDA is released half
a low time before SCL, still reads right. Nothing fails but a `timeout_us` under the rise time (about 12 us). The success
criterion "the I2C pull-up test fails the driver at 100 kOhm" needs a mechanism the design does not give. Not tried.

## Assumed of the other lanes

- `FirmwareClock` runs a peripheral at each instant its `Attention` names, with the levels of that instant, and
  `touch` runs the peripherals (kernel T11).
- `SimulatedOutput::set_low`/`set_high` drive the pad with codes 0 and 1 (pins T22).
- The session tests need the core (T12, T14, T16) and the pins; they use `std::bus::{CanTransceiver, LineReceiver}`.
- The bit strings and CRCs of the CAN tests were worked with a script apart from the code, written from the standard's
  rules, not checked against a third implementation or a capture.

## Words the naming guard will ask for

`acknowledged`, `acknowledges`, `arbitration`, `crc`, `deselects`, `destuffer`, `ide`, `intermission`, `lsb`,
`neighbour`, `park`, `passage`, `priority`, `recessive`, `rxd`, `sending`, `serve`, `strap`, `transceiver`, `txd`,
`unscheduled`, `unstuffed`, `wakes`, `withdraw` (`crc`, `ide`, `lsb`, `rxd` and `txd` are glossary terms of CAN and SPI).

The list comes from a script over the lane's diff against `data/dictionary.txt` and `data/glossary.tsv`, not from the guard.

## Type-checked

Clean, no warnings: `cargo check -p piperine-mcu -p piperine-mcu-fixtures --tests`, `-p piperine-api --test session`,
`-p piperine-mcu-fixtures --examples`. Not built: `piperine-mcu` with other feature sets.
