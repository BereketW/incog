# Incog v0.1.4 — Private /dev and a panel icon

## Install / upgrade

```bash
curl -fsSL https://raw.githubusercontent.com/BereketW/incog/main/install.sh | sh
```

## Security

- Sessions now get a minimal private `/dev` instead of your real one: no shared `/dev/shm`, no access to other terminals under `/dev/pts`, no raw devices. `/dev/tty`, password prompts and job control keep working. GPU devices are no longer visible inside sessions.
- `incog doctor` reports `host_socket_isolation`: whether your kernel (Linux 6.12+) stops sessions from reaching host sockets such as kitty's remote control. If it shows a warning, use `--policy restricted` for untrusted code.
- Security issues can now be reported privately; see [SECURITY.md](https://github.com/BereketW/incog/blob/main/SECURITY.md).

## New

- **Panel icon:** `incog tray`. The Incog mark turns orange while sessions run; its menu lists them (with Close), opens new incognito, profile or restricted windows, and can start at login. On GNOME it needs the AppIndicator extension (on by default in Ubuntu).
- Fish shell support for the prompt badge and Ctrl+Alt+I is now tested.
- New website: https://tigattech.com/incog/
