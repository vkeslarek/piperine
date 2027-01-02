//! The Book's command line: every listing of the Book that
//! claims to be what `piperine` prints is held to the real binary, and every file the Book shows
//! of an example project is held to that project. The Book is assembled in the order of `docs/book/order.txt`, read with
//! plain string functions as `piperine-language`'s `tests/book.rs` reads it (sections by
//! `<section id="..">`, blocks by `<pre data-lang="..">`, code spans by `<code>`).
//! The Book marks its listings with attributes the guard reads:
//! - `data-cli-output="<command>"` on a `text` block: the block is what `<command>` prints, run in
//!   the project `data-cli-project` names (`rc` is a copy of `examples/rc`, `buck` is
//!   `examples/buck`, any other name is assembled from the Book's own files), or in an empty
//!   directory holding the Book's lone files when there is none;
//! - `data-cli-lines="a-b"` (or `"a"`): the page shows only those lines of the block, 1-based,
//!   inclusive (`build.py` selects them); the block itself holds the whole output and the guard
//!   holds all of it to the binary, so a line the page leaves out cannot hide a wrong one;
//! - `data-cli-stream="stderr"`: the block is standard error of a command that exits 1;
//! - `data-cli-exit="1"`: the block is standard output of a command that exits 1 (records printed before a failure stay);
//! - `data-cli-written="<file>"`: the block is the file the command writes;
//! - `data-cli-cache="empty"`: the command runs on a cache of its own, empty;
//! - `data-cli-stdin="<line>|<line>"`: the lines the reader types, given to the command as its standard input;
//! - `data-cli-path="<directory>"`: that directory of the project is first in the command's `PATH`, and its files
//!   are executable;
//! - `data-cli-varies="<start>"`: a line that starts so changes from run to run (the date of a raw file) or holds a
//!   figure that is rounding (a slope that is zero): the listing holds that it is there, in its place, and every other
//!   line whole.
//! - `data-cli-session="<name>"`: the listing is one step of a session. Its command runs after the earlier steps of
//!   that session, in the Book's order, in one family of directories: the project of the session, written once as the
//!   Book has it at the first step, with the other packages of the session beside it. Listings of one session that
//!   follow each other with the same command are one step, run once: one shows what it prints, another a file it wrote;
//! - `data-cli-beside="<project>"` on a step: the Book's project of that name is written beside the session's;
//! - `data-cli-repository="<project>"` on a step: the Book's project of that name, as the Book has it at the step, is
//!   committed on `main` of a git repository beside the session's project, the directory `<project>.git`. The Book
//!   writes its URL as `https://example.com/acme/<project>.git`, and the commands read that address as the local
//!   directory, by a `url.<directory>.insteadOf` of a git configuration of their own: no listing reaches the network.
//!   The dates and the author of a commit are fixed, so its hash is the Book's;
//! - `data-cli-before="<command>"` on a step: a command run right before the step's own, whose output no listing shows.
//! - `data-cli-library="<switch>"`: the directory holds `libdevice.so`, the device in C of `piperine-abi-conformance` built
//!   with the switch, or with none when it is empty.
//! A source file a listing needs is marked by an HTML comment right before its block,
//! `<!-- cli-file: <path> -->`: `rc/benches/delayed.msl` is added to the copy of `examples/rc`,
//! `lowpass/src/lib.msl` belongs to the project `lowpass`, `blinky.msl` is a lone file. Blocks
//! marked with one path are joined in order, and a listing sees the file as the Book has written
//! it up to that listing.
//! Every child process gets `PIPERINE_CACHE_DIR` set to a temporary directory shared by this
//! target; no test sets a variable of its own process.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::io::Write;
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use piperine_parity::compile_cache::CompileCache;

use piperine_language_fixtures::book_assembly::BookAssembly;

/// The Book's single HTML page and what is read out of it: chapters, code spans, blocks and plain text.
struct BookHtml;

impl BookHtml {
    fn repository() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn content() -> String {
        BookAssembly::read(&BookHtml::repository())
    }

    /// The five entities the Book's source uses, decoded.
    fn decode(text: &str) -> String {
        text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")
    }

    /// The text of the chapter `id`, from its `<section>` tag to the first `</section>`.
    fn chapter(html: &str, id: &str) -> String {
        let open = format!("<section id=\"{id}\" class=\"chapter\">");
        let at = html.find(&open).unwrap_or_else(|| panic!("the Book has a chapter `{id}`"));
        let rest = &html[at..];
        rest[..rest.find("</section>").expect("a chapter closes")].to_string()
    }

    /// The decoded text of every `<code>..</code>` span of `html`.
    fn code_spans(html: &str) -> Vec<String> {
        html.split("<code>").skip(1).filter_map(|s| s.split_once("</code>")).map(|(span, _)| BookHtml::decode(span)).collect()
    }

    /// The text of `html` with tags removed and whitespace collapsed.
    fn plain(html: &str) -> String {
        let mut out = String::new();
        let mut in_tag = false;
        for c in html.chars() {
            match c {
                '<' => in_tag = true,
                '>' => in_tag = false,
                _ if !in_tag => out.push(c),
                _ => {}
            }
        }
        BookHtml::decode(&out).split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The attributes `name="value"` of an opening tag's tail.
    fn attributes(tail: &str) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        let mut rest = tail;
        while let Some((name, after)) = rest.split_once("=\"") {
            let (value, next) = after.split_once('"').expect("an attribute value closes");
            out.insert(name.trim().to_string(), BookHtml::decode(value));
            rest = next;
        }
        out
    }

    /// Every block of `html`, in order.
    fn blocks(html: &str) -> Vec<Block> {
        let mut out = Vec::new();
        let mut from = 0;
        while let Some(found) = html[from..].find("<pre data-lang=\"") {
            let at = from + found;
            let after = &html[at + "<pre data-lang=\"".len()..];
            let (lang, rest) = after.split_once('"').expect("the language closes");
            let (tail, body) = rest.split_once('>').expect("a block's opening tag closes");
            let (text, _) = body.split_once("</pre>").expect("a block closes");
            let before = html[..at].trim_end();
            let file = before.strip_suffix("-->").and_then(|b| b.rsplit_once("<!--")).and_then(|(_, comment)| comment.strip_prefix(" cli-file: ")).map(|path| path.trim().to_string());
            let chapter = html[..at].rsplit_once("<section id=\"").and_then(|(_, after)| after.split_once('"')).map_or_else(String::new, |(id, _)| id.to_string());
            out.push(Block { at, chapter, lang: lang.to_string(), attributes: BookHtml::attributes(tail), text: BookHtml::decode(text), file });
            from = at + 1;
        }
        out
    }

