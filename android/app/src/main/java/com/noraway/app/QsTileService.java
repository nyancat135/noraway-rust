package com.noraway.app;

import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.os.Build;
import android.provider.Settings;
import android.service.quicksettings.Tile;
import android.service.quicksettings.TileService;

/**
 * Quick Settings tile (Android 13+ / API 33 is where tiles are easy to add
 * from the shade): one tap turns the crosshair overlay on or off. The tile
 * uses the same saved overlay config as the app and the same
 * CrosshairOverlayService. If "Display over other apps" is not allowed yet,
 * the tile opens the app so the user can allow it.
 */
public class QsTileService extends TileService {
    private static final String PREFS = "noraway";
    private static final String KEY_ON = "overlay_on";
    private static final String KEY_CONFIG = "overlay_config";

    @Override
    public void onStartListening() {
        super.onStartListening();
        updateTile();
    }

    @Override
    public void onTileAdded() {
        super.onTileAdded();
        updateTile();
    }

    private SharedPreferences prefs() {
        return getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }

    private boolean overlayOn() {
        return prefs().getBoolean(KEY_ON, false) && Settings.canDrawOverlays(this);
    }

    private void updateTile() {
        try {
            Tile tile = getQsTile();
            if (tile == null) {
                return;
            }
            boolean on = overlayOn();
            tile.setState(on ? Tile.STATE_ACTIVE : Tile.STATE_INACTIVE);
            tile.setLabel("Noraway crosshair");
            if (Build.VERSION.SDK_INT >= 29) {
                tile.setSubtitle(on ? "Overlay on" : "Overlay off");
            }
            tile.updateTile();
        } catch (Exception e) {
            // Some phones refuse tile updates while the shade is closed.
        }
    }

    @Override
    public void onClick() {
        super.onClick();
        SharedPreferences p = prefs();
        if (!Settings.canDrawOverlays(this)) {
            openApp();
            return;
        }
        boolean on = p.getBoolean(KEY_ON, false);
        Intent service = new Intent(this, CrosshairOverlayService.class);
        try {
            if (on) {
                service.putExtra("enabled", false);
                p.edit().putBoolean(KEY_ON, false).apply();
                stopService(service);
            } else {
                String cfg = p.getString(KEY_CONFIG, "{}");
                service.putExtra("enabled", true);
                service.putExtra("config", cfg == null || cfg.isEmpty() ? "{}" : cfg);
                p.edit().putBoolean(KEY_ON, true).apply();
                startService(service);
            }
        } catch (Exception e) {
            // Background start was refused: open the app so the switch works there.
            p.edit().putBoolean(KEY_ON, false).apply();
            openApp();
            return;
        }
        updateTile();
    }

    /** Collapse the shade and open Noraway (Android 14 needs the PendingIntent form). */
    private void openApp() {
        try {
            Intent i = new Intent(this, MainActivity.class);
            i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP);
            if (Build.VERSION.SDK_INT >= 34) {
                PendingIntent pi = PendingIntent.getActivity(this, 0, i,
                    PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
                startActivityAndCollapse(pi);
            } else {
                startActivityAndCollapse(i);
            }
        } catch (Exception e) {
            // If the shade cannot collapse, leave the tile state as it is.
        }
    }
}
