//! Wires the Slint UI to the engine, the settings and the updater.

use crate::engine::{self, DlOpts, Engine, Ev, Info, Prefs, TaskCtl, VideoInfo};
use crate::queue::{self, Action, DState};
use crate::settings::{self, template_has, template_toggle, CookieProfile, Kind, Settings, Template, DEFS};
use crate::history::{self, Entry, Filter, History};
use crate::formats::Selection;
use crate::{i18n, platform, text, theme, update, App, ActionInfoRow, CmdTaskItem, CookieProfileItem, FormatCell, FormatLine, SubChip, HistoryRow, PlaylistEntry, PrefItem, ShortcutItem, SwatchItem, TaskItem, TemplateItem, Theme, L, UrlCheckItem, APP_VERSION};
use slint::{ComponentHandle, Image, Model, ModelRc, SharedString, VecModel, Weak};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};

// the numbers the UI uses for a task's state
const RUNNING: i32 = 0;
const DONE: i32 = 1;
const FAILED: i32 = 2;
const CANCELED: i32 = 3;
const ENQUEUED: i32 = 4;
const FETCHING: i32 = 5;

/// (group, label, flag, what it does): rows of the template editor. A tick means the template has the flag.
/// The explanations follow yt-dlp's own help text and source.
const SHORTCUTS: &[(&str, &str, &str, &str)] = &[
    ("Metadata", "Embed metadata", "--embed-metadata",
     "Writes the title, uploader, date and description into the file's own tags. It also adds chapter markers and the info JSON when the site provides them, so players and music apps show the right title and artist."),
    ("Metadata", "Embed thumbnail", "--embed-thumbnail",
     "Puts the video's thumbnail inside the file as cover art, so galleries and music apps show it. It works for containers that can carry a cover image, such as mp4, mkv, m4a and mp3."),
    ("Metadata", "Do not set the file's modified time", "--no-mtime",
     "Stops yt-dlp from copying the site's Last-modified time onto the file. The file then carries the day you downloaded it, which keeps your gallery sorted by download date."),
    ("Metadata", "Save the thumbnail as a file", "--write-thumbnail",
     "Saves the thumbnail as a separate image next to the video. The video itself is not changed."),
    ("Metadata", "Convert thumbnails to JPG", "--convert-thumbnails jpg",
     "Converts thumbnails to JPG (yt-dlp supports jpg, png and webp). Many sites serve WebP, which some players cannot use as cover art."),
    ("Format", "Extract audio", "-x",
     "Turns the download into an audio-only file. It needs ffmpeg and ffprobe, which Asena ships. Choose the audio format in Format settings."),
    ("Format", "Remux video to MKV", "--remux-video mkv",
     "Repacks the video into an MKV container without re-encoding it, only if it is not MKV already. If MKV cannot hold the codecs, remuxing fails."),
    ("Format", "Prefer smaller files", "-S +size",
     "Sorts the available formats by file size, smallest first (the + reverses the usual largest-first order). Handy on a slow or metered connection."),
    ("Format", "Prefer H.264 and AAC", "-S vcodec:h264,res,acodec:m4a",
     "Sorts formats so H.264 video comes first, then the higher resolution, then M4A (AAC) audio. Such files play on almost every device and merge into MP4 without conversion."),
    ("Format", "16 fragment threads", "-N 16",
     "Downloads up to 16 fragments of a DASH or HLS video at the same time. yt-dlp's default is 1, so this is faster on a fast connection."),
    ("Subtitles", "Embed subtitles", "--embed-subs",
     "Embeds the downloaded subtitles into the video file. yt-dlp can do this only for mp4, webm and mkv. Use it together with --sub-langs."),
    ("Subtitles", "English and original language", "--sub-langs en.*,.*orig",
     "Chooses which subtitle languages to download: every English track (en.* is a regular expression) and the video's original-language track (.*orig). Separate entries with commas; a leading - excludes a language."),
    ("SponsorBlock", "Remove sponsor segments", "--sponsorblock-remove default",
     "Cuts the SponsorBlock categories out of the video. \"default\" means all categories except filler, such as sponsors, intros, outros and self-promotion. It needs the SponsorBlock service to be reachable."),
    ("Compatibility", "Skip unavailable videos", "--compat-options no-youtube-unavailable-videos",
     "By default yt-dlp asks YouTube to reload a playlist with its deleted and private videos included. This option turns that off, so playlists contain only videos you can actually download."),
];


const SETTINGS_PAGES: &[(&str, &str, &str)] = &[
    ("general", "General", "Yt-dlp version, notification, playlist"),
    ("directory", "Download directory", "Select where to store videos and audio files"),
    ("format", "Format", "File format, video quality, subtitles"),
    ("network", "Network", "Rate limit, downloader, cookies"),
    ("templates", "Custom command", "Run yt-dlp command with custom template"),
    ("look", "Look & feel", "Dark theme, languages"),
    ("interaction", "Interface & interaction", "Configure before download"),
    ("trouble", "Troubleshooting", "Fix common errors and check for known issues"),
    ("about", "About", "Version, feedback, auto update"),
];

fn page_title(id: &str) -> &'static str {
    match id {
        "settings" => "Settings",
        "general" => "General",
        "directory" => "Download directory",
        "format" => "Format",
        "subtitle" => "Subtitle",
        "network" => "Network",
        "interaction" => "Interface & interaction",
        "look" => "Look & feel",
        "about" => "About",
        "subdirectory" => "Save to subdirectory",
        "update" => "Auto update",
        "credits" => "Credits",
        "dark" => "Dark theme",
        "language" => "Language",
        "trouble" => "Troubleshooting",
        _ => "Settings",
    }
}

#[derive(Clone)]
enum Pending {
    None,
    Pref(String, String),
    Sheet(String),
    Choice(String, &'static [&'static str]),
    Confirm(String),
    Rename,
    Text(String),
    Archive,
}

// custom command task states (matches Seal's TaskStatus enum order for sorting)
const CMD_RUNNING: i32 = 0;
const CMD_ERROR: i32 = 1;
const CMD_CANCELED: i32 = 2;
const CMD_FINISHED: i32 = 3;

#[derive(Clone)]
struct CmdTask {
    id: i32,
    template: Template,
    url: String,
    output: String,
    current_line: String,
    state: i32,
    progress: f32,
}

#[derive(Clone, Default)]
struct Meta {
    url: String,
    title: String,
    uploader: String,
}

struct Shared {
    engine: Engine,
    data: PathBuf,
    settings: Mutex<Settings>,
    ctls: Mutex<HashMap<i32, Arc<TaskCtl>>>,
    opts: Mutex<HashMap<i32, DlOpts>>,
    meta: Mutex<HashMap<i32, Meta>>,
    files: Mutex<HashMap<i32, String>>,
    fmt: Mutex<Option<FormatCtx>>,
    preset: Mutex<PresetEdit>,
    history: Mutex<History>,
    hfilter: Mutex<Filter>,
    hselected: Mutex<std::collections::HashSet<i32>>,
    hmenu: Mutex<Option<i32>>,
    thumb_urls: Mutex<HashMap<i32, String>>,
    states: Mutex<HashMap<i32, DState>>,
    order: Mutex<Vec<i32>>,
    infos: Mutex<HashMap<i32, VideoInfo>>,
    next_id: AtomicI32,
    probe_gen: AtomicU32,
    playlist: Mutex<Option<(String, Info)>>,
    pl_chosen: Mutex<Option<Vec<usize>>>,
    apk: Mutex<Option<PathBuf>>,
    nav: Mutex<Vec<String>>,
    pending: Mutex<Pending>,
    editing: Mutex<Option<u32>>,
    ytdlp_version: Mutex<String>,
    ytdlp_status: Mutex<String>,
    app_status: Mutex<String>,
    cmd_tasks: Mutex<HashMap<String, CmdTask>>,
    cmd_ctls: Mutex<HashMap<i32, Arc<TaskCtl>>>,
    cmd_next_id: AtomicI32,
    editing_cookie: Mutex<Option<u32>>,
    sheet_urls: Mutex<Vec<String>>,
    clip_urls: Mutex<Vec<(String, bool)>>,
    saved_sel: Mutex<Option<usize>>,
    tpl_checked: Mutex<std::collections::HashSet<u32>>,
    metered_once: std::sync::atomic::AtomicBool,
    /// `video_info` fetches started when the download sheet opens, by their yt-dlp arguments.
    prefetched: Mutex<HashMap<String, InfoSlot>>,
}

/// One fetch in flight or done: the result once it is there, and the signal that it arrived.
type InfoSlot = Arc<(Mutex<Option<Result<VideoInfo, String>>>, Condvar)>;

impl Shared {
    fn save(&self) {
        self.settings.lock().unwrap().save(&self.data);
    }
}

type Sh = Arc<Shared>;

fn ui_do(ui: &Weak<App>, f: impl FnOnce(&App) + Send + 'static) {
    let _ = ui.upgrade_in_event_loop(move |ui| f(&ui));
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

fn with_task(ui: &App, id: i32, f: impl FnOnce(&mut TaskItem)) {
    let m = ui.get_tasks();
    for i in 0..m.row_count() {
        if let Some(mut t) = m.row_data(i) {
            if t.id == id {
                f(&mut t);
                m.set_row_data(i, t);
                refresh_queue_summary(ui);
                return;
            }
        }
    }
}

fn task_matches_filter(state: i32, filter: i32) -> bool {
    match filter {
        0 => true,
        1 => state == RUNNING || state == ENQUEUED || state == FETCHING,
        2 => state == FAILED || state == CANCELED,
        3 => state == DONE,
        _ => true,
    }
}

#[cfg(test)]
fn format_queue_summary(videos: usize, audios: usize) -> String {
    i18n::format_queue_summary("en", videos, audios)
}

fn active_lang(st: &Settings) -> &'static str {
    i18n::resolve(&st.get("language"), &platform::system_language())
}

fn apply_language(ui: &App, st: &Settings) {
    let lang = active_lang(st);
    let t = |s: &'static str| i18n::tr(lang, s);
    let l = ui.global::<L>();
    l.set_video_link(t("Video link").into());
    l.set_download(t("Download").into());
    l.set_all(t("All").into());
    l.set_downloading(t("Downloading").into());
    l.set_canceled(t("Canceled").into());
    l.set_finished(t("Finished").into());
    l.set_empty_title(t("You'll find your downloads here").into());
    l.set_empty_hint(t("Tap on the download button or share a video link to this app to start a download").into());
    l.set_cancel(t("Cancel").into());
    l.set_confirm(t("Confirm").into());
    l.set_save(t("Save").into());
    l.set_discard(t("Discard").into());
    l.set_select_all(t("Select all").into());
    l.set_downloads(t("Downloads").into());
    l.set_format_selection(t("Format selection").into());
    l.set_download_playlist(t("Download playlist").into());
    l.set_cookies(t("Cookies").into());
    l.set_log(t("Log").into());
    l.set_cancel_all(t("Cancel all").into());
    l.set_remove_finished(t("Remove finished").into());
    l.set_clear_inactive(t("Clear inactive").into());
    l.set_browse_folder(t("Browse folder").into());
    l.set_battery_title(t("Battery configuration").into());
    l.set_battery_desc(t("Disable battery optimizations to keep downloads running in the background").into());
    l.set_update_avail(t("New version available").into());
    l.set_no_media(t("No downloaded media").into());
}

fn refresh_queue_summary(ui: &App) {
    let filter = ui.get_filter();
    let m = ui.get_tasks();
    let mut videos = 0usize;
    let mut audios = 0usize;
    for i in 0..m.row_count() {
        if let Some(t) = m.row_data(i) {
            if task_matches_filter(t.state, filter) {
                if t.is_audio { audios += 1; } else { videos += 1; }
            }
        }
    }
    ui.set_queue_visible_count((videos + audios) as i32);
    let lang = if ui.global::<L>().get_all() == "Tümü" { "tr" } else { "en" };
    ui.set_queue_summary(i18n::format_queue_summary(lang, videos, audios).into());
}

fn toast(ui: &App, msg: &str) {
    ui.set_toast(msg.into());
    let weak = ui.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_secs(4), move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_toast("".into());
        }
    });
}

// ---------------------------------------------------------------- preference pages

/// Seal's own icon for a preference row (Material icons, taken from its source).
fn pref_icon(page: &str, key: &str) -> Option<&'static str> {
    if page == "settings" {
        return Some(match key {
            "general" => "round_settings_applications",
            "directory" => "round_folder",
            "format" => "round_video_file",
            "network" => "round_signal_wifi_4_bar",
            "templates" => "round_terminal",
            "look" => "round_palette",
            "interaction" => "round_view_comfy",
            "trouble" => "round_bug_report",
            _ => "round_info",
        });
    }
    Some(match key {
        "ytdlp_update" | "auto_update" | "check_update" => "outlined_update",
        "configure" => "outlined_done_all",
        "notification" => "outlined_notifications_active",
        "debug" => "outlined_print",
        "private_mode" => "outlined_history_toggle_off",
        "cellular" => "outlined_signal_cellular_4_bar",
        "subdirectory" => "outlined_tab_unselected",
        "thumbnail" => "outlined_image",
        "package" => "outlined_info",
        "disable_preview" => "outlined_visibility_off",
        "playlist" => "outlined_playlist_add_check",
        "download_archive" => "outlined_archive",
        "sponsorblock" | "sponsorblock_categories" => "outlined_money_off",
        "extract_audio" => "outlined_music_note",
        "audio_convert_format" => "outlined_audio_file",
        "audio_quality" | "video_quality" => "outlined_high_quality",
        "audio_convert" => "outlined_sync",
        "embed_metadata" => "outlined_art_track",
        "crop_artwork" => "outlined_crop",
        "video_format" => "outlined_video_file",
        "embed_thumbnail" => "outlined_photo",
        "merge_to_mkv" => "outlined_movie",
        "subtitle_page" | "subtitle" | "embed_subtitle" | "keep_subtitle" => "outlined_subtitles",
        "format_sorting" | "sorting_fields" => "outlined_sort",
        "multi_audio_stream" => "outlined_spatial_audio_off",
        "video_dir" => "outlined_video_library",
        "audio_dir" => "outlined_library_music",
        "custom_dir" => "outlined_snippet_folder",
        "sub-directory" | "subdirectory_playlist_title" => "outlined_tab_unselected",
        "private_directory" => "outlined_folder_special",
        "output_template" => "outlined_edit",
        "restrict_filenames" => "outlined_spellcheck",
        "clear_temp" => "outlined_folder_delete",
        "rate_limit" | "max_rate" => "outlined_speed",
        "proxy" | "proxy_url" => "outlined_vpn_key",
        "concurrent" => "outlined_offline_bolt",
        "force_ipv4" => "outlined_settings_ethernet",
        "cookies" | "cookies_file" => "outlined_cookie",
        "readme" => "outlined_description",
        "release" => "outlined_new_releases",
        "issue" => "outlined_contact_support",
        "version" => "outlined_info",
        "dark_theme" => "outlined_dark_mode",
        "high_contrast" => "outlined_contrast",
        "download_type_init" => "outlined_done_all",
        "clear_archive" => "outlined_archive",
        "language" => "outlined_translate",
        "sub_lang" => "outlined_translate",
        "auto_subtitle" | "translated_subs" | "convert_subtitle" => "outlined_subtitles",
        _ => return None,
    })
}

fn load_icon(name: &str) -> Option<Image> {
    crate::icons::icon_bytes(name).and_then(|b| Image::load_from_svg_data(b).ok())
}

fn pref(key: &str, kind: i32, title: &str, desc: &str, on: bool, value: &str) -> PrefItem {
    PrefItem { key: key.into(), kind, title: title.into(), desc: desc.into(), on, value: value.into(), icon: Image::default(), has_icon: false, enabled: true }
}

fn pref_on(page: &str, mut p: PrefItem) -> PrefItem {
    if let Some(img) = pref_icon(page, &p.key).and_then(load_icon) {
        p.icon = img;
        p.has_icon = true;
    }
    p
}

/// One row with an explicit icon and enabled state (Seal passes both at every call site).
fn row(key: &str, kind: i32, title: &str, desc: &str, on: bool, icon: &str, enabled: bool) -> PrefItem {
    let mut p = pref(key, kind, title, desc, on, "");
    if let Some(img) = load_icon(icon) {
        p.icon = img;
        p.has_icon = true;
    }
    p.enabled = enabled;
    p
}

const CUSTOM_HINT: &str = "Some options are unavailable when using custom command";

fn info(text: &str) -> PrefItem {
    pref("info", 11, "", text, false, "")
}

const REPO_URL: &str = "https://github.com/KaanAlper/Asena-dlp";

/// AboutPage.kt. The GitHub issue row is commented out in Seal; Seal's Sponsor, Telegram and Matrix rows
/// point at Seal's own channels and are left out.
fn about_rows(st: &Settings) -> Vec<PrefItem> {
    let on = st.on("auto_update");
    vec![
        row("readme", 5, "README", "Check the GitHub repository and the README", false, "outlined_description", true),
        row("release", 5, "Latest release", "Look for changelogs and new versions", false, "outlined_new_releases", true),
        row("credits", 5, "Credits", "Credits and libre software", false, "outlined_auto_awesome", true),
        row("auto_update", 8, "Auto update", "Automatically check for the latest version on GitHub", on, if on { "outlined_update" } else { "outlined_update_disabled" }, true),
        row("version", 5, "Version", APP_VERSION, false, "outlined_info", true),
        row("package", 5, "Package name", "com.kaanalper.asenadlp", false, "", true),
    ]
}

/// TroubleshootingPage.kt (Seal's known-issue link points at Seal's tracker; Asena's own is used instead).
fn trouble_rows(sh: &Shared, st: &Settings) -> Vec<PrefItem> {
    let ytdlp = {
        let s = sh.ytdlp_status.lock().unwrap().clone();
        if s.is_empty() { sh.ytdlp_version.lock().unwrap().clone() } else { s }
    };
    vec![
        pref("h_update", 0, "Update", "", false, ""),
        row("ytdlp_update", 12, "Update yt-dlp", &ytdlp, false, "outlined_update", true),
        pref("h_network", 0, "Network", "", false, ""),
        row("cookies", 4, "Cookies", "Use Netscape formatted cookies for downloads", false, "outlined_cookie", true),
        pref("h_directory", 0, "Download directory", "", false, ""),
        row("restrict_filenames", 1, "Restrict filenames", "Limit filenames to specific characters to ensure compatibility", st.on("restrict_filenames"), "outlined_spellcheck", true),
    ]
}

/// UpdatePage.kt
fn update_rows(st: &Settings) -> Vec<PrefItem> {
    let ch = st.get("update_channel");
    vec![
        row("auto_update", 13, "Enable auto update", "", st.on("auto_update"), "", true),
        pref("h_channel", 0, "Update channel", "", false, ""),
        radio("radio:Stable", "Stable", ch != "Preview"),
        radio("radio:Preview", "Preview", ch == "Preview"),
        row("check_update", 15, "Check for updates", "", false, "outlined_update", true),
        pref("divider", 14, "", "", false, ""),
        info("Install pre-release builds to preview new features and changes.\n\nThere will be some instability in these versions, so please don't hesitate to give us feedback if you experience any problems to help us improve the app for the future."),
    ]
}

/// CreditsPage.kt: the same list, with Asena's own pieces added in front.
const CREDITS: &[(&str, &str, &str)] = &[
    ("Seal", "GNU General Public License v3.0", "https://github.com/JunkFood02/Seal"),
    ("Slint", "GNU General Public License v3.0", "https://slint.dev/"),
    ("yt-dlp", "The Unlicense", "https://github.com/yt-dlp/yt-dlp"),
    ("Read You", "GNU General Public License v3.0", "https://github.com/Ashinch/ReadYou"),
    ("youtubedl-android", "GNU General Public License v3.0", "https://github.com/yausername/youtubedl-android"),
    ("Termux", "GNU General Public License v3.0", "https://github.com/termux/termux-app"),
    ("FFmpeg", "GNU General Public License v2.0", "https://ffmpeg.org/"),
    ("Android Jetpack", "Apache License, Version 2.0", "https://github.com/androidx/androidx"),
    ("Kotlin", "Apache License, Version 2.0", "https://kotlinlang.org/"),
    ("dvd", "GNU General Public License v3.0", "https://github.com/yausername/dvd"),
    ("Accompanist", "Apache License, Version 2.0", "https://github.com/google/accompanist"),
    ("Material Design 3", "Apache License, Version 2.0", "https://m3.material.io/"),
    ("Material Icons", "Apache License, Version 2.0", "https://fonts.google.com/icons"),
    ("Monet", "Apache License, Version 2.0", "https://github.com/Kyant0/Monet"),
    ("Material color utilities", "Apache License, Version 2.0", "https://github.com/material-foundation/material-color-utilities"),
    ("MMKV", "BSD 3-Clause License", "https://github.com/Tencent/MMKV"),
    ("Coil", "Apache License, Version 2.0", "https://github.com/coil-kt/coil"),
    ("aria2", "GNU General Public License v2.0", "https://github.com/aria2/aria2"),
    ("OkHttp", "Apache License, Version 2.0", "https://github.com/square/okhttp"),
    ("material-motion-compose", "Apache License, Version 2.0", "https://github.com/fornewid/material-motion-compose"),
    ("unDraw", "", "https://undraw.co/"),
    ("App icon by Icons8", "Universal Multimedia Licensing Agreement for Icons8", "https://icons8.com/"),
];

fn credits_rows() -> Vec<PrefItem> {
    CREDITS.iter().map(|(t, l, u)| pref(&format!("credit:{u}"), 5, t, l, false, "")).collect()
}

/// InteractionPreferencePage.kt
fn interaction_rows(st: &Settings) -> Vec<PrefItem> {
    vec![
        pref("h_before", 0, "Configure before download", "", false, ""),
        row("download_type_init", 5, "Download type", &st.get("download_type_init"), false, "", true),
    ]
}

/// AppearancePreferences.kt: dynamic colour, dark theme, language (the sample card and picker sit above).
fn look_rows(st: &Settings) -> Vec<PrefItem> {
    let mode = st.get("dark_theme");
    let dark = mode != "Off";
    let lang_setting = st.get("language");
    let lang = active_lang(st);
    vec![
        row("dynamic_color", 1, "Dynamic color", "Apply colors from wallpapers to the app theme", dynamic_on(st), "outlined_colorize", true),
        row("dark_theme", 8, "Dark theme", &mode, dark, if dark { "outlined_dark_mode" } else { "outlined_light_mode" }, true),
        row("language", 4, "Display language", i18n::display_name(&lang_setting, lang), false, "outlined_translate", true),
    ]
}

/// GeneralDownloadPreferences.kt, row by row.
fn general_rows(sh: &Shared, st: &Settings) -> Vec<PrefItem> {
    let custom = st.use_custom_command;
    let ic = |on: bool, a: &'static str, b: &'static str| if on { a } else { b };
    let mut v = Vec::new();
    if custom {
        v.push(info(CUSTOM_HINT));
    }
    let ytdlp = {
        let s = sh.ytdlp_status.lock().unwrap().clone();
        if s.is_empty() { sh.ytdlp_version.lock().unwrap().clone() } else { s }
    };
    v.push(row("ytdlp_update", 12, "Update yt-dlp", &ytdlp, false, "outlined_update", true));
    let n = st.on("notification");
    v.push(row("notification", 1, "Download notification", "Notify of downloaded files and progress", n, ic(n, "outlined_notifications_active", "outlined_notifications"), true));
    let c = st.on("configure");
    v.push(row("configure", 1, "Configure before download", "Configure preferences before downloading", c, ic(c, "outlined_done_all", "outlined_remove_done"), true));
    v.push(row("thumbnail", 1, "Save thumbnail", "Save video thumbnail as a file", st.on("thumbnail"), "outlined_image", !custom));
    let dbg = st.on("debug");
    v.push(row("debug", 1, "Detailed output", "Print detailed messages when downloading", dbg, ic(dbg, "outlined_print", "outlined_print_disabled"), !custom));
    v.push(pref("h_privacy", 0, "Privacy", "", false, ""));
    let pm = st.on("private_mode");
    v.push(row("private_mode", 1, "Incognito", "Disable download history", pm, ic(pm, "outlined_history_toggle_off", "outlined_history"), !custom));
    let dp = st.on("disable_preview");
    v.push(row("disable_preview", 1, "Disable preview", "No display of thumbnails during download", dp, ic(dp, "outlined_visibility_off", "outlined_visibility"), !custom));
    v.push(pref("h_advanced", 0, "Advanced", "", false, ""));
    v.push(row("playlist", 1, "Download playlist", "Download multiple videos from a playlist", st.on("playlist"), "outlined_playlist_add_check", !custom));
    v.push(row("download_archive", 8, "Download archive", "Record downloaded video IDs in an archive to avoid duplicate downloads", st.on("download_archive"), "outlined_archive", true));
    v.push(row("sponsorblock", 8, "SponsorBlock", "Remove or mark segments in videos with SponsorBlock API", st.on("sponsorblock"), "outlined_money_off", !custom));
    if st.on("subtitle") {
        v.push(info("Subtitles may be mistimed when removing SponsorBlock segments."));
    }
    v
}

