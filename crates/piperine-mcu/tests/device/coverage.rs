//! A generic function for each trait a driver may ask for, called on the handle that has it: a handle that lost one does
//! not build. The calls are the table of `TraitTable`, which is held against the traits the locked sources declare, the
//! versions of `Cargo.lock` and the names of the contract tests.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use piperine_embedded::asynch::{ProvidesAsyncAdc, ProvidesAsyncGpio, ProvidesAsyncI2c, ProvidesAsyncSpi, ProvidesAsyncUart};
use piperine_embedded::{
    ProvidesAdc, ProvidesAdcSequence, ProvidesAdcStream, ProvidesBreakInput, ProvidesCalendar, ProvidesCan, ProvidesCapture, ProvidesDac,
    ProvidesEncoder, ProvidesGpio, ProvidesI2c, ProvidesInterrupts, ProvidesPowerPwm, ProvidesPwm, ProvidesRandom, ProvidesSpi, ProvidesTimer,
    ProvidesTriggeredAdc, ProvidesUart, ProvidesWatchdog, can, hal, hal_async, hal_nb, io, io_06, io_async, io_async_06,
};
use piperine_mcu::drivers::can::{CanFrame, SimulatedCan};
use piperine_mcu::drivers::gpio::{SimulatedInput, SimulatedOutput};
use piperine_mcu::drivers::i2c::SimulatedI2c;
use piperine_mcu::drivers::pwm::SimulatedPwm;
use piperine_mcu::drivers::spi::SimulatedSpi;
use piperine_mcu::drivers::spi_device::SimulatedSpiDevice;
use piperine_mcu::drivers::uart::SimulatedUart;
use piperine_mcu::simulated::{Simulated, SimulatedDelay};
use piperine_mcu_fixtures::trait_table::{TraitRow, TraitTable};

/// A trait a handle was seen to have.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Held {
    /// The crate and its version.
    library: &'static str,
    /// The trait.
    capability: &'static str,
    /// The handle's type.
    handle: &'static str,
}

impl Held {
    /// The trait `capability` of `library`, seen on `T`.
    fn of<T>(library: &'static str, capability: &'static str) -> Held {
        let path = std::any::type_name::<T>();
        Held { library, capability, handle: path.rsplit("::").next().unwrap_or(path) }
    }
}

/// One generic function per trait: it builds only for a type that has it.
struct Holds;

impl Holds {
    /// `delay::DelayNs` of `embedded-hal 1.0.0`.
    fn delay<T: hal::delay::DelayNs>() -> Held {
        Held::of::<T>("embedded-hal 1.0.0", "delay::DelayNs")
    }

    /// `digital::InputPin` of `embedded-hal 1.0.0`.
    fn input_pin<T: hal::digital::InputPin>() -> Held {
        Held::of::<T>("embedded-hal 1.0.0", "digital::InputPin")
    }

    /// `digital::OutputPin` of `embedded-hal 1.0.0`.
    fn output_pin<T: hal::digital::OutputPin>() -> Held {
        Held::of::<T>("embedded-hal 1.0.0", "digital::OutputPin")
    }

    /// `digital::StatefulOutputPin` of `embedded-hal 1.0.0`.
    fn stateful_output_pin<T: hal::digital::StatefulOutputPin>() -> Held {
        Held::of::<T>("embedded-hal 1.0.0", "digital::StatefulOutputPin")
    }

    /// `i2c::I2c<SevenBitAddress>` of `embedded-hal 1.0.0`.
    fn i2c_seven_bit<T: hal::i2c::I2c<hal::i2c::SevenBitAddress>>() -> Held {
        Held::of::<T>("embedded-hal 1.0.0", "i2c::I2c<SevenBitAddress>")
    }

    /// `i2c::I2c<TenBitAddress>` of `embedded-hal 1.0.0`.
    fn i2c_ten_bit<T: hal::i2c::I2c<hal::i2c::TenBitAddress>>() -> Held {
        Held::of::<T>("embedded-hal 1.0.0", "i2c::I2c<TenBitAddress>")
    }

