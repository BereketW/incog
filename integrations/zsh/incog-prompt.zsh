# Incog prompt badge and tab title for zsh (plain prompts and Powerlevel10k).
# Sourced from $HOME/.profile.incog inside a session.

[[ -z "$INCOG_SESSION" && -z "$INCOG_PROFILE" ]] && return 0

incog_label() {
  if [[ -n "$INCOG_INDICATOR" ]]; then
    print -r -- "$INCOG_INDICATOR"
  elif [[ -n "$INCOG_PROFILE" ]]; then
    print -r -- "$INCOG_PROFILE"
  elif [[ "$INCOG_SESSION" == ephemeral ]]; then
    print -r -- incognito
  else
    return 1
  fi
}

# Orange = incognito, blue = profile (same colours as the session banner).
incog_colour() {
  [[ "$INCOG_SESSION" == ephemeral ]] && print 208 || print 33
}

# Powerlevel10k segment; the glyph needs a Nerd Font, which p10k already requires.
incog_p10k_register() {
  (( $+functions[p10k] )) || return 0
  if [[ $POWERLEVEL9K_LEFT_PROMPT_ELEMENTS[(ie)incog_meta] -gt ${#POWERLEVEL9K_LEFT_PROMPT_ELEMENTS} ]]; then
    typeset -g POWERLEVEL9K_LEFT_PROMPT_ELEMENTS=(incog_meta $POWERLEVEL9K_LEFT_PROMPT_ELEMENTS)
  fi
}

prompt_incog_meta() {
  local label
  label=$(incog_label) || return
  p10k segment -f 0 -b "$(incog_colour)" -i '󱦰' -t "$label"
}

# Runs after other precmd hooks (e.g. Oh My Zsh auto-title) so our title wins.
_incog_title() {
  local label
  label=$(incog_label) || return
  print -Pn "\e]2;incog: ${label//\%/%%} · %~\a"
}

# Themes (promptinit, Oh My Zsh) may rebuild PS1 in their own precmd hooks, so
# re-apply the badge every prompt from a hook registered after theirs.
_incog_badge() {
  (( $+functions[p10k] )) && return 0
  local label badge
  label=$(incog_label) || return
  badge="%K{$(incog_colour)}%F{0}%B ${label//\%/%%} %b%f%k "
  [[ "$PS1" == "$badge"* ]] || PS1="$badge$PS1"
}

_incog_prompt_once() {
  add-zsh-hook -d precmd _incog_prompt_once 2>/dev/null
  incog_p10k_register
  add-zsh-hook precmd _incog_badge 2>/dev/null
  add-zsh-hook precmd _incog_title 2>/dev/null
  _incog_badge
  _incog_title
}

autoload -Uz add-zsh-hook 2>/dev/null
if [[ -z "$_INCOG_PROMPT_LOADED" ]]; then
  typeset -g _INCOG_PROMPT_LOADED=1
  add-zsh-hook precmd _incog_prompt_once 2>/dev/null
fi
