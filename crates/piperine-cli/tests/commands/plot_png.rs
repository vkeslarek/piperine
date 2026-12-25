//! `--plot <file>.png` through the binary: the image's size, the colour of each series at the points the SVG of the
//! same run writes, a sweep's family, the refusal of another extension, and the SVG left as it was.

use std::io::Read;
use std::path::Path;

use super::process::PiperineProcess;
use super::project_directories::ProjectDirectory;

/// A PNG the binary wrote, read back: 8-bit RGB with filter 0 on every row.
struct PngFile {
    /// Pixels in a row.
    width: usize,
    /// Rows.
    height: usize,
    /// The inflated data: a filter byte and three bytes a pixel, for each row.
    scanlines: Vec<u8>,
}

impl PngFile {
    /// Reads the chunks of `path` and inflates its image.
    fn read(path: &Path) -> PngFile {
        let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(bytes[..8], *b"\x89PNG\r\n\x1a\n", "the signature of {}", path.display());
        let word = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().expect("four bytes")) as usize;
        let (mut width, mut height, mut data, mut at) = (0, 0, Vec::new(), 8);
        while at < bytes.len() {
            let length = word(at);
            match &bytes[at + 4..at + 8] {
                b"IHDR" => {
                    (width, height) = (word(at + 8), word(at + 12));
                    assert_eq!(bytes[at + 16..at + 21], [8, 2, 0, 0, 0], "8-bit RGB");
                }
                b"IDAT" => data.extend_from_slice(&bytes[at + 8..at + 8 + length]),
                _ => {}
            }
            at += 12 + length;
        }
        let mut scanlines = Vec::new();
        flate2::read::ZlibDecoder::new(data.as_slice()).read_to_end(&mut scanlines).expect("a zlib stream");
        assert_eq!(scanlines.len(), height * (1 + 3 * width));
        PngFile { width, height, scanlines }
    }

    /// The colour of the pixel that holds the point `at`.
    fn pixel(&self, at: (f64, f64)) -> [u8; 3] {
        let start = at.1 as usize * (1 + 3 * self.width) + 1 + 3 * at.0 as usize;
        self.scanlines[start..start + 3].try_into().expect("three bytes")
    }
}

/// A series of an SVG plot: its stroke and the points of its path.
struct SvgPath {
    /// The signal it draws.
    signal: String,
    /// Its colour.
    stroke: [u8; 3],
    /// The points of its path, in order.
    points: Vec<(f64, f64)>,
}

impl SvgPath {
    /// The attribute `name` of an element written on one line.
    fn attribute<'a>(line: &'a str, name: &str) -> &'a str {
        let from = line.find(&format!(" {name}=\"")).unwrap_or_else(|| panic!("no `{name}` in {line}")) + name.len() + 3;
        &line[from..from + line[from..].find('"').expect("a closing quote")]
    }

    /// The series paths of a document.
    fn series(svg: &str) -> Vec<SvgPath> {
        svg.lines()
            .filter(|line| line.starts_with("<path class=\"series\""))
            .map(|line| {
                let stroke = SvgPath::attribute(line, "stroke");
                let stroke = [1, 3, 5].map(|at| u8::from_str_radix(&stroke[at..at + 2], 16).expect("two hex digits"));
                let numbers: Vec<f64> = SvgPath::attribute(line, "d").split([' ', 'M', 'L']).filter(|n| !n.is_empty()).map(|n| n.parse().expect("a coordinate")).collect();
                SvgPath { signal: SvgPath::attribute(line, "data-signal").to_string(), stroke, points: numbers.chunks(2).map(|p| (p[0], p[1])).collect() }
            })
            .collect()
    }
}

/// A run plotted twice, to an SVG and to a PNG.
struct Plotted {
    /// The SVG's text.
    svg: String,
    /// The PNG, read back.
    png: PngFile,
}

impl Plotted {
    /// `piperine run <run> --plot` in `dir`, once for each format; each run ends by saying what it wrote.
    fn of(dir: &Path, run: &str) -> Plotted {
        for file in ["out.svg", "out.png"] {
            let out = PiperineProcess::stdout_of(&PiperineProcess::piperine_shared(dir, &["run", run, "--plot", file]));
            assert_eq!(out.lines().last(), Some(format!("wrote {file}").as_str()), "{out}");
        }
        Plotted { svg: ProjectDirectory::read(&dir.join("out.svg")), png: PngFile::read(&dir.join("out.png")) }
    }
}

#[test]
fn a_png_plot_has_the_size_of_the_svg() {
    // CLP-08 AC 1: one panel is 800 by 480
    let project = ProjectDirectory::rc_copy();
    let plot = Plotted::of(project.path(), "step");
    assert_eq!((plot.png.width, plot.png.height), (800, 480));
    let root = plot.svg.lines().next().expect("the root element");
    assert_eq!((SvgPath::attribute(root, "width"), SvgPath::attribute(root, "height")), ("800", "480"), "{root}");
}

