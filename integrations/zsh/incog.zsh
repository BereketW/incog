# Incog shell helpers — add to ~/.zshrc: source /path/to/incog/integrations/zsh/incog.zsh

incognito() {
  command incog --temporary "$@"
}

incog-profile() {
  if (( $# < 1 )); then
    print -u2 "usage: incog-profile NAME [incog args...]"
    return 2
  fi
  local name="$1"
  shift
  command incog --profile "$name" "$@"
}

incog-run() {
  command incog run -- "$@"
}

incog-integrations() {
  command incog integrations list
}