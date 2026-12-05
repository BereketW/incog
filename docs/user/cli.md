# CLI reference

Generated from `incog --help` by `scripts/gen-cli-docs.sh`; do not edit by hand.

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
```

## `incog sessions`

```text
List sessions (default: active only)

Usage: incog sessions [OPTIONS]

Options:
      --all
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
```

## `incog inspect`

```text
Show details of one session (id, id prefix or name)

Usage: incog inspect [OPTIONS] <SESSION>

Arguments:
  <SESSION>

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
```

## `incog close`

```text
Close a session by id, id prefix or name (or all running sessions with `--all`)

Usage: incog close [OPTIONS] [SESSION_ID]

Arguments:
  [SESSION_ID]

Options:
      --all
      --window                   Open in a new terminal window that shows the Incog icon in the dock
      --temporary                Ephemeral / incognito session
  -y, --yes                      Do not ask for confirmation with `--all`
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
```

## `incog recover`

```text
Recover stale session metadata and temporary directories

Usage: incog recover [OPTIONS]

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
```

## `incog doctor`

```text
Diagnostics for kernel and sandbox dependencies

Usage: incog doctor [OPTIONS]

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
```

## `incog pick`

```text
Choose a session from a menu (bound to Ctrl+Alt+I by the shell helpers)

Usage: incog pick [OPTIONS]

Options:
      --print                    Print the chosen command line instead of running it (for shell widgets)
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
```

## `incog tray`

```text
Panel icon: running sessions, new Incog windows, start at login

Usage: incog tray [OPTIONS]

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
```

## `incog completion`

```text
Print a shell completion script (bash, zsh, fish, elvish, powershell)

Usage: incog completion [OPTIONS] <SHELL>

Arguments:
  <SHELL>  [possible values: bash, elvish, fish, powershell, zsh]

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
```

## `incog version`

```text
Show version information

Usage: incog version [OPTIONS]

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
```

## `incog profile create`

```text
Usage: incog profile create [OPTIONS] <NAME>

Arguments:
  <NAME>

Options:
      --description <DESCRIPTION>
      --window                     Open in a new terminal window that shows the Incog icon in the dock
      --copy-shell-config          Copy host shell rc into the profile (zsh/bash/fish); see integrations/shell/README.md
      --temporary                  Ephemeral / incognito session
      --profile <PROFILE>          Identity profile name
      --ssh-agent                  Forward the host SSH agent into this profile's sessions (not under restricted policies)
      --gpg-agent                  Forward the host gpg-agent (signing only) into this profile's sessions
      --shell <SHELL>              Shell executable
      --policy <POLICY>            Security policy preset name [default: private]
      --project <DIR>              Start the session in this project directory (it is the writable working directory)
      --preview                    Show what the session would be allowed to do, then exit without starting it
      --debug                      Debug logging to stderr for this run (secrets redacted, nothing saved)
      --max-age <DURATION>         Close the session after this long (90s, 30m, 2h, 1d)
      --idle-timeout <DURATION>    Close the session after this long without keyboard input (30m, 2h)
  -h, --help                       Print help
```

## `incog profile list`

```text
Usage: incog profile list [OPTIONS]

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
```

## `incog profile show`

```text
Usage: incog profile show [OPTIONS] <NAME>

Arguments:
  <NAME>

Options:
      --window                   Open in a new terminal window that shows the Incog icon in the dock
      --temporary                Ephemeral / incognito session
      --profile <PROFILE>        Identity profile name
      --shell <SHELL>            Shell executable
      --policy <POLICY>          Security policy preset name [default: private]
      --project <DIR>            Start the session in this project directory (it is the writable working directory)
      --preview                  Show what the session would be allowed to do, then exit without starting it
      --debug                    Debug logging to stderr for this run (secrets redacted, nothing saved)
      --max-age <DURATION>       Close the session after this long (90s, 30m, 2h, 1d)
      --idle-timeout <DURATION>  Close the session after this long without keyboard input (30m, 2h)
  -h, --help                     Print help
```

## `incog profile edit`

```text
Open the profile file in $VISUAL/$EDITOR and validate it on save

Usage: incog profile edit [OPTIONS] <NAME>

Arguments:
  <NAME>

Options:
      --window                   Open in a new terminal window that shows the Incog icon in the dock
      --temporary                Ephemeral / incognito session
      --profile <PROFILE>        Identity profile name
      --shell <SHELL>            Shell executable
      --policy <POLICY>          Security policy preset name [default: private]
      --project <DIR>            Start the session in this project directory (it is the writable working directory)
      --preview                  Show what the session would be allowed to do, then exit without starting it
      --debug                    Debug logging to stderr for this run (secrets redacted, nothing saved)
      --max-age <DURATION>       Close the session after this long (90s, 30m, 2h, 1d)
      --idle-timeout <DURATION>  Close the session after this long without keyboard input (30m, 2h)
  -h, --help                     Print help
```

## `incog profile env`

```text
Environment a session of this profile gets (secret values hidden)

Usage: incog profile env [OPTIONS] <NAME>

Arguments:
  <NAME>

