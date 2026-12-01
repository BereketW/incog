# Incog prompt badge and tab title for fish. Sourced from $HOME/.profile.incog.

set -q INCOG_SESSION; or return 0
set -q _INCOG_PROMPT_LOADED; and return 0
set -g _INCOG_PROMPT_LOADED 1

set -g _incog_label $INCOG_INDICATOR
test -n "$_incog_label"; or set -g _incog_label incognito
if test "$INCOG_SESSION" = ephemeral
    set -g _incog_colour ff8700
else
    set -g _incog_colour 0087ff
end

functions -q fish_prompt; and functions -c fish_prompt _incog_inner_prompt
function fish_prompt
    set_color -o black -b $_incog_colour
    echo -n " $_incog_label "
    set_color normal
    echo -n ' '
    if functions -q _incog_inner_prompt
        _incog_inner_prompt
    else
        echo -n '> '
    end
end

function fish_title
    echo "incog: $_incog_label · "(prompt_pwd)
end
