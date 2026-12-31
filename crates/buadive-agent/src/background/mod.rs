//! Independent actions never invoke the foreground executor, OS keyboard, pointer or clipboard.
mod browser;
pub mod focus;
mod media;

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    io::Write,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum WebStep {
    Title,
    Read { selector: String },
    Fill { selector: String, value: String },
    Click { selector: String },
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Step {
    Web { url: String, steps: Vec<WebStep> },
    Calculate { expression: String },
    Note { text: String },
    ReadNotes,
    Capcut { count: usize },
    Csv { cells: Vec<String> },
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    steps: Vec<Step>,
}

fn strip<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    let tail = &s[prefix.len()..];
    (head.to_lowercase() == prefix
        && (tail.is_empty()
            || tail.starts_with(|c: char| c.is_whitespace() || c == ',' || c == ':')))
    .then(|| tail.trim_start_matches(|c: char| c.is_whitespace() || c == ',' || c == ':'))
}

pub fn prefixed(text: &str) -> bool {
    let text = buadive_core::turkish::addressed(text).unwrap_or(text);
    strip(text.trim(), "arka planda").is_some()
}

pub fn calc(expr: &str) -> Result<String> {
    let expr = expr
        .trim()
        .trim_end_matches(['.', '!', '?'])
        .to_lowercase()
        .replace(',', ".");
    let words = expr.split_whitespace().collect::<Vec<_>>();
    let mut form = if let [a, op, b] = words.as_slice() {
        let sym = match *op {
            "artı" => "+",
            "eksi" => "-",
            "çarpı" | "x" | "×" => "*",
            "bölü" | "÷" => "/",
            s => s,
        };
        format!("{a}{sym}{b}")
    } else {
        expr.clone()
    };
    form = form.replace(['x', '×'], "*").replace('÷', "/");
    let (i, op) = form
        .char_indices()
        .skip(1)
        .find(|(_, c)| "+-*/".contains(*c))
        .context("Örnek: hesapla 12 x 3")?;
    let a: f64 = form[..i].trim().parse()?;
    let b: f64 = form[i + 1..].trim().parse()?;
    ensure!(a.is_finite() && b.is_finite(), "Geçersiz sayı");
    let value = match op {
        '+' => a + b,
        '-' => a - b,
        '*' => a * b,
        '/' => a / b,
        _ => unreachable!(),
    };
    ensure!(value.is_finite(), "Sonuç geçersiz");
    Ok(value.to_string())
}

fn step(raw: &str) -> Result<Step> {
    if let Some(n) = strip(raw.trim(), "capcut hazırla") {
        return Ok(Step::Capcut {
            count: n.trim_end_matches('.').parse()?,
        });
    }
    let s = raw.trim();
    if let Some(expression) = strip(s, "hesapla") {
        return Ok(Step::Calculate {
            expression: expression.into(),
        });
    }
    if let Some(text) = strip(s, "not al").or_else(|| strip(s, "notal")) {
        return Ok(Step::Note { text: text.into() });
    }
    if s.trim_end_matches(['.', '!', '?']).to_lowercase() == "notları oku" {
        return Ok(Step::ReadNotes);
    }
    if let Some(row) = strip(s, "tabloya ekle") {
        return Ok(Step::Csv {
            cells: row.split('|').map(|x| x.trim().to_string()).collect(),
        });
    }
    if let Some(url) = strip(s, "başlık") {
        return Ok(Step::Web {
            url: url.into(),
            steps: vec![WebStep::Title],
        });
    }
    if let Some(url) = strip(s, "sayfayı oku") {
        return Ok(Step::Web {
            url: url.into(),
            steps: vec![WebStep::Read {
                selector: "body".into(),
            }],
        });
    }
    if let Some(q) = strip(s, "youtube ara") {
        ensure!(!q.is_empty(), "Arama metni eksik");
        let mut url = reqwest::Url::parse("https://www.youtube.com/results")?;
        url.query_pairs_mut().append_pair("search_query", q);
        return Ok(Step::Web {
            url: url.into(),
            steps: vec![WebStep::Read {
                selector: "ytd-video-renderer #video-title".into(),
            }],
        });
    }
    bail!("Bağımsız modda bu işlem desteklenmiyor. Masaüstüne geçilmedi.")
}

fn valid_name(s: &str) -> Result<String> {
    let name = s.trim().to_lowercase();
    ensure!(
        (1..=48).contains(&name.chars().count())
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || " -_".contains(c)),
        "Geçersiz görev adı"
    );
    Ok(name)
}

