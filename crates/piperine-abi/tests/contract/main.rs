//! The contract of the device ABI: the shipped constants and layouts hold their pinned values, the raw
//! views hold no public pointer, a shape built through the owned builder reads back through the raw
//! pointers, every shape-local rule of ABI §10 is enforced, array pins validate their count, and the
//! reading view reads each worked example's shape back as its builder was given it, and the `TEXT` leaf validates and
//! reads to its first zero. Each former target is a module
//! of this one.

mod array_pins;
mod contract;
mod convolution;
mod layout;
mod layouts;
mod shape;
mod specification_tables;
mod text_leaf;
mod validate;
mod view;
