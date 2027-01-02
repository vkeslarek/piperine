//! The arithmetic of the loop, with no hardware.

/// A PI controller in integers, over the code of the ADC.
pub struct VoltageLoop {
    /// The code to hold.
    target: u16,
    /// The largest duty, in counts.
    maximum: i32,
    /// The sum of the errors, bounded.
    integral: i32,
}

impl VoltageLoop {
    /// The gain of the error, over `1 << SHIFT`. The gains are low: the stage's inductor and capacitor resonate near
    /// 5 kHz with little damping, and the loop has to cross well below that.
    const PROPORTIONAL: i32 = 8;
    /// The gain of the sum of the errors, over `1 << SHIFT`.
    const INTEGRAL: i32 = 1;
    /// The binary point of the gains.
    const SHIFT: u32 = 9;

    /// A loop to `target`, its duty at most nine tenths of a period of `period_counts`.
    pub fn new(target: u16, period_counts: u32) -> VoltageLoop {
        VoltageLoop { target, maximum: (period_counts * 9 / 10) as i32, integral: 0 }
    }

    /// The duty of the next period, in counts of the timer.
    pub fn step(&mut self, code: u16) -> u16 {
        let error = i32::from(self.target) - i32::from(code);
        let bound = self.maximum << VoltageLoop::SHIFT;
        self.integral = (self.integral + error).clamp(-bound, bound);
        let duty = (VoltageLoop::PROPORTIONAL * error + VoltageLoop::INTEGRAL * self.integral) >> VoltageLoop::SHIFT;
        duty.clamp(0, self.maximum) as u16
    }
}
