#!/bin/sh
# Every non-test .rs file is at most 300 lines, and every .rs file starts with
# a `//!` header that says what it is. A file over the limit is split where
# its responsibilities part, or carries `line-budget-exempt: <reason>`.
# Test files have no length limit: a suite is a list of independent cases.
set -eu

HARD_MAX=300
cd "$(dirname "$0")/.."

is_test() {
    case $1 in
    tests/* | */tests/* | */tests.rs) return 0 ;;
    *) return 1 ;;
    esac
}

files=$(find src tests fuzz/fuzz_targets -name '*.rs' | LC_ALL=C sort)
count=$(printf '%s\n' "$files" | grep -c . || true)
if [ "$count" -lt 20 ]; then
    echo "line-budget: only $count files found; the scan is broken" >&2
    exit 1
fi

violations=$(
    printf '%s\n' "$files" |
    while IFS= read -r f; do
        lines=$(wc -l < "$f")
        if ! is_test "$f" && [ "$lines" -gt "$HARD_MAX" ] &&
            ! grep -q 'line-budget-exempt:' "$f"; then
            echo "$f is $lines lines (max $HARD_MAX)"
        fi
        case $(head -1 "$f") in
            ("//!"*) ;;
            (*) echo "$f has no //! header on its first line" ;;
        esac
    done
)

if [ -n "$violations" ]; then
    printf '%s\n' "$violations" | sed 's/^/line-budget: /' >&2
    exit 1
fi
echo "line-budget: OK"
