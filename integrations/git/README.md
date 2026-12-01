# Git integration (FR-089)

Profile sessions set:

- `GIT_CONFIG_GLOBAL=$HOME/.gitconfig` inside the managed profile home
- Git user name/email from `incog profile update --git-name … --git-email …`

The host `~/.gitconfig` is never bind-mounted into profile sessions. Run `git config --global -l` inside a profile to verify isolation.