impl Plan {
    fn validate(&self) -> Result<()> {
        ensure!((1..=16).contains(&self.steps.len()), "1–16 adım gerekli");
        for s in &self.steps {
            match s {
                Step::Calculate { expression } => {
                    calc(expression)?;
                }
                Step::Note { text } => ensure!(
                    !text.trim().is_empty() && text.len() <= 8192,
                    "Geçersiz not"
                ),
                Step::Csv { cells } => ensure!(
                    (1..=32).contains(&cells.len()) && cells.iter().all(|c| c.len() <= 4096),
                    "Geçersiz satır"
                ),
                Step::Web { url, steps } => {
                    let u = reqwest::Url::parse(url)?;
                    ensure!(
                        matches!(u.scheme(), "http" | "https")
                            && u.username().is_empty()
                            && u.password().is_none(),
                        "Yalnızca kimlik bilgisi içermeyen HTTP(S) adresleri desteklenir"
                    );
                    ensure!(
                        (1..=16).contains(&steps.len()),
                        "1–16 tarayıcı adımı gerekli"
                    );
                    for action in steps {
                        match action {
                            WebStep::Title => {}
                            WebStep::Fill { selector, .. }
                            | WebStep::Click { selector }
                            | WebStep::Read { selector } => {
                                ensure!(
                                    !selector.trim().is_empty() && selector.len() <= 512,
                                    "Geçersiz seçici"
                                )
                            }
                        }
                    }
                }
                Step::Capcut { count } => ensure!((1..=12).contains(count), "1–12 fotoğraf seçin"),
                Step::ReadNotes => {}
            }
        }
        Ok(())
    }
}

fn append(path: &Path, line: &str) -> Result<()> {
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)?;
    f.write_all(format!("{line}\n").as_bytes())?;
    Ok(())
}
fn csv(s: &str) -> String {
    let quote = if s.trim_start().starts_with(['=', '+', '-', '@']) {
        "'"
    } else {
        ""
    };
    format!("\"{quote}{}\"", s.replace('"', "\"\""))
}
pub fn root() -> Result<PathBuf> {
    Ok(buadive_core::paths::local_data_root()
        .context("Kullanıcı dizini yok")?
        .join("Boru")
        .join("background"))
}

pub async fn execute(text: &str, plan_file: Option<&Path>, learn: Option<&str>) -> Result<String> {
    let text = buadive_core::turkish::addressed(text).unwrap_or(text);
    let request = strip(text.trim(), "arka planda").unwrap_or(text.trim());
    let dir = root()?;
    tokio::time::timeout(
        Duration::from_secs(90),
        run(&dir, request, plan_file, learn),
    )
    .await
    .context("Bağımsız görev zaman aşımına uğradı")?
}

