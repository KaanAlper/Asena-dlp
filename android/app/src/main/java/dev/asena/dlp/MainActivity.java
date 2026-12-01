package dev.asena.dlp;

import android.app.NativeActivity;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;

/**
 * NativeActivity keeps the first intent only. Seal's MainActivity reacts to onNewIntent (a link shared
 * while the app is open) and SAF directory selection results, so this forwards both to Rust.
 */
public class MainActivity extends NativeActivity {
    private static final int REQ_PICK_DIR = 901;
    private String pendingDirKey = "";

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

    /** Slint leaves Back unhandled, so it ends up here; Rust closes what is open instead of finishing. */
    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        try {
            Notifier.nativeBack();
        } catch (UnsatisfiedLinkError e) {
            super.onBackPressed();
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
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
