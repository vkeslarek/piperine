//! Scope: a host and the composite values of a design (Q2 (c), D13): a
//! composite param is set by the path of one leaf, `Top.num[2]`, `Top.g.a`, `Top.t.1`, and its
//! `where` is checked on the whole value after the write (`E0802`). The design is MSL written by
//! the test, a reaction emits what it reads of each param, and an expected value is the value the
//! test wrote, cited at each assertion.
#![cfg(unix)]

use piperine_api::{CellShape, TableCell, Failure, RecordField, RequestOverrides, Project, Record, Session, Advanced, At, HostValue};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// A struct, an array and a tuple param, each read by a reaction that emits what it holds.
const DESIGN: &str = "#[derive(Repr, PartialEq)]\nstruct Gains { a: u8, b: f64, armed: bool }\n\
module Top(in clk: Bit) {\n    g: Gains = Gains { a: 3, b: 0.5, armed: false } where g.a < 10;\n    num: [f64; 3] = [1.0, 2.0, 3.0];\n    t: (u8, bool) = (4, false);\n}\n\
digital for Top {\n    on clk.rise() { emit(\"seen\", a: g.a, b: g.b, armed: g.armed, n: num[2], t0: t.0, t1: t.1); }\n}\n";

/// The session of `DESIGN` over a transient that sees one rising edge of `clk` at 100 ns.
struct Host {
    session: Session,
}

impl Host {
    /// The session of `DESIGN`, its `clk` driven low and then high at 100 ns.
    fn open() -> Host {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, DESIGN).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(2e-7), max_step: Some(1e-8), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        session.drive("clk", HostValue::Bool(false), At::Start).expect("drive clk low");
        session.drive("clk", HostValue::Bool(true), At::Time(1e-7)).expect("drive clk high");
        Host { session }
    }

    /// The failure `set` of `path` gives, as its code.
    fn refused(&mut self, path: &str, value: f64) -> (&'static str, String) {
        match self.session.set(path, HostValue::Real(value), At::Start) {
            Err(Failure::Host { code, message }) => (code, message),
            other => panic!("`{path}` = {value} is refused: {other:?}"),
        }
    }

    /// The `seen` record of the run.
    fn seen(&mut self) -> Vec<(String, RecordField)> {
        let mut kept = Kept::default();
        self.session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
        let records = kept.0;
        let seen: Vec<&Record> = records.iter().filter(|r| r.stream == "seen").collect();
        assert_eq!(seen.len(), 1, "one rising edge: {records:?}");
        seen[0].fields.clone()
    }
}

/// The value of the field `name` of a record.
struct Seen;

impl Seen {
    /// The field `name` of `fields`; the test fails naming it when there is none.
    fn of<'a>(fields: &'a [(String, RecordField)], name: &str) -> &'a RecordField {
        &fields.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("no field {name} in {fields:?}")).1
    }
}