    /// The Book's marked files as they stand before the Book offset `upto`, by path. A file of a project goes on
    /// from chapter to chapter; a lone file belongs to its chapter, so a later chapter that writes the same name
    /// starts it again.
    fn files_before(all: &[Block], upto: usize) -> BTreeMap<String, String> {
        let mut files: BTreeMap<String, String> = BTreeMap::new();
        let mut written_in: BTreeMap<&str, &str> = BTreeMap::new();
        for block in all.iter().filter(|b| b.at < upto) {
            for path in block.file.iter().flat_map(|paths| paths.split_whitespace()) {
                let before = written_in.insert(path, &block.chapter);
                let text = files.entry(path.to_string()).or_default();
                if !path.contains('/') && before.is_some_and(|chapter| chapter != block.chapter) {
                    text.clear();
                }
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&block.text);
                text.push('\n');
            }
        }
        files
    }

    /// The offsets of the chapter `id` in the whole Book.
    fn span_of(html: &str, id: &str) -> (usize, usize) {
        let open = format!("<section id=\"{id}\" class=\"chapter\">");
        let at = html.find(&open).unwrap_or_else(|| panic!("the Book has a chapter `{id}`"));
        (at, at + html[at..].find("</section>").expect("a chapter closes"))
    }

    /// Does `html` hold a block of `lang` whose text is `text`?
    fn holds(html: &str, lang: &str, text: &str) -> bool {
        BookHtml::blocks(html).iter().any(|b| b.lang == lang && b.text == text)
    }
}

/// A listing of the Book run on the binary, in a directory laid out as the Book says.
struct ListingRun;

impl ListingRun {
    /// Copies the directory `from` into `to`, leaving out a `target` directory.
    fn copy_tree(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).expect("a directory");
        for entry in std::fs::read_dir(from).expect("a readable directory") {
            let entry = entry.expect("an entry");
            if entry.file_name() == "target" {
                continue;
            }
            let target = to.join(entry.file_name());
            if entry.file_type().expect("a type").is_dir() {
                ListingRun::copy_tree(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), &target).expect("a copy");
            }
        }
    }

    /// Writes `text` at `dir/path`, creating its directories.
    fn write(dir: &Path, path: &str, text: &str) {
        let file = dir.join(path);
        std::fs::create_dir_all(file.parent().expect("a parent")).expect("a directory");
        std::fs::write(file, text).expect("a file");
    }

    /// The directory a listing's command runs in, with the temporary directory that holds it.
    fn working_directory(all: &[Block], block: &Block) -> (Option<tempfile::TempDir>, PathBuf) {
        let files = BookHtml::files_before(all, block.at);
        match block.attribute("data-cli-project") {
            Some("buck") => (None, BookHtml::repository().join("examples/buck")),
            project => {
                let tmp = tempfile::tempdir().expect("tmp");
                let dir = match project {
                    Some(name) => tmp.path().join(name),
                    None => tmp.path().to_path_buf(),
                };
                if project == Some("rc") {
                    ListingRun::copy_tree(&BookHtml::repository().join("examples/rc"), &dir);
                }
                for (path, text) in &files {
                    match (project, path.split_once('/')) {
                        (Some(name), Some((head, rest))) if head == name => ListingRun::write(&dir, rest, text),
                        (None, None) => ListingRun::write(&dir, path, text),
                        _ => {}
                    }
                }
                if let Some(switch) = block.attribute("data-cli-library") {
                    ListingRun::build_library(&dir, switch);
                }
                (Some(tmp), dir)
            }
        }
    }

    /// How the chapter on writing a device says its library is built.
    const LIBRARY_BUILD: &'static str = "cc -std=c11 -shared -fPIC device.c -o libdevice.so -lm";

    /// Builds the device in C in `dir` as the Book says, with `switch` defined when it is not empty.
    fn build_library(dir: &Path, switch: &str) {
        let source = BookHtml::repository().join("crates/piperine-abi-conformance/fixtures/device.c");
        std::fs::copy(&source, dir.join("device.c")).unwrap_or_else(|e| panic!("{}: {e}", source.display()));
        let words: Vec<&str> = ListingRun::LIBRARY_BUILD.split(' ').collect();
        let defined = (!switch.is_empty()).then(|| format!("-D{switch}"));
        let out = Command::new(words[0]).args(&words[1..]).args(defined).current_dir(dir).output().unwrap_or_else(|e| panic!("cannot run {}: {e}", words[0]));
        assert!(out.status.success(), "`{}` with `{switch}`:\n{}", ListingRun::LIBRARY_BUILD, String::from_utf8_lossy(&out.stderr));
    }

    /// The words of `command` as a shell takes them: cut at blanks, and a quoted part is one word without its quotes.
    fn words(command: &str) -> Vec<String> {
        let (mut words, mut word, mut quote) = (Vec::new(), None::<String>, None::<char>);
        for character in command.chars() {
            match (quote, character) {
                (Some(open), _) if character == open => quote = None,
                (None, '\'' | '"') => {
                    quote = Some(character);
                    word.get_or_insert_default();
                }
                (None, _) if character.is_whitespace() => words.extend(word.take()),
                _ => word.get_or_insert_default().push(character),
            }
        }
        words.extend(word);
        words
    }

    /// Runs a listing's command; the whole text the listing claims (standard output, standard error
    /// or the file written), or why the run is not what the listing claims.
    fn produce(all: &[Block], block: &Block) -> Result<String, String> {
        let command = block.attribute("data-cli-output").expect("a listing names its command");
        let words = ListingRun::words(command);
        if words.first().map(String::as_str) != Some("piperine") {
            return Err("a listing's command starts with `piperine`".into());
        }
        if block.attribute("data-cli-session").is_some() {
            return SessionRun::produce(all, block);
        }
        let (_tmp, dir) = ListingRun::working_directory(all, block);
        let empty = tempfile::tempdir().expect("tmp");
        let cache = if block.attribute("data-cli-cache") == Some("empty") { empty.path() } else { CompileCache::shared().path() };
        let mut command = Command::new(PathBuf::from(env!("CARGO_BIN_EXE_piperine")));
        command.args(&words[1..]).current_dir(&dir).env("PIPERINE_CACHE_DIR", cache);
        if let Some(programs) = block.attribute("data-cli-path") {
            command.env("PATH", ListingRun::path_with(&dir.join(programs))?);
        }
        let out = ListingRun::output_of(command, block.attribute("data-cli-stdin"))?;
        ListingRun::claimed(block, &out, &dir)
    }

    /// The `PATH` of a listing with `data-cli-path`: the directory `programs` of its project, whose files are made
    /// executable, in front of the `PATH` of the test.
    fn path_with(programs: &Path) -> Result<std::ffi::OsString, String> {
        use std::os::unix::fs::PermissionsExt;
        let entries = std::fs::read_dir(programs).map_err(|error| format!("no directory {}: {error}", programs.display()))?;
        for entry in entries {
            let file = entry.map_err(|error| format!("an entry of {}: {error}", programs.display()))?.path();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).map_err(|error| format!("{}: {error}", file.display()))?;
        }
        let rest = std::env::var_os("PATH").unwrap_or_default();
        std::env::join_paths(std::iter::once(programs.to_path_buf()).chain(std::env::split_paths(&rest))).map_err(|error| format!("no PATH: {error}"))
    }

    /// Runs `command` to its end. `typed` is `data-cli-stdin`: the lines the reader types, separated by `|`, given to
    /// the command as its standard input; without it the command has none.
    fn output_of(mut command: Command, typed: Option<&str>) -> Result<Output, String> {
        let Some(typed) = typed else { return command.output().map_err(|error| format!("the command does not run: {error}")) };
        let lines: String = typed.split('|').map(|line| format!("{}\n", line.trim())).collect();
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|error| format!("the command does not run: {error}"))?;
        // the pipe is closed when the handle is dropped, which ends the input
        let written = child.stdin.take().ok_or("the command has no standard input")?.write_all(lines.as_bytes());
        let out = child.wait_with_output().map_err(|error| format!("the command does not end: {error}"))?;
        written.map_err(|error| format!("the command read only part of its input: {error}"))?;
        Ok(out)
    }

    /// `text` with each line that `data-cli-varies` names taken from the listing. The attribute is the start of a line
    /// whose rest changes from run to run, such as the date of a raw file, or is rounding: the listing holds that such a line is there,
    /// in its place, and holds every other line whole.
    fn settled(block: &Block, text: &str) -> String {
        let Some(start) = block.attribute("data-cli-varies") else { return text.to_string() };
        let mut shown = block.text.lines().filter(|line| line.starts_with(start));
        let lines: Vec<&str> = text.lines().map(|line| if line.starts_with(start) { shown.next().unwrap_or(line) } else { line }).collect();
        lines.join("\n")
    }

    /// The text the listing `block` claims of the finished command `out`, run in `dir`: standard output, standard
    /// error or the file written, or why the run is not what the listing claims.
    fn claimed(block: &Block, out: &Output, dir: &Path) -> Result<String, String> {
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        let refused = block.attribute("data-cli-stream") == Some("stderr");
        let exit: i32 = match block.attribute("data-cli-exit") {
            Some(code) => code.parse().map_err(|_| format!("`data-cli-exit=\"{code}\"` is no exit code"))?,
            None if refused => 1,
            None => 0,
        };
        if out.status.code() != Some(exit) {
            return Err(format!("exits {:?}, the listing claims {exit}; stderr:\n{stderr}", out.status.code()));
        }
        let text = match (refused, block.attribute("data-cli-written")) {
            (true, _) => stderr,
            (false, Some(file)) => std::fs::read_to_string(dir.join(file)).map_err(|e| format!("wrote no {file}: {e}"))?,
            (false, None) => String::from_utf8(out.stdout.clone()).map_err(|_| "standard output is not text".to_string())?,
        };
        Ok(ListingRun::settled(block, text.trim_end_matches('\n')))
    }

    /// `data-cli-lines="a-b"` (or `"a"`) of a listing: a range of its own lines, 1-based and
    /// inclusive, that the rendered page shows. It only selects: the block holds the command's whole
    /// output, so a line it leaves out is still held to the binary.
    fn selection(block: &Block) -> Result<(), String> {
        let Some(range) = block.attribute("data-cli-lines") else { return Ok(()) };
        let (a, b) = range.split_once('-').unwrap_or((range, range));
        let (a, b): (usize, usize) = match (a.parse(), b.parse()) {
            (Ok(a), Ok(b)) => (a, b),
            _ => return Err(format!("`data-cli-lines=\"{range}\"` is no line range")),
        };
        let lines = block.text.lines().count();
        if a == 0 || a > b || b > lines {
            return Err(format!("`data-cli-lines=\"{range}\"` selects outside the block's {lines} lines"));
        }
        Ok(())
    }

    /// The Book's listing whose command starts with `prefix`, run on the binary.
    fn run_listing(prefix: &str) -> String {
        let html = BookHtml::content();
        let all = BookHtml::blocks(&html);
        let block = all
            .iter()
            .find(|b| b.attribute("data-cli-output").is_some_and(|c| c.starts_with(prefix)))
            .unwrap_or_else(|| panic!("the Book has a listing of `{prefix}`"));
        ListingRun::produce(&all, block).unwrap_or_else(|why| panic!("`{prefix}`: {why}"))
    }
}

