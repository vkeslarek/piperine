//! The thread of a test whose design is set up by a long computation in constants: the walk of nested scopes recurses, and in
//! a build without optimizations its frames do not fit the 2 MiB of a test thread. The program itself runs on the main
//! thread, whose stack is 8 MiB.

/// A thread with a stated stack.
pub struct DeepStack;

impl DeepStack {
    /// The stack of the thread, in bytes: 64 MiB, reserved and not held.
    const BYTES: usize = 64 << 20;

    /// Runs `body` on a thread of [`BYTES`](Self::BYTES); a panic of the body is the panic of the caller.
    pub fn run(body: impl FnOnce() + Send + 'static) {
        let thread = std::thread::Builder::new().stack_size(DeepStack::BYTES).spawn(body).expect("the system starts a thread");
        if let Err(panic) = thread.join() {
            std::panic::resume_unwind(panic);
        }
    }
}
