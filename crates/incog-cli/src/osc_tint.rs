//! Tint the terminal background while a session runs, in terminals other than
//! kitty (which gets the fuller `kitty.rs` styling): WezTerm, Ghostty, GNOME
//! Terminal and other VTE terminals, Konsole, foot, Alacritty, xterm.
//!
//! Standard xterm sequences: OSC 11 asks for and sets the background, OSC 111
//! resets it. The current colour is asked for first, followed by a Primary
//! Device Attributes request (`CSI c`) that every terminal answers; if that
//! answer comes back first, the terminal does not report its background, and
//! nothing is changed. Reading up to the DA answer also means no reply bytes
//! are left over to land in the shell's input.

use std::io::{IsTerminal, Read, Write};
use std::os::fd::AsRawFd;
use std::time::{Duration, Instant};

use crate::term_ui::Kind;

const TIMEOUT: Duration = Duration::from_millis(250);

pub struct OscTint {
    /// The colour to put back (`rgb:...` as the terminal reported it).
    original: String,
}

impl OscTint {
    pub fn apply(kind: Kind) -> Option<Self> {
        if !eligible() {
            return None;
        }
        let original = query_background()?;
        let base = parse_rgb(&original)?;
        let accent = match kind {
            Kind::Incognito => [0xff, 0x87, 0x00],
            Kind::Profile => [0x00, 0x87, 0xff],
        };
        let tint = mix(base, accent, 0.10);
        write_tty(&format!(
            "\x1b]11;#{:02x}{:02x}{:02x}\x1b\\",
            tint[0], tint[1], tint[2]
        ));
        Some(Self { original })
    }
}

impl Drop for OscTint {
    fn drop(&mut self) {
        write_tty(&format!("\x1b]11;{}\x1b\\", self.original));
    }
}

/// A terminal we talk to directly: not kitty (handled elsewhere), not inside
/// a multiplexer (which would tint every pane or answer for itself), not
/// nested in a session.
fn eligible() -> bool {
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    let term = env("TERM");
    std::env::var_os("INCOG_SANDBOX").is_none()
        && std::env::var_os("KITTY_WINDOW_ID").is_none()
        && env("TMUX").is_empty()
        && env("STY").is_empty()
        && !term.starts_with("screen")
        && !term.starts_with("tmux")
        && !matches!(term.as_str(), "" | "dumb" | "linux")
        && std::io::stdin().is_terminal()
        && std::io::stderr().is_terminal()
}

fn write_tty(seq: &str) {
    if let Ok(mut tty) = std::fs::OpenOptions::new().write(true).open("/dev/tty") {
        let _ = tty.write_all(seq.as_bytes());
        let _ = tty.flush();
    }
}

/// The terminal's answer to OSC 11 `?`, e.g. `rgb:1e1e/1e1e/2e2e`.
fn query_background() -> Option<String> {
    let mut tty = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .ok()?;
    let fd = tty.as_raw_fd();
    // SAFETY: plain termios calls on a file descriptor we own.
    let mut saved: libc::termios = unsafe { std::mem::zeroed() };
    if unsafe { libc::tcgetattr(fd, &mut saved) } != 0 {
        return None;
    }
    let mut raw = saved;
    raw.c_lflag &= !(libc::ICANON | libc::ECHO);
    raw.c_cc[libc::VMIN] = 0;
    raw.c_cc[libc::VTIME] = 0;
    if unsafe { libc::tcsetattr(fd, libc::TCSANOW, &raw) } != 0 {
        return None;
    }
    let reply = (|| {
        tty.write_all(b"\x1b]11;?\x1b\\\x1b[c").ok()?;
        tty.flush().ok()?;
        let mut buf = Vec::new();
        let deadline = Instant::now() + TIMEOUT;
        while !has_da_reply(&buf) {
            let left = deadline.checked_duration_since(Instant::now())?;
            let mut pfd = libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            };
            let ms = left.as_millis().min(i32::MAX as u128) as i32;
            if unsafe { libc::poll(&mut pfd, 1, ms) } <= 0 {
                return None;
            }
            let mut chunk = [0u8; 256];
            match tty.read(&mut chunk) {
                Ok(0) | Err(_) => return None,
                Ok(n) => buf.extend_from_slice(&chunk[..n]),
            }
            if buf.len() > 4096 {
                return None;
            }
        }
        parse_osc11_reply(&buf)
    })();
    unsafe { libc::tcsetattr(fd, libc::TCSANOW, &saved) };
    reply
}

