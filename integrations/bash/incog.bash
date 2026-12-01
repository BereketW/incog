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