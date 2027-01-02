# Host Analyses: verification for 0.6.0

Judged on 2027-01-02 on `b064c8bd1` (release 0.5.1, the same commit as `main`) by an agent that wrote none of the feature. Nothing was
repaired and no tolerance or assertion was touched. Trials ran on the released Linux binary of v0.5.1 and on a wheel built from the same commit;
then the targets that hold most of the named tests were run one by one. One row for each check of `tasks.md`, which are one or two for each criterion.

"Proven" means: the named test exists and was read, asserts the value or the code of the criterion, and calls what only this feature gives, so it
fails without it. Where a row says the test was not run again here, the verdict rests on reading it.

**Result**: 73 of 73 checks proven (2 of them by a test read and not run again here), 0 unproven, 0 partly, 0 missing, 0 overtaken.

## What was tried by hand

- `sp` of `sp_lpf` with its ports in reverse order and impedances 50 and 75 ohm agrees with the admittance matrix converted by hand, in every printed digit of the four entries at 1 MHz. One port gives `S11` alone.
- `fourier` on a transient and on a `pss`; the fundamental of `pss_rc` is 0.34191, closed form 0.34191. `Fourier.of` over the run's table is equal to the run's own table in Python.
- `i(<instance>)` in a transient, `ac` and `sens`: the divider gives -6.25e-7 A/ohm twice, as the closed form.
- The Python table and the command line's CSV are equal bit for bit: 1501 rows of `four_diode` with a gradient, and 31 rows of `sp_lpf`.
- Refused by name, each with its key: `z0` of 0, -50, NaN, infinity, three for two ports; no ports, a port twice (also by another name of its node), `gnd`, an instance as a port; `fourier` of 0 and NaN, `harmonics` of 0 and 100, `harmonics` alone, a period longer than the run or the orbit, `disto`, keys of another analysis, a print that `sp` has not.

## Faults found, the silent ones first

1. **Silent: a fundamental that does not fit the orbit of a `pss`.** `pss_rc` has a period of 4 us. With `fourier = 3e5` (4 us is 1.2 of its periods) the run exits 0 and prints THD 21.8 %, where the signal has 12.9 %. The orbit is known to repeat every 4 us, so the run can tell that the window holds no whole number of periods of the signal. No criterion asks for it: AC 12 of the Fourier story refuses only a fundamental period longer than the orbit. On a transient the same is ngspice's behaviour and the user's business.
2. **`i(c)` of a capacitor held at time 0 is 0 while the resistor in series carries 1 mA** (`tran_rc`, first row). `ddt` is 0 at the first instant; the row after it is right. Kirchhoff's law does not hold on that printed row and nothing says so.

## Criterion by criterion