/// A session of the Book: listings marked `data-cli-session`, whose commands run one after another in one family of
/// directories under a temporary one.
struct SessionRun;

impl SessionRun {
    /// The address the Book writes for the repository of `project`.
    const ADDRESS: &'static str = "https://example.com/acme/";

    /// The steps of the session of `block`, up to its own: the listings of the session in the Book's order, those
    /// that follow each other with one command being one step.
    fn steps<'book>(all: &'book [Block], block: &Block) -> Vec<Vec<&'book Block>> {
        let session = block.attribute("data-cli-session");
        let mut steps: Vec<Vec<&Block>> = Vec::new();
        for listing in all.iter().filter(|b| b.at <= block.at && b.attribute("data-cli-output").is_some() && b.attribute("data-cli-session") == session) {
            let same = steps.last().is_some_and(|step| step[0].attribute("data-cli-output") == listing.attribute("data-cli-output"));
            if same {
                steps.last_mut().expect("a step").push(listing);
            } else {
                steps.push(vec![listing]);
            }
        }
        steps
    }

    /// Writes the Book's project `name`, as the Book has it before the offset `upto`, in `directory`.
    fn write_project(all: &[Block], upto: usize, name: &str, directory: &Path) {
        for (path, text) in &BookHtml::files_before(all, upto) {
            match path.split_once('/') {
                Some((head, rest)) if head == name => ListingRun::write(directory, rest, text),
                _ => {}
            }
        }
    }

    /// `git <args>` in `directory`, with the author and the dates of the commit number `count`; its standard output.
    fn git(directory: &Path, count: usize, args: &[&str]) -> Result<String, String> {
        let date = format!("2026-01-01T00:00:{count:02}+00:00");
        let done = Command::new("git")
            .args(["-c", "user.name=Book", "-c", "user.email=book@example.com", "-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
            .args(args)
            .current_dir(directory)
            .env("GIT_AUTHOR_DATE", &date)
            .env("GIT_COMMITTER_DATE", &date)
            .output()
            .map_err(|error| format!("git does not run: {error}"))?;
        if !done.status.success() {
            return Err(format!("git {args:?}: {}", String::from_utf8_lossy(&done.stderr)));
        }
        Ok(String::from_utf8_lossy(&done.stdout).into_owned())
    }

    /// Commits the Book's project `name`, as the Book has it before `upto`, in the repository `<name>.git` of `family`,
    /// when it differs from what the repository holds.
    fn commit(all: &[Block], upto: usize, name: &str, family: &Path) -> Result<(), String> {
        let directory = family.join(format!("{name}.git"));
        let new = !directory.exists();
        SessionRun::write_project(all, upto, name, &directory);
        if new {
            SessionRun::git(&directory, 0, &["init", "-q", "-b", "main"])?;
        }
        SessionRun::git(&directory, 0, &["add", "-A"])?;
        if SessionRun::git(&directory, 0, &["status", "--porcelain"])?.trim().is_empty() {
            return Ok(());
        }
        let count = if new { 1 } else { SessionRun::git(&directory, 0, &["rev-list", "--count", "HEAD"])?.trim().parse::<usize>().map_err(|error| format!("the count of commits: {error}"))? + 1 };
        SessionRun::git(&directory, count, &["commit", "-q", "-m", &format!("{name}, commit {count}")]).map(|_| ())
    }

    /// Where rustup keeps its toolchains for the person running the tests.
    fn installed_compilers() -> PathBuf {
        std::env::var_os("RUSTUP_HOME").map_or_else(|| Path::new(&std::env::var_os("HOME").unwrap_or_default()).join(".rustup"), PathBuf::from)
    }

    /// `<command>` of the Book, run in `directory` with the session's cache and git configuration.
    fn run(command: &str, directory: &Path, home: &Path) -> Result<Output, String> {
        let words = ListingRun::words(command);
        if words.first().map(String::as_str) != Some("piperine") {
            return Err(format!("`{command}`: a session's command starts with `piperine`"));
        }
        Command::new(PathBuf::from(env!("CARGO_BIN_EXE_piperine")))
            .args(&words[1..])
            .current_dir(directory)
            .env("PIPERINE_CACHE_DIR", CompileCache::shared().path())
            .env("HOME", home)
            // `rustc` on `PATH` may be rustup's, which finds its toolchains under the home directory
            .env("RUSTUP_HOME", SessionRun::installed_compilers())
            .env("XDG_CONFIG_HOME", home.join("config"))
            .output()
            .map_err(|error| format!("cannot run `{command}`: {error}"))
    }

    /// Runs the session of `block` up to its step; the text the listing claims of that step, or why a step is not
    /// what its listing claims.
    fn produce(all: &[Block], block: &Block) -> Result<String, String> {
        let project = block.attribute("data-cli-project").ok_or("a session names its project with `data-cli-project`")?;
        let tmp = tempfile::tempdir().map_err(|error| format!("no temporary directory: {error}"))?;
        let family = tmp.path().canonicalize().map_err(|error| format!("no canonical path: {error}"))?;
        let (directory, home) = (family.join(project), family.join("home"));
        ListingRun::write(&home, ".gitconfig", &format!("[url \"{}/\"]\n\tinsteadOf = {}\n", family.display(), SessionRun::ADDRESS));
        let steps = SessionRun::steps(all, block);
        SessionRun::write_project(all, steps[0][0].at, project, &directory);
        for step in &steps {
            let first = step[0];
            if let Some(beside) = first.attribute("data-cli-beside") {
                SessionRun::write_project(all, first.at, beside, &family.join(beside));
            }
            if let Some(repository) = first.attribute("data-cli-repository") {
                SessionRun::commit(all, first.at, repository, &family)?;
            }
            if let Some(before) = first.attribute("data-cli-before") {
                SessionRun::run(before, &directory, &home)?;
            }
            let command = first.attribute("data-cli-output").expect("a step is a listing");
            let out = SessionRun::run(command, &directory, &home)?;
            if step.iter().any(|listing| listing.at == block.at) {
                return ListingRun::claimed(block, &out, &directory);
            }
            ListingRun::claimed(first, &out, &directory).map_err(|why| format!("the earlier step `{command}`: {why}"))?;
        }
        Err("the listing is no step of its session".into())
    }
}

/// The listings the Book hands to `book_buck`, and which of them a chapter holds.
struct HeldListings;

impl HeldListings {
    /// Every listing of the whole Book, any chapter and any project but `buck`, run once per test binary
    /// and shared by the tests that read it. The buck's listing runs the 600 us start (minutes) and is
    /// held on demand by `book_buck` (MD-77).
    fn checked() -> &'static [Checked] {
        static CHECKED: OnceLock<Vec<Checked>> = OnceLock::new();
        CHECKED.get_or_init(|| {
            let html = BookHtml::content();
            let all = BookHtml::blocks(&html);
            let listed: Vec<&Block> = all.iter().filter(|b| b.attribute("data-cli-output").is_some() && b.attribute("data-cli-project") != Some("buck")).collect();
            HeldListings::run_side_by_side(&all, &listed)
        })
    }

    /// Runs the listings of `listed`, each in a process of its own, as many at a time as the machine runs: every
    /// run has its own directory, and the compile cache is one that processes share.
    fn run_side_by_side(all: &[Block], listed: &[&Block]) -> Vec<Checked> {
        let next = AtomicUsize::new(0);
        let results: Vec<OnceLock<Checked>> = listed.iter().map(|_| OnceLock::new()).collect();
        let workers = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
        std::thread::scope(|scope| {
            for _ in 0..workers {
                scope.spawn(|| loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    let Some((block, slot)) = listed.get(at).zip(results.get(at)) else { break };
                    let got = ListingRun::selection(block).and_then(|()| ListingRun::produce(all, block));
                    let command = block.attribute("data-cli-output").expect("a listing").to_string();
                    slot.get_or_init(|| Checked { at: block.at, project: block.attribute("data-cli-project").map(str::to_string), command, book: block.text.clone(), got });
                });
            }
        });
        results.into_iter().filter_map(OnceLock::into_inner).collect()
    }

    /// Asserts that each listing of `listings` is what the binary prints, whole; returns their
    /// commands.
    fn hold(listings: &[&Checked]) -> Vec<String> {
        let mut failures = Vec::new();
        for c in listings {
            match &c.got {
                Ok(got) if *got == c.book => {}
                Ok(got) => failures.push(format!("`{}`:\n--- the Book\n{}\n--- the binary\n{got}", c.command, c.book)),
                Err(why) => failures.push(format!("`{}`: {why}", c.command)),
            }
        }
        assert!(failures.is_empty(), "{} listings differ from the binary:\n{}", failures.len(), failures.join("\n\n"));
        listings.iter().map(|c| c.command.clone()).collect()
    }

    /// The listings inside `[from, to)` of the Book whose project is `project`.
    fn listings_of(from: usize, to: usize, project: &str) -> Vec<&'static Checked> {
        HeldListings::checked().iter().filter(|c| c.at >= from && c.at < to && c.project.as_deref() == Some(project)).collect()
    }
}

