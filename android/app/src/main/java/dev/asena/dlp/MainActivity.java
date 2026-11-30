package dev.asena.dlp;

import android.app.NativeActivity;
import android.content.Intent;

/**
 * NativeActivity keeps the first intent only. Seal's MainActivity reacts to onNewIntent (a link shared
 * while the app is open), so this does the same: it makes the new intent the current one and the Rust
 * side picks the link up from it.
 */
public class MainActivity extends NativeActivity {
    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
    }
}
