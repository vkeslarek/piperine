//! A discrete port of a child in the rows of a transient: the port is the net its placement connects, and the column named by the
//! port holds that net's value at every row (§8.1.4). Every value is worked out from the source: rows 1 ns apart from 0 to 5 ns.
#![cfg(unix)]

use piperine_api::{Project, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The rows of a transient of 5 ns of one design.
struct ChildPorts;

impl ChildPorts {
    /// Runs `source` printing `print`, and asserts the column of each printed signal against `wanted`, one `0` or `1` for each row.
    fn assert(source: &str, print: &[&str], wanted: &[&str]) {
        let directory = tempfile::tempdir().expect("a directory");
        let file = directory.path().join("child_ports.msl");
        std::fs::write(&file, source).expect("the design is written");
        let project = Project::file(&file).unwrap_or_else(|failure| panic!("{failure}"));
        let print = print.iter().map(ToString::to_string).collect();
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(5e-9), max_step: Some(1e-9), print_step: Some(1e-9), print, ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
        let table = Session::open(&project, &spec, &CompileCache::shared().settings()).and_then(|mut session| session.run(&mut Ignore)).unwrap_or_else(|failure| panic!("{failure}"));
        for (at, column) in wanted.iter().enumerate() {
            let found: String = table.rows.iter().map(|row| if row[at + 1] == TableCell::Bool(true) { '1' } else { '0' }).collect();
            assert_eq!(&found, column, "column `{}` of {:?}", table.columns[at + 1], table.rows);
        }
    }
}

#[test]
fn a_printed_port_of_a_child_holds_its_net() {
    // `link` rises at 2 ns, which the port of `consumer` is: rows 2 to 5 are high, alone and beside the net
    let source = "module Consumer(in valid: Bit) { }
digital for Consumer { on valid.rise() { require(\"up\", valid); } }
module Top() { signal link: Bit = false; let consumer = Consumer(link); }
digital for Top { on at(2n) { link <- true; } }
";
    ChildPorts::assert(source, &["Top.consumer.valid"], &["001111"]);
    ChildPorts::assert(source, &["Top.link", "Top.consumer.valid"], &["001111", "001111"]);
}

#[test]
fn a_port_of_a_child_that_its_parent_reads_holds_its_net() {
    // `producer` raises `valid` at 2 ns and `consumer` lowers `ready` at 3 ns; the parent reads the port of its child at 4 ns
    let source = "struct Link { out valid: Bit = false, in ready: Bit = true }
module Producer(tx: Link) { }
digital for Producer { on at(2n) { tx.valid <- true; } }
module Consumer(rx: flip Link) { }
digital for Consumer { on at(3n) { rx.ready <- false; } }
module Top() { signal link: Link; let producer = Producer(link); let consumer = Consumer(link); }
digital for Top { on at(4n) { require(\"up\", consumer.rx.valid); } }
";
    ChildPorts::assert(source, &["Top.consumer.rx.valid", "Top.consumer.rx.ready", "Top.producer.tx.valid"], &["001111", "111000", "001111"]);
}