/// A file of an example project.
struct ExampleFile;

impl ExampleFile {
    /// The text of a file of an example project, without its last line break.
    fn example(path: &str) -> String {
        std::fs::read_to_string(BookHtml::repository().join("examples").join(path)).unwrap_or_else(|e| panic!("examples/{path}: {e}")).trim_end_matches('\n').to_string()
    }
}

/// One `<pre data-lang="..">` block: where it starts in the Book, its language, its other
/// attributes, its decoded text, and the `cli-file` path marked right before it.
struct Block {
    at: usize,
    chapter: String,
    lang: String,
    attributes: BTreeMap<String, String>,
    text: String,
    file: Option<String>,
}

impl Block {
    fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes.get(name).map(String::as_str)
    }
}

/// One listing of the Book run against the binary: where it is, its project, its command, the
/// text the Book holds and the text the binary gave (or why the run is not what the listing
/// claims).
struct Checked {
    at: usize,
    project: Option<String>,
    command: String,
    book: String,
    got: Result<String, String>,
}

#[test]
fn the_plot_in_the_chapter_is_the_file_the_binary_writes() {
    // Book claims held here: cli~a717f995
    // CLI-19 AC 11: the SVG the chapter embeds is the file `piperine run step --plot` writes in
    // `examples/rc`
    let html = BookHtml::chapter(&BookHtml::content(), "cli");
    let at = html.find("<svg").expect("the chapter embeds an SVG");
    let end = html[at..].find("</svg>").expect("the SVG closes") + at + "</svg>".len();
    let tmp = tempfile::tempdir().expect("tmp");
    let dir = tmp.path().join("rc");
    ListingRun::copy_tree(&BookHtml::repository().join("examples/rc"), &dir);
    let out = Command::new(PathBuf::from(env!("CARGO_BIN_EXE_piperine"))).args(["run", "step", "--plot", "step.svg"]).current_dir(&dir).env("PIPERINE_CACHE_DIR", CompileCache::shared().path()).output().expect("run piperine");
    assert_eq!(out.status.code(), Some(0), "stderr:\n{}", String::from_utf8_lossy(&out.stderr));
    let svg = std::fs::read_to_string(dir.join("step.svg")).expect("the plot was written");
    assert_eq!(&html[at..end], svg.trim_end_matches('\n'), "the embedded SVG is the file the binary wrote");
}

