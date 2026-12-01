//! The few things that need the OS: where the native libs live, storage access, opening links and
//! files, the clipboard, installing an APK.

use std::path::{Path, PathBuf};

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn mime_for(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
        "mp4" | "m4v" => "video/mp4",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "opus" | "ogg" => "audio/ogg",
        "flac" => "audio/flac",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "apk" => "application/vnd.android.package-archive",
        _ => "*/*",
    }
}

#[cfg(target_os = "android")]
mod imp {
    use super::*;
    use jni::objects::{JClass, JObject, JString, JValue};
    use jni::sys::jint;
    use std::sync::Mutex;
    use jni::{JNIEnv, JavaVM};

    fn with_env<R>(f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<R>) -> Option<R> {
        let ctx = ndk_context::android_context();
        let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
        let mut env = vm.attach_current_thread().ok()?;
        let activity = unsafe { JObject::from_raw(ctx.context().cast()) };
        let r = f(&mut env, &activity);
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        r.ok()
    }

    fn jstr<'a>(env: &mut JNIEnv<'a>, s: &str) -> jni::errors::Result<JObject<'a>> {
        Ok(env.new_string(s)?.into())
    }

    /// Rust runs on threads Java did not create, where `find_class` only sees system classes. App and
    /// library classes (FileProvider, our Notifier) have to be loaded through the activity's class loader.
    fn app_class<'a>(env: &mut JNIEnv<'a>, act: &JObject, name: &str) -> jni::errors::Result<JClass<'a>> {
        let loader = env.call_method(act, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?.l()?;
        let n = jstr(env, name)?;
        let c = env
            .call_method(&loader, "loadClass", "(Ljava/lang/String;)Ljava/lang/Class;", &[JValue::Object(&n)])?
            .l()?;
        Ok(JClass::from(c))
    }

    fn rust_string(env: &mut JNIEnv, o: JObject) -> jni::errors::Result<String> {
        Ok(env.get_string(&JString::from(o))?.into())
    }

    pub fn native_lib_dir() -> Option<PathBuf> {
        with_env(|env, act| {
            let info = env
                .call_method(act, "getApplicationInfo", "()Landroid/content/pm/ApplicationInfo;", &[])?
                .l()?;
            let dir = env.get_field(&info, "nativeLibraryDir", "Ljava/lang/String;")?.l()?;
            Ok(PathBuf::from(rust_string(env, dir)?))
        })
    }

    /// Android 12+: the wallpaper colours the system exposes as `system_accent1_200` and friends.
    /// Returns primary, secondary, surface and surfaceVariant of the dark dynamic scheme.
    pub fn system_dynamic_keys() -> Option<[u32; 5]> {
        with_env(|env, act| {
            let sdk = env.get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?.i()?;
            if sdk < 31 {
                return Ok(None);
            }
            let res = env
                .call_method(act, "getResources", "()Landroid/content/res/Resources;", &[])?
                .l()?;
            let mut out = [0u32; 5];
            for (i, name) in ["system_accent1_200", "system_accent2_200", "system_accent3_200", "system_neutral1_900", "system_neutral2_700"].iter().enumerate() {
                let n = jstr(env, name)?;
                let t = jstr(env, "color")?;
                let p = jstr(env, "android")?;
                let id = env
                    .call_method(
                        &res,
                        "getIdentifier",
                        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)I",
                        &[JValue::Object(&n), JValue::Object(&t), JValue::Object(&p)],
                    )?
                    .i()?;
                let null = JObject::null();
                out[i] = env
                    .call_method(&res, "getColor", "(ILandroid/content/res/Resources$Theme;)I", &[JValue::Int(id), JValue::Object(&null)])?
                    .i()? as u32;
            }
            Ok(Some(out))
        })
        .flatten()
    }

    /// The link the app was opened with or sent (Seal's `Intent.getSharedURL`): the data of a VIEW intent,
    /// or the text of a SEND intent. The intent is cleared, so each link is returned once.
    pub fn take_shared_text() -> Option<String> {
        with_env(|env, act| {
            let intent = env.call_method(act, "getIntent", "()Landroid/content/Intent;", &[])?.l()?;
            if intent.is_null() {
                return Ok(None);
            }
            let action = env.call_method(&intent, "getAction", "()Ljava/lang/String;", &[])?.l()?;
            if action.is_null() {
                return Ok(None);
            }
            let action = rust_string(env, action)?;
            let out = match action.as_str() {
                "android.intent.action.VIEW" => {
                    let d = env.call_method(&intent, "getDataString", "()Ljava/lang/String;", &[])?.l()?;
                    if d.is_null() { None } else { Some(rust_string(env, d)?) }
                }
                "android.intent.action.SEND" => {
                    let key = jstr(env, "android.intent.extra.TEXT")?;
                    let t = env
                        .call_method(&intent, "getStringExtra", "(Ljava/lang/String;)Ljava/lang/String;", &[JValue::Object(&key)])?
                        .l()?;
                    if t.is_null() { None } else { Some(rust_string(env, t)?) }
                }
                _ => None,
            };
            if out.is_some() {
                // setIntent(new Intent()): the same link is not handled twice
                let empty = env.new_object("android/content/Intent", "()V", &[])?;
                env.call_method(act, "setIntent", "(Landroid/content/Intent;)V", &[JValue::Object(&empty)])?;
            }
            Ok(out)
        })
        .flatten()
    }

    pub fn storage_ok() -> bool {
        with_env(|env, _| {
            env.call_static_method("android/os/Environment", "isExternalStorageManager", "()Z", &[])?.z()
        })
        .unwrap_or(false)
    }

    fn package_name(env: &mut JNIEnv, act: &JObject) -> jni::errors::Result<String> {
        let p = env.call_method(act, "getPackageName", "()Ljava/lang/String;", &[])?.l()?;
        rust_string(env, p)
    }

    fn parse_uri<'a>(env: &mut JNIEnv<'a>, s: &str) -> jni::errors::Result<JObject<'a>> {
        let js = jstr(env, s)?;
        env.call_static_method("android/net/Uri", "parse", "(Ljava/lang/String;)Landroid/net/Uri;", &[JValue::Object(&js)])?
            .l()
    }

    fn start(env: &mut JNIEnv, act: &JObject, intent: &JObject, flags: i32) -> jni::errors::Result<()> {
        env.call_method(intent, "addFlags", "(I)Landroid/content/Intent;", &[JValue::Int(flags)])?;
        env.call_method(act, "startActivity", "(Landroid/content/Intent;)V", &[JValue::Object(intent)])?;
        Ok(())
    }

    const NEW_TASK: i32 = 0x1000_0000;
    const GRANT_READ: i32 = 0x1;

    fn settings_intent(env: &mut JNIEnv, act: &JObject, action: &str) -> jni::errors::Result<()> {
        let pkg = package_name(env, act)?;
        let uri = parse_uri(env, &format!("package:{pkg}"))?;
        let action = jstr(env, action)?;
        let intent = env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;Landroid/net/Uri;)V",
            &[JValue::Object(&action), JValue::Object(&uri)],
        )?;
        start(env, act, &intent, NEW_TASK)
    }

    pub fn request_storage() {
        with_env(|env, act| settings_intent(env, act, "android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION"));
    }

    pub fn open_url(url: &str) {
        with_env(|env, act| {
            let uri = parse_uri(env, url)?;
            let action = jstr(env, "android.intent.action.VIEW")?;
            let intent = env.new_object(
                "android/content/Intent",
                "(Ljava/lang/String;Landroid/net/Uri;)V",
                &[JValue::Object(&action), JValue::Object(&uri)],
            )?;
            start(env, act, &intent, NEW_TASK)
        });
    }

    /// The clipboard's text (Seal's `matchUrlFromClipboard` reads it for Paste).
    pub fn paste_text() -> Option<String> {
        with_env(|env, act| {
            let svc = jstr(env, "clipboard")?;
            let cm = env
                .call_method(act, "getSystemService", "(Ljava/lang/String;)Ljava/lang/Object;", &[JValue::Object(&svc)])?
                .l()?;
            let clip = env.call_method(&cm, "getPrimaryClip", "()Landroid/content/ClipData;", &[])?.l()?;
            if clip.is_null() {
                return Ok(None);
            }
            let item = env.call_method(&clip, "getItemAt", "(I)Landroid/content/ClipData$Item;", &[JValue::Int(0)])?.l()?;
            let cs = env.call_method(&item, "getText", "()Ljava/lang/CharSequence;", &[])?.l()?;
            if cs.is_null() {
                return Ok(None);
            }
            let s = env.call_method(&cs, "toString", "()Ljava/lang/String;", &[])?.l()?;
            Ok(Some(rust_string(env, s)?))
        })
        .flatten()
    }

    pub fn copy_text(text: &str) {
        with_env(|env, act| {
            let svc = jstr(env, "clipboard")?;
            let cm = env
                .call_method(act, "getSystemService", "(Ljava/lang/String;)Ljava/lang/Object;", &[JValue::Object(&svc)])?
                .l()?;
            let label = jstr(env, "Asena")?;
            let body = jstr(env, text)?;
            let clip = env
                .call_static_method(
                    "android/content/ClipData",
                    "newPlainText",
                    "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;",
                    &[JValue::Object(&label), JValue::Object(&body)],
                )?
                .l()?;
            env.call_method(&cm, "setPrimaryClip", "(Landroid/content/ClipData;)V", &[JValue::Object(&clip)])?;
            Ok(())
        });
    }

    fn view_file(env: &mut JNIEnv, act: &JObject, path: &Path) -> jni::errors::Result<()> {
        let pkg = package_name(env, act)?;
        let authority = jstr(env, &format!("{pkg}.fileprovider"))?;
        let p = jstr(env, &path.to_string_lossy())?;
        let file = env.new_object("java/io/File", "(Ljava/lang/String;)V", &[JValue::Object(&p)])?;
        let fp = app_class(env, act, "androidx.core.content.FileProvider")?;
        let uri = env
            .call_static_method(
                fp,
                "getUriForFile",
                "(Landroid/content/Context;Ljava/lang/String;Ljava/io/File;)Landroid/net/Uri;",
                &[JValue::Object(act), JValue::Object(&authority), JValue::Object(&file)],
            )?
            .l()?;
        let action = jstr(env, "android.intent.action.VIEW")?;
        let mime = jstr(env, mime_for(path))?;
        let intent = env.new_object("android/content/Intent", "(Ljava/lang/String;)V", &[JValue::Object(&action)])?;
        env.call_method(
            &intent,
            "setDataAndType",
            "(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;",
            &[JValue::Object(&uri), JValue::Object(&mime)],
        )?;
        start(env, act, &intent, NEW_TASK | GRANT_READ)
    }

    static CANCELS: Mutex<Vec<i32>> = Mutex::new(Vec::new());
    static COOKIE_RES: Mutex<Option<(String, String)>> = Mutex::new(None);
    static DIR_PICKED: Mutex<Option<(String, String)>> = Mutex::new(None);

    /// The notification's Cancel button (ActionReceiver.java) lands here.
    #[no_mangle]
    pub extern "system" fn Java_dev_asena_dlp_Notifier_nativeCancel(_env: JNIEnv, _class: JClass, id: jint) {
        CANCELS.lock().unwrap().push(id);
    }

    /// CookieWebViewActivity returns captured Netscape cookies here.
    #[no_mangle]
    pub extern "system" fn Java_dev_asena_dlp_Notifier_nativeCookies(
        mut env: JNIEnv,
        _class: JClass,
        url: JString,
        netscape: JString,
    ) {
        let u: String = env.get_string(&url).map(|s| s.into()).unwrap_or_default();
        let c: String = env.get_string(&netscape).map(|s| s.into()).unwrap_or_default();
        *COOKIE_RES.lock().unwrap() = Some((u, c));
    }

    /// MainActivity SAF folder picker returns resolved directory path here.
    #[no_mangle]
    pub extern "system" fn Java_dev_asena_dlp_Notifier_nativeDirPicked(
        mut env: JNIEnv,
        _class: JClass,
        key: JString,
        path: JString,
    ) {
        let k: String = env.get_string(&key).map(|s| s.into()).unwrap_or_default();
        let p: String = env.get_string(&path).map(|s| s.into()).unwrap_or_default();
        *DIR_PICKED.lock().unwrap() = Some((k, p));
    }

    thread_local! {
        static BACK_HANDLER: std::cell::RefCell<Option<Box<dyn Fn() -> bool>>> = const { std::cell::RefCell::new(None) };
    }

    /// Installed on the UI thread: returns true when it closed something, false to leave the app.
    pub fn set_back_handler(f: impl Fn() -> bool + 'static) {
        BACK_HANDLER.with(|h| *h.borrow_mut() = Some(Box::new(f)));
    }

    /// MainActivity.onBackPressed lands here (any thread); the UI decides on the Slint event loop.
    #[no_mangle]
    pub extern "system" fn Java_dev_asena_dlp_Notifier_nativeBack(_env: JNIEnv, _class: JClass) {
        let _ = slint::invoke_from_event_loop(|| {
            let handled = BACK_HANDLER.with(|h| h.borrow().as_ref().map(|f| f()).unwrap_or(false));
            if !handled {
                // keep the process (and running downloads) alive, like the launcher's Home
                with_env(|env, act| env.call_method(act, "moveTaskToBack", "(Z)Z", &[JValue::Bool(1)]).map(|_| ()));
            }
        });
    }

    pub fn take_cancels() -> Vec<i32> {
        std::mem::take(&mut *CANCELS.lock().unwrap())
    }

    pub fn take_cookie_result() -> Option<(String, String)> {
        COOKIE_RES.lock().unwrap().take()
    }

    pub fn take_dir_picked() -> Option<(String, String)> {
        DIR_PICKED.lock().unwrap().take()
    }

    pub fn is_metered_network() -> bool {
        with_env(|env, act| {
            let svc = jstr(env, "connectivity")?;
            let cm = env
                .call_method(act, "getSystemService", "(Ljava/lang/String;)Ljava/lang/Object;", &[JValue::Object(&svc)])?
                .l()?;
            if cm.is_null() {
                return Ok(false);
            }
            env.call_method(&cm, "isActiveNetworkMetered", "()Z", &[])?.z()
        })
        .unwrap_or(false)
    }

    pub fn battery_optimization_needed() -> bool {
        with_env(|env, act| {
            let sdk = env.get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?.i()?;
            if sdk < 23 {
                return Ok(false);
            }
            let svc = jstr(env, "power")?;
            let pm = env
                .call_method(act, "getSystemService", "(Ljava/lang/String;)Ljava/lang/Object;", &[JValue::Object(&svc)])?
                .l()?;
            if pm.is_null() {
                return Ok(false);
            }
            let pkg = package_name(env, act)?;
            let jpkg = jstr(env, &pkg)?;
            let ignoring = env
                .call_method(&pm, "isIgnoringBatteryOptimizations", "(Ljava/lang/String;)Z", &[JValue::Object(&jpkg)])?
                .z()?;
            Ok(!ignoring)
        })
        .unwrap_or(false)
    }

    pub fn request_ignore_battery_optimization() {
        with_env(|env, act| settings_intent(env, act, "android.settings.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS"));
    }

    pub fn open_cookie_webview(url: &str) -> bool {
        with_env(|env, act| {
            let cls = app_class(env, act, "dev.asena.dlp.CookieWebViewActivity")?;
            let intent = env.new_object(
                "android/content/Intent",
                "(Landroid/content/Context;Ljava/lang/Class;)V",
                &[JValue::Object(act), JValue::Object(&cls)],
            )?;
            let key = jstr(env, "url")?;
            let val = jstr(env, url)?;
            env.call_method(
                &intent,
                "putExtra",
                "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
                &[JValue::Object(&key), JValue::Object(&val)],
            )?;
            start(env, act, &intent, NEW_TASK)?;
            Ok(true)
        })
        .unwrap_or(false)
    }

    pub fn pick_directory(key: &str) -> bool {
        with_env(|env, act| {
            let jk = jstr(env, key)?;
            env.call_method(act, "pickDirectory", "(Ljava/lang/String;)V", &[JValue::Object(&jk)])?;
            Ok(true)
        })
        .unwrap_or(false)
    }

    pub fn system_language() -> String {
        with_env(|env, _| {
            let loc = env
                .call_static_method("java/util/Locale", "getDefault", "()Ljava/util/Locale;", &[])?
                .l()?;
            let lang = env.call_method(&loc, "getLanguage", "()Ljava/lang/String;", &[])?.l()?;
            rust_string(env, lang)
        })
        .unwrap_or_else(|| "en".into())
    }

    fn notifier<R>(f: impl FnOnce(&mut JNIEnv, &JObject, JClass) -> jni::errors::Result<R>) -> Option<R> {
        with_env(|env, act| {
            let c = app_class(env, act, "dev.asena.dlp.Notifier")?;
            f(env, act, c)
        })
    }

    pub fn notifications_init() {
        notifier(|env, act, c| {
            env.call_static_method(c, "init", "(Landroid/content/Context;)V", &[JValue::Object(act)])?;
            Ok(())
        });
    }

    pub fn notifications_permitted() -> bool {
        notifier(|env, act, c| env.call_static_method(c, "permitted", "(Landroid/content/Context;)Z", &[JValue::Object(act)])?.z())
            .unwrap_or(true)
    }

    pub fn request_notification_permission() {
        notifier(|env, act, c| {
            env.call_static_method(c, "requestPermission", "(Landroid/app/Activity;)V", &[JValue::Object(act)])?;
            Ok(())
        });
    }

    pub fn notify_progress(id: i32, title: &str, percent: i32, text: &str) {
        notifier(|env, act, c| {
            let (t, x) = (jstr(env, title)?, jstr(env, text)?);
            env.call_static_method(
                c,
                "progress",
                "(Landroid/content/Context;ILjava/lang/String;ILjava/lang/String;)V",
                &[JValue::Object(act), JValue::Int(id), JValue::Object(&t), JValue::Int(percent), JValue::Object(&x)],
            )?;
            Ok(())
        });
    }

    pub fn notify_finish(id: i32, title: &str, text: &str, path: &str) {
        notifier(|env, act, c| {
            let (t, x, p) = (jstr(env, title)?, jstr(env, text)?, jstr(env, path)?);
            env.call_static_method(
                c,
                "finish",
                "(Landroid/content/Context;ILjava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
                &[JValue::Object(act), JValue::Int(id), JValue::Object(&t), JValue::Object(&x), JValue::Object(&p)],
            )?;
            Ok(())
        });
    }

    pub fn notify_error(id: i32, title: &str, text: &str, report: &str) {
        notifier(|env, act, c| {
            let (t, x, r) = (jstr(env, title)?, jstr(env, text)?, jstr(env, report)?);
            env.call_static_method(
                c,
                "error",
                "(Landroid/content/Context;ILjava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
                &[JValue::Object(act), JValue::Int(id), JValue::Object(&t), JValue::Object(&x), JValue::Object(&r)],
            )?;
            Ok(())
        });
    }

    pub fn notify_cancel(id: i32) {
        notifier(|env, act, c| {
            env.call_static_method(c, "cancel", "(Landroid/content/Context;I)V", &[JValue::Object(act), JValue::Int(id)])?;
            Ok(())
        });
    }

    /// Seal's `App.startService` / `stopService`.
    pub fn service(on: bool) {
        notifier(|env, act, c| {
            env.call_static_method(c, "service", "(Landroid/content/Context;Z)V", &[JValue::Object(act), JValue::Bool(on as u8)])?;
            Ok(())
        });
    }

    /// `FileUtil.createIntentForSharingFile` + the chooser.
    pub fn share_file(path: &Path) -> Result<(), String> {
        with_env(|env, act| {
            let pkg = package_name(env, act)?;
            let authority = jstr(env, &format!("{pkg}.fileprovider"))?;
            let p = jstr(env, &path.to_string_lossy())?;
            let file = env.new_object("java/io/File", "(Ljava/lang/String;)V", &[JValue::Object(&p)])?;
            let fp = app_class(env, act, "androidx.core.content.FileProvider")?;
            let uri = env
                .call_static_method(
                    fp,
                    "getUriForFile",
                    "(Landroid/content/Context;Ljava/lang/String;Ljava/io/File;)Landroid/net/Uri;",
                    &[JValue::Object(act), JValue::Object(&authority), JValue::Object(&file)],
                )?
                .l()?;
            let action = jstr(env, "android.intent.action.SEND")?;
            let intent = env.new_object("android/content/Intent", "(Ljava/lang/String;)V", &[JValue::Object(&action)])?;
            let mime = jstr(env, mime_for(path))?;
            env.call_method(&intent, "setType", "(Ljava/lang/String;)Landroid/content/Intent;", &[JValue::Object(&mime)])?;
            let key = jstr(env, "android.intent.extra.STREAM")?;
            env.call_method(&intent, "putExtra", "(Ljava/lang/String;Landroid/os/Parcelable;)Landroid/content/Intent;", &[JValue::Object(&key), JValue::Object(&uri)])?;
            env.call_method(&intent, "addFlags", "(I)Landroid/content/Intent;", &[JValue::Int(GRANT_READ)])?;
            let title = jstr(env, "Share")?;
            let chooser = env
                .call_static_method(
                    "android/content/Intent",
                    "createChooser",
                    "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;",
                    &[JValue::Object(&intent), JValue::Object(&title)],
                )?
                .l()?;
            start(env, act, &chooser, NEW_TASK)
        })
        .ok_or_else(|| "Could not open the share sheet".to_string())
    }

    pub fn open_file(path: &Path) -> Result<(), String> {
        with_env(|env, act| view_file(env, act, path)).ok_or_else(|| "No app can open this file".to_string())
    }

    pub fn install_apk(path: &Path) -> Result<(), String> {
        with_env(|env, act| {
            let pm = env
                .call_method(act, "getPackageManager", "()Landroid/content/pm/PackageManager;", &[])?
                .l()?;
            if !env.call_method(&pm, "canRequestPackageInstalls", "()Z", &[])?.z()? {
                settings_intent(env, act, "android.settings.MANAGE_UNKNOWN_APP_SOURCES")?;
                return Ok(Err("Allow installs from Asena, then press Install again".to_string()));
            }
            view_file(env, act, path)?;
            Ok(Ok(()))
        })
        .unwrap_or_else(|| Err("Could not reach the Android installer".into()))
    }
}

