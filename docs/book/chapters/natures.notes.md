# natures (chapter 4, "Natures and carriers"): notes for the tests

This is `sample.html` of the feature, moved into the Book: the same text, `Chapter 4`, and the references by id in the
new order. Base: `content.html` lines 2111-2382 (old chapter 6). All runs repeated with
`/var/tmp/round4-check/piperine-r5` on 2026-12-25: the same numbers as the sample.

## Unchanged, byte for byte (tests stay)
natures#1 (the library's natures), natures#2 (signals), natures#3 (`alarm.msl`), natures#5 and natures#6 (the alarm's
command and output), natures#7 (`HotResistor`, `ThermalR`), natures#8 (`Shaft`, `Motor`, `Load`).

## New blocks
- **`hot.msl`** = natures#7 + the bench `Heater`. `piperine run hot.msl --analysis op --print case --print 'i(v1)'`:
  `Heater.case 4.270510e1`, `i(Heater.v1) -8.541020e-2`.
- Sweep: `piperine run hot.msl --analysis op --print case --sweeps v1.dc=1,5,10,20 --jobs 4`: header
  `run hot: op, top Heater, 4 points, 4 at once`, rows 4.990040e-1, 1.193064e1, 4.270510e1, 1.311738e2.
- **`motor.msl`** = natures#8 + the bench `Drive`. `piperine run motor.msl --analysis op --print shaft --print 'i(v1)'`:
  `Drive.shaft 1.333333e2`, `i(Drive.v1) -2.666667e0`.
- With `--param fan.friction=4e-3`: `5.714286e1`, `-4.571429e0`.
- **Refused on purpose:** `misread.msl` (`speed(p)` on an `Electrical` node): `piperine check` prints E0187 as shown.
  `twodrivers.msl` (two `out` ports on one `Bit`): E0220 as shown.

## Try it answers (all run)
- `--param sink.rth=10`: `Heater.case 9.629120e0`, `i(Heater.v1) -9.629120e-2`.
- `Pulldown(alarm_n)` for `Pullup(alarm_n)`: three records, `level=0 strength=Pull` at 0, `level=0 strength=Strong`
  at 1e-6, `level=0 strength=Pull` at 3e-6.
- No pull at all: `level=z strength=HighZ` at 0, `level=0 strength=Strong` at 1e-6, `level=z strength=HighZ` at 3e-6.

## Dropped or moved
- natures#4 (the hand-drawn stream table of the alarm, verdict `shown`): dropped, R6.
- natures#9 (`Stream`, `Slice`, "Bundles"): moved to `digital` (chapter 8) with its test
  `the_stream_bundle_and_its_slice_run`.
- The paragraph on `t.celsius()` and the sentence on an array of 2^32 carriers: dropped (no listing writes them).

## Waiting
- **The host box** (Python and Rust): "what is the highest supply voltage at which the rise stays under 60 K?", a
  bisection over `v1.dc`, after the sweep. Its place is marked by a comment in the file. It is written when
  `/var/tmp/book-kit` has its programs: nothing goes on the page that did not run.

- **Added (2026-12-25, asked by the user):** the natures of quantities inside a module, `Tracked`, `Charge` and `Flux`, after the
  declarations of the four natures for wires. Claims: each has a potential and no flow; the probes `charge` and `flux`; a tolerance each.

## Added (2026-12-25, asked by the user): "A function may take a node"

A new section between "What a nature says" and the motor. Kit: `/var/tmp/book-kit/piperine` (commit 8180cdbc0). Files as
run: `/var/tmp/lanes/book-nodes/n4/`. Six new blocks, natures#8 to natures#13; the blocks after them move by six.

- **natures#8** (`above_normal(p: Electrical)`, `heat(p: Electrical, n: Electrical, r: f64)`) + **natures#9** (`Element`,
  `Ramp`, `Inspector`, bench `Rated`): `rated.msl` is natures#8, `ThermalR` of natures#1, natures#9.
  `piperine run rated.msl --analysis transient --stop 20e-6 --stream look --print case --print-step 5e-6` (natures#10)
  prints natures#11: records `over=false watts=2.500000e-1` at 5e-6 and `over=true watts=2.250000e0` at 1.5e-5; rows of
  `Rated.case` 0, 1.250000e1, 5.000000e1, 1.125000e2, 2.000000e2.
- **Refused on purpose:** `flag.msl` = the first function of natures#8, a blank line, natures#12 (`Flag` with the
  definition `hot = above_normal(a);`). `piperine check flag.msl` prints natures#13: E0336, "it reads `potential` through
  `above_normal` then `v`", at `flag.msl:6:11`.

Claims a test must hold:
- One function is called in a contribution (`pwr(t) +> -heat(p, n, r);`) and in a reaction (`heat(a, gnd, 100.0)`), and
  the same call with the same node gives two results at two times (the two `look` records).
- `gnd` is passed where a parameter is `Electrical`.
- A param default that calls `above_normal(a)` is E0321; the first value of a signal that calls it is E0210 (both name
  the same path, "through `above_normal` then `v`").
- `above_normal(v(a))` is E0180, "expected `node of nature Electrical`, found `f64`"; `above_normal(t)` with
  `t: Thermal` is E0180, "expected `node of nature Electrical`, found `node of nature Thermal`".
- `fn above<N: Continuous>(a: N, level: f64) -> bool { potential(a) > level }` takes an `Electrical` node, a `Thermal`
  node and a `Tracked` signal (`n4/generic.msl`, record `volts=true kelvin=true tracked=false` at 1.5e-5).
- Two rows added to the mistakes table: E0180 and E0336, the two cases above.
