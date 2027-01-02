# Lane `wires`: findings

T41 to T44 and T46 to T48 are written here; T45 (`peripherals/uart_port.rs` and its device
tests) was written after them by the author of `styles`.
Nothing below was run in Rust: the lane type-checks only. The MSL was run with the trunk binary (`std::bus` copied into
a small project), the models of T47 and T48 included, against hand-written controllers.

## Signatures of phase 1 that do not fit

- IO-03 asks `embedded-io` for `Other` "with the fault named"; the skeleton's `type Error = io::ErrorKind` has no room
  for a name. The port gives `ErrorKind::Other`; `embedded-hal-nb` names the fault.

## T45 (PARA REVISÃO)

- Every instant of a frame is counted from its start, so a rate that is no whole number of ticks is off by half a tick at most.
- A bit is sampled once, at its centre; a start bit that is not low there was a glitch and is no frame. Hardware takes three samples or more.
- A bit at neither level is `Noise`; a low stop bit is `FrameFormat`, before `Parity`. The second stop bit is not looked at. After a low stop
  bit the receiver waits for the line to be high, so a break is one fault.
- A full buffer keeps what it has and loses what comes: one `Overrun` stands for all lost in a row.
- A line that is low when the port is made starts no frame until it was high.
- Data bits above the frame's are dropped, as the hardware does.

## For review (PARA REVISÃO)

- `I2cTarget`: `address` is `u16` with a `ten_bit` param; `stretch` holds SCL after each ninth clock of its own
  transactions; a read past `reply` gives `0xFF`.
- `UartEnd` has eight ports (`tx, rx, vdd, vss, host_tx, host_count, received, count`), not the five of the sketch: a
  frame is sent at each change of `host_count`. The listings of the sketch, the benches `board.msl` and `fonte.msl` of
  `msl-check-trunk` and the Book (T71) need the new form.
- `UartEnd` records every frame (`rx`) and gives the part only the good ones; a byte driven while one is on the line is
  `fatal`; `rx` is only pulled low, so the line needs a pull-up.
- A new public module `std::bus::UartReceiver`, shared by the end and the monitor; T69 has to specify it.
- Record streams: `i2c.transaction` (bytes in chunks of 32, `more`), `spi.byte`, `spi.partial`, `uart.byte`, `rx`.
- `CanTransceiver` has a `hysteresis` of 0.2 V by default.
- A write to the UART never waits and never says `WouldBlock`: the queue has no bound (the design says nothing of one).
  `write_ready` is always true.
- `consume` past what `fill_buf` gave panics the firmware.
- T47, decided by the coordinator: a controller that waits for SCL runs slower at 100 kOhm and reads right. `spec.md`,
  the story's independent test and the success criterion, were rewritten.
  - Old (independent test): "changing the pull-up from 4.7 kΩ to 100 kΩ at 400 kHz turns the read into the driver's
    error."
  - New: "with a pull-up of 100 kΩ the read is still right and SCL runs far under the rate asked for, and with a
    `timeout_us` under the rise time it is the driver's timeout error."
  - Old (success criterion): "The I2C pull-up test fails the driver at 100 kΩ and passes at 4.7 kΩ, with the 30 % to
    70 % rise time within the transient's tolerance of 0.8473·R·C."
  - New: "at 100 kΩ without `timeout_us` the driver reads right with SCL far under the rate asked for, and with a
    `timeout_us` under the rise to 70 % (12 µs) it returns its timeout error; at 2.2 kΩ both pass, SCL slowed by its
    rise alone; the 30 % to 70 % rise time is within the transient's tolerance of 0.8473·R·C."
  - "Full rate" at 2.2 kOhm is not 400 kHz: the high time counts from SCL read high (T36), so a bit is 2.765 us
    (362 kHz); at 100 kOhm 14.54 us (69 kHz). Both hand values assume T36 keeps the low and high of 1.25 us; `vih` is
    the chip's 0.7.
  - The timeout error is `ErrorKind::Bus` (T36, lane styles).
- The rise of 30 % to 70 % is checked within 1 %, on the lines the probes see rise.
- The drivers' tests sit in the two named tests; `a_pull_up_too_large_is_the_drivers_error` holds `sht4x`, `ina219` and
  `w25q32jv`, `a_driver_of_the_old_line_runs_through_compat` holds `sht4x` 0.1.0, `ds18b20` and `pmsx003`.

## Traps found

- A counter that starts at 0 "changes" at the operating point: `on n.changed()` runs once at t = 0. In the sketch's
  `UartEnd` this made a phantom frame. Every counter here is guarded (`!= 0`, `!= sent`, `&& busy`).

## Depends on other lanes to run

- `tests/session/mcu_drivers.rs` places `std::mcu::GenericPackage` (lane pins, T24): it does not elaborate on this branch
  alone.
- The six driver firmwares need the I2C, SPI, GPIO and UART drivers (T45 among them).
- The words and rows the guards may ask for were not checked: no guard was run.
