# types-depth (chapter 34, "Types in depth"): notes for the tests

Base: the rest of old chapter 3 (`content.html` 814-1223). New design: the package `receiver`
(`/var/tmp/be-work/p34/receiver/`: `Piperine.toml`, `src/lib.msl`, `benches/ramp.msl`). Runs with
`/var/tmp/round4-check/piperine-r5`, 2026-12-25.

## New blocks (project `receiver`, `data-cli-project="receiver"`)
- `piperine check`: `ok: receiver (2 crates, 1 runs)`.
- `piperine run ramp`: records `read v=5.000000e-1 seen=Low margin=3.000000e-1` (5e-7),
  `table clean=Some(4.000000e-1) dirty=None note="wide" above=true same=true` (1e-6),
  `read v=1.500000e0 seen=Between margin=5.000000e-1` (1.5e-6), `read v=2.500000e0 seen=High margin=5.000000e-1` (2.5e-6);
  table rows `Low`, `Low`, `Between`, `High` for `level`.
- `piperine run ramp --param rx.family=Cmos --param rx.guard=0.5 --stream read` (lines 1-4): `seen=Low margin=5.000000e-1`,
  `seen=Between margin=5.000000e-1`, `seen=Between margin=1.500000e0`.
- `piperine run ramp --param rx.family=Ecl`: the one line E0802 shown.
- Fields of `Levels` without `pub`: `piperine check` prints E0161 "the field `low` of `Levels` is private …" at
  `ramp.msl:31:37` (first of two; the page says the second is for `high`).

## Kept fragments (tests stay)
`scale` and its three calls (values 3.0, 4.5, 1.0 with v = 1.5: run in `p34/w.msl`, which also runs `widened()`,
`widened(0.5)`, `widened(guard: 0.25)`), `Shape`/`area`, the patterns table and its three rules, the three bullets of
"Values are copied".

## Claims
- A method with `self` and a function over a length (`worst<const N: usize>`) run: the old Status box said "not run yet".
- `return None;` leaves a `for` loop of a function; `inf` as a start value.
- E0161 for `use receiver::worst;` when `worst` is not `pub` ("`worst` is private").

## Try it answers (run)
- `Lvds` added to `Family`: E0184 at `lib.msl:26:9`, "`Family::Lvds` is not covered".
- `m >= 0.4`: `note="narrow"` with `clean=Some(4.000000e-1)`.

## Dropped or moved
- `option.msl`, `levels.msl`, `family.msl`, `ordered`/`span`, `TAPS`/`smoothed`/`mean`, `Reading`/`scaled`/`Volts`,
  `range_of`: replaced by the receiver library, which uses the same forms in one design. Their tests go with them,
  or are re-pointed at the receiver's files.
- "Fields of a record" (`..fields: F`): to `core-std` (40), the entry of `emit`.
- "What a model may not do", the rows E0101, E0161 (`Clone`, `Vec`), and the Status box: appendix B / dropped (D7).
- Mistakes E0180 and E0184: they are in `types` (6) now.

## Changed (2026-12-25, asked by the user)
- `Levels::read` and `Levels::margin` keep their `f64`: `worst` puts the same question to a table of numbers. One
  sentence in "Functions that belong to a type" says so and points to chapter 4 for the form that takes the node. No
  block changed.
