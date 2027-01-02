# mcu-buses (chapter 31, "Talk to other parts"): notes for the tests

Base: `content.html` of `origin/mcu/join` (b63ed4b70), its chapter 42, with `tests/book/mcu_buses.rs`. Touched, not
rewritten. Every block ran with the firmware kit (b63ed4b70); sources in `/var/tmp/book-part4-work/src31/`, laid out by
`mk31.py`, run by `runs31.sh`. **All outputs must run again on the final tree.**

## Run again with the toolkit joined (2027-01-02)
Tree: branch `book-excellence/mcu`, the merge 06d8df7e2 of the new Book (5158187d8) with `origin/v060/mcu-toolkit`
(fab468b3b). Programs: `piperine` and `piperine-mcu` of that tree, debug build (`cargo build -p piperine-cli`,
`cargo build -p piperine-mcu --features runner --bin piperine-mcu`). The files that ran are in the repository, under
`tests/book/fixtures/mcu/`: `ws/` is one Cargo workspace with a crate for each firmware and target of the part (one
per stage where a chapter changes a file step by step) and the boards; `host/` holds the host programs. Where the
notes below name `/var/tmp/book-part4-work/ws` or the kit, read `tests/book/fixtures/mcu/ws` and this tree. Each Rust
file is kept as `<name>.rs.txt`, because the repository's guards read every `.rs` under `tests/` as code of the root
package; the tables below name the files without `.txt`. To run them: copy `ws/` out of the repository, drop `.txt`
from every `*.rs.txt`, point the `path` of `piperine-embedded` and `piperine-mcu` in the manifests at `crates/`, and
`cargo build --workspace --exclude bare-target` (`bare-target` must not build); a board that links
`../firmware/target/debug/lib*.so` needs `<board>/firmware/target` to be the workspace's target directory (a link,
not kept in the repository); the lone `.msl` files of `ws/` link `target/debug/lib*.so` beside themselves. Every
output block below is the standard output of its command, byte for byte.

| Block | Where | Command |
| --- | --- | --- |
| `i2c_4_7k` | `ws/sensor` (`thermometer-firmware`, `thermometer-sim`) | `piperine run read` |
| `i2c_100k` | `ws/sensor` | `piperine run read --param pull=100e3` |
| host `bus` | `host/bus.rs`, run in `ws/sensor` | a binary built against this tree |
| `i2c_timeout_10us_100k` | `ws/sensor-hasty` (`hasty-firmware`, `hasty-sim`) | `piperine run read --param pull=100e3` |

What changed on the page: the `limits` lines left the three output blocks; with the timeout and 4.7 kΩ the run now
equals the first one byte for byte, so the clause "but for the size of the firmware in its limits lines" is gone; the
goal box says "a second chip" for "a real module"; the Rust host program passes `HostValue::Real(ohms)`. The two runs
of the Try it printed the times the notes below give. `host/bus.py` ran too, with the Python host of this tree (`maturin develop --profile dev` into a venv of its own), and
printed the Rust program's text. The SPI fragment is built (`spi-firmware`), not run, as before.

## What changed for the tests
- The three lone files (`i2c_4_7k.msl`, `i2c_100k.msl`, `i2c_timeout_10us_100k.msl`) are one project `sensor` with one
  bench `benches/i2c.msl` and one run `read`; the pull-ups (`pull`, 4.7 kΩ) and the trace capacitance (`trace`, 100 pF)
  are params of `Board`. The output blocks keep their names (`i2c_4_7k`, `i2c_100k`, `i2c_timeout_10us_100k`); their first
  line is now `run read: ...`.
- The output blocks hold the analyser's records whole (32 bytes, 32 flags, `started`, `more`, `incomplete`): the old page
  cut them by hand with `…`. Everything else is the old text, value for value, but the `host=` bytes and the empty line
  before the table.
- Block order (17 `pre`): 1 firmware (unchanged), 2 **new** target `thermometer-sim`, 3 sensor model (unchanged),
  4 **new** `Sht4xFrame` (the rest of `examples/bench_supply/board/src/sensors.msl`), 5 **changed** the bench's head and
  board (the old fragment of six lines is its end, with `pull` and `trace` for the two values), 6 **new** `Piperine.toml`,
  7 command, 8 output, 9 **new** command with `--param pull=100e3`, 10 output, 11-13 **new** host scenario `bus` and its
  output, 14 the timeout line (unchanged), 15 **new** command, 16 output, 17 the SPI fragment (unchanged; built here in
  the wrapper of the old test, with `embedded-hal-bus = "=0.3.0"`).
- A test can put the bench together as the page says: block 5 up to its comment line, block 3 without its `use` line,
  block 4, block 5 after the comment. That text is the file that ran.
- With the timeout and 4.7 kΩ, the run equals the first one but for the flash `host=` bytes (checked).

## Host scenario `bus` (Python, Rust; project `sensor`, run `read`, param `pull`)
Prints, from both programs:

    pull-up  1.2 RC    first write done
      1.0 k   0.12 us    51.1 us
      2.2 k   0.26 us    54.0 us
      4.7 k   0.56 us    60.0 us
     10.0 k   1.20 us    72.8 us
     22.0 k   2.64 us   101.7 us
     47.0 k   5.64 us   161.9 us
    100.0 k  12.00 us   289.5 us

The page's rule, 49 µs + 20 × 1.2 RC, is within 0.5 µs of every row.

## Try it answer (run)
- `piperine run read --param trace=400e-12`: first `i2c.transaction` at 9.381294e-5.
- `piperine run read --param trace=400e-12 --param pull=1e3`: at 5.818284e-5.
The old Try it asked for "the largest pull-up that still lets the bus run at full speed"; the runs show no such value
(every pull-up costs its rise times), so the question changed.

## Dropped
- The paragraph on the toolkit's own tests and the drivers it does not know to pass.

## What the text does not settle (open in the specification of mcu/join)
- `std::bus` (§22.16, review row 9) has no answer: `I2cTarget`, `I2cMonitor` and the record `i2c.transaction` are shown
  as the program has them. The table of the other buses (`SpiTarget`, `UartEnd`, `CanTransceiver`, the monitors) and
  the paragraphs on SPI, UART, CAN and target mode state what the library offers and are **not run** on this page.
- "A weak pull-up only slows the bus, and fails only with a timeout" is accepted by the user (2026-12-24).
- That the controller stretches each clock pulse by the rise (and so the rule of twenty rises) is the program's
  behaviour, measured here.

## Findings
- `--param pull=100k` is refused: `E0802: Board.pull refuses the value 100k: it is not a number`. A value on the command
  line takes no SI suffix, where the same literal is a number in MSL. The page writes `100e3`. If the specification means
  suffixes to work there, this is a defect.
