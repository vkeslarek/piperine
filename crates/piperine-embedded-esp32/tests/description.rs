//! The ESP32-WROOM-32E as data, held against its datasheet and against the MSL package; and the chip half, which nothing
//! here compiles, read as text.

use std::process::Command;

use piperine_embedded::description::{PinFunction, PinId};
use piperine_embedded::{ConfigError, Pull};
use piperine_embedded_esp32::description::ESP32_WROOM_32E;

/// The MSL package.
const PACKAGE: &str = include_str!("../../piperine-language/std/mcu/esp32.msl");

/// The limits `piperine-mcu size` reads.
const LIMITS: &str = include_str!("../limits.txt");

/// The source of the description.
const DESCRIPTION: &str = include_str!("../src/description.rs");

/// The source of the chip half.
const CHIP_HALF: &str = include_str!("../src/chip.rs");

/// The signal pins of the module, by GPIO number: the module datasheet v2.1, table 3 (26 GPIOs, as its front page says).
const MODULE_PINS: [u8; 26] = [0, 1, 2, 3, 4, 5, 12, 13, 14, 15, 16, 17, 18, 19, 21, 22, 23, 25, 26, 27, 32, 33, 34, 35, 36, 39];

/// The MSL package read as text.
struct Package;

impl Package {
    /// The fields of the struct of pins, in order.
    fn fields() -> Vec<String> {
        let from = PACKAGE.find("pub struct Esp32Wroom32EPins {").expect("the struct of pins");
        let body = &PACKAGE[from..];
        let body = &body[..body.find('}').expect("its end")];
        body.lines().filter_map(|line| line.trim().strip_prefix("pub ")).filter_map(|line| line.strip_suffix(": Electrical,")).map(str::to_string).collect()
    }

    /// The pads of the list that follows `after`, in order: `[pad[36], pad[37]]` is 36, 37.
    fn pads_after(after: &str) -> Vec<u8> {
        let from = PACKAGE.find(after).expect("the text before the list") + after.len();
        let list = &PACKAGE[from..];
        let list = &list[list.find('[').expect("the list")..];
        let list = &list[..list.find("],\n").expect("its end")];
        list.split("pad[").skip(1).map(|part| part.split(']').next().expect("a number").parse().expect("a pad")).collect()
    }
}

#[test]
fn the_module_names_its_datasheet_and_its_pins() {
    for text in [DESCRIPTION, PACKAGE] {
        assert!(text.contains("ESP32-WROOM-32UE Datasheet*, version 2.1"), "the module datasheet and its revision are named");
        assert!(text.contains("ESP32 Series Datasheet*, version 5.3"), "the chip datasheet and its revision are named");
    }
    let chip = &ESP32_WROOM_32E;
    assert_eq!(chip.name, "ESP32-WROOM-32E");
    let numbers: Vec<u8> = chip.pins.iter().map(|pin| pin.id.0).collect();
    assert_eq!(numbers, MODULE_PINS, "the pins of the description are those of the module");
    assert!(chip.pins.iter().all(|pin| pin.name == format!("GPIO{}", pin.id.0)), "each pin has the name of its number");
    for pin in [34, 35, 36, 39] {
        assert!(chip.check(PinId(pin), PinFunction::Input).is_ok() && chip.check(PinId(pin), PinFunction::Output).is_err(), "GPIO{pin} is input only");
    }
    // Module datasheet, table 3: the channel of ADC1 on each pin.
    for (pin, channel) in [(36, 0), (39, 3), (32, 4), (33, 5), (34, 6), (35, 7)] {
        assert_eq!(chip.adc_pin(pin).channel(), channel, "ADC1 channel of GPIO{pin}");
    }
    assert_eq!((chip.dac_pin(25).channel(), chip.dac_pin(26).channel()), (0, 1));
    assert_eq!((chip.adc.bits, chip.dac.bits, chip.limits.flash_bytes, chip.limits.ram_bytes), (12, 8, Some(4_194_304), Some(532_480)));
    // The package: `en`, then a field per pin of the module, named as the description names it.
    let mut fields = vec!["en".to_string()];
    fields.extend(chip.pins.iter().map(|pin| pin.name.to_lowercase()));
    assert_eq!(Package::fields(), fields);
    // Each channel sits on the pad the description puts it on; channels 1 and 2 of ADC1 are on pads the module lacks.
    let inputs = Package::pads_after("pub let chip = Mcu(");
    assert_eq!(inputs.len(), 8, "a node per ADC channel");
    for pin in chip.pins {
        for function in pin.functions {
            if let PinFunction::Adc { channel, .. } = function {
                assert_eq!(inputs[usize::from(*channel)], pin.id.0, "the pad of ADC channel {channel}");
            }
        }
    }
    let outputs = Package::pads_after("pad[34], pad[35]],");
    assert_eq!(outputs, [25, 26], "the pads of the DAC channels");
    assert!(PACKAGE.contains(&format!("signal pad: [Electrical; {}];", chip.pads)), "the package has the description's pads");
    assert!(PACKAGE.contains("McuPinLeak(pins.en, vss)"), "`en` has no pad and is not left floating");
}

