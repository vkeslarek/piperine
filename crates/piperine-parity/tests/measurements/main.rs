//! The measurements of this crate, run by name and no part of a gate (`cargo test -p piperine-parity --test
//! measurements`): every cell of every SPICE matrix (`full_matrices`) and the counts of the analog solve on three decks
//! (`iteration_bench`), and the slow cases of the coupled lines (`coupled_lines`).

mod coupled_lines;
mod full_matrices;
mod iteration_bench;
