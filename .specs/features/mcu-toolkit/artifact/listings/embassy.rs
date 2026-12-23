// A mesma aplicação Embassy do chip. Só o `main` muda: no chip é #[embassy_executor::main].
use piperine_mcu_embassy::Executor;

impl Firmware for App {
    fn run(mcu: &mut Mcu) -> ! {
        let board = Board::take(mcu);                       // os mesmos campos que o bring-up do chip preenche
        Executor::run(mcu, |spawner| {
            spawner.spawn(app::control_task(board.pwm, board.sense)).expect("uma tarefa");
            spawner.spawn(app::telemetry_task(board.i2c, board.uart)).expect("uma tarefa");
        })
    }
}
// Dentro das tarefas, `embassy_time::Timer::after_millis(10).await` anda no tempo simulado:
// o driver de tempo do Embassy é o relógio do firmware.
