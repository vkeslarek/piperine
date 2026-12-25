# device-authoring (chapter 38, "Writing a device by hand"): notes for the tests

Base: old chapter 19 (`content.html`, `device-authoring`), kept whole and touched. Every listing is the old one, with
its `data-listing` / `data-held` / `data-cli-*` attributes unchanged, except the diode (below). Nothing was run for
this chapter: no new number and no new output is stated.

## Changed blocks
- **The diode's code is three listings where it was one**, so that `limit_junction` is shown before `conduct`:
  1. `diode.rs#limit`: the block `impl Diode { const LIMIT_JUNCTION …; fn held_voltage; fn limit_junction_specification;
     fn limit_junction_from_frame }` (shown first);
  2. `diode.rs#code`: `#[device_code(tables = DiodeTables)] impl Diode { conduct; shot_noise_density }` only;
  3. `diode.rs#wiring`: `impl Diode { fn shape }` and `impl DeviceImplementation for Diode`.
  `tests/book/listings/diode.rs` needs the matching regions: close `// listing code` after the attributes' `impl`,
  split the second `impl Diode` in two blocks (the three limit methods; `shape`), and add `// listing limit` and
  `// listing wiring`. The code itself does not change. Until then `listing_guard` reports the three blocks.
- Dropped: the Status callout (its reader's version is the third paragraph of the opening) and the paragraph
  "The parameter count" (the lint); in its place two sentences on why that function is written against the lens.

## To be added by the kit (T25, second half)
- After "Place two of these in a divider across 3 V…" there is a comment `<!-- RUN (T25, by the kit): … -->`: the
  library of the hand-written resistor built, a design that places two of them, the run and its numbers (the tap
  of 1 kΩ over 2 kΩ across 3 V is 2 V by hand). The same is still missing for "the output toggles every 10 µs" of
  the counter; the review lists both.

## Text changes with no block
- New Goal (three clauses), title "Writing a device by hand", closing section "Where this goes" after Try it.
- The twelve references to old chapter 18 are gone: each idea is said in place (a device keeps no memory; what a
  frame is; no alignment; the changed-mark rule), two point to `abi` (45), and "landing" points to `simulation` (10).
- "The compile errors" and "The pieces, in one place" say once that Annex E of the device ABI specification is the
  record; the tables stay.
- Two words replaced ("easy").

## Not done here
- The nine attributes with no example (`operating_point_variable`, `trace`, `element_count`, `whole_array`,
  `partial_at`, …) still have none; the section now says it is a table to consult.
