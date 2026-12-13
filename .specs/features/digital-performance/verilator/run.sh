#!/bin/sh
# Builds and times the Verilator twins of the digital benchmark (diagnosis.md §4): the best of five
# runs, pinned to core 2 (`taskset -c 2`) per case. Usage: run.sh <work dir> [case,case,...]. Without a list every twin is built; with one only
# those named (a name without a twin is ignored). A twin that does not build prints `name FAILED build`
# and the others go on. Needs `verilator` and a C++ compiler on PATH; installs nothing.
set -eu
export LC_ALL=C
here=$(cd "$(dirname "$0")" && pwd)
work=${1:?a work directory}
list=${2:-}
selected=""
python3 "$here/gen.py" "$work" "$list"
printf '%-13s %10s %9s %12s %10s\n' case cycles "run s" cycles/s ns/cycle
for name in $(printf '%s' "$list" | tr ',' ' '); do
  [ -f "$work/$name/cycles" ] || continue
  selected="$selected $name"
done
[ -n "$list" ] || selected=$(for d in "$work"/*/; do basename "$d"; done)
for name in $selected; do
  d="$work/$name"
  if [ ! -x "$d/obj_dir/sim" ] || [ "$d/top.v" -nt "$d/obj_dir/sim" ] || [ "$d/tb.cpp" -nt "$d/obj_dir/sim" ]; then
    # the build runs in its own memory scope and under a 30 minute wall: a twin that does not fit is a failed build, not a stalled machine
    if ! (cd "$d" && timeout 1800 systemd-run --user --scope --quiet -p MemoryMax=${TWIN_BUILD_MEMORY:-4500M} -p MemorySwapMax=${TWIN_BUILD_SWAP:-4G} \
        verilator --cc --exe --build -O3 --x-assign fast --x-initial fast --no-assert -Wno-fatal --unroll-count 1000000 --unroll-stmts 100000000 \
        -CFLAGS -O2 --top-module top top.v tb.cpp -o sim >build.log 2>&1); then
      printf '%-13s FAILED build (%s/build.log)\n' "$name" "$d"
      continue
    fi
  fi
  cycles=$(cat "$d/cycles")
  best=""
  for _ in 1 2 3 4 5; do
    set -- $(taskset -c 2 "$d/obj_dir/sim" "$cycles")
    best=$(awk -v a="$2" -v b="${best:-1e30}" 'BEGIN { print (a < b) ? a : b }')
  done
  awk -v n="$name" -v c="$cycles" -v s="$best" 'BEGIN { printf "%-13s %10d %9.3f %12.0f %10.1f\n", n, c, s, c / s, s * 1e9 / c }'
done
