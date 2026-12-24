# Findings of the lane raw (T21 to T25)

Written without cargo: nothing here was compiled or run by the lane. What was tried with ngspice-47 is said so.

## How a table holds an unknown level (T21)

- A `Bit` has no unknown level: `Bit<bool>` is `TableCell::Bool`, any other number its own cell.
- A `Logic<N>` is `TableCell::Text` of `N` characters `0 1 x z`, the highest level first, alone or as a leaf of a composite. A
  `str` and an enum's variant name are `TableCell::Text` too, so the cell does not tell: `raw_file.rs` asks the shape of the
  probe at the leaf (`CellShape::logic_levels`). `x` or `z` in any level is NaN; all `0` and `1` is the number.

## Where the text of the design did not do

- Design §2 reads the table as `plotted().expanded(false)`. `expanded(false)` drops every text leaf of a composite without a
  word: a `str` beside a number, and a `Logic<N>` element of an array. CLP-07 AC 4 asks a `P0010` for a text leaf. The writer
  expands with the text leaves and refuses or reads each.
- `plotted()` turns only a top-level `f16`, `f32`, `f128` or wide integer into an `f64`; one inside a composite is still a cell
  of its own after it. The writer expands first and then reads.
- `Session::plot` refuses with `table_file`; `RawPlot::of` refuses it as well, since the rows are in the file and not in the
  session.

- T25 says `print all`. In a plot of one vector (`isrc_r`) ngspice-47 heads it `all`, not by its name, so the deck prints each
  vector by name; the test holds the counts of the header to a table written by hand, so no vector is left out. A heading is
  cut at 15 characters: the parts of a complex vector are printed as `real1`, `imaginary1` through `let`, which also shows the
  imaginary part of the scale.
- The bounds of `DC_CURRENT` (1e-12 A) and `TRAN_VOLTAGE` (1e-6) pass a zero for the leakage currents of `diode_rev` and for
  any time of `tran_rc`. The text form is therefore held to its contract and to the number its 16 digits name, which ngspice
  reads exactly. No tolerance is written.
- `raw_on_a_sweep_exits_1_before_the_compile` is one test more than T24 asks, and
  `a_logic_is_its_number_and_nan_with_an_unknown_level` and `an_analysis_with_no_scale_is_refused_naming_it` two more than T21.

## Tried with ngspice-47 (`nice`, own files in `/var/tmp/lanes/cli-raw`)

Files in the layout of the writer, made by a script and not by the writer, with random values and the names, the counts and the
two forms of the seven twins: every value came back bit for bit from the binary form, and as the number its 16 digits name from
the text form. One flipped bit in `divider`, `ac_rc` and `tran_rc` was seen at its vector and point. NaN loads in both forms.

The fixture `tests/projects/raw_runs` checks, is formatted and prints the tables the tests state with the binary of the trunk
(7d89d69d7), which has no `--raw`.

## PARA REVISÃO

- **`PIPERINE_NGSPICE=skip` switches the round trip off**, as it does every ngspice comparison of the harness; a missing ngspice
  fails it (A4).
- A name with any blank in it is refused, not only a tab or a line break: ngspice ends a name at a blank.

- **The variant name of an enum or an `Option` is a text leaf, so a run that prints one is refused** (AC 4 as written: "a leaf
  that is text"). `Option<f64>` and `enum Tx { Idle, Data { n } }` are therefore refused whole; the leaf printed by itself
  (`--print tx.Data.n`) is written, NaN where the value holds another variant. The other reading, leaving the variant name out
  as a plot does, loses a printed value without a word.
- An array of no element has no leaf and gives no vector.
