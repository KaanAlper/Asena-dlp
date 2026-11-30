//! Runs the real engine once: asena-smoke <url> [audio]. Needs python3 and the network.
use asena_dlp::engine::{build_download_args, DlOpts, Engine, Ev, Prefs, TaskCtl};
use asena_dlp::settings::Settings;

fn main() {
    let url = std::env::args().nth(1).expect("url");
    let audio = std::env::args().nth(2).as_deref() == Some("audio");
    let data = std::env::temp_dir().join("asena-smoke");
    std::fs::create_dir_all(&data).unwrap();
    let engine = Engine { data: data.clone(), native: None };
    if !engine.has_ytdlp() {
        println!("installing yt-dlp: {:?}", engine.install_latest(false, |_| {}));
    }
    println!("yt-dlp {:?}", engine.ytdlp_version());
    let mut st = Settings::default();
    st.set("video_dir", data.join("video").to_string_lossy());
    st.set("audio_dir", data.join("audio").to_string_lossy());
    let mut prefs = Prefs::from_settings(&st, &data);
    prefs.extract_audio = audio;
    prefs.video_resolution = 6; // 360p keeps it small
    let info = engine.probe(&url, &prefs).expect("probe");
    println!("probe: {:?} by {:?} ({}) playlist={}", info.title, info.uploader, info.duration, info.is_playlist);
    let o = DlOpts { url, prefs, path_file: data.join("last.txt").to_string_lossy().into_owned(), ..Default::default() };
    let v = engine.video_info(&o.url, &o.prefs, None).expect("video_info");
    println!("args: {:?}", build_download_args(&o, &v, None).unwrap());
    let ctl = TaskCtl::default();
    let r = engine.download(&o, None, &ctl, |e| match e {
        Ev::Progress { pct, speed, eta } => println!("  {:5.1}% {speed} ETA {eta}", pct * 100.0),
        Ev::Stage(s) => println!("  [{s}]"),
    });
    println!("result: {r:?}");
    println!("file: {:?}", std::fs::read_to_string(data.join("last.txt")));
}
