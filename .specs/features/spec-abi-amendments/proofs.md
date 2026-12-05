# spec-abi-amendments proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 13 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C2 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C3 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C4 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C5 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C6 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C7 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C8 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C9 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C10 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C11 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C12 | `cargo test -p piperine-language` | pass |
| Build | `cargo build -p piperine-language --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |

## Output

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.21s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`cargo test -p piperine-language` - exit 0

```
     Running tests/elab_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/3190945ab4cb3444/out/elab_values-3190945ab4cb3444)
     Running tests/msl/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/b0812aff9957e082/out/msl-b0812aff9957e082)
     Running tests/named_variadics.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/d9e53d3f48fc0bf8/out/named_variadics-d9e53d3f48fc0bf8)
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
     Running tests/refusals.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/17e61087fe518d54/out/refusals-17e61087fe518d54)
     Running tests/spec_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/d156e94471890845/out/spec_structure-d156e94471890845)
     Running tests/std/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/9622a44f275d9fbd/out/std-9622a44f275d9fbd)
     Running tests/std_declarations.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/cf37868257358433/out/std_declarations-cf37868257358433)
     Running tests/types_analog/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/05d0cfe41110113e/out/types_analog-05d0cfe41110113e)
     Running tests/types_carriers/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/d90e9defa63663f6/out/types_carriers-d90e9defa63663f6)
     Running tests/types_generics/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/fc85639d5ddd62d7/out/types_generics-fc85639d5ddd62d7)
     Running tests/types_modules/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/848233e966cfd0c2/out/types_modules-848233e966cfd0c2)
     Running tests/types_patterns/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/9aa65b31ba50b6d5/out/types_patterns-9aa65b31ba50b6d5)
     Running tests/types_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/e54f3167f144e5d2/out/types_values-e54f3167f144e5d2)
   Doc-tests piperine_language
```
