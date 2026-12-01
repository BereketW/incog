# Incog prompt badge — works with Powerlevel10k and plain zsh.
# Sourced from $HOME/.profile.incog when INCOG_SESSION is set.

[[ -z "$INCOG_SESSION" && -z "$INCOG_PROFILE" ]] && return 0

incog_label() {
  if [[ -n "$INCOG_INDICATOR" ]]; then
    print -r -- "$INCOG_INDICATOR"
  elif [[ -n "$INCOG_PROFILE" ]]; then
    print -r -- "profile:$INCOG_PROFILE"
  elif [[ "$INCOG_SESSION" == ephemeral ]]; then
    print -r -- incognito
  else
    return 1
  fi
}

# Powerlevel10k custom segment (prepended on first precmd)
incog_p10k_register() {
  (( $+functions[p10k] )) || return 0
  typeset -g POWERLEVEL9K_INCOG_META_FOREGROUND=208
  typeset -g POWERLEVEL9K_INCOG_META_BACKGROUND=black
  typeset -g POWERLEVEL9K_INCOG_META_VISUAL_IDENTIFIER_EXPANSION='󱦰'

  if [[ $POWERLEVEL9K_LEFT_PROMPT_ELEMENTS[(ie)incog_meta] == 0 ]]; then
    typeset -g POWERLEVEL9K_LEFT_PROMPT_ELEMENTS=(incog_meta $POWERLEVEL9K_LEFT_PROMPT_ELEMENTS)
  fi
}

prompt_incog_meta() {
  local label
  label=$(incog_label) || return
  p10k segment -f 208 -b black -i '󱦰' -t "$label"
}

_incog_prompt_once() {
  incog_p10k_register
  if ! (( $+functions[p10k] )); then
  local label
    label=$(incog_label) || return
    PS1="[%F{208}󱦰 %B${label}%b%f] $PS1"
  fi
  add-zsh-hook -d precmd _incog_prompt_once 2>/dev/null
}

add-zsh-hook precmd _incog_prompt_once 2>/dev/null || true