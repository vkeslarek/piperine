# types (chapter 6, "Just enough types"): notes for the tests

Base: old chapter 5 (`content.html` 1534-2110: `Repr`, the window monitor, the absent input), old chapter 3
(814-1223: `Option`, enums, structs, `match`) and a new short section for old chapter 4's "reading `<…>`".
Runs made with `/var/tmp/round4-check/piperine-r5`, 2026-12-25. The staged files are in `/var/tmp/be-work/p6/s1..s5/monitor.msl`.

The chapter has one file, `monitor.msl`, that grows: the monitor (s1), + `lamp`/`Panel`/`PanelTop` (s2),
+ `Sample`/`Sampler`/`SampleTop` (s3), + `Adder`/`AdderTop` (s4). Each addition follows the one before after one blank line.

## Kept as they were (tests stay)
- The monitor listing (old values#: `Zone`, `zone_of`, `WindowMonitor`, `Ramp`, `Osc`, `MonitorTop`), its command and
  its 113-line output with `data-cli-lines="1-4"` (the output of today is identical, checked by `diff`).
- `Adder` + `AdderTop`, the command `--top AdderTop … --stream absent` and its output.

## New blocks
- **E0112:** s1 with `#[derive(PartialEq)]` only; `piperine check monitor.msl` prints the block shown (first of two
  diagnostics; the page says the second is for the signal `zone` of the top). The message reads
  ``` `enum `Zone`` has no `Repr` ``` with nested backticks: cosmetic, noted for the checker's owner.
- **`lamp`, `Panel`, `PanelTop`** (s2). `piperine run monitor.msl --top PanelTop --analysis transient --stop 3e-6
  --stream lamp --print zone --print-step 1e-6`: records `lit=0` at 0, `lit=1` at 5e-7, `lit=0` at 1.5e-6, `lit=2` at
  2.5e-6; rows `Ok`, `Under`, `Ok`, `Over`.
- **E0184:** s2 without the arm `Zone::Over => 2,`; `piperine check monitor.msl` prints the block shown
  (`monitor.msl:41:5`, "`Zone::Over` is not covered").
- **`Sample`, `Sampler`, `SampleTop`** (s3). `piperine run monitor.msl --top SampleTop --analysis transient --stop 3e-6
  --print last --print-step 1e-6`: rows `Sample { volts: 0.000000e0, zone: Zone::Under }`,
  `{ volts: 5.000000e-1, zone: Zone::Under }`, `{ volts: 1.500000e0, zone: Zone::Ok }`, `{ volts: 2.500000e0, zone: Zone::Over }`.

## Claims to hold
- "connecting one to a port of the other is an error (E0251)": `Panel(n)` with `n: Bit<u8>` (`p6/t4`).
- Mistakes: E0161 for `Zone::Mid` (`p6/t3`); E0180 for `limit + 1.0` on an `Option<f64>` (`p6/opt.msl`); E0337 for
  `Adder(clk, 3, 4, sum)` (`p6/addon2.msl`: "expected `Option<u8>`, found `i32`").
- "the first value of a signal is itself a change, so `zone.changed()` fires once for `Ok`": the `lit=0` record at 0.

## Try it answers (run)
- `--top MonitorTop --param mon.hi=3.5`, stream `zone`: two records (5e-7 `Ok`→`Under`, 1.5e-6 `Under`→`Ok`).
- A fourth variant `Off`: E0184 at the `match` of `lamp`, "`Zone::Off` is not covered" (`p6/t2`).
- `AdderOn` with `Adder(clk, 3, Some(4), sum)`: rows 0, 7, 7, 7 (`p6/s5`, `--top AdderOn --print sum --print-step 1e-6`).

## Dropped
- The two hand-drawn stream tables (`stream zone …`, `stream absent …`) and the sentence on `(0.5 µs, 0)`: R6.
- "The values of `v` are "near" on purpose …": the output prints them exact; the point belongs to `mixed` (9).

## Moved out (not dropped from the Book): to `types-depth` (34) unless said otherwise
- From old chapter 3: `option.msl`, optional parameters (`scale`), "Fields of a record" (to `core-std`, 40), tuples,
  arrays (`TAPS`, `smoothed`, `mean`), `levels.msl`, `Shape`/`area`, `Reading`/`scaled`, the patterns table,
  `impl` (`family.msl`, methods), "Paths and visibility", "Values are copied, never shared", and its "Try it".
  "What a model may not do" and the mistakes rows E0101, E0161 (`Clone`, `Vec`), E0143, E0140, E0142: appendix B.
- From old chapter 4: everything but the reading of `<…>`: to `generics` (35).
- From old chapter 5: `Logic` to `digital` (8), `SampleHold` to `mixed` (9) (see `writing.md`).

## Changed (2026-12-25, asked by the user)
- `zone_of` keeps its `f64`: the sampler calls it with a voltage it has read into a local and stores next to the zone.
  The bullet under the monitor now says that a function may take the node (chapter 4) and why this one takes a number,
  and the list under `Sampler` has a new first item, "One probe, used twice". No block changed.
