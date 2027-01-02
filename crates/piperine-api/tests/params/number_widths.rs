//! Scope: a value given to a param of each numeric width, plain and `Option`, through `set`, the numbers and the texts of a
//! request and a `dc` sweep: what the host reads back is what the run computes with. A number is rounded to a float width to
//! the nearest, ties to even (part I §1.1.7, §1.4.5); a number the type does not hold is `E0802`. An axis over an integer gives the
//! integers asked or refuses: an `f64` does not hold each one past 2^53.

use piperine_api::batch::{BatchOptions, Sweep, SweepAxis, Unwatched};
use piperine_api::{At, CompiledDesign, CompositeCell, Failure, FloatCell, FloatFormat, HostValue, Project, RequestOverrides, Session, Table, TableCell, WideCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// One param of the design and what it is given.
struct Width {
    /// The type as MSL writes it.
    msl: &'static str,
    /// The number given.
    number: f64,
    /// The same value as a host writes it in text.
    text: &'static str,
    /// What the host reads back after the number.
    read: TableCell,
    /// What the host reads back after the text: the nearest value of the type to the decimal.
    read_text: TableCell,
    /// The potential the run computes: the param as an `f64`.
    volts: f64,
}

/// The widths of the language and the values the tests give them, each worked out by hand.
struct Widths;

impl Widths {
    /// The cell of a float of `format` with the pattern `bits`.
    fn float(format: FloatFormat, bits: u128) -> TableCell {
        TableCell::Float(FloatCell { format, bits })
    }

    /// The cell of the wide integer `text`.
    fn wide(signed: bool, width: u32, text: &str) -> TableCell {
        TableCell::Wide(WideCell::parse(signed, width, text).unwrap_or_else(|| panic!("{text} is no integer of {width} bits")))
    }

    /// A width whose number and text are the same value.
    fn exact(msl: &'static str, number: f64, text: &'static str, read: TableCell) -> Width {
        Width { msl, number, text, read: read.clone(), read_text: read, volts: number }
    }

    /// The widths.
    fn all() -> Vec<Width> {
        // 0.1 in each format; `f128` holds the `f64` given exactly, and the decimal `0.1` more closely
        let single = Widths::float(FloatFormat::Single, 0x3dcc_cccd);
        let half = Widths::float(FloatFormat::Half, 0x2e66);
        let quad = Widths::float(FloatFormat::Quad, 0x3ffb_9999_9999_9999_a000_0000_0000_0000);
        let quad_text = Widths::float(FloatFormat::Quad, 0x3ffb_9999_9999_9999_9999_9999_9999_999a);
        vec![
            Widths::exact("f64", 0.1, "0.1", TableCell::Real(0.1)),
            Width { msl: "f32", number: 0.1, text: "0.1", read: single.clone(), read_text: single, volts: 0.100_000_001_490_116_12 },
            Width { msl: "f16", number: 0.1, text: "0.1", read: half.clone(), read_text: half, volts: 0.099_975_585_937_5 },
            Width { msl: "f128", number: 0.1, text: "0.1", read: quad, read_text: quad_text, volts: 0.1 },
            Widths::exact("u8", 200.0, "200", TableCell::Integer(200)),
            Widths::exact("u16", 60_000.0, "60000", TableCell::Integer(60_000)),
            Widths::exact("u32", 4e9, "4000000000", TableCell::Integer(4_000_000_000)),
            // above `i64::MAX`
            Widths::exact("u64", 15e18, "15000000000000000000", TableCell::Integer(15_000_000_000_000_000_000)),
            Widths::exact("i8", -100.0, "-100", TableCell::Integer(-100)),
            Widths::exact("i16", -30_000.0, "-30000", TableCell::Integer(-30_000)),
            Widths::exact("i32", -2e9, "-2000000000", TableCell::Integer(-2_000_000_000)),
            Widths::exact("i64", -9e18, "-9000000000000000000", TableCell::Integer(-9_000_000_000_000_000_000)),
            // 2^100, -2^80 and 2^150
            Widths::exact("u128", 2f64.powi(100), "1267650600228229401496703205376", Widths::wide(false, 128, "1267650600228229401496703205376")),
            Widths::exact("Int<100>", -(2f64.powi(80)), "-1208925819614629174706176", Widths::wide(true, 100, "-1208925819614629174706176")),
            Widths::exact("UInt<200>", 2f64.powi(150), "1427247692705959881058285969449495136382746624", Widths::wide(false, 200, "1427247692705959881058285969449495136382746624")),
        ]
    }
}

/// The design with, for width `k`, a plain param `x` on the instance `p<k>` driving node `a<k>` and an `Option` of it on
/// `o<k>` driving `b<k>`.
struct WidthDesign {
    /// The project of the file.
    project: Project,
    /// The widths, in the order of the instances.
    widths: Vec<Width>,
    /// Where the file is.
    _directory: tempfile::TempDir,
}

/// The two ways a width is held.
const HELD: [(&str, &str); 2] = [("p", "a"), ("o", "b")];

impl WidthDesign {
    /// The design of every width, written to a temporary file.
    fn open() -> WidthDesign {
        let widths = Widths::all();
        let mut modules = String::from("pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n");
        let mut top = String::from("module Top() {\n");
        for (k, width) in widths.iter().enumerate() {
            let ty = width.msl;
            let real = |value: &str| if ty == "f64" { value.to_string() } else { format!("{value} as f64") };
            let one = if ty.starts_with('f') { "1.0" } else { "1" };
            modules += &format!("pub module P{k}(p: Electrical, n: Electrical) {{ x: {ty} = {one}; }}\nanalog for P{k} {{ v(p, n) +> {}; }}\n", real("x"));
            modules += &format!("pub module O{k}(p: Electrical, n: Electrical) {{ x: Option<{ty}>; }}\nanalog for O{k} {{ v(p, n) +> {}; }}\n", real(&format!("x.unwrap_or({one})")));
            for (instance, node) in HELD {
                top += &format!("    signal {node}{k}: Electrical;\n    let {instance}{k} = {}{k}({node}{k}, gnd);\n    let r{node}{k} = Resistor({node}{k}, gnd) {{ r: 1k }};\n", instance.to_uppercase());
            }
        }
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("widths.msl");
        std::fs::write(&file, format!("{modules}{top}}}\n")).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        WidthDesign { project, widths, _directory: directory }
    }

    /// The nodes of every width.
    fn nodes(&self) -> Vec<String> {
        (0..self.widths.len()).flat_map(|k| HELD.map(|(_, node)| format!("{node}{k}"))).collect()
    }

    /// The session of an operating point of the design with `overrides`.
    fn session(&self, overrides: RequestOverrides) -> Result<Session, Failure> {
        let analysis = overrides.analysis.clone().or(Some("op".into()));
        let print = if overrides.print.is_empty() { self.nodes() } else { overrides.print.clone() };
        let overrides = RequestOverrides { top: Some("Top".into()), analysis, print, ..overrides };
        let spec = self.project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&self.project, &spec, &CompileCache::shared().settings())
    }

    /// What `session` holds for the param at `path`, out of its `Some` for an `Option`.
    fn held(session: &Session, path: &str) -> TableCell {
        let value = session.metadata().params.into_iter().find(|param| param.path == format!("Top.{path}")).unwrap_or_else(|| panic!("no param `{path}`")).value;
        match value {
            TableCell::Composite(composite) => match *composite {
                CompositeCell::Variant { optional: true, mut fields, .. } if fields.len() == 1 => match fields.remove(0).1 {
                    CompositeCell::Scalar(cell) => cell,
                    other => panic!("{path}: a scalar, found {other:?}"),
                },
                other => panic!("{path}: a `Some`, found {other:?}"),
            },
            cell => cell,
        }
    }

    /// The potential of `node` in the operating point `table`.
    fn volts(table: &Table, node: &str) -> f64 {
        let row = table.rows.iter().find(|row| row[0] == TableCell::Text(format!("Top.{node}"))).unwrap_or_else(|| panic!("no `{node}` in {table:?}"));
        match &row[1] {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }

    /// `got` is the potential `width` computes.
    fn assert_volts(width: &Width, got: f64, door: &str) {
        assert!((got - width.volts).abs() <= 1e-12 * width.volts.abs(), "{door} {}: {got} V, wanted {} V", width.msl, width.volts);
    }

    /// Runs `session` and asserts that every param holds, and the run computes, what `door` gave: `read` of each width.
    fn assert_given(&self, mut session: Session, door: &str, read: impl Fn(&Width) -> &TableCell) {
        let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{door}: {f}"));
        for (k, width) in self.widths.iter().enumerate() {
            for (instance, node) in HELD {
                assert_eq!(&WidthDesign::held(&session, &format!("{instance}{k}.x")), read(width), "{door} {instance}{k}: {}", width.msl);
                WidthDesign::assert_volts(width, WidthDesign::volts(&table, &format!("{node}{k}")), door);
            }
        }
    }

    /// The path of every param with the value `given` gives it.
    fn given<V>(&self, given: impl Fn(&Width) -> V) -> Vec<(String, V)> {
        self.widths.iter().enumerate().flat_map(|(k, width)| HELD.map(|(instance, _)| (format!("{instance}{k}.x"), given(width)))).collect()
    }
}

/// A plain `f32` given a number by `set` reads it back.
#[test]
fn a_number_set_on_a_float_width_is_what_the_host_reads_back() {
    let design = WidthDesign::open();
    let mut session = design.session(RequestOverrides::default()).unwrap_or_else(|f| panic!("{f}"));
    session.set("p1.x", HostValue::Real(0.1), At::Start).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(WidthDesign::held(&session, "p1.x"), Widths::float(FloatFormat::Single, 0x3dcc_cccd));
}

/// Every width, plain and `Option`, by `set` of a number and of a text.
#[test]
fn a_set_gives_every_width_what_is_read_and_computed() {
    let design = WidthDesign::open();
    for (door, text) in [("set of a number", false), ("set of a text", true)] {
        let mut session = design.session(RequestOverrides::default()).unwrap_or_else(|f| panic!("{f}"));
        for (path, (number, written)) in design.given(|width| (width.number, width.text)) {
            let value = if text { HostValue::Text(written.into()) } else { HostValue::Real(number) };
            session.set(&path, value, At::Start).unwrap_or_else(|f| panic!("{door} {path}: {f}"));
        }
        design.assert_given(session, door, |width| if text { &width.read_text } else { &width.read });
    }
}

/// Every width, plain and `Option`, by the numbers and by the texts of a request.
#[test]
fn a_request_gives_every_width_what_is_read_and_computed() {
    let design = WidthDesign::open();
    let numbers = RequestOverrides { params: design.given(|width| HostValue::Real(width.number)), ..RequestOverrides::default() };
    design.assert_given(design.session(numbers).unwrap_or_else(|f| panic!("{f}")), "a number of the request", |width| &width.read);
    let texts = RequestOverrides { params: design.given(|width| HostValue::Text(width.text.to_string())), ..RequestOverrides::default() };
    design.assert_given(design.session(texts).unwrap_or_else(|f| panic!("{f}")), "a text of the request", |width| &width.read_text);
}

/// Every width, plain and `Option`, by a `dc` sweep of one point.
#[test]
fn a_dc_sweep_gives_every_width_what_is_read_and_computed() {
    let design = WidthDesign::open();
    for (k, width) in design.widths.iter().enumerate() {
        for (instance, node) in HELD {
            let path = format!("{instance}{k}.x");
            let swept = RequestOverrides { analysis: Some("dc".into()), sweep: Some(path.clone()), from: Some(width.number), to: Some(width.number), step: Some(1.0), print: vec![format!("{node}{k}")], ..RequestOverrides::default() };
            let mut session = design.session(swept).unwrap_or_else(|f| panic!("{path}: {f}"));
            let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{path}: {f}"));
            assert_eq!(WidthDesign::held(&session, &path), width.read, "the dc sweep {path}: {}", width.msl);
            match table.rows.iter().next().map(|row| row[1].clone()) {
                Some(TableCell::Real(got)) => WidthDesign::assert_volts(width, got, "the dc sweep"),
                other => panic!("{path}: one point, found {other:?}"),
            }
        }
    }
}

/// A number between two values of a float width goes to the even one.
#[test]
fn a_number_in_the_middle_between_two_values_goes_to_the_even_one() {
    let design = WidthDesign::open();
    // 1 + 2^-24 in `f32`, 1 + 2^-11 in `f16`: both halfway from 1 to the next
    for (param, number, format, bits) in [("p1.x", 1.0 + 2f64.powi(-24), FloatFormat::Single, 0x3f80_0000), ("o2.x", 1.0 + 2f64.powi(-11), FloatFormat::Half, 0x3c00)] {
        let mut session = design.session(RequestOverrides::default()).unwrap_or_else(|f| panic!("{f}"));
        session.set(param, HostValue::Real(number), At::Start).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(WidthDesign::held(&session, param), Widths::float(format, bits), "{param}");
    }
}

/// A number the type does not hold is `E0802` at every door, plain and `Option` alike.
#[test]
fn a_number_a_width_does_not_hold_is_e0802_at_every_door() {
    let design = WidthDesign::open();
    let beyond = 2f64.powi(64);
    let refused: [(usize, f64); 13] = [(1, 1e39), (2, 70_000.0), (4, 256.0), (4, 1.5), (4, -1.0), (7, beyond), (7, -1.0), (8, 128.0), (11, 2f64.powi(63)), (12, -1.0), (12, 1.5), (13, 2f64.powi(99)), (14, -1.0)];
    for (k, value) in refused {
        for (instance, node) in HELD {
            let path = format!("{instance}{k}.x");
            let code = |result: Result<(), Failure>, door: &str| match result {
                Err(Failure::Host { code: "E0802", .. }) => {}
                other => panic!("{door} {path} = {value}: E0802, found {other:?}"),
            };
            let mut session = design.session(RequestOverrides::default()).unwrap_or_else(|f| panic!("{f}"));
            code(session.set(&path, HostValue::Real(value), At::Start), "set");
            let numbers = RequestOverrides { params: vec![(path.clone(), HostValue::Real(value))], ..RequestOverrides::default() };
            code(design.session(numbers).map(drop), "the request");
            let swept = RequestOverrides { analysis: Some("dc".into()), sweep: Some(path.clone()), from: Some(value), to: Some(value), step: Some(1.0), print: vec![format!("{node}{k}")], ..RequestOverrides::default() };
            code(design.session(swept).and_then(|mut session| session.run(&mut Ignore)).map(drop), "the dc sweep");
        }
    }
}

/// An integer of 128 bits and a real, each a param of the top that a net shows.
const WIDE: &str = "module Top() { z: i128 = 0; x: f64 = 0.0; signal s: Bit<i128>; signal r: Bit<f64>; s = z; r = x; }\n";

/// 2^53, from which on an `f64` does not hold each integer.
const EDGE: f64 = 9_007_199_254_740_992.0;

/// The design [`WIDE`] on disk.
struct WideAxis {
    /// The project of the file.
    project: Project,
    /// Where the file is.
    _directory: tempfile::TempDir,
}

impl WideAxis {
    /// The design written to a temporary file.
    fn open() -> WideAxis {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("wide.msl");
        std::fs::write(&file, WIDE).expect("write");
        WideAxis { project: Project::file(&file).unwrap_or_else(|f| panic!("{f}")), _directory: directory }
    }

    /// What `s` holds at each point of a `dc` run of `z`.
    fn swept(&self, from: f64, to: f64, step: f64) -> Result<Vec<TableCell>, Failure> {
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("dc".into()), sweep: Some("z".into()), from: Some(from), to: Some(to), step: Some(step), print: vec!["s".into()], ..RequestOverrides::default() };
        let spec = self.project.request(None, &overrides)?;
        let table = Session::open(&self.project, &spec, &CompileCache::shared().settings())?.run(&mut Ignore)?;
        Ok(table.rows.iter().map(|row| row[1].clone()).collect())
    }

    /// What `s` holds at each point of a batch over `axis`.
    fn batch(&self, axis: SweepAxis) -> Result<Vec<TableCell>, Failure> {
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["s".into()], ..RequestOverrides::default() };
        let spec = self.project.request(None, &overrides)?;
        let design = CompiledDesign::build(&self.project, &spec, &CompileCache::shared().settings())?;
        let table = Sweep { axes: vec![axis] }.run(&design, &spec, &BatchOptions::default(), &mut Unwatched)?;
        Ok(table.rows.iter().filter_map(|row| row.last().cloned()).collect())
    }

    /// The axis the flag `--sweeps text` writes.
    fn axis(&self, text: &str) -> Result<SweepAxis, Failure> {
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), sweeps: vec![text.to_string()], ..RequestOverrides::default() };
        let spec = self.project.request(None, &overrides)?;
        let sweep = spec.sweep.unwrap_or_else(|| panic!("`{text}` is an axis"));
        Ok(sweep.axes[0].clone())
    }

    /// The cells of the integers `values` of 128 bits.
    fn cells(values: &[&str]) -> Vec<TableCell> {
        values.iter().map(|value| Widths::wide(true, 128, value)).collect()
    }

    /// Asserts that `found` is the `E0802` of an axis.
    fn assert_refused<T: std::fmt::Debug>(found: Result<T, Failure>, what: &str) {
        match found {
            Err(Failure::Host { code: "E0802", message }) => assert!(message.contains("f64"), "{what}: {message}"),
            other => panic!("{what}: E0802, found {other:?}"),
        }
    }
}

