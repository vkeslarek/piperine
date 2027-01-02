# Host III: verification for 0.6.0

Judged on 2027-01-02 on `b064c8bd1` (release 0.5.1, the same commit as `main`) by an agent that wrote none of the feature. Nothing was
repaired and no tolerance or assertion was touched. Trials ran on the released Linux binary of v0.5.1 and on a wheel built from the same commit;
then the targets that hold most of the named tests were run one by one. One row for each check of `tasks.md`, which are one or two for each criterion.

"Proven" means: the named test exists and was read, asserts the value or the code of the criterion, and calls what only this feature gives, so it
fails without it. Where a row says the test was not run again here, the verdict rests on reading it.

**Result**: 75 of 75 checks proven (4 of them by a test read and not run again here), 0 unproven, 0 partly, 0 missing, 0 overtaken.

## What was tried by hand

All from the Python host, on an RC with a clock, a counter and a record stream.

- A run cut in 22 pieces gives the same counter and the same records as the run in one go; the voltages differ by at most 7.1e-6 V.
- A run cancelled from its sink at 0.47 ms and resumed after `reset` is equal bit for bit to one never cancelled. Resumed without `reset` it is `CancelledError`.
- A real `SIGINT` in the middle of a long run raises `KeyboardInterrupt` in 10 ms and leaves the session suspended; it goes on.
- A node forced to 0.25 V from 1 to 2 ms then recharges to 0.724091 V, closed form 0.724090 V. A carrier forced to 100 and released goes on from its driver's value. Four `sim` records.
- A suspended session finishes in another thread. Four analyses at the last instant leave the continued run unchanged bit for bit. A run continued from 3 to 4 ms has the 41 rows of one started for 4 ms, equal bits.
- Refused by name: an unnamed node (`P0013`), `gnd` (`P0010`), unknown paths (`E0801`), another type and 300 in a `u8` (`E0802`), a past time and a stop after the end (`E0806`), a release of nothing (`P0010`), a late subscription (`E0805`), a drive of a signal that is no port (`E0804`), a wait on an `op` (`P0010`), a NaN level (`E0802`), a force across a source (`E0503`, naming `force(Top.a)`), a force or a `set` in a run with `gradients` (`P0010`).

## Faults found, the silent ones first

No silent fault was found.

1. **A cancelled `op` leaves the session failed.** AC 64 keeps a transient resumable, also inside its operating point. An `op` cancelled before or in its solve ends `failed`, and after `reset` the next `run` is `P0012`. Loud; the host has to open a new session.
2. **Message only**: `continue_to(inf)` says that infinity "is not after the last instant of the run".

## Criterion by criterion

