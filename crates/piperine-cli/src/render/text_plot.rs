//! `TextPlot`: a plot drawn in characters on a terminal. The geometry is `piperine_api::Plot`'s, as the SVG's: each
//! panel is a title line, a frame with the vertical range on its left border and the horizontal range under it; then a row
//! for each discrete lane and a legend line for each drawn series. Nothing narrower than a column is hidden: a frame shows
//! every row the points of a column span, and a lane marks a column in which its signal takes more than one value. No line is longer than 100 characters or ends with a
//! space, and the same plot is the same text.

use std::io::{self, Write};

use piperine_api::plot::{Axis, Lane, Panel, Series};
use piperine_api::{Plot, TableCell};

/// The most characters of a line.
const WIDTH: usize = 100;
/// The rows of a frame between its two borders: with them, the frame is 24 rows high.
const ROWS: usize = 22;
/// The mark of the series at index `k`; a panel draws no more series than there are marks.
const MARKS: [char; 8] = ['*', '+', 'o', 'x', '#', '@', '%', '&'];
/// The mark of a column of a lane in which the signal takes more than one value.
const CHANGES: char = '!';
/// The most characters of the column at the left of the frames, which names the lanes and the vertical range.
const LABEL: usize = 30;

/// A plot laid out as lines of text.
pub struct TextPlot;

impl TextPlot {
    /// Every panel, lane and legend line, none longer than 100 characters.
    pub fn write(plot: &Plot, out: &mut dyn Write) -> io::Result<()> {
        let columns = TextColumns::of(plot);
        if let Some(note) = &plot.note {
            writeln!(out, "{note}")?;
        }
        for panel in &plot.panels {
            TextPlot::panel(panel, columns, out)?;
        }
        let Some(first) = plot.panels.first() else { return Ok(()) };
        let mut changes = false;
        for lane in &plot.lanes {
            changes |= TextPlot::lane(lane, &first.horizontal_axis, columns, out)?;
        }
        TextPlot::legend(&first.series, out)?;
        if changes {
            writeln!(out, "{CHANGES} more than one value in the column")?;
        }
        Ok(())
    }

    /// The vertical title, the frame with its series and the line of the horizontal axis.
    fn panel(panel: &Panel, columns: TextColumns, out: &mut dyn Write) -> io::Result<()> {
        let mut canvas = TextCanvas::of(columns.inside());
        for (series, mark) in panel.series.iter().zip(MARKS) {
            canvas.draw(series, panel, mark);
        }
        let y = &panel.vertical_axis;
        let border = "-".repeat(columns.inside());
        writeln!(out, "{}", TextPlot::fitted(&y.title, WIDTH).trim_end())?;
        writeln!(out, "{:>width$} +{border}+", TextPlot::bound(y, y.max), width = columns.label)?;
        for row in &canvas.cells {
            writeln!(out, "{:>width$} |{}|", "", row.iter().collect::<String>(), width = columns.label)?;
        }
        writeln!(out, "{:>width$} +{border}+", TextPlot::bound(y, y.min), width = columns.label)?;
        writeln!(out, "{}", TextPlot::horizontal(&panel.horizontal_axis, columns))
    }

    /// The minimum of the horizontal axis under the left of the frame, its title in the middle, the maximum at the right.
    fn horizontal(axis: &Axis, columns: TextColumns) -> String {
        let min = TextPlot::bound(axis, axis.min);
        let max = TextPlot::bound(axis, axis.max);
        let mut line = format!("{}{min}", " ".repeat(columns.label + 2));
        let used = line.chars().count();
        let right = WIDTH.saturating_sub(max.chars().count());
        // one space at each side of the title
        let title = TextPlot::fitted(&axis.title, right.saturating_sub(used + 2));
        let length = title.chars().count();
        if length > 0 {
            let centred = (columns.label + 2 + columns.inside() / 2).saturating_sub(length / 2);
            let at = centred.min(right - length - 1).max(used + 1);
            line.push_str(&" ".repeat(at - used));
            line.push_str(title.trim_end());
        }
        line.push_str(&" ".repeat(right.saturating_sub(line.chars().count()).max(1)));
        line.push_str(&max);
        line
    }