    /// `pwm::SetDutyCycle` of `embedded-hal 1.0.0`.
    fn set_duty_cycle<T: hal::pwm::SetDutyCycle>() -> Held {
        Held::of::<T>("embedded-hal 1.0.0", "pwm::SetDutyCycle")
    }

    /// `spi::SpiBus<u8>` of `embedded-hal 1.0.0`.
    fn spi_bus_bytes<T: hal::spi::SpiBus<u8>>() -> Held {
        Held::of::<T>("embedded-hal 1.0.0", "spi::SpiBus<u8>")
    }

    /// `spi::SpiBus<u16>` of `embedded-hal 1.0.0`.
    fn spi_bus_words<T: hal::spi::SpiBus<u16>>() -> Held {
        Held::of::<T>("embedded-hal 1.0.0", "spi::SpiBus<u16>")
    }

    /// `spi::SpiDevice` of `embedded-hal 1.0.0`.
    fn spi_device<T: hal::spi::SpiDevice>() -> Held {
        Held::of::<T>("embedded-hal 1.0.0", "spi::SpiDevice")
    }

    /// `delay::DelayNs` of `embedded-hal-async 1.0.0`.
    fn async_delay<T: hal_async::delay::DelayNs>() -> Held {
        Held::of::<T>("embedded-hal-async 1.0.0", "delay::DelayNs")
    }

    /// `digital::Wait` of `embedded-hal-async 1.0.0`.
    fn wait<T: hal_async::digital::Wait>() -> Held {
        Held::of::<T>("embedded-hal-async 1.0.0", "digital::Wait")
    }

    /// `i2c::I2c` of `embedded-hal-async 1.0.0`.
    fn async_i2c<T: hal_async::i2c::I2c>() -> Held {
        Held::of::<T>("embedded-hal-async 1.0.0", "i2c::I2c")
    }

    /// `spi::SpiBus` of `embedded-hal-async 1.0.0`.
    fn async_spi_bus<T: hal_async::spi::SpiBus>() -> Held {
        Held::of::<T>("embedded-hal-async 1.0.0", "spi::SpiBus")
    }

    /// `spi::SpiDevice` of `embedded-hal-async 1.0.0`.
    fn async_spi_device<T: hal_async::spi::SpiDevice>() -> Held {
        Held::of::<T>("embedded-hal-async 1.0.0", "spi::SpiDevice")
    }

    /// `serial::Read` of `embedded-hal-nb 1.0.0`.
    fn polled_read<T: hal_nb::serial::Read>() -> Held {
        Held::of::<T>("embedded-hal-nb 1.0.0", "serial::Read")
    }

    /// `serial::Write` of `embedded-hal-nb 1.0.0`.
    fn polled_write<T: hal_nb::serial::Write>() -> Held {
        Held::of::<T>("embedded-hal-nb 1.0.0", "serial::Write")
    }

    /// `spi::FullDuplex` of `embedded-hal-nb 1.0.0`.
    fn full_duplex<T: hal_nb::spi::FullDuplex>() -> Held {
        Held::of::<T>("embedded-hal-nb 1.0.0", "spi::FullDuplex")
    }

    /// `Read` of `embedded-io 0.7.1`.
    fn io_read<T: io::Read>() -> Held {
        Held::of::<T>("embedded-io 0.7.1", "Read")
    }

    /// `BufRead` of `embedded-io 0.7.1`.
    fn io_buf_read<T: io::BufRead>() -> Held {
        Held::of::<T>("embedded-io 0.7.1", "BufRead")
    }

    /// `Write` of `embedded-io 0.7.1`.
    fn io_write<T: io::Write>() -> Held {
        Held::of::<T>("embedded-io 0.7.1", "Write")
    }

    /// `ReadReady` of `embedded-io 0.7.1`.
    fn io_read_ready<T: io::ReadReady>() -> Held {
        Held::of::<T>("embedded-io 0.7.1", "ReadReady")
    }

    /// `WriteReady` of `embedded-io 0.7.1`.
    fn io_write_ready<T: io::WriteReady>() -> Held {
        Held::of::<T>("embedded-io 0.7.1", "WriteReady")
    }

    /// `Read` of `embedded-io 0.6.1`.
    fn io_06_read<T: io_06::Read>() -> Held {
        Held::of::<T>("embedded-io 0.6.1", "Read")
    }