/// SubtitlePreference.kt, row by row.
fn subtitle_rows(st: &Settings) -> Vec<PrefItem> {
    let audio = st.on("extract_audio");
    let auto = st.on("auto_subtitle");
    let embed = st.on("embed_subtitle");
    let mut v = Vec::new();
    v.push(row("subtitle", 13, "Download subtitles", "", st.on("subtitle"), "", true));
    v.push(row("sub_lang", 5, "Subtitle languages", &st.get("sub_lang"), false, "outlined_language", true));
    v.push(row("convert_subtitle", 5, "Convert subtitles", &st.get("convert_subtitle"), false, "outlined_sync", true));
    v.push(row("auto_subtitle", 1, "Automatic captions", "Download auto-generated captions", auto, "outlined_closed_caption", true));
    v.push(row("translated_subs", 1, "Auto-translated subtitles", "", st.on("translated_subs"), "outlined_translate", auto));
    v.push(pref("divider", 14, "", "", false, ""));
    v.push(row("embed_subtitle", 1, "Embed subtitles", "Embed soft-subs into videos if available", embed, "outlined_subtitles", !audio));
    v.push(row("keep_subtitle", 1, "Keep subtitle files", "", st.on("keep_subtitle"), "outlined_save", !audio && embed));
    let mut hint = String::new();
    if st.on("sponsorblock") {
        hint.push_str("Subtitles may be mistimed when removing SponsorBlock segments.");
    }
    if !hint.is_empty() {
        hint.push_str("\n\n");
    }
    if embed {
        hint.push_str(EMBED_MKV_MSG);
    }
    if !hint.trim().is_empty() {
        v.push(info(hint.trim()));
    }
    v
}

const EMBED_MKV_MSG: &str = "To embed soft subtitles, videos will be remuxed into mkv container. You can use VLC Media Player or other compatible apps to watch videos with soft subtitles.";
const TRANSLATED_MSG: &str = "Auto-translated subtitles for all languages will be available in downloads. These subtitles may be inaccurate and difficult to understand.";

fn ask_confirm(ui: &App, sh: &Sh, key: &str, icon: &str, body: &str) {
    *sh.pending.lock().unwrap() = Pending::Confirm(key.to_string());
    ui.set_confirm_title("Enable experimental feature?".into());
    ui.set_confirm_body(body.into());
    if let Some(img) = load_icon(icon) {
        ui.set_confirm_icon(img);
    }
    ui.set_confirm_open(true);
}

/// DownloadDirectoryPreferences.kt (the SD card row needs Android's document picker and is not ported).
fn directory_rows(st: &Settings) -> Vec<PrefItem> {
    let custom = st.use_custom_command;
    let private = st.on("private_directory");
    let mut v = Vec::new();
    if custom {
        v.push(info(CUSTOM_HINT));
    }
    v.push(pref("h_general", 0, "General", "", false, ""));
    if !custom {
        v.push(row("video_dir", 2, "Video folder", &st.dir("video"), false, "outlined_video_library", !private));
        v.push(row("audio_dir", 2, "Audio folder", &st.dir("audio"), false, "outlined_library_music", !private));
    }
    let cd = st.get("custom_dir");
    v.push(row("custom_dir", 2, "Custom command directory", if cd.is_empty() { "Tap to set up directory" } else { &cd }, false, "outlined_folder", true));
    v.push(row("subdirectory", 4, "Save to subdirectory", "Save files in folders named as respective fields", false, "outlined_snippet_folder", !custom));
    v.push(pref("h_privacy", 0, "Privacy", "", false, ""));
    v.push(row("private_directory", 1, "Private directory", "Store downloads in a hidden directory", private, "outlined_tab_unselected", !custom));
    v.push(pref("h_advanced", 0, "Advanced", "", false, ""));
    v.push(row("output_template", 2, "Output template", "Specify the template for output file names", false, "outlined_folder_special", !custom));
    v.push(row("restrict_filenames", 1, "Restrict filenames", "Limit filenames to specific characters to ensure compatibility", st.on("restrict_filenames"), "outlined_spellcheck", true));
    v.push(row("clear_temp", 5, "Clear temporary files", "Delete all temporary files from the temporary directory", false, "outlined_folder_delete", true));
    v
}

/// NetworkPreferences.kt, row by row.
fn network_rows(st: &Settings) -> Vec<PrefItem> {
    let custom = st.use_custom_command;
    let aria2c = st.on("aria2c");
    let cell = st.on("cellular");
    let mut v = Vec::new();
    if custom {
        v.push(info(CUSTOM_HINT));
    }
    v.push(pref("h_general", 0, "General", "", false, ""));
    v.push(row("rate_limit", 8, "Rate limit", "Limit the maximum download speed", st.on("rate_limit"), "outlined_speed", !custom));
    v.push(row("cellular", 1, "Download using cellular", "Allow downloading media when connected to metered networks", cell, if cell { "outlined_signal_cellular_4_bar" } else { "outlined_signal_cellular_connected_no_internet_4_bar" }, true));
    v.push(pref("h_advanced", 0, "Advanced", "", false, ""));
    v.push(row("aria2c", 1, "Aria2", "Use aria2c as the external downloader", aria2c, "outlined_bolt", true));
    v.push(row("proxy", 8, "Proxy", "Use proxy for internet connections", st.on("proxy"), "outlined_vpn_key", !custom));
    v.push(row("concurrent", 3, "Multi-threaded download", "Download more parts of M3U8/MPD videos in parallel", false, "outlined_offline_bolt", !aria2c && !custom));
    v.push(row("force_ipv4", 1, "Force IPv4", "Make all connections via IPv4", st.on("force_ipv4"), "outlined_settings_ethernet", !custom));
    v.push(row("cookies", 4, "Cookies", "Use Netscape formatted cookies for downloads", false, "outlined_cookie", true));
    v
}

const CLIP_VIDEO_MSG: &str = "Downloads using this feature will be delegated to FFmpeg to download selected sections of the video, this feature is still experimental and the cutting will not be completely accurate, not all formats support this feature and you may experience slower download speeds.";
const MERGE_AUDIO_MSG: &str = "Allow multiple audio streams to be merged into a single file";

/// DownloadFormatPreferences.kt row by row.
fn format_rows(st: &Settings) -> Vec<PrefItem> {
    let custom = st.use_custom_command;
    let audio = st.on("extract_audio");
    let embed_meta = st.on("embed_metadata");
    let dl_sub = st.on("subtitle");
    let embed_sub = st.on("embed_subtitle");
    let fmt_sort = st.on("format_sorting");
    let fmt_sel = st.on("format_selection");
    let remux = st.on("merge_to_mkv");
    let mut v = Vec::new();
    if custom {
        v.push(row("hint", 6, "", "Some options are unavailable when using custom command", false, "outlined_info", true));
    }
    v.push(pref("h_audio", 0, "Audio", "", false, ""));
    v.push(row("extract_audio", 1, "Save as audio", "Download and save audio, instead of video", audio, "outlined_music_note", !custom));
    v.push(row("audio_convert", 8, "Convert audio format", &st.get("audio_convert_format"), st.on("audio_convert"), "outlined_sync", audio && !custom));
    v.push(row("embed_metadata", 1, "Embed metadata", "Embed metadata and video thumbnail into the audio file", embed_meta, "outlined_art_track", audio && !custom));
    v.push(row("crop_artwork", 1, "Crop artwork", "Crop embedded image into square", st.on("crop_artwork"), "outlined_crop", embed_meta && audio && !custom));
    v.push(pref("h_video", 0, "Video", "", false, ""));
    v.push(row("video_format", 3, "Preferred video format", &st.get("video_format"), false, "outlined_video_file", !audio && !custom && !fmt_sort));
    v.push(row("video_quality", 3, "Video quality", &st.get("video_quality"), false, "outlined_high_quality", !audio && !custom && !fmt_sort));
    v.push(row(
        "merge_to_mkv",
        1,
        "Remux video container",
        "Remux videos into MKV container for better compatibility",
        (dl_sub && embed_sub) || remux,
        "outlined_movie",
        !(dl_sub && embed_sub) && !custom && !audio,
    ));
    if dl_sub && embed_sub {
        v.push(row("mkv_note", 6, "", EMBED_MKV_MSG, false, "outlined_info", true));
    }
    v.push(pref("h_advanced", 0, "Advanced", "", false, ""));
    v.push(row("subtitle_page", 4, "Subtitle", "Languages, embed subtitles, auto captions", false, "outlined_subtitles", !custom));
    v.push(row("format_sorting", 8, "Format sorting", "Sorting formats with the -S option of yt-dlp", fmt_sort, "outlined_sort", !custom));
    v.push(row("format_selection", 1, "Format selection", "Select the format to download before starting the download", fmt_sel, "outlined_video_settings", !custom));
    v.push(row("clip_video", 1, "Clip video", "Make video clips in the format selection page", st.on("clip_video"), "outlined_content_cut", !custom && fmt_sel));
    v.push(row("multi_audio_stream", 1, "Merge multiple audio stream", MERGE_AUDIO_MSG, st.on("multi_audio_stream"), "outlined_spatial_audio_off", !custom && fmt_sel));
    v
}

fn pref_items(sh: &Shared, page: &str) -> Vec<PrefItem> {
    let st = sh.settings.lock().unwrap();
    if page == "dark" {
        let cur = st.get("dark_theme");
        let mut v: Vec<PrefItem> = settings::DARK_THEME.iter().map(|o| radio(&format!("radio:{o}"), o, *o == cur)).collect();
        v.push(pref("h_additional", 0, "Additional settings", "", false, ""));
        v.push(pref_on("dark", pref("high_contrast", 1, "High contrast", "", st.on("high_contrast"), "")));
        return v;
    }
    if page == "language" {
        let cur = st.get("language");
        let cur = if cur.is_empty() { "system" } else { cur.as_str() };
        let lang = active_lang(&st);
        return i18n::LANGUAGES
            .iter()
            .map(|(code, label)| radio(&format!("radio:{code}"), i18n::tr(lang, label), *code == cur))
            .collect();
    }
    match page {
        "general" => return general_rows(sh, &st),
        "directory" => return directory_rows(&st),
        "format" => return format_rows(&st),
        "network" => return network_rows(&st),
        "look" => return look_rows(&st),
        "subtitle" => return subtitle_rows(&st),
        "interaction" => return interaction_rows(&st),
        "about" => return about_rows(&st),
        "trouble" => return trouble_rows(sh, &st),
        "update" => return update_rows(&st),
        "credits" => return credits_rows(),
        _ => {}
    }
    if page == "settings" {
        return SETTINGS_PAGES.iter().map(|(k, t, d)| pref_on("settings", pref(k, 7, t, d, false, ""))).collect();
    }
    let mut out = Vec::new();
    for d in DEFS.iter().filter(|d| d.page == page) {
        let item = match d.kind {
            Kind::Header => pref(d.key, 0, d.title, "", false, ""),
            Kind::Switch => pref(d.key, 1, d.title, d.desc, st.on(d.key), ""),
            Kind::SwitchDialog => {
                let on = if d.key == "dark_theme" { st.get("dark_theme") != "Off" } else { st.on(d.key) };
                let desc = if d.key == "audio_convert" { st.get("audio_convert_format") } else { d.desc.to_string() };
                pref(d.key, 8, d.title, &desc, on, "")
            }
            Kind::Text => {
                let value = match d.key {
                    "video_dir" => st.dir("video"),
                    "audio_dir" => st.dir("audio"),
                    "custom_dir" => st.dir("custom"),
                    k => st.get(k),
                };
                pref(d.key, 2, d.title, d.desc, false, &value)
            }
            Kind::Choice(_) => pref(d.key, 3, d.title, d.desc, false, &st.get(d.key)),
            Kind::Nav => pref(d.key, 4, d.title, d.desc, false, ""),
            Kind::Action => {
                // Seal shows the yt-dlp version as the description of the update item.
                let desc = match d.key {
                    "ytdlp_update" => {
                        let s = sh.ytdlp_status.lock().unwrap().clone();
                        if s.is_empty() { sh.ytdlp_version.lock().unwrap().clone() } else { s }
                    }
                    "check_update" => sh.app_status.lock().unwrap().clone(),
                    _ => d.desc.to_string(),
                };
                pref(d.key, 5, d.title, &desc, false, "")
            }
            Kind::Note => pref(d.key, 6, d.title, d.desc, false, ""),
        };
        out.push(pref_on(page, item));
    }
    out
}

fn col(argb: u32) -> slint::Color {
    slint::Color::from_argb_encoded(argb)
}

/// `DYNAMIC_COLOR`: on by default where the system offers it (PreferenceUtil.kt).
fn dynamic_on(st: &Settings) -> bool {
    match st.values.get("dynamic_color") {
        Some(v) => v == "1",
        None => platform::system_dynamic_keys().is_some(),
    }
}

/// Seal's `SealTheme`: the stored seed, palette style and dark/light choice become the colours.
fn apply_theme(ui: &App, st: &Settings) {
    let seed: u32 = st.get("theme_color").parse().unwrap_or(theme::DEFAULT_SEED);
    let style: usize = st.get("palette_style").parse().unwrap_or(theme::STYLE_MONOCHROME);
    let dark = match st.get("dark_theme").as_str() {
        "Off" => false,
        "Follow system" => ui.get_system_dark(),
        _ => true,
    };
    let sc = match (dynamic_on(st), platform::system_dynamic_keys()) {
        (true, Some(keys)) => theme::scheme_from_keys(keys, !dark, st.on("high_contrast")),
        _ => theme::scheme(seed, style, !dark, st.on("high_contrast")),
    };
    let t = ui.global::<Theme>();
    t.set_dark(dark);
    t.set_bg(col(sc.background));
    t.set_surface(col(sc.surface_container));
    t.set_surface_hi(col(sc.surface_container_highest));
    t.set_border(col(sc.outline_variant));
    t.set_text(col(sc.on_surface));
    t.set_muted(col(sc.on_surface_variant));
    t.set_accent(col(sc.primary));
    t.set_accent_dim(col((sc.primary & 0xFF00_0000) | ((sc.primary & 0x00FE_FEFE) >> 1) + ((sc.primary & 0x00FE_FEFE) >> 3 & 0x001F_1F1F)));
    t.set_accent_bg(col(sc.primary_container));
    t.set_on_accent(col(sc.on_primary));
    t.set_on_accent_container(col(sc.on_primary_container));
    t.set_container_high(col(sc.surface_container_high));
    t.set_container_lowest(col(sc.surface_container_lowest));
    t.set_secondary(col(sc.secondary));
    t.set_tertiary(col(sc.tertiary));
    t.set_tertiary_container(col(sc.tertiary_container));
    t.set_secondary_container(col(sc.secondary_container));
    t.set_on_secondary_container(col(sc.on_secondary_container));
    t.set_primary_fixed(col(sc.primary_fixed));
    t.set_on_primary_fixed(col(sc.on_primary_fixed));
    t.set_tertiary_fixed(col(sc.tertiary_fixed));
    t.set_on_tertiary_fixed(col(sc.on_tertiary_fixed));
    t.set_action_bg(col((sc.on_secondary_fixed & 0x00FF_FFFF) | 0xAD00_0000));
    t.set_action_fg(col(sc.secondary_fixed));
    t.set_outline(col(sc.outline));
}

/// The colour picker: ten seeds in four styles each, then Monochrome (`ColorButtons`).
fn swatch_rows(st: &Settings) -> ModelRc<SwatchItem> {
    let dynamic = dynamic_on(st) && platform::system_dynamic_keys().is_some();
    let seed: u32 = st.get("theme_color").parse().unwrap_or(theme::DEFAULT_SEED);
    let style: usize = st.get("palette_style").parse().unwrap_or(theme::STYLE_MONOCHROME);
    let mut rows = Vec::new();
    for c in theme::color_list() {
        for s in 0..theme::STYLE_MONOCHROME {
            let (a, b, d) = theme::swatch(c, s);
            rows.push(SwatchItem { c1: col(a), c2: col(b), c3: col(d), selected: !dynamic && seed == c && style == s });
        }
    }
    let (a, b, d) = theme::swatch(0xFF00_0000, theme::STYLE_MONOCHROME);
    rows.push(SwatchItem { c1: col(a), c2: col(b), c3: col(d), selected: !dynamic && style == theme::STYLE_MONOCHROME });
    model(rows)
}

fn swatch_seed_style(i: usize) -> (u32, usize) {
    let list = theme::color_list();
    if i >= list.len() * theme::STYLE_MONOCHROME {
        (0xFF00_0000, theme::STYLE_MONOCHROME)
    } else {
        (list[i / theme::STYLE_MONOCHROME], i % theme::STYLE_MONOCHROME)
    }
}

fn radio(key: &str, title: &str, on: bool) -> PrefItem {
    pref(key, 10, title, "", on, "")
}

fn show_page(ui: &App, sh: &Shared) {
    let top = sh.nav.lock().unwrap().last().cloned().unwrap_or_else(|| "home".into());
    match top.as_str() {
        "home" => ui.set_page(0),
        "templates" => {
            refresh_templates(ui, sh);
            ui.set_page(2);
        }
        "template-edit" => ui.set_page(3),
        "tasks" => {
            refresh_cmd_tasks(ui, sh);
            let name = sh.settings.lock().unwrap().selected().map(|t| t.name.clone()).unwrap_or_default();
            ui.set_template_name(name.into());
            ui.set_page(7);
        }
        "task-log" => {
            refresh_cmd_log(ui, sh);
            ui.set_page(8);
        }
        "cookies" => {
            refresh_cookies(ui, sh);
            ui.set_page(9);
        }
        id => {
            ui.set_settings_header(id == "settings");
            ui.set_battery_hint(id == "settings" && platform::battery_optimization_needed());
            ui.set_look_header(id == "look");
            ui.set_trouble_header(id == "trouble");
            if id == "look" {
                let st = sh.settings.lock().unwrap();
                ui.set_swatches(swatch_rows(&st));
                ui.set_sample_index((std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) % 4) as i32);
            }
            let lang = active_lang(&sh.settings.lock().unwrap());
            ui.set_prefs_title(i18n::tr(lang, page_title(id)).into());
            let mut items = pref_items(sh, id);
            if lang != "en" {
                for it in &mut items {
                    let t = it.title.to_string();
                    let d = it.desc.to_string();
                    let nt = i18n::tr(lang, &t);
                    if nt != t {
                        it.title = nt.into();
                    }
                    let nd = i18n::tr(lang, &d);
                    if nd != d {
                        it.desc = nd.into();
                    }
                }
            }
            ui.set_prefs(model(items));
            ui.set_page(1);
        }
    }
}

fn refresh_prefs(ui: &App, sh: &Shared) {
    if ui.get_page() == 1 {
        show_page(ui, sh);
    }
}

fn push_page(ui: &App, sh: &Shared, id: &str) {
    sh.nav.lock().unwrap().push(id.to_string());
    show_page(ui, sh);
}

fn refresh_templates(ui: &App, sh: &Shared) {
    let st = sh.settings.lock().unwrap();
    let checked = sh.tpl_checked.lock().unwrap();
    let rows: Vec<TemplateItem> = st
        .templates
        .iter()
        .map(|t| TemplateItem {
            id: t.id as i32,
            name: t.name.clone().into(),
            preview: t.template.lines().collect::<Vec<_>>().join("  ").into(),
            selected: t.id == st.selected_template,
            checked: checked.contains(&t.id),
        })
        .collect();
    let sel_cnt = rows.iter().filter(|r| r.checked).count();
    let all_sel = !rows.is_empty() && sel_cnt == rows.len();
    let sc: Vec<SharedString> = st.shortcuts.iter().map(|s| s.clone().into()).collect();
    ui.set_use_custom(st.use_custom_command);
    ui.set_templates(model(rows));
    ui.set_tpl_selected_count(sel_cnt as i32);
    ui.set_tpl_all_selected(all_sel);
    ui.set_user_shortcuts(model(sc));
    ui.set_template_name(st.selected().map(|t| t.name.clone()).unwrap_or_default().into());
}

fn shortcut_rows(template: &str) -> ModelRc<ShortcutItem> {
    let mut rows = Vec::new();
    let mut group = "";
    for (g, label, flag, info) in SHORTCUTS {
        if *g != group {
            group = g;
            rows.push(ShortcutItem { label: "".into(), flag: "".into(), group: (*g).into(), header: true, on: false, info: "".into() });
        }
        rows.push(ShortcutItem {
            label: (*label).into(),
            flag: (*flag).into(),
            group: (*g).into(),
            header: false,
            on: template_has(template, flag),
            info: (*info).into(),
        });
    }
    model(rows)
}

// ---------------------------------------------------------------- start

pub fn run(data: PathBuf, native: Option<PathBuf>) {
    let _ = std::fs::create_dir_all(&data);
    let settings = Settings::load(&data);
    let data_for_history = data.clone();
    let sh: Sh = Arc::new(Shared {
        engine: Engine { data: data.clone(), native },
        data,
        settings: Mutex::new(settings.clone()),
        ctls: Mutex::new(HashMap::new()),
        opts: Mutex::new(HashMap::new()),
        meta: Mutex::new(HashMap::new()),
        files: Mutex::new(HashMap::new()),
        fmt: Mutex::new(None),
        preset: Mutex::new(PresetEdit::default()),
        history: Mutex::new(History::load(&data_for_history)),
        hfilter: Mutex::new(Filter { extractor: -1, ..Default::default() }),
        hselected: Mutex::new(Default::default()),
        hmenu: Mutex::new(None),
        thumb_urls: Mutex::new(HashMap::new()),
        states: Mutex::new(HashMap::new()),
        order: Mutex::new(Vec::new()),
        infos: Mutex::new(HashMap::new()),
        next_id: AtomicI32::new(1),
        probe_gen: AtomicU32::new(0),
        playlist: Mutex::new(None),
        pl_chosen: Mutex::new(None),
        apk: Mutex::new(None),
        nav: Mutex::new(vec!["home".into()]),
        pending: Mutex::new(Pending::None),
        editing: Mutex::new(None),
        ytdlp_version: Mutex::new("…".into()),
        ytdlp_status: Mutex::new(String::new()),
        app_status: Mutex::new(String::new()),
        cmd_tasks: Mutex::new(HashMap::new()),
        cmd_ctls: Mutex::new(HashMap::new()),
        cmd_next_id: AtomicI32::new(1),
        editing_cookie: Mutex::new(None),
        sheet_urls: Mutex::new(Vec::new()),
        clip_urls: Mutex::new(Vec::new()),
        saved_sel: Mutex::new(None),
        tpl_checked: Mutex::new(std::collections::HashSet::new()),
        metered_once: std::sync::atomic::AtomicBool::new(false),
        prefetched: Mutex::new(HashMap::new()),
    });

    platform::notifications_init();
    let ui = App::new().expect("window");
    apply_theme(&ui, &settings);
    apply_language(&ui, &settings);
    ui.set_grid_view(settings.on("grid_view"));
    let welcome = settings.get("welcome_dialog").parse::<i32>().unwrap_or(1);
    if welcome > 0 {
        ui.set_welcome_can_hide(welcome > 1);
        ui.set_welcome_never(false);
        ui.set_welcome_open(true);
    }
    ui.set_tasks(model::<TaskItem>(vec![]));
    ui.set_templates(model::<TemplateItem>(vec![]));
    ui.set_cmd_tasks(model::<CmdTaskItem>(vec![]));
    ui.set_cookie_profiles(model::<CookieProfileItem>(vec![]));
    ui.set_clip_urls(model::<UrlCheckItem>(vec![]));
    ui.set_saved_urls(model::<UrlCheckItem>(vec![]));
    ui.set_menu_info(model::<ActionInfoRow>(vec![]));

    restore_backup(&ui, &sh);
    wire_theme(&ui, &sh);
    wire_navigation(&ui, &sh);
    wire_sheet(&ui, &sh);
    wire_tasks(&ui, &sh);
    wire_prefs(&ui, &sh);
    wire_templates(&ui, &sh);
    wire_cmd_tasks(&ui, &sh);
    wire_cookies(&ui, &sh);
    wire_playlist(&ui, &sh);
    wire_history(&ui, &sh);
    wire_formats(&ui, &sh);
    wire_confirm(&ui, &sh);
    wire_updates(&ui, &sh);

    {
        let weak = ui.as_weak();
        platform::set_back_handler(move || weak.upgrade().map(|ui| ui.invoke_handle_back()).unwrap_or(false));
    }

    // Seal's MainActivity: a link shared to the app (or opened with asena://) opens the download sheet.
    let share_timer = slint::Timer::default();
    {
        let weak = ui.as_weak();
        let cancel_sh = sh.clone();
        let quick_armed = std::cell::Cell::new(false);
        share_timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(700), move || {
            let Some(ui) = weak.upgrade() else { return };
            for id in platform::take_cancels() {
                cancel_task(&cancel_sh, &weak, id);
            }
            if let Some((u, c)) = platform::take_cookie_result() {
                if !u.is_empty() {
                    ui.set_cookie_edit_url(u.into());
                }
                if !c.is_empty() {
                    ui.set_cookie_edit_content(c.into());
                    toast(&ui, "Cookies captured");
                }
            }
            if let Some((k, p)) = platform::take_dir_picked() {
                if matches!(k.as_str(), "video_dir" | "audio_dir" | "custom_dir") {
                    cancel_sh.settings.lock().unwrap().set(&k, p.clone());
                    cancel_sh.save();
                    if ui.get_text_open() {
                        ui.set_text_value(p.into());
                    }
                    refresh_prefs(&ui, &cancel_sh);
                    toast(&ui, "Folder updated");
                }
            }
            if let Some((raw, quick)) = platform::take_shared_text() {
                match text::url_from_shared(&raw) {
                    Some(u) => {
                        if quick {
                            // QuickDownloadActivity: only the sheet, over the app the link came from
                            ui.set_quick_mode(true);
                            quick_armed.set(false);
                            *cancel_sh.nav.lock().unwrap() = vec!["home".into()];
                            show_page(&ui, &cancel_sh);
                        }
                        ui.set_pending_share(u.into());
                    }
                    None if quick => platform::move_to_back(),
                    None => toast(&ui, "Unable to match URL from shared content"),
                }
            }
            let pending = ui.get_pending_share();
            if !pending.is_empty() && ui.get_engine_ready() && ui.get_page() == 0 {
                ui.set_pending_share("".into());
                ui.set_url(pending.clone());
                ui.invoke_open_sheet(pending);
            }
            // The quick flow is over once its sheet (or a page it opened, such as format selection) closed and
            // nothing it raised is still asking: the app goes back behind, the download goes on with its notification.
            if ui.get_quick_mode() {
                if ui.get_sheet_open() || ui.get_page() != 0 {
                    quick_armed.set(true);
                } else if quick_armed.get()
                    && ui.get_pending_share().is_empty()
                    && !ui.get_notif_perm_open()
                    && !ui.get_metered_open()
                    && !ui.get_confirm_open()
                {
                    quick_armed.set(false);
                    platform::move_to_back();
                    ui.set_quick_mode(false);
                }
            }
        });
    }

    #[cfg(debug_assertions)]
    preview(&ui, &sh);

    let (weak, s2) = (ui.as_weak(), sh.clone());
    std::thread::spawn(move || bootstrap(weak, s2));
    ui.run().expect("event loop");
    drop(share_timer);
    sh.save();
}

