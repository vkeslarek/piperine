//! The units and small types every configuration is written with, and the configuration of a plain PWM channel. All are
//! real units: no register value has a place here.

/// A frequency, a whole number of hertz.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Hertz(pub u32);

impl Hertz {
    /// `count` kHz. More than `u32::MAX` Hz stops the build of a constant, and panics at run time.
    pub const fn kilo(count: u32) -> Hertz {
        Hertz::times(count, 1_000)
    }

    /// `count` MHz. More than `u32::MAX` Hz stops the build of a constant, and panics at run time.
    pub const fn mega(count: u32) -> Hertz {
        Hertz::times(count, 1_000_000)
    }

    /// `count` times `unit` hertz.
    const fn times(count: u32, unit: u32) -> Hertz {
        match count.checked_mul(unit) {
            Some(hertz) => Hertz(hertz),
            None => panic!("the frequency is over 4294967295 Hz"),
        }
    }
}

/// A span of time, a whole number of nanoseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Duration {
    /// The nanoseconds.
    pub nanoseconds: u64,
}

impl Duration {
    /// `count` ns.
    pub const fn nanoseconds(count: u64) -> Duration {
        Duration { nanoseconds: count }
    }

    /// `count` µs. A span over `u64::MAX` ns stops the build of a constant, and panics at run time.
    pub const fn microseconds(count: u64) -> Duration {
        Duration::times(count, 1_000)
    }

    /// `count` ms. A span over `u64::MAX` ns stops the build of a constant, and panics at run time.
    pub const fn milliseconds(count: u64) -> Duration {
        Duration::times(count, 1_000_000)
    }

    /// `count` times `unit` nanoseconds.
    const fn times(count: u64, unit: u64) -> Duration {
        match count.checked_mul(unit) {
            Some(nanoseconds) => Duration { nanoseconds },
            None => panic!("the time is over 18446744073709551615 ns"),
        }
    }
}

/// The level of a digital pin.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Level {
    /// Low.
    #[default]
    Low,
    /// High.
    High,
}

/// The pull of a pin.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Pull {
    /// No pull.
    #[default]
    None,
    /// A resistance to the supply.
    Up,
    /// A resistance to the ground.
    Down,
}

/// An edge of a digital pin.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Edge {
    /// Low to high.
    #[default]
    Rising,
    /// High to low.
    Falling,
    /// Either.
    Any,
}

/// The configuration of a plain PWM channel: 1 kHz unless told otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PwmConfig {
    /// The frequency of the channel's timer.
    pub frequency: Hertz,
}

impl Default for PwmConfig {
    fn default() -> PwmConfig {
        PwmConfig { frequency: Hertz::kilo(1) }
    }
}

impl PwmConfig {
    /// This configuration at `frequency`.
    pub const fn with_frequency(mut self, frequency: Hertz) -> PwmConfig {
        self.frequency = frequency;
        self
    }
}