    /// `BufRead` of `embedded-io 0.6.1`.
    fn io_06_buf_read<T: io_06::BufRead>() -> Held {
        Held::of::<T>("embedded-io 0.6.1", "BufRead")
    }

    /// `Write` of `embedded-io 0.6.1`.
    fn io_06_write<T: io_06::Write>() -> Held {
        Held::of::<T>("embedded-io 0.6.1", "Write")
    }

    /// `ReadReady` of `embedded-io 0.6.1`.
    fn io_06_read_ready<T: io_06::ReadReady>() -> Held {
        Held::of::<T>("embedded-io 0.6.1", "ReadReady")
    }

    /// `WriteReady` of `embedded-io 0.6.1`.
    fn io_06_write_ready<T: io_06::WriteReady>() -> Held {
        Held::of::<T>("embedded-io 0.6.1", "WriteReady")
    }

    /// `Read` of `embedded-io-async 0.7.0`.
    fn io_async_read<T: io_async::Read>() -> Held {
        Held::of::<T>("embedded-io-async 0.7.0", "Read")
    }

    /// `BufRead` of `embedded-io-async 0.7.0`.
    fn io_async_buf_read<T: io_async::BufRead>() -> Held {
        Held::of::<T>("embedded-io-async 0.7.0", "BufRead")
    }

    /// `Write` of `embedded-io-async 0.7.0`.
    fn io_async_write<T: io_async::Write>() -> Held {
        Held::of::<T>("embedded-io-async 0.7.0", "Write")
    }

    /// `Read` of `embedded-io-async 0.6.1`.
    fn io_async_06_read<T: io_async_06::Read>() -> Held {
        Held::of::<T>("embedded-io-async 0.6.1", "Read")
    }

    /// `BufRead` of `embedded-io-async 0.6.1`.
    fn io_async_06_buf_read<T: io_async_06::BufRead>() -> Held {
        Held::of::<T>("embedded-io-async 0.6.1", "BufRead")
    }

    /// `Write` of `embedded-io-async 0.6.1`.
    fn io_async_06_write<T: io_async_06::Write>() -> Held {
        Held::of::<T>("embedded-io-async 0.6.1", "Write")
    }

    /// `Frame` of `embedded-can 0.4.1`.
    fn frame<T: can::Frame>() -> Held {
        Held::of::<T>("embedded-can 0.4.1", "Frame")
    }

    /// `blocking::Can` of `embedded-can 0.4.1`.
    fn blocking_can<T: can::blocking::Can>() -> Held {
        Held::of::<T>("embedded-can 0.4.1", "blocking::Can")
    }

    /// `nb::Can` of `embedded-can 0.4.1`.
    fn polled_can<T: can::nb::Can>() -> Held {
        Held::of::<T>("embedded-can 0.4.1", "nb::Can")
    }

    /// Every call.
    fn all() -> BTreeSet<Held> {
        BTreeSet::from([
            Holds::delay::<SimulatedDelay>(),
            Holds::input_pin::<SimulatedInput>(),
            Holds::output_pin::<SimulatedOutput>(),
            Holds::stateful_output_pin::<SimulatedOutput>(),
            Holds::i2c_seven_bit::<SimulatedI2c>(),
            Holds::i2c_ten_bit::<SimulatedI2c>(),
            Holds::set_duty_cycle::<SimulatedPwm>(),
            Holds::spi_bus_bytes::<SimulatedSpi>(),
            Holds::spi_bus_words::<SimulatedSpi>(),
            Holds::spi_device::<SimulatedSpiDevice>(),
            Holds::async_delay::<SimulatedDelay>(),
            Holds::wait::<SimulatedInput>(),
            Holds::async_i2c::<SimulatedI2c>(),
            Holds::async_spi_bus::<SimulatedSpi>(),
            Holds::async_spi_device::<SimulatedSpiDevice>(),
            Holds::polled_read::<SimulatedUart>(),
            Holds::polled_write::<SimulatedUart>(),
            Holds::full_duplex::<SimulatedSpi>(),
            Holds::io_read::<SimulatedUart>(),
            Holds::io_buf_read::<SimulatedUart>(),
            Holds::io_write::<SimulatedUart>(),
            Holds::io_read_ready::<SimulatedUart>(),
            Holds::io_write_ready::<SimulatedUart>(),
            Holds::io_06_read::<SimulatedUart>(),
            Holds::io_06_buf_read::<SimulatedUart>(),
            Holds::io_06_write::<SimulatedUart>(),
            Holds::io_06_read_ready::<SimulatedUart>(),
            Holds::io_06_write_ready::<SimulatedUart>(),
            Holds::io_async_read::<SimulatedUart>(),
            Holds::io_async_buf_read::<SimulatedUart>(),
            Holds::io_async_write::<SimulatedUart>(),
            Holds::io_async_06_read::<SimulatedUart>(),
            Holds::io_async_06_buf_read::<SimulatedUart>(),
            Holds::io_async_06_write::<SimulatedUart>(),
            Holds::frame::<CanFrame>(),
            Holds::blocking_can::<SimulatedCan>(),
            Holds::polled_can::<SimulatedCan>(),
        ])
    }
}

