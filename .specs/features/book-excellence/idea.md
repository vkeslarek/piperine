# book-excellence: the whole Book, reviewed until it earns "excellent"

**Status:** idea (user, 2026-12-07). Not planned yet. Refine it into a spec when its turn comes.
**V1 position:** after `lang-server`, before the simulators. It runs once the core, the host and the
tooling exist, so the Book is reviewed against the finished set and not against a moving one. See
`ROADMAP.md`.

## What the user wants

The Book (`docs/book/content.html`, 22 chapters) is good, but the user wants it rated
**excellent**. The user's reading on 2026-12-07:

- **Didactic and precise at once.** Today some parts read dry. Teaching must not cost precision,
  and precision must not cost teaching.
- **An internal logic.** Every chapter should know where it comes from and where it is going: what
  the reader can already do, what this chapter adds, and what it prepares. Today the chapters read
  as a sequence of topics, not as a path.
- **What you can do with the language, not only the language.** Today the Book reads as an
  artifact about MSL, its syntax and its rules. It should read as a guide to building and checking
  circuits with Piperine: the designs a reader can make and the questions a reader can answer
  (verify a converter, characterize a part, sweep, find a corner). It should teach the language
  along the way, as the means to those ends.
- **Learning the language as part of it.** The progression must teach an engineer who has never
  seen MSL, with examples that grow, and not a reference reordered.

## Standing rules this feature keeps

- Every listing stays held by a test in `tests/book/` and a row in `tests/book/inventory.tsv`
  (runs / holds / refused + owner). A rewrite moves listings; it never drops their proof.
- Host examples (CLI, Python, Rust) stay spread through the teaching chapters. The in-depth host
  chapter keeps only detail (user, 2026-12-03; memory `book-didactic`).
- The Book follows `docs/spec/`. A divergence found during the review is a defect, fixed in the
  code or the Book, or a spec amendment the user approves.
- Fable writes the Book. Opus verifies. The user reviews before merge. Artifacts are republished.

## What the review covers (to settle in the spec)

1. **The arc of the Book.** Which design problems carry the reader from chapter 1 to the end (for
   example one running example that grows, or a small set of designs). Which chapters are teaching
   and which are reference (cheat sheet, object model, ABI, solver, organization), and whether the
   reference chapters move to an appendix or a second part.
2. **Each chapter's contract.** At its start, what the reader can do already and what they will do
   at the end. At its end, what comes next and why.
3. **Task-first sections.** Examples of what one does: "check a buck's start-up", "measure a
   comparator's delay", "sweep a filter", "run Monte Carlo from Python". The language features
   are introduced when a task needs them.
4. **Precision.** Every claim is checked against the spec. Every number is held by a test. No
   claim is left without a listing or a spec reference.
5. **Voice and density.** Dry passages are found and rewritten. Terms are defined before use. One
   idea per paragraph.
6. **A rubric for "excellent".** The criteria the Verifier applies chapter by chapter (didactic,
   precise, coherent arc, task-oriented, every listing proved), so the seal is checkable and not a
   matter of taste.

## Questions for the spec

- Is there one running example or several? Which designs (buck, ADC front end, a digital
  controller with a plant, …)?
- Do the reference chapters stay in the Book or become a second book or appendices?
- Does the Book carry exercises, with answers held by tests?
- How are chapters reordered while every listing's test and inventory row keeps passing?
- Which audience is primary: the analog designer, the digital designer, the verification
  engineer? And what does each need first?

## Out of scope

- The spec's own text (`docs/spec/`). It is only touched where the review finds a divergence the
  user approves as an amendment.
- New language or tool features. A gap the review finds goes to `GAPS.md` with an owner.
