package com.noraway.app;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageInfo;
import android.graphics.Color;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.Settings;
import android.view.Window;
import android.webkit.JavascriptInterface;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.ByteArrayOutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;

/**
 * Noraway for Android.
 *
 * The screens are drawn by the local web UI in assets/ (index.html, app.js,
 * style.css) with the same presets and crosshair data as the PC build, made by
 * the Rust core (assets/data.js). This activity adds the small native bridge:
 * saved state in SharedPreferences, the overlay permission and the crosshair
 * overlay service.
 */
public class MainActivity extends Activity {
    private static final String UPDATE_API =
        "https://api.github.com/repos/nyancat135/noraway-rust/releases/latest";
    private WebView web;
    private String pendingApkPath = null;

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
            // The tile may have turned the crosshair overlay on or off.
            SharedPreferences prefs = getSharedPreferences("noraway", Context.MODE_PRIVATE);
            if (prefs.contains("overlay_on")) {
                boolean on = prefs.getBoolean("overlay_on", false);
                web.evaluateJavascript(
                    "window.onNativeOverlayState && window.onNativeOverlayState(" + (on ? "true" : "false") + ")", null);
            }
        }
        // The user may have just allowed "Install unknown apps" for Noraway.
        if (pendingApkPath != null && canInstallUpdates()) {
            final String path = pendingApkPath;
            pendingApkPath = null;
            runJs("window.onNativeUpdateInstalling && window.onNativeUpdateInstalling()");
            installApk(path);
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

        // Share code clipboard for the Custom editor (works in the WebView on file:// pages).
        @JavascriptInterface
        public void copyClipboard(String text) {
            try {
                ClipboardManager cm = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
                if (cm != null) {
                    cm.setPrimaryClip(ClipData.newPlainText("Noraway share code", text == null ? "" : text));
                }
            } catch (Exception e) {
                // The clipboard is not available; the web UI then leaves the code in the box.
            }
        }

        @JavascriptInterface
        public String readClipboard() {
            try {
                ClipboardManager cm = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
                if (cm == null || !cm.hasPrimaryClip()) return "";
                ClipData clip = cm.getPrimaryClip();
                if (clip == null || clip.getItemCount() == 0) return "";
                CharSequence text = clip.getItemAt(0).coerceToText(MainActivity.this);
                return text == null ? "" : text.toString();
            } catch (Exception e) {
                return "";
            }
        }

        @JavascriptInterface
        public boolean setOverlay(boolean enabled, String configJson) {
            Intent i = new Intent(MainActivity.this, CrosshairOverlayService.class);
            String cfg = configJson == null ? "{}" : configJson;
            i.putExtra("enabled", enabled);
            i.putExtra("config", cfg);
            SharedPreferences prefs = getSharedPreferences("noraway", Context.MODE_PRIVATE);
            if (!enabled) {
                prefs.edit().putBoolean("overlay_on", false).apply();
                stopService(i);
                return true;
            }
            if (!Settings.canDrawOverlays(MainActivity.this)) {
                return false;
            }
            // Saved so the Quick Settings tile can turn the same overlay on again.
            prefs.edit()
                .putBoolean("overlay_on", true)
                .putString("overlay_config", cfg)
                .apply();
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

        // ----- in-app updates (GitHub Releases, APK download, install prompt) -----

        @JavascriptInterface
        public String appVersion() {
            try {
                PackageInfo p = getPackageManager().getPackageInfo(getPackageName(), 0);
                return p.versionName == null ? "" : p.versionName;
            } catch (Exception e) {
                return "";
            }
        }

        @JavascriptInterface
        public void checkForUpdate(final String currentRelease) {
            new Thread(new Runnable() {
                @Override
                public void run() {
                    updateCheckWork(currentRelease);
                }
            }, "noraway-update-check").start();
        }

        @JavascriptInterface
        public void downloadUpdate(final String url, final String fileName) {
            new Thread(new Runnable() {
                @Override
                public void run() {
                    updateDownloadWork(url, fileName);
                }
            }, "noraway-update-download").start();
        }

        @JavascriptInterface
        public boolean canInstallUpdates() {
            if (Build.VERSION.SDK_INT < 26) return true;
            return getPackageManager().canRequestPackageInstalls();
        }

        @JavascriptInterface
        public void openInstallPermission() {
            try {
                Intent i = new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    Uri.parse("package:" + getPackageName()));
                i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                startActivity(i);
            } catch (Exception e) {
                // Some phones do not have this screen. The install screen then says why.
            }
        }

        @JavascriptInterface
        public void installUpdate(final String path) {
            if (path == null || path.isEmpty()) return;
            runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    installApk(path);
                }
            });
        }
    }

    private boolean canInstallUpdates() {
        if (Build.VERSION.SDK_INT < 26) return true;
        return getPackageManager().canRequestPackageInstalls();
    }

    private void runJs(final String js) {
        if (web == null) return;
        web.post(new Runnable() {
            @Override
            public void run() {
                try {
                    web.evaluateJavascript(js, null);
                } catch (Exception e) {
                    // The page is gone; nothing to report to.
                }
            }
        });
    }

    private static String readText(InputStream in) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] buf = new byte[8192];
        int n;
        while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
        return new String(out.toByteArray(), StandardCharsets.UTF_8);
    }

    /** Compare dotted versions such as 0.2.24 and 0.2.23. */
    private static int compareVersions(String a, String b) {
        String[] x = cleanVersion(a).split("\\.");
        String[] y = cleanVersion(b).split("\\.");
        int n = Math.max(x.length, y.length);
        for (int i = 0; i < n; i++) {
            int xv = 0, yv = 0;
            try { if (i < x.length) xv = Integer.parseInt(x[i]); } catch (Exception e) { xv = 0; }
            try { if (i < y.length) yv = Integer.parseInt(y[i]); } catch (Exception e) { yv = 0; }
            if (xv != yv) return xv < yv ? -1 : 1;
        }
        return 0;
    }

    private static String cleanVersion(String v) {
        String t = v == null ? "" : v.trim();
        if (t.startsWith("v") || t.startsWith("V")) t = t.substring(1);
        int cut = t.indexOf('-');
        if (cut >= 0) t = t.substring(0, cut);
        cut = t.indexOf('+');
        if (cut >= 0) t = t.substring(0, cut);
        return t;
    }

    /** Background GitHub release check. Always calls back, also on failure. */
    private void updateCheckWork(String currentRelease) {
        String payload;
        try {
            URL u = new URL(UPDATE_API);
            HttpURLConnection c = (HttpURLConnection) u.openConnection();
            c.setInstanceFollowRedirects(true);
            c.setConnectTimeout(10000);
            c.setReadTimeout(20000);
            c.setRequestProperty("User-Agent", "Noraway-Android");
            c.setRequestProperty("Accept", "application/vnd.github+json");
            int code = c.getResponseCode();
            if (code == 403 || code == 429) {
                throw new IOException("GitHub refused the update check for now (rate limit). Try again later.");
            }
            if (code != 200) {
                throw new IOException("GitHub answered with error " + code + ".");
            }
            JSONObject rel = new JSONObject(readText(c.getInputStream()));
            String tag = rel.optString("tag_name", "");
            String latest = cleanVersion(tag);
            if (latest.isEmpty()) throw new IOException("GitHub sent a release without a usable version.");
            String current = cleanVersion(currentRelease);
            JSONObject res = new JSONObject();
            res.put("ok", true);
            res.put("latest", latest);
            res.put("current", current);
            res.put("available", compareVersions(latest, current) > 0);
            res.put("tag", tag);
            res.put("htmlUrl", rel.optString("html_url", ""));
            res.put("notes", rel.optString("body", ""));
            String assetName = "", assetUrl = "";
            long size = 0;
            JSONArray assets = rel.optJSONArray("assets");
            if (assets != null) {
                for (int i = 0; i < assets.length(); i++) {
                    JSONObject a = assets.getJSONObject(i);
                    String name = a.optString("name", "");
                    if (name.toLowerCase().endsWith(".apk")) {
                        assetName = name;
                        assetUrl = a.optString("browser_download_url", "");
                        size = a.optLong("size", 0);
                        break;
                    }
                }
            }
            res.put("assetName", assetName);
            res.put("assetUrl", assetUrl);
            res.put("size", size);
            payload = res.toString();
        } catch (Exception e) {
            try {
                JSONObject res = new JSONObject();
                res.put("ok", false);
                res.put("error", e.getMessage() == null ? "Could not reach GitHub." : e.getMessage());
                payload = res.toString();
            } catch (Exception e2) {
                payload = "{\"ok\":false,\"error\":\"Could not check for updates.\"}";
            }
        }
        try {
            runJs("window.onNativeUpdateCheck && window.onNativeUpdateCheck(" + JSONObject.quote(payload) + ")");
        } catch (Exception e) {
            // ignore
        }
    }

    /** Background APK download into the app cache. */
    private void updateDownloadWork(String url, String fileName) {
        File part = null;
        try {
            File dir = new File(getCacheDir(), "update");
            if (!dir.exists() && !dir.mkdirs()) throw new IOException("Could not make the update folder.");
            String clean = fileName == null ? "Noraway-android-update.apk" : fileName.replaceAll("[^A-Za-z0-9._-]", "_");
            if (clean.isEmpty() || !clean.toLowerCase().endsWith(".apk")) clean = "Noraway-android-update.apk";
            File outFile = new File(dir, clean);
            File newFile = new File(dir, clean + ".part");
            part = newFile;
            if (newFile.exists()) newFile.delete();
            if (outFile.exists()) outFile.delete();
            URL u = new URL(url);
            HttpURLConnection c = (HttpURLConnection) u.openConnection();
            c.setInstanceFollowRedirects(true);
            c.setConnectTimeout(15000);
            c.setReadTimeout(60000);
            c.setRequestProperty("User-Agent", "Noraway-Android");
            c.setRequestProperty("Accept", "application/octet-stream");
            int code = c.getResponseCode();
            if (code == 403 || code == 429) {
                throw new IOException("GitHub refused the download for now (rate limit). Try again later.");
            }
            if (code != 200) throw new IOException("GitHub answered with error " + code + ".");
            long total = c.getContentLengthLong();
            long done = 0;
            long lastPct = -2;
            InputStream in = c.getInputStream();
            FileOutputStream fos = new FileOutputStream(newFile);
            try {
                byte[] buf = new byte[32768];
                int n;
                while ((n = in.read(buf)) > 0) {
                    fos.write(buf, 0, n);
                    done += n;
                    long pct = total > 0 ? (done * 100 / total) : -1;
                    if (pct != lastPct) {
                        lastPct = pct;
                        runJs("window.onNativeUpdateProgress && window.onNativeUpdateProgress(" + done + "," + total + ")");
                    }
                }
                fos.flush();
            } finally {
                try { fos.close(); } catch (Exception e) { /* ignore */ }
                try { in.close(); } catch (Exception e) { /* ignore */ }
            }
            if (done == 0) throw new IOException("The downloaded update file is empty.");
            if (total > 0 && done != total) throw new IOException("The download is incomplete. Try again.");
            // An APK is a ZIP file. Check the first two bytes are "PK", so a web
            // page or an error message can never reach the install screen.
            byte[] magic = new byte[2];
            int got;
            FileInputStream fis = new FileInputStream(newFile);
            try { got = fis.read(magic); } finally { fis.close(); }
            if (got != 2 || magic[0] != 'P' || magic[1] != 'K') {
                throw new IOException("The downloaded file is not an Android app. Try again, or download the APK from GitHub Releases.");
            }
            if (!newFile.renameTo(outFile)) throw new IOException("Could not save the update file.");
            part = null;
            runJs("window.onNativeUpdateDownloaded && window.onNativeUpdateDownloaded(" + JSONObject.quote(outFile.getAbsolutePath()) + ")");
        } catch (Exception e) {
            if (part != null) {
                try { part.delete(); } catch (Exception e2) { /* ignore */ }
            }
            try {
                runJs("window.onNativeUpdateError && window.onNativeUpdateError(" + JSONObject.quote(e.getMessage() == null ? "The download failed." : e.getMessage()) + ")");
            } catch (Exception e2) {
                // ignore
            }
        }
    }

    /** Open Android's own install question for the downloaded APK. */
    private void installApk(String path) {
        if (!canInstallUpdates()) {
            pendingApkPath = path;
            openInstallPermissionFromUi();
            runJs("window.onNativeUpdateNeedPermission && window.onNativeUpdateNeedPermission()");
            return;
        }
        pendingApkPath = null;
        try {
            File file = new File(path);
            if (!file.exists()) {
                runJs("window.onNativeUpdateError && window.onNativeUpdateError(" + JSONObject.quote("The downloaded update file is missing. Press Update now to download it again.") + ")");
                return;
            }
            Uri uri = Uri.parse("content://" + ApkProvider.AUTHORITY + "/" + Uri.encode(file.getName()));
            Intent i = new Intent(Intent.ACTION_VIEW);
            i.setDataAndType(uri, ApkProvider.MIME_APK);
            i.setClipData(ClipData.newRawUri(file.getName(), uri));
            i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK);
            startActivity(i);
        } catch (Exception e) {
            try {
                runJs("window.onNativeUpdateError && window.onNativeUpdateError(" + JSONObject.quote("Android could not open the install screen: " + e.getMessage()) + ")");
            } catch (Exception e2) {
                // ignore
            }
        }
    }

    private void openInstallPermissionFromUi() {
        try {
            Intent i = new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:" + getPackageName()));
            i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            startActivity(i);
        } catch (Exception e) {
            // Some phones do not have this screen.
        }
    }
}
