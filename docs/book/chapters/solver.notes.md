# Chapter 43, `solver`: notes for the tests

Reference. Program: `/var/tmp/round4-check/piperine-r5` (commit 2e9c801a9), 2026-12-25. The files as run are in
`/var/tmp/bk6b/ch43/`. Every table was checked against `docs/spec/appendix_c_implementation.md` (C.2, C.2.1),
`crates/piperine-api/src/request/rules.rs` (which keys an analysis reads, the bounds), `request/options.rs`,
`piperine run --help` and what the program prints.

## Blocks, commands and what a test must assert

`filter.msl` is **changed**: its `Resistor` now carries its thermal noise (`noise(4kT/r, "thermal")`), so that the one
file serves the noise run too; `hiss.msl` is gone (chapter 40 has another file of that name). The outputs of op, dc,
ac, transient, tf, pz, sens and of the budget failure are the ones the old chapter printed, character for character;
the noise run prints the table `hiss.msl` printed.

| Block | Command | Assert |
| --- | --- | --- |
| the refusal (new) | `piperine run filter.msl --analysis op --stop 1` | stderr ``error: P0010: run `filter`: `stop` is not read by a `op` run`` |
| op, dc, ac, transient, tf, pz, sens | as on the page | unchanged tables |
| noise | `piperine run filter.msl --analysis noise --input v1 --output vout --from 10 --to 1e4 --per-decade 1` | the table; `onoise_total  5.699734e-8` |
| "62.7 nV with 20 points a decade" (no block) | the same with `--per-decade 20` | `onoise_total  6.272324e-8` |
| sp (new) | `piperine run filter.msl --analysis sp --ports vout --from 10 --to 1e4 --per-decade 1` | the table; first row `9.047628e-1` (pencil 950/1050) |
| the budget | `piperine run filter.msl --analysis transient --stop 5e-3 --max-steps 20 --print vout` | unchanged block |

Rows of the tables held by a command each (no block on the page):

- `--analysis disto` → ``P0010: `disto` is not an analysis: distortion is the `fourier` key on a `pss` or a `transient` run (hd2, hd3, thd)``
- `--analysis tf --input v1 --output vout --raw x.raw` → ``P0010: … `raw` is not read by a `tf` run: its result is no vector over a scale``
- `--analysis ac … --gradients r1.r` → ``P0010: … `gradients` is not read by a `ac` run``; `--analysis op --gradients r1.r` runs.
- `--reltol 0` → ``must be greater than 0``; `--temp -300` → ``must be greater than -273.15``; `--maxmicro 0` → ``a whole number of at least 1``.
- `--simparam reltol=1` → ``P0010: … `simparam` may not set `reltol`: it has its own key and flag``.
- `--dt-min 1e-3` with `--stop 1e-3` → ``P0010: … `dt_min` is 1e-3 s, above the largest step of the transient, 1e-5 s``.
- `--harmonics 3` without `--fourier`, `--fourier 100` with `--stop 1e-3`, `--points` with `--per-decade`, a `step`
  that points away from `to`, two `z0` for one port, `--nodeset nope=1` (E0801): each refused as the tables say.
- `temperature()` is `None` with no `--temp` and `Some(3.001500e2)` with `--temp 27`; `simparam("corner")` is `None`,
  and `Some(3.000000e0)` with `--simparam corner=3` (`/var/tmp/bk6b/ch43/env.msl`).
- `--output 'v(vin, vout)'` and `--output 'i(v1)'` run in a noise analysis.

## What disagreed with the old text, and is corrected

1. `temp`: the old table gave the default 27. There is none: `temperature()` is `None` (spec C.2.1, and the run above).
2. The analyses table: `op`, `dc` and `transient` also read `gradients`; `raw` is refused by `tf`, `pz`, `sens`, `sp`.
3. Options the old chapter did not list: `simparam`, `gradients`, `exclude_gradients`, `raw`, `raw_format`.
4. "What is fixed" lacked the 500 Newton iterations (E0505, E0508), the hold conductance and the limit of
   10 000 000 rows or points.
5. `etol`: the default is the `abstol` of the potential of the operand's nature, and the run's `vntol` for a voltage.
6. `jobs`: at most 256 are used. `optimize` has no flag.
7. `max_step` and `print_step` must be at least one tick.

## Dropped, and why

- "Three parts, one boundary", "Finding the operating point", "One transient step" (text and diagram), "Integration
  and step size", "The digital side": chapter 10 teaches them. The rules of those sections that a result can depend
  on are one line each in "The solver's rules", with the chapter that explains each.
- "Watching and steering a run": one row of that table, pointing to chapter 42.
- The `Status` callout (R8), and "Chapter 15 runs one" for `pss` (chapter 11 does now).
- The "short version" of the knobs advice (the review's REPEAT).

## Rows the simplification branches touch

- `origin/sc-wave-6b` changes no run key, default or flag (`tolerances.rs` loses a field that nothing read,
  `transient/options.rs` loses two host-only recording options). In the spec it rewords the "restart step" row of
  C.2.1; this chapter does not state that number.
- `origin/sc-wave-2` changes no row of this chapter.

## Findings about the program

1. `piperine run filter.msl --analysis noise --output 'i(c1)' --from 10 --to 10 --points 1` fails with
   ``error: the noise analysis failed: Device: instance `Filter.c1` has no term `b0.flow` ``: no code, and an internal
   name. `i(v1)`, a voltage source, runs. The help says "noise: also v(a, b) or i(instance)". The table of the page
   says "`i(instance)` of a voltage source".
2. `--input` of `tf`: the help says "the voltage source that excites", and `--input r1` is accepted too (chapter 11's
   notes: a gain of 10 000). The page says "an instance, the source that excites".
3. The help of `--max-step` and `--print-step` says "transient:"; `pss` reads both. The help of `--from` and `--to`
   names sweeps only; `ac`, `noise` and `sp` read them as frequencies.
4. `--analysis op --gradients r1.r` prints an empty `gradients` table (a header and no row) after the signals.

## Error codes this chapter names (for the table of chapter 39)

P0010, E0801, E0501, E0503, E0504, E0505, E0506, E0507, E0508, E0511.
