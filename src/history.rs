//! Port of Seal's download history (`DownloadedVideoInfo`, `DatabaseUtil`, and the filtering of
//! `VideoListPage` / `VideoListViewModel`): every finished download is recorded, listed newest first,
//! can be searched and filtered, exported and imported.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: i32,
    pub title: String,
    pub author: String,
    pub url: String,
    pub thumbnail: String,
    pub path: String,
    pub extractor: String,
}

fn re_filter() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(mp3|aac|opus|m4a)$").unwrap())
}

fn re_item() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\.(mp3|aac|opus|m4a|flac|wav)").unwrap())
}

/// `filterByType`'s test (FileUtil's AUDIO_REGEX).
pub fn is_audio(path: &str) -> bool {
    re_filter().is_match(path)
}

/// The wider test `MediaListItem` uses to pick a square cover.
pub fn is_audio_cover(path: &str) -> bool {
    re_item().is_match(path)
}

/// `Long.toFileSizeText()`: 0 means the file is gone.
pub fn file_size_text(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 { format!("{bytes} B") } else { format!("{v:.2} {}", UNITS[u]) }
}

#[derive(Clone, Debug, Default)]
pub struct Filter {
    pub searching: bool,
    pub search: String,
    pub audio: bool,
    pub video: bool,
    /// Index into the extractor set, -1 for none.
    pub extractor: i32,
}

#[derive(Default)]
pub struct History {
    pub items: Vec<Entry>,
}

impl History {
    fn file(data: &Path) -> PathBuf {
        data.join("history.json")
    }

    pub fn load(data: &Path) -> Self {
        let items = std::fs::read_to_string(Self::file(data))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Self { items }
    }

    pub fn save(&self, data: &Path) {
        let _ = std::fs::create_dir_all(data);
        if let Ok(s) = serde_json::to_string(&self.items) {
            let _ = std::fs::write(Self::file(data), s);
        }
    }

    fn next_id(&self) -> i32 {
        self.items.iter().map(|e| e.id).max().unwrap_or(0) + 1
    }

    pub fn add(&mut self, mut e: Entry) {
        e.id = self.next_id();
        self.items.push(e);
    }

    /// `deleteInfoList`: drop the records, and the files too when asked.
    pub fn remove(&mut self, ids: &[i32], delete_files: bool) {
        if delete_files {
            for e in self.items.iter().filter(|e| ids.contains(&e.id)) {
                let _ = std::fs::remove_file(&e.path);
            }
        }
        self.items.retain(|e| !ids.contains(&e.id));
    }

    /// `videoListFlow`: newest first, videos before audio files.
    pub fn sorted(&self) -> Vec<&Entry> {
        let mut v: Vec<&Entry> = self.items.iter().rev().collect();
        v.sort_by_key(|e| is_audio(&e.path)); // stable, false (video) first
        v
    }

    /// The set of extractors in the (searched) list, in first-seen order.
    pub fn extractors(&self, f: &Filter) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for e in self.searched(f) {
            if !out.contains(&e.extractor) {
                out.push(e.extractor.clone());
            }
        }
        out
    }

    /// `searchedVideoListFlow`.
    pub fn searched(&self, f: &Filter) -> Vec<&Entry> {
        self.sorted()
            .into_iter()
            .filter(|e| {
                if !f.searching || f.search.trim().is_empty() {
                    return true;
                }
                let t = f.search.to_lowercase();
                e.title.to_lowercase().contains(&t)
                    || e.author.to_lowercase().contains(&t)
                    || e.extractor.to_lowercase().contains(&t)
                    || e.path.to_lowercase().contains(&t)
            })
            .collect()
    }

    /// `filterSort`: type filter, then extractor filter.
    pub fn visible(&self, f: &Filter) -> Vec<&Entry> {
        let set = self.extractors(f);
        self.searched(f)
            .into_iter()
            .filter(|e| {
                let by_type = if !(f.video || f.audio) {
                    true
                } else if f.audio {
                    is_audio(&e.path)
                } else {
                    !is_audio(&e.path)
                };
                let by_ex = f.extractor < 0 || set.get(f.extractor as usize).map(|x| *x == e.extractor).unwrap_or(true);
                by_type && by_ex
            })
            .collect()
    }

    /// The export text (Seal's backup holds the list as JSON).
    pub fn export(entries: &[&Entry]) -> String {
        serde_json::to_string(entries).unwrap_or_default()
    }

    /// `importBackup`: returns how many records were added (existing ones, by url and path, are skipped).
    pub fn import(&mut self, text: &str) -> usize {
        let Ok(list) = serde_json::from_str::<Vec<Entry>>(text) else { return 0 };
        let mut n = 0;
        for e in list {
            if !self.items.iter().any(|x| x.url == e.url && x.path == e.path) {
                self.add(e);
                n += 1;
            }
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(title: &str, path: &str, ex: &str) -> Entry {
        Entry { id: 0, title: title.into(), author: "a".into(), url: format!("u{title}"), thumbnail: String::new(), path: path.into(), extractor: ex.into() }
    }

    fn sample() -> History {
        let mut h = History::default();
        h.add(e("one", "/d/one.mp4", "Youtube"));
        h.add(e("two", "/d/two.mp3", "Youtube"));
        h.add(e("three", "/d/three.mkv", "Vimeo"));
        h
    }

    #[test]
    fn newest_first_and_video_before_audio() {
        let h = sample();
        let t: Vec<&str> = h.sorted().iter().map(|e| e.title.as_str()).collect();
        assert_eq!(t, vec!["three", "one", "two"]);
    }

    #[test]
    fn type_and_extractor_filters() {
        let h = sample();
        let mut f = Filter { extractor: -1, ..Default::default() };
        assert_eq!(h.visible(&f).len(), 3);
        f.audio = true;
        assert_eq!(h.visible(&f).iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), vec!["two"]);
        f.audio = false;
        f.video = true;
        assert_eq!(h.visible(&f).len(), 2);
        f.video = false;
        assert_eq!(h.extractors(&f), vec!["Vimeo", "Youtube"]);
        f.extractor = 0; // Vimeo
        assert_eq!(h.visible(&f).len(), 1);
    }

    #[test]
    fn search_looks_at_title_author_extractor_and_path() {
        let h = sample();
        let mut f = Filter { extractor: -1, searching: true, search: "VIMEO".into(), ..Default::default() };
        assert_eq!(h.visible(&f).len(), 1);
        f.search = "two.mp3".into();
        assert_eq!(h.visible(&f).len(), 1);
        f.search = "".into();
        assert_eq!(h.visible(&f).len(), 3);
    }

    #[test]
    fn remove_and_import_round_trip() {
        let mut h = sample();
        let text = History::export(&h.sorted());
        let ids: Vec<i32> = h.items.iter().map(|e| e.id).collect();
        h.remove(&ids[..1], false);
        assert_eq!(h.items.len(), 2);
        assert_eq!(h.import(&text), 1); // only the removed one is new
        assert_eq!(h.items.len(), 3);
        assert_eq!(h.import("not json"), 0);
    }

    #[test]
    fn sizes_read_like_seal() {
        assert_eq!(file_size_text(0), "0 B");
        assert_eq!(file_size_text(1536), "1.50 KB");
        assert!(is_audio("/x/a.m4a") && !is_audio("/x/a.mp4"));
        assert!(is_audio_cover("/x/a.flac"));
    }
}
