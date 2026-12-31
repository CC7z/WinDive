//! Small, local Turkish controls. Keep the user's original wording for the planner.
fn fold(s: &str) -> String {
    s.replace('İ', "i")
        .to_lowercase()
        .replace('ı', "i")
        .replace('ö', "o")
        .replace('ü', "u")
        .replace('ş', "s")
        .replace('ç', "c")
        .replace('ğ', "g")
}

/// Require an exact initial address and return a slice of the original command.
pub fn addressed(raw: &str) -> Option<&str> {
    let mut text = raw.trim();
    for greeting in [true, false] {
        let end = text
            .find(|c: char| !c.is_alphanumeric())
            .unwrap_or(text.len());
        let head = &text[..end];
        let tail = &text[end..];
        if tail.starts_with(['\'', '’', '-']) {
            return None;
        }
        text = tail.trim_start_matches(|c: char| c.is_whitespace() || ",.!?:".contains(c));
        if greeting && head.eq_ignore_ascii_case("hey") {
            continue;
        }
        // Plain "boru" is also the Turkish word for pipe. Accept it only after "hey".
        if head.to_lowercase() == "börü" || (!greeting && head.eq_ignore_ascii_case("boru")) {
            return Some(text);
        }
        break;
    }
    None
}

pub fn is_stop(raw: &str) -> bool {
    let command = addressed(raw)
        .unwrap_or(raw)
        .trim()
        .trim_end_matches(['.', '!', '?', ',']);
    matches!(
        fold(command).as_str(),
        "dur" | "dur dur" | "iptal" | "iptal et" | "vazgectim" | "islemi durdur" | "hemen dur"
    )
}

/// Only speculate on an explicit launch of a known program. Never parse arbitrary
/// executable names, arguments or URLs from a still-changing Turkish transcript.
pub fn launch(raw: &str) -> Option<(&'static str, bool)> {
    let clean = fold(addressed(raw).unwrap_or(raw)).replace(['\'', '’'], "");
    let clean = clean.trim().trim_end_matches(['.', '!', '?']);
    let clean = clean.strip_prefix("lutfen ").unwrap_or(clean);
    let (target, rest) = clean.split_once(" ac")?;
    let more = !rest.is_empty();
    if more
        && !(rest.starts_with(',')
            || ["ve", "sonra", "ardindan"].iter().any(|w| {
                rest.strip_prefix(' ')
                    .and_then(|s| s.strip_prefix(w))
                    .is_some_and(|s| s.is_empty() || s.starts_with(' '))
            }))
    {
        return None;
    }
    let app = match target {
        "capcut" | "capcuti" | "capcutu" | "cap cut" | "cap cuti" => "CapCut",
        "chrome" | "chromeu" | "chromei" | "google chrome" | "google chromeu" => "Google Chrome",
        "whatsapp" | "whatsappi" | "whats app" | "whatsappi uygulamasini" => "WhatsApp",
        "discord" | "discordu" => "Discord",
        "spotify" | "spotifyi" | "spotifyyi" => "Spotify",
        "not defteri" | "not defterini" => "notepad",
        "hesap makinesi" | "hesap makinesini" => "calc",
        "dosya gezgini" | "dosya gezginini" => "explorer",
        _ => return None,
    };
    Some((app, more))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn turkish_controls_are_anchored() {
        assert_eq!(
            launch("Börü, CapCut’ı aç ve son üç fotoğrafı al"),
            Some(("CapCut", true))
        );
        assert_eq!(launch("Hesap makinesini aç!"), Some(("calc", false)));
        assert_eq!(launch("Chrome'u açma"), None);
        assert_eq!(launch("Chrome'u aç dersem bekle"), None);
        assert_eq!(launch("Börü, calc.exe /x aç"), None);
        assert!(is_stop("Börü, İPTAL ET!"));
        assert!(!is_stop("Burada dur yaz"));
        assert_eq!(addressed("Börü'nün anlamı"), None);
        assert_eq!(addressed("boru çapı"), None);
    }
}
