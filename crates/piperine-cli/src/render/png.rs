//! `PngPlot`: a plot as a PNG image, the geometry of the SVG drawn on a canvas of pixels.
//!
//! It draws what `render::svg` writes, element for element and in its order, at the same coordinates and in the same
//! colours; only the letter shapes are its own (`render::bitmap_font`).

use std::io::{self, Write};

use piperine_api::plot::{Axis, Panel, Rectangle};
use piperine_api::{Plot, TableCell};

use crate::render::raster::{Raster, TextAnchor};

/// The colour of the signal at index `i`, repeating after eight: the SVG's strokes as bytes.
const PALETTE: [[u8; 3]; 8] = [[0x1f, 0x77, 0xb4], [0xd6, 0x27, 0x28], [0x2c, 0xa0, 0x2c], [0xff, 0x7f, 0x0e], [0x94, 0x67, 0xbd], [0x8c, 0x56, 0x4b], [0xe3, 0x77, 0xc2], [0x17, 0xbe, 0xcf]];

/// The colour of a panel's frame.
const FRAME: [u8; 3] = [0x88; 3];

/// The colour of a tick mark.
const MARK: [u8; 3] = [0x44; 3];

/// The colour of a text.
const INK: [u8; 3] = [0; 3];

/// The length of a tick mark.
const TICK: f64 = 6.0;

/// A plot laid out as an image.
pub struct PngPlot;

impl PngPlot {
    /// The whole image, `plot.width` by `plot.height` pixels.
    pub fn write(plot: &Plot, out: &mut dyn Write) -> io::Result<()> {
        PngPlot::draw(plot).png(out)
    }

    /// The canvas the image is made of.
    fn draw(plot: &Plot) -> Raster {
        let mut raster = Raster::new(plot.width as u32, plot.height as u32);
        for (i, panel) in plot.panels.iter().enumerate() {
            // the x axis is labelled under the lowest lane, which only a one-panel plot has
            let base = plot.lanes.last().filter(|_| i == 0).map_or(panel.area.top + panel.area.height, |lane| lane.area.top + lane.area.height);
            PngPlot::panel(panel, base, &mut raster);
            for (s, series) in panel.series.iter().enumerate() {
                for run in &series.runs {
                    PngPlot::path(run, PALETTE[s % PALETTE.len()], &mut raster);
                }
            }
        }
        if let Some(panel) = plot.panels.first() {
            PngPlot::lanes(plot, panel, &mut raster);
            PngPlot::legend(plot, panel, &mut raster);
        }
        if let Some(note) = &plot.note {
            raster.text((plot.width - 8.0, 14.0), TextAnchor::End, false, note, INK);
        }
        raster
    }

    /// The frame of a panel, its axes with ticks, labels and titles.
    fn panel(panel: &Panel, base: f64, raster: &mut Raster) {
        let a = panel.area;
        raster.rectangle(a, FRAME);
        for tick in &panel.horizontal_axis.ticks {
            let x = panel.horizontal_axis.place(tick.value, a.left, a.left + a.width);
            raster.line((x, base), (x, base + TICK), 1.0, MARK);
            raster.text((x, base + TICK + 12.0), TextAnchor::Middle, false, &tick.label, INK);
        }
        for tick in &panel.vertical_axis.ticks {
            let y = panel.vertical_axis.place(tick.value, a.top + a.height, a.top);
            raster.line((a.left - TICK, y), (a.left, y), 1.0, MARK);
            raster.text((a.left - TICK - 3.0, y + 4.0), TextAnchor::End, false, &tick.label, INK);
        }
        raster.text((a.left + a.width / 2.0, base + TICK + 32.0), TextAnchor::Middle, false, &panel.horizontal_axis.title, INK);
        raster.text((16.0, a.top + a.height / 2.0), TextAnchor::Middle, true, &panel.vertical_axis.title, INK);
    }

    /// The points of one run joined, in the stroke of a signal; a run of one point draws nothing, as in the SVG.
    fn path(run: &[(f64, f64)], color: [u8; 3], raster: &mut Raster) {
        for pair in run.windows(2) {
            raster.line(pair[0], pair[1], 1.5, color);
        }
    }

