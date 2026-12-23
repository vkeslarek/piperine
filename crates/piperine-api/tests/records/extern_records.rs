//! The records of an extern device (Part III §8.5, ABI §4.2 `RECORD_STREAM`, §1.6 `TEXT`): read by the layout its
//! descriptor gives the pin, on the stream `<instance path>.serial`, a `TEXT` field as its text up to the first zero, each
//! stamped at the instant its commit comes due, and none that comes due after the transient stops.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use piperine_api::{ApiProject, ApiRecordField, Record, RequestOverrides, Session};
use piperine_mcu_fixtures::cosim_device::READY_LINE;
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// A design whose one extern module links a fixture library, and the records of its transient.
struct ExternDesign;

impl ExternDesign {
    /// The interface of the fixture device and of the generic MCU, as a bundle.
    const MCU_IO: &'static str = "\
struct McuIo {
    out drive: [Bit<u8>; 16] = [2; 16],
    out pull: [Bit<u8>; 16] = [0; 16],
    in level: [Bit<u8>; 16] = [0; 16],
    out adc_request: [Bit<u32>; 4] = [0; 4],
    in adc_reply: [Bit<u32>; 4] = [0; 4],
    in adc_code: [Bit<u32>; 4] = [0; 4],
    out dac_code: [Bit<u32>; 2] = [0; 2],
    in adc_bits: Bit<u8> = 12,
    in dac_bits: Bit<u8> = 8,
}
";

    /// The records of a transient to `stop` of the design whose `Core` links `library`, naming `model` when given.
    fn records(library: &Path, model: Option<&str>, stop: f64) -> Vec<Record> {
        let model = model.map(|model| format!(", model = \"{model}\"")).unwrap_or_default();
        let source = format!(
            "{}#[link(\"{}\"{model})]\nextern \"cosim\" module Core(io: McuIo) {{ watchdog: f64 = 10.0; }}\nmodule Top() {{ signal io: McuIo; let core = Core(io); }}\n",
            ExternDesign::MCU_IO,
            library.display()
        );
        let directory = tempfile::tempdir().expect("a directory for the design");
        let file = directory.path().join("top.msl");
        std::fs::write(&file, source).expect("the design is written");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(stop), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{}", f.report()));
        let kept = Rc::new(RefCell::new(Kept::default()));
        session.run(kept.clone()).unwrap_or_else(|f| panic!("{}", f.report()));
        let records = kept.borrow().0.clone();
        records
    }

    /// The time and the text of each record of `records`, after checking each is a `serial` record of `Top.core` with
    /// the one field `text`.
    fn lines(records: &[Record]) -> Vec<(f64, String)> {
        records
            .iter()
            .map(|record| {
                assert_eq!((record.instance.as_str(), record.stream.as_str()), ("Top.core", "serial"), "{record:?}");
                match record.fields.as_slice() {
                    [(name, ApiRecordField::Text(text))] if name == "text" => (record.time.expect("a record of a transient has a time"), text.clone()),
                    other => panic!("one text field, not {other:?}"),
                }
            })
            .collect()
    }

    /// The time of `ticks` of the engine's default resolution, one femtosecond: what a due tick is stamped at.
    fn at(ticks: u64) -> f64 {
        ticks as f64 * 1e-15
    }
}

#[test]
fn serial_line_is_a_text_record_at_its_time() {
    // the fixture device commits one line when the transient starts, due at once
    let library = McuFixtureLibrary::path(McuFixtureLibrary::GOOD);
    let records = ExternDesign::records(&library, Some("mcu_io"), 1e-6);
    assert_eq!(ExternDesign::lines(&records), [(0.0, READY_LINE.to_string())], "one line, at 0, cut at its first zero");
    // a firmware runs ahead of the engine (a lookahead of 1 ms) and its lines come due later than they are made: each is
    // stamped where it comes due, and a line due after the stop is never delivered. With the default costs (1 µs a call,
    // 1 µs a loop pass): setup prints a line of 300 bytes at 0, two records of 256 and 44 bytes; the loop prints
    // `hello <n>` at 2 µs, then each 1 ms and 2 µs later; `hello 3`, due at 3.008 ms, falls after the 2.5 ms stop
    let records = ExternDesign::records(&McuFixtureLibrary::path(McuFixtureLibrary::SERIAL), None, 2.5e-3);
    let long = "0123456789".repeat(30);
    let expected = [
        (0.0, long[..256].to_string()),
        (0.0, long[256..].to_string()),
        (ExternDesign::at(2_000_000_000), "hello 0".to_string()),
        (ExternDesign::at(1_004_000_000_000), "hello 1".to_string()),
        (ExternDesign::at(2_006_000_000_000), "hello 2".to_string()),
    ];
    assert_eq!(ExternDesign::lines(&records), expected);
    // a line due exactly at the stop is delivered: the stop's tick is the last one the analysis settles, whatever the
    // rounding of that tick's time in seconds (`hello 0` is due at 2 µs, `hello 1` at 1.004 ms)
    let serial = McuFixtureLibrary::path(McuFixtureLibrary::SERIAL);
    assert_eq!(ExternDesign::lines(&ExternDesign::records(&serial, None, 2e-6)), expected[..3], "a stop at 2 µs keeps `hello 0`");
    assert_eq!(ExternDesign::lines(&ExternDesign::records(&serial, None, 1.004e-3)), expected[..4], "a stop at 1.004 ms keeps `hello 1`");
}
