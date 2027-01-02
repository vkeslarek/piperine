//! Scope: the two files a run may write as it goes, `table_file` as CSV and `record_file` as JSON Lines, each equal byte for
//! byte to what the writers of the library make of the same run in memory, and the table of a run that wrote its rows holding none.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_api::{Project, CsvTable, Failure, JsonRecord, Record, RequestOverrides, Session, Table};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

const BLINKY: &str = "module Osc(out clk: Bit = false) {\n    f: f64 = 1M where f > 0.0;\n}\ndigital for Osc {\n    on clk.changed() { clk <- !clk after 0.5 / f; }\n}\n\nmodule Counter(in clk: Bit, out count: Bit<u8> = 0) {}\ndigital for Counter {\n    on clk.rise() {\n        count <- count + 1;\n        emit(\"edge\", t: now(), count: count);\n    }\n}\n\nmodule Blinky() {\n    signal clk: Bit;\n    pub signal count: Bit<u8>;\n    let osc = Osc(clk) { f: 1M };\n    let ctr = Counter(clk, count);\n}\n";

/// A run of `BLINKY` with or without the files named.
struct FileRun {
    table: Table,
    records: Vec<Record>,
    rows: Option<u64>,
}

impl FileRun {
    /// The run to 3 us on the grid `print_step` (none: a row per step), naming `table_file` and `record_file` when given.
    fn of(dir: &Path, print_step: Option<f64>, table_file: Option<PathBuf>, record_file: Option<PathBuf>) -> Result<FileRun, Failure> {
        let file = dir.join("blinky.msl");
        std::fs::write(&file, BLINKY).expect("write");
        let project = Project::file(&file)?;
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Blinky".into()), stop: Some(3e-6), print_step, print: vec!["clk".into(), "count".into()], ..RequestOverrides::default() };
        let mut spec = project.request(None, &overrides)?;
        spec.options.table_file = table_file;
        spec.options.record_file = record_file;
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        let mut kept = Kept(Vec::new());
        let table = session.run(&mut kept)?;
        let records = kept.0;
        Ok(FileRun { table, records, rows: session.table_file_rows() })
    }

    /// The CSV the library writes for `table`.
    fn csv(table: &Table) -> Vec<u8> {
        let mut out = Vec::new();
        CsvTable::write(table, &mut out).expect("a vector takes writes");
        out
    }

    /// The JSON Lines the library writes for `records`.
    fn json_lines(records: &[Record]) -> Vec<u8> {
        let mut out = Vec::new();
        records.iter().for_each(|record| JsonRecord::write(record, &mut out).expect("a vector takes writes"));
        out
    }
}

#[test]
fn each_file_equals_what_the_writers_make_of_the_run_in_memory() {
    // DP-38: a grid and a run with a row per step, both files named
    for print_step in [Some(1e-6), None] {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::create_dir_all(dir.path().join("a")).expect("dir");
        std::fs::create_dir_all(dir.path().join("b")).expect("dir");
        let kept = FileRun::of(&dir.path().join("a"), print_step, None, None).unwrap_or_else(|f| panic!("{f}"));
        let (table_file, record_file) = (dir.path().join("table.csv"), dir.path().join("records.jsonl"));
        let filed = FileRun::of(&dir.path().join("b"), print_step, Some(table_file.clone()), Some(record_file.clone())).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(std::fs::read(&table_file).expect("table file"), FileRun::csv(&kept.table), "the table file, print step {print_step:?}");
        assert_eq!(std::fs::read(&record_file).expect("record file"), FileRun::json_lines(&kept.records), "the record file, print step {print_step:?}");
        assert!(!kept.records.is_empty(), "the run has records to compare");
        assert_eq!(filed.rows, Some(kept.table.rows.len() as u64), "the rows the file holds");
        assert_eq!(filed.records, kept.records, "the host's own sink receives the records too");
    }
}

#[test]
fn a_run_that_wrote_its_rows_holds_none_in_memory() {
    // DP-38: with the table file named the table keeps its columns and no row
    let dir = tempfile::tempdir().expect("tmp");
    let filed = FileRun::of(dir.path(), Some(1e-6), Some(dir.path().join("table.csv")), Some(dir.path().join("records.jsonl"))).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(filed.table.columns, ["time", "Blinky.clk", "Blinky.count"]);
    assert!(filed.table.rows.is_empty(), "{:?}", filed.table.rows);
    assert_eq!(filed.rows, Some(4));
}

#[test]
fn no_file_named_is_the_run_of_before() {
    let dir = tempfile::tempdir().expect("tmp");
    let run = FileRun::of(dir.path(), Some(1e-6), None, None).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(run.rows, None);
    assert_eq!(run.table.rows.len(), 4);
}

#[test]
fn a_table_file_and_a_plot_are_refused_together() {
    // DP-38: the plot draws the rows the file keeps out of memory, so the run says so and does not run
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("blinky.msl");
    std::fs::write(&file, BLINKY).expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Blinky".into()), stop: Some(3e-6), print: vec!["clk".into()], plot: Some(dir.path().join("p.svg")), ..RequestOverrides::default() };
    let mut spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    spec.options.table_file = Some(dir.path().join("table.csv"));
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let refused = session.run(&mut Kept(Vec::new())).expect_err("refused");
    assert!(refused.to_string().contains("table file and a plot"), "{refused}");
}

#[test]
fn the_rows_of_a_table_file_late_in_a_run_read_back_as_the_tables() {
    // 51 rows of 100 ns from 8 s: seven digits would give six times
    let dir = tempfile::tempdir().expect("a directory");
    let (file, csv) = (dir.path().join("late.msl"), dir.path().join("table.csv"));
    std::fs::write(&file, "module Top() {\n    signal n: Bit<u32> = 0;\n}\ndigital for Top {\n    on every(8.0, 100n) { n <- n + 1; }\n}\n").expect("the design is written");
    let project = Project::file(&file).unwrap_or_else(|failure| panic!("{failure}"));
    let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(8.000_005), from: Some(8.0), print_step: Some(1e-7), print: vec!["n".into()], ..RequestOverrides::default() };
    let mut spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
    spec.options.table_file = Some(csv.clone());
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{failure}"));
    let mut kept = Kept::default();
    session.run(&mut kept).unwrap_or_else(|failure| panic!("{failure}"));
    let written = std::fs::read_to_string(&csv).expect("the table file");
    let times: Vec<f64> = written.lines().skip(1).map(|line| line.split(',').next().and_then(|cell| cell.parse().ok()).expect("a time")).collect();
    assert_eq!(times, (0..51).map(|row| f64::from(80_000_000 + row) * 1e-7).collect::<Vec<_>>());
}
