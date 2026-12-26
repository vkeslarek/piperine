//! The notice of the SPICE model library: ngspice's Modified BSD notice sits at the root of `std/spice/` (`NOTICE`), every
//! model file starts with a fixed header and every model's doc comment ends with a fixed sentence, both naming the ngspice
//! files the model derives from, and each file they name is on the notice's list. The rules read text only.

use std::path::{Path, PathBuf};

use crate::source_tree::SourceTree;

/// One `.msl` file of `std/spice/`: its path under that directory and its text.
#[derive(Debug, Clone)]
pub struct SpiceSource {
    /// The path relative to `std/spice/`, with `/` separators.
    pub path: String,
    /// The file's text.
    pub text: String,
}

impl SpiceSource {
    /// A source from its path and its text.
    pub fn new(path: &str, text: &str) -> SpiceSource {
        SpiceSource { path: path.to_string(), text: text.to_string() }
    }

    /// Every `.msl` file under `std/spice/` of the workspace, in path order; none when the directory does not exist yet.
    pub fn of_workspace() -> Vec<SpiceSource> {
        let root = SpiceNoticeRules::directory();
        let mut found = Vec::new();
        SpiceSource::collect(&root, &root, &mut found);
        found.sort_by(|a, b| a.path.cmp(&b.path));
        found
    }

    /// Adds the `.msl` files of `directory`, and of the directories under it, to `found`.
    fn collect(root: &Path, directory: &Path, found: &mut Vec<SpiceSource>) {
        let Ok(entries) = std::fs::read_dir(directory) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                SpiceSource::collect(root, &path, found);
            } else if path.extension().is_some_and(|extension| extension == "msl") {
                let relative = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
                found.push(SpiceSource { path: relative, text: std::fs::read_to_string(&path).unwrap_or_default() });
            }
        }
    }

    /// Whether the file only declares namespaces and restates no ngspice source: a `mod.msl`.
    fn is_namespace_file(&self) -> bool {
        self.path == "mod.msl" || self.path.ends_with("/mod.msl")
    }
}

/// The rules of the notice.
pub struct SpiceNoticeRules;

impl SpiceNoticeRules {
    /// The first line of a model file's header, up to the files it names.
    pub const HEADER_START: &'static str = "// Derived from ngspice-47: ";

    /// The second line of a model file's header: ngspice's Modified BSD licence.
    pub const HEADER_LICENCE: &'static str = "// Copyright 1985 - 2018, Regents of the University of California and others. Modified BSD licence; see `std/spice/NOTICE`.";

    /// The second line of the header of `bsim/bsim4.msl`: BSIM4 4.8.3 of ngspice-47 is under the Educational Community
    /// License 2.0 (`bsim4/*.c`).
    pub const HEADER_LICENCE_BSIM4: &'static str = "// Copyright (c) 2025 University of California. Educational Community License, Version 2.0; see `std/spice/NOTICE`.";

    /// The second line of the header of the earlier BSIM4 versions: `bsim4v7/`, `bsim4v6/` and `bsim4v5/` are under their
    /// `B4TERMS_OF_USE`, and the files are written as changes to `bsim4.msl`.
    pub const HEADER_LICENCE_BSIM4_TERMS: &'static str = "// Copyright 2004 - 2006 Regents of the University of California, and (c) 2025 University of California. BSIM4 terms of use and Educational Community License, Version 2.0; see `std/spice/NOTICE`.";

    /// The second line of the header of `mesfet/mesa.msl`: the copyright line of the `mesa/` sources of ngspice-47, under
    /// ngspice's Modified BSD licence.
    pub const HEADER_LICENCE_MESA: &'static str = "// Copyright 1993: T. Ytterdal, K. Lee, M. Shur and T. A. Fjeldly. All rights reserved. Modified BSD licence of ngspice; see `std/spice/NOTICE`.";

