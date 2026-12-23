// A mesma leitura, cinco HALs (versões e assinaturas lidas das fontes publicadas em 2026-12-23):
let v = nb::block!(adc.read_oneshot(&mut pin))?;                 // esp-hal 1.3.0 (feature `unstable`)
let v = adc.blocking_read(&mut channel, SampleTime::CYCLES15);    // embassy-stm32 0.6.0 (o nome do ciclo varia por família)
let v = adc.read(&mut channel).await?;                           // embassy-rp 0.10.0
let v: u16 = nb::block!(adc.read(&mut pin)).unwrap();            // rp2040-hal 0.12.0, stm32f4xx-hal 0.23.0: embedded-hal 0.2 OneShot
let v = adc.read_blocking(&pin);                                 // avr-hal (git)

// A linha do seu firmware, em qualquer chip com um crate de suporte e no simulador:
let v = vout.read()?;                                            // piperine_embedded::adc::OneShot
