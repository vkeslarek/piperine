An index of another table is the compiler's own type error at the expression the author wrote, not a message
of the macro: `tables.charge` is a `TermIndex`, and a read of a continuous pin takes a `ContinuousPinIndex`.

```compile_fail
use piperine_abi::device::Fault;
use piperine_abi::shape::index::{ContinuousPinIndex, TermIndex};
use piperine_abi_macros::device_code;

struct Tables {
    node: ContinuousPinIndex,
    charge: TermIndex,
}

struct Device;

#[device_code(tables = Tables)]
impl Device {
    #[function]
    fn sense(&self, #[read(continuous_pin_value(tables.charge))] voltage: f64) -> Result<(), Fault> {
        Ok(())
    }
}
```
