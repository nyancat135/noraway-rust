package com.noraway.app;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Color;
import android.net.Uri;
import android.os.Bundle;
import android.provider.Settings;
import android.view.Window;
import android.webkit.JavascriptInterface;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;

/**
 * Noraway for Android.
 *
 * The screens are drawn by the local web UI in assets/ (index.html, app.js,
 * style.css) with the same presets and crosshair data as the PC build, made by
 * the Rust core (assets/data.js). This activity adds the small native bridge:
 * saved state in SharedPreferences, the overlay permission and the crosshair
 * overlay service, plus the phone optimizer helpers in Perf.
 */
public class MainActivity extends Activity {
    private WebView web;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        Window w = getWindow();
        w.setStatusBarColor(Color.parseColor("#0d0d0f"));
        w.setNavigationBarColor(Color.parseColor("#0d0d0f"));

        web = new WebView(this);
        web.setBackgroundColor(Color.parseColor("#0d0d0f"));
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setAllowFileAccess(true);
        s.setAllowContentAccess(false);
        s.setMediaPlaybackRequiresUserGesture(false);
        web.setWebViewClient(new WebViewClient());
        web.addJavascriptInterface(new Bridge(), "Noraway");
        setContentView(web);
        web.loadUrl("file:///android_asset/index.html");
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (web != null) {
            web.evaluateJavascript(
                "window.onNativeResume && window.onNativeResume()", null);
        }
    }

    @Override
    protected void onPause() {
        super.onPause();
        if (web != null) {
            web.evaluateJavascript(
                "window.onNativePause && window.onNativePause()", null);
        }
    }

    /** Methods exposed to the web UI as window.Noraway.* */
    public class Bridge {
        @JavascriptInterface
        public boolean overlayAllowed() {
            return Settings.canDrawOverlays(MainActivity.this);
        }

        @JavascriptInterface
        public void openOverlaySettings() {
            try {
                Intent i = new Intent(
                    Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                    Uri.parse("package:" + getPackageName()));
                i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                startActivity(i);
            } catch (Exception e) {
                // Some phones do not have this screen. Nothing else to do.
            }
        }

        @JavascriptInterface
        public String loadState() {
            SharedPreferences p = getSharedPreferences("noraway", Context.MODE_PRIVATE);
            return p.getString("state", "");
        }

        @JavascriptInterface
        public void saveState(String json) {
            getSharedPreferences("noraway", Context.MODE_PRIVATE)
                .edit()
                .putString("state", json)
                .apply();
        }

        @JavascriptInterface
        public boolean setOverlay(boolean enabled, String configJson) {
            Intent i = new Intent(MainActivity.this, CrosshairOverlayService.class);
            i.putExtra("enabled", enabled);
            i.putExtra("config", configJson == null ? "{}" : configJson);
            if (!enabled) {
                stopService(i);
                return true;
            }
            if (!Settings.canDrawOverlays(MainActivity.this)) {
                return false;
            }
            startService(i);
            return true;
        }

        // ----- performance optimizer (read-only phone state, own cache, settings shortcuts) -----

        @JavascriptInterface
        public String perfSnapshot() {
            return Perf.snapshot(MainActivity.this);
        }

        @JavascriptInterface
        public boolean gameForegroundReadable() {
            return Perf.gameForegroundReadable();
        }

        @JavascriptInterface
        public long clearOwnCache() {
            return Perf.clearOwnCache(MainActivity.this);
        }

        @JavascriptInterface
        public boolean openSetting(String name) {
            return Perf.openSetting(MainActivity.this, name == null ? "" : name);
        }
    }
}
