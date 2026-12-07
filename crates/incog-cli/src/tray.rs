//! `incog tray`: panel icon (StatusNotifierItem; KDE, most desktops, GNOME with
//! the AppIndicator extension that Ubuntu enables by default).
//!
//! The icon is orange while an incognito session runs, blue while only profile
//! sessions run (the colours of the terminal badge), and plain when idle. Its menu lists running
//! sessions (with Close), opens new Incog windows (incognito, a profile,
//! restricted), and toggles start-at-login.

use std::collections::HashMap;
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::Type;
use zbus::{OwnedObjectPath, OwnedVariant, Structure, Variant};

const IDLE_32: &[u8] = include_bytes!("../../../assets/tray-32.rgba");
const IDLE_64: &[u8] = include_bytes!("../../../assets/tray-64.rgba");
const ACTIVE_32: &[u8] = include_bytes!("../../../assets/tray-active-32.rgba");
const ACTIVE_64: &[u8] = include_bytes!("../../../assets/tray-active-64.rgba");
const AUTOSTART_ID: &str = "dev.incog.Tray.desktop";
const REFRESH: Duration = Duration::from_secs(3);
const ITEM_PATH: &str = "/StatusNotifierItem";
const MENU_PATH: &str = "/MenuBar";
const WATCHER: &str = "org.kde.StatusNotifierWatcher";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Session {
    id: String,
    label: String,
    /// The profile it runs in; `None` for an incognito session.
    profile: Option<String>,
}

/// What the icon's colour says, matching the badge in the terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tone {
    /// Nothing running.
    Idle,
    /// At least one incognito session: orange.
    Incognito,
    /// Only profile sessions: blue.
    Profile,
}

/// What the tray shows, refreshed every few seconds.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Snapshot {
    sessions: Vec<Session>,
    profiles: Vec<String>,
}

impl Snapshot {
    fn load() -> Self {
        let sessions = incog_core::list_active_sessions()
            .map(|rows| {
                rows.into_iter()
                    .map(|r| Session {
                        label: session_label(
                            r.profile_name.as_deref(),
                            &r.policy_name,
                            &r.created_at.to_string(),
                        ),
                        id: r.id,
                        profile: r.profile_name,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let profiles = incog_core::list_profiles()
            .map(|rows| rows.into_iter().map(|r| r.name).collect())
            .unwrap_or_default();
        Self { sessions, profiles }
    }

    fn tone(&self) -> Tone {
        if self.sessions.is_empty() {
            Tone::Idle
        } else if self.sessions.iter().any(|s| s.profile.is_none()) {
            Tone::Incognito
        } else {
            Tone::Profile
        }
    }

    /// `2 sessions running: incognito, work`.
    fn summary(&self) -> String {
        if self.sessions.is_empty() {
            return running_text(0);
        }
        let mut names: Vec<&str> = Vec::new();
        for s in &self.sessions {
            let name = s.profile.as_deref().unwrap_or("incognito");
            if !names.contains(&name) {
                names.push(name);
            }
        }
        format!(
            "{}: {}",
            running_text(self.sessions.len()),
            names.join(", ")
        )
    }
}

/// StatusNotifierItem pixmaps: (width, height, ARGB32 in network byte order).
type Pixmap = (i32, i32, Vec<u8>);

fn argb(rgba: &[u8], size: i32) -> Pixmap {
    let mut data = Vec::with_capacity(rgba.len());
    for px in rgba.as_chunks::<4>().0 {
        data.extend_from_slice(&[px[3], px[0], px[1], px[2]]);
    }
    (size, size, data)
}

/// The active icon in the profile colour. The active artwork is the badge's
/// orange (#ff8700); swapping red and blue gives the badge's blue (#0087ff).
fn argb_blue(rgba: &[u8], size: i32) -> Pixmap {
    let mut data = Vec::with_capacity(rgba.len());
    for px in rgba.as_chunks::<4>().0 {
        data.extend_from_slice(&[px[3], px[2], px[1], px[0]]);
    }
    (size, size, data)
}

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| "incog".into())
}

fn open_window(args: &[String]) {
    let _ = std::process::Command::new(exe())
        .arg("--window")
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

// ------------------------------------------------------------------ the menu

#[derive(Debug, Clone, PartialEq)]
enum Action {
    Close(String),
    Open(Vec<String>),
    ToggleAutostart,
    Quit,
}

#[derive(Debug, Default)]
struct Item {
    label: String,
    enabled: bool,
    separator: bool,
    icon: Option<&'static str>,
    checked: Option<bool>,
    action: Option<Action>,
    children: Vec<Item>,
}

impl Item {
    fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            enabled: true,
            ..Self::default()
        }
    }
    fn separator() -> Self {
        Self {
            separator: true,
            enabled: true,
            ..Self::default()
        }
    }
    fn on(mut self, action: Action) -> Self {
        self.action = Some(action);
        self
    }
}

fn menu(snap: &Snapshot) -> Vec<Item> {
    let mut items = vec![Item {
        enabled: false,
        ..Item::new(running_text(snap.sessions.len()))
    }];
    for s in &snap.sessions {
        items.push(Item {
            children: vec![Item {
                icon: Some("window-close"),
                ..Item::new("Close session").on(Action::Close(s.id.clone()))
            }],
            ..Item::new(s.label.clone())
        });
    }
    items.push(Item::separator());
    items.push(Item::new("New incognito window").on(Action::Open(vec!["--temporary".into()])));
    if !snap.profiles.is_empty() {
        items.push(Item {
            children: snap
                .profiles
                .iter()
                .map(|p| Item::new(p.clone()).on(Action::Open(vec!["--profile".into(), p.clone()])))
                .collect(),
            ..Item::new("Open profile")
        });
    }
    items.push(
        Item::new("Restricted window (untrusted code)")
            .on(Action::Open(vec!["--policy".into(), "restricted".into()])),
    );
    items.push(Item::separator());
    items.push(Item {
        checked: Some(autostart_file().is_some_and(|p| p.is_file())),
        ..Item::new("Start at login").on(Action::ToggleAutostart)
    });
    items.push(Item {
        icon: Some("application-exit"),
        ..Item::new("Quit").on(Action::Quit)
    });
    items
}

/// com.canonical.dbusmenu layout node, signature `(ia{sv}av)`.
#[derive(Debug, Default, Type, Serialize)]
struct Layout {
    id: i32,
    properties: HashMap<String, OwnedVariant>,
    children: Vec<Variant<'static>>,
}

impl From<Layout> for Variant<'static> {
    fn from(l: Layout) -> Self {
        Variant::from(
            Structure::builder()
                .add_field(l.id)
                .add_field(l.properties)
                .add_field(l.children)
                .build()
                .expect("a layout node always has three fields"),
        )
    }
}

