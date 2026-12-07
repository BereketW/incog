//! Terminal views for listings: `sessions`, `profile list/show`, `policy list`,
//! `doctor`, `inspect`, credentials and integrations.
//!
//! Used only when stdout is a terminal. Piped output (scripts, `pick`, `grep`)
//! keeps the plain one-line-per-item format, which is stable. `NO_COLOR`
//! turns colour off; `INCOG_PLAIN=1` forces the plain format everywhere.

use std::io::IsTerminal;

use comfy_table::{
    modifiers::UTF8_ROUND_CORNERS, presets::UTF8_FULL_CONDENSED, Attribute, Cell, CellAlignment,
    Color, ColumnConstraint, ContentArrangement, Table,
};
use incog_core::doctor::{CheckStatus, DoctorReport};
use incog_core::tools::IntegrationAvailability;
use incog_domain::policy::{FilesystemDefault, SecurityPolicy};

/// Same colours as the session badge: orange is incognito, blue a profile.
const ORANGE: Color = Color::AnsiValue(208);
const BLUE: Color = Color::AnsiValue(33);

/// Whether to draw tables (stdout is a terminal and plain output is not forced).
pub fn fancy() -> bool {
    std::io::stdout().is_terminal() && std::env::var_os("INCOG_PLAIN").is_none()
}

fn color() -> bool {
    std::env::var_os("NO_COLOR").is_none() && std::env::var("TERM").as_deref() != Ok("dumb")
}

fn table(headers: &[&str]) -> Table {
    let mut t = Table::new();
    t.load_preset(UTF8_FULL_CONDENSED)
        .apply_modifier(UTF8_ROUND_CORNERS)
        .set_content_arrangement(ContentArrangement::Dynamic);
    if !headers.is_empty() {
        t.set_header(headers.iter().map(|h| bold(h)));
    }
    t
}

/// Fits a table to the terminal: columns in `keep_whole` never wrap, and
/// while the table is wider than the terminal, columns in `drop_order` are
/// hidden, first one first. Whatever is left wraps.
fn fit(t: &mut Table, keep_whole: &[usize], drop_order: &[usize]) {
    let Some(width) = t.width() else {
        return;
    };
    let widths = t.column_max_content_widths();
    let mut shown: Vec<bool> = vec![true; widths.len()];
    let total = |shown: &[bool]| -> usize {
        1 + widths
            .iter()
            .zip(shown)
            .filter(|(_, s)| **s)
            .map(|(w, _)| *w as usize + 3)
            .sum::<usize>()
    };
    for &col in drop_order {
        if total(&shown) <= width as usize {
            break;
        }
        if let (Some(s), Some(c)) = (shown.get_mut(col), t.column_mut(col)) {
            *s = false;
            c.set_constraint(ColumnConstraint::Hidden);
        }
    }
    for &col in keep_whole {
        if shown.get(col).copied().unwrap_or(false) {
            if let Some(c) = t.column_mut(col) {
                c.set_constraint(ColumnConstraint::ContentWidth);
            }
        }
    }
}

fn styled(text: impl Into<String>, fg: Option<Color>, attrs: &[Attribute]) -> Cell {
    let mut cell = Cell::new(text.into());
    if color() {
        if let Some(fg) = fg {
            cell = cell.fg(fg);
        }
        for a in attrs {
            cell = cell.add_attribute(*a);
        }
    }
    cell
}

fn bold(text: &str) -> Cell {
    styled(text, None, &[Attribute::Bold])
}
fn dim(text: impl Into<String>) -> Cell {
    styled(text, None, &[Attribute::Dim])
}
fn fg(text: impl Into<String>, c: Color) -> Cell {
    styled(text, Some(c), &[])
}
fn none() -> Cell {
    dim("—")
}

/// A title above a table: `Sessions  2 running`.
fn title(name: &str, summary: &str) {
    if color() {
        println!("\x1b[1m{name}\x1b[0m  \x1b[2m{summary}\x1b[0m");
    } else {
        println!("{name}  {summary}");
    }
}

