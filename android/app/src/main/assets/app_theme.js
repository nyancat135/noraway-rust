/* Noraway for Android - UI colour styles: the 15 built-in themes, the two
 * optional character looks, custom colours and the CSS variables used by
 * every screen. Loaded before app.js; app.js runs the function in its own
 * scope so these helpers share its state. The style list and colours come from
 * the Rust core (data.js), the same values as the PC build.
 */
window.NORAWAY_THEME_SRC = function () {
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

    function lookArtFor(style) {
      for (var i = 0; i < THEMES.length; i++) {
        if (THEMES[i].id === style && THEMES[i].character && THEMES[i].art) return 'char-' + THEMES[i].art;
      }
      return '';
    }

    function applyTheme() {
      var c = themeColors();
      var root = document.documentElement;
      var muted = normHex(c.muted) || mixHex(c.text, c.bg, 0.45);
      var ink = inkFor(c.accent);
      var glow = normHex(c.glow) || c.accent;
      var lookArt = lookArtFor(state.theme.style || 'dark');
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
        '--theme-ink': ink,
        // Character looks: soft character art behind every screen.
        '--look-art': lookArt ? 'url("' + lookArt + '")' : 'none',
        '--look-veil': rgbaHex(c.bg, 0.32)
      };
      for (var k in vars) root.style.setProperty(k, vars[k]);
      var meta = document.querySelector('meta[name="theme-color"]');
      if (meta) meta.setAttribute('content', c.bg);
      document.body.classList.toggle('no-anim', !animationsOn());
    }

  return {
    normHex: normHex,
    hexRgb: hexRgb,
    mixHex: mixHex,
    inkFor: inkFor,
    rgbaHex: rgbaHex,
    customColors: customColors,
    themeColors: themeColors,
    reducedMotion: reducedMotion,
    animationsOn: animationsOn,
    applyTheme: applyTheme
  };
};
