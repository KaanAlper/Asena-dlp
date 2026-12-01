//! The yt-dlp engine. On Android it runs the bundled CPython (from youtubedl-android's AAR, shipped
//! as native libraries) with a yt-dlp zipapp that is downloaded from GitHub and kept up to date,
//! which is what keeps extractors working when sites change. On desktop it uses `python3`.

use crate::settings::Settings;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct Engine {
    pub data: PathBuf,
    /// Android's nativeLibraryDir (holds libpython.so, libffmpeg.so, ...).
    pub native: Option<PathBuf>,
}

pub enum Ev {
    Progress { pct: f32, speed: String, eta: String },
    Stage(String),
}

/// What a running download exposes so the UI can stop it.
#[derive(Default)]
pub struct TaskCtl {
    pub cancelled: AtomicBool,
    pub child: Mutex<Option<Child>>,
}

impl TaskCtl {
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Some(c) = self.child.lock().unwrap().as_mut() {
            let _ = c.kill();
        }
    }
}

impl Engine {
    pub fn ytdlp_file(&self) -> PathBuf {
        self.data.join("yt-dlp")
    }

    fn version_file(&self) -> PathBuf {
        self.data.join("yt-dlp.version")
    }

    /// yt-dlp's zipapp unpacked: Python cannot cache compiled modules inside a zip, so every run compiled
    /// what it imported again (about 0.4 s on a desktop, several times that on a phone).
    fn unpacked_dir(&self) -> PathBuf {
        self.data.join("yt-dlp-unpacked")
    }

    /// The unpacked copy, when it was made from the installed release.
    fn unpacked_ytdlp(&self) -> Option<PathBuf> {
        let dir = self.unpacked_dir();
        let made_from = std::fs::read_to_string(dir.join(".tag")).ok()?;
        (Some(made_from.trim().to_string()) == self.installed_tag() && dir.join("__main__.py").exists()).then_some(dir)
    }

    /// Unpacks the installed zipapp once per release. On failure the zipapp keeps being run as before.
    pub fn unpack_ytdlp(&self) -> Result<(), String> {
        let Some(tag) = self.installed_tag() else { return Ok(()) };
        if self.unpacked_ytdlp().is_some() {
            return Ok(());
        }
        let dir = self.unpacked_dir();
        let _ = std::fs::remove_dir_all(&dir);
        let file = std::fs::File::open(self.ytdlp_file()).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
        archive.extract(&dir).map_err(|e| e.to_string())?;
        std::fs::write(dir.join(".tag"), tag).map_err(|e| e.to_string())
    }

    fn python_usr(&self) -> PathBuf {
        self.data.join("packages/python/usr")
    }

