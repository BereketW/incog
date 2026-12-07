# CLI reference

Every Incog command and option, as printed by `incog COMMAND --help`. The same text is installed as man pages: `man incog`, `man incog-run`, `man incog-profile-create` and so on. For how the pieces fit together, read the [guide](guide.md).

## `incog`

```text
Terminal session isolation and privacy

Usage: incog [OPTIONS] [COMMAND]

Commands:
  sessions      List sessions (default: active only)
  close         Close a session by id, id prefix or name (or all running sessions with `--all`)
  inspect       Show details of one session (id, id prefix or name)
  completion    Print a shell completion script (bash, zsh, fish, elvish, powershell)
  doctor        Diagnostics for kernel and sandbox dependencies
  desktop       App launcher entry with the Incog icon and one action per profile
  tray          Panel icon: running sessions, new Incog windows, start at login
  pick          Choose a session from a menu (bound to Ctrl+Alt+I by the shell helpers)
  version       Show version information
  run           Run a command in an isolated session
  profile       Profile management
  policy        Policy inspection
  recover       Recover stale session metadata and temporary directories
  integrations  Developer tool integrations (Git, SSH, Claude Code, Codex)
  help          Print this message or the help of the given subcommand(s)

Options:
      --window                   Open in a new terminal window that shows the Incog icon in the dock
      --temporary                Ephemeral / incognito session
      --profile <PROFILE>        Identity profile name
      --shell <SHELL>            Shell executable
      --policy <POLICY>          Security policy preset name [default: private]
      --project <DIR>            Start the session in this project directory (it is the writable working directory)
      --name <NAME>              Descriptive session name, shown by `incog sessions` and usable with `close`/`inspect`
      --preview                  Show what the session would be allowed to do, then exit without starting it
      --debug                    Debug logging to stderr for this run (secrets redacted, nothing saved)
      --max-age <DURATION>       Close the session after this long (90s, 30m, 2h, 1d)
      --idle-timeout <DURATION>  Close the session after this long without keyboard input (30m, 2h)
  -h, --help                     Print help
  -V, --version                  Print version

Full reference: `man incog`, `man incog-<command>`, or https://incog-cli.vercel.app/cli.html
Guide: https://incog-cli.vercel.app/docs.html · Security model: https://incog-cli.vercel.app/security.html
```

## `incog run`

```text
Run a command in an isolated session

Usage: incog run [OPTIONS] <COMMAND>...

Arguments:
  <COMMAND>...

Options:
      --window                   Open in a new terminal window that shows the Incog icon in the dock
      --temporary                Ephemeral / incognito session
      --profile <run_profile>    Identity profile name
      --shell <run_shell>        Shell executable
      --policy <run_policy>      Security policy preset name [default: private]
      --project <DIR>            Start the session in this project directory (it is the writable working directory)
      --name <run_name>          Descriptive session name, shown by `incog sessions` and usable with `close`/`inspect`
      --preview                  Show what the session would be allowed to do, then exit without starting it
      --debug                    Debug logging to stderr for this run (secrets redacted, nothing saved)
      --max-age <DURATION>       Close the session after this long (90s, 30m, 2h, 1d)
      --idle-timeout <DURATION>  Close the session after this long without keyboard input (30m, 2h)
  -h, --help                     Print help
```

## `incog sessions`

```text
List sessions (default: active only)

Usage: incog sessions [OPTIONS]

Options:
      --all    Include ended sessions (incognito sessions leave no record)
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog inspect`

```text
Show details of one session (id, id prefix or name)

Usage: incog inspect [OPTIONS] <SESSION>

Arguments:
  <SESSION>

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog close`

```text
Close a session by id, id prefix or name (or all running sessions with `--all`)

Usage: incog close [OPTIONS] [SESSION_ID]

Arguments:
  [SESSION_ID]

Options:
      --all    Close every running session
  -y, --yes    Do not ask for confirmation with `--all`
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog recover`

```text
Recover stale session metadata and temporary directories

Usage: incog recover [OPTIONS]

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog doctor`

```text
Diagnostics for kernel and sandbox dependencies

Usage: incog doctor [OPTIONS]

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog pick`

```text
Choose a session from a menu (bound to Ctrl+Alt+I by the shell helpers)

Usage: incog pick [OPTIONS]

Options:
      --print  Print the chosen command line instead of running it (for shell widgets)
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog tray`

```text
Panel icon: running sessions, new Incog windows, start at login

Usage: incog tray [OPTIONS]

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog desktop`