fn owned(v: impl Into<Variant<'static>>) -> OwnedVariant {
    v.into()
        .try_into_owned()
        .expect("menu properties hold no file descriptors")
}

/// The menu as ids 1..n (0 is the root), with each item's properties.
#[derive(Default)]
struct Flat {
    props: HashMap<i32, HashMap<String, OwnedVariant>>,
    children: HashMap<i32, Vec<i32>>,
    actions: HashMap<i32, Action>,
}

fn flatten(items: Vec<Item>) -> Flat {
    fn walk(items: Vec<Item>, parent: i32, next: &mut i32, flat: &mut Flat) {
        for item in items {
            let id = *next;
            *next += 1;
            flat.children.entry(parent).or_default().push(id);
            let mut p = HashMap::new();
            if item.separator {
                p.insert("type".into(), owned("separator"));
            } else {
                p.insert("label".into(), owned(item.label));
                if !item.enabled {
                    p.insert("enabled".into(), owned(false));
                }
                if let Some(icon) = item.icon {
                    p.insert("icon-name".into(), owned(icon));
                }
                if let Some(checked) = item.checked {
                    p.insert("toggle-type".into(), owned("checkmark"));
                    p.insert("toggle-state".into(), owned(i32::from(checked)));
                }
                if !item.children.is_empty() {
                    p.insert("children-display".into(), owned("submenu"));
                }
            }
            flat.props.insert(id, p);
            if let Some(action) = item.action {
                flat.actions.insert(id, action);
            }
            walk(item.children, id, next, flat);
        }
    }
    let mut flat = Flat::default();
    flat.props.insert(
        0,
        HashMap::from([("children-display".into(), owned("submenu"))]),
    );
    let mut next = 1;
    walk(items, 0, &mut next, &mut flat);
    flat
}

impl Flat {
    fn layout(&self, id: i32, depth: i32, names: &[String]) -> Option<Layout> {
        let props = self.props.get(&id)?;
        let properties = props
            .iter()
            .filter(|(k, _)| names.is_empty() || names.contains(k))
            .map(|(k, v)| (k.clone(), v.try_clone().expect("no file descriptors")))
            .collect();
        let children = if depth == 0 {
            Vec::new()
        } else {
            self.children
                .get(&id)
                .into_iter()
                .flatten()
                .filter_map(|c| self.layout(*c, depth - 1, names).map(Variant::from))
                .collect()
        };
        Some(Layout {
            id,
            properties,
            children,
        })
    }

