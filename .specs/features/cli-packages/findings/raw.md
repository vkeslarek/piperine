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

## PARA REVISÃO

- **The variant name of an enum or an `Option` is a text leaf, so a run that prints one is refused** (AC 4 as written: "a leaf
  that is text"). `Option<f64>` and `enum Tx { Idle, Data { n } }` are therefore refused whole; the leaf printed by itself
  (`--print tx.Data.n`) is written, NaN where the value holds another variant. The other reading, leaving the variant name out
  as a plot does, loses a printed value without a word.
- An array of no element has no leaf and gives no vector.
