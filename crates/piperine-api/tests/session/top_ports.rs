//! What a top's `in` port starts at (docs/spec part VIII §23.1 rule 9, part III §8.1.7): its `= value`, the value the host gave
//! before the analysis, the `Default` of its type, or a refusal naming the port; and a port an instance connects, which takes
//! the connection. The design is MSL written by the test; each expected value is one the source or the test writes.
#![cfg(unix)]

use piperine_api::{At, Failure, HostValue, Project, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The top `Top` of a design, its operating point read by a host.
struct TopPort;

impl TopPort {
    /// `q` of `Top` at the operating point of `design`, the host driving `x` with `given` first.
    fn read(design: &str, given: Option<i64>) -> Result<TableCell, Failure> {
        let directory = tempfile::tempdir().expect("a directory");
        let file = directory.path().join("top.msl");
        std::fs::write(&file, design).expect("write the design");
        let project = Project::file(&file)?;
        let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), print: vec!["q".into()], ..RequestOverrides::default() };
        let mut session = Session::open(&project, &project.request(None, &overrides)?, &CompileCache::shared().settings())?;
        if let Some(value) = given {
            session.drive("x", HostValue::Integer(i128::from(value)), At::Start)?;
        }
        let table = session.run(&mut Ignore)?;
        Ok(table.rows[0][1].clone())
    }

    /// The value `q` holds.
    fn value(design: &str, given: Option<i64>) -> TableCell {
        TopPort::read(design, given).unwrap_or_else(|failure| panic!("{design}\n{failure}"))
    }
}

#[test]
fn own02_ac6_top_module_has_port_start_value_else() {
    let written = "module Top(in x: Bit<u8> = 7, out q: Bit<u8>) { q = x + 1; }";
    let bare = "module Top(in x: Bit<u8>, out q: Bit<u8>) { q = x + 1; }";
    // its `= value`; else the host's; the host's drive of a port with a value is a write over it
    assert_eq!(TopPort::value(written, None), TableCell::Integer(8));
    assert_eq!(TopPort::value(bare, Some(3)), TableCell::Integer(4));
    assert_eq!(TopPort::value(written, Some(3)), TableCell::Integer(4));
    // else the `Default` of its type: `None` of a `u8?`
    assert_eq!(TopPort::value("module Top(in x: Bit<u8?>, out q: Bit<bool>) { q = x == None; }", None), TableCell::Bool(true));
    // else the analysis is refused, naming the port
    match TopPort::read(bare, None) {
        Err(Failure::Host { code: "E0187", message }) => assert!(message.contains("`x`"), "{message}"),
        other => panic!("E0187 naming `x`, found {other:?}"),
    }
}

#[test]
fn a_connected_in_port_holds_the_connection_from_the_start() {
    // §8.1.7: the `= value` of `Leaf` is discarded, so `a` is `s`: its reaction reads 5, the initial value of `s`, which is
    // committed at (0, 0) and is a change there (§5.3.8)
    let design = "module Leaf(in a: Bit<u8> = 9, out n: Bit<u8> = 0) { }\ndigital for Leaf { on a.changed() { n <- a; } }\n\
                  module Top(out q: Bit<u8>) { signal s: Bit<u8> = 5; let leaf = Leaf(s, q); }";
    assert_eq!(TopPort::value(design, None), TableCell::Integer(5));
}

#[test]
fn a_whole_number_a_host_drives_is_a_value_of_a_real_carrier() {
    // the host's 3 is 3.0 on every float width, as the text `3` of a param is
    for ty in ["f64", "f32", "f16", "f128"] {
        let design = format!("module Top(in x: Bit<{ty}>, out q: Bit<bool>) {{ q = x == 3.0; }}");
        assert_eq!(TopPort::value(&design, Some(3)), TableCell::Bool(true), "{ty}");
        assert_eq!(TopPort::value(&design, Some(4)), TableCell::Bool(false), "{ty}");
    }
    match TopPort::read("module Top(in x: Bit<bool>, out q: Bit<bool>) { q = x; }", Some(1)) {
        Err(Failure::Host { code: "E0802", .. }) => {}
        other => panic!("E0802 for a number on a `bool`, found {other:?}"),
    }
}