#[test]
fn the_raw_file_of_the_chapter_loads_in_ngspice() {
    // CLP-11 AC 1: the chapter's ngspice session is run. The listing marked `data-ngspice-output` holds the lines its
    // commands make ngspice print; the file they load, `data-ngspice-file`, is written by the Book's own listing of
    // that file, on a copy of `examples/rc`. ngspice is on `PATH`, as for the parity targets
    let html = BookHtml::content();
    let blocks = BookHtml::blocks(&html);
    let session = blocks.iter().find(|block| block.attribute("data-ngspice-output").is_some()).expect("the chapter shows an ngspice session");
    let file = session.attribute("data-ngspice-file").expect("the session names the file it loads");
    let writer = blocks.iter().find(|block| block.attribute("data-cli-written") == Some(file)).expect("a listing writes the file the session loads");
    let words: Vec<&str> = writer.attribute("data-cli-output").expect("a listing names its command").split_whitespace().collect();
    let tmp = tempfile::tempdir().expect("tmp");
    let dir = tmp.path().join("rc");
    ListingRun::copy_tree(&BookHtml::repository().join("examples/rc"), &dir);
    let mut command = Command::new(PathBuf::from(env!("CARGO_BIN_EXE_piperine")));
    command.args(&words[1..]).current_dir(&dir).env("PIPERINE_CACHE_DIR", CompileCache::shared().path());
    let wrote = command.output().expect("run piperine");
    assert_eq!(wrote.status.code(), Some(0), "stderr:\n{}", String::from_utf8_lossy(&wrote.stderr));
    let typed = format!("{}|quit", session.attribute("data-ngspice-output").expect("the commands of the session"));
    let mut ngspice = Command::new("ngspice");
    ngspice.arg("-p").current_dir(&dir);
    let answered = ListingRun::output_of(ngspice, Some(&typed)).unwrap_or_else(|why| panic!("ngspice: {why}"));
    let printed = String::from_utf8_lossy(&answered.stdout).into_owned();
    // ngspice pads its columns with blanks and tabs, and rules the header off with a line of dashes: the listing
    // holds the words of each line it shows, in ngspice's order
    let words_of = |text: &str| -> Vec<Vec<String>> { text.lines().map(|line| line.split_whitespace().map(str::to_string).collect::<Vec<String>>()).filter(|line| !line.is_empty() && !line.iter().all(|word| word.chars().all(|c| c == '-'))).collect() };
    let (shown, all) = (words_of(&session.text), words_of(&printed));
    assert!(!shown.is_empty(), "the session shows what ngspice prints");
    assert!(all.windows(shown.len()).any(|window| window == shown.as_slice()), "ngspice does not print the lines of the listing:\n--- the Book\n{}\n--- ngspice\n{printed}", session.text);
}

#[test]
fn the_chapter_shows_fmt_and_says_comments_stay() {
    // CLI-19 AC 12: `piperine fmt` and `piperine fmt --check` in code spans, and a sentence
    // saying comments are kept
    let html = BookHtml::chapter(&BookHtml::content(), "cli");
    let spans = BookHtml::code_spans(&html);
    for name in ["piperine fmt", "piperine fmt --check"] {
        assert!(spans.iter().any(|s| s == name), "the chapter names `{name}` in a code span");
    }
    let text = BookHtml::plain(&html);
    assert!(text.split(". ").any(|s| s.contains("comment") && s.contains("kept")), "a sentence says comments are kept");
    // and the files the chapter shows are formatted: `fmt --check` passes on the RC project
    let out = Command::new(PathBuf::from(env!("CARGO_BIN_EXE_piperine"))).args(["fmt", "--check"]).current_dir(BookHtml::repository().join("examples/rc")).output().expect("run piperine");
    assert_eq!(out.status.code(), Some(0), "stdout:\n{}", String::from_utf8_lossy(&out.stdout));
}

#[test]
fn the_chapter_shows_the_rc_project_file_for_file() {
    // CLI-19 AC 2: the tree of the RC project and the full text of `Piperine.toml`, `src/lib.msl`
    // and `benches/step.msl`, each equal to the file of `examples/rc`
    let html = BookHtml::chapter(&BookHtml::content(), "cli");
    assert!(BookHtml::holds(&html, "toml", &ExampleFile::example("rc/Piperine.toml")), "the chapter shows examples/rc/Piperine.toml as it is");
    assert!(BookHtml::holds(&html, "msl", &ExampleFile::example("rc/src/lib.msl")), "the chapter shows examples/rc/src/lib.msl as it is");
    assert!(BookHtml::holds(&html, "msl", &ExampleFile::example("rc/benches/step.msl")), "the chapter shows examples/rc/benches/step.msl as it is");
    let tree = BookHtml::blocks(&html).into_iter().find(|b| b.lang == "text" && b.text.starts_with("rc/")).expect("a tree of the project");
    for name in ["Piperine.toml", "src/", "lib.msl", "benches/", "step.msl"] {
        assert!(tree.text.contains(name), "the tree names `{name}`:\n{}", tree.text);
    }
}

#[test]
fn the_welcome_chapter_shows_the_rc_project_file_for_file() {
    // the Book's first chapter prints the same project (the Book's handoff: every file block of
    // the RC project is held to `examples/rc`, the chapter `welcome` included)
    let html = BookHtml::chapter(&BookHtml::content(), "welcome");
    for (lang, path) in [("toml", "rc/Piperine.toml"), ("msl", "rc/src/lib.msl"), ("msl", "rc/benches/step.msl")] {
        assert!(BookHtml::holds(&html, lang, &ExampleFile::example(path)), "chapter 1 shows examples/{path} as it is");
    }
}

#[test]
fn the_rc_output_blocks_are_what_the_binary_prints() {
    // CLI-19 AC 3: the standard output of `check`, `run op`, `run step` and `test` in
    // `examples/rc`, and every other RC listing of the chapter, equal to what the binary prints
    let html = BookHtml::content();
    let (from, to) = BookHtml::span_of(&html, "cli");
    let commands = HeldListings::hold(&HeldListings::listings_of(from, to, "rc"));
    for asked in ["piperine check", "piperine run op", "piperine run step", "piperine test"] {
        assert!(commands.iter().any(|c| c == asked), "the chapter shows the output of `{asked}`: {commands:?}");
    }
}