/// A dim hint line below a table.
fn hint(text: &str) {
    if color() {
        println!("\x1b[2m{text}\x1b[0m");
    } else {
        println!("{text}");
    }
}

/// Every `/home/me/` in a line of text → `~/`.
fn tilde_all(text: &str) -> String {
    match std::env::var("HOME") {
        Ok(home) if home.len() > 1 => text.replace(&format!("{home}/"), "~/"),
        _ => text.to_string(),
    }
}

/// `/home/me/x` → `~/x`.
pub fn tilde(path: &str) -> String {
    match std::env::var("HOME") {
        Ok(home) if !home.is_empty() && path == home => "~".into(),
        Ok(home) if !home.is_empty() && path.starts_with(&format!("{home}/")) => {
            format!("~{}", &path[home.len()..])
        }
        _ => path.to_string(),
    }
}

fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// `2026-12-06 11:56` → `today 11:56` / `yesterday 20:29` / `Dec 2 10:24` /
/// `2025-11-30` for older years.
fn when(stored: &str) -> String {
    let full = crate::format_time(stored);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let today = crate::format_time(&now.to_string());
    let yesterday = crate::format_time(&(now - 86_400).to_string());
    let (Some((date, time)), Some((t_date, _)), Some((y_date, _))) = (
        full.split_once(' '),
        today.split_once(' '),
        yesterday.split_once(' '),
    ) else {
        return full;
    };
    if date == t_date {
        return format!("today {time}");
    }
    if date == y_date {
        return format!("yesterday {time}");
    }
    let parts: Vec<&str> = date.split('-').collect();
    if let [y, m, d] = parts[..] {
        if t_date.starts_with(y) {
            const MONTHS: [&str; 12] = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            let month = m.parse::<usize>().ok().and_then(|m| MONTHS.get(m - 1));
            if let (Some(month), Ok(day)) = (month, d.parse::<u32>()) {
                return format!("{month} {day} {time}");
            }
        }
    }
    date.to_string()
}

fn state_cell(state: &str) -> Cell {
    match state {
        "running" => styled("● running", Some(Color::Green), &[Attribute::Bold]),
        "starting" | "pending" => fg(format!("◌ {state}"), Color::Cyan),
        "completed" => dim("✓ ended"),
        "closed" => dim("✓ closed"),
        "failed" => fg("✗ failed", Color::Red),
        "interrupted" => fg("! interrupted", Color::Yellow),
        other => Cell::new(other),
    }
}

// ---------------------------------------------------------------- sessions

pub struct SessionView<'a> {
    pub id: &'a str,
    pub name: Option<&'a str>,
    pub profile: Option<&'a str>,
    pub policy: &'a str,
    pub shell: &'a str,
    pub state: &'a str,
    pub created_at: &'a str,
    pub cwd: Option<&'a str>,
}

pub fn sessions(rows: &[SessionView], all: bool) {
    let running = rows.iter().filter(|r| r.state == "running").count();
    let ended = rows.len() - running;
    let summary = match (running, ended, all) {
        (r, 0, _) => format!("{r} running"),
        (0, e, _) => format!("{e} ended"),
        (r, e, _) => format!("{r} running · {e} ended"),
    };
    title("Sessions", &summary);
    let named = rows.iter().any(|r| r.name.is_some());
    let mut headers = vec!["ID", "SESSION"];
    if named {
        headers.push("NAME");
    }
    headers.extend(["POLICY", "STATE", "STARTED", "COMMAND", "DIRECTORY"]);
    let mut t = table(&headers);
    for r in rows {
        let kind = match r.profile {
            Some(p) => styled(p, Some(BLUE), &[Attribute::Bold]),
            None => styled("incognito", Some(ORANGE), &[Attribute::Bold]),
        };
        let mut row = vec![dim(r.id.chars().take(8).collect::<String>()), kind];
        if named {
            row.push(r.name.map(Cell::new).unwrap_or_else(none));
        }
        row.extend([
            Cell::new(r.policy),
            state_cell(r.state),
            Cell::new(when(r.created_at)),
            Cell::new(basename(r.shell)),
            r.cwd.map(|c| Cell::new(tilde(c))).unwrap_or_else(none),
        ]);
        t.add_row(row);
    }
    // Columns: ID SESSION [NAME] POLICY STATE STARTED SHELL DIRECTORY.
    let o = usize::from(named);
    let (shell, dir) = (5 + o, 6 + o);
    fit(
        &mut t,
        &[0, 1, 2 + o, 3 + o, 4 + o, shell],
        &[shell, dir, 2 + o],
    );
    println!("{t}");
    let mut tips = vec!["incog inspect ID"];
    if running > 0 {
        tips.push("incog close ID");
    }
    if !all {
        tips.push("--all includes ended sessions");
    }
    hint(&format!(
        "{}  (an ID prefix or the name works)",
        tips.join(" · ")
    ));
}

