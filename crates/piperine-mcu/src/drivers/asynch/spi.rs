//! The SPI bus and a device of it, awaited.
//!
//! Several devices share a bus by a `RefCell`, and a transaction holds it from the select to the deselect, over its waits. A
//! task that finds the bus held leaves its waker with it (`BusWaiters`) and tries again when it is let go.

use std::cell::{RefCell, RefMut};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use piperine_embedded::asynch::ProvidesAsyncSpi;
use piperine_embedded::bus::{SpiConfig, SpiPins};
use piperine_embedded::chip::ProvidesSpi;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::hal::digital::OutputPin;
use piperine_embedded::hal::spi::{ErrorKind, Operation};
use piperine_embedded::hal_async::delay::DelayNs;
use piperine_embedded::hal_async::spi::{SpiBus, SpiDevice};

use crate::drivers::DriverHandle;
use crate::drivers::asynch::UnfinishedWork;
use crate::drivers::spi::{SimulatedSpi, SpiWord};
use crate::drivers::spi_device::SimulatedSpiDevice;
use crate::peripherals::spi_controller::{SpiController, SpiTransfer};
use crate::simulated::Simulated;

impl DriverHandle<SpiController> {
    /// Sends `words` and gives what came back, empty unless `receive`. Dropped half way, the clock is left idle.
    async fn awaited(&self, words: Vec<u16>, bits: u8, receive: bool) -> Result<Vec<u16>, ErrorKind> {
        self.idle().await?;
        if words.is_empty() {
            return Ok(Vec::new());
        }
        self.change(|controller| controller.start(SpiTransfer { words, bits, receive }));
        let work = UnfinishedWork::on(self, SpiController::abort);
        self.idle().await?;
        work.finish();
        self.ask(SpiController::take)
    }

    /// Waits, as a task, until no transfer is under way.
    async fn idle(&self) -> Result<(), ErrorKind> {
        let source = self.ask(|controller| controller.source());
        if self.end_of_work(source, SpiController::is_done).await { Ok(()) } else { Err(ErrorKind::Other) }
    }
}

impl<W: SpiWord> SpiBus<W> for SimulatedSpi {
    /// Reads into `words`, sending zeros.
    async fn read(&mut self, words: &mut [W]) -> Result<(), ErrorKind> {
        let received = self.handle().awaited(vec![0; words.len()], W::BITS, true).await?;
        for (word, wire) in words.iter_mut().zip(received) {
            *word = W::from_wire(wire);
        }
        Ok(())
    }

    /// Sends `words`; what comes back is dropped.
    async fn write(&mut self, words: &[W]) -> Result<(), ErrorKind> {
        self.handle().awaited(words.iter().map(|word| word.to_wire()).collect(), W::BITS, false).await.map(drop)
    }

    /// Sends `write` while it reads into `read`; the shorter is extended.
    async fn transfer(&mut self, read: &mut [W], write: &[W]) -> Result<(), ErrorKind> {
        let mut words: Vec<u16> = write.iter().map(|word| word.to_wire()).collect();
        words.resize(write.len().max(read.len()), 0);
        let received = self.handle().awaited(words, W::BITS, !read.is_empty()).await?;
        for (word, wire) in read.iter_mut().zip(received) {
            *word = W::from_wire(wire);
        }
        Ok(())
    }

    /// Sends `words` and replaces them by what comes back.
    async fn transfer_in_place(&mut self, words: &mut [W]) -> Result<(), ErrorKind> {
        let received = self.handle().awaited(words.iter().map(|word| word.to_wire()).collect(), W::BITS, true).await?;
        for (word, wire) in words.iter_mut().zip(received) {
            *word = W::from_wire(wire);
        }
        Ok(())
    }

    /// Waits until the bus is idle.
    async fn flush(&mut self) -> Result<(), ErrorKind> {
        self.handle().idle().await
    }
}

thread_local! {
    /// The tasks of this thread's firmware that wait for a bus another task holds.
    static WAITERS: RefCell<BusWaiters> = const { RefCell::new(BusWaiters(Vec::new())) };
}

/// The wakers of the tasks that wait for a bus, each with the address of the bus.
struct BusWaiters(Vec<(*const RefCell<SimulatedSpi>, Waker)>);

