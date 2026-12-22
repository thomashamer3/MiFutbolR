#!/usr/bin/env bash
# Re-records tests/fixtures/c_golden/cases.jsonl from the original MiFutbolC code.
# utils.c cannot be linked alone (it needs the whole app), so this extracts the
# original text of the pure functions under test and compiles only them.
# Usage (from mifutbolr/): scripts/c_golden/regen.sh [path/to/MiFutbolC]
set -euo pipefail

C="${1:-../../MiFutbolC}"
HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="$HERE/../../tests/fixtures/c_golden/cases.jsonl"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

FUNCS="safe_strnlen html_escape_a format_date_for_display convert_display_date_to_storage"

{
    printf '#include <stdio.h>\n#include <string.h>\n'
    for f in $FUNCS; do
        # Signature at column 0 (may span lines); a ";" before "{" means a prototype, so skip it.
        # Print from the signature to the closing brace at column 0 (Allman style).
        awk -v f="$f" '
            !on && !sig && $0 ~ "^[A-Za-z].*[ *]" f "\\(" { sig = $0 "\n"; if ($0 ~ /;[[:space:]]*$/) sig = ""; next }
            sig && !on { if (/^\{/) { on = 1; printf "%s", sig } else if (/;[[:space:]]*$/) { sig = ""; next } else { sig = sig $0 "\n"; next } }
            on { print }
            on && /^}/ { exit }
        ' "$C/utils.c"
    done
} > "$WORK/extracted.c"

for f in $FUNCS; do
    grep -q "[ *]$f(" "$WORK/extracted.c" || { echo "missing $f in $C/utils.c" >&2; exit 1; }
done

gcc -O0 -Wall "$HERE/gen_golden.c" "$WORK/extracted.c" -o "$WORK/gen_golden.exe"
commit="$(git -C "$C" rev-parse --short HEAD 2>/dev/null || echo unknown)"
mkdir -p "$(dirname "$OUT")"
"$WORK/gen_golden.exe" "$commit" > "$OUT"
echo "wrote $(wc -l < "$OUT") lines to $OUT"
