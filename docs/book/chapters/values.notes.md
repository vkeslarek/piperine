# values (chapter 3, "A clock and a counter: state you can watch"): notes for the tests

Base: `content.html` lines 1534-2110 (old chapter 5, "Values in hardware"), its first half. Runs made with
`/var/tmp/round4-check/piperine-r5`, 2026-12-25 (the kit had no binary yet).

## Kept as they were (tests stay)
- `blinky.msl` (values#1), its two runs and outputs (`--stop 3e-6`; with `--print-step 1e-6 --print count`).
- The `emit("log", …)` fragment. The host box `records` (shell, Python, Rust, their output).
- The table of defaults ("Starts at, with no `= value`").

## New blocks
- **Wrap run.** `piperine run blinky.msl --analysis transient --stop 258e-6 --from 254e-6 --print-step 1e-6 --print count`.
  The block holds the whole output (266 lines), `data-cli-lines="256-266"`. Assert: 258 record lines;
  `@2.555000e-4 Blinky.ctr edge t=2.555000e-4 count=255` then `@2.565000e-4 … count=0`; the table rows
  `2.540000e-4 254`, `2.550000e-4 255`, `2.560000e-4 0`, `2.570000e-4 1`, `2.580000e-4 2`.
  Claim on the page: "`--from` starts the table at 254 µs. The records all print, 258 of them."
- **`Pair`** (a second top added to `blinky.msl`). `piperine run blinky.msl --top Pair --analysis transient --stop 3e-6`.
  Assert the four records in this order: `Pair.ctr_fast` at 5.000000e-7 (count=0), `Pair.ctr_slow` at 1.250000e-6
  (count=0), `Pair.ctr_fast` at 1.500000e-6 (count=1) and 2.500000e-6 (count=2); last table row `false false 3 1`.
- **`gate.msl`** (three lines, `signal en: Bit;` with no value): `piperine check gate.msl` prints the E0187 block
  shown (message, label "no initial value", help line).

## Changed text (claims to move)
- The two hand-drawn record tables are gone (`stream edge, written by Blinky.ctr`, with instants `(0.5 µs, 0)`): R6,
  and the pair `(t, n)` is not explained before chapter 8. The text reads the real output instead.
- List item 3 now starts "A param is declared in the body" (structs come later, in chapter 6); item 2 explains
  `Bit<u8>`; item 5 names the commit; item 6 explains `signal` and `pub`.
- Record properties table: the row "When it runs" no longer speaks of `analog`; rows dropped:
  "A step the solver takes back" (belongs to `simulation`, chapter 10) and "An `Option` or a `Logic`" (chapters 6, 8).
- Dropped sentence: "control takes a `bool`, so a site is reached or it is not".
- "A signal starts with a value": the comparison with other languages is gone; the rule and E0187 stay.

## Try it answers
- `emit` moved above the commit: the same three records (run: count=0, 1, 2).
- `half: count >= 128`: first true at `@1.285000e-4 Blinky.ctr edge t=1.285000e-4 count=128 half=true` (run to 130e-6).
- `--param osc.f=2e6`, stop 3e-6: six records, the first `@2.500000e-7`, last table row `count` 6.

## Moved out of this chapter (not dropped from the Book)
- "Types a signal can carry: `Repr`", the window monitor, `Option`, "Catching an absent input": to `types` (chapter 6).
- `Logic`: the four-state tables, "Deciding on a `Logic`", `Peek`/`PeekTop`, its "Try it": to `digital` (chapter 8).
- "Analog code reads values" (`SampleHold`): to `mixed` (chapter 9); the review asks for a run of it.
- "The hardware constructs: eleven concepts": to the cheat sheet (`cheatsheet`, chapter 39).
- "Where a function may be called" and its "Good to know" (`noise` in a `fn`): to `modules` (chapter 5) for the
  module with a result, and `core-std` (chapter 40) for the classes.
- Mistakes rows: E0901 `println!` dropped (another language); E0112 (`Repr`) to `types`; E0187 `ddt(x)` to `analog`.

## Observation
- `--from` on a transient keeps the table's rows from that time on and still prints every record written before it.
  The page says so. If the spec means `--from` to cut the records as well, this is a finding for the CLI.