    /// The step path and the name of each lane, coloured after the series of the first panel.
    fn lanes(plot: &Plot, panel: &Panel, raster: &mut Raster) {
        for (i, lane) in plot.lanes.iter().enumerate() {
            for run in PngPlot::steps(lane.area, &panel.horizontal_axis, &lane.steps, &panel.area) {
                PngPlot::path(&run, PALETTE[(panel.series.len() + i) % PALETTE.len()], raster);
            }
            raster.text((lane.area.left - 8.0, lane.area.top + lane.area.height / 2.0 + 4.0), TextAnchor::End, false, &lane.label, INK);
        }
    }

    /// A stroke and a name for each series of the first panel, then for each lane.
    fn legend(plot: &Plot, panel: &Panel, raster: &mut Raster) {
        let labels = panel.series.iter().map(|s| &s.label).chain(plot.lanes.iter().map(|l| &l.label));
        for (i, label) in labels.enumerate() {
            let (x, y) = (panel.area.left + panel.area.width - 160.0, panel.area.top + 14.0 + 16.0 * i as f64);
            raster.line((x, y - 4.0), (x + 18.0, y - 4.0), 2.0, PALETTE[i % PALETTE.len()]);
            raster.text((x + 24.0, y), TextAnchor::Start, false, label, INK);
        }
    }

    /// The runs of a lane's step path, as `SvgPlot` writes it: the value holds until the next abscissa; a bool is low or
    /// high; an integer is placed between the lane's smallest and largest; an unknown breaks the path, which starts again
    /// at the next known value.
    fn steps(lane: Rectangle, x: &Axis, steps: &[(f64, TableCell)], area: &Rectangle) -> Vec<Vec<(f64, f64)>> {
        let ints: Vec<i128> = steps.iter().filter_map(|(_, c)| if let TableCell::Integer(v) = c { Some(*v) } else { None }).collect();
        let (lo, hi) = (ints.iter().min().copied().unwrap_or(0), ints.iter().max().copied().unwrap_or(1));
        let level = |cell: &TableCell| -> Option<f64> {
            let unit = match cell {
                TableCell::Bool(b) => f64::from(u8::from(*b)),
                // the distances from the smallest, which `u128` holds however wide the lane
                TableCell::Integer(v) if hi > lo => v.abs_diff(lo) as f64 / hi.abs_diff(lo) as f64,
                TableCell::Integer(_) => 0.5,
                _ => return None,
            };
            Some(lane.top + lane.height - 4.0 - (lane.height - 8.0) * unit)
        };
        let mut runs: Vec<Vec<(f64, f64)>> = Vec::new();
        let mut previous: Option<f64> = None;
        for (at, cell) in steps {
            let px = x.place(*at, area.left, area.left + area.width);
            let current = level(cell);
            // the value before holds up to here, whatever follows it
            if let (Some(before), Some(run)) = (previous, runs.last_mut()) {
                run.push((px, before));
                run.extend(current.map(|y| (px, y)));
            } else if let Some(y) = current {
                runs.push(vec![(px, y)]);
            }
            previous = current;
        }
        runs
    }
}

#[cfg(test)]
mod tests {
    use piperine_api::{RequestAnalysis, RequestGrid, Table};

    use super::*;

    /// The plots these tests draw, and what a canvas holds in a region.
    struct SamplePlot;

    impl SamplePlot {
        /// The plot of `rows` of a transient under `columns`.
        fn transient(columns: &[&str], rows: Vec<Vec<TableCell>>) -> Plot {
            let table = Table::new(columns.iter().map(|c| c.to_string()).collect(), rows.into());
            Plot::of(&table, &RequestAnalysis::Transient { stop: 4.0, max_step: None, print_step: None, from: None }).expect("a plot")
        }

        /// time 0..4 and two real signals `a` (0..8) and `b` (8..0), the plot of `svg.rs`'s tests.
        fn two_signals() -> Plot {
            let rows = (0..5).map(|k| vec![TableCell::Real(f64::from(k)), TableCell::Real(f64::from(2 * k)), TableCell::Real(f64::from(8 - 2 * k))]).collect();
            SamplePlot::transient(&["time", "Top.a", "Top.b"], rows)
        }

        /// Whether some pixel of the columns and rows given has `color`.
        fn holds(raster: &Raster, columns: std::ops::Range<u32>, mut rows: std::ops::Range<u32>, color: [u8; 3]) -> bool {
            rows.any(|y| columns.clone().any(|x| raster.pixel(x, y) == color))
        }
    }

