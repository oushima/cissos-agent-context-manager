#!/bin/sh
# Privacy / secret gate for staged files. Mirrors the patterns enforced by
# `cissos check` and crates/cli/tests/repo_hygiene.rs.
# Usage: scripts/privacy-check.sh [--all]
set -eu

if [ "${1:-}" = "--all" ]; then
  files=$(git ls-files)
else
  files=$(git diff --cached --name-only --diff-filter=ACMR)
fi
[ -z "$files" ] && exit 0

patterns='AKIA[0-9A-Z]{16}|gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{20,}|sk-(proj-|ant-)?[A-Za-z0-9_-]{20,}|AIza[0-9A-Za-z_-]{35}|xox[baprs]-[0-9A-Za-z-]{10,}|-----BEGIN [A-Z ]*PRIVATE KEY-----|/Users/[A-Za-z0-9._-]+/|/home/[A-Za-z0-9._-]+/|[A-Z]:\\\\Users\\\\[A-Za-z0-9._-]+\\\\'

status=0
for f in $files; do
  [ -f "$f" ] || continue
  case "$f" in
    *.DS_Store) echo "privacy-check: refusing to commit $f" >&2; status=1; continue ;;
  esac
  if grep -nEI "$patterns" "$f" | grep -v 'cissos:ignore-secret' >/dev/null 2>&1; then
    echo "privacy-check: possible secret or personal path in $f" >&2
    status=1
  fi
done
exit $status
