/* Noraway for Android - crosshair drawing and NAW1- / NAWT1- share codes.
 * Loaded before app.js; app.js runs the function in its own scope so these
 * helpers share its state, themes and crosshair presets.
 */
window.NORAWAY_DRAW_SRC = function () {
    function parseHex(hex) {
      var m = /^#([0-9a-f]{6})$/i.exec(hex || '');
      if (!m) return [255, 255, 255];
      var n = parseInt(m[1], 16);
      return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
    }

    function outlineHex(hex) {
      var c = parseHex(hex);
      var lum = (0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]) / 255;
      return lum > 0.55 ? '#000000' : '#ffffff';
    }

    function rgba(hex, alpha) {
      var c = parseHex(hex);
      return 'rgba(' + c[0] + ',' + c[1] + ',' + c[2] + ',' + alpha + ')';
    }

    function activeCrosshair() {
      var c = state.crosshair;
      if (c.selectedId === 'custom') return c.custom;
      var list = DATA.crosshairPresets || [];
      for (var i = 0; i < list.length; i++) {
        if (list[i].id === c.selectedId) return list[i].config;
      }
      return c.custom;
    }

    function activePresetName() {
      var id = state.crosshair.selectedId;
      if (id === 'custom') return 'Custom crosshair';
      var list = DATA.crosshairPresets || [];
      for (var i = 0; i < list.length; i++) {
        if (list[i].id === id) return list[i].name;
      }
      return 'Custom crosshair';
    }

    function shapeLabel(id) {
      for (var i = 0; i < SHAPES.length; i++) {
        if (SHAPES[i][0] === id) return SHAPES[i][1];
      }
      return 'Custom';
    }

    // ---------- crosshair share code (same format as the PC build) ----------
    // NAW1- + base64url(JSON of one crosshair config, camelCase keys). No server.
    var SHARE_PREFIX = 'NAW1-';
    var SHARE_SHAPES = ['dot', 'plus', 'cross', 't', 'circle', 'circle-dot', 'chevron', 'brackets', 'triangle', 'x'];
    var SHARE_NUMS = {
      dotSize: [1, 20, 4], armTop: [0, 60, 10], armBottom: [0, 60, 10], armLeft: [0, 60, 10], armRight: [0, 60, 10],
      thickness: [1, 12, 2], gap: [0, 40, 4], outlineThickness: [0.5, 6, 1], opacity: [0, 1, 1],
      outlineOpacity: [0, 1, 1], dotOpacity: [0, 1, 1], rotation: [0, 360, 0], scale: [0.5, 3, 1]
    };

    function clampNum(v, lo, hi, fallback) {
      var n = Number(v);
      if (!isFinite(n)) return fallback;
      return Math.max(lo, Math.min(hi, n));
    }

    function b64urlEncode(text) {
      var bytes = unescape(encodeURIComponent(text));
      var bin = '';
      for (var i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes.charCodeAt(i) & 255);
      return btoa(bin).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
    }

    function b64urlDecode(text) {
      var t = String(text || '').replace(/-/g, '+').replace(/_/g, '/');
      while (t.length % 4) t += '=';
      var bin = atob(t);
      var out = '';
      for (var i = 0; i < bin.length; i++) out += '%' + ('00' + bin.charCodeAt(i).toString(16)).slice(-2);
      return decodeURIComponent(out);
    }

    function shareCodeFromConfig(cfg) {
      var c = cfg || {};
      var o = { shape: SHARE_SHAPES.indexOf(c.shape) >= 0 ? c.shape : 'plus', dot: !!c.dot };
      for (var k in SHARE_NUMS) {
        if (!Object.prototype.hasOwnProperty.call(SHARE_NUMS, k)) continue;
        var lim = SHARE_NUMS[k];
        o[k] = clampNum(c[k], lim[0], lim[1], lim[2]);
      }
      o.outline = !!c.outline;
      o.color = normHex(c.color) || '#39ff88';
      return SHARE_PREFIX + b64urlEncode(JSON.stringify(o));
    }

    function configFromShareCode(text) {
      var raw = String(text == null ? '' : text).trim();
      if (!raw) throw new Error('Type or paste a crosshair share code first.');
      if (raw.length > 600) throw new Error('That text is too long to be a crosshair share code.');
      var up = raw.toUpperCase();
      if (up.indexOf(THEME_SHARE_PREFIX) === 0) throw new Error('That is a theme share code, not a crosshair code. Paste it in the Theme share box.');
      if (up.indexOf(SHARE_PREFIX) !== 0) throw new Error('That is not a Noraway share code. It must start with NAW1-.');
      var body = raw.slice(SHARE_PREFIX.length).replace(/\s+/g, '');
      if (!body) throw new Error('The share code is empty.');
      var json;
      try { json = JSON.parse(b64urlDecode(body)); } catch (e) { throw new Error('This share code is damaged. Copy it again.'); }
      if (!json || typeof json !== 'object' || Array.isArray(json)) throw new Error('This share code is damaged. Copy it again.');
      if (SHARE_SHAPES.indexOf(json.shape) < 0) throw new Error('The share code has an unknown crosshair shape.');
      var color = normHex(json.color);
      if (!color) throw new Error('The share code has a bad colour.');
      var out = { shape: json.shape, dot: !!json.dot };
      for (var k in SHARE_NUMS) {
        if (!Object.prototype.hasOwnProperty.call(SHARE_NUMS, k)) continue;
        var lim = SHARE_NUMS[k];
        out[k] = clampNum(json[k], lim[0], lim[1], lim[2]);
      }
      out.outline = !!json.outline;
      out.color = color;
      return out;
    }

    // ---------- theme share code (same format as the PC build) ----------
    // NAWT1- + base64url(JSON of one theme state, camelCase keys). No server.
    var THEME_SHARE_PREFIX = 'NAWT1-';
    var THEME_COLOR_KEYS = ['bg', 'card', 'accent', 'accent2', 'text', 'border'];

    function knownThemeStyle(id) {
      if (id === 'custom') return true;
      for (var i = 0; i < THEMES.length; i++) {
        if (THEMES[i].id === id) return true;
      }
      return false;
    }

    function themeShareCodeFromState(theme) {
      var t = theme || {};
      var src = (t.custom && typeof t.custom === 'object') ? t.custom : {};
      var custom = {};
      for (var i = 0; i < THEME_COLOR_KEYS.length; i++) {
        var k = THEME_COLOR_KEYS[i];
        custom[k] = normHex(src[k]) || normHex(CUSTOM_DEFAULTS[k]) || '#000000';
      }
      var style = String(t.style || 'dark');
      if (!knownThemeStyle(style)) style = 'dark';
      var o = { style: style, custom: custom, animations: t.animations !== false, seeThrough: clampSeeThrough(t.seeThrough) };
      return THEME_SHARE_PREFIX + b64urlEncode(JSON.stringify(o));
    }

    function themeFromShareCode(text) {
      var raw = String(text == null ? '' : text).trim();
      if (!raw) throw new Error('Type or paste a theme share code first.');
      if (raw.length > 600) throw new Error('That text is too long to be a theme share code.');
      var up = raw.toUpperCase();
      if (up.indexOf(SHARE_PREFIX) === 0) throw new Error('That is a crosshair share code, not a theme code. Paste it in the Crosshair share code box.');
      if (up.indexOf(THEME_SHARE_PREFIX) !== 0) throw new Error('That is not a Noraway theme code. It must start with NAWT1-.');
      var body = raw.slice(THEME_SHARE_PREFIX.length).replace(/\s+/g, '');
      if (!body) throw new Error('The theme code is damaged. Copy the whole code again.');
      var decoded;
      try { decoded = b64urlDecode(body); } catch (e) { throw new Error('The theme code is damaged. Copy the whole code again.'); }
      var json;
      try { json = JSON.parse(decoded); } catch (e) { throw new Error('The theme code does not hold a valid theme. Copy the whole code again.'); }
      if (!json || typeof json !== 'object' || Array.isArray(json)) throw new Error('The theme code does not hold a valid theme. Copy the whole code again.');
      var style = String(json.style || '');
      if (!knownThemeStyle(style)) throw new Error('The theme code has an unknown colour style.');
      var src = (json.custom && typeof json.custom === 'object') ? json.custom : {};
      var custom = {};
      for (var i = 0; i < THEME_COLOR_KEYS.length; i++) {
        var k = THEME_COLOR_KEYS[i];
        custom[k] = normHex(src[k]) || normHex(CUSTOM_DEFAULTS[k]) || '#000000';
      }
      return { style: style, custom: custom, animations: json.animations !== false, seeThrough: clampSeeThrough(json.seeThrough) };
    }

    function drawCrosshair(canvas, cfg) {
      var ctx = canvas.getContext('2d');
      var w = canvas.width, h = canvas.height;
      ctx.clearRect(0, 0, w, h);
      if (!cfg) return;
      var scale = Number(cfg.scale) || 1;
      var unit = (Math.min(w, h) / 400) * scale;
      var shape = cfg.shape || 'plus';
      var dot = !!cfg.dot;
      var dotSize = Number(cfg.dotSize) || 4;
      var armTop = Math.max(0, Number(cfg.armTop) || 0);
      var armBottom = Math.max(0, Number(cfg.armBottom) || 0);
      var armLeft = Math.max(0, Number(cfg.armLeft) || 0);
      var armRight = Math.max(0, Number(cfg.armRight) || 0);
      var thickness = Math.max(0.5, Number(cfg.thickness) || 2);
      var gap = Number(cfg.gap) || 0;
      var outline = !!cfg.outline;
      var outlineT = outline ? Math.max(0, Number(cfg.outlineThickness) || 0) : 0;
      var color = cfg.color || '#ffffff';
      var opacity = Math.max(0, Math.min(1, Number(cfg.opacity) == null ? 1 : Number(cfg.opacity)));
      var outlineOp = Math.max(0, Math.min(1, Number(cfg.outlineOpacity) == null ? 1 : Number(cfg.outlineOpacity)));
      var dotOp = Math.max(0, Math.min(1, Number(cfg.dotOpacity) == null ? 1 : Number(cfg.dotOpacity)));
      var rot = (Number(cfg.rotation) || 0) + (shape === 'x' ? 45 : 0);

      ctx.save();
      ctx.translate(w / 2, h / 2);
      ctx.rotate(rot * Math.PI / 180);

      for (var pass = 0; pass < 2; pass++) {
        var isOutline = pass === 0;
        if (isOutline && outlineT <= 0) continue;
        var extra = isOutline ? outlineT * 2 : 0;
        var col = isOutline ? outlineHex(color) : color;
        var passAlpha = isOutline ? opacity * outlineOp : opacity;
        var dotAlpha = isOutline ? passAlpha : opacity * dotOp;
        ctx.strokeStyle = rgba(col, passAlpha);
        ctx.fillStyle = rgba(col, passAlpha);
        ctx.lineWidth = (thickness + extra) * unit;
        ctx.lineCap = 'butt';
        ctx.lineJoin = 'miter';
        drawShape(ctx, shape, dot, dotSize, armTop, armBottom, armLeft, armRight, gap, unit, extra, passAlpha, dotAlpha);
      }
      ctx.restore();
    }

    function polyline(ctx, pts, unit) {
      ctx.beginPath();
      ctx.moveTo(pts[0][0] * unit, pts[0][1] * unit);
      for (var i = 1; i < pts.length; i++) ctx.lineTo(pts[i][0] * unit, pts[i][1] * unit);
      ctx.stroke();
    }

    function dotR(ctx, rPx, alpha, hex) {
      ctx.save();
      ctx.fillStyle = rgba(hex, alpha);
      ctx.beginPath();
      ctx.arc(0, 0, rPx, 0, Math.PI * 2);
      ctx.fill();
      ctx.restore();
    }

    function drawShape(ctx, shape, dot, dotSize, armTop, armBottom, armLeft, armRight, gap, unit, extra, opacity, dotAlpha) {
      var col = ctx.strokeStyle;
      var m = /rgba?\(([^)]+)\)/.exec(col);
      var alpha = 1, hex = '#ffffff';
      if (m) {
        var parts = m[1].split(',');
        alpha = Number(parts[3] == null ? 1 : parts[3]);
        hex = '#' + [Number(parts[0]), Number(parts[1]), Number(parts[2])].map(function (v) {
          return ('0' + Math.round(v).toString(16)).slice(-2);
        }).join('');
      }
      var grow = extra / 2;
      var r = (armLeft + armRight) / 2;
      var dotRadius = Math.max(0.5, dotSize / 2 + grow) * unit;
      var g = gap;
      var dotUse = dotAlpha == null ? alpha : dotAlpha;

      if (shape === 'dot') { dotR(ctx, dotRadius, dotUse, hex); return; }
      if (shape === 'circle') { ctx.beginPath(); ctx.arc(0, 0, (r + grow) * unit, 0, Math.PI * 2); ctx.stroke(); return; }
      if (shape === 'circle-dot') {
        ctx.beginPath(); ctx.arc(0, 0, (r + grow) * unit, 0, Math.PI * 2); ctx.stroke();
        dotR(ctx, dotRadius, dotUse, hex);
        return;
      }
      var top = shape === 'plus' || shape === 'cross' || shape === 'x' || shape === 't';
      var bottom = shape === 'plus' || shape === 'cross' || shape === 'x';
      if (top || bottom) {
        if (top && armTop > 0) { ctx.beginPath(); ctx.moveTo(0, -g * unit); ctx.lineTo(0, -(g + armTop) * unit); ctx.stroke(); }
        if (bottom && armBottom > 0) { ctx.beginPath(); ctx.moveTo(0, g * unit); ctx.lineTo(0, (g + armBottom) * unit); ctx.stroke(); }
        if (armLeft > 0) { ctx.beginPath(); ctx.moveTo(-g * unit, 0); ctx.lineTo(-(g + armLeft) * unit, 0); ctx.stroke(); }
        if (armRight > 0) { ctx.beginPath(); ctx.moveTo(g * unit, 0); ctx.lineTo((g + armRight) * unit, 0); ctx.stroke(); }
      } else if (shape === 'chevron') {
        polyline(ctx, [[-(g + armLeft), g + armBottom], [0, -(g + armTop)], [g + armRight, g + armBottom]], unit);
      } else if (shape === 'brackets') {
        var s = r + g;
        polyline(ctx, [[-s, -s + armTop], [-s, -s], [-s + armLeft, -s]], unit);
        polyline(ctx, [[s - armRight, -s], [s, -s], [s, -s + armTop]], unit);
        polyline(ctx, [[-s, s - armBottom], [-s, s], [-s + armLeft, s]], unit);
        polyline(ctx, [[s - armRight, s], [s, s], [s, s - armBottom]], unit);
      } else if (shape === 'triangle') {
        polyline(ctx, [[0, -(g + armTop)], [-(g + armLeft), g + armBottom], [g + armRight, g + armBottom], [0, -(g + armTop)]], unit);
      }
      if (dot) dotR(ctx, dotRadius, dotUse, hex);
    }

  return {
    activeCrosshair: activeCrosshair,
    activePresetName: activePresetName,
    shapeLabel: shapeLabel,
    shareCodeFromConfig: shareCodeFromConfig,
    configFromShareCode: configFromShareCode,
    themeShareCodeFromState: themeShareCodeFromState,
    themeFromShareCode: themeFromShareCode,
    drawCrosshair: drawCrosshair
  };
};