#[test]
fn a_png_holds_each_series_in_its_colour() {
    // CLP-08 AC 1: the same series at the same coordinates. `Step.vin` holds 1 V, the top of the axis, at y = 20;
    // `Step.vout` leaves (70, 430); the six rows are 142 apart from x = 70
    let project = ProjectDirectory::rc_copy();
    let plot = Plotted::of(project.path(), "step");
    let series = SvgPath::series(&plot.svg);
    let mut signals: Vec<&str> = series.iter().map(|s| s.signal.as_str()).collect();
    signals.sort_unstable();
    assert_eq!(signals, ["Step.vin", "Step.vout"]);
    assert_ne!(series[0].stroke, series[1].stroke);
    for path in &series {
        assert_eq!(path.points.len(), 6, "{}", path.signal);
        for &point in &path.points {
            assert_eq!(plot.png.pixel(point), path.stroke, "{} at {point:?}", path.signal);
        }
    }
    let vin = series.iter().find(|s| s.signal == "Step.vin").expect("vin");
    assert_eq!(plot.png.pixel((400.0, 20.0)), vin.stroke, "between two rows the line goes on");
}

#[test]
fn a_sweep_draws_its_family_as_a_png() {
    // CLP-08 AC 4: three values of an AC run, so three curves in each of the two panels of 800 by 640
    let (_tmp, dir) = ProjectDirectory::copy_of(&ProjectDirectory::fixture("batches"), "batches");
    let plot = Plotted::of(&dir, "family");
    assert_eq!((plot.png.width, plot.png.height), (800, 640));
    let series = SvgPath::series(&plot.svg);
    assert_eq!(series.len(), 6, "{}", plot.svg);
    // curves of a family lie over one another where the values do not matter, the later on top: each still shows its
    // own colour at some point
    for path in &series {
        assert!(path.points.iter().any(|&point| plot.png.pixel(point) == path.stroke), "{} is not drawn", path.signal);
    }
}

#[test]
fn another_extension_exits_1_naming_plot_and_the_two() {
    // CLP-08 AC 3
    let project = ProjectDirectory::rc_copy();
    let out = PiperineProcess::piperine_shared(project.path(), &["run", "step", "--plot", "step.jpg"]);
    let err = PiperineProcess::failed(&out, 1);
    for named in ["P0010", "`plot`", "`.svg`", "`.png`"] {
        assert!(err.contains(named), "`{named}` in {err}");
    }
    assert!(!project.path().join("step.jpg").exists());
}

/// An SVG plot as it is compared with a frozen one.
struct FrozenSvg;

impl FrozenSvg {
    /// `svg` without the text of its tick labels, the one part of the file that may move.
    fn without_tick_text(svg: &str) -> String {
        svg.split_inclusive('\n')
            .map(|line| match line.strip_prefix("<text class=\"tick-label").and_then(|_| line.split_once('>')) {
                Some((open, _)) => format!("{open}></text>\n"),
                None => line.to_string(),
            })
            .collect()
    }

    /// The plot written at `path` is the whole of `frozen`, tick label text aside.
    fn holds(path: &Path, frozen: &str) {
        assert_eq!(FrozenSvg::without_tick_text(&ProjectDirectory::read(path)), FrozenSvg::without_tick_text(frozen), "{}", path.display());
    }
}

#[test]
fn an_svg_plot_is_the_bytes_it_was() {
    // CLP-08 AC 5: whole files, of one run, of a sweep's family and of a lane that becomes unknown, frozen under
    // `tests/plots`
    let project = ProjectDirectory::rc_copy();
    PiperineProcess::stdout_of(&PiperineProcess::piperine_shared(project.path(), &["run", "step", "--plot", "step.svg"]));
    FrozenSvg::holds(&project.path().join("step.svg"), include_str!("../plots/step.svg"));
    let (_held, directory) = ProjectDirectory::copy_of(&ProjectDirectory::fixture("batches"), "batches");
    PiperineProcess::stdout_of(&PiperineProcess::piperine_in(&directory, &["run", "family", "--plot", "family.svg"]));
    FrozenSvg::holds(&directory.join("family.svg"), include_str!("../plots/family.svg"));
    let (_lane_held, lane) = ProjectDirectory::copy_of(&ProjectDirectory::fixture("fading_lane"), "fading_lane");
    PiperineProcess::stdout_of(&PiperineProcess::piperine_in(&lane, &["run", "lane", "--plot", "lane.svg"]));
    FrozenSvg::holds(&lane.join("lane.svg"), include_str!("../plots/lane.svg"));
    // by hand: the area is 710 wide from 70 and the run 4 us, so 1, 2 and 3 us are at 247.50, 425.00 and 602.50; the
    // 10 of 1 us is drawn up to 2 us, where the value is `None`, and the path starts again at 3 us
    let svg = ProjectDirectory::read(&lane.join("lane.svg"));
    let path = svg.lines().find(|line| line.starts_with("<path class=\"lane\" data-signal=\"Top.n.Some.0\"")).expect("a lane for the value of n");
    assert!(path.contains("L247.50 406.00 L425.00 406.00 M602.50 "), "{path}");
}
