//! Numerical machinery, circuit-agnostic: sparse linear systems (`linear.rs`,
//! `faer.rs`), solution history (`circular_array.rs`), initial values
//! (`iv.rs`), scalar types (`num.rs`).

pub mod circular_array;
mod defined;
pub mod faer;
pub mod initial_value;
mod kept_factors;
mod minimum_degree;
pub mod linear;
pub mod number;
pub mod singular;
mod threshold_factorization;
pub mod integration;
pub mod newton_raphson;
