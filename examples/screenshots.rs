//! Renders crisp 2x phone-resolution (780x1600) screenshots of Asena-dlp into docs/screenshots/.
//! Run with: cargo run --example screenshots

use asena_dlp::{
    theme, App, FormatCell, FormatLine, PrefItem, SwatchItem, TaskItem, Theme,
};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{Color, ComponentHandle, Image, ModelRc, PhysicalSize, Rgb8Pixel, VecModel};
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

static NOW_MS: AtomicU64 = AtomicU64::new(0);

struct ShotPlatform {
    window: Rc<MinimalSoftwareWindow>,
}

impl Platform for ShotPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }
    fn duration_since_start(&self) -> Duration {
        Duration::from_millis(NOW_MS.load(Ordering::Relaxed))
    }
}

fn col(argb: u32) -> Color {
    Color::from_argb_encoded(argb)
}

fn apply_tonal_dark(ui: &App, seed: u32, style: usize) {
    let sc = theme::scheme(seed, style, false, false);
    let t = ui.global::<Theme>();
    t.set_dark(true);
    t.set_bg(col(sc.background));
    t.set_surface(col(sc.surface_container));
    t.set_surface_hi(col(sc.surface_container_highest));
    t.set_border(col(sc.outline_variant));
    t.set_text(col(sc.on_surface));
    t.set_muted(col(sc.on_surface_variant));
    t.set_accent(col(sc.primary));
    t.set_accent_dim(col((sc.primary & 0xFF00_0000)
        | ((sc.primary & 0x00FE_FEFE) >> 1) + ((sc.primary & 0x00FE_FEFE) >> 3 & 0x001F_1F1F)));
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

fn render_ppm(win: &MinimalSoftwareWindow, path: &str) {
    let w = 780u32;
    let h = 1600u32;
    let mut buf = vec![Rgb8Pixel::new(0, 0, 0); (w * h) as usize];
    for _ in 0..6 {
        NOW_MS.fetch_add(150, Ordering::Relaxed);
        slint::platform::update_timers_and_animations();
        win.request_redraw();
        win.draw_if_needed(|renderer| {
            renderer.render(&mut buf, w as usize);
        });
    }
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    out.reserve((w * h * 3) as usize);
    for p in &buf {
        out.push(p.r);
        out.push(p.g);
        out.push(p.b);
    }
    std::fs::write(path, out).expect("write ppm");
}

fn load_img(p: &str) -> Image {
    Image::load_from_path(Path::new(p)).expect(p)
}

fn load_svg(p: &str) -> Image {
    let data = std::fs::read(p).expect(p);
    Image::load_from_svg_data(&data).expect(p)
}

fn main() {
    let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    win.set_size(PhysicalSize::new(780, 1600));
    win.dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor: 2.0 });
    slint::platform::set_platform(Box::new(ShotPlatform { window: win.clone() }))
        .expect("set_platform");

    let ui = App::new().expect("App::new");
    apply_tonal_dark(&ui, theme::DEFAULT_SEED, theme::STYLE_TONAL_SPOT);
    ui.set_engine_ready(true);
    ui.set_welcome_open(false);
    ui.set_grid_view(true);

    std::fs::create_dir_all("docs/screenshots").expect("mkdir");

    // 1. Home with active + finished tasks
    let tasks = vec![
        TaskItem {
            id: 1,
            title: "Cinematic Alpine Sunrise — 4K HDR Timelapse".into(),
            uploader: "Alpine Lens".into(),
            duration: "04:18".into(),
            detail: "Downloading · 64.2% · 8.4 MiB/s · ETA 00:09".into(),
            progress: 0.642,
            state: 0,
            thumb: load_img("ui/samples/sample.jpg"),
            has_thumb: true,
            is_audio: false,
        },
        TaskItem {
            id: 2,
            title: "Lo-Fi Study Beats — Rainy Night Session".into(),
            uploader: "Midnight Radio".into(),
            duration: "42:10".into(),
            detail: "Finished · 38.4 MiB".into(),
            progress: 1.0,
            state: 1,
            thumb: load_img("ui/samples/sample1.jpg"),
            has_thumb: true,
            is_audio: true,
        },
    ];
    ui.set_tasks(ModelRc::from(Rc::new(VecModel::from(tasks))));
    ui.set_queue_visible_count(2);
    ui.set_queue_summary("1 video, 1 audio".into());
    ui.set_filter(0);
    ui.set_page(0);
    ui.set_url("https://youtu.be/dQw4w9WgXcQ".into());
    render_ppm(&win, "docs/screenshots/01-home.ppm");

    // 2. Download sheet open (DownloadDialogV2)
    ui.set_sheet_input(false);
    ui.set_sheet_loading(false);
    ui.set_sheet_error("".into());
    ui.set_sheet_open(true);
    ui.set_dl_type(1);
    ui.set_use_fmt(false);
    ui.set_preset_desc("Quality · Best quality".into());
    ui.set_extra_open(true);
    ui.set_opt_subs(true);
    ui.set_opt_thumb(true);
    ui.set_has_cookie_profiles(true);
    render_ppm(&win, "docs/screenshots/02-download-sheet.ppm");
    ui.set_sheet_open(false);

    // 3. Format selection page with draggable VideoRangeSlider
    ui.set_page(6);
    ui.set_fmt_title("Cinematic Alpine Sunrise — 4K HDR Timelapse".into());
    ui.set_fmt_author("Alpine Lens".into());
    ui.set_fmt_duration("04:18".into());
    ui.set_fmt_thumb(load_img("ui/samples/sample2.jpg"));
    ui.set_fmt_has_thumb(true);
    ui.set_fmt_can_clip(true);
    ui.set_fmt_clipping(true);
    ui.set_fmt_clip_start_frac(0.12);
    ui.set_fmt_clip_end_frac(0.68);
    ui.set_fmt_clip_label("00:31 / 02:55".into());
    ui.set_fmt_can_download(true);
    let empty_cell = FormatCell {
        index: 0, title: "".into(), l1: "".into(), l2: "".into(),
        video: false, audio: false, selected: false, role: 0,
    };
    let fmt_lines = vec![
        FormatLine { kind: 0, section: 0, role: 0, text: "Suggested".into(), action: "".into(), has_b: false, a: empty_cell.clone(), b: empty_cell.clone() },
        FormatLine {
            kind: 2, section: 0, role: 0, text: "".into(), action: "".into(), has_b: false,
            a: FormatCell { index: 0, title: "2160p60 · WEBM".into(), l1: "VP9 · OPUS".into(), l2: "184.2 MiB · 6.1 Mbps".into(), video: true, audio: true, selected: true, role: 0 },
            b: empty_cell.clone(),
        },
        FormatLine { kind: 0, section: 1, role: 1, text: "Audio".into(), action: "".into(), has_b: false, a: empty_cell.clone(), b: empty_cell.clone() },
        FormatLine {
            kind: 1, section: 1, role: 1, text: "".into(), action: "".into(), has_b: true,
            a: FormatCell { index: 0, title: "OPUS · WEBM".into(), l1: "160 kbps".into(), l2: "4.9 MiB".into(), video: false, audio: true, selected: false, role: 1 },
            b: FormatCell { index: 1, title: "AAC · M4A".into(), l1: "128 kbps".into(), l2: "4.1 MiB".into(), video: false, audio: true, selected: false, role: 1 },
        },
        FormatLine { kind: 0, section: 2, role: 2, text: "Video only".into(), action: "".into(), has_b: false, a: empty_cell.clone(), b: empty_cell.clone() },
        FormatLine {
            kind: 1, section: 2, role: 2, text: "".into(), action: "".into(), has_b: true,
            a: FormatCell { index: 0, title: "2160p60 · VP9".into(), l1: "3840x2160".into(), l2: "179.3 MiB".into(), video: true, audio: false, selected: false, role: 2 },
            b: FormatCell { index: 1, title: "1080p60 · H.264".into(), l1: "1920x1080".into(), l2: "64.8 MiB".into(), video: true, audio: false, selected: false, role: 2 },
        },
    ];
    ui.set_fmt_lines(ModelRc::from(Rc::new(VecModel::from(fmt_lines))));
    render_ppm(&win, "docs/screenshots/03-format-selection.ppm");

    // 4. Look & feel (Appearance) with Material You palette
    ui.set_page(1);
    ui.set_prefs_title("Look & feel".into());
    ui.set_look_header(true);
    ui.set_trouble_header(false);
    ui.set_settings_header(false);
    ui.set_sample_index(3);
    let mut swatches = Vec::new();
    for (idx, c) in theme::color_list().into_iter().enumerate() {
        let (a, b, d) = theme::swatch(c, theme::STYLE_TONAL_SPOT);
        swatches.push(SwatchItem { c1: col(a), c2: col(b), c3: col(d), selected: idx == 0 });
    }
    ui.set_swatches(ModelRc::from(Rc::new(VecModel::from(swatches))));
    let prefs = vec![
        PrefItem { key: "dynamic_color".into(), kind: 1, title: "Dynamic color".into(), desc: "Apply colors from wallpapers to the app theme".into(), value: "".into(), on: false, enabled: true, has_icon: true, icon: load_svg("ui/icons/m/outlined_colorize.svg") },
        PrefItem { key: "dark_theme".into(), kind: 8, title: "Dark theme".into(), desc: "On".into(), value: "".into(), on: true, enabled: true, has_icon: true, icon: load_svg("ui/icons/m/outlined_dark_mode.svg") },
        PrefItem { key: "language".into(), kind: 4, title: "Display language".into(), desc: "English / Türkçe".into(), value: "".into(), on: false, enabled: true, has_icon: true, icon: load_svg("ui/icons/m/outlined_translate.svg") },
    ];
    ui.set_prefs(ModelRc::from(Rc::new(VecModel::from(prefs))));
    render_ppm(&win, "docs/screenshots/04-appearance.ppm");
}