#[cfg(debug_assertions)]
fn preview(ui: &App, sh: &Sh) {
    match std::env::var("ASENA_PREVIEW").as_deref() {
        Ok("sheet") => {
            ui.set_url("https://www.youtube.com/watch?v=jNQXAC9IVRw".into());
            ui.invoke_open_sheet("https://www.youtube.com/watch?v=jNQXAC9IVRw".into());
        }
        Ok("update") => {
            ui.set_update_state(2);
            ui.set_update_version("0.2.0".into());
            ui.set_update_notes("fix: downloads keep going".into());
            ui.set_update_popup(true);
        }
        Ok(p) if p.starts_with("page:") => {
            let mut n = sh.nav.lock().unwrap();
            for id in p[5..].split('/') {
                n.push(id.to_string());
            }
            drop(n);
            show_page(ui, sh);
        }
        Ok("history") => ui.invoke_hist_open(),
        Ok("tasks") => {
            let rows = vec![
                TaskItem { id: 1, title: "Sample running download".into(), uploader: "Some Channel".into(), duration: "3:42".into(), detail: "Downloading · 42.0% · 2.1MiB/s · ETA 00:12".into(), progress: 0.42, state: RUNNING, thumb: Image::default(), has_thumb: false, is_audio: false },
                TaskItem { id: 2, title: "Finished one".into(), uploader: "Other".into(), duration: "10:01".into(), detail: "Finished".into(), progress: 1.0, state: DONE, thumb: Image::default(), has_thumb: false, is_audio: true },
                TaskItem { id: 3, title: "Failed one".into(), uploader: "".into(), duration: "".into(), detail: "Video unavailable".into(), progress: 0.1, state: FAILED, thumb: Image::default(), has_thumb: false, is_audio: false },
            ];
            ui.set_tasks(model(rows));
            refresh_queue_summary(ui);
        }
        _ => {}
    }
}