| Check | Criterion | Verdict | Proof |
| --- | --- | --- | --- |
| C1 | A forced carrier has the forced value from microstep 0 of the time given, whatever drives it. (HIII-01, AC 1) | proven | `force::a_forced_carrier_holds_from_microstep_zero` |
| C2 | `changed()` fires at a force and at a release that move the value. (HIII-01, AC 2) | proven | `force::a_forced_carrier_holds_and_its_change_fires` |
| C3 | A release gives what the drives resolve to: the counter of the oracle reads 20 at 3 us. (HIII-01, AC 3) | proven | `force::a_counter_held_by_its_enable_counts_twenty` |
| C4 | A second force replaces the first and one release ends it. (HIII-01, AC 4) | proven | `force::a_second_force_replaces_and_one_release_ends` |
| C5 | A force and a release are one `sim` record each, with action, path, value and time. This is `spec-closure` C270. (HIII-03, AC 5) | proven | `streams::strm01_ac5_simulator_writes_record_own_force_record_run`; named test read, not run again here |
| C6 | A release of what is not forced is `P0010` and changes nothing. (HIII-04, AC 6) | proven | `force::a_release_of_what_is_not_forced_is_p0010` |
| C7 | A force of an unknown path is `E0801`. (HIII-04, AC 7) | proven | `force::a_path_that_names_nothing_is_e0801` |
| C8 | A force with a value of another type is `E0802` naming both. (HIII-04, AC 8) | proven | `force::a_value_of_another_type_is_e0802` |
| C9 | A force before now or after the stop is `E0806`. (HIII-04, AC 9) | proven | `force::a_time_outside_the_run_is_e0806` |
| C10 | A forced node holds its voltage, and after the release the RC recharges by its closed form. (HIII-02, AC 10) | proven | `force::a_forced_node_holds_and_recharges` |
| C11 | A node force and its release are time points and jumps. (HIII-02, AC 11) | proven | `force::a_node_force_is_a_time_point_and_a_jump` |
| C12 | The source of a node that is not forced carries no current. (HIII-02, AC 12) | proven | `node_force::a_released_node_carries_no_current` |
| C13 | A force that closes a loop of potentials is `E0503` naming the node. (HIII-02, AC 13) | proven | `force::a_force_across_a_source_is_e0503` |
| C14 | A design with no forceable node prints the bytes it printed. (HIII-02, AC 14) | proven | `every_twin_prints_the_bytes_it_printed_before_the_long_run`; the released binary prints the recorded bytes of all 26 twins, compared by hand |
| C15 | A force of a node not named is `P0013` naming `forceable`. (HIII-04, AC 15) | proven | `force::a_node_not_named_is_p0013` |
| C16 | `gnd` is `P0010` and an unknown node `E0801` in `forceable`. (HIII-04, AC 16) | proven | `force::ground_and_unknown_nodes_are_not_forceable` |
| C17 | `run_until` stops at the first instant a wait fires and gives index, time and microstep. (HIII-05, AC 17) | proven | `sequencing::a_run_stops_at_the_first_wait` |
| C18 | A resumed run takes no accepted step again. (HIII-05, AC 18) | proven | `live::a_run_paused_at_every_step_keeps_its_discrete_state` |
| C19 | Any number of stops leaves discrete values and records exact and analog values under `TRAN_VOLTAGE`. (HIII-05, AC 19) | proven | `sequencing::a_run_with_stops_is_the_run_without` |
| C20 | A change, a rise and a fall fire at their `(t, n)`. (HIII-06, AC 20) | proven | `waits::a_change_and_both_edges_fire_at_their_instant` |
| C21 | `Equals` fires at the change to the value, not while it is already held. (HIII-06, AC 21) | proven | `waits::equals_fires_when_the_carrier_takes_the_value` |
| C22 | A record wait fires at its instant and gives the record. (HIII-06, AC 22) | proven | `waits::a_record_wait_gives_the_record` |
| C23 | A time wait fires at microstep 0 and makes a time point. (HIII-06, AC 23) | proven | `waits::a_time_wait_is_a_time_point` |
| C24 | A crossing is located within `ttol` plus one tick of `1 ms * ln 2`. (HIII-06, AC 24) | proven | `waits::a_crossing_is_located_at_ln_two` |
| C25 | A wait on an unknown path or stream is `E0801`. (HIII-06, AC 25) | proven | `waits::an_unknown_path_is_e0801` |
| C26 | An edge of a number and a value of another type are `E0802`. (HIII-06, AC 26) | proven | `waits::a_wait_that_does_not_fit_is_e0802` |
| C27 | Of the waits of one instant the first given is reported. (HIII-07, AC 27) | proven | `sequencing::the_first_given_wait_wins` |
| C28 | A stop reached with no wait fired suspends after its instant. (HIII-07, AC 28) | proven | `sequencing::a_stop_with_no_wait_fired_suspends` |
| C29 | A failure while waiting is returned. (HIII-07, AC 29) | proven | `sequencing::a_failure_while_waiting_is_returned` |
| C30 | Every later call on a failed session names that failure. (HIII-07, AC 30) | proven | `sequencing::a_failed_session_names_its_failure` |
| C31 | A `finish` record is the reason of the stop. (HIII-07, AC 31) | proven | `sequencing::a_finish_record_ends_the_wait` |
| C32 | A read gives the value at `(t, n)`, printed or not. (HIII-08, AC 32) | proven | `reads::a_read_gives_the_value_at_the_instant` |
| C33 | Reads change no row, record or later value. (HIII-08, AC 33) | proven | `reads::reads_change_nothing` |
| C34 | An action now lands at `(t, n + 1)`. (HIII-09, AC 34) | proven | `actions_at::an_action_now_lands_at_the_next_microstep` |
| C35 | An action later lands at microstep 0 of its time. (HIII-09, AC 35) | proven | `actions_at::an_action_later_lands_as_one_given_before_the_run` |
| C36 | A structural set while suspended is `E0803`. (HIII-09, AC 36) | proven | `actions_at::a_structural_set_while_suspended_is_e0803` |
| C37 | Before the run a read gives params and carriers and refuses a node with `P0012`. (HIII-08, AC 37) | proven | `reads::a_read_before_the_run_gives_params_and_carriers` |
| C38 | A continued run keeps time, queue, state and history. (HIII-10, AC 38) | proven | `sequencing::a_continued_run_keeps_its_queue_and_state` |
| C39 | A continuation commits no initial value and fires neither `changed()` nor `init()`. (HIII-10, AC 39) | proven | `live::a_continued_run_commits_no_initial_value` |
| C40 | `is_static()` is false in a continuation. (HIII-10, AC 40) | proven | `sequencing::a_continued_run_is_not_static` |
| C41 | A settle commit of the old stop lands at the first time point after it. (HIII-10, AC 41) | proven | `protocol_pause::settle_commits_wait_for_the_first_point_after_the_stop` |
| C42 | A set or a drive between the two runs is a commit at the old stop. (HIII-10, AC 42) | proven | `sequencing::an_action_between_two_runs_is_a_commit` |
| C43 | A continuation to a stop not later is `E0806`. (HIII-10, AC 43) | proven | `sequencing::a_stop_not_later_is_e0806` |
| C44 | A run that failed or that a record finished is not continued: `P0012`. (HIII-10, AC 44) | proven | `sequencing::a_finished_or_failed_run_is_not_continued` |
| C45 | A continued run equals the run in one go with `t1` a time point. (HIII-11, AC 45) | proven | `continuation::a_continued_rc_is_the_run_in_one_go` |
| C46 | The default largest step is the new stop over 100. (HIII-11, AC 46) | proven | `continuation::the_default_step_follows_the_new_stop` |
| C47 | A continued grid repeats no row and has every cell, the flow of a term at the first new step included. (HIII-11, AC 47) | proven | `observe::a_continued_grid_repeats_no_row_and_misses_no_cell` |
| C48 | `op` at the last instant keeps the time and the queue and starts from the final solution. (HIII-12, AC 48) | proven | `last_instant::an_operating_point_keeps_the_time_and_the_queue` |
| C49 | `dc` sweeps from the discrete state of the instant. (HIII-12, AC 49) | proven | `last_instant::a_dc_sweep_starts_from_the_instant` |
| C50 | `ac` linearizes around the solution of the instant: the closed form of the diode. (HIII-12, AC 50) | proven | `last_instant::ac_linearizes_a_ramped_diode` |
| C51 | `is_static()` is false in each of the four. (HIII-12, AC 51) | proven | `last_instant::no_analysis_there_is_static` |
| C52 | `ac` at the last instant of `tran_rc` agrees with ngspice. (HIII-12, AC 52) | proven | `last_instant::ac_at_the_last_instant_of_tran_rc_agrees_with_ngspice` |
| C53 | `noise` at the last instant gives `4kT` times the parallel resistance. (HIII-12, AC 53) | proven | `last_instant::noise_of_a_divider_is_the_closed_form` |
| C54 | A continuation after an analysis, or a failed one, gives the bytes of one without it. (HIII-13, AC 54) | proven | `last_instant::a_continuation_after_it_is_byte_equal` |
| C55 | Another analysis is `P0010`, another state `P0012`. (HIII-12, AC 55) | proven | `last_instant::another_analysis_or_state_is_refused` |
| C56 | `set` and `drive` do what the four old calls did, with their codes. (HIII-16, AC 56) | proven | `actions_at::one_set_and_one_drive_replace_four_calls` |
| C57 | The state is one of four, with its instant. (HIII-16, AC 57) | proven | `sequencing::the_state_follows_the_run` |
| C58 | A call the state does not take is `P0012` and changes nothing. (HIII-16, AC 58) | proven | `sequencing::each_state_refuses_what_it_does_not_take` |
| C59 | `run` gives the table of `run_until` with no wait and no stop, for every analysis. (HIII-16, AC 59) | proven | `sequencing::run_is_run_until_with_nothing` |
| C60 | A wait or a stop on another analysis is `P0010`. (HIII-16, AC 60) | proven | `sequencing::a_wait_on_another_analysis_is_p0010` |
| C61 | Each failure with a code gives it, and the circuit is reached through `advanced`. (HIII-21, AC 61) | proven | `codes::each_failure_gives_its_code` |
| C62 | The rows the sink got are the table. (HIII-17, AC 62) | proven | `observe::the_sink_gets_the_rows_of_the_table` |
| C63 | Progress has the instant, the stop and the count of accepted steps. (HIII-17, AC 63) | proven | `observe::progress_counts_the_accepted_steps` |
| C64 | A cancel suspends the run, and it goes on once the token is reset. (HIII-17, AC 64) | proven | `observe::a_cancelled_run_is_resumed` |
| C65 | A suspended session goes on in another thread. (HIII-19, AC 65) | proven | `sequencing::a_suspended_session_moves_to_another_thread` |
| C66 | A run started with a wait, a stop or a force is not fused, says so, and gives the same table. (HIII-20, AC 66) | proven | `sequencing::an_interactive_run_is_not_fused` |
| C67 | A carrier wait or force in a run started fused is `P0014`. (HIII-20, AC 67) | proven | `waits::a_carrier_wait_in_a_fused_run_is_p0014` |
| C68 | Python has the same calls and stops at the same bits. (HIII-18, AC 68) | proven | `test_a_crossing_stops_where_the_rust_host_stops` |
| C69 | Ctrl-C raises `KeyboardInterrupt` and the run can go on. (HIII-18, AC 69) | proven | `test_an_interrupt_leaves_a_run_that_goes_on` |
| C70 | A sink that calls its session gets `HostError`. (HIII-18, AC 70) | proven | `test_a_sink_that_calls_the_session_is_refused` |
| C71 | S1 is within every limit of SPEC §10. (HIII-14, AC 71) | proven | `startup::the_start_up_is_within_the_limits_of_s1`; test read, not run again here: it takes 20 to 30 minutes |
| C72 | The sequence runs on a small design by default. (HIII-14, AC 72) | proven | `mode_sequence::a_small_start_up_is_sequenced_by_the_host`; named test read, not run again here |
| C73 | The specification holds the three answers and the codes, and no `await` sketch. (HIII-15, AC 73) | proven | the command of the check, exits 0 |
| C74 | `GAPS.md` lists nothing this feature delivered. (HIII-15, AC 74) | proven | the command of the check, exits 0 |
| C75 | The sequence of the Book prints its output. (HIII-15, AC 75) | proven | `host::the_sequence_of_the_chapter_prints_its_output`; named test read, not run again here |
