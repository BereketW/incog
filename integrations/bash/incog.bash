# Incog shell helpers — source from ~/.bashrc
# Requires `incog` on PATH.

incognito() {
  command incog --temporary "$@"
}

incog-profile() {
  if [ $# -lt 1 ]; then
    echo "usage: incog-profile NAME [incog args...]" >&2
    return 2
  fi
  local name="$1"
  shift
  command incog --profile "$name" "$@"
}

incog-run() {
  command incog run -- "$@"
}

incog_integrations() {
  command incog integrations list
}
# Ctrl+Alt+I: session menu (terminals send it as Esc Tab).
incog-pick() {
  local cmd
  cmd=$(command incog pick --print) || return
  history -s "$cmd"
  eval "$cmd"
}
if [[ $- == *i* ]]; then
  bind -x '"\e\C-i": incog-pick' 2>/dev/null
fi
