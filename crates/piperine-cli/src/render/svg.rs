//! `SvgPlot`: a plot as one SVG document. The text of the SVG and nothing else: the
//! geometry (what is drawn where) is `piperine_api::Plot`'s. Per panel a `<rect>`; per tick a
//! `<line>` and a `<text>`; per axis a title `<text>`; one `<path class="series"
//! data-signal="...">` per series with one `M ... L ...` subpath per run of points; one
//! `<path class="lane" data-signal="...">` per lane; a legend. Coordinates are written with two
//! decimals and the colors come from a fixed palette by signal index, so the same plot is the
//! same bytes.

use std::io::{self, Write};

use piperine_api::plot::{Axis, Panel, Rectangle};
use piperine_api::{TableCell, Plot};

/// The stroke of the signal at index `i`, repeating after eight.
const PALETTE: [&str; 8] = ["#1f77b4", "#d62728", "#2ca02c", "#ff7f0e", "#9467bd", "#8c564b", "#e377c2", "#17becf"];

/// The length of a tick mark.
const TICK: f64 = 6.0;

/// A plot laid out as a document a browser opens.
pub struct SvgPlot;

impl SvgPlot {
    /// The whole document.
    pub fn write(plot: &Plot, out: &mut dyn Write) -> io::Result<()> {
        writeln!(out, "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" font-family=\"sans-serif\" font-size=\"11\">", w = plot.width, h = plot.height)?;
        for (i, panel) in plot.panels.iter().enumerate() {
            // the x axis is labelled under the lowest lane, which only a one-panel plot has
            let base = plot.lanes.last().filter(|_| i == 0).map_or(panel.area.top + panel.area.height, |lane| lane.area.top + lane.area.height);
            SvgPlot::panel(panel, base, out)?;
            for (s, series) in panel.series.iter().enumerate() {
                let mut d = String::new();
                for run in &series.runs {
                    for (k, (x, y)) in run.iter().enumerate() {
                        d.push_str(&format!("{}{x:.2} {y:.2} ", if k == 0 { "M" } else { "L" }));
                    }
                }
                writeln!(out, "<path class=\"series\" data-signal=\"{}\" d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.5\"/>", SvgPlot::escape(&series.label), d.trim_end(), PALETTE[s % PALETTE.len()])?;
            }
        }
        if let Some(note) = &plot.note {
            writeln!(out, "<text class=\"note\" x=\"{:.2}\" y=\"14.00\" text-anchor=\"end\">{}</text>", plot.width - 8.0, SvgPlot::escape(note))?;
        }
        let first = plot.panels.first();
        let series = first.map_or(0, |p| p.series.len());
        for (i, lane) in plot.lanes.iter().enumerate() {
            let Some(panel) = first else { break };
            writeln!(out, "<path class=\"lane\" data-signal=\"{}\" d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.5\"/>", SvgPlot::escape(&lane.label), SvgPlot::steps(lane.area, &panel.horizontal_axis, &lane.steps, &panel.area), PALETTE[(series + i) % PALETTE.len()])?;
            writeln!(out, "<text class=\"lane-label\" x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\">{}</text>", lane.area.left - 8.0, lane.area.top + lane.area.height / 2.0 + 4.0, SvgPlot::escape(&lane.label))?;
        }
        if let Some(panel) = first {
            let labels: Vec<&str> = panel.series.iter().map(|s| s.label.as_str()).chain(plot.lanes.iter().map(|l| l.label.as_str())).collect();
            for (i, label) in labels.iter().enumerate() {
                let (x, y) = (panel.area.left + panel.area.width - 160.0, panel.area.top + 14.0 + 16.0 * i as f64);
                writeln!(out, "<line class=\"legend\" x1=\"{x:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"2\"/>", y - 4.0, x + 18.0, y - 4.0, PALETTE[i % PALETTE.len()])?;
                writeln!(out, "<text class=\"legend-label\" x=\"{:.2}\" y=\"{y:.2}\">{}</text>", x + 24.0, SvgPlot::escape(label))?;
            }
        }
        writeln!(out, "</svg>")
    }

