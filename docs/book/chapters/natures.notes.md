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