| Check | Criterion | Verdict | Proof |
| --- | --- | --- | --- |
| C1 | An `sp` run gives `freq` and a magnitude and a phase per entry of the matrix, row-major, one row per frequency. (HAN-01, AC 1) | proven | `scattering::an_sp_run_gives_a_frequency_and_a_magnitude_and_phase_per_entry` |
| C2 | One `z0` is used for every port. (HAN-01, AC 2) | proven | `request::tests::one_z0_is_used_for_every_port` |
| C3 | A list of `z0` gives each port its own. (HAN-01, AC 3) | proven | `request::tests::a_z0_list_gives_each_port_its_own` |
| C4 | `z0` not given is 50 for every port. (HAN-01, AC 4) | proven | `request::tests::z0_not_given_is_50_for_every_port` |
| C5 | With more than 9 ports each entry is named `S<i>_<j>`. (HAN-01, AC 5) | proven | `table::scattering::tests::ten_ports_name_each_entry_with_an_underscore` |
| C6 | An operating-point variable printed by an `sp` run is a column after the matrix. (HAN-01, AC 6) | proven | `scattering::an_operating_point_variable_prints_after_the_matrix` |
| C7 | Any other `print` entry of an `sp` run is `E0801`. (HAN-01, AC 7) | proven | `scattering::a_print_entry_that_is_no_operating_point_variable_is_e0801` |
| C8 | A port ties its node to `gnd` through its `z0` at the operating point: 1 mA into 50 ohm reads 0.05 V. (HAN-01, AC 8) | proven | `scattering::a_port_ties_its_node_to_ground_through_z0_at_the_operating_point` |
| C9 | `sp` without `ports`, or with none, is `P0010` naming the key. (HAN-02, AC 9) | proven | `request::tests::sp_without_ports_is_p0010` |
| C10 | A port that names nothing is `E0801`. (HAN-02, AC 10) | proven | `scattering::a_port_that_names_nothing_is_e0801` |
| C11 | A port that is not one analog node, or is `gnd`, is `P0010`. (HAN-02, AC 11) | proven | `scattering::a_port_that_is_not_one_analog_node_is_p0010` |
| C12 | Two ports on one node, by one path or two, are `P0010` naming both. (HAN-02, AC 12) | proven | `scattering::two_ports_on_one_node_are_p0010` |
| C13 | A `z0` that is not positive, or a list of the wrong length, is `P0010`. (HAN-02, AC 13) | proven | `request::tests::a_z0_not_positive_or_of_the_wrong_length_is_p0010` |
| C14 | A key `sp` does not read is `P0010` naming the key and `sp`. (HAN-02, AC 14) | proven | `request::tests::a_key_sp_does_not_read_is_p0010` |
| C15 | A solve that fails names `sp`, the frequency and the port. (HAN-02, AC 15) | proven | `scattering_fault::a_failed_solve_names_the_frequency_and_the_port` |
| C16 | The command line prints the header, the table and writes the CSV of an `sp` run. (HAN-03, AC 16) | proven | `analyses::sp_prints_its_header_and_table_and_writes_the_csv` |
| C17 | `sp_lpf` agrees with its closed form at four frequencies, magnitude and phase of the four entries. (HAN-04, AC 17) | proven | `scattering::sp_lpf_agrees_with_its_closed_form` |
| C18 | `sp_lpf` agrees with ngspice's `.sp` under `AC_MAGNITUDE` and `AC_PHASE`. (HAN-04, AC 18) | proven | `sp::sp_lpf` |
| C19 | With the ngspice comparison disabled the twin still runs and the skip line is printed. (HAN-04, AC 19) | proven | `sp::sp_lpf_runs_and_prints_the_skip_line_without_ngspice` |
| C20 | A transient with `fourier` gives one table per printed analog signal, in print order, rows 0 to `harmonics`. (HAN-05, AC 1) | proven | `fourier_runs::a_transient_with_fourier_gives_a_table_per_printed_analog_signal` |
| C21 | The table is ngspice's computation: the last period, 200 points, linear interpolation, the sums of `CKTfour`. (HAN-05, AC 2) | proven | `fourier::three_tones_on_the_grid_give_their_magnitudes_and_phases`, `fourier::uneven_samples_are_interpolated_onto_the_grid` |
| C22 | `print_step`, `from` and a table file do not change a harmonic, and the window holds one period of steps. (HAN-05, AC 3) | proven | `fourier_runs::print_step_from_and_a_table_file_do_not_change_a_harmonic`, `session::fourier_window::tests::the_window_keeps_one_period_of_steps` |
| C23 | A `pss` run with `fourier` transforms its orbit. (HAN-05, AC 4) | proven | `fourier_runs::a_pss_run_transforms_its_orbit` |
| C24 | `harmonics` not given is 9. (HAN-05, AC 5) | proven | `request::tests::harmonics_not_given_is_9` |
| C25 | A discrete carrier and a param get no Fourier table. (HAN-05, AC 6) | proven | `fourier_runs::a_discrete_carrier_and_a_param_get_no_table` |
| C26 | `Fourier::of` over a run's table gives the table the run key gives. (HAN-05, AC 7) | proven | `fourier_runs::the_library_function_and_the_run_key_give_the_same_table` |
| C27 | The command line prints one `fourier` block per signal after the table, and after the `wrote` line with `--csv`. (HAN-05, AC 8) | proven | `analyses::a_fourier_run_prints_a_block_per_signal_after_the_table`, `analyses::a_fourier_run_with_csv_prints_its_blocks_after_the_wrote_line` |
| C28 | A `fourier` that is not positive, or `harmonics` outside 1 to 99, is `P0010`. (HAN-06, AC 9) | proven | `request::tests::a_fourier_not_positive_or_harmonics_outside_1_to_99_is_p0010` |
| C29 | `harmonics` without `fourier` is `P0010` naming both. (HAN-06, AC 10) | proven | `request::tests::harmonics_without_fourier_is_p0010` |
| C30 | A transient that keeps less than one period is `P0010`. (HAN-06, AC 11) | proven | `request::tests::a_transient_shorter_than_one_period_is_p0010` |
| C31 | A Fourier period longer than the `pss` period is `P0010`. (HAN-06, AC 12) | proven | `request::tests::a_fourier_period_longer_than_the_pss_period_is_p0010` |
| C32 | `fourier` on an analysis other than `transient` and `pss` is `P0010`. (HAN-06, AC 13) | proven | `request::tests::fourier_on_another_analysis_is_p0010` |
| C33 | `Fourier::of` of a signal that is no column is `E0801`. (HAN-06, AC 14) | proven | `fourier::a_signal_that_is_no_column_is_e0801` |
| C34 | `Fourier::of` of a column that is not real, or of a table shorter than a period, is `P0010`. (HAN-06, AC 15) | proven | `fourier::a_column_that_is_not_real_or_a_short_table_is_p0010` |
| C35 | A `finish` inside the first period fails the run with `P0010`. (HAN-06, AC 16) | proven | `fourier_runs::a_finish_inside_the_first_period_is_p0010` |
| C36 | `Fourier::of` on ngspice's samples agrees with ngspice's `.four` on every row and the THD. (HAN-07, AC 17) | proven | `fourier::four_grid_agrees_with_ngspice_on_ngspice_samples` |
| C37 | `four_diode` agrees with ngspice's `.four` on harmonics 1 to 5 and the THD. (HAN-07, AC 18) | proven | `fourier::four_diode_agrees_with_ngspice_on_five_harmonics_and_thd` |
| C38 | `hd2` and `hd3` are harmonics 2 and 3 over harmonic 1, in percent. (HAN-08, AC 1) | proven | `fourier::hd2_and_hd3_are_the_second_and_third_harmonics_in_percent` |
| C39 | `hd3` is NaN under 3 harmonics, and `hd2` under 2. (HAN-08, AC 2) | proven | `fourier::hd3_and_hd2_are_nan_when_their_rows_do_not_exist` |
| C40 | Intermodulation products fall on their harmonic rows. (HAN-08, AC 3) | proven | `fourier::intermodulation_products_fall_on_their_rows` |
| C41 | A signal with no fundamental has NaN in every normalized value, `thd`, `hd2`, `hd3`. (HAN-08, AC 4) | proven | `fourier::a_constant_signal_has_no_fundamental` |
| C42 | `analysis = "disto"` is `P0010` naming `fourier`. (HAN-08, AC 5) | proven | `request::tests::disto_is_refused_naming_fourier` |
| C43 | The `pss_rc` orbit has the harmonics of its analytic orbit. (HAN-08, AC 6) | proven | `fourier_runs::the_pss_rc_orbit_has_the_harmonics_of_its_analytic_orbit` |
| C44 | The metadata lists every operating-point variable with its path and type, in order. (HAN-10, AC 1) | proven | `metadata::operating_point_variables_are_listed_in_instance_order_with_their_types` |
| C45 | A shadowing analog `let` is listed under `.analog.`. (HAN-10, AC 2) | proven | `metadata::a_shadowing_analog_let_is_listed_under_analog` |
| C46 | `piperine info` prints the table `opvars` after `aliases`. (HAN-10, AC 3) | proven | `info::info_prints_the_opvars_table_after_aliases` |
| C47 | Every listed path prints. (HAN-10, AC 4) | proven | `metadata::every_listed_operating_point_variable_prints` |
| C48 | A design without variables lists none. (HAN-10, AC 5) | proven | `metadata::a_design_without_variables_lists_none` |
| C49 | `piperine info` prints an empty `opvars` table for it. (HAN-10, AC 5) | proven | `info::info_prints_an_empty_opvars_table` |
| C50 | A Python `sp` session returns the table the Rust host gives. (HAN-15, AC 1) | proven | `test_an_sp_session_returns_the_s_matrix` |
| C51 | A Python session with `fourier` gives each signal's table in `outcome.fourier`. (HAN-15, AC 2) | proven | `test_a_fourier_session_gives_a_table_per_signal_in_its_outcome` |
| C52 | `piperine.Fourier.of` gives the run key's table. (HAN-15, AC 3) | proven | `test_fourier_of_a_table_is_the_run_keys_table` |
| C53 | Python gives `session.outcome` and `Metadata.operating_point_variables`. (HAN-15, AC 4) | proven | `test_metadata_lists_the_operating_point_variables`, `test_the_outcome_holds_noise_fourier_and_statistics` |
| C54 | Every public item is a row of `host_surface.tsv`. (HAN-15, AC 5) | proven | `test_the_checked_in_table_covers_the_installed_host_surface` |
| C55 | `docs/spec/` lists the four keys and `sp`. (HAN-12, AC 3) | proven | the command of the check, exits 0 |
| C56 | `Session::outcome` gives a `RunOutcome` with its five sections. (HAN-13, AC 1) | proven | `outcome::a_session_gives_one_outcome_with_its_five_sections` |
| C57 | Before a run the outcome holds only the fusion report of the open. (HAN-13, AC 2) | proven | `outcome::before_a_run_the_outcome_holds_only_the_fusion_report` |
| C58 | A noise run and a transient fill their sections. (HAN-13, AC 3) | proven | `outcome::a_noise_run_and_a_transient_fill_their_sections` |
| C59 | `Session` offers none of the four getters. (HAN-13, AC 4) | proven | the command of the check, exits 0 |
| C60 | A transient prints `i(<instance>)` of a branch that is no potential source, on its grid. (HAN-14, AC 1) | proven | `flow_terms::a_transient_prints_i_of_an_instance_on_its_grid` |
| C61 | A `pss` prints it over the orbit. (HAN-14, AC 2) | proven | `flow_terms::a_pss_prints_i_of_an_instance_over_the_orbit` |
| C62 | An `ac` run prints its magnitude and phase. (HAN-14, AC 3) | proven | `flow_terms::an_ac_run_prints_the_magnitude_and_phase_of_i` |
| C63 | A `sens` run prints its sensitivity to each param. (HAN-14, AC 4) | proven | `flow_terms::a_sens_run_prints_the_sensitivity_of_i` |
| C64 | The divider's current has its closed-form sensitivities. (HAN-14, AC 5) | proven | `flow_terms::the_divider_current_has_its_closed_form_sensitivities` |
| C65 | In a transient `i(r1)` is the resistor's voltage over its resistance at every row. (HAN-14, AC 6) | proven | `flow_terms::i_of_a_resistor_is_its_voltage_over_its_resistance_in_a_transient` |
| C66 | In `ac` the phasor of `i(r1)` is the resistor's voltage phasor over its resistance. (HAN-14, AC 6) | proven | `flow_terms::i_of_a_resistor_is_its_voltage_over_its_resistance_in_ac` |
| C67 | `GAPS.md` lists neither H14 nor S-parameters, Fourier and distortion under H2. (HAN-12, AC 4) | proven | the command of the check, exits 0 |
| C68 | Every bound Python operation has its row and its test. (HAN-15, AC 5) | proven | `test_every_bound_operation_has_a_matrix_row_and_a_real_test` |
| C69 | A run with `fourier` that prints no analog signal gives no table. (HAN-05, AC 6) | proven | `fourier_runs::a_run_that_prints_no_analog_signal_gives_no_table` |
| C70 | `noise`, `tf` and `pz` keep their refusal of a flow term. (HAN-14, AC 1) | proven | `flow_terms::noise_tf_and_pz_keep_their_refusal_of_a_flow_term` |
| C71 | Every twin prints the bytes it printed before, and `sp_lpf` prints its matrix. (HAN-03, AC 16) | proven | `analyses::sp_prints_its_header_and_table_and_writes_the_csv`, `every_twin_prints_the_bytes_it_printed_before_the_move`; the released binary prints the recorded bytes of all 26 twins, compared by hand |
| C72 | The Book's command-line chapter shows an `sp` run, a `fourier` run and the `opvars` table, each held to the binary. (HAN-12, AC 1) | proven | `cli::the_sp_run_of_the_chapter_prints_its_s_matrix`, `cli::the_fourier_run_of_the_chapter_prints_its_harmonics`, `cli::info_of_the_chapter_lists_its_operating_point_variables`; named test read, not run again here |
| C73 | The Book's host chapter shows the outcome read in Rust and in Python. (HAN-12, AC 2) | proven | `host::the_outcome_of_the_chapter_holds_its_fourier_tables`; named test read, not run again here |