#[test]
fn an_axis_over_an_integer_gives_the_integers_asked_or_refuses() {
    let wide = WideAxis::open();
    // 2^53 + 1 is no `f64`: the sweep would run 2^53 twice
    WideAxis::assert_refused(wide.swept(EDGE, EDGE + 4.0, 1.0), "a dc step of 1 past 2^53");
    assert_eq!(wide.swept(EDGE, EDGE + 4.0, 2.0).unwrap_or_else(|f| panic!("{f}")), WideAxis::cells(&["9007199254740992", "9007199254740994", "9007199254740996"]));
    let linear = |step| SweepAxis::Linear { param: "z".into(), from: EDGE, to: EDGE + 4.0, step };
    WideAxis::assert_refused(wide.batch(linear(1.0)), "an axis with a step of 1 past 2^53");
    assert_eq!(wide.batch(linear(4.0)).unwrap_or_else(|f| panic!("{f}")), WideAxis::cells(&["9007199254740992", "9007199254740996"]));
    let scale = SweepAxis::Log { param: "z".into(), from: 1.0, to: 2f64.powi(60), points: 3 };
    WideAxis::assert_refused(wide.batch(scale), "a log scale past 2^53");
}

#[test]
fn the_digits_of_an_axis_are_kept_or_refused() {
    let wide = WideAxis::open();
    WideAxis::assert_refused(wide.axis("z=9007199254740993:9007199254740995:1"), "an end that is no `f64`");
    let listed = wide.axis("z=9007199254740993,-170141183460469231731687303715884105728,3").unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(wide.batch(listed).unwrap_or_else(|f| panic!("{f}")), WideAxis::cells(&["9007199254740993", "-170141183460469231731687303715884105728", "3"]));
}
