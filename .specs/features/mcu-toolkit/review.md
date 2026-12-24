# The marks of `mcu-cosim`, for the user

Each row is a text marked PARA REVISÃO that `mcu-cosim` left, or that this feature wrote over it. The proposal is the author's. **No mark was removed:** a mark leaves the document only with an answer in the last column, in the user's own words. "Keep" means that the text stays as it is and loses its mark.

On 2026-12-24 the user answered "Ok aceito tudo" to a list the coordinator had sent. An answer below comes from that list, and only where the row says exactly one of its points. Where a paragraph says more than that point, the row is split, and the mark of the paragraph stays until the rest has its answer.

Tests are named by their crate's target and function.

## The specification, Part III

| # | Where | The text says | What the code does | Proposal | Answer |
| --- | --- | --- | --- | --- | --- |
| 1 | §8.5.9, first mark | With no `model`, the library holds one model; one that holds several, or that does not hold the `model` named, is `E0372` with their names | The same: `piperine-transpile/src/load/external.rs`, `compile::external_library` | Keep | |
| 2 | §8.5.9, second mark | A module has one `#[link]`; a second one, or an empty file name, is `E0372` | The same: `elab_structure::extern_cosim::missing_link_is_e0372` and its neighbours | Keep | |
| 3 | §8.5.10, first mark | A param of the descriptor that the body does not list keeps the library's default, and a host path to it is `E0801` | The same: `session::cosim::an_unlisted_descriptor_param_names_no_param` | Keep | |
| 4 | §8.5.10, second mark | The ports match by position: layout, count, initial value where both give one, and direction. A listed param has a descriptor param of its name and layout. The first difference is `E0373` | The same: `compile::descriptor_check`, one test device per cause | Keep | |
| 5 | §8.5.11 | A port may be a bundle whose every leaf is a one-driver discrete carrier. A bundle stands for its leaves in field order. Anything else is `E0374` | The same: `types_modules::extern_cosim`, `elab_structure::extern_cosim::bundle_port_flattens_in_field_order`. `McuIo` is such a bundle | Keep | |
| 6 | The table after §8.5.12, and the row of `E0373` | Every reaction of a `"cosim"` descriptor is irreversible, or `E0373` | The same: `compile::descriptor_check` | Keep | |
| 7a | §8.5.18 (new, of this feature), a reset | At each reset the `static` values of a firmware have the initial values of its library again | The same: `session::mcu_kernel::a_brown_out_holds_the_firmware_and_its_return_starts_it_again` | Keep | Accepted by the user on 2026-12-24, "Ok aceito tudo", for "statics cleared by a reset" |
| 7b | §8.5.18, the rest | Two instances share no `static` value, and neither do two runs. Heap memory that a firmware leaks is lost. Where the library's file cannot be found, one instance runs once in a process | The same on Linux: each start runs in a copy of the library, which is closed when the start ends. It has two limits. A firmware that uses `std::thread::current`, a thread or a channel takes a key of the process at each start, and is refused by name after about 1,000 starts. A thread that a firmware leaves behind keeps its copy open, with one notice a run. On another Unix no copy is closed, and that path was never run | Keep. The two limits are written in the text since the coordinator's ruling of 2026-12-24, under the same mark | |

## The specification, Part VII

| # | Where | The text says | What the code does | Proposal | Answer |
| --- | --- | --- | --- | --- | --- |
| 8a | §22.15.2 rule 5, `timax` | A pad over its current is reported only once that has lasted `timax`, 1 µs | The same: `McuPadCell` | Keep | Accepted by the user on 2026-12-24, "Ok aceito tudo", for "the overcurrent check only after 1 us" |
| 8b | §22.15, the rest | The microcontroller: the bundle, a pad, the converters, the supervisor, the generic chip, the chip with digital pins, the ESP32 module. The text was rewritten by T69: `GenericMcu` left, `Mcu` replaces it | Each fence is the library's own text, held by `std::excerpts::every_item_of_the_mcu_and_bus_directories_is_in_a_fence` | Read the rules, then keep. One value needs a look: `tr` of the ESP32 (5 ns), which the text and the code now call an assumption that no data sheet gives | |
| 9 | §22.16 (new) | The far ends of a bus: `std::bus` | The same guard | Read, then keep | |

## The device ABI

| # | Where | The text says | What the code does | Proposal | Answer |
| --- | --- | --- | --- | --- | --- |
| 10 | ABI §1.6 | A field of leaf `TEXT` holds UTF-8, ended by the first zero byte or by its capacity; bytes that are not UTF-8 are an error | The same: `contract::text_leaf` | Keep | |
| 11 | ABI §11.5 | `piperine-abi` has a revision number, and a library that names another one is refused with both | The same: `contract::revision`, `session::cosim::stale_abi_revision_is_e0372_naming_both` | Keep until the contract has a release; then 11.3 is enough | |

The marks of ABI §12.5 to §12.8 are of another feature and are not judged here. One sentence of 12.7 needs a look with row 7b: "Code linked into a library, such as a firmware, is part of the library: its static variables are shared by every instance". It is still true of a library as it is loaded. A design no longer sees it, because each start of a firmware is in a library of its own. The sentence "The library of a firmware is loaded once for each start (Part III §8.5.18)" was added on the coordinator's ruling of 2026-12-24, under the same mark.

## The amendments of the feature's own text

| # | What it changed | Today | Proposal | Answer |
| --- | --- | --- | --- | --- |
| A1 | The error of an analog channel is `AnalogChannelError` | Gone: the errors of the converters are those of `piperine-embedded` | Close | |
| A2 | A PWM keeps its period unrounded; each edge is rounded on its own | Still so, in the peripherals of `piperine-mcu` | Keep | |
| A3 | A firmware is not `Send` | Still so: its handles share one clock on one thread | Keep | |
| A4 | The thread of a firmware is stopped at the next start or at the end of the session, not at the end of an analysis | Still so: a device is not told that an analysis ended | Keep | |
| A5 | Firmware time is converted by exact integers | Still so | Keep | |
| A6 | A pad leaks to `vss` (`rleak`), so an unconnected pin is no floating node | Still so, in `McuPadCell`; a pin with no pad has `McuPinLeak` | Keep | |
| A7 | A firmware that spins without a call to the chip cannot be stopped inside the process: its thread is left, and holds one core until the process ends | Still so for the default form, and its copy of the library stays open. The param `isolated: true` runs the firmware in a process of its own, which is killed: `session::mcu_kernel::an_isolated_spinner_is_killed_and_leaves_no_process` | Keep, with `isolated` as the way out | |

## Accepted, with no row above

The same answer took in five points that no marked text says in exactly those words. They are here so that they are not asked again: the new gains of the bench supply, and its reading of the ADC started by the main loop; the weak pull-up of I2C, which only slows the bus and fails only with a timeout; the separate process on Linux only; the half of the ESP32 marked as not tested.