    /// An end of an axis as its ticks are written; a value that is no tick is written to six significant digits.
    fn bound(axis: &Axis, value: f64) -> String {
        let rounded = format!("{value:.5e}").parse::<f64>().unwrap_or(value);
        if let Some(tick) = axis.ticks.iter().find(|tick| tick.value == rounded) {
            return tick.label.clone();
        }
        if rounded == 0.0 {
            "0".to_string()
        } else if (1e-6..1e5).contains(&rounded.abs()) {
            rounded.to_string()
        } else {
            format!("{rounded:e}")
        }
    }

    /// One lane: `_` while low, `#` while high, a space where it has no value, [`CHANGES`] where one column holds more
    /// than one value; a value holds until the next abscissa. Says whether some column is so marked.
    fn lane(lane: &Lane, horizontal: &Axis, columns: TextColumns, out: &mut dyn Write) -> io::Result<bool> {
        let integers = lane.steps.iter().filter_map(|(_, cell)| if let TableCell::Integer(v) = cell { Some(*v) } else { None });
        let (low, high) = (integers.clone().min().unwrap_or(0), integers.max().unwrap_or(1));
        let mark = |cell: &TableCell| match cell {
            TableCell::Bool(true) => '#',
            TableCell::Bool(false) => '_',
            // above the middle of the lane's range
            TableCell::Integer(v) if v.abs_diff(low) > high.abs_diff(*v) => '#',
            TableCell::Integer(_) => '_',
            _ => ' ',
        };
        let inside = columns.inside();
        let steps: Vec<(usize, &TableCell)> = lane.steps.iter().map(|(at, cell)| (TextCanvas::cell(horizontal.place(*at, 0.0, 1.0), inside), cell)).collect();
        let mut row = vec![' '; inside];
        let mut before: Option<(usize, &TableCell)> = None;
        for (index, &(column, cell)) in steps.iter().enumerate() {
            // the abscissae of one column follow each other, since a sweep goes one way
            row[column] = match before {
                Some((same, value)) if same == column && (value != cell || row[column] == CHANGES) => CHANGES,
                _ => mark(cell),
            };
            before = Some((column, cell));
            if let Some(&(next, _)) = steps.get(index + 1) {
                // the columns between this abscissa and the next, which a descending sweep has at the left
                for between in row.iter_mut().take(column.max(next)).skip(column.min(next) + 1) {
                    *between = mark(cell);
                }
            }
        }
        let changes = row.contains(&CHANGES);
        let label = TextPlot::fitted(&lane.label, columns.label);
        writeln!(out, "{label:>width$} |{}|", row.into_iter().collect::<String>(), width = columns.label)?;
        Ok(changes)
    }

    /// `<mark> <label>` for each drawn series, then the names of those that have no mark left.
    fn legend(series: &[Series], out: &mut dyn Write) -> io::Result<()> {
        for (series, mark) in series.iter().zip(MARKS) {
            writeln!(out, "{mark} {}", TextPlot::fitted(&series.label, WIDTH - 2).trim_end())?;
        }
        let Some(left) = series.get(MARKS.len()..).filter(|left| !left.is_empty()) else { return Ok(()) };
        // one line while the names fit in it, else as many as they need: none is left out
        let mut line = "not drawn:".to_string();
        for (index, series) in left.iter().enumerate() {
            let comma = if index + 1 < left.len() { "," } else { "" };
            let name = format!("{}{comma}", TextPlot::fitted(&series.label, WIDTH - 3).trim_end());
            if line.chars().count() + 1 + name.chars().count() > WIDTH {
                writeln!(out, "{line}")?;
                line = format!("  {name}");
            } else {
                line.push(' ');
                line.push_str(&name);
            }
        }
        writeln!(out, "{line}")
    }

