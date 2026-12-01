# Seal -> Asena port checklist

Every Seal source file that carries UI, behaviour or algorithm.
`[x]` = ported, `[~]` = partial (note explains scope), `[-]` = intentionally omitted (Android/Compose-only plumbing, Seal-specific donation/social, or legacy v1 superseded by v2).

## Core, data & utilities
- [-] `database/AppDatabase.kt` — Room DB replaced by JSON persistence (`src/settings.rs`, `src/history.rs`)
- [x] `database/backup/Backup.kt` — `src/history.rs`, `src/settings.rs`
- [x] `database/backup/BackupUtil.kt` — history & templates JSON export/import
- [x] `database/objects/CommandTemplate.kt` — `settings::Template`
- [x] `database/objects/CookieProfile.kt` — `settings::CookieProfile`
- [x] `database/objects/DownloadedVideoInfo.kt` — `history::Entry`
- [x] `database/objects/OptionShortcut.kt` — `settings::Settings.shortcuts`
- [-] `database/VideoInfoDao.kt` — Room DAO replaced by `src/history.rs`
- [x] `download/DownloaderV2.kt` — `src/queue.rs` & `src/app.rs`
- [x] `download/TaskFactory.kt` — `src/app.rs` & `src/engine.rs`
- [x] `download/Task.kt` — `queue::DState` & `TaskItem`
- [x] `util/DatabaseUtil.kt` — `src/history.rs` & `src/settings.rs`
- [x] `util/DateTimeUtil.kt` — `engine::clock`
- [x] `util/DownloadUtil.kt` — `src/engine.rs` (format-id, clips, split-by-chapter, cookies, user-agent, aria2c)
- [x] `util/FileUtil.kt` — `src/platform.rs` (FileProvider open/share, SAF directory picker, desktop xdg-open/zenity)
- [x] `util/LanguageSettings.kt` — `src/i18n.rs` (Follow system, English, Türkçe)
- [x] `util/NotificationUtil.kt` — `android/.../Notifier.java` & `src/platform.rs`
- [x] `util/PreferenceUtil.kt` — `src/settings.rs`
- [-] `util/SponsorData.kt` — Seal-specific GitHub Sponsors
- [-] `util/SponsorUtil.kt` — Seal-specific GitHub Sponsors
- [x] `util/TextUtil.kt` — `src/text.rs`
- [x] `util/UpdateUtil.kt` — `src/update.rs`
- [x] `util/VideoInfo.kt` — `engine::VideoInfo`

## Android runtime & activities
- [-] `App.kt` — Android Application replaced by `src/lib.rs` (`android_main`)
- [x] `Downloader.kt` — `src/queue.rs` & `src/engine.rs`
- [x] `DownloadService.kt` — `android/.../DownloadService.java`
- [x] `MainActivity.kt` — `android/.../MainActivity.java` (`onNewIntent`, SAF folder picker)
- [-] `QuickDownloadActivity.kt` — handled directly via `MainActivity` `SEND`/`VIEW`/`asena://` intent filters
- [x] `NotificationActionReceiver.kt` — `android/.../ActionReceiver.java`
- [-] `CrashReportActivity.kt` — Rust uses `panic = "abort"` + Android logcat

## Theme & common UI
- [x] `color/` (Monet + HCT) — `src/theme.rs` (`material-colors`)
- [x] `ui/theme/ColorScheme.kt` — full Material 3 scheme including all fixed colour roles
- [x] `ui/theme/Shape.kt` — `Theme.r-*` tokens in `ui/theme.slint`
- [x] `ui/theme/Theme.kt` — `apply_theme` & `Theme` global
- [x] `ui/theme/Type.kt` — Slint typography scale
- [-] `ui/common/AnimatedComposable.kt` — Compose navigation transitions
- [-] `ui/common/AsyncImageImpl.kt` — handled via `fetch_thumb_any` + `slint::Image`
- [-] `ui/common/CompositionLocals.kt` — Compose locals replaced by Slint globals (`Theme`, `L`)
- [-] `ui/common/Ext.kt` — Kotlin extension helpers
- [-] `ui/common/HapticFeedback.kt` — Compose haptics
- [-] `ui/common/motion/*` — Compose shared-axis specs
- [-] `ui/common/Route.kt` — navigation stack in `src/app.rs`

## UI components
- [x] `ui/component/ActionSheetItems.kt`
- [x] `ui/component/Buttons.kt` — `Btn`, `TextBtn`, `IconButton`
- [x] `ui/component/Chips.kt` — `AssistChip`, `FlatButtonChip`, `OptionChip`
- [x] `ui/component/CommonComponents.kt`
- [x] `ui/component/DialogItems.kt` — radio, checkbox & switch dialog items
- [x] `ui/component/Dialogs.kt` — `Dialog` (`SealDialog`)
- [x] `ui/component/DownloadQueueItem.kt` — `CmdTaskCard` with harmonized status surface tint & animated `Spinner`
- [x] `ui/component/FormatItem.kt` — cards, suggested long-press copy, preview header
- [x] `ui/component/IconButtons.kt` — `IconButton`
- [x] `ui/component/ModalBottomSheetM2.kt` / `ModalBottomSheetM3.kt` — bottom sheets in `ui/app.slint`
- [x] `ui/component/PreferenceItems.kt` — items, headers, switches, info rows, `PreferencesHintCard`
- [x] `ui/component/SearchBar.kt` — search bar in Downloads & Subtitle dialogs
- [x] `ui/component/SegementedButton.kt` — segmented download type bar
- [x] `ui/component/SelectionGroup.kt` — animated `SelectionPill` filter row
- [x] `ui/component/SettingItem.kt` — `PrefRow`
- [-] `ui/component/SponsorItem.kt` — Seal-specific sponsors
- [x] `ui/component/TextField.kt` — `Field` (single-line, multi-line, monospace)
- [x] `ui/component/VideoCard.kt` — `VideoCard`
- [x] `ui/component/VideoListItem.kt` — `VideoListCard` & Downloads history rows