    #[test]
    fn the_image_is_the_plots_size() {
        let plot = SamplePlot::two_signals();
        let mut bytes = Vec::new();
        PngPlot::write(&plot, &mut bytes).expect("a vector takes writes");
        // `IHDR` begins at byte 16: 800 and 480 as four bytes each
        assert_eq!(bytes[12..16], *b"IHDR");
        assert_eq!(bytes[16..24], [0, 0, 0x03, 0x20, 0, 0, 0x01, 0xe0]);
        // and the image written is the canvas drawn
        let mut drawn = Vec::new();
        PngPlot::draw(&plot).png(&mut drawn).expect("a vector takes writes");
        assert_eq!(bytes, drawn);
    }

    #[test]
    fn the_first_point_of_a_series_is_its_colour_at_its_coordinates() {
        // as in the SVG: `a` runs from (70, 430) to (780, 20), `b` from (70, 20) to (780, 430)
        let raster = PngPlot::draw(&SamplePlot::two_signals());
        assert_eq!(raster.pixel(70, 430), [0x1f, 0x77, 0xb4]);
        assert_eq!(raster.pixel(780, 20), [0x1f, 0x77, 0xb4]);
        assert_eq!(raster.pixel(70, 20), [0xd6, 0x27, 0x28]);
        assert_eq!(raster.pixel(780, 430), [0xd6, 0x27, 0x28]);
        // half way, x = 425: `a` and `b` cross at y = 225
        assert_eq!(raster.pixel(247, 327), [0x1f, 0x77, 0xb4]);
        assert_eq!(raster.pixel(247, 122), [0xd6, 0x27, 0x28]);
        // the legend: a stroke of each colour from x = 620 to 638, 4 above the baselines 34 and 50
        assert_eq!(raster.pixel(630, 30), [0x1f, 0x77, 0xb4]);
        assert_eq!(raster.pixel(630, 46), [0xd6, 0x27, 0x28]);
        // and its name from x = 644, on the seven rows above the baseline
        assert!(SamplePlot::holds(&raster, 644..674, 27..34, INK));
        assert!(SamplePlot::holds(&raster, 644..674, 43..50, INK));
    }

    #[test]
    fn the_panel_frame_is_drawn() {
        // the area is x 70..780, y 20..430
        let raster = PngPlot::draw(&SamplePlot::two_signals());
        for (x, y) in [(400, 20), (400, 430), (70, 200), (780, 200)] {
            assert_eq!(raster.pixel(x, y), [0x88; 3], "({x}, {y})");
        }
        assert_eq!(raster.pixel(400, 100), [0xff; 3]);
    }

    #[test]
    fn the_ticks_labels_and_titles_are_drawn() {
        let raster = PngPlot::draw(&SamplePlot::two_signals());
        // x has the ticks 0, 0.5 .. 4: the one at 2 is at x = 425, down from 430; its label's baseline is 448
        assert_eq!(raster.pixel(425, 433), [0x44; 3]);
        assert!(SamplePlot::holds(&raster, 422..428, 441..448, INK), "the label of x = 2");
        // y has the ticks 0, 1 .. 8: the one at 4 is at y = 225, left of 70; its label ends at x = 61, baseline 229
        assert_eq!(raster.pixel(66, 225), [0x44; 3]);
        assert!(SamplePlot::holds(&raster, 55..61, 222..229, INK), "the label of y = 4");
        // `time` centred on 425 with the baseline at 468; `value` turned, its baseline the column 16
        assert!(SamplePlot::holds(&raster, 413..437, 461..468, INK), "the x title");
        assert!(SamplePlot::holds(&raster, 9..16, 210..240, INK), "the y title");
        assert!(!SamplePlot::holds(&raster, 16..30, 150..300, INK), "the y title reads upward, left of its baseline");
    }

