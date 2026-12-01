package dev.asena.dlp;

import android.app.Activity;
import android.graphics.Color;
import android.net.Uri;
import android.os.Bundle;
import android.util.TypedValue;
import android.view.Gravity;
import android.webkit.CookieManager;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * Seal's WebViewPage.kt equivalent: opens the target website in an embedded Android WebView,
 * lets the user sign in, and converts the WebView cookies into Netscape cookies.txt format
 * passed back to Rust via JNI.
 */
public class CookieWebViewActivity extends Activity {
    public static final String EXTRA_URL = "url";
    private WebView webView;
    private String initialUrl = "https://www.youtube.com";

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        String passed = getIntent() != null ? getIntent().getStringExtra(EXTRA_URL) : null;
        if (passed != null && !passed.trim().isEmpty()) {
            initialUrl = passed.trim();
            if (!initialUrl.startsWith("http://") && !initialUrl.startsWith("https://")) {
                initialUrl = "https://" + initialUrl;
            }
        }

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(Color.parseColor("#131313"));

        LinearLayout bar = new LinearLayout(this);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        int pad = dp(8);
        bar.setPadding(pad, dp(32), pad, pad);
        bar.setBackgroundColor(Color.parseColor("#1F1F1F"));

        Button closeBtn = new Button(this);
        closeBtn.setText("Close");
        closeBtn.setOnClickListener(v -> finish());

        TextView titleView = new TextView(this);
        titleView.setText(initialUrl);
        titleView.setTextColor(Color.WHITE);
        titleView.setSingleLine(true);
        titleView.setPadding(pad, 0, pad, 0);
        LinearLayout.LayoutParams tp = new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        titleView.setLayoutParams(tp);

        Button saveBtn = new Button(this);
        saveBtn.setText("Save");
        saveBtn.setOnClickListener(v -> captureAndFinish());

        bar.addView(closeBtn);
        bar.addView(titleView);
        bar.addView(saveBtn);
        root.addView(bar);

        webView = new WebView(this);
        LinearLayout.LayoutParams wp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f);
        webView.setLayoutParams(wp);
        WebSettings ws = webView.getSettings();
        ws.setJavaScriptEnabled(true);
        ws.setDomStorageEnabled(true);
        CookieManager cm = CookieManager.getInstance();
        cm.setAcceptCookie(true);
        cm.setAcceptThirdPartyCookies(webView, true);
        webView.setWebViewClient(new WebViewClient() {
            @Override
            public void onPageFinished(WebView view, String url) {
                if (url != null) {
                    titleView.setText(url);
                }
            }
        });
        webView.loadUrl(initialUrl);
        root.addView(webView);
        setContentView(root);
    }

    private void captureAndFinish() {
        CookieManager cm = CookieManager.getInstance();
        cm.flush();
        String current = webView.getUrl();
        if (current == null || current.isEmpty()) current = initialUrl;
        String raw = cm.getCookie(current);
        String netscape = toNetscape(current, raw);
        try {
            Notifier.nativeCookies(current, netscape);
        } catch (UnsatisfiedLinkError ignored) {
        }
        finish();
    }

    private static String toNetscape(String url, String raw) {
        if (raw == null || raw.trim().isEmpty()) return "";
        Uri uri = Uri.parse(url);
        String host = uri.getHost();
        if (host == null || host.isEmpty()) host = "example.com";
        String domain = host.startsWith(".") ? host : "." + host;
        String secure = "https".equalsIgnoreCase(uri.getScheme()) ? "TRUE" : "FALSE";
        StringBuilder sb = new StringBuilder("# Netscape HTTP Cookie File\n");
        for (String pair : raw.split(";")) {
            String p = pair.trim();
            int eq = p.indexOf('=');
            if (eq <= 0) continue;
            String name = p.substring(0, eq).trim();
            String val = p.substring(eq + 1).trim();
            sb.append(domain).append("\tTRUE\t/\t").append(secure).append("\t0\t")
              .append(name).append('\t').append(val).append('\n');
        }
        return sb.toString();
    }

    private int dp(int v) {
        return (int) TypedValue.applyDimension(
                TypedValue.COMPLEX_UNIT_DIP, v, getResources().getDisplayMetrics());
    }

    @Override
    public void onBackPressed() {
        if (webView != null && webView.canGoBack()) {
            webView.goBack();
        } else {
            super.onBackPressed();
        }
    }
}
