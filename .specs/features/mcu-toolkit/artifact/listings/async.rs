// Firmware async com o executor do próprio kit: nenhuma macro, qualquer driver de embedded-hal-async.
use embedded_hal_async::delay::DelayNs;
use embedded_hal_async::digital::Wait;
use embedded_hal::digital::OutputPin;
use ina219::AsyncIna219;
use ina219::address::Address;

impl Firmware for Painel {
    fn run(mcu: &mut Mcu) -> ! {
        let mut button = mcu.pad(0).into_pull_up_input();
        let mut led = mcu.pad(1).into_push_pull_output();
        let bus = mcu.i2c(0, mcu.pad(21), mcu.pad(22), I2cConfig::frequency_hz(400_000));
        let mut delay = mcu.delay();
        let mut console = mcu.console();

        let blink = async {
            loop {
                button.wait_for_falling_edge().await.expect("o pad tem nível");   // dorme até a borda
                led.set_high().expect("uma escrita não falha");
                delay.delay_ms(50).await;
                led.set_low().expect("uma escrita não falha");
            }
        };
        let monitor = async {
            let mut ina = AsyncIna219::new(bus, Address::from_byte(0x40).expect("um endereço")).await.expect("o INA responde");
            loop {
                let bus_voltage = ina.bus_voltage().await.expect("uma leitura");
                let _ = writeln!(console, "vbus={} mV", bus_voltage.voltage_mv());
                mcu.delay().delay_ms(100).await;
            }
        };
        mcu.block_on(TaskSet::of((blink, monitor)))       // sem tarefa pronta, a thread espera o solver
    }
}
