// Um periférico novo não é caso especial: implementa `Peripheral` e é registrado.
// Exemplo: um contador de pulsos num pad (o teste de KER-01 usa um igual).
pub struct PulseCounter {
    pad: Pad,
    count: u32,
    last: Level,
}

impl Peripheral for PulseCounter {
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        let level = bus.level(self.pad);
        if level == Level::High && self.last == Level::Low {
            self.count += 1;
            bus.raise(InterruptSource::of(self.pad));       // acorda handler, `nb` e tarefa async
        }
        self.last = level;
        Attention::on_edge(self.pad)                        // sem horário: só me chame quando o pad mudar
    }
}
