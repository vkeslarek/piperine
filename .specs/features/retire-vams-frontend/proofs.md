# retire-vams-frontend proofs

**HEAD**: 6bbaa4470
**Tree**: clean
**Shell**: /bin/sh
**Result**: 7 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C1 | `cd crates/piperine-language && for p in src/ast src/grammar src/elab src/eval src/value src/lexer.rs src/parse` | pass |
| C2 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C3 | `cargo build -p piperine-language --all-targets 2>&1 / (! grep -qE '^(warning/error)')` | pass |
| C4 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C5 | `cd crates/piperine-language && code=$(find src tests -name '*.rs' / xargs sed 's@//.*@@') && for d in $(sed -n` | pass |
| Build | `cargo build -p piperine-language --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^warning')` | pass |

## Output

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.40s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`cd crates/piperine-language && for p in src/ast src/grammar src/elab src/eval src/value src/lexer.rs src/parse` - exit 0

```
(no output)
```

`cargo build -p piperine-language --all-targets 2>&1 / (! grep -qE '^(warning/error)')` - exit 0

```
(no output)
```

`cd crates/piperine-language && code=$(find src tests -name '*.rs' / xargs sed 's@//.*@@') && for d in $(sed -n` - exit 0

```
(no output)
```