/// `data-cli-lines` is checked on every listing of the Book, the buck's included: its run is on demand
/// (`book_buck`), its selection is not, so the range stays held by default.
#[test]
fn every_listing_selects_lines_inside_its_block() {
    let html = BookHtml::content();
    let selecting: Vec<Block> = BookHtml::blocks(&html).into_iter().filter(|b| b.attribute("data-cli-output").is_some() && b.attribute("data-cli-lines").is_some()).collect();
    assert!(selecting.iter().any(|b| b.attribute("data-cli-project") == Some("buck")), "the buck listing selects lines of its block");
    let failures: Vec<String> = selecting.iter().filter_map(|b| ListingRun::selection(b).err().map(|why| format!("`{}`: {why}", b.attribute("data-cli-output").unwrap_or("")))).collect();
    assert!(failures.is_empty(), "listings with a bad `data-cli-lines`:\n{}", failures.join("\n"));
}

#[test]
fn every_cli_listing_of_the_book_is_what_the_binary_prints() {
    // Book claims held here: welcome~72129ad3, welcome~a4895da4, welcome~df325c6f, welcome~6e662db9, language~b8b3f31f, types~a1ff299b, values~4938c15f, solver~1cdf59b8, values~4f830aa0, values~9a0ece05, cli~2745b4e8, natures~1197ebef, errors~272e5a91, sizing~150ae464, sizing~0b9ce9ef, sizing~986e5e8c, sizing~90c28c33, tolerances~0b3bf756, tolerances~1a344cf5, sizing~79d607a7
    // verification F6: every listing of the whole Book that claims to be the binary's output, in
    // every chapter and of any project, is the binary's whole output; `data-cli-lines` only
    // selects the lines the page shows, so a line it leaves out is held all the same
    let all: Vec<&Checked> = HeldListings::checked().iter().collect();
    let commands = HeldListings::hold(&all);
    // the Book shows 121 listings of the binary (two are `abi-check` of the device library of the chapter on device authoring; four are the text plot, the raw file, the shell and the command of the reader's own of chapter 15; twelve are the steps of the session `tuner` of chapter 12, the dependencies kept from the command line; thirty-five are the looks, the sweeps, the slopes, the searches and the Monte Carlo runs of Part 4, chapters 35 to 39, fifteen of them new with the part's five chapters; three are the sweep, the Monte Carlo run and the sizing of chapter 11; four are the current of a part, the Fourier table, the `sp` run and the operating-point variables of chapter 15; four of them stand beside the Python and Rust run examples of PYH-15.2, in the chapters that teach each thing); the buck's moved to `book_buck` (MD-77), so exactly 120 are held here
    // 123 with the three runs of the chopper of chapter 11: normal, fast, and its rows as CSV on standard output
    assert_eq!(commands.len(), 123, "the Book shows {} listings: {commands:?}", commands.len());
    let html = BookHtml::content();
    let (from, to) = BookHtml::span_of(&html, "cli");
    assert!(all.iter().any(|c| c.at >= from && c.at < to) && all.iter().any(|c| c.at < from), "listings of chapter `cli` and of the other chapters are held");
}

#[test]
fn the_buck_block_shows_the_example_files() {
    // CLI-19 AC 4: the buck's bench and its `startup` table equal to the files, and the command in a
    // shell block; what the binary prints for it is held on demand by `book_buck`
    let html = BookHtml::content();
    let cli = BookHtml::chapter(&html, "cli");
    assert!(BookHtml::holds(&cli, "msl", &ExampleFile::example("buck/benches/startup.msl")), "the chapter shows examples/buck/benches/startup.msl as it is");
    let manifest = ExampleFile::example("buck/Piperine.toml");
    let table = BookHtml::blocks(&cli).into_iter().find(|b| b.lang == "toml" && b.text.contains("[run.startup]")).expect("the chapter shows the run table `startup`");
    assert!(manifest.ends_with(&table.text), "the `startup` table is the end of examples/buck/Piperine.toml, as it is:\n{}", table.text);
    assert!(BookHtml::holds(&cli, "sh", "piperine run startup"), "the chapter gives the command in a shell block");
}

#[test]
fn the_chapter_explains_emit_as_print() {
    // CLI-19 AC 5: a part whose heading names `emit`, an `msl` block with an `emit` statement,
    // the record line it gives, and `--stream`
    let html = BookHtml::chapter(&BookHtml::content(), "cli");
    let part = html
        .split("<h3>")
        .skip(1)
        .find(|p| p.split_once("</h3>").is_some_and(|(h, _)| h.contains("emit")))
        .expect("a heading that names `emit`")
        .to_string();
    let parts = BookHtml::blocks(&part);
    let site = parts.iter().find(|b| b.lang == "msl" && b.text.contains("emit(\"trip\"")).expect("an msl block with an `emit` statement");
    let stream = site.text.split("emit(\"").nth(1).and_then(|s| s.split_once('"')).map(|(s, _)| s).expect("a stream name");
    let record = parts.iter().filter(|b| b.attribute("data-cli-output").is_some()).flat_map(|b| b.text.lines()).find(|l| l.starts_with('@') && l.split_whitespace().nth(2) == Some(stream));
    assert!(record.is_some(), "the part shows a record line of the stream `{stream}`");
    assert!(BookHtml::code_spans(&part).iter().any(|s| s.starts_with("--stream ")), "the part shows `--stream`");
    assert!(BookHtml::code_spans(&part).iter().any(|s| s == "--all-checks"), "the part shows `--all-checks`");
}

#[test]
fn the_chapter_lists_commands_keys_flags_codes() {
    // CLI-19 AC 6: every command, every key of a run table with its flag (CLI-03 AC 1 and 2, and
    // `all_checks` of CLI-06 AC 9), the exit codes, `P0010` and `P0011`
    let html = BookHtml::chapter(&BookHtml::content(), "cli");
    let spans = BookHtml::code_spans(&html);
    let has = |s: &str| spans.iter().any(|span| span == s || span.starts_with(&format!("{s} ")));
    for command in ["new", "check", "run", "test", "build", "fmt", "clean", "add", "repl"] {
        assert!(has(&format!("piperine {command}")), "the chapter names `piperine {command}`");
    }
    let keys = [
        ("bench", "--bench"),
        ("top", "--top"),
        ("analysis", "--analysis"),
        ("stop", "--stop"),
        ("max_step", "--max-step"),
        ("print_step", "--print-step"),
        ("sweep", "--sweep"),
        ("from", "--from"),
        ("to", "--to"),
        ("step", "--step"),
        ("per_decade", "--per-decade"),
        ("points", "--points"),
        ("print", "--print"),
        ("streams", "--stream"),
        ("params", "--param"),
        ("csv", "--csv"),
        ("records", "--records"),
        ("plot", "--plot"),
        ("raw", "--raw"),
        ("raw_format", "--raw-format"),
        ("all_checks", "--all-checks"),
    ];
    for (key, flag) in keys {
        assert!(has(key), "the chapter names the key `{key}` in a code span");
        assert!(has(flag), "the chapter names the flag `{flag}` in a code span");
    }
    for code in ["0", "1", "2"] {
        assert!(html.contains(&format!("<tr><td>{code}</td>")), "the table of exit codes has the code {code}");
    }
    let text = BookHtml::plain(&html);
    for code in ["P0010", "P0011"] {
        assert!(text.contains(code), "the chapter names {code}");
    }
}

