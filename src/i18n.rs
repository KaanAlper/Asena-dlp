//! Localization (LanguagesPage.kt / LanguageSettings.kt): Follow system, English and Seal's languages.
//!
//! The texts come from translations/<lang>/LC_MESSAGES/asena-dlp.po (tools/gen-translations.py). Slint bundles
//! those files for the @tr(...) strings of the UI; the same files serve the texts Rust hands to the UI here.

use std::collections::HashMap;
use std::sync::OnceLock;

include!("i18n_langs.rs");

/// The language in use: an explicit choice, or the system's when it has a translation, else English.
pub fn resolve(setting: &str, sys_lang: &str) -> &'static str {
    if let Some((code, _)) = LANGUAGES.iter().find(|(c, _)| *c == setting && *c != "system") {
        return code;
    }
    system_code(sys_lang)
}

/// A locale such as "tr_TR.UTF-8" (desktop), "pt-BR", "zh-Hant-TW" or "in-ID" (Android) to one of ours.
fn system_code(sys: &str) -> &'static str {
    let tag = sys.split(['.', '@']).next().unwrap_or("").replace('_', "-");
    let mut parts = tag.split('-');
    let lang = parts.next().unwrap_or("").to_ascii_lowercase();
    let rest: Vec<String> = parts.map(|p| p.to_string()).collect();
    let has = |p: &str| rest.iter().any(|r| r.eq_ignore_ascii_case(p));
    let lang = match lang.as_str() {
        "in" => "id".to_string(), // Android keeps the old ISO codes
        "iw" => "he".to_string(),
        _ => lang,
    };
    let want = match lang.as_str() {
        "zh" if has("Hant") || has("TW") || has("HK") || has("MO") => "zh_TW".to_string(),
        "zh" => "zh_CN".to_string(),
        "pt" if has("BR") => "pt_BR".to_string(),
        "pt" if has("PT") => "pt_PT".to_string(),
        _ => lang,
    };
    LANGUAGES.iter().find(|(c, _)| *c == want && *c != "system").map(|(c, _)| *c).unwrap_or("en")
}

static CURRENT: std::sync::Mutex<&'static str> = std::sync::Mutex::new("en");

/// Remembers the language the UI shows, for texts made outside a settings lock (toasts, dialogs).
pub fn set_current(lang: &'static str) {
    *CURRENT.lock().unwrap() = lang;
}

pub fn current() -> &'static str {
    *CURRENT.lock().unwrap()
}

/// The name of the chosen language, in that language (Seal's `Locale.toDisplayName`).
pub fn display_name(setting: &str, lang: &str) -> &'static str {
    match LANGUAGES.iter().find(|(c, _)| *c == setting && *c != "system") {
        Some((_, name)) => name,
        None => tr(lang, "Follow system"),
    }
}

fn catalogs() -> &'static HashMap<&'static str, HashMap<String, String>> {
    static C: OnceLock<HashMap<&'static str, HashMap<String, String>>> = OnceLock::new();
    C.get_or_init(|| PO.iter().map(|(code, text)| (*code, parse_po(text))).collect())
}

/// `en` in `lang`, or `en` itself when there is no translation.
pub fn tr<'a>(lang: &str, en: &'a str) -> &'a str {
    match catalogs().get(lang).and_then(|c| c.get(en)) {
        Some(t) => t.as_str(),
        None => en,
    }
}

/// The msgid/msgstr pairs of a .po file, as tools/gen-translations.py writes them.
fn parse_po(text: &str) -> HashMap<String, String> {
    fn unquote(line: &str) -> String {
        let body = line.find('"').and_then(|a| line.rfind('"').map(|b| &line[a + 1..b])).unwrap_or("");
        let mut out = String::new();
        let mut chars = body.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some(o) => out.push(o),
                    None => {}
                }
            } else {
                out.push(c);
            }
        }
        out
    }
    let mut map = HashMap::new();
    let (mut id, mut msg): (Option<String>, Option<String>) = (None, None);
    let mut in_str = false;
    for line in text.lines().chain(std::iter::once("")) {
        if let Some(rest) = line.strip_prefix("msgid ") {
            if let (Some(i), Some(m)) = (id.take(), msg.take()) {
                if !i.is_empty() && !m.is_empty() {
                    map.insert(i, m);
                }
            }
            id = Some(unquote(rest));
            in_str = false;
        } else if let Some(rest) = line.strip_prefix("msgstr ") {
            msg = Some(unquote(rest));
            in_str = true;
        } else if line.starts_with('"') {
            let part = unquote(line);
            match (in_str, &mut id, &mut msg) {
                (true, _, Some(m)) => m.push_str(&part),
                (false, Some(i), _) => i.push_str(&part),
                _ => {}
            }
        } else if line.trim().is_empty() {
            if let (Some(i), Some(m)) = (id.take(), msg.take()) {
                if !i.is_empty() && !m.is_empty() {
                    map.insert(i, m);
                }
            }
            in_str = false;
        }
    }
    map
}

pub fn format_queue_summary(lang: &str, videos: usize, audios: usize) -> String {
    let mut s = String::new();
    if videos > 0 {
        if lang == "tr" {
            s.push_str(&format!("{videos} video"));
        } else {
            s.push_str(&format!("{videos} {}", if videos == 1 { "video" } else { "videos" }));
        }
        if audios > 0 {
            s.push_str(", ");
        }
    }
    if audios > 0 {
        if lang == "tr" {
            s.push_str(&format!("{audios} ses"));
        } else {
            s.push_str(&format!("{audios} {}", if audios == 1 { "audio" } else { "audios" }));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_system_and_explicit_languages() {
        assert_eq!(resolve("tr", "en_US"), "tr");
        assert_eq!(resolve("en", "tr_TR"), "en");
        assert_eq!(resolve("system", "tr_TR.UTF-8"), "tr");
        assert_eq!(resolve("system", "en_US.UTF-8"), "en");
        assert_eq!(resolve("system", "de-DE"), "de");
        assert_eq!(resolve("system", "pt-BR"), "pt_BR");
        assert_eq!(resolve("system", "zh-Hant-TW"), "zh_TW");
        assert_eq!(resolve("system", "zh-Hans-CN"), "zh_CN");
        assert_eq!(resolve("system", "in-ID"), "id");
        assert_eq!(resolve("system", "xx-YY"), "en");
        assert_eq!(resolve("ja", "tr_TR"), "ja");
    }

    #[test]
    fn translates_from_the_po_files_and_preserves_english() {
        assert_eq!(tr("tr", "Settings"), "Ayarlar");
        assert_eq!(tr("tr", "Download directory"), "İndirme dizini");
        assert_eq!(tr("de", "Settings"), "Einstellungen");
        assert_eq!(tr("en", "Settings"), "Settings");
        assert_eq!(tr("de", "No such text anywhere"), "No such text anywhere");
        assert_eq!(display_name("ja", "en"), "日本語");
        assert_eq!(format_queue_summary("tr", 2, 1), "2 video, 1 ses");
        assert_eq!(format_queue_summary("en", 2, 1), "2 videos, 1 audio");
    }

    #[test]
    fn parses_escapes_and_continuation_lines() {
        let po = "msgid \"\"\nmsgstr \"\"\n\"Language: x\\n\"\n\nmsgid \"A \\\"b\\\"\"\nmsgstr \"\"\n\"c\\n\"\n\"d\"\n";
        let m = parse_po(po);
        assert_eq!(m.get("A \"b\"").map(String::as_str), Some("c\nd"));
        assert_eq!(m.len(), 1);
    }
}
