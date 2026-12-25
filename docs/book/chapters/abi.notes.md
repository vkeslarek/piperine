# Chapter 45, `abi`: notes for the tests

A guide, as the review asked ("move or split"): the first half of the old chapter 18 whole, then a short section on
the data, the checks, one table that sends each thing to its section of `docs/abi/`, and the two closing tables.
Program: `/var/tmp/round4-check/piperine-r5`, 2026-12-25. Files as run: `/var/tmp/bk6b/ch45/`. The page is built by
`/var/tmp/bk6b/ch45/build.py` from `content.html` and those files.

## Blocks

| Block | Command | Assert |
| --- | --- | --- |
| `Resistor` and its shape, `Dff` and its shape (unchanged, held by `tests/book/listings/device_shapes.txt`) | as before | as before |
| `divider.msl` (**new as a listing**: `Source` of 3 V, `Divider` with `r1`, `r2 { r: 2k }`) | `piperine run divider.msl --analysis op --print mid --print 'i(r1)' --print 'i(r2)'` | `Divider.mid 2.000000e0`, both currents `1.000000e-3` (the test `two_resistors_of_one_shape_divide_a_source_by_their_values` holds the 2 V) |
| `dff.msl` (**new as a listing**: a bench `Edge` that holds `d` and raises `clk` at 1 µs) | `piperine run dff.msl --analysis transient --stop 2e-6 --print q --print-step 1e-6` | the whole output: the record line `@1.000000e-6 Edge q t=1.000000e-6 q=true`, then `Edge.q` false, true, true; with `--records dff.jsonl` the one line of the file, with `"microstep":2` (on the page) |
| host write refusal (unchanged, held) | as before | as before |
| the E0802 line (new) | `piperine run divider.msl --analysis op --param r1.r=-5`, with `r: f64 = 1k where r > 0.0` on `Resistor` | the line, whole |
| `RawShape`, the frames (unchanged regions of `crates/piperine-abi/src/raw/shape.rs` and `frames.rs`; both stand in the source byte for byte) | `abi_structures` | as before |
| the nine refusals (unchanged, held by `validation_refusals.txt`) | as before | as before |
| `26 passed, 0 failed, 12 not applicable, 13 not exercised` (new) | `piperine abi-check <cache>/rust/<hash>/libdesign.so` after the op run of `divider.msl` in an empty cache | the last line; 51 check lines before it; exit code 0 |

Listings dropped, with their inventory rows among `abi#6` to `abi#11`: `RawLibrary` and the device type, the three
pins and the linkage, the six analog tables, the code structures. The test `abi_structures` should hold the two that
remain. The frames region is kept whole (three structures) because the listing is a region of the source; the review
asked for one frame.

## What changed for the reader

- The Goal box, the Status callout (feature name, release note, artifact link) and the 460 lines of structures are
  gone; the opening says what the chapter uses from chapters 8 and 10 and that `docs/abi/` is the reference.
- "private" no longer says an internal node is private (ABI §4.1: an internal node of a body is a `PORT` pin).
- `SETTLE` ties "time point" to the landing of chapter 10.
- "parameter cone" is defined where it is used (host writes), not in passing at bind.
- The 90-word sentence of twenty-one aspects names the six the two devices use and sends the rest to ABI §7.1.
- The two runs the old text asked for without a command have their listing, command and output.
- New: "Checking a shape and a library" (the nine rules, kept, plus `abi-check`) and "Where each thing is specified"
  (the RR column: where the Book explains it, where the specification has it).
- Dropped tables, each row for row in the specification: the nine kinds (ABI index), the fourteen linkages (§5),
  the twenty-nine aspects (§7.1), who may use an aspect (§7.3), the entry points and statuses (§8).

## What disagreed

1. **`docs/abi/index.md` says 28 aspects ("20 facets of the eleven tables"); ABI §7.1 lists 29**, numbered 1 to 29:
   21 facets (1 to 16 and 25 to 29, `TERM_OUTPUT` the last), 7 of the call environment (17 to 23) and `STEP_BOUND`
   (24). The chapter says 29 and 21, as §7.1 does. The index of the specification is one behind.
2. The old chapter contradicted itself on the internal node (private in "Fourteen linkages", a `PORT` pin in both
   closing tables); §4.1 and the row `PORT` of §5 settle it.
3. The refusal of a host write reads "where condition x.ok is false" in the held listing, and the command line
   prints `E0802: ... where condition Divider.r1.r is false`: there the condition carries the name of the param, not
   of a pin `ok`. Both are on the page.
4. Checked and equal: the fourteen linkages and their numbers (§5), the five pin flags, the nine rules V1 to V9 with
   their names (§10), the eleven tables of `RawShape`.

## Rows the simplification branches touch

- `origin/sc-wave-6b`, ABI §5 and annex C: a `PARAMETER` net is "one per instance" (no "or one shared by several, a
  model card"). The chapter's linkage table, which had that row, is dropped; the prose never said "shared".
- `origin/sc-wave-6b`, ABI §5: the layout of a `SESSION_PARAMETER` pin is read by position, not by a field named
  `known`. Not on the page.
- `origin/sc-wave-6b`, annex D: "host waiter" becomes "host watch"; the convolution text gains the rule for a value
  that jumps. Not on the page.
- `origin/sc-wave-2`: nothing under `docs/abi/`.

## Not checked

The areas table of "A device has no memory" against annex C row by row; the mermaid picture; the build of the page.

## Error codes named (for chapter 39)

E0802.
