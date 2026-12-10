//! Scope: the buck converter held to its accuracy against a fine reference (the first 100 us of `examples/buck`'s
//! `startup` run at two step caps), and its analog power stage timed against ngspice. On demand (`test = false`):
//! both simulate the buck, so they run by name with the buck stage (`examples/buck/README.md`).

mod buck_accuracy;
mod power_stage_bench;
