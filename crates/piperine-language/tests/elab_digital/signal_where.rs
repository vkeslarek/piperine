//! The `where` of a signal at elaboration (docs/spec part II §5.1.11): an initial value that fails it is `E0231` naming
//! the carrier and the value, over the params the body has, and a value it holds for elaborates.

use piperine_language_fixtures::elaboration::SourceElaboration;

/// The sources of the initial-value check.
struct InitialSource;

impl InitialSource {
    /// The one diagnostic `E0231` of `src`, whose message names the value and the carrier.
    fn refused(src: &str, value: &str, carrier: &str) {
        let found = SourceElaboration::run(src, "Top").expect_err("the initial value fails the `where`");
        assert_eq!(SourceElaboration::codes(&found), ["E0231"], "{src}");
        let message = &found[0].diagnostic.message;
        assert!(message.starts_with(&format!("the initial value {value} of the signal `")), "{message}");
        assert!(message.ends_with(&format!("{carrier}` fails its `where` (§5.1.11)")), "{message}");
    }
}

#[test]
fn chk01_ac3_initial_value_signal_fails_where_report_e0231() {
    InitialSource::refused("module Top() { signal code: Bit<u8> = 200 where code <= 168; }", "200", "code");
    // over a param at its default
    InitialSource::refused("module Top() { floor: u8 = 4; signal code: Bit<u8> = 2 where code >= floor; }", "2", "code");
    // in an instance, over the param its placement binds
    InitialSource::refused(
        "module Held() { limit: u8 = 168; signal code: Bit<u8> = 100 where code <= limit; }\nmodule Top() { let h = Held() { limit: 50 }; }",
        "100",
        "code",
    );
    // a value the `where` holds for, with and without a written initial value
    // `u8` has no `Default`: a carrier with no written value takes its value from (0, 0) on from its driver (§3.3.4)
    for body in ["signal code: Bit<u8> = 168 where code <= 168;", "signal code: Bit<u8> where code <= 168; code = 7u8;"] {
        SourceElaboration::ir(&format!("module Top() {{ {body} }}"), "Top");
    }
}

#[test]
fn chk01_ac3_initial_value_is_judged_over_the_params_each_instance_has() {
    // §5.1.11: a required param, bound by the placement
    let held = |limit: &str, placements: &str| format!("module Held() {{ limit: u8{limit}; signal code: Bit<u8> = 100 where code <= limit; }}\nmodule Top() {{ {placements} }}");
    SourceElaboration::ir(&held("", "let h = Held() { limit: 168 };"), "Top");
    InitialSource::refused(&held("", "let h = Held() { limit: 50 };"), "100", "Top.h.code");
    // a default the `where` is false for, which no instance takes, and one instance that does
    SourceElaboration::ir(&held(" = 50", "let h = Held() { limit: 168 };"), "Top");
    InitialSource::refused(&held(" = 50", "let h = Held() { limit: 168 }; let g = Held();"), "100", "Top.g.code");
    // a value forwarded from the parent's param
    let forwarded = |lim: u8| format!("module Held() {{ limit: u8 = 0; signal code: Bit<u8> = 100 where code <= limit; }}\nmodule Middle() {{ lim: u8; let h = Held() {{ limit: lim }}; }}\nmodule Top() {{ let m = Middle() {{ lim: {lim} }}; }}");
    SourceElaboration::ir(&forwarded(168), "Top");
    InitialSource::refused(&forwarded(50), "100", "Top.m.h.code");
}
