# Incog prompt badge and tab title for bash. Sourced from $HOME/.profile.incog.

[ -n "$INCOG_SESSION" ] || return 0
[ -z "$_INCOG_PROMPT_LOADED" ] || return 0
_INCOG_PROMPT_LOADED=1

_incog_label="${INCOG_INDICATOR:-${INCOG_PROFILE:-incognito}}"
if [ "$INCOG_SESSION" = ephemeral ]; then _incog_colour=208; else _incog_colour=33; fi

# Escape prompt metacharacters in the label (profile names are restricted anyway).
_incog_badge="${_incog_label//\\/\\\\}"
_incog_badge="${_incog_badge//\$/\\\$}"
PS1="\[\e[1;30;48;5;${_incog_colour}m\] ${_incog_badge} \[\e[0m\] ${PS1}"

_incog_title() { printf '\e]2;incog: %s · %s\a' "$_incog_label" "${PWD/#$HOME/\~}"; }
case ";${PROMPT_COMMAND};" in
  *";_incog_title;"*) ;;
  *) PROMPT_COMMAND="${PROMPT_COMMAND:+${PROMPT_COMMAND};}_incog_title" ;;
esac
