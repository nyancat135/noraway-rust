package com.noraway.app;

import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.graphics.PixelFormat;
import android.os.IBinder;
import android.util.DisplayMetrics;
import android.view.Gravity;
import android.view.View;
import android.view.WindowManager;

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
                DisplayMetrics dm = getResources().getDisplayMetrics();
                params.x = Math.max(0, (dm.widthPixels - size) / 2);
                params.y = Math.max(0, (dm.heightPixels - size) / 2);
                wm.addView(view, params);
            }
            cross.setConfig(json);
            cross.invalidate();
        } catch (Exception e) {
            // Permission was taken away or the window manager refused.
            removeOverlay();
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
    }

    @Override
    public void onDestroy() {
        removeOverlay();
        super.onDestroy();
    }
}
