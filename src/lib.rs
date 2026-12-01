//! Asena-dlp: a yt-dlp front end written in Rust (Slint UI), for Android and desktop.

slint::include_modules!();

mod app;
pub mod engine;
mod platform;
pub mod settings;
pub mod update;
pub mod theme;
pub mod text;
pub mod queue;
pub mod history;
pub mod formats;
pub mod i18n;

mod icons {
    include!(concat!(env!("OUT_DIR"), "/icons.rs"));
}

use std::path::PathBuf;

pub const APP_VERSION: &str = match option_env!("ASENA_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};

pub fn run_desktop() {
    let data = dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("asena-dlp");
    app::run(data, None);
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(android: slint::android::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default().with_max_level(log::LevelFilter::Info),
    );
    slint::android::init(android.clone()).expect("slint android init");
    let data = android
        .internal_data_path()
        .unwrap_or_else(|| PathBuf::from("/data/local/tmp/asena-dlp"));
    app::run(data, platform::native_lib_dir());
}