```text
App launcher entry with the Incog icon and one action per profile

Usage: incog desktop [OPTIONS] <COMMAND>

Commands:
  install  Add "Incog" to the desktop app launcher (kept in sync with your profiles)
  remove   Remove the launcher entry and icons
  help     Print this message or the help of the given subcommand(s)

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog completion`

```text
Print a shell completion script (bash, zsh, fish, elvish, powershell)

Usage: incog completion [OPTIONS] <SHELL>

Arguments:
  <SHELL>  [possible values: bash, elvish, fish, powershell, zsh]

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog version`

```text
Show version information

Usage: incog version [OPTIONS]

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog profile create`

```text
Create a profile: its own home, shell history, git identity and logins

Usage: incog profile create [OPTIONS] <NAME>

Arguments:
  <NAME>

Options:
      --description <DESCRIPTION>
      --copy-shell-config          Copy host shell rc into the profile (zsh/bash/fish); see integrations/shell/README.md
      --ssh-agent                  Forward the host SSH agent into this profile's sessions (not under restricted policies)
      --gpg-agent                  Forward the host gpg-agent (signing only) into this profile's sessions
      --debug                      Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help                       Print help
```

## `incog profile list`

```text
List profiles

Usage: incog profile list [OPTIONS]

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog profile show`

```text
Show one profile's settings

Usage: incog profile show [OPTIONS] <NAME>

Arguments:
  <NAME>

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog profile edit`

```text
Open the profile file in $VISUAL/$EDITOR and validate it on save

Usage: incog profile edit [OPTIONS] <NAME>

Arguments:
  <NAME>

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog profile env`

```text
Environment a session of this profile gets (secret values hidden)

Usage: incog profile env [OPTIONS] <NAME>

Arguments:
  <NAME>

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog profile update`

```text
Change a profile: policy, shell, git identity, environment, agents

Usage: incog profile update [OPTIONS] <NAME>

Arguments:
  <NAME>

Options:
      --description <DESCRIPTION>

      --policy <POLICY>

      --shell <SHELL>

      --git-name <GIT_NAME>

      --git-email <GIT_EMAIL>

      --git-signing-key <GIT_SIGNING_KEY>
          Git signing key: a GPG key id, or `key::ssh-ed25519 AAAA...` (works with the forwarded agent)
      --git-signing-format <GIT_SIGNING_FORMAT>
          Git signing format: openpgp, ssh or x509 [possible values: openpgp, ssh, x509]
      --sign-commits
          Sign commits and tags
      --debug
          Debug logging to stderr for this run (secrets redacted, nothing saved)
      --no-sign-commits

      --set-env <SET_ENV>

      --unset-env <UNSET_ENV>

      --claude

      --no-claude

      --codex

      --no-codex

      --ssh-agent
          Forward the host SSH agent into this profile's sessions
      --no-ssh-agent

      --gpg-agent
          Forward the host gpg-agent (signing only) into this profile's sessions
      --no-gpg-agent

      --copy-shell-config
          Re-copy host shell rc into the profile home
  -h, --help
          Print help
```

## `incog profile delete`

```text
Delete a profile and its home (logins, history, files). Asks first

Usage: incog profile delete [OPTIONS] <NAME>

Arguments:
  <NAME>

Options:
  -y, --yes    Do not ask for confirmation
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog profile import-shell-config`

```text
Import or refresh shell startup from the host into a profile home

Usage: incog profile import-shell-config [OPTIONS] <NAME>

Arguments:
  <NAME>

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog profile credential`

```text
Secrets a profile's sessions get: files and password-manager commands

Usage: incog profile credential [OPTIONS] <COMMAND>

Commands:
  list    List a profile's secret references
  add     Reference a secret: a host file (`--file`, mounted read-only) or a secret manager command (`--env VAR -- pass show work/token`), run on the host at session start; the secret only lives in that session's environment
  remove  Remove a secret reference from a profile
  help    Print this message or the help of the given subcommand(s)

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog profile tool`

```text
Keep a CLI tool's config inside the profile: VAR=path-in-profile-home

Usage: incog profile tool [OPTIONS] <COMMAND>

Commands:
  add     e.g. `incog profile tool add work gh GH_CONFIG_DIR=.config/gh`
  remove  Stop keeping a tool's config in the profile
  list    List the tools whose config is kept in the profile
  help    Print this message or the help of the given subcommand(s)

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog profile tool add`

