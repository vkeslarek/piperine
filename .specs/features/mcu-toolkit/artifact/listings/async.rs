// Firmware async: qualquer driver de embedded-hal-async, o executor é do alvo.
use embedded_hal_async::delay::DelayNs;
use embedded_hal_async::digital::Wait;
use embedded_hal::digital::OutputPin;
use ina219::AsyncIna219;
use ina219::address::Address;

impl Panel {
    /// As tarefas são genéricas no chip, como o resto do firmware.
    pub async fn run<C>(mut chip: C, wiring: &Wiring) -> !
    where
        C: Chip + asynch::ProvidesGpio + asynch::ProvidesI2c + ProvidesUart,
    {
        let mut button = chip.input(wiring.button, Pull::Up).expect("botão");
        let mut led = chip.output(wiring.led, Level::Low).expect("led");
        let bus = chip.i2c(wiring.i2c, &I2cConfig::default().with_frequency(Hertz::kilo(400))).expect("I2C");
        let mut delay = chip.delay();
        let mut pause = chip.delay();
        let mut console = chip.uart(wiring.uart, &UartConfig::default()).expect("UART");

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
                pause.delay_ms(100).await;
            }
        };
        TaskSet::of((blink, monitor)).await
    }
}

// No simulador: `Simulated::block_on(Panel::run(chip, &wiring))`. Sem tarefa pronta, a thread do firmware
// espera o solver (é o WFI do chip). No ESP32: o executor que o seu projeto já usa.
