//! Start Menu, Store app and `ShellExecute` launching.
use super::{AppCatalog, InstalledApp, is_self_app_name};
use anyhow::{Context, Result, anyhow};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::PCWSTR;

/// Instant apps and aliases.
pub(super) const BUILTINS: &[(&str, &str)] = &[
    ("Calculator", "calc.exe"),
    ("Notepad", "notepad.exe"),
    ("File Explorer", "explorer.exe"),
    ("Windows Settings", "ms-settings:"),
    ("Command Prompt", "cmd.exe"),
    ("PowerShell", "powershell.exe"),
    ("Windows Terminal", "wt.exe"),
    ("Task Manager", "taskmgr.exe"),
    ("Paint", "mspaint.exe"),
    ("Snipping Tool", "ms-screenclip:"),
    ("Control Panel", "control.exe"),
    ("Microsoft Edge", "msedge.exe"),
    ("Google Chrome", "chrome.exe"),
];

pub(super) fn scan_installed(map: &mut HashMap<String, InstalledApp>) {
    // 2. Start Menu .lnk shortcuts (instant recursive walk, <25ms)
    let mut start_dirs = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        start_dirs.push(PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Ok(progdata) = std::env::var("ProgramData") {
        start_dirs.push(PathBuf::from(progdata).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    for dir in start_dirs {
        scan_start_menu_dir(&dir, 0, map);
    }
    for key in ["USERPROFILE", "PUBLIC", "OneDrive"] {
        if let Some(root) = std::env::var_os(key) {
            scan_start_menu_dir(&PathBuf::from(root).join("Desktop"), 3, map);
        }
    }
    index_app_paths(map);
    let mut roots = Vec::new();
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
    use windows::core::w;
    let mut buf = [0u16; 2048];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Valve\Steam"),
            w!("SteamPath"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if status.is_ok() {
        let path = PathBuf::from(String::from_utf16_lossy(
            &buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())],
        ));
        if path.is_absolute() {
            roots.push(path)
        }
    }
    for key in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(path) = std::env::var_os(key) {
            roots.push(PathBuf::from(path).join("Steam"))
        }
    }
    for root in roots {
        let steam = root.join("steam.exe");
        if !steam.is_file() {
            continue;
        }
        map.insert(
            "steam".into(),
            InstalledApp {
                name: "Steam".into(),
                launch_target: steam.to_string_lossy().into_owned(),
                source: "steam".into(),
            },
        );
        for game in super::panel::steam_games(&root) {
            map.entry(game.name.to_ascii_lowercase()).or_insert(game);
        }
        break;
    }
}

// Programs can register an executable without creating a Start menu shortcut.
fn index_app_paths(map: &mut HashMap<String, InstalledApp>) {
    use windows::Win32::System::Registry::*;
    use windows::core::{PWSTR, w};
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let mut key = HKEY::default();
        let path = w!(r"Software\Microsoft\Windows\CurrentVersion\App Paths");
        if unsafe { RegOpenKeyExW(hive, path, 0, KEY_READ, &mut key) }.is_err() {
            continue;
        }
        let mut name = [0u16; 256];
        let mut value = [0u16; 4096];
        for index in 0.. {
            let mut len = name.len() as u32;
            if unsafe {
                RegEnumKeyExW(
                    key,
                    index,
                    PWSTR(name.as_mut_ptr()),
                    &mut len,
                    None,
                    PWSTR::null(),
                    None,
                    None,
                )
            }
            .is_err()
            {
                break;
            }
            let file = String::from_utf16_lossy(&name[..len as usize]);
            let Some((stem, ext)) = file.rsplit_once('.') else {
                continue;
            };
            let id = stem.to_lowercase();
            if !ext.eq_ignore_ascii_case("exe")
                || is_self_app_name(stem)
                || id.contains("uninstall")
                || map.contains_key(&id)
            {
                continue;
            }
            let mut size = std::mem::size_of_val(&value) as u32;
            if unsafe {
                RegGetValueW(
                    key,
                    PCWSTR(name.as_ptr()),
                    PCWSTR::null(),
                    // RegGetValue expands environment variables before the type check.
                    RRF_RT_REG_SZ,
                    None,
                    Some(value.as_mut_ptr().cast()),
                    Some(&mut size),
                )
            }
            .is_err()
            {
                continue;
            }
            let text = String::from_utf16_lossy(&value[..size as usize / 2]);
            let target = Path::new(text.trim_end_matches('\0').trim_matches('"'));
            if target.is_absolute()
                && target
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
                && target.is_file()
            {
                map.insert(
                    id,
                    InstalledApp {
                        name: stem.into(),
                        launch_target: target.to_string_lossy().into_owned(),
                        source: "app-paths".into(),
                    },
                );
            }
        }
        let _ = unsafe { RegCloseKey(key) };
    }
}

pub(super) fn index_store_apps(catalog: &AppCatalog) {
    // Also populate UWP / Microsoft Store AUMIDs in a non-blocking background thread
    let bg = catalog.clone();
    std::thread::Builder::new()
        .name("boruai-uwp-index".into())
        .spawn(move || {
            index_start_apps_uwp(&bg);
        })
        .ok();
}

