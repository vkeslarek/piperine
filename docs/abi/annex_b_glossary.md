# Annex B. The cross-layer glossary (informative)

This annex is informative. Every noun of the ABI against the language specification and the identifiers of the Piperine tree. No row reads "same word, different thing".

| a named `let` of an `analog` block | an operating-point variable |
| `emit!` in an `analog` block | a trace |
| `emit!` in a reaction; a record stream | a commit to a discrete pin flagged `RECORD_STREAM` |
| the Jacobian | the partials of the functions |
| `load` for DC, AC and transient; the noise function; the accept hook | functions; which solve calls one follows from what it writes |
| a failure; `finish()` | the status `FAULT` with a `FailureMessage`; the status `FINISH` from a reaction |
| a checkpoint, a restore, a capability flag | nothing: the device has no memory |

### 3.2 The cross-layer glossary

Every noun against the language specification and the identifiers of the tree. No row reads "same
word, different thing".

| ABI noun | In the language specification | Relation | In the tree |
| --- | --- | --- | --- |
| pin | not a term of the language (the word occurs twice, in prose) | the ABI's own word, kept from the contract before this one: "a pin is a net seen from an instance" | `pin` in about 100 source files, with this meaning |
| net | used in prose for what carriers are connected to; not a defined term | the solvers' word: what instances share | `NetId`, `NetKind`, `NetSpec` for discrete and event nets; an unknown is the analog solver's counterpart |
| unknown | "the analog unknowns", "branch unknown" ([language specification](../spec/part_v_execution.md)) | same | `Site::Unknown`, `AnalogVariable` |
| continuous pin | a *node* is a carrier of a continuous nature | wider on purpose: also a branch flow and a hoisted operator | on the analog solver's `AnalogVariable`, which the tree also calls the *unknown* |
| discrete pin | a *discrete carrier*, or a *param* | wider on purpose: also compiler-made state, where conditions and tolerances | `NetKind::Discrete` |
| event pin, event | Part IV | same | `NetKind::Event` |
| linkage | none | a new word: what the shape *declares* about a pin's net. *Binding* was not chosen because the tree owns it for what bind *made* of the declaration, and the language owns it for a pattern binding | no such identifier in `docs/spec` or `crates/*/src` |
| port | *port*: a carrier, a bundle of carriers or a value input | one pin per carrier of a language port | the solver's `Port` is the other end: what the netlist hands to the pin |
| parameter | *param* ([language specification](../spec/part_iii_structure.md)) | the keyword in full | `Param` |
| session parameter | `simparam(name)` ([language specification](../spec/part_iv_behavior.md)) | same | "session parameter" |
| session net | "environment, constant during an analysis"; a *session* is the host's handle ([language specification](../spec/part_viii_host.md)) | same class | replaces `GLOBAL` |
| structural | *structural param* | same | `structural` in the plan |
| where condition | "`where` condition" ([language specification](../spec/part_iii_structure.md)) | same | replaces the ABI's `check` |
| hold | "tied to that potential by a potential source to `gnd`, the **hold**" ([language specification](../spec/part_v_execution.md)) | same | `Hold` |
| initial value | "A carrier, a drive and a param start with a value. The value is the initial value", committed at instant (0, 0) ([language specification](../spec/part_i_values.md)) | same: the bytes a discrete net starts with, which for a parameter is its default | `Pin.init` |
| term | a *contribution* is a source statement | different word, different thing: a potential contribution lowers to two terms | — |
| limit, crossing | `limit`, `cross` | same | — |
| convolution term; kernel, second integral, steady gain, response | `convolve(x, second_integral, steady, response)` ([language specification](../spec/part_iv_behavior.md)) | same words: a term with operator `CONVOLUTION`, its kernel's `K`, `∫k` and frequency response | — |
| noise source | "A noise source is an instance of `noise`" ([language specification](../spec/part_iv_behavior.md)) | same | `NoiseSource`, same thing |
| stimulus source | `ac_stim`, "small-signal stimulus" ([language specification](../spec/part_iv_behavior.md)) | same | `stims` in the IR |
| small-signal source | "small-signal" as in *small-signal rule* and *small-signal stimulus* | the collective of the two rows above | `SmallSignal` |
| operating-point variable | a named `let` of an `analog` block ([language specification](../spec/part_iv_behavior.md)) | same word, same thing. The ABI uses *variable* for nothing else. | — |
| trace; record stream | Part VI ([language specification](../spec/part_vi_io.md)) | same | `Trace` in the test crate `piperine-parity` is a waveform; noted, left alone |
| step bound | `bound_step(dt)` ([language specification](../spec/part_iv_behavior.md)) | same | — |
| commit | `q <- x;`, a write that applies at a later instant ([language specification](../spec/part_iv_behavior.md)) | same word, same thing | `Commit` in several crates |
| commit site | *site*: the place of an `emit!` | same sense of "site" | `Record { site }`. The owner's `Site` enum is renamed in step E. |
| reaction | Part IV | same | — |
| analog function, digital function | `analog` block, `digital` block | the same adjectives; "function" because one may hold many source items | — |
| equilibrium | *equilibrium solve* | same | replaces `STATIC` |
| call environment | "environment of the solve" ([language specification](../spec/part_iv_behavior.md)) | the language's class, extended: the environment of an instant is not a solve's, and adds the tick and the horizon | replaces `ambient` |
| device type | *module* | different word on purpose: the language owns *module* | — |

Words this specification does not use because the language or the tree owns them with another meaning:
*variable* (a `let` binding, [`part_i_values.md`](../spec/part_i_values.md); kept only inside *operating-point variable*),
*carrier*, *signal*, *check*, *drive*, *quantity*, *state*, *module*, *output*, *binding*, *probe*,
*measurement* (a host-side computation over results, [`appendix_g_scope.md`](../spec/appendix_g_scope.md)), *register* (a user's own module, [`appendix_e_gallery_digital.md`](../spec/appendix_e_gallery_digital.md)).