    /// Unpacks the bundled Python and ffmpeg runtimes once per app version (Android only).
    pub fn prepare(&self) -> Result<(), String> {
        let Some(native) = &self.native else { return Ok(()) };
        let marker = self.data.join("packages/.version");
        let want = crate::APP_VERSION;
        if std::fs::read_to_string(&marker).map(|s| s == want).unwrap_or(false)
            && self.python_usr().exists()
        {
            return Ok(());
        }
        let _ = std::fs::remove_dir_all(self.data.join("packages"));
        for (zip, dest) in [("libpython.zip.so", "python"), ("libffmpeg.zip.so", "ffmpeg"), ("libaria2c.zip.so", "aria2c")] {
            let src = native.join(zip);
            if !src.exists() {
                continue;
            }
            let file = std::fs::File::open(&src).map_err(|e| format!("{zip}: {e}"))?;
            let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("{zip}: {e}"))?;
            let target = self.data.join("packages").join(dest);
            std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            archive.extract(&target).map_err(|e| format!("{zip}: {e}"))?;
        }
        std::fs::create_dir_all(self.data.join("tmp")).map_err(|e| e.to_string())?;
        std::fs::write(&marker, want).map_err(|e| e.to_string())
    }

    pub fn has_ytdlp(&self) -> bool {
        self.ytdlp_file().exists()
    }

    fn command(&self) -> Command {
        let mut c;
        if let Some(n) = &self.native {
            c = Command::new(n.join("libpython.so"));
            let py = self.python_usr();
            let ff = self.data.join("packages/ffmpeg/usr/lib");
            let ar = self.data.join("packages/aria2c/usr/lib");
            let cur_path = std::env::var("PATH").unwrap_or_default();
            c.env(
                "LD_LIBRARY_PATH",
                format!("{}:{}:{}", ff.display(), ar.display(), py.join("lib").display()),
            )
            .env("PATH", if cur_path.is_empty() { n.display().to_string() } else { format!("{}:{}", n.display(), cur_path) })
            .env("PYTHONHOME", &py)
            .env("SSL_CERT_FILE", py.join("etc/tls/cert.pem"))
            .env("TMPDIR", self.data.join("tmp"));
        } else {
            c = Command::new("python3");
        }
        match self.unpacked_ytdlp() {
            // `python <dir>` runs the directory's __main__.py like the zipapp, and keeps __pycache__ in it
            Some(dir) => c.arg(dir),
            None => c.arg(self.ytdlp_file()).env("PYTHONDONTWRITEBYTECODE", "1"),
        };
        c.env("HOME", &self.data).env("PYTHONUNBUFFERED", "1").stdin(Stdio::null());
        c.args(self.common_args());
        c
    }

    fn common_args(&self) -> Vec<String> {
        let mut a = vec![
            "--cache-dir".to_string(),
            self.data.join("cache").to_string_lossy().into_owned(),
            "--no-colors".into(),
        ];
        if let Some(n) = &self.native {
            a.push("--ffmpeg-location".into());
            a.push(n.join("libffmpeg.so").to_string_lossy().into_owned());
            let qjs = n.join("libqjs.so");
            if qjs.exists() {
                a.push("--js-runtimes".into());
                a.push(format!("quickjs:{}", qjs.display()));
            }
        }
        a
    }

    pub fn ytdlp_version(&self) -> Option<String> {
        let started = std::time::Instant::now();
        let out = self.command().arg("--version").output().ok()?;
        #[cfg(target_os = "android")]
        log::info!("yt-dlp --version (interpreter start) took {:?}", started.elapsed());
        #[cfg(not(target_os = "android"))]
        let _ = started;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
    }

    /// The release tag we installed, without starting Python.
    pub fn installed_tag(&self) -> Option<String> {
        std::fs::read_to_string(self.version_file()).ok().map(|s| s.trim().to_string())
    }

    /// Seal's two update channels: stable releases or the nightly builds.
    pub fn repo(nightly: bool) -> &'static str {
        if nightly { "yt-dlp/yt-dlp-nightly-builds" } else { "yt-dlp/yt-dlp" }
    }

    /// The newest yt-dlp tag, read from the release page's redirect: the GitHub API is rate limited
    /// (60 requests an hour per address), this is not.
    pub fn latest_tag(nightly: bool) -> Result<String, String> {
        crate::update::latest_tag(Self::repo(nightly))
    }

    /// Downloads the newest yt-dlp zipapp from the chosen channel. Returns its tag.
    pub fn install_latest(&self, nightly: bool, progress: impl FnMut(f32)) -> Result<String, String> {
        let tag = Self::latest_tag(nightly)?;
        let url = format!("https://github.com/{}/releases/latest/download/yt-dlp", Self::repo(nightly));
        crate::update::download(&url, &self.ytdlp_file(), progress)?;
        std::fs::write(self.version_file(), &tag).map_err(|e| e.to_string())?;
        let _ = self.unpack_ytdlp();
        Ok(tag)
    }

    /// Seal's `getPlaylistOrVideoInfo`.
    pub fn probe(&self, url: &str, p: &Prefs) -> Result<Info, String> {
        let mut a: Vec<String> = ["--flat-playlist", "--dump-single-json", "-R", "1", "--socket-timeout", "5"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        info_common(&mut a, p);
        a.push("--".into());
        a.push(url.into());
        let started = std::time::Instant::now();
        let out = self
            .command()
            .args(&a)
            .output()
            .map_err(|e| format!("could not start the engine: {e}"))?;
        #[cfg(target_os = "android")]
        log::info!("probe took {:?}", started.elapsed());
        #[cfg(not(target_os = "android"))]
        let _ = started;
        if !out.status.success() {
            return Err(last_error(&String::from_utf8_lossy(&out.stderr)));
        }
        let v: VideoInfo = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
        let is_playlist = v.kind.as_deref() == Some("playlist");
        Ok(Info {
            title: v.title.clone(),
            uploader: v.uploader.clone().or(v.channel.clone()).unwrap_or_default(),
            duration: v.duration.map(|d| clock(d as u64)).unwrap_or_default(),
            thumb_url: pick_thumbnail(&v),
            is_playlist,
            count: v.entries.as_ref().map(|e| e.len()).unwrap_or(0),
            video: v,
        })
    }

    /// Seal's `fetchVideoInfoFromUrl`: the full info of one video (id, extractor, vcodec...).
    pub fn video_info(&self, url: &str, p: &Prefs, playlist_index: Option<usize>) -> Result<VideoInfo, String> {
        let a = video_info_args(url, p, playlist_index);
        let started = std::time::Instant::now();
        let out = self
            .command()
            .args(&a)
            .output()
            .map_err(|e| format!("could not start the engine: {e}"))?;
        if !out.status.success() {
            return Err(last_error(&String::from_utf8_lossy(&out.stderr)));
        }
        #[cfg(target_os = "android")]
        log::info!("video_info took {:?}", started.elapsed());
        #[cfg(not(target_os = "android"))]
        let _ = started;
        let v: VideoInfo = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
        // keep yt-dlp's full answer: the download reads it back instead of extracting the link a second time
        if playlist_index.is_none() && !v.id.is_empty() {
            let _ = std::fs::create_dir_all(&p.temp_dir);
            let _ = std::fs::write(info_json_path(p, &v.id), &out.stdout);
        }
        Ok(v)
    }

    /// Runs one task: Seal's custom command, or `fetchVideoInfoFromUrl` then `downloadVideo`.
    pub fn download(&self, o: &DlOpts, info: Option<&VideoInfo>, ctl: &TaskCtl, mut on: impl FnMut(Ev)) -> Result<(), String> {
        let p = &o.prefs;
        let _ = std::fs::create_dir_all(&p.config_dir);
        let _ = std::fs::create_dir_all(&p.temp_dir);
        let args = if let Some(template) = &o.custom {
            let cfg = format!("{}/command.conf", p.config_dir);
            std::fs::write(&cfg, template).map_err(|e| e.to_string())?;
            let urls: Vec<String> = o.url.split(|c| c == '\n' || c == ' ').filter(|s| !s.trim().is_empty()).map(String::from).collect();
            build_custom_args(&urls, p, &cfg)
        } else {
            let fetched;
            let info = match info {
                Some(i) => i,
                None => {
                    fetched = self.video_info(&o.url, p, (o.playlist_item > 0).then_some(o.playlist_item))?;
                    &fetched
                }
            };
            let cfg = format!("{}/{}.conf", p.config_dir, info.id);
            if p.crop_artwork {
                std::fs::write(&cfg, CROP_ARTWORK_COMMAND).map_err(|e| e.to_string())?;
            }
            let dir = if p.extract_audio || info.vcodec.as_deref() == Some("none") { &p.audio_dir } else { &p.video_dir };
            let dir = if p.private_directory { &p.private_dir } else { dir };
            std::fs::create_dir_all(dir).map_err(|e| format!("{dir}: {e}"))?;
            let mut args = build_download_args(o, info, Some(&cfg))?;
            if let Some(json) = fresh_info_json(p, &info.id).filter(|_| o.playlist_item == 0 && o.playlist_url.is_empty()) {
                args.truncate(args.len() - 2); // "--" and the link
                add(&mut args, &["--load-info-json", &json]);
            }
            args
        };
        let mut cmd = self.command();
        cmd.args(&args).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = cmd.spawn().map_err(|e| format!("could not start the engine: {e}"))?;
        let stdout = child.stdout.take().ok_or("no stdout")?;
        let stderr = child.stderr.take().ok_or("no stderr")?;
        *ctl.child.lock().unwrap() = Some(child);
        if ctl.cancelled.load(Ordering::SeqCst) {
            ctl.cancel();
        }
        let errors = Arc::new(Mutex::new(String::new()));
        let sink = errors.clone();
        let reader = std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let mut s = sink.lock().unwrap();
                s.push_str(&line);
                s.push('\n');
            }
        });
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(ev) = parse_line(&line) {
                on(ev);
            }
        }
        let status = ctl.child.lock().unwrap().as_mut().map(|c| c.wait());
        let _ = reader.join();
        if ctl.cancelled.load(Ordering::SeqCst) {
            return Err("Canceled".into());
        }
        match status {
            Some(Ok(s)) if s.success() => Ok(()),
            // Seal: a SponsorBlock outage does not fail the download
            _ if p.sponsor_block && errors.lock().unwrap().contains("Unable to communicate with SponsorBlock API") => Ok(()),
            _ => Err(last_error(&errors.lock().unwrap())),
        }
    }

    /// Port of Seal's `DownloadUtil.executeCommandInBackground`: runs yt-dlp with `--config-locations`
    /// and streams every stdout line plus parsed progress (`-1.0` when indeterminate, `0.0..=100.0` when known).
    pub fn run_custom_command(
        &self,
        url: &str,
        template: &str,
        p: &Prefs,
        task_id: i32,
        ctl: &TaskCtl,
        mut on_line: impl FnMut(f32, &str),
    ) -> Result<String, String> {
        let _ = std::fs::create_dir_all(&p.config_dir);
        let _ = std::fs::create_dir_all(&p.temp_dir);
        if !p.command_directory.is_empty() {
            let _ = std::fs::create_dir_all(&p.command_directory);
        }
        let cfg = format!("{}/command_{task_id}.conf", p.config_dir);
        std::fs::write(&cfg, template).map_err(|e| e.to_string())?;
        let urls: Vec<String> = url
            .split(|c| c == '\n' || c == ' ')
            .filter(|s| !s.trim().is_empty())
            .map(String::from)
            .collect();
        let args = build_custom_args(&urls, p, &cfg);
        let mut cmd = self.command();
        cmd.args(&args).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = cmd.spawn().map_err(|e| format!("could not start the engine: {e}"))?;
        let stdout = child.stdout.take().ok_or("no stdout")?;
        let stderr = child.stderr.take().ok_or("no stderr")?;
        *ctl.child.lock().unwrap() = Some(child);
        if ctl.cancelled.load(Ordering::SeqCst) {
            ctl.cancel();
        }
        let errors = Arc::new(Mutex::new(String::new()));
        let sink = errors.clone();
        let reader = std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let mut s = sink.lock().unwrap();
                s.push_str(&line);
                s.push('\n');
            }
        });
        let mut out = String::new();
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let progress = match parse_line(&line) {
                Some(Ev::Progress { pct, .. }) => (pct * 100.0).clamp(0.0, 100.0),
                _ => -1.0,
            };
            out.push_str(&line);
            out.push('\n');
            on_line(progress, &line);
        }
        let status = ctl.child.lock().unwrap().as_mut().map(|c| c.wait());
        let _ = reader.join();
        if ctl.cancelled.load(Ordering::SeqCst) {
            return Err("Canceled".into());
        }
        let err_str = errors.lock().unwrap().trim().to_string();
        match status {
            Some(Ok(s)) if s.success() => {
                if err_str.is_empty() {
                    Ok(out)
                } else {
                    Ok(format!("{out}\n{err_str}"))
                }
            }
            _ => Err(err_str),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Port of Seal's DownloadUtil.kt: DownloadPreferences, request building and the download flow.
// ---------------------------------------------------------------------------------------------

pub const OUTPUT_TEMPLATE_ID: &str = "%(title).200B [%(id)s].%(ext)s";
const OUTPUT_TEMPLATE_CLIPS: &str = "%(title).200B [%(section_start)d-%(section_end)d].%(ext)s";
const OUTPUT_TEMPLATE_CHAPTERS: &str = "chapter:%(title).200B/%(section_number)d - %(section_title).200B.%(ext)s";
const OUTPUT_TEMPLATE_SPLIT: &str = "%(title).200B/%(title).200B.%(ext)s";
const BASENAME: &str = "%(title).200B";
const PLAYLIST_TITLE_SUBDIRECTORY_PREFIX: &str = "%(playlist)s/";
const CROP_ARTWORK_COMMAND: &str =
    "--ppa \"ffmpeg: -c:v mjpeg -vf crop=\\\"'if(gt(ih,iw),iw,ih)':'if(gt(iw,ih),ih,iw)'\\\"\"";

/// Seal's `DownloadPreferences`, read from the settings (`createFromPreferences`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub extract_audio: bool,
    pub create_thumbnail: bool,
    pub download_playlist: bool,
    pub subdirectory_extractor: bool,
    pub subdirectory_playlist_title: bool,
    pub command_directory: String,
    pub download_subtitle: bool,
    pub embed_subtitle: bool,
    pub keep_subtitle: bool,
    pub subtitle_language: String,
    pub auto_subtitle: bool,
    pub auto_translated_subtitles: bool,
    /// 0 not specified, 1 ass, 2 srt, 3 vtt, 4 lrc
    pub convert_subtitle: usize,
    pub concurrent_fragments: u32,
    pub sponsor_block: bool,
    pub sponsor_block_category: String,
    pub cookies: bool,
    #[serde(default)]
    pub aria2c: bool,
    pub convert_audio: bool,
    /// 0 mp3, 1 m4a
    pub audio_convert_format: usize,
    pub format_sorting: bool,
    pub sorting_fields: String,
    /// 0 not specified, 1 compatibility, 2 quality
    pub video_format: usize,
    /// 0 best, 1 2160p ... 6 360p, 7 lowest
    pub video_resolution: usize,
    pub rate_limit: bool,
    pub max_download_rate: String,
    pub private_directory: bool,
    pub crop_artwork: bool,
    pub embed_thumbnail: bool,
    pub proxy: bool,
    pub proxy_url: String,
    pub output_template: String,
    pub use_download_archive: bool,
    pub embed_metadata: bool,
    pub restrict_filenames: bool,
    pub force_ipv4: bool,
    pub merge_audio_stream: bool,
    pub merge_to_mkv: bool,
    pub debug: bool,
    /// Seal's `formatIdString`: ids picked on the format page, joined with `+`.
    pub format_id: String,
    pub new_title: String,
    pub video_clips: Vec<(u64, u64)>,
    pub split_by_chapter: bool,
    /// Seal's `useCustomAudioPreset`, `audioFormat` (0 any, 1 opus, 2 m4a) and `audioQuality` (0 best .. 5 lowest).
    pub use_custom_audio_preset: bool,
    pub audio_format: usize,
    pub audio_quality: usize,
    // where things live
    pub video_dir: String,
    pub audio_dir: String,
    pub private_dir: String,
    pub cookies_file: String,
    pub user_agent: String,
    pub archive_file: String,
    pub config_dir: String,
    pub temp_dir: String,
}