    fn properties(&self, id: i32, names: &[String]) -> Option<HashMap<String, OwnedVariant>> {
        Some(
            self.props
                .get(&id)?
                .iter()
                .filter(|(k, _)| names.is_empty() || names.contains(k))
                .map(|(k, v)| (k.clone(), v.try_clone().expect("no file descriptors")))
                .collect(),
        )
    }
}

struct State {
    snap: Snapshot,
    flat: Flat,
    revision: u32,
}

impl State {
    fn new(snap: Snapshot) -> Self {
        let flat = flatten(menu(&snap));
        Self {
            snap,
            flat,
            revision: 1,
        }
    }

    /// Rebuilds the menu; true when it changed.
    fn set(&mut self, snap: Snapshot) -> bool {
        let autostart_before = self.autostart_shown();
        if snap == self.snap && autostart_before == autostart_file().is_some_and(|p| p.is_file()) {
            return false;
        }
        self.flat = flatten(menu(&snap));
        self.snap = snap;
        self.revision += 1;
        true
    }

    fn autostart_shown(&self) -> bool {
        self.flat.props.values().any(|p| {
            p.get("label").and_then(|v| <&str>::try_from(v).ok()) == Some("Start at login")
                && p.get("toggle-state").and_then(|v| i32::try_from(v).ok()) == Some(1)
        })
    }
}

type Shared = Arc<Mutex<State>>;

fn run_action(action: &Action) {
    match action {
        Action::Close(id) => {
            let _ = incog_core::close_session(id);
        }
        Action::Open(args) => open_window(args),
        Action::ToggleAutostart => {
            let _ = toggle_autostart();
        }
        Action::Quit => std::process::exit(0),
    }
}

// --------------------------------------------------------- D-Bus interfaces

struct Sni {
    state: Shared,
}

#[zbus::interface(name = "org.kde.StatusNotifierItem")]
impl Sni {
    #[zbus(property)]
    fn category(&self) -> &str {
        "ApplicationStatus"
    }
    #[zbus(property)]
    fn id(&self) -> &str {
        "dev.incog.Incog"
    }
    #[zbus(property)]
    fn title(&self) -> &str {
        "Incog"
    }
    #[zbus(property)]
    fn status(&self) -> &str {
        "Active"
    }
    #[zbus(property)]
    fn window_id(&self) -> i32 {
        0
    }
    #[zbus(property)]
    fn icon_name(&self) -> &str {
        ""
    }
    #[zbus(property)]
    fn icon_pixmap(&self) -> Vec<Pixmap> {
        let tone = self
            .state
            .lock()
            .map(|s| s.snap.tone())
            .unwrap_or(Tone::Idle);
        match tone {
            Tone::Idle => vec![argb(IDLE_32, 32), argb(IDLE_64, 64)],
            Tone::Incognito => vec![argb(ACTIVE_32, 32), argb(ACTIVE_64, 64)],
            Tone::Profile => vec![argb_blue(ACTIVE_32, 32), argb_blue(ACTIVE_64, 64)],
        }
    }
    #[zbus(property)]
    fn tool_tip(&self) -> (String, Vec<Pixmap>, String, String) {
        let summary = self
            .state
            .lock()
            .map(|s| s.snap.summary())
            .unwrap_or_else(|_| running_text(0));
        (String::new(), Vec::new(), "Incog".into(), summary)
    }
    /// A click opens the menu.
    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn menu(&self) -> OwnedObjectPath {
        OwnedObjectPath::try_from(MENU_PATH).expect("a valid object path")
    }

    fn activate(&self, _x: i32, _y: i32) {}
    fn secondary_activate(&self, _x: i32, _y: i32) {}
    fn context_menu(&self, _x: i32, _y: i32) {}
    fn scroll(&self, _delta: i32, _orientation: String) {}

