#!/usr/bin/env bash
# End-to-end feature check: drives every Incog feature through the real
# binary, in an isolated fixture (temporary HOME, config and data; your own
# Incog state is not touched). Prints PASS / FAIL / SKIP per check and exits 1
# if anything failed.
#
#   scripts/feature-test.sh                       # uses target/debug/incog
#   INCOG=/usr/bin/incog scripts/feature-test.sh  # an installed build
#
# Security boundaries are checked by scripts/security-audit.py and the
# sandbox acceptance tests (cargo test -- --ignored); this checks features.
set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd)
INCOG=${INCOG:-$ROOT/target/debug/incog}
[ -x "$INCOG" ] || { echo "no incog binary at $INCOG (cargo build, or set INCOG)"; exit 2; }
if [ -z "${INCOG_EXEC:-}" ] && [ -x "$(dirname "$INCOG")/incog-exec" ]; then
  export INCOG_EXEC="$(dirname "$INCOG")/incog-exec"
fi

FX=$(mktemp -d "${TMPDIR:-/tmp}/incog-ft-XXXXXX")
trap 'chmod -R u+w "$FX" 2>/dev/null; rm -rf "$FX"' EXIT
H=$FX/home P=$FX/project
mkdir -p "$H/.ssh" "$P" "$FX/tmp" "$FX/config/incog/policies"
echo "HOST-PRIVATE-KEY" > "$H/.ssh/id_ed25519"; chmod 700 "$H/.ssh"; chmod 600 "$H/.ssh/id_ed25519"
printf '[user]\n\tname = Host Person\n\temail = host@example.com\n' > "$H/.gitconfig"

