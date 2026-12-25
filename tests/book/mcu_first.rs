//! Scope: chapter 40 of the Book, "A first firmware": the blink and the button firmware it prints, built as a
//! user's crates, run on the boards of the chapter, with the output it shows; and the load that is too heavy.

use crate::support;

use support::chapter::Chapter;
use support::firmware::{BoardRun, Boards, FirmwareCrate, FirmwareWorkspace, Repository, Shown, FirmwareTarget};

/// The blink of the chapter: its two crates and its package.
struct Blink;

impl Blink {
    /// The line of the board that names the firmware's library.
    const LINK: &'static str = "../../target/debug/libblink_sim.so";

    /// Builds the firmware of `mcu-first#1` and the target of `mcu-first#2`, and lays out the package of the board
    /// `mcu-first#3`, its load `load`.
    fn board(chapter: &Chapter, load: &str) -> BoardRun {
        FirmwareWorkspace::build(&[
            FirmwareCrate::library("blink-firmware", &chapter.text("mcu-first#1")),
            FirmwareCrate::simulated("blink-sim", &chapter.text("mcu-first#2")).over("blink-firmware"),
        ]);
        let msl = chapter.text("mcu-first#3");
        assert!(msl.contains(Self::LINK) && msl.contains("r: 1k"), "the board names its library and its load");
        let msl = msl.replace(Self::LINK, &Repository::library("blink-sim").display().to_string()).replace("r: 1k", load);
        let manifest = "[package]\nname = \"blink_board\"\nversion = \"0.1.0\"\n\n[run.blink]\nbench = \"benches/blink.msl\"\ntop = \"Board\"\nanalysis = \"transient\"\nstop = 5e-3\n";
        BoardRun::with(&[("Piperine.toml", manifest), ("src/lib.msl", "//! The board of the blink.\n"), ("benches/blink.msl", &msl)])
    }

    /// The command of `mcu-first#4` that runs the board.
    fn command(chapter: &Chapter) -> String {
        chapter.text("mcu-first#4").lines().find(|line| line.starts_with("piperine run")).expect("the block runs the board").to_string()
    }
}

#[test]
fn the_blink_runs_and_prints_what_the_chapter_shows() {
    // Book claims held here: mcu-first~c74f0dda, mcu-first~66378763, mcu-first~db16462a, mcu-first~f5b2de52, mcu-first~f6216e26, mcu-first~4405da10
    // mcu-first#1 and mcu-first#2 (held: built), mcu-first#3 (run), mcu-first#5 (held: the output of mcu-first#4)
    let chapter = Chapter::read();
    let printed = Blink::board(&chapter, "r: 1k").run(&Blink::command(&chapter));
    Shown::holds("mcu-first#5", &chapter.text("mcu-first#5"), &printed.output());
}

#[test]
fn a_load_that_is_too_heavy_fails_the_run_by_name() {
    // Book claims held here: mcu-first~c663ad5a, mcu-first~477efa3c, mcu-first~f0102b3d, mcu-first~87697b87
    // mcu-first#6 (held): the blink with the load of 100 ohms
    let chapter = Chapter::read();
    let printed = Blink::board(&chapter, "r: 100.0").run(&Blink::command(&chapter));
    Shown::holds("mcu-first#6", &chapter.text("mcu-first#6"), &printed.output());
}

#[test]
fn the_led_follows_the_button() {
    // Book claims held here: mcu-first~833684ba, mcu-first~838b9820, mcu-first~f6215ef0
    // mcu-first#7 (held: built), mcu-first#9 (held: the output of mcu-first#8)
    let chapter = Chapter::read();
    let wrapper = FirmwareTarget::source("", "        book_follow_firmware::Follow::run(chip, PinId(1), PinId(0))");
    FirmwareWorkspace::build(&[
        FirmwareCrate::library("book-follow-firmware", &chapter.text("mcu-first#7")),
        FirmwareCrate::simulated("book-follow-sim", &wrapper).over("book-follow-firmware"),
    ]);
    let top = Boards::top("    let press = Button(chip.gpio1, gnd);\n    let led = Resistor(chip.gpio0, gnd) { r: 1k };");
    let msl = format!("{}{}{}{top}", Boards::parts(), Boards::button("1m", "2m"), Boards::firmware("book-follow-sim"));
    let printed = BoardRun::with(&[("follow.msl", &msl)]).run(&chapter.text("mcu-first#8"));
    Shown::holds("mcu-first#9", &chapter.text("mcu-first#9"), &printed.output());
}
