//! `piperine run` over a design with an `extern "cosim"` module (Part III §8.5, Part VI): the binary opens the module's
//! library, runs the transient as `Session` does, and prints each serial record of the device as its time and its text,
//! stamped where the line comes due; a line due after the stop is not printed.

use std::path::Path;

use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_parity::compile_cache::CompileCache;

use super::process::PiperineProcess;

/// A design whose module `Core` links a fixture library, written to a directory of its own.
struct CosimRun;

impl CosimRun {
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

    /// The record lines of `piperine run` of a transient to `stop` of the design whose `Core` links `library`, after
    /// checking the run exits 0.
    fn record_lines(library: &Path, stop: &str) -> Vec<String> {
        let directory = tempfile::tempdir().expect("a directory for the design");
        let source = format!(
            "{}#[link(\"{}\")]\nextern \"cosim\" module Core(io: McuIo) {{ watchdog: f64 = 10.0; }}\nmodule Top() {{ signal io: McuIo; let core = Core(io); }}\n",
            CosimRun::MCU_IO,
            library.display()
        );
        std::fs::write(directory.path().join("top.msl"), source).expect("the design is written");
        let args = ["run", "top.msl", "--top", "Top", "--analysis", "transient", "--stop", stop];
        let out = PiperineProcess::piperine_cached(directory.path(), CompileCache::shared().path(), &args);
        let stdout = PiperineProcess::stdout_of(&out);
        stdout.lines().filter(|line| line.starts_with('@')).map(str::to_string).collect()
    }
}

#[test]
fn run_shows_the_records_of_a_cosim_design() {
    // the firmware prints a line of 300 bytes at 0 (two records), then `hello <n>` at 2 µs and each 1 ms and 2 µs after;
    // `hello 3`, due at 3.008 ms, falls after the 2.5 ms stop
    let lines = CosimRun::record_lines(&McuFixtureLibrary::path(McuFixtureLibrary::SERIAL), "2.5e-3");
    let long = "0123456789".repeat(30);
    let expected = [
        format!("@0.000000e0 Top.core serial text=\"{}\"", &long[..256]),
        format!("@0.000000e0 Top.core serial text=\"{}\"", &long[256..]),
        "@2.000000e-6 Top.core serial text=\"hello 0\"".to_string(),
        "@1.004000e-3 Top.core serial text=\"hello 1\"".to_string(),
        "@2.006000e-3 Top.core serial text=\"hello 2\"".to_string(),
    ];
    assert_eq!(lines, expected);
}
