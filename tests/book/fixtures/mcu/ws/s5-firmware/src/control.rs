//! The arithmetic of the loop: no chip in it, so a plain test reaches it.

/// The controller of the supply in whole numbers: the error in codes of the converter, the duty as a fraction of
/// the period times `1 << SHIFT`.
pub struct Pid {
    /// The code to hold.
    target: i32,
    /// The counts of a whole period.
    full: i32,
    /// The integral term.
    sum: i32,
    /// The code of the sample before.
    last: i32,
    /// The switching periods between two samples.
    periods: i32,
}

impl Pid {
    /// Duty per code of error.
    const KP: i32 = 3788;
    /// Duty per code of error, added at every switching period.
    const KI: i32 = 313;
    /// Duty per code that the output rose in one switching period.
    const KD: i32 = 27283;
    /// The binary point of the duty and of the three gains.
    const SHIFT: u32 = 24;
    /// The largest duty: nine tenths.
    const TOP: i32 = 9 * (1 << Pid::SHIFT) / 10;

    /// A loop that holds `target`, sampled once in `periods` switching periods, on a timer of `full` counts.
    pub fn new(target: u16, full: u16, periods: u8) -> Pid {
        Pid { target: i32::from(target), full: i32::from(full), sum: 0, last: 0, periods: i32::from(periods) }
    }

    /// Changes the code to hold.
    pub fn aim(&mut self, target: u16) {
        self.target = i32::from(target);
    }

    /// The duty that follows the sample `code`, in counts of the timer.
    pub fn step(&mut self, code: u16) -> u16 {
        let code = i32::from(code);
        let error = self.target - code;
        self.sum = (self.sum + Pid::KI * self.periods * error).clamp(0, Pid::TOP);
        let duty = (Pid::KP * error + self.sum - Pid::KD / self.periods * (code - self.last)).clamp(0, Pid::TOP);
        self.last = code;
        ((i64::from(duty) * i64::from(self.full)) >> Pid::SHIFT) as u16
    }
}
