//! The plan of the digital crate: the discrete half of bind (one writer per net, equal layouts, the
//! pins), the levelized order of the discrete functions, array nets, and the table of a fused unit. Each former target is a module
//! of this one.

mod array_nets;
mod bind;
mod dag;
mod fused;
mod net_index;
