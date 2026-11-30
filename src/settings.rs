//! Preferences. One static table (`DEFS`) drives the settings pages, the stored defaults and the
//! download arguments, so a page, its default and its effect cannot drift apart.
//! Titles and descriptions are Seal's own.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Header,
    Switch,
    /// Free text edited in a dialog.
    Text,
    /// One of a fixed list.
    Choice(&'static [&'static str]),
    /// Opens another page (the key names it).
    Nav,
    /// Runs something (the key names it).
    Action,
    /// A paragraph of explanation.
    Note,
}

pub struct Def {
    pub page: &'static str,
    pub key: &'static str,
    pub title: &'static str,
    pub desc: &'static str,
    pub kind: Kind,
    pub default: &'static str,
}

const fn d(page: &'static str, key: &'static str, title: &'static str, desc: &'static str, kind: Kind, default: &'static str) -> Def {
    Def { page, key, title, desc, kind, default }
}

pub const VIDEO_FORMATS: &[&str] = &["Not specified (default)", "Prefer compatibility", "Prefer quality"];
pub const VIDEO_QUALITY: &[&str] = &[
    "Best quality", "2160p", "1440p", "1080p", "720p", "480p", "360p", "Lowest quality",
];
pub const AUDIO_CONVERT: &[&str] = &["MP3", "M4A"];
pub const SUB_CONVERT: &[&str] = &["Not specified (default)", "ASS", "SRT", "VTT", "LRC"];
pub const CONCURRENT: &[&str] = &["1", "2", "4", "8", "16", "32"];
pub const DOWNLOAD_TYPE: &[&str] = &["Use previous selection", "Audio", "Video", "Command"];
pub const DARK_THEME: &[&str] = &["Follow system", "On", "Off"];

