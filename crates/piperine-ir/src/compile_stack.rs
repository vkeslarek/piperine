//! [`CompileStack`]: the stack a stage of a compile works on, whatever thread asks for it.
//!
//! The walks of a compile recurse over the source's expressions, and one of those is as deep as the longest chain of operators the
//! parser admits (4 096 links). In a build without optimizations a step of the elaborator takes several kilobytes, so such a chain
//! does not fit the 2 MiB a thread has by default, and an overflow ends the process of the host. Each stage therefore states the
//! stack it needs here, at its entry; a walk whose depth nothing bounds (a chain of `let`s, of `const`s) is a loop or grows its
//! stack as it goes.

/// The stack of the stages of a compile.
pub struct CompileStack;

impl CompileStack {
    /// The stack a stage starts with, in bytes: 64 MiB, reserved and not held.
    const BYTES: usize = 64 << 20;

    /// The stack that is enough to start a stage where it is asked for: a stage inside another goes on in the outer one's.
    const ENOUGH: usize = 48 << 20;

    /// Runs `stage`, on a stack of [`BYTES`](Self::BYTES) when the thread has less than [`ENOUGH`](Self::ENOUGH) left. It stays on the
    /// calling thread, so it may borrow anything, and a panic of `stage` is the panic of the caller. No stage calls code of the
    /// host, which may hold the bounds of its thread's own stack.
    pub fn run<R>(stage: impl FnOnce() -> R) -> R {
        stacker::maybe_grow(CompileStack::ENOUGH, CompileStack::BYTES, stage)
    }
}

#[cfg(test)]
mod tests {
    use super::CompileStack;

    /// A recursion whose frames hold a kilobyte each.
    struct Recursion;

    impl Recursion {
        /// The depth reached, `depth`, a kilobyte of stack at each level.
        fn descend(depth: usize) -> usize {
            let held = std::hint::black_box([1u8; 1024]);
            if depth == 0 { 0 } else { Recursion::descend(depth - 1) + usize::from(held[depth % 1024]) }
        }
    }

    #[test]
    fn a_stage_has_its_stack_on_a_small_thread() {
        // 32 000 levels of a kilobyte, on a thread of 256 KiB
        let thread = std::thread::Builder::new().stack_size(256 << 10).spawn(|| CompileStack::run(|| Recursion::descend(32_000)));
        assert_eq!(thread.expect("the system starts a thread").join().expect("the recursion ends"), 32_000);
    }

    #[test]
    fn a_panic_of_a_stage_is_the_panic_of_the_caller() {
        let caught = std::panic::catch_unwind(|| CompileStack::run(|| std::panic::panic_any(7_u8)));
        assert_eq!(caught.expect_err("the stage panics").downcast_ref::<u8>(), Some(&7));
    }
}