    /// `text` in at most `width` characters: its end, after `...`, when it is longer, since the end of a path names the
    /// signal.
    fn fitted(text: &str, width: usize) -> String {
        let length = text.chars().count();
        if length <= width {
            return text.to_string();
        }
        let dots = width.min(3);
        let kept: String = text.chars().skip(length - (width - dots)).collect();
        format!("{}{kept}", ".".repeat(dots))
    }
}

/// How the columns of a line are shared by the label at the left and the inside of a frame.
#[derive(Clone, Copy)]
struct TextColumns {
    /// The characters of the longest lane name or vertical bound.
    label: usize,
}

impl TextColumns {
    /// The columns of `plot`: one width for every frame and lane, so that they stand under each other.
    fn of(plot: &Plot) -> TextColumns {
        let bounds = plot.panels.iter().flat_map(|panel| {
            let y = &panel.vertical_axis;
            [TextPlot::bound(y, y.min), TextPlot::bound(y, y.max)]
        });
        let lanes = plot.lanes.iter().map(|lane| lane.label.clone());
        let widest = bounds.chain(lanes).map(|text| text.chars().count()).max().unwrap_or(0);
        TextColumns { label: widest.min(LABEL) }
    }

    /// The columns between the two borders of a frame: the line less the label, a space and the borders.
    fn inside(self) -> usize {
        WIDTH - self.label - 3
    }
}

/// The cells inside a frame, spaces at first.
struct TextCanvas {
    /// The rows from the top, each from the left.
    cells: Vec<Vec<char>>,
}

impl TextCanvas {
    /// An empty canvas `columns` wide.
    fn of(columns: usize) -> TextCanvas {
        TextCanvas { cells: vec![vec![' '; columns]; ROWS] }
    }

    /// The one of `count` cells at `fraction` of the way from the first to the last.
    fn cell(fraction: f64, count: usize) -> usize {
        let last = count.saturating_sub(1);
        // a cast from a float saturates, so a fraction below 0 is the first cell
        ((fraction * last as f64).round() as usize).min(last)
    }

    /// The runs of `series`, each point placed as in the panel's area and joined to the one before it.
    fn draw(&mut self, series: &Series, panel: &Panel, mark: char) {
        let columns = self.cells.first().map_or(0, Vec::len);
        let area = panel.area;
        for run in &series.runs {
            let mut before = None;
            for (x, y) in run {
                let at = (TextCanvas::cell((x - area.left) / area.width, columns), TextCanvas::cell((y - area.top) / area.height, ROWS));
                self.join(before.unwrap_or(at), at, mark);
                before = Some(at);
            }
        }
    }