#[test]
fn a_host_sets_a_composite_param_by_leaf_and_checks_its_where() {
    // Q2 (c), D13: `Top.g.a`, `Top.num[2]` and `Top.t.1` each write one leaf and leave the rest as
    // the source gave it
    let mut host = Host::open();
    host.session.set("Top.g.a", HostValue::Real(7.0), At::Start).expect("g.a, a whole number of a u8");
    host.session.set("Top.num[2]", HostValue::Real(0.5), At::Start).expect("num[2], a leaf of an array");
    host.session.set("Top.t.1", HostValue::Real(1.0), At::Start).expect("t.1, a bool leaf: 1 is true");
    host.session.set("Top.g.armed", HostValue::Real(1.0), At::Start).expect("g.armed");
    // §8.1 rule 8: the `where` is checked on the whole value after the write, a false one is E0802 at a `set`
    // (§23.1 rule 6), and a refused write changes nothing
    let (code, message) = host.refused("Top.g.a", 12.0);
    assert_eq!(code, "E0802", "{message}");
    assert!(message.contains("Top.g"), "the refusal names the param: {message}");
    // a path naming no leaf is refused naming it and the leaves there are
    let (code, message) = host.refused("Top.g.zz", 1.0);
    assert_eq!(code, "E0801", "{message}");
    assert!(message.contains("zz") && message.contains("`a`") && message.contains("`armed`"), "{message}");
    // a composite param named whole is refused, and a value its leaf cannot hold
    assert_eq!(host.refused("Top.g", 1.0).0, "E0802");
    assert_eq!(host.refused("Top.g.a", 2.5).0, "E0802", "a u8 leaf holds a whole number");
    assert_eq!(host.refused("Top.t.1", 2.0).0, "E0802", "a bool leaf holds 0 or 1");
    // the run reads what was written: g.a = 7, num[2] = 0.5, t.1 = true, g.on = true, the rest the defaults
    let seen = host.seen();
    assert_eq!(Seen::of(&seen, "a"), &RecordField::Integer(7));
    assert_eq!(Seen::of(&seen, "n"), &RecordField::Real(0.5));
    assert_eq!(Seen::of(&seen, "t1"), &RecordField::Bool(true));
    assert_eq!(Seen::of(&seen, "armed"), &RecordField::Bool(true));
    assert_eq!(Seen::of(&seen, "b"), &RecordField::Real(0.5), "g.b is the default");
    assert_eq!(Seen::of(&seen, "t0"), &RecordField::Integer(4), "t.0 is the default");
}

#[test]
fn a_timed_write_of_a_leaf_is_refused_by_name() {
    // a leaf is written before the run: the schedule holds no bytes of the rest of the param
    let mut host = Host::open();
    match host.session.set("Top.g.a", HostValue::Real(5.0), At::Time(5e-8)) {
        Err(Failure::Host { code, message }) => assert!(code == "E0806" && message.contains("composite"), "{code}: {message}"),
        other => panic!("a timed leaf write is refused: {other:?}"),
    }
}

/// A unit enum, a struct and an enum with a payload held by carriers a reaction commits, run as a
/// transient that sees one rising edge of `clk` at 100 ns.
const CARRIED: &str = "#[derive(Repr, PartialEq)]\nenum Mode { Idle, Regulate, Fault }\n#[derive(Repr, PartialEq)]\nstruct Pair { a: u8, b: bool }\n#[derive(Repr, PartialEq)]\nenum Tx { Idle, Data { n: u3 } }\n\
module Top(in clk: Bit, out mode: Bit<Mode> = Mode::Idle, out pair: Bit<Pair> = Pair { a: 0, b: false }, out tx: Bit<Tx> = Tx::Idle) {}\n\
digital for Top {\n    on clk.rise() {\n        mode <- Mode::Regulate;\n        pair <- Pair { a: 7, b: true };\n        tx <- Tx::Data { n: 5 };\n    }\n}\n";

/// The session of `CARRIED` printing `print`, and the last row of its table.
struct Carried {
    session: Session,
}

