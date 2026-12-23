// A mesma aplicação Embassy do chip. Só o `main` muda: no chip é #[embassy_executor::main].
use piperine_mcu_embassy::Executor;

impl SimulatedFirmware for App {
    const DESCRIPTION: &'static ChipDescription = &ESP32_WROOM_32E;
    fn run(chip: Simulated) -> ! {
        let board = app::Board::take(chip, &Wiring::BENCH_SUPPLY);   // genérico em C: Chip, como no chip
        Executor::run(|spawner| {
            spawner.spawn(app::control_task(board.pwm, board.sense)).expect("uma tarefa");
            spawner.spawn(app::telemetry_task(board.i2c, board.uart)).expect("uma tarefa");
        })
    }
}
// Dentro das tarefas, `embassy_time::Timer::after_millis(10).await` anda no tempo simulado:
// o driver de tempo do Embassy é o relógio do firmware.
