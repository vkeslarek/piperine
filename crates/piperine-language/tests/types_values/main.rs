//! The type checker (`Types::check`) over value expressions and their numbers: literals, operators and the method catalogue, the integer and float widths, the operator traits, places and copies, and the explicit model of unknowns. Each former target is a module of this one.


mod calls;
mod casts;
mod diagnostics;
mod expected_types;
mod explicit;
mod integers;
mod number_widths;
mod options;
mod operators;
mod records;
mod streams;
mod try_operator;
mod value_semantics;
mod values;
mod visibility;
