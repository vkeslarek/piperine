//! The arithmetic of the loop in floating point, to compare with the whole numbers.

/// The controller of the supply as chapter 18 wrote it, on volts and a duty from 0 to 1.
pub struct Pid {
    /// The code to hold.
    target: f64,
    /// The counts of a whole period.
    full: f64,
    /// The integral term.
    sum: f64,
    /// The code of the sample before.
    last: f64,
}

impl Pid {
    /// The volts of the output that one code stands for: the divider halves it.
    const VOLTS: f64 = 2.0 * 3.3 / 4095.0;

    /// A loop that holds `target` on a timer of `full` counts.
    pub fn new(target: u16, full: u16, _periods: u8) -> Pid {
        Pid { target: f64::from(target), full: f64::from(full), sum: 0.0, last: 0.0 }
    }

    /// The duty that follows the sample `code`, in counts of the timer.
    pub fn step(&mut self, code: u16) -> u16 {
        let code = f64::from(code);
        let error = (self.target - code) * Pid::VOLTS;
        self.sum = (self.sum + 11.58e-3 * error).clamp(0.0, 0.9);
        let duty = (0.1401 * error + self.sum - 1.009 * (code - self.last) * Pid::VOLTS).clamp(0.0, 0.9);
        self.last = code;
        (duty * self.full) as u16
    }
}