impl Carried {
    /// The session of `CARRIED`, its `clk` driven low and then high at 100 ns, printing `print`.
    fn open(print: &[&str]) -> Carried {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, CARRIED).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides {
            top: Some("Top".into()),
            analysis: Some("transient".into()),
            stop: Some(2e-7),
            max_step: Some(1e-8),
            print: print.iter().map(|s| s.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        session.drive("clk", HostValue::Bool(false), At::Start).expect("drive clk low");
        session.drive("clk", HostValue::Bool(true), At::Time(1e-7)).expect("drive clk high");
        Carried { session }
    }

    /// The last row of the run's table: each printed signal's final value.
    fn last(&mut self) -> (Vec<String>, Vec<TableCell>) {
        let table = self.session.run(&mut Kept::default()).unwrap_or_else(|f| panic!("{f}"));
        (table.columns.clone(), table.rows.last().expect("a row").clone())
    }
}

#[test]
fn a_carried_enum_reads_as_its_variant_name() {
    // CV-22 AC 1: a unit enum reads as its variant's name, not its tag (`Regulate`, not 1); an enum
    // with a payload and a struct read as composite values that print as the language's literals; a
    // path naming a leaf (`pair.a`, `tx.Data.n`) is that leaf alone
    let mut run = Carried::open(&["mode", "pair", "tx", "pair.a", "tx.Data.n"]);
    let (columns, row) = run.last();
    assert_eq!(columns, ["time", "Top.mode", "Top.pair", "Top.tx", "Top.pair.a", "Top.tx.Data.n"]);
    assert_eq!(row[1], TableCell::Text("Regulate".into()), "the variant's name");
    let literal = |cell: &TableCell| match cell {
        TableCell::Composite(value) => value.literal(&|leaf| match leaf {
            TableCell::Real(v) => v.to_string(),
            TableCell::Bool(v) => v.to_string(),
            TableCell::Integer(v) => v.to_string(),
            other => format!("{other:?}"),
        }),
        other => panic!("a composite, found {other:?}"),
    };
    assert_eq!(literal(&row[2]), "Pair { a: 7, b: true }");
    assert_eq!(literal(&row[3]), "Tx::Data { n: 5 }");
    assert_eq!(row[4], TableCell::Integer(7), "pair.a is the leaf alone");
    assert_eq!(row[5], TableCell::Integer(5), "tx.Data.n is the leaf alone");
}

#[test]
fn enum_names_live_in_the_ir_not_in_the_net_bytes() {
    // CV-22 AC 2: the type arena holds each enum's variant names; the bytes of its net are the tag
    // and the known byte only, so a decoder with the names reads the variant and one without them
    // could not
    let run = Carried::open(&["mode"]);
    let ir = Advanced::ir(&run.session);
    let mode = ir.top().body().carriers().iter().find(|c| c.name == "mode").expect("the carrier mode").value_type.clone();
    let shape = CellShape::of(ir, &mode).expect("a shape");
    assert_eq!(shape.decode(&[1]).expect("decodes"), TableCell::Text("Regulate".into()), "tag 1: the second variant");
    assert_eq!(shape.decode(&[2]).expect("decodes"), TableCell::Text("Fault".into()));
    assert!(shape.decode(&[3]).is_err(), "tag 3 names no variant: a failure, never a guess");
    let names: Vec<String> = match &shape {
        CellShape::Enum { variants, tag_width, .. } => {
            assert_eq!(*tag_width, 1, "the net holds a one-byte tag");
            variants.iter().map(|v| v.name.clone()).collect()
        }
        other => panic!("an enum shape, found {other:?}"),
    };
    assert_eq!(names, ["Idle", "Regulate", "Fault"]);
}

/// The shape of the carrier `l` of the module `Top` of a design written by the test, elaborated and not run.
struct Declared;

impl Declared {
    /// The shape of `Top`'s carrier `l` in `source`.
    fn shape_of_inductance(source: &str) -> CellShape {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, source).expect("write");
        let ir = piperine_parity::project::ParityProject::new(&file).elaborate("Top").unwrap_or_else(|rejection| panic!("{rejection}"));
        let carrier = ir.top().body().carriers().iter().find(|c| c.name == "l").expect("the carrier l").value_type.clone();
        CellShape::of(&ir, &carrier).expect("a shape")
    }
}

#[test]
fn only_the_librarys_logic_prints_as_a_pattern() {
    // EU-15 AC 4 (finding 58): the cell of the library's `Logic<4>` is its pattern, `1010` for the planes 15 and 10; a
    // project's own struct named `Logic<4>` with the same two fields is a struct, whatever its name says
    let library = Declared::shape_of_inductance("module Top() { signal l: Bit<Logic<4>> = Logic::from(0b1010u4); }\n");
    assert_eq!(library.decode(&[15, 10]).expect("decodes"), TableCell::Logic("1010".into()), "the library's Logic is its pattern");
    let own = "#[derive(Repr)]\nstruct Logic<const N: usize = 1> { binary: UInt<N>, value: UInt<N> }\nmodule Top() { signal l: Bit<Logic<4>> = Logic { binary: 15, value: 10 }; }\n";
    let cell = Declared::shape_of_inductance(own).decode(&[15, 10]).expect("decodes");
    assert!(matches!(cell, TableCell::Composite(_)), "a project's own Logic is a struct: {cell:?}");
}

