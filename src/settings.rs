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
    /// Seal's PreferenceSwitchWithDivider: a switch, and a tap on the rest of the row opens a dialog.
    SwitchDialog,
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

/// Seal: FORMAT_COMPATIBILITY ("Legacy") and FORMAT_QUALITY ("Quality").
pub const VIDEO_FORMATS: &[&str] = &["Legacy", "Quality"];
pub const VIDEO_QUALITY: &[&str] = &[
    "Best quality", "2160p", "1440p", "1080p", "720p", "480p", "360p", "Lowest quality",
];
pub const AUDIO_CONVERT: &[&str] = &["MP3", "M4A"];
/// Seal: NOT_CONVERT, CONVERT_ASS=1, CONVERT_LRC=2, CONVERT_SRT=3, CONVERT_VTT=4 (`convert_to` strings).
pub const SUB_CONVERT: &[&str] = &["Unconverted", "Convert to ass", "Convert to lrc", "Convert to srt", "Convert to vtt"];
pub const CONCURRENT: &[&str] = &["1", "8", "16", "24"];
/// Seal: USE_PREVIOUS_SELECTION or NONE (InteractionPreferencePage.kt).
pub const DOWNLOAD_TYPE: &[&str] = &["Use previous selection", "None"];
pub const DARK_THEME: &[&str] = &["Follow system", "On", "Off"];
pub const UPDATE_CHANNEL: &[&str] = &["Stable", "Pre-release"];

