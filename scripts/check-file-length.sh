#!/bin/sh
# Enforces the file size rule in CLAUDE.md: warn above 500 lines, fail above 600.
set -eu
cd "$(dirname "$0")/.."
git ls-files --cached --others --exclude-standard |
    grep -E '\.(rs|ts|tsx|js|css|sql|sh|ya?ml)$' |
    while read -r file; do
        [ -f "$file" ] || continue
        lines=$(wc -l < "$file")
        if [ "$lines" -gt 600 ]; then
            echo "FAIL $file: $lines lines (limit 600)"
        elif [ "$lines" -gt 500 ]; then
            echo "warn $file: $lines lines (target 500)"
        fi
    done | { ! { tee /dev/stderr | grep -q '^FAIL'; }; } 2>&1
