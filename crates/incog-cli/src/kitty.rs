//! Restyle the user's own kitty window while a session runs: the Incog logo as
//! a watermark, an orange (incognito) or blue (profile) tab, and a slightly
//! tinted background. Uses kitty remote control on the socket kitty itself
//! advertises (`KITTY_LISTEN_ON`), targets only this window (`KITTY_WINDOW_ID`),
//! and puts back exactly what it changed when the session ends.
//!
//! The sandbox cannot use this socket: Landlock scopes block abstract unix
//! sockets (see `incog-sandbox` harden.rs).

use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::term_ui::Kind;

const LOGO_PNG: &[u8] = include_bytes!("../../../assets/incog-128.png");

pub struct KittyStyle {
    listen: String,
    window: String,
    saved_background: Option<String>,
}

struct Palette {
    accent: &'static str,
    accent_fg: &'static str,
    inactive: &'static str,
}

fn palette(kind: Kind) -> Palette {
    match kind {
        Kind::Incognito => Palette {
            accent: "#ff8700",
            accent_fg: "#000000",
            inactive: "#7a4100",
        },
        Kind::Profile => Palette {
            accent: "#0087ff",
            accent_fg: "#ffffff",
            inactive: "#003d73",
        },
    }
}

impl KittyStyle {
    /// `None` when not in kitty, remote control is off, or we are nested in a sandbox.
    pub fn apply(kind: Kind) -> Option<Self> {
        if std::env::var_os("INCOG_SANDBOX").is_some() {
            return None;
        }
        let listen = std::env::var("KITTY_LISTEN_ON")
            .ok()
            .filter(|s| !s.is_empty())?;
        let window = std::env::var("KITTY_WINDOW_ID")
            .ok()
            .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))?;
        let mut style = Self {
            listen,
            window,
            saved_background: None,
        };
        // Probe first; if remote control is unusable, nothing was changed, so
        // skip the undo commands in Drop.
        let Some(colors) = style.output(&["get-colors"]) else {
            std::mem::forget(style);
            return None;
        };
        style.saved_background = parse_color(&colors, "background");
        let p = palette(kind);

        if let Some(logo) = logo_file() {
            style.run(&[
                "set-window-logo",
                "--position",
                "top-right",
                "--alpha",
                "0.45",
                &logo.display().to_string(),
            ]);
        }
        style.run(&[
            "set-tab-color",
            &format!("active_bg={}", p.accent),
            &format!("active_fg={}", p.accent_fg),
            &format!("inactive_bg={}", p.inactive),
            "inactive_fg=#ffffff",
        ]);
        if let Some(bg) = &style.saved_background {
            if let Some(tint) = mix(bg, p.accent, 0.10) {
                style.run(&["set-colors", &format!("background={tint}")]);
            }
        }
        Some(style)
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new("kitty");
        cmd.args(["@", "--to", &self.listen])
            .arg(args[0])
            .args(["--match", &format!("id:{}", self.window)])
            .args(&args[1..])
            .stdin(Stdio::null())
            .stderr(Stdio::null());
        cmd
    }

    fn run(&self, args: &[&str]) {
        let _ = self.command(args).stdout(Stdio::null()).status();
    }

    fn output(&self, args: &[&str]) -> Option<String> {
        let out = self.command(args).output().ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }
}

impl Drop for KittyStyle {
    fn drop(&mut self) {
        self.run(&["set-window-logo", "none"]);
        self.run(&[
            "set-tab-color",
            "active_bg=NONE",
            "active_fg=NONE",
            "inactive_bg=NONE",
            "inactive_fg=NONE",
        ]);
        if let Some(bg) = &self.saved_background {
            self.run(&["set-colors", &format!("background={bg}")]);
        }
    }
}

/// The logo has to be a file kitty can read; keep it in the user's runtime dir.
fn logo_file() -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(std::env::temp_dir)
        .join("incog");
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join("incog-logo.png");
    if std::fs::read(&path).ok().as_deref() != Some(LOGO_PNG) {
        std::fs::write(&path, LOGO_PNG).ok()?;
    }
    Some(path)
}

fn parse_color(colors: &str, key: &str) -> Option<String> {
    colors.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        (parts.next()? == key)
            .then(|| parts.next())
            .flatten()
            .filter(|v| v.starts_with('#') && v.len() == 7)
            .map(str::to_string)
    })
}

fn rgb(hex: &str) -> Option<[u8; 3]> {
    let h = hex.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(h, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// `base` moved `amount` of the way toward `toward`.
fn mix(base: &str, toward: &str, amount: f32) -> Option<String> {
    let (a, b) = (rgb(base)?, rgb(toward)?);
    let c: Vec<u8> = (0..3)
        .map(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * amount).round() as u8)
        .collect();
    Some(format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_kitty_get_colors_output() {
        let out = "active_border_color     #00ff00\nbackground              #1e1e2e\nforeground #cdd6f4\n";
        assert_eq!(parse_color(out, "background").as_deref(), Some("#1e1e2e"));
        assert_eq!(parse_color(out, "cursor"), None);
    }

    #[test]
    fn tint_moves_toward_accent() {
        assert_eq!(mix("#000000", "#ff8700", 0.10).as_deref(), Some("#1a0e00"));
        assert_eq!(mix("#ffffff", "#0087ff", 0.0).as_deref(), Some("#ffffff"));
        assert_eq!(mix("bad", "#ff8700", 0.5), None);
    }
}
