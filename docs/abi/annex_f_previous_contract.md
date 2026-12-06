# Annex F. The previous contract (informative)

This annex is informative and is kept until the first release. It maps the contract before this one to the contract of chapters 1 to 13.

## F.1 Structs and fields

| Previous | Now |
| --- | --- |
| `Str`, `Bytes`, `BytesMut`, `List<T>`, `Layout`, `Field`, `Created`, `Instance` | unchanged |
| `Library.modules` | `Library.device_types` |
| `Module { name, prototype, data, create, destroy, eval, react }` | `DeviceType { name, default_shape, data, create, destroy, evaluate, react }` |
| `CreateFn`, `DestroyFn`, `EvalFn`, `ReactFn` | `CreateFunction`, `DestroyFunction`, `EvaluateFunction`, `ReactFunction` |
| `CommitFn`, `CommitElementFn`, `ArrayReadFn` | `CommitFunction`, `ArrayReadFunction` |
| `Value { pin, bytes }` | `ParameterValue { discrete_pin, bytes }`; the index is into the default shape |
| `Note { code, len, text }`; `NOTE_TEXT` | `FailureMessage { code, length, text }`; the capacity stays 248 |
| `Shape`, six lists | `Shape`, eleven lists |
| `Pin` of kind `CONTINUOUS` | `ContinuousPin` |
| `Pin` of kind `DISCRETE` | `DiscretePin` |
| `Pin` of kind `EVENT` | `EventPin` |
| `Pin.role`, and `Pin.global` for the role `GLOBAL` | `Linkage.linkage_kind` |
| the position of a `PORT` pin among the `PORT` pins | `Linkage.port_position` |
| the position of a `PARAM` pin (rule P5) | nothing: a parameter is identified by its name (3.3) |
| `Pin.init` with `HAS_INIT`, continuous | `ContinuousPin.hold_potential` |
| `Pin.init` with `HAS_INIT`, discrete, any role | `DiscretePin.initial_value` |
| `Pin.check` with `HAS_CHECK` | the flag `WHERE_CONDITION` on the discrete pin that `check` named; which pin carried `HAS_CHECK` is not kept |
| `Pin.abstol[0]`, `Pin.abstol[1]` | `potential_tolerance`, `flow_tolerance` |
| `Pin.count` | `DiscretePin.element_count` |
| `Pin.layout`, `Pin.unit` | on `DiscretePin`; `unit` also on `ContinuousPin`; the unit of an event pin is dropped |
| `Term { op, plus, minus, abstol, max }` | `Term { operator, positive, negative, state_tolerance, maximum_delay }` |
| `Input` of kind `LIMIT` | `Limit` |
| `Input` of kind `NOISE`, `STIM` | `SmallSignalSource` of kind `NOISE`, `STIMULUS` |
| `Watch` of kind `CROSS`, with `event`, `ttol`, `etol` | `Crossing { event_pin, time_tolerance, value_tolerance }` |
| `Watch` of kind `VAR` | `OperatingPointVariable` |
| `Watch` of kind `TRACE` | `Trace` |
| `Watch` of kind `CAP` | no entry: a write of the aspect `STEP_BOUND` |
| `Cell { kind, index, part }` | `Read { aspect, index, element }`, `Write { aspect, index }` |
| `Function.elements`, `Reaction.elements` | `Read.element` |
| `Partial { write, to, read, at }` | `Partial { write, write_offset, read, read_offset }` |
| `Function { flags, reads, writes, partials, elements }` | `Function { flags, reads, writes, partials }` |
| `Reaction { flags, on, reads, writes, elements }` | `Reaction { flags, triggering_events, reads, commit_sites }` |
| `Statement { pin, offset, len, flags, min_after }` | `CommitSite { target, offset, length, flags, minimum_delay }` |
| `Eval { size, input, output, seed, jac, note }` | `FunctionFrame { size, reads, writes, wanted, partials, message }` |
| `React { size, input, host, host_data, note }` | `ReactionFrame { size, reads, commit_queue, commit_queue_context, message }` |
| `Host { size, commit, commit_element }` | `CommitQueue { size, commit }` |
| `ArrayView { context, count, size, read }` | `ArrayView { context, element_count, element_size, read }` |
| `Pod`, `pod_ref`, `pod_mut`, `pod_bytes` | `PlainData`, `plain_data_reference`, `plain_data_mutable`, `plain_data_bytes` |

## F.2 Constants

