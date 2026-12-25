# cli (chapter 41, "The command line"): notes for the tests

Base: `content.html` lines 8012-10423 (old chapter 15). Program: `/var/tmp/round4-check/piperine-r5` (2e9c801a9),
2026-12-25. Truth read: `piperine <command> --help` of every command, spec Part VIII §23 and Appendix C.2.1, and the
runs below. A reference chapter: no Goal box. The project of the examples is what `piperine new rc` writes, unchanged,
plus `tools/piperine-count`; scratch copy in `/tmp/claude-1000/s/910668383230/scratchpad/c41/`.

## Blocks kept byte for byte
From the old chapter: the three-ways listing; `piperine run step --plot step.svg` and its output; the SVG figure;
the three CSV tabs (`data-host-run="csv"`) and their output; the raw-file block (`data-cli-written="step.raw"`) and
the two ngspice blocks; `lowpass.msl`; the two metadata tabs (`data-host-run="metadata"`) and their output; the
`session.txt` block and `piperine repl step < session.txt`; the `piperine-count` script and its three shell lines;
`piperine run step > step.txt`. Their order is unchanged; the block numbers move because blocks left and came.

Kept with the same command and the same text, printed again by the program: `piperine check`, `piperine run step`,
`piperine run step --all-checks` (lines 1-3), `--records step.jsonl` (the file), `--plot -` (lines 11-38),
`--csv step.csv` (the file), `piperine build` (empty cache), `piperine test`, `piperine repl step` (stdin).

## Blocks dropped, and why
- `Piperine.toml`, `src/lib.msl`, `benches/step.msl` printed whole, and the `Monitor` block under "Records": the
  review's REPEAT (chapter 1 has them). The tree and the manifest stay; the tree is the one `shown` block.
- The 44-key listing `[run.step]` that cannot run (review: DRY). The tables hold every key.
- `piperine run op` and its output, `piperine run step --print vout --print i(r1)`, the one-line record block,
  `piperine run step --stream trip`: re-teaching of chapters 1, 7 and 8. The rules stay as table rows.
- "The solver's options" run (`--reltol 1e-9 --vntol 1e-12 --nodeset vout=5` on `lowpass.msl`): chapter 11 has
  `Held`, chapter 43 has the options. `lowpass.msl` itself stays, for the metadata tabs.
- "Five more analyses": `tf`, `pz`, `sens` on `lowpass.msl`; `pulse.msl` with `pss` and the Fourier table;
  `twoport.msl` with `sp`. Moved by the plan: `tf`, `pz`, `pss`, Fourier are in chapter 11 (`analyses.notes.md`);
  `sens` and `sp` are run in chapter 43 (`--wrt`, `--ports` are there, branch `part6b`). **`sp` has no teaching
  chapter yet**: chapter 28 (`spice-lines`) is not written; the rows here point to chapter 43. The best prose of the
  old section ("At high frequencies nobody touches a node with a probe") is for the writer of chapter 28.
- `piperine info lowpass.msl` and `--print r1.power --print r2.power`: replaced by `piperine info step`, which has
  rows in five of the seven tables. Operating-point variables are a row of "What you can print".
- "A bigger project: the buck converter" (the bench, the run table, `piperine run startup` and 1 200 lines of
  output): chapter 18 is the converter; the unmeasured "a couple of minutes on a laptop" goes with it.

## New blocks: command and what a test asserts
| Block | Command (in the project `rc` unless a file is named) | Assert |
| --- | --- | --- |
| the manifest | `piperine new rc` writes this `Piperine.toml` (`cli-file: rc/Piperine.toml`) | byte for byte |
| `meter.msl` (the old `Watched`/`Meter` listing + `Hold` + `Bench`; the old block was shown, never run) | `piperine run meter.msl --analysis op --print d --print 'm.Watched#[0].y' --print 'm.Watched#[1].y'` | `Bench.d 2.500000e0`, `Bench.m.Watched#[0].y 3.000000e0`, `Bench.m.Watched#[1].y 5.000000e-1` |
| info | `piperine info step` | the whole output (seven tables) |
| count | `piperine count` with `tools` in `PATH` | `2 .msl files in rc` (the old text said 3: the old project had a third file) |

In `data-cli-output` the single quotes of a shell argument are left out, as the old chapter did (`--print i(r1)`).