Options:
      --window                   Open in a new terminal window that shows the Incog icon in the dock
      --temporary                Ephemeral / incognito session
      --profile <PROFILE>        Identity profile name
      --shell <SHELL>            Shell executable
      --policy <POLICY>          Security policy preset name [default: private]
      --project <DIR>            Start the session in this project directory (it is the writable working directory)
      --preview                  Show what the session would be allowed to do, then exit without starting it
      --debug                    Debug logging to stderr for this run (secrets redacted, nothing saved)
      --max-age <DURATION>       Close the session after this long (90s, 30m, 2h, 1d)
      --idle-timeout <DURATION>  Close the session after this long without keyboard input (30m, 2h)
  -h, --help                     Print help
```

## `incog profile update`

```text
Usage: incog profile update [OPTIONS] <NAME>

Arguments:
  <NAME>

Options:
      --description <DESCRIPTION>

      --window
          Open in a new terminal window that shows the Incog icon in the dock
      --policy <POLICY>

      --temporary
          Ephemeral / incognito session
      --profile <PROFILE>
          Identity profile name
      --shell <SHELL>

      --git-name <GIT_NAME>

      --git-email <GIT_EMAIL>

      --git-signing-key <GIT_SIGNING_KEY>
          Git signing key: a GPG key id, or `key::ssh-ed25519 AAAA...` (works with the forwarded agent)
      --project <DIR>
          Start the session in this project directory (it is the writable working directory)
      --git-signing-format <GIT_SIGNING_FORMAT>
          Git signing format: openpgp, ssh or x509 [possible values: openpgp, ssh, x509]
      --preview
          Show what the session would be allowed to do, then exit without starting it
      --sign-commits
          Sign commits and tags
      --debug
          Debug logging to stderr for this run (secrets redacted, nothing saved)
      --no-sign-commits

      --max-age <DURATION>
          Close the session after this long (90s, 30m, 2h, 1d)
      --set-env <SET_ENV>

      --idle-timeout <DURATION>
          Close the session after this long without keyboard input (30m, 2h)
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
Usage: incog profile delete [OPTIONS] <NAME>

Arguments:
  <NAME>

Options:
      --window                   Open in a new terminal window that shows the Incog icon in the dock
      --temporary                Ephemeral / incognito session
      --profile <PROFILE>        Identity profile name
      --shell <SHELL>            Shell executable
      --policy <POLICY>          Security policy preset name [default: private]
      --project <DIR>            Start the session in this project directory (it is the writable working directory)
      --preview                  Show what the session would be allowed to do, then exit without starting it
      --debug                    Debug logging to stderr for this run (secrets redacted, nothing saved)
      --max-age <DURATION>       Close the session after this long (90s, 30m, 2h, 1d)
      --idle-timeout <DURATION>  Close the session after this long without keyboard input (30m, 2h)
  -h, --help                     Print help
```

## `incog profile import-shell-config`

```text
Import or refresh shell startup from the host into a profile home

Usage: incog profile import-shell-config [OPTIONS] <NAME>

Arguments:
  <NAME>

Options:
      --window                   Open in a new terminal window that shows the Incog icon in the dock
      --temporary                Ephemeral / incognito session
      --profile <PROFILE>        Identity profile name
      --shell <SHELL>            Shell executable
      --policy <POLICY>          Security policy preset name [default: private]
      --project <DIR>            Start the session in this project directory (it is the writable working directory)
      --preview                  Show what the session would be allowed to do, then exit without starting it
      --debug                    Debug logging to stderr for this run (secrets redacted, nothing saved)
      --max-age <DURATION>       Close the session after this long (90s, 30m, 2h, 1d)
      --idle-timeout <DURATION>  Close the session after this long without keyboard input (30m, 2h)
  -h, --help                     Print help
```

## `incog profile credential`

```text
Usage: incog profile credential [OPTIONS] <COMMAND>

Commands:
  list
  add     Reference a secret: a host file (`--file`, mounted read-only) or a secret manager command (`--env VAR -- pass show work/token`), run on the host at session start; the secret only lives in that session's environment
  remove
  help    Print this message or the help of the given subcommand(s)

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
```

## `incog profile tool`

```text
Keep a CLI tool's config inside the profile: VAR=path-in-profile-home

Usage: incog profile tool [OPTIONS] <COMMAND>

Commands:
  add     e.g. `incog profile tool add work gh GH_CONFIG_DIR=.config/gh`
  remove
  list
  help    Print this message or the help of the given subcommand(s)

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
      --window                   Open in a new terminal window that shows the Incog icon in the dock
      --temporary                Ephemeral / incognito session
      --shell <SHELL>            Shell executable
      --policy <POLICY>          Security policy preset name [default: private]
      --project <DIR>            Start the session in this project directory (it is the writable working directory)
      --name <NAME>              Descriptive session name, shown by `incog sessions` and usable with `close`/`inspect`
      --preview                  Show what the session would be allowed to do, then exit without starting it
      --debug                    Debug logging to stderr for this run (secrets redacted, nothing saved)
      --max-age <DURATION>       Close the session after this long (90s, 30m, 2h, 1d)
      --idle-timeout <DURATION>  Close the session after this long without keyboard input (30m, 2h)
  -h, --help                     Print help