    #[zbus(signal)]
    async fn new_icon(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn new_tool_tip(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

struct DbusMenu {
    state: Shared,
}

#[zbus::interface(name = "com.canonical.dbusmenu")]
impl DbusMenu {
    fn get_layout(
        &self,
        parent_id: i32,
        recursion_depth: i32,
        property_names: Vec<String>,
    ) -> zbus::fdo::Result<(u32, Layout)> {
        let state = self
            .state
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("poisoned".into()))?;
        let depth = if recursion_depth < 0 {
            i32::MAX
        } else {
            recursion_depth
        };
        state
            .flat
            .layout(parent_id, depth, &property_names)
            .map(|l| (state.revision, l))
            .ok_or_else(|| zbus::fdo::Error::InvalidArgs("parentId not found".into()))
    }

    fn get_group_properties(
        &self,
        ids: Vec<i32>,
        property_names: Vec<String>,
    ) -> Vec<(i32, HashMap<String, OwnedVariant>)> {
        let Ok(state) = self.state.lock() else {
            return Vec::new();
        };
        let ids: Vec<i32> = if ids.is_empty() {
            state.flat.props.keys().copied().collect()
        } else {
            ids
        };
        ids.into_iter()
            .filter_map(|id| state.flat.properties(id, &property_names).map(|p| (id, p)))
            .collect()
    }

    fn get_property(&self, id: i32, name: String) -> zbus::fdo::Result<OwnedVariant> {
        let state = self
            .state
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("poisoned".into()))?;
        state
            .flat
            .properties(id, std::slice::from_ref(&name))
            .and_then(|mut p| p.remove(&name))
            .ok_or_else(|| zbus::fdo::Error::InvalidArgs("no such item or property".into()))
    }

    fn event(&self, id: i32, event_id: String, _data: OwnedVariant, _timestamp: u32) {
        if event_id != "clicked" {
            return;
        }
        let action = self
            .state
            .lock()
            .ok()
            .and_then(|s| s.flat.actions.get(&id).cloned());
        if let Some(action) = action {
            run_action(&action);
        }
    }

    fn event_group(&self, events: Vec<(i32, String, OwnedVariant, u32)>) -> Vec<i32> {
        let mut missing = Vec::new();
        for (id, event_id, data, timestamp) in events {
            let known = self
                .state
                .lock()
                .map(|s| s.flat.props.contains_key(&id))
                .unwrap_or(false);
            if known {
                self.event(id, event_id, data, timestamp);
            } else {
                missing.push(id);
            }
        }
        missing
    }

    fn about_to_show(&self, _id: i32) -> bool {
        false
    }

    fn about_to_show_group(&self, _ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
        (Vec::new(), Vec::new())
    }

    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }
    #[zbus(property)]
    fn text_direction(&self) -> &str {
        "ltr"
    }
    #[zbus(property)]
    fn status(&self) -> &str {
        "normal"
    }
    #[zbus(property)]
    fn icon_theme_path(&self) -> Vec<String> {
        Vec::new()
    }

    #[zbus(signal)]
    async fn layout_updated(
        emitter: &SignalEmitter<'_>,
        revision: u32,
        parent: i32,
    ) -> zbus::Result<()>;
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
    let dir = crate::user_runtime_dir()?;
    let file = std::fs::File::create(dir.join("tray.lock")).ok()?;
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    (rc == 0).then_some(file)
}

/// Asks the panel's StatusNotifierWatcher to show our item; also after the
/// panel restarts (the watcher then forgets it).
async fn register(conn: &zbus::Connection, name: &str) -> zbus::Result<()> {
    let watcher = zbus::Proxy::new(conn, WATCHER, "/StatusNotifierWatcher", WATCHER).await?;
    let registered: Vec<String> = watcher
        .get_property("RegisteredStatusNotifierItems")
        .await
        .unwrap_or_default();
    // Watchers list items by the name they registered with, or (GNOME's
    // AppIndicator extension) by the connection's unique name and path.
    let unique = conn
        .unique_name()
        .map(|u| u.to_string())
        .unwrap_or_default();
    let ours = |r: &String| {
        r == name
            || r.starts_with(&format!("{name}/"))
            || (!unique.is_empty()
                && (r == &unique
                    || r.starts_with(&format!("{unique}@"))
                    || r.starts_with(&format!("{unique}/"))))
    };
    if !registered.iter().any(ours) {
        watcher
            .call_method("RegisterStatusNotifierItem", &(name,))
            .await?;
    }
    Ok(())
}

