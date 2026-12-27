package com.noraway.app;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Path;
import android.view.View;

import org.json.JSONObject;

/**
 * Draws one crosshair from the same config values as the PC overlay
 * (shape, dot, dotSize, armTop/Bottom/Left/Right, thickness, gap, outline,
 * outlineThickness, color, opacity, outlineOpacity, dotOpacity, rotation,
 * scale). Units match the core rasteriser: the 400-unit box maps to the
 * view size times scale.
 */
class CrosshairView extends View {
    private JSONObject cfg = new JSONObject();
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);

    CrosshairView(Context c) {
        super(c);
        setBackgroundColor(Color.TRANSPARENT);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeCap(Paint.Cap.BUTT);
    }

    void setConfig(String json) {
        try {
            cfg = new JSONObject(json == null ? "{}" : json);
        } catch (Exception e) {
            cfg = new JSONObject();
        }
    }

    private float num(String key, float fallback) {
        return (float) cfg.optDouble(key, fallback);
    }

    private boolean flag(String key, boolean fallback) {
        return cfg.optBoolean(key, fallback);
    }

    private static int parseColor(String hex) {
        try {
            return Color.parseColor(hex);
        } catch (Exception e) {
            return Color.WHITE;
        }
    }

    private static int withAlpha(int color, int alpha) {
        return Color.argb(alpha, Color.red(color), Color.green(color), Color.blue(color));
    }

    /** Outline colour: black on bright crosshairs, white on dark ones. */
    private static int outlineColor(int color) {
        double lum = (0.299 * Color.red(color) + 0.587 * Color.green(color) + 0.114 * Color.blue(color)) / 255.0;
        return lum > 0.55 ? Color.BLACK : Color.WHITE;
    }

    @Override
    protected void onDraw(Canvas canvas) {
        int w = getWidth();
        int h = getHeight();
        if (w <= 0 || h <= 0) {
            return;
        }
        float scale = num("scale", 1f);
        if (scale <= 0f) {
            scale = 1f;
        }
        float unit = (Math.min(w, h) / 400f) * scale;
        String shape = cfg.optString("shape", "plus");
        boolean dot = flag("dot", false);
        float dotSize = num("dotSize", 4f);
        float armTop = num("armTop", 10f);
        float armBottom = num("armBottom", 10f);
        float armLeft = num("armLeft", 10f);
        float armRight = num("armRight", 10f);
        float thickness = Math.max(0.5f, num("thickness", 2f));
        float gap = num("gap", 4f);
        boolean outline = flag("outline", true);
        float outlineT = outline ? Math.max(0f, num("outlineThickness", 1f)) : 0f;
        int color = parseColor(cfg.optString("color", "#ffffff"));
        float opacity = Math.max(0f, Math.min(1f, num("opacity", 1f)));
        float outlineOp = Math.max(0f, Math.min(1f, num("outlineOpacity", 1f)));
        float dotOp = Math.max(0f, Math.min(1f, num("dotOpacity", 1f)));
        int outColor = outlineColor(color);
        float rot = num("rotation", 0f);
        if (shape.equals("x")) {
            rot += 45f;
        }

        canvas.save();
        canvas.translate(w / 2f, h / 2f);
        canvas.rotate(rot);

        for (int pass = 0; pass < 2; pass++) {
            boolean isOutline = pass == 0;
            if (isOutline && outlineT <= 0f) {
                continue;
            }
            float extra = isOutline ? outlineT * 2f : 0f;
            int paintColor = isOutline ? outColor : color;
            float passOpacity = isOutline ? opacity * outlineOp : opacity;
            float dotOpacity = isOutline ? passOpacity : opacity * dotOp;
            int alpha = Math.round(passOpacity * 255f);
            int dotAlpha = Math.round(dotOpacity * 255f);
            paint.setColor(withAlpha(paintColor, alpha));
            paint.setStrokeWidth((thickness + extra) * unit);
            paint.setStrokeCap(Paint.Cap.BUTT);
            paint.setStrokeJoin(Paint.Join.MITER);
            drawShape(canvas, shape, dot, dotSize, armTop, armBottom, armLeft, armRight, gap, unit, extra, paintColor, dotAlpha);
        }
        canvas.restore();
    }

    private void drawDot(Canvas canvas, float radiusPx, int color, int alpha) {
        Paint.Style before = paint.getStyle();
        int beforeColor = paint.getColor();
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(withAlpha(color, alpha));
        canvas.drawCircle(0f, 0f, radiusPx, paint);
        paint.setColor(beforeColor);
        paint.setStyle(before);
    }

    private void polyline(Canvas canvas, float[][] pts, float unit) {
        Path p = new Path();
        p.moveTo(pts[0][0] * unit, pts[0][1] * unit);
        for (int i = 1; i < pts.length; i++) {
            p.lineTo(pts[i][0] * unit, pts[i][1] * unit);
        }
        canvas.drawPath(p, paint);
    }

    private void drawShape(Canvas canvas, String shape, boolean dot, float dotSize, float armTop,
                           float armBottom, float armLeft, float armRight, float gap, float unit,
                           float extra, int paintColor, int dotAlpha) {
        float at = Math.max(0f, armTop);
        float ab = Math.max(0f, armBottom);
        float al = Math.max(0f, armLeft);
        float ar = Math.max(0f, armRight);
        float r = (al + ar) / 2f;
        float dotR = Math.max(0.5f, dotSize / 2f + extra / 2f) * unit;
        float grow = extra / 2f;
        float gp = gap;

        if (shape.equals("dot")) {
            drawDot(canvas, dotR, paintColor, dotAlpha);
            return;
        }
        if (shape.equals("circle")) {
            canvas.drawCircle(0f, 0f, (r + grow) * unit, paint);
            return;
        }
        if (shape.equals("circle-dot")) {
            canvas.drawCircle(0f, 0f, (r + grow) * unit, paint);
            drawDot(canvas, dotR, paintColor, dotAlpha);
            return;
        }
        if (shape.equals("plus") || shape.equals("cross") || shape.equals("x")) {
            if (at > 0f) {
                canvas.drawLine(0f, -gp * unit, 0f, -(gp + at) * unit, paint);
            }
            if (ab > 0f) {
                canvas.drawLine(0f, gp * unit, 0f, (gp + ab) * unit, paint);
            }
            if (al > 0f) {
                canvas.drawLine(-gp * unit, 0f, -(gp + al) * unit, 0f, paint);
            }
            if (ar > 0f) {
                canvas.drawLine(gp * unit, 0f, (gp + ar) * unit, 0f, paint);
            }
        } else if (shape.equals("t")) {
            if (at > 0f) {
                canvas.drawLine(0f, -gp * unit, 0f, -(gp + at) * unit, paint);
            }
            if (al > 0f) {
                canvas.drawLine(-gp * unit, 0f, -(gp + al) * unit, 0f, paint);
            }
            if (ar > 0f) {
                canvas.drawLine(gp * unit, 0f, (gp + ar) * unit, 0f, paint);
            }
        } else if (shape.equals("chevron")) {
            polyline(canvas, new float[][] {
                { -(gp + al), gp + ab },
                { 0f, -(gp + at) },
                { gp + ar, gp + ab }
            }, unit);
        } else if (shape.equals("brackets")) {
            float s = r + gp;
            polyline(canvas, new float[][] { { -s, -s + at }, { -s, -s }, { -s + al, -s } }, unit);
            polyline(canvas, new float[][] { { s - ar, -s }, { s, -s }, { s, -s + at } }, unit);
            polyline(canvas, new float[][] { { -s, s - ab }, { -s, s }, { -s + al, s } }, unit);
            polyline(canvas, new float[][] { { s - ar, s }, { s, s }, { s, s - ab } }, unit);
        } else if (shape.equals("triangle")) {
            polyline(canvas, new float[][] {
                { 0f, -(gp + at) },
                { -(gp + al), gp + ab },
                { gp + ar, gp + ab },
                { 0f, -(gp + at) }
            }, unit);
        }
        if (dot) {
            drawDot(canvas, dotR, paintColor, dotAlpha);
        }
    }
}
