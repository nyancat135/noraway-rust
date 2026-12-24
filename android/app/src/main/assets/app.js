/* Noraway for Android - phone UI.
 * Uses the same crosshair data as the PC build (window.NORAWAY_DATA, made by
 * the Rust core) and saves settings on the phone.
 * The Crosshair and Optimizer screens live in app_screens.js.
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

  function clampOverlayScale(v) {
    var n = Number(v);
    if (!isFinite(n)) return 1;
    return Math.max(0.5, Math.min(2, Math.round(n * 100) / 100));
  }

  function defaultState() {
    var def = JSON.parse(JSON.stringify(DATA.state || {}));
    def.crosshair = def.crosshair || { enabled: false, selectedId: 'custom', custom: {}, preview: 'game' };
    def.crosshair.custom = def.crosshair.custom || {};
    def.crosshair.overlayScalePortrait = 1;
    def.crosshair.overlayScaleLandscape = 1;
    // A reset also needs the phone and theme values, or the screens fail to draw.
    def.profile = def.profile || 'Player';
    def.phone = Object.assign({ uiScale: 1.0, gamingWatch: false }, def.phone || {});
    def.theme = Object.assign({ style: 'dark', custom: Object.assign({}, CUSTOM_DEFAULTS), animations: true }, def.theme || {});
    def.theme.custom = Object.assign({}, CUSTOM_DEFAULTS, def.theme.custom || {});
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
      // Old files may still hold macro data: it is ignored.
      if (saved.crosshair) {
        if (saved.crosshair.selectedId) def.crosshair.selectedId = saved.crosshair.selectedId;
        if (saved.crosshair.custom) def.crosshair.custom = Object.assign(def.crosshair.custom, saved.crosshair.custom);
        if (saved.crosshair.preview) def.crosshair.preview = saved.crosshair.preview;
        if (saved.crosshair.overlayScalePortrait != null) def.crosshair.overlayScalePortrait = clampOverlayScale(saved.crosshair.overlayScalePortrait);
        if (saved.crosshair.overlayScaleLandscape != null) def.crosshair.overlayScaleLandscape = clampOverlayScale(saved.crosshair.overlayScaleLandscape);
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
    def.crosshair.overlayScalePortrait = clampOverlayScale(def.crosshair.overlayScalePortrait);
    def.crosshair.overlayScaleLandscape = clampOverlayScale(def.crosshair.overlayScaleLandscape);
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

  // ---------- crosshair share code (same format as the PC build) ----------
  // NAW1- + base64url(JSON of one crosshair config, camelCase keys). No server.
  var SHARE_PREFIX = 'NAW1-';
  var SHARE_SHAPES = ['dot', 'plus', 'cross', 't', 'circle', 'circle-dot', 'chevron', 'brackets', 'triangle', 'x'];
  var SHARE_NUMS = {
    dotSize: [1, 20, 4], armTop: [0, 60, 10], armBottom: [0, 60, 10], armLeft: [0, 60, 10], armRight: [0, 60, 10],
    thickness: [1, 12, 2], gap: [0, 40, 4], outlineThickness: [0.5, 6, 1], opacity: [0.1, 1, 1], rotation: [0, 360, 0], scale: [0.5, 3, 1]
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
    if (raw.toUpperCase().indexOf(SHARE_PREFIX) !== 0) throw new Error('Share code must start with NAW1-.');
    var body = raw.slice(SHARE_PREFIX.length).replace(/\s+/g, '');
    if (!body) throw new Error('The share code is empty.');
    var json;
    try { json = JSON.parse(b64urlDecode(body)); } catch (e) { throw new Error('This share code is damaged. Copy it again.'); }
    if (!json || typeof json !== 'object') throw new Error('This share code is damaged. Copy it again.');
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

  // The active crosshair plus the overlay size for each screen orientation.
  // The overlay service picks the right size when the phone is turned.
  function overlayConfig() {
    var cfg = JSON.parse(JSON.stringify(activeCrosshair() || {}));
    cfg.overlayScalePortrait = clampOverlayScale(state.crosshair.overlayScalePortrait);
    cfg.overlayScaleLandscape = clampOverlayScale(state.crosshair.overlayScaleLandscape);
    return cfg;
  }

  function pushOverlay() {
    var n = nativeBridge();
    lastOverlayPush = Date.now();
    if (!n) return;
    try {
      if (state.crosshair.enabled && overlayAllowed) {
        n.setOverlay(true, JSON.stringify(overlayConfig()));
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
    var prevTab = tab;
    tab = b.getAttribute('data-tab');
    // A manual boost ends when you leave the Optimizer tab.
    if (prevTab === 'optimizer' && tab !== 'optimizer' && boost.active && !boost.auto) {
      stopBoost(false, false);
    }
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
    else if (tab === 'optimizer') renderOptimizer();
    else if (tab === 'tester') renderTester();
    else if (tab === 'settings') renderSettings();
    else renderCredits();
  }

  window.onNativeResume = function () {
    inBackground = false;
    refreshOverlayAllowed();
    optimizerTick();
    if (tab === 'crosshair') refreshCrosshairScreen();
    else if (tab === 'optimizer') renderOptimizer();
  };

  // MainActivity sends the saved overlay state when the app comes back. The
  // Quick Settings tile can turn the overlay on or off while Noraway is away.
  window.onNativeOverlayState = function (on) {
    var next = !!on;
    if (!!state.crosshair.enabled !== next) {
      state.crosshair.enabled = next;
      save();
      if (tab === 'crosshair') refreshCrosshairScreen();
    }
  };

  window.onNativePause = function () {
    inBackground = true;
    // A manual boost ends when the app goes to the background.
    if (boost.active && !boost.auto) stopBoost(false, true);
    optimizerTick();
  };

  // ---------- Crosshair tab ----------

  var editorBound = false;

  // Crosshair preset gallery filters. Kept between renders so applying a
  // preset does not reset the search or the chosen chips.
  var gallery = { query: '', shape: 'all', color: 'all' };

  function galleryActive() {
    return gallery.query.trim() !== '' || gallery.shape !== 'all' || gallery.color !== 'all';
  }

  // Filter the drawn tiles in place: no page rebuild, so the search box keeps
  // focus and the list does not flicker. Every tile canvas is already drawn by
  // drawPreviewAndTiles (hidden tiles too), so a tile that becomes visible
  // again shows its picture at once.
  function applyGalleryFilter() {
    var grid = document.getElementById('presetGrid');
    if (!grid) return;
    var tiles = grid.querySelectorAll('.preset-tile');
    var q = gallery.query.trim().toLowerCase();
    var active = galleryActive();
    var total = 0, shown = 0;
    for (var i = 0; i < tiles.length; i++) {
      var t = tiles[i];
      var ok;
      if (t.getAttribute('data-id') === 'custom') {
        // The custom tile is not one of the 70 presets: it shows only with no filter.
        ok = !active;
      } else {
        total++;
        var name = String(t.getAttribute('data-name') || '').toLowerCase();
        var shape = t.getAttribute('data-shape') || '';
        var color = String(t.getAttribute('data-pcolor') || '').toLowerCase();
        ok = (q === '' || name.indexOf(q) >= 0) &&
          (gallery.shape === 'all' || shape === gallery.shape) &&
          (gallery.color === 'all' || color === gallery.color);
        if (ok) shown++;
      }
      if (ok) t.removeAttribute('hidden');
      else t.setAttribute('hidden', '');
    }
    var count = document.getElementById('galleryCount');
    if (count) count.textContent = shown + ' of ' + total + ' presets';
    var empty = document.getElementById('galleryEmpty');
    if (empty) {
      if (shown === 0) empty.removeAttribute('hidden');
      else empty.setAttribute('hidden', '');
    }
    var clearBtn = document.getElementById('galleryClear');
    if (clearBtn) {
      if (active) clearBtn.removeAttribute('hidden');
      else clearBtn.setAttribute('hidden', '');
    }
    var chips = document.querySelectorAll('#galleryShapeRow [data-gshape]');
    for (var a = 0; a < chips.length; a++) {
      chips[a].className = 'filter-chip' + (chips[a].getAttribute('data-gshape') === gallery.shape ? ' on' : '');
    }
    var cols = document.querySelectorAll('#galleryColorRow [data-gcolor]');
    for (var b = 0; b < cols.length; b++) {
      var base = cols[b].getAttribute('data-all') ? 'color-chip all' : 'color-chip';
      cols[b].className = base + (cols[b].getAttribute('data-gcolor') === gallery.color ? ' on' : '');
    }
  }

  // ---------- Crosshair and Optimizer screens (app_screens.js) ----------
  // The screens live in app_screens.js. It is run here, in this scope, so the
  // screens share the state and helpers of this file.
  var __screens = (typeof window.NORAWAY_SCREENS_SRC === 'function')
    ? eval('(' + window.NORAWAY_SCREENS_SRC.toString() + ')')()
    : {};
  var renderCrosshair = __screens.renderCrosshair || function () {};
  var refreshCrosshairScreen = __screens.refreshCrosshair || renderCrosshair;
  var renderOptimizer = __screens.renderOptimizer || function () {};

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

  // The overlay being on while Noraway is in the background is the closest
  // signal to "a game is on screen" that Android gives a normal app.
  function gamingSignal() {
    var overlayOn = !!(state.crosshair.enabled && overlayAllowed);
    if (overlayOn && inBackground) return 'Gaming: overlay on, Noraway in background';
    if (overlayOn) return 'Overlay on, Noraway open';
    if (inBackground) return 'Noraway in background';
    return '';
  }

  function gamingTime() {
    return !!(state.crosshair.enabled && overlayAllowed && inBackground);
  }

  function updateTopSub() {
    var el = document.getElementById('topSub');
    if (el) el.textContent = boost.active ? 'Boost on · open Optimizer to stop' : 'Crosshair, optimizer and tools';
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
    updateTopSub();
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
    updateTopSub();
  }

  function optimizerTick() {
    if (state.phone.gamingWatch) {
      if (gamingTime()) {
        if (!boost.active) startBoost(true);
      } else if (boost.active && boost.auto) {
        stopBoost(true, true);
      }
    } else if (boost.active && boost.auto) {
      stopBoost(true, true);
    }
    if (tab === 'optimizer' && !boost.active) {
      var e = document.getElementById('gameSignal');
      if (e) {
        var txt = gamingSignal() || 'Not gaming';
        if (e.textContent !== txt) e.textContent = txt;
      }
    }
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
        '<p>Remove the saved crosshair and settings on this phone and go back to the defaults from the PC core.</p>' +
        '<button class="btn" id="resetState">Reset saved settings</button>' +
      '</div>' +
      '<div class="note">Honest limits on the phone: the crosshair overlay, custom editor, touch tester, controller check, UI scaling, colour styles and the phone optimizer are real. The game priority optimizer needs the PC build. Noraway asks only for the "Display over other apps" permission, which the crosshair overlay needs.</div>';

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
    var resetBtn = document.getElementById('resetState');
    var resetTimer = 0;
    resetBtn.addEventListener('click', function () {
      // Ask first: the first tap arms the button, the second tap resets.
      if (resetBtn.getAttribute('data-confirm') !== '1') {
        resetBtn.setAttribute('data-confirm', '1');
        resetBtn.textContent = 'Tap again to reset saved settings';
        clearTimeout(resetTimer);
        resetTimer = setTimeout(function () {
          if (!document.body.contains(resetBtn)) return;
          resetBtn.removeAttribute('data-confirm');
          resetBtn.textContent = 'Reset saved settings';
        }, 4000);
        return;
      }
      resetBtn.removeAttribute('data-confirm');
      clearTimeout(resetTimer);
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
        '<p>This is the phone version of Noraway (Rust + GPUI edition). The crosshair presets and custom crosshair values come from the same Rust core code as the Windows and Linux PC build.</p>' +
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
        '<p>A crosshair overlay can break the rules of competitive games and can lead to a ban. Use Noraway at your own risk. No app can promise that an overlay is undetectable. Noraway does not read game memory, inject code, automate aiming, or ask for accessibility or other risky permissions.</p>' +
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
  setInterval(optimizerTick, 3000);
})();