    /// The frame of a panel, its axes with ticks, labels and titles.
    fn panel(panel: &Panel, base: f64, out: &mut dyn Write) -> io::Result<()> {
        let a = panel.area;
        writeln!(out, "<rect class=\"panel\" x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"none\" stroke=\"#888888\"/>", a.left, a.top, a.width, a.height)?;
        for tick in &panel.horizontal_axis.ticks {
            let x = panel.horizontal_axis.place(tick.value, a.left, a.left + a.width);
            writeln!(out, "<line class=\"tick x\" x1=\"{x:.2}\" y1=\"{base:.2}\" x2=\"{x:.2}\" y2=\"{:.2}\" stroke=\"#444444\"/>", base + TICK)?;
            writeln!(out, "<text class=\"tick-label x\" x=\"{x:.2}\" y=\"{:.2}\" text-anchor=\"middle\">{}</text>", base + TICK + 12.0, SvgPlot::escape(&tick.label))?;
        }
        for tick in &panel.vertical_axis.ticks {
            let y = panel.vertical_axis.place(tick.value, a.top + a.height, a.top);
            writeln!(out, "<line class=\"tick y\" x1=\"{:.2}\" y1=\"{y:.2}\" x2=\"{:.2}\" y2=\"{y:.2}\" stroke=\"#444444\"/>", a.left - TICK, a.left)?;
            writeln!(out, "<text class=\"tick-label y\" x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\">{}</text>", a.left - TICK - 3.0, y + 4.0, SvgPlot::escape(&tick.label))?;
        }
        writeln!(out, "<text class=\"axis-title x\" x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\">{}</text>", a.left + a.width / 2.0, base + TICK + 32.0, SvgPlot::escape(&panel.horizontal_axis.title))?;
        writeln!(out, "<text class=\"axis-title y\" x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" transform=\"rotate(-90 {:.2} {:.2})\">{}</text>", 16.0, a.top + a.height / 2.0, 16.0, a.top + a.height / 2.0, SvgPlot::escape(&panel.vertical_axis.title))
    }

    /// A step path: the value holds until the next abscissa. A bool is low or high; an integer
    /// is placed between the lane's smallest and largest; an unknown breaks the path, which starts
    /// again at the next known value.
    fn steps(lane: Rectangle, x: &Axis, steps: &[(f64, TableCell)], area: &Rectangle) -> String {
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
        let mut d = String::new();
        let mut previous: Option<f64> = None;
        for (at, cell) in steps {
            let px = x.place(*at, area.left, area.left + area.width);
            let current = level(cell);
            // the value before holds up to here, whatever follows it
            if let Some(before) = previous {
                d.push_str(&format!("L{px:.2} {before:.2} "));
            }
            if let Some(y) = current {
                d.push_str(&format!("{}{px:.2} {y:.2} ", if previous.is_some() { "L" } else { "M" }));
            }
            previous = current;
        }
        d.trim_end().to_string()
    }