pass=0 fail=0 skip=0
FAILED=()
ok()   { pass=$((pass+1)); printf '  \033[32mPASS\033[0m %s\n' "$1"; }
bad()  { fail=$((fail+1)); FAILED+=("$1"); printf '  \033[31mFAIL\033[0m %s\n' "$1"; [ -n "${2:-}" ] && printf '       %s\n' "$2" | head -c 600 && echo; }
skp()  { skip=$((skip+1)); printf '  \033[33mSKIP\033[0m %s (%s)\n' "$1" "$2"; }
section() { printf '\n\033[1m%s\033[0m\n' "$1"; }
# Run incog in the fixture, from the project directory.
inc() { (cd "$P" && env -i HOME="$H" USER="${USER:-user}" PATH=/usr/local/bin:/usr/bin:/bin TERM=xterm-256color \
        XDG_CONFIG_HOME="$FX/config" XDG_DATA_HOME="$FX/data" XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}" \
        TMPDIR="$FX/tmp" INCOG_EXEC="${INCOG_EXEC:-}" GITHUB_TOKEN=ft-host-token-leak "${EXTRA_ENV[@]}" "$INCOG" "$@"); }
EXTRA_ENV=()
# check NAME EXPECTED-REGEX -- incog args...   (stdout+stderr must match)
check() {
  local name=$1 want=$2; shift 3
  local out; out=$(inc "$@" 2>&1)
  if grep -Eq -- "$want" <<<"$out"; then ok "$name"; else bad "$name" "$out"; fi
}
# check_not NAME FORBIDDEN-REGEX -- args...
check_not() {
  local name=$1 deny=$2; shift 3
  local out; out=$(inc "$@" 2>&1)
  if grep -Eq -- "$deny" <<<"$out"; then bad "$name" "$out"; else ok "$name"; fi
}
rows() { sqlite3 "$FX/data/incog/incog.db" "$1" 2>/dev/null; }
temp_homes() { find "$FX/tmp" -maxdepth 1 -name 'incog-*' -type d 2>/dev/null | wc -l; }
wait_for() { for _ in $(seq 1 "${2:-50}"); do eval "$1" && return 0; sleep 0.2; done; return 1; }

echo "incog: $INCOG"; inc version | head -1

section "Basics"
check "version"                          "^incog [0-9]"            -- version
check "doctor finds bubblewrap"          "bubblewrap|bwrap"        -- doctor
for sh in bash zsh fish; do
  check "completion $sh"                 "incog"                   -- completion $sh
done
check "policy list has every preset"     "agent-strict"            -- policy list
out=$(inc policy list 2>&1)
for p in private ephemeral project restricted agent agent-strict standard; do
  grep -qw -- "$p" <<<"$out" && ok "policy list: $p" || bad "policy list: $p" "$out"
done
check "policy validate (all)"            "ok|valid"                -- policy validate
check "policy inspect agent-strict"      "proxy|allow_domains|api.anthropic.com" -- policy inspect agent-strict
check "policy show project"              "project"                 -- policy show project

section "Incognito sessions"
check "runs a command"                   "^hello$"                 -- run -- /bin/echo hello
check "temporary home, not the host's"   "^home=$FX/tmp/incog-"    -- run -- /bin/sh -c 'echo home=$HOME'
check "marked as incognito"              "ephemeral|incognito"     -- run -- /bin/sh -c 'echo $INCOG_SESSION $INCOG_INDICATOR'
check "no shell history"                 "^/dev/null 0$"           -- run -- /bin/sh -c 'echo $HISTFILE $HISTSIZE'
check_not "host token not passed in"     "ft-host-token-leak"      -- run -- /bin/sh -c 'env'
check_not "host SSH key not visible"     "HOST-PRIVATE-KEY"        -- run -- /bin/sh -c "cat $H/.ssh/id_ed25519 2>&1"
check "host git identity not used"       "^none$"                  -- run -- /bin/sh -c 'git config user.name || echo none'
out=$(inc run -- /bin/sh -c 'exit 7' 2>/dev/null; echo "rc=$?"); grep -q "rc=7" <<<"$out" && ok "exit code is the command's" || bad "exit code is the command's" "$out"
inc run -- /bin/sh -c 'echo x > $HOME/f' >/dev/null 2>&1
check "options after run work too"       "^restricted-offline$"    -- run --policy restricted -- /bin/sh -c 'getent hosts example.com >/dev/null || echo restricted-offline'
check "options before run work"          "^restricted-offline$"    -- --policy restricted run -- /bin/sh -c 'getent hosts example.com >/dev/null || echo restricted-offline'
check_not "subcommand help is not cluttered" "--max-age|--window"  -- profile create --help
# Listings: a table on a terminal, the stable one-line format when piped.
tty_out=$(python3 -c '
import os, pty, sys
pid, fd = pty.fork()
if pid == 0:
    os.environ["NO_COLOR"] = "1"
    os.execv(sys.argv[1], sys.argv[1:])
out = b""
while True:
    try:
        d = os.read(fd, 65536)
    except OSError:
        break
    if not d:
        break
    out += d
os.waitpid(pid, 0)
sys.stdout.write(out.decode("utf8", "replace"))
' "$INCOG" policy list 2>&1)
grep -q "╭" <<<"$tty_out" && grep -q "KERNEL GUARDS" <<<"$tty_out" && ok "listings draw a table on a terminal" || bad "listings draw a table on a terminal" "$tty_out"
check "listings stay one line per item when piped" "^private$" -- policy list
man_dir="$FX/man"; inc man "$man_dir" >/dev/null 2>&1
[ -f "$man_dir/incog.1" ] && [ -f "$man_dir/incog-profile-create.1" ] && [ "$(ls "$man_dir" | wc -l)" -ge 30 ] \
  && ok "man pages for every command" || bad "man pages for every command" "$(ls "$man_dir" 2>&1 | head -3)"
[ "$(temp_homes)" = 0 ] && ok "home deleted on exit" || bad "home deleted on exit" "$(ls "$FX/tmp")"
[ "$(rows "select count(*) from sessions where session_type='ephemeral'")" = 0 ] && ok "no session record left" || bad "no session record left"
mkdir -p "$FX/other"
check "--project sets the working dir"   "^$FX/other$"             -- run --project "$FX/other" -- /bin/pwd
check "--project dir is writable"        "^written$"               -- run --project "$FX/other" -- /bin/sh -c 'echo hi > out && echo written'
[ -f "$FX/other/out" ] && ok "project changes are kept" || bad "project changes are kept"
check "--preview shows, does not start"  "network|filesystem|Policy|policy" -- run --preview -- /bin/echo SHOULD-NOT-RUN
check_not "--preview runs nothing"       "^SHOULD-NOT-RUN$"        -- run --preview -- /bin/echo SHOULD-NOT-RUN
check "--debug logs to stderr"           "DEBUG|debug|bwrap"       -- --debug run -- /bin/true
check_not "--debug redacts secrets"      "ft-host-token-leak"      -- --debug run -- /bin/true

# Started from the home directory (a fresh terminal): the session must start,
# in its own home, without sharing the host home.
inc_home() { (cd "$H" && env -i HOME="$H" PATH=/usr/bin:/bin XDG_CONFIG_HOME="$FX/config" XDG_DATA_HOME="$FX/data" \
        XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}" TMPDIR="$FX/tmp" INCOG_EXEC="${INCOG_EXEC:-}" "$INCOG" "$@" 2>&1); }
out=$(inc_home run -- /bin/sh -c "pwd; cat $H/.ssh/id_ed25519 2>/dev/null; echo done")
grep -q "^done$" <<<"$out" && ! grep -q HOST-PRIVATE-KEY <<<"$out" && grep -q "^$FX/tmp/incog-" <<<"$out" \
  && ok "starts from the home directory, without sharing it" || bad "starts from the home directory, without sharing it" "$out"
grep -q "Not sharing this directory" <<<"$out" && ok "says why the directory is not shared" || bad "says why the directory is not shared" "$out"

section "Session management"
(inc run --name ft-bg -- /bin/sleep 60 >/dev/null 2>&1 &)
if wait_for "inc sessions 2>/dev/null | grep -q ft-bg"; then
  ok "sessions lists a running session by name"
  check "inspect by name"                "ft-bg"                   -- inspect ft-bg
  check "close by name"                  "closed|terminated|ft-bg" -- close ft-bg
  wait_for "! inc sessions 2>/dev/null | grep -q ft-bg" 25 && ok "closed session is gone" || bad "closed session is gone"
else
  bad "sessions lists a running session by name" "$(inc sessions 2>&1)"
fi
(inc run --name ft-a -- /bin/sleep 60 >/dev/null 2>&1 &); (inc run --name ft-b -- /bin/sleep 60 >/dev/null 2>&1 &)
wait_for "[ \$(inc sessions 2>/dev/null | grep -c 'ft-[ab]') = 2 ]"
inc close --all --yes >/dev/null 2>&1
wait_for "! inc sessions 2>/dev/null | grep -q 'ft-[ab]'" 25 && ok "close --all --yes" || bad "close --all --yes" "$(inc sessions 2>&1)"
start=$(date +%s); inc run --max-age 3s -- /bin/sleep 60 >/dev/null 2>&1; took=$(( $(date +%s) - start ))
[ "$took" -lt 15 ] && ok "--max-age ends the session (${took}s)" || bad "--max-age ends the session" "took ${took}s"
if command -v python3 >/dev/null; then
  took=$(python3 - "$INCOG" "$P" "$H" "$FX" <<'PY'
import os, pty, sys, time
inc, proj, home, fx = sys.argv[1:]
env = {"HOME": home, "PATH": "/usr/bin:/bin", "TERM": "xterm", "XDG_CONFIG_HOME": fx + "/config",
       "XDG_DATA_HOME": fx + "/data", "TMPDIR": fx + "/tmp",
       "XDG_RUNTIME_DIR": os.environ.get("XDG_RUNTIME_DIR", ""), "INCOG_EXEC": os.environ.get("INCOG_EXEC", "")}
pid, fd = pty.fork()
if pid == 0:
    os.chdir(proj); os.execve(inc, [inc, "run", "--idle-timeout", "1m", "--", "/bin/sleep", "300"], env)
t = time.time()
while True:
    try:
        if not os.read(fd, 1024): break
    except OSError: break
os.waitpid(pid, 0); print(int(time.time() - t))
PY
)
  # The minimum is one minute; it must fire then, not at once and not never.
  [ "${took:-0}" -ge 55 ] && [ "${took:-999}" -lt 120 ] && ok "--idle-timeout ends an idle session (${took}s)" || bad "--idle-timeout ends an idle session" "took ${took}s"
  check "--idle-timeout below 1m rejected" "at least 1m"             -- run --idle-timeout 3s -- /bin/true
else skp "--idle-timeout" "python3 missing"; fi
check "recover runs"                     "recover: "               -- recover

section "Profiles"
check "profile create"                   "work|created"            -- profile create work --description "Work identity"
# The create output tells you how to open the profile; mistakes get a useful hint.
check "create says how to open it"       "incog --profile qa-next"  -- profile create qa-next
check "creating it twice explains"       "E-PROFILE-EXISTS"         -- profile create qa-next
check "update with nothing to change"    "nothing to change"        -- profile update qa-next
check "update says what changed"         "policy: project"          -- profile update qa-next --policy project
inc profile delete qa-next --yes >/dev/null 2>&1
check "close without a session asks which" "incog sessions"         -- close
check "profile list"                     "work"                    -- profile list
check "profile update git identity"      "work|updated"            -- profile update work --git-name "Work Person" --git-email work@example.com --set-env FT_MODE=work
check "profile show includes git identity" "git: Work Person <work@example.com>" -- profile show work
check "git identity inside the profile"  "^Work Person <work@example.com>$" -- --profile work run -- /bin/sh -c 'echo "$(git config user.name) <$(git config user.email)>"'
check "profile env var set"              "^work$"                  -- --profile work run -- /bin/sh -c 'echo $FT_MODE'
check "marked as profile session"        "work|profile"            -- --profile work run -- /bin/sh -c 'echo $INCOG_SESSION $INCOG_INDICATOR $INCOG_PROFILE'
inc --profile work run -- /bin/sh -c 'echo kept > $HOME/persist.txt' >/dev/null 2>&1
check "profile home persists"            "^kept$"                  -- --profile work run -- /bin/sh -c 'cat $HOME/persist.txt'
inc --profile work run -- /bin/bash -ic 'history -s ft-history-marker; history -a' >/dev/null 2>&1
check "bash history kept in the profile" "ft-history-marker"       -- --profile work run -- /bin/sh -c 'cat $HOME/.bash_history 2>/dev/null'
[ "$(rows "select count(*) from sessions where profile_name='work'")" -gt 0 ] && ok "profile sessions are recorded" || bad "profile sessions are recorded"
check "profile env lists variables"      "FT_MODE"                 -- profile env work
check "profile tool add"                 "gh|GH_CONFIG_DIR|added"  -- profile tool add work gh GH_CONFIG_DIR=.config/gh
check "profile tool applies in session"  "/.config/gh$"            -- --profile work run -- /bin/sh -c 'echo $GH_CONFIG_DIR'
check "profile tool list"                "GH_CONFIG_DIR"           -- profile tool list work
check "credential from a command"        "FT_TOKEN|ft-secret|added" -- profile credential add work ft-token --env FT_TOKEN -- /bin/echo ft-secret-value
check "credential reaches the session"   "^ft-secret-value$"       -- --profile work run -- /bin/sh -c 'echo $FT_TOKEN'
check_not "profile env hides the secret" "ft-secret-value"         -- profile env work
check "credential list"                  "ft-token"                -- profile credential list work
EXTRA_ENV=(EDITOR=true VISUAL=true)
check "profile edit (validates on save)" "work|saved|unchanged|^$" -- profile edit work ; true
EXTRA_ENV=()
check_not "bad profile env rejected"     "^updated"                -- profile update work --set-env HOME=/evil
out=$(inc_home --profile work run -- /bin/sh -c 'echo profile-from-home:$(pwd)')
grep -q "profile-from-home:$FX/data/incog/profiles/work" <<<"$out" && ok "profile starts from the home directory" || bad "profile starts from the home directory" "$out"
check "profile in another policy"        "^/project-ok$"           -- --profile work --policy project run -- /bin/sh -c 'test -w . && echo /project-ok'

section "SSH agent and signing"
if command -v ssh-agent >/dev/null && command -v ssh-keygen >/dev/null; then
  eval "$(ssh-agent -s -a "$FX/agent.sock")" >/dev/null
  ssh-keygen -q -t ed25519 -N '' -C ft-key -f "$FX/ftkey" && SSH_AUTH_SOCK=$FX/agent.sock ssh-add -q "$FX/ftkey" 2>/dev/null
  EXTRA_ENV=(SSH_AUTH_SOCK="$FX/agent.sock")
  check_not "agent not forwarded by default" "ft-key"              -- --profile work run -- /bin/sh -c 'ssh-add -l 2>&1'
  inc profile update work --ssh-agent --git-signing-key "$(cat "$FX/ftkey.pub")" --git-signing-format ssh --sign-commits >/dev/null 2>&1
  check "agent forwarded with --ssh-agent" "ft-key"                -- --profile work run -- /bin/sh -c 'ssh-add -l 2>&1'
  check_not "private key not copied in"   "PRIVATE KEY"            -- --profile work run -- /bin/sh -c 'cat $HOME/.ssh/* 2>/dev/null'
  check "SSH-signed commit"               "Good \"git\" signature|gpgsig|-----BEGIN SSH SIGNATURE" -- --profile work run -- /bin/sh -c \
    'cd $(mktemp -d) && git init -q && echo a > a && git add a && git commit -qm signed && (git log --show-signature -1 2>&1; git cat-file -p HEAD)'
  check_not "never under restricted"      "ft-key"                 -- --profile work --policy restricted run -- /bin/sh -c 'ssh-add -l 2>&1'
  EXTRA_ENV=()
  kill "$SSH_AGENT_PID" 2>/dev/null
else skp "SSH agent" "ssh-agent missing"; fi

section "Shells"
for sh in bash zsh fish dash ksh mksh nu; do
  bin=$(command -v $sh) || { skp "shell $sh" "not installed"; continue; }
  check "shell $sh runs in a session"    "^ft-$sh-ok$"             -- --shell "$bin" run -- "$bin" -c "echo ft-$sh-ok"
done
check "POSIX shells get the badge file"  "prompt.sh"               -- run -- /bin/sh -c 'echo $ENV; test -r "$ENV"'

section "Policies"
for p in private ephemeral project restricted agent agent-strict standard; do
  out=$(inc --policy $p run -- /bin/echo ft-policy-ok 2>&1)
  if grep -q '^ft-policy-ok$' <<<"$out"; then ok "policy $p starts"
  elif grep -qi "landlock.*network\|kernel cannot" <<<"$out"; then skp "policy $p" "kernel lacks Landlock network rules"
  else bad "policy $p starts" "$out"; fi
done
check "restricted has no network"        "^offline$"               -- --policy restricted run -- /bin/sh -c 'getent hosts example.com >/dev/null && echo online || echo offline'
cat > "$FX/config/incog/policies/ft-limits.toml" <<'EOF'
name = "ft-limits"
[filesystem]
default = "allow"
[[filesystem.rules]]
path = "$HOME/.ssh"
access = "deny"
[network]
mode = "host"
[process]
new_privileges = false
[limits]
max_open_files = 321
EOF
check "custom policy validates"          "ok|valid"                -- policy validate ft-limits
check "[limits] max_open_files"          "^321$"                   -- --policy ft-limits run -- /bin/sh -c 'ulimit -n'
check "deny rule hides a path"           "^hidden$"                -- --policy ft-limits run -- /bin/sh -c "test -e $H/.ssh/id_ed25519 && echo visible || echo hidden"
printf 'name = "ft-bad"\n[network]\nmode = "restricted"\nallow_domains = ["https://x.com/a"]\n' > "$FX/config/incog/policies/ft-bad.toml"
check "invalid policy rejected"          "allow_domains|scheme|host name" -- policy validate ft-bad
rm -f "$FX/config/incog/policies/ft-bad.toml"
cat > "$FX/config/incog/policies/ft-gh.toml" <<'EOF'
name = "ft-gh"
[filesystem]
default = "allow"
[network]
mode = "restricted"
allow_domains = ["github.com"]
[process]
new_privileges = false
EOF
out=$(inc --policy ft-gh run -- /bin/sh -c 'curl -s -o /dev/null -w "gh=%{http_code} " https://github.com; curl -s -o /dev/null -w "ex=%{http_code}" https://example.com' 2>&1)
if grep -q "gh=000" <<<"$out" && ! curl -s -m 5 -o /dev/null https://github.com; then skp "allow_domains" "no internet"
else
  grep -q "gh=[23]" <<<"$out" && ok "allow_domains: listed host reachable" || bad "allow_domains: listed host reachable" "$out"
  grep -q "ex=000" <<<"$out" && ok "allow_domains: other hosts blocked" || bad "allow_domains: other hosts blocked" "$out"
  grep -q "blocked by policy: example.com" <<<"$out" && ok "allow_domains: blocked hosts reported" || bad "allow_domains: blocked hosts reported" "$out"
fi

section "Integrations and desktop"
check "integrations list"                "git|ssh|claude|codex"    -- integrations list
check "integrations inspect git"         "git"                     -- integrations inspect git
check "integrations profile"             "work|claude|codex|\.config" -- integrations profile work
check "desktop install"                  "installed|Incog|desktop" -- desktop install
ls "$FX/data/applications/"*incog*.desktop >/dev/null 2>&1 && ok "launcher entry written" || bad "launcher entry written" "$(ls -R "$FX/data" 2>&1 | head -20)"
grep -qs "work" "$FX/data/applications/"*incog*.desktop && ok "launcher has a profile action" || bad "launcher has a profile action"
check "desktop remove"                   "removed|Incog|desktop"   -- desktop remove
ls "$FX/data/applications/"*incog*.desktop >/dev/null 2>&1 && bad "launcher entry removed" || ok "launcher entry removed"

section "Cleanup of profiles"
check "profile delete"                   "deleted|removed|work"    -- profile delete work --yes
inc profile create ft-keep >/dev/null 2>&1
check "profile delete asks first"        "pass --yes"              -- profile delete ft-keep
inc profile list 2>&1 | grep -qw ft-keep && ok "unconfirmed delete keeps the profile" || bad "unconfirmed delete keeps the profile"
check "profile delete --yes"             "deleted"                 -- profile delete ft-keep --yes
inc profile list 2>&1 | grep -qw work && bad "profile is gone" "$(inc profile list 2>&1)" || ok "profile is gone"

section "Not checked here (need a desktop or another machine)"
for x in "--window (opens a terminal window)" "tray icon" "pick / Ctrl+Alt+I menu" \
         "kitty styling and background tint (unit-tested; check in a real terminal)" \
         ".deb / RPM / AUR packages (built and smoke-tested in CI and release)"; do
  skp "$x" "manual"
done

printf '\n%d passed, %d failed, %d skipped\n' "$pass" "$fail" "$skip"
if [ "$fail" -gt 0 ]; then printf 'failed:\n'; printf '  %s\n' "${FAILED[@]}"; exit 1; fi
