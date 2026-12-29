//! Scope: where the library's sources apply the factor of source stepping (`source_scale()`): ngspice-47 multiplies by
//! `CKTsrcFact` in a transient's operating point only (`asrcload.c` line 58 and `vsrcload.c` line 469, `MODETRANOP`), and
//! the DC value of an independent source in the operating point and the sweep (`vsrcload.c` line 82). The scan is the
//! guard; the behaviour is held by `the_sources_step_in_a_transient_operating_point_and_their_dc_elsewhere` of the parity,
//! which solves both operating points at a forced source scale.

/// The texts of the library files whose use of the stepping factor is held.
struct SteppingSources;

impl SteppingSources {
    /// The behavioural sources.
    const BEHAVIORAL: &'static str = include_str!("../../std/spice/source/behavioral.msl");

    /// The independent voltage source.
    const VOLTAGE: &'static str = include_str!("../../std/spice/source/voltage_source.msl");

    /// The independent current source.
    const CURRENT: &'static str = include_str!("../../std/spice/source/current_source.msl");

    /// Holds an independent source: its DC value steps outside a transient and its waveform under the guard.
    fn assert_independent(text: &str) {
        let calls = Self::calls(text);
        assert_eq!(calls.len(), 2, "the DC value of the operating point and the guarded waveform: {calls:?}");
        assert!(calls.iter().any(|line| line.contains(Self::GUARD)), "the waveform of a transient steps under the guard: {calls:?}");
        assert!(calls.iter().any(|line| line.contains("dc.unwrap_or(0.0) * source_scale()")), "the DC value steps outside a transient: {calls:?}");
    }

    /// The statements of `text` that call `source_scale()`, code only, one entry for each call. The formatter breaks a
    /// statement over lines, so a statement is the text between two `;`, its whitespace collapsed to single spaces.
    fn calls(text: &str) -> Vec<String> {
        let code: Vec<&str> = text.lines().filter(|line| !line.trim_start().starts_with("//")).collect();
        let collapsed = code.join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
        let mut calls = Vec::new();
        for statement in collapsed.split(';').filter(|statement| statement.contains("source_scale()")) {
            for _ in statement.matches("source_scale()") {
                calls.push(statement.trim().to_string());
            }
        }
        calls
    }

    /// The guard every use of the factor in a transient's waveform or expression is written under.
    const GUARD: &'static str = "analysis(Analysis::Transient) && is_static()";
}

#[test]
fn a_behavioral_source_is_stepped_in_a_transient_operating_point_only() {
    let calls = SteppingSources::calls(SteppingSources::BEHAVIORAL);
    assert_eq!(calls.len(), 4, "one use for each of the four sources: {calls:?}");
    assert!(calls.iter().all(|line| line.contains(SteppingSources::GUARD)), "every use is under the guard of `MODETRANOP`: {calls:?}");
}

#[test]
fn a_voltage_source_is_stepped_in_a_transient_operating_point_and_its_dc_elsewhere() {
    SteppingSources::assert_independent(SteppingSources::VOLTAGE);
}

#[test]
fn a_current_source_is_stepped_in_a_transient_operating_point_and_its_dc_elsewhere() {
    SteppingSources::assert_independent(SteppingSources::CURRENT);
}
