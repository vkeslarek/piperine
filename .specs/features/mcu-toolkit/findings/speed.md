# What a meeting, an edge and a pad cost

Commit d604ff66b, 2026-12-25. The machine was loaded by other lanes for the whole of it: load average 37.7 at the start and 38.2 at the end, up to
43 between. The numbers are the **user time** of the process, which the load moves less than the clock on the wall, but does move. They are
an order of size, not a reference.

## How it was measured

The build has the settings of `release` with two changed, because the profile of the repository (fat LTO, debug data) does not fit in the
6 GB of the lane; the profile itself may be faster:

```sh
CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_DEBUG=0 cargo build --release -p piperine-cli
# the same settings, then: cargo build --release -p piperine-mcu-fixtures --example mcu_idle
piperine run <design>.msl --top Top --analysis transient --stop <stop> --print '<one pad>' --csv out.csv
```

Each design runs once to fill the cache and then three times; a cell has the three, from the smallest to the largest. Each is run with a stop of
1 us, which is the cost of the start, and of 20 ms. A cost below is the difference of the two medians over the number of steps, less the 105
that both have.

## The runs

`alone`, `buses`, `short` and `pwm` are the generic chip, 64 pads, with the firmware `mcu_idle`, whose straps choose what it does.
`padsN` is no chip: N cells of `std::mcu::pad` beside each other, all driven by one square wave of 50 kHz.

| Design | What it does | Stop 1 us, s | Stop 20 ms, s | Steps in 20 ms |
| --- | --- | --- | --- | --- |
| `alone` | sleeps | 1.25 1.31 1.32 | 1.25 1.27 1.28 | 105 |
| `buses` | takes UART, I2C and SPI, and sleeps | 1.32 1.32 1.34 | 1.28 1.33 1.33 | 105 |
| `short` | the buses, and delays of 10 us for good | 1.26 1.30 1.32 | 3.96 4.04 4.06 | 2 001 |
| `pwm` | a PWM of 50 kHz on a pad with no load | 1.34 1.34 1.37 | 69.0 69.3 74.5 | 45 367 |
| `pads1` | one cell | 0.63 0.65 0.65 | 3.25 3.40 3.42 | 45 389 |
| `pads8` | | 0.66 0.69 0.72 | 10.6 10.7 11.0 | 45 389 |
| `pads16` | | 0.70 0.74 0.75 | 18.8 19.0 19.0 | 45 389 |
| `pads32` | | 0.79 0.79 0.82 | 37.3 37.5 38.4 | 45 389 |
| `pads64` | | 0.92 0.95 0.97 | 74.0 76.6 77.4 | 45 389 |

## What they say

- **Silence costs nothing.** With three buses taken and idle the run has the same 105 steps, and its time is that of the chip alone. The test
  `mcu_kernel::three_idle_buses_add_no_accepted_step` holds the count.
- **A meeting costs about 1.4 ms** on the 64 pads: 2.7 s over the 1 896 steps `short` adds. The number has in it the accepted step of the whole
  circuit, not the exchange with the thread alone; the two were not separated.
- **An edge costs about 34 ms** on the 64 pads: 68 s over 2 000 edges. One edge is 22 to 23 accepted steps, of 1.5 ms each: the step control
  follows the ramp of the pad, and every step solves and loads the 64 pads, 63 of which do nothing.
- **A pad costs about 25 us in every step**, and the cost is linear in the pads: 61, 220, 403, 811 and 1 670 us a step for 1, 8, 16, 32 and 64.
  The threshold unknowns of R1 are part of this; the measure does not tell them from the rest of the cell.

So a second of a 50 kHz PWM on the generic chip would take about an hour of user time, and the pads that nobody uses are most of it. A chip described with
the pads its board uses pays for those alone. What could make an unused pad cheaper is not part of this feature and has no owner yet.
