# Task: write the doc comments of the Piperine workspace

You are writing **documentation comments only** for a Rust workspace. You do not change code.
A reviewer reads every line you write before anything reaches `main`. Work slowly and
carefully. A short, true comment is better than a long or guessed one.

---

## 0. The rules you must never break

1. **Change comments and nothing else.** You may add or edit `///` and `//!` comments, and
   add `#![deny(missing_docs)]` to a crate's `lib.rs`. You may delete rows from the
   `undocumented_items.tsv` allowance files. You may not:
   - change any code;
   - rename anything, reorder code, or reformat code;
   - run `cargo fmt` or `rustfmt`;
   - touch tests, goldens, fixtures, `.msl` files, the Book (`docs/book/`), the spec
     (`docs/spec/`) or `.specs/`.
2. **Work only on your branch.** Never commit to `main`. Never merge, rebase or push to
   `main` or any branch other than your own. Never force-push. Never `git stash` or
   `git reset --hard`. Never `cargo clean`.
3. **No lint escapes.** Never add `#[allow(...)]` or `#[expect(...)]`. If `missing_docs`
   fires, write the doc.
4. **Never guess.** If you cannot tell what an item is for after reading it and its callers,
   do not invent an answer. Write only what you are sure of and add the item to your report
   (section 7).
5. **No code fences in doc comments.** A plain ```` ``` ```` block inside `///` becomes a
   doctest that must compile and pass. If you really need an example, use ```` ```text ````.
   In almost all cases, write prose and use inline `code` spans instead.

---

## 1. Setup

```sh
cd /home/keslarek/Git/piperine
git fetch origin
git worktree add -b docs/doc-comments /home/keslarek/Git/piperine-docs origin/main
cd /home/keslarek/Git/piperine-docs

export CARGO_TARGET_DIR=/var/tmp/piperine-target-docs
export TMPDIR=/var/tmp/piperine-tmp-docs
export CARGO_INCREMENTAL=0
export CARGO_PROFILE_DEV_DEBUG=0
mkdir -p "$TMPDIR"
```

- Use **only** this worktree and this `CARGO_TARGET_DIR`. Other worktrees on this machine
  belong to other work; do not open or build in them.
- **Disk:** check `df -h /` before each crate. Above 90%, run
  `find /var/tmp/piperine-target-docs/debug/deps -maxdepth 1 -type f ! -name '*.*' -mmin +30 -delete`.
  If it is still above 90%, stop and report.

Read these two files first, in full:

- `CLAUDE.md` (or `AGENTS.md`): what each crate does.
- `.specs/features/code-clarity/spec.md`, requirement **CC-10**: what a doc comment must say.

---

## 2. What to write

For **every** struct, enum, trait, type alias, method and function, public **and** private,
outside test code:

- one `///` saying **what it is for**;
- for a method or function, also **what it returns or what it changes**.

For **fields and enum variants**, write a `///` when the name and type do not already make
the meaning obvious. `count: usize` on a type named `Counter` needs none; `slot: u32` usually
needs one: a slot of what?

For **each module file**, keep or write a `//!` at the top. It says what the module holds, in
one to three sentences.

For a **block whose reason is not evident** (an ordering constraint, a numeric guard, a
workaround, a rule of the specification), you may add a `//` line saying **why**, and cite
the rule (`§17.3 rule 3`, `MD-18`) when you know it. Do this only when you are sure.

### Style

- English, full sentences, present tense, ending with a period.
- Say what and why. **Do not restate the code.**

  | Bad | Good |
  | --- | --- |
  | `/// Returns the name.` on `fn name(&self) -> &str` | `/// The instance path as the host prints it, e.g. ``top.r1``.` |
  | `/// Creates a new Foo.` | `/// A cache over ``root``, empty until the first build writes to it.` |
  | `/// Loops over the nodes.` | `/// Gives each node its row in the matrix, ground excluded.` |

- Use the project's own words: device, node, carrier, branch, instance, design, elaboration,
  the POM, the IR, the solver, an analysis, a tick, an instant. They are defined in
  `docs/spec/`. Do not invent synonyms.
- Name other items in backticks with their **real** current name: `` `RawShape::cell_lens` ``.
  A guard test fails when a backticked `Type::member` in a comment does not exist, so check
  every one you write.
- No abbreviations, no "This function…", no marketing words, no emoji.
- One to three lines per item is normal. A complex type may get a short paragraph.
- Do not write `TODO`, `FIXME` or questions inside comments. Put doubts in your report.

**Good examples to imitate:** the crates that already deny missing docs. Open
`crates/piperine-numbers/src/lib.rs` and `crates/piperine-repository-guards/src/` and copy
their tone.

---

## 3. How to find out what an item is for

Work one file at a time. For each file:

