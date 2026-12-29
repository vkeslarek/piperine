# Findings of the lane `terminal` (T31, T32)

## What was run and what was not

- No cargo. `text_plot.rs` was compiled alone with `rustc --test` against a stand-in `piperine_api` (a copy of
  `plot.rs` with `Table`, `TableCell`, `Failure` and `RequestAnalysis` cut down): its 12 unit tests passed there.
  It was not compiled against the real crate.
- The block of `two_signals_are_drawn_whole` was built by a separate script from the design (cells of the five points
  and the straight joins), not from the renderer's output.
- `tests/commands/plot_terminal.rs` was not compiled nor run. What it assumes of the runs (the rows of `step`, the
  labels `Rc.out (Rc.r1.r = 1000)` of the family) was read from the trunk binary, which has no `--plot -`.

## PARA REVISÃO

- The frame is 24 rows with its two borders, so 22 rows of cells. The maximum is written on the top border and the
  minimum on the bottom one.
- The left column, as wide as the longest vertical bound or lane name (at most 30), is one for all frames and lanes,
  so that they stand under each other. A lane row has the frame's side borders, so a lane that ends without a value
  does not leave trailing spaces.
- A label that does not fit keeps its end, after `...`: the end of a path names the signal.
- The line of the series past the eighth wraps (indented by two) when the names do not fit in 100 columns. The spec's
  edge case says "one line naming the rest"; one line cannot both hold 100 columns and name them all.
- An end of the horizontal axis that is no tick is written to six significant digits.
- A lane column in which the signal takes more than one value of the table is `!`, explained by a last legend line
  only when it is drawn. A single change at a column's abscissa is no such column. A frame shows every row the points of
  a column span, since consecutive points are joined; a later series still shows over an earlier one where they share a
  cell. Both draw the rows of the table, as the SVG does: a pulse between two printed rows is in neither.

## Faults found

None.
