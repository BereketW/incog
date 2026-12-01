//! Desktop launcher: an "Incog" entry in the app grid with the Incog mark and
//! one right-click action per profile (freedesktop Desktop Entry spec).
//! Each action opens a terminal window with app id `dev.incog.Incog` (`--window`),
//! so the desktop shows those windows with the Incog icon.

use std::path::{Path, PathBuf};

const ICON_PNG: &[u8] = include_bytes!("../../../assets/incog-256.png");
const ICON_SVG: &[u8] = include_bytes!("../../../assets/incog.svg");
const DESKTOP_ID: &str = "dev.incog.Incog";

fn data_home() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
}

pub fn desktop_file() -> Option<PathBuf> {
    data_home().map(|d| d.join(format!("applications/{DESKTOP_ID}.desktop")))
}

fn icon_paths(data: &Path) -> [PathBuf; 2] {
    let base = data.join("icons/hicolor");
    [
        base.join("256x256/apps/incog.png"),
        base.join("scalable/apps/incog.svg"),
    ]
}

pub fn is_installed() -> bool {
    desktop_file().is_some_and(|p| p.is_file())
}

/// Desktop Entry `Exec` quoting: arguments in double quotes, with `"`, `` ` ``,
/// `$` and `\` escaped, and `%` doubled (field codes).
fn exec_arg(arg: &str) -> String {
    let mut out = String::from("\"");
    for c in arg.chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '%' => out.push_str("%%"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn render(exe: &Path, profiles: &[String]) -> String {
    let exe = exec_arg(&exe.display().to_string());
    let mut actions = vec!["incognito".to_string()];
    // Action ids allow only [A-Za-z0-9-]; profile names may contain `_`.
    actions.extend((1..=profiles.len()).map(|i| format!("profile-{i}")));
    actions.push("restricted".into());
    let mut s = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Incog\n\
         GenericName=Private terminal session\n\
         Comment=Open an incognito or profile terminal session\n\
         Icon=incog\n\
         Exec={exe} --window pick\n\
         Terminal=false\n\
         StartupWMClass={class}\n\
         Categories=System;TerminalEmulator;Security;\n\
         Keywords=incognito;sandbox;profile;bubblewrap;terminal;\n\
         Actions={};\n",
        actions.join(";"),
        class = crate::window::WINDOW_CLASS
    );
    s.push_str(&format!(
        "\n[Desktop Action incognito]\nName=New incognito terminal\nExec={exe} --window --temporary\n"
    ));
    for (i, p) in profiles.iter().enumerate() {
        s.push_str(&format!(
            "\n[Desktop Action profile-{}]\nName={p}\nExec={exe} --window --profile {}\n",
            i + 1,
            exec_arg(p)
        ));
    }
    s.push_str(&format!(
        "\n[Desktop Action restricted]\nName=Restricted terminal (untrusted code)\nExec={exe} --window --policy restricted\n"
    ));
    s
}

pub fn install(profiles: &[String]) -> Result<PathBuf, String> {
    let data = data_home().ok_or("cannot find XDG data dir (HOME unset)")?;
    let file = desktop_file().ok_or("cannot find XDG data dir")?;
    let exe = std::env::current_exe().map_err(|e| format!("current executable: {e}"))?;
    for (path, bytes) in icon_paths(&data).iter().zip([ICON_PNG, ICON_SVG]) {
        write(path, bytes)?;
    }
    write(&file, render(&exe, profiles).as_bytes())?;
    // Refresh caches where the tools exist; harmless if they don't.
    for (cmd, arg) in [
        ("update-desktop-database", data.join("applications")),
        ("gtk-update-icon-cache", data.join("icons/hicolor")),
    ] {
        let _ = std::process::Command::new(cmd)
            .arg("-q")
            .arg(arg)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
    Ok(file)
}

pub fn remove() -> Result<Vec<PathBuf>, String> {
    let data = data_home().ok_or("cannot find XDG data dir")?;
    let mut removed = Vec::new();
    let file = desktop_file().ok_or("cannot find XDG data dir")?;
    for path in std::iter::once(file).chain(icon_paths(&data)) {
        if path.is_file() {
            std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            removed.push(path);
        }
    }
    Ok(removed)
}

/// Keep the profile actions current after create/delete; no-op unless installed.
pub fn refresh_if_installed(profiles: &[String]) {
    if is_installed() {
        if let Err(err) = install(profiles) {
            eprintln!("warning: could not update the desktop launcher: {err}");
        }
    }
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exec_quoting_escapes_specials_and_field_codes() {
        assert_eq!(exec_arg("/opt/my incog/incog"), "\"/opt/my incog/incog\"");
        assert_eq!(exec_arg("a$b\"c%d`e\\"), "\"a\\$b\\\"c%%d\\`e\\\\\"");
    }

    #[test]
    fn render_lists_one_action_per_profile() {
        let s = render(
            Path::new("/usr/bin/incog"),
            &["work".into(), "my_home".into()],
        );
        assert!(s.contains("Actions=incognito;profile-1;profile-2;restricted;\n"));
        assert!(s.contains("[Desktop Action profile-2]\nName=my_home\n"));
        assert!(s.contains(
            "[Desktop Action profile-1]\nName=work\nExec=\"/usr/bin/incog\" --window --profile \"work\"\n"
        ));
        assert!(s.contains("Terminal=false\nStartupWMClass=dev.incog.Incog\n"));
        assert!(s.contains("Icon=incog"));
    }
}
