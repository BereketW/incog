# Incog prompt badge and tab title for POSIX shells (dash, ksh, mksh, busybox
# sh). Interactive POSIX shells read the file named by $ENV; Incog points it here.
# Plain POSIX: no `source`, no arrays, no prompt escapes beyond what dash knows.
if [ -n "$INCOG_SESSION" ] && [ -z "$_INCOG_PROMPT_LOADED" ]; then
  _INCOG_PROMPT_LOADED=1
  _incog_label="${INCOG_INDICATOR:-${INCOG_PROFILE:-incognito}}"
  if [ "$INCOG_SESSION" = ephemeral ]; then _incog_colour=208; else _incog_colour=33; fi
  _incog_esc=$(printf '\033')
  _incog_bel=$(printf '\007')
  PS1="${_incog_esc}]2;incog: ${_incog_label}${_incog_bel}${_incog_esc}[1;30;48;5;${_incog_colour}m ${_incog_label} ${_incog_esc}[0m ${PS1:-\$ }"
fi
