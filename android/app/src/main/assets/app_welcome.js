/* Noraway for Android - welcome / name screen and the Settings tab. Loaded
 * before app.js; app.js runs the function in its own scope so these screens
 * share its state, theme helpers and saved settings.
 */
window.NORAWAY_WELCOME_SRC = function () {
  // ---------- welcome / name screen (local, no password) ----------

    var welcome = { phase: 'name', timers: [] };

    function welcomeEls() {
      return {
        screen: document.getElementById('welcome'),
        ask: document.getElementById('welcomeAsk'),
        hello: document.getElementById('welcomeHello'),
        line: document.getElementById('helloLine'),
        form: document.getElementById('welcomeForm'),
        input: document.getElementById('welcomeName'),
        hint: document.getElementById('welcomeHint'),
        heading: document.getElementById('welcomeHeading'),
        lead: document.getElementById('welcomeLead'),
        art: document.getElementById('welcomeArt'),
        artImg: document.getElementById('welcomeArtImg'),
        artTag: document.getElementById('welcomeArtTag')
      };
    }

    // The theme list entry (from the same Rust core data as the PC build).
    function themeEntry() {
      var id = state.theme.style || 'dark';
      for (var i = 0; i < THEMES.length; i++) {
        if (THEMES[i].id === id) return THEMES[i];
      }
      return null;
    }

    // The optional character looks add their character art (or the user's own
    // picture) to the welcome and Hello screen. Every other style leaves the
    // welcome screen as it is.
    function syncWelcomeArt() {
      var el = welcomeEls();
      if (!el.art || !el.artImg) return;
      var t = themeEntry();
      if (t && t.character && t.art) {
        el.artImg.src = lookArtFor(t.id) || ('char-' + t.art);
        el.artImg.alt = t.name + ' character art';
        if (el.artTag) el.artTag.textContent = t.name;
        el.art.hidden = false;
      } else {
        el.art.hidden = true;
        el.artImg.removeAttribute('src');
      }
    }

    function clearWelcomeTimers() {
      for (var i = 0; i < welcome.timers.length; i++) clearTimeout(welcome.timers[i]);
      welcome.timers = [];
    }

    function welcomeHint(show) {
      var el = welcomeEls();
      if (el.hint) el.hint.hidden = !show;
      if (el.input) {
        if (show) el.input.classList.add('invalid');
        else el.input.classList.remove('invalid');
      }
    }

    // Lock the app and show the name screen. The last name is filled in, so one tap gets back in.
    function showWelcome() {
      clearWelcomeTimers();
      welcome.phase = 'name';
      var el = welcomeEls();
      var saved = cleanName(state.profile);
      state.profile = saved;
      if (!el.screen) return;
      el.screen.classList.remove('leaving');
      if (el.hello) { el.hello.hidden = true; el.line.innerHTML = ''; }
      if (el.ask) el.ask.hidden = false;
      if (el.input) el.input.value = saved;
      if (el.heading) el.heading.textContent = saved ? 'Welcome back' : 'Welcome';
      if (el.lead) {
        el.lead.textContent = saved
          ? 'Your last name is ready. Press Unlock Noraway to go in, or type another name.'
          : 'Enter your name to open Noraway. No password and no account.';
      }
      welcomeHint(false);
      syncWelcomeArt();
      document.body.classList.add('locked');
    }

    // Show "Hello <name>" letter by letter on the same screen, hold, then slide the screen away.
    function playHello(name) {
      var el = welcomeEls();
      if (!el.screen) { finishWelcome(); return; }
      welcome.phase = 'hello';
      var chars = Array.from('Hello ' + name);
      var anim = animationsOn();
      var totalStagger = chars.length > 1 ? Math.min(26 * (chars.length - 1), 260) : 0;
      var step = chars.length > 1 ? totalStagger / (chars.length - 1) : 0;
      if (el.ask) el.ask.hidden = true;
      if (el.hello) el.hello.hidden = false;
      if (el.line) {
        el.line.innerHTML = '';
        for (var i = 0; i < chars.length; i++) {
          var span = document.createElement('span');
          span.className = 'hello-ch' + (i >= 6 ? ' name' : '');
          span.textContent = chars[i] === ' ' ? '\u00a0' : chars[i];
          if (anim) span.style.animationDelay = Math.round(i * step) + 'ms';
          el.line.appendChild(span);
        }
      }
      var reveal = anim ? (360 + totalStagger) : 0;
      var hold = 1000;
      var leave = anim ? 320 : 0;
      clearWelcomeTimers();
      welcome.timers.push(setTimeout(function () {
        welcome.phase = 'leaving';
        if (el.screen) el.screen.classList.add('leaving');
        welcome.timers.push(setTimeout(finishWelcome, leave + 30));
      }, reveal + hold));
    }

    // The welcome screen is gone: open the whole app.
    function finishWelcome() {
      clearWelcomeTimers();
      welcome.phase = 'unlocked';
      var el = welcomeEls();
      if (el.screen) el.screen.classList.remove('leaving');
      document.body.classList.remove('locked');
      render();
      playTabIn();
      window.scrollTo(0, 0);
    }

    // Confirm the typed name on the welcome screen. Empty or blank names are refused.
    function submitWelcome() {
      if (welcome.phase !== 'name') return;
      var el = welcomeEls();
      var name = cleanName(el.input ? el.input.value : '');
      if (!name) {
        welcomeHint(true);
        if (el.input) { try { el.input.focus(); } catch (e) { /* ignore */ } }
        return;
      }
      welcomeHint(false);
      if (el.input) el.input.value = name;
      state.profile = name;
      save();
      playHello(name);
    }

    // Log out: lock the app and return to the name screen. Settings stay as they are.
    function logoutWelcome() {
      clearWelcomeTimers();
      if (boost.active) stopBoost(false, true);
      tab = 'crosshair';
      var all = tabsEl.querySelectorAll('button[data-tab]');
      for (var i = 0; i < all.length; i++) {
        all[i].className = all[i].getAttribute('data-tab') === tab ? 'active' : '';
      }
      render();
      showWelcome();
      window.scrollTo(0, 0);
    }

    function initWelcome() {
      var el = welcomeEls();
      if (el.form) el.form.addEventListener('submit', function (ev) {
        ev.preventDefault();
        submitWelcome();
      });
      if (el.input) el.input.addEventListener('input', function () {
        if (el.hint) el.hint.hidden = true;
        el.input.classList.remove('invalid');
      });
      syncWelcomeArt();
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
          '</span><span>' + esc(t.name) + (t.character ? '<em class="theme-look-tag">Character look</em>' : '') + '</span></button>';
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

    function lookHasOwnArt(id) {
      try {
        var b = nativeBridge();
        return !!(b && b.characterArtUrl && b.characterArtUrl(id));
      } catch (e) { return false; }
    }

    // Each character look gets its own picture controls: Choose picture and
    // Reset to default, with the saved picture shown as the preview.
    function characterLooksHtml() {
      var looks = THEMES.filter(function (t) { return t.character && t.art; });
      if (!looks.length) return '';
      return '<div class="look-custom-list"><h3>Character look pictures</h3>' + looks.map(function (t) {
        var custom = lookHasOwnArt(t.id);
        var src = lookArtFor(t.id) || ('char-' + t.art);
        return '<div class="look-custom" data-look="' + esc(t.id) + '">' +
          '<img class="look-custom-thumb" src="' + esc(src) + '" alt="' + esc(t.name) + ' character art">' +
          '<div class="look-custom-body">' +
            '<div class="look-custom-head"><b>' + esc(t.name) + '</b>' +
              (custom ? '<span class="badge good">Your picture</span>' : '') + '</div>' +
            (t.caption ? '<div class="look-custom-cap">' + esc(t.caption) + '</div>' : '') +
            '<div class="look-custom-label">Use my own picture</div>' +
            '<div class="row">' +
              '<button class="btn small primary" type="button" data-art-choose="' + esc(t.id) + '">Choose picture</button>' +
              '<button class="btn small ghost" type="button" data-art-reset="' + esc(t.id) + '"' + (custom ? '' : ' disabled') + '>Reset to default</button>' +
            '</div>' +
            '<div class="look-custom-hint">Picture is saved on this phone and stays after a restart.</div>' +
          '</div>' +
        '</div>';
      }).join('') + '</div>';
    }

    // Clipboard helpers for the theme share code on the Settings tab.
    function settingsCopyText(text, done) {
      var n = nativeBridge();
      if (n && n.copyClipboard) {
        try { n.copyClipboard(text); done(true); return; } catch (e) { /* fall through */ }
      }
      try {
        if (navigator.clipboard && navigator.clipboard.writeText) {
          navigator.clipboard.writeText(text).then(function () { done(true); }, function () { done(false); });
          return;
        }
      } catch (e) { /* ignore */ }
      done(false);
    }

    function settingsReadClipboard(done) {
      var n = nativeBridge();
      if (n && n.readClipboard) {
        try { done(String(n.readClipboard() || '')); return; } catch (e) { /* fall through */ }
      }
      try {
        if (navigator.clipboard && navigator.clipboard.readText) {
          navigator.clipboard.readText().then(function (t) { done(String(t || '')); }, function () { done(''); });
          return;
        }
      } catch (e) { /* ignore */ }
      done('');
    }

    function renderSettings() {
      if (tab !== 'settings') return;
      var s = Number(state.phone.uiScale) || 1;
      var anim = state.theme.animations !== false;
      var seePct = Math.round(clampSeeThrough(state.theme.seeThrough) * 100);
      var profileList = Array.isArray(state.profiles) ? state.profiles : [];
      var activeProfileId = typeof state.activeProfileId === 'string' ? state.activeProfileId : '';
      function phoneThemeName(id) {
        for (var ti = 0; ti < THEMES.length; ti++) if (THEMES[ti].id === id) return THEMES[ti].name;
        return id === 'custom' ? 'Custom' : 'Noraway dark';
      }
      function phoneProfileSummary(p) {
        var cr = p.crosshair || {};
        var shapeName = 'Preset';
        if (cr.selectedId === 'custom') {
          shapeName = shapeLabel((cr.custom && cr.custom.shape) || 'plus');
        } else {
          var list = DATA.crosshairPresets || [];
          for (var pi = 0; pi < list.length; pi++) {
            if (list[pi].id === cr.selectedId) { shapeName = list[pi].name; break; }
          }
        }
        var themeName = phoneThemeName((p.theme && p.theme.style) || 'dark');
        return shapeName + ' · ' + (cr.enabled ? 'crosshair on' : 'crosshair off') + ' · ' + themeName;
      }
      var profilesHtml = '';
      profileList.forEach(function (p) {
        profilesHtml += '<div class="card inset" style="margin-bottom:8px">' +
          '<div class="row between" style="align-items:center"><b>' + esc(p.name) + '</b>' +
          (p.id === activeProfileId ? '<span class="badge good">Loaded</span>' : '') + '</div>' +
          '<p class="small" style="margin:4px 0 8px">' + esc(phoneProfileSummary(p)) + '</p>' +
          '<div class="row"><button class="btn small primary" type="button" data-profile-load="' + esc(p.id) + '">Load</button>' +
          '<button class="btn small ghost" type="button" data-profile-delete="' + esc(p.id) + '">Delete</button></div>' +
        '</div>';
      });
      if (!profilesHtml) profilesHtml = '<div class="note">No saved profiles yet. Set up a crosshair and UI colour style, type a name below and tap Save current as profile.</div>';
      view.innerHTML =
        '<div class="card">' +
          '<div class="card-h"><h2>Your name</h2><span class="badge">Saved on phone</span></div>' +
          '<p>Noraway asks for your name when it opens. Change it here, or log out to go back to the welcome screen. No password and no account.</p>' +
          '<div class="field"><label for="profileName">Your name</label><input id="profileName" type="text" maxlength="' + NAME_MAX + '" placeholder="Your name" value="' + esc(state.profile || '') + '" autocomplete="off" autocapitalize="words" spellcheck="false"></div>' +
          '<div class="welcome-hint" id="profileHint" role="alert" hidden>Enter a name first. It cannot be empty.</div>' +
          '<div class="row"><button class="btn primary" id="profileSave" type="button">Save name</button><button class="btn" id="profileLogout" type="button">Log out</button></div>' +
          '<p class="small">The name stays on this phone only and is never sent anywhere.</p>' +
        '</div>' +
        '<div class="card">' +
          '<div class="card-h"><h2>UI colour style</h2><span class="badge" id="styleBadge">' + esc(themeStyleName()) + '</span></div>' +
          '<p>Pick a style. All 15 colour styles, the four optional character looks and the custom one change every tab, card, button and badge at once. The character looks also draw their art as a soft background on every screen, plus the welcome and Hello screen. Each character look can use your own picture. The style is saved and comes back after a restart.</p>' +
          '<div class="theme-grid" id="themeGrid">' + themeGridHtml() + '</div>' +
          characterLooksHtml() +
          customPickerHtml() +
          '<div class="slider-row"><div class="lab"><span>Background see-through</span><b id="valSeeThrough">' + seePct + '%</b></div>' +
          '<input id="seeThrough" type="range" min="0" max="100" step="1" value="' + seePct + '" aria-label="Background see-through"></div>' +
          '<p class="small">0% keeps cards, panels and bars solid, as today. Higher values let the character art show through them on every screen. Text stays solid, and a soft tint stays behind it so labels and controls stay easy to read.</p>' +
        '</div>' +
        '<div class="card">' +
          '<div class="card-h"><h2>Share theme code</h2><span class="badge">PC and phone</span></div>' +
          '<p class="small">Copy theme code makes a short NAWT1-… text from your current UI colour style, custom colours, animation switch and background see-through amount. Paste a code from a friend or from the PC build and tap Apply theme code. No server is used.</p>' +
          '<div class="share-box">' +
            '<div class="field"><label for="themeShareCode">Theme share code</label>' +
            '<input type="text" id="themeShareCode" placeholder="NAWT1-…" value="" autocomplete="off" autocapitalize="off" spellcheck="false"></div>' +
            '<div class="row"><button class="btn" id="themeShareCopy" type="button">Copy theme code</button>' +
            '<button class="btn" id="themeSharePaste" type="button">Paste</button>' +
            '<button class="btn primary" id="themeShareApply" type="button">Apply theme code</button></div>' +
            '<p class="small">A crosshair code (NAW1-…) goes in the Crosshair tab. A wrong or damaged code says why in plain words and changes nothing.</p>' +
          '</div>' +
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
          '<div class="card-h"><h2>Profiles</h2><span class="badge">' + profileList.length + ' saved</span></div>' +
          '<p class="small">A profile saves your crosshair and UI colour style. Tap Load to switch both at once. On Windows, Noraway also loads a profile by itself when a game starts. Android does not let an app see which game is in front, so on the phone you pick the profile here.</p>' +
          '<div id="phoneProfiles">' + profilesHtml + '</div>' +
          '<div class="field"><label for="phoneProfileName">Profile name</label><input id="phoneProfileName" type="text" maxlength="32" placeholder="For example Valorant" autocomplete="off" autocapitalize="words" spellcheck="false"></div>' +
          '<div class="row"><button class="btn primary" id="phoneProfileSave" type="button">Save current as profile</button></div>' +
        '</div>' +
        '<div class="card">' +
          '<div class="card-h"><h2>Reset</h2></div>' +
          '<p>Remove the saved crosshair and settings on this phone and go back to the defaults from the PC core.</p>' +
          '<button class="btn" id="resetState">Reset saved settings</button>' +
        '</div>' +
        '<div class="note">Honest limits on the phone: the crosshair overlay, custom editor, touch tester, UI scaling, colour styles and the phone optimizer are real. The game priority optimizer needs the PC build. Noraway asks only for the "Display over other apps" permission, which the crosshair overlay needs.</div>';

      var pn = document.getElementById('profileName');
      var ph = document.getElementById('profileHint');
      function saveProfileName() {
        var name = cleanName(pn.value);
        if (!name) {
          if (ph) ph.hidden = false;
          pn.classList.add('invalid');
          try { pn.focus(); } catch (e) { /* ignore */ }
          return;
        }
        state.profile = name;
        pn.value = name;
        if (ph) ph.hidden = true;
        pn.classList.remove('invalid');
        save();
        toast('Name saved.');
      }
      pn.addEventListener('input', function () {
        if (ph) ph.hidden = true;
        pn.classList.remove('invalid');
      });
      pn.addEventListener('keydown', function (ev) {
        if (ev.key === 'Enter') { ev.preventDefault(); saveProfileName(); }
      });
      document.getElementById('profileSave').addEventListener('click', saveProfileName);
      document.getElementById('profileLogout').addEventListener('click', function () {
        logoutWelcome();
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
      var artChoose = view.querySelectorAll('[data-art-choose]');
      for (var ac = 0; ac < artChoose.length; ac++) {
        artChoose[ac].addEventListener('click', function (ev) {
          var look = ev.currentTarget.getAttribute('data-art-choose');
          var b = nativeBridge();
          if (!b || !b.chooseCharacterArt) {
            toast('Choosing a picture works in the Android app.');
            return;
          }
          try { b.chooseCharacterArt(look); } catch (e) { toast('Could not open the file picker.'); }
        });
      }
      var artReset = view.querySelectorAll('[data-art-reset]');
      for (var ar = 0; ar < artReset.length; ar++) {
        artReset[ar].addEventListener('click', function (ev) {
          var look = ev.currentTarget.getAttribute('data-art-reset');
          var b = nativeBridge();
          try { if (b && b.resetCharacterArt) b.resetCharacterArt(look); } catch (e) { /* ignore */ }
          applyTheme();
          syncWelcomeArt();
          renderSettings();
          toast('Default picture restored.');
        });
      }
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
      var seeSlider = document.getElementById('seeThrough');
      if (seeSlider) seeSlider.addEventListener('input', function () {
        state.theme.seeThrough = clampSeeThrough(Number(seeSlider.value) / 100);
        var seeLab = document.getElementById('valSeeThrough');
        if (seeLab) seeLab.textContent = Math.round(state.theme.seeThrough * 100) + '%';
        applyTheme();
        save();
      });
      var sc = document.getElementById('uiScale');
      sc.addEventListener('input', function () {
        state.phone.uiScale = Number(sc.value);
        document.getElementById('valScale').textContent = fmt(sc.value, 2);
        document.getElementById('scaleBadge').textContent = Math.round(state.phone.uiScale * 100) + '%';
        applyScale();
        save();
      });
      function applyPhoneThemeShare(text) {
        try {
          var t = themeFromShareCode(text);
          state.theme = {
            style: t.style,
            custom: Object.assign({}, CUSTOM_DEFAULTS, t.custom),
            animations: t.animations,
            seeThrough: t.seeThrough
          };
          applyTheme();
          save();
          renderSettings();
          toast('Theme applied from the share code.');
        } catch (err) {
          toast((err && err.message) ? err.message : 'That theme code is not valid.');
        }
      }
      var tcopy = document.getElementById('themeShareCopy');
      var tpaste = document.getElementById('themeSharePaste');
      var tapply = document.getElementById('themeShareApply');
      if (tcopy) tcopy.addEventListener('click', function () {
        var code = themeShareCodeFromState(state.theme);
        var box = document.getElementById('themeShareCode');
        if (box) { box.value = code; try { box.focus(); box.select(); } catch (e) { /* ignore */ } }
        settingsCopyText(code, function (ok) {
          toast(ok ? 'Theme share code copied. Paste it on the PC or phone.' : 'Theme code is in the box. Long-press to copy it.');
        });
      });
      if (tpaste) tpaste.addEventListener('click', function () {
        var box = document.getElementById('themeShareCode');
        settingsReadClipboard(function (text) {
          var clean = String(text || '').trim();
          if (!clean) { toast('The clipboard is empty or not readable. Long-press the box and paste by hand.'); return; }
          if (box) box.value = clean;
          toast('Theme code pasted. Tap Apply theme code.');
        });
      });
      if (tapply) tapply.addEventListener('click', function () {
        var box = document.getElementById('themeShareCode');
        var typed = box ? box.value.trim() : '';
        if (typed) { applyPhoneThemeShare(typed); return; }
        settingsReadClipboard(function (text) {
          var clean = String(text || '').trim();
          if (!clean) { toast('The box is empty. Tap Paste to read the clipboard, or long-press the box and paste.'); return; }
          if (box) box.value = clean;
          applyPhoneThemeShare(clean);
        });
      });

      var plist = document.getElementById('phoneProfiles');
      if (plist) plist.addEventListener('click', function (ev) {
        var t = ev.target;
        if (!t || !t.closest) return;
        var lb = t.closest('[data-profile-load]');
        if (lb) {
          var lid = lb.getAttribute('data-profile-load');
          var found = null;
          var all = Array.isArray(state.profiles) ? state.profiles : [];
          for (var pi = 0; pi < all.length; pi++) if (all[pi].id === lid) { found = all[pi]; break; }
          if (!found) { toast('That profile no longer exists.'); return; }
          // Phone overlay sizes are device settings, so they stay the same.
          var portrait = state.crosshair.overlayScalePortrait;
          var landscape = state.crosshair.overlayScaleLandscape;
          var cr = JSON.parse(JSON.stringify(found.crosshair || {}));
          cr.overlayScalePortrait = clampOverlayScale(portrait);
          cr.overlayScaleLandscape = clampOverlayScale(landscape);
          cr.custom = cr.custom || {};
          cr.enabled = !!cr.enabled;
          if (cr.selectedId !== 'custom') {
            var known = false;
            var presetsNow = DATA.crosshairPresets || [];
            for (var pk = 0; pk < presetsNow.length; pk++) if (presetsNow[pk].id === cr.selectedId) { known = true; break; }
            if (!known) cr.selectedId = 'custom';
          }
          state.crosshair = cr;
          previewMode = ['game', 'dark', 'bright'].indexOf(cr.preview) >= 0 ? cr.preview : 'game';
          var pt = found.theme || {};
          state.theme = {
            style: typeof pt.style === 'string' ? pt.style : 'dark',
            custom: Object.assign({}, CUSTOM_DEFAULTS, pt.custom || {}),
            animations: pt.animations !== false,
            seeThrough: clampSeeThrough(pt.seeThrough)
          };
          state.activeProfileId = found.id;
          applyTheme();
          save();
          syncOverlay();
          renderSettings();
          toast('Profile loaded: ' + found.name + '.');
          return;
        }
        var db = t.closest('[data-profile-delete]');
        if (db) {
          var did = db.getAttribute('data-profile-delete');
          state.profiles = (Array.isArray(state.profiles) ? state.profiles : []).filter(function (p) { return p.id !== did; });
          if (state.activeProfileId === did) state.activeProfileId = '';
          save();
          renderSettings();
          toast('Profile deleted.');
        }
      });
      var psave = document.getElementById('phoneProfileSave');
      if (psave) psave.addEventListener('click', function () {
        var input = document.getElementById('phoneProfileName');
        var raw = input ? String(input.value || '').trim().replace(/\s+/g, ' ') : '';
        var name = Array.from(raw).slice(0, 32).join('').trim();
        if (!name) {
          toast('Type a profile name first.');
          if (input) { try { input.focus(); } catch (e) { /* ignore */ } }
          return;
        }
        if (!Array.isArray(state.profiles)) state.profiles = [];
        var existing = -1;
        for (var pi = 0; pi < state.profiles.length; pi++) {
          if (String(state.profiles[pi].name).toLowerCase() === name.toLowerCase()) { existing = pi; break; }
        }
        var id = existing >= 0 ? state.profiles[existing].id : ('profile-' + Date.now().toString(36) + '-' + Math.floor(Math.random() * 46656).toString(36));
        var cross = JSON.parse(JSON.stringify(state.crosshair));
        delete cross.overlayScalePortrait;
        delete cross.overlayScaleLandscape;
        var prof = {
          id: id,
          name: name,
          crosshair: cross,
          theme: {
            style: state.theme.style,
            custom: Object.assign({}, CUSTOM_DEFAULTS, state.theme.custom || {}),
            animations: state.theme.animations !== false,
            seeThrough: clampSeeThrough(state.theme.seeThrough)
          }
        };
        if (existing >= 0) state.profiles[existing] = prof; else state.profiles.push(prof);
        state.activeProfileId = id;
        save();
        renderSettings();
        toast('Profile saved: ' + name + '.');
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

  return {
    initWelcome: initWelcome,
    showWelcome: showWelcome,
    syncWelcomeArt: syncWelcomeArt,
    renderSettings: renderSettings
  };
};