#[test]
fn a_negative_discriminant_is_read_by_the_levels_of_its_tag() {
    // §1.3.7: a negative discriminant is the pattern of its `N` levels, which is what the bytes of the net hold: -1 is 31 in
    // 5 levels and 255 in 8, -16 is 16 in 5
    let declared = |levels: u32| Declared::shape_of_inductance(&format!("#[derive(Repr)]\n#[repr(u{levels})]\nenum Sign {{ Zero = 0, Low = -16, Last = -1 }}\nmodule Top() {{ signal l: Bit<Sign> = Sign::Last; }}\n"));
    for (levels, byte, name) in [(5, 31, "Last"), (5, 16, "Low"), (5, 0, "Zero"), (8, 255, "Last"), (8, 240, "Low")] {
        assert_eq!(declared(levels).decode(&[byte]).expect("decodes"), TableCell::Text(name.into()), "{byte} in {levels} levels");
    }
    assert!(declared(5).decode(&[255]).is_err(), "255 is no value of 5 levels");
}

/// A user enum and an `Option`, each a param set by its leaves.
const TAGGED: &str = "#[derive(Repr, PartialEq)]\nenum Mode { Idle, Run(u8) }\n\
module Top(in clk: Bit) {\n    m: Mode = Mode::Idle;\n    o: Option<u8> = None;\n}\n\
digital for Top {\n    on clk.rise() { emit(\"seen\", n: match m { Mode::Run(n) => n, Mode::Idle => 0 }, x: match o { Some(x) => x, None => 0 }); }\n}\n";

#[test]
fn a_tag_that_names_no_variant_is_refused_for_an_option_and_for_an_enum() {
    // Part VIII: the leaves of an `Option` are named as every enum's (`tag`, `Some.0`), and a tag holds the discriminant of a
    // variant, never another number (`E0802`)
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("bench.msl");
    std::fs::write(&file, TAGGED).expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(2e-7), max_step: Some(1e-8), ..RequestOverrides::default() };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    session.drive("clk", HostValue::Bool(false), At::Start).expect("drive clk low");
    session.drive("clk", HostValue::Bool(true), At::Time(1e-7)).expect("drive clk high");
    let mut host = Host { session };
    for path in ["Top.m.tag", "Top.o.tag"] {
        let (code, message) = host.refused(path, 2.0);
        assert!(code == "E0802" && message.contains(path) && message.contains("names no variant"), "{code} {message}");
    }
    for old in ["Top.o.some", "Top.o.value"] {
        assert_eq!(host.refused(old, 1.0).0, "E0801", "{old} names no leaf");
    }
    for (path, value) in [("Top.m.tag", 1.0), ("Top.m.Run.0", 5.0), ("Top.o.tag", 1.0), ("Top.o.Some.0", 9.0)] {
        host.session.set(path, HostValue::Real(value), At::Start).unwrap_or_else(|f| panic!("{path}: {f}"));
    }
    let seen = host.seen();
    assert_eq!((Seen::of(&seen, "n"), Seen::of(&seen, "x")), (&RecordField::Integer(5), &RecordField::Integer(9)));
}

/// A session of `text`, top `Top`, over an operating point that prints `print`.
struct Printed;