#[test]
fn the_chapter_stands_alone() {
    // CLI-19 AC 7: no `§`, no path into the repository's `crates/`, `docs/`, `.specs/` or
    // `tests/`, no link out of the Book
    let html = BookHtml::chapter(&BookHtml::content(), "cli");
    assert!(!html.contains('§'), "the chapter holds a §");
    for path in ["crates/", "docs/", ".specs/", "tests/"] {
        assert!(!html.contains(path), "the chapter holds `{path}`");
    }
    for href in html.split("href=\"").skip(1) {
        assert!(href.starts_with('#'), "a link out of the Book: href=\"{}", href.split('"').next().unwrap_or(""));
    }
}

#[test]
fn the_cycle_counter_prints_three_pulses() {
    // CAT-05 AC 1: three records, `n` = 1 to 3, each within 1 us of 15.9 us past a whole
    // millisecond, and `count` 3 in the last row of the table.
    let out = ListingRun::run_listing("piperine run cycles.msl");
    let records: Vec<&str> = out.lines().filter(|l| l.starts_with('@')).collect();
    assert_eq!(records.len(), 3, "{out}");
    for (k, line) in records.iter().enumerate() {
        let field = |name: &str| line.split_whitespace().find_map(|w| w.strip_prefix(name)).unwrap_or_else(|| panic!("`{name}` in `{line}`"));
        let t: f64 = field("t=").parse().expect("a time");
        assert_eq!(field("n="), (k + 1).to_string(), "{line}");
        let wanted = 15.9e-6 + k as f64 * 1e-3;
        assert!((t - wanted).abs() < 1e-6, "pulse {}: t = {t:e}, wanted {wanted:e} within 1 us", k + 1);
    }
    let last = out.lines().rev().find(|l| !l.trim().is_empty()).expect("a table row");
    assert_eq!(last.split_whitespace().last(), Some("3"), "the last row shows count 3: {last}");
}

#[test]
fn the_clipper_runs_as_the_book_prints() {
    // UE-06 AC 3, UE-07 AC 2: the clipper's listing is the binary's output (`every_cli_listing_of_the_book_is_what_the_binary_prints`
    // holds the bytes): two `clip` records, one per period, each `vin` near 0.72, and the page's
    // prose around it no longer waits for `settle` or `limexp`.
    let out = ListingRun::run_listing("piperine run clipper.msl");
    let clips: Vec<&str> = out.lines().filter(|l| l.contains(" clip t=")).collect();
    assert_eq!(clips.len(), 2, "one clip record per period: {out}");
    for clip in clips {
        let vin: f64 = clip.split_whitespace().find_map(|w| w.strip_prefix("vin=")).and_then(|v| v.parse().ok()).unwrap_or_else(|| panic!("vin in `{clip}`"));
        assert!((vin - 0.72).abs() < 0.05, "vin within 50 mV of 0.72 V: {clip}");
    }
    let html = BookHtml::content();
    let at = html.find("piperine run clipper.msl").expect("the clipper's command");
    let callout = &html[at..at + html[at..].find("</div>").expect("the callout closes")];
    let prose = BookHtml::plain(callout);
    for gone in ["are compiled", "does not take", "runs nothing", "those three diagnostics"] {
        assert!(!prose.contains(gone), "the clipper's prose still says {gone:?}");
    }
}

#[test]
fn the_chapter_shows_the_session_options() {
    // HII-22 AC 2: every option key of a run with its flag in a code span, and a listing that sets
    // some of them whose output is the binary's (an operating point of the divider: 7.5 V)
    let html = BookHtml::chapter(&BookHtml::content(), "cli");
    let spans = BookHtml::code_spans(&html);
    let has = |s: &str| spans.iter().any(|span| span == s || span.starts_with(&format!("{s} ")));
    for (key, flag) in [
        ("reltol", "--reltol"),
        ("abstol", "--abstol"),
        ("vntol", "--vntol"),
        ("trtol", "--trtol"),
        ("temp", "--temp"),
        ("resolution", "--resolution"),
        ("maxrounds", "--maxrounds"),
        ("maxmicro", "--maxmicro"),
        ("max_steps", "--max-steps"),
        ("nodeset", "--nodeset"),
        ("simparam", "--simparam"),
    ] {
        assert!(has(key), "the chapter names the option `{key}`");
        assert!(has(flag), "the chapter names the flag `{flag}`");
    }
    // the key table gives the noise analysis its keys: the sweep ends, the grid, `output` and `input`
    for read_by_noise in ["<code>dc</code>, <code>ac</code>, <code>noise</code>, <code>sp</code></td><td>The ends of the sweep", "<code>--per-decade</code></td><td><code>ac</code>, <code>noise</code>", "<code>--points</code></td><td><code>ac</code>, <code>noise</code>", "<code>tf</code>, <code>pz</code>, <code>noise</code></td><td>The voltage source that excites"] {
        assert!(html.contains(read_by_noise), "the key table says `noise` reads the key of {read_by_noise}");
    }
    let out = ListingRun::run_listing("piperine run lowpass.msl --analysis op --reltol");
    let row = out.lines().find(|l| l.starts_with("Lowpass.vout")).unwrap_or_else(|| panic!("the vout row in\n{out}"));
    assert_eq!(row.split_whitespace().last(), Some("7.500000e0"), "{out}");
}

#[test]
fn the_chapter_runs_each_new_analysis() {
    // HII-22 AC 2: one listing per new analysis, and `piperine info`, each the binary's output; the
    // values are the divider's: gain 3/4, input resistance 4 kOhm, one pole at -1/(R1||R2)/C, the
    // two sensitivities, a periodic orbit whose last row is its first, the harmonics of that orbit,
    // the S matrix of a two-port, and the tables of `info`
    let html = BookHtml::chapter(&BookHtml::content(), "cli");
    let spans = BookHtml::code_spans(&html);
    for key in ["--input", "--output", "--wrt", "--period", "--tstab", "--fourier", "--harmonics", "--ports", "--z0"] {
        assert!(spans.iter().any(|span| span == key || span.starts_with(&format!("{key} "))), "the chapter names `{key}`");
    }
    let number = |line: &str, at: usize| -> f64 { line.split_whitespace().nth(at).and_then(|w| w.parse().ok()).unwrap_or_else(|| panic!("a number at {at} of `{line}`")) };
    let row = |out: &str, start: &str| out.lines().find(|l| l.starts_with(start)).map(str::to_string).unwrap_or_else(|| panic!("no `{start}` row in\n{out}"));

    let tf = ListingRun::run_listing("piperine run lowpass.msl --analysis tf");
    assert!((number(&row(&tf, "gain"), 1) - 0.75).abs() < 1e-6, "{tf}");
    assert!((number(&row(&tf, "input_impedance"), 1) - 4000.0).abs() < 1e-3, "{tf}");

    let pz = ListingRun::run_listing("piperine run lowpass.msl --analysis pz");
    let pole = row(&pz, "pole");
    assert!((number(&pole, 1) + 4000.0 / 3.0).abs() < 1e-2, "{pz}");

    let sens = ListingRun::run_listing("piperine run lowpass.msl --analysis sens");
    assert!((number(&row(&sens, "Lowpass.r1.r"), 1) + 1.875e-3).abs() < 1e-9, "{sens}");
    assert!((number(&row(&sens, "Lowpass.r2.r"), 1) - 6.25e-4).abs() < 1e-9, "{sens}");

    let pss = ListingRun::run_listing("piperine run pulse.msl --analysis pss");
    let orbit: Vec<&str> = pss.lines().skip_while(|l| !l.starts_with("time")).skip(1).collect();
    let (first, last) = (number(orbit[0], 1), number(orbit[orbit.len() - 1], 1));
    assert!((first - last).abs() < 1e-3, "the orbit closes: {first} against {last}");

    let fourier = ListingRun::run_listing("piperine run pulse.msl --analysis pss --period 4e-6 --tstab 8e-6 --max-step 1e-9 --print-step 1e-6 --fourier");
    assert!(fourier.lines().any(|l| l == "fourier Steady.vout"), "{fourier}");
    for measure in ["thd", "hd2", "hd3"] {
        assert!(number(&row(&fourier, measure), 1).is_finite(), "{fourier}");
    }

    let scattering = ListingRun::run_listing("piperine run twoport.msl --analysis sp");
    assert_eq!(row(&scattering, "freq").split_whitespace().count(), 9, "the frequency and the four entries: {scattering}");

    let info = ListingRun::run_listing("piperine info lowpass.msl");
    let tables = ["params", "ports", "streams", "aliases", "opvars"];
    let titles: Vec<&str> = info.lines().filter(|l| tables.contains(l)).collect();
    assert_eq!(titles, tables, "{info}");
    assert!(info.contains("Lowpass.r1.r") && info.contains("1.000000e3"), "{info}");
}

