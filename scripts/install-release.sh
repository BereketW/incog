#!/usr/bin/env bash
# Install incog + incog-exec to PREFIX (default: ~/.local/bin).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PREFIX="${PREFIX:-$HOME/.local/bin}"
MODE="${MODE:-release}"

cd "$ROOT"
cargo build "--$MODE" --bins
install -m755 "$ROOT/target/$MODE/incog" "$ROOT/target/$MODE/incog-exec" "$PREFIX/"

cat <<EOF
Installed to $PREFIX
Add to your shell rc:
  export PATH="$PREFIX:\$PATH"
  export INCOG_EXEC="$PREFIX/incog-exec"
  source $ROOT/integrations/zsh/incog.zsh
EOF