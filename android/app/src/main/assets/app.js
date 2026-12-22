/* Noraway for Android - phone UI.
 * Uses the same preset and crosshair data as the PC build (window.NORAWAY_DATA,
 * made by the Rust core) and saves settings on the phone.
 * A normal Android app cannot send keys or mouse clicks to other apps, so the
 * macro tab is read-only and says so clearly.
 */
(function () {
  'use strict';

  var DATA = window.NORAWAY_DATA || { state: {}, crosshairPresets: [] };
  var SHAPES = [
    ['dot', 'Dot'], ['plus', 'Plus'], ['cross', 'Cross'], ['t', 'T'],
    ['circle', 'Circle'], ['circle-dot', 'Circle + dot'], ['chevron', 'Chevron'],
    ['brackets', 'Brackets'], ['triangle', 'Triangle'], ['x', 'X']
  ];
  var PREVIEW_MODES = [['game', 'Game scene'], ['dark', 'Dark'], ['bright', 'Bright']];

  // UI colour styles: the same 15 built-in styles as the PC build, plus Custom.
  // The list comes from the Rust core (data.js); the fallback keeps the page usable alone.
  var THEME_FALLBACK = {
    all: [
      { id: 'dark', name: 'Noraway dark', colors: { bg: '#0d0d0f', card: '#17181b', accent: '#f1f2f4', accent2: '#8a8f9c', text: '#f4f4f6', muted: '#9c9da5', border: '#2a2b30', glow: '#f1f2f4' } }
    ],
    customDefaults: { bg: '#0d0d0f', card: '#17181b', accent: '#f1f2f4', accent2: '#8a8f9c', text: '#f4f4f6', border: '#2a2b30' }
  };
  var THEMES = (DATA.themes && DATA.themes.all && DATA.themes.all.length) ? DATA.themes.all : THEME_FALLBACK.all;
  var CUSTOM_DEFAULTS = (DATA.themes && DATA.themes.customDefaults) || THEME_FALLBACK.customDefaults;
  var CUSTOM_KEYS = [['bg', 'Background'], ['card', 'Card'], ['accent', 'Accent'], ['accent2', 'Accent 2'], ['text', 'Text'], ['border', 'Border']];

  var view = document.getElementById('view');
  var tabsEl = document.getElementById('tabs');
  var tab = 'crosshair';
  var overlayAllowed = false;
  var previewMode = 'game';
  var inBackground = false;
  var overlayRateMs = 250;
  var overlayTimer = null;
  var lastOverlayPush = 0;
  var heavyPaused = false;
  var boost = { active: false, auto: false, before: null, after: null, cacheFreed: 0, startedAt: 0, rateBefore: 250 };

  function nativeBridge() {
    return (typeof window.Noraway !== 'undefined' && window.Noraway) ? window.Noraway : null;
  }

  // ---------- state ----------

  function defaultState() {
    var def = JSON.parse(JSON.stringify(DATA.state || {}));
    def.crosshair = def.crosshair || { enabled: false, selectedId: 'custom', custom: {}, preview: 'game' };
    def.crosshair.custom = def.crosshair.custom || {};
    def.presets = def.presets || [];
    def.sequences = def.sequences || [];
    return def;
  }

  function loadState() {
    var def = defaultState();
    var raw = '';
    try {
      var n = nativeBridge();
      if (n) raw = n.loadState() || '';
      else raw = localStorage.getItem('noraway-state') || '';
    } catch (e) { raw = ''; }
    var saved = null;
    try { saved = raw ? JSON.parse(raw) : null; } catch (e) { saved = null; }
    if (saved) {
      if (saved.presets && saved.sequences) {
        def.presets = saved.presets;
        def.sequences = saved.sequences;
      }
      if (saved.crosshair) {
        if (saved.crosshair.selectedId) def.crosshair.selectedId = saved.crosshair.selectedId;
        if (saved.crosshair.custom) def.crosshair.custom = Object.assign(def.crosshair.custom, saved.crosshair.custom);
        if (saved.crosshair.preview) def.crosshair.preview = saved.crosshair.preview;
        def.crosshair.enabled = !!saved.crosshair.enabled;
      }
      if (typeof saved.profile === 'string' && saved.profile.trim()) def.profile = saved.profile;
      if (saved.phone)     def.phone = Object.assign({ uiScale: 1.0, gamingWatch: false }, saved.phone);
      if (saved.theme && typeof saved.theme === 'object') {
        def.theme = {
          style: typeof saved.theme.style === 'string' ? saved.theme.style : 'dark',
          custom: Object.assign({}, CUSTOM_DEFAULTS, saved.theme.custom || {}),
          animations: saved.theme.animations !== false
        };
      }
    }
    def.profile = def.profile || 'Player';
    def.phone = Object.assign({ uiScale: 1.0, gamingWatch: false }, def.phone || {});
    def.theme = Object.assign({ style: 'dark', custom: Object.assign({}, CUSTOM_DEFAULTS), animations: true }, def.theme || {});
    def.theme.custom = Object.assign({}, CUSTOM_DEFAULTS, def.theme.custom || {});
    if (def.theme.animations !== false) def.theme.animations = true;
    return def;
  }

  var state = loadState();
  previewMode = ['game', 'dark', 'bright'].indexOf(state.crosshair.preview) >= 0 ? state.crosshair.preview : 'game';

  var saveTimer = null;
  function save() {
    clearTimeout(saveTimer);
    saveTimer = setTimeout(function () {
      try {
        var n = nativeBridge();
        if (n) n.saveState(JSON.stringify(state));
        else localStorage.setItem('noraway-state', JSON.stringify(state));
      } catch (e) { /* ignore */ }
    }, 100);
  }

  function applyScale() {
    var s = Number(state.phone.uiScale) || 1;
    s = Math.max(0.85, Math.min(1.3, s));
    try { document.body.style.zoom = String(s); } catch (e) { /* ignore */ }
  }

  // ---------- UI colour style ----------

  function normHex(v) {
    var t = String(v == null ? '' : v).trim().replace(/^#/, '');
    if (/^[0-9a-f]{3}$/i.test(t)) t = t.replace(/(.)/g, '$1$1');
    return /^[0-9a-f]{6}$/i.test(t) ? ('#' + t.toLowerCase()) : '';
  }

  function hexRgb(hex) {
    var n = parseInt(normHex(hex).slice(1) || '000000', 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  }

  function mixHex(a, b, t) {
    var x = hexRgb(a), y = hexRgb(b), out = '#';
    for (var i = 0; i < 3; i++) {
      var v = Math.round(x[i] + (y[i] - x[i]) * t);
      out += ('0' + Math.max(0, Math.min(255, v)).toString(16)).slice(-2);
    }
    return out;
  }

  function inkFor(hex) {
    var c = hexRgb(hex);
    var lum = (0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]) / 255;
    return lum > 0.55 ? '#0d0d0f' : '#ffffff';
  }

  function rgbaHex(hex, a) {
    var c = hexRgb(hex);
    return 'rgba(' + c[0] + ',' + c[1] + ',' + c[2] + ',' + a + ')';
  }

  function customColors() {
    var c = state.theme.custom || {};
    var o = {};
    for (var i = 0; i < CUSTOM_KEYS.length; i++) {
      var k = CUSTOM_KEYS[i][0];
      o[k] = normHex(c[k]) || normHex(CUSTOM_DEFAULTS[k]) || '#000000';
    }
    return o;
  }

  function themeColors() {
    var style = state.theme.style || 'dark';
    if (style === 'custom') {
      var c = customColors();
      return {
        bg: c.bg, card: c.card, accent: c.accent, accent2: c.accent2, text: c.text,
        muted: mixHex(c.text, c.bg, 0.45), border: c.border, glow: c.accent
      };
    }
    for (var i = 0; i < THEMES.length; i++) {
      if (THEMES[i].id === style) return THEMES[i].colors;
    }
    return THEMES[0].colors;
  }

  function reducedMotion() {
    try { return !!(window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches); } catch (e) { return false; }
  }

  function animationsOn() {
    return state.theme.animations !== false && !reducedMotion();
  }

  function applyTheme() {
    var c = themeColors();
    var root = document.documentElement;
    var muted = normHex(c.muted) || mixHex(c.text, c.bg, 0.45);
    var ink = inkFor(c.accent);
    var glow = normHex(c.glow) || c.accent;
    var vars = {
      '--bg': c.bg,
      '--card': c.card,
      '--card2': mixHex(c.card, c.text, 0.06),
      '--inset': mixHex(c.bg, c.card, 0.5),
      '--border': c.border,
      '--border-soft': mixHex(c.border, c.bg, 0.45),
      '--text': c.text,
      '--muted': muted,
      '--dim': mixHex(muted, c.bg, 0.42),
      '--accent': c.accent,
      '--accent2': c.accent2,
      '--ink': ink,
      '--glow': glow,
      '--hover': mixHex(c.card, c.text, 0.09),
      '--chip': mixHex(c.card, c.text, 0.05),
      '--topbar': mixHex(c.bg, c.card, 0.4),
      '--tabbar': rgbaHex(c.bg, 0.96),
      // live preview block in Settings
      '--theme-bg': c.bg,
      '--theme-card': c.card,
      '--theme-accent': c.accent,
      '--theme-accent2': c.accent2,
      '--theme-text': c.text,
      '--theme-muted': muted,
      '--theme-border': c.border,
      '--theme-glow': glow,
      '--theme-ink': ink
    };
    for (var k in vars) root.style.setProperty(k, vars[k]);
    var meta = document.querySelector('meta[name="theme-color"]');
    if (meta) meta.setAttribute('content', c.bg);
    document.body.classList.toggle('no-anim', !animationsOn());
  }

  // ---------- small helpers ----------

  function esc(v) {
    return String(v == null ? '' : v)
      .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;').replace(/'/g, '&#39;');
  }

  function fmt(v, digits) {
    var n = Number(v);
    if (!isFinite(n)) n = 0;
    return n.toFixed(digits == null ? 0 : digits);
  }

  function toast(msg) {
    var t = document.getElementById('toast');
    if (!t) {
      t = document.createElement('div');
      t.id = 'toast';
      document.body.appendChild(t);
    }
    t.textContent = msg;
    t.classList.remove('show');
    void t.offsetWidth;
    t.classList.add('show');
    clearTimeout(t._hide);
    t._hide = setTimeout(function () { t.classList.remove('show'); }, 2600);
  }

  // ---------- crosshair drawing (same shapes as the Rust core) ----------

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
    var rot = (Number(cfg.rotation) || 0) + (shape === 'x' ? 45 : 0);

    ctx.save();
    ctx.translate(w / 2, h / 2);
    ctx.rotate(rot * Math.PI / 180);

    for (var pass = 0; pass < 2; pass++) {
      var isOutline = pass === 0;
      if (isOutline && outlineT <= 0) continue;
      var extra = isOutline ? outlineT * 2 : 0;
      var col = isOutline ? outlineHex(color) : color;
      ctx.strokeStyle = rgba(col, opacity);
      ctx.fillStyle = rgba(col, opacity);
      ctx.lineWidth = (thickness + extra) * unit;
      ctx.lineCap = 'butt';
      ctx.lineJoin = 'miter';
      drawShape(ctx, shape, dot, dotSize, armTop, armBottom, armLeft, armRight, gap, unit, extra, opacity);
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

  function drawShape(ctx, shape, dot, dotSize, armTop, armBottom, armLeft, armRight, gap, unit, extra, opacity) {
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

    if (shape === 'dot') { dotR(ctx, dotRadius, alpha, hex); return; }
    if (shape === 'circle') { ctx.beginPath(); ctx.arc(0, 0, (r + grow) * unit, 0, Math.PI * 2); ctx.stroke(); return; }
    if (shape === 'circle-dot') {
      ctx.beginPath(); ctx.arc(0, 0, (r + grow) * unit, 0, Math.PI * 2); ctx.stroke();
      dotR(ctx, dotRadius, alpha, hex);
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
    if (dot) dotR(ctx, dotRadius, alpha, hex);
  }

  // ---------- overlay ----------

  function refreshOverlayAllowed() {
    var n = nativeBridge();
    try { overlayAllowed = !!(n && n.overlayAllowed()); } catch (e) { overlayAllowed = false; }
  }

  function pushOverlay() {
    var n = nativeBridge();
    lastOverlayPush = Date.now();
    if (!n) return;
    try {
      if (state.crosshair.enabled && overlayAllowed) {
        n.setOverlay(true, JSON.stringify(activeCrosshair()));
      } else {
        n.setOverlay(false, '{}');
      }
    } catch (e) { /* ignore */ }
  }

  // During a boost the overlay update rate is lowered (one push per overlayRateMs).
  function syncOverlay() {
    if (!boost.active) {
      pushOverlay();
      return;
    }
    var wait = overlayRateMs - (Date.now() - lastOverlayPush);
    if (wait <= 0) {
      pushOverlay();
      return;
    }
    if (overlayTimer) return;
    overlayTimer = setTimeout(function () {
      overlayTimer = null;
      if (boost.active) pushOverlay();
    }, wait);
  }

  // ---------- tabs ----------

  tabsEl.addEventListener('click', function (ev) {
    var b = ev.target.closest ? ev.target.closest('button[data-tab]') : null;
    if (!b) return;
    tab = b.getAttribute('data-tab');
    var all = tabsEl.querySelectorAll('button[data-tab]');
    for (var i = 0; i < all.length; i++) {
      all[i].className = all[i].getAttribute('data-tab') === tab ? 'active' : '';
    }
    window.scrollTo(0, 0);
    render();
    playTabIn();
  });

  // Fade and slide the new page in after a tab switch.
  function playTabIn() {
    view.classList.remove('tab-in');
    void view.offsetWidth;
    view.classList.add('tab-in');
  }

  function render() {
    if (tab === 'crosshair') renderCrosshair();
    else if (tab === 'macros') renderMacros();
    else if (tab === 'optimizer') renderOptimizer();
    else if (tab === 'tester') renderTester();
    else if (tab === 'settings') renderSettings();
    else renderCredits();
  }

  window.onNativeResume = function () {
    inBackground = false;
    refreshOverlayAllowed();
    optimizerTick();
    if (tab === 'crosshair') renderCrosshair();
    else if (tab === 'optimizer') renderOptimizer();
  };

  window.onNativePause = function () {
    inBackground = true;
    optimizerTick();
  };

  // ---------- Crosshair tab ----------

  var editorBound = false;

  function renderCrosshair() {
    refreshOverlayAllowed();
    var cfg = activeCrosshair();
    var c = state.crosshair;
    var mode = previewMode;
    var shapes = SHAPES.map(function (s) {
      return '<option value="' + s[0] + '"' + (cfg.shape === s[0] ? ' selected' : '') + '>' + esc(s[1]) + '</option>';
    }).join('');
    var colors = [];
    (DATA.crosshairPresets || []).forEach(function (p) {
      var col = p.config && p.config.color;
      if (col && colors.indexOf(col) < 0) colors.push(col);
    });
    var swatches = colors.map(function (col) {
      return '<button class="swatch' + (cfg.color && cfg.color.toLowerCase() === col.toLowerCase() ? ' on' : '') +
        '" data-color="' + esc(col) + '" style="background:' + esc(col) + '" title="' + esc(col) + '"></button>';
    }).join('');

    function slider(key, label, min, max, step) {
      var v = Number(cfg[key]) || 0;
      if (key === 'opacity' && cfg[key] == null) v = 1;
      if (key === 'scale' && cfg[key] == null) v = 1;
      return '<div class="slider-row"><div class="lab"><span>' + esc(label) + '</span><b id="val-' + key + '">' + fmt(v, step < 1 ? 2 : 0) + '</b></div>' +
        '<input type="range" data-k="' + key + '" min="' + min + '" max="' + max + '" step="' + step + '" value="' + v + '"></div>';
    }

    var overlayBlock;
    if (!nativeBridge()) {
      overlayBlock = '<div class="note">The overlay runs in the Noraway Android app. Open this page in the app to show the crosshair over other apps.</div>';
    } else if (!overlayAllowed) {
      overlayBlock =
        '<div class="note warn">Noraway needs the "Display over other apps" permission to show the crosshair above a game. Android asks you to turn it on by hand in system settings. Noraway does not ask for any other risky permission.</div>' +
        '<button class="btn primary" id="btnAllow">Allow “Display over other apps”</button>';
    } else {
      overlayBlock =
        '<div class="check"><div class="t"><b>Show crosshair over other apps</b>' +
        '<span>A small transparent, touch-through crosshair in the centre of the screen.</span></div>' +
        '<button class="switch' + (c.enabled ? ' on' : '') + '" id="overlaySwitch" aria-label="Show crosshair over other apps"></button></div>' +
        '<div class="row between"><span class="badge ' + (c.enabled ? 'good pulse' : '') + '">' + (c.enabled ? 'Overlay ON' : 'Overlay OFF') + '</span>' +
        '<span class="small">' + esc(shapeLabel(cfg.shape)) + ' · ' + esc(String(cfg.color || '').toUpperCase()) + ' · ' + Math.round((Number(cfg.opacity) || 1) * 100) + '%</span></div>';
    }

    var presetTiles = '<button class="preset-tile' + (c.selectedId === 'custom' ? ' on' : '') + '" data-id="custom">' +
      '<canvas width="56" height="56" data-tile="custom"></canvas><span class="nm">Custom crosshair</span></button>';
    (DATA.crosshairPresets || []).forEach(function (p) {
      presetTiles += '<button class="preset-tile' + (c.selectedId === p.id ? ' on' : '') + '" data-id="' + esc(p.id) + '">' +
        '<canvas width="56" height="56" data-tile="' + esc(p.id) + '"></canvas>' +
        '<span class="nm">' + esc(p.name) + '</span></button>';
    });

    view.innerHTML =
      '<div class="card">' +
        '<div class="card-h"><h2>Crosshair</h2><span class="badge">' + esc(shapeLabel(cfg.shape)) + '</span></div>' +
        '<div class="seg" id="previewSeg">' + PREVIEW_MODES.map(function (m) {
          return '<button data-mode="' + m[0] + '" class="' + (mode === m[0] ? 'on' : '') + '">' + esc(m[1]) + '</button>';
        }).join('') + '</div>' +
        '<div class="preview-wrap ' + esc(mode) + '"><canvas id="previewCanvas" width="480" height="480" style="width:230px;height:230px"></canvas></div>' +
        '<p>Live preview of ' + esc(activePresetName()) + '. Pick a preset or change any value and the preview updates at once. The outline flips to the opposite tone so it stays visible on dark and bright areas.</p>' +
      '</div>' +
      '<div class="card">' +
        '<div class="card-h"><h2>Overlay over other apps</h2><span class="badge ' + (overlayAllowed ? 'good' : 'warn') + '">' + (overlayAllowed ? 'Permission on' : 'Permission needed') + '</span></div>' +
        overlayBlock +
        '<div class="note warn">Ban risk: a crosshair overlay can break the rules of competitive games and can lead to a ban. No app can promise that an overlay is undetectable. Noraway only draws a picture in its own transparent system window above the screen. Use it at your own risk.</div>' +
      '</div>' +
      '<div class="card">' +
        '<div class="card-h"><h2>Presets</h2><span class="badge">' + (DATA.crosshairPresets || []).length + ' presets</span></div>' +
        '<div class="preset-grid" id="presetGrid">' + presetTiles + '</div>' +
      '</div>' +
      '<div class="card">' +
        '<div class="card-h"><h2>Custom editor</h2><span class="badge">' + (c.selectedId === 'custom' ? 'Editing custom' : 'Edits move to custom') + '</span></div>' +
        '<p class="small">Your own values are saved on the phone and used by the overlay.</p>' +
        '<div class="field"><label>Shape</label><select id="edShape">' + shapes + '</select></div>' +
        '<div class="field"><label>Colour</label><div class="swatches" id="edColors">' + swatches + '</div></div>' +
        '<div class="check"><div class="t"><b>Center dot</b><span>Adds a dot on top of the shape.</span></div>' +
          '<button class="switch' + (cfg.dot ? ' on' : '') + '" data-toggle="dot" aria-label="Center dot"></button></div>' +
        '<div class="check"><div class="t"><b>Outline</b><span>Draws a thin line around the crosshair in the opposite tone.</span></div>' +
          '<button class="switch' + (cfg.outline ? ' on' : '') + '" data-toggle="outline" aria-label="Outline"></button></div>' +
        slider('dotSize', 'Dot size', 1, 20, 0.5) +
        slider('armTop', 'Top arm', 0, 60, 1) +
        slider('armBottom', 'Bottom arm', 0, 60, 1) +
        slider('armLeft', 'Left arm', 0, 60, 1) +
        slider('armRight', 'Right arm', 0, 60, 1) +
        slider('thickness', 'Thickness', 1, 12, 0.5) +
        slider('gap', 'Gap', 0, 40, 0.5) +
        slider('outlineThickness', 'Outline thickness', 0.5, 6, 0.5) +
        slider('opacity', 'Opacity', 0.1, 1, 0.05) +
        slider('rotation', 'Rotation', 0, 360, 1) +
        slider('scale', 'Scale', 0.5, 3, 0.05) +
        '<p class="small">Gap moves the arms away from the center. Scale multiplies the whole crosshair. Rotation turns it in degrees.</p>' +
      '</div>';

    drawPreviewAndTiles();

    var seg = document.getElementById('previewSeg');
    if (seg) {
      seg.addEventListener('click', function (ev) {
        var b = ev.target.closest ? ev.target.closest('button[data-mode]') : null;
        if (!b) return;
        previewMode = b.getAttribute('data-mode');
        state.crosshair.preview = previewMode;
        save();
        renderCrosshair();
      });
    }
    var allow = document.getElementById('btnAllow');
    if (allow) {
      allow.addEventListener('click', function () {
        var n = nativeBridge();
        if (n) n.openOverlaySettings();
      });
    }
    var sw = document.getElementById('overlaySwitch');
    if (sw) {
      sw.addEventListener('click', function () {
        state.crosshair.enabled = !state.crosshair.enabled;
        save();
        syncOverlay();
        renderCrosshair();
        toast(state.crosshair.enabled ? 'Crosshair overlay is on.' : 'Crosshair overlay is off.');
      });
    }
    var grid = document.getElementById('presetGrid');
    if (grid) {
      grid.addEventListener('click', function (ev) {
        var b = ev.target.closest ? ev.target.closest('button[data-id]') : null;
        if (!b) return;
        state.crosshair.selectedId = b.getAttribute('data-id');
        save();
        syncOverlay();
        renderCrosshair();
      });
    }
    bindEditor();
  }

  // Smooth preview updates: the shown crosshair eases toward the new values.
  var previewShown = null, previewGoal = null, previewRaf = 0;
  var PREVIEW_NUMS = ['dotSize', 'armTop', 'armBottom', 'armLeft', 'armRight', 'thickness', 'gap', 'outlineThickness', 'opacity', 'rotation', 'scale'];
  var PREVIEW_DEF = { dotSize: 4, armTop: 0, armBottom: 0, armLeft: 0, armRight: 0, thickness: 2, gap: 0, outlineThickness: 1, opacity: 1, rotation: 0, scale: 1 };

  function previewCopy(cfg) { return JSON.parse(JSON.stringify(cfg || {})); }

  function smoothPreview(cfg) {
    var pv = document.getElementById('previewCanvas');
    if (!pv || heavyPaused) return;
    if (!animationsOn() || !previewShown) {
      previewShown = previewCopy(cfg);
      previewGoal = previewCopy(cfg);
      drawCrosshair(pv, cfg);
      return;
    }
    previewGoal = previewCopy(cfg);
    if (previewRaf) return;
    var step = function () {
      previewRaf = 0;
      var pv2 = document.getElementById('previewCanvas');
      if (!pv2 || !previewGoal) return;
      var goal = previewGoal, shown = previewShown, moving = false;
      for (var i = 0; i < PREVIEW_NUMS.length; i++) {
        var k = PREVIEW_NUMS[i];
        var rvA = shown[k], rvB = goal[k];
        if (rvA == null && rvB == null) { delete shown[k]; continue; }
        var a = Number(rvA == null ? PREVIEW_DEF[k] : rvA);
        var b = Number(rvB == null ? PREVIEW_DEF[k] : rvB);
        var d = b - a;
        if (Math.abs(d) > 0.002) { shown[k] = a + d * 0.38; moving = true; } else { shown[k] = b; }
      }
      shown.shape = goal.shape; shown.color = goal.color; shown.dot = goal.dot; shown.outline = goal.outline;
      if (!heavyPaused) drawCrosshair(pv2, shown);
      if (moving) previewRaf = requestAnimationFrame(step);
      else previewShown = previewCopy(goal);
    };
    previewRaf = requestAnimationFrame(step);
  }

  function drawPreviewAndTiles() {
    var cfg = activeCrosshair();
    var pv = document.getElementById('previewCanvas');
    if (pv) {
      previewShown = previewCopy(cfg);
      previewGoal = previewCopy(cfg);
      drawCrosshair(pv, cfg);
    }
    var tiles = document.querySelectorAll('canvas[data-tile]');
    for (var i = 0; i < tiles.length; i++) {
      var cv = tiles[i];
      var id = cv.getAttribute('data-tile');
      if (id === 'custom') {
        drawCrosshair(cv, state.crosshair.custom);
      } else {
        var list = DATA.crosshairPresets || [];
        for (var j = 0; j < list.length; j++) {
          if (list[j].id === id) { drawCrosshair(cv, list[j].config); break; }
        }
      }
    }
  }

  function ensureCustom() {
    if (state.crosshair.selectedId !== 'custom') {
      state.crosshair.custom = JSON.parse(JSON.stringify(activeCrosshair()));
      state.crosshair.selectedId = 'custom';
    }
    state.crosshair.custom.shape = state.crosshair.custom.shape || 'plus';
  }

  function bindEditor() {
    if (editorBound) return;
    editorBound = true;
    view.addEventListener('input', function (ev) {
      var t = ev.target;
      if (!t || t.tagName !== 'INPUT' || t.type !== 'range' || !t.getAttribute('data-k')) return;
      var key = t.getAttribute('data-k');
      ensureCustom();
      state.crosshair.custom[key] = Number(t.value);
      var lab = document.getElementById('val-' + key);
      if (lab) lab.textContent = fmt(t.value, Number(t.step) < 1 ? 2 : 0);
      smoothPreview(activeCrosshair());
      syncOverlay();
      save();
    });
    view.addEventListener('change', function (ev) {
      var t = ev.target;
      if (t && t.id === 'edShape') {
        ensureCustom();
        state.crosshair.custom.shape = t.value;
        save();
        syncOverlay();
        renderCrosshair();
      }
    });
    view.addEventListener('click', function (ev) {
      var t = ev.target;
      if (!t || !t.closest) return;
      var sw = t.closest('[data-color]');
      if (sw) {
        ensureCustom();
        state.crosshair.custom.color = sw.getAttribute('data-color');
        save();
        syncOverlay();
        renderCrosshair();
        return;
      }
      var tg = t.closest('[data-toggle]');
      if (tg) {
        var key = tg.getAttribute('data-toggle');
        ensureCustom();
        state.crosshair.custom[key] = !state.crosshair.custom[key];
        save();
        syncOverlay();
        renderCrosshair();
      }
    });
  }

  // ---------- Macros tab (read-only on Android) ----------

  function triggerText(t) {
    if (!t || !t.code) return 'Not set';
    if (t.kind === 'mouse') {
      var names = {
        LeftClick: 'Left click', RightClick: 'Right click', MiddleClick: 'Middle click',
        Mouse4: 'Mouse 4', Mouse5: 'Mouse 5', WheelUp: 'Wheel up', WheelDown: 'Wheel down'
      };
      return names[t.code] || t.code;
    }
    return 'Key ' + t.code;
  }

  function describeAction(a) {
    if (a.type === 'delay') return ['Delay', a.ms + ' ms'];
    if (a.type === 'move') return ['Mouse move', (a.dx >= 0 ? '+' : '') + a.dx + ', ' + (a.dy >= 0 ? '+' : '') + a.dy];
    if (a.type === 'mouse') {
      var names = { left: 'Left click', right: 'Right click', middle: 'Middle click', x1: 'Mouse 4', x2: 'Mouse 5', wheelup: 'Wheel up', wheeldown: 'Wheel down' };
      return [names[a.button] || a.button, a.down ? 'down' : 'up'];
    }
    if (a.type === 'pad') return ['Pad ' + String(a.button || '').toUpperCase(), (a.down ? 'down' : 'up') + (a.key ? ' → key ' + a.key : '')];
    if (a.type === 'key') return ['Key ' + a.key, a.down ? 'down' : 'up'];
    return [a.type, ''];
  }

  function renderMacros() {
    var presets = state.presets || [];
    var cards = presets.map(function (p, idx) {
      var seq = null;
      for (var i = 0; i < (state.sequences || []).length; i++) {
        if (state.sequences[i].id === p.sequenceId) { seq = state.sequences[i]; break; }
      }
      var actions = seq ? (seq.actions || []) : [];
      var rows = actions.slice(0, 24).map(function (a) {
        var d = describeAction(a);
        return '<div><span>' + esc(d[0]) + '</span><span>' + esc(d[1]) + '</span></div>';
      }).join('');
      if (actions.length > 24) rows += '<div><span>…</span><span>' + (actions.length - 24) + ' more</span></div>';
      var kb = (p.gameButtons && p.gameButtons.keyboard) || {};
      var keys = [kb.edit || '—', kb.select || '—', kb.confirm || '—'].join(' / ');
      var hold = !!p.holdUntilRelease;
      return '<div class="macro-card' + (p.enabled ? '' : ' off') + '">' +
        '<div class="macro-head"><div class="macro-name">' + esc(p.name) + '</div>' +
        '<span class="badge">' + esc(triggerText(p.trigger)) + '</span></div>' +
        '<div class="meta"><span>' + esc(String(p.playback || 'tap').toUpperCase()) + '</span>' +
        '<span>' + actions.filter(function (a) { return a.type !== 'delay'; }).length + ' actions</span>' +
        '<span>' + esc(String(p.buttonHoldMs || 5)) + ' ms hold</span>' +
        '<span class="badge warn">PC only</span></div>' +
        (hold ? '<div class="hold-hint">Hold the trigger to drag. Keys stay down while you hold. Let go to stop.</div>' : '') +
        '<div class="keys">Keyboard game buttons: <b>' + esc(keys) + '</b> (edit / select / confirm)</div>' +
        '<div class="seq">' + rows + '</div>' +
        '</div>';
    }).join('');

    view.innerHTML =
      '<div class="note warn"><b>Macros run on PC only.</b> A normal Android app cannot send keys or mouse clicks to other apps, and Noraway does not use accessibility or other risky permissions to fake it. Enable macros, global triggers, F10 stop and playback are in the Windows and Linux PC builds. On this phone you can read the presets, and use the Crosshair, Optimizer, Tester, Settings and Credits tabs.</div>' +
      '<div class="card">' +
        '<div class="card-h"><h2>Fortnite presets</h2><span class="badge">' + presets.length + ' presets</span></div>' +
        '<p>The presets below are the same presets as the PC build, made by the same core code. They are saved on the phone so you can check binds and sequences on the go.</p>' +
      '</div>' +
      cards +
      '<div class="note"><b>Tester:</b> the Tester tab checks touch input and connected controllers on the phone. Sliders, UI scale and crosshair settings in Settings are real and saved.</div>';
  }

  // ---------- Optimizer tab (phone performance) ----------

  function perfSnapshot() {
    var n = nativeBridge();
    if (n && n.perfSnapshot) {
      try { return JSON.parse(n.perfSnapshot() || '{}'); } catch (e) { return {}; }
    }
    return { webOnly: true, cores: navigator.hardwareConcurrency || 0 };
  }

  function fmtMb(v) {
    if (v == null || !isFinite(Number(v))) return '—';
    return Math.round(Number(v)).toLocaleString('en-US') + ' MB';
  }

  function fmtBytes(v) {
    var n = Number(v) || 0;
    if (n >= 1048576) return (n / 1048576).toFixed(1) + ' MB';
    if (n >= 1024) return Math.round(n / 1024) + ' KB';
    return n + ' B';
  }

  function gamingSignal() {
    if (state.crosshair.enabled && overlayAllowed) return 'overlay on';
    if (inBackground) return 'Noraway in background';
    return '';
  }

  function startBoost(auto) {
    if (boost.active) return;
    boost.before = perfSnapshot();
    boost.rateBefore = overlayRateMs;
    boost.cacheFreed = 0;
    var n = nativeBridge();
    if (n && n.clearOwnCache) {
      try { boost.cacheFreed = Number(n.clearOwnCache()) || 0; } catch (e) { boost.cacheFreed = 0; }
    }
    boost.active = true;
    boost.auto = !!auto;
    boost.startedAt = Date.now();
    boost.after = null;
    overlayRateMs = 1000; // lower the overlay update rate while the boost runs
    heavyPaused = true;   // pause live preview redraws while the boost runs
    pushOverlay();
    setTimeout(function () {
      if (!boost.active) return;
      boost.after = perfSnapshot();
      if (tab === 'optimizer') renderOptimizer();
    }, 500);
    if (tab === 'optimizer') renderOptimizer();
  }

  function stopBoost(autoOnly, silent) {
    if (!boost.active) return;
    if (autoOnly && !boost.auto) return;
    boost.active = false;
    boost.auto = false;
    overlayRateMs = boost.rateBefore || 250;
    heavyPaused = false;
    pushOverlay();
    if (!silent) toast('Boost ended. Normal overlay updates are back.');
    if (tab === 'optimizer') renderOptimizer();
  }

  function optimizerTick() {
    if (!state.phone.gamingWatch) {
      if (boost.active && boost.auto) stopBoost(true, true);
      return;
    }
    var sig = gamingSignal();
    if (sig && !boost.active) startBoost(true);
    else if (!sig && boost.active && boost.auto) stopBoost(true, true);
    else if (tab === 'optimizer' && !boost.active) {
      var e = document.getElementById('gameSignal');
      if (e) e.textContent = sig || 'Not gaming';
    }
  }

  function renderOptimizer() {
    var s = perfSnapshot();
    var isNative = !!nativeBridge();
    var n = nativeBridge();
    var readable = false;
    try { readable = !!(n && n.gameForegroundReadable && n.gameForegroundReadable()); } catch (e) { readable = false; }
    var sig = gamingSignal();
    var ramPct = (s.ramTotalMb && s.ramFreeMb != null) ? Math.round(s.ramFreeMb * 100 / s.ramTotalMb) : null;
    var therm = s.thermalStatus ? ('Android thermal status: ' + s.thermalStatus) : '';
    var cpuT = (s.cpuTempC != null) ? (s.cpuTempC + ' °C') : 'not readable';
    var battT = (s.batteryTempC != null) ? (s.batteryTempC + ' °C') : '';

    function line(k, v, cls) {
      return '<div><span>' + esc(k) + '</span><span' + (cls ? ' class="' + cls + '"' : '') + '>' + v + '</span></div>';
    }

    var statusRows =
      line('RAM free', (s.ramFreeMb != null ? fmtMb(s.ramFreeMb) + ' of ' + fmtMb(s.ramTotalMb) + (ramPct != null ? ' · ' + ramPct + '%' : '') : 'not readable')) +
      line('Low memory flag', s.lowMemory == null ? '—' : (s.lowMemory ? 'YES (system reports low memory)' : 'No')) +
      line('Battery', (s.batteryPct != null ? s.batteryPct + '% · ' + (s.charging ? 'charging' : 'on battery') : 'not readable')) +
      line('Battery saver', s.saver == null ? '—' : (s.saver ? 'On' : 'Off')) +
      line('Refresh rate', (s.refreshHz != null ? (s.refreshHz + ' Hz now · max ' + (s.maxRefreshHz != null ? s.maxRefreshHz + ' Hz' : '—')) : 'not readable')) +
      line('CPU cores', (s.cores ? (s.cores + ' cores' + (s.cpuMaxMhz ? ' · up to ' + Math.round(s.cpuMaxMhz) + ' MHz' : '')) : 'not readable')) +
      line('Temperature', (cpuT + (battT ? ' · battery ' + battT : '') + (therm ? ' · ' + therm : ''))) +
      line('Game in foreground', (readable ? 'Readable' : 'Not readable (Android hides which app is in front)')) +
      line('Gaming signal now', '<span id="gameSignal">' + (sig ? esc(sig) : 'Not gaming') + '</span>') +
      line('Device', esc((s.device || 'Unknown') + (s.android ? ' · Android ' + s.android : '')));

    var ba = '';
    if (boost.active || boost.after) {
      var b = boost.before || {};
      var a = boost.after || {};
      var ramBefore = b.ramFreeMb != null ? fmtMb(b.ramFreeMb) : '—';
      var ramAfter = a.ramFreeMb != null ? fmtMb(a.ramFreeMb) : '…';
      var delta = (b.ramFreeMb != null && a.ramFreeMb != null) ? (a.ramFreeMb - b.ramFreeMb) : null;
      ba = '<div class="card inset">' +
        '<div class="card-h"><h2>Before / After</h2><span class="badge ' + (boost.active ? 'good pulse' : '') + '">' + (boost.active ? (boost.auto ? 'Boost on (auto)' : 'Boost on') : 'Last boost') + '</span></div>' +
        '<div class="seq">' +
          '<div><span>Free RAM</span><span>' + ramBefore + ' → ' + ramAfter + (delta != null ? ' (' + (delta >= 0 ? '+' : '') + Math.round(delta) + ' MB)' : '') + '</span></div>' +
          '<div><span>Noraway cache cleared</span><span>' + fmtBytes(boost.cacheFreed) + '</span></div>' +
          '<div><span>Overlay update interval</span><span>' + boost.rateBefore + ' ms → ' + overlayRateMs + ' ms</span></div>' +
          '<div><span>Live preview redraws</span><span>on → ' + (heavyPaused ? 'paused' : 'back on') + '</span></div>' +
          '<div><span>Battery saver</span><span>' + (b.saver == null ? '—' : (b.saver ? 'On' : 'Off')) + ' → unchanged</span></div>' +
          '<div><span>Refresh rate</span><span>' + (b.refreshHz != null ? b.refreshHz + ' Hz' : '—') + ' → unchanged</span></div>' +
          '<div><span>Other apps and game priority</span><span>not touched</span></div>' +
        '</div>' +
        '<p class="small">Free RAM is measured again right after the boost. Android can give freed memory to other apps again at any time. Noraway cannot free other apps\' memory and cannot raise the priority of a game.</p>' +
      '</div>';
    }

    var shortcuts = [
      ['battery', 'Battery: set Noraway to Unrestricted', 'Settings → Apps → Noraway → Battery → Unrestricted. On Samsung: Settings → Battery → Background usage limits → Never sleeping apps.'],
      ['display', 'Display: refresh rate / motion smoothness', 'Settings → Display → Refresh rate (or Motion smoothness on Samsung). Choose the highest rate for smooth play, or 60 Hz to save battery.'],
      ['dnd', 'Do Not Disturb / notification policy', 'Settings → Notifications → Do Not Disturb. Turn on Game mode inside Do Not Disturb on Android 12 and newer.'],
      ['game', 'Game mode / Game Launcher', 'Settings → Apps → Game mode (Android 12+), or the Game Launcher app on Samsung phones.'],
      ['developer', 'Developer options', 'Settings → About phone → tap Build number seven times, then Settings → System → Developer options.']
    ];
    var shortcutHtml = shortcuts.map(function (x) {
      return '<button class="btn" data-setting="' + x[0] + '">' + esc(x[1]) + '</button>';
    }).join('');

    var tips = [
      'Close apps you do not need before you play. Free RAM helps games load and reduces stutter.',
      'Keep the phone cool. Take the case off for long sessions and do not play while charging if the phone gets hot. Heat is the main cause of throttling.',
      'Choose the screen refresh rate on purpose: 60, 90 or 120 Hz for a smoother picture, or a lower rate to save battery.',
      'Set Noraway to Unrestricted battery so the crosshair overlay is less likely to be closed when you switch to a game.',
      'Turn on Do Not Disturb while you play so calls and pop-ups do not cover the game.',
      'Let the phone restart now and then. It clears memory and background services on its own.',
      'Do not use memory cleaners or booster apps. They free memory for a moment and then Android fills it again.'
    ].map(function (t) { return '<div class="note"><b>·</b> ' + esc(t) + '</div>'; }).join('');

    view.innerHTML =
      '<div class="note warn"><b>What the phone optimizer can and cannot do.</b> Android does not let an app raise the priority of another game or change its settings. Noraway changes only its own work: it clears its own cache, lowers its own overlay update rate and pauses its own preview redraws for a short time, and it shows you the phone state before and after. It does not claim FPS gains, does not use root and does not ask for risky permissions.</div>' +
      '<div class="card">' +
        '<div class="card-h"><h2>Phone state</h2><span class="badge">Read only</span></div>' +
        (!isNative ? '<div class="note">Phone state is available in the Noraway Android app. Open this page in the app to read RAM, battery, refresh rate and temperatures.</div>' : '') +
        '<div class="seq">' + statusRows + '</div>' +
      '</div>' +
      '<div class="card">' +
        '<div class="card-h"><h2>Optimize</h2><span class="badge ' + (boost.active ? 'good pulse' : '') + '">' + (boost.active ? 'Boost on' : 'Idle') + '</span></div>' +
        '<p>One tap runs a short in-app boost: it clears Noraway\'s own temporary cache, lowers the overlay update rate from 250 ms to 1000 ms and pauses the live preview redraws. The Before / After readout shows what changed. Tap again to stop.</p>' +
        '<div class="row"><button class="btn ' + (boost.active ? '' : 'primary') + '" id="boostBtn">' + (boost.active ? 'Stop boost' : 'Optimize') + '</button>' +
        '<button class="btn" id="boostRefresh" style="min-height:44px">Refresh state</button></div>' +
        '<div class="check"><div class="t"><b>Optimize while gaming</b><span>Starts the boost when the overlay is on or Noraway goes to the background, and ends it when you come back.</span></div>' +
        '<button class="switch' + (state.phone.gamingWatch ? ' on' : '') + '" id="gamingWatch" aria-label="Optimize while gaming"></button></div>' +
        '<p class="small">Android does not let an app see which other app is in the foreground. So the gaming signal is the Noraway overlay being on, or Noraway itself being in the background. Watching one chosen game would need the Usage Access permission, which Noraway does not request.</p>' +
      '</div>' +
      ba +
      '<div class="card">' +
        '<div class="card-h"><h2>Phone settings that help games</h2><span class="badge">Shortcuts</span></div>' +
        '<div class="shortcut-grid">' + shortcutHtml + '</div>' +
        '<p class="small">Each button opens the matching system screen where Android allows it. When a phone does not have that screen, Noraway shows the path in words instead.</p>' +
      '</div>' +
      '<div class="card">' +
        '<div class="card-h"><h2>Tips</h2><span class="badge">Read only</span></div>' +
        '<div class="credit-list">' + tips + '</div>' +
      '</div>';

    var bb = document.getElementById('boostBtn');
    if (bb) bb.addEventListener('click', function () {
      if (boost.active) stopBoost(false, false); else startBoost(false);
    });
    var br = document.getElementById('boostRefresh');
    if (br) br.addEventListener('click', function () { renderOptimizer(); });
    var gw = document.getElementById('gamingWatch');
    if (gw) gw.addEventListener('click', function () {
      state.phone.gamingWatch = !state.phone.gamingWatch;
      save();
      toast(state.phone.gamingWatch ? 'Optimize while gaming is on.' : 'Optimize while gaming is off.');
      renderOptimizer();
      optimizerTick();
    });
    Array.prototype.forEach.call(document.querySelectorAll('[data-setting]'), function (btn) {
      btn.addEventListener('click', function () {
        var name = btn.getAttribute('data-setting');
        var ok = false;
        var n2 = nativeBridge();
        if (n2 && n2.openSetting) { try { ok = !!n2.openSetting(name); } catch (e) { ok = false; } }
        if (!ok) {
          var hit = null;
          for (var i = 0; i < shortcuts.length; i++) if (shortcuts[i][0] === name) hit = shortcuts[i];
          toast(hit ? hit[2] : 'Open the phone settings by hand.');
        }
      });
    });
  }

  // ---------- Tester tab ----------

  var tester = { events: 0, marks: [], x: 0, y: 0, active: 0 };

  function renderTester() {
    view.innerHTML =
      '<div class="card">' +
        '<div class="card-h"><h2>Touch tester</h2><span class="badge good pulse">Live</span></div>' +
        '<div class="touchpad" id="touchpad"><span id="touchHint">Put one or more fingers here</span><div class="touch-dot" id="touchDot" style="display:none"></div></div>' +
        '<div class="stat-grid">' +
          '<div class="stat"><div class="k">Events</div><div class="v" id="stEvents">0</div></div>' +
          '<div class="stat"><div class="k">Rate / s</div><div class="v" id="stRate">0</div></div>' +
          '<div class="stat"><div class="k">Fingers</div><div class="v" id="stFingers">0</div></div>' +
        '</div>' +
        '<div class="small" id="stLast">Last point: —</div>' +
      '</div>' +
      '<div class="card">' +
        '<div class="card-h"><h2>Controller</h2><span class="badge">Basic</span></div>' +
        '<p>Android can connect an Xbox, PlayStation or other controller by Bluetooth or USB. Tap the button to read the connected controllers. Some Android builds and WebViews do not report gamepads to apps; then the list stays empty.</p>' +
        '<button class="btn primary" id="scanPad">Read controllers</button>' +
        '<div class="pad-list" id="padList"></div>' +
      '</div>' +
      '<div class="card">' +
        '<div class="card-h"><h2>Mouse and keyboards</h2><span class="badge">Basic</span></div>' +
        '<p>A normal Android app cannot read raw mouse or keyboard reports like the PC build does. A USB or Bluetooth mouse shows up here as a pointing pointer on the touch pad (pointer type: mouse). The full raw input monitor with live rates and device names is on the PC build.</p>' +
        '<div class="small" id="pointerType">Pointer type: —</div>' +
      '</div>' +
      '<div class="card">' +
        '<div class="card-h"><h2>Device</h2></div>' +
        '<div class="small" id="ua">' + esc(navigator.userAgent || '') + '</div>' +
      '</div>';

    var pad = document.getElementById('touchpad');
    var dot = document.getElementById('touchDot');
    var hint = document.getElementById('touchHint');
    if (pad) {
      var onMove = function (ev) {
        var r = pad.getBoundingClientRect();
        var x = ev.clientX - r.left, y = ev.clientY - r.top;
        tester.marks.push(Date.now());
        tester.events += 1;
        tester.x = Math.round(x); tester.y = Math.round(y);
        dot.style.display = 'block';
        dot.style.left = x + 'px';
        dot.style.top = y + 'px';
        hint.style.display = 'none';
        var pe = ev.pointerType || 'touch';
        document.getElementById('pointerType').textContent = 'Pointer type: ' + pe;
        updateTesterStats();
        ev.preventDefault();
      };
      pad.addEventListener('pointerdown', function (ev) { tester.active += 1; onMove(ev); });
      pad.addEventListener('pointermove', function (ev) { if (ev.buttons || ev.pointerType === 'mouse' || ev.pressure > 0) onMove(ev); });
      pad.addEventListener('pointerup', function () { tester.active = Math.max(0, tester.active - 1); updateTesterStats(); });
      pad.addEventListener('pointercancel', function () { tester.active = Math.max(0, tester.active - 1); updateTesterStats(); });
    }
    var scan = document.getElementById('scanPad');
    if (scan) scan.addEventListener('click', scanGamepads);
    updateTesterStats();
  }

  function updateTesterStats() {
    var now = Date.now();
    while (tester.marks.length && now - tester.marks[0] > 1000) tester.marks.shift();
    var e = document.getElementById('stEvents');
    if (!e) return;
    e.textContent = String(tester.events);
    document.getElementById('stRate').textContent = String(tester.marks.length);
    document.getElementById('stFingers').textContent = String(tester.active);
    document.getElementById('stLast').textContent = tester.events ? ('Last point: x ' + tester.x + ' · y ' + tester.y) : 'Last point: —';
  }

  function scanGamepads() {
    var list = document.getElementById('padList');
    if (!list) return;
    if (!navigator.getGamepads) {
      list.innerHTML = '<div class="pad-item">This WebView does not give apps access to controllers.</div>';
      return;
    }
    var pads = [];
    try {
      var raw = navigator.getGamepads();
      for (var i = 0; i < raw.length; i++) if (raw[i]) pads.push(raw[i]);
    } catch (e) { pads = []; }
    if (!pads.length) {
      list.innerHTML = '<div class="pad-item">No controller found. Connect one, press a button, then tap again.</div>';
      return;
    }
    list.innerHTML = pads.map(function (p) {
      var pressed = [];
      for (var b = 0; b < (p.buttons || []).length; b++) {
        if (p.buttons[b] && p.buttons[b].pressed) pressed.push('button ' + b);
      }
      return '<div class="pad-item"><b>' + esc(p.id || 'Controller') + '</b><br>Connected: ' + (p.connected ? 'yes' : 'no') +
        ' · Buttons: ' + (p.buttons ? p.buttons.length : 0) + ' · Axes: ' + (p.axes ? p.axes.length : 0) +
        (pressed.length ? '<br>Pressed now: ' + esc(pressed.join(', ')) : '') + '</div>';
    }).join('');
  }

  // ---------- Settings tab ----------

  function themeGridHtml() {
    var cur = state.theme.style || 'dark';
    var list = THEMES.slice();
    if (!list.some(function (t) { return t.id === 'custom'; })) {
      list.push({ id: 'custom', name: 'Custom', colors: CUSTOM_DEFAULTS });
    }
    return list.map(function (t) {
      var c = t.id === 'custom' ? customColors() : t.colors;
      return '<button class="theme-tile' + (cur === t.id ? ' on' : '') + '" data-style="' + esc(t.id) + '">' +
        '<span class="theme-swatch" style="background:' + esc(c.bg) + ';border-color:' + esc(c.border) + '">' +
          '<i class="b" style="background:' + esc(c.accent2 || c.accent) + '"></i>' +
          '<i style="background:' + esc(c.accent) + '"></i>' +
        '</span><span>' + esc(t.name) + '</span></button>';
    }).join('');
  }

  function customPickerHtml() {
    if ((state.theme.style || 'dark') !== 'custom') return '';
    var c = customColors();
    var fields = CUSTOM_KEYS.map(function (k) {
      return '<div class="color-field"><label for="tc-' + k[0] + '">' + esc(k[1]) + '</label>' +
        '<input type="color" id="tc-' + k[0] + '" data-custom="' + k[0] + '" value="' + esc(c[k[0]]) + '"></div>';
    }).join('');
    return '<div class="card inset">' +
        '<div class="card-h"><h3>Custom colours</h3><span class="badge">Live preview</span></div>' +
        '<div class="custom-colors">' + fields + '</div>' +
        '<div class="theme-preview" id="themePreview">' +
          '<div class="tp-row"><span class="tp-title">Noraway</span><span class="tp-accent2">Accent 2</span></div>' +
          '<div class="tp-muted">Muted text sits on the card. Borders and buttons follow your colours.</div>' +
          '<div class="tp-row"><span class="tp-but">Primary button</span><span class="tp-ghost">Ghost button</span></div>' +
        '</div>' +
        '<button class="btn" id="customReset">Reset custom colours</button>' +
      '</div>';
  }

  function renderSettings() {
    if (tab !== 'settings') return;
    var s = Number(state.phone.uiScale) || 1;
    var anim = state.theme.animations !== false;
    view.innerHTML =
      '<div class="card">' +
        '<div class="card-h"><h2>Profile</h2><span class="badge">Saved on phone</span></div>' +
        '<div class="field"><label>Profile name</label><input id="profileName" type="text" maxlength="40" value="' + esc(state.profile || 'Player') + '"></div>' +
        '<p class="small">Settings are saved on this phone only. They do not go to a server, and the app has no internet permission.</p>' +
      '</div>' +
      '<div class="card">' +
        '<div class="card-h"><h2>UI colour style</h2><span class="badge" id="styleBadge">' + esc(themeStyleName()) + '</span></div>' +
        '<p>Pick a style. All 15 styles and the custom one change every tab, card, button and badge at once. The style is saved and comes back after a restart.</p>' +
        '<div class="theme-grid" id="themeGrid">' + themeGridHtml() + '</div>' +
        customPickerHtml() +
      '</div>' +
      '<div class="card">' +
        '<div class="card-h"><h2>Animations</h2><span class="badge">' + (anim ? 'On' : 'Off') + '</span></div>' +
        '<div class="check"><div class="t"><b>UI animations</b><span>Page slides, card stagger, button press, toggle slide and smooth preview.</span></div>' +
        '<button class="switch' + (anim ? ' on' : '') + '" id="animSwitch" aria-label="UI animations"></button></div>' +
        '<p class="small">Animations use only opacity and transform, so they stay smooth. The crosshair overlay itself never moves. When Android asks for reduced motion, animations turn off by themselves.</p>' +
      '</div>' +
      '<div class="card">' +
        '<div class="card-h"><h2>UI scaling</h2><span class="badge" id="scaleBadge">' + Math.round(s * 100) + '%</span></div>' +
        '<div class="slider-row"><div class="lab"><span>Phone UI scale</span><b id="valScale">' + fmt(s, 2) + '</b></div>' +
        '<input id="uiScale" type="range" min="0.85" max="1.3" step="0.05" value="' + s + '"></div>' +
        '<p class="small">Makes text and buttons larger or smaller on the phone. The PC build uses its own window scaling.</p>' +
      '</div>' +
      '<div class="card">' +
        '<div class="card-h"><h2>Reset</h2></div>' +
        '<p>Remove the saved crosshair, preset view and settings on this phone and go back to the defaults from the PC core.</p>' +
        '<button class="btn" id="resetState">Reset saved settings</button>' +
      '</div>' +
      '<div class="note">Honest limits on the phone: the crosshair overlay, custom editor, presets view, touch tester, controller check, UI scaling, colour styles and the phone optimizer are real. Sending keys or mouse clicks to other apps (macros, triggers, F10 stop) and the game priority optimizer need the PC build. Noraway asks only for the "Display over other apps" permission, which the crosshair overlay needs.</div>';

    var pn = document.getElementById('profileName');
    pn.addEventListener('change', function () {
      state.profile = (pn.value || '').trim().slice(0, 40) || 'Player';
      save();
      toast('Profile name saved.');
    });
    var grid = document.getElementById('themeGrid');
    grid.addEventListener('click', function (ev) {
      var b = ev.target.closest ? ev.target.closest('[data-style]') : null;
      if (!b) return;
      state.theme.style = b.getAttribute('data-style');
      applyTheme();
      save();
      var sb = document.getElementById('styleBadge');
      if (sb) sb.textContent = themeStyleName();
      renderSettings();
      toast('Style: ' + themeStyleName() + '.');
    });
    var customWrap = view.querySelector('.card.inset');
    if (customWrap) {
      customWrap.addEventListener('input', function (ev) {
        var t = ev.target;
        if (!t || !t.getAttribute) return;
        var key = t.getAttribute('data-custom');
        if (!key) return;
        var v = normHex(t.value);
        if (!v) return;
        state.theme.custom[key] = v;
        applyTheme();
        save();
      });
      var cr = document.getElementById('customReset');
      if (cr) cr.addEventListener('click', function () {
        state.theme.custom = Object.assign({}, CUSTOM_DEFAULTS);
        applyTheme();
        save();
        renderSettings();
        toast('Custom colours reset.');
      });
    }
    var asw = document.getElementById('animSwitch');
    if (asw) asw.addEventListener('click', function () {
      state.theme.animations = state.theme.animations === false;
      applyTheme();
      save();
      renderSettings();
      toast(state.theme.animations ? 'UI animations are on.' : 'UI animations are off.');
    });
    var sc = document.getElementById('uiScale');
    sc.addEventListener('input', function () {
      state.phone.uiScale = Number(sc.value);
      document.getElementById('valScale').textContent = fmt(sc.value, 2);
      document.getElementById('scaleBadge').textContent = Math.round(state.phone.uiScale * 100) + '%';
      applyScale();
      save();
    });
    document.getElementById('resetState').addEventListener('click', function () {
      state = defaultState();
      state.crosshair.enabled = false;
      previewMode = 'game';
      applyTheme();
      applyScale();
      save();
      syncOverlay();
      toast('Saved settings reset.');
      renderSettings();
    });
  }

  function themeStyleName() {
    var id = state.theme.style || 'dark';
    for (var i = 0; i < THEMES.length; i++) {
      if (THEMES[i].id === id) return THEMES[i].name;
    }
    return id === 'custom' ? 'Custom' : 'Noraway dark';
  }

  // ---------- Credits tab ----------

  function renderCredits() {
    view.innerHTML =
      '<div class="card">' +
        '<div class="card-h"><h2>Noraway for Android</h2><span class="badge">Rust core · MIT</span></div>' +
        '<p>This is the phone version of Noraway (Rust + GPUI edition). The crosshair presets, custom crosshair values and the Fortnite presets and sequences come from the same Rust core code as the Windows and Linux PC build.</p>' +
      '</div>' +
      '<div class="card">' +
        '<h3>Credits and licences</h3>' +
        '<div class="credit-list">' +
          '<div class="note"><b>Code, UI and crosshair work:</b> made for Noraway (nyancat135), MIT licence. The PC edition is the Rust + GPUI app; the Electron edition is the reference for the look and behaviour.</div>' +
          '<div class="note"><b>Crosshair presets, custom editor:</b> original Noraway work (nyancat135), MIT licence. 70 presets: 10 shapes × 7 colours.</div>' +
          '<div class="note"><b>Phone app:</b> local web UI in a WebView plus a small Android overlay service and the phone optimizer. No third-party libraries are bundled in the APK. The optimizer reads normal Android state (memory, battery, refresh rate, thermal status) and changes only Noraway\'s own cache and overlay rate.</div>' +
          '<div class="note"><b>Libraries on PC:</b> GPUI and gpui_platform (0.3.0), the windows crate (0.62), serde, serde_json, each under its own open-source licence.</div>' +
        '</div>' +
      '</div>' +
      '<div class="card">' +
        '<h3>Safety</h3>' +
        '<p>Macros in online games can break game rules. Use Noraway at your own risk. A crosshair overlay can break the rules of competitive games and can lead to a ban. No app can promise that an overlay is undetectable. Noraway does not read game memory, inject code, automate aiming, or ask for accessibility or other risky permissions.</p>' +
      '</div>' +
      '<div class="card">' +
        '<h3>Source</h3>' +
        '<p>github.com/nyancat135/noraway-rust</p>' +
      '</div>';
  }

  // ---------- start ----------

  applyTheme();
  refreshOverlayAllowed();
  applyScale();
  syncOverlay();
  render();
  setInterval(optimizerTick, 1500);
})();
