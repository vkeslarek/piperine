# Chapter 12, `errors`: notes for the tests

Touched from the old chapter 14. Every output block is what `/var/tmp/round4-check/piperine-r5` printed on 2026-12-25,
checked block by block by a script that runs each `data-cli-output` command and compares the text. **The texts of
diagnostics may still move with other work** (T14 waits for the final forms of `spec-closure`): they are printed as the
program prints them now, and T30 re-pins them.

## Files and their stages

| File | Stage | Text | Commands |
| --- | --- | --- | --- |
| `follower.msl` | 1 | the block | `piperine check follower.msl` → the two diagnostics (E0900, E0903 with help), exit 1 |
| | 2 | `out` renamed `outp` in both places (prose) | `piperine check follower.msl` → `ok: follower (2 crates, 0 runs)` |
| `sample_hold.msl` | 1 | the block (old listing + a bench `Bench`, so that a lone file has a top) | `piperine check sample_hold.msl` → E0310, E0210, E0430, `typeck failed with 3 diagnostic(s)`, exit 1 |
| | 2 | `in clk: Bit`, `= 0.0`, `on clk.rise()` | `ok: sample_hold (2 crates, 0 runs)`, exit 0 |
| `probe.msl` | 1 | the block | `piperine check probe.msl` → ok; the `ac` run → stderr `E0503 … node of Probe.c1.n, Probe.c2.p` |
| | 2 | the two `Resistor` lines added after `let c2 = …` | the `ac` table (0.1 at seven frequencies); the three refusals P0010, E0801, E0802 |
| `tick.msl` | 1 | the block | transient to 20e-6: four `period` records, 4.5e-6 then 5e-6 three times |
| | 2 | `emit("count", count: count, tick: tick);` as the first line of the reaction of `Tick` | `--stop 12e-6 --stream count`: counts 0,1,2,3,4,0,… |
| | 3 | stage 2 with `if count == n - 1` and the `require` line in the bench | `--stop 20e-6 --stream checks --all-checks`: four `pass=true` records |
| `broken.msl` | - | unchanged from the old chapter, with its three tabs and the host output `diagnostics` | held as before |

## Claims without a block

- "Put the old comparison back and the same command prints three records with `pass=false`, at 9.5 µs, 14.5 µs and
  19.5 µs": stage 3 of `tick.msl` with `count == n`, `piperine run tick.msl --analysis transient --stop 20e-6 --stream checks --all-checks`
  → `@9.500000e-6 Bench checks kind="require" name="every_fourth_edge" pass=false` and the same at 1.450000e-5 and
  1.950000e-5; exit 0 (a run does not judge; `piperine test` does).
- The exit statuses: 1 for the failed checks of design 1, for the run error and for each of the three refusals.

## "Try it" answers

1. `sample_hold.msl` stage 2 with `signal held: Bit<f64>;` → `E0187`: "`held` has no initial value and its type `f64`
   does not implement `Default`: a carrier has a value from (0, 0) on (§3.3.4)", help "write `= value` after the type
   of `held`, or carry an `Option<f64>`".
2. `piperine run probe.msl --analysis ac --from 1 --to 1e6 --per-decade 1 --print scope --param c2.c=1e-9` (stage 2)
   → `1.000000e0  1.001534e-1` and `1.000000e6  5.000000e-1`.

## What changed against the old chapter, listing by listing

- **Dropped:** the two diagnostics drawn by hand at the top (`error[E0210]: … --> sample_hold.msl:2:29` and the E0163
  one) and the note "These two renderings are illustrative". Replaced by the real output of `follower.msl` (anatomy of
  a diagnostic) and of `sample_hold.msl`. The E0163 case (a dependency and a local item of one name) belongs to
  chapter 13, which shows the collision.
- **Changed:** the `SampleHold` listing gains the bench `Bench` (five lines); its test must take the new text.
- **Kept, byte for byte:** `broken.msl`, its shell tab and output, the Python and Rust programs and their output
  (`data-host-run="diagnostics"`).
- **Symptom table:** the same eight rows; the column "Chapter" is now links by id (digital; types, digital; welcome,
  analog; language, types; analog; mixed; analog, simulation; digital, mixed). Written as bare numbers inside the
  links, `<a class="ch" href="#digital">8</a>`: if `build.py` writes "chapter N" into every `a.ch`, this column needs
  a short form (finding for T01).
- **"The codes you will meet first":** ten rows kept (E0161, E0187, E0220, E0250, E0310, E0312, E0319, E0404, E0430,
  E0900), sorted by code, texts unchanged except the fix of E0900. The other 23 rows and the six run-time rows are
  for the cheat sheet (T26): E0901, E0162, E0163, E0143, E0221, E0222, E0336, E0339, E0350, E0414, E0171, E0175,
  E0317, E0338, E0343, E0410, E0432, E0601, E0180, E0602, E0603; run: E0501, E0503, E0504, E0505, E0507, E0508 (these
  six are already the table "Reading a failure" of chapter 10).
- **New:** the phase table with one real example per phase; `probe.msl` (the run-time failure the review asked for);
  the three host refusals; `tick.msl` (the worked case of "it compiles and is still wrong").

## Findings about the program

1. `node of Probe.c1.n, Probe.c2.p`: a run error names a node by the ports that meet at it and not by the name the
   bench gave it (`Probe.scope`). The chapter teaches how to read it; the declared name beside the ports would spare
   the reader the step.
2. E0503's text for a floating node is "the linear solve returned a non-finite value", which describes the arithmetic
   and not the circuit. A sentence such as "no DC path" for the common case would be kinder. (Not a defect.)
3. Seen again, as the chapter 9 writer reports: with `--stream period` a failing `require` prints nothing, although
   the help of `--all-checks` says "a failing check always prints". The chapter uses `--stream checks`.
