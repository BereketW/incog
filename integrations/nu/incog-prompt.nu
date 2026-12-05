# Incog prompt badge for Nushell. Sourced from config.nu.
# Top-level assignments only, so it works whichever way Nushell scopes blocks.
let incog_on = ($env.INCOG_SESSION? | default "" | is-not-empty)
let incog_label = ($env.INCOG_INDICATOR? | default ($env.INCOG_PROFILE? | default "incognito"))
let incog_colour = if (($env.INCOG_SESSION? | default "") == "ephemeral") { "208" } else { "33" }
let incog_badge = $"(ansi --escape $'1;30;48;5;($incog_colour)m') ($incog_label) (ansi reset) "
let incog_prev = ($env.PROMPT_COMMAND? | default {|| $env.PWD })
$env.PROMPT_COMMAND = if not $incog_on {
    $incog_prev
} else if ($incog_prev | describe | str starts-with "closure") {
    {|| $"($incog_badge)(do $incog_prev)" }
} else {
    {|| $"($incog_badge)($incog_prev)" }
}
