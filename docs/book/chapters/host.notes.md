# host (chapter 42, "The host library"): notes for the tests

Base: `content.html` lines 13349-13848 (old chapter 23). Hosts: the kit of `/var/tmp/book-kit/README.md` (commit
8180cdbc0), `run-python.sh` and `run-rust.sh`, 2026-12-25. A reference chapter: no Goal box. The review's verdict was
"the reference tables stay word for word", and they do: every table and paragraph not named below is the old text with
its chapter numbers written by id.

## Blocks kept byte for byte
- `pulse.msl` (it was a block of old chapter 15, which no longer has it; it is `cli-file: pulse.msl` here).
- The three blocks of `data-host-run="outcome"` (Python, Rust) and `data-host-output="outcome"`. **Run again in the
  kit** (8180cdbc0) with `run-python.sh` and `run-rust.sh` in a folder holding `pulse.msl`: both hosts print the
  block of the page, line for line.

## Blocks that left
- `data-host-run="actions"` (timed `set` on `divider.msl`) and `data-host-run="sequence"` ("A transient in pieces"),
  with their outputs: they are in chapter 10 (`simulation.notes.md`, "A program inside the run"). The wait table, the
  state table, `analyze_here` and the two costs stay here.

## New blocks
| Block | How it was run | Assert |
| --- | --- | --- |
| `cell.msl` (`cli-file`) | read by the two programs | - |
| `ports.py` (`data-host-run="ports"`) | `/var/tmp/book-kit/run-python.sh ports.py` in the directory of `cell.msl` | the twelve lines of `data-host-output="ports"` |
| `ports.rs` (`data-host-run="ports"`, `data-host-lines="17-23"`) | `/var/tmp/book-kit/run-rust.sh ports.rs` | the same twelve lines, byte for byte (compared) |

Files: `/tmp/claude-1000/s/910668383230/scratchpad/c42/`.

## Try it
`ports.py` with the drive at `2.5e-6`: the row `3 us: a = 0.6 V, high = yes` is the first `yes` (run). Without the
`source` line: `HostError`, code `E0810`, "the node port `a` of the top `Cell` has no host source: give it one with
`Session::source` before the run".

## Claims checked by a Python program (`probe.py`, `probe2.py` in the scratch directory; each can be a test)
- Mistakes table: E0810 (no source), E0187 (no drive: "the `in` port `en` of the top `Cell` has no initial value, no
  `Default` and no value from the host"), E0801 (`drive("enable", True)`: "names no carrier of the design"), E0802
  (`set("vth", "high")`: "it is not a number"; `set("r1.r", -5.0)`: the `where`), P0010 (`stopp=`: lists the keys;
  `csv=`: "belongs to the command line"), P0012 (second `run`), P0013 (`force` without `forceable`), a `HostError`
  with no code for `verdict()` before a run, `KeyError` for `table["nope"]`.
- `time_resolution` with `resolution`: P0010. `**{"from": 3e-6}`: the table starts at 3e-6. `cancel=token` already
  cancelled: `CancelledError`, stage `cancelled`. `close()` twice: nothing. `Session(rc, "nope")`: `NoRunError`.
- `session.state`: `ready`, then `suspended` at 2 µs after `run_until(Wait.time(2e-6))` (`stop.reason == "wait"`,
  `stop.index == 0`), then `finished`; `continue_to(9e-6)` and `run_until()` end at 9 µs.
- `Outcome` in Python has exactly `fourier`, `gradients`, `noise`, `statistics`. `Metadata` has thirteen lists.
  `Checked` has `package`, `crates`, `runs`, `typed`, `warnings`. `Table` has `column`, `columns`, `plot`, `records`,
  `row_count`, `to_csv`, `to_pandas`, `to_polars`. `table.plot()` of an operating point: `ValueError`.
- After `set("r1.r", 2e3)` the origin of `Step.r1.r` reads `host`.

## What disagreed with the old text
1. **`csv`, `records` and `plot` "are part of a request, so a program may pass them".** Python refuses `csv`, `records`,
   `plot`, `raw`, `raw_format` and `all_checks` with P0010: "the request key `csv` belongs to the command line: a
   Python host writes the table with `Table.to_csv`/`Table.plot` and judges with `Session.verdict`". They are fields of
   `RequestOverrides` in Rust. The key table and the fourth detail say so.
2. The key table lacked `gradients`, `exclude_gradients`, `raw`, `raw_format`; `table_file` and `record_file` were
   listed as "not fields here", and they are fields of `RequestOverrides`.
3. **"The metadata has seven lists."** It has thirteen: the seven of `piperine info` and `instances`, `nodes`,
   `carriers`, `branches`, `drives`, `documentation`; a param entry also has `gradient`, `default`, `docs` and
   `settable`. Chapter 41 was corrected in the same way.
4. The outcome table lacked the section `gradients`.
5. "A top with an analog port is refused" (old chapter 15) against `source(port, …)`: both are right once the place
   is said. The command line has no way to give a source (E0810); a program has. The new section runs it.
6. "The library never falls back: if the compiler cannot be found …": it downloads a pinned compiler first
   (see `cli.notes.md`, 8). The sentence now says "found or fetched".
7. With `table_file` the table the program gets back is empty (my probe indexed its last row and got an
   `IndexError`); the old text did not say.
8. The metadata prints the type of a `Bit` port as `bool` (`en: in bool`), not `Bit`.

## Not done, and why
- **P0014 has no line of output** (the review asked for one). A wait on a discrete signal after a plain
  `run_until(stop=…)` on `cell.msl` was accepted: the refusal needs a design the simulator fuses, and I found none
  small enough to show. The sentence stays as the old text had it, unproved by this chapter.
- **Why `timing` and `fusion` are not in Python**: the chapter states the fact ("only a Rust host reads them") and
  gives no reason, because I found none in the spec or the source.
- The alias paragraph under "The metadata" (sent by `templates.notes.md`) has no run of its own; chapter 36 has the
  design.