fn wire_theme(ui: &App, sh: &Sh) {
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_pick_swatch(move |i| {
        let ui = weak.unwrap();
        let (seed, style) = swatch_seed_style(i as usize);
        {
            let mut st = s.settings.lock().unwrap();
            st.set("theme_color", seed.to_string());
            st.set("palette_style", style.to_string());
            st.set("dynamic_color", "0");
        }
        s.save();
        let st = s.settings.lock().unwrap().clone();
        apply_theme(&ui, &st);
        ui.set_swatches(swatch_rows(&st));
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_theme_changed(move || {
        let st = s.settings.lock().unwrap().clone();
        apply_theme(&weak.unwrap(), &st);
    });
}

fn wire_navigation(ui: &App, sh: &Sh) {
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_open_page(move |id| push_page(&weak.unwrap(), &s, &id));
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_go_back(move || {
        let ui = weak.unwrap();
        {
            let mut n = s.nav.lock().unwrap();
            if n.len() > 1 {
                n.pop();
            }
        }
        s.save();
        show_page(&ui, &s);
    });
    ui.on_docs(|| platform::open_url("https://github.com/yt-dlp/yt-dlp#usage-and-options"));
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_subdir_save(move || {
        let ui = weak.unwrap();
        {
            let mut st = s.settings.lock().unwrap();
            st.set("sub-directory", if ui.get_subdir_website() { "1" } else { "0" });
            st.set("subdirectory_playlist_title", if ui.get_subdir_playlist() { "1" } else { "0" });
        }
        s.save();
        ui.set_subdir_open(false);
        refresh_prefs(&ui, &s);
    });
    let weak = ui.as_weak();
    ui.on_sb_chip(move |cat| {
        let ui = weak.unwrap();
        let cat = cat.to_string();
        let next = if cat == "default" || cat == "all" {
            cat
        } else {
            let cur = ui.get_sb_value().to_string();
            let cleaned: Vec<&str> = cur
                .split(',')
                .map(|x| x.trim())
                .filter(|x| !x.is_empty() && *x != "all" && *x != "default")
                .collect();
            if cleaned.iter().any(|x| *x == cat) {
                cleaned.join(",")
            } else if cleaned.is_empty() {
                cat
            } else {
                format!("{},{cat}", cleaned.join(","))
            }
        };
        ui.set_sb_value(next.into());
    });
    ui.on_sb_docs(|| platform::open_url("https://github.com/yt-dlp/yt-dlp#sponsorblock-options"));
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_sb_save(move || {
        let ui = weak.unwrap();
        let v = ui.get_sb_value().trim().to_string();
        s.settings.lock().unwrap().set("sponsorblock_categories", v);
        s.save();
        ui.set_sb_open(false);
        refresh_prefs(&ui, &s);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_welcome_dismiss(move || {
        let ui = weak.unwrap();
        let never = ui.get_welcome_never();
        {
            let mut st = s.settings.lock().unwrap();
            let cur = st.get("welcome_dialog").parse::<i32>().unwrap_or(1);
            st.set("welcome_dialog", if never { "0".into() } else { (cur + 1).to_string() });
        }
        s.save();
        ui.set_welcome_open(false);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_welcome_settings(move || {
        let ui = weak.unwrap();
        ui.invoke_welcome_dismiss();
        push_page(&ui, &s, "settings");
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_toggle_view(move || {
        let ui = weak.unwrap();
        let next = s.settings.lock().unwrap().toggle("grid_view");
        s.save();
        ui.set_grid_view(next);
    });
}

// ---------------------------------------------------------------- download sheet

/// Tries each candidate until one downloads and decodes. Returns the file and the URL that worked.
fn fetch_thumb_any(sh: &Shared, urls: &[String]) -> Option<(PathBuf, String)> {
    for u in urls {
        if let Some(p) = fetch_thumb(sh, u) {
            if Image::load_from_path(&p).is_ok() {
                return Some((p, u.clone()));
            }
            let _ = std::fs::remove_file(&p);
        }
    }
    None
}

fn fetch_thumb(sh: &Shared, url: &str) -> Option<PathBuf> {
    if url.is_empty() {
        return None;
    }
    let name = url.bytes().fold(5381u64, |h, b| h.wrapping_mul(33) ^ b as u64);
    let path = sh.data.join("thumbs").join(format!("{name:x}.jpg"));
    if path.exists() || update::download(url, &path, |_| {}).is_ok() {
        Some(path)
    } else {
        None
    }
}

/// Seal's `Config.downloadType` ordinals: Audio 0, Video 1, Playlist 2, Command 3.
fn set_sheet_type(ui: &App, t: i32) {
    ui.set_dl_type(t);
    ui.set_opt_audio(t == 0);
    ui.set_opt_playlist(t == 2);
    ui.set_opt_custom(t == 3);
    if t == 2 {
        ui.set_use_fmt(false);
    }
}

fn refresh_sheet(ui: &App, sh: &Sh) {
    let st = sh.settings.lock().unwrap();
    ui.set_preset_desc(
        match ui.get_dl_type() {
            0 => audio_preset_text(&st),
            1 => video_preset_text(&st),
            2 => "Download automatically using your format preferences".into(),
            _ => String::new(),
        }
        .into(),
    );
    ui.set_opt_subs(st.on("subtitle"));
    ui.set_opt_thumb(st.on("thumbnail"));
    ui.set_has_cookie_profiles(!st.cookie_profiles.is_empty());
    ui.set_opt_cookies(st.on("use_cookies"));
    ui.set_template_name(st.selected().map(|t| t.name.clone()).unwrap_or_default().into());
    drop(st);
    refresh_cookies(ui, sh);
}

/// `Action.FetchPlaylist`: a playlist goes to the selection page, a single video to the format page.
fn fetch_playlist(ui: &App, sh: &Sh, url: &str) {
    ui.set_sheet_loading(true);
    ui.set_sheet_error("".into());
    let gen = sh.probe_gen.fetch_add(1, Ordering::SeqCst) + 1;
    let (weak, s, url) = (ui.as_weak(), sh.clone(), url.to_string());
    std::thread::spawn(move || {
        let prefs = Prefs::from_settings(&s.settings.lock().unwrap(), &s.data);
        let res = s.engine.probe(&url, &prefs);
        if s.probe_gen.load(Ordering::SeqCst) != gen {
            return;
        }
        ui_do(&weak, move |ui| {
            ui.set_sheet_loading(false);
            match res {
                Err(e) => ui.set_sheet_error(e.into()),
                Ok(info) => {
                    ui.set_sheet_open(false);
                    if info.is_playlist && info.count > 0 {
                        open_playlist(ui, &s, &url, info);
                    } else {
                        open_formats(ui, &s, &url, false);
                    }
                }
            }
        });
    });
}

fn dedup_urls(raw: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for u in text::find_urls(raw, false) {
        if seen.insert(u.clone()) {
            out.push(u);
        }
    }
    out
}

fn refresh_input_chips(ui: &App, sh: &Shared) {
    let url = ui.get_input_url().trim().to_string();
    let st = sh.settings.lock().unwrap();
    let can_save = !url.is_empty() && !st.saved_links.iter().any(|s| s == &url);
    ui.set_input_can_save(can_save);
    ui.set_has_saved_urls(!st.saved_links.is_empty());
}

fn refresh_clip_urls(ui: &App, sh: &Shared) {
    let list = sh.clip_urls.lock().unwrap();
    let rows: Vec<UrlCheckItem> = list.iter().map(|(u, sel)| UrlCheckItem { url: u.clone().into(), selected: *sel }).collect();
    let any = list.iter().any(|(_, sel)| *sel);
    let all = !list.is_empty() && list.iter().all(|(_, sel)| *sel);
    ui.set_clip_url_count(list.len() as i32);
    ui.set_clip_urls(model(rows));
    ui.set_clip_any_selected(any);
    ui.set_clip_all_selected(all);
}

fn refresh_saved_urls(ui: &App, sh: &Shared) {
    let sel = *sh.saved_sel.lock().unwrap();
    let links = sh.settings.lock().unwrap().saved_links.clone();
    let rows: Vec<UrlCheckItem> = links
        .iter()
        .enumerate()
        .map(|(i, u)| UrlCheckItem { url: u.clone().into(), selected: sel == Some(i) })
        .collect();
    ui.set_has_saved_urls(!links.is_empty());
    ui.set_saved_urls(model(rows));
    ui.set_saved_has_sel(sel.map(|i| i < links.len()).unwrap_or(false));
    if links.is_empty() {
        ui.set_saved_url_open(false);
    }
}

fn proceed_with_urls(ui: &App, s: &Sh, urls: Vec<String>) {
    let urls: Vec<String> = urls.into_iter().map(|u| u.trim().to_string()).filter(|u| !u.is_empty()).collect();
    if urls.is_empty() {
        toast(ui, "The link cannot be empty");
        return;
    }
    *s.sheet_urls.lock().unwrap() = urls.clone();
    ui.set_url(urls[0].clone().into());
    refresh_templates(ui, s);
    if !s.settings.lock().unwrap().on("configure") {
        ui.set_sheet_open(false);
        for u in &urls {
            begin_download(ui, s, u, None, None);
        }
        return;
    }
    let multi = urls.len() > 1;
    ui.set_sheet_multi(multi);
    ui.set_sheet_input(false);
    // Config: the saved type (only when "Use previous selection") and format selection
    {
        let st = s.settings.lock().unwrap();
        let prev = st.get("download_type_init") == "Use previous selection";
        let t = st.get("download_type").parse::<i32>().unwrap_or(1);
        ui.set_dl_types4(st.use_custom_command);
        ui.set_use_fmt(!multi && st.on("format_selection"));
        drop(st);
        if multi {
            set_sheet_type(ui, if t == 0 { 0 } else { 1 });
        } else {
            set_sheet_type(ui, if prev { t } else { -1 });
        }
    }
    ui.set_extra_open(false);
    ui.set_sheet_loading(false);
    ui.set_sheet_error("".into());
    refresh_sheet(ui, s);
    ui.set_sheet_open(true);
    prefetch_for_sheet(ui, s);
}

fn wire_sheet(ui: &App, sh: &Sh) {
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_open_sheet(move |url| {
        let ui = weak.unwrap();
        let url = url.trim().to_string();
        if url.is_empty() {
            let clip_list = platform::paste_text().map(|c| dedup_urls(&c)).unwrap_or_default();
            *s.clip_urls.lock().unwrap() = clip_list.into_iter().map(|u| (u, true)).collect();
            refresh_clip_urls(&ui, &s);
            ui.set_input_url("".into());
            refresh_input_chips(&ui, &s);
            ui.set_sheet_multi(false);
            ui.set_sheet_input(true);
            ui.set_sheet_loading(false);
            ui.set_sheet_error("".into());
            ui.set_sheet_open(true);
            return;
        }
        proceed_with_urls(&ui, &s, vec![url]);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_input_url_changed(move || refresh_input_chips(&weak.unwrap(), &s));

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_input_paste_first(move || {
        let ui = weak.unwrap();
        let first = s.clip_urls.lock().unwrap().first().map(|(u, _)| u.clone());
        if let Some(u) = first {
            ui.set_input_url(u.into());
            refresh_input_chips(&ui, &s);
        }
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_input_open_multi(move || {
        let ui = weak.unwrap();
        {
            let mut list = s.clip_urls.lock().unwrap();
            for (_, sel) in list.iter_mut() {
                *sel = true;
            }
        }
        refresh_clip_urls(&ui, &s);
        ui.set_multi_url_open(true);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_input_save_or_open(move || {
        let ui = weak.unwrap();
        let url = ui.get_input_url().trim().to_string();
        let can_save = {
            let mut st = s.settings.lock().unwrap();
            if !url.is_empty() && !st.saved_links.iter().any(|x| x == &url) {
                st.saved_links.push(url);
                true
            } else {
                false
            }
        };
        if can_save {
            s.save();
            refresh_input_chips(&ui, &s);
        } else {
            *s.saved_sel.lock().unwrap() = None;
            refresh_saved_urls(&ui, &s);
            ui.set_saved_url_open(true);
        }
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_input_proceed(move || {
        let ui = weak.unwrap();
        let url = ui.get_input_url().to_string();
        proceed_with_urls(&ui, &s, vec![url]);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_clip_url_toggle(move |i| {
        let ui = weak.unwrap();
        if let Some((_, sel)) = s.clip_urls.lock().unwrap().get_mut(i as usize) {
            *sel = !*sel;
        }
        refresh_clip_urls(&ui, &s);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_clip_url_toggle_all(move || {
        let ui = weak.unwrap();
        {
            let mut list = s.clip_urls.lock().unwrap();
            let all = !list.is_empty() && list.iter().all(|(_, sel)| *sel);
            for (_, sel) in list.iter_mut() {
                *sel = !all;
            }
        }
        refresh_clip_urls(&ui, &s);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_clip_url_confirm(move || {
        let ui = weak.unwrap();
        let picked: Vec<String> = s
            .clip_urls
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, sel)| *sel)
            .map(|(u, _)| u.clone())
            .collect();
        ui.set_multi_url_open(false);
        proceed_with_urls(&ui, &s, picked);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_saved_url_select(move |i| {
        let ui = weak.unwrap();
        *s.saved_sel.lock().unwrap() = Some(i as usize);
        refresh_saved_urls(&ui, &s);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_saved_url_remove(move |i| {
        let ui = weak.unwrap();
        let idx = i as usize;
        {
            let mut st = s.settings.lock().unwrap();
            if idx < st.saved_links.len() {
                st.saved_links.remove(idx);
            }
        }
        *s.saved_sel.lock().unwrap() = None;
        s.save();
        refresh_saved_urls(&ui, &s);
        refresh_input_chips(&ui, &s);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_saved_url_confirm(move || {
        let ui = weak.unwrap();
        let picked = s
            .saved_sel
            .lock()
            .unwrap()
            .and_then(|i| s.settings.lock().unwrap().saved_links.get(i).cloned());
        ui.set_saved_url_open(false);
        if let Some(u) = picked {
            proceed_with_urls(&ui, &s, vec![u]);
        }
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_close_sheet(move || {
        s.probe_gen.fetch_add(1, Ordering::SeqCst);
        // a prefetch nobody will read: its thread finishes into a slot that is dropped with it
        s.prefetched.lock().unwrap().clear();
        *s.pl_chosen.lock().unwrap() = None;
        let ui = weak.unwrap();
        ui.set_sheet_input(false);
        ui.set_sheet_multi(false);
        ui.set_sheet_loading(false);
        ui.set_sheet_error("".into());
        ui.set_sheet_open(false);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_sheet_type(move |t| {
        let ui = weak.unwrap();
        set_sheet_type(&ui, t);
        refresh_sheet(&ui, &s);
        prefetch_for_sheet(&ui, &s);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_sheet_mode(move |m| {
        let ui = weak.unwrap();
        ui.set_use_fmt(m);
        refresh_sheet(&ui, &s);
        prefetch_for_sheet(&ui, &s);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_sheet_chip(move |key| {
        let ui = weak.unwrap();
        s.settings.lock().unwrap().toggle(&key);
        s.save();
        refresh_sheet(&ui, &s);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_sheet_template_pick(move || {
        open_template_picker(&weak.unwrap(), &s);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_sheet_template_edit(move || {
        let ui = weak.unwrap();
        let tpl = s.settings.lock().unwrap().selected().cloned();
        if let Some(t) = tpl {
            open_cmd_tpl_dialog(&ui, &s, Some(t));
        }
    });

    // Preset ⋮ → the quick settings dialog of the current type
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_sheet_preset_edit(move || {
        let ui = weak.unwrap();
        let st = s.settings.lock().unwrap().clone();
        let mut e = PresetEdit {
            video_format: st.idx("video_format", settings::VIDEO_FORMATS),
            video_res: st.idx("video_quality", settings::VIDEO_QUALITY),
            custom: st.get("custom_audio_preset") == "1",
            format: st.get("audio_format_preferred").parse().unwrap_or(0),
            convert: st.on("audio_convert"),
            convert_format: st.idx("audio_convert_format", settings::AUDIO_CONVERT),
            quality: st.get("audio_quality").parse().unwrap_or(0),
        };
        e.quality = e.quality.min(5);
        match ui.get_dl_type() {
            1 => {
                ui.set_vq_format(e.video_format as i32 + 1);
                ui.set_vq_res(settings::VIDEO_QUALITY[e.video_res.min(7)].into());
                *s.preset.lock().unwrap() = e;
                ui.set_vq_open(true);
            }
            0 => {
                ui.set_aq_custom(e.custom);
                ui.set_aq_editing(false);
                *s.preset.lock().unwrap() = e;
                refresh_audio_preset(&ui, &s);
                ui.set_aq_open(true);
            }
            _ => {}
        }
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_vq_pick_res(move || {
        let ui = weak.unwrap();
        *s.pending.lock().unwrap() = Pending::Sheet("vq_res".into());
        open_choice(&ui, "vq_res", "Video resolution", settings::VIDEO_QUALITY, &ui.get_vq_res());
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_vq_save(move || {
        let ui = weak.unwrap();
        let res = settings::VIDEO_QUALITY.iter().position(|o| *o == ui.get_vq_res().as_str()).unwrap_or(0);
        {
            let mut st = s.settings.lock().unwrap();
            st.set("video_format", settings::VIDEO_FORMATS[(ui.get_vq_format() as usize).clamp(1, 2) - 1]);
            st.set("video_quality", settings::VIDEO_QUALITY[res]);
        }
        s.save();
        ui.set_vq_open(false);
        refresh_sheet(&ui, &s);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_aq_pick_format(move || {
        let ui = weak.unwrap();
        *s.pending.lock().unwrap() = Pending::Sheet("aq_format".into());
        open_choice(&ui, "aq_format", "Audio format", AUDIO_FORMATS, &ui.get_aq_format());
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_aq_pick_quality(move || {
        let ui = weak.unwrap();
        *s.pending.lock().unwrap() = Pending::Sheet("aq_quality".into());
        open_choice(&ui, "aq_quality", "Audio quality", AUDIO_QUALITY, &ui.get_aq_quality());
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_aq_save(move || {
        let ui = weak.unwrap();
        let mut e = s.preset.lock().unwrap().clone();
        e.custom = ui.get_aq_custom();
        {
            let mut st = s.settings.lock().unwrap();
            st.set("custom_audio_preset", if e.custom { "1" } else { "0" });
            st.set("audio_quality", e.quality.to_string());
            st.set("audio_format_preferred", e.format.to_string());
            st.set("audio_convert", if e.convert { "1" } else { "0" });
            st.set("audio_convert_format", settings::AUDIO_CONVERT[e.convert_format.min(1)]);
        }
        s.save();
        ui.set_aq_open(false);
        ui.set_aq_editing(false);
        refresh_sheet(&ui, &s);
    });

    // Continue / Download / Start
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_sheet_go(move || sheet_go(&weak.unwrap(), &s));
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_sheet_retry(move || sheet_go(&weak.unwrap(), &s));
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_sheet_copy_error(move || {
        let ui = weak.unwrap();
        let url = ui.get_url().to_string();
        let report = format!("Asena {}\nyt-dlp {}\nURL: {}\n{}", crate::APP_VERSION, s.engine.ytdlp_version().unwrap_or_default(), url, ui.get_sheet_error());
        platform::copy_text(&report);
        toast(&ui, "Error report copied to clipboard");
    });
}

/// The three buttons of `ActionButtons`: save the config, then Start (command), Continue (fetch) or Download.
fn sheet_go(ui: &App, s: &Sh) {
    let allow_cell = s.settings.lock().unwrap().on("cellular");
    let once = s.metered_once.swap(false, Ordering::SeqCst);
    if !allow_cell && !once && platform::is_metered_network() {
        ui.set_metered_open(true);
        return;
    }
    if let Some(chosen) = s.pl_chosen.lock().unwrap().take() {
        let Some((url, info)) = s.playlist.lock().unwrap().take() else { return };
        let t = ui.get_dl_type();
        {
            let mut st = s.settings.lock().unwrap();
            st.set("download_type", t.to_string());
        }
        s.save();
        ui.set_sheet_open(false);
        ui.set_sheet_multi(false);
        ui.set_page(0);
        begin_download(ui, s, &url, Some(info), Some(chosen));
        return;
    }
    let urls = {
        let v = s.sheet_urls.lock().unwrap().clone();
        if v.is_empty() {
            let u = ui.get_url().trim().to_string();
            if u.is_empty() { Vec::new() } else { vec![u] }
        } else {
            v
        }
    };
    let t = ui.get_dl_type();
    if urls.is_empty() || t < 0 || (!ui.get_sheet_multi() && t == 3 && !ui.get_dl_types4()) {
        return;
    }
    {
        let mut st = s.settings.lock().unwrap();
        st.set("download_type", t.to_string());
        if !ui.get_sheet_multi() {
            st.set("format_selection", if ui.get_use_fmt() { "1" } else { "0" });
        }
    }
    s.save();
    if urls.len() > 1 {
        ui.set_sheet_open(false);
        ui.set_sheet_multi(false);
        for u in &urls {
            begin_download(ui, s, u, None, None);
        }
        return;
    }
    let url = &urls[0];
    match t {
        3 => {
            ui.set_sheet_open(false);
            begin_download(ui, s, url, None, None);
        }
        2 => fetch_playlist(ui, s, url),
        _ if ui.get_use_fmt() => open_formats(ui, s, url, t == 0),
        _ => {
            ui.set_sheet_open(false);
            begin_download(ui, s, url, None, None);
        }
    }
}

fn refresh_audio_preset(ui: &App, sh: &Sh) {
    let e = sh.preset.lock().unwrap().clone();
    let mut tmp = sh.settings.lock().unwrap().clone();
    tmp.set("custom_audio_preset", "1");
    tmp.set("audio_quality", e.quality.to_string());
    tmp.set("audio_format_preferred", e.format.to_string());
    tmp.set("audio_convert", if e.convert { "1" } else { "0" });
    tmp.set("audio_convert_format", settings::AUDIO_CONVERT[e.convert_format.min(1)]);
    ui.set_aq_desc(audio_preset_text(&tmp).into());
    ui.set_aq_format(
        if e.convert {
            AUDIO_FORMATS[2 + e.convert_format.min(1)]
        } else {
            match e.format {
                1 => "OPUS",
                2 => "M4A",
                _ => "Not specified (default)",
            }
        }
        .into(),
    );
    ui.set_aq_quality(AUDIO_QUALITY[e.quality.min(5)].into());
}

fn choice_desc(key: &str, option: &str) -> &'static str {
    match (key, option) {
        ("video_format", "Legacy") => "Prefer MP4(H.264) formats for sharing to other apps",
        ("video_format", "Quality") => "Prefer AV1, VP9 or H.265 formats for watching in compatible apps",
        _ => "",
    }
}

fn choice_body(key: &str) -> &'static str {
    match key {
        "video_quality" => "Limit the video quality when multiple are present",
        _ => "",
    }
}

/// Seal's SealDialog with radio rows: icon, centred title, dividers, Cancel and Confirm.
fn open_choice(ui: &App, key: &str, title: &str, options: &[&str], current: &str) {
    ui.set_choice_title(title.into());
    ui.set_choice_instant(key == "download_type_init");
    ui.set_choice_body(choice_body(key).into());
    match pref_icon("", key).and_then(load_icon) {
        Some(img) => {
            ui.set_choice_icon(img);
            ui.set_choice_has_icon(true);
        }
        None => ui.set_choice_has_icon(false),
    }
    ui.set_choice_options(model(
        options
            .iter()
            .map(|o| crate::ChoiceOption { title: (*o).into(), desc: choice_desc(key, o).into() })
            .collect(),
    ));
    ui.set_choice_index(options.iter().position(|o| o.eq_ignore_ascii_case(current)).map(|i| i as i32).unwrap_or(0));
    ui.set_choice_open(true);
}

// ---------------------------------------------------------------- tasks

fn entry_json<'a>(info: Option<&'a Info>, n: usize) -> Option<&'a serde_json::Value> {
    info?.video.entries.as_ref()?.get(n.checked_sub(1)?)
}

fn entry_title(info: Option<&Info>, n: usize) -> Option<String> {
    entry_json(info, n)?.get("title")?.as_str().map(String::from)
}

fn recount_selected(ui: &App) {
    let m = ui.get_pl_entries();
    ui.set_pl_selected((0..m.row_count()).filter(|&i| m.row_data(i).map(|e| e.selected).unwrap_or(false)).count() as i32);
}

/// PlaylistSelectionPage.kt: choose which videos of a playlist to download.
fn open_playlist(ui: &App, sh: &Sh, url: &str, info: Info) {
    let rows: Vec<PlaylistEntry> = info
        .video
        .entries
        .iter()
        .flatten()
        .enumerate()
        .map(|(i, v)| PlaylistEntry {
            index: (i + 1) as i32,
            title: v.get("title").and_then(|t| t.as_str()).map(String::from).unwrap_or_else(|| (i + 1).to_string()).into(),
            author: v
                .get("channel")
                .or_else(|| v.get("uploader"))
                .and_then(|a| a.as_str())
                .map(String::from)
                .unwrap_or_else(|| info.uploader.clone())
                .into(),
            thumb: Image::default(),
            has_thumb: false,
            selected: false,
        })
        .collect();
    ui.set_pl_desc(format!("Select videos to download from the playlist \"{}\"", info.title).into());
    ui.set_pl_entries(model(rows));
    ui.set_pl_selected(0);
    ui.set_page(4);
    // the thumbnails arrive one by one
    let thumbs: Vec<(usize, Vec<String>)> = info
        .video
        .entries
        .iter()
        .flatten()
        .enumerate()
        .map(|(i, v)| (i, engine::thumbnail_candidates_json(v)))
        .filter(|(_, c)| !c.is_empty())
        .collect();
    *sh.playlist.lock().unwrap() = Some((url.to_string(), info));
    let (weak, s) = (ui.as_weak(), sh.clone());
    std::thread::spawn(move || {
        for (i, u) in thumbs {
            let Some((path, _)) = fetch_thumb_any(&s, &u) else { continue };
            ui_do(&weak, move |ui| {
                if let Ok(img) = Image::load_from_path(&path) {
                    let m = ui.get_pl_entries();
                    if let Some(mut e) = m.row_data(i) {
                        e.thumb = img;
                        e.has_thumb = true;
                        m.set_row_data(i, e);
                    }
                }
            });
        }
    });
}

fn wire_playlist(ui: &App, sh: &Sh) {
    let weak = ui.as_weak();
    ui.on_pl_toggle(move |index| {
        let ui = weak.unwrap();
        let m = ui.get_pl_entries();
        if let Some(mut e) = m.row_data((index - 1) as usize) {
            e.selected = !e.selected;
            m.set_row_data((index - 1) as usize, e);
        }
        recount_selected(&ui);
    });
    let weak = ui.as_weak();
    ui.on_pl_select_all(move || {
        let ui = weak.unwrap();
        let m = ui.get_pl_entries();
        let all = ui.get_pl_selected() as usize == m.row_count() && m.row_count() != 0;
        for i in 0..m.row_count() {
            if let Some(mut e) = m.row_data(i) {
                e.selected = !all;
                m.set_row_data(i, e);
            }
        }
        recount_selected(&ui);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_pl_close(move || {
        *s.playlist.lock().unwrap() = None;
        weak.unwrap().set_page(0);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_pl_download(move || {
        let ui = weak.unwrap();
        let m = ui.get_pl_entries();
        let chosen: Vec<usize> = (0..m.row_count()).filter_map(|i| m.row_data(i)).filter(|e| e.selected).map(|e| e.index as usize).collect();
        if chosen.is_empty() {
            return;
        }
        *s.pl_chosen.lock().unwrap() = Some(chosen);
        // Seal PlaylistSelectionPage.kt: opens ConfigurePagePlaylistVariant (Video/Audio Preset)
        ui.set_sheet_input(false);
        ui.set_sheet_multi(true);
        ui.set_use_fmt(false);
        set_sheet_type(&ui, 1);
        ui.set_extra_open(false);
        ui.set_sheet_loading(false);
        ui.set_sheet_error("".into());
        refresh_sheet(&ui, &s);
        ui.set_sheet_open(true);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_pl_range(move || {
        let ui = weak.unwrap();
        let (count, title) = {
            let g = s.playlist.lock().unwrap();
            match g.as_ref() {
                Some((_, i)) => (i.count, i.title.clone()),
                None => return,
            }
        };
        ui.set_range_from("1".into());
        ui.set_range_to(count.to_string().into());
        ui.set_range_body(format!("Specify the range of videos to download from the playlist \"{title}\" (from 1 to {count}).").into());
        ui.set_range_error(false);
        ui.set_range_open(true);
    });
    let weak = ui.as_weak();
    ui.on_range_confirmed(move || {
        let ui = weak.unwrap();
        let m = ui.get_pl_entries();
        let count = m.row_count();
        let parse = |v: SharedString| v.trim().parse::<usize>().ok().filter(|n| (1..=count).contains(n));
        match (parse(ui.get_range_from()), parse(ui.get_range_to())) {
            (Some(a), Some(b)) if a <= b => {
                for i in 0..count {
                    if let Some(mut e) = m.row_data(i) {
                        e.selected = (a..=b).contains(&(i + 1));
                        m.set_row_data(i, e);
                    }
                }
                recount_selected(&ui);
                ui.set_range_open(false);
            }
            _ => {
                ui.set_range_error(true);
                toast(&ui, "Invalid index range");
            }
        }
    });
    let weak = ui.as_weak();
    ui.on_range_dismissed(move || weak.unwrap().set_range_open(false));
}

/// Seal: the configure dialog edits the DownloadPreferences of this one download.
fn sheet_prefs(ui: &App, st: &Settings, data: &std::path::Path) -> Prefs {
    let mut prefs = Prefs::from_settings(st, data);
    prefs.extract_audio = ui.get_opt_audio();
    prefs.download_playlist = ui.get_opt_playlist();
    prefs.download_subtitle = ui.get_opt_subs();
    prefs.embed_subtitle = ui.get_opt_subs();
    prefs.merge_to_mkv = ui.get_opt_subs() || st.on("merge_to_mkv");
    prefs.create_thumbnail = ui.get_opt_thumb();
    prefs.sponsor_block = ui.get_opt_sponsor();
    prefs
}

/// Starts the `video_info` that "Continue" in the download sheet will need, as soon as the sheet shows the link:
/// on a phone most of a YouTube fetch is QuickJS solving the player's challenge, and this runs it while the
/// user is still choosing. Keyed by the exact yt-dlp arguments, so a later call only reuses an identical fetch.
fn prefetch_for_sheet(ui: &App, sh: &Sh) {
    let urls = sh.sheet_urls.lock().unwrap().clone();
    if urls.len() != 1 || ui.get_sheet_input() || ui.get_dl_type() == 2 || ui.get_opt_custom() {
        return;
    }
    let st = sh.settings.lock().unwrap().clone();
    let prefs = if ui.get_use_fmt() {
        let mut p = Prefs::from_settings(&st, &sh.data);
        p.extract_audio = ui.get_dl_type() == 0;
        p
    } else {
        sheet_prefs(ui, &st, &sh.data)
    };
    let key = engine::video_info_args(&urls[0], &prefs, None).join("\u{1f}");
    let slot: InfoSlot = Arc::new((Mutex::new(None), Condvar::new()));
    {
        let mut m = sh.prefetched.lock().unwrap();
        if m.contains_key(&key) {
            return;
        }
        m.insert(key, slot.clone());
    }
    let (s, url) = (sh.clone(), urls[0].clone());
    std::thread::spawn(move || {
        let res = s.engine.video_info(&url, &prefs, None);
        *slot.0.lock().unwrap() = Some(res);
        slot.1.notify_all();
    });
}

/// `Engine::video_info`, served by a matching prefetch when there is one (waiting for it if it is still running).
fn video_info_cached(sh: &Sh, url: &str, prefs: &Prefs, idx: Option<usize>) -> Result<VideoInfo, String> {
    if idx.is_none() {
        let key = engine::video_info_args(url, prefs, None).join("\u{1f}");
        let slot = sh.prefetched.lock().unwrap().remove(&key);
        if let Some(slot) = slot {
            let waited = std::time::Instant::now();
            let mut res = slot.0.lock().unwrap();
            while res.is_none() {
                res = slot.1.wait(res).unwrap();
            }
            #[cfg(target_os = "android")]
            log::info!("video_info served by the prefetch, waited {:?}", waited.elapsed());
            #[cfg(not(target_os = "android"))]
            let _ = waited;
            return res.take().unwrap();
        }
    }
    sh.engine.video_info(url, prefs, idx)
}

fn begin_download(ui: &App, sh: &Sh, url: &str, info: Option<Info>, items: Option<Vec<usize>>) {
    if !platform::storage_ok() {
        platform::request_storage();
        ui.set_sheet_open(false);
        toast(ui, "Allow \"All files access\" for Asena, then download again.");
        return;
    }
    if sh.settings.lock().unwrap().on("notification") && !platform::notifications_permitted() {
        ui.set_notif_perm_open(true);
    }
    let st = sh.settings.lock().unwrap().clone();
    let prefs = sheet_prefs(ui, &st, &sh.data);
    let custom = ui.get_opt_custom().then(|| st.selected().map(|t| t.template.clone())).flatten();
    let _ = std::fs::create_dir_all(sh.data.join("tmp"));

    // Seal downloads a playlist as one task per item (`playlistItem`), a link otherwise.
    let is_playlist = info.as_ref().map(|i| i.is_playlist).unwrap_or(false);
    let jobs: Vec<usize> = match (&items, &custom, prefs.download_playlist && is_playlist) {
        (Some(chosen), None, _) if !chosen.is_empty() => chosen.clone(),
        (None, None, true) => (1..=info.as_ref().map(|i| i.count).unwrap_or(1).max(1)).collect(),
        _ => vec![0],
    };
    let total = info.as_ref().map(|i| i.count).unwrap_or(jobs.len());
    let thumb = info.as_ref().and_then(|i| fetch_thumb_any(sh, &engine::thumbnail_candidates(&i.video))).and_then(|(p, _)| Image::load_from_path(&p).ok());
    let m = ui.get_tasks();
    let vm = m.as_any().downcast_ref::<VecModel<TaskItem>>().expect("task model");
    for item in jobs.into_iter().rev() {
        let id = sh.next_id.fetch_add(1, Ordering::SeqCst);
        let opts = DlOpts {
            url: url.to_string(),
            prefs: prefs.clone(),
            custom: custom.clone(),
            playlist_url: if item > 0 { url.to_string() } else { String::new() },
            playlist_item: item,
            path_file: sh.data.join("tmp").join(format!("task-{id}.txt")).to_string_lossy().into_owned(),
        };
        let _ = std::fs::remove_file(&opts.path_file);
        let is_audio = opts.prefs.extract_audio;
        sh.opts.lock().unwrap().insert(id, opts);
        let base = info.as_ref().map(|i| i.title.clone()).unwrap_or_default();
        let title = match (item, base.is_empty()) {
            (0, true) => url.to_string(),
            (0, false) => base,
            (n, _) => entry_title(info.as_ref(), n).unwrap_or_else(|| format!("{base} · {n}/{total}")),
        };
        let uploader = info.as_ref().map(|i| i.uploader.clone()).unwrap_or_default();
        sh.meta.lock().unwrap().insert(id, Meta { url: url.to_string(), title: if item == 0 { title.clone() } else { String::new() }, uploader: uploader.clone() });
        vm.insert(
            0,
            TaskItem {
                id,
                title: title.into(),
                uploader: uploader.into(),
                duration: if item == 0 { info.as_ref().map(|i| i.duration.clone()).unwrap_or_default() } else { String::new() }.into(),
                detail: "Enqueued".into(),
                progress: 0.0,
                state: ENQUEUED,
                has_thumb: thumb.is_some(),
                thumb: thumb.clone().unwrap_or_default(),
                is_audio,
            },
        );
        sh.states.lock().unwrap().insert(id, DState::Idle);
        sh.order.lock().unwrap().push(id);
    }
    ui.set_url("".into());
    ui.set_toast("".into());
    save_backup(sh, ui);
    pump(sh, &ui.as_weak());
}

/// How a download state looks in the list: (UI state, text under the card, progress).
fn row_for(st: &DState) -> (i32, String, f32) {
    match st {
        DState::Idle | DState::ReadyWithInfo => (ENQUEUED, "Enqueued".into(), 0.0),
        DState::FetchingInfo => (FETCHING, "Fetching video info".into(), 0.0),
        DState::Running { progress, text } => (RUNNING, if text.is_empty() { "Downloading".into() } else { text.clone() }, progress.max(0.0)),
        DState::Canceled { progress, .. } => (CANCELED, "Canceled".into(), progress.unwrap_or(0.0).max(0.0)),
        DState::Error { message, .. } => (FAILED, message.clone(), 0.0),
        DState::Completed { .. } => (DONE, "Finished".into(), 1.0),
    }
}

/// Everything about an unfinished task that survives a restart (Seal's `encodeTaskListBackup`).
#[derive(serde::Serialize, serde::Deserialize)]
struct Backup {
    id: i32,
    state: DState,
    opts: DlOpts,
    url: String,
    title: String,
    uploader: String,
    duration: String,
    info: Option<VideoInfo>,
}

fn save_backup(sh: &Shared, ui: &App) {
    refresh_queue_summary(ui);
    let m = ui.get_tasks();
    let rows: Vec<TaskItem> = (0..m.row_count()).filter_map(|i| m.row_data(i)).collect();
    let order = sh.order.lock().unwrap().clone();
    let states = sh.states.lock().unwrap();
    let opts = sh.opts.lock().unwrap();
    let meta = sh.meta.lock().unwrap();
    let infos = sh.infos.lock().unwrap();
    let mut out = Vec::new();
    for id in order {
        let (Some(state), Some(o)) = (states.get(&id), opts.get(&id)) else { continue };
        if matches!(state, DState::Completed { .. }) {
            continue;
        }
        let row = rows.iter().find(|t| t.id == id);
        let mt = meta.get(&id).cloned().unwrap_or_default();
        out.push(Backup {
            id,
            state: state.clone(),
            opts: o.clone(),
            url: mt.url,
            title: row.map(|t| t.title.to_string()).unwrap_or(mt.title),
            uploader: row.map(|t| t.uploader.to_string()).unwrap_or(mt.uploader),
            duration: row.map(|t| t.duration.to_string()).unwrap_or_default(),
            info: infos.get(&id).cloned(),
        });
    }
    if let Ok(j) = serde_json::to_string(&out) {
        let _ = std::fs::write(sh.data.join("tasks.json"), j);
    }
}

/// `enqueueFromBackup`: unfinished tasks come back as canceled, ready to be resumed.
fn restore_backup(ui: &App, sh: &Sh) {
    let Ok(text) = std::fs::read_to_string(sh.data.join("tasks.json")) else { return };
    let Ok(list) = serde_json::from_str::<Vec<Backup>>(&text) else { return };
    let m = ui.get_tasks();
    let Some(vm) = m.as_any().downcast_ref::<VecModel<TaskItem>>() else { return };
    for b in list {
        let st = queue::from_backup(&b.state);
        let (ui_state, detail, progress) = row_for(&st);
        sh.next_id.fetch_max(b.id + 1, Ordering::SeqCst);
        sh.order.lock().unwrap().push(b.id);
        sh.states.lock().unwrap().insert(b.id, st);
        let is_audio = b.opts.prefs.extract_audio;
        sh.opts.lock().unwrap().insert(b.id, b.opts);
        sh.meta.lock().unwrap().insert(b.id, Meta { url: b.url, title: b.title.clone(), uploader: b.uploader.clone() });
        if let Some(i) = b.info {
            sh.infos.lock().unwrap().insert(b.id, i);
        }
        vm.push(TaskItem {
            id: b.id,
            title: b.title.into(),
            uploader: b.uploader.into(),
            duration: b.duration.into(),
            detail: detail.into(),
            progress,
            state: ui_state,
            thumb: Image::default(),
            has_thumb: false,
            is_audio,
        });
    }
    refresh_queue_summary(ui);
}

fn task_title(sh: &Shared, id: i32) -> String {
    sh.meta.lock().unwrap().get(&id).map(|m| if m.title.is_empty() { m.url.clone() } else { m.title.clone() }).unwrap_or_default()
}

fn notifications_on(sh: &Shared) -> bool {
    sh.settings.lock().unwrap().on("notification") && platform::notifications_permitted()
}

/// What Seal's DownloaderV2 tells NotificationUtil when a task changes state.
fn notify_state(sh: &Shared, id: i32, st: &DState) {
    match st {
        DState::Canceled { .. } => platform::notify_cancel(id),
        DState::Completed { path } if notifications_on(sh) => {
            let text = if path.is_some() { "Download finished. Tap to open." } else { "Finished" };
            platform::notify_finish(id, &task_title(sh, id), text, path.as_deref().unwrap_or(""));
        }
        DState::Error { action, message } if notifications_on(sh) => {
            let text = if *action == Action::FetchInfo { "Could not fetch video info" } else { "Could not download file" };
            platform::notify_error(id, &task_title(sh, id), text, message);
        }
        _ => {}
    }
}

/// Moves a task to a new state, shows it, saves the backup and lets the queue look for more work.
fn set_state(sh: &Sh, weak: &Weak<App>, id: i32, st: DState) {
    sh.states.lock().unwrap().insert(id, st.clone());
    notify_state(sh, id, &st);
    let (ui_state, detail, progress) = row_for(&st);
    if let DState::Completed { path: Some(p) } = &st {
        sh.files.lock().unwrap().insert(id, p.clone());
    }
    let s = sh.clone();
    let w = weak.clone();
    ui_do(weak, move |ui| {
        with_task(ui, id, |t| {
            t.state = ui_state;
            t.detail = detail.into();
            t.progress = progress;
        });
        save_backup(&s, ui);
        pump(&s, &w);
    });
}

/// `doYourWork`: start what the queue rules allow. Runs on the UI thread.
fn pump(sh: &Sh, weak: &Weak<App>) {
    // App.startService / stopService: the foreground service lives while something is running
    let working = sh.states.lock().unwrap().values().filter(|s| s.is_working()).count();
    platform::service(working > 0);
    loop {
        let next = {
            let order = sh.order.lock().unwrap();
            let states = sh.states.lock().unwrap();
            let view: Vec<(i32, &DState)> = order.iter().filter_map(|id| states.get(id).map(|s| (*id, s))).collect();
            queue::next_to_work(&view)
        };
        let Some((id, step)) = next else { return };
        match step {
            queue::Step::Prepare => start_prepare(sh, weak, id),
            queue::Step::Download => start_download(sh, weak, id),
        }
    }
}

fn new_ctl(sh: &Sh, id: i32) -> Arc<TaskCtl> {
    let ctl = Arc::new(TaskCtl::default());
    sh.ctls.lock().unwrap().insert(id, ctl.clone());
    ctl
}

fn progress_events(weak: &Weak<App>, sh: &Sh, id: i32) -> impl FnMut(Ev) {
    let (w, s) = (weak.clone(), sh.clone());
    let mut stage = String::from("Downloading");
    let mut last = -1.0f32;
    move |ev| match ev {
        Ev::Stage(t) => {
            stage = t.clone();
            s.states.lock().unwrap().insert(id, DState::Running { progress: last.max(0.0), text: t.clone() });
            ui_do(&w, move |ui| with_task(ui, id, |r| r.detail = t.into()));
        }
        Ev::Progress { pct, speed, eta } => {
            if (pct - last).abs() < 0.004 && pct < 1.0 {
                return;
            }
            last = pct;
            let text = format!("{stage} · {:.1}% · {speed} · ETA {eta}", pct * 100.0);
            s.states.lock().unwrap().insert(id, DState::Running { progress: pct, text: text.clone() });
            if notifications_on(&s) {
                platform::notify_progress(id, &task_title(&s, id), (pct * 100.0) as i32, &text);
            }
            ui_do(&w, move |ui| {
                with_task(ui, id, |r| {
                    r.progress = pct;
                    r.detail = text.into();
                })
            });
        }
    }
}

/// `Task.prepare`: a custom command runs right away, anything else first reads the link's info.
fn start_prepare(sh: &Sh, weak: &Weak<App>, id: i32) {
    let Some(opts) = sh.opts.lock().unwrap().get(&id).cloned() else { return };
    let ctl = new_ctl(sh, id);
    if opts.custom.is_some() {
        sh.states.lock().unwrap().insert(id, DState::Running { progress: 0.0, text: String::new() });
        let (s, w) = (sh.clone(), weak.clone());
        // the state change is shown without calling pump again: we are inside it
        if let Some(ui) = weak.upgrade() {
            with_task(&ui, id, |t| t.state = RUNNING);
        }
        std::thread::spawn(move || {
            let result = s.engine.download(&opts, None, &ctl, progress_events(&w, &s, id));
            finish_download(&s, &w, id, &ctl, &opts, result, false);
        });
        return;
    }
    sh.states.lock().unwrap().insert(id, DState::FetchingInfo);
    if let Some(ui) = weak.upgrade() {
        with_task(&ui, id, |t| {
            t.state = FETCHING;
            t.detail = "Fetching video info".into();
        });
    }
    let (s, w) = (sh.clone(), weak.clone());
    std::thread::spawn(move || {
        let idx = (opts.playlist_item > 0).then_some(opts.playlist_item);
        let res = video_info_cached(&s, &opts.url, &opts.prefs, idx);
        if ctl.cancelled.load(Ordering::SeqCst) {
            return; // cancel_task already moved the state
        }
        match res {
            Ok(info) => {
                let found = fetch_thumb_any(&s, &engine::thumbnail_candidates(&info));
                if let Some((_, u)) = &found {
                    s.thumb_urls.lock().unwrap().insert(id, u.clone());
                }
                let thumb = found.map(|(p, _)| p);
                let title = info.title.clone();
                let uploader = info.uploader.clone().or(info.channel.clone()).unwrap_or_default();
                let duration = info.duration.map(|d| engine::clock(d as u64)).unwrap_or_default();
                s.infos.lock().unwrap().insert(id, info);
                if let Some(m) = s.meta.lock().unwrap().get_mut(&id) {
                    m.title = title.clone();
                    m.uploader = uploader.clone();
                }
                let (s2, w2) = (s.clone(), w.clone());
                ui_do(&w, move |ui| {
                    with_task(ui, id, |t| {
                        t.title = title.into();
                        t.uploader = uploader.into();
                        t.duration = duration.into();
                        if let Some(img) = thumb.and_then(|p| Image::load_from_path(&p).ok()) {
                            t.thumb = img;
                            t.has_thumb = true;
                        }
                    });
                    s2.states.lock().unwrap().insert(id, DState::ReadyWithInfo);
                    save_backup(&s2, ui);
                    pump(&s2, &w2);
                });
            }
            Err(e) => set_state(&s, &w, id, DState::Error { action: Action::FetchInfo, message: e }),
        }
    });
}

/// `Task.download`.
fn start_download(sh: &Sh, weak: &Weak<App>, id: i32) {
    let Some(opts) = sh.opts.lock().unwrap().get(&id).cloned() else { return };
    let info = sh.infos.lock().unwrap().get(&id).cloned();
    let ctl = new_ctl(sh, id);
    sh.states.lock().unwrap().insert(id, DState::Running { progress: 0.0, text: String::new() });
    if let Some(ui) = weak.upgrade() {
        with_task(&ui, id, |t| {
            t.state = RUNNING;
            t.detail = "Downloading".into();
        });
    }
    let (s, w) = (sh.clone(), weak.clone());
    std::thread::spawn(move || {
        let result = s.engine.download(&opts, info.as_ref(), &ctl, progress_events(&w, &s, id));
        finish_download(&s, &w, id, &ctl, &opts, result, false);
    });
}

/// `insertInfoIntoDownloadHistory`: every file the download produced, unless Incognito is on.
fn record_history(sh: &Shared, id: i32, opts: &DlOpts) {
    if sh.settings.lock().unwrap().on("private_mode") {
        return;
    }
    let Ok(text) = std::fs::read_to_string(&opts.path_file) else { return };
    let info = sh.infos.lock().unwrap().get(&id).cloned();
    let mut paths: Vec<&str> = Vec::new();
    for l in text.lines().filter(|l| !l.trim().is_empty()) {
        if !paths.contains(&l) {
            paths.push(l);
        }
    }
    let mut h = sh.history.lock().unwrap();
    for p in paths {
        h.add(Entry {
            id: 0,
            title: info.as_ref().map(|i| i.title.clone()).unwrap_or_else(|| task_title(sh, id)),
            author: info.as_ref().and_then(|i| i.uploader.clone().or(i.channel.clone())).unwrap_or_default(),
            url: info.as_ref().and_then(|i| i.original_url.clone().or(i.webpage_url.clone())).unwrap_or_else(|| opts.url.clone()),
            thumbnail: sh.thumb_urls.lock().unwrap().get(&id).cloned().or_else(|| info.as_ref().and_then(|i| engine::thumbnail_candidates(i).into_iter().next())).unwrap_or_default(),
            path: p.to_string(),
            extractor: info.as_ref().and_then(|i| i.extractor_key.clone()).unwrap_or_else(|| "Unknown".into()),
        });
    }
    h.save(&sh.data);
}

fn finish_download(sh: &Sh, weak: &Weak<App>, id: i32, ctl: &TaskCtl, opts: &DlOpts, result: Result<(), String>, _x: bool) {
    sh.ctls.lock().unwrap().remove(&id);
    if ctl.cancelled.load(Ordering::SeqCst) {
        return; // cancel_task already moved the state
    }
    let path = std::fs::read_to_string(&opts.path_file).ok().and_then(|t| t.lines().last().map(String::from));
    if result.is_ok() {
        record_history(sh, id, opts);
    }
    let st = match result {
        Ok(()) => DState::Completed { path },
        Err(e) => DState::Error { action: Action::Download, message: e },
    };
    set_state(sh, weak, id, st);
}

/// `cancelImpl`
fn cancel_task(sh: &Sh, weak: &Weak<App>, id: i32) {
    let cur = sh.states.lock().unwrap().get(&id).cloned();
    let Some(next) = cur.as_ref().and_then(queue::cancel_to) else { return };
    if cur.as_ref().map(|c| c.is_working()).unwrap_or(false) {
        if let Some(c) = sh.ctls.lock().unwrap().get(&id) {
            c.cancel();
        }
    }
    set_state(sh, weak, id, next);
}

/// `restartImpl`
fn restart_task(sh: &Sh, weak: &Weak<App>, id: i32) {
    let cur = sh.states.lock().unwrap().get(&id).cloned();
    if let Some(next) = cur.as_ref().and_then(queue::restart_to) {
        set_state(sh, weak, id, next);
    }
}

/// The audio preset dialog edits a copy; Save writes it to the settings.
#[derive(Default, Clone)]
struct PresetEdit {
    custom: bool,
    /// 0 any, 1 opus, 2 m4a
    format: usize,
    convert: bool,
    /// 0 mp3, 1 m4a
    convert_format: usize,
    /// 0 best .. 5 lowest
    quality: usize,
    video_format: usize,
    video_res: usize,
}

const AUDIO_QUALITY: &[&str] = &["Best quality", "192 Kbps", "128 Kbps", "64 Kbps", "32 Kbps", "Lowest bitrate"];
const AUDIO_FORMATS: &[&str] = &["OPUS", "M4A", "Convert to mp3", "Convert to m4a"];

fn video_preset_text(st: &settings::Settings) -> String {
    if st.on("format_sorting") && !st.get("sorting_fields").is_empty() {
        return st.get("sorting_fields");
    }
    let f = if st.idx("video_format", settings::VIDEO_FORMATS) == 1 { "Quality" } else { "Legacy" };
    let res = settings::VIDEO_QUALITY.get(st.idx("video_quality", settings::VIDEO_QUALITY)).copied().unwrap_or("Best quality");
    format!("Prefer {f}, {res}")
}

fn audio_preset_text(st: &settings::Settings) -> String {
    if st.on("format_sorting") && !st.get("sorting_fields").is_empty() {
        return st.get("sorting_fields");
    }
    if st.get("custom_audio_preset") != "1" {
        return "Best quality".into();
    }
    if st.on("audio_convert") {
        return format!("Convert to {}", st.get("audio_convert_format").to_uppercase());
    }
    let fmt = match st.get("audio_format_preferred").as_str() {
        "2" => Some("Prefer M4A"),
        "1" => Some("Prefer OPUS"),
        _ => None,
    };
    let q = AUDIO_QUALITY[st.get("audio_quality").parse::<usize>().unwrap_or(0).min(5)];
    [fmt, Some(q)].into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// Everything the format page needs while it is open.
struct FormatCtx {
    url: String,
    info: VideoInfo,
    sel: Selection,
    title: String,
    /// Subtitle codes chosen, and the ones offered (suggested first, then the rest).
    subs_chosen: Vec<String>,
    suggested: Vec<(String, String)>,
    others: Vec<(String, String)>,
    duration: f64,
    audio: bool,
    clip_start: u64,
    clip_end: u64,
}

/// Parses seconds (`90`) or `mm:ss` (`1:30`) or `hh:mm:ss` (`1:02:03`).
fn parse_timestamp(s: &str) -> Option<u64> {
    let parts: Vec<&str> = s.trim().split(':').collect();
    match parts.as_slice() {
        [sec] => sec.parse::<u64>().ok(),
        [m, s] => Some(m.parse::<u64>().ok()?.checked_mul(60)?.checked_add(s.parse::<u64>().ok()?)?),
        [h, m, s] => Some(
            h.parse::<u64>().ok()?
                .checked_mul(3600)?
                .checked_add(m.parse::<u64>().ok()?.checked_mul(60)?)?
                .checked_add(s.parse::<u64>().ok()?)?,
        ),
        _ => None,
    }
}

fn cell_for(f: &crate::engine::Format, index: usize, selected: bool, role: i32, duration: f64) -> FormatCell {
    let (l1, l2) = f.lines(duration);
    FormatCell {
        index: index as i32,
        title: if f.format.is_empty() { f.id.clone() } else { f.format.clone() }.into(),
        l1: l1.into(),
        l2: l2.into(),
        video: f.has_video(),
        audio: f.has_audio(),
        selected,
        role,
    }
}

/// Section numbers the UI sends back: 0 suggested, 1 audio only, 2 video only, 3 video + audio.
fn format_lines(c: &FormatCtx, audio_mode: bool) -> Vec<FormatLine> {
    let empty = FormatCell { index: 0, title: "".into(), l1: "".into(), l2: "".into(), video: false, audio: false, selected: false, role: 0 };
    let line = |kind, text: &str, action: String, role, section| FormatLine { kind, text: text.into(), action: action.into(), role, section, a: empty.clone(), b: empty.clone(), has_b: false };
    let mut out = Vec::new();
    let sel = &c.sel;
    if !sel.suggested.is_empty() {
        out.push(line(0, "Suggested", String::new(), 0, 0));
        let size: f64 = sel.suggested.iter().map(|f| f.file_size.unwrap_or(f.tbr.unwrap_or(0.0) * c.duration * 125.0)).sum();
        let title = sel.suggested.iter().map(|f| f.format.clone()).collect::<Vec<_>>().join(" + ");
        let mut l = line(2, "", String::new(), 0, 0);
        l.a = FormatCell {
            index: 0,
            title: title.into(),
            l1: format!("{}", history::file_size_text(size as u64)).into(),
            l2: [c.info.ext.clone().unwrap_or_default().to_uppercase()].join(" ").into(),
            video: sel.suggested.iter().any(|f| f.has_video()),
            audio: sel.suggested.iter().any(|f| f.has_audio()),
            selected: sel.suggested_selected,
            role: 0,
        };
        out.push(l);
    }
    let section = |out: &mut Vec<FormatLine>, title: &str, role: i32, sec: i32, list: &[crate::engine::Format], limit: usize, picked: &dyn Fn(usize) -> bool| {
        if list.is_empty() {
            return;
        }
        let action = if limit < list.len() { format!("Show all {} items", list.len()) } else { String::new() };
        out.push(line(0, title, action, role, sec));
        let shown = list.len().min(limit);
        for pair in (0..shown).collect::<Vec<_>>().chunks(2) {
            let mut l = line(1, "", String::new(), role, sec);
            l.a = cell_for(&list[pair[0]], pair[0], picked(pair[0]), role, c.duration);
            if let Some(j) = pair.get(1) {
                l.b = cell_for(&list[*j], *j, picked(*j), role, c.duration);
                l.has_b = true;
            }
            out.push(l);
        }
    };
    section(&mut out, "Audio", 1, 1, &sel.audio_only, sel.limit_audio_only, &|i| sel.sel_audio_only.contains(&i));
    if !audio_mode {
        section(&mut out, "Video only", 2, 2, &sel.video_only, sel.limit_video_only, &|i| sel.sel_video_only == Some(i));
    }
    section(&mut out, "Video", 0, 3, &sel.video_audio, sel.limit_video_audio, &|i| sel.sel_video_audio == Some(i));
    if !audio_mode && !sel.audio_only.is_empty() && !sel.video_only.is_empty() {
        let mut l = line(3, "ABS_HINT", String::new(), 0, 0);
        l.text = "Video-only formats have no sound. Pick one together with an audio format and Asena will merge them.".into();
        out.push(l);
    }
    out
}

fn refresh_formats(ui: &App, sh: &Sh) {
    let g = sh.fmt.lock().unwrap();
    let Some(c) = g.as_ref() else { return };
    ui.set_fmt_lines(model(format_lines(c, c.audio)));
    ui.set_fmt_can_download(c.sel.can_download());
    ui.set_fmt_title(if c.title.is_empty() { c.info.title.clone() } else { c.title.clone() }.into());
    ui.set_fmt_author(c.info.uploader.clone().or(c.info.channel.clone()).unwrap_or_default().into());
    ui.set_fmt_duration(if c.duration > 0.0 { engine::clock(c.duration as u64) } else { String::new() }.into());
    ui.set_fmt_can_split(c.info.chapters.as_ref().map(|v| !v.is_empty()).unwrap_or(false));
    let chips: Vec<SubChip> = c.suggested.iter().map(|(code, name)| SubChip { code: code.clone().into(), name: name.clone().into(), selected: c.subs_chosen.contains(code) }).collect();
    ui.set_fmt_subs(model(chips));
}

/// `FetchFormats` then the format page: reads the link's info (with its formats) and opens the page.
fn open_formats(ui: &App, sh: &Sh, url: &str, audio: bool) {
    ui.set_sheet_loading(true);
    ui.set_sheet_error("".into());
    ui.set_sheet_open(true);
    let gen = sh.probe_gen.fetch_add(1, Ordering::SeqCst) + 1;
    let (weak, s, url) = (ui.as_weak(), sh.clone(), url.to_string());
    std::thread::spawn(move || {
        let mut prefs = Prefs::from_settings(&s.settings.lock().unwrap(), &s.data);
        prefs.extract_audio = audio;
        let res = video_info_cached(&s, &url, &prefs, None);
        if s.probe_gen.load(Ordering::SeqCst) != gen {
            return;
        }
        let thumb = res.as_ref().ok().and_then(|i| fetch_thumb_any(&s, &engine::thumbnail_candidates(i))).map(|(p, _)| p);
        ui_do(&weak, move |ui| {
            ui.set_sheet_loading(false);
            match res {
                Err(e) => ui.set_sheet_error(e.into()),
                Ok(info) => {
                    let all = info.all_formats();
                    if all.is_empty() {
                        ui.set_sheet_error("This link has no formats to choose from".into());
                        return;
                    }
                    let st = s.settings.lock().unwrap().clone();
                    // downloadSubtitle: start with the languages that match the saved pattern
                    let (sug, oth) = info.subtitle_langs();
                    let chosen: Vec<String> = if st.on("subtitle") {
                        let pat = st.get("sub_lang");
                        let re: Vec<regex::Regex> = pat.split(',').filter_map(|p| regex::Regex::new(&format!("^(?:{})$", p.trim())).ok()).collect();
                        sug.iter().chain(oth.iter()).filter(|(k, _)| re.iter().any(|r| r.is_match(k))).map(|(k, _)| k.clone()).collect()
                    } else {
                        Vec::new()
                    };
                    let merge = !audio && st.on("multi_audio_stream");
                    let duration = info.duration.unwrap_or(0.0);
                    let dur_u = duration.round().max(0.0) as u64;
                    let chapters = info.chapters.as_ref().map(|c| c.len() as i32).unwrap_or(0);
                    *s.fmt.lock().unwrap() = Some(FormatCtx {
                        url: url.clone(),
                        sel: Selection::new(all, info.suggested(), merge),
                        info,
                        title: String::new(),
                        subs_chosen: chosen,
                        suggested: sug,
                        others: oth,
                        duration,
                        audio,
                        clip_start: 0,
                        clip_end: dur_u,
                    });
                    ui.set_fmt_can_clip(st.on("clip_video") && dur_u > 0);
                    ui.set_fmt_clipping(false);
                    ui.set_fmt_splitting(false);
                    ui.set_fmt_chapter_count(chapters);
                    ui.set_fmt_clip_start(engine::clock(0).into());
                    ui.set_fmt_clip_end(engine::clock(dur_u).into());
                    ui.set_fmt_clip_start_frac(0.0);
                    ui.set_fmt_clip_end_frac(1.0);
                    ui.set_fmt_clip_label(format!("{} / {}", engine::clock(0), engine::clock(dur_u)).into());
                    match thumb.and_then(|p| Image::load_from_path(&p).ok()) {
                        Some(img) => {
                            ui.set_fmt_thumb(img);
                            ui.set_fmt_has_thumb(true);
                        }
                        None => ui.set_fmt_has_thumb(false),
                    }
                    ui.set_sheet_open(false);
                    refresh_formats(ui, &s);
                    ui.set_page(6);
                }
            }
        });
    });
}

fn wire_formats(ui: &App, sh: &Sh) {
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_fmt_click(move |sec, i| {
        if let Some(c) = s.fmt.lock().unwrap().as_mut() {
            let i = i as usize;
            match sec {
                0 => c.sel.click_suggested(),
                1 => c.sel.click_audio_only(i),
                2 => c.sel.click_video_only(i),
                _ => c.sel.click_video_audio(i),
            }
        }
        refresh_formats(&weak.unwrap(), &s);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_fmt_copy(move |sec, i| {
        let ui = weak.unwrap();
        let url = s.fmt.lock().unwrap().as_ref().and_then(|c| {
            let list = match sec { 1 => &c.sel.audio_only, 2 => &c.sel.video_only, _ => &c.sel.video_audio };
            list.get(i as usize).map(|f| f.url.clone())
        });
        if let Some(u) = url.filter(|u| !u.is_empty()) {
            platform::copy_text(&u);
            toast(&ui, "Link copied to clipboard");
        }
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_fmt_show_all(move |sec| {
        if let Some(c) = s.fmt.lock().unwrap().as_mut() {
            match sec {
                1 => c.sel.limit_audio_only = usize::MAX,
                2 => c.sel.limit_video_only = usize::MAX,
                _ => c.sel.limit_video_audio = usize::MAX,
            }
        }
        refresh_formats(&weak.unwrap(), &s);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_fmt_close(move || {
        *s.fmt.lock().unwrap() = None;
        weak.unwrap().set_page(0);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_fmt_thumbnail(move || {
        let ui = weak.unwrap();
        if ui.get_fmt_has_thumb() {
            ui.set_fmt_thumb_open(true);
        } else if let Some(c) = s.fmt.lock().unwrap().as_ref() {
            if let Some(u) = engine::thumbnail_candidates(&c.info).first() {
                platform::open_url(u);
            }
        }
    });
    let s = sh.clone();
    ui.on_fmt_thumb_open_url(move || {
        if let Some(c) = s.fmt.lock().unwrap().as_ref() {
            if let Some(u) = engine::thumbnail_candidates(&c.info).first() {
                platform::open_url(u);
            }
        }
    });
    let weak = ui.as_weak();
    ui.on_fmt_clip_toggle(move || {
        let ui = weak.unwrap();
        let next = !ui.get_fmt_clipping();
        ui.set_fmt_clipping(next);
        if next {
            ui.set_fmt_splitting(false);
        }
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_fmt_clip_drag(move |sf, ef| {
        let ui = weak.unwrap();
        let mut g = s.fmt.lock().unwrap();
        let Some(c) = g.as_mut() else { return };
        let max_dur = c.duration.round().max(1.0) as u64;
        let mut start = ((sf.clamp(0.0, 1.0) as f64) * max_dur as f64).round() as u64;
        let mut end = ((ef.clamp(0.0, 1.0) as f64) * max_dur as f64).round() as u64;
        if start >= end {
            if end < max_dur { end = start + 1; } else { start = end.saturating_sub(1); }
        }
        c.clip_start = start;
        c.clip_end = end;
        ui.set_fmt_clip_start(engine::clock(start).into());
        ui.set_fmt_clip_end(engine::clock(end).into());
        ui.set_fmt_clip_label(format!("{} / {}", engine::clock(start), engine::clock(end)).into());
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_fmt_clip_save(move || {
        let ui = weak.unwrap();
        let Some(start) = parse_timestamp(&ui.get_fmt_clip_start()) else {
            return toast(&ui, "Invalid time range");
        };
        let Some(end) = parse_timestamp(&ui.get_fmt_clip_end()) else {
            return toast(&ui, "Invalid time range");
        };
        let mut g = s.fmt.lock().unwrap();
        let Some(c) = g.as_mut() else { return };
        let max_dur = c.duration.round().max(0.0) as u64;
        if start >= end || (max_dur > 0 && end > max_dur) {
            return toast(&ui, "Invalid time range");
        }
        c.clip_start = start;
        c.clip_end = end;
        let denom = max_dur.max(1) as f32;
        ui.set_fmt_clip_start_frac((start as f32 / denom).clamp(0.0, 1.0));
        ui.set_fmt_clip_end_frac((end as f32 / denom).clamp(0.0, 1.0));
        ui.set_fmt_clip_start(engine::clock(start).into());
        ui.set_fmt_clip_end(engine::clock(end).into());
        ui.set_fmt_clip_label(format!("{} / {}", engine::clock(start), engine::clock(end)).into());
        ui.set_fmt_clip_dialog_open(false);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_fmt_rename(move || {
        let ui = weak.unwrap();
        let cur = s.fmt.lock().unwrap().as_ref().map(|c| if c.title.is_empty() { c.info.title.clone() } else { c.title.clone() }).unwrap_or_default();
        *s.pending.lock().unwrap() = Pending::Rename;
        ui.set_text_title("Rename".into());
        ui.set_text_multiline(false);
        ui.set_text_can_browse(false);
        ui.set_text_body("".into());
        ui.set_text_label("Title".into());
        ui.set_text_suffix("".into());
        ui.set_text_error("".into());
        ui.set_text_hint("".into());
        ui.set_text_mono(false);
        ui.set_text_extras(false);
        if let Some(img) = load_icon("outlined_edit") {
            ui.set_text_icon(img);
            ui.set_text_has_icon(true);
        }
        ui.set_text_value(cur.into());
        ui.set_text_open(true);
    });
    let weak = ui.as_weak();
    ui.on_fmt_split(move || {
        let ui = weak.unwrap();
        let next = !ui.get_fmt_splitting();
        ui.set_fmt_splitting(next);
        if next {
            ui.set_fmt_clipping(false);
        }
    });

    // subtitles: the chips of the suggested ones, and the dialog with all of them
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_fmt_sub(move |code| {
        if let Some(c) = s.fmt.lock().unwrap().as_mut() {
            let code = code.to_string();
            if let Some(p) = c.subs_chosen.iter().position(|x| *x == code) {
                c.subs_chosen.remove(p);
            } else {
                c.subs_chosen.push(code);
            }
        }
        refresh_formats(&weak.unwrap(), &s);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_fmt_subs_all(move || {
        let ui = weak.unwrap();
        ui.set_subs_search("".into());
        refresh_subs_dialog(&ui, &s);
        ui.set_subs_open(true);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_subs_toggle(move |code| {
        if let Some(c) = s.fmt.lock().unwrap().as_mut() {
            let code = code.to_string();
            if let Some(p) = c.subs_chosen.iter().position(|x| *x == code) {
                c.subs_chosen.remove(p);
            } else {
                c.subs_chosen.push(code);
            }
        }
        refresh_subs_dialog(&weak.unwrap(), &s);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_subs_search_edited(move || refresh_subs_dialog(&weak.unwrap(), &s));
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_subs_confirm(move || {
        let ui = weak.unwrap();
        ui.set_subs_open(false);
        refresh_formats(&ui, &s);
    });
    let weak = ui.as_weak();
    ui.on_subs_dismiss(move || weak.unwrap().set_subs_open(false));

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_fmt_download(move || {
        let ui = weak.unwrap();
        let Some(c) = s.fmt.lock().unwrap().take() else { return };
        enqueue_with_formats(&ui, &s, c);
        ui.set_page(0);
    });
}

/// The dialog lists the suggested languages first, then the others; chosen ones come to the top.
fn refresh_subs_dialog(ui: &App, sh: &Sh) {
    let g = sh.fmt.lock().unwrap();
    let Some(c) = g.as_ref() else { return };
    let q = ui.get_subs_search().to_lowercase();
    let all: Vec<&(String, String)> = c.suggested.iter().chain(c.others.iter()).collect();
    ui.set_subs_searchable(all.len() > 5);
    let mut rows: Vec<&&(String, String)> = all
        .iter()
        .filter(|(k, n)| q.is_empty() || k.to_lowercase().contains(&q) || n.to_lowercase().contains(&q))
        .collect();
    rows.sort_by_key(|(k, _)| !c.subs_chosen.contains(k)); // sortedWithSelection: chosen first, stable
    ui.set_subs_all(model(rows.iter().map(|(k, n)| SubChip { code: k.clone().into(), name: n.clone().into(), selected: c.subs_chosen.contains(k) }).collect()));
}

/// `TaskFactory.createWithConfigurations`: the task starts as ReadyWithInfo, since the info is in hand.
fn enqueue_with_formats(ui: &App, sh: &Sh, c: FormatCtx) {
    let st = sh.settings.lock().unwrap().clone();
    let mut prefs = Prefs::from_settings(&st, &sh.data);
    let (id_str, merge, audio_only) = c.sel.format_id();
    prefs.format_id = id_str;
    prefs.merge_audio_stream = merge;
    prefs.extract_audio = c.audio || audio_only;
    prefs.new_title = c.title.clone();
    if ui.get_fmt_clipping() && c.clip_start < c.clip_end {
        prefs.video_clips = vec![(c.clip_start, c.clip_end)];
    }
    if ui.get_fmt_splitting() {
        prefs.split_by_chapter = true;
    }
    if !c.subs_chosen.is_empty() {
        prefs.download_subtitle = true;
        let auto = c.subs_chosen.iter().any(|k| c.others.iter().any(|(o, _)| o == k) && !c.suggested.iter().any(|(s, _)| s == k));
        prefs.auto_subtitle = auto || prefs.auto_subtitle;
        prefs.subtitle_language = c.subs_chosen.join(",");
    }
    let id = sh.next_id.fetch_add(1, Ordering::SeqCst);
    let _ = std::fs::create_dir_all(sh.data.join("tmp"));
    let opts = DlOpts {
        url: c.info.original_url.clone().unwrap_or(c.url.clone()),
        prefs,
        custom: None,
        playlist_url: String::new(),
        playlist_item: 0,
        path_file: sh.data.join("tmp").join(format!("task-{id}.txt")).to_string_lossy().into_owned(),
    };
    let title = if c.title.is_empty() { c.info.title.clone() } else { c.title.clone() };
    let uploader = c.info.uploader.clone().or(c.info.channel.clone()).unwrap_or_default();
    let is_audio = opts.prefs.extract_audio;
    sh.opts.lock().unwrap().insert(id, opts);
    sh.meta.lock().unwrap().insert(id, Meta { url: c.url.clone(), title: title.clone(), uploader: uploader.clone() });
    sh.infos.lock().unwrap().insert(id, c.info.clone());
    sh.states.lock().unwrap().insert(id, DState::ReadyWithInfo);
    sh.order.lock().unwrap().push(id);
    let thumb = fetch_thumb_any(sh, &engine::thumbnail_candidates(&c.info)).and_then(|(p, _)| Image::load_from_path(&p).ok());
    let m = ui.get_tasks();
    if let Some(vm) = m.as_any().downcast_ref::<VecModel<TaskItem>>() {
        vm.insert(
            0,
            TaskItem {
                id,
                title: title.into(),
                uploader: uploader.into(),
                duration: c.info.duration.map(|d| engine::clock(d as u64)).unwrap_or_default().into(),
                detail: "Enqueued".into(),
                progress: 0.0,
                state: ENQUEUED,
                has_thumb: thumb.is_some(),
                thumb: thumb.unwrap_or_default(),
                is_audio,
            },
        );
    }
    save_backup(sh, ui);
    pump(sh, &ui.as_weak());
}

fn file_len(p: &str) -> u64 {
    std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

/// Rebuilds the history page from the stored list, the filters and the selection.
fn refresh_history(ui: &App, sh: &Sh) {
    let f = sh.hfilter.lock().unwrap().clone();
    let sel = sh.hselected.lock().unwrap().clone();
    let (rows, total, extractors, thumbs) = {
        let h = sh.history.lock().unwrap();
        let visible = h.visible(&f);
        let rows: Vec<HistoryRow> = visible
            .iter()
            .map(|e| {
                let size = file_len(&e.path);
                HistoryRow {
                    id: e.id,
                    title: e.title.clone().into(),
                    author: e.author.clone().into(),
                    size: history::file_size_text(size).into(),
                    available: size != 0,
                    is_audio: history::is_audio_cover(&e.path),
                    thumb: Image::default(),
                    has_thumb: false,
                    selected: sel.contains(&e.id),
                }
            })
            .collect();
        let thumbs: Vec<(i32, String)> = visible.iter().filter(|e| !e.thumbnail.is_empty()).map(|e| (e.id, e.thumbnail.clone())).collect();
        (rows, h.items.len(), h.extractors(&f), thumbs)
    };
    let selected = rows.iter().filter(|r| r.selected).count();
    let videos = rows.iter().filter(|r| r.selected && !r.is_audio).count();
    ui.set_hist_total(total as i32);
    ui.set_hist_rows(model(rows));
    ui.set_hist_extractors(model(extractors.into_iter().map(SharedString::from).collect()));
    ui.set_hist_active(f.extractor);
    ui.set_hist_audio(f.audio);
    ui.set_hist_video(f.video);
    ui.set_hist_selected(selected as i32);
    ui.set_hist_count_text(format!("{videos} video(s), {} audio file(s)", selected - videos).into());
    let (weak, s) = (ui.as_weak(), sh.clone());
    std::thread::spawn(move || {
        for (id, url) in thumbs {
            let Some(p) = fetch_thumb(&s, &url) else { continue };
            ui_do(&weak, move |ui| {
                if let Ok(img) = Image::load_from_path(&p) {
                    let m = ui.get_hist_rows();
                    for i in 0..m.row_count() {
                        if let Some(mut r) = m.row_data(i) {
                            if r.id == id {
                                r.thumb = img.clone();
                                r.has_thumb = true;
                                m.set_row_data(i, r);
                            }
                        }
                    }
                }
            });
        }
    });
}

fn hist_entry(sh: &Shared, id: i32) -> Option<Entry> {
    sh.history.lock().unwrap().items.iter().find(|e| e.id == id).cloned()
}

fn wire_history(ui: &App, sh: &Sh) {
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_hist_open(move || {
        let ui = weak.unwrap();
        *s.hfilter.lock().unwrap() = Filter { extractor: -1, ..Default::default() };
        s.hselected.lock().unwrap().clear();
        ui.set_hist_select(false);
        ui.set_hist_searching(false);
        ui.set_hist_search("".into());
        refresh_history(&ui, &s);
        ui.set_page(5);
    });
    let weak = ui.as_weak();
    ui.on_hist_close(move || weak.unwrap().set_page(0));

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_hist_search_toggle(move || {
        let ui = weak.unwrap();
        let on = !ui.get_hist_searching();
        ui.set_hist_searching(on);
        ui.set_hist_search("".into());
        {
            let mut f = s.hfilter.lock().unwrap();
            f.searching = on;
            f.search.clear();
        }
        refresh_history(&ui, &s);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_hist_search_edited(move || {
        let ui = weak.unwrap();
        s.hfilter.lock().unwrap().search = ui.get_hist_search().to_string();
        refresh_history(&ui, &s);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_hist_filter_audio(move || {
        let mut f = s.hfilter.lock().unwrap();
        // clickAudioFilter: turning audio on turns video off
        f.audio = !f.audio;
        if f.audio {
            f.video = false;
        }
        drop(f);
        refresh_history(&weak.unwrap(), &s);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_hist_filter_video(move || {
        let mut f = s.hfilter.lock().unwrap();
        f.video = !f.video;
        if f.video {
            f.audio = false;
        }
        drop(f);
        refresh_history(&weak.unwrap(), &s);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_hist_filter_ex(move |i| {
        let mut f = s.hfilter.lock().unwrap();
        f.extractor = if f.extractor == i { -1 } else { i };
        drop(f);
        refresh_history(&weak.unwrap(), &s);
    });

    // tap opens the file (or toggles in multiselect); long press / right click starts multiselect
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_hist_click(move |id| {
        let ui = weak.unwrap();
        if ui.get_hist_select() {
            let mut sel = s.hselected.lock().unwrap();
            if !sel.remove(&id) {
                sel.insert(id);
            }
            drop(sel);
            refresh_history(&ui, &s);
        } else if let Some(e) = hist_entry(&s, id) {
            if let Err(_) = platform::open_file(Path::new(&e.path)) {
                toast(&ui, "This file is no longer available");
            }
        }
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_hist_long(move |id| {
        let ui = weak.unwrap();
        if id < 0 {
            // back out of multiselect
            ui.set_hist_select(false);
            s.hselected.lock().unwrap().clear();
        } else {
            ui.set_hist_select(true);
            s.hselected.lock().unwrap().insert(id);
        }
        refresh_history(&ui, &s);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_hist_select_all(move || {
        let ui = weak.unwrap();
        let f = s.hfilter.lock().unwrap().clone();
        let ids: Vec<i32> = s.history.lock().unwrap().visible(&f).iter().map(|e| e.id).collect();
        let mut sel = s.hselected.lock().unwrap();
        if sel.len() == ids.len() && !ids.is_empty() {
            sel.clear();
        } else {
            sel.extend(ids);
        }
        drop(sel);
        refresh_history(&ui, &s);
    });

    // the detail drawer
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_hist_more(move |id| {
        let ui = weak.unwrap();
        if let Some(e) = hist_entry(&s, id) {
            *s.hmenu.lock().unwrap() = Some(id);
            ui.set_hist_d_title(e.title.into());
            ui.set_hist_d_author(e.author.into());
            ui.set_hist_d_url(e.url.into());
            ui.set_hist_d_available(file_len(&e.path) != 0);
            ui.set_hist_detail_open(true);
        }
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_hist_drawer_copy(move || {
        let ui = weak.unwrap();
        if let Some(e) = s.hmenu.lock().unwrap().and_then(|id| hist_entry(&s, id)) {
            platform::copy_text(&e.url);
            toast(&ui, "Link copied to clipboard");
        }
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_hist_drawer_open(move || {
        let ui = weak.unwrap();
        ui.set_hist_detail_open(false);
        if let Some(e) = s.hmenu.lock().unwrap().and_then(|id| hist_entry(&s, id)) {
            platform::open_url(&e.url);
        }
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_hist_drawer_share(move || {
        let ui = weak.unwrap();
        if let Some(e) = s.hmenu.lock().unwrap().and_then(|id| hist_entry(&s, id)) {
            let _ = platform::share_file(Path::new(&e.path));
        }
        let _ = ui;
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_hist_drawer_redownload(move || {
        let ui = weak.unwrap();
        ui.set_hist_detail_open(false);
        if let Some(e) = s.hmenu.lock().unwrap().and_then(|id| hist_entry(&s, id)) {
            ui.set_page(0);
            ui.set_url(e.url.clone().into());
            ui.invoke_open_sheet(e.url.into());
        }
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_hist_drawer_remove(move || {
        let ui = weak.unwrap();
        ui.set_hist_detail_open(false);
        if let Some(e) = s.hmenu.lock().unwrap().and_then(|id| hist_entry(&s, id)) {
            *s.hselected.lock().unwrap() = [e.id].into_iter().collect();
            ui.set_hist_remove_body(format!("Remove \"{}\" from your download history for good?", e.title).into());
            ui.set_hist_delete_file(false);
            ui.set_hist_remove_open(true);
        }
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_hist_delete_selected(move || {
        let ui = weak.unwrap();
        let n = s.hselected.lock().unwrap().len();
        ui.set_hist_remove_body(format!("Remove {n} item(s) from your download history for good?").into());
        ui.set_hist_delete_file(false);
        ui.set_hist_remove_open(true);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_hist_remove_confirm(move || {
        let ui = weak.unwrap();
        ui.set_hist_remove_open(false);
        let ids: Vec<i32> = s.hselected.lock().unwrap().iter().copied().collect();
        {
            let mut h = s.history.lock().unwrap();
            h.remove(&ids, ui.get_hist_delete_file());
            h.save(&s.data);
        }
        s.hselected.lock().unwrap().clear();
        ui.set_hist_select(false);
        refresh_history(&ui, &s);
    });

    // export to the clipboard, import from it
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_hist_export(move || {
        let ui = weak.unwrap();
        let f = s.hfilter.lock().unwrap().clone();
        let sel = s.hselected.lock().unwrap().clone();
        let h = s.history.lock().unwrap();
        let count = if sel.is_empty() { h.visible(&f).len() } else { h.visible(&f).into_iter().filter(|e| sel.contains(&e.id)).count() };
        ui.set_hist_export_count(count as i32);
        ui.set_hist_export_open(true);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_hist_export_go(move || {
        let ui = weak.unwrap();
        let f = s.hfilter.lock().unwrap().clone();
        let sel = s.hselected.lock().unwrap().clone();
        let h = s.history.lock().unwrap();
        let list: Vec<&Entry> = if sel.is_empty() { h.visible(&f) } else { h.visible(&f).into_iter().filter(|e| sel.contains(&e.id)).collect() };
        let count = list.len();
        let is_urls = ui.get_hist_export_type() == 1;
        let payload = if is_urls {
            list.iter().map(|e| e.url.as_str()).collect::<Vec<_>>().join("\n")
        } else {
            History::export(&list)
        };
        if ui.get_hist_export_dest() == 0 {
            let ext = if is_urls { "txt" } else { "json" };
            let path = s.data.join(format!("asena_history_backup.{ext}"));
            let _ = std::fs::create_dir_all(&s.data);
            match std::fs::write(&path, &payload) {
                Ok(()) => toast(&ui, &format!("Exported {count} item(s) to {}", path.display())),
                Err(e) => toast(&ui, &format!("Export failed: {e}")),
            }
        } else {
            platform::copy_text(&payload);
            toast(&ui, &format!("Exported {count} item(s)"));
        }
    });
    let weak = ui.as_weak();
    ui.on_hist_import(move || {
        weak.unwrap().set_hist_import_open(true);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_hist_import_go(move || {
        let ui = weak.unwrap();
        let text = if ui.get_hist_import_dest() == 0 {
            let path = s.data.join("asena_history_backup.json");
            match std::fs::read_to_string(&path) {
                Ok(t) => t,
                Err(_) => return toast(&ui, "No backup file found"),
            }
        } else {
            match platform::paste_text() {
                Some(t) => t,
                None => return toast(&ui, "Nothing to import on the clipboard"),
            }
        };
        let n = {
            let mut h = s.history.lock().unwrap();
            let n = h.import(&text);
            h.save(&s.data);
            n
        };
        refresh_history(&ui, &s);
        toast(&ui, &format!("Imported {n} item(s) to download history"));
    });
    ui.on_notif_perm_allow(|| platform::request_notification_permission());
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_notif_perm_disable(move || {
        s.settings.lock().unwrap().set("notification", "0");
        s.save();
        refresh_prefs(&weak.unwrap(), &s);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_metered_allow_always(move || {
        let ui = weak.unwrap();
        s.settings.lock().unwrap().set("cellular", "1");
        s.save();
        refresh_prefs(&ui, &s);
        if ui.get_sheet_open() {
            sheet_go(&ui, &s);
        }
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_metered_allow_once(move || {
        let ui = weak.unwrap();
        s.metered_once.store(true, Ordering::SeqCst);
        if ui.get_sheet_open() {
            sheet_go(&ui, &s);
        }
    });
    let weak = ui.as_weak();
    ui.on_request_battery(move || {
        platform::request_ignore_battery_optimization();
        let ui = weak.unwrap();
        ui.set_battery_hint(platform::battery_optimization_needed());
    });
    let weak = ui.as_weak();
    ui.on_out_tpl_edited(move || {
        let ui = weak.unwrap();
        let v = ui.get_out_tpl_custom().to_string();
        let bad = !v.contains("%(title).200B") || !v.ends_with(".%(ext)s");
        ui.set_out_tpl_err(bad);
    });
    ui.on_out_tpl_docs(|| platform::open_url("https://github.com/yt-dlp/yt-dlp#output-template"));
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_out_tpl_save(move || {
        let ui = weak.unwrap();
        let val = match ui.get_out_tpl_sel() {
            1 => "%(title).200B.%(ext)s".to_string(),
            2 => engine::OUTPUT_TEMPLATE_ID.to_string(),
            _ => {
                let v = ui.get_out_tpl_custom().trim().to_string();
                if !v.contains("%(title).200B") || !v.ends_with(".%(ext)s") {
                    ui.set_out_tpl_err(true);
                    return;
                }
                v
            }
        };
        s.settings.lock().unwrap().set("output_template", val);
        s.save();
        ui.set_out_tpl_open(false);
        refresh_prefs(&ui, &s);
    });
}

fn build_action_info(sh: &Shared, id: i32, duration: &str) -> Vec<ActionInfoRow> {
    let meta = sh.meta.lock().unwrap().get(&id).cloned().unwrap_or_default();
    let info = sh.infos.lock().unwrap().get(&id).cloned();
    let file_size = sh
        .files
        .lock()
        .unwrap()
        .get(&id)
        .and_then(|p| std::fs::metadata(p).ok())
        .map(|m| m.len())
        .unwrap_or(0);
    let mut rows = Vec::new();
    let mut summary = Vec::new();
    if !duration.is_empty() {
        summary.push(duration.to_string());
    }
    if file_size > 0 {
        summary.push(history::file_size_text(file_size));
    }
    if !summary.is_empty() {
        rows.push(ActionInfoRow { kind: 0, title: "Download".into(), desc: summary.join(" · ").into() });
    }
    if let Some(vi) = &info {
        let req: Vec<engine::Format> = vi
            .requested_formats
            .as_ref()
            .map(|v| v.iter().map(engine::Format::from_json).collect())
            .unwrap_or_default();
        let mut vi_idx = 0usize;
        let mut au_idx = 0usize;
        for f in &req {
            if f.has_video() {
                vi_idx += 1;
                let (l1, l2) = f.lines(vi.duration.unwrap_or(0.0));
                let desc = [l1, l2].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
                rows.push(ActionInfoRow {
                    kind: 1,
                    title: format!("Video #{vi_idx}: {}", f.format).into(),
                    desc: desc.into(),
                });
            }
            if f.has_audio() {
                au_idx += 1;
                let (l1, l2) = f.lines(vi.duration.unwrap_or(0.0));
                let desc = [l1, l2].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
                rows.push(ActionInfoRow {
                    kind: 2,
                    title: format!("Audio #{au_idx}: {}", f.format).into(),
                    desc: desc.into(),
                });
            }
        }
    }
    let extractor = info
        .as_ref()
        .and_then(|v| v.extractor_key.clone().or_else(|| v.extractor.clone()))
        .unwrap_or_else(|| "URL".into());
    if !meta.url.is_empty() {
        rows.push(ActionInfoRow { kind: 3, title: extractor.into(), desc: meta.url.into() });
    }
    rows
}

fn wire_tasks(ui: &App, sh: &Sh) {
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_task_menu(move |id| {
        let ui = weak.unwrap();
        if id < 0 {
            ui.set_menu_task(-1);
            return;
        }
        let m = ui.get_tasks();
        if let Some(t) = (0..m.row_count()).filter_map(|i| m.row_data(i)).find(|t| t.id == id) {
            let has_thumb = s.thumb_urls.lock().unwrap().get(&id).map(|u| !u.is_empty()).unwrap_or(false);
            let rows = build_action_info(&s, id, &t.duration);
            ui.set_menu_title(t.title);
            ui.set_menu_author(t.uploader);
            ui.set_menu_state(t.state);
            ui.set_menu_detail(t.detail);
            ui.set_menu_has_thumb(has_thumb);
            ui.set_menu_info(model(rows));
            ui.set_menu_task(id);
        }
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_task_action(move |id, action| {
        let ui = weak.unwrap();
        ui.set_menu_task(-1);
        let meta = s.meta.lock().unwrap().get(&id).cloned().unwrap_or_default();
        match action {
            0 => cancel_task(&s, &ui.as_weak(), id),
            1 => restart_task(&s, &ui.as_weak(), id),
            2 => {
                let file = s.files.lock().unwrap().get(&id).cloned();
                match file.map(|f| platform::open_file(std::path::Path::new(&f))) {
                    Some(Ok(())) => {}
                    Some(Err(e)) => toast(&ui, &e),
                    None => toast(&ui, "File unavailable"),
                }
            }
            3 => {
                platform::copy_text(&meta.url);
                toast(&ui, "Link copied");
            }
            4 => platform::open_url(&meta.url),
            6 => {
                let file = s.files.lock().unwrap().get(&id).cloned();
                match file.map(|f| platform::share_file(std::path::Path::new(&f))) {
                    Some(Ok(())) => {}
                    Some(Err(e)) => toast(&ui, &e),
                    None => toast(&ui, "File unavailable"),
                }
            }
            7 => {
                let detail = ui.get_menu_detail().to_string();
                let report = format!("Asena {}\nURL: {}\n{}", crate::APP_VERSION, meta.url, detail);
                platform::copy_text(&report);
                toast(&ui, "Error report copied to clipboard");
            }
            8 => {
                if let Some(u) = s.thumb_urls.lock().unwrap().get(&id).cloned() {
                    if !u.is_empty() {
                        platform::open_url(&u);
                    }
                }
            }
            _ => {
                if s.states.lock().unwrap().get(&id).map(|st| st.is_working()).unwrap_or(false) {
                    cancel_task(&s, &ui.as_weak(), id);
                }
                s.states.lock().unwrap().remove(&id);
                s.order.lock().unwrap().retain(|t| *t != id);
                s.infos.lock().unwrap().remove(&id);
                let m = ui.get_tasks();
                if let Some(vm) = m.as_any().downcast_ref::<VecModel<TaskItem>>() {
                    if let Some(i) = (0..vm.row_count()).find(|&i| vm.row_data(i).map(|t| t.id == id).unwrap_or(false)) {
                        vm.remove(i);
                    }
                }
                s.opts.lock().unwrap().remove(&id);
                s.meta.lock().unwrap().remove(&id);
                save_backup(&s, &ui);
            }
        }
    });
    let weak = ui.as_weak();
    ui.on_filter_changed(move || {
        let ui = weak.unwrap();
        refresh_queue_summary(&ui);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_queue_action(move |act| {
        let ui = weak.unwrap();
        let act = act.to_string();
        match act.as_str() {
            "cancel_all" => {
                let ids: Vec<i32> = s
                    .states
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|(_, st)| st.is_working())
                    .map(|(id, _)| *id)
                    .collect();
                for id in ids {
                    cancel_task(&s, &ui.as_weak(), id);
                }
            }
            "clear_done" | "clear_inactive" => {
                let remove_all_inactive = act == "clear_inactive";
                let m = ui.get_tasks();
                let mut remove_ids = Vec::new();
                for i in 0..m.row_count() {
                    if let Some(t) = m.row_data(i) {
                        let drop_it = if remove_all_inactive {
                            t.state == DONE || t.state == FAILED || t.state == CANCELED
                        } else {
                            t.state == DONE
                        };
                        if drop_it {
                            remove_ids.push(t.id);
                        }
                    }
                }
                if let Some(vm) = m.as_any().downcast_ref::<VecModel<TaskItem>>() {
                    for id in &remove_ids {
                        if let Some(i) = (0..vm.row_count()).find(|&i| vm.row_data(i).map(|t| t.id == *id).unwrap_or(false)) {
                            vm.remove(i);
                        }
                        s.states.lock().unwrap().remove(id);
                        s.order.lock().unwrap().retain(|t| t != id);
                        s.infos.lock().unwrap().remove(id);
                        s.opts.lock().unwrap().remove(id);
                        s.meta.lock().unwrap().remove(id);
                    }
                }
                save_backup(&s, &ui);
            }
            _ => {}
        }
    });
}

// ---------------------------------------------------------------- preferences

fn wire_prefs(ui: &App, sh: &Sh) {
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_pref_clicked(move |key| {
        let ui = weak.unwrap();
        let key = key.to_string();
        let page = s.nav.lock().unwrap().last().cloned().unwrap_or_default();
        if page == "settings" {
            push_page(&ui, &s, &key);
            return;
        }
        if let Some(u) = key.strip_prefix("credit:") {
            platform::open_url(u);
            return;
        }
        match (page.as_str(), key.as_str()) {
            ("directory", "output_template") => {
                let cur = s.settings.lock().unwrap().get("output_template");
                let sel = if cur == "%(title).200B.%(ext)s" {
                    1
                } else if cur == engine::OUTPUT_TEMPLATE_ID || cur.trim().is_empty() {
                    2
                } else {
                    3
                };
                ui.set_out_tpl_sel(sel);
                let custom = if sel == 3 { cur } else { engine::OUTPUT_TEMPLATE_ID.into() };
                let bad = !custom.contains("%(title).200B") || !custom.ends_with(".%(ext)s");
                ui.set_out_tpl_custom(custom.into());
                ui.set_out_tpl_err(bad);
                ui.set_out_tpl_open(true);
                return;
            }
            ("directory", "subdirectory") => {
                let st = s.settings.lock().unwrap();
                ui.set_subdir_website(st.on("sub-directory"));
                ui.set_subdir_playlist(st.on("subdirectory_playlist_title"));
                ui.set_subdir_open(true);
                return;
            }
            ("general", "sponsorblock") => {
                let cur = s.settings.lock().unwrap().get("sponsorblock_categories");
                ui.set_sb_value(cur.into());
                ui.set_sb_open(true);
                return;
            }
            ("network", "cookies") | ("trouble", "cookies") => return push_page(&ui, &s, "cookies"),
            ("format", "subtitle_page") => return push_page(&ui, &s, "subtitle"),
            ("trouble", "issue_asena") => return platform::open_url(&format!("{REPO_URL}/issues")),
            ("trouble", "issue_ytdlp") => return platform::open_url("https://github.com/yt-dlp/yt-dlp/issues/3766"),
            ("about", "readme") => return platform::open_url(REPO_URL),
            ("about", "release") => return platform::open_url(&format!("{REPO_URL}/releases")),
            ("about", "credits") => return push_page(&ui, &s, "credits"),
            ("about", "auto_update") => return push_page(&ui, &s, "update"),
            ("about", "version") | ("about", "package") => {
                let text = if key == "version" {
                    format!("Asena {APP_VERSION}\nyt-dlp {}\nABI {}", s.ytdlp_version.lock().unwrap(), update::abi())
                } else {
                    "com.kaanalper.asenadlp".to_string()
                };
                platform::copy_text(&text);
                return toast(&ui, "Info copied to clipboard");
            }
            ("update", "auto_update") => {
                s.settings.lock().unwrap().toggle("auto_update");
                s.save();
                return refresh_prefs(&ui, &s);
            }
            ("update", "check_update") => {
                let (weak, s2) = (ui.as_weak(), s.clone());
                std::thread::spawn(move || check_app_update(weak, s2, false));
                return;
            }
            _ => {}
        }
        if let Some(v) = key.strip_prefix("radio:") {
            if page == "update" {
                s.settings.lock().unwrap().set("update_channel", v);
                s.save();
                return refresh_prefs(&ui, &s);
            }
            if page == "dark" {
                s.settings.lock().unwrap().set("dark_theme", v);
                s.save();
                apply_theme(&ui, &s.settings.lock().unwrap());
                refresh_prefs(&ui, &s);
            }
            if page == "language" {
                s.settings.lock().unwrap().set("language", v);
                s.save();
                apply_language(&ui, &s.settings.lock().unwrap());
                refresh_queue_summary(&ui);
                refresh_prefs(&ui, &s);
            }
            return;
        }
        if key == "dynamic_color" {
            if platform::system_dynamic_keys().is_none() {
                toast(&ui, "Dynamic color needs Android 12 or newer");
                return;
            }
            let on = !dynamic_on(&s.settings.lock().unwrap());
            s.settings.lock().unwrap().set("dynamic_color", if on { "1" } else { "0" });
            s.save();
            let st = s.settings.lock().unwrap().clone();
            apply_theme(&ui, &st);
            ui.set_swatches(swatch_rows(&st));
            refresh_prefs(&ui, &s);
            return;
        }
        if key == "high_contrast" {
            s.settings.lock().unwrap().toggle("high_contrast");
            s.save();
            apply_theme(&ui, &s.settings.lock().unwrap());
            refresh_prefs(&ui, &s);
            return;
        }
        let Some(d) = settings::def(&page, &key) else { return };
        match d.kind {
            Kind::Switch if page == "format" && (key == "clip_video" || key == "multi_audio_stream") => {
                let on = s.settings.lock().unwrap().on(&key);
                if on {
                    s.settings.lock().unwrap().set(&key, "0");
                    s.save();
                    refresh_prefs(&ui, &s);
                } else if key == "clip_video" {
                    ask_confirm(&ui, &s, &key, "outlined_content_cut", CLIP_VIDEO_MSG);
                } else {
                    ask_confirm(&ui, &s, &key, "outlined_spatial_audio_off", MERGE_AUDIO_MSG);
                }
            }
            Kind::Switch if page == "subtitle" && (key == "translated_subs" || key == "embed_subtitle") => {
                let on = s.settings.lock().unwrap().on(&key);
                if on {
                    s.settings.lock().unwrap().set(&key, "0");
                    s.save();
                    refresh_prefs(&ui, &s);
                } else if key == "translated_subs" {
                    ask_confirm(&ui, &s, &key, "outlined_translate", TRANSLATED_MSG);
                } else {
                    ask_confirm(&ui, &s, &key, "outlined_subtitles", EMBED_MKV_MSG);
                }
            }
            Kind::Switch => {
                s.settings.lock().unwrap().toggle(&key);
                s.save();
                refresh_prefs(&ui, &s);
            }
            Kind::Choice(_) if key == "concurrent" => {
                let n: u32 = s.settings.lock().unwrap().get("concurrent").parse().unwrap_or(8);
                ui.set_slider_step(match n { 0..=1 => 0, 2..=8 => 1, 9..=16 => 2, _ => 3 });
                ui.set_slider_title("Multi-threaded download".into());
                if let Some(img) = load_icon("outlined_offline_bolt") {
                    ui.set_slider_icon(img);
                }
                ui.set_slider_text(slider_text(ui.get_slider_step()).into());
                ui.set_slider_open(true);
            }
            Kind::Choice(opts) => {
                *s.pending.lock().unwrap() = Pending::Pref(page.clone(), key.clone());
                let cur = s.settings.lock().unwrap().get(&key);
                open_choice(&ui, &key, d.title, opts, &cur);
            }
            Kind::Text => {
                *s.pending.lock().unwrap() = Pending::Pref(page.clone(), key.clone());
                ui.set_text_title(d.title.into());
                ui.set_text_multiline(false);
                ui.set_text_extras(false);
                ui.set_text_mono(false);
                ui.set_text_body("".into());
                ui.set_text_label("".into());
                ui.set_text_error("".into());
                ui.set_text_has_icon(false);
                ui.set_text_can_browse(matches!(key.as_str(), "video_dir" | "audio_dir" | "custom_dir"));
                ui.set_text_hint(text_hint(&key).into());
                let cur = s.settings.lock().unwrap().get(&key);
                ui.set_text_value(cur.into());
                ui.set_text_open(true);
            }
            Kind::SwitchDialog => switch_dialog(&ui, &s, &key),
            Kind::Nav => push_page(&ui, &s, &key),
            Kind::Action => run_action(&ui, &s, &key),
            _ => {}
        }
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_pref_toggled(move |key| {
        let ui = weak.unwrap();
        let key = key.to_string();
        if key == "ytdlp_update" {
            // the gear next to "Update yt-dlp" opens the channel dialog
            let st = s.settings.lock().unwrap();
            ui.set_ytdlp_channel(if st.get("ytdlp_channel") == "Stable" { 0 } else { 1 });
            ui.set_ytdlp_interval(if !st.on("ytdlp_auto_update") {
                0
            } else {
                match st.get("ytdlp_interval").parse::<u64>().unwrap_or(604_800_000) {
                    86_400_000 => 1,
                    2_592_000_000 => 3,
                    _ => 2,
                }
            });
            ui.set_ytdlp_open(true);
            return;
        }
        if key == "dark_theme" {
            let off = s.settings.lock().unwrap().get("dark_theme") == "Off";
            s.settings.lock().unwrap().set("dark_theme", if off { "On" } else { "Off" });
            apply_theme(&ui, &s.settings.lock().unwrap());
        } else {
            s.settings.lock().unwrap().toggle(&key);
        }
        s.save();
        refresh_prefs(&ui, &s);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_choice_confirmed(move || {
        let ui = weak.unwrap();
        let i = ui.get_choice_index();
        ui.set_choice_open(false);
        let pending = std::mem::replace(&mut *s.pending.lock().unwrap(), Pending::None);
        let pick = |page: &str, key: &str| -> Option<String> {
            let d = settings::def(page, key)?;
            match d.kind {
                Kind::Choice(o) => o.get(i as usize).map(|v| v.to_string()),
                _ => None,
            }
        };
        match pending {
            Pending::Pref(page, key) => {
                if let Some(v) = pick(&page, &key) {
                    if key == "dark_theme" {
                        ui.global::<Theme>().set_dark(v != "Off");
                    }
                    s.settings.lock().unwrap().set(&key, v);
                    s.save();
                    refresh_prefs(&ui, &s);
                }
            }
            Pending::Sheet(key) => match key.as_str() {
                "template" => {
                    let id = s.settings.lock().unwrap().templates.get(i as usize).map(|t| t.id);
                    if let Some(id) = id {
                        s.settings.lock().unwrap().selected_template = id;
                        s.save();
                        refresh_templates(&ui, &s);
                        refresh_sheet(&ui, &s);
                    }
                }
                "vq_res" => {
                    if let Some(v) = settings::VIDEO_QUALITY.get(i as usize) {
                        ui.set_vq_res((*v).into());
                    }
                }
                "aq_format" => {
                    {
                        let mut e = s.preset.lock().unwrap();
                        match i {
                            0 | 1 => {
                                e.format = i as usize + 1;
                                e.convert = false;
                            }
                            n => {
                                e.convert = true;
                                e.convert_format = n as usize - 2;
                            }
                        }
                    }
                    refresh_audio_preset(&ui, &s);
                }
                "aq_quality" => {
                    s.preset.lock().unwrap().quality = i as usize;
                    refresh_audio_preset(&ui, &s);
                }
                _ => {}
            },
            Pending::Choice(key, opts) => {
                if let Some(v) = opts.get(i as usize) {
                    if key == "dark_theme" {
                        ui.global::<Theme>().set_dark(*v != "Off");
                    }
                    s.settings.lock().unwrap().set(&key, *v);
                    s.save();
                    refresh_prefs(&ui, &s);
                }
            }
            Pending::Text(_) | Pending::Archive | Pending::Confirm(_) | Pending::Rename | Pending::None => {}
        }
    });
    let weak = ui.as_weak();
    ui.on_choice_dismissed(move || weak.unwrap().set_choice_open(false));
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_slider_confirmed(move || {
        let ui = weak.unwrap();
        ui.set_slider_open(false);
        s.settings.lock().unwrap().set("concurrent", slider_count(ui.get_slider_step()).to_string());
        s.save();
        refresh_prefs(&ui, &s);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_ytdlp_confirmed(move || {
        let ui = weak.unwrap();
        ui.set_ytdlp_open(false);
        {
            let mut st = s.settings.lock().unwrap();
            st.set("ytdlp_channel", if ui.get_ytdlp_channel() == 0 { "Stable" } else { "Nightly" });
            let i = ui.get_ytdlp_interval();
            st.set("ytdlp_auto_update", if i == 0 { "0" } else { "1" });
            if i > 0 {
                st.set("ytdlp_interval", [86_400_000u64, 604_800_000, 2_592_000_000][(i - 1) as usize].to_string());
            }
        }
        s.save();
    });
    let weak = ui.as_weak();
    ui.on_ytdlp_dismissed(move || weak.unwrap().set_ytdlp_open(false));
    let weak = ui.as_weak();
    ui.on_slider_dismissed(move || weak.unwrap().set_slider_open(false));

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_text_accepted(move |v| {
        let ui = weak.unwrap();
        let is_rate = matches!(&*s.pending.lock().unwrap(), Pending::Text(k) if k == "max_rate");
        if is_rate && !v.trim().parse::<u32>().map(|n| (1..=1_000_000).contains(&n)).unwrap_or(false) {
            ui.set_text_error("Invalid input".into());
            return;
        }
        ui.set_text_open(false);
        match std::mem::replace(&mut *s.pending.lock().unwrap(), Pending::None) {
            Pending::Pref(_, key) | Pending::Text(key) => {
                s.settings.lock().unwrap().set(&key, v.trim().to_string());
                s.save();
                refresh_prefs(&ui, &s);
            }
            Pending::Archive => {
                let _ = std::fs::write(s.data.join("archive.txt"), v.as_str());
            }
            Pending::Rename => {
                if let Some(c) = s.fmt.lock().unwrap().as_mut() {
                    c.title = v.trim().to_string();
                }
                refresh_formats(&ui, &s);
            }
            _ => {}
        }
    });
    let weak = ui.as_weak();
    ui.on_text_dismissed(move || weak.unwrap().set_text_open(false));
    let s = sh.clone();
    ui.on_text_browse(move || {
        if let Pending::Pref(_, key) = s.pending.lock().unwrap().clone() {
            let _ = platform::pick_directory(&key);
        }
    });
}

fn text_dialog(ui: &App, sh: &Sh, key: &str, title: &str) {
    *sh.pending.lock().unwrap() = Pending::Text(key.to_string());
    ui.set_text_title(title.into());
    ui.set_text_multiline(false);
    ui.set_text_can_browse(false);
    let (icon_key, body, label, suffix) = match key {
        "max_rate" => ("rate_limit", "Limit the maximum download speed", "Maximum rate", "K"),
        "proxy_url" => ("proxy", "Use proxy for internet connections", "Proxy", ""),
        "sponsorblock_categories" => ("sponsorblock", "", "", ""),
        "sorting_fields" => ("format_sorting", "", "", ""),
        "sub_lang" => ("sub_lang", "Language of the subtitles to download in Auto format selection, separated by commas.", "Subtitle languages", ""),
        _ => ("", "", "", ""),
    };
    match pref_icon("", icon_key).and_then(load_icon) {
        Some(img) => {
            ui.set_text_icon(img);
            ui.set_text_has_icon(true);
        }
        None => ui.set_text_has_icon(false),
    }
    ui.set_text_body(body.into());
    ui.set_text_label(label.into());
    ui.set_text_suffix(suffix.into());
    ui.set_text_mono(key == "sub_lang");
    ui.set_text_extras(key == "sub_lang");
    ui.set_text_error("".into());
    ui.set_text_hint(if body.is_empty() { text_hint(key) } else { "" }.into());
    ui.set_text_value(sh.settings.lock().unwrap().get(key).into());
    ui.set_text_open(true);
}

/// A tap on the body of a switch-with-divider row opens its dialog, as in Seal.
fn switch_dialog(ui: &App, sh: &Sh, key: &str) {
    let choice = |k: &str, title: &str, opts: &'static [&'static str]| {
        *sh.pending.lock().unwrap() = Pending::Choice(k.to_string(), opts);
        let cur = sh.settings.lock().unwrap().get(k);
        open_choice(ui, k, title, opts, &cur);
    };
    match key {
        "download_archive" => {
            let path = sh.data.join("archive.txt");
            *sh.pending.lock().unwrap() = Pending::Archive;
            ui.set_text_title("Edit file".into());
            ui.set_text_label("archive.txt".into());
            ui.set_text_body("".into());
            ui.set_text_hint("".into());
            ui.set_text_error("".into());
            ui.set_text_extras(false);
            ui.set_text_can_browse(false);
            ui.set_text_mono(true);
            ui.set_text_multiline(true);
            if let Some(ic) = load_icon("outlined_edit") {
                ui.set_text_icon(ic);
                ui.set_text_has_icon(true);
            } else {
                ui.set_text_has_icon(false);
            }
            ui.set_text_value(std::fs::read_to_string(path).unwrap_or_default().into());
            ui.set_text_open(true);
        }
        "sponsorblock" => text_dialog(ui, sh, "sponsorblock_categories", "SponsorBlock categories"),
        "format_sorting" => text_dialog(ui, sh, "sorting_fields", "Format sorting"),
        "rate_limit" => text_dialog(ui, sh, "max_rate", "Maximum rate"),
        "proxy" => text_dialog(ui, sh, "proxy_url", "Proxy"),
        "audio_convert" => choice("audio_convert_format", "Convert audio format", settings::AUDIO_CONVERT),
        "dark_theme" => push_page(ui, sh, "dark"),
        "auto_update" => choice("update_channel", "Update channel", settings::UPDATE_CHANNEL),
        _ => {}
    }
}

/// ConcurrentDownloadDialog: slider 0..1 in steps; count = 1 for the first stop, else step * 8.
fn slider_count(step: i32) -> u32 {
    if step <= 0 { 1 } else { step as u32 * 8 }
}

fn slider_text(step: i32) -> String {
    format!("{} thread(s) would be used to download DASH/HLS native video concurrently.", slider_count(step))
}

fn wire_confirm(ui: &App, sh: &Sh) {
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_confirm_yes(move || {
        let ui = weak.unwrap();
        ui.set_confirm_open(false);
        if let Pending::Confirm(key) = std::mem::replace(&mut *s.pending.lock().unwrap(), Pending::None) {
            if key == "tpl_multi_delete" {
                let ids = std::mem::take(&mut *s.tpl_checked.lock().unwrap());
                {
                    let mut st = s.settings.lock().unwrap();
                    st.templates.retain(|t| !ids.contains(&t.id));
                    if !st.templates.iter().any(|t| t.id == st.selected_template) {
                        st.selected_template = st.templates.first().map(|t| t.id).unwrap_or(0);
                    }
                }
                s.save();
                ui.set_tpl_select_mode(false);
                refresh_templates(&ui, &s);
            } else if key == "cookie_clear" {
                {
                    let mut st = s.settings.lock().unwrap();
                    st.cookie_profiles.clear();
                    st.set("use_cookies", "0");
                    st.write_cookies_file(&s.data);
                }
                s.save();
                refresh_cookies(&ui, &s);
            } else if let Some(id_str) = key.strip_prefix("cookie_delete:") {
                if let Ok(id) = id_str.parse::<u32>() {
                    {
                        let mut st = s.settings.lock().unwrap();
                        st.cookie_profiles.retain(|p| p.id != id);
                        if st.cookie_profiles.is_empty() {
                            st.set("use_cookies", "0");
                        }
                        st.write_cookies_file(&s.data);
                    }
                    s.save();
                    refresh_cookies(&ui, &s);
                }
            } else {
                s.settings.lock().unwrap().set(&key, "1");
                s.save();
                refresh_prefs(&ui, &s);
            }
        }
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_confirm_no(move || {
        *s.pending.lock().unwrap() = Pending::None;
        weak.unwrap().set_confirm_open(false);
    });
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_text_reset(move || {
        let ui = weak.unwrap();
        if let Pending::Text(key) = s.pending.lock().unwrap().clone() {
            ui.set_text_value(settings::default_of(&key).into());
        }
    });
    ui.on_text_docs(|| platform::open_url("https://github.com/yt-dlp/yt-dlp#sorting-formats"));
}

fn text_hint(key: &str) -> &'static str {
    match key {
        "rate_limit" | "max_rate" => "For example 500K or 4M. Empty means no limit.",
        "proxy" | "proxy_url" => "For example socks5://127.0.0.1:1080",
        "cookies" | "cookies_file" => "Path of a Netscape formatted cookies file",
        "output_template" => "yt-dlp output template, for example %(title).200B.%(ext)s",
        "format_sorting" | "sorting_fields" => "yt-dlp -S sort fields, for example res:1080,ext:mp4",
        "sub_lang" => "Comma separated, for example en.*,tr.*",
        "video_dir" | "audio_dir" | "custom_dir" => "Empty uses the default folder. Folders outside Download/ and Documents/ are not supported.",
        _ => "",
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// `UpdateUtil.updateYtDlp`: install from the chosen channel, then remember when.
fn update_ytdlp(sh: &Sh, progress: impl FnMut(f32)) -> Result<String, String> {
    let nightly = sh.settings.lock().unwrap().get("ytdlp_channel") != "Stable";
    let tag = sh.engine.install_latest(nightly, progress)?;
    if let Some(v) = sh.engine.ytdlp_version() {
        *sh.ytdlp_version.lock().unwrap() = v;
    }
    sh.settings.lock().unwrap().set("ytdlp_last_update", now_ms().to_string());
    sh.save();
    Ok(tag)
}

fn run_action(ui: &App, sh: &Sh, key: &str) {
    match key {
        "ytdlp_update" => {
            *sh.ytdlp_status.lock().unwrap() = "Looking for the newest yt-dlp…".into();
            refresh_prefs(ui, sh);
            let (weak, s) = (ui.as_weak(), sh.clone());
            std::thread::spawn(move || {
                let (w, s2) = (weak.clone(), s.clone());
                let res = update_ytdlp(&s, move |p| {
                    *s2.ytdlp_status.lock().unwrap() = format!("Downloading yt-dlp · {:.0}%", p * 100.0);
                    let s3 = s2.clone();
                    ui_do(&w, move |ui| refresh_prefs(ui, &s3));
                });
                let version = s.ytdlp_version.lock().unwrap().clone();
                // Seal: a toast with R.string.yt_dlp_up_to_date and the version, or yt_dlp_update_fail
                let msg = match &res {
                    Ok(_) => format!("Using the latest version of yt-dlp ({version})"),
                    Err(_) => "Could not install the latest yt-dlp version. Please make sure you are connected to the Internet and try again.".to_string(),
                };
                *s.ytdlp_status.lock().unwrap() = String::new();
                let s3 = s.clone();
                ui_do(&weak, move |ui| {
                    refresh_prefs(ui, &s3);
                    toast(ui, &msg);
                });
            });
        }
        "clear_temp" => {
            let mut n = 0;
            for dir in ["tmp", "cache", "thumbs"] {
                if let Ok(rd) = std::fs::read_dir(sh.data.join(dir)) {
                    for e in rd.flatten() {
                        if std::fs::remove_file(e.path()).is_ok() {
                            n += 1;
                        }
                    }
                }
            }
            toast(ui, &format!("Deleted {n} temporary file(s)"));
        }
        "readme" => platform::open_url(&format!("https://github.com/{}", update::REPO)),
        "release" => platform::open_url(&format!("https://github.com/{}/releases/latest", update::REPO)),
        "issue" => platform::open_url(&format!("https://github.com/{}/issues", update::REPO)),
        "check_update" => {
            *sh.app_status.lock().unwrap() = "Checking…".into();
            refresh_prefs(ui, sh);
            let (weak, s) = (ui.as_weak(), sh.clone());
            std::thread::spawn(move || check_app_update(weak, s, false));
        }
        _ => {}
    }
}

// ---------------------------------------------------------------- command templates

fn wire_templates(ui: &App, sh: &Sh) {
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_toggle_custom(move || {
        let ui = weak.unwrap();
        {
            let mut st = s.settings.lock().unwrap();
            st.use_custom_command = !st.use_custom_command;
        }
        s.save();
        refresh_templates(&ui, &s);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_tpl_export(move || {
        let ui = weak.unwrap();
        let (json, count) = {
            let st = s.settings.lock().unwrap();
            (st.export_templates_json(), st.templates.len())
        };
        platform::copy_text(&json);
        toast(&ui, &format!("Exported {count} template(s)"));
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_tpl_import(move || {
        let ui = weak.unwrap();
        let Some(raw) = platform::paste_text() else {
            return toast(&ui, "Imported 0 template(s)");
        };
        let n = s.settings.lock().unwrap().import_templates_json(&raw);
        if n > 0 {
            s.save();
            refresh_templates(&ui, &s);
        }
        toast(&ui, &format!("Imported {n} template(s)"));
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_tpl_multi_enter(move |id| {
        let ui = weak.unwrap();
        {
            let mut c = s.tpl_checked.lock().unwrap();
            c.clear();
            if id >= 0 {
                c.insert(id as u32);
            }
        }
        ui.set_tpl_select_mode(true);
        refresh_templates(&ui, &s);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_tpl_multi_exit(move || {
        let ui = weak.unwrap();
        s.tpl_checked.lock().unwrap().clear();
        ui.set_tpl_select_mode(false);
        refresh_templates(&ui, &s);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_tpl_multi_toggle(move |id| {
        let ui = weak.unwrap();
        {
            let mut c = s.tpl_checked.lock().unwrap();
            let id = id as u32;
            if !c.remove(&id) {
                c.insert(id);
            }
        }
        refresh_templates(&ui, &s);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_tpl_multi_all(move || {
        let ui = weak.unwrap();
        {
            let ids: Vec<u32> = s.settings.lock().unwrap().templates.iter().map(|t| t.id).collect();
            let mut c = s.tpl_checked.lock().unwrap();
            if c.len() == ids.len() && !ids.is_empty() {
                c.clear();
            } else {
                c.clear();
                for id in ids {
                    c.insert(id);
                }
            }
        }
        refresh_templates(&ui, &s);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_tpl_multi_export(move || {
        let ui = weak.unwrap();
        let checked = s.tpl_checked.lock().unwrap().clone();
        let mut tmp = Settings::default();
        tmp.templates = s.settings.lock().unwrap().templates.iter().filter(|t| checked.contains(&t.id)).cloned().collect();
        let count = tmp.templates.len();
        platform::copy_text(&tmp.export_templates_json());
        toast(&ui, &format!("Exported {count} template(s)"));
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_tpl_multi_delete_ask(move || {
        let ui = weak.unwrap();
        let count = s.tpl_checked.lock().unwrap().len();
        if count == 0 {
            return;
        }
        *s.pending.lock().unwrap() = Pending::Confirm("tpl_multi_delete".into());
        ui.set_confirm_title("Remove?".into());
        ui.set_confirm_body(format!("Remove {count} item(s) from command templates for good?").into());
        if let Some(img) = load_icon("outlined_delete") {
            ui.set_confirm_icon(img);
        }
        ui.set_confirm_open(true);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_shortcut_add(move || {
        let ui = weak.unwrap();
        let v = ui.get_new_shortcut_text().trim().to_string();
        if v.is_empty() {
            return;
        }
        {
            let mut st = s.settings.lock().unwrap();
            if !st.shortcuts.iter().any(|x| x == &v) {
                st.shortcuts.push(v);
            }
        }
        s.save();
        ui.set_new_shortcut_text("".into());
        refresh_templates(&ui, &s);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_shortcut_remove(move |i| {
        let ui = weak.unwrap();
        let idx = i as usize;
        {
            let mut st = s.settings.lock().unwrap();
            if idx < st.shortcuts.len() {
                st.shortcuts.remove(idx);
            }
        }
        s.save();
        refresh_templates(&ui, &s);
    });

    let weak = ui.as_weak();
    ui.on_shortcut_apply(move |sc| {
        let ui = weak.unwrap();
        let cur = ui.get_tpl_text().to_string();
        let sc = sc.to_string();
        let next = if cur.trim().is_empty() {
            sc
        } else {
            format!("{}\n{sc}", cur.trim_end())
        };
        ui.set_tpl_text(next.into());
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_select_template(move |id| {
        let ui = weak.unwrap();
        s.settings.lock().unwrap().selected_template = id as u32;
        s.save();
        refresh_templates(&ui, &s);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_edit_template(move |id| open_editor(&weak.unwrap(), &s, id as u32));

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_new_template(move || {
        let ui = weak.unwrap();
        let id = {
            let mut st = s.settings.lock().unwrap();
            let id = st.next_template_id.max(1);
            st.next_template_id = id + 1;
            st.templates.push(Template { id, name: "New template".into(), template: String::new() });
            id
        };
        s.save();
        ui.set_sheet_open(false);
        open_editor(&ui, &s, id);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_save_template(move || {
        let ui = weak.unwrap();
        if let Some(id) = *s.editing.lock().unwrap() {
            let mut st = s.settings.lock().unwrap();
            if let Some(t) = st.templates.iter_mut().find(|t| t.id == id) {
                t.name = ui.get_tpl_name().trim().to_string();
                t.template = ui.get_tpl_text().to_string();
            }
        }
        s.save();
        leave_editor(&ui, &s);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_delete_template(move || {
        let ui = weak.unwrap();
        if let Some(id) = *s.editing.lock().unwrap() {
            let mut st = s.settings.lock().unwrap();
            st.templates.retain(|t| t.id != id);
            if st.selected_template == id {
                st.selected_template = st.templates.first().map(|t| t.id).unwrap_or(0);
            }
        }
        s.save();
        leave_editor(&ui, &s);
    });

    let weak = ui.as_weak();
    ui.on_template_edited(move || {
        let ui = weak.unwrap();
        let t = ui.get_tpl_text();
        let m = ui.get_shortcuts();
        for i in 0..m.row_count() {
            if let Some(mut r) = m.row_data(i) {
                let on = !r.header && template_has(&t, &r.flag);
                if !r.header && on != r.on {
                    r.on = on;
                    m.set_row_data(i, r);
                }
            }
        }
    });

    let weak = ui.as_weak();
    ui.on_shortcut_info(move |i| {
        let ui = weak.unwrap();
        if let Some(r) = ui.get_shortcuts().row_data(i as usize) {
            ui.set_info_head(r.label.clone());
            ui.set_info_flag(r.flag.clone());
            ui.set_info_body(r.info.clone());
            ui.set_info_open(true);
        }
    });

    let weak = ui.as_weak();
    ui.on_toggle_shortcut(move |i| {
        let ui = weak.unwrap();
        if let Some(r) = ui.get_shortcuts().row_data(i as usize) {
            if !r.header {
                ui.set_tpl_text(template_toggle(&ui.get_tpl_text(), &r.flag).into());
            }
        }
    });
}

fn open_cmd_tpl_dialog(ui: &App, sh: &Sh, tpl: Option<Template>) {
    match tpl {
        Some(t) => {
            *sh.editing.lock().unwrap() = Some(t.id);
            ui.set_cmd_tpl_is_new(false);
            ui.set_cmd_tpl_name(t.name.into());
            ui.set_cmd_tpl_text(t.template.into());
        }
        None => {
            *sh.editing.lock().unwrap() = None;
            ui.set_cmd_tpl_is_new(true);
            ui.set_cmd_tpl_name("".into());
            ui.set_cmd_tpl_text("".into());
        }
    }
    ui.set_cmd_tpl_err(false);
    ui.set_cmd_tpl_open(true);
}

fn open_editor(ui: &App, sh: &Sh, id: u32) {
    let t = sh.settings.lock().unwrap().templates.iter().find(|t| t.id == id).cloned();
    let Some(t) = t else { return };
    *sh.editing.lock().unwrap() = Some(id);
    ui.set_tpl_name(t.name.into());
    ui.set_tpl_text(t.template.clone().into());
    ui.set_shortcuts(shortcut_rows(&t.template));
    push_page(ui, sh, "template-edit");
}

fn leave_editor(ui: &App, sh: &Sh) {
    *sh.editing.lock().unwrap() = None;
    let mut n = sh.nav.lock().unwrap();
    if n.last().map(|s| s == "template-edit").unwrap_or(false) {
        n.pop();
    }
    // from the sheet there is no templates page below: go home
    if n.len() == 1 {
        drop(n);
        ui.set_page(0);
        ui.set_sheet_open(true);
        refresh_templates(ui, sh);
        return;
    }
    let back_to_tasks = n.last().map(|s| s == "tasks").unwrap_or(false);
    drop(n);
    show_page(ui, sh);
    if back_to_tasks {
        ui.set_cmd_sheet_open(true);
    }
}

// ---------------------------------------------------------------- running tasks (TaskListPage / TaskLogPage)

fn cmd_make_key(url: &str, template_name: &str) -> String {
    format!("{template_name}_{url}")
}

fn sorted_cmd_tasks(map: &HashMap<String, CmdTask>) -> Vec<CmdTask> {
    let mut list: Vec<CmdTask> = map.values().cloned().collect();
    // Seal: mutableTaskList.values.toList().sortedBy { it.state.toStatus() }
    list.sort_by_key(|t| (t.state, t.id));
    list
}

fn open_template_picker(ui: &App, sh: &Sh) {
    let (opts, cur) = {
        let st = sh.settings.lock().unwrap();
        let cur = st.templates.iter().position(|t| t.id == st.selected_template).unwrap_or(0) as i32;
        let opts: Vec<crate::ChoiceOption> = st
            .templates
            .iter()
            .map(|t| crate::ChoiceOption {
                title: t.name.clone().into(),
                desc: t.template.replace('\n', " ").into(),
            })
            .collect();
        (opts, cur)
    };
    *sh.pending.lock().unwrap() = Pending::Sheet("template".into());
    ui.set_choice_title("Template selection".into());
    ui.set_choice_instant(true);
    ui.set_choice_body("".into());
    match load_icon("outlined_code") {
        Some(img) => {
            ui.set_choice_icon(img);
            ui.set_choice_has_icon(true);
        }
        None => ui.set_choice_has_icon(false),
    }
    ui.set_choice_options(model(opts));
    ui.set_choice_index(cur);
    ui.set_choice_open(true);
}

fn refresh_cmd_tasks(ui: &App, sh: &Shared) {
    let list = {
        let map = sh.cmd_tasks.lock().unwrap();
        sorted_cmd_tasks(&map)
    };
    let rows: Vec<CmdTaskItem> = list
        .iter()
        .map(|t| CmdTaskItem {
            id: t.id,
            state: t.state,
            progress: t.progress,
            url: t.url.clone().into(),
            template_name: t.template.name.clone().into(),
            progress_text: t.current_line.clone().into(),
        })
        .collect();
    ui.set_cmd_tasks(model(rows));
    refresh_cmd_log(ui, sh);
}

fn refresh_cmd_log(ui: &App, sh: &Shared) {
    let id = ui.get_cmd_log_id();
    if id < 0 {
        return;
    }
    let found = sh.cmd_tasks.lock().unwrap().values().find(|t| t.id == id).cloned();
    if let Some(t) = found {
        ui.set_cmd_log_state(t.state);
        ui.set_cmd_log_text(t.output.into());
    }
}

fn find_cmd_task(sh: &Shared, id: i32) -> Option<CmdTask> {
    sh.cmd_tasks.lock().unwrap().values().find(|t| t.id == id).cloned()
}

fn start_cmd_task(ui: &App, sh: &Sh, url: String, template: Template) {
    let key = cmd_make_key(&url, &template.name);
    let id = {
        let mut map = sh.cmd_tasks.lock().unwrap();
        let id = map
            .get(&key)
            .map(|t| t.id)
            .unwrap_or_else(|| sh.cmd_next_id.fetch_add(1, Ordering::Relaxed));
        map.insert(
            key.clone(),
            CmdTask {
                id,
                template: template.clone(),
                url: url.clone(),
                output: String::new(),
                current_line: String::new(),
                state: CMD_RUNNING,
                progress: 0.0,
            },
        );
        id
    };
    if let Some(prev) = sh.cmd_ctls.lock().unwrap().remove(&id) {
        prev.cancel();
    }
    let ctl = Arc::new(TaskCtl::default());
    sh.cmd_ctls.lock().unwrap().insert(id, ctl.clone());
    toast(ui, "Start executing command");
    refresh_cmd_tasks(ui, sh);

    let prefs = Prefs::from_settings(&sh.settings.lock().unwrap(), &sh.data);
    let weak = ui.as_weak();
    let s = sh.clone();
    let notif_id = 100_000 + id;
    std::thread::spawn(move || {
        let res = s.engine.run_custom_command(&url, &template.template, &prefs, id, &ctl, |prog, line| {
            let frac = if prog < 0.0 { -1.0 } else { (prog / 100.0).clamp(0.0, 1.0) };
            platform::notify_progress(notif_id, &template.name, prog.round() as i32, line);
            {
                let mut map = s.cmd_tasks.lock().unwrap();
                if let Some(t) = map.get_mut(&key) {
                    if t.id == id {
                        t.output.push_str(line);
                        t.output.push('\n');
                        t.current_line = line.to_string();
                        t.state = CMD_RUNNING;
                        t.progress = frac;
                    }
                }
            }
            let s2 = s.clone();
            ui_do(&weak, move |ui| refresh_cmd_tasks(ui, &s2));
        });
        s.cmd_ctls.lock().unwrap().remove(&id);
        match res {
            Ok(full) => {
                platform::notify_finish(notif_id, &key, "Finished", "");
                let mut map = s.cmd_tasks.lock().unwrap();
                if let Some(t) = map.get_mut(&key) {
                    if t.id == id && t.state != CMD_CANCELED {
                        t.state = CMD_FINISHED;
                        if !full.is_empty() {
                            t.output = full;
                        }
                    }
                }
            }
            Err(err) => {
                if ctl.cancelled.load(Ordering::SeqCst) {
                    // onCancel already marked CANCELED
                } else if err.is_empty() {
                    platform::notify_finish(notif_id, &key, "Finished", "");
                    let mut map = s.cmd_tasks.lock().unwrap();
                    if let Some(t) = map.get_mut(&key) {
                        if t.id == id {
                            t.state = CMD_FINISHED;
                        }
                    }
                } else {
                    platform::notify_error(notif_id, "", "Error", &err);
                    let mut map = s.cmd_tasks.lock().unwrap();
                    if let Some(t) = map.get_mut(&key) {
                        if t.id == id {
                            t.state = CMD_ERROR;
                            t.current_line = err.clone();
                            t.output.push('\n');
                            t.output.push_str(&err);
                        }
                    }
                }
            }
        }
        let s2 = s.clone();
        ui_do(&weak, move |ui| refresh_cmd_tasks(ui, &s2));
    });
}

fn wire_cmd_tasks(ui: &App, sh: &Sh) {
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_cmd_new_open(move || {
        let ui = weak.unwrap();
        let name = s.settings.lock().unwrap().selected().map(|t| t.name.clone()).unwrap_or_default();
        ui.set_template_name(name.into());
        // Seal: url = matchUrlFromString(clipboardManager.getText()?.text.toString(), true)
        let prefill = platform::paste_text()
            .and_then(|clip| text::find_urls(&clip, true).into_iter().next())
            .unwrap_or_default();
        ui.set_cmd_url(prefill.into());
        ui.set_cmd_sheet_open(true);
    });

    let weak = ui.as_weak();
    ui.on_cmd_paste(move || {
        let ui = weak.unwrap();
        if let Some(clip) = platform::paste_text() {
            ui.set_cmd_url(clip.into());
        }
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_cmd_start(move || {
        let ui = weak.unwrap();
        let url = ui.get_cmd_url().to_string();
        let tpl = s.settings.lock().unwrap().selected().cloned();
        ui.set_cmd_sheet_open(false);
        if let Some(tpl) = tpl {
            start_cmd_task(&ui, &s, url, tpl);
        }
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_cmd_template_pick(move || {
        open_template_picker(&weak.unwrap(), &s);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_cmd_template_edit(move || {
        let ui = weak.unwrap();
        let tpl = s.settings.lock().unwrap().selected().cloned();
        if let Some(t) = tpl {
            open_cmd_tpl_dialog(&ui, &s, Some(t));
        }
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_cmd_template_new(move || {
        open_cmd_tpl_dialog(&weak.unwrap(), &s, None);
    });

    let weak = ui.as_weak();
    ui.on_cmd_tpl_paste(move || {
        if let Some(clip) = platform::paste_text() {
            weak.unwrap().set_cmd_tpl_text(clip.into());
        }
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_cmd_tpl_save(move || {
        let ui = weak.unwrap();
        let name = ui.get_cmd_tpl_name().trim().to_string();
        if name.is_empty() {
            ui.set_cmd_tpl_err(true);
            return;
        }
        let text = ui.get_cmd_tpl_text().to_string();
        let editing_id = *s.editing.lock().unwrap();
        {
            let mut st = s.settings.lock().unwrap();
            match editing_id {
                Some(id) => {
                    if let Some(t) = st.templates.iter_mut().find(|t| t.id == id) {
                        t.name = name;
                        t.template = text;
                    }
                }
                None => {
                    let id = st.next_template_id.max(1);
                    st.next_template_id = id + 1;
                    st.templates.push(Template { id, name, template: text });
                    // Seal: confirmationCallback = { TEMPLATE_ID.updateInt(it) }
                    st.selected_template = id;
                }
            }
        }
        *s.editing.lock().unwrap() = None;
        s.save();
        ui.set_cmd_tpl_open(false);
        refresh_templates(&ui, &s);
        refresh_sheet(&ui, &s);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_cmd_show_log(move |id| {
        let ui = weak.unwrap();
        if let Some(t) = find_cmd_task(&s, id) {
            ui.set_cmd_log_id(t.id);
            ui.set_cmd_log_state(t.state);
            ui.set_cmd_log_text(t.output.into());
            ui.set_cmd_log_expand(false);
            push_page(&ui, &s, "task-log");
        }
    });

    let s = sh.clone();
    ui.on_cmd_copy_log(move |id| {
        if let Some(t) = find_cmd_task(&s, id) {
            platform::copy_text(&t.output);
        }
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_cmd_copy_error(move |id| {
        let ui = weak.unwrap();
        if let Some(t) = find_cmd_task(&s, id) {
            platform::copy_text(&t.current_line);
            toast(&ui, "Error report copied to clipboard");
        }
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_cmd_cancel(move |id| {
        let ui = weak.unwrap();
        if let Some(ctl) = s.cmd_ctls.lock().unwrap().get(&id).cloned() {
            ctl.cancel();
        }
        platform::notify_cancel(100_000 + id);
        {
            let mut map = s.cmd_tasks.lock().unwrap();
            if let Some(t) = map.values_mut().find(|t| t.id == id) {
                t.state = CMD_CANCELED;
            }
        }
        refresh_cmd_tasks(&ui, &s);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_cmd_restart(move |id| {
        let ui = weak.unwrap();
        if let Some(t) = find_cmd_task(&s, id) {
            start_cmd_task(&ui, &s, t.url, t.template);
        }
    });
}

// ---------------------------------------------------------------- cookie profiles (CookieProfilesPage.kt)

fn cookie_dot_color(url: &str) -> slint::Color {
    const PALETTE: &[(u8, u8, u8)] = &[
        (0xE5, 0x73, 0x73),
        (0xF0, 0x62, 0x92),
        (0xBA, 0x68, 0xC8),
        (0x95, 0x75, 0xCD),
        (0x64, 0xB5, 0xF6),
        (0x4D, 0xD0, 0xE1),
        (0x4D, 0xB6, 0xAC),
        (0x81, 0xC7, 0x84),
        (0xFF, 0xB7, 0x4D),
        (0xA1, 0x88, 0x7F),
    ];
    let h = url.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let (r, g, b) = PALETTE[(h as usize) % PALETTE.len()];
    slint::Color::from_rgb_u8(r, g, b)
}

fn refresh_cookies(ui: &App, sh: &Shared) {
    let st = sh.settings.lock().unwrap();
    let (cookies_count, site_count) = st.cookie_stats();
    let rows: Vec<CookieProfileItem> = st
        .cookie_profiles
        .iter()
        .map(|p| CookieProfileItem {
            id: p.id as i32,
            url: p.url.clone().into(),
            dot: cookie_dot_color(&p.url),
        })
        .collect();
    ui.set_has_cookie_profiles(!rows.is_empty());
    ui.set_cookie_profiles(model(rows));
    ui.set_cookie_enabled(st.on("use_cookies"));
    ui.set_opt_cookies(st.on("use_cookies"));
    ui.set_cookie_ua(st.on("user_agent"));
    ui.set_cookie_has_data(cookies_count > 0);
    ui.set_cookie_summary(format!("{cookies_count} cookies from {site_count} websites in total").into());
}

fn wire_cookies(ui: &App, sh: &Sh) {
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_cookie_toggle(move || {
        let ui = weak.unwrap();
        let show_help = {
            let mut st = s.settings.lock().unwrap();
            if st.on("use_cookies") {
                st.set("use_cookies", "0");
                false
            } else if st.cookie_profiles.is_empty() || st.cookie_stats().0 == 0 {
                true
            } else {
                st.set("use_cookies", "1");
                st.write_cookies_file(&s.data);
                false
            }
        };
        if show_help {
            ui.set_cookie_help_open(true);
        } else {
            s.save();
            refresh_cookies(&ui, &s);
        }
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_cookie_toggle_ua(move || {
        let ui = weak.unwrap();
        s.settings.lock().unwrap().toggle("user_agent");
        s.save();
        refresh_cookies(&ui, &s);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_cookie_export(move || {
        let ui = weak.unwrap();
        let content = s.settings.lock().unwrap().cookies_file_content();
        let path = s.settings.lock().unwrap().write_cookies_file(&s.data);
        platform::copy_text(&content);
        toast(&ui, &format!("Exported cookies to {}", path.display()));
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_cookie_clear_ask(move || {
        let ui = weak.unwrap();
        *s.pending.lock().unwrap() = Pending::Confirm("cookie_clear".into());
        ui.set_confirm_title("Clear all cookies".into());
        ui.set_confirm_body("Delete all the cookies stored in the app for good?".into());
        if let Some(img) = load_icon("outlined_delete_forever") {
            ui.set_confirm_icon(img);
        }
        ui.set_confirm_open(true);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_cookie_new(move || {
        let ui = weak.unwrap();
        *s.editing_cookie.lock().unwrap() = None;
        ui.set_cookie_edit_url("https://".into());
        ui.set_cookie_edit_content("".into());
        ui.set_cookie_edit_open(true);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_cookie_edit(move |id| {
        let ui = weak.unwrap();
        let found = s.settings.lock().unwrap().cookie_profiles.iter().find(|p| p.id == id as u32).cloned();
        if let Some(p) = found {
            *s.editing_cookie.lock().unwrap() = Some(p.id);
            ui.set_cookie_edit_url(p.url.into());
            ui.set_cookie_edit_content(p.content.into());
            ui.set_cookie_edit_open(true);
        }
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_cookie_delete_ask(move |id| {
        let ui = weak.unwrap();
        let url = s
            .settings
            .lock()
            .unwrap()
            .cookie_profiles
            .iter()
            .find(|p| p.id == id as u32)
            .map(|p| p.url.clone())
            .unwrap_or_default();
        *s.pending.lock().unwrap() = Pending::Confirm(format!("cookie_delete:{id}"));
        ui.set_confirm_title("Remove".into());
        ui.set_confirm_body(
            format!("Remove this entry for \"{url}\"? Please note that the cookies stored for this site will not be cleared.").into(),
        );
        if let Some(img) = load_icon("outlined_delete") {
            ui.set_confirm_icon(img);
        }
        ui.set_confirm_open(true);
    });

    let weak = ui.as_weak();
    ui.on_cookie_edit_paste(move || {
        let ui = weak.unwrap();
        if let Some(clip) = platform::paste_text() {
            let u = text::find_urls(&clip, true).into_iter().next().unwrap_or(clip);
            ui.set_cookie_edit_url(u.into());
        }
    });

    let weak = ui.as_weak();
    ui.on_cookie_edit_open_url(move || {
        let ui = weak.unwrap();
        let u = ui.get_cookie_edit_url().trim().to_string();
        if !u.is_empty() && !platform::open_cookie_webview(&u) {
            platform::open_url(&u);
        }
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_cookie_edit_save(move || {
        let ui = weak.unwrap();
        let url = ui.get_cookie_edit_url().trim().to_string();
        let content = ui.get_cookie_edit_content().to_string();
        if url.is_empty() {
            return;
        }
        {
            let mut st = s.settings.lock().unwrap();
            match *s.editing_cookie.lock().unwrap() {
                Some(id) => {
                    if let Some(p) = st.cookie_profiles.iter_mut().find(|p| p.id == id) {
                        p.url = url;
                        p.content = content;
                    }
                }
                None => {
                    let id = st.next_cookie_id.max(1);
                    st.next_cookie_id = id + 1;
                    st.cookie_profiles.push(CookieProfile { id, url, content });
                }
            }
            st.write_cookies_file(&s.data);
        }
        s.save();
        ui.set_cookie_edit_open(false);
        refresh_cookies(&ui, &s);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_cookie_quick_toggle(move || {
        let ui = weak.unwrap();
        {
            let mut st = s.settings.lock().unwrap();
            st.toggle("use_cookies");
            if st.on("use_cookies") {
                st.write_cookies_file(&s.data);
            }
        }
        s.save();
        refresh_cookies(&ui, &s);
    });

    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_cookie_quick_open_profile(move |id| {
        let ui = weak.unwrap();
        let found = s.settings.lock().unwrap().cookie_profiles.iter().find(|p| p.id == id as u32).cloned();
        if let Some(p) = found {
            *s.editing_cookie.lock().unwrap() = Some(p.id);
            ui.set_cookie_edit_url(p.url.into());
            ui.set_cookie_edit_content(p.content.into());
            ui.set_cookie_edit_open(true);
        }
    });
}

// ---------------------------------------------------------------- app updates

fn wire_updates(ui: &App, sh: &Sh) {
    let (weak, s) = (ui.as_weak(), sh.clone());
    ui.on_install_update(move || {
        let ui = weak.unwrap();
        let apk = s.apk.lock().unwrap().clone();
        let msg = match apk.map(|p| platform::install_apk(&p)) {
            Some(Ok(())) => "The installer is open. Asena restarts when it finishes.".to_string(),
            Some(Err(e)) => e,
            None => "No downloaded update to install".to_string(),
        };
        toast(&ui, &msg);
    });
}

/// Looks for a newer release and, if there is one, downloads it in the background.
fn check_app_update(weak: Weak<App>, sh: Sh, silent: bool) {
    let set = |sh: &Sh, weak: &Weak<App>, msg: String| {
        *sh.app_status.lock().unwrap() = msg;
        let s = sh.clone();
        ui_do(weak, move |ui| refresh_prefs(ui, &s));
    };
    let rel = match update::check(APP_VERSION) {
        Ok(Some(r)) => r,
        Ok(None) => {
            if !silent {
                ui_do(&weak, |ui| toast(ui, "The current version is up to date"));
            }
            return;
        }
        Err(e) => {
            let _ = e;
            if !silent {
                ui_do(&weak, |ui| toast(ui, "Failed to update to the latest version"));
            }
            return;
        }
    };
    let (version, notes) = (rel.version.clone(), rel.notes.clone());
    ui_do(&weak, move |ui| {
        ui.set_update_version(version.into());
        ui.set_update_notes(notes.into());
        ui.set_update_progress(0.0);
        ui.set_update_state(1);
    });
    set(&sh, &weak, format!("Downloading {}…", rel.version));
    let dir = sh.data.join("updates");
    let _ = std::fs::remove_dir_all(&dir);
    let dest = dir.join(&rel.asset_name);
    let w = weak.clone();
    let res = update::download(&rel.asset_url, &dest, move |p| ui_do(&w, move |ui| ui.set_update_progress(p)));
    match res {
        Ok(()) => {
            *sh.apk.lock().unwrap() = Some(dest);
            ui_do(&weak, |ui| {
                ui.set_update_state(2);
                ui.set_update_popup(true);
            });
            set(&sh, &weak, format!("{} is ready to install", rel.version));
        }
        Err(e) => {
            ui_do(&weak, |ui| ui.set_update_state(0));
            set(&sh, &weak, format!("Update download failed: {e}"));
        }
    }
}

/// First start: unpack the runtimes, make sure yt-dlp is there and fresh, then look for app updates.
fn bootstrap(weak: Weak<App>, sh: Sh) {
    let status = |s: &str| {
        let s = SharedString::from(s);
        ui_do(&weak, move |ui| ui.set_engine_status(s));
    };
    status("Preparing the engine…");
    if let Err(e) = sh.engine.prepare() {
        status(&format!("Engine setup failed: {e}"));
        return;
    }
    if !sh.engine.has_ytdlp() {
        status("Downloading yt-dlp…");
        let w = weak.clone();
        let res = update_ytdlp(&sh, move |p| {
            ui_do(&w, move |ui| ui.set_engine_status(format!("Downloading yt-dlp · {:.0}%", p * 100.0).into()));
        });
        if let Err(e) = res {
            status(&format!("Could not download yt-dlp: {e}. Check the connection and restart."));
            return;
        }
    }
    match sh.engine.ytdlp_version() {
        Some(v) => {
            *sh.ytdlp_version.lock().unwrap() = v;
            let (w2, s2) = (weak.clone(), sh.clone());
            ui_do(&weak, move |ui| {
                ui.set_engine_ready(true);
                // debug only: ASENA_AUTODL=<link>[,<link>...] starts those downloads once the engine is ready
                #[cfg(debug_assertions)]
                if let Ok(u) = std::env::var("ASENA_FORMATS") {
                    open_formats(ui, &s2, &u, false);
                }
                if let Ok(list) = std::env::var("ASENA_AUTODL") {
                    for u in list.split(',') {
                        begin_download(ui, &s2, u.trim(), None, None);
                    }
                }
                let _ = &w2;
            });
        }
        None => {
            status("The engine would not start. On desktop this needs python3 on PATH.");
            return;
        }
    }
    // YtdlpUpdater.kt: skip when auto update is off, or when the interval has not passed since the last update.
    let (auto, last, interval) = {
        let st = sh.settings.lock().unwrap();
        (
            st.on("ytdlp_auto_update"),
            st.get("ytdlp_last_update").parse::<u64>().unwrap_or(0),
            st.get("ytdlp_interval").parse::<u64>().unwrap_or(604_800_000),
        )
    };
    if auto && now_ms() >= last + interval {
        let _ = update_ytdlp(&sh, |_| {});
    }
    if sh.settings.lock().unwrap().on("auto_update") {
        check_app_update(weak, sh, true);
    }
    let _ = engine::PROGRESS_TAG;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_command_task_key_and_sort_order_match_seal() {
        assert_eq!(cmd_make_key("https://example.com/v", "Best"), "Best_https://example.com/v");
        let tpl = Template { id: 1, name: "Default".into(), template: "-x".into() };
        let mut map = HashMap::new();
        for (id, state) in [(1, CMD_FINISHED), (2, CMD_CANCELED), (3, CMD_ERROR), (4, CMD_RUNNING)] {
            let key = format!("k{id}");
            map.insert(
                key,
                CmdTask {
                    id,
                    template: tpl.clone(),
                    url: format!("https://example.com/{id}"),
                    output: String::new(),
                    current_line: String::new(),
                    state,
                    progress: 0.0,
                },
            );
        }
        let sorted = sorted_cmd_tasks(&map);
        let states: Vec<i32> = sorted.iter().map(|t| t.state).collect();
        assert_eq!(states, vec![CMD_RUNNING, CMD_ERROR, CMD_CANCELED, CMD_FINISHED]);
    }

    #[test]
    fn dedup_urls_preserves_order_and_removes_duplicates() {
        let raw = "first https://a.com/1 and https://b.com/2 then https://a.com/1 again";
        assert_eq!(dedup_urls(raw), vec!["https://a.com/1", "https://b.com/2"]);
        assert!(dedup_urls("nothing here").is_empty());
    }

    #[test]
    fn queue_summary_plurals_match_seal() {
        assert_eq!(format_queue_summary(0, 0), "");
        assert_eq!(format_queue_summary(1, 0), "1 video");
        assert_eq!(format_queue_summary(3, 0), "3 videos");
        assert_eq!(format_queue_summary(0, 1), "1 audio");
        assert_eq!(format_queue_summary(0, 2), "2 audios");
        assert_eq!(format_queue_summary(2, 1), "2 videos, 1 audio");
    }
}
