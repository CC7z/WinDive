//! Local commands and explicit demonstrations for the floating panel.
use super::*;
use std::collections::BTreeMap;
use tokio::task::JoinSet;

#[derive(Default)]
pub struct Preview(JoinSet<Result<browser::Prepared>>);

fn clean(raw: &str) -> &str {
    let text = buadive_core::turkish::addressed(raw).unwrap_or(raw).trim();
    strip(text, "arka planda").unwrap_or(text)
}

impl Preview {
    // Never give the provisional text or URL to a browser. Start a blank profile.
    pub fn start(&mut self, raw: &str) -> Option<String> {
        let body = clean(raw);
        if ["başlık", "sayfayı oku", "youtube ara"]
            .iter()
            .any(|key| strip(body, key).is_some())
        {
            if self.0.is_empty() {
                self.0.spawn(browser::prepare());
            }
            Some("Tarayıcı hazırlanıyor…".into())
        } else {
            *self = Self::default();
            strip(body, "hesapla")
                .and_then(|expr| calc(expr).ok())
                .map(|n| format!("≈ {n}"))
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Memory {
    #[serde(default)]
    profiles: BTreeMap<String, ModelProfile>,
    facts: BTreeMap<String, String>,
    gestures: BTreeMap<String, Vec<(f64, f64)>>,
}

/// Non-secret profile metadata only.
#[derive(Clone, Serialize, Deserialize)]
pub struct ModelProfile {
    pub provider: String,
    pub models: Vec<String>,
}

pub struct Local {
    dir: PathBuf,
    recording: Option<(String, Plan)>,
}

fn shape(points: &[(i32, i32)]) -> Result<Vec<(f64, f64)>> {
    // Equidistant samples remove the user's location, speed and scale.
    let mut path: Vec<(f64, f64, f64)> = vec![];
    let mut length = 0.;
    for &(x, y) in points {
        let (x, y) = (x as f64, y as f64);
        if let Some(&(a, b, _)) = path.last() {
            let d = (x - a).hypot(y - b);
            if d < 3. {
                continue;
            }
            length += d;
        }
        path.push((x, y, length));
    }
    ensure!(length >= 80., "Hareket çok kısa. Tekrar çiz.");
    let mut template = vec![];
    let mut i = 1;
    for k in 0..=24 {
        let target = length * (k as f64 / 24.);
        while i + 1 < path.len() && path[i].2 < target {
            i += 1;
        }
        let (x, y, t) = path[i - 1];
        let (a, b, u) = path[i];
        let r = (target - t) / (u - t);
        template.push((
            (x + (a - x) * r - path[0].0) / length,
            (y + (b - y) * r - path[0].1) / length,
        ));
    }
    Ok(template)
}

impl Local {
    pub fn open() -> Result<Self> {
        Ok(Self {
            dir: root()?,
            recording: None,
        })
    }

    fn memory(&self) -> Result<Memory> {
        let path = self.dir.join("hafiza.json");
        if !path.try_exists()? {
            return Ok(Memory::default());
        }
        ensure!(
            std::fs::metadata(&path)?.len() <= 1_048_576,
            "Hafıza dosyası çok büyük"
        );
        Ok(serde_json::from_slice(&std::fs::read(path)?)?)
    }

    fn save(&self, memory: &Memory) -> Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let bytes = serde_json::to_vec(memory)?;
        ensure!(bytes.len() <= 1_048_576, "Hafıza dolu");
        let mut file = tempfile::NamedTempFile::new_in(&self.dir)?;
        file.write_all(&bytes)?;
        file.persist(self.dir.join("hafiza.json"))?;
        Ok(())
    }

    pub fn settings(&self) -> Result<(BTreeMap<String, String>, BTreeMap<String, ModelProfile>)> {
        let m = self.memory()?;
        Ok((m.facts, m.profiles))
    }

    pub fn change_fact(&self, name: &str, value: Option<&str>) -> Result<()> {
        let mut m = self.memory()?;
        let name = valid_name(&name.replace('İ', "i"))
            .context("Başlık için harf, rakam, boşluk, - veya _ kullan.")?;
        if let Some(value) = value {
            ensure!(
                !value.trim().is_empty() && value.len() <= 4096,
                "Geçersiz değer"
            );
            m.facts.insert(name, value.trim().into());
        } else {
            ensure!(m.facts.remove(&name).is_some(), "Kayıt bulunamadı");
        }
        self.save(&m)
    }

    pub fn change_profile(&self, name: String, profile: Option<ModelProfile>) -> Result<()> {
        let mut m = self.memory()?;
        if let Some(profile) = profile {
            m.profiles.insert(name, profile);
        } else {
            m.profiles.remove(&name);
        }
        self.save(&m)
    }

    fn task(&self, name: &str) -> PathBuf {
        self.dir.join("tasks").join(format!("task-{name}.json"))
    }

    fn match_motion(&self, points: &[(i32, i32)], teach: Option<&str>) -> Result<String> {
        let template = shape(points)?;
        let mut m = self.memory()?;
        if let Some(name) = teach {
            let name = valid_name(name)?;
            ensure!(self.task(&name).is_file(), "Önce bu isimde görev öğret.");
            m.gestures.insert(name.clone(), template);
            self.save(&m)?;
            return Ok(name);
        }
        let mut scores: Vec<_> = m
            .gestures
            .iter()
            .filter(|(_, t)| t.len() == template.len())
            .map(|(n, t)| {
                let error = t
                    .iter()
                    .zip(&template)
                    .map(|((x, y), (a, b))| (x - a).hypot(y - b))
                    .sum::<f64>()
                    / t.len() as f64;
                (error, n)
            })
            .collect();
        scores.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (best, name) = scores.first().context("Kayıtlı hareket yok")?;
        ensure!(
            *best < 0.085 && scores.get(1).is_none_or(|s| s.0 - best > 0.04),
            "Hareket belirsiz, görev çalıştırılmadı."
        );
        valid_name(name)
    }

    /// None means a question outside the local vocabulary. Local errors never route to a provider.
    pub async fn handle(&mut self, raw: &str, mut preview: Preview) -> Result<Option<String>> {
        let s = clean(raw);
        let key = s.trim_end_matches(['.', '?', '!']).trim();
        let lower = key.replace('İ', "i").to_lowercase();
        let param = |prefix: &str| strip(key, prefix);
        let answer = if let Some(name) = param("hatırlat")
            .or_else(|| param("hatırla"))
            .or_else(|| param("unut"))
        {
            let mut m = self.memory()?;
            if param("unut").is_some() {
                ensure!(
                    m.facts.remove(&valid_name(name)?).is_some(),
                    "Kayıt bulunamadı"
                );
                self.save(&m)?;
                "Unuttum.".into()
            } else if param("hatırla").is_some() {
                let (n, v) = name
                    .split_once(':')
                    .or_else(|| name.split_once(' '))
                    .context("Örnek · hatırla adım: Deniz")?;
                ensure!(!v.trim().is_empty() && v.len() <= 4096, "Geçersiz değer");
                m.facts.insert(valid_name(n)?, v.trim().into());
                self.save(&m)?;
                "Hatırlayacağım.".into()
            } else {
                m.facts
                    .remove(&valid_name(name)?)
                    .context("Kayıt bulunamadı")?
            }
        } else if lower == "hafıza" {
            let keys = self.memory()?.facts.into_keys().collect::<Vec<_>>();
            if keys.is_empty() {
                "Hafıza boş.".into()
            } else {
                keys.join(", ")
            }
        } else if let Some(name) = param("kayda başla") {
            let name = valid_name(name)?;
            ensure!(
                self.recording.is_none() && !self.task(&name).exists(),
                "Kayıt açık veya bu isim kullanımda"
            );
            self.recording = Some((name, Plan { steps: vec![] }));
            "Kayıt başladı. Komutları ver, ardından kaydı bitir de.".into()
        } else if lower == "kaydı iptal et" {
            self.recording = None;
            "Kayıt silindi.".into()
        } else if lower == "kaydı bitir" {
            let (name, plan) = self.recording.as_ref().context("Açık kayıt yok")?;
            plan.validate()?;
            let data = serde_json::to_vec(plan)?;
            ensure!(data.len() <= 65536, "Görev çok büyük");
            let tasks = self.dir.join("tasks");
            std::fs::create_dir_all(&tasks)?;
            let mut file = tempfile::NamedTempFile::new_in(tasks)?;
            file.write_all(&data)?;
            file.persist_noclobber(self.task(name))?;
            let reply = format!("Öğrendim · görev {name}");
            self.recording = None;
            reply
        } else if lower == "hareket" || param("hareket öğren").is_some() {
            let teach = param("hareket öğren");
            let mut points = vec![];
            let mut tick = tokio::time::interval(Duration::from_millis(20));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            for _ in 0..100 {
                tick.tick().await;
                if let Some(p) = buadive_cursor::cursor_pos() {
                    points.push(p);
                }
            }
            let name = self.match_motion(&points, teach)?;
            if teach.is_some() {
                format!("Hareket öğrenildi · {name}")
            } else {
                run(&self.dir, &format!("görev {name}"), None, None).await?
            }
        } else if ["görev", "öğren", "görevler", "görevleri listele"]
            .iter()
            .any(|p| param(p).is_some())
        {
            run(&self.dir, s, None, None).await?
        } else {
            let pieces = s.split(" >> ").collect::<Vec<_>>();
            if ![
                "hesapla",
                "not al",
                "notal",
                "notları oku",
                "tabloya ekle",
                "başlık",
                "sayfayı oku",
                "youtube ara",
                "capcut hazırla",
            ]
            .iter()
            .any(|p| param(p).is_some())
            {
                ensure!(
                    self.recording.is_none() && !prefixed(raw),
                    "Kayıt için desteklenen yerel bir komut gerekli"
                );
                return Ok(None);
            }
            let plan = Plan {
                steps: pieces.iter().map(|p| step(p)).collect::<Result<_>>()?,
            };
            if let Some((_, rec)) = &self.recording {
                ensure!(
                    rec.steps.len() + plan.steps.len() <= 16,
                    "Kayıt dolu. Kaydı bitir."
                );
            }
            let result = match &plan.steps[..] {
                [Step::Calculate { expression }] => calc(expression)?,
                [Step::Web { url, steps }] if !preview.0.is_empty() => {
                    plan.validate()?;
                    let prepared = preview
                        .0
                        .join_next()
                        .await
                        .context("Hazırlık kesildi")???;
                    browser::run_prepared(prepared, url, steps).await?
                }
                _ => run(&self.dir, s, None, None).await?,
            };
            if let Some((_, rec)) = &mut self.recording {
                rec.steps.extend(plan.steps);
                format!("{result}\nKayıt · {} adım", rec.steps.len())
            } else {
                result
            }
        };
        Ok(Some(answer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn settings_share_memory_with_voice_commands() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let open = || Local {
            dir: dir.path().into(),
            recording: None,
        };
        let mut local = open();
        local.change_fact("İsim", Some("Deniz"))?;
        local.change_profile(
            "Ev".into(),
            Some(ModelProfile {
                provider: "GEMINI".into(),
                models: vec!["a".into(), "b".into()],
            }),
        )?;
        assert_eq!(
            open()
                .handle("hatırlat isim", Preview::default())
                .await?
                .as_deref(),
            Some("Deniz")
        );
        local
            .handle("hatırla isim: Can", Preview::default())
            .await?;
        let (facts, profiles) = open().settings()?;
        assert_eq!(facts["isim"], "Can");
        assert_eq!(profiles["Ev"].models, ["a", "b"]);
        local.change_fact("isim", None)?;
        assert!(open().settings()?.0.is_empty());
        assert!(local.change_fact("isim", Some(" ")).is_err());
        Ok(())
    }

    #[tokio::test]
    async fn record_only_successful_steps_and_restore_after_restart() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let open = || Local {
            dir: tmp.path().to_owned(),
            recording: None,
        };
        let mut local = open();
        let mut preview = Preview::default();
        assert_eq!(preview.start("Börü hesapla 3 x 4").as_deref(), Some("≈ 12"));
        assert_eq!(preview.start("not al gizli"), None);
        assert!(tmp.path().read_dir()?.next().is_none());
        for line in [
            "Börü, hatırla adım Deniz",
            "kayda başla sabah",
            "not al selam",
        ] {
            local.handle(line, Preview::default()).await?;
        }
        assert!(
            local
                .handle("hesapla 1/0", Preview::default())
                .await
                .is_err()
        );
        local.handle("kaydı bitir", Preview::default()).await?;
        let mut again = open();
        assert_eq!(
            again
                .handle("hatırlat adım", Preview::default())
                .await?
                .as_deref(),
            Some("Deniz")
        );
        again.handle("görev sabah", Preview::default()).await?;
        assert_eq!(
            std::fs::read_to_string(tmp.path().join("notlar.txt"))?,
            "selam\nselam\n"
        );
        again.handle("unut adım", Preview::default()).await?;
        assert!(
            open()
                .handle("hatırlat adım", Preview::default())
                .await
                .is_err()
        );
        assert!(
            open()
                .handle("kayda başla ../a", Preview::default())
                .await
                .is_err()
        );
        Ok(())
    }

    #[tokio::test]
    async fn gestures_ignore_speed_and_position_and_reject_ambiguity() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut local = Local {
            dir: tmp.path().into(),
            recording: None,
        };
        let line = [(0, 0), (0, 80), (80, 80)];
        let scaled = [(-500, 12), (-500, 18), (-500, 212), (-300, 212)];
        for name in ["bir", "iki"] {
            assert!(local.match_motion(&line, Some(name)).is_err());
            local
                .handle(&format!("öğren {name}: hesapla 6 x 7"), Preview::default())
                .await?;
            local.match_motion(&line, Some(name))?;
            if name == "bir" {
                assert_eq!(local.match_motion(&scaled, None)?, "bir");
                assert!(local.match_motion(&[(0, 0), (200, 0)], None).is_err());
                assert!(local.match_motion(&[(0, 0), (1, 3)], None).is_err());
            }
        }
        assert!(local.match_motion(&scaled, None).is_err());
        Ok(())
    }
}