async fn run(
    dir: &Path,
    request: &str,
    plan_file: Option<&Path>,
    learn: Option<&str>,
) -> Result<String> {
    let tasks = dir.join("tasks");
    std::fs::create_dir_all(&tasks)?;
    let path_for = |name: &str| -> Result<PathBuf> {
        Ok(tasks.join(format!("task-{}.json", valid_name(name)?)))
    };
    let mut save = learn.map(path_for).transpose()?;
    let mut body = request;
    if let Some(def) = strip(request, "öğren") {
        let (name, command) = def
            .split_once(':')
            .context("Örnek: öğren günlük: notları oku")?;
        ensure!(save.is_none(), "İki kayıt adı verildi");
        save = Some(path_for(name)?);
        body = command;
    }
    if matches!(
        body.trim_end_matches('.').to_lowercase().as_str(),
        "görevler" | "görevleri listele"
    ) {
        ensure!(save.is_none(), "Liste kaydedilemez");
        let mut names = vec![];
        for entry in std::fs::read_dir(tasks)? {
            let name = entry?.file_name();
            if let Some(id) = name
                .to_str()
                .and_then(|s| s.strip_prefix("task-"))
                .and_then(|s| s.strip_suffix(".json"))
            {
                names.push(id.to_owned());
            }
        }
        names.sort();
        return Ok(if names.is_empty() {
            "Kayıtlı görev yok.".into()
        } else {
            names.join("\n")
        });
    }
    let replay = strip(body, "görev")
        .map(|n| path_for(n.trim_end_matches(['.', '!', '?'])))
        .transpose()?;
    let plan: Plan = if let Some(path) = plan_file.or(replay.as_deref()) {
        ensure!(std::fs::metadata(path)?.len() <= 65536, "Plan çok büyük");
        serde_json::from_slice(&std::fs::read(path)?)?
    } else {
        Plan {
            steps: body.split(" >> ").map(step).collect::<Result<_>>()?,
        }
    };
    plan.validate()?;
    let serialized = serde_json::to_vec_pretty(&plan)?;
    ensure!(serialized.len() <= 65536, "Plan çok büyük");
    if let Some(path) = &save {
        ensure!(!path.exists(), "Görev zaten kayıtlı. Başka ad seçin.")
    }
    let mut result = Vec::new();
    let notes = dir.join("notlar.txt");
    for action in plan.steps {
        tokio::task::yield_now().await;
        let previous = result.last().map(String::as_str).unwrap_or_default();
        let out = match action {
            Step::Web { url, steps } => browser::run(&url, &steps).await?,
            Step::Calculate { expression } => calc(&expression)?,
            Step::Note { text } => {
                let text = text.replace("{sonuç}", previous);
                ensure!(text.len() <= 65536, "Not çok uzun");
                append(&notes, &text)?;
                format!("Not kaydedildi · {}", notes.display())
            }
            Step::Capcut { count } => {
                let source = std::env::var_os("BORU_WHATSAPP_IMAGES")
                    .context("BORU_WHATSAPP_IMAGES klasörünü ayarlayın")?;
                media::prepare(dir, Path::new(&source), count).await?
            }
            Step::ReadNotes => {
                ensure!(
                    std::fs::metadata(&notes)?.len() <= 1_048_576,
                    "Notlar 1 MB sınırını aşıyor"
                );
                std::fs::read_to_string(&notes)?
                    .chars()
                    .take(4000)
                    .collect()
            }
            Step::Csv { cells } => {
                let path = dir.join("tablo.csv");
                let line = cells
                    .iter()
                    .map(|s| csv(&s.replace("{sonuç}", previous)))
                    .collect::<Vec<_>>()
                    .join(",");
                ensure!(line.len() <= 65536, "Satır çok uzun");
                append(&path, &line)?;
                format!("Satır eklendi · {}", path.display())
            }
        };
        result.push(out);
    }
    if let Some(path) = save {
        let mut tmp = tempfile::NamedTempFile::new_in(&tasks)?;
        tmp.write_all(&serialized)?;
        tmp.persist_noclobber(path)?;
        result.push("Görev kaydedildi.".into());
    }
    Ok(result.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_command_boundaries_and_calculation() {
        assert!(prefixed("Börü, arka planda hesapla 7 + 5"));
        assert!(!prefixed("arka plandaki pencereyi aç"));
        assert_eq!(calc("12 x 3.").unwrap(), "36");
        assert_eq!(calc("-7 artı 2,5").unwrap(), "-4.5");
        assert!(calc("1/0").is_err());
        assert!(step("sıradan bir uygulamaya tıkla").is_err());
        assert!(valid_name("../escape").is_err());
        assert!(valid_name("C:\\test").is_err());
        assert_eq!(csv("=4+2"), "\"'=4+2\"");
        assert_eq!(csv("a\"b"), "\"a\"\"b\"");
    }

    #[tokio::test]
    async fn save_on_success_only_and_revalidate_every_replay() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let notes = root.join("notlar.txt");
        assert!(
            run(root, "not al test >> hesapla 4/0", None, Some("eksik"))
                .await
                .is_err()
        );
        assert!(!notes.exists());
        assert!(!root.join("tasks/task-eksik.json").exists());
        run(
            root,
            "öğren toplam: hesapla 7 + 5 >> not al {sonuç}",
            None,
            None,
        )
        .await
        .unwrap();
        assert_eq!(run(root, "görevler", None, None).await.unwrap(), "toplam");
        assert!(
            run(root, "not al fazla", None, Some("toplam"))
                .await
                .is_err()
        );
        run(root, "görev toplam.", None, None).await.unwrap();
        assert_eq!(std::fs::read_to_string(&notes).unwrap(), "12\n12\n");
        let task = root.join("tasks/task-toplam.json");
        for bad in [
            r#"{"steps":[{"op":"web","url":"file:///tmp/test","steps":[{"op":"title"}]}]}"#,
            r#"{"steps":[{"op":"hotkey","keys":"enter"}]}"#,
            r#"{"steps":[{"op":"web","url":"https://example.org","steps":[{"op":"eval"}]}]}"#,
        ] {
            std::fs::write(&task, bad).unwrap();
            assert!(run(root, "görev toplam", None, None).await.is_err());
        }
    }

    #[tokio::test]
    async fn media_import_leaves_originals_and_never_overwrites() {
        let source = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        for name in ["a.jpg", "b.PNG", "c.webp", "skip.txt"] {
            std::fs::write(source.path().join(name), name).unwrap();
        }
        assert!(media::prepare(root.path(), source.path(), 4).await.is_err());
        for _ in 0..2 {
            media::prepare(root.path(), source.path(), 3).await.unwrap();
        }
        assert_eq!(std::fs::read_dir(source.path()).unwrap().count(), 4);
        let groups = std::fs::read_dir(root.path().join("CapCut"))
            .unwrap()
            .collect::<Vec<_>>();
        assert_eq!(groups.len(), 2);
        for group in groups {
            assert_eq!(std::fs::read_dir(group.unwrap().path()).unwrap().count(), 3);
        }
    }
}
