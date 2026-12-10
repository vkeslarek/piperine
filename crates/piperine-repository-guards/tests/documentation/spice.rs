//! The guards of the SPICE model library `std::spice`: the notice, its header and its sentence. Each guard is shown on a
//! violating input and a clean one, and then run over the library as it is.

/// The notice of ngspice-47's `COPYING`, the 'Modified BSD' section, as ngspice gives it.
const NGSPICE_LICENCE: &str = "Copyright 1985 - 2018, Regents of the University of California and others

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice,
this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
this list of conditions and the following disclaimer in the documentation
and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its
contributors may be used to endorse or promote products derived from this
software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS \"AS IS\"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.";

/// The notice of the library: the licence and an empty list of derived files.
const LIST_HEADING: &str = "Files this library derives from:";

mod notice {
    use super::{LIST_HEADING, NGSPICE_LICENCE};
    use piperine_repository_guards::{SpiceNoticeRules, SpiceSource};

    /// A notice that holds the licence and lists `files`.
    struct NoticeText;

    impl NoticeText {
        /// The licence, the heading and one entry per file.
        fn listing(files: &[&str]) -> String {
            let entries: String = files.iter().map(|file| format!("- {file}\n")).collect();
            format!("Notice\n\n{NGSPICE_LICENCE}\n\n{LIST_HEADING}\n{entries}")
        }
    }

    /// A model file: the header over `files`, then a module whose description ends with the sentence over `files`.
    struct ModelText;

    impl ModelText {
        /// The file of a clean model.
        fn clean(files: &str) -> String {
            format!("// Derived from ngspice-47: {files}.\n{}\n\n/// A resistor.\n/// From ngspice-47 `{files}`; see `std/spice/NOTICE`.\npub module Resistor(p: Electrical, n: Electrical) {{ r: f64 = 1k; }}\n", SpiceNoticeRules::HEADER_LICENCE)
        }
    }

    #[test]
    fn the_notice_of_ngspice_and_the_library_files_pass_the_rules() {
        // a clean library: the notice lists the file the model names, the header and the sentence are as fixed
        let notice = NoticeText::listing(&["src/spicelib/devices/res/resload.c"]);
        let sources = [SpiceSource::new("passive.msl", &ModelText::clean("src/spicelib/devices/res/resload.c")), SpiceSource::new("mod.msl", "pub mod passive;\n")];
        assert_eq!(SpiceNoticeRules::violations(&sources, &notice, NGSPICE_LICENCE), Vec::<String>::new());
    }

    #[test]
    fn a_notice_without_the_terms_or_the_list_is_refused() {
        let altered = NGSPICE_LICENCE.replace("Redistribution and use", "Use");
        let found = SpiceNoticeRules::violations(&[], &format!("Notice\n\n{altered}\n\n{LIST_HEADING}\n"), NGSPICE_LICENCE);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("Modified BSD notice verbatim"), "{found:?}");
        let found = SpiceNoticeRules::violations(&[], &format!("Notice\n\n{NGSPICE_LICENCE}\n"), NGSPICE_LICENCE);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains(LIST_HEADING), "{found:?}");
    }

    #[test]
    fn a_model_file_without_the_header_is_refused() {
        let notice = NoticeText::listing(&["a.c"]);
        let without = ModelText::clean("a.c").lines().skip(2).collect::<Vec<_>>().join("\n");
        let found = SpiceNoticeRules::violations(&[SpiceSource::new("passive.msl", &without)], &notice, NGSPICE_LICENCE);
        assert_eq!(found.len(), 2, "both lines of the header are missing: {found:?}");
        assert!(found.iter().all(|line| line.contains("passive.msl")), "{found:?}");
        let licence_only = ModelText::clean("a.c").replace(SpiceNoticeRules::HEADER_LICENCE, "// Copyright someone");
        let found = SpiceNoticeRules::violations(&[SpiceSource::new("passive.msl", &licence_only)], &notice, NGSPICE_LICENCE);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("licence line"), "{found:?}");
    }

    #[test]
    fn a_module_whose_description_does_not_name_its_source_and_the_notice_is_refused() {
        let notice = NoticeText::listing(&["a.c"]);
        let sentence = "/// From ngspice-47 `a.c`; see `std/spice/NOTICE`.\n";
        for (what, text) in [
            ("no description", ModelText::clean("a.c").replace("/// A resistor.\n", "").replace(sentence, "")),
            ("a description with no sentence", ModelText::clean("a.c").replace(sentence, "")),
            ("a sentence that does not name the notice", ModelText::clean("a.c").replace("`a.c`; see `std/spice/NOTICE`.", "`a.c`.")),
        ] {
            let found = SpiceNoticeRules::violations(&[SpiceSource::new("passive.msl", &text)], &notice, NGSPICE_LICENCE);
            assert_eq!(found.len(), 1, "{what}: {found:?}");
            assert!(found[0].contains("module `Resistor`"), "{what}: {found:?}");
        }
        let behind_attribute = ModelText::clean("a.c").replace("pub module", "#[doc = \"x\"]\npub module");
        assert!(SpiceNoticeRules::violations(&[SpiceSource::new("passive.msl", &behind_attribute)], &notice, NGSPICE_LICENCE).is_empty(), "an attribute between the description and the module is skipped");
    }

    #[test]
    fn a_file_the_notice_does_not_list_is_refused_in_the_header_and_in_the_sentence() {
        let notice = NoticeText::listing(&["a.c"]);
        let found = SpiceNoticeRules::violations(&[SpiceSource::new("passive.msl", &ModelText::clean("b.c"))], &notice, NGSPICE_LICENCE);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found.iter().all(|line| line.contains("`b.c`") && line.contains("does not list")), "{found:?}");
        let several = SpiceNoticeRules::violations(&[SpiceSource::new("passive.msl", &ModelText::clean("a.c, b.c"))], &notice, NGSPICE_LICENCE);
        assert_eq!(several.len(), 2, "each file is checked: {several:?}");
    }

    #[test]
    fn a_namespace_file_needs_no_header_but_a_module_in_it_needs_the_sentence() {
        let notice = NoticeText::listing(&[]);
        assert!(SpiceNoticeRules::violations(&[SpiceSource::new("bipolar/mod.msl", "pub mod bjt;\n")], &notice, NGSPICE_LICENCE).is_empty());
        let found = SpiceNoticeRules::violations(&[SpiceSource::new("mod.msl", "module Stray() {}\n")], &notice, NGSPICE_LICENCE);
        assert_eq!(found.len(), 1, "{found:?}");
    }

    #[test]
    fn the_standard_librarys_spice_namespace_carries_the_notice() {
        let notice = SpiceNoticeRules::notice_of_workspace();
        let found = SpiceNoticeRules::violations(&SpiceSource::of_workspace(), &notice, NGSPICE_LICENCE);
        assert!(found.is_empty(), "{found:#?}");
    }
}
