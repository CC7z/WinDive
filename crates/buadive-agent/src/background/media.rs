//! Prepare a new local import folder from explicitly configured, already downloaded images.
//! Do not inspect browser sessions, live chats or unrelated Downloads folders.
use anyhow::{Context, Result, ensure};
use std::path::Path;

pub(super) async fn prepare(root: &Path, source: &Path, count: usize) -> Result<String> {
    ensure!(
        (1..=12).contains(&count) && source.is_absolute(),
        "Geçersiz medya klasörü veya adet"
    );
    let mut files = tokio::fs::read_dir(source)
        .await
        .context("WhatsApp fotoğraf klasörü açılamadı")?;
    let mut choices = Vec::new();
    while let Some(file) = files.next_entry().await? {
        if !file.file_type().await?.is_file() {
            continue;
        }
        let path = file.path();
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp") {
            continue;
        }
        let meta = file.metadata().await?;
        choices.push((meta.modified()?, path, ext, meta.len()));
    }
    ensure!(choices.len() >= count, "İstenen sayıda fotoğraf yok");
    choices.sort_unstable_by(|a, b| b.cmp(a));
    choices.truncate(count);
    let imports = root.join("CapCut");
    tokio::fs::create_dir_all(&imports).await?;
    let tmp = tempfile::Builder::new()
        .prefix("aktarim-")
        .tempdir_in(&imports)?;
    for (i, (_, from, ext, len)) in choices.into_iter().enumerate() {
        ensure!(
            len > 0 && len <= 50 * 1024 * 1024,
            "Fotoğraf boyutu geçersiz"
        );
        let to = tmp.path().join(format!("{:02}.{ext}", i + 1));
        ensure!(
            tokio::fs::copy(from, to).await? == len,
            "Fotoğraf aktarım sırasında değişti"
        );
    }
    Ok(format!(
        "{count} fotoğraf içe aktarmaya hazır · {}",
        tmp.keep().display()
    ))
}
