// firmware/src/control.rs -- a conta da malha, sem hardware: testável com `cargo test` no host.
/// Um PI inteiro sobre o código do ADC.
pub struct VoltageLoop {
    target: u16,
    maximum: i32,
    integral: i32,
}

impl VoltageLoop {
    const PROPORTIONAL: i32 = 6;
    const INTEGRAL: i32 = 1;
    const SHIFT: u32 = 4;

    pub fn new(target: u16, period_counts: u32) -> Self {
        VoltageLoop { target, maximum: (period_counts * 9 / 10) as i32, integral: 0 }
    }

    /// O duty do próximo período, em contagens do timer.
    pub fn step(&mut self, code: u16) -> u16 {
        let error = i32::from(self.target) - i32::from(code);
        let bound = self.maximum << Self::SHIFT;
        self.integral = (self.integral + error).clamp(-bound, bound);
        let duty = (Self::PROPORTIONAL * error + Self::INTEGRAL * self.integral) >> Self::SHIFT;
        duty.clamp(0, self.maximum) as u16
    }
}