impl Prefs {
    pub fn from_settings(s: &Settings, data: &std::path::Path) -> Self {
        use crate::settings::{AUDIO_CONVERT, SUB_CONVERT, VIDEO_FORMATS, VIDEO_QUALITY};
        let download_subtitle = s.on("subtitle");
        let embed_subtitle = s.on("embed_subtitle");
        let mut template = s.get("output_template");
        if template.trim().is_empty() {
            template = OUTPUT_TEMPLATE_ID.into();
        }
        Prefs {
            extract_audio: s.on("extract_audio"),
            create_thumbnail: s.on("thumbnail"),
            download_playlist: s.on("playlist"),
            subdirectory_extractor: s.on("sub-directory"),
            subdirectory_playlist_title: s.on("subdirectory_playlist_title"),
            command_directory: s.dir("custom"),
            download_subtitle,
            embed_subtitle,
            keep_subtitle: s.on("keep_subtitle"),
            subtitle_language: s.get("sub_lang"),
            auto_subtitle: s.on("auto_subtitle"),
            auto_translated_subtitles: s.on("translated_subs"),
            convert_subtitle: s.idx("convert_subtitle", SUB_CONVERT),
            concurrent_fragments: s.get("concurrent").parse().unwrap_or(8),
            sponsor_block: s.on("sponsorblock"),
            sponsor_block_category: s.get("sponsorblock_categories"),
            cookies: s.on("use_cookies") && !s.cookie_profiles.is_empty() || !s.get("cookies_file").trim().is_empty(),
            aria2c: s.on("aria2c"),
            convert_audio: s.on("audio_convert"),
            audio_convert_format: s.idx("audio_convert_format", AUDIO_CONVERT),
            format_sorting: s.on("format_sorting"),
            sorting_fields: s.get("sorting_fields"),
            video_format: s.idx("video_format", VIDEO_FORMATS) + 1,
            video_resolution: s.idx("video_quality", VIDEO_QUALITY),
            rate_limit: s.on("rate_limit"),
            max_download_rate: s.get("max_rate"),
            private_directory: s.on("private_directory"),
            crop_artwork: s.on("crop_artwork"),
            embed_thumbnail: s.on("embed_thumbnail"),
            proxy: s.on("proxy") && !s.get("proxy_url").trim().is_empty(),
            proxy_url: s.get("proxy_url"),
            output_template: template,
            use_download_archive: s.on("download_archive"),
            embed_metadata: s.on("embed_metadata"),
            restrict_filenames: s.on("restrict_filenames"),
            force_ipv4: s.on("force_ipv4"),
            merge_audio_stream: s.on("multi_audio_stream"),
            merge_to_mkv: (download_subtitle && embed_subtitle) || s.on("merge_to_mkv"),
            debug: s.on("debug"),
            format_id: String::new(),
            new_title: String::new(),
            video_clips: Vec::new(),
            split_by_chapter: false,
            use_custom_audio_preset: s.get("custom_audio_preset") == "1",
            audio_format: s.get("audio_format_preferred").parse().unwrap_or(0),
            audio_quality: s.get("audio_quality").parse().unwrap_or(0),
            video_dir: s.dir("video"),
            audio_dir: s.dir("audio"),
            private_dir: s.dir("private"),
            cookies_file: if s.on("use_cookies") && !s.cookie_profiles.is_empty() {
                data.join("cookies.txt").to_string_lossy().into_owned()
            } else {
                s.get("cookies_file")
            },
            user_agent: if s.on("user_agent") { s.get("user_agent_string") } else { String::new() },
            archive_file: data.join("archive.txt").to_string_lossy().into_owned(),
            config_dir: data.join("config").to_string_lossy().into_owned(),
            temp_dir: data.join("tmp").to_string_lossy().into_owned(),
        }
    }
}

