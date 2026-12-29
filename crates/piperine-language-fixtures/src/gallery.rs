//! The gallery fences of Appendices D, E and F, the models their sections take from other parts of the specification, and
//! the root file the two make: what the checks of `piperine-language` and the runs of `piperine-api` read alike.

use std::path::PathBuf;

use crate::spec_corpus::{BlockClass, SpecBlock, SpecCorpus};

/// One gallery section and what its fences are assembled with.
pub struct GalleryRow {
    /// The section, `D.1` for the first of Appendix D.
    pub section: &'static str,
    /// The fixture models appended to its fence.
    pub fixtures: &'static [&'static str],
    /// The `std` items it must reference at least, by qualified name.
    pub std_items: &'static [&'static str],
}

impl GalleryRow {
    /// One row for each gallery section.
    pub const ALL: [GalleryRow; 18] = [
        GalleryRow { section: "D.1", fixtures: &[], std_items: &["carriers::Electrical", "carriers::Bit"] },
        GalleryRow { section: "D.2", fixtures: &[], std_items: &["carriers::Bit", "analog::normal"] },
        GalleryRow { section: "D.3", fixtures: &[], std_items: &["analog::idtmod", "analog::above"] },
        GalleryRow { section: "D.4", fixtures: &[], std_items: &["analog::transition", "carriers::Electrical"] },
        GalleryRow { section: "D.5", fixtures: &[], std_items: &["carriers::Electrical", "values::impl Bit.rise"] },
        GalleryRow { section: "D.6", fixtures: &["Capacitor"], std_items: &["carriers::Electrical", "carriers::Bit"] },
        GalleryRow { section: "E.1", fixtures: &[], std_items: &["carriers::Bit", "values::impl Bit.rise", "values::impl Bit.fall"] },
        GalleryRow { section: "E.2", fixtures: &[], std_items: &["carriers::Bit"] },
        GalleryRow { section: "E.3", fixtures: &[], std_items: &["carriers::Bit", "values::impl Bit.rise"] },
        GalleryRow { section: "E.4", fixtures: &["Tx"], std_items: &["carriers::Bit"] },
        GalleryRow { section: "E.5", fixtures: &[], std_items: &["carriers::Bit", "values::impl Bit.rise"] },
        GalleryRow { section: "E.6", fixtures: &["Stream"], std_items: &["carriers::Bit", "values::impl Bit.rise"] },
        GalleryRow { section: "E.7", fixtures: &[], std_items: &["carriers::Bit", "nets::Driven", "nets::Pullup"] },
        GalleryRow { section: "F.1", fixtures: &["SampleHold", "Comparator"], std_items: &["carriers::Electrical", "carriers::Bit"] },
        GalleryRow { section: "F.2", fixtures: &["Resistor", "Capacitor", "Vco"], std_items: &["carriers::Electrical", "values::impl Bit.rise"] },
        GalleryRow { section: "F.3", fixtures: &["Cell", "Dram1T1C", "MemoryBank", "Capacitor", "RSwitch"], std_items: &["carriers::Bit", "carriers::Electrical"] },
        // the three nets of F.4 are three fences of one section: each declares its own nature and modules and places a `Bit` input
        GalleryRow { section: "F.4", fixtures: &[], std_items: &["carriers::Bit"] },
        GalleryRow { section: "F.5", fixtures: &["Capacitor", "Switch"], std_items: &["carriers::Electrical", "carriers::Bit"] },
    ];
}

/// A gallery fence with its section: a fence of Appendix D, E or F.
pub struct Gallery {
    /// The section, `D.1` for the first of Appendix D.
    pub section: String,
    /// The fence.
    pub block: SpecBlock,
}

/// The gallery fences of the specification and the fixture models on disk.
pub struct GalleryText;

impl GalleryText {
    /// The directory of the fixture models, `tests/fixtures/gallery/` of `piperine-language`.
    pub fn fixture_directory() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../piperine-language/tests/fixtures/gallery")
    }

    /// The text of the specification's file `file`.
    pub fn spec_text(file: &str) -> String {
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec").join(file)).expect("spec file")
    }

    /// The nearest heading `## X.n` above each `rust` fence of Appendices D, E and F.
    pub fn galleries() -> Vec<Gallery> {
        let mut out = Vec::new();
        for block in SpecCorpus::corpus().into_iter().filter(|b| ["appendix_d", "appendix_e", "appendix_f"].iter().any(|p| b.file.starts_with(p))) {
            if block.class != BlockClass::Valid {
                continue;
            }
            let text = GalleryText::spec_text(&block.file);
            let section = text
                .lines()
                .take(block.line - 1)
                .filter_map(|l| l.strip_prefix("## "))
                .filter_map(|h| h.split_whitespace().next())
                .filter(|w| w.len() == 3 && w.as_bytes()[1] == b'.' && w.as_bytes()[0].is_ascii_uppercase() && w.as_bytes()[2].is_ascii_digit())
                .last()
                .unwrap_or_else(|| panic!("{}:{}: a gallery fence has a section heading above it", block.file, block.line))
                .to_string();
            out.push(Gallery { section, block });
        }
        out
    }

    /// The text of the fixture model `model`.
    pub fn fixture(model: &str) -> String {
        std::fs::read_to_string(GalleryText::fixture_directory().join(format!("{model}.msl"))).unwrap_or_else(|e| panic!("fixture {model}.msl: {e}"))
    }

    /// The root file of one gallery: the fence, then the fixtures of its row.
    pub fn assemble(fence: &str, fixtures: &[&str]) -> String {
        let mut text = fence.to_string();
        for model in fixtures {
            text.push('\n');
            text.push_str(&GalleryText::fixture(model));
        }
        text
    }

    /// The fixture models of the row of `section`.
    pub fn fixtures_of(section: &str) -> &'static [&'static str] {
        GalleryRow::ALL.iter().find(|r| r.section == section).unwrap_or_else(|| panic!("a row for {section}")).fixtures
    }
}