    /// `mark` on every cell of the straight way from `from` to `to`, both `(column, row)` and both included.
    fn join(&mut self, from: (usize, usize), to: (usize, usize), mark: char) {
        let across = to.0 as f64 - from.0 as f64;
        let down = to.1 as f64 - from.1 as f64;
        let steps = from.0.abs_diff(to.0).max(from.1.abs_diff(to.1));
        for step in 0..=steps {
            let part = if steps == 0 { 0.0 } else { step as f64 / steps as f64 };
            let column = (from.0 as f64 + (across * part).round()) as usize;
            let row = (from.1 as f64 + (down * part).round()) as usize;
            self.cells[row][column] = mark;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use piperine_api::{RequestAnalysis, RequestGrid, Table};

    /// The whole text of the plot of [`Drawn::two_signals`], written from the design: 96 by 22 cells inside the frame,
    /// the five instants at columns 0, 24, 48, 71 and 95, the values 0, 2, 4, 6 and 8 at rows 21, 16, 11, 5 and 0 from
    /// the top, the points joined straight, and `Top.b`, drawn second, holding the shared cells.
    const TWO_SIGNALS: [&str; 28] = [
        "value",
        "8 +------------------------------------------------------------------------------------------------+",
        "  |+++                                                                                          ***|",
        "  |   +++++                                                                                *****   |",
        "  |        ++++                                                                       *****        |",
        "  |            +++++                                                              ****             |",
        "  |                 +++++                                                    *****                 |",
        "  |                      ++++                                            ****                      |",
        "  |                          ++++                                    ****                          |",
        "  |                              ++++                            ****                              |",
        "  |                                  ++++                    ****                                  |",
        "  |                                      ++++            ****                                      |",
        "  |                                          ++++    ****                                          |",
        "  |                                              +++++                                             |",
        "  |                                         *****     ++++                                         |",
        "  |                                    *****              +++++                                    |",
        "  |                                ****                        +++++                               |",
        "  |                           *****                                 ++++                           |",
        "  |                      *****                                          +++++                      |",
        "  |                 *****                                                    +++++                 |",
        "  |            *****                                                              ++++             |",
        "  |        ****                                                                       +++++        |",
        "  |   *****                                                                                +++++   |",
        "  |***                                                                                          +++|",
        "0 +------------------------------------------------------------------------------------------------+",
        "   0                                             time                                              4",
        "* Top.a",
        "+ Top.b",
    ];

    /// The plots these tests draw, and the text each lays out as.
    struct Drawn;

    impl Drawn {
        /// A `transient` plot of `rows` under `columns`.
        fn transient(columns: &[&str], rows: Vec<Vec<TableCell>>) -> Plot {
            let table = Table::new(columns.iter().map(|name| name.to_string()).collect(), rows.into());
            let analysis = RequestAnalysis::Transient { stop: 4.0, max_step: None, print_step: None, from: None };
            Plot::of(&table, &analysis).expect("a plot")
        }

        /// A row of reals.
        fn reals(values: &[f64]) -> Vec<TableCell> {
            values.iter().map(|value| TableCell::Real(*value)).collect()
        }

        /// time 0..4 and two real signals: `Top.a` from 0 up to 8 and `Top.b` from 8 down to 0.
        fn two_signals() -> Plot {
            let rows = (0..5).map(|k| Drawn::reals(&[f64::from(k), f64::from(2 * k), f64::from(8 - 2 * k)])).collect();
            Drawn::transient(&["time", "Top.a", "Top.b"], rows)
        }

        /// `count` signals `s0`, `s1`, .. over two instants.
        fn signals(count: usize) -> Plot {
            let names: Vec<String> = (0..count).map(|k| format!("s{k}")).collect();
            let columns: Vec<&str> = std::iter::once("time").chain(names.iter().map(String::as_str)).collect();
            let rows = [0.0, 1.0].iter().map(|at| Drawn::reals(&std::iter::once(*at).chain((0..count).map(|k| k as f64 + at)).collect::<Vec<f64>>())).collect();
            Drawn::transient(&columns, rows)
        }

        /// A transient of a real `v` held at 0 and the discrete `name` with `cells` at the instants 0, 1, 2, ..
        fn lane(name: &str, cells: [TableCell; 4]) -> Plot {
            let rows = cells.into_iter().enumerate().map(|(k, cell)| vec![TableCell::Real(k as f64), TableCell::Real(0.0), cell]).collect();
            Drawn::transient(&["time", "v", name], rows)
        }

        fn text(plot: &Plot) -> String {
            let mut out = Vec::new();
            TextPlot::write(plot, &mut out).expect("a vector takes writes");
            String::from_utf8(out).expect("text")
        }
    }

    #[test]
    fn a_rising_line_goes_from_the_bottom_left_to_the_top_right() {
        // one-character bounds, `0` and `1`, leave 100 - 1 - 3 = 96 cells inside the frame: columns 3 to 98 of a line.
        // Line 0 is the title, line 1 the top border, lines 2 to 23 the cells, line 24 the bottom border
        let text = Drawn::text(&Drawn::transient(&["time", "v"], vec![Drawn::reals(&[0.0, 0.0]), Drawn::reals(&[1.0, 1.0])]));
        let lines: Vec<Vec<char>> = text.lines().map(|line| line.chars().collect()).collect();
        assert_eq!((lines[23][3], lines[2][98]), ('*', '*'), "{text}");
        assert_eq!((lines[2][3], lines[23][98]), (' ', ' '), "{text}");
    }

    #[test]
    fn two_signals_are_drawn_whole() {
        let text = Drawn::text(&Drawn::two_signals());
        assert_eq!(text, format!("{}\n", TWO_SIGNALS.join("\n")), "\n{text}");
    }

    #[test]
    fn two_series_have_two_marks_and_two_legend_lines() {
        let text = Drawn::text(&Drawn::two_signals());
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[lines.len() - 2..], ["* Top.a", "+ Top.b"], "{text}");
        // `Top.a` starts at the bottom left of the frame, `Top.b` at its top left
        assert_eq!((lines[23].chars().nth(3), lines[2].chars().nth(3)), (Some('*'), Some('+')), "{text}");
    }

    #[test]
    fn no_line_is_longer_than_100_columns_or_ends_with_a_space() {
        let long = "Top.a_very_long_instance_name_that_goes_on.and_another_one_under_it.and_a_third_one_still.the_signal_itself";
        let flag = format!("{long}_flag");
        let rows = (0..3).map(|k| vec![TableCell::Real(f64::from(k)), TableCell::Real(f64::from(k)), TableCell::Bool(k == 1)]).collect();
        let named = Drawn::text(&Drawn::transient(&["time", long, &flag], rows));
        // a name that does not fit keeps its end
        assert!(named.lines().any(|line| line.starts_with("* ...") && line.ends_with("the_signal_itself")), "{named}");
        assert!(named.lines().any(|line| line.starts_with("...") && line.contains("the_signal_itself_flag |")), "{named}");
        for text in [named, Drawn::text(&Drawn::signals(40)), Drawn::text(&Drawn::two_signals())] {
            for line in text.lines() {
                assert!(line.chars().count() <= 100 && !line.ends_with(' '), "`{line}`\n{text}");
            }
        }
    }

    #[test]
    fn the_ranges_are_on_the_borders() {
        // values 0..8 and time 0..4: the maximum on the frame's first line, the minimum on its last, the horizontal range
        // under it with the title in the middle
        let text = Drawn::text(&Drawn::two_signals());
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[1], format!("8 +{}+", "-".repeat(96)), "{text}");
        assert_eq!(lines[24], format!("0 +{}+", "-".repeat(96)), "{text}");
        assert!(lines[25].starts_with("   0 ") && lines[25].ends_with(" 4") && lines[25].contains(" time "), "{text}");
        assert_eq!(lines[25].chars().count(), 100, "{text}");
    }