/// The parts of Seal's `VideoInfo` the download flow reads.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct VideoInfo {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub uploader: Option<String>,
    #[serde(default)]
    pub channel: Option<String>,
    #[serde(default)]
    pub duration: Option<f64>,
    #[serde(default)]
    pub extractor: Option<String>,
    #[serde(default)]
    pub extractor_key: Option<String>,
    #[serde(default)]
    pub vcodec: Option<String>,
    #[serde(default)]
    pub playlist: Option<String>,
    #[serde(default)]
    pub original_url: Option<String>,
    #[serde(default)]
    pub webpage_url: Option<String>,
    #[serde(default)]
    pub thumbnail: Option<String>,
    #[serde(default)]
    pub thumbnails: Option<Vec<serde_json::Value>>,
    #[serde(default, rename = "_type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub entries: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    pub formats: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    pub requested_formats: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    pub requested_downloads: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    pub subtitles: Option<serde_json::Map<String, serde_json::Value>>,
    #[serde(default)]
    pub automatic_captions: Option<serde_json::Map<String, serde_json::Value>>,
    #[serde(default)]
    pub chapters: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    pub acodec: Option<String>,
    #[serde(default)]
    pub ext: Option<String>,
}

/// What the UI shows about a link (Seal's playlist-or-video info).
#[derive(Clone, Debug, Default)]
pub struct Info {
    pub title: String,
    pub uploader: String,
    pub duration: String,
    pub thumb_url: String,
    pub is_playlist: bool,
    pub count: usize,
    pub video: VideoInfo,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DlOpts {
    pub url: String,
    pub prefs: Prefs,
    /// Some(template) runs Seal's custom command task instead of a normal download.
    pub custom: Option<String>,
    pub playlist_url: String,
    pub playlist_item: usize,
    /// yt-dlp appends the final file path here once it is moved into place.
    pub path_file: String,
}

/// The fields of one yt-dlp format that the format page shows (Seal's `Format`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Format {
    pub id: String,
    pub format: String,
    pub ext: String,
    pub vcodec: String,
    pub acodec: String,
    pub tbr: Option<f64>,
    pub file_size: Option<f64>,
    pub url: String,
}

impl Format {
    pub fn from_json(v: &serde_json::Value) -> Format {
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let n = |k: &str| v.get(k).and_then(|x| x.as_f64());
        Format {
            id: s("format_id"),
            format: s("format"),
            ext: s("ext"),
            vcodec: s("vcodec"),
            acodec: s("acodec"),
            tbr: n("tbr"),
            file_size: n("filesize").or(n("filesize_approx")),
            url: s("url"),
        }
    }

    /// `containsVideo` / `containsAudio`: a codec that is neither "none" nor unknown.
    pub fn has_video(&self) -> bool {
        !self.vcodec.is_empty() && self.vcodec != "none"
    }
    pub fn has_audio(&self) -> bool {
        !self.acodec.is_empty() && self.acodec != "none"
    }

    /// The text under a format's title: size and bitrate, then container and codecs.
    pub fn lines(&self, duration: f64) -> (String, String) {
        let size = self.file_size.or(self.tbr.map(|t| t * duration * 125.0)).unwrap_or(0.0);
        let tbr = match self.tbr {
            None => String::new(),
            Some(t) if t < 1024.0 => format!("{t:.1} Kbps"),
            Some(t) => format!("{:.2} Mbps", t / 1024.0),
        };
        let size_text = crate::history::file_size_text(size as u64);
        let first = connect_with(&size_text, &tbr, " ");
        let v = self.vcodec.split('.').next().unwrap_or("");
        let a = self.acodec.split('.').next().unwrap_or("");
        let codec = [v, a].iter().filter(|c| !c.is_empty()).cloned().collect::<Vec<_>>().join(" ");
        let codec = if codec.trim().is_empty() { String::new() } else { format!("({codec})") };
        (first, connect_with(&self.ext, &codec, " ").to_uppercase())
    }
}

fn connect_with(a: &str, b: &str, d: &str) -> String {
    [a, b].iter().filter(|x| !x.trim().is_empty()).cloned().collect::<Vec<_>>().join(d)
}

impl VideoInfo {
    pub fn all_formats(&self) -> Vec<Format> {
        self.formats.iter().flatten().map(Format::from_json).collect()
    }

