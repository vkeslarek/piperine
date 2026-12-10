//! What the two backends share: `BodyPlan` is one type, the shape a plan gives a body is the shape the interpreter serves, and `PlanNetlist::circuit` binds each instance to the module of its body, and a fused domain to its unit. Each former target is a module of this one.

mod shared;
mod fusion_candidates;
mod fusion_grouping;
mod fusion_mode;
mod fusion_netlist;
mod fusion_order;
mod fusion_plan;
mod fusion_source;
mod fusion_state;
mod fusion_unit;