pub fn no_sessions(all: bool) {
    title(
        "Sessions",
        if all { "none recorded" } else { "none running" },
    );
    hint("start one with `incog`, or `incog --profile NAME`");
}

// ---------------------------------------------------------------- profiles

pub struct ProfileView {
    pub name: String,
    pub policy: String,
    pub description: Option<String>,
    pub home: String,
    pub ssh: bool,
    pub gpg: bool,
    pub git: Option<String>,
    pub credentials: usize,
}

pub fn profiles(rows: &[ProfileView]) {
    title(
        "Profiles",
        &format!(
            "{} profile{}",
            rows.len(),
            if rows.len() == 1 { "" } else { "s" }
        ),
    );
    let described = rows.iter().any(|r| r.description.is_some());
    let mut headers = vec![
        "PROFILE",
        "POLICY",
        "AGENTS",
        "GIT IDENTITY",
        "SECRETS",
        "HOME",
    ];
    if described {
        headers.push("DESCRIPTION");
    }
    let mut t = table(&headers);
    for r in rows {
        let agents: Vec<&str> = [(r.ssh, "ssh"), (r.gpg, "gpg")]
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, n)| *n)
            .collect();
        let mut row = vec![
            styled(&r.name, Some(BLUE), &[Attribute::Bold]),
            Cell::new(&r.policy),
            if agents.is_empty() {
                none()
            } else {
                fg(agents.join(" · "), Color::Green)
            },
            r.git.as_deref().map(Cell::new).unwrap_or_else(none),
            if r.credentials == 0 {
                none()
            } else {
                Cell::new(r.credentials).set_alignment(CellAlignment::Right)
            },
            dim(tilde(&r.home)),
        ];
        if described {
            row.push(r.description.as_deref().map(Cell::new).unwrap_or_else(none));
        }
        t.add_row(row);
    }
    fit(&mut t, &[0, 1, 2, 4], &[5, 4, 2, 6]);
    println!("{t}");
    hint("incog --profile NAME to start one · incog profile show NAME for details");
}

pub fn no_profiles() {
    title("Profiles", "none yet");
    hint("create one with `incog profile create work`");
}

/// Two-column key/value card for `profile show` and `inspect`.
pub fn card(heading: &str, subtitle: &str, rows: &[(&str, Cell)]) {
    title(heading, subtitle);
    let mut t = table(&[]);
    for (k, v) in rows {
        t.add_row(vec![dim(*k), v.clone()]);
    }
    println!("{t}");
}

