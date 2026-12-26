//! The transient run of the solver on devices and scripted sides: restarts and reentry, truncation error,
//! checkpoint and restore, landing on boundaries, jumps and crossings, the stepper fold, the step observer
//! and its statistics, the normative failure rules, limiting, settled values, the settle subscriber,
//! mixed-signal sources, convolution terms, the operating point, temperature, the environment, array windows, the device
//! lifecycle, the cancel flag, a run that lives between two calls and what a host does to it, last-accepted terms, the rate
//! of a term a reaction reads, the order of accuracy on a nonlinear charge and the device library against analytic values.
//! Each former target is a module of this one.

mod array_windows;
mod cancel;
mod checkpoint_restore;
mod convolution;
mod crossing_rules;
mod digital_settle_subscriber;
mod environment;
mod failure_rules;
mod gradients;
mod helper_devices;
mod host_crossing;
mod jump_retake;
mod jump_step;
mod last_accepted;
mod landing_rule;
mod last_instant;
mod lifecycle;
mod limiting_report;
mod live;
mod mixed_signal;
mod node_force;
mod operating_point;
mod order_of_accuracy;
mod settled_value;
mod sink_interest;
mod step_observer;
mod step_statistics;
mod step_fold;
mod temperature;
mod term_rates;
mod transient_reentry;
mod truncation;