impl BusWaiters {
    /// Wakes every task that waits for `bus`: the first polled takes it, and the others wait again.
    fn wake(bus: &Rc<RefCell<SimulatedSpi>>) {
        let address = Rc::as_ptr(bus);
        let woken: Vec<Waker> = WAITERS.with_borrow_mut(|waiters| waiters.0.extract_if(.., |(waited, _)| *waited == address).map(|(_, waker)| waker).collect());
        for waker in woken {
            waker.wake();
        }
    }
}

/// A shared bus, held by one task.
struct HeldBus<'a> {
    /// The bus.
    shared: &'a Rc<RefCell<SimulatedSpi>>,
    /// The hold; `None` once let go.
    bus: Option<RefMut<'a, SimulatedSpi>>,
}

impl Drop for HeldBus<'_> {
    /// Lets the bus go, then wakes who waits for it.
    fn drop(&mut self) {
        self.bus = None;
        BusWaiters::wake(self.shared);
    }
}

/// The turn of a task on a shared bus, awaited.
struct BusTurn<'a>(&'a Rc<RefCell<SimulatedSpi>>);

impl<'a> Future for BusTurn<'a> {
    type Output = HeldBus<'a>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<HeldBus<'a>> {
        let shared = self.0;
        match shared.try_borrow_mut() {
            Ok(bus) => Poll::Ready(HeldBus { shared, bus: Some(bus) }),
            Err(_) => {
                WAITERS.with_borrow_mut(|waiters| waiters.0.push((Rc::as_ptr(shared), context.waker().clone())));
                Poll::Pending
            }
        }
    }
}

/// A device selected on a bus. Dropped, the device is deselected, whatever happened.
struct SelectedDevice<'a> {
    /// The device.
    device: &'a mut SimulatedSpiDevice,
    /// Whether the select is still low.
    is_low: bool,
}

impl<'a> SelectedDevice<'a> {
    /// Selects `device`.
    fn select(device: &'a mut SimulatedSpiDevice) -> Result<SelectedDevice<'a>, ErrorKind> {
        device.select().set_low().map_err(|_| ErrorKind::ChipSelectFault)?;
        Ok(SelectedDevice { device, is_low: true })
    }

    /// Runs `operations` in order on `bus`, stopping at the first that fails.
    async fn run<W: SpiWord>(&mut self, bus: &mut SimulatedSpi, operations: &mut [Operation<'_, W>]) -> Result<(), ErrorKind> {
        for operation in operations {
            match operation {
                Operation::Read(words) => SpiBus::read(bus, words).await?,
                Operation::Write(words) => SpiBus::<W>::write(bus, words).await?,
                Operation::Transfer(read, write) => SpiBus::transfer(bus, read, write).await?,
                Operation::TransferInPlace(words) => SpiBus::transfer_in_place(bus, words).await?,
                Operation::DelayNs(nanoseconds) => {
                    bus.handle().idle().await?;
                    DelayNs::delay_ns(self.device.delay(), *nanoseconds).await;
                }
            }
        }
        bus.handle().idle().await
    }

    /// Deselects the device.
    fn release(mut self) -> Result<(), ErrorKind> {
        self.is_low = false;
        self.device.select().set_high().map_err(|_| ErrorKind::ChipSelectFault)
    }
}

impl Drop for SelectedDevice<'_> {
    /// Deselects the device of a transaction dropped half way. The write of a simulated output cannot fail.
    fn drop(&mut self) {
        if self.is_low {
            let _ = self.device.select().set_high();
        }
    }
}

impl<W: SpiWord> SpiDevice<W> for SimulatedSpiDevice {
    /// Waits for the bus, selects, runs `operations`, flushes and deselects, also when an operation fails or the future is
    /// dropped: the transfer is dropped first, then the device is deselected, then the bus is let go.
    async fn transaction(&mut self, operations: &mut [Operation<'_, W>]) -> Result<(), ErrorKind> {
        let shared = Rc::clone(self.bus());
        let mut held = BusTurn(&shared).await;
        let Some(bus) = held.bus.as_deref_mut() else { return Err(ErrorKind::Other) };
        let mut selected = SelectedDevice::select(self)?;
        let ran = selected.run(bus, operations).await;
        ran.and(selected.release())
    }
}

impl ProvidesAsyncSpi for Simulated {
    type Spi = SimulatedSpi;

    /// The bus of `ProvidesSpi`, which can be awaited too.
    fn spi(&mut self, pins: SpiPins, config: &SpiConfig) -> Result<SimulatedSpi, ConfigError> {
        ProvidesSpi::spi(self, pins, config)
    }
}