#[test]
fn the_chip_half_implements_the_capabilities_it_claims() {
    for implemented in ["impl Chip for Esp32", "impl ProvidesGpio for Esp32", "impl ProvidesI2c for Esp32", "impl ProvidesUart for Esp32", "impl ProvidesAdc for Esp32", "impl ProvidesPowerPwm for Esp32", "impl ProvidesInterrupts for Esp32"] {
        assert!(CHIP_HALF.contains(implemented), "the chip half has `{implemented}`");
    }
    assert!(!CHIP_HALF.contains("impl ProvidesBreakInput"), "esp-hal implements no fault input, so the chip claims none");
}

#[test]
fn the_description_half_has_no_chip_hal_in_its_graph() {
    let tree = Command::new(env!("CARGO"))
        .args(["tree", "-p", "piperine-embedded-esp32", "--offline", "--edges", "normal", "--prefix", "none"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo runs");
    let graph = String::from_utf8_lossy(&tree.stdout);
    assert!(tree.status.success(), "{}", String::from_utf8_lossy(&tree.stderr));
    assert!(graph.contains("piperine-embedded "), "the graph is the crate's:\n{graph}");
    assert!(!graph.lines().any(|line| line.starts_with("esp-")), "no chip HAL without the feature `chip`:\n{graph}");
}

#[test]
fn the_limits_file_holds_the_numbers_of_the_description() {
    let lines: Vec<&str> = LIMITS.lines().filter(|line| !line.starts_with('#')).collect();
    let limits = ESP32_WROOM_32E.limits;
    // Flash 4 MiB = 4 * 1024 * 1024 = 4194304; RAM 520 KiB = 520 * 1024 = 532480; no stack number; core 240 MHz.
    assert_eq!(lines, ["name = ESP32-WROOM-32E", "flash_bytes = 4194304", "ram_bytes = 532480", "core_hertz = 240000000"]);
    assert_eq!(ESP32_WROOM_32E.name, "ESP32-WROOM-32E");
    assert_eq!((limits.flash_bytes, limits.ram_bytes, limits.stack_bytes), (Some(4_194_304), Some(532_480), None));
    assert_eq!(ESP32_WROOM_32E.clocks.core.0, 240_000_000);
}

#[test]
fn a_pull_is_refused_on_the_pins_that_have_no_resistor() {
    for pin in [34, 35, 36, 39] {
        for pull in [Pull::Up, Pull::Down] {
            assert_eq!(ESP32_WROOM_32E.check_pull(PinId(pin), pull), Err(ConfigError::NoPull { pin: PinId(pin) }));
        }
        assert_eq!(ESP32_WROOM_32E.check_pull(PinId(pin), Pull::None), Ok(()));
    }
    assert_eq!(ESP32_WROOM_32E.check_pull(PinId(27), Pull::Up), Ok(()));
}