impl Printed {
    fn open(text: &str, print: &[&str]) -> Session {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, text).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides {
            top: Some("Top".into()),
            analysis: Some("op".into()),
            print: print.iter().map(|entry| entry.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The `signal` and `value` rows of the operating point, a composite value as its leaves.
    fn rows(mut session: Session) -> Vec<(String, TableCell)> {
        let mut kept = Kept::default();
        let table = session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
        table.rows.into_iter().map(|row| (match &row[0] {
            TableCell::Text(name) => name.clone(),
            other => panic!("a signal name: {other:?}"),
        }, row[1].clone())).collect()
    }
}

#[test]
fn core03_ac1_host_prints_param_not_scalar_print_leaf() {
    // CORE-03 AC 1: `Top.g` prints as its leaves, `Top.g.a` as the one leaf; the values are the source's own
    // defaults, `g.a = 3`, `g.b = 0.5`, and a leaf the host sets before the run prints the set value
    let mut session = Printed::open(DESIGN, &["Top.g", "Top.g.a", "Top.num[2]"]);
    session.drive("clk", HostValue::Bool(false), At::Start).expect("drive clk low");
    session.set("Top.g.b", HostValue::Real(0.25), At::Start).expect("a leaf set before the run");
    let rows = Printed::rows(session);
    let names: Vec<&str> = rows.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["Top.g", "Top.g.a", "Top.num[2]"]);
    let TableCell::Composite(whole) = &rows[0].1 else { panic!("`Top.g` is composite: {rows:?}") };
    assert_eq!(whole.leaves().into_iter().map(|(leaf, _)| leaf).collect::<Vec<_>>(), ["a", "b", "armed"]);
    assert_eq!(whole.leaf("a"), Some(TableCell::Integer(3)));
    assert_eq!(whole.leaf("b"), Some(TableCell::Real(0.25)));
    assert_eq!(rows[1].1, TableCell::Integer(3));
    assert_eq!(rows[2].1, TableCell::Real(3.0));
}

#[test]
fn core03_ac2_host_sets_param_no_device_pin_nothing() {
    // CORE-03 AC 2: `spare` is read by nothing and nothing derives from it: the `set` is accepted, and prints
    let text = "module Top() {\n    spare: f64 = 1.0;\n    signal a: Electrical;\n}\nanalog for Top { v(a, gnd) +> 1.0; }\n";
    let mut session = Printed::open(text, &["Top.spare"]);
    session.set("Top.spare", HostValue::Real(2.0), At::Start).expect("a param no pin holds and nothing derives from");
    assert_eq!(Printed::rows(session), [("Top.spare".to_string(), TableCell::Real(2.0))]);
}

/// A child whose params hold a value of parts of each kind, and which reads none of them.
const PARTS: &str = "enum Drive { Off, Level(f64) }\n\
module Load(a: Electrical) {\n    limit: Option<f64> = Some(2.0);\n    drive: Drive = Drive::Level(0.5);\n    window: (f64, bool) = (1.0, true);\n    steps: [f64; 2] = [3.0, 4.0];\n}\n\
analog for Load { i(a, gnd) +> 1e-3 * v(a, gnd); }\n\
module Top() {\n    signal a: Electrical;\n    let load = Load(a);\n}\n";

#[test]
fn a_param_of_parts_of_a_child_prints_its_value() {
    // §21, part VIII: a param is read by its path whatever its type, whole or by one leaf
    let rows = Printed::rows(Printed::open(PARTS, &["load.limit", "load.drive", "load.window", "load.steps", "load.window.1", "load.steps[1]"]));
    let names: Vec<&str> = rows.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["Top.load.limit", "Top.load.drive", "Top.load.window", "Top.load.steps", "Top.load.window.1", "Top.load.steps[1]"]);
    for (name, cell) in &rows[..4] {
        assert!(matches!(cell, TableCell::Composite(_)), "`{name}` is a value of parts: {cell:?}");
    }
    assert_eq!(rows[4].1, TableCell::Bool(true));
    assert_eq!(rows[5].1, TableCell::Real(4.0));
}

#[test]
fn a_print_entry_of_no_name_is_refused_by_the_name_it_was_given() {
    // §23.1, E0801: every analysis refuses the entry before it runs, and says which entry it is
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("bench.msl");
    std::fs::write(&file, PARTS).expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    for entry in ["nowhere", "load.nowhere", "nowhere.limit", "load.steps[2]", "i(nowhere)"] {
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec![entry.to_string()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        match Session::open(&project, &spec, &CompileCache::shared().settings()) {
            Err(Failure::Host { code: "E0801", message }) => assert!(message.contains(&format!("`{entry}`")), "{entry}: {message}"),
            other => panic!("{entry}: E0801 expected, found {:?}", other.map(|_| "a session")),
        }
    }
}
