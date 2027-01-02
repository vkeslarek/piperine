//! Scope: chapter 44 of the Book, "One firmware, two targets": what of its listings is still a file of
//! `examples/bench_supply`, and the example built and run on the generic chip with the board of the repository. The run
//! is the shortest that writes the supply's first line of telemetry. The chapter's second target was a part whose support
//! Piperine does not ship; its listings are `shown` under L126 until the chapter is rewritten.

use crate::support;

use support::chapter::Chapter;
use support::firmware::{BoardRun, CodeOnly, Repository};
use support::rust_listing::HeldText;

/// The bench supply of the repository, as the chapter runs it.
struct BenchSupply;

impl BenchSupply {
    /// The directory of the example.
    const EXAMPLE: &'static str = "examples/bench_supply";

    /// Where the run of this test stops: after the first line of telemetry has crossed the serial wire. The run of
    /// the Book stops at 30 ms and takes about three times as long.
    const STOP: f64 = 21e-3;

    /// The line of the board that names the firmware's library.
    const LINK: &'static str = "../../../../target/debug/libbench_supply_sim.so";

    /// The text of the file `path` of the example.
    fn file(path: &str) -> String {
        Repository::text(&format!("{}/{path}", Self::EXAMPLE))
    }

    /// Builds the simulator's target, as `mcu-targets#7` does, and copies the board, whose line that names the
    /// library is given the place where this build put it.
    fn board() -> BoardRun {
        Repository::build(&Repository::root().join("Cargo.toml"), &["-p", "bench-supply-sim"]);
        let bench = Self::file("board/benches/board.msl");
        assert!(bench.contains(Self::LINK), "the board names the library");
        let bench = bench.replace(Self::LINK, &Repository::library("bench-supply-sim").display().to_string());
        BoardRun::with(&[
            ("Piperine.toml", &Self::file("board/Piperine.toml")),
            ("benches/board.msl", &bench),
            ("src/lib.msl", &Self::file("board/src/lib.msl")),
            ("src/power.msl", &Self::file("board/src/power.msl")),
            ("src/sensors.msl", &Self::file("board/src/sensors.msl")),
        ])
    }

    /// The command of the run, stopped at `STOP`: the output voltage every microsecond.
    fn command() -> String {
        format!("piperine run board --stop {} --print vout --print-step 1e-6", Self::STOP)
    }
}

#[test]
fn the_listings_are_the_files_of_the_example() {
    // mcu-targets#3 (held): the file without its longer comments
    let chapter = Chapter::read();
    assert_eq!(CodeOnly::of(&BenchSupply::file("firmware/src/lib.rs")), CodeOnly::of(&chapter.text("mcu-targets#3")), "mcu-targets#3");
}

#[test]
fn the_chapter_bench_supply_run_prints_its_table() {
    // Book claims held here: mcu-measure~e2938dc3, mcu-measure~58064b5a, mcu-measure~1a92ccad, mcu-measure~def36179, mcu-targets~7678d11d, mcu-targets~79255f18, mcu-targets~4b6c424d
    // mcu-measure#5 (run: the stage this board places)
    let chapter = Chapter::read();
    let stage = BenchSupply::file("board/src/power.msl");
    assert!(HeldText::line_in(&stage, &chapter.text("mcu-measure#5")).is_some(), "mcu-measure#5: the stage of the example");
    let printed = BenchSupply::board().run(&BenchSupply::command());
    let output = printed.column("Board.vout");
    let settled = output.iter().find(|(_, volts)| *volts >= 6.4 * 0.98).expect("the output reaches 6.4 V");
    assert!(settled.0 < 4e-3, "under 4 ms: {settled:?}");
    assert!(output.iter().filter(|(time, _)| *time >= 3.7e-3).all(|(_, volts)| (volts - 6.4).abs() <= 6.4 * 0.02), "within 2 % of 6.4 V from 3.7 ms on");
    let resting = output.iter().filter(|(time, _)| (10e-3..=19.3e-3).contains(time)).map(|(_, volts)| *volts);
    let (lowest, highest) = resting.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), volts| (low.min(volts), high.max(volts)));
    // the Book prints the two ends to a millivolt
    assert!((6.3935..6.3945).contains(&lowest) && (6.4030..6.4045).contains(&highest), "while the sensor is read: {lowest} to {highest}");
}

#[test]
fn the_command_lines_of_the_example_are_in_the_chapter() {
    // mcu-targets#7
    let chapter = Chapter::read();
    assert_eq!(chapter.text("mcu-targets#7").trim(), "cargo build -p bench-supply-sim\ncd board\npiperine run board", "mcu-targets#7");
}