/// Keys are Seal's own (PreferenceUtil.kt); defaults are its defaults.
pub const DEFS: &[Def] = &[
    // ---- general ----
    d("general", "h_general", "General", "", Kind::Header, ""),
    d("general", "ytdlp_update", "Update yt-dlp", "Click to install the latest yt-dlp version", Kind::Action, ""),
    d("general", "configure", "Configure before download", "Configure preferences before downloading", Kind::Switch, "1"),
    d("general", "thumbnail", "Save thumbnail", "Save video thumbnail as a file", Kind::Switch, "0"),
    d("general", "h_privacy", "Privacy", "", Kind::Header, ""),
    d("general", "disable_preview", "Disable preview", "No display of thumbnails during download", Kind::Switch, "0"),
    d("general", "h_advanced", "Advanced", "", Kind::Header, ""),
    d("general", "playlist", "Download playlist", "Download multiple videos from a playlist", Kind::Switch, "0"),
    d("general", "download_archive", "Download archive", "Record downloaded video IDs in an archive to avoid duplicate downloads", Kind::Switch, "0"),
    d("general", "clear_archive", "Edit download archive", "Clear the record of downloaded video IDs", Kind::Action, ""),
    d("general", "sponsorblock", "SponsorBlock", "Remove or mark segments in videos with SponsorBlock API", Kind::Switch, "0"),
    d("general", "sponsorblock_categories", "SponsorBlock categories", "", Kind::Text, "default"),
    // ---- directory ----
    d("directory", "h_general", "General", "", Kind::Header, ""),
    d("directory", "video_dir", "Video folder", "Tap to set up directory", Kind::Text, ""),
    d("directory", "audio_dir", "Audio folder", "Tap to set up directory", Kind::Text, ""),
    d("directory", "custom_dir", "Custom command directory", "Specify the output directory when using custom commands", Kind::Text, ""),
    d("directory", "sub-directory", "Save to subdirectory", "Save files in folders named as extractor", Kind::Switch, "0"),
    d("directory", "subdirectory_playlist_title", "Playlist title subdirectory", "Save playlist items in a folder named as the playlist", Kind::Switch, "0"),
    d("directory", "h_privacy", "Privacy", "", Kind::Header, ""),
    d("directory", "private_directory", "Private directory", "Store downloads in a hidden directory", Kind::Switch, "0"),
    d("directory", "h_advanced", "Advanced", "", Kind::Header, ""),
    d("directory", "output_template", "Output template", "Specify the template for output file names", Kind::Text, "%(title).200B [%(id)s].%(ext)s"),
    d("directory", "restrict_filenames", "Restrict filenames", "Limit filenames to specific characters to ensure compatibility", Kind::Switch, "0"),
    d("directory", "clear_temp", "Clear temporary files", "Delete all temporary files from the temporary directory", Kind::Action, ""),
    // ---- format ----
    d("format", "h_audio", "Audio", "", Kind::Header, ""),
    d("format", "extract_audio", "Save as audio", "Download and save audio, instead of video", Kind::Switch, "0"),
    d("format", "audio_convert", "Convert audio format", "", Kind::Switch, "0"),
    d("format", "audio_convert_format", "Audio format", "", Kind::Choice(AUDIO_CONVERT), "MP3"),
    d("format", "embed_metadata", "Embed metadata", "Embed metadata and video thumbnail into the audio file", Kind::Switch, "1"),
    d("format", "crop_artwork", "Crop artwork", "Crop embedded image into square", Kind::Switch, "0"),
    d("format", "h_video", "Video", "", Kind::Header, ""),
    d("format", "video_format", "Preferred video format", "", Kind::Choice(VIDEO_FORMATS), "Prefer quality"),
    d("format", "video_quality", "Video quality", "", Kind::Choice(VIDEO_QUALITY), "Best quality"),
    d("format", "embed_thumbnail", "Embed thumbnail", "Embed thumbnails into videos", Kind::Switch, "0"),
    d("format", "merge_to_mkv", "Remux video container", "Remux videos into MKV container for better compatibility", Kind::Switch, "0"),
    d("format", "h_advanced", "Advanced", "", Kind::Header, ""),
    d("format", "subtitle_page", "Subtitle", "Languages, embed subtitles, auto captions", Kind::Nav, ""),
    d("format", "format_sorting", "Format sorting", "Sorting formats with the -S option of yt-dlp", Kind::Switch, "0"),
    d("format", "sorting_fields", "Sorting fields", "", Kind::Text, ""),
    d("format", "format_selection", "Format selection", "Select the format to download before starting the download", Kind::Switch, "1"),
    d("format", "multi_audio_stream", "Merge multiple audio stream", "Allow multiple audio streams to be merged into a single file", Kind::Switch, "0"),
    // ---- subtitle ----
    d("subtitle", "h_subtitle", "Subtitle", "", Kind::Header, ""),
    d("subtitle", "subtitle", "Download subtitles", "", Kind::Switch, "0"),
    d("subtitle", "embed_subtitle", "Embed subtitles", "", Kind::Switch, "0"),
    d("subtitle", "keep_subtitle", "Keep subtitle files", "", Kind::Switch, "0"),
    d("subtitle", "sub_lang", "Subtitle languages", "", Kind::Text, "en.*,.*-orig"),
    d("subtitle", "auto_subtitle", "Automatic captions", "", Kind::Switch, "0"),
    d("subtitle", "translated_subs", "Auto-translated captions", "", Kind::Switch, "0"),
    d("subtitle", "convert_subtitle", "Convert subtitles", "", Kind::Choice(SUB_CONVERT), "Not specified (default)"),
    // ---- network ----
    d("network", "h_general", "General", "", Kind::Header, ""),
    d("network", "rate_limit", "Rate limit", "Limit the maximum download speed", Kind::Switch, "0"),
    d("network", "max_rate", "Maximum rate", "", Kind::Text, "1000"),
    d("network", "h_advanced", "Advanced", "", Kind::Header, ""),
    d("network", "proxy", "Proxy", "Use proxy for internet connections", Kind::Switch, "0"),
    d("network", "proxy_url", "Proxy URL", "", Kind::Text, ""),
    d("network", "concurrent", "Multi-threaded download", "Download more parts of M3U8/MPD videos in parallel", Kind::Choice(CONCURRENT), "8"),
    d("network", "force_ipv4", "Force IPv4", "Make all connections via IPv4", Kind::Switch, "0"),
    d("network", "cookies", "Cookies", "Use Netscape formatted cookies for downloads", Kind::Switch, "0"),
    d("network", "cookies_file", "Cookies file", "Path of a Netscape formatted cookies file", Kind::Text, ""),
    // ---- interaction ----
    d("interaction", "h_before", "Configure before download", "", Kind::Header, ""),
    d("interaction", "download_type_init", "Download type", "", Kind::Choice(DOWNLOAD_TYPE), "Use previous selection"),
    // ---- look and feel ----
    d("look", "h_look", "Look & feel", "", Kind::Header, ""),
    d("look", "dark_theme", "Dark theme", "", Kind::Choice(DARK_THEME), "On"),
    d("look", "language", "Display language", "English", Kind::Note, ""),
    // ---- about ----
    d("about", "h_about", "About", "", Kind::Header, ""),
    d("about", "readme", "README", "Check the GitHub repository and the README", Kind::Action, ""),
    d("about", "release", "Latest release", "Look for changelogs and new versions", Kind::Action, ""),
    d("about", "issue", "GitHub issue", "Submit an issue for bug report or feature request", Kind::Action, ""),
    d("about", "auto_update", "Auto update", "Automatically check for the latest version on GitHub", Kind::Switch, "1"),
    d("about", "check_update", "Check for updates", "", Kind::Action, ""),
    // ---- troubleshooting ----
    d("trouble", "h_trouble", "Troubleshooting", "", Kind::Header, ""),
    d("trouble", "t_note", "", "Encountered an error? Before reporting a new issue, please search the issue tracker. Many problems are fixed by updating yt-dlp.", Kind::Note, ""),
    d("trouble", "ytdlp_update", "Update yt-dlp", "Click to install the latest yt-dlp version", Kind::Action, ""),
    d("trouble", "cookies", "Cookies", "Use Netscape formatted cookies for downloads", Kind::Switch, "0"),
    d("trouble", "restrict_filenames", "Restrict filenames", "Limit filenames to specific characters to ensure compatibility", Kind::Switch, "0"),
];

