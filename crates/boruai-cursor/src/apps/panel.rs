//! Final utterances only. Never send a transcript, path or argument to ShellExecute.
#[cfg(windows)]
use super::AppCatalog;
use super::{InstalledApp, is_self_app_name};
use anyhow::{Result, anyhow, ensure};
use std::path::Path;

fn normalize(s: &str) -> String {
    s.replace('İ', "i")
        .to_lowercase()
        .replace('ı', "i")
        .replace('ç', "c")
        .replace('ş', "s")
        .replace('ğ', "g")
        .replace('ü', "u")
        .replace('ö', "o")
        .replace('’', "'")
}

fn requests(text: &str) -> Option<Vec<String>> {
    let raw = boruai_core::turkish::addressed(text).unwrap_or(text);
    let s = normalize(raw)
        .replace(',', " ve ")
        .replace(" ve  ve ", " ve ");
    let words = s
        .trim_end_matches(|c: char| c.is_whitespace() || ".!?".contains(c))
        .split_whitespace()
        .collect::<Vec<_>>();
    let mut w = &words[..];
    while let Some("lutfen" | "bana" | "benim" | "icin" | "once" | "simdi") = w.first().copied() {
        w = &w[1..]
    }
    if w.starts_with(&["arka", "planda"]) {
        w = &w[2..]
    }
    while let Some("lutfen" | "misin" | "misiniz" | "musun" | "musunuz") = w.last().copied() {
        w = &w[..w.len() - 1]
    }
    let verbs = [
        "ac",
        "baslat",
        "calistir",
        "acar",
        "baslatir",
        "calistirir",
        "acabilir",
        "baslatabilir",
        "calistirabilir",
        "acsana",
        "acin",
        "baslatin",
    ];
    if w.iter().any(|v| {
        matches!(
            *v,
            "acma"
                | "baslatma"
                | "calistirma"
                | "acmayin"
                | "acmadan"
                | "degil"
                | "dersem"
                | "yapma"
        )
    }) {
        return None;
    }
    if verbs.contains(w.last()?) {
        w = &w[..w.len() - 1]
    } else if verbs.contains(w.first()?) {
        w = &w[1..]
    } else {
        return None;
    }
    let mut names = Vec::new();
    let mut name = Vec::new();
    for word in w.iter().copied().chain(["ve"]) {
        if matches!(
            word,
            "ve" | "ile"
                | "da"
                | "de"
                | "daha"
                | "ardindan"
                | "sonra"
                | "acip"
                | "baslatip"
                | "calistirip"
                | "ac"
                | "baslat"
                | "calistir"
                | "uzerinden"
        ) {
            if !name.is_empty() {
                names.push(name.join(" "));
                name.clear()
            }
        } else if matches!(
            word,
            "steam'den" | "steamden" | "steam'de" | "steamde" | "steam'dan" | "steamdan"
        ) {
            names.push("steam".into())
        } else {
            name.push(word)
        }
    }
    Some(names)
}

fn compact(s: &str) -> String {
    normalize(s)
        .chars()
        .filter(|c| c.is_alphanumeric() || "+#".contains(*c))
        .collect()
}

fn resolve(apps: &[InstalledApp], raw: &str) -> Result<(String, String)> {
    ensure!(
        raw.chars()
            .all(|c| c.is_alphanumeric() || " '-_+#".contains(c)),
        "Yalnızca uygulama adı söyle."
    );
    let raw = raw
        .strip_suffix(" uygulamasini")
        .or_else(|| raw.strip_suffix(" oyununu"))
        .unwrap_or(raw);
    let raw = raw
        .rsplit_once('\'')
        .filter(|(_, s)| matches!(*s, "i" | "u" | "yi" | "yu" | "ni" | "nu"))
        .map_or(raw, |(n, _)| n);
    let q = compact(raw);
    ensure!(
        !q.is_empty() && !is_self_app_name(raw),
        "Geçersiz uygulama adı."
    );
    let alias = match q.as_str() {
        "notdefteri" | "notdefterini" | "notepad" => "notepad",
        "hesapmakinesi" | "hesapmakinesini" | "calc" => "calc",
        "dosyagezgini" | "dosyagezginini" | "explorer" => "explorer",
        "chrome" | "chromeu" | "chromei" => "googlechrome",
        "edge" => "microsoftedge",
        "wp" => "whatsapp",
        "stim" => "steam",
        "vscode" => "visualstudiocode",
        _ => &q,
    };
    if matches!(alias, "calc" | "notepad" | "explorer") {
        return Ok((alias.into(), format!("{alias}.exe")));
    }
    for exact in [true, false] {
        let mut matches = apps.iter().filter(|app| {
            let id = compact(&app.name);
            if exact {
                id == alias
            } else {
                alias
                    .strip_prefix(&id)
                    .is_some_and(|s| matches!(s, "i" | "u" | "yi" | "yu" | "ni" | "nu"))
            }
        });
        if let Some(app) = matches.next() {
            ensure!(
                matches.next().is_none(),
                "Birden fazla eşleşme var. Tam adı söyle."
            );
            return Ok((app.name.clone(), app.launch_target.clone()));
        }
    }
    Err(anyhow!(
        "{raw} bulunamadı. Başlat menüsündeki veya Steam'deki tam adı kontrol et."
    ))
}

