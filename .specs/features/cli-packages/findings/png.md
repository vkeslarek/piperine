# Lane png (T26 to T30): findings

## PARA REVISÃO

- A character takes 6 pixels along its text and stands on the 7 rows above the SVG's baseline; the design's "cell of 6
  by 9" is that advance and the 11 px line. No glyph has a descender (`g`, `p`, `q`, `y` sit on the baseline).
- A pixel is coloured or not (no anti-aliasing), as T26 says. A one-pixel stroke on an integer coordinate (the panel
  frame, the ticks) is therefore two pixels wide.
- The PNG draws what the SVG writes, element for element.
- Tick labels: one notation for a linear axis, taken from its largest tick: an exponent below `1e-4` or from `1e5` on
  (`0, 1e-6, 2e-6`), else a plain decimal. A log axis labels each decade by its own size (`0.001, 0.0001, 1e-5`). One
  common exponent said once was not taken: the three renderers and `Plot` would each need a place for it.
- `the_palette_is_that_of_the_svg` reads `svg.rs` with `include_str!` from the line that starts `const PALETTE`: a rewrap of
  that line in `svg.rs` turns it red.

## Faults found and fixed here (asked by the coordinator)

- `SvgPlot::steps` did not hold a lane value up to a cell with no level; `render/png.rs` follows.
- `SvgPlot::steps` subtracted `i128`s across the whole range; now `abs_diff`.
- `Axis::label` wrote `0e-7, 5e-7, 10e-7`. The Book's embedded `step.svg` (chapter `cli`) is re-pinned: the writer now
  labels its time axis `0, 1e-6 .. 5e-6` where it wrote `0.000001 .. 0.000005`. No block of the terminal lane's tests
  moves.

## What was tried, and how

No cargo. `render/{bitmap_font,raster,png,svg}.rs` compiled with `rustc --test` against the `.rlib` files of
`/var/tmp/target-cli` (a `piperine-api` of the contract's build): the 24 unit tests of those four files pass. PNGs of a
transient with two lanes, of an AC plot and of the batches family were written and looked at. Four tests of
`tests/commands/plot_png.rs` pass against a stand-in for the binary (the table printed by
`/var/tmp/trunk-check/piperine`, plotted by this lane's code; the SVG of `step` is the trunk binary's own).

Not run: `another_extension_exits_1_naming_plot_and_the_two` (the stand-in cannot refuse), the `plot_png` tests through
the built binary, `cargo build`, the guards.

After the three fixes: `plot.rs` (with `plot/family.rs`) compiled against a stand-in for the parts of `piperine-api` it
reads, 10 tests pass; `svg`, `png`, `raster`, the font and `text_plot.rs` of `origin/cli-packages/terminal` compiled
against it, 38 tests pass; the SVG written for the Book's run equals the figure of `content.html`. Not run:
`piperine-api`'s other tests, `book::the_plot_in_the_chapter_is_the_file_the_binary_writes`.