pub fn value(text: impl Into<String>) -> Cell {
    Cell::new(text.into())
}
pub fn value_dim(text: impl Into<String>) -> Cell {
    dim(text)
}
pub fn value_none() -> Cell {
    none()
}
pub fn value_state(state: &str) -> Cell {
    state_cell(state)
}
pub fn value_kind(profile: Option<&str>) -> Cell {
    match profile {
        Some(p) => styled(p, Some(BLUE), &[Attribute::Bold]),
        None => styled("incognito", Some(ORANGE), &[Attribute::Bold]),
    }
}
pub fn value_flag(on: bool, yes: &str, no: &str) -> Cell {
    if on {
        fg(yes, Color::Green)
    } else {
        dim(no)
    }
}
pub fn value_when(stored: &str) -> Cell {
    Cell::new(when(stored))
}
pub fn print_hint(text: &str) {
    hint(text)
}

// ---------------------------------------------------------------- policies

/// One-line answers to "what does this policy do", for the built-in presets.
fn preset_use(name: &str) -> Option<&'static str> {
    Some(match name {
        "private" => "everyday shell",
        "project" => "untrusted code",
        "restricted" => "untrusted code, offline",
        "agent" => "AI coding agents",
        "agent-strict" => "AI agents, listed hosts only",
        "standard" => "minimal isolation",
        "ephemeral" => "same as private",
        _ => return None,
    })
}

pub fn filesystem_summary(p: &SecurityPolicy) -> String {
    match p.filesystem_default {
        FilesystemDefault::Allow => "host, read-only".into(),
        FilesystemDefault::Deny => "project dir only".into(),
    }
}

pub fn network_summary(p: &SecurityPolicy) -> String {
    if p.network_disabled {
        return "off".into();
    }
    if let Some(domains) = &p.allowed_domains {
        return format!(
            "{} host{} via proxy",
            domains.len(),
            if domains.len() == 1 { "" } else { "s" }
        );
    }
    if let Some(ports) = &p.allowed_tcp_ports {
        let list: Vec<String> = ports.iter().map(|p| p.to_string()).collect();
        return format!("TCP {}", list.join(", "));
    }
    "host network".into()
}

pub fn hardening_summary(p: &SecurityPolicy) -> String {
    match (p.enforce_landlock.enabled(), p.enforce_seccomp.enabled()) {
        (true, true) => "Landlock, seccomp".into(),
        (true, false) => "Landlock".into(),
        (false, true) => "seccomp".into(),
        (false, false) => "namespaces".into(),
    }
}

pub struct PolicyView {
    pub name: String,
    pub policy: Result<SecurityPolicy, String>,
    pub builtin: bool,
    pub default: bool,
}

pub fn policies(rows: &[PolicyView]) {
    title("Policies", &format!("{} available", rows.len()));
    let custom = rows.iter().any(|r| !r.builtin);
    let mut headers = vec!["POLICY", "FOR", "FILES", "NETWORK", "KERNEL GUARDS"];
    if custom {
        headers.push("SOURCE");
    }
    let mut t = table(&headers);
    for r in rows {
        let name = if r.default {
            styled(
                format!("{} ★", r.name),
                Some(Color::Green),
                &[Attribute::Bold],
            )
        } else {
            styled(&r.name, None, &[Attribute::Bold])
        };
        let mut row = match &r.policy {
            Ok(p) => {
                let net = network_summary(p);
                let net_cell = match net.as_str() {
                    "off" => fg(net, Color::Green),
                    "host network" => Cell::new(net),
                    _ => fg(net, Color::Cyan),
                };
                let guards = hardening_summary(p);
                let guard_cell = if guards == "namespaces" {
                    dim(guards)
                } else {
                    fg(guards, Color::Green)
                };
                vec![
                    name,
                    preset_use(&r.name).map(Cell::new).unwrap_or_else(none),
                    Cell::new(filesystem_summary(p)),
                    net_cell,
                    guard_cell,
                ]
            }
            Err(e) => vec![
                name,
                fg(format!("invalid: {e}"), Color::Red),
                none(),
                none(),
                none(),
            ],
        };
        if custom {
            row.push(if r.builtin {
                dim("built-in")
            } else {
                fg("custom", Color::Cyan)
            });
        }
        t.add_row(row);
    }
    fit(&mut t, &[0, 2, 3, 4, 5], &[5, 1]);
    println!("{t}");
    hint(
        "★ default · incog --policy NAME · incog policy inspect NAME · https://incog-cli.vercel.app/security.html",
    );
}

