//! `incog tray`: panel icon (StatusNotifierItem; KDE, most desktops, GNOME with
//! the AppIndicator extension that Ubuntu enables by default).
//!
//! The icon turns orange while any Incog session runs. Its menu lists running
//! sessions (with Close), opens new Incog windows (incognito, a profile,
//! restricted), and toggles start-at-login.

use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::time::Duration;

use ksni::blocking::TrayMethods;
use ksni::menu::{CheckmarkItem, StandardItem, SubMenu};
use ksni::{Icon, MenuItem, ToolTip};

const IDLE_32: &[u8] = include_bytes!("../../../assets/tray-32.rgba");
const IDLE_64: &[u8] = include_bytes!("../../../assets/tray-64.rgba");
const ACTIVE_32: &[u8] = include_bytes!("../../../assets/tray-active-32.rgba");
const ACTIVE_64: &[u8] = include_bytes!("../../../assets/tray-active-64.rgba");
const AUTOSTART_ID: &str = "dev.incog.Tray.desktop";
const REFRESH: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq, Eq)]
struct Session {
    id: String,
    label: String,
}

struct IncogTray {
    sessions: Vec<Session>,
    profiles: Vec<String>,
}

/// StatusNotifierItem pixmaps are ARGB32 in network byte order.
fn argb(rgba: &[u8], size: i32) -> Icon {
    let mut data = Vec::with_capacity(rgba.len());
    for px in rgba.chunks_exact(4) {
        data.extend_from_slice(&[px[3], px[0], px[1], px[2]]);
    }
    Icon {
        width: size,
        height: size,
        data,
    }
}

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| "incog".into())
}