    /// `requestedFormats`, or the ones of `requestedDownloads`: what yt-dlp would pick by itself.
    pub fn suggested(&self) -> Vec<Format> {
        if let Some(r) = self.requested_formats.as_ref().filter(|r| !r.is_empty()) {
            return r.iter().map(Format::from_json).collect();
        }
        self.requested_downloads
            .iter()
            .flatten()
            .flat_map(|d| d.get("requested_formats").and_then(|r| r.as_array()).cloned().unwrap_or_default())
            .map(|v| Format::from_json(&v))
            .collect()
    }

    /// Subtitle languages with their display names, manually made ones first (`suggestedSubtitleMap`).
    pub fn subtitle_langs(&self) -> (Vec<(String, String)>, Vec<(String, String)>) {
        let name = |v: &serde_json::Value, code: &str| {
            v.as_array().and_then(|a| a.first()).and_then(|f| f.get("name")).and_then(|n| n.as_str()).unwrap_or(code).to_string()
        };
        let subs: Vec<(String, String)> = self.subtitles.iter().flat_map(|m| m.iter()).map(|(k, v)| (k.clone(), name(v, k))).collect();
        let autos: Vec<(String, String)> = self.automatic_captions.iter().flat_map(|m| m.iter()).map(|(k, v)| (k.clone(), name(v, k))).collect();
        if !subs.is_empty() {
            let others = autos;
            (subs, others)
        } else {
            let (orig, others): (Vec<_>, Vec<_>) = autos.into_iter().partition(|(k, _)| k.ends_with("-orig"));
            (orig, others)
        }
    }
}

fn connect(a: &str, b: &str) -> String {
    match (a.is_empty(), b.is_empty()) {
        (true, _) => b.to_string(),
        (_, true) => a.to_string(),
        _ => format!("{a},{b}"),
    }
}

fn audio_format_sorter(p: &Prefs) -> String {
    if !p.use_custom_audio_preset {
        return String::new();
    }
    let format = match p.audio_format {
        2 => "acodec:aac",
        1 => "acodec:opus",
        _ => "",
    };
    let quality = match p.audio_quality {
        1 => "abr~192",
        2 => "abr~128",
        3 => "abr~64",
        _ => "",
    };
    connect(format, quality)
}

fn video_format_sorter(p: &Prefs) -> String {
    let format = match p.video_format {
        1 => "proto,vcodec:h264,ext",
        2 => "vcodec:vp9.2", // supportAv1HardwareDecoding is false here
        _ => "",
    };
    let res = match p.video_resolution {
        1 => "res:2160",
        2 => "res:1440",
        3 => "res:1080",
        4 => "res:720",
        5 => "res:480",
        6 => "res:360",
        7 => "+res",
        _ => "",
    };
    if p.video_format == 1 {
        connect(format, res)
    } else {
        connect(res, format)
    }
}

pub fn format_sorter(p: &Prefs) -> String {
    connect(&video_format_sorter(p), &audio_format_sorter(p))
}

fn apply_format_sorter(a: &mut Vec<String>, p: &Prefs, sorter: &str) {
    if p.format_sorting && !p.sorting_fields.is_empty() {
        add(a, &["-S", &p.sorting_fields]);
    } else if !sorter.is_empty() {
        add(a, &["-S", sorter]);
    }
}

fn add(a: &mut Vec<String>, v: &[&str]) {
    a.extend(v.iter().map(|x| x.to_string()));
}

fn convert_subs(a: &mut Vec<String>, p: &Prefs) {
    if let Some(f) = ["", "ass", "lrc", "srt", "vtt"].get(p.convert_subtitle).filter(|f| !f.is_empty()) {
        add(a, &["--convert-subs", f]);
    }
}

fn auto_subs(a: &mut Vec<String>, p: &Prefs) {
    if p.auto_subtitle {
        add(a, &["--write-auto-subs"]);
        if !p.auto_translated_subtitles {
            add(a, &["--extractor-args", "youtube:skip=translated_subs"]);
        }
    }
}

fn enable_cookies(a: &mut Vec<String>, p: &Prefs) {
    add(a, &["--cookies", &p.cookies_file]);
    if !p.user_agent.is_empty() {
        add(a, &["--add-header", &format!("User-Agent:{}", p.user_agent)]);
    }
}

/// `addOptionsForVideoDownloads` (without format selection by id, which needs the format page).
fn video_options(a: &mut Vec<String>, p: &Prefs) {
    add(a, &["--add-metadata", "--no-embed-info-json"]);
    if !p.format_id.is_empty() {
        add(a, &["-f", &p.format_id]);
        if p.merge_audio_stream {
            add(a, &["--audio-multistreams"]);
        }
    } else {
        apply_format_sorter(a, p, &format_sorter(p));
    }
    if p.download_subtitle {
        auto_subs(a, p);
        if !p.subtitle_language.is_empty() {
            add(a, &["--sub-langs", &p.subtitle_language]);
        }
        if p.embed_subtitle {
            add(a, &["--embed-subs"]);
            if p.keep_subtitle {
                add(a, &["--write-subs"]);
            }
        } else {
            add(a, &["--write-subs"]);
        }
        convert_subs(a, p);
    }
    if p.merge_to_mkv {
        add(a, &["--remux-video", "mkv", "--merge-output-format", "mkv"]);
    }
    if p.embed_thumbnail {
        add(a, &["--embed-thumbnail"]);
    }
    add(a, &["--embed-chapters"]);
}

/// `addOptionsForAudioDownloads`.
fn audio_options(a: &mut Vec<String>, p: &Prefs, playlist_url: &str, config: Option<&str>) {
    add(a, &["-x"]);
    if p.download_subtitle {
        add(a, &["--write-subs"]);
        auto_subs(a, p);
        if !p.subtitle_language.is_empty() {
            add(a, &["--sub-langs", &p.subtitle_language]);
        }
        convert_subs(a, p);
    }
    if !p.format_id.is_empty() {
        add(a, &["-f", &p.format_id]);
        if p.merge_audio_stream {
            add(a, &["--audio-multistreams"]);
        }
    } else if p.convert_audio {
        add(a, &["--audio-format", if p.audio_convert_format == 1 { "m4a" } else { "mp3" }]);
    } else {
        apply_format_sorter(a, p, &audio_format_sorter(p));
    }
    if p.embed_metadata {
        add(a, &["--embed-metadata", "--embed-thumbnail", "--convert-thumbnails", "jpg"]);
        if p.crop_artwork {
            if let Some(cfg) = config {
                add(a, &["--config", cfg]);
            }
        }
    }
    add(a, &["--parse-metadata", "%(release_year,upload_date)s:%(meta_date)s"]);
    if !playlist_url.is_empty() {
        add(a, &["--parse-metadata", "%(album,playlist,title)s:%(meta_album)s"]);
        add(a, &["--parse-metadata", "%(track_number,playlist_index)d:%(meta_track)s"]);
    } else {
        add(a, &["--parse-metadata", "%(album,title)s:%(meta_album)s"]);
    }
}

