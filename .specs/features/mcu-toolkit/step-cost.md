# What a quiet wait costs

The bench is `quiet_waits` of the `digital_bench` target (`crates/piperine-api/tests/digital_bench/quiet_waits.rs`):
a firmware that waits in `delay_ns(100)` polls for 21.5 ms on the 24-pad chip, its serial port of 115 200 baud on a
line held high, and the same firmware with no port. Nothing is asserted.

```sh
cargo test -p piperine-api --test digital_bench quiet_waits -- --nocapture
```

Test profile (solver and host at `opt-level = 2`), `CPUQuota=300%`, load average about 12 from other work.

## T1: before any change (884a7f6d1)

| receiver | points | accepted steps | landings of `run` (`Irreversible`) | other ends | scheduled instants | wall |
|---|---|---|---|---|---|---|
| on | 97 734 | 97 733 | 39 082 | 58 645 proposal, 6 other | 39 085 | 25.87 s |
| off | 773 | 772 | 23 | 623 proposal, 126 other | 67 | 0.65 s |

Each poll of the listening firmware is a landing (a firing of `run`), and each landing costs the step controller a
further step and a half. The receiver alone is 126 times the points and 40 times the wall time.
