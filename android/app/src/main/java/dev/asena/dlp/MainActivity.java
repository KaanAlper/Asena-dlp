package dev.asena.dlp;

import android.app.NativeActivity;
import android.content.Intent;
import android.graphics.PixelFormat;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.view.View;
import android.view.WindowManager;
import android.window.OnBackInvokedDispatcher;
import android.view.WindowInsets;
import android.view.WindowInsetsController;

/**
 * NativeActivity keeps the first intent only. Seal's MainActivity reacts to onNewIntent (a link shared
 * while the app is open) and SAF directory selection results, so this forwards both to Rust.
 */
public class MainActivity extends NativeActivity {
    private static final int REQ_PICK_DIR = 901;
    private String pendingDirKey = "";
    private boolean resumed = false;

    /**
     * Immersive mode: the status and navigation bars stay hidden and come back for a moment when the user
     * swipes from the screen edge. Re-applied on focus because dialogs and other activities reset it.
     */
    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) hideSystemBars();
    }

    @SuppressWarnings("deprecation")
    private void hideSystemBars() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            WindowInsetsController c = getWindow().getInsetsController();
            if (c != null) {
                c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                c.hide(WindowInsets.Type.systemBars());
            }
        } else {
            getWindow().getDecorView().setSystemUiVisibility(
                    View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                    | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                    | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                    | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                    | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                    | View.SYSTEM_UI_FLAG_FULLSCREEN);
        }
    }

    /** Android 12 and older: Slint leaves Back unhandled, so it ends up here. */
    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        sendBack();
    }

    /** Rust closes what is open, or sends the app to the background, instead of finishing the activity. */
    private void sendBack() {
        Notifier.nativeBack();
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState); // loads the Rust library
        // NativeActivity asks for an opaque RGB_565 surface. With an alpha channel (and the translucent theme in the
        // manifest), a link shared from another app shows only the download sheet over that app, like Seal's
        // QuickDownloadActivity; a normal launch paints its opaque background over the whole window as before.
        getWindow().setFormat(PixelFormat.TRANSLUCENT);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            // Android 13+ with enableOnBackInvokedCallback (and required from targetSdk 36): Back no longer reaches
            // onBackPressed. Slint registers its own callback at PRIORITY_DEFAULT, which finishes the activity when
            // its UI ignores the key; ours sits above it.
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                    OnBackInvokedDispatcher.PRIORITY_OVERLAY, this::sendBack);
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            // draw under the camera cutout too; Slint's safe-area-insets keeps the content below it
            WindowManager.LayoutParams lp = getWindow().getAttributes();
            lp.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            getWindow().setAttributes(lp);
        }
        forwardShared(getIntent(), true);
    }

    @Override
    protected void onResume() {
        super.onResume();
        resumed = true;
    }

    @Override
    protected void onPause() {
        resumed = false;
        super.onPause();
    }

    /** Seal's MainActivity.onNewIntent: a link shared while the app is open goes straight to the download sheet. */
    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        // not on screen when the link came: from another app's share sheet, so only the sheet is shown
        forwardShared(intent, !resumed);
    }

    /** Seal's Intent.getSharedURL: the data of a VIEW intent or the text of a SEND intent, read once. */
    private void forwardShared(Intent intent, boolean quick) {
        if (intent == null || intent.getAction() == null) return;
        String text = null;
        if (Intent.ACTION_VIEW.equals(intent.getAction())) {
            text = intent.getDataString();
        } else if (Intent.ACTION_SEND.equals(intent.getAction())) {
            text = intent.getStringExtra(Intent.EXTRA_TEXT);
            intent.removeExtra(Intent.EXTRA_TEXT);
        }
        if (text == null || text.isEmpty()) return;
        try {
            Notifier.nativeShared(text, quick);
        } catch (UnsatisfiedLinkError ignored) {
        }
    }

    /** Launches Android's Storage Access Framework folder picker (supports internal & SD card). */
    public void pickDirectory(String key) {
        pendingDirKey = key != null ? key : "";
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);
        intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
        try {
            startActivityForResult(intent, REQ_PICK_DIR);
        } catch (Exception ignored) {
        }
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == REQ_PICK_DIR && resultCode == RESULT_OK && data != null) {
            Uri uri = data.getData();
            if (uri != null) {
                try {
                    getContentResolver().takePersistableUriPermission(uri,
                            Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION);
                } catch (Exception ignored) {
                }
                String resolved = resolveTreeUri(uri);
                if (resolved != null && !resolved.isEmpty()) {
                    try {
                        Notifier.nativeDirPicked(pendingDirKey, resolved);
                    } catch (UnsatisfiedLinkError ignored) {
                    }
                }
            }
        }
    }

    private static String resolveTreeUri(Uri uri) {
        String path = uri.getPath();
        if (path == null) return null;
        int idx = path.lastIndexOf("/tree/");
        String doc = idx >= 0 ? path.substring(idx + 6) : path;
        int colon = doc.indexOf(':');
        if (colon < 0) return null;
        String vol = doc.substring(0, colon);
        String rel = doc.substring(colon + 1);
        String base = "primary".equalsIgnoreCase(vol)
                ? Environment.getExternalStorageDirectory().getAbsolutePath()
                : "/storage/" + vol;
        return rel.isEmpty() ? base : base + "/" + rel;
    }
}
