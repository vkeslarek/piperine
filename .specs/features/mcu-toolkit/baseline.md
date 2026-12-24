# MCU toolkit: the base and its new crates (T1, 2026-12-24)

Base: `all-join` af54bd8f7. Toolchain: `rustc` 1.100.1. The lock grew from 311 to 439 packages; no version already locked
moved. Every version the design names resolved as recorded, with none replaced, and none asks for a Rust newer than the
toolchain (the highest is `esp-hal`'s own chain, 1.100). Every licence is permissive.

## The crates the design names

| Crate | Version | Licence | Minimum Rust |
| --- | --- | --- | --- |
| `critical-section` | 1.2.0 | MIT OR Apache-2.0 | not stated |
| `ds18b20` | 1.0.0 | MIT OR Apache-2.0 | not stated |
| `embassy-executor` | 0.10.0 | MIT OR Apache-2.0 | not stated |
| `embassy-time` | 0.5.2 | MIT OR Apache-2.0 | not stated |
| `embassy-time-driver` | 0.2.3 | MIT OR Apache-2.0 | not stated |
| `embedded-can` | 0.4.1 | MIT OR Apache-2.0 | not stated |
| `embedded-hal` | 0.2.7 | MIT OR Apache-2.0 | not stated |
| `embedded-hal-async` | 1.0.0 | MIT OR Apache-2.0 | 1.75 |
| `embedded-hal-bus` | 0.3.0 | MIT OR Apache-2.0 | 1.81 |
| `embedded-hal-compat` | 0.13.0 | MIT | not stated |
| `embedded-hal-nb` | 1.0.0 | MIT OR Apache-2.0 | 1.56 |
| `embedded-io` | 0.6.1 | MIT OR Apache-2.0 | not stated |
| `embedded-io` | 0.7.1 | MIT OR Apache-2.0 | 1.81 |
| `embedded-io-async` | 0.6.1 | MIT OR Apache-2.0 | not stated |
| `embedded-io-async` | 0.7.0 | MIT OR Apache-2.0 | 1.81 |
| `esp-hal` (behind `chip`) | 1.3.0 | MIT OR Apache-2.0 | 1.100.0 |
| `ina219` | 0.2.1 | MIT/Apache-2.0 | not stated |
| `nb` | 0.1.3 | MIT OR Apache-2.0 | not stated |
| `nb` | 1.1.0 | MIT OR Apache-2.0 | 1.60 |
| `one-wire-bus` | 1.0.0 | MIT OR Apache-2.0 | not stated |
| `pmsx003` | 1.0.0 | MIT | not stated |
| `sht4x` | 0.1.0 | MIT OR Apache-2.0 | not stated |
| `sht4x` | 0.2.0 | MIT OR Apache-2.0 | not stated |
| `w25q32jv` | 0.5.1 | MIT OR Apache-2.0 | not stated |

`sht4x` is locked twice: 0.2.0 is the driver of the design; 0.1.0 is the same driver before it moved to `embedded-hal`
1.0, so it knows 0.2 alone and is the driver LEG-01 asks for (`sht4x-01`), against the same target.

`embedded-hal` 1.0.0, `object` 0.39.1 and `rustc-demangle` 0.1.27 were already locked.

## What they bring to a host build

| Crate | Version | Licence | Minimum Rust |
| --- | --- | --- | --- |
| `az` | 1.3.0 | MIT/Apache-2.0 | 1.85.0 |
| `cordyceps` | 0.3.5 | MIT | 1.61.0 |
| `darling` | 0.20.11 | MIT | 1.56 |
| `darling_core` | 0.20.11 | MIT | 1.56 |
| `darling_macro` | 0.20.11 | MIT | 1.56 |
| `document-features` | 0.2.12 | MIT OR Apache-2.0 | 1.56 |
| `embassy-executor-macros` | 0.8.0 | MIT OR Apache-2.0 | not stated |
| `embassy-executor-timer-queue` | 0.1.0 | MIT OR Apache-2.0 | not stated |
| `embedded-storage` | 0.3.2 | MIT OR Apache-2.0 | 1.87 |
| `embedded-storage-async` | 0.4.2 | MIT OR Apache-2.0 | 1.87 |
| `fixed` | 1.31.0 | MIT/Apache-2.0 | 1.93 |
| `foldhash` | 0.2.0 | Zlib | 1.60 |
| `futures-core` | 0.3.34 | MIT OR Apache-2.0 | 1.36 |
| `ident_case` | 1.0.1 | MIT/Apache-2.0 | not stated |
| `litrs` | 1.1.0 | MIT OR Apache-2.0 | 1.56 |
| `sensirion-i2c` | 0.2.0 | BSD-3-Clause | not stated |
| `sensirion-i2c` | 0.4.0 | BSD-3-Clause | not stated |
| `void` | 1.0.2 | MIT | not stated |

`critical-section` is locked with no feature of its own: `std` is off in the graph. (With `chip`, `esp-hal` turns on
`restore-state-u32`, in the Xtensa build only.)

## What `esp-hal` brings, only with `chip`

`aligned` 0.4.3 (MIT OR Apache-2.0), `as-slice` 0.2.1 (MIT OR Apache-2.0), `bitfield` 0.19.5 (MIT OR Apache-2.0), `bitfield-macros` 0.19.5 (MIT OR Apache-2.0), `block-buffer` 0.12.3 (MIT OR Apache-2.0), `block-device-driver` 0.2.0 (MIT), `cmov` 0.5.4 (Apache-2.0 OR MIT), `cpubits` 0.1.1 (MIT OR Apache-2.0), `cpufeatures` 0.3.2 (MIT OR Apache-2.0), `crypto-common` 0.2.2 (MIT OR Apache-2.0), `ctutils` 0.4.9 (Apache-2.0 OR MIT), `darling` 0.21.3 (MIT), `darling` 0.24.1 (MIT), `darling_core` 0.21.3 (MIT), `darling_core` 0.24.1 (MIT), `darling_macro` 0.21.3 (MIT), `darling_macro` 0.24.1 (MIT), `delegate` 0.13.5 (MIT OR Apache-2.0), `digest` 0.11.3 (MIT OR Apache-2.0), `embassy-futures` 0.1.2 (MIT OR Apache-2.0), `embassy-net-driver` 0.2.0 (MIT OR Apache-2.0), `embassy-sync` 0.8.0 (MIT OR Apache-2.0), `embassy-sync` 0.9.0 (MIT OR Apache-2.0), `enumset` 1.1.15 (MIT/Apache-2.0), `enumset_derive` 0.15.1 (MIT/Apache-2.0), `esp-config` 0.9.0 (MIT OR Apache-2.0), `esp-hal-procmacros` 0.24.0 (MIT OR Apache-2.0), `esp-metadata-generated` 0.7.0 (MIT OR Apache-2.0), `esp-riscv-rt` 0.16.0 (MIT OR Apache-2.0), `esp-rom-sys` 0.1.6 (MIT OR Apache-2.0), `esp-sync` 0.4.0 (MIT OR Apache-2.0), `esp32` 0.43.0 (MIT OR Apache-2.0), `esp32c2` 0.32.0 (MIT OR Apache-2.0), `esp32c3` 0.35.0 (MIT OR Apache-2.0), `esp32c5` 0.5.0 (MIT OR Apache-2.0), `esp32c6` 0.26.0 (MIT OR Apache-2.0), `esp32c61` 0.6.0 (MIT OR Apache-2.0), `esp32h2` 0.22.0 (MIT OR Apache-2.0), `esp32h4` 0.1.0 (MIT OR Apache-2.0), `esp32p4` 0.5.0 (MIT OR Apache-2.0), `esp32s2` 0.34.0 (MIT OR Apache-2.0), `esp32s3` 0.38.0 (MIT OR Apache-2.0), `esp32s31` 0.4.0 (MIT OR Apache-2.0), `fugit` 0.5.0 (MIT OR Apache-2.0), `futures-sink` 0.3.34 (MIT OR Apache-2.0), `gcd` 2.3.0 (MIT/Apache-2.0), `ghash` 0.6.0 (Apache-2.0 OR MIT), `hash32` 0.3.1 (MIT OR Apache-2.0), `heapless` 0.9.4 (MIT OR Apache-2.0), `hybrid-array` 0.4.16 (MIT OR Apache-2.0), `instability` 0.3.14 (MIT), `mutex-traits` 1.0.1 (MIT OR Apache-2.0), `polyval` 0.7.3 (Apache-2.0 OR MIT), `proc-macro-crate` 3.5.0 (MIT OR Apache-2.0), `riscv` 0.15.0 (ISC), `riscv-macros` 0.3.0 (MIT OR Apache-2.0), `riscv-pac` 0.2.0 (ISC), `riscv-rt` 0.16.0 (ISC), `riscv-rt-macros` 0.6.1 (MIT OR Apache-2.0), `riscv-target-parser` 0.1.3 (ISC), `ryu` 1.0.23 (Apache-2.0 OR BSL-1.0), `sdio` 0.5.4 (MIT OR Apache-2.0), `serde_yaml` 0.9.34+deprecated (MIT OR Apache-2.0), `sha1` 0.11.0 (MIT OR Apache-2.0), `sha2` 0.11.3 (MIT OR Apache-2.0), `somni-expr` 0.3.2 (MIT OR Apache-2.0), `somni-parser` 0.3.1 (MIT OR Apache-2.0), `somni-template` 0.3.2 (MIT OR Apache-2.0), `static_cell` 2.1.1 (MIT OR Apache-2.0), `strum` 0.27.2 (MIT), `strum_macros` 0.27.2 (MIT), `syn` 3.0.10 (MIT OR Apache-2.0), `termcolor` 1.4.1 (Unlicense OR MIT), `toml_edit` 0.25.13+spec-1.1.0 (MIT OR Apache-2.0), `universal-hash` 0.6.1 (MIT OR Apache-2.0), `unsafe-libyaml` 0.2.11 (MIT), `vcell` 0.1.3 (MIT OR Apache-2.0), `xarxa-driver` 0.2.0 (0BSD), `xtensa-lx` 0.13.0 (MIT OR Apache-2.0), `xtensa-lx-rt` 0.24.0 (MIT OR Apache-2.0), `xtensa-lx-rt-proc-macros` 0.5.0 (MIT OR Apache-2.0)

## Not added, for the coordinator

A binary of the ESP32 needs a panic handler and the application descriptor, which `esp-hal`'s project template takes from
`esp-backtrace` and `esp-bootloader-esp-idf`. The design names neither, so neither is here: the chip binaries of T59 and
T60 are written with `esp-hal` alone and say so.
