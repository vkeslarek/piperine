//! `PlanNetlist::circuit` binds a fused domain to its unit, the fusion plan, order, grouping and state of a design, and the names a value-input instance keeps; a child of a body is found by name; an external instance is never fused and is given every param it lists; a chain of a hundred thousand definitions is planned and ordered without recursion. Each former target is a module of this one.

mod fusion_candidates;
mod fusion_chain;
mod fusion_grouping;
mod fusion_mode;
mod fusion_names;
mod fusion_netlist;
mod fusion_order;
mod fusion_plan;
mod fusion_source;
mod fusion_state;
mod fusion_unit;
mod child_index;
mod external;
