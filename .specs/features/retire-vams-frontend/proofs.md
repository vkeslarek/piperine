# retire-vams-frontend proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 3 pass, 3 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `cd crates/piperine-language && for p in src/ast src/grammar src/elab src/eval src/pom src/value src/lexer.rs s` | **fail** |
| C2 | `cd crates/piperine-language/tests && test -z "$(ls *.rs / grep -v '^msl_')"` | **fail** |
| C3 | `cargo build -p piperine-language --all-targets 2>&1 / (! grep -qE '^(warning/error)')` | pass |
| C4 | `out=$(cargo test -p piperine-language --test msl 2>&1) && ! echo "$out" / grep -qE 'FAILED/[1-9][0-9]* failed/` | **fail** |
| C5 | `cd crates/piperine-language && code=$(find src tests -name '*.rs' / xargs sed 's@//.*@@') && for d in $(sed -n` | pass |
| Build | `cargo build -p piperine-language --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^warning')` | pass |

## Output

`cd crates/piperine-language && for p in src/ast src/grammar src/elab src/eval src/pom src/value src/lexer.rs s` - exit 1

```
still present: src/pom
```

`cd crates/piperine-language/tests && test -z "$(ls *.rs / grep -v '^msl_')"` - exit 1

```
(no output)
```

`cargo build -p piperine-language --all-targets 2>&1 / (! grep -qE '^(warning/error)')` - exit 0

```
(no output)
```

`out=$(cargo test -p piperine-language --test msl 2>&1) && ! echo "$out" / grep -qE 'FAILED/[1-9][0-9]* failed/` - exit 1

```
(no output)
```

`cd crates/piperine-language && code=$(find src tests -name '*.rs' / xargs sed 's@//.*@@') && for d in $(sed -n` - exit 0

```
(no output)
```
