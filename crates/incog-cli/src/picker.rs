//! `incog pick`: a small keyboard menu on the controlling terminal for choosing
//! a session. The shell helpers bind it to Ctrl+Alt+I.
//!
//! The menu is drawn on `/dev/tty`, so stdout stays clean: with `--print` the
//! chosen command line is written to stdout for the shell widget to run, which
//! keeps it in history and under the shell's job control.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    Incognito,
    Profile(String),
    Restricted,
    NewProfile(String),
    Doctor,
}

impl Choice {
    /// Arguments for the `incog` binary. Profile names are validated by the
    /// profile store (`[A-Za-z0-9_-]`), so they need no shell quoting.
    pub fn args(&self) -> Vec<String> {
        match self {
            Choice::Incognito => vec!["--temporary".into()],
            Choice::Profile(name) => vec!["--profile".into(), name.clone()],
            Choice::Restricted => vec!["--policy".into(), "restricted".into()],
            Choice::NewProfile(name) => vec!["profile".into(), "create".into(), name.clone()],
            Choice::Doctor => vec!["doctor".into()],
        }
    }

    pub fn command_line(&self) -> String {
        let mut parts = vec!["incog".to_string()];
        parts.extend(self.args());
        parts.join(" ")
    }
}

#[derive(Debug, Clone)]
struct Item {
    label: String,
    detail: String,
    key: Option<char>,
    action: Action,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Action {
    Pick(Choice),
    AskNewProfile,
}

fn items(profiles: &[(String, String)]) -> Vec<Item> {
    let mut items = vec![Item {
        label: "Incognito".into(),
        detail: "temporary home, removed on exit".into(),
        key: Some('1'),
        action: Action::Pick(Choice::Incognito),
    }];
    for (i, (name, policy)) in profiles.iter().enumerate() {
        let n = i + 2;
        items.push(Item {
            label: name.clone(),
            detail: format!("profile · policy {policy}"),
            key: char::from_digit(n as u32, 10).filter(|_| n <= 9),
            action: Action::Pick(Choice::Profile(name.clone())),
        });
    }
    items.push(Item {
        label: "Restricted".into(),
        detail: "untrusted code: no network, Landlock + seccomp".into(),
        key: Some('r'),
        action: Action::Pick(Choice::Restricted),
    });
    items.push(Item {
        label: "New profile…".into(),
        detail: "create one, then open it".into(),
        key: Some('n'),
        action: Action::AskNewProfile,
    });
    items.push(Item {
        label: "Doctor".into(),
        detail: "check bubblewrap, Landlock, seccomp".into(),
        key: Some('d'),
        action: Action::Pick(Choice::Doctor),
    });
    items
}

/// Restores the terminal mode when dropped (also on panic).
struct RawMode {
    fd: i32,
    saved: libc::termios,
}

impl RawMode {
    fn enter(tty: &File) -> std::io::Result<Self> {
        let fd = tty.as_raw_fd();
        let mut saved: libc::termios = unsafe { std::mem::zeroed() };
        if unsafe { libc::tcgetattr(fd, &mut saved) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        let mut raw = saved;
        raw.c_lflag &= !(libc::ICANON | libc::ECHO);
        raw.c_cc[libc::VMIN] = 1;
        raw.c_cc[libc::VTIME] = 0;
        if unsafe { libc::tcsetattr(fd, libc::TCSANOW, &raw) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Self { fd, saved })
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        unsafe { libc::tcsetattr(self.fd, libc::TCSANOW, &self.saved) };
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Key {
    Up,
    Down,
    Enter,
    Cancel,
    Char(char),
    Other,
}

fn read_key(tty: &mut File) -> std::io::Result<Key> {
    let mut b = [0u8; 1];
    tty.read_exact(&mut b)?;
    Ok(match b[0] {
        b'\r' | b'\n' => Key::Enter,
        3 | 4 | b'q' => Key::Cancel, // Ctrl-C, Ctrl-D
        0x1b => {
            // Lone Esc cancels; ESC [ A/B (or ESC O A/B) are arrows.
            if !byte_ready(tty, 40) {
                return Ok(Key::Cancel);
            }
            let mut seq = [0u8; 2];
            tty.read_exact(&mut seq)?;
            match seq {
                [b'[' | b'O', b'A'] => Key::Up,
                [b'[' | b'O', b'B'] => Key::Down,
                _ => Key::Other,
            }
        }
        b'k' => Key::Up,
        b'j' => Key::Down,
        c if c.is_ascii_graphic() => Key::Char(c as char),
        _ => Key::Other,
    })
}

fn byte_ready(tty: &File, timeout_ms: i32) -> bool {
    let mut fds = libc::pollfd {
        fd: tty.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    unsafe { libc::poll(&mut fds, 1, timeout_ms) > 0 }
}

fn render(items: &[Item], selected: usize, current: Option<&str>) -> String {
    let colour = std::env::var_os("NO_COLOR").is_none();
    let mut out = String::new();
    let head = match current {
        Some(s) => format!("incog · already inside `{s}`; a new session nests"),
        None => "incog · ↑↓ or key to choose, Enter to open, Esc to cancel".to_string(),
    };
    if colour {
        out.push_str(&format!("\x1b[2m{head}\x1b[0m\x1b[K\r\n"));
    } else {
        out.push_str(&format!("{head}\x1b[K\r\n"));
    }
    for (i, item) in items.iter().enumerate() {
        let key = item.key.map(|k| k.to_string()).unwrap_or_default();
        let line = format!("{:>2}  {:<16} {}", key, item.label, item.detail);
        if i == selected {
            if colour {
                out.push_str(&format!("\x1b[1;30;48;5;208m›{line} \x1b[0m\x1b[K\r\n"));
            } else {
                out.push_str(&format!(">{line}\x1b[K\r\n"));
            }
        } else if colour {
            out.push_str(&format!(
                " \x1b[1m{key:>2}  {:<16}\x1b[0m \x1b[2m{}\x1b[0m\x1b[K\r\n",
                item.label, item.detail
            ));
        } else {
            out.push_str(&format!(" {line}\x1b[K\r\n"));
        }
    }
    out
}

/// Shows the menu and returns the choice, or `None` when cancelled.
pub fn run(profiles: &[(String, String)]) -> std::io::Result<Option<Choice>> {
    let mut tty = OpenOptions::new().read(true).write(true).open("/dev/tty")?;
    let items = items(profiles);
    let current = std::env::var("INCOG_INDICATOR")
        .ok()
        .filter(|s| !s.is_empty());
    let lines = items.len() + 1;
    let mut selected = 0usize;

    let action = {
        let _raw = RawMode::enter(&tty)?;
        tty.write_all(b"\x1b[?25l")?; // hide cursor
        let result = loop {
            tty.write_all(render(&items, selected, current.as_deref()).as_bytes())?;
            tty.flush()?;
            let key = read_key(&mut tty)?;
            // Move back to the top of the menu for the redraw or the cleanup.
            tty.write_all(format!("\x1b[{lines}A").as_bytes())?;
            match key {
                Key::Up => selected = selected.checked_sub(1).unwrap_or(items.len() - 1),
                Key::Down => selected = (selected + 1) % items.len(),
                Key::Enter => break Some(items[selected].action.clone()),
                Key::Cancel => break None,
                Key::Char(c) => {
                    if let Some(i) = items.iter().position(|it| it.key == Some(c)) {
                        break Some(items[i].action.clone());
                    }
                }
                Key::Other => {}
            }
        };
        tty.write_all(b"\x1b[J\x1b[?25h")?; // clear menu, show cursor
        tty.flush()?;
        result
    };

    match action {
        None => Ok(None),
        Some(Action::Pick(choice)) => Ok(Some(choice)),
        Some(Action::AskNewProfile) => {
            tty.write_all(b"new profile name: ")?;
            tty.flush()?;
            let mut line = String::new();
            let mut buf = [0u8; 1];
            while tty.read(&mut buf)? == 1 && buf[0] != b'\n' {
                line.push(buf[0] as char);
            }
            let name = line.trim().to_string();
            Ok((!name.is_empty()).then_some(Choice::NewProfile(name)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_number_profiles_after_incognito() {
        let items = items(&[
            ("work".into(), "private".into()),
            ("home".into(), "standard".into()),
        ]);
        assert_eq!(items[0].key, Some('1'));
        assert_eq!(items[1].label, "work");
        assert_eq!(items[1].key, Some('2'));
        assert_eq!(items[2].key, Some('3'));
        assert!(items.iter().any(|i| i.action == Action::AskNewProfile));
    }

    #[test]
    fn profiles_past_nine_have_no_digit_key() {
        let many: Vec<_> = (0..12)
            .map(|i| (format!("p{i}"), "private".into()))
            .collect();
        let items = items(&many);
        assert_eq!(items[8].key, Some('9'));
        assert_eq!(items[9].key, None);
    }

    #[test]
    fn command_lines() {
        assert_eq!(Choice::Incognito.command_line(), "incog --temporary");
        assert_eq!(
            Choice::Profile("work".into()).command_line(),
            "incog --profile work"
        );
        assert_eq!(
            Choice::Restricted.command_line(),
            "incog --policy restricted"
        );
    }
}
