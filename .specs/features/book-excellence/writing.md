# Writing the Book: the rules every writer shares

Read, in this order: `sample.html` (the mould; the user read it and called it very good), `spec.md` (the arc, "Each
chapter's contract", the running designs, the rubric R1 to R10), the sections of `review.md` on your chapters, and
`idea.md`. Then the old text of your chapters in `docs/book/content.html`, and the chapters your contract names as
"before", so that yours starts from what the reader has.

- **One file per chapter:** `docs/book/chapters/<id>.html`, holding one `<section id="<id>" class="chapter">` in the
  markup of the Book, `<p class="ch-num">Chapter N</p>` with the number of the new order. Do not edit `content.html`.
- **Ids of the new order.** Part 1: 1 `welcome`, 2 `language`, 3 `values`, 4 `natures`, 5 `modules`, 6 `types`,
  7 `analog`, 8 `digital`, 9 `mixed`, 10 `simulation`, 11 `analyses` (new), 12 `errors`, 13 `packages`. Part 2: 14 to 18
  keep the ids they have in `content.html` (today's 35 to 39), as do 19 to 28 (today's 24 to 33) and 29 to 33 (the MCU
  chapters of `origin/mcu/join`). Part 5: 34 `types-depth` (new), 35 `generics`, 36 `templates` (new), 37 `nets` (new),
  38 the id of today's 19. Part 6: 39 to 45, today's ids of 16, 13, 15, 23, 20, 17, 18.
- **References:** `<a class="ch" href="#simulation">chapter 10</a>`, always with the id, never a bare number.
- **What works stays.** `review.md` says what is already excellent: keep those paragraphs and listings as they are.
  A listing that has a test is not changed unless the text needs it; when you change or drop one, note it.
- **Nothing that did not run.** New MSL passes `piperine check`, and every number and every output on the page is what the
  program printed. The program and the hosts are in `/var/tmp/book-kit/` (see its README when it is there; until
  then use `/var/tmp/round4-check/piperine-r5`). `PIPERINE_CACHE_DIR=/var/tmp/book-kit/cache`. A run is short: do it with
  `nice`. No cargo of your own and no test suite; a host box is run with the kit.
- **A disagreement** between the program and the spec, or a wrong value, is a finding: write it down with the smallest
  source that shows it, tell "main", and do not write around it silently.
- **Voice:** plain, exact, warm, short sentences, one idea per paragraph. Never condescending, nothing about the state of
  the project, no comparison with another language outside appendix B, no sales talk.
- **Notes for the tests:** `docs/book/chapters/<id>.notes.md`: each new or changed block, its command, what a test must
  assert, each "Try it" answer, and each listing dropped with the reason. A later task writes the tests from it.
- Commit and push after each finished chapter (`docs(book): …`), and tell "main" by SendMessage in one line, so that the user can
  read it at once.
- **Settled after chapter 1:** the closing section "Where this goes" is the last thing of a chapter, after the mistakes
  table and "Try it", as in the sample.