/// Keys are Seal's own (PreferenceUtil.kt); titles, descriptions, order and defaults follow its pages.
pub const DEFS: &[Def] = &[
    // ---- General (GeneralDownloadPreferences.kt) ----
    d("general", "ytdlp_update", "Update yt-dlp", "", Kind::Action, ""),
    d("general", "notification", "Download notification", "Notify of downloaded files and progress", Kind::Switch, "1"),
    d("general", "configure", "Configure before download", "Configure preferences before downloading", Kind::Switch, "1"),
    d("general", "thumbnail", "Save thumbnail", "Save video thumbnail as a file", Kind::Switch, "0"),
    d("general", "debug", "Detailed output", "Print detailed messages when downloading", Kind::Switch, "0"),
    d("general", "h_privacy", "Privacy", "", Kind::Header, ""),
    d("general", "private_mode", "Incognito", "Disable download history", Kind::Switch, "0"),
    d("general", "disable_preview", "Disable preview", "No display of thumbnails during download", Kind::Switch, "0"),
    d("general", "h_advanced", "Advanced", "", Kind::Header, ""),
    d("general", "playlist", "Download playlist", "Download multiple videos from a playlist", Kind::Switch, "0"),
    d("general", "download_archive", "Download archive", "Record downloaded video IDs in an archive to avoid duplicate downloads", Kind::SwitchDialog, "0"),
    d("general", "sponsorblock", "SponsorBlock", "Remove or mark segments in videos with SponsorBlock API", Kind::SwitchDialog, "0"),
    // ---- Download directory (DownloadDirectoryPreferences.kt) ----
    d("directory", "h_general", "General", "", Kind::Header, ""),
    d("directory", "video_dir", "Video folder", "", Kind::Text, ""),
    d("directory", "audio_dir", "Audio folder", "", Kind::Text, ""),
    d("directory", "custom_dir", "Custom command directory", "", Kind::Text, ""),
    d("directory", "subdirectory", "Save to subdirectory", "Save files in folders named as respective fields", Kind::Nav, ""),
    d("directory", "h_privacy", "Privacy", "", Kind::Header, ""),
    d("directory", "private_directory", "Private directory", "Store downloads in a hidden directory", Kind::Switch, "0"),
    d("directory", "h_advanced", "Advanced", "", Kind::Header, ""),
    d("directory", "output_template", "Output template", "Specify the template for output file names", Kind::Text, "%(title).200B [%(id)s].%(ext)s"),
    d("directory", "restrict_filenames", "Restrict filenames", "Limit filenames to specific characters to ensure compatibility", Kind::Switch, "0"),
    d("directory", "clear_temp", "Clear temporary files", "Delete all temporary files from the temporary directory", Kind::Action, ""),
    // ---- subdirectory dialog ----
    d("subdirectory", "h_sub", "Save to subdirectory", "", Kind::Header, ""),
    d("subdirectory", "sub-directory", "Extractor", "Save files in a folder named as the site", Kind::Switch, "0"),
    d("subdirectory", "subdirectory_playlist_title", "Playlist title", "Save playlist items in a folder named as the playlist", Kind::Switch, "0"),
    // ---- Format (DownloadFormatPreferences.kt) ----
    d("format", "h_audio", "Audio", "", Kind::Header, ""),
    d("format", "extract_audio", "Save as audio", "Download and save audio, instead of video", Kind::Switch, "0"),
    d("format", "audio_convert", "Convert audio format", "", Kind::SwitchDialog, "0"),
    d("format", "embed_metadata", "Embed metadata", "Embed metadata and video thumbnail into the audio file", Kind::Switch, "1"),
    d("format", "crop_artwork", "Crop artwork", "Crop embedded image into square", Kind::Switch, "0"),
    d("format", "h_video", "Video", "", Kind::Header, ""),
    d("format", "video_format", "Preferred video format", "", Kind::Choice(VIDEO_FORMATS), "Quality"),
    d("format", "video_quality", "Video quality", "", Kind::Choice(VIDEO_QUALITY), "Best quality"),
    d("format", "merge_to_mkv", "Remux video container", "Remux videos into MKV container for better compatibility", Kind::Switch, "0"),
    d("format", "h_advanced", "Advanced", "", Kind::Header, ""),
    d("format", "subtitle_page", "Subtitle", "Languages, embed subtitles, auto captions", Kind::Nav, ""),
    d("format", "format_sorting", "Format sorting", "Sorting formats with the -S option of yt-dlp", Kind::SwitchDialog, "0"),
    d("format", "format_selection", "Format selection", "Select the format to download before starting the download", Kind::Switch, "1"),
    d("format", "clip_video", "Clip video", "Make video clips in the format selection page", Kind::Switch, "0"),
    d("format", "multi_audio_stream", "Merge multiple audio stream", "Allow multiple audio streams to be merged into a single file", Kind::Switch, "0"),
    // ---- Subtitle (SubtitlePreference.kt) ----
    d("subtitle", "h_subtitle", "Subtitle", "", Kind::Header, ""),
    d("subtitle", "subtitle", "Download subtitles", "", Kind::Switch, "0"),
    d("subtitle", "embed_subtitle", "Embed subtitles", "", Kind::Switch, "0"),
    d("subtitle", "keep_subtitle", "Keep subtitle files", "", Kind::Switch, "0"),
    d("subtitle", "sub_lang", "Subtitle languages", "", Kind::Text, "en.*,.*-orig"),
    d("subtitle", "auto_subtitle", "Automatic captions", "", Kind::Switch, "0"),
    d("subtitle", "translated_subs", "Auto-translated captions", "", Kind::Switch, "0"),
    d("subtitle", "convert_subtitle", "Convert subtitles", "", Kind::Choice(SUB_CONVERT), "Unconverted"),
    // ---- Network (NetworkPreferences.kt) ----
    d("network", "h_general", "General", "", Kind::Header, ""),
    d("network", "rate_limit", "Rate limit", "Limit the maximum download speed", Kind::SwitchDialog, "0"),
    d("network", "cellular", "Download using cellular", "Allow downloading media when connected to metered networks", Kind::Switch, "0"),
    d("network", "h_advanced", "Advanced", "", Kind::Header, ""),
    d("network", "aria2c", "Aria2", "Use aria2c as the external downloader", Kind::Switch, "0"),
    d("network", "proxy", "Proxy", "Use proxy for internet connections", Kind::SwitchDialog, "0"),
    d("network", "concurrent", "Multi-threaded download", "Download more parts of M3U8/MPD videos in parallel", Kind::Choice(CONCURRENT), "8"),
    d("network", "force_ipv4", "Force IPv4", "Make all connections via IPv4", Kind::Switch, "0"),
    d("network", "cookies", "Cookies", "Use Netscape formatted cookies for downloads", Kind::Nav, ""),
    // ---- Interface & interaction ----
    d("interaction", "h_before", "Configure before download", "", Kind::Header, ""),
    d("interaction", "download_type_init", "Download type", "", Kind::Choice(DOWNLOAD_TYPE), "Use previous selection"),
    // ---- Look & feel (AppearancePreferences.kt) ----
    d("look", "dark_theme", "Dark theme", "", Kind::SwitchDialog, "On"),
    d("look", "language", "Display language", "Follow system", Kind::Nav, "system"),
    // ---- About (AboutPage.kt) ----
    d("about", "readme", "README", "Check the GitHub repository and the README", Kind::Action, ""),
    d("about", "release", "Latest release", "Look for changelogs and new versions", Kind::Action, ""),
    d("about", "issue", "GitHub issue", "Submit an issue for bug report or feature request", Kind::Action, ""),
    d("about", "auto_update", "Auto update", "Automatically check for the latest version on GitHub", Kind::SwitchDialog, "1"),
    d("about", "check_update", "Check for updates", "", Kind::Action, ""),
    // ---- values only reachable from dialogs ----
    d("hidden", "sponsorblock_categories", "", "", Kind::Text, "default"),
    d("hidden", "max_rate", "", "", Kind::Text, "1000"),
    d("hidden", "proxy_url", "", "", Kind::Text, ""),
    d("hidden", "sorting_fields", "", "", Kind::Text, ""),
    d("hidden", "audio_convert_format", "", "", Kind::Text, "MP3"),
    d("hidden", "download_type", "", "", Kind::Text, "1"),
    d("hidden", "custom_audio_preset", "", "", Kind::Text, "0"),
    d("hidden", "audio_format_preferred", "", "", Kind::Text, "0"),
    d("hidden", "audio_quality", "", "", Kind::Text, "0"),
    d("hidden", "update_channel", "", "", Kind::Text, "Stable"),
    d("hidden", "ytdlp_channel", "", "", Kind::Text, "Nightly"),
    d("hidden", "ytdlp_auto_update", "", "", Kind::Text, "1"),
    d("hidden", "ytdlp_interval", "", "", Kind::Text, "604800000"),
    d("hidden", "ytdlp_last_update", "", "", Kind::Text, "0"),
    d("hidden", "theme_color", "", "", Kind::Text, "10736781"),
    d("hidden", "palette_style", "", "", Kind::Text, "4"),
    d("hidden", "high_contrast", "", "", Kind::Text, "0"),
    d("hidden", "dynamic_color", "", "", Kind::Text, "0"),
    d("hidden", "use_cookies", "", "", Kind::Text, "0"),
    d("hidden", "user_agent", "", "", Kind::Text, "0"),
    d("hidden", "user_agent_string", "", "", Kind::Text, ""),
    d("hidden", "embed_thumbnail", "", "", Kind::Text, "0"),
    d("hidden", "grid_view", "", "", Kind::Text, "1"),
    d("hidden", "welcome_dialog", "", "", Kind::Text, "1"),
    // ---- Troubleshooting (TroubleshootingPage.kt) ----
    d("trouble", "t_note", "", "Encountered an error? Before reporting a new issue, please search the issue tracker. Many problems are fixed by updating yt-dlp.", Kind::Note, ""),
    d("trouble", "h_update", "Update", "", Kind::Header, ""),
    d("trouble", "ytdlp_update", "Update yt-dlp", "", Kind::Action, ""),
    d("trouble", "h_network", "Network", "", Kind::Header, ""),
    d("trouble", "cookies", "Cookies", "Use Netscape formatted cookies for downloads", Kind::Nav, ""),
    d("trouble", "h_directory", "Download directory", "", Kind::Header, ""),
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

/// Seal's `CookieProfile` (database/objects/CookieProfile.kt).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct CookieProfile {
    pub id: u32,
    pub url: String,
    pub content: String,
}