/// The options Seal puts on every info request (`fetchVideoInfoFromUrl` / `getPlaylistOrVideoInfo`).
fn info_common(a: &mut Vec<String>, p: &Prefs) {
    add(a, &["-o", BASENAME]);
    if p.restrict_filenames {
        add(a, &["--restrict-filenames"]);
    }
    if p.extract_audio {
        add(a, &["-x"]);
    }
    apply_format_sorter(a, p, &format_sorter(p));
    if p.cookies {
        enable_cookies(a, p);
    }
    if p.proxy {
        add(a, &["--proxy", &p.proxy_url]);
    }
    if p.force_ipv4 {
        add(a, &["-4"]);
    }
}

fn enable_aria2c(a: &mut Vec<String>) {
    #[cfg(target_os = "android")]
    add(a, &["--downloader", "libaria2c.so"]);
    #[cfg(not(target_os = "android"))]
    add(a, &["--downloader", "aria2c"]);
}

/// `executeCustomCommandTask`: the template goes through a config file.
pub fn build_custom_args(urls: &[String], p: &Prefs, config_file: &str) -> Vec<String> {
    let mut a = Vec::new();
    if !p.command_directory.is_empty() {
        add(&mut a, &["-P", &p.command_directory]);
    }
    add(&mut a, &["--newline"]);
    if p.aria2c {
        enable_aria2c(&mut a);
    }
    if p.use_download_archive {
        add(&mut a, &["--download-archive", &p.archive_file]);
    }
    if p.restrict_filenames {
        add(&mut a, &["--restrict-filenames"]);
    }
    add(&mut a, &["--config-locations", config_file]);
    if p.cookies {
        enable_cookies(&mut a, p);
    }
    a.push("--".into());
    a.extend(urls.iter().cloned());
    a
}

/// `downloadVideo`. Errors are Seal's own (`download_archive_error`).
pub fn build_download_args(o: &DlOpts, info: &VideoInfo, config_file: Option<&str>) -> Result<Vec<String>, String> {
    let p = &o.prefs;
    let mut a: Vec<String> = Vec::new();
    let mut path = String::new();
    let mut output = String::new();
    add(&mut a, &["--no-mtime"]);
    if p.cookies {
        enable_cookies(&mut a, p);
    }
    if p.restrict_filenames {
        add(&mut a, &["--restrict-filenames"]);
    }
    if p.proxy {
        add(&mut a, &["--proxy", &p.proxy_url]);
    }
    if p.force_ipv4 {
        add(&mut a, &["-4"]);
    }
    if p.debug {
        add(&mut a, &["-v"]);
    }
    if p.use_download_archive {
        let content = std::fs::read_to_string(&p.archive_file).unwrap_or_default();
        let key = format!("{} {}", info.extractor.clone().unwrap_or_default(), info.id);
        if content.contains(&key) {
            return Err("The video is already in the download archive".into());
        }
        add(&mut a, &["--download-archive", &p.archive_file]);
    }
    if p.rate_limit && p.max_download_rate.parse::<u32>().map(|r| (1..=1_000_000).contains(&r)).unwrap_or(false) {
        add(&mut a, &["-r", &format!("{}K", p.max_download_rate)]);
    }
    if o.playlist_item != 0 && p.download_playlist {
        add(&mut a, &["--playlist-items", &o.playlist_item.to_string()]);
        if p.subdirectory_playlist_title && info.playlist.as_deref().map(|s| !s.is_empty()).unwrap_or(false) {
            output.push_str(PLAYLIST_TITLE_SUBDIRECTORY_PREFIX);
        }
    } else {
        add(&mut a, &["--no-playlist"]);
    }
    if p.aria2c {
        enable_aria2c(&mut a);
    } else if p.concurrent_fragments > 1 {
        add(&mut a, &["--concurrent-fragments", &p.concurrent_fragments.to_string()]);
    }
    if p.extract_audio || info.vcodec.as_deref() == Some("none") {
        path.push_str(if p.private_directory { &p.private_dir } else { &p.audio_dir });
        audio_options(&mut a, p, &o.playlist_url, config_file);
    } else {
        path.push_str(if p.private_directory { &p.private_dir } else { &p.video_dir });
        video_options(&mut a, p);
    }
    if p.sponsor_block {
        add(&mut a, &["--sponsorblock-remove", &p.sponsor_block_category]);
    }
    if p.create_thumbnail {
        add(&mut a, &["--write-thumbnail", "--convert-thumbnails", "png"]);
    }
    if p.subdirectory_extractor {
        path.push('/');
        path.push_str(info.extractor_key.as_deref().unwrap_or(""));
    }
    add(&mut a, &["-P", &path]);
    for (start, end) in &p.video_clips {
        add(&mut a, &["--download-sections", &format!("*{start}-{end}")]);
    }
    if !p.new_title.is_empty() {
        add(&mut a, &["--replace-in-metadata", "title", ".+", &p.new_title]);
    }
    add(&mut a, &["-P", &format!("temp:{}", p.temp_dir)]);
    if p.split_by_chapter {
        add(&mut a, &["-o", OUTPUT_TEMPLATE_CHAPTERS]);
        add(&mut a, &["--split-chapters"]);
    }
    let tmpl = if p.split_by_chapter {
        OUTPUT_TEMPLATE_SPLIT
    } else if p.video_clips.is_empty() {
        &p.output_template
    } else {
        OUTPUT_TEMPLATE_CLIPS
    };
    output.push_str(tmpl);
    add(&mut a, &["-o", &output]);
    add(&mut a, &["--newline", "--progress-template"]);
    add(&mut a, &["download:ASD|%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s"]);
    if !o.path_file.is_empty() {
        add(&mut a, &["--print-to-file", "after_move:filepath", &o.path_file]);
    }
    a.push("--".into());
    a.push(if o.playlist_url.is_empty() {
        info.original_url.clone().or(info.webpage_url.clone()).unwrap_or_else(|| o.url.clone())
    } else {
        o.playlist_url.clone()
    });
    Ok(a)
}

/// The yt-dlp arguments of `Engine::video_info`. Two calls with the same arguments give the same answer,
/// which is what lets the app reuse a fetch started ahead of time.
pub fn video_info_args(url: &str, p: &Prefs, playlist_index: Option<usize>) -> Vec<String> {
    let mut a: Vec<String> = Vec::new();
    info_common(&mut a, p);
    auto_subs(&mut a, p);
    match playlist_index {
        Some(i) => add(&mut a, &["--playlist-items", &i.to_string(), "--dump-json"]),
        None => add(&mut a, &["--dump-single-json"]),
    }
    add(&mut a, &["-R", "1", "--no-playlist", "--socket-timeout", "5", "--"]);
    a.push(url.into());
    a
}

fn info_json_path(p: &Prefs, id: &str) -> String {
    let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    format!("{}/{safe}.info.json", p.temp_dir)
}