    #[test]
    fn a_lane_is_low_then_high() {
        // the name `Top.b` is 5 characters, so 92 cells: the instants 0, 1, 2, 3 are at columns 0, 30, 61 and 91, and
        // each value holds until the next instant
        let text = Drawn::text(&Drawn::lane("Top.b", [false, true, false, false].map(TableCell::Bool)));
        let expected = format!("Top.b |{}{}{}|", "_".repeat(30), "#".repeat(31), "_".repeat(31));
        assert!(text.lines().any(|line| line == expected), "{text}");
        // one value in each column: the mark of a change is neither drawn nor explained
        assert!(!text.contains('!'), "{text}");
    }

    #[test]
    fn a_pulse_narrower_than_a_column_is_seen_in_its_lane() {
        // 1 ns high in a 1 us run: the instants 400 ns and 401 ns are both at column 36 of the 92 (0.4 and 0.401 of 91)
        let rows = [(0.0, false), (400e-9, true), (401e-9, false), (1e-6, false)].iter().map(|(at, b)| vec![TableCell::Real(*at), TableCell::Real(0.0), TableCell::Bool(*b)]).collect();
        let text = Drawn::text(&Drawn::transient(&["time", "v", "Top.p"], rows));
        let expected = format!("Top.p |{}!{}|", "_".repeat(36), "_".repeat(55));
        assert!(text.lines().any(|line| line == expected), "{text}");
        assert_eq!(text.lines().last(), Some("! more than one value in the column"), "{text}");
    }

