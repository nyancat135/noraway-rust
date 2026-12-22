package com.noraway.app;

import android.app.Activity;
import android.app.ActivityManager;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.net.Uri;
import android.os.BatteryManager;
import android.os.Build;
import android.os.PowerManager;
import android.provider.Settings;
import android.view.Display;
import android.view.WindowManager;

import org.json.JSONObject;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileReader;

/**
 * Phone performance helpers for the Optimizer tab.
 *
 * Everything here reads normal Android state (memory, battery, refresh rate,
 * thermal status) or changes only Noraway's own files and settings. It never
 * needs root and never asks for a risky permission.
 */
final class Perf {
    private Perf() {
    }

    /** Read-only snapshot of the phone state, as JSON for the web UI. */
    static String snapshot(Activity a) {
        JSONObject o = new JSONObject();
        try {
            ActivityManager am = (ActivityManager) a.getSystemService(Context.ACTIVITY_SERVICE);
            if (am != null) {
                ActivityManager.MemoryInfo mi = new ActivityManager.MemoryInfo();
                am.getMemoryInfo(mi);
                o.put("ramFreeMb", mi.availMem / 1048576L);
                o.put("ramTotalMb", mi.totalMem / 1048576L);
                o.put("lowMemory", mi.lowMemory);
                o.put("thresholdMb", mi.threshold / 1048576L);
            }
        } catch (Exception e) {
            // leave the fields out
        }
        try {
            Intent batt = a.registerReceiver(null, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
            if (batt != null) {
                int level = batt.getIntExtra(BatteryManager.EXTRA_LEVEL, -1);
                int scale = batt.getIntExtra(BatteryManager.EXTRA_SCALE, -1);
                int status = batt.getIntExtra(BatteryManager.EXTRA_STATUS, -1);
                int temp = batt.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, -1);
                o.put("batteryPct", (level >= 0 && scale > 0) ? Math.round(level * 100f / scale) : -1);
                o.put("charging", status == BatteryManager.BATTERY_STATUS_CHARGING
                    || status == BatteryManager.BATTERY_STATUS_FULL);
                if (temp > 0) {
                    o.put("batteryTempC", temp / 10.0);
                }
            }
        } catch (Exception e) {
            // leave the fields out
        }
        try {
            PowerManager pm = (PowerManager) a.getSystemService(Context.POWER_SERVICE);
            if (pm != null) {
                o.put("saver", pm.isPowerSaveMode());
                if (Build.VERSION.SDK_INT >= 29) {
                    String[] names = {"None", "Light", "Moderate", "Severe", "Critical", "Emergency", "Shutdown"};
                    int ts = pm.getCurrentThermalStatus();
                    o.put("thermalStatus", (ts >= 0 && ts < names.length) ? names[ts] : "Unknown");
                }
            }
        } catch (Exception e) {
            // leave the fields out
        }
        try {
            WindowManager wm = (WindowManager) a.getSystemService(Context.WINDOW_SERVICE);
            Display d = wm != null ? wm.getDefaultDisplay() : null;
            if (d != null) {
                o.put("refreshHz", Math.round(d.getRefreshRate() * 10f) / 10.0);
                float max = d.getRefreshRate();
                if (Build.VERSION.SDK_INT >= 23) {
                    for (Display.Mode m : d.getSupportedModes()) {
                        if (m.getRefreshRate() > max) {
                            max = m.getRefreshRate();
                        }
                    }
                }
                o.put("maxRefreshHz", Math.round(max * 10f) / 10.0);
                if (Build.VERSION.SDK_INT >= 23) {
                    o.put("widthPx", d.getMode().getPhysicalWidth());
                    o.put("heightPx", d.getMode().getPhysicalHeight());
                }
            }
        } catch (Exception e) {
            // leave the fields out
        }
        try {
            o.put("cores", Runtime.getRuntime().availableProcessors());
            o.put("device", Build.MANUFACTURER + " " + Build.MODEL);
            o.put("android", Build.VERSION.RELEASE);
            o.put("sdk", Build.VERSION.SDK_INT);
        } catch (Exception e) {
            // leave the fields out
        }
        try {
            long khz = readLong("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq");
            if (khz > 0) {
                o.put("cpuMaxMhz", khz / 1000L);
            }
        } catch (Exception e) {
            // not readable on every phone
        }
        try {
            double t = cpuTempC();
            if (t > -100.0) {
                o.put("cpuTempC", Math.round(t * 10.0) / 10.0);
            }
        } catch (Exception e) {
            // not readable on every phone
        }
        return o.toString();
    }