/// The info `video_info` saved for this video, if it is recent enough that its format links still work.
fn fresh_info_json(p: &Prefs, id: &str) -> Option<String> {
    if id.is_empty() {
        return None;
    }
    let path = info_json_path(p, id);
    let age = std::fs::metadata(&path).ok()?.modified().ok()?.elapsed().ok()?;
    (age < std::time::Duration::from_secs(20 * 60)).then_some(path)
}

/// Every thumbnail Slint can show, best first. yt-dlp lists the biggest last and the biggest does not always
/// exist (YouTube answers 404 for `maxresdefault.jpg` on many videos), so the caller tries them in order.
pub fn thumbnail_candidates(v: &VideoInfo) -> Vec<String> {
    let ok_ext = |u: &str| {
        let u = u.split('?').next().unwrap_or(u);
        u.ends_with(".jpg") || u.ends_with(".jpeg") || u.ends_with(".png")
    };
    let mut out: Vec<String> = Vec::new();
    for t in v.thumbnails.iter().flatten().rev() {
        if let Some(u) = t.get("url").and_then(|u| u.as_str()).filter(|u| ok_ext(u)) {
            out.push(u.to_string());
        }
    }
    if let Some(u) = v.thumbnail.as_deref().filter(|u| ok_ext(u)) {
        out.push(u.to_string());
    }
    // YouTube always has this one
    if v.extractor_key.as_deref() == Some("Youtube") && !v.id.is_empty() {
        out.push(format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", v.id));
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|u| seen.insert(u.clone()));
    out
}

/// The same for one entry of a flat playlist (a JSON object).
pub fn thumbnail_candidates_json(v: &serde_json::Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(list) = v.get("thumbnails").and_then(|t| t.as_array()) {
        for t in list.iter().rev() {
            if let Some(u) = t.get("url").and_then(|u| u.as_str()) {
                let bare = u.split('?').next().unwrap_or(u);
                if bare.ends_with(".jpg") || bare.ends_with(".jpeg") || bare.ends_with(".png") {
                    out.push(u.to_string());
                }
            }
        }
    }
    if out.is_empty() {
        if let Some(id) = v.get("id").and_then(|i| i.as_str()).filter(|_| v.get("ie_key").and_then(|k| k.as_str()) == Some("Youtube")) {
            out.push(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"));
        }
    }
    out
}

pub fn pick_thumbnail(v: &VideoInfo) -> String {
    v.thumbnails
        .iter()
        .flatten()
        .filter_map(|t| t.get("url").and_then(|u| u.as_str()))
        .filter(|u| {
            let u = u.split('?').next().unwrap_or(u);
            u.ends_with(".jpg") || u.ends_with(".jpeg") || u.ends_with(".png")
        })
        .last()
        .map(String::from)
        .or(v.thumbnail.clone().filter(|u| !u.contains(".webp")))
        .unwrap_or_default()
}

pub fn clock(s: u64) -> String {
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

fn last_error(stderr: &str) -> String {
    let line = stderr
        .lines()
        .rev()
        .find(|l| l.starts_with("ERROR"))
        .or_else(|| stderr.lines().rev().find(|l| !l.trim().is_empty()))
        .unwrap_or("The engine stopped without a message");
    line.trim_start_matches("ERROR: ").trim().to_string()
}

pub const PROGRESS_TAG: &str = "ASD|";

pub fn parse_line(line: &str) -> Option<Ev> {
    if let Some(rest) = line.strip_prefix(PROGRESS_TAG) {
        let mut f = rest.split('|');
        let pct = f.next()?.trim().trim_end_matches('%').parse::<f32>().ok()?;
        let speed = f.next().unwrap_or("").trim().to_string();
        let eta = f.next().unwrap_or("").trim().to_string();
        return Some(Ev::Progress { pct: pct / 100.0, speed, eta });
    }
    // yt-dlp's own line, which is all a custom command prints: "[download]  12.3% of ~ 4MiB at 1MiB/s ETA 00:03"
    if let Some(rest) = line.strip_prefix("[download]") {
        if let Some(i) = rest.find('%') {
            if let Ok(pct) = rest[..i].trim().parse::<f32>() {
                let speed = rest.split(" at ").nth(1).and_then(|s| s.split(' ').next()).unwrap_or("").to_string();
                let eta = rest.split("ETA ").nth(1).unwrap_or("").trim().to_string();
                return Some(Ev::Progress { pct: pct / 100.0, speed, eta });
            }
        }
        if let Some(rest) = rest.trim().strip_prefix("Downloading item ") {
            return Some(Ev::Stage(format!("Item {rest}")));
        }
    }
    for (tag, label) in [
        ("[Merger]", "Merging"),
        ("[ExtractAudio]", "Extracting audio"),
        ("[EmbedThumbnail]", "Embedding thumbnail"),
        ("[Metadata]", "Writing metadata"),
        ("[EmbedSubtitle]", "Embedding subtitles"),
        ("[SponsorBlock]", "Checking SponsorBlock"),
        ("[ModifyChapters]", "Removing segments"),
        ("[VideoRemuxer]", "Remuxing"),
        ("[ThumbnailsConvertor]", "Converting thumbnail"),
    ] {
        if line.starts_with(tag) {
            return Some(Ev::Stage(label.into()));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> (DlOpts, VideoInfo) {
        let mut o = DlOpts { url: "https://example.com/v".into(), ..Default::default() };
        o.prefs = Prefs::from_settings(&Settings::default(), std::path::Path::new("/tmp/asena-test"));
        let v = VideoInfo { id: "abc".into(), extractor: Some("youtube".into()), extractor_key: Some("Youtube".into()), ..Default::default() };
        (o, v)
    }

    fn has(a: &[String], pair: &[&str]) -> bool {
        a.windows(pair.len()).any(|w| w.iter().zip(pair).all(|(x, y)| x == y))
    }

    #[test]
    fn progress_line_parses() {
        match parse_line("ASD| 12.5%|1.20MiB/s|00:31") {
            Some(Ev::Progress { pct, speed, eta }) => {
                assert!((pct - 0.125).abs() < 1e-6);
                assert_eq!(speed, "1.20MiB/s");
                assert_eq!(eta, "00:31");
            }
            _ => panic!("not a progress event"),
        }
        match parse_line("[download]  42.0% of ~ 4.00MiB at  1.00MiB/s ETA 00:03") {
            Some(Ev::Progress { pct, .. }) => assert!((pct - 0.42).abs() < 1e-6),
            _ => panic!("yt-dlp line not parsed"),
        }
        assert!(parse_line("[youtube] abc: Downloading webpage").is_none());
    }

    #[test]
    fn video_download_matches_seal() {
        let (mut o, v) = opts();
        o.prefs.video_resolution = 4; // 720p
        let a = build_download_args(&o, &v, None).unwrap();
        // default: prefer quality -> "res:720,vcodec:vp9.2"
        assert!(has(&a, &["-S", "res:720,vcodec:vp9.2"]));
        assert!(has(&a, &["--add-metadata", "--no-embed-info-json"]));
        assert!(a.contains(&"--embed-chapters".into()));
        assert!(a.contains(&"--no-playlist".into()));
        assert!(has(&a, &["--concurrent-fragments", "8"]));
        assert!(has(&a, &["-o", OUTPUT_TEMPLATE_ID]));
        assert!(has(&a, &["-P", &o.prefs.video_dir]));
        assert_eq!(a.last().unwrap(), "https://example.com/v");
    }

    #[test]
    fn compatibility_sorter_puts_codec_first() {
        let (mut o, _) = opts();
        o.prefs.video_format = 1;
        o.prefs.video_resolution = 3;
        assert_eq!(format_sorter(&o.prefs), "proto,vcodec:h264,ext,res:1080");
    }

    #[test]
    fn audio_download_matches_seal() {
        let (mut o, v) = opts();
        o.prefs.extract_audio = true;
        o.prefs.convert_audio = true;
        o.prefs.audio_convert_format = 1;
        o.playlist_item = 3;
        o.prefs.download_playlist = true;
        let a = build_download_args(&o, &v, None).unwrap();
        assert!(a.contains(&"-x".into()));
        assert!(has(&a, &["--audio-format", "m4a"]));
        assert!(has(&a, &["--playlist-items", "3"]));
        assert!(has(&a, &["--parse-metadata", "%(album,title)s:%(meta_album)s"]));
        assert!(has(&a, &["-P", &o.prefs.audio_dir]));
    }

    #[test]
    fn custom_command_uses_a_config_file() {
        let (mut o, _) = opts();
        o.prefs.command_directory = "/x".into();
        let a = build_custom_args(&["https://a".into(), "https://b".into()], &o.prefs, "/tmp/c.conf");
        assert!(has(&a, &["-P", "/x"]));
        assert!(has(&a, &["--config-locations", "/tmp/c.conf"]));
        assert_eq!(&a[a.len() - 2..], ["https://a", "https://b"]);
    }

    #[test]
    fn rate_limit_and_archive() {
        let (mut o, v) = opts();
        o.prefs.rate_limit = true;
        o.prefs.max_download_rate = "500".into();
        o.prefs.use_download_archive = true;
        let dir = std::env::temp_dir().join("asena-archive-test");
        let _ = std::fs::create_dir_all(&dir);
        o.prefs.archive_file = dir.join("a.txt").to_string_lossy().into_owned();
        std::fs::write(&o.prefs.archive_file, "").unwrap();
        let a = build_download_args(&o, &v, None).unwrap();
        assert!(has(&a, &["-r", "500K"]));
        std::fs::write(&o.prefs.archive_file, "youtube abc\n").unwrap();
        assert!(build_download_args(&o, &v, None).is_err());
    }

    #[test]
    fn chosen_format_ids_replace_the_sorter() {
        let (mut o, v) = opts();
        o.prefs.format_id = "137+251".into();
        o.prefs.merge_audio_stream = true;
        o.prefs.new_title = "My title".into();
        let a = build_download_args(&o, &v, None).unwrap();
        assert!(has(&a, &["-f", "137+251"]));
        assert!(a.contains(&"--audio-multistreams".into()));
        assert!(!a.contains(&"-S".into()));
        assert!(has(&a, &["--replace-in-metadata", "title", ".+", "My title"]));
    }

    #[test]
    fn custom_audio_preset_builds_the_sorter() {
        let (mut o, _) = opts();
        assert_eq!(audio_format_sorter(&o.prefs), "");
        o.prefs.use_custom_audio_preset = true;
        o.prefs.audio_format = 2;
        o.prefs.audio_quality = 2;
        assert_eq!(audio_format_sorter(&o.prefs), "acodec:aac,abr~128");
        o.prefs.audio_format = 0;
        o.prefs.audio_quality = 4;
        assert_eq!(audio_format_sorter(&o.prefs), "");
    }

    #[test]
    fn format_lines_read_like_seal() {
        let f = Format { id: "251".into(), format: "251 - audio only".into(), ext: "webm".into(), vcodec: "none".into(), acodec: "opus".into(), tbr: Some(128.0), file_size: Some(2_000_000.0), url: String::new() };
        assert!(f.has_audio() && !f.has_video());
        let (a, b) = f.lines(180.0);
        assert_eq!(a, "1.91 MB 128.0 Kbps");
        assert_eq!(b, "WEBM (NONE OPUS)");
    }

    #[test]
    fn thumbnails_fall_back_from_the_biggest() {
        let v = VideoInfo {
            id: "abc".into(),
            extractor_key: Some("Youtube".into()),
            thumbnails: Some(vec![
                serde_json::json!({"url": "https://i.ytimg.com/vi/abc/hq720.jpg"}),
                serde_json::json!({"url": "https://i.ytimg.com/vi_webp/abc/hq720.webp"}),
                serde_json::json!({"url": "https://i.ytimg.com/vi/abc/maxresdefault.jpg"}),
            ]),
            ..Default::default()
        };
        let c = thumbnail_candidates(&v);
        assert_eq!(c[0], "https://i.ytimg.com/vi/abc/maxresdefault.jpg");
        assert_eq!(c[1], "https://i.ytimg.com/vi/abc/hq720.jpg");
        assert_eq!(c.last().unwrap(), "https://i.ytimg.com/vi/abc/hqdefault.jpg");
        assert!(!c.iter().any(|u| u.ends_with(".webp")));
    }

    #[test]
    fn error_line_is_picked() {
        let e = last_error("WARNING: x\nERROR: [youtube] abc: Video unavailable\n");
        assert_eq!(e, "[youtube] abc: Video unavailable");
    }

    #[test]
    fn clips_and_split_by_chapter_match_seal() {
        let (mut o, info) = opts();
        o.prefs.video_clips = vec![(10, 45)];
        let a = build_download_args(&o, &info, None).unwrap();
        assert!(has(&a, &["--download-sections", "*10-45"]));
        assert!(has(&a, &["-o", OUTPUT_TEMPLATE_CLIPS]));

        let (mut o2, info2) = opts();
        o2.prefs.split_by_chapter = true;
        let a2 = build_download_args(&o2, &info2, None).unwrap();
        assert!(has(&a2, &["-o", OUTPUT_TEMPLATE_CHAPTERS]));
        assert!(a2.contains(&"--split-chapters".into()));
        assert!(has(&a2, &["-o", OUTPUT_TEMPLATE_SPLIT]));
    }

    #[test]
    fn aria2c_replaces_concurrent_fragments() {
        let (mut o, info) = opts();
        o.prefs.aria2c = true;
        o.prefs.concurrent_fragments = 8;
        let a = build_download_args(&o, &info, None).unwrap();
        assert!(a.contains(&"--downloader".into()));
        assert!(!a.contains(&"--concurrent-fragments".into()));
    }
}