/// `ESC [ ? ... c`: the Device Attributes answer that ends our read.
fn has_da_reply(buf: &[u8]) -> bool {
    buf.windows(3).enumerate().any(|(i, w)| {
        w == b"\x1b[?"
            && buf[i + 3..]
                .iter()
                .position(|&b| b == b'c')
                .is_some_and(|end| {
                    buf[i + 3..i + 3 + end]
                        .iter()
                        .all(|b| b.is_ascii_digit() || *b == b';')
                })
    })
}

fn parse_osc11_reply(buf: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(buf);
    let start = text.find("\x1b]11;")? + 5;
    let rest = &text[start..];
    let end = rest.find(['\x07', '\x1b'])?;
    let value = &rest[..end];
    parse_rgb(value).map(|_| value.to_string())
}

/// `rgb:R/G/B` with 1 to 4 hex digits per channel, scaled to 8 bits.
fn parse_rgb(value: &str) -> Option<[u8; 3]> {
    let body = value.strip_prefix("rgb:")?;
    let mut out = [0u8; 3];
    let mut parts = body.split('/');
    for slot in &mut out {
        let p = parts.next()?;
        if p.is_empty() || p.len() > 4 {
            return None;
        }
        let v = u32::from_str_radix(p, 16).ok()?;
        let max = (1u32 << (4 * p.len())) - 1;
        *slot = ((v * 255 + max / 2) / max) as u8;
    }
    parts.next().is_none().then_some(out)
}

fn mix(base: [u8; 3], toward: [u8; 3], amount: f32) -> [u8; 3] {
    let mut c = [0u8; 3];
    for i in 0..3 {
        c[i] = (f32::from(base[i]) + (f32::from(toward[i]) - f32::from(base[i])) * amount).round()
            as u8;
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_background_replies_in_all_widths() {
        assert_eq!(parse_rgb("rgb:1e1e/1e1e/2e2e"), Some([0x1e, 0x1e, 0x2e]));
        assert_eq!(parse_rgb("rgb:ff/80/00"), Some([0xff, 0x80, 0x00]));
        assert_eq!(parse_rgb("rgb:f/0/8"), Some([0xff, 0x00, 0x88]));
        assert_eq!(parse_rgb("rgb:ffff/ffff"), None);
        assert_eq!(parse_rgb("#ffffff"), None);
    }

    #[test]
    fn reads_the_reply_and_stops_at_device_attributes() {
        let both = b"\x1b]11;rgb:0000/0000/0000\x1b\\\x1b[?62;22c";
        assert!(has_da_reply(both));
        assert_eq!(
            parse_osc11_reply(both).as_deref(),
            Some("rgb:0000/0000/0000")
        );
        let bel = b"\x1b]11;rgb:ffff/ffff/ffff\x07\x1b[?1;2c";
        assert_eq!(
            parse_osc11_reply(bel).as_deref(),
            Some("rgb:ffff/ffff/ffff")
        );
        // A terminal that only answers DA: no tint.
        let da_only = b"\x1b[?65;1;9c";
        assert!(has_da_reply(da_only));
        assert_eq!(parse_osc11_reply(da_only), None);
        assert!(!has_da_reply(b"\x1b]11;rgb:0/0/0\x07"));
    }

    #[test]
    fn tint_moves_toward_the_accent() {
        assert_eq!(mix([0, 0, 0], [0xff, 0x87, 0], 0.10), [0x1a, 0x0e, 0x00]);
    }
}
