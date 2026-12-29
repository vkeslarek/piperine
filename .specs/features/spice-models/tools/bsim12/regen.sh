#!/bin/bash
# Regenerates the BSIM1 and BSIM2 twins of crates/piperine-parity/tests/spice/bsim/bsim{1,2}/.
# `regen.sh` writes them into a scratch copy and prints the diff against the repository; `regen.sh apply` writes them in place.
set -e
cd "$(dirname "$0")"
R=$(cd ../../../../../crates/piperine-parity/tests/spice/bsim && pwd)
if [ "$1" = apply ]; then
    for l in 1 2; do python3 smoke.py $l >/dev/null && python3 matrix_cases.py $l >/dev/null; done
    exit
fi
T=$(mktemp -d)
cp -r "$R"/* "$T"/
for l in 1 2; do GENROOT=$T python3 smoke.py $l >/dev/null && GENROOT=$T python3 matrix_cases.py $l >/dev/null; done
diff -r "$R" "$T" || true
rm -rf "$T"