#[cfg(windows)]
impl AppCatalog {
    pub fn panel_launch_request(text: &str) -> bool {
        requests(text).is_some()
    }

    #[cfg(windows)]
    pub fn launch_inactive(&self, text: &str) -> Result<String> {
        let names =
            requests(text).ok_or_else(|| anyhow!("Uygulama adını ve aç komutunu söyle."))?;
        ensure!(
            (1..=8).contains(&names.len()),
            "Bir ile sekiz uygulama adı söyle."
        );
        let mut sent = Vec::new();
        let mut results = Vec::new();
        for raw in names {
            match resolve(&self.apps.read(), &raw) {
                Ok((name, target)) if !sent.contains(&target) => {
                    let msg = match super::platform::launch_inactive(&target) {
                        Ok(()) => format!("{name} için açma isteği gönderildi."),
                        Err(e) => format!("{name} başlatılamadı. {e}"),
                    };
                    sent.push(target);
                    results.push(msg);
                }
                Ok(_) => {}
                Err(e) => results.push(e.to_string()),
            }
        }
        Ok(results.join("\n"))
    }
}

fn field<'a>(data: &'a str, key: &str) -> Option<&'a str> {
    data.lines().find_map(|line| {
        let mut parts = line.split('"');
        parts.next()?;
        (parts.next()? == key).then_some(())?;
        parts.next()?;
        parts.next()
    })
}

pub(super) fn steam_games(root: &Path) -> Vec<InstalledApp> {
    let mut games = vec![];
    let dir = root.join("steamapps");
    let mut dirs = vec![dir.clone()];
    if let Ok(vdf) = std::fs::read_to_string(dir.join("libraryfolders.vdf")) {
        for line in vdf.lines() {
            if let Some(path) = field(line, "path") {
                let folder = std::path::PathBuf::from(path.replace(r"\\", r"\")).join("steamapps");
                if folder.is_absolute() && !dirs.contains(&folder) {
                    dirs.push(folder)
                }
            }
        }
    }
    for dir in dirs {
        let Ok(files) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in files.flatten() {
            let file = entry.file_name();
            let Some(id) = file
                .to_str()
                .and_then(|s| s.strip_prefix("appmanifest_"))
                .and_then(|s| s.strip_suffix(".acf"))
                .and_then(|s| s.parse::<u32>().ok())
            else {
                continue;
            };
            let Ok(content) = std::fs::read_to_string(entry.path()) else {
                continue;
            };
            if let Some(name) = field(&content, "name") {
                games.push(InstalledApp {
                    name: name.into(),
                    source: "steam".into(),
                    launch_target: format!("steam://rungameid/{id}"),
                });
            }
        }
    }
    games
}

#[test]
fn panel_commands() {
    for text in [
        "Börü, Steam’i ve ROBRUN’u aç!",
        "Steam'i açıp ROBRUN'u başlat",
        "Steam üzerinden ROBRUN'u açar mısın?",
        "Steam'den ROBRUN'u çalıştır",
    ] {
        let names = requests(text).unwrap();
        assert_eq!(names.len(), 2);
        for (name, expected) in names.iter().zip(["Steam", "ROBRUN"]) {
            let apps = [InstalledApp {
                name: expected.into(),
                source: "test".into(),
                launch_target: "fake".into(),
            }];
            assert_eq!(resolve(&apps, name).unwrap().0, expected);
        }
    }
    for text in [
        "Steam'i açma",
        "Steam'i aç dersem bekle",
        "Steam nasıl açılır?",
    ] {
        assert!(requests(text).is_none())
    }
    assert!(resolve(&[], r"calc.exe /x").is_err());
    assert!(resolve(&[], "not defterini").is_ok());
}
