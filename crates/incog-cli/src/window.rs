//! `--window`: open the session in a new terminal window that the desktop shows
//! with the Incog icon. On Wayland (and X11) the dock/Alt+Tab icon comes from
//! the window's app id / WM class, fixed when the window opens, so the window
//! is created with class `dev.incog.Incog`, which matches the launcher that
//! `incog desktop install` writes.

use std::path::Path;
use std::process::{Command, Stdio};

pub const WINDOW_CLASS: &str = "dev.incog.Incog";

/// A terminal that can open a window with a custom app id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Emulator {
    KittyRemote,
    Kitty,
    WezTerm,
    Foot,
    Alacritty,
    // No per-window app id: the session opens, but with the terminal's own icon.
    Ptyxis,
    GnomeTerminal,
    Konsole,
    /// Debian's `x-terminal-emulator` alternative.
    Debian,
}

impl Emulator {
    fn shows_incog_icon(self) -> bool {
        matches!(
            self,
            Emulator::KittyRemote
                | Emulator::Kitty
                | Emulator::WezTerm
                | Emulator::Foot
                | Emulator::Alacritty
        )
    }

    fn name(self) -> &'static str {
        match self {
            Emulator::KittyRemote | Emulator::Kitty => "kitty",
            Emulator::WezTerm => "wezterm",
            Emulator::Foot => "foot",
            Emulator::Alacritty => "alacritty",
            Emulator::Ptyxis => "ptyxis",
            Emulator::GnomeTerminal => "gnome-terminal",
            Emulator::Konsole => "konsole",
            Emulator::Debian => "x-terminal-emulator",
        }
    }
}

fn on_path(bin: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| {
        std::env::split_paths(&paths).any(|dir| {
            let p = dir.join(bin);
            p.is_file()
                && std::fs::metadata(&p)
                    .map(|m| std::os::unix::fs::PermissionsExt::mode(&m.permissions()) & 0o111 != 0)
                    .unwrap_or(false)
        })
    })
}

/// The user's current terminal first (when it supports app ids), then any
/// installed terminal that does, then common terminals without that support.
fn candidates() -> Vec<Emulator> {
    let mut out = Vec::new();
    let nested = std::env::var_os("INCOG_SANDBOX").is_some();
    if !nested
        && std::env::var("KITTY_LISTEN_ON").is_ok_and(|s| !s.is_empty())
        && std::env::var_os("KITTY_WINDOW_ID").is_some()
    {
        out.push(Emulator::KittyRemote);
    }
    let current = std::env::var("TERM_PROGRAM").unwrap_or_default();
    let mut order = vec![
        Emulator::Kitty,
        Emulator::WezTerm,
        Emulator::Foot,
        Emulator::Alacritty,
    ];
    if current == "WezTerm" {
        order.retain(|t| *t != Emulator::WezTerm);
        order.insert(0, Emulator::WezTerm);
    }
    order.extend([
        Emulator::Ptyxis,
        Emulator::GnomeTerminal,
        Emulator::Konsole,
        Emulator::Debian,
    ]);
    out.extend(order.into_iter().filter(|t| on_path(t.name())));
    out
}

fn build(term: Emulator, exe: &Path, args: &[String], cwd: &Path) -> Command {
    let (bin, mut pre): (&str, Vec<String>) = match term {
        Emulator::KittyRemote => {
            let listen = std::env::var("KITTY_LISTEN_ON").unwrap_or_default();
            (
                "kitty",
                vec![
                    "@".into(),
                    "--to".into(),
                    listen,
                    "launch".into(),
                    "--type=os-window".into(),
                    format!("--os-window-class={WINDOW_CLASS}"),
                    format!("--cwd={}", cwd.display()),
                ],
            )
        }
        Emulator::Kitty => (
            "kitty",
            vec![
                "--class".into(),
                WINDOW_CLASS.into(),
                "--directory".into(),
                cwd.display().to_string(),
            ],
        ),
        Emulator::WezTerm => (
            "wezterm",
            vec![
                "start".into(),
                "--class".into(),
                WINDOW_CLASS.into(),
                "--cwd".into(),
                cwd.display().to_string(),
                "--".into(),
            ],
        ),
        Emulator::Foot => ("foot", vec![format!("--app-id={WINDOW_CLASS}")]),
        Emulator::Alacritty => (
            "alacritty",
            vec!["--class".into(), WINDOW_CLASS.into(), "-e".into()],
        ),
        Emulator::Ptyxis => ("ptyxis", vec!["--new-window".into(), "--".into()]),
        Emulator::GnomeTerminal => ("gnome-terminal", vec!["--window".into(), "--".into()]),
        Emulator::Konsole => ("konsole", vec!["-e".into()]),
        Emulator::Debian => ("x-terminal-emulator", vec!["-e".into()]),
    };
    pre.push(exe.display().to_string());
    pre.extend(args.iter().cloned());
    let mut cmd = Command::new(bin);
    cmd.args(pre)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd
}

/// Opens `incog <args>` in a new window. Returns the terminal used and whether
/// the window carries the Incog icon.
pub fn open(args: &[String]) -> Result<(&'static str, bool), String> {
    let exe = std::env::current_exe().map_err(|e| format!("current executable: {e}"))?;
    let cwd = std::env::current_dir().map_err(|e| format!("current directory: {e}"))?;
    let terms = candidates();
    if terms.is_empty() {
        return Err("no supported terminal found (kitty, wezterm, foot, alacritty, ptyxis, gnome-terminal, konsole)".into());
    }
    for term in terms {
        let mut cmd = build(term, &exe, args, &cwd);
        let ok = if term == Emulator::KittyRemote {
            // Remote launch returns once the window exists.
            cmd.status().is_ok_and(|s| s.success())
        } else {
            cmd.spawn().is_ok()
        };
        if ok {
            return Ok((term.name(), term.shows_incog_icon()));
        }
    }
    Err("could not start a terminal window".into())
}

/// `argv` with the first `--window` removed (it is a global flag).
pub fn args_without_window_flag(argv: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut removed = false;
    argv.into_iter()
        .skip(1)
        .filter(|a| {
            if !removed && a == "--window" {
                removed = true;
                false
            } else {
                true
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_only_the_window_flag() {
        let argv = [
            "incog",
            "--window",
            "--profile",
            "work",
            "run",
            "--",
            "echo",
            "--window",
        ]
        .map(String::from);
        assert_eq!(
            args_without_window_flag(argv),
            ["--profile", "work", "run", "--", "echo", "--window"].map(String::from)
        );
    }

    #[test]
    fn app_id_terminals_get_the_class() {
        let exe = Path::new("/usr/bin/incog");
        let args = vec!["--profile".to_string(), "work".to_string()];
        let cmd = build(Emulator::Foot, exe, &args, Path::new("/tmp"));
        let got: Vec<_> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            got,
            [
                "--app-id=dev.incog.Incog",
                "/usr/bin/incog",
                "--profile",
                "work"
            ]
        );
        let cmd = build(Emulator::Kitty, exe, &args, Path::new("/tmp"));
        assert_eq!(cmd.get_program(), "kitty");
        assert!(cmd.get_args().any(|a| a == WINDOW_CLASS));
    }
}