#[test]
fn a_plot_draws_a_curve_and_a_legend_per_real_signal_and_a_lane_per_digital_one() {
    // Book chapter 15 (root-e2e, cli~1369f2e0): "Every printed real signal is a curve on one shared axis, with a
    // legend; every digital signal is a step trace in a lane of its own below": a node that follows a bit
    // gives one curve, one lane and a legend naming both
    let dir = tempfile::tempdir().expect("tmp");
    let design = "module Top() { signal n: Electrical; signal d: Bit = false; }\nanalog for Top { v(n) +> transition(if d { 1.0 } else { 0.0 }); }\ndigital for Top { on at(1u) { d <- true; } }\n";
    ListingRun::write(dir.path(), "plot.msl", design);
    let out = Command::new(PathBuf::from(env!("CARGO_BIN_EXE_piperine")))
        .args(["run", "plot.msl", "--analysis", "transient", "--stop", "3e-6", "--print-step", "1e-6", "--print", "n", "--print", "d", "--plot", "out.svg"])
        .current_dir(dir.path())
        .env("PIPERINE_CACHE_DIR", CompileCache::shared().path())
        .output()
        .expect("run piperine");
    assert_eq!(out.status.code(), Some(0), "stderr:\n{}", String::from_utf8_lossy(&out.stderr));
    let svg = std::fs::read_to_string(dir.path().join("out.svg")).expect("the plot was written");
    assert_eq!(svg.matches("<path class=\"series\" data-signal=\"Top.n\"").count(), 1, "one curve for the real signal: {svg}");
    assert_eq!(svg.matches("<path class=\"lane\" data-signal=\"Top.d\"").count(), 1, "one step trace in a lane for the digital signal: {svg}");
    assert!(svg.contains("class=\"legend-label\" ") && svg.contains(">Top.n</text>") && svg.contains(">Top.d</text>"), "a legend names both: {svg}");
}

#[test]
fn blinky_runs_to_its_stop_in_the_book() {
    // HII-17 AC 4 and HII-22 AC 3: the Book's `Blinky`, a design with no analog node, prints its
    // three records and a table that ends at the stop, 3 us, with the counter at 3, exit 0 (a
    // listing is only held when the command exits as the listing claims)
    let out = ListingRun::run_listing("piperine run blinky.msl --analysis transient --stop 3e-6");
    assert_eq!(out.lines().filter(|l| l.starts_with('@')).count(), 3, "{out}");
    let last = out.lines().rev().find(|l| !l.trim().is_empty()).expect("a table row");
    let cells: Vec<&str> = last.split_whitespace().collect();
    assert_eq!(cells.first(), Some(&"3.000000e-6"), "the table ends at the stop: {last}");
    assert_eq!(cells.last(), Some(&"3"), "the counter has counted three edges: {last}");
}

#[test]
fn abi_check_prints_a_verdict_per_section() {
    // CONF-13 AC 2: the command and its output, of a library that keeps the ABI and of one that breaks a section, and what the part says of them
    // device-authoring~e1de6922 "The function current has a value it refuses, so the check saw it fail and judged it."
    // device-authoring~106759a8 "The switch BREAK_PARTIAL gives one partial of the current the wrong sign, the fault this chapter called the hardest to see."
    let html = BookHtml::content();
    let (from, to) = BookHtml::span_of(&html, "device-authoring");
    let checks: Vec<&Checked> = HeldListings::checked().iter().filter(|c| c.at >= from && c.at < to && c.command.starts_with("piperine abi-check")).collect();
    HeldListings::hold(&checks);
    let [kept, broken] = checks[..] else { panic!("the chapter checks a library that keeps the ABI and one that does not, found {} listings", checks.len()) };
    let lines: Vec<&str> = kept.book.lines().collect();
    let (summary, verdicts) = lines[1..].split_last().expect("a summary");
    let words = [": passed", ": failed: ", ": not applicable: ", ": not exercised: "];
    for line in verdicts {
        assert!(line.starts_with('§') && words.iter().any(|word| line.contains(word)), "a section and a verdict: {line}");
    }
    let spans = BookHtml::code_spans(&html[from..to]);
    for span in [ListingRun::LIBRARY_BUILD, kept.command.as_str(), "BREAK_PARTIAL", "-DBREAK_PARTIAL", summary] {
        assert!(spans.iter().any(|written| written == span), "the part writes `{span}` in a code span");
    }
    assert!(verdicts.contains(&"§8.1.1 comparing_resistor `current`: passed"), "`current` was seen to fail");
    assert!(verdicts.iter().any(|line| line.starts_with("§8.1.1 comparing_resistor `margins`: not exercised: ")), "`margins` was not");
    assert_eq!(verdicts.iter().rev().take_while(|line| line.contains(" every device type: ")).count(), 7, "the sections no call can show");
    let changed: Vec<&str> = broken.book.lines().zip(&lines).filter(|(given, before)| given != *before).map(|(given, _)| given).collect();
    assert_eq!(changed.len(), 2, "one check and the summary: {changed:#?}");
    assert!(changed[0].starts_with("§8.4 comparing_resistor `current`: failed: partial 1, of write 0 at byte 0 against read 1 at byte 0, is "), "{}", changed[0]);
}

#[test]
fn no_book_listing_prints_p0002() {
    // PI-06 (X5): a type mismatch carries the code its spec row names (`E0180`), so the plain
    // `P0002` is no code of the tool: no block and no code span of the Book prints it.
    let html = BookHtml::content();
    let printing: Vec<usize> = BookHtml::blocks(&html).iter().filter(|block| block.text.contains("P0002")).map(|block| block.at).collect();
    assert!(printing.is_empty(), "blocks of the Book print P0002 at {printing:?}");
    let spans: Vec<String> = BookHtml::code_spans(&html).into_iter().filter(|span| span.contains("P0002")).collect();
    assert!(spans.is_empty(), "code spans of the Book name P0002: {spans:?}");
}
