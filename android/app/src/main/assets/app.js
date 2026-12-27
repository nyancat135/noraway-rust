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
  var NAME_MAX = 15;

  // UI colour styles: the same 15 built-in styles and four character looks as the PC build, plus Custom.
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

  function clampSeeThrough(v) {
    var n = Number(v);
    if (!isFinite(n)) return 0;
    return Math.max(0, Math.min(1, Math.round(n * 100) / 100));
  }

  function defaultState() {
    var def = JSON.parse(JSON.stringify(DATA.state || {}));
    def.crosshair = def.crosshair || { enabled: false, selectedId: 'custom', custom: {}, preview: 'game' };
    def.crosshair.custom = def.crosshair.custom || {};
    def.crosshair.overlayScalePortrait = 1;
    def.crosshair.overlayScaleLandscape = 1;
    // A reset also needs the phone and theme values, or the screens fail to draw.
    // The name is empty until one is entered on the welcome screen.
    def.profile = '';
    def.phone = Object.assign({ uiScale: 1.0, gamingWatch: false }, def.phone || {});
    def.theme = Object.assign({ style: 'dark', custom: Object.assign({}, CUSTOM_DEFAULTS), animations: true, seeThrough: 0 }, def.theme || {});
    def.theme.custom = Object.assign({}, CUSTOM_DEFAULTS, def.theme.custom || {});
    // Phone profiles: a saved crosshair and theme each (not the PC game profiles).
    def.profiles = [];
    def.activeProfileId = '';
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
      if (typeof saved.profile === 'string') def.profile = saved.profile;
      if (saved.phone)     def.phone = Object.assign({ uiScale: 1.0, gamingWatch: false }, saved.phone);
      if (saved.theme && typeof saved.theme === 'object') {
        def.theme = {
          style: typeof saved.theme.style === 'string' ? saved.theme.style : 'dark',
          custom: Object.assign({}, CUSTOM_DEFAULTS, saved.theme.custom || {}),
          animations: saved.theme.animations !== false,
          seeThrough: clampSeeThrough(saved.theme.seeThrough)
        };
      }
      if (Array.isArray(saved.profiles)) {
        def.profiles = [];
        saved.profiles.forEach(function (p) {
          if (def.profiles.length >= 30) return;
          if (!p || typeof p !== 'object' || typeof p.id !== 'string' || !p.id || typeof p.name !== 'string') return;
          var pname = Array.from(String(p.name).trim()).slice(0, 32).join('').trim();
          if (!pname) return;
          var cr = (p.crosshair && typeof p.crosshair === 'object') ? p.crosshair : {};
          var pt = (p.theme && typeof p.theme === 'object') ? p.theme : {};
          def.profiles.push({
            id: p.id.slice(0, 64),
            name: pname,
            crosshair: {
              enabled: !!cr.enabled,
              selectedId: typeof cr.selectedId === 'string' ? cr.selectedId : 'custom',
              custom: Object.assign({}, def.crosshair.custom, (cr.custom && typeof cr.custom === 'object') ? cr.custom : {}),
              preview: ['game', 'dark', 'bright'].indexOf(cr.preview) >= 0 ? cr.preview : 'game'
            },
            theme: {
              style: typeof pt.style === 'string' ? pt.style : 'dark',
              custom: Object.assign({}, CUSTOM_DEFAULTS, (pt.custom && typeof pt.custom === 'object') ? pt.custom : {}),
              animations: pt.animations !== false,
              seeThrough: clampSeeThrough(pt.seeThrough)
            }
          });
        });
      }
      if (typeof saved.activeProfileId === 'string') def.activeProfileId = saved.activeProfileId;
    }
    if (!Array.isArray(def.profiles)) def.profiles = [];
    if (typeof def.activeProfileId !== 'string') def.activeProfileId = '';
    if (!def.profiles.some(function (p) { return p.id === def.activeProfileId; })) def.activeProfileId = '';
    def.crosshair.overlayScalePortrait = clampOverlayScale(def.crosshair.overlayScalePortrait);
    def.crosshair.overlayScaleLandscape = clampOverlayScale(def.crosshair.overlayScaleLandscape);
    def.profile = cleanName(def.profile);
    def.phone = Object.assign({ uiScale: 1.0, gamingWatch: false }, def.phone || {});
    def.theme = Object.assign({ style: 'dark', custom: Object.assign({}, CUSTOM_DEFAULTS), animations: true, seeThrough: 0 }, def.theme || {});
    def.theme.custom = Object.assign({}, CUSTOM_DEFAULTS, def.theme.custom || {});
    if (def.theme.animations !== false) def.theme.animations = true;
    def.theme.seeThrough = clampSeeThrough(def.theme.seeThrough);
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

  // ---------- UI colour style (app_theme.js) ----------
  // The colour helpers live in app_theme.js. They are run here, in this
  // scope, so they share the state and defaults of this file.
  var __theme = (typeof window.NORAWAY_THEME_SRC === 'function')
    ? eval('(' + window.NORAWAY_THEME_SRC.toString() + ')')()
    : {};
  var normHex = __theme.normHex || function () { return ''; };
  var hexRgb = __theme.hexRgb || function () { return [0, 0, 0]; };
  var mixHex = __theme.mixHex || function () { return '#000000'; };
  var inkFor = __theme.inkFor || function () { return '#ffffff'; };
  var rgbaHex = __theme.rgbaHex || function () { return 'rgba(0, 0, 0, 1)'; };
  var customColors = __theme.customColors || function () { return {}; };
  var themeColors = __theme.themeColors || function () { return THEMES[0].colors; };
  var reducedMotion = __theme.reducedMotion || function () { return false; };
  var animationsOn = __theme.animationsOn || function () { return true; };
  var lookArtFor = __theme.lookArtFor || function () { return ''; };
  var applyTheme = __theme.applyTheme || function () {};

  // ---------- small helpers ----------

  // Name screen and Settings name: trim, collapse runs of spaces, keep to NAME_MAX.
  function cleanName(v) {
    var s = String(v == null ? '' : v).trim().replace(/\s+/g, ' ');
    return Array.from(s).slice(0, NAME_MAX).join('').trim();
  }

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

  // ---------- crosshair drawing and share code (app_draw.js) ----------
  // The drawing and share-code helpers live in app_draw.js. They are run
  // here, in this scope, so they share the state and presets of this file.
  var __draw = (typeof window.NORAWAY_DRAW_SRC === 'function')
    ? eval('(' + window.NORAWAY_DRAW_SRC.toString() + ')')()
    : {};
  var activeCrosshair = __draw.activeCrosshair || function () { return state.crosshair.custom; };
  var activePresetName = __draw.activePresetName || function () { return 'Custom crosshair'; };
  var shapeLabel = __draw.shapeLabel || function () { return 'Custom'; };
  var shareCodeFromConfig = __draw.shareCodeFromConfig || function () { return ''; };
  var configFromShareCode = __draw.configFromShareCode || function () { throw new Error('Share code support is missing.'); };
  var themeShareCodeFromState = __draw.themeShareCodeFromState || function () { return ''; };
  var themeFromShareCode = __draw.themeFromShareCode || function () { throw new Error('Theme share code support is missing.'); };
  var drawCrosshair = __draw.drawCrosshair || function () {};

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

  // ---------- Tester, welcome, Settings and Credits screens ----------
  // Tester and Credits live in app_misc.js; the welcome screen and Settings
  // live in app_welcome.js. They are run here, in this scope, so they share
  // the state and helpers of this file.
  var __welcome = (typeof window.NORAWAY_WELCOME_SRC === 'function')
    ? eval('(' + window.NORAWAY_WELCOME_SRC.toString() + ')')()
    : {};
  var initWelcome = __welcome.initWelcome || function () {};
  var showWelcome = __welcome.showWelcome || function () {};
  var syncWelcomeArt = __welcome.syncWelcomeArt || function () {};
  var renderSettings = __welcome.renderSettings || function () {};
  // The native file picker copied a chosen picture (or failed). Refresh every
  // place that uses the look art: background, welcome art and Settings.
  window.onNativeCharacterArt = function (look, url, error) {
    if (error === 'cancel') return;
    if (error) { toast(error); return; }
    var name = look;
    for (var i = 0; i < THEMES.length; i++) {
      if (THEMES[i].id === look) { name = THEMES[i].name; break; }
    }
    applyTheme();
    syncWelcomeArt();
    if (tab === 'settings') renderSettings();
    toast('Picture saved for ' + name + '.');
  };
  var __misc = (typeof window.NORAWAY_MISC_SRC === 'function')
    ? eval('(' + window.NORAWAY_MISC_SRC.toString() + ')')()
    : {};
  var renderTester = __misc.renderTester || function () {};
  var renderCredits = __misc.renderCredits || function () {};

  // ---------- start ----------

  applyTheme();
  refreshOverlayAllowed();
  applyScale();
  syncOverlay();
  initWelcome();
  render();
  showWelcome();
  setInterval(optimizerTick, 3000);
})();
