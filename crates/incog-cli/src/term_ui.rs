//! Terminal session indicator: tab title, start banner and (where the terminal
//! can draw images) the Incog mark. Everything here is cosmetic and best-effort:
//! it never fails a session and stays silent when stderr is not a terminal.

use std::io::{IsTerminal, Write};

const LOGO_PNG: &[u8] = include_bytes!("../../../assets/incog-64.png");

/// Orange (256-colour 208) marks incognito, blue (33) marks a profile.
const ORANGE: u8 = 208;
const BLUE: u8 = 33;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Incognito,
    Profile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Graphics {
    Kitty,
    Iterm,
    None,
}

/// Shows the indicator for the lifetime of the value; dropping it restores the title.
pub struct Indicator {
    title_pushed: bool,
    _kitty: Option<crate::kitty::KittyStyle>,
    /// Other terminals: background tint only. Dropped before the title pops.
    _tint: Option<crate::osc_tint::OscTint>,
}

impl Indicator {
    /// `details` is the session summary shown after the name: policy, network
    /// and storage (SRS 17.2).
    pub fn start(kind: Kind, label: &str, details: &str, interactive_shell: bool) -> Self {
        let mut err = std::io::stderr();
        if !err.is_terminal() || std::env::var_os("INCOG_NO_INDICATOR").is_some() {
            return Self {
                title_pushed: false,
                _kitty: None,
                _tint: None,
            };
        }
        let mut out = Vec::new();
        // xterm title stack: save the host title, set ours.
        out.extend_from_slice(b"\x1b[22;0t");
        out.extend_from_slice(title_sequence(&format!("incog: {label}")).as_bytes());
        if interactive_shell {
            out.extend_from_slice(&banner(kind, label, details, detect_graphics()));
        }
        let _ = err.write_all(&out);
        let _ = err.flush();
        let kitty = interactive_shell
            .then(|| crate::kitty::KittyStyle::apply(kind))
            .flatten();
        let tint = (interactive_shell && kitty.is_none())
            .then(|| crate::osc_tint::OscTint::apply(kind))
            .flatten();
        Self {
            title_pushed: true,
            _kitty: kitty,
            _tint: tint,
        }
    }
}

impl Drop for Indicator {
    fn drop(&mut self) {
        if self.title_pushed {
            let mut err = std::io::stderr();
            let _ = err.write_all(b"\x1b[23;0t");
            let _ = err.flush();
        }
    }
}

fn title_sequence(title: &str) -> String {
    let clean: String = title.chars().filter(|c| !c.is_control()).collect();
    format!("\x1b]2;{clean}\x07")
}

fn detect_graphics() -> Graphics {
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    if env("TMUX").is_empty() && env("STY").is_empty() {
        if std::env::var_os("KITTY_WINDOW_ID").is_some()
            || env("TERM") == "xterm-kitty"
            || env("TERM_PROGRAM").eq_ignore_ascii_case("ghostty")
            || env("TERM") == "xterm-ghostty"
        {
            return Graphics::Kitty;
        }
        if matches!(env("TERM_PROGRAM").as_str(), "WezTerm" | "iTerm.app") {
            return Graphics::Iterm;
        }
    }
    Graphics::None
}

fn color_enabled() -> bool {
    std::env::var_os("NO_COLOR").is_none()
}

fn banner(kind: Kind, label: &str, details: &str, graphics: Graphics) -> Vec<u8> {
    let (colour, what) = match kind {
        Kind::Incognito => (ORANGE, "incognito"),
        Kind::Profile => (BLUE, "profile"),
    };
    let label: String = label.chars().filter(|c| !c.is_control()).collect();
    let mut out = Vec::new();
    match graphics {
        // 4 cells wide, 2 rows tall; text continues to the right of the image.
        Graphics::Kitty => out.extend_from_slice(kitty_image(LOGO_PNG, 4, 2).as_bytes()),
        Graphics::Iterm => out.extend_from_slice(iterm_image(LOGO_PNG, 4, 2).as_bytes()),
        Graphics::None => {}
    }
    let name = if kind == Kind::Incognito {
        String::new()
    } else {
        format!(" {label}")
    };
    if color_enabled() {
        out.extend_from_slice(
            format!(
                " \x1b[1;38;5;{colour}mincog\x1b[0m {what}\x1b[1m{name}\x1b[0m \x1b[2m· {details} · exit to leave\x1b[0m\n"
            )
            .as_bytes(),
        );
    } else {
        out.extend_from_slice(
            format!(" incog {what}{name} · {details} · exit to leave\n").as_bytes(),
        );
    }
    out
}

/// Kitty graphics protocol, PNG payload, chunked at 4096 base64 bytes.
fn kitty_image(png: &[u8], cols: u32, rows: u32) -> String {
    let data = base64(png);
    let chunks: Vec<&str> = data
        .as_bytes()
        .chunks(4096)
        .map(|c| std::str::from_utf8(c).unwrap_or_default())
        .collect();
    let mut out = String::new();
    for (i, chunk) in chunks.iter().enumerate() {
        let more = u8::from(i + 1 < chunks.len());
        if i == 0 {
            out.push_str(&format!(
                "\x1b_Gf=100,a=T,q=2,c={cols},r={rows},m={more};{chunk}\x1b\\"
            ));
        } else {
            out.push_str(&format!("\x1b_Gm={more};{chunk}\x1b\\"));
        }
    }
    out
}

/// iTerm2 inline image protocol (also WezTerm).
fn iterm_image(png: &[u8], cols: u32, rows: u32) -> String {
    format!(
        "\x1b]1337;File=inline=1;size={};width={cols};height={rows};preserveAspectRatio=1:{}\x07",
        png.len(),
        base64(png)
    )
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(T[(n >> (18 - 6 * i)) as usize & 63] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_rfc4648_vectors() {
        for (input, want) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(input.as_bytes()), want);
        }
    }

    #[test]
    fn kitty_image_chunks_and_flags_last_chunk() {
        let png = vec![7u8; 5000];
        let seq = kitty_image(&png, 4, 2);
        assert!(seq.starts_with("\x1b_Gf=100,a=T,q=2,c=4,r=2,m=1;"));
        assert!(seq.ends_with("\x1b\\"));
        assert_eq!(seq.matches("m=0;").count(), 1);
    }

    #[test]
    fn title_strips_control_characters() {
        assert_eq!(
            title_sequence("incog: a\x07b\x1b]"),
            "\x1b]2;incog: ab]\x07"
        );
    }

    #[test]
    fn banner_names_profile_but_not_incognito() {
        let p = String::from_utf8(banner(
            Kind::Profile,
            "work",
            "policy private · network on · profile home",
            Graphics::None,
        ))
        .unwrap();
        assert!(p.contains("work") && p.contains("policy private · network on · profile home"));
        let i = String::from_utf8(banner(
            Kind::Incognito,
            "incognito",
            "policy ephemeral",
            Graphics::None,
        ))
        .unwrap();
        assert!(i.contains("incognito") && !i.contains("incognito incognito"));
    }
}
