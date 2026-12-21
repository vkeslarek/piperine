//! The generic MCU of Piperine: a firmware written in Rust against `embedded-hal` 1.0 runs inside a transient,
//! its time following the simulated time (feature `mcu-cosim`).
//!
//! With `default-features = false` the crate is `no_std` and holds only `analog`, the two traits a firmware for a
//! real chip shares with the simulator. The feature `simulator` (on by default) adds everything that runs the
//! firmware inside Piperine and links `piperine-abi`, as generated device code does.
//!
//! Module map: `analog` (the analog traits, always built); `tick` (firmware time in ticks of the resolution);
//! `link` (the firmware thread, run between a `Resume` and its `Yield`); `clock` (the firmware time, its effects
//! and its waits); `mcu` (`Mcu`, which hands out the pins and channels); `digital` (the digital pins over
//! `embedded-hal`); `channels` (the ADC, DAC and PWM handles); `serial` (serial lines and
//! delays); `pwm` (the edges of a PWM wave, given in windows); `shape` (`McuShape`, the device shape of the core and the
//! positions its code uses); `firmware` (the trait `Firmware` and `McuLibraries`, the library each firmware type exports); `device` (`McuDevice`, the core as a device of the
//! ABI: create, start, stop); `reaction` (`CoreRun`, one transient of the core and what its reaction does);
//! `scripted` (tests only: the solver's side scripted by hand); `embedded_hal` (the re-exported
//! HAL traits); `piperine_abi` (the re-exported device ABI, with `simulator`).
//!
//! Data path: a firmware → `Mcu` and its handles (`OutputPin`, `InputPin`, `FlexPin`, `PwmPin`, `AdcChannel`,
//! `DacChannel`, `Serial`, `McuDelay`), or `AnalogInput` and `AnalogOutput` → the channels of a chip or of the simulator. In the simulator the firmware's time counts
//! `Tick`s of the session's `TickLength`; the firmware runs on its own thread, its `FirmwareClock` buffers its
//! outputs, and its `FirmwareLink` hands the device a `Yield` of `Effect`s for each `Resume`; a
//! `PwmGenerator` turns a PWM effect into `PwmEdge`s. A `McuDevice` reads its `RunInputs`, and its `CoreRun`
//! resumes the firmware and commits the effects through the ports and sites of `McuShape`.

#![cfg_attr(not(feature = "std"), no_std)]
#![deny(missing_docs)]

pub mod analog;
#[cfg(feature = "simulator")]
pub mod channels;
#[cfg(feature = "simulator")]
pub mod clock;
#[cfg(feature = "simulator")]
pub mod device;
#[cfg(feature = "simulator")]
pub mod digital;
#[cfg(feature = "simulator")]
pub mod firmware;
#[cfg(feature = "simulator")]
pub mod link;
#[cfg(feature = "simulator")]
pub mod mcu;
#[cfg(feature = "simulator")]
pub mod pwm;
#[cfg(feature = "simulator")]
pub mod reaction;
#[cfg(test)]
mod scripted;
#[cfg(feature = "simulator")]
pub mod serial;
#[cfg(feature = "simulator")]
pub mod shape;
#[cfg(feature = "simulator")]
pub mod tick;

/// `embedded-hal` 1.0, the version the handles implement: a firmware names its traits through this path and so
/// builds against the same version for the simulator and for a chip.
pub use embedded_hal;

/// The device ABI the simulator speaks: the firmware's `piperine_abi_1` export returns its `raw::RawLibrary`, so a
/// firmware crate names it through this path and depends on this crate alone.
#[cfg(feature = "simulator")]
pub use piperine_abi;