pub fn def(page: &str, key: &str) -> Option<&'static Def> {
    DEFS.iter().find(|d| d.page == page && d.key == key)
}

pub fn default_of(key: &str) -> &'static str {
    DEFS.iter().find(|d| d.key == key && d.kind != Kind::Header).map(|d| d.default).unwrap_or("")
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Template {
    pub id: u32,
    pub name: String,
    /// One yt-dlp flag (with its value) per line.
    pub template: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Settings {
    pub values: HashMap<String, String>,
    pub templates: Vec<Template>,
    pub use_custom_command: bool,
    pub selected_template: u32,
    pub next_template_id: u32,
}

pub fn default_download_dir(kind: &str) -> String {
    if cfg!(target_os = "android") {
        format!("/storage/emulated/0/Download/Asena/{kind}")
    } else {
        dirs::download_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Asena")
            .join(kind)
            .to_string_lossy()
            .into_owned()
    }
}

impl Settings {
    fn file(data: &Path) -> PathBuf {
        data.join("settings.json")
    }

    pub fn load(data: &Path) -> Self {
        let mut s: Settings = std::fs::read_to_string(Self::file(data))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if s.templates.is_empty() {
            s.templates = vec![
                Template { id: 1, name: "Audio Template Sample".into(), template: "-x\n--no-mtime\n--embed-metadata\n--embed-thumbnail\n--sponsorblock-remove default".into() },
                Template { id: 2, name: "Video Template Sample".into(), template: "--embed-metadata\n--no-mtime\n--remux-video mkv".into() },
            ];
            s.selected_template = 1;
            s.next_template_id = 3;
        }
        s
    }

    pub fn save(&self, data: &Path) {
        let _ = std::fs::create_dir_all(data);
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(Self::file(data), s);
        }
    }

    pub fn get(&self, key: &str) -> String {
        self.values.get(key).cloned().unwrap_or_else(|| default_of(key).to_string())
    }

    /// Index of the stored choice in `list` (Seal stores these as ints).
    pub fn idx(&self, key: &str, list: &[&str]) -> usize {
        let v = self.get(key);
        list.iter().position(|o| *o == v).unwrap_or(0)
    }

    pub fn on(&self, key: &str) -> bool {
        self.get(key) == "1"
    }

    pub fn set(&mut self, key: &str, v: impl Into<String>) {
        self.values.insert(key.to_string(), v.into());
    }

    pub fn toggle(&mut self, key: &str) -> bool {
        let v = !self.on(key);
        self.set(key, if v { "1" } else { "0" });
        v
    }

    /// The folder for `kind` ("video", "audio" or "custom").
    pub fn dir(&self, kind: &str) -> String {
        if kind == "private" {
            return default_download_dir(".private");
        }
        let v = self.get(&format!("{kind}_dir"));
        if v.trim().is_empty() { default_download_dir(kind) } else { v }
    }

    pub fn selected(&self) -> Option<&Template> {
        self.templates.iter().find(|t| t.id == self.selected_template).or(self.templates.first())
    }
}

/// Is `flag` one of the template's lines?
pub fn template_has(template: &str, flag: &str) -> bool {
    template.lines().any(|l| l.trim() == flag)
}

/// Adds the flag if it is missing, removes it if it is present.
pub fn template_toggle(template: &str, flag: &str) -> String {
    if template_has(template, flag) {
        template.lines().filter(|l| l.trim() != flag).collect::<Vec<_>>().join("\n")
    } else if template.trim().is_empty() {
        flag.to_string()
    } else {
        format!("{}\n{}", template.trim_end(), flag)
    }
}

/// The flags a template stands for, split the way a shell would.
pub fn template_args(template: &str) -> Vec<String> {
    template.lines().filter_map(|l| shlex::split(l.trim())).flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_adds_and_removes() {
        let t = template_toggle("--a\n--b", "--c");
        assert_eq!(t, "--a\n--b\n--c");
        assert!(template_has(&t, "--c"));
        assert_eq!(template_toggle(&t, "--b"), "--a\n--c");
        assert_eq!(template_toggle("", "--x"), "--x");
    }

    #[test]
    fn args_are_split_like_a_shell() {
        let a = template_args("-x\n--sub-langs en.*,.*orig\n--ppa \"ffmpeg: -c:v mjpeg\"");
        assert_eq!(a, vec!["-x", "--sub-langs", "en.*,.*orig", "--ppa", "ffmpeg: -c:v mjpeg"]);
    }

    #[test]
    fn defaults_and_toggles() {
        let mut s = Settings::default();
        assert!(s.on("embed_metadata"));
        assert!(!s.on("playlist"));
        assert!(s.toggle("playlist"));
        assert!(s.on("playlist"));
        assert_eq!(s.get("output_template"), "%(title).200B [%(id)s].%(ext)s");
    }

    #[test]
    fn every_key_has_one_default() {
        // The same key on two pages (e.g. cookies) must agree on its default.
        for a in DEFS {
            for b in DEFS {
                if a.key == b.key && a.kind != Kind::Header && b.kind != Kind::Header {
                    assert_eq!(a.default, b.default, "{}", a.key);
                }
            }
        }
    }
}
