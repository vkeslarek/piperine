//! Scope: the exceptions of the language are the ones the design lists, each stated as an exception in the section that owns
//! it (EXC-01 AC 1), and the forms that left the list are calls of `std` traits or type rules (EXC-01 AC 2).

use std::path::Path;

/// An exception of the design's list and the rule of the specification that states it.
struct StatedException {
    /// Its number in the design's list; the numbers of deleted exceptions are not given again.
    number: u32,
    /// The page of `docs/spec` that states it.
    page: &'static str,
    /// The rule that states it, as its bullet opens.
    rule: &'static str,
}

impl StatedException {
    /// The exceptions in force.
    const IN_FORCE: [StatedException; 11] = [
        StatedException { number: 1, page: "part_i_values.md", rule: "- **§3.2.8**" },
        StatedException { number: 2, page: "part_ii_carriers.md", rule: "- **§4 rule 13.**" },
        StatedException { number: 3, page: "part_iv_behavior.md", rule: "- **§14 rule 3**" },
        StatedException { number: 4, page: "part_i_values.md", rule: "- **§3 rule 10.**" },
        StatedException { number: 5, page: "part_i_values.md", rule: "- **§3.2.11**" },
        StatedException { number: 6, page: "part_i_values.md", rule: "- **§3.7.7**" },
        StatedException { number: 7, page: "part_i_values.md", rule: "- **§3.4.8**" },
        StatedException { number: 8, page: "part_iv_behavior.md", rule: "- **§14.6.2**" },
        StatedException { number: 9, page: "part_ii_carriers.md", rule: "- **§6 rule 5.**" },
        StatedException { number: 11, page: "part_iii_structure.md", rule: "- **§8.1.2**" },
        StatedException { number: 13, page: "part_ii_carriers.md", rule: "- **§6 rule 1.**" },
    ];

    /// The text at `path` of the repository.
    fn text(path: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path);
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    }

    /// The bullet of `page` that opens with `rule`, its lines joined by one space.
    fn rule(page: &str, rule: &str) -> String {
        let text = StatedException::text(&format!("docs/spec/{page}"));
        let mut lines = text.lines().skip_while(|line| !line.starts_with(rule));
        let first = lines.next().unwrap_or_else(|| panic!("{page} has no `{rule}`"));
        let rest = lines.take_while(|line| !line.starts_with("- **§") && !line.starts_with('#'));
        std::iter::once(first).chain(rest).map(str::trim).collect::<Vec<_>>().join(" ")
    }

    /// Whether `text` names exception `number`, bold or not.
    fn names(text: &str, number: u32) -> bool {
        let plain = text.replace("**", "").to_lowercase();
        let label = format!("exception {number}");
        plain.match_indices(&label).any(|(at, _)| !plain[at + label.len()..].starts_with(|next: char| next.is_ascii_digit()))
    }

    /// The numbers of the design's list that are in force, in order.
    fn listed() -> Vec<u32> {
        let design = StatedException::text(".specs/features/spec-closure/design.md");
        let section = design.lines().skip_while(|line| !line.starts_with("## Exceptions that remain")).skip(1).take_while(|line| !line.starts_with('#'));
        let rows = section.filter_map(|line| line.strip_prefix("| ")?.split_once(" | "));
        rows.filter(|(_, rest)| !rest.starts_with("**Deleted by")).filter_map(|(number, _)| number.parse().ok()).collect()
    }
}

#[test]
fn exc01_ac1_spec_state_thirteen_exceptions_design_exception_section() {
    let stated: Vec<u32> = StatedException::IN_FORCE.iter().map(|exception| exception.number).collect();
    assert_eq!(StatedException::listed(), stated, "the design's list is the complete list");
    for exception in &StatedException::IN_FORCE {
        let text = StatedException::rule(exception.page, exception.rule);
        assert!(StatedException::names(&text, exception.number), "{} states exception {}: {text}", exception.rule, exception.number);
    }
    // 10 (amendment A4) and 12 (SM-23) are deleted: no page states them as in force
    for page in ["part_i_values.md", "part_ii_carriers.md", "part_iii_structure.md", "part_iv_behavior.md", "part_v_execution.md", "part_vi_io.md", "part_vii_stdlib.md"] {
        let text = StatedException::text(&format!("docs/spec/{page}"));
        for number in [10, 12] {
            let left = text.lines().find(|line| StatedException::names(line, number) && !line.contains(&format!("Exception {number} is gone")));
            assert_eq!(left, None, "{page} still states exception {number}");
        }
    }
}

#[test]
fn exc01_ac2_spec_state_no_rule_own_option_event() {
    // each form, the rule that gives it, and the words that make it the call of a `std` trait or a rule of types
    let forms = [
        ("part_i_values.md", "- **§1.5.6**", "`&&` and `||` are the functions of `LogicalAnd` and `LogicalOr`"),
        ("part_iv_behavior.md", "- **§13 rule 1**", "`||` and `&&` are the functions of the traits `LogicalOr` and `LogicalAnd` of `std::traits`"),
        ("part_i_values.md", "- **§1.5.15**", "function of the trait `Try<T, R>`"),
        ("part_i_values.md", "- **§1.2.8**", "`Option<T>` is an ordinary enum of `std`"),
    ];
    for (page, rule, words) in forms {
        let text = StatedException::rule(page, rule);
        assert!(text.contains(words), "{rule} says `{words}`: {text}");
    }
    let library = StatedException::text("docs/spec/part_vii_stdlib.md");
    assert!(library.contains("No rule of the compiler, the checker, the elaborator or the transpiler names `Option`."), "§22.11 gives `Option` no rule of its own");
    // an event position is where a value of type `Event` stands: a type rule, and the code of the old special rule is gone
    let behavior = StatedException::text("docs/spec/part_iv_behavior.md");
    assert!(!behavior.contains("| `E0440` |"), "the event forms have no code of their own");
}