## Pages & dialogs
- [x] `ui/page/AppEntry.kt` — root `App` router in `ui/app.slint`
- [x] `ui/page/AppUpdater.kt` — `src/update.rs` & `UpdateDialog`
- [x] `ui/page/command/TaskListPage.kt`
- [~] `ui/page/command/TaskLogPage.kt` — full log view, auto-scroll, Expand, Copy log / Copy report / Cancel / Restart (Slint `Text` is not range-selectable; Copy log copies full text)
- [-] `ui/page/download/DownloadPage.kt` / `DownloadSettingsDialog.kt` / `HomePageViewModel.kt` — Seal v1 superseded by DownloadDialogV2 + Home
- [x] `ui/page/download/MeteredNetworkDialog.kt` — wired to Android `ConnectivityManager.isActiveNetworkMetered()`
- [x] `ui/page/download/NotificationPermissionDialog.kt`
- [x] `ui/page/download/PlaylistSelectionDialog.kt`
- [x] `ui/page/download/VideoSectionSlider.kt` — draggable dual-thumb `VideoRangeSlider`
- [x] `ui/page/downloadv2/ActionSheet.kt`
- [x] `ui/page/downloadv2/configure/DownloadDialogV2.kt`
- [x] `ui/page/downloadv2/configure/DownloadDialogViewModel.kt`
- [x] `ui/page/downloadv2/configure/FormatPage.kt`
- [x] `ui/page/downloadv2/configure/InputUrlDialog.kt`
- [x] `ui/page/downloadv2/configure/PlaylistSelectionPage.kt`
- [x] `ui/page/downloadv2/DownloadPageV2.kt` — SelectionGroup pills, SubHeader counts/menu, empty state, expanded wide-screen FAB
- [-] `ui/page/downloadv2/TopBarNestedScrollConnection.kt` — Compose collapsing top-bar spacer
- [x] `ui/page/downloadv2/VideoCardV2.kt`
- [-] `ui/page/NavigationDrawer.kt` — intentionally omitted; Asena uses Seal 1.x's direct top-bar navigation (`Settings`, `Custom command`, `Downloads`)
- [x] `ui/page/settings/about/AboutPage.kt` — Seal-only Sponsor/Telegram/Matrix rows omitted
- [x] `ui/page/settings/about/CreditsPage.kt`
- [-] `ui/page/settings/about/SponsorPage.kt` — Seal-specific sponsors
- [x] `ui/page/settings/about/UpdatePage.kt`
- [x] `ui/page/settings/appearance/AppearancePreferences.kt`
- [x] `ui/page/settings/appearance/DarkThemePreferences.kt`
- [x] `ui/page/settings/appearance/LanguagesPage.kt` — Follow system, English, Türkçe
- [x] `ui/page/settings/BasePreferencePage.kt` — `page == 1` (`LargeBar` + `Flickable`)
- [x] `ui/page/settings/command/CommandTemplateDialog.kt`
- [x] `ui/page/settings/command/TemplateEditPage.kt`
- [x] `ui/page/settings/command/TemplateListPage.kt`
- [x] `ui/page/settings/directory/DirectoryPreferenceDialog.kt`
- [x] `ui/page/settings/directory/DownloadDirectoryPreferences.kt` — OutputTemplateDialog, DirectoryPreferenceDialog, SAF/desktop folder browse
- [x] `ui/page/settings/format/DownloadFormatPreferences.kt`
- [x] `ui/page/settings/format/FormatSettingDialogs.kt`
- [x] `ui/page/settings/format/SubtitlePreference.kt`
- [x] `ui/page/settings/general/AdvancedSettingDialogs.kt`
- [x] `ui/page/settings/general/GeneralDownloadPreferences.kt`
- [x] `ui/page/settings/general/YtdlpUpdateDialog.kt` — channel selector + expandable interval dropdown
- [x] `ui/page/settings/interaction/InteractionPreferencePage.kt`
- [x] `ui/page/settings/interaction/InterfaceCustomizationDialogs.kt`
- [x] `ui/page/settings/network/CookieProfilesPage.kt`
- [x] `ui/page/settings/network/CookiesViewModel.kt`
- [x] `ui/page/settings/network/NetworkPreferences.kt` — `aria2c` bundled (`youtubedl-android:aria2c:0.18.1`)
- [x] `ui/page/settings/network/NetworkSettingDialogs.kt`
- [x] `ui/page/settings/network/WebViewPage.kt` — `android/.../CookieWebViewActivity.java` (desktop falls back to system browser)
- [x] `ui/page/settings/SettingsPage.kt` — with `PreferencesHintCard` for Battery configuration & App update
- [x] `ui/page/settings/troubleshooting/TroubleshootingPage.kt`
- [x] `ui/page/UpdateDialog.kt`
- [x] `ui/page/videolist/ExportImportDialog.kt`
- [x] `ui/page/videolist/RemoveItemDialog.kt`
- [x] `ui/page/videolist/VideoDetailDrawer.kt`
- [x] `ui/page/videolist/VideoListPage.kt`
- [x] `ui/page/videolist/VideoListViewModel.kt`
- [x] `ui/page/WelcomeDialog.kt`
- [x] `ui/page/YtdlpUpdater.kt`
- [-] `ui/svg/drawablevectors/*` — Compose vector illustrations
