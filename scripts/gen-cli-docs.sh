#!/usr/bin/env bash
# Regenerate docs/user/cli.md from the binary's --help output.
#   cargo build && ./scripts/gen-cli-docs.sh
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="${INCOG_BIN:-$ROOT/target/debug/incog}"
out="$ROOT/docs/user/cli.md"
section() {
  local title="$1"; shift
  printf '\n## `%s`\n\n```text\n' "$title"
  "$BIN" "$@" --help | sed 's/[[:space:]]*$//'
  printf '```\n'
}
{
  printf '# CLI reference\n\nGenerated from `incog --help` by `scripts/gen-cli-docs.sh`; do not edit by hand.\n'
  section "incog"
  for cmd in run sessions inspect close recover doctor pick tray desktop completion version; do
    section "incog $cmd" "$cmd"
  done
  for cmd in create list show edit env update delete import-shell-config credential tool; do
    section "incog profile $cmd" profile "$cmd"
  done
  for cmd in add remove list; do section "incog profile tool $cmd" profile tool "$cmd"; done
  for cmd in list show validate inspect; do section "incog policy $cmd" policy "$cmd"; done
  section "incog integrations" integrations
} > "$out"
echo "wrote $out ($(wc -l < "$out") lines)"