fn open_window(args: &[&str]) {
    let _ = std::process::Command::new(exe())
        .arg("--window")
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

impl ksni::Tray for IncogTray {
    fn id(&self) -> String {
        "dev.incog.Incog".into()
    }

    fn title(&self) -> String {
        "Incog".into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        if self.sessions.is_empty() {
            vec![argb(IDLE_32, 32), argb(IDLE_64, 64)]
        } else {
            vec![argb(ACTIVE_32, 32), argb(ACTIVE_64, 64)]
        }
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: "Incog".into(),
            description: running_text(self.sessions.len()),
            ..Default::default()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let mut items: Vec<MenuItem<Self>> = vec![StandardItem {
            label: running_text(self.sessions.len()),
            enabled: false,
            ..Default::default()
        }
        .into()];
        for s in &self.sessions {
            let id = s.id.clone();
            items.push(
                SubMenu {
                    label: s.label.clone(),
                    submenu: vec![StandardItem {
                        label: "Close session".into(),
                        icon_name: "window-close".into(),
                        activate: Box::new(move |this: &mut Self| {
                            let _ = incog_core::close_session(&id);
                            this.refresh();
                        }),
                        ..Default::default()
                    }
                    .into()],
                    ..Default::default()
                }
                .into(),
            );
        }
        items.push(MenuItem::Separator);
        items.push(
            StandardItem {
                label: "New incognito window".into(),
                activate: Box::new(|_| open_window(&["--temporary"])),
                ..Default::default()
            }
            .into(),
        );
        if !self.profiles.is_empty() {
            items.push(
                SubMenu {
                    label: "Open profile".into(),
                    submenu: self
                        .profiles
                        .iter()
                        .map(|p| {
                            let name = p.clone();
                            StandardItem {
                                label: p.clone(),
                                activate: Box::new(move |_| {
                                    open_window(&["--profile", &name]);
                                }),
                                ..Default::default()
                            }
                            .into()
                        })
                        .collect(),
                    ..Default::default()
                }
                .into(),
            );
        }
        items.push(
            StandardItem {
                label: "Restricted window (untrusted code)".into(),
                activate: Box::new(|_| open_window(&["--policy", "restricted"])),
                ..Default::default()
            }
            .into(),
        );
        items.push(MenuItem::Separator);
        items.push(
            CheckmarkItem {
                label: "Start at login".into(),
                checked: autostart_file().is_some_and(|p| p.is_file()),
                activate: Box::new(|_| {
                    let _ = toggle_autostart();
                }),
                ..Default::default()
            }
            .into(),
        );
        items.push(
            StandardItem {
                label: "Quit".into(),
                icon_name: "application-exit".into(),
                activate: Box::new(|_| std::process::exit(0)),
                ..Default::default()
            }
            .into(),
        );
        items
    }
}

impl IncogTray {
    fn load() -> Self {
        let mut t = Self {
            sessions: Vec::new(),
            profiles: Vec::new(),
        };
        t.refresh();
        t
    }

    fn refresh(&mut self) {
        self.sessions = incog_core::list_active_sessions()
            .map(|rows| {
                rows.into_iter()
                    .map(|r| Session {
                        label: session_label(
                            r.profile_name.as_deref(),
                            &r.policy_name,
                            &r.created_at.to_string(),
                        ),
                        id: r.id,
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.profiles = incog_core::list_profiles()
            .map(|rows| rows.into_iter().map(|r| r.name).collect())
            .unwrap_or_default();
    }
}

fn running_text(n: usize) -> String {
    match n {
        0 => "No sessions running".into(),
        1 => "1 session running".into(),
        n => format!("{n} sessions running"),
    }
}

fn session_label(profile: Option<&str>, policy: &str, started: &str) -> String {
    let who = profile.unwrap_or("incognito");
    match started.trim().parse::<i64>().ok().and_then(local_hh_mm) {
        Some(time) => format!("{who} · {policy} · since {time}"),
        None => format!("{who} · {policy}"),
    }
}

/// Unix seconds to local `HH:MM`.
// `time_t` is 32-bit on some targets, so keep the checked conversion.
#[allow(clippy::useless_conversion)]
fn local_hh_mm(secs: i64) -> Option<String> {
    let t: libc::time_t = secs.try_into().ok()?;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() {
        return None;
    }
    Some(format!("{:02}:{:02}", tm.tm_hour, tm.tm_min))
}

fn autostart_file() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("autostart").join(AUTOSTART_ID))
}

fn toggle_autostart() -> std::io::Result<bool> {
    let path = autostart_file().ok_or_else(|| std::io::Error::other("no config dir"))?;
    if path.is_file() {
        std::fs::remove_file(&path)?;
        return Ok(false);
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(
        &path,
        format!(
            "[Desktop Entry]\nType=Application\nName=Incog tray\nComment=Incog panel icon\n\
             Icon=incog\nExec=\"{}\" tray\nX-GNOME-Autostart-enabled=true\nNoDisplay=true\n",
            exe().display().to_string().replace('"', "\\\"")
        ),
    )?;
    Ok(true)
}

/// One tray per user session.
fn single_instance_lock() -> Option<std::fs::File> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("incog");
    std::fs::create_dir_all(&dir).ok()?;
    let file = std::fs::File::create(dir.join("tray.lock")).ok()?;
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    (rc == 0).then_some(file)
}

pub fn run() -> Result<(), String> {
    let Some(_lock) = single_instance_lock() else {
        return Err("the Incog tray is already running".into());
    };
    let handle = IncogTray::load()
        .spawn()
        .map_err(|e| format!("cannot show the panel icon (is a StatusNotifier host running? On GNOME enable the AppIndicator extension): {e}"))?;
    loop {
        std::thread::sleep(REFRESH);
        if handle.is_closed() {
            return Ok(());
        }
        let (sessions, profiles) = {
            let mut fresh = IncogTray::load();
            (
                std::mem::take(&mut fresh.sessions),
                std::mem::take(&mut fresh.profiles),
            )
        };
        handle.update(|t: &mut IncogTray| {
            // ksni re-reads menu/icon after update; only touch it on change.
            if t.sessions != sessions || t.profiles != profiles {
                t.sessions = sessions;
                t.profiles = profiles;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argb_reorders_channels() {
        let icon = argb(&[1, 2, 3, 4], 1);
        assert_eq!(icon.data, vec![4, 1, 2, 3]);
    }

    #[test]
    fn pixmaps_have_expected_sizes() {
        assert_eq!(IDLE_32.len(), 32 * 32 * 4);
        assert_eq!(ACTIVE_64.len(), 64 * 64 * 4);
    }

    #[test]
    fn labels() {
        assert_eq!(running_text(0), "No sessions running");
        assert_eq!(running_text(2), "2 sessions running");
        let label = session_label(Some("work"), "private", "1796180505");
        assert!(label.starts_with("work · private · since "), "{label}");
        assert_eq!(label.len(), "work · private · since 00:00".len());
        assert_eq!(
            session_label(None, "ephemeral", ""),
            "incognito · ephemeral"
        );
    }
}