#[cfg(not(target_os = "android"))]
mod imp {
    use super::*;
    use std::process::{Command, Stdio};
    use std::sync::Mutex;

    static DIR_PICKED: Mutex<Option<(String, String)>> = Mutex::new(None);

    #[allow(dead_code)]
    pub fn native_lib_dir() -> Option<PathBuf> {
        None
    }
    pub fn system_dynamic_keys() -> Option<[u32; 5]> {
        None
    }
    pub fn take_shared_text() -> Option<String> {
        None
    }
    pub fn set_back_handler(_f: impl Fn() -> bool + 'static) {}
    pub fn take_cancels() -> Vec<i32> {
        Vec::new()
    }
    pub fn take_cookie_result() -> Option<(String, String)> {
        None
    }
    pub fn take_dir_picked() -> Option<(String, String)> {
        DIR_PICKED.lock().unwrap().take()
    }
    pub fn is_metered_network() -> bool {
        false
    }
    pub fn battery_optimization_needed() -> bool {
        false
    }
    pub fn request_ignore_battery_optimization() {}
    pub fn open_cookie_webview(_url: &str) -> bool {
        false
    }
    pub fn pick_directory(key: &str) -> bool {
        let key = key.to_string();
        std::thread::spawn(move || {
            let pick = Command::new("zenity")
                .args(["--file-selection", "--directory", "--title=Select folder"])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .or_else(|| {
                    Command::new("kdialog")
                        .args(["--getexistingdirectory", "."])
                        .output()
                        .ok()
                        .filter(|o| o.status.success())
                });
            if let Some(out) = pick {
                let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !path.is_empty() {
                    *DIR_PICKED.lock().unwrap() = Some((key, path));
                }
            }
        });
        true
    }
    pub fn notifications_init() {}
    pub fn notifications_permitted() -> bool {
        true
    }
    pub fn request_notification_permission() {}
    pub fn notify_progress(_id: i32, _title: &str, _percent: i32, _text: &str) {}
    pub fn notify_finish(_id: i32, _title: &str, _text: &str, _path: &str) {}
    pub fn notify_error(_id: i32, _title: &str, _text: &str, _report: &str) {}
    pub fn notify_cancel(_id: i32) {}
    pub fn service(_on: bool) {}
    pub fn storage_ok() -> bool {
        true
    }
    pub fn request_storage() {}
    pub fn open_url(url: &str) {
        let _ = Command::new("xdg-open").arg(url).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    }
    pub fn share_file(path: &Path) -> Result<(), String> {
        // no share sheet on the desktop: show the file's folder
        open_file(path.parent().unwrap_or(path))
    }
    pub fn open_file(path: &Path) -> Result<(), String> {
        Command::new("xdg-open")
            .arg(path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    pub fn paste_text() -> Option<String> {
        let out = Command::new("wl-paste")
            .arg("--no-newline")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .or_else(|| {
                Command::new("xclip")
                    .args(["-o", "-selection", "clipboard"])
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
            })?;
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    }
    pub fn copy_text(text: &str) {
        use std::io::Write;
        let child = Command::new("wl-copy")
            .stdin(Stdio::piped())
            .spawn()
            .or_else(|_| Command::new("xclip").args(["-i", "-selection", "clipboard"]).stdin(Stdio::piped()).spawn());
        if let Ok(mut c) = child {
            if let Some(mut i) = c.stdin.take() {
                let _ = i.write_all(text.as_bytes());
            }
        }
    }
    pub fn install_apk(path: &Path) -> Result<(), String> {
        Err(format!("Installing is Android only. The file is at {}", path.display()))
    }
    pub fn system_language() -> String {
        std::env::var("LC_ALL")
            .or_else(|_| std::env::var("LANG"))
            .unwrap_or_else(|_| "en".into())
    }
}

pub use imp::*;