    /**
     * Android does not let a normal app see which other app is in front, so
     * the game foreground state is not readable. This is stated in the UI.
     */
    static boolean gameForegroundReadable() {
        return false;
    }

    /** Highest readable CPU/SoC temperature in degrees C, or -1. */
    private static double cpuTempC() {
        double best = -1.0;
        File dir = new File("/sys/class/thermal");
        File[] zones = dir.listFiles();
        if (zones == null) {
            return -1.0;
        }
        for (File z : zones) {
            if (!z.getName().startsWith("thermal_zone")) {
                continue;
            }
            String type = readText(new File(z, "type")).toLowerCase();
            boolean cpuLike = type.contains("cpu") || type.contains("soc") || type.contains("gpu")
                || type.contains("ap") || type.contains("cluster") || type.contains("core")
                || type.contains("tsens") || type.contains("board") || type.contains("battery");
            if (!cpuLike) {
                continue;
            }
            long raw = readLong(new File(z, "temp").getAbsolutePath());
            if (raw == Long.MIN_VALUE) {
                continue;
            }
            double c = raw > 1000 ? raw / 1000.0 : raw / 10.0;
            if (c > 0.0 && c < 150.0 && c > best) {
                best = c;
            }
        }
        return best;
    }

    /** Delete the files in Noraway's own cache folders. Returns bytes freed. */
    static long clearOwnCache(Activity a) {
        long freed = 0;
        try {
            freed += clearDir(a.getCacheDir());
        } catch (Exception e) {
            // ignore
        }
        try {
            freed += clearDir(a.getExternalCacheDir());
        } catch (Exception e) {
            // ignore
        }
        return freed;
    }

    private static long clearDir(File dir) {
        if (dir == null || !dir.isDirectory()) {
            return 0;
        }
        long total = 0;
        File[] kids = dir.listFiles();
        if (kids == null) {
            return 0;
        }
        for (File f : kids) {
            if (f.isDirectory()) {
                total += clearDir(f);
            } else {
                long len = f.length();
                if (f.delete()) {
                    total += len;
                }
            }
        }
        return total;
    }

    /**
     * Open a system settings screen that helps games. Returns true when a
     * screen opened. When Android refuses, the UI shows the path in words.
     */
    static boolean openSetting(Activity a, String name) {
        Intent[] tries;
        if ("battery".equals(name)) {
            tries = new Intent[] {
                new Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS),
                details(a)
            };
        } else if ("display".equals(name)) {
            tries = new Intent[] { new Intent(Settings.ACTION_DISPLAY_SETTINGS), new Intent(Settings.ACTION_SETTINGS) };
        } else if ("dnd".equals(name)) {
            tries = new Intent[] {
                new Intent("android.settings.ZEN_MODE_SETTINGS"),
                new Intent("android.settings.NOTIFICATION_SETTINGS"),
                new Intent(Settings.ACTION_SETTINGS)
            };
        } else if ("developer".equals(name)) {
            tries = new Intent[] {
                new Intent(Settings.ACTION_APPLICATION_DEVELOPMENT_SETTINGS),
                new Intent(Settings.ACTION_SETTINGS)
            };
        } else if ("game".equals(name)) {
            tries = new Intent[] {
                new Intent("android.settings.GAME_DASHBOARD_SETTINGS"),
                new Intent("com.samsung.android.settings.game.gamehome.GameHomeSettingsActivity"),
                new Intent(Settings.ACTION_SETTINGS)
            };
        } else {
            tries = new Intent[] { details(a), new Intent(Settings.ACTION_SETTINGS) };
        }
        for (Intent i : tries) {
            try {
                i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                if (i.resolveActivity(a.getPackageManager()) != null) {
                    a.startActivity(i);
                    return true;
                }
            } catch (Exception e) {
                // try the next one
            }
        }
        return false;
    }

    private static Intent details(Activity a) {
        return new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + a.getPackageName()));
    }

    private static String readText(File f) {
        try (BufferedReader r = new BufferedReader(new FileReader(f))) {
            String line = r.readLine();
            return line == null ? "" : line.trim();
        } catch (Exception e) {
            return "";
        }
    }

    private static long readLong(String path) {
        String s = readText(new File(path));
        try {
            return Long.parseLong(s.trim());
        } catch (Exception e) {
            return Long.MIN_VALUE;
        }
    }
}