```

## `incog profile tool remove`

```text
Usage: incog profile tool remove [OPTIONS] <PROFILE> <TOOL>

Arguments:
  <PROFILE>
  <TOOL>

Options:
      --window                   Open in a new terminal window that shows the Incog icon in the dock
      --temporary                Ephemeral / incognito session
      --shell <SHELL>            Shell executable
      --policy <POLICY>          Security policy preset name [default: private]
      --project <DIR>            Start the session in this project directory (it is the writable working directory)
      --name <NAME>              Descriptive session name, shown by `incog sessions` and usable with `close`/`inspect`
      --preview                  Show what the session would be allowed to do, then exit without starting it
      --debug                    Debug logging to stderr for this run (secrets redacted, nothing saved)
      --max-age <DURATION>       Close the session after this long (90s, 30m, 2h, 1d)
      --idle-timeout <DURATION>  Close the session after this long without keyboard input (30m, 2h)
  -h, --help                     Print help
```

## `incog profile tool list`

```text
Usage: incog profile tool list [OPTIONS] <PROFILE>

Arguments:
  <PROFILE>

Options:
      --window                   Open in a new terminal window that shows the Incog icon in the dock
      --temporary                Ephemeral / incognito session
      --shell <SHELL>            Shell executable
      --policy <POLICY>          Security policy preset name [default: private]
      --project <DIR>            Start the session in this project directory (it is the writable working directory)
      --name <NAME>              Descriptive session name, shown by `incog sessions` and usable with `close`/`inspect`
      --preview                  Show what the session would be allowed to do, then exit without starting it
      --debug                    Debug logging to stderr for this run (secrets redacted, nothing saved)
      --max-age <DURATION>       Close the session after this long (90s, 30m, 2h, 1d)
      --idle-timeout <DURATION>  Close the session after this long without keyboard input (30m, 2h)
  -h, --help                     Print help
```

## `incog policy list`

```text
Usage: incog policy list [OPTIONS]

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
```

## `incog policy show`

```text
Usage: incog policy show [OPTIONS] <NAME>

Arguments:
  <NAME>

Options:
      --window                   Open in a new terminal window that shows the Incog icon in the dock
      --temporary                Ephemeral / incognito session
      --profile <PROFILE>        Identity profile name
      --shell <SHELL>            Shell executable
      --policy <POLICY>          Security policy preset name [default: private]
      --project <DIR>            Start the session in this project directory (it is the writable working directory)
      --preview                  Show what the session would be allowed to do, then exit without starting it
      --debug                    Debug logging to stderr for this run (secrets redacted, nothing saved)
      --max-age <DURATION>       Close the session after this long (90s, 30m, 2h, 1d)
      --idle-timeout <DURATION>  Close the session after this long without keyboard input (30m, 2h)
  -h, --help                     Print help
```

## `incog policy validate`

```text
Check a policy (all policies when no name is given)

Usage: incog policy validate [OPTIONS] [NAME]

Arguments:
  [NAME]

Options:
      --window                   Open in a new terminal window that shows the Incog icon in the dock
      --temporary                Ephemeral / incognito session
      --profile <PROFILE>        Identity profile name
      --shell <SHELL>            Shell executable
      --policy <POLICY>          Security policy preset name [default: private]
      --project <DIR>            Start the session in this project directory (it is the writable working directory)
      --preview                  Show what the session would be allowed to do, then exit without starting it
      --debug                    Debug logging to stderr for this run (secrets redacted, nothing saved)
      --max-age <DURATION>       Close the session after this long (90s, 30m, 2h, 1d)
      --idle-timeout <DURATION>  Close the session after this long without keyboard input (30m, 2h)
  -h, --help                     Print help
```

## `incog policy inspect`

```text
Effective permissions of a policy (the one a bare `incog` would use when no name is given)

Usage: incog policy inspect [OPTIONS] [NAME]

Arguments:
  [NAME]

Options:
      --window                   Open in a new terminal window that shows the Incog icon in the dock
      --temporary                Ephemeral / incognito session
      --profile <PROFILE>        Identity profile name
      --shell <SHELL>            Shell executable
      --policy <POLICY>          Security policy preset name [default: private]
      --project <DIR>            Start the session in this project directory (it is the writable working directory)
      --preview                  Show what the session would be allowed to do, then exit without starting it
      --debug                    Debug logging to stderr for this run (secrets redacted, nothing saved)
      --max-age <DURATION>       Close the session after this long (90s, 30m, 2h, 1d)
      --idle-timeout <DURATION>  Close the session after this long without keyboard input (30m, 2h)
  -h, --help                     Print help
```

## `incog integrations`

```text
Developer tool integrations (Git, SSH, Claude Code, Codex)

Usage: incog integrations [OPTIONS] <COMMAND>

Commands:
  list     Detect tools on the host (FR-091)
  profile  Show per-profile integration paths (FR-092)
  inspect  Resolved binary, mounts, and sandbox env for one tool
  import   Copy Claude Code sessions/projects from host or another profile (merge; never automatic)
  help     Print this message or the help of the given subcommand(s)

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
```
