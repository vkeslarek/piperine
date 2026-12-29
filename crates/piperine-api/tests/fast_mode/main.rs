//! The fast transient and the pins of the normal one, on three circuits of a few lines: a buck stage with a switch, a
//! diode with a junction capacitance and a PWM in logic; a ring of five MOS1 inverters; an LC tank of 1 MHz. The pins
//! hold a run that gives no fast step to its exact steps, rejections, table and records; a fast run is held to the means,
//! instants, frequency and amplitude of the normal one, says what it did not check, and is refused where no fast run is.

mod circuit;
mod fast;
mod pins;
mod report;