    #[test]
    fn a_narrow_spike_reaches_the_row_of_its_maximum() {
        // 0 but for 1 ns at 1, in a 1 us run: the three instants of the spike are in one column of the 96, which holds
        // every row from the bottom to the top
        let rows = [(0.0, 0.0), (400e-9, 0.0), (400.5e-9, 1.0), (401e-9, 0.0), (1e-6, 0.0)].iter().map(|(at, v)| Drawn::reals(&[*at, *v])).collect();
        let text = Drawn::text(&Drawn::transient(&["time", "v"], rows));
        let lines: Vec<Vec<char>> = text.lines().map(|line| line.chars().collect()).collect();
        // column 38 of the 96 (0.4 of 95) is character 41 of a line
        for line in &lines[2..24] {
            assert_eq!(line[41], '*', "{text}");
        }
        assert_eq!((lines[2][40], lines[2][42]), (' ', ' '), "{text}");
    }

    #[test]
    fn an_integer_lane_is_high_above_the_middle_of_its_range() {
        // 0, 4, 2 (the middle of 0..4, not above it) and 3, at the columns of the lane above
        let text = Drawn::text(&Drawn::lane("Top.n", [0, 4, 2, 3].map(TableCell::Integer)));
        let expected = format!("Top.n |{}{}{}#|", "_".repeat(30), "#".repeat(31), "_".repeat(30));
        assert!(text.lines().any(|line| line == expected), "{text}");
    }

    #[test]
    fn a_ninth_series_is_named_and_not_drawn() {
        let eight = Drawn::text(&Drawn::signals(8));
        assert!(!eight.contains("not drawn") && eight.lines().any(|line| line == "& s7"), "{eight}");
        let ten = Drawn::text(&Drawn::signals(10));
        assert_eq!(ten.lines().last(), Some("not drawn: s8, s9"), "{ten}");
        assert!(!ten.lines().any(|line| line.ends_with(" s8")), "{ten}");
        // the names that do not fit in one line go on to the next, none left out
        let forty = Drawn::text(&Drawn::signals(40));
        for k in 8..40 {
            assert!(forty.split([' ', ',', '\n']).any(|word| word == format!("s{k}")), "s{k}\n{forty}");
        }
    }

    #[test]
    fn an_ac_plot_is_two_frames() {
        let row = |f: f64, m: f64, p: f64| Drawn::reals(&[f, m, p]);
        let table = Table::of(vec!["freq".into(), piperine_api::TableColumn::magnitude("T.o", Some(0)), piperine_api::TableColumn::phase("T.o", Some(0))], vec![row(1e3, 1.0, 0.0), row(1e5, 0.5, -45.0), row(1e7, 0.1, -90.0)].into());
        let ac = RequestAnalysis::Ac { from: 1e3, to: 1e7, grid: RequestGrid::PerDecade(1) };
        let text = Drawn::text(&Plot::of(&table, &ac).expect("a plot"));
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines.contains(&"magnitude (dB)") && lines.contains(&"phase (degrees)"), "{text}");
        assert_eq!(lines.iter().filter(|line| line.contains("+---")).count(), 4, "{text}");
        assert_eq!(lines.iter().filter(|line| line.contains(" 1000 ") && line.ends_with(" 1e7")).count(), 2, "{text}");
        // one legend for the two panels
        assert_eq!(lines.iter().filter(|line| **line == "* T.o").count(), 1, "{text}");
    }

    #[test]
    fn the_same_plot_is_the_same_text() {
        assert_eq!(Drawn::text(&Drawn::two_signals()), Drawn::text(&Drawn::two_signals()));
    }
}
