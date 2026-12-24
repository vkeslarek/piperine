//! The sample of the output voltage: the handler of the mid-period interrupt converts, and the loop takes the code.
//!
//! A handler is a plain `fn`, and the converter's type is the chip's, so no `static` can hold the driver: one holds its
//! address, and the handler is the instance of `Sampler::convert` for that type. That is the one `unsafe` of the firmware.
//!
//! The sample is late by the interrupt's latency. It opens when the handler has been entered and has asked for it, not at
//! the centre of the period, so it is nearer a switching edge, by an amount that moves with what the latency was. A chip
//! whose timer starts its converter in hardware has no such delay: a firmware for it takes `ProvidesTriggeredAdc` and
//! `PowerPwm::trigger`, and needs none of this file.

use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU16, AtomicU32, Ordering};

use piperine_embedded::adc::OneShot;
use piperine_embedded::interrupt::{InterruptSource, InterruptTable};
use piperine_embedded::ProvidesInterrupts;

/// The converter the handler reads.
static CONVERTER: AtomicPtr<()> = AtomicPtr::new(core::ptr::null_mut());
/// The last code converted.
static CODE: AtomicU16 = AtomicU16::new(0);
/// Whether `CODE` waits to be taken.
static FRESH: AtomicBool = AtomicBool::new(false);
/// The interrupts served, one per period while the handler keeps up.
static PERIODS: AtomicU32 = AtomicU32::new(0);

/// The conversions of the loop.
pub(crate) struct Sampler;

impl Sampler {
    /// Converts `converter` at each interrupt of `source`.
    ///
    /// # Safety
    ///
    /// `converter` stays where it is, and nothing but the handler touches it, for as long as `source` is enabled.
    pub(crate) unsafe fn start<C: ProvidesInterrupts, A: OneShot>(chip: &mut C, source: InterruptSource, converter: &mut A) {
        FRESH.store(false, Ordering::Release);
        PERIODS.store(0, Ordering::Release);
        CONVERTER.store(core::ptr::from_mut(converter).cast(), Ordering::Release);
        chip.interrupts().on(source, Sampler::convert::<A>);
        chip.interrupts().enable(source);
    }

    /// The handler: converts, unless the loop has not taken the last code, so that a conversion longer than a period still
    /// leaves the loop its time.
    fn convert<A: OneShot>(_source: InterruptSource) {
        PERIODS.fetch_add(1, Ordering::AcqRel);
        if FRESH.load(Ordering::Acquire) {
            return;
        }
        // SAFETY: `start` stored the address of an `A` with the handler of that `A`, and its caller keeps it there and
        // leaves it alone. A handler does not interrupt itself.
        let converter = unsafe { &mut *CONVERTER.load(Ordering::Acquire).cast::<A>() };
        CODE.store(converter.read().expect("a conversion"), Ordering::Release);
        FRESH.store(true, Ordering::Release);
    }

    /// The code not yet taken.
    pub(crate) fn take() -> Option<u16> {
        if !FRESH.load(Ordering::Acquire) {
            return None;
        }
        let code = CODE.load(Ordering::Acquire);
        FRESH.store(false, Ordering::Release);
        Some(code)
    }

    /// The periods since `start`.
    pub(crate) fn periods() -> u32 {
        PERIODS.load(Ordering::Acquire)
    }
}
