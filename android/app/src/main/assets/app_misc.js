/* Noraway for Android - Tester and Credits screens. Loaded before app.js;
 * app.js runs the function in its own scope so these screens share its view
 * and helpers.
 */
window.NORAWAY_MISC_SRC = function () {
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

  return {
    renderTester: renderTester,
    renderCredits: renderCredits
  };
};