// ---------------------------------------------------------------- doctor

pub fn doctor(report: &DoctorReport) {
    let fails = report
        .checks
        .iter()
        .filter(|c| matches!(c.status, CheckStatus::Fail))
        .count();
    let warns = report
        .checks
        .iter()
        .filter(|c| matches!(c.status, CheckStatus::Warn))
        .count();
    let summary = match (fails, warns) {
        (0, 0) => format!("all {} checks passed", report.checks.len()),
        (0, w) => format!("{w} warning{}", if w == 1 { "" } else { "s" }),
        (f, 0) => format!("{f} failed"),
        (f, w) => format!("{f} failed · {w} warning{}", if w == 1 { "" } else { "s" }),
    };
    title("Incog doctor", &summary);
    let mut t = table(&["", "CHECK", "RESULT"]);
    for c in &report.checks {
        let mark = match c.status {
            CheckStatus::Ok => styled("✓", Some(Color::Green), &[Attribute::Bold]),
            CheckStatus::Warn => styled("!", Some(Color::Yellow), &[Attribute::Bold]),
            CheckStatus::Fail => styled("✗", Some(Color::Red), &[Attribute::Bold]),
        };
        t.add_row(vec![
            mark,
            Cell::new(c.name.replace('_', " ")),
            Cell::new(tilde_all(&c.detail)),
        ]);
    }
    fit(&mut t, &[0, 1], &[]);
    println!("{t}");
    if fails > 0 {
        hint("sessions cannot start until the failed checks are fixed; see docs/user/troubleshooting.md");
    }
}

// ---------------------------------------------------------------- credentials

pub fn credentials(profile: &str, rows: &[incog_domain::credentials::CredentialReference]) {
    title(
        &format!("Secrets for `{profile}`"),
        &format!(
            "{} reference{}",
            rows.len(),
            if rows.len() == 1 { "" } else { "s" }
        ),
    );
    let mut t = table(&["NAME", "FROM", "SOURCE", "IN THE SESSION"]);
    for c in rows {
        let (from, source, target) = if c.provider == "command" {
            (
                fg("command", Color::Cyan),
                Cell::new(c.command.join(" ")),
                Cell::new(format!("${}", c.env.as_deref().unwrap_or("?"))),
            )
        } else {
            (
                Cell::new(if c.imported {
                    "file (copied)"
                } else {
                    "file (read-only)"
                }),
                dim(tilde(&c.path)),
                Cell::new(format!("~/{}", c.target.trim_start_matches('/'))),
            )
        };
        t.add_row(vec![bold(&c.name), from, source, target]);
    }
    fit(&mut t, &[0, 1, 3], &[2]);
    println!("{t}");
    hint("commands run on the host at session start; their output never touches disk");
}

// ---------------------------------------------------------------- claude import

/// `1069959560` → `1.0 GB`.
pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut unit = 0;
    while v >= 1000.0 && unit < UNITS.len() - 1 {
        v /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else if v < 10.0 {
        format!("{v:.1} {}", UNITS[unit])
    } else {
        format!("{v:.0} {}", UNITS[unit])
    }
}

