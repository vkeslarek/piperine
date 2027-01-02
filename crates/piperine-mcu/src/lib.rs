//! The simulated chip: a firmware generic over `piperine-embedded` runs inside a transient, its time following the
//! simulated time.
//!
//! The firmware runs on a thread of its own, in lockstep with the solver, on `Simulated`, which implements `Chip` and
//! every capability. Each hardware function is a `Peripheral` on the firmware's side of the link; the core device of the
//! ABI commits the bytes the peripherals give it and knows none of them.
//!
//! Module map: `tick` (firmware time in ticks of the resolution); `link` (the firmware thread, run between a `Resume` and
//! its `Yield`, and what the two carry); `link_messages` (the same as bytes, for a firmware in a process of its own);
//! `isolated_link` (that process); `firmware_copy` (the copy of the library each start of the firmware runs in) and
//! `copy_bridge` (the link to it); `clock` (`FirmwareClock`: the firmware time and its one wait); `peripheral` (the trait
//! `Peripheral` and the bus it drives); `peripherals` (one module per hardware function); `simulated` (`Simulated`, what a
//! firmware is given, and what it has claimed); `drivers` (its capabilities, one module per peripheral); `interrupts`,
//! `critical_section` and `executor` (handlers, their mask, and futures); `firmware` (`SimulatedFirmware` and the library
//! each one exports); `sketch` (a firmware as a `setup` and a loop); `serial` (`Console`, lines as records); `shape`
//! (`McuShape`, the device shape of the core); `device` (`McuDevice`, the core as a device of the ABI); `reaction`
//! (`CoreRun`, one transient of the core); `reset` (a restart of the firmware); `description_check` (the chip in MSL
//! against the firmware's description); `limits` and `firmware_heap` (what the firmware takes of the chip's memory);
//! `command` (the program `piperine-mcu`); `scripted` (tests only: the solver's side scripted by hand).
//! Re-exported crates: `piperine_abi`, which a library's export names, and `piperine_embedded`.
//!
//! Data path: a firmware → a driver of `Simulated` → its peripheral, which reads and drives the pads through a
//! `PeripheralBus` → `Commit`s kept by the `FirmwareClock` → at a wait, a `Yield` over `FirmwareLink` to `CoreRun`, which
//! commits them on the ports of the bundle McuIo and answers at the next wake with a `Resume`.

#![deny(missing_docs)]

pub mod clock;
pub mod command;
pub mod copy_bridge;
pub mod critical_section;
pub mod description_check;
pub mod device;
pub mod drivers;
pub mod executor;
pub mod firmware;
pub mod firmware_copy;
pub mod firmware_heap;
pub mod interrupts;
pub mod isolated_link;
pub mod limits;
pub mod link;
pub mod link_messages;
pub mod peripheral;
pub mod peripherals;
pub mod reaction;
pub mod reset;
#[cfg(test)]
mod scripted;
pub mod serial;
pub mod shape;
pub mod simulated;
pub mod sketch;
pub mod tick;

/// The device ABI, whose `RawLibrary` a firmware library's export returns.
pub use piperine_abi;
/// The capabilities a firmware is written against.
pub use piperine_embedded;
