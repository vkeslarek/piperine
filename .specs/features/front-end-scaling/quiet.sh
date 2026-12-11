#!/bin/sh
# The quiet protocol of a timing run (spec A7, verification finding F3). Usage: quiet.sh <label> <command...>.
# Runs <command> pinned to core 2 (`taskset -c 2`), prints `LOADAVG <label> start|end <the 5 fields of /proc/loadavg>`
# before and after it, and prints `QUIET <label>` only when the one-minute load is under 4 at both ends and no
# `cargo` or `rustc` process ran when the command started. The exit code is the command's. A timing proof cites the
# `QUIET` line (`BUSY` is the other word): a figure judged without it was not taken on a quiet machine and does not count.
# The target is built first, unpinned (the `cargo test` of <command> up to its `--`, plus `--no-run`): a build pinned to one core
# raises the load it is judged by.
set -u
label=${1:?a label}
shift
bound=4
build=''
seen=0
for word in "$@"; do
  [ "$word" = "--" ] && break
  [ "$word" = cargo ] && seen=1
  [ "$seen" -eq 1 ] && build="$build $word"
done
[ -n "$build" ] && { $build --no-run || exit $?; }
others=$(pgrep -x cargo | wc -l)
others=$((others + $(pgrep -x rustc | wc -l)))
echo "LOADAVG $label start $(cat /proc/loadavg)"
start_load=$(cut -d' ' -f1 /proc/loadavg)
taskset -c 2 "$@"
code=$?
echo "LOADAVG $label end $(cat /proc/loadavg)"
end_load=$(cut -d' ' -f1 /proc/loadavg)
if awk -v a="$start_load" -v b="$end_load" -v n="$bound" 'BEGIN { exit !(a < n && b < n) }' && [ "$others" -eq 0 ]; then
  echo "QUIET $label"
else
  echo "BUSY $label: load $start_load to $end_load (bound $bound), $others cargo or rustc processes at the start"
fi
exit $code