```text
e.g. `incog profile tool add work gh GH_CONFIG_DIR=.config/gh`

Usage: incog profile tool add [OPTIONS] <PROFILE> <TOOL> <ENV>...

Arguments:
  <PROFILE>
  <TOOL>
  <ENV>...

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog profile tool remove`

```text
Stop keeping a tool's config in the profile

Usage: incog profile tool remove [OPTIONS] <PROFILE> <TOOL>

Arguments:
  <PROFILE>
  <TOOL>

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog profile tool list`

```text
List the tools whose config is kept in the profile

Usage: incog profile tool list [OPTIONS] <PROFILE>

Arguments:
  <PROFILE>

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog profile credential add`

```text
Reference a secret: a host file (`--file`, mounted read-only) or a secret manager command (`--env VAR -- pass show work/token`), run on the host at session start; the secret only lives in that session's environment

Usage: incog profile credential add [OPTIONS] <PROFILE> <NAME> [-- <COMMAND>...]

Arguments:
  <PROFILE>
  <NAME>
  [COMMAND]...  Secret manager command, after `--` (no shell)

Options:
      --file <FILE>
      --target <TARGET>
      --import
      --env <ENV>        Session environment variable that receives the secret
      --debug            Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help             Print help
```

## `incog profile credential remove`

```text
Remove a secret reference from a profile

Usage: incog profile credential remove [OPTIONS] <PROFILE> <NAME>

Arguments:
  <PROFILE>
  <NAME>

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog profile credential list`

```text
List a profile's secret references

Usage: incog profile credential list [OPTIONS] <PROFILE>

Arguments:
  <PROFILE>

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog policy list`

```text
List policies

Usage: incog policy list [OPTIONS]

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog policy show`

```text
Print a policy file

Usage: incog policy show [OPTIONS] <NAME>

Arguments:
  <NAME>

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog policy validate`

```text
Check a policy (all policies when no name is given)

Usage: incog policy validate [OPTIONS] [NAME]

Arguments:
  [NAME]

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog policy inspect`

```text
Effective permissions of a policy (the one a bare `incog` would use when no name is given)

Usage: incog policy inspect [OPTIONS] [NAME]

Arguments:
  [NAME]

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog integrations`

```text
Developer tool integrations (Git, SSH, Claude Code, Codex)

Usage: incog integrations [OPTIONS] <COMMAND>

Commands:
  list     Detect developer tools installed on this machine
  profile  Show where a profile keeps each tool's config
  inspect  Resolved binary, mounts, and sandbox env for one tool
  import   Copy Claude Code conversations into a profile, from the host or another profile
  help     Print this message or the help of the given subcommand(s)

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog integrations list`

```text
Detect developer tools installed on this machine

Usage: incog integrations list [OPTIONS]

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog integrations profile`

```text
Show where a profile keeps each tool's config

Usage: incog integrations profile [OPTIONS] <NAME>

Arguments:
  <NAME>

Options:
      --debug  Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help   Print help
```

## `incog integrations inspect`

```text
Resolved binary, mounts, and sandbox env for one tool

Usage: incog integrations inspect [OPTIONS] <TOOL>

Arguments:
  <TOOL>

Options:
      --profile <PROFILE>
      --debug              Debug logging to stderr for this run (secrets redacted, nothing saved)
  -h, --help               Print help
```

## `incog integrations import`

```text
Copy Claude Code conversations into a profile, from the host or another profile

Merges: files already in the profile are kept, unchanged ones are skipped, nothing is deleted. Never runs on its own.

Usage: incog integrations import [OPTIONS] --profile <PROFILE> <TOOL>

Arguments:
  <TOOL>
          Tool to import (only `claude` for now)

Options:
      --profile <PROFILE>
          Profile to copy into

      --project <DIR>
          Only this project's conversations and prompt history (repeatable)

      --from <FROM>
          `host` or another profile name

          [default: host]

      --with-auth
          Also copy .credentials.json and .claude.json (OAuth / identity)

      --settings
          Merge settings.json from source

      --full
          Merge plugins, agents, themes (settings.json), IDE/session helpers, CLAUDE.md

      --dry-run
          Show what would be copied without copying

      --debug
          Debug logging to stderr for this run (secrets redacted, nothing saved)

  -h, --help
          Print help (see a summary with '-h')

Examples:
  incog integrations import claude --profile work --project . --dry-run
  incog integrations import claude --profile work --full
  incog integrations import claude --profile client --from work --project ~/src/app
```
