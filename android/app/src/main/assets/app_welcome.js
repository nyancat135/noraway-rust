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

    // The two optional character looks add their character art to the welcome
    // and Hello screen. Every other style leaves the welcome screen as it is.
    function syncWelcomeArt() {
      var el = welcomeEls();
      if (!el.art || !el.artImg) return;
      var t = themeEntry();
      if (t && t.character && t.art) {
        el.artImg.src = 'char-' + t.art;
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

    function renderSettings() {
      if (tab !== 'settings') return;
      var s = Number(state.phone.uiScale) || 1;
      var anim = state.theme.animations !== false;
      var seePct = Math.round(clampSeeThrough(state.theme.seeThrough) * 100);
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
          '<p>Pick a style. All 15 colour styles, the two optional character looks and the custom one change every tab, card, button and badge at once. The two character looks also draw their art as a soft background on every screen, plus the welcome and Hello screen. The style is saved and comes back after a restart.</p>' +
          '<div class="theme-grid" id="themeGrid">' + themeGridHtml() + '</div>' +
          customPickerHtml() +
          '<div class="slider-row"><div class="lab"><span>Background see-through</span><b id="valSeeThrough">' + seePct + '%</b></div>' +
          '<input id="seeThrough" type="range" min="0" max="100" step="1" value="' + seePct + '" aria-label="Background see-through"></div>' +
          '<p class="small">0% keeps cards, panels and bars solid, as today. Higher values let the character art show through them on every screen. Text stays solid, and a soft tint stays behind it so labels and controls stay easy to read.</p>' +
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
    renderSettings: renderSettings
  };
};