pub fn claude_import(
    profile: &str,
    from: &str,
    r: &incog_core::tools::ClaudeImportReport,
    dry_run: bool,
    with_auth: bool,
) {
    let source = if from == "host" {
        "your Claude Code".to_string()
    } else {
        format!("profile `{from}`")
    };
    let verb = if dry_run { "Would copy" } else { "Copied" };
    let summary = if r.files_copied == 0 {
        "nothing new to copy".to_string()
    } else {
        format!(
            "{} file{} · {}",
            r.files_copied,
            if r.files_copied == 1 { "" } else { "s" },
            size(r.bytes_copied)
        )
    };
    title(
        &format!("Claude import: {source} → profile `{profile}`"),
        &format!("{}{}", if dry_run { "dry run · " } else { "" }, summary),
    );
    let mut t = table(&["WHAT", "CONTAINS", "FILES", "SIZE", "ALREADY THERE"]);
    for item in &r.items {
        let right = |c: Cell| c.set_alignment(CellAlignment::Right);
        t.add_row(vec![
            bold(&item.name),
            dim(incog_core::tools::describe_import_item(&item.name)),
            right(if item.files == 0 {
                none()
            } else {
                Cell::new(item.files)
            }),
            right(if item.files == 0 {
                none()
            } else {
                Cell::new(size(item.bytes))
            }),
            right(if item.unchanged == 0 {
                none()
            } else {
                dim(item.unchanged.to_string())
            }),
        ]);
    }
    fit(&mut t, &[0, 2, 3, 4], &[1]);
    println!("{t}");
    for p in &r.projects_not_found {
        hint(&format!(
            "no Claude conversations for {} (Claude Code has not been used there)",
            tilde(&p.display().to_string())
        ));
    }
    let dest = tilde(&r.dest.display().to_string());
    let mut notes = vec![if r.files_copied == 0 {
        format!("the profile is up to date ({dest})")
    } else {
        format!("{verb} into {dest}")
    }];
    if !with_auth {
        notes.push("sign-in not copied: run `claude` in the profile, or pass --with-auth".into());
    }
    if dry_run && r.files_copied > 0 {
        notes.push("run again without --dry-run to copy".into());
    }
    for n in notes {
        hint(&n);
    }
}

// ---------------------------------------------------------------- integrations

pub fn integrations(rows: &[incog_core::tools::IntegrationProbe]) {
    let installed = rows
        .iter()
        .filter(|p| matches!(p.availability, IntegrationAvailability::Installed))
        .count();
    title(
        "Integrations",
        &format!("{installed} of {} found on this machine", rows.len()),
    );
    let mut t = table(&["TOOL", "STATUS", "BINARY", "IN A SESSION"]);
    for p in rows {
        let status = match &p.availability {
            IntegrationAvailability::Installed => fg("✓ installed", Color::Green),
            IntegrationAvailability::NotFound => dim("not found"),
            IntegrationAvailability::Optional { note } => {
                fg(format!("optional: {note}"), Color::Yellow)
            }
        };
        t.add_row(vec![
            bold(p.name),
            status,
            p.binary
                .as_ref()
                .map(|b| dim(tilde(&b.display().to_string())))
                .unwrap_or_else(none),
            Cell::new(p.isolation_summary),
        ]);
    }
    fit(&mut t, &[0, 1], &[2]);
    println!("{t}");
}

pub fn profile_integrations(name: &str, rows: &[(&str, bool, String)]) {
    title(
        &format!("Integrations in `{name}`"),
        "paths in the profile home",
    );
    let mut t = table(&["TOOL", "STATUS", "PATH"]);
    for (label, configured, path) in rows {
        t.add_row(vec![
            bold(label),
            if *configured {
                fg("✓ set up", Color::Green)
            } else {
                dim("not set up")
            },
            dim(tilde(path)),
        ]);
    }
    fit(&mut t, &[0, 1], &[]);
    println!("{t}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilde_shortens_only_the_home_prefix() {
        let home = std::env::var("HOME").unwrap_or_default();
        if home.is_empty() {
            return;
        }
        assert_eq!(tilde(&home), "~");
        assert_eq!(tilde(&format!("{home}/code")), "~/code");
        assert_eq!(tilde(&format!("{home}x/code")), format!("{home}x/code"));
        assert_eq!(tilde("/srv"), "/srv");
    }

    #[test]
    fn dates_read_naturally() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        assert!(when(&now.to_string()).starts_with("today "));
        assert!(when(&(now - 86_400).to_string()).starts_with("yesterday "));
        assert_eq!(when("not-a-time"), "not-a-time");
    }
}
