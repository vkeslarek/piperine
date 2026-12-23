//! Scope: commits to an element a run-time index chooses.

use piperine_language_fixtures::elaboration::SourceElaboration;

/// The source of a module with a memory of four bytes, `definitions` in its body and `reaction` in a rising-edge reaction.
struct Memory;

impl Memory {
    fn source(definitions: &str, reaction: &str) -> String {
        format!("module Top(in clk: Bit, in addr: Bit<u8>, in x: Bit<u8>) {{ signal mem: [Bit<u8>; 4] = [0; 4]; {definitions} }}\ndigital for Top {{ on clk.rise() {{ {reaction} }} }}\n")
    }
}

#[test]
fn elab02_ac2_memory_address_usize_7_written_address_signal() {
    SourceElaboration::ir(&Memory::source("", "mem[addr as usize] <- 7;"), "Top");
}

#[test]
fn elab02_ac3_index_dispatched_commit_read_out_range_run() {
    // an index out of range is a fault of the run (`E0105`), a literal one included, so the design elaborates
    for reaction in ["mem[7] <- 7;", "mem[addr as usize] <- mem[7];"] {
        SourceElaboration::ir(&Memory::source("", reaction), "Top");
    }
}

#[test]
fn elab02_ac4_guarded_commit_d_0_outputs_0_accumulator() {
    let source = "module Sum<const D: usize>(in clk: Bit, in acc: Bit<u8>) { signal ys: [Bit<u8>; D] = [0; D]; }\n\
        digital<D> for Sum<D> { on clk.rise() { if D > 0 { ys[0] <- acc; } } }\n\
        module Top(in clk: Bit, in acc: Bit<u8>) { let s = Sum::<0>(clk, acc); }\n";
    SourceElaboration::ir(source, "Top");
}

#[test]
fn elab02_ac5_commit_s_selector_not_const_drive_checks() {
    // a commit through a run-time index counts as a commit of every element, so a definition of one is a second drive
    let found = SourceElaboration::run(&Memory::source("mem[0] = x;", "mem[addr as usize] <- 1;"), "Top").expect_err("two drivers of `mem[0]`");
    assert_eq!(SourceElaboration::codes(&found), ["E0221"]);
}