/// The repository read for the table.
struct Repository;

impl Repository {
    /// The root of the workspace.
    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// The published sources of `library`, as `embedded-io 0.6.1`: each file of `src` with its module name.
    fn sources(library: &str) -> Vec<(String, String)> {
        let folder = library.replace(' ', "-");
        let cargo = std::env::var_os("CARGO_HOME").map(PathBuf::from).unwrap_or_else(|| Path::new(&std::env::var("HOME").expect("a home")).join(".cargo"));
        let registries = std::fs::read_dir(cargo.join("registry/src")).expect("the registry of cargo");
        let source = registries.filter_map(|entry| Some(entry.ok()?.path().join(&folder).join("src"))).find(|path| path.is_dir());
        let source = source.unwrap_or_else(|| panic!("the sources of {library}"));
        Repository::rust_files(&source)
    }

    /// The Rust files of `directory` and below, each with the module its name makes.
    fn rust_files(directory: &Path) -> Vec<(String, String)> {
        let mut files = Vec::new();
        for entry in std::fs::read_dir(directory).expect("a directory of sources") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                files.extend(Repository::rust_files(&path));
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let module = path.file_stem().expect("a name").to_string_lossy().into_owned();
                files.push((module, std::fs::read_to_string(&path).expect("a source")));
            }
        }
        files
    }

    /// What follows `key` up to the closing quote, in a package of the lock.
    fn value<'lock>(package: &'lock str, key: &str) -> Option<&'lock str> {
        package.lines().find_map(|line| line.strip_prefix(key)?.strip_suffix('"'))
    }

    /// The sources of the tests that may hold a contract.
    fn tests() -> String {
        ["crates/piperine-mcu/tests", "crates/piperine-api/tests/session"]
            .iter()
            .flat_map(|directory| Repository::rust_files(&Repository::root().join(directory)))
            .map(|(_, source)| source)
            .collect()
    }
}

/// What the table is held against.
struct TableCheck<'rows> {
    /// The rows.
    rows: &'rows [TraitRow],
}