## Try it
`[run.bode]` in the project, with `ac_stim(1.0, 0.0)` added to `Vsource`: `piperine run bode` prints the row
`1.584893e5  7.085870e-1  -4.487994e1` and `wrote bode.svg`.

## Claims checked by a command (each can be a test)
- Every row of the mistakes table: `stopp`, `stop = "5u"`, `analysis = "tran"`, no `stop`, `op` with `stop`, `op`
  with `plot`, both and neither of `per_decade`/`points`, a missing bench, `run src/lib.msl`, `--plot step.gif`,
  `--csv - --records -` (all P0010, exit 1); two tops (P0011); `--print vuot`, `--stream tripp`,
  `--param r9.r=1k` (E0801); `--param r1.r=-5` (E0802); a top with a node port (E0810); a top with `in d: Bit`
  (E0187); outside a project (E0170).
- Exit 2: `run nope`, `run` with two runs, `--stop` twice, `--stopp`, `piperine frobnicate`, a lone file with no
  `--analysis` (this one prints `P0010` and exits 2).
- `piperine test` lines, on a bench with `require("never", false)`, `target("slack", -0.25)` and `fatal("gave up")`:
  `FAIL bad (fatal at 2.000000e-6: gave up)`, then the failing record, then `  target Bad.slack margin=-2.500000e-1`;
  without the `fatal`: `FAIL bad (1 of 2 checks failed)`; a run with a bad param: `FAIL broken (did not run)`;
  last line `4 runs, 2 passed, 2 failed`, exit 1.
- `temperature()` with no `--temp` is `None`; with `--temp 85` it is `Some(3.581500e2)`; `--simparam corner=2` gives
  `Some(2.000000e0)`; `--simparam reltol=1` is P0010.
- `fmt --check` prints `would format benches/step.msl` and exits 1; `fmt` prints `formatted …`; `clean` prints
  `removed target`, then `nothing to remove`; `new my-proj` and `new rc` (existing) are refused, exit 1.
- repl: an unknown line prints the list of lines and the command exits 1.
- `--from 3e-6` on `step`: the table starts at the row `3.000000e-6`.

## What disagreed
1. **`temp` "27 by default"** (old key table). The run has no default temperature: `temperature()` is `None` and the
   model chooses (spec §23 table, Appendix C.2.1). The row says so.
2. **"A top with an analog port is refused."** It is refused only from the command line, with E0810 "has no host
   source: give it one with `Session::source`"; a program can run it (spec §23.1 rule 1). The paragraph and two new
   mistakes rows (E0810, E0187) say what happens.
3. **`piperine check` with no run**: the old text promised the line `0 runs; type checking needs a run`. The program
   prints `ok: rc (2 crates, 0 runs)` and does type-check the library (a `fn wrong() -> f64 { true }` is E0180).
4. **Records of a DC sweep**: the old table showed the stamp `@Step.v1.dc=5.000000e-1+0`; the program prints
   `@Step.v1.dc=1.000000e0`, with no `+0`.
5. **"At one instant the records come in the order the solver delivers them"**: they come sorted by stream name
   (seen in every run of chapter 40 too).
6. The old key table lacked `gradients`, `exclude_gradients` and the flags `--deny-warnings`, `--locked`,
   `--offline`; `max_step` and `print_step` were listed for `transient` only though the `pss` run of the same chapter
   used both.
7. `piperine count` printed "3 .msl files" in the old text; the project `piperine new rc` writes has two.
8. "Always compiled: so a Rust compiler must be installed": the program downloads a pinned compiler into its cache
   when it finds none (`crates/piperine-transpile/src/toolchain.rs`). I met it by accident: a script with a bare
   `PATH` made it fetch 537 MB into the kit's cache; I removed that directory.

## Findings about the program
- `piperine info step`: the table `streams` gives `Step.mon.checks  pass: bool` and the table `sites` gives the same
  stream as `kind: str, name: str, pass: bool`. One of the two is short.
- `piperine test` counts a `target` as a check ("1 of 2 checks failed" for one `require` and one `target`).

## Not checked
- `piperine py init` and its flags (it builds a Python environment): the text follows `piperine py init --help`.
- The three host tabs (`csv`, `metadata`) are the old programs, unchanged; `/var/tmp/book-kit/README.md` did not exist.
- `piperine abi-check`: the text follows its `--help`; chapter 38 runs it.
