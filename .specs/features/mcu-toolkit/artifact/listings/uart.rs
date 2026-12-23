// Três jeitos de esperar o mesmo UART. O hardware simulado é um só (`UartPort`).
let mut port = chip.uart(wiring.uart, &UartConfig::default().with_baud(115_200))?;

// 1. Bloqueante, embedded-io: `read` volta quando há ao menos um byte.
let mut line = [0_u8; 32];
let count = embedded_io::Read::read(&mut port, &mut line)?;

// 2. Sem bloquear, embedded-hal-nb: cada tentativa custa uma chamada, então o laço anda no tempo.
let byte = nb::block!(embedded_hal_nb::serial::Read::read(&mut port))?;

// 3. Interrupção: o handler roda no instante do stop bit, na pilha do firmware, como no chip.
let (mut tx, mut rx) = port.split();
chip.interrupts().on(rx.received(), move |_| {
    while let Ok(byte) = embedded_hal_nb::serial::Read::read(&mut rx) {
        let _ = embedded_hal_nb::serial::Write::write(&mut tx, byte);      // eco
    }
});
