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
# Ctrl+Alt+I: session menu. The chosen command lands in the line editor and runs
# like a typed command (history, job control). Terminals send Ctrl+Alt+I as Esc Tab.
incog-pick() {
  local cmd
  cmd=$(command incog pick --print) || return
  print -s -- "$cmd"
  eval "$cmd"
}

_incog_pick_widget() {
  local cmd
  cmd=$(command incog pick --print </dev/tty) || { zle reset-prompt; return; }
  BUFFER=$cmd
  zle accept-line
}
zle -N _incog_pick_widget
bindkey '^[^I' _incog_pick_widget