| Previous | Now |
| --- | --- |
| `kind::CONTINUOUS`, `DISCRETE`, `EVENT` | the three pin tables |
| `role::PRIVATE`, `PORT`, `PARAM` | `linkage_kind::PRIVATE`, `PORT`, `PARAMETER` |
| `role::GLOBAL` with `global::TEMPERATURE`, `RESOLUTION`, `START`, `SETTLE`, `TEMPERATURE_GIVEN` | the same names in `linkage_kind` |
| … with `global::DC`, `TRAN`, `AC`, `NOISE` | `linkage_kind::ANALYSIS_DC`, `ANALYSIS_TRANSIENT`, `ANALYSIS_AC`, `ANALYSIS_NOISE` |
| … with `global::NAMED` | `linkage_kind::SESSION_PARAMETER` |
| `pin_flag::OPTIONAL` | `linkage_flag::OPTIONAL` |
| `pin_flag::HAS_INIT` | bit 0 of `present` |
| `pin_flag::HAS_CHECK` | `discrete_pin_flag::WHERE_CONDITION` |
| `pin_flag::QUIET`, `RECORD`, `RELAX`, `STRUCTURAL` | `discrete_pin_flag::UNTRACKED`, `RECORD_STREAM`, `RELAXED_LOOP_ALLOWED`, `STRUCTURAL` |
| `leaf::*`, `status::*` | unchanged |
| `op::FLOW`, `DDT`, `DELAY` | `term_operator::DIRECT`, `TIME_DERIVATIVE`, `DELAY` |
| `input::LIMIT` | the table `limits` |
| `input::NOISE`, `STIM` | `small_signal_source_kind::NOISE`, `STIMULUS` |
| `watch::CROSS` | the table `crossings` |
| `watch::VAR`, `TRACE` | the tables `operating_point_variables`, `traces` |
| `watch::CAP` | `aspect::STEP_BOUND` |
| `cell::PIN` + `part::VALUE` | `aspect::CONTINUOUS_PIN_VALUE`, `DISCRETE_PIN_VALUE` |
| `cell::PIN` + `part::PREVIOUS` | `aspect::DISCRETE_PIN_PREVIOUS` |
| `cell::PIN` + `part::CHANGED`, on a discrete pin | `aspect::DISCRETE_PIN_CHANGED` |
| `cell::PIN` + `part::CHANGED`, on an event pin, read or written | `aspect::EVENT_PIN_FIRED` |
| `cell::TERM` + `part::VALUE`, `part::TIME` | `aspect::TERM_VALUE`, `TERM_DELAY` |
| `cell::INPUT` + `part::VALUE` | `aspect::LIMIT_VALUE`, `SMALL_SIGNAL_SOURCE_VALUE` |
| `cell::INPUT` + `part::LAST`, `AGE`, `PROPOSED`, `LIMITED` | `aspect::LIMIT_PREVIOUS`, `LIMIT_AGE`, `LIMIT_PROPOSED`, `LIMIT_VALUE` |
| `cell::INPUT` + `part::PSD`; `part::RE` and `IM` together | `aspect::SMALL_SIGNAL_SOURCE_STRENGTH`, of 8 bytes; of 16 bytes |
| `cell::WATCH` + `part::VALUE` | `aspect::CROSSING_VALUE`, `OPERATING_POINT_VARIABLE_VALUE`, `TRACE_RECORD`, `STEP_BOUND` |
| `cell::AMBIENT` + `ambient::TIME`, `FREQ`, `STATIC`, `GMIN`, `SOURCE_SCALE`, `TICK`, `HORIZON` | `aspect::TIME`, `FREQUENCY`, `EQUILIBRIUM`, `MINIMUM_CONDUCTANCE`, `SOURCE_SCALE`, `TICK`, `HORIZON` |
| `fn_flag::OWNS_CORRECTION` | `function_flag::OWNS_LIMIT_CORRECTION` |
| `reaction_flag::IRREVERSIBLE` | unchanged |
| `statement_flag::LATER` with `min_after` | a `minimum_delay` above zero |
| `statement_flag::REPLACE` | `commit_site_flag::REPLACES_PENDING` |
| `GROUND` | unchanged |
| `DEFAULT` | `SESSION_DEFAULT` |
| `WHOLE` | `WHOLE_ARRAY` |
| `MAJOR`, `MINOR`, `SYMBOL` | unchanged |

## F.3 The validation rules

The previous validator had 23 rules.

| Fate | Previous rules | Count |
| --- | --- | --- |
| Unwritable in the new tables, deleted | `TermTargetNotContinuous`, `ReactionOnNonEvent`, `ParamAfterNonParam`, `CrossEventNotEvent`, `EventNotEmpty`, `ContinuousNotF64`, `ArrayNotDiscrete` | 7 |
| Merged into V8 | `MixedSorts`, `DiscreteReadsAnalog`, `ChangedReadByWriter`, `QuietRead`, `QuietChangeRead`, `StatementOnContinuous` | 6 into 1 |
| Merged into V7 | `PartialNotF64`, `TermBoundNotDiscreteF64`, `CheckNotBool`, `ArrayInitLength` | 4 into 1 |
| Merged into V3 | `IndexOutOfRange`, `ElementOutOfRange` | 2 into 1 |
| Kept one to one: V1, V2, V5, V9 | `UnreadableList`, `UnknownConstant`, `KindRole`, `LimitCorrection` | 4 |
| New: V4, V6 | — | 2 |

A merged rule is not fewer checks: it is one name for one sort of defect. The previous validator already used `IndexOutOfRange` for a table, a layout field and a byte range. The honest measure of what there is to learn is the number of cases, and it is given in section 10.
