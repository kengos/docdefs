#!/bin/sh
# Runs one gate: `gate.sh <name> <make goal> [<narrowing>...]`. Prints one PASS or FAIL line,
# keeps the whole output in .make-logs/<name>.log, and exits with the gate's
# own code. A failure is also copied to .make-logs/last-error.log.
# The narrowing, such as F=<filter>, is shown in that line.
# V=1 streams the output instead and writes no log.
set -eu

name=$1
goal=$2
shift 2
ran="$name${*:+ ($*)}"
if [ "${V:-}" = 1 ]; then
    exec "${MAKE:-make}" --no-print-directory "$goal"
fi

mkdir -p .make-logs
log=.make-logs/$name.log
status=0
"${MAKE:-make}" --no-print-directory "$goal" > "$log" 2>&1 || status=$?
last=.make-logs/last-error.log
if [ "$status" -eq 0 ]; then
    # A failure this gate no longer has is not left behind.
    if [ -f "$last" ] && [ "$(head -1 "$last")" = "# gate $name" ]; then rm "$last"; fi
    echo "PASS $ran"
    exit 0
fi
{ echo "# gate $name"; echo "# exit $status"; cat "$log"; } > "$last"
echo "FAIL $ran (exit $status); see $last"
exit "$status"
