/* Noraway for Android - Tester and Credits screens. Loaded before app.js;
 * app.js runs the function in its own scope so these screens share its view
 * and helpers.
 */
window.NORAWAY_MISC_SRC = function () {
  // ---------- Tester tab ----------

    var tester = { events: 0, marks: [], x: 0, y: 0, active: 0, lastAt: 0 };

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
          '<div class="small" id="stLast">Touch and drag on the pad to measure the touch rate.</div>' +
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
          tester.lastAt = Date.now();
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
        pad.addEventListener('pointerdown', function (ev) {
          tester.active += 1;
          try { pad.setPointerCapture(ev.pointerId); } catch (e) {}
          onMove(ev);
        });
        // Count moves while a finger is down (or a mouse / pen points), even when
        // the phone reports zero pressure for the touch.
        pad.addEventListener('pointermove', function (ev) {
          if (tester.active > 0 || ev.buttons || ev.pointerType === 'mouse' || ev.pointerType === 'pen') onMove(ev);
        });
        pad.addEventListener('pointerup', function () { tester.active = Math.max(0, tester.active - 1); updateTesterStats(); });
        pad.addEventListener('pointercancel', function () { tester.active = Math.max(0, tester.active - 1); updateTesterStats(); });
      }
      updateTesterStats();
    }

    function updateTesterStats() {
      var now = Date.now();
      while (tester.marks.length && now - tester.marks[0] > 1000) tester.marks.shift();
      var e = document.getElementById('stEvents');
      if (!e) return;
      e.textContent = String(tester.events);
      // Real touch points per second over the last second; drops back to 0
      // about a second after the last finger lifts.
      document.getElementById('stRate').textContent = String(tester.marks.length);
      document.getElementById('stFingers').textContent = String(tester.active);
      var last = document.getElementById('stLast');
      if (!tester.events) {
        last.textContent = 'Touch and drag on the pad to measure the touch rate (touch points per second). Raw mouse and keyboard report rates are on the PC build.';
      } else if (!tester.marks.length && tester.active === 0 && now - tester.lastAt > 2500) {
        last.textContent = 'No touch for a few seconds. Touch and drag on the pad to measure again.';
      } else {
        last.textContent = 'Last point: x ' + tester.x + ' · y ' + tester.y;
      }
    }

    // Refresh the touch rate four times a second while the Tester tab is open,
    // so the rate drops back to 0 after a finger lifts (it does nothing on
    // other tabs).
    setInterval(updateTesterStats, 250);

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
