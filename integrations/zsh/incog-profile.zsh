# Minimal zsh bootstrap for an Incog profile home (not your host ~/.zshrc).
# Customise this file inside the profile; it is never overwritten after create
# unless you run `incog profile import-shell-config NAME`.

[[ -f "$HOME/.profile.incog" ]] && source "$HOME/.profile.incog"

# Sensible defaults when the host omz/theme tree is not copied.
autoload -Uz compinit && compinit -C 2>/dev/null
autoload -Uz promptinit && promptinit 2>/dev/null
prompt adam1 2>/dev/null

# After first login you may install Oh My Zsh *into this profile*:
#   git clone https://github.com/ohmyzsh/ohmyzsh "$HOME/.oh-my-zsh"
# then set ZSH and plugins here.