use super::gesture::Direction;
use anyhow::{Context, Result, ensure};
use buadive_cursor as input;
use buadive_uia::WindowInfo;
use std::{fs, io::Write, path::Path};

pub fn windows() -> Vec<WindowInfo> {
    buadive_uia::engine::enumerate_visible_windows()
        .into_iter()
        .filter(|w| {
            w.hwnd != 0
                && !w.title.trim().is_empty()
                && !buadive_uia::is_self_window(w)
                && !w.title.contains("Börü · Görsel kontrol")
        })
        .take(80)
        .collect()
}

pub fn window(info: &WindowInfo, direction: Direction) -> Result<String> {
    ensure!(input::confirm_dialog_hwnd() == 0, "Onay bekleniyor");
    ensure!(
        windows().iter().any(|w| w.hwnd == info.hwnd
            && w.process_name == info.process_name
            && w.class_name == info.class_name
            && w.title == info.title),
        "Pencere değişti"
    );
    match direction {
        Direction::Up => input::manage_window_hwnd(info.hwnd, input::WindowAction::Maximize)?,
        Direction::Down => input::manage_window_hwnd(info.hwnd, input::WindowAction::Restore)?,
        Direction::Right | Direction::Left => snap(info.hwnd, direction == Direction::Right)?,
    }
    Ok(match direction {
        Direction::Up => "Pencere büyütüldü",
        Direction::Down => "Pencere geri yüklendi",
        Direction::Left => "Sol yarıya taşındı",
        Direction::Right => "Sağ yarıya taşındı",
    }
    .into())
}

#[cfg(windows)]
fn snap(id: isize, right: bool) -> Result<()> {
    use windows::Win32::{Foundation::HWND, Graphics::Gdi::*, UI::WindowsAndMessaging::*};
    let hwnd = HWND(id as *mut _);
    // Use this window's monitor work area, preserving taskbars and negative origins.
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(monitor, &mut info).ok()?;
        let r = info.rcWork;
        let split = r.left + (r.right - r.left) / 2;
        let (x, width) = if right {
            (split, r.right - split)
        } else {
            (r.left, split - r.left)
        };
        if IsZoomed(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        SetWindowPos(
            hwnd,
            HWND::default(),
            x,
            r.top,
            width,
            r.bottom - r.top,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )?;
    }
    Ok(())
}
#[cfg(not(windows))]
fn snap(_: isize, _: bool) -> Result<()> {
    anyhow::bail!("Yarım ekran Windows gerektirir")
}

fn allowed(name: &str) -> bool {
    let Some((base, ext)) = name.rsplit_once('.') else {
        return false;
    };
    let Some(key) = base.strip_prefix("Boru-") else {
        return false;
    };
    matches!(ext, "jpg" | "png" | "txt")
        && key.len() == 16
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub fn files(dir: &Path) -> Result<Vec<String>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(dir)? {
        let e = entry?;
        let Some(name) = e.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if allowed(&name) && e.file_type()?.is_file() {
            entries.push((e.metadata()?.modified()?, name));
        }
    }
    entries.sort_unstable_by(|a, b| b.cmp(a));
    Ok(entries
        .into_iter()
        .take(100)
        .map(|(_, name)| name)
        .collect())
}
fn collect(dir: &Path, name: &str) -> Result<()> {
    ensure!(allowed(name), "Geçersiz ad");
    let path = dir.join(name);
    let root = dir.canonicalize()?;
    let meta = fs::symlink_metadata(&path)?;
    ensure!(
        meta.is_file()
            && meta.len() <= 128 * 1024 * 1024
            && path.canonicalize()?.parent() == Some(&root),
        "Geçersiz dosya"
    );
    let folder = dir.join("Koleksiyon");
    if !folder.exists() {
        fs::create_dir(&folder)?;
    }
    ensure!(
        fs::symlink_metadata(&folder)?.is_dir() && folder.canonicalize()?.parent() == Some(&root),
        "Geçersiz klasör"
    );
    let target = folder.join(name);
    let mut src = fs::File::open(path)?;
    let mut out =
        fs::File::create_new(&target).context("Zaten kopyalandı veya klasör yazılamıyor")?;
    if let Err(e) = std::io::copy(&mut src, &mut out).and_then(|_| out.flush()) {
        drop(out);
        let _ = fs::remove_file(target);
        return Err(e.into());
    }
    Ok(())
}
pub fn file(
    dir: &Path,
    list: &[String],
    index: &mut usize,
    direction: Direction,
) -> Result<String> {
    ensure!(!list.is_empty() && *index < list.len(), "Gelen kutusu boş");
    match direction {
        Direction::Left => *index = (*index + list.len() - 1) % list.len(),
        Direction::Right => *index = (*index + 1) % list.len(),
        Direction::Up => {
            collect(dir, &list[*index])?;
            return Ok("Koleksiyona kopyalandı".into());
        }
        Direction::Down => {
            *index = 0;
        }
    }
    Ok(format!("Dosya {} / {}", *index + 1, list.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inbox_is_scoped_and_copies_never_replace_existing_files() {
        let root = std::env::temp_dir().join(buadive_core::Uuid::new_v4().to_string());
        fs::create_dir(&root).unwrap();
        let name = "Boru-0123456789abcdef.txt";
        fs::write(root.join(name), "bir").unwrap();
        fs::write(root.join("diğer.txt"), "iki").unwrap();
        assert_eq!(files(&root).unwrap(), vec![name]);
        assert!(collect(&root, "../diğer.txt").is_err());
        collect(&root, name).unwrap();
        fs::write(root.join(name), "üç").unwrap();
        assert!(collect(&root, name).is_err());
        assert_eq!(
            fs::read_to_string(root.join("Koleksiyon").join(name)).unwrap(),
            "bir"
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn symlinks_cannot_redirect_a_copy() {
        let root = std::env::temp_dir().join(buadive_core::Uuid::new_v4().to_string());
        fs::create_dir(&root).unwrap();
        let name = "Boru-abcdefghij123456.png";
        fs::write(root.join(name), "demo").unwrap();
        std::os::unix::fs::symlink(&root, root.join("Koleksiyon")).unwrap();
        assert!(collect(&root, name).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