1. Read the module's `//!` and the whole file before writing anything.
2. For an item you do not understand, find its callers:
   `rg -n "item_name" crates/ --type rust`
   How it is **used** tells you what it is **for**.
3. For a language rule, search the specification:
   `rg -n "keyword" docs/spec/`
   The section number (`§13`, `§17.3`) is what you cite.
4. Look at the tests that use the item (`crates/<crate>/tests/`). Their names and `//!`
   headers say what behaviour is expected.
5. Still unsure? Write only the part you are sure of, and list the item in your report.

Never run the program to "see what it does" by changing code. Reading is enough.

---

## 4. How to find what is missing

Each crate has an allowance file that lists items still without docs:

```
crates/piperine-repository-guards/allowances/<crate>/undocumented_items.tsv
```

The guard `every_item_is_documented` fails on any undocumented item **not** listed there.
This is the loop for one crate:

1. Delete **all** rows of that crate's `undocumented_items.tsv`. Keep the header line if the
   file has one.
2. Run the documentation guard:
   ```sh
   touch crates/piperine-repository-guards/src/*.rs
   cargo test -p piperine-repository-guards --test documentation 2>&1 | tee $TMPDIR/doc.log
   ```
   The failure message lists every undocumented item with its file and line.
3. Write the docs for those items, file by file.
4. Run step 2 again. Repeat until the guard passes for that crate.
5. Add `#![deny(missing_docs)]` to the crate's `src/lib.rs`, next to the other crate
   attributes at the top. Build, and fix any public item it reports.

Long cargo commands can take several minutes. Wait for them to finish.

---

## 5. Order of work: one crate per commit

The crate directory names are listed in `ls crates/`. At the time this prompt was written, the
language crate was `piperine-lang` and the interpreter `piperine-interp`. A rename to
`piperine-language` and `piperine-interpreter` may have landed since. **Use the names that
exist in your checkout.**

Do the crates in this order, smallest dependency first:

1. `piperine-ir`
2. `piperine-numbers`, `piperine-abi`, `piperine-plan`, `piperine-project`
   (`piperine-abi`'s `raw/constants.rs` has about 89 role and flag constants: one line each)
3. `piperine-analog-solver`, `piperine-digital-solver`, `piperine-solver`
4. `piperine-transpile`, `piperine-interp` (or `-interpreter`), `piperine-api`,
   `piperine-cli`, `piperine-parity`, and every `*-fixtures` crate
5. the language crate, last, because it is the largest: first `src/msl/` and `src/pom/`,
   then `src/types/`, then `src/elaboration/` and the rest, then `#![deny(missing_docs)]`
6. the root package `piperine`, if it has an allowance file

---

## 6. Gates: run these before **every** commit

```sh
touch crates/piperine-repository-guards/src/*.rs
cargo build --workspace --all-targets 2>&1 | tee $TMPDIR/build.log | grep -E '^(warning|error)'   # must print nothing
cargo test -p piperine-repository-guards 2>&1 | grep -E '^test result|FAILED|panicked'        # all ok, 0 failed
cargo test -p <the crate you documented> --doc 2>&1 | grep -E '^test result|FAILED'           # all ok, 0 failed
git diff --stat
git diff | grep -E '^[+-]' | grep -vE '^(\+\+\+|---)' | grep -vE '^[+-]\s*(///|//!|//)' | grep -vE '^[+-]\s*$' | grep -v 'deny(missing_docs)'
```

The last command must print **only** removed allowance rows (`.tsv`). If it prints any code
line, you changed code: undo that change with `git checkout -p` and redo the comment only.

Then commit, one crate (or one directory of the language crate) per commit:

```sh
git add -A
git commit -m "docs(<crate>): comment <what> and deny missing docs"
git push origin docs/doc-comments
```

Use `docs(ir): …`, `docs(abi): …`, `docs(solver): …`, `docs(language): comment the type checker`,
and so on. Push **only** `docs/doc-comments`.

When every crate is done, the final commit deletes the now-empty `undocumented_items.tsv`
files (`git rm`), and the documentation guard must still pass with no allowance.

---

## 7. Your report

Keep a running report at `$TMPDIR/doc-comments-report.md`, which is outside the repository so
it is never committed. At the end, print it as your final answer:

- the branch name and the last commit hash;
- per crate: the number of items documented, and whether `deny(missing_docs)` is on;
- **every item you were unsure about**: file, line, item, and what you could not determine;
- every place where the code and an existing comment disagreed (you fixed the comment; the
  reviewer must check it);
- any gate that failed and why you stopped, if you stopped.

**Stop and report, instead of continuing, if:** a gate fails and you cannot fix it with
comments alone; documenting an item would need a code change; or the disk stays above 90%.

Do not merge anything. The reviewer reads the branch and merges it.