impl TableCheck<'_> {
    /// The traits `sources` declare that no row of `library` names and nothing leaves out.
    fn unlisted(&self, library: &str, sources: &[(String, String)]) -> Vec<String> {
        let mut missing = Vec::new();
        for (module, source) in sources {
            for line in source.lines().map(str::trim_start).filter(|line| !line.starts_with("//")) {
                let Some(rest) = line.strip_prefix("pub trait ").or_else(|| line.strip_prefix("pub unsafe trait ")) else { continue };
                let name: String = rest.chars().take_while(|letter| letter.is_alphanumeric() || *letter == '_').collect();
                // `Sealed` is not reachable from outside its crate.
                if name == "Sealed" || TraitTable::LEFT_OUT.iter().any(|(left, _)| *left == name) {
                    continue;
                }
                let capability = if module == "lib" { name } else { format!("{module}::{name}") };
                let listed = self.rows.iter().any(|row| row.library == library && row.capability.split('<').next() == Some(&capability));
                if !listed {
                    missing.push(format!("{library}: {capability}"));
                }
            }
        }
        missing
    }

    /// The versions of the rows' crates in `lock` that no row names. The 0.2 line of `embedded-hal` is left out: the 1.0
    /// implementations reach its drivers through `embedded-hal-compat`.
    fn moved(&self, lock: &str) -> Vec<String> {
        let libraries: BTreeSet<&str> = self.rows.iter().map(|row| row.library).collect();
        let crates: BTreeSet<&str> = libraries.iter().filter_map(|library| library.split(' ').next()).collect();
        let locked: BTreeSet<String> = lock
            .split("[[package]]")
            .filter_map(|package| {
                let name = Repository::value(package, "name = \"")?;
                crates.contains(name).then(|| Some(format!("{name} {}", Repository::value(package, "version = \"")?)))?
            })
            .filter(|library| library != "embedded-hal 0.2.7")
            .collect();
        let named: BTreeSet<String> = libraries.iter().map(|library| library.to_string()).collect();
        locked.symmetric_difference(&named).cloned().collect()
    }

    /// The contract tests of the rows that `tests` does not define.
    fn untested(&self, tests: &str) -> BTreeSet<&'static str> {
        self.rows.iter().map(|row| row.contract_test).filter(|test| !tests.contains(&format!("fn {test}("))).collect()
    }
}

#[test]
fn every_trait_has_a_handle_and_a_contract_test() {
    let check = TableCheck { rows: TraitTable::rows() };
    let listed: BTreeSet<Held> =
        check.rows.iter().map(|row| Held { library: row.library, capability: row.capability, handle: row.handle }).collect();
    assert_eq!(listed, Holds::all(), "the table is what the generic calls build");
    let libraries: BTreeSet<&str> = check.rows.iter().map(|row| row.library).collect();
    let unlisted: Vec<String> = libraries.iter().flat_map(|library| check.unlisted(library, &Repository::sources(library))).collect();
    assert_eq!(unlisted, Vec::<String>::new(), "each trait of the locked sources has a row or a reason");
    let lock = std::fs::read_to_string(Repository::root().join("Cargo.lock")).expect("the lock");
    assert_eq!(check.moved(&lock), Vec::<String>::new(), "the rows name the locked versions");
    let tests = Repository::tests();
    assert_eq!(check.untested(&tests), BTreeSet::new(), "each row's contract test exists");

    // Each of the three holds fails on planted text.
    let added = [("digital".to_string(), "pub trait Toggle {\n}\n".to_string())];
    assert_eq!(check.unlisted("embedded-hal 1.0.0", &added), ["embedded-hal 1.0.0: digital::Toggle"]);
    let newer = lock.replace("name = \"embedded-can\"\nversion = \"0.4.1\"", "name = \"embedded-can\"\nversion = \"0.5.0\"");
    assert_eq!(check.moved(&newer), ["embedded-can 0.4.1", "embedded-can 0.5.0"]);
    let renamed = tests.replace("fn a_ten_bit_address_is_two_bytes(", "fn a_long_address(");
    assert_eq!(check.untested(&renamed), BTreeSet::from(["a_ten_bit_address_is_two_bytes"]));
}

/// The bound of each capability, on the simulated chip.
struct Capabilities;

impl Capabilities {
    /// Builds only for a chip with every blocking capability.
    fn blocking<C>()
    where
        C: ProvidesGpio + ProvidesI2c + ProvidesSpi + ProvidesUart + ProvidesCan + ProvidesPwm + ProvidesPowerPwm + ProvidesBreakInput,
        C: ProvidesAdc + ProvidesAdcSequence + ProvidesTriggeredAdc + ProvidesAdcStream + ProvidesDac + ProvidesTimer + ProvidesCapture,
        C: ProvidesEncoder + ProvidesWatchdog + ProvidesCalendar + ProvidesRandom + ProvidesInterrupts,
    {
    }

    /// Builds only for a chip with every async capability.
    fn awaited<C: ProvidesAsyncGpio + ProvidesAsyncI2c + ProvidesAsyncSpi + ProvidesAsyncUart + ProvidesAsyncAdc>() {}
}

#[test]
fn the_simulated_chip_has_every_capability() {
    Capabilities::blocking::<Simulated>();
    Capabilities::awaited::<Simulated>();
}
