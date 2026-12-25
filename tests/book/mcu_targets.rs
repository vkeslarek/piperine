//! Scope: chapter 44 of the Book, "One firmware, two targets": the listings are the files of `examples/bench_supply`,
//! and the simulator's half of the example is built and run with the board of the repository. The run is the
//! shortest that writes the supply's first line of telemetry. The chip's half is not built here.

use crate::support;

use support::chapter::Chapter;
use support::firmware::{BoardRun, CodeOnly, Repository, Shown};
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

    /// The command of `mcu-targets#8`, stopped at `STOP` and writing no file.
    fn command(chapter: &Chapter) -> String {
        let block = chapter.text("mcu-targets#8");
        let line = block.lines().find(|line| line.starts_with("piperine run")).expect("the block runs the board");
        let mut words = line.split_whitespace();
        let mut command = Vec::new();
        while let Some(word) = words.next() {
            match word {
                "--stop" => {
                    words.next();
                    command.extend(["--stop".to_string(), Self::STOP.to_string()]);
                }
                "--csv" => {
                    words.next();
                }
                word => command.push(word.to_string()),
            }
        }
        command.join(" ")
    }

    /// The lines of the output `shown` whose instant is not after `STOP`.
    fn until_the_stop(shown: &str) -> String {
        let instant = |line: &str| line.strip_prefix('@').and_then(|rest| rest.split_whitespace().next()).and_then(|time| time.parse::<f64>().ok());
        shown.lines().filter(|line| instant(line).is_none_or(|time| time <= Self::STOP)).collect::<Vec<_>>().join("\n")
    }
}

#[test]
fn the_listings_are_the_files_of_the_example() {
    // mcu-targets#2, mcu-targets#5 and mcu-targets#6 (held, run): the files line for line; mcu-targets#3 and
    // mcu-targets#4 (held): the files without their longer comments
    let chapter = Chapter::read();
    for (block, path) in [("mcu-targets#2", "firmware/src/boards.rs"), ("mcu-targets#5", "esp32/src/main.rs"), ("mcu-targets#6", "board/benches/board.msl")] {
        assert!(HeldText::line_in(&BenchSupply::file(path), &chapter.text(block)).is_some(), "{block}: {path} holds these lines");
    }
    for (block, path) in [("mcu-targets#3", "firmware/src/lib.rs"), ("mcu-targets#4", "sim/src/lib.rs")] {
        let (file, listing) = (BenchSupply::file(path), chapter.text(block));
        assert_eq!(CodeOnly::of(&file), CodeOnly::of(&listing), "{block}: the code of {path}");
    }
}

#[test]
fn the_chapter_bench_supply_run_prints_its_table() {
    // Book claims held here: mcu-measure~e2938dc3, mcu-measure~58064b5a, mcu-measure~1a92ccad, mcu-measure~def36179, mcu-targets~7678d11d, mcu-targets~79255f18, mcu-targets~4b6c424d
    // mcu-measure#5 (run: the stage this board places), mcu-targets#6 (run), mcu-targets#9 (held: the output of mcu-targets#8), mcu-time#11 (held: its limits lines)
    let chapter = Chapter::read();
    let stage = BenchSupply::file("board/src/power.msl");
    assert!(HeldText::line_in(&stage, &chapter.text("mcu-measure#5")).is_some(), "mcu-measure#5: the stage of the example");
    let printed = BenchSupply::board().run(&BenchSupply::command(&chapter));
    Shown::holds("mcu-targets#9", &BenchSupply::until_the_stop(&chapter.text("mcu-targets#9")), printed.records());
    let limits = chapter.text("mcu-time#11");
    assert_eq!(limits.lines().count(), 4, "mcu-time#11: four limits lines");
    let head = printed.records().lines().skip(1).take(4).collect::<Vec<_>>().join("\n");
    Shown::holds("mcu-time#11", &limits, &head);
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
fn the_two_command_lines_are_in_the_chapter() {
    // Book claims held here: mcu-targets~8238f8c3
    let chapter = Chapter::read();
    let shown = [("mcu-targets#7", "cargo build -p bench-supply-sim\ncd board\npiperine run board"), ("mcu-targets#10", "cd esp32\ncargo +esp build --release\nespflash flash --monitor target/xtensa-esp32-none-elf/release/bench-supply-esp32")];
    for (block, commands) in shown {
        assert_eq!(chapter.text(block).trim(), commands, "{block}");
    }
    let page = Repository::text("docs/book/content.html");
    assert!(page.contains("the simulator's was run on Linux with Rust 1.100.1, and the chip's has no tool version to give, because it was not run"), "the versions the lines were tried with");
}
