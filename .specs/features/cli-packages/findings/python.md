# T41, the Python surface table

**Not run.** No Python build was made in this round (coordinator's instruction), so `test_host_surface.py` and
`test_request_keys.py` were not run: the rows are unproven until the verification runs them.

- `host_surface.tsv` has 31 new rows, all `exception`: the package operations and their values, the raw file, the plot's
  target and the `--locked`/`--offline` resolution.
- What was checked without the package: the gate's own source reader (`RustHostInventory.read`, run over
  `crates/piperine-api/src`) finds no key without a row and no stale row. The signature, default, shape and installed
  member checks of the gate need the built package.
- `test_request_keys.py` lists `raw` and `raw_format` with the command-line-only keys: the binding already refuses them
  (`request.rs`), and the gate compares every field of `RequestOverrides` with the keywords.