    /// The second line the header of the model file at `path` (relative to `std/spice/`) must carry: the ECL line for
    /// `bsim/bsim4.msl`, the terms line for the earlier versions `bsim/bsim4_v*.msl`, MESA's line for `mesfet/mesa.msl`, ngspice's
    /// BSD line for every other file.
    pub fn header_licence(path: &str) -> &'static str {
        if path == "bsim/bsim4.msl" {
            SpiceNoticeRules::HEADER_LICENCE_BSIM4
        } else if path.starts_with("bsim/bsim4_v") && path.ends_with(".msl") {
            SpiceNoticeRules::HEADER_LICENCE_BSIM4_TERMS
        } else if path == "mesfet/mesa.msl" {
            SpiceNoticeRules::HEADER_LICENCE_MESA
        } else {
            SpiceNoticeRules::HEADER_LICENCE
        }
    }

    /// The start of the last line of a model's doc comment, up to the files it names.
    pub const SENTENCE_START: &'static str = "/// From ngspice-47 `";

    /// The end of the last line of a model's doc comment.
    pub const SENTENCE_END: &'static str = "`; see `std/spice/NOTICE`.";

    /// The line of the notice that opens the list of derived files; each entry is a line `- <ngspice path>`.
    pub const LIST_HEADING: &'static str = "Files this library derives from:";

    /// The directory `crates/piperine-language/std/spice/`.
    pub fn directory() -> PathBuf {
        SourceTree::workspace_root().join("crates/piperine-language/std/spice")
    }

    /// The text of `std/spice/NOTICE`, empty when it does not exist.
    pub fn notice_of_workspace() -> String {
        std::fs::read_to_string(SpiceNoticeRules::directory().join("NOTICE")).unwrap_or_default()
    }

    /// The ngspice files the notice lists.
    pub fn listed_files(notice: &str) -> Vec<String> {
        let Some(at) = notice.find(SpiceNoticeRules::LIST_HEADING) else { return Vec::new() };
        notice[at + SpiceNoticeRules::LIST_HEADING.len()..].lines().filter_map(|line| line.strip_prefix("- ")).map(|file| file.trim().to_string()).collect()
    }

    /// Every way `sources` fail the rules, one sentence each: the notice lacks the licence text or the list, a model file
    /// lacks the header, a module's doc comment lacks the sentence, or a file named is not on the list.
    pub fn violations(sources: &[SpiceSource], notice: &str, licence: &str) -> Vec<String> {
        let mut found = Vec::new();
        if !notice.contains(licence) || licence.trim().is_empty() {
            found.push("`std/spice/NOTICE` does not hold ngspice's Modified BSD notice verbatim".to_string());
        }
        if !notice.contains(SpiceNoticeRules::LIST_HEADING) {
            found.push(format!("`std/spice/NOTICE` has no line `{}`", SpiceNoticeRules::LIST_HEADING));
        }
        let listed = SpiceNoticeRules::listed_files(notice);
        for source in sources {
            found.extend(SpiceNoticeRules::file_violations(source, &listed));
        }
        found
    }

    /// The violations of one file.
    fn file_violations(source: &SpiceSource, listed: &[String]) -> Vec<String> {
        let mut found = Vec::new();
        if !source.is_namespace_file() {
            found.extend(SpiceNoticeRules::header_violations(source, listed));
        }
        found.extend(SpiceNoticeRules::module_violations(source, listed));
        found
    }

    /// The violations of the header of one model file.
    fn header_violations(source: &SpiceSource, listed: &[String]) -> Vec<String> {
        let mut lines = source.text.lines();
        let (first, second) = (lines.next().unwrap_or(""), lines.next().unwrap_or(""));
        let mut found = Vec::new();
        match first.strip_prefix(SpiceNoticeRules::HEADER_START).and_then(|named| named.strip_suffix('.')) {
            None => found.push(format!("`{}` does not start with `{}<ngspice files>.`", source.path, SpiceNoticeRules::HEADER_START)),
            Some(named) => found.extend(SpiceNoticeRules::unlisted(&source.path, named, listed)),
        }
        if second != SpiceNoticeRules::header_licence(&source.path) {
            found.push(format!("`{}` does not carry the licence line of the header second", source.path));
        }
        found
    }

    /// The violations of the doc comment of each `module` of one file.
    fn module_violations(source: &SpiceSource, listed: &[String]) -> Vec<String> {
        let lines: Vec<&str> = source.text.lines().collect();
        let mut found = Vec::new();
        for (at, line) in lines.iter().enumerate() {
            let declaration = line.trim_start().strip_prefix("pub ").unwrap_or(line.trim_start());
            let Some(name) = declaration.strip_prefix("module ").map(|rest| rest.split(['(', '<', ' ', '{']).next().unwrap_or("")) else { continue };
            let last = SpiceNoticeRules::last_doc_line(&lines[..at]);
            let named = last.and_then(|doc| doc.strip_prefix(SpiceNoticeRules::SENTENCE_START)).and_then(|rest| rest.strip_suffix(SpiceNoticeRules::SENTENCE_END));
            match named {
                None => found.push(format!("the doc comment of module `{name}` in `{}` does not end with `{}<ngspice files>{}`", source.path, SpiceNoticeRules::SENTENCE_START, SpiceNoticeRules::SENTENCE_END)),
                Some(files) => found.extend(SpiceNoticeRules::unlisted(&source.path, files, listed)),
            }
        }
        found
    }

    /// The last line of the doc comment that ends just above a declaration, skipping attribute lines; `None` when the
    /// declaration has no doc comment.
    fn last_doc_line<'a>(above: &[&'a str]) -> Option<&'a str> {
        let last = above.iter().rev().map(|line| line.trim()).find(|line| !line.starts_with("#["))?;
        last.starts_with("///").then_some(last)
    }

    /// The files of the comma-separated `named` that the notice does not list.
    fn unlisted(path: &str, named: &str, listed: &[String]) -> Vec<String> {
        named.split(',').map(str::trim).filter(|file| file.is_empty() || !listed.iter().any(|entry| entry == file)).map(|file| format!("`{path}` names the ngspice file `{file}`, which `std/spice/NOTICE` does not list")).collect()
    }
}
