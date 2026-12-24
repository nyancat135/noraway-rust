package com.noraway.app;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.res.Configuration;
import android.graphics.PixelFormat;
import android.os.IBinder;
import android.util.DisplayMetrics;
import android.view.Gravity;
import android.view.View;
import android.view.WindowManager;

import org.json.JSONObject;

/**
 * Shows the crosshair in a small transparent, click-through, not-focusable
 * view above other apps. It needs the "Display over other apps" permission
 * (SYSTEM_ALERT_WINDOW), which the user grants by hand in system settings.
 * The view never takes touches: all touches go through to the app below.
 */
public class CrosshairOverlayService extends Service {
    private WindowManager wm;
    private View view;
    private CrosshairView cross;
    private WindowManager.LayoutParams params;
    /** The full config JSON from the app, before the orientation size is applied. */
    private String rawConfig = "{}";

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent == null) {
            return START_NOT_STICKY;
        }
        boolean enabled = intent.getBooleanExtra("enabled", false);
        String config = intent.getStringExtra("config");
        if (!enabled) {
            removeOverlay();
            stopSelf();
            return START_NOT_STICKY;
        }
        showOverlay(config == null ? "{}" : config);
        return START_NOT_STICKY;
    }

    private int dp(int v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }

    private void showOverlay(String json) {
        try {
            if (wm == null) {
                wm = (WindowManager) getSystemService(Context.WINDOW_SERVICE);
            }
            if (view == null) {
                int size = dp(220);
                cross = new CrosshairView(this);
                view = cross;
                params = new WindowManager.LayoutParams(
                    size,
                    size,
                    WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
                    WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
                        | WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE
                        | WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN,
                    PixelFormat.TRANSLUCENT);
                params.gravity = Gravity.TOP | Gravity.START;
                centreParams();
                wm.addView(view, params);
            }
            rawConfig = json == null ? "{}" : json;
            applyConfig();
            postStatusNotification();
        } catch (Exception e) {
            // Permission was taken away or the window manager refused.
            removeOverlay();
        }
    }

    private boolean isLandscape() {
        return getResources().getConfiguration().orientation == Configuration.ORIENTATION_LANDSCAPE;
    }

    /**
     * Build the crosshair config for the current orientation. The user's own
     * scale is multiplied by the saved portrait or landscape overlay size
     * (0.5 to 2.0). The app cannot see which other app is in front on Android,
     * so the screen orientation is the signal.
     */
    private void applyConfig() {
        if (cross == null) {
            return;
        }
        JSONObject cfg;
        try {
            cfg = new JSONObject(rawConfig);
        } catch (Exception e) {
            cfg = new JSONObject();
        }
        try {
            double base = cfg.optDouble("scale", 1.0);
            if (!(base > 0)) {
                base = 1.0;
            }
            String key = isLandscape() ? "overlayScaleLandscape" : "overlayScalePortrait";
            double mult = cfg.optDouble(key, 1.0);
            if (!(mult > 0)) {
                mult = 1.0;
            }
            mult = Math.max(0.5, Math.min(2.0, mult));
            cfg.put("scale", base * mult);
        } catch (Exception e) {
            // Keep the base scale if the extra values are missing.
        }
        cross.setConfig(cfg.toString());
        cross.invalidate();
    }

    @Override
    public void onConfigurationChanged(Configuration newConfig) {
        super.onConfigurationChanged(newConfig);
        applyConfig();
        recentre();
    }

    /** Centre the overlay window with the current screen size in mind. */
    private void centreParams() {
        if (params == null) {
            return;
        }
        DisplayMetrics dm = getResources().getDisplayMetrics();
        params.x = Math.max(0, (dm.widthPixels - params.width) / 2);
        params.y = Math.max(0, (dm.heightPixels - params.height) / 2);
    }

    /** Move the window back to the centre after the phone turns or changes size. */
    private void recentre() {
        if (wm == null || view == null || params == null) {
            return;
        }
        try {
            centreParams();
            wm.updateViewLayout(view, params);
        } catch (Exception e) {
            // The window is gone or the window manager refused the update.
        }
    }

    private void removeOverlay() {
        try {
            if (wm != null && view != null) {
                wm.removeView(view);
            }
        } catch (Exception e) {
            // already gone
        }
        view = null;
        cross = null;
        cancelStatusNotification();
    }

    /**
     * Small ongoing status notification while the overlay is on. Its icon is the
     * Noraway "N" (res/drawable/ic_stat_noraway.xml), the same artwork as the app icon.
     * On Android 13+ it shows only when the user allows notifications; the overlay
     * works the same without it.
     */
    private void postStatusNotification() {
        try {
            NotificationManager nm = (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
            if (nm == null) {
                return;
            }
            if (android.os.Build.VERSION.SDK_INT >= 26) {
                NotificationChannel ch = new NotificationChannel(
                    "overlay", "Crosshair overlay", NotificationManager.IMPORTANCE_LOW);
                ch.setDescription("Shown while the crosshair overlay is on.");
                nm.createNotificationChannel(ch);
            }
            Intent open = new Intent(this, MainActivity.class);
            open.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP);
            PendingIntent pi = PendingIntent.getActivity(this, 0, open,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
            Notification.Builder b = android.os.Build.VERSION.SDK_INT >= 26
                ? new Notification.Builder(this, "overlay")
                : new Notification.Builder(this);
            b.setSmallIcon(R.drawable.ic_stat_noraway)
                .setContentTitle("Noraway")
                .setContentText("Crosshair overlay is on")
                .setContentIntent(pi)
                .setOngoing(true);
            nm.notify(1, b.build());
        } catch (Exception e) {
            // Notifications are optional. The overlay does not depend on them.
        }
    }

    private void cancelStatusNotification() {
        try {
            NotificationManager nm = (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
            if (nm != null) {
                nm.cancel(1);
            }
        } catch (Exception e) {
            // ignore
        }
    }

    @Override
    public void onDestroy() {
        removeOverlay();
        super.onDestroy();
    }
}
