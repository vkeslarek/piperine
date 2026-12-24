# Lane png (T26 to T30): findings

## PARA REVISÃO

- A character takes 6 pixels along its text and stands on the 7 rows above the SVG's baseline; the design's "cell of 6
  by 9" is that advance and the 11 px line. No glyph has a descender (`g`, `p`, `q`, `y` sit on the baseline).
- A pixel is coloured or not (no anti-aliasing), as T26 says. A one-pixel stroke on an integer coordinate (the panel
  frame, the ticks) is therefore two pixels wide.
- The PNG draws what the SVG writes, its two quirks below included (design: element for element).
- `the_palette_is_the_svgs` reads `svg.rs` with `include_str!` from the line that starts `const PALETTE`: a rewrap of
  that line in `svg.rs` turns it red.

## Faults found (not this lane's files, not changed)

- `SvgPlot::steps` (`crates/piperine-cli/src/render/svg.rs`): a lane value followed by a cell with no level is not held
  up to that abscissa, since the horizontal step is written only when the next value is known. Lane values
  `0, 5, x, 10` at times 0 to 3 draw `M.. L(t1) 0 L(t1) 5` and then a new path at `t3`: nothing shows that 5 held from
  `t1` to `t2`. `Plot::steps`' documented rule is "the value holds until the next abscissa".
- `SvgPlot::steps`: `*v - lo` and `hi - lo` are `i128` subtractions; an integer lane spanning more than `i128::MAX`
  overflows (a panic in a debug build). `render/png.rs` saturates instead. Not run.
- `piperine-api` `Axis::label` (`plot.rs`): a time axis of 0 to 5e-6 is labelled `0e-7, 5e-7, 10e-7, .. 45e-7` (seen in
  the image; the SVG has the same labels).

## What was tried, and how

No cargo. `render/{bitmap_font,raster,png,svg}.rs` compiled with `rustc --test` against the `.rlib` files of
`/var/tmp/target-cli` (a `piperine-api` of the contract's build): the 24 unit tests of those four files pass. PNGs of a
transient with two lanes, of an AC plot and of the batches family were written and looked at. Four tests of
`tests/commands/plot_png.rs` pass against a stand-in for the binary (the table printed by
`/var/tmp/trunk-check/piperine`, plotted by this lane's code; the SVG of `step` is the trunk binary's own).

Not run: `another_extension_exits_1_naming_plot_and_the_two` (the stand-in cannot refuse), the `plot_png` tests through
the built binary, `cargo build`, the guards.