pub const COOKIE_HEADER: &str = "# Netscape HTTP Cookie File\n# Auto-generated by Asena\n";

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Settings {
    pub values: HashMap<String, String>,
    pub templates: Vec<Template>,
    pub use_custom_command: bool,
    pub selected_template: u32,
    pub next_template_id: u32,
    pub cookie_profiles: Vec<CookieProfile>,
    pub next_cookie_id: u32,
    pub saved_links: Vec<String>,
    pub shortcuts: Vec<String>,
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

    /// Returns `(cookie_count, distinct_site_count)` from all stored Netscape cookie lines.
    pub fn cookie_stats(&self) -> (usize, usize) {
        let mut count = 0usize;
        let mut domains = std::collections::HashSet::new();
        for p in &self.cookie_profiles {
            for line in p.content.lines() {
                let l = line.trim();
                if l.is_empty() || l.starts_with('#') {
                    continue;
                }
                let mut parts = l.split('\t');
                if let Some(domain) = parts.next() {
                    if parts.count() >= 6 && !domain.is_empty() {
                        count += 1;
                        domains.insert(domain.trim_start_matches('.'));
                    }
                }
            }
        }
        (count, domains.len())
    }

    /// Merges all profiles' Netscape cookie lines into a single `cookies.txt` payload.
    pub fn cookies_file_content(&self) -> String {
        let mut out = String::from(COOKIE_HEADER);
        for p in &self.cookie_profiles {
            for line in p.content.lines() {
                let l = line.trim();
                if l.is_empty() || l.starts_with('#') {
                    continue;
                }
                if l.split('\t').count() >= 7 {
                    out.push_str(l);
                    out.push('\n');
                }
            }
        }
        out
    }

    pub fn write_cookies_file(&self, data: &Path) -> PathBuf {
        let _ = std::fs::create_dir_all(data);
        let path = data.join("cookies.txt");
        let _ = std::fs::write(&path, self.cookies_file_content());
        path
    }

    /// Seal `BackupUtil.exportTemplatesToJson`: compatible `{"templates":[...]}` JSON.
    pub fn export_templates_json(&self) -> String {
        #[derive(Serialize)]
        struct Backup<'a> {
            templates: &'a [Template],
        }
        serde_json::to_string_pretty(&Backup { templates: &self.templates }).unwrap_or_default()
    }

    /// Seal `DatabaseUtil.importTemplatesFromJson`: imports templates from Seal backup JSON, skipping duplicates.
    pub fn import_templates_json(&mut self, raw: &str) -> usize {
        #[derive(Deserialize)]
        struct Backup {
            #[serde(default)]
            templates: Vec<Template>,
        }
        let incoming = serde_json::from_str::<Backup>(raw)
            .map(|b| b.templates)
            .or_else(|_| serde_json::from_str::<Vec<Template>>(raw))
            .unwrap_or_default();
        let mut added = 0usize;
        for t in incoming {
            if t.name.trim().is_empty() && t.template.trim().is_empty() {
                continue;
            }
            if self.templates.iter().any(|e| e.name == t.name && e.template == t.template) {
                continue;
            }
            let id = self.next_template_id.max(self.templates.iter().map(|e| e.id).max().unwrap_or(0) + 1);
            self.next_template_id = id + 1;
            self.templates.push(Template { id, name: t.name, template: t.template });
            added += 1;
        }
        added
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

    #[test]
    fn cookie_profiles_count_and_export_netscape() {
        let mut s = Settings::default();
        s.cookie_profiles.push(CookieProfile {
            id: 1,
            url: "https://youtube.com".into(),
            content: "# comment\n.youtube.com\tTRUE\t/\tTRUE\t1900000000\tSID\tabc\n.youtube.com\tTRUE\t/\tTRUE\t1900000000\tHSID\tdef\n".into(),
        });
        s.cookie_profiles.push(CookieProfile {
            id: 2,
            url: "https://example.com".into(),
            content: "example.com\tFALSE\t/\tFALSE\t0\ttoken\txyz\nnot-a-cookie-line\n".into(),
        });
        assert_eq!(s.cookie_stats(), (3, 2));
        let txt = s.cookies_file_content();
        assert!(txt.starts_with(COOKIE_HEADER));
        assert!(txt.contains(".youtube.com\tTRUE\t/\tTRUE\t1900000000\tSID\tabc\n"));
        assert!(txt.contains("example.com\tFALSE\t/\tFALSE\t0\ttoken\txyz\n"));
        assert!(!txt.contains("not-a-cookie-line"));
    }

    #[test]
    fn templates_export_and_import_round_trip() {
        let mut s = Settings::default();
        s.templates = vec![Template { id: 1, name: "Audio".into(), template: "-x".into() }];
        s.next_template_id = 2;
        let json = s.export_templates_json();
        assert!(json.contains("\"templates\""));
        assert_eq!(s.import_templates_json(&json), 0); // duplicates skipped
        let mut s2 = Settings::default();
        assert_eq!(s2.import_templates_json(&json), 1);
        assert_eq!(s2.templates.len(), 1);
        assert_eq!(s2.templates[0].name, "Audio");
    }
}
