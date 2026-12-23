// sim/src/lib.rs
use fonte_app::{BuckLoop, Telemetry};
use piperine_mcu::adc::{AdcConfig, Trigger};
use piperine_mcu::i2c::I2cConfig;
use piperine_mcu::pwm::{PwmConfig, PwmEvent};
use piperine_mcu::uart::UartConfig;
use piperine_mcu::{Firmware, Mcu};

pub struct Fonte;

impl Firmware for Fonte {
    fn run(mcu: &mut Mcu) -> ! {
        // PWM de 200 kHz no pad 2; o ADC amostra o pad 4 no centro do t_on, sem passar pelo firmware.
        let timer = mcu.pwm_timer(0, PwmConfig::frequency_hz(200_000));
        let pwm = timer.channel(mcu.pad(2));
        let mut sense = mcu.adc(mcu.pad(4), AdcConfig::sample_time_ns(500));
        sense.trigger(Trigger::Timer(timer.event(PwmEvent::Centre)));
        let enable = mcu.pad(5).into_push_pull_output();
        let mut control = BuckLoop::new(pwm, sense, enable, 2482);            // 2,0 V de 3,3 V em 12 bits

        // I2C a 400 kHz nos pads 21 (SDA) e 22 (SCL), dreno aberto; UART a 115200 nos pads 17 e 16.
        let bus = mcu.i2c(0, mcu.pad(21), mcu.pad(22), I2cConfig::frequency_hz(400_000));
        let port = mcu.uart(0, mcu.pad(17), mcu.pad(16), UartConfig::baud(115_200));
        let mut telemetry = Telemetry::new(bus, mcu.delay(), port);

        let mut periods = 0_u32;
        loop {
            let code = control.step().expect("o ADC responde");   // bloqueia até a próxima conversão
            periods += 1;
            if periods % 2_000 == 0 {                              // a cada 10 ms
                if telemetry.report(code).is_some_and(|millidegrees| millidegrees > 85_000) {
                    control.shut_down();
                }
            }
        }
    }
}

/// A única linha que toda biblioteca de firmware precisa.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const piperine_mcu::piperine_abi::raw::RawLibrary {
    Fonte::export()
}