fn index_start_apps_uwp(catalog: &AppCatalog) {
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-StartApps | ForEach-Object { \"$($_.Name)|$($_.AppID)\" }",
        ])
        .output();
    let Ok(out) = output else { return };
    if !out.status.success() {
        return;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut guard = catalog.apps.write();
    let mut existing: HashMap<String, usize> = guard
        .iter()
        .enumerate()
        .map(|(i, a)| (a.name.to_ascii_lowercase(), i))
        .collect();

    for line in text.lines() {
        let Some((name, app_id)) = line.split_once('|') else {
            continue;
        };
        let name = name.trim();
        let app_id = app_id.trim();
        if name.is_empty() || app_id.is_empty() {
            continue;
        }
        let key = name.to_ascii_lowercase();
        if is_self_app_name(&key) {
            continue;
        }
        let target = format!(r"shell:appsFolder\{}", app_id);
        if !existing.contains_key(&key) {
            existing.insert(key, guard.len());
            guard.push(InstalledApp {
                name: name.to_string(),
                launch_target: target,
                source: "start-apps".to_string(),
            });
        }
    }
    guard.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });
}

pub(super) fn alias(query: &str) -> Option<&'static str> {
    match query {
        "calc" | "calculator" => Some("calc.exe"),
        "notepad" => Some("notepad.exe"),
        "explorer" | "file explorer" | "files" => Some("explorer.exe"),
        "chrome" | "google chrome" => Some("chrome.exe"),
        "edge" | "microsoft edge" => Some("msedge.exe"),
        "settings" | "windows settings" => Some("ms-settings:"),
        "terminal" | "windows terminal" | "wt" => Some("wt.exe"),
        "cmd" | "command prompt" => Some("cmd.exe"),
        "powershell" => Some("powershell.exe"),
        "paint" => Some("mspaint.exe"),
        "vscode" | "vs code" | "visual studio code" => Some("code"),
        _ => None,
    }
}

pub(super) fn open_private(normalized: &str) -> Result<Option<&'static str>> {
    let candidates: &[(&str, &[&str], &str)] = &[
        (
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            &["--incognito", "--new-window"],
            "Chrome Incognito",
        ),
        (
            r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
            &["--incognito", "--new-window"],
            "Chrome Incognito",
        ),
        (
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            &["--inprivate", "--new-window"],
            "Edge InPrivate",
        ),
        (
            r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
            &["--inprivate", "--new-window"],
            "Edge InPrivate",
        ),
        (
            r"C:\Program Files\Mozilla Firefox\firefox.exe",
            &["-private-window"],
            "Firefox Private",
        ),
    ];
    for (exe, flags, label) in candidates {
        if Path::new(exe).exists() {
            let mut cmd = Command::new(exe);
            cmd.args(*flags).arg(normalized);
            cmd.spawn()
                .with_context(|| format!("failed to launch {} for {}", label, normalized))?;
            return Ok(Some(label));
        }
    }
    // Fallback: try `chrome.exe` or `msedge.exe` on PATH
    for (exe, flag, label) in [
        ("chrome.exe", "--incognito", "Chrome Incognito"),
        ("msedge.exe", "--inprivate", "Edge InPrivate"),
    ] {
        if Command::new(exe).args([flag, normalized]).spawn().is_ok() {
            return Ok(Some(label));
        }
    }
    Ok(None)
}

fn scan_start_menu_dir(dir: &Path, depth: usize, out: &mut HashMap<String, InstalledApp>) {
    if depth > 3 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_start_menu_dir(&path, depth + 1, out);
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("url"))
        {
            // Steam desktop shortcuts contain a protocol URL. Only use numeric game IDs.
            let Ok(data) = std::fs::read_to_string(&path) else {
                continue;
            };
            let Some(id) = data.lines().find_map(|line| {
                line.trim()
                    .strip_prefix("URL=steam://rungameid/")?
                    .parse::<u32>()
                    .ok()
            }) else {
                continue;
            };
            let Some(name) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            out.entry(name.to_ascii_lowercase())
                .or_insert_with(|| InstalledApp {
                    name: name.into(),
                    launch_target: format!("steam://rungameid/{id}"),
                    source: "steam".into(),
                });
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
        {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                let lower = stem.to_ascii_lowercase();
                if lower.contains("uninstall")
                    || lower.contains("readme")
                    || lower.contains("help")
                    || is_self_app_name(&lower)
                {
                    continue;
                }
                out.entry(lower).or_insert_with(|| InstalledApp {
                    name: stem.to_string(),
                    launch_target: path.to_string_lossy().to_string(),
                    source: "start-menu".to_string(),
                });
            }
        }
    }
}

pub(super) fn shell_execute(target: &str, args: Option<&str>) -> Result<()> {
    open_with_mode(target, args, SW_SHOWNORMAL)
}

pub(super) fn launch_inactive(target: &str) -> Result<()> {
    open_with_mode(
        target,
        None,
        windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE,
    )
}

fn open_with_mode(
    target: &str,
    args: Option<&str>,
    mode: windows::Win32::UI::WindowsAndMessaging::SHOW_WINDOW_CMD,
) -> Result<()> {
    let op: Vec<u16> = "open\0".encode_utf16().collect();
    let file: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    let params_vec: Option<Vec<u16>> = args
        .filter(|a| !a.trim().is_empty())
        .map(|a| a.encode_utf16().chain(std::iter::once(0)).collect());
    let params_ptr = params_vec
        .as_ref()
        .map(|v| PCWSTR(v.as_ptr()))
        .unwrap_or(PCWSTR::null());

    let res = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(op.as_ptr()),
            PCWSTR(file.as_ptr()),
            params_ptr,
            PCWSTR::null(),
            mode,
        )
    };
    if (res.0 as isize) <= 32 {
        return Err(anyhow!(
            "ShellExecuteW failed for '{}' (code {})",
            target,
            res.0 as isize
        ));
    }
    Ok(())
}
