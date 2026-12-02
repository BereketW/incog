#!/usr/bin/env bash
# Performance measurements from SRS 16.5 (NFR-001: a basic session should
# start within 500 ms). Uses scratch config/data dirs; never your profiles.
#   cargo build --release && ./scripts/bench.sh [runs]
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="${INCOG_BIN:-$ROOT/target/release/incog}"
RUNS="${1:-20}"
S="$(mktemp -d)"
trap 'rm -rf "$S"' EXIT
mkdir -p "$S/project"
cd "$S/project"
I() { env -i HOME="$S" PATH=/usr/bin:/bin TERM=dumb XDG_DATA_HOME="$S/data" \
        XDG_CONFIG_HOME="$S/config" INCOG_EXEC="$(dirname "$BIN")/incog-exec" "$BIN" "$@"; }
ms() { date +%s%N; }
stats() { sort -n | awk '{a[NR]=$1} END {printf "median %d ms, p90 %d ms, min %d ms, max %d ms (n=%d)\n", a[int((NR+1)/2)], a[int(NR*0.9+0.5)], a[1], a[NR], NR}'; }

I run -- true >/dev/null 2>&1 || { echo "incog cannot start a session here"; exit 1; }

echo "== session start to exit (incog run -- true): create, sandbox, run, clean up"
for policy in private project restricted; do
  printf '%-11s ' "$policy"
  for _ in $(seq "$RUNS"); do t0=$(ms); I --policy "$policy" run -- true >/dev/null 2>&1; echo $(( ($(ms) - t0) / 1000000 )); done | stats
done

echo "== baseline without Incog (bwrap only, same binds as nothing)"
printf '%-11s ' "bare bwrap"
for _ in $(seq "$RUNS"); do t0=$(ms); bwrap --ro-bind / / --dev /dev --proc /proc true; echo $(( ($(ms) - t0) / 1000000 )); done | stats

echo "== cleanup duration (temporary home with 2000 files)"
for _ in $(seq 5); do
  t0=$(ms); I run -- sh -c 'mkdir -p ~/w && cd ~/w && i=0; while [ $i -lt 2000 ]; do echo x > f$i; i=$((i+1)); done' >/dev/null 2>&1; t1=$(ms)
  t2=$(ms); I run -- sh -c 'mkdir -p ~/w' >/dev/null 2>&1; t3=$(ms)
  echo $(( ((t1 - t0) - (t3 - t2)) / 1000000 ))
done | stats | sed 's/^/write+remove 2000 files: /'

echo "== memory: peak RSS of the incog supervisor"
/usr/bin/time -f "%M" -o "$S/rss" env -i HOME="$S" PATH=/usr/bin:/bin XDG_DATA_HOME="$S/data" \
  XDG_CONFIG_HOME="$S/config" "$BIN" run -- sleep 1 >/dev/null 2>&1 || true
echo "incog run -- sleep 1: $(cat "$S/rss") KB peak RSS (includes the sandboxed child)"

echo "== concurrent sessions: 10 idle sessions"
for _ in $(seq 10); do I --name bench run -- sleep 4 >/dev/null 2>&1 & done
sleep 2
total=0; count=0
for pid in $(pgrep -f "^$BIN" || true); do
  kb=$(awk '/^VmRSS/ {print $2}' "/proc/$pid/status" 2>/dev/null || echo 0); total=$((total + kb)); count=$((count + 1))
done
echo "incog supervisors: $count processes, $((total / 1024)) MB RSS total, $(( total / (count > 0 ? count : 1) )) KB each"
wait
