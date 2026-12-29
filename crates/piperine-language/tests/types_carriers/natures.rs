//! The quantity keys of a nature's `Potential<Q>` and `Flow<Q>` impls (Part II §4 rule 5).

use piperine_language::elaboration::Elaborator;
use piperine_language_fixtures::pom::PomSource;

#[test]
fn diag04_ac3_quantity_key_nature_access_units_abstol_written() {
    // DIAG-04 AC 3 (CD-103): `UNITS` or `ABSTOL` written twice in one impl is `E0204`, never "the last one wins". A nature
    // has no `access` key (§4 rule 5): its probe name is the function that reads its quantity
    for repeated in ["const UNITS: str = \"W\";", "const ABSTOL: f64 = 1m;"] {
        let source = format!("nature E; impl Potential<Voltage> for E {{ const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; {repeated} }} module Top() {{ signal a: E; }}");
        let design = PomSource::with_core(&source);
        let found = Elaborator::new(&design).run("Top").expect_err("a key written twice");
        let codes: Vec<_> = found.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect();
        assert_eq!(codes.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0204"], "{repeated}: {codes:?}");
        assert!(codes[0].1.contains("is written twice"), "{codes:?}");
    }
}
