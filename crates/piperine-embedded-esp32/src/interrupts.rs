//! The interrupts of the two instants of a power PWM's period. `esp-hal` exposes none of the MCPWM's, so this sets the
//! unit's registers itself. Untested: nothing here has compiled it.
//!
//! Every other source is a panic of the firmware: a handler that is never called would be a silent loss.

use core::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use esp_hal::interrupt::{self, InterruptHandler, Priority};
use esp_hal::peripherals::{Interrupt, MCPWM0, MCPWM1};
use piperine_embedded::description::TimerId;
use piperine_embedded::interrupt::{InterruptSource, InterruptTable};
use piperine_embedded::power_pwm::{Alignment, PwmEvent, TriggerSource};

use crate::description::ESP32_WROOM_32E;

/// The handlers of the period's start, by power timer.
static AT_START: [AtomicPtr<()>; 2] = [AtomicPtr::new(core::ptr::null_mut()), AtomicPtr::new(core::ptr::null_mut())];
/// The handlers of the period's centre, by power timer.
static AT_CENTRE: [AtomicPtr<()>; 2] = [AtomicPtr::new(core::ptr::null_mut()), AtomicPtr::new(core::ptr::null_mut())];
/// Whether each power timer counts up and down.
static CENTRED: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];

/// A value of the counter at which the timer raises an interrupt.
#[derive(Clone, Copy)]
enum CounterPoint {
    /// Zero.
    Zero,
    /// The period register.
    Peak,
}

/// The table of handlers of the chip.
pub struct Esp32Interrupts;

impl Esp32Interrupts {
    /// Records how `timer` counts, which says where its instants fall.
    pub(crate) fn counts(timer: TimerId, alignment: Alignment) {
        CENTRED[usize::from(timer.index().min(1))].store(alignment == Alignment::Centre, Ordering::Release);
    }

    /// The unit and the instant of `source`.
    fn instant(source: InterruptSource) -> (usize, PwmEvent) {
        let InterruptSource::Pwm(trigger) = source else {
            panic!("the ESP32 half raises the interrupts of a power PWM's period alone, not {source:?}");
        };
        (usize::from(trigger.timer().index().min(1)), trigger.event())
    }

    /// Where the counter of `unit` stands at `event`: a centred period starts at the peak and its centre is at zero.
    fn point(unit: usize, event: PwmEvent) -> CounterPoint {
        match (CENTRED[unit].load(Ordering::Acquire), event) {
            (true, PwmEvent::PeriodCentre) | (false, PwmEvent::PeriodStart) => CounterPoint::Zero,
            (true, PwmEvent::PeriodStart) => CounterPoint::Peak,
            _ => panic!("the ESP32 half raises no interrupt at {event:?} of this timer"),
        }
    }

    /// The handler slot of `event` of `unit`.
    fn slot(unit: usize, event: PwmEvent) -> &'static AtomicPtr<()> {
        match event {
            PwmEvent::PeriodStart => &AT_START[unit],
            _ => &AT_CENTRE[unit],
        }
    }

    /// Lets the unit raise, or not, the interrupt at `point`, and drops one that waits.
    fn listen(unit: usize, point: CounterPoint, on: bool) {
        let registers = if unit == 0 { MCPWM0::regs() } else { MCPWM1::regs() };
        registers.int_clr().write(|w| match point {
            CounterPoint::Zero => w.timer0_tez().bit(true),
            CounterPoint::Peak => w.timer0_tep().bit(true),
        });
        registers.int_ena().modify(|_, w| match point {
            CounterPoint::Zero => w.timer0_tez().bit(on),
            CounterPoint::Peak => w.timer0_tep().bit(on),
        });
    }

    /// The vector of MCPWM0.
    extern "C" fn unit_zero() {
        Esp32Interrupts::serve(0);
    }

    /// The vector of MCPWM1.
    extern "C" fn unit_one() {
        Esp32Interrupts::serve(1);
    }

    /// Calls the handler of each instant of `unit` that is pending.
    fn serve(unit: usize) {
        let registers = if unit == 0 { MCPWM0::regs() } else { MCPWM1::regs() };
        let status = registers.int_st().read();
        let pending = [(CounterPoint::Zero, status.timer0_tez().bit_is_set()), (CounterPoint::Peak, status.timer0_tep().bit_is_set())];
        for (point, _) in pending.into_iter().filter(|(_, is_pending)| *is_pending) {
            registers.int_clr().write(|w| match point {
                CounterPoint::Zero => w.timer0_tez().bit(true),
                CounterPoint::Peak => w.timer0_tep().bit(true),
            });
            let centred = CENTRED[unit].load(Ordering::Acquire);
            let event = match (point, centred) {
                (CounterPoint::Zero, true) => PwmEvent::PeriodCentre,
                _ => PwmEvent::PeriodStart,
            };
            let handler = Esp32Interrupts::slot(unit, event).load(Ordering::Acquire);
            assert!(!handler.is_null(), "the interrupt of {event:?} of power timer {unit} is enabled and has no handler");
            // SAFETY: a slot holds null or what `on` stored, a `fn(InterruptSource)`.
            let handler = unsafe { core::mem::transmute::<*mut (), fn(InterruptSource)>(handler) };
            handler(InterruptSource::Pwm(TriggerSource::of(ESP32_WROOM_32E.power_timer(unit as u8), event)));
        }
    }
}

impl InterruptTable for Esp32Interrupts {
    fn on(&mut self, source: InterruptSource, handler: fn(InterruptSource)) {
        let (unit, event) = Esp32Interrupts::instant(source);
        // An instant the timer cannot raise is refused here, not when nothing comes.
        Esp32Interrupts::point(unit, event);
        Esp32Interrupts::slot(unit, event).store(handler as *mut (), Ordering::Release);
    }

    fn enable(&mut self, source: InterruptSource) {
        let (unit, event) = Esp32Interrupts::instant(source);
        Esp32Interrupts::listen(unit, Esp32Interrupts::point(unit, event), true);
        let (vector, entry): (Interrupt, extern "C" fn()) =
            if unit == 0 { (Interrupt::MCPWM0, Esp32Interrupts::unit_zero) } else { (Interrupt::MCPWM1, Esp32Interrupts::unit_one) };
        interrupt::bind_handler(vector, InterruptHandler::new(entry, Priority::Priority1));
    }

    fn disable(&mut self, source: InterruptSource) {
        let (unit, event) = Esp32Interrupts::instant(source);
        Esp32Interrupts::listen(unit, Esp32Interrupts::point(unit, event), false);
    }
}
