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

#[test]
fn an_element_of_an_empty_array_in_a_loop_is_no_refusal() {
    // §1 rule 11: a panic is a failure of the evaluation that reaches it, and a loop of no trip reaches nothing; `zi_nd` with
    // `den: []` (§22.2.12 rule 2) writes and reads its history so
    for body in [
        "for k in 0..D { ys[k] <- acc; }",
        "for k in 1..D { ys[k] <- ys[k - 1]; }",
        "let sum = 0u8; for k in 0..D { sum += ys[k]; } last <- sum;",
        "for k in 0..D { last <- ys[k].prev(); }",
        "if D > 0 { last <- ys[0]; }",
    ] {
        let source = format!(
            "module Sum<const D: usize>(in clk: Bit, in acc: Bit<u8>) {{ signal ys: [Bit<u8>; D] = [0; D]; signal last: Bit<u8> = 0; }}\n\
             digital<D> for Sum<D> {{ on clk.rise() {{ {body} }} }}\n\
             module Top(in clk: Bit, in acc: Bit<u8>) {{ let s = Sum::<0>(clk, acc); let t = Sum::<2>(clk, acc); }}\n"
        );
        SourceElaboration::ir(&source, "Top");
    }
    SourceElaboration::ir("module Top() { let y = zi_nd::<2, 0>(2.0, 1u) { num: [0.5, 0.5], den: [] }; }\n", "Top");
}
