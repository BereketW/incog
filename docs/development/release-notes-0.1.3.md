# Incog v0.1.3 — Security fix, session indicator, Incog windows, Oh My Zsh

**Security update. Upgrade from v0.1.0.** (v0.1.1 and v0.1.2 were not published; their changes are included here.)

## Install

```bash
curl -fsSL https://raw.githubusercontent.com/BereketW/incog/main/install.sh | sh
```

Prebuilt for x86_64 and aarch64 Linux (glibc 2.35+). Needs only `bubblewrap`. `.deb` packages attached.

## Security

- Sandboxes that share the host network (`private`, `standard`, `ephemeral`) could connect to host abstract unix sockets, such as kitty's remote-control socket, and type commands into unsandboxed terminal windows. Incog now applies Landlock scopes for abstract unix sockets and signals in every session (Linux 6.12+). On older kernels use `--policy restricted` for untrusted code.

## New

- **Know where you are:** tab title `incog: NAME`, a coloured prompt badge in zsh, bash and fish (orange incognito, blue profile), and a start banner with the Incog mark (drawn as an image in kitty, Ghostty, WezTerm, iTerm2).
- **kitty:** your window shows the Incog logo, a coloured tab and a tinted background while the session runs; all restored on exit.
- **`--window`:** open a session in a new terminal window that the desktop shows with the Incog icon (kitty, WezTerm, foot, Alacritty).
- **Ctrl+Alt+I / `incog pick`:** menu for incognito, profiles, restricted, new profile.
- **`incog desktop install`:** "Incog" in your app launcher, one entry per profile.

## Oh My Zsh and themes

- Profiles made with `--copy-shell-config` load your Oh My Zsh, Powerlevel10k, plugins and `~/.p10k.zsh` in every session (read-only). Before, this only worked in the first session, and Powerlevel10k opened its configuration wizard.
- New opt-in `[shell] incognito_theme = true` in `~/.config/incog/config.toml`: incognito sessions get your Oh My Zsh theme and plugins, but not your `.zshrc` (its exports and tokens stay out).

Icons: [Phosphor Icons](https://phosphoricons.com) (MIT).
