# Minimal bash bootstrap for an Incog profile home.
# Sourced from .bashrc; login shells use .bash_profile → .bashrc (see shell_bootstrap).

if [[ -f "$HOME/.profile.incog" ]]; then
  # shellcheck source=/dev/null
  source "$HOME/.profile.incog"
fi

# Optional user additions below.