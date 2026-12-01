//! Localization (LanguagesPage.kt / LanguageSettings.kt): Follow system, English, Türkçe.

pub const LANGUAGES: &[(&str, &str)] = &[
    ("system", "Follow system"),
    ("en", "English"),
    ("tr", "Türkçe"),
];

pub fn resolve(setting: &str, sys_lang: &str) -> &'static str {
    match setting {
        "tr" => "tr",
        "en" => "en",
        _ => {
            if sys_lang.to_ascii_lowercase().starts_with("tr") {
                "tr"
            } else {
                "en"
            }
        }
    }
}

pub fn display_name(setting: &str, lang: &str) -> &'static str {
    match setting {
        "tr" => "Türkçe",
        "en" => "English",
        _ => tr(lang, "Follow system"),
    }
}

pub fn tr<'a>(lang: &str, en: &'a str) -> &'a str {
    if lang != "tr" {
        return en;
    }
    match en {
        // Navigation & page titles
        "Settings" => "Ayarlar",
        "General" => "Genel",
        "Download directory" => "İndirme dizini",
        "Format" => "Biçim",
        "Subtitle" => "Altyazı",
        "Network" => "Ağ",
        "Custom command" => "Özel komut",
        "Look & feel" => "Görünüm",
        "Interface & interaction" => "Arayüz ve etkileşim",
        "Troubleshooting" => "Sorun giderme",
        "About" => "Hakkında",
        "Save to subdirectory" => "Alt klasöre kaydet",
        "Auto update" => "Otomatik güncelleme",
        "Credits" => "Katkıda bulunanlar",
        "Dark theme" => "Koyu tema",
        "Language" => "Dil",
        "Display language" => "Görüntüleme dili",
        "Downloads" => "İndirilenler",
        "Format selection" => "Biçim seçimi",
        "Download playlist" => "Oynatma listesi indir",
        "Cookies" => "Çerezler",
        "Log" => "Günlük",
        "Running tasks" => "Çalışan görevler",

        // Settings descriptions
        "Yt-dlp version, notification, playlist" => "yt-dlp sürümü, bildirimler, oynatma listesi",
        "Select where to store videos and audio files" => "Video ve ses dosyalarının kaydedileceği klasörü seçin",
        "File format, video quality, subtitles" => "Dosya biçimi, video kalitesi, altyazılar",
        "Rate limit, downloader, cookies" => "Hız sınırı, indirici, çerezler",
        "Run yt-dlp command with custom template" => "Özel şablonla yt-dlp komutu çalıştırın",
        "Dark theme, languages" => "Koyu tema, diller",
        "Configure before download" => "İndirmeden önce yapılandır",
        "Fix common errors and check for known issues" => "Yaygın hataları giderin ve bilinen sorunları inceleyin",
        "Version, feedback, auto update" => "Sürüm, geri bildirim, otomatik güncelleme",

        // Section headers & common rows
        "Privacy" => "Gizlilik",
        "Advanced" => "Gelişmiş",
        "Additional settings" => "Ek ayarlar",
        "Audio" => "Ses",
        "Video" => "Video",
        "Update" => "Güncelleme",
        "Update channel" => "Güncelleme kanalı",
        "Follow system" => "Sistem varsayılanı",
        "On" => "Açık",
        "Off" => "Kapalı",
        "High contrast" => "Yüksek kontrast",
        "Dynamic color" => "Dinamik renk",
        "Apply colors from wallpapers to the app theme" => "Duvar kağıdı renklerini uygulama temasına uygula",
        "Update yt-dlp" => "yt-dlp'yi güncelle",
        "Download notification" => "İndirme bildirimi",
        "Notify of downloaded files and progress" => "İndirilen dosyaları ve ilerlemeyi bildir",
        "Verbose logging" => "Ayrıntılı günlük",
        "Include error messages in download logs" => "İndirme günlüklerine hata ayrıntılarını dahil et",
        "Incognito" => "Gizli mod",
        "Disable download history" => "İndirme geçmişini devre dışı bırak",
        "Disable preview" => "Önizlemeyi kapat",
        "No display of thumbnails during download" => "İndirme sırasında küçük resimleri gösterme",
        "Download multiple videos from a playlist" => "Bir oynatma listesinden birden fazla video indir",
        "Download archive" => "İndirme arşivi",
        "Record downloaded video IDs in an archive to avoid duplicate downloads" => "Tekrar indirmeyi önlemek için indirilen video kimliklerini arşivde tut",
        "Remove or mark segments in videos with SponsorBlock API" => "SponsorBlock API ile videolardaki bölümleri kaldır veya işaretle",
        "Video folder" => "Video klasörü",
        "Audio folder" => "Ses klasörü",
        "Custom command directory" => "Özel komut dizini",
        "Tap to set up directory" => "Dizin ayarlamak için dokunun",
        "Save files in folders named as respective fields" => "Dosyaları ilgili alanlara göre adlandırılmış klasörlere kaydet",
        "Private directory" => "Özel dizin",
        "Store downloads in a hidden directory" => "İndirmeleri gizli bir dizinde sakla",
        "Output template" => "Çıktı şablonu",
        "Specify the template for output file names" => "Çıktı dosya adları için şablon belirleyin",
        "Restrict filenames" => "Dosya adlarını kısıtla",
        "Limit filenames to specific characters to ensure compatibility" => "Uyumluluk için dosya adlarını belirli karakterlerle sınırla",
        "Clear temporary files" => "Geçici dosyaları temizle",
        "Delete all temporary files from the temporary directory" => "Geçici dizindeki tüm geçici dosyaları sil",
        "Extract audio" => "Sesi ayıkla",
        "Download audio only" => "Yalnızca ses indir",
        "Convert audio format" => "Ses biçimini dönüştür",
        "Embed metadata" => "Meta verileri göm",
        "Embed metadata and video thumbnail into the audio file" => "Meta verileri ve video küçük resmini ses dosyasına göm",
        "Crop artwork" => "Kapak resmini kırp",
        "Crop embedded image into square" => "Gömülü görseli kare olacak şekilde kırp",
        "Preferred video format" => "Tercih edilen video biçimi",
        "Video quality" => "Video kalitesi",
        "Embed thumbnail" => "Küçük resmi göm",
        "Embed video thumbnail into the video file" => "Video küçük resmini video dosyasına göm",
        "Remux video container" => "Video kapsayıcısını dönüştür",
        "Remux videos into MKV container for better compatibility" => "Daha iyi uyumluluk için videoları MKV kapsayıcısına paketle",
        "Languages, embed subtitles, auto captions" => "Diller, altyazı gömme, otomatik altyazılar",
        "Format sorting" => "Biçim sıralaması",
        "Sorting formats with the -S option of yt-dlp" => "yt-dlp -S seçeneğiyle biçimleri sırala",
        "Select the format to download before starting the download" => "İndirmeye başlamadan önce biçim seç",
        "Clip video" => "Videoyu kes",
        "Make video clips in the format selection page" => "Biçim seçimi sayfasında video kesitleri oluştur",
        "Merge multiple audio stream" => "Birden fazla ses akışını birleştir",
        "Allow multiple audio streams to be merged into a single file" => "Birden fazla ses akışının tek dosyada birleştirilmesine izin ver",
        "Download subtitles" => "Altyazıları indir",
        "Embed subtitles" => "Altyazıları göm",
        "Keep subtitle files" => "Altyazı dosyalarını sakla",
        "Subtitle languages" => "Altyazı dilleri",
        "Automatic captions" => "Otomatik altyazılar",
        "Auto-translated captions" => "Otomatik çevrilmiş altyazılar",
        "Convert subtitles" => "Altyazıları dönüştür",
        "Rate limit" => "Hız sınırı",
        "Limit the maximum download speed" => "Azami indirme hızını sınırla",
        "Download using cellular" => "Hücresel veriyle indir",
        "Allow downloading media when connected to metered networks" => "Tarifeli ağlara bağlıyken medya indirmeye izin ver",
        "Use aria2c as the external downloader" => "Harici indirici olarak aria2c kullan",
        "Use proxy for internet connections" => "İnternet bağlantıları için vekil sunucu kullan",
        "Multi-threaded download" => "Çok iş parçacıklı indirme",
        "Download more parts of M3U8/MPD videos in parallel" => "M3U8/MPD videolarının daha fazla parçasını paralel indir",
        "Force IPv4" => "IPv4 zorla",
        "Make all connections via IPv4" => "Tüm bağlantıları IPv4 üzerinden kur",
        "Use Netscape formatted cookies for downloads" => "İndirmeler için Netscape biçimli çerezler kullan",
        "Download type" => "İndirme türü",
        "Check the GitHub repository and the README" => "GitHub deposunu ve README dosyasını incele",
        "Latest release" => "Son sürüm",
        "Look for changelogs and new versions" => "Değişiklik günlüğüne ve yeni sürümlere bak",
        "GitHub issue" => "GitHub sorunu",
        "Submit an issue for bug report or feature request" => "Hata raporu veya özellik isteği gönder",
        "Automatically check for the latest version on GitHub" => "GitHub'da yeni sürümü otomatik kontrol et",
        "Check for updates" => "Güncellemeleri denetle",
        "Enable auto update" => "Otomatik güncellemeyi etkinleştir",
        "Version" => "Sürüm",
        "Package name" => "Paket adı",
        "Stable" => "Kararlı",
        "Preview" => "Önizleme",

        // Home, filters, dialogs & buttons
        "Video link" => "Video bağlantısı",
        "Download" => "İndir",
        "All" => "Tümü",
        "Downloading" => "İndiriliyor",
        "Canceled" => "İptal edildi",
        "Finished" => "Tamamlandı",
        "You'll find your downloads here" => "İndirmelerinizi burada bulacaksınız",
        "Tap on the download button or share a video link to this app to start a download" => "İndirmeye başlamak için indirme düğmesine dokunun veya bu uygulamayla bir video bağlantısı paylaşın",
        "Cancel" => "İptal",
        "Confirm" => "Onayla",
        "Save" => "Kaydet",
        "Close" => "Kapat",
        "Delete" => "Sil",
        "Remove" => "Kaldır",
        "Copy" => "Kopyala",
        "Paste" => "Yapıştır",
        "Discard" => "Vazgeç",
        "Select all" => "Tümünü seç",
        "Cancel all" => "Tümünü iptal et",
        "Remove finished" => "Tamamlananları kaldır",
        "Clear inactive" => "Etkin olmayanları temizle",
        "Browse folder" => "Klasör seç",
        "Battery configuration" => "Pil yapılandırması",
        "Disable battery optimizations to keep downloads running in the background" => "İndirmelerin arka planda devam etmesi için pil optimizasyonunu kapatın",
        "New version available" => "Yeni sürüm mevcut",
        "No downloaded media" => "İndirilen medya yok",
        "Search" => "Ara",
        "Cookies captured" => "Çerezler alındı",
        "Folder updated" => "Klasör güncellendi",
        _ => en,
    }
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
    }

    #[test]
    fn translates_turkish_and_preserves_english() {
        assert_eq!(tr("tr", "Settings"), "Ayarlar");
        assert_eq!(tr("tr", "Download directory"), "İndirme dizini");
        assert_eq!(tr("en", "Settings"), "Settings");
        assert_eq!(format_queue_summary("tr", 2, 1), "2 video, 1 ses");
        assert_eq!(format_queue_summary("en", 2, 1), "2 videos, 1 audio");
    }
}
