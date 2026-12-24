//! `piperine run` over a design with an `extern "cosim"` module (Part III §8.5, Part VI): the binary opens the module's
//! library, runs the transient as `Session` does, and prints each serial record of the device as its time and its text,
//! stamped where the line comes due; a line due after the stop is not printed. The same holds for a firmware on
//! `std::mcu::GenericMcu` with its circuit.

use std::path::Path;

use piperine_mcu_fixtures::bench_designs::BenchDesigns;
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
        let source = format!(
            "{}#[link(\"{}\")]\nextern \"cosim\" module Core(io: McuIo) {{ watchdog: f64 = 10.0; }}\nmodule Top() {{ signal io: McuIo; let core = Core(io); }}\n",
            CosimRun::MCU_IO,
            library.display()
        );
        CosimRun::record_lines_of(&source, stop)
    }

    /// The record lines of `piperine run` of a transient to `stop` of the design `source`, after checking the run exits 0.
    fn record_lines_of(source: &str, stop: &str) -> Vec<String> {
        let directory = tempfile::tempdir().expect("a directory for the design");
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
    // `hello 3`, due at 3.008 ms, falls after the 2.5 ms stop. Every line is at microstep 0: `START` fires
    // there, and a line due at a later tick is written as that tick starts
    let lines = CosimRun::record_lines(&McuFixtureLibrary::path(McuFixtureLibrary::SERIAL), "2.5e-3");
    let long = "0123456789".repeat(30);
    let expected = [
        format!("@0.000000e0+0 Top.core serial text=\"{}\"", &long[..256]),
        format!("@0.000000e0+0 Top.core serial text=\"{}\"", &long[256..]),
        "@2.000000e-6+0 Top.core serial text=\"hello 0\"".to_string(),
        "@1.004000e-3+0 Top.core serial text=\"hello 1\"".to_string(),
        "@2.006000e-3+0 Top.core serial text=\"hello 2\"".to_string(),
    ];
    assert_eq!(lines, expected);
}

#[test]
fn run_prints_serial_time_and_text() {
    // the reader firmware on `GenericMcu` with its circuit: each pass prints the level of GPIO 1 and the code of ADC 0, 3 µs
    // after its toggle (at 4 µs, then each 1.005 ms); the square wave is low until 2.5 ms and the divider is 2.2 V
    let lines = CosimRun::record_lines_of(&BenchDesigns::reader(), "3e-3");
    let expected = [
        "@7.000000e-6+0 Top.mcu.core serial text=\"gpio1=0 adc0=2730\"",
        "@1.012000e-3+0 Top.mcu.core serial text=\"gpio1=0 adc0=2730\"",
        "@2.017000e-3+0 Top.mcu.core serial text=\"gpio1=0 adc0=2730\"",
    ];
    assert_eq!(lines, expected);
}

#[test]
fn a_request_param_reaches_the_core() {
    // the descriptor marks `watchdog` STRUCTURAL: `--param core.watchdog=0.2` is the value the core is created with, so the
    // spinning firmware trips the 0.2 s watchdog, not the module's 10 s
    let source = format!(
        "{}#[link(\"{}\")]\nextern \"cosim\" module Core(io: McuIo) {{ watchdog: f64 = 10.0; }}\nmodule Top() {{ signal io: McuIo; let core = Core(io); }}\n",
        CosimRun::MCU_IO,
        McuFixtureLibrary::path(McuFixtureLibrary::SPIN).display()
    );
    let directory = tempfile::tempdir().expect("a directory for the design");
    std::fs::write(directory.path().join("top.msl"), source).expect("the design is written");
    let args = ["run", "top.msl", "--top", "Top", "--analysis", "transient", "--stop", "3e-3", "--param", "core.watchdog=0.2"];
    let started = std::time::Instant::now();
    let out = PiperineProcess::piperine_cached(directory.path(), CompileCache::shared().path(), &args);
    let stderr = PiperineProcess::text(&out.stderr);
    assert_ne!(out.status.code(), Some(0), "the watchdog fails the run: {stderr}");
    assert!(stderr.contains("the firmware made no HAL call for 0.2 s of real time"), "the requested watchdog: {stderr}");
    assert!(started.elapsed() < std::time::Duration::from_secs(10), "the run ends at the watchdog, not the default 10 s");
}