    /// Text safe inside an element or an attribute.
    fn escape(text: &str) -> String {
        text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use piperine_api::{RequestAnalysis, RequestGrid, Table};

    /// A transient plot of two signals, and the document it lays out as.
    struct SamplePlot;

    impl SamplePlot {
        /// time 0..4 and two real signals `a` (0..8) and `b` (8..0).
        fn two_signals() -> Table {
            let rows = (0..5).map(|k| vec![TableCell::Real(f64::from(k)), TableCell::Real(f64::from(2 * k)), TableCell::Real(f64::from(8 - 2 * k))]).collect();
            Table::new(vec!["time".into(), "Top.a".into(), "Top.b".into()], rows)
        }

        fn transient() -> RequestAnalysis {
            RequestAnalysis::Transient { stop: 4.0, max_step: None, print_step: None, from: None }
        }

        fn svg(table: &Table, analysis: &RequestAnalysis) -> String {
            let plot = Plot::of(table, analysis).expect("a plot");
            let mut out = Vec::new();
            SvgPlot::write(&plot, &mut out).expect("a vector takes writes");
            String::from_utf8(out).expect("text")
        }
    }

    #[test]
    fn one_path_per_signal_with_its_name_and_a_legend() {
        // CLI-22 AC 2: a `series` path per real signal carrying its full path in `data-signal`,
        // and a legend naming each; the first point of `Top.a` (time 0, value 0) is the plot
        // area's bottom left, (70, 430), the last (time 4, value 8) its top right, (780, 20)
        let text = SamplePlot::svg(&SamplePlot::two_signals(), &SamplePlot::transient());
        assert_eq!(text.matches("<path class=\"series\"").count(), 2, "{text}");
        let a = text.lines().find(|l| l.contains("data-signal=\"Top.a\"")).expect("a path for Top.a");
        assert!(a.contains("d=\"M70.00 430.00 L247.50 327.50 L425.00 225.00 L602.50 122.50 L780.00 20.00\""), "{a}");
        let b = text.lines().find(|l| l.contains("data-signal=\"Top.b\"")).expect("a path for Top.b");
        assert!(b.contains("d=\"M70.00 20.00 "), "{b}");
        assert_eq!(text.matches("class=\"legend-label\"").count(), 2);
        assert!(text.contains(">Top.a</text>") && text.contains(">Top.b</text>"));
        assert!(text.starts_with("<svg ") && text.trim_end().ends_with("</svg>"));
        assert_eq!(text.matches("<rect class=\"panel\"").count(), 1);
    }

    #[test]
    fn each_axis_has_ticks_labels_and_a_title() {
        // CLI-22 AC 4: x is `time` with ticks 0..4 (step 0.5 would be 9, step 1 is 5; the
        // smallest step with at most 10 ticks is 0.5), y has ticks 0..8 (step 1, 9 ticks); each
        // tick is a `<line>` and a `<text>`, and each axis has one title
        let text = SamplePlot::svg(&SamplePlot::two_signals(), &SamplePlot::transient());
        let x_ticks = text.matches("class=\"tick x\"").count();
        let y_ticks = text.matches("class=\"tick y\"").count();
        assert_eq!((x_ticks, y_ticks), (9, 9), "{text}");
        assert_eq!(text.matches("class=\"tick-label x\"").count(), 9);
        assert_eq!(text.matches("class=\"tick-label y\"").count(), 9);
        assert_eq!(text.matches("class=\"axis-title x\"").count(), 1);
        assert_eq!(text.matches("class=\"axis-title y\"").count(), 1);
        assert!(text.contains(">time</text>"));
        // an ac plot has two panels, so two of each axis, `freq` titling both x axes
        let row = |f: f64, m: f64, p: f64| vec![TableCell::Real(f), TableCell::Real(m), TableCell::Real(p)];
        let table = Table::of(vec!["freq".into(), piperine_api::TableColumn::magnitude("T.o", Some(0)), piperine_api::TableColumn::phase("T.o", Some(0))], vec![row(1e3, 1.0, 0.0), row(1e5, 0.5, -45.0), row(1e7, 0.1, -90.0)].into());
        let ac = SamplePlot::svg(&table, &RequestAnalysis::Ac { from: 1e3, to: 1e7, grid: RequestGrid::PerDecade(1) });
        assert_eq!(ac.matches("<rect class=\"panel\"").count(), 2);
        assert_eq!(ac.matches("class=\"axis-title x\"").count(), 2);
        assert_eq!(ac.matches(">freq</text>").count(), 2);
        assert!(ac.contains(">magnitude (dB)</text>") && ac.contains(">phase (degrees)</text>"));
    }

    /// The path of the one lane of a transient whose discrete column holds `cells` at the times 0, 1, 2, ..
    struct SampleLane;

    impl SampleLane {
        fn path(cells: Vec<TableCell>) -> String {
            let rows: Vec<Vec<TableCell>> = cells.into_iter().enumerate().map(|(k, cell)| vec![TableCell::Real(k as f64), cell]).collect();
            let table = Table::new(vec!["time".into(), "n".into()], rows.into());
            let text = SamplePlot::svg(&table, &SamplePlot::transient());
            let line = text.lines().find(|l| l.starts_with("<path class=\"lane\"")).expect("a lane");
            let from = line.find(" d=\"").expect("a path") + 4;
            line[from..from + line[from..].find('"').expect("its end")].to_string()
        }
    }

    #[test]
    fn a_lane_value_holds_until_the_next_abscissa_even_an_unknown_one() {
        // one lane leaves the panel 410 - 28 = 382 high, so the lane is y 402..430, low at 426 and high at 406. Times 0
        // to 3 are x = 70, 306.67, 543.33, 780. 0 holds to t = 1, 10 from there to t = 2 although nothing is known
        // then, and the path starts again at t = 3
        let cells = vec![TableCell::Integer(0), TableCell::Integer(10), TableCell::Text("x".into()), TableCell::Integer(5)];
        assert_eq!(SampleLane::path(cells), "M70.00 426.00 L306.67 426.00 L306.67 406.00 L543.33 406.00 M780.00 416.00");
    }

    #[test]
    fn a_lane_of_the_widest_integers_is_drawn() {
        // the span from the smallest to the largest `i128` is past `i128::MAX`: the ends are the lane's low and high, and
        // 0 is half way, at 416
        let cells = vec![TableCell::Integer(i128::MIN), TableCell::Integer(i128::MAX), TableCell::Integer(0)];
        assert_eq!(SampleLane::path(cells), "M70.00 426.00 L425.00 426.00 L425.00 406.00 L780.00 406.00 L780.00 416.00");
    }

    #[test]
    fn the_same_plot_is_the_same_bytes() {
        // CLI-22 AC 10
        assert_eq!(SamplePlot::svg(&SamplePlot::two_signals(), &SamplePlot::transient()), SamplePlot::svg(&SamplePlot::two_signals(), &SamplePlot::transient()));
        // a name with markup is escaped, never written raw
        let rows = vec![vec![TableCell::Real(0.0), TableCell::Real(1.0)], vec![TableCell::Real(1.0), TableCell::Real(2.0)]];
        let table = Table::new(vec!["time".into(), "a<b&\"c\"".into()], rows.into());
        let text = SamplePlot::svg(&table, &SamplePlot::transient());
        assert!(text.contains("data-signal=\"a&lt;b&amp;&quot;c&quot;\""), "{text}");
    }
}