    #[test]
    fn a_lane_is_drawn_below_the_panel() {
        // one bool `b` under the series `v`: the panel gives up 28, so the lane is y 402..430, its low level 426 and its
        // high 406; times 0, 1, 2 are at x = 70, 425, 780, and each value holds until the next
        let row = |t: f64, b: bool| vec![TableCell::Real(t), TableCell::Real(t), TableCell::Bool(b)];
        let raster = PngPlot::draw(&SamplePlot::transient(&["time", "v", "b"], vec![row(0.0, false), row(1.0, true), row(2.0, false)]));
        // the second colour: the lane comes after the one series
        let red = [0xd6, 0x27, 0x28];
        for (x, y) in [(200, 426), (425, 416), (600, 406), (780, 416)] {
            assert_eq!(raster.pixel(x, y), red, "({x}, {y})");
        }
        assert_ne!(raster.pixel(200, 406), red);
        assert_ne!(raster.pixel(600, 426), red);
        // its name ends at x = 62 with the baseline at 420
        assert!(SamplePlot::holds(&raster, 56..62, 413..420, INK));
        // an integer is between the smallest and the largest, here 0 and 10: 5 is half way, at 416; an unknown breaks
        let row = |t: f64, n: TableCell| vec![TableCell::Real(t), TableCell::Real(t), n];
        let cells = vec![row(0.0, TableCell::Integer(0)), row(1.0, TableCell::Integer(5)), row(2.0, TableCell::Text("x".into())), row(3.0, TableCell::Integer(10)), row(4.0, TableCell::Integer(10))];
        let raster = PngPlot::draw(&SamplePlot::transient(&["time", "v", "n"], cells));
        // times 0 to 4 are 177.5 apart from x = 70. The path, as the SVG's: M70 426 L247.5 426 L247.5 416 L425 416, the 5
        // held up to the unknown, then a new one from M602.5 406 to L780 406
        assert_eq!(raster.pixel(150, 426), red);
        assert_eq!(raster.pixel(247, 420), red);
        assert_eq!(raster.pixel(300, 416), red, "5 holds until the unknown");
        assert_eq!(raster.pixel(424, 416), red);
        assert_ne!(raster.pixel(500, 416), red, "nothing is drawn of the unknown");
        assert_ne!(raster.pixel(500, 406), red);
        assert_eq!(raster.pixel(700, 406), red);
        // the widest integers: the ends are low and high
        let cells = vec![row(0.0, TableCell::Integer(i128::MIN)), row(2.0, TableCell::Integer(i128::MAX)), row(4.0, TableCell::Integer(0))];
        let raster = PngPlot::draw(&SamplePlot::transient(&["time", "v", "n"], cells));
        assert_eq!(raster.pixel(200, 426), red);
        assert_eq!(raster.pixel(600, 406), red);
        assert_eq!(raster.pixel(780, 416), red);
    }

    #[test]
    fn the_palette_is_that_of_the_svg() {
        let line = include_str!("svg.rs").lines().find(|line| line.starts_with("const PALETTE")).expect("the SVG's palette");
        let strokes: Vec<[u8; 3]> = line.split("\"#").skip(1).map(|hex| [0, 2, 4].map(|at| u8::from_str_radix(&hex[at..at + 2], 16).expect("two hex digits"))).collect();
        assert_eq!(strokes, PALETTE);
    }

    #[test]
    fn the_same_plot_is_the_same_png() {
        let bytes = || {
            let mut bytes = Vec::new();
            PngPlot::write(&SamplePlot::two_signals(), &mut bytes).expect("a vector takes writes");
            bytes
        };
        assert_eq!(bytes(), bytes());
    }

    #[test]
    fn an_ac_plot_has_two_panels() {
        // 800 by 640, the panels y 20..285 and 325..590; dB of 1, 0.5, 0.1 is 0, -6, -20 over the range -20..0, the
        // phase 0, -45, -90 over -90..0, so both curves start at the top left of their panel and end at its bottom right
        let row = |f: f64, m: f64, p: f64| vec![TableCell::Real(f), TableCell::Real(m), TableCell::Real(p)];
        let table = Table::of(vec!["freq".into(), piperine_api::TableColumn::magnitude("T.o", Some(0)), piperine_api::TableColumn::phase("T.o", Some(0))], vec![row(1e3, 1.0, 0.0), row(1e5, 0.5, -45.0), row(1e7, 0.1, -90.0)].into());
        let plot = Plot::of(&table, &RequestAnalysis::Ac { from: 1e3, to: 1e7, grid: RequestGrid::PerDecade(1) }).expect("a plot");
        let raster = PngPlot::draw(&plot);
        assert_eq!((raster.width(), raster.height()), (800, 640));
        for (x, y) in [(400, 20), (400, 285), (400, 325), (400, 590)] {
            assert_eq!(raster.pixel(x, y), [0x88; 3], "({x}, {y})");
        }
        for (x, y) in [(70, 20), (780, 285), (70, 325), (780, 590)] {
            assert_eq!(raster.pixel(x, y), [0x1f, 0x77, 0xb4], "({x}, {y})");
        }
    }
}
