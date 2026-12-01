package dev.asena.dlp;

import android.app.NativeActivity;
import android.content.Intent;
import android.net.Uri;
import android.os.Environment;

/**
 * NativeActivity keeps the first intent only. Seal's MainActivity reacts to onNewIntent (a link shared
 * while the app is open) and SAF directory selection results, so this forwards both to Rust.
 */
public class MainActivity extends NativeActivity {
    private static final int REQ_PICK_DIR = 901;
    private String pendingDirKey = "";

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
