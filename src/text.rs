//! Port of the parts of Seal's TextUtil.kt that find a link in shared text, plus the `asena://` link
//! the browser extension and the userscript open.

use regex::Regex;
use std::sync::OnceLock;

/// `URL_REGEX_PATTERN` from TextUtil.kt.
const URL_PATTERN: &str = r"(http|https)://[\w\-_]+(\.[\w\-_]+)+([\w\-.,@?^=%&:/~+#]*[\w\-@?^=%&/~+#])?";

fn re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(URL_PATTERN).expect("url pattern"))
}

/// `findURLsFromString`.
pub fn find_urls(input: &str, first_only: bool) -> Vec<String> {
    let mut it = re().find_iter(input).map(|m| m.as_str().to_string());
    if first_only {
        it.next().into_iter().collect()
    } else {
        it.collect()
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
                out.push(b'%');
                i += 1;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The link to download from what Android handed us: `asena://download?url=<encoded link>`, or the first
/// link in shared text or in a VIEW intent's data (`matchUrlFromSharedText`).
pub fn url_from_shared(text: &str) -> Option<String> {
    if let Some(rest) = text.strip_prefix("asena://") {
        let query = rest.split_once('?').map(|(_, q)| q)?;
        let value = query.split('&').find_map(|kv| kv.strip_prefix("url="))?;
        return find_urls(&percent_decode(value), true).into_iter().next();
    }
    find_urls(text, true).into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_first_link_in_shared_text() {
        let t = "Watch this https://youtu.be/dQw4w9WgXcQ?si=abc now, or http://example.com/x";
        assert_eq!(find_urls(t, true), vec!["https://youtu.be/dQw4w9WgXcQ?si=abc"]);
        assert_eq!(find_urls(t, false).len(), 2);
        assert!(find_urls("no link here", true).is_empty());
    }

    #[test]
    fn reads_the_extension_link() {
        let l = "asena://download?url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3DjNQXAC9IVRw";
        assert_eq!(url_from_shared(l).as_deref(), Some("https://www.youtube.com/watch?v=jNQXAC9IVRw"));
        assert_eq!(url_from_shared("https://vimeo.com/123456").as_deref(), Some("https://vimeo.com/123456"));
        assert_eq!(url_from_shared("asena://download"), None);
    }
}