pub fn run() -> Result<(), String> {
    let Some(_lock) = single_instance_lock() else {
        return Err("the Incog tray is already running".into());
    };
    let state: Shared = Arc::new(Mutex::new(State::new(Snapshot::load())));
    let name = format!("org.kde.StatusNotifierItem-{}-1", std::process::id());
    // zbus is async; this is a small single-purpose process, so each call is
    // simply driven to completion.
    let conn = zbus::block_on(async {
        zbus::connection::Builder::session()
            .name(name.as_str())
            .serve_at(
                ITEM_PATH,
                Sni {
                    state: state.clone(),
                },
            )
            .serve_at(
                MENU_PATH,
                DbusMenu {
                    state: state.clone(),
                },
            )
            .build()
            .await
    })
    .map_err(|e| format!("cannot connect to the session D-Bus: {e}"))?;
    zbus::block_on(register(&conn, &name)).map_err(|e| {
        format!("cannot show the panel icon (is a StatusNotifier host running? On GNOME enable the AppIndicator extension): {e}")
    })?;
    loop {
        std::thread::sleep(REFRESH);
        let changed = state
            .lock()
            .map(|mut s| s.set(Snapshot::load()))
            .unwrap_or(false);
        zbus::block_on(async {
            if changed {
                let revision = state.lock().map(|s| s.revision).unwrap_or(0);
                let server = conn.object_server();
                if let Ok(item) = server.interface::<_, Sni>(ITEM_PATH).await {
                    let _ = Sni::new_icon(item.signal_emitter()).await;
                    let _ = Sni::new_tool_tip(item.signal_emitter()).await;
                }
                if let Ok(menu) = server.interface::<_, DbusMenu>(MENU_PATH).await {
                    let _ = DbusMenu::layout_updated(menu.signal_emitter(), revision, 0).await;
                }
            }
            // The panel was restarted: register again.
            let _ = register(&conn, &name).await;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argb_reorders_channels() {
        let (w, h, data) = argb(&[1, 2, 3, 4], 1);
        assert_eq!((w, h, data), (1, 1, vec![4, 1, 2, 3]));
    }

    #[test]
    fn icon_colour_follows_what_is_running() {
        let s = |profile: Option<&str>| Session {
            id: "x".into(),
            label: String::new(),
            profile: profile.map(String::from),
        };
        let snap = |sessions: Vec<Session>| Snapshot {
            sessions,
            profiles: Vec::new(),
        };
        assert_eq!(snap(vec![]).tone(), Tone::Idle);
        assert_eq!(snap(vec![s(Some("work"))]).tone(), Tone::Profile);
        assert_eq!(snap(vec![s(Some("work")), s(None)]).tone(), Tone::Incognito);
        assert_eq!(snap(vec![]).summary(), "No sessions running");
        assert_eq!(
            snap(vec![s(Some("work")), s(None), s(Some("work"))]).summary(),
            "3 sessions running: work, incognito"
        );
        // Orange #ff8700 becomes blue #0087ff (ARGB order).
        let (_, _, data) = argb_blue(&[0xff, 0x87, 0x00, 0xff], 1);
        assert_eq!(data, vec![0xff, 0x00, 0x87, 0xff]);
    }

    #[test]
    fn menu_flattens_with_actions_and_submenus() {
        let snap = Snapshot {
            sessions: vec![Session {
                id: "abc".into(),
                label: "work · private".into(),
                profile: Some("work".into()),
            }],
            profiles: vec!["work".into(), "personal".into()],
        };
        let flat = flatten(menu(&snap));
        let root = flat.layout(0, i32::MAX, &[]).unwrap();
        assert_eq!(root.id, 0);
        // header, session, separator, new incognito, profiles, restricted, separator, autostart, quit
        assert_eq!(flat.children[&0].len(), 9);
        let close = flat
            .actions
            .values()
            .find(|a| matches!(a, Action::Close(_)));
        assert_eq!(close, Some(&Action::Close("abc".into())));
        let opens = flat
            .actions
            .values()
            .filter(|a| matches!(a, Action::Open(_)))
            .count();
        assert_eq!(opens, 4, "incognito, two profiles, restricted");
        let labels: Vec<String> = flat
            .props
            .values()
            .filter_map(|p| {
                p.get("label")
                    .and_then(|v| <&str>::try_from(v).ok())
                    .map(String::from)
            })
            .collect();
        assert!(labels.contains(&"Close session".to_string()));
        let submenus = flat
            .props
            .values()
            .filter(|p| p.contains_key("children-display"))
            .count();
        assert_eq!(submenus, 3, "root, the session, Open profile");
        // The layout serializes with the dbusmenu signature.
        assert_eq!(Layout::SIGNATURE.to_string(), "(ia{sv}av)");
        let only_labels = flat.layout(0, 1, &["label".to_string()]).unwrap();
        assert!(only_labels.children.len() == 9);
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
