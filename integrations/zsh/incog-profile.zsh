# zsh for an Incog profile (not your host ~/.zshrc). Edit it freely: Incog
# only replaces this file while it is unchanged from the version it wrote.

# Your host shell's theme and plugins (Oh My Zsh, Powerlevel10k, plugins you
# source yourself, Starship), read-only, rewritten by Incog at
# each session start (turn off with [shell] host_theme = false). Delete this
# block to manage the shell yourself, e.g. with your own Oh My Zsh install in
# this profile, which then takes precedence.
if [[ -f "$HOME/.incog/host-theme.zsh" ]]; then
  source "$HOME/.incog/host-theme.zsh"
else
  autoload -Uz compinit && compinit -C 2>/dev/null
  autoload -Uz promptinit && promptinit 2>/dev/null
  prompt adam1 2>/dev/null
fi

[[ -f "$HOME/.profile.incog" ]] && source "$HOME/.profile.incog"
