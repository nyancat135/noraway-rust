/* Noraway for Android - in-app updates.
 *
 * Loaded after app.js. It adds the update bar above every tab and an App update
 * card on the Settings tab. The native bridge (MainActivity) checks GitHub
 * Releases, downloads the APK and opens Android's install screen.
 */
(function () {
  'use strict';

  var APP_VERSION = '1.4';
  var RELEASE_VERSION = (typeof window.NORAWAY_RELEASE_VERSION === 'string' && window.NORAWAY_RELEASE_VERSION.trim())
    ? window.NORAWAY_RELEASE_VERSION.trim().replace(/^v/i, '') : '0.2.34';
  var UPDATE_API = 'https://api.github.com/repos/nyancat135/noraway-rust/releases/latest';
  var CHECK_MS = 24 * 60 * 60 * 1000;
  var view = document.getElementById('view');
  var bannerEl = document.getElementById('updateBanner');
  var tabsEl = document.getElementById('tabs');
  var update = { phase: 'idle', info: null, progress: 0, total: 0, error: '', downloadedPath: '', lastCheck: 0, dismissed: false };

  try {
    update.lastCheck = Number(localStorage.getItem('noraway-update-last')) || 0;
    update.dismissed = localStorage.getItem('noraway-update-dismissed') === '1';
  } catch (e) { /* storage can be off */ }

  function savePrefs() {
    try {
      localStorage.setItem('noraway-update-last', String(update.lastCheck));
      localStorage.setItem('noraway-update-dismissed', update.dismissed ? '1' : '0');
    } catch (e) { /* ignore */ }
  }

  function nativeBridge() {
    return (typeof window.Noraway !== 'undefined' && window.Noraway) ? window.Noraway : null;
  }

  function esc(v) {
    return String(v == null ? '' : v)
      .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;').replace(/'/g, '&#39;');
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

  function cleanVersion(v) {
    var t = String(v == null ? '' : v).trim().replace(/^v/i, '');
    return t.split('-')[0].split('+')[0];
  }

  function compareVersions(a, b) {
    var x = cleanVersion(a).split('.'), y = cleanVersion(b).split('.');
    var n = Math.max(x.length, y.length);
    for (var i = 0; i < n; i++) {
      var xv = parseInt(x[i] || '0', 10) || 0, yv = parseInt(y[i] || '0', 10) || 0;
      if (xv !== yv) return xv < yv ? -1 : 1;
    }
    return 0;
  }

  function percent() {
    if (!update.total) return 0;
    return Math.max(0, Math.min(100, Math.round(update.progress * 100 / update.total)));
  }

  function updateStatus() {
    if (update.phase === 'checking') return { text: 'Checking GitHub for the newest release…', cls: '', badge: 'Checking', badgeCls: '' };
    if (update.phase === 'uptodate') {
      return { text: 'You are up to date. Version ' + (update.info ? update.info.latest : RELEASE_VERSION) + ' is the newest release.', cls: 'good', badge: 'Up to date', badgeCls: 'good' };
    }
    if (update.phase === 'available') {
      if (update.error) return { text: 'Update failed: ' + update.error + ' You still have release ' + RELEASE_VERSION + '. Press Update now to try again.', cls: 'warn', badge: 'Update available', badgeCls: 'warn' };
      var latest = update.info ? update.info.latest : '';
      return { text: 'New version ' + latest + ' is available. You have release ' + RELEASE_VERSION + '. Press Update now: Noraway downloads the APK and opens Android\'s install screen.', cls: 'warn', badge: 'Update available', badgeCls: 'warn' };
    }
    if (update.phase === 'downloading') {
      var pct = percent();
      return { text: 'Downloading the update… ' + (update.total ? pct + '% (' + update.progress + ' of ' + update.total + ' bytes)' : (update.progress + ' bytes so far')) + '. Android opens the install screen when the download is done.', cls: '', badge: 'Downloading ' + pct + '%', badgeCls: '' };
    }
    if (update.phase === 'installing') return { text: 'Update downloaded. Opening Android\'s install screen. Tap Install there to finish; Android restarts Noraway with the new version.', cls: 'good', badge: 'Installing', badgeCls: 'good' };
    if (update.phase === 'needPermission') return { text: 'Android needs your permission to install updates. Tap Open permission, turn on "Allow from this source", come back and tap Install update again.', cls: 'warn', badge: 'Permission needed', badgeCls: 'warn' };
    if (update.phase === 'failed') return { text: 'Could not check for updates. ' + (update.error || 'The check failed.') + ' Noraway is not claiming that you are up to date.', cls: 'warn', badge: 'Could not check', badgeCls: 'warn' };
    return { text: 'Noraway checks GitHub for a new release at most once a day. Release ' + RELEASE_VERSION + ' is installed.', cls: '', badge: 'Idle', badgeCls: '' };
  }

  function updateButtonsHtml(prefix) {
    var p = update.phase;
    if (p === 'checking') return '<button class="btn" disabled>Checking…</button>';
    if (p === 'available') {
      return '<button class="btn primary" id="' + prefix + 'Update">Update now</button>' +
        '<button class="btn ghost" id="' + prefix + 'Check">Check again</button>';
    }
    if (p === 'downloading') return '<button class="btn" disabled>Downloading…</button>';
    if (p === 'installing') return '<button class="btn" disabled>Opening install screen…</button>';
    if (p === 'needPermission') {
      return '<button class="btn primary" id="' + prefix + 'Permission">Open permission</button>' +
        '<button class="btn" id="' + prefix + 'Install">Install update</button>';
    }
    return '<button class="btn" id="' + prefix + 'Check">' + (p === 'failed' ? 'Try check again' : 'Check for updates') + '</button>';
  }

  function bindUpdateButtons(root, prefix) {
    if (!root) return;
    function on(id, fn) { var b = root.querySelector('#' + prefix + id); if (b) b.addEventListener('click', fn); }
    on('Check', function () { checkForUpdate(true); });
    on('Update', function () { startUpdate(); });
    on('Permission', function () {
      var n = nativeBridge();
      if (n && n.openInstallPermission) { try { n.openInstallPermission(); } catch (e) { /* ignore */ } }
    });
    on('Install', function () { installDownloadedUpdate(); });
    on('Later', function () {
      update.dismissed = true;
      savePrefs();
      renderBanner();
    });
  }

  function bannerVisible() {
    return (update.phase === 'available' || update.phase === 'downloading' || update.phase === 'installing' || update.phase === 'needPermission') && !update.dismissed;
  }

  function renderBanner() {
    if (!bannerEl) return;
    if (!bannerVisible()) { bannerEl.innerHTML = ''; return; }
    var st = updateStatus();
    var info = update.info || {};
    var title = 'Noraway ' + (info.latest || '') + ' is ready — you have release ' + RELEASE_VERSION;
    var later = (update.phase === 'available') ? '<button class="btn ghost" id="updBannerLater">Later</button>' : '';
    bannerEl.innerHTML =
      '<div class="update-bar ' + (st.cls || '') + '">' +
        '<div class="update-bar-head"><span class="badge ' + st.badgeCls + ' pulse">' + esc(st.badge) + '</span>' +
          '<b>' + esc(title) + '</b></div>' +
        '<div class="small">' + esc(st.text) + '</div>' +
        '<div class="row">' + updateButtonsHtml('updBanner') + later + '</div>' +
      '</div>';
    bindUpdateButtons(bannerEl, 'updBanner');
  }

  function settingsActive() {
    var b = document.querySelector('#tabs button.active');
    return !!(b && b.getAttribute('data-tab') === 'settings');
  }

  function updateCardHtml() {
    var st = updateStatus();
    return '<div class="card" id="updCard">' +
      '<div class="card-h"><h2>App update</h2><span class="badge ' + st.badgeCls + '" id="updCardBadge">' + esc(st.badge) + '</span></div>' +
      '<p>Current app: <b>Noraway ' + esc(APP_VERSION) + '</b> · release ' + esc(RELEASE_VERSION) + '. Noraway asks GitHub Releases for the newest version at most once a day. Update now downloads the APK and opens Android\'s own install screen; Android asks you to confirm the install.</p>' +
      '<div class="note ' + st.cls + '" id="updCardStatus">' + esc(st.text) + '</div>' +
      '<div class="row">' + updateButtonsHtml('updCard') + '</div>' +
      '<p class="small">Updates use the internet permission and, on Android 8 and newer, permission to install unknown apps for Noraway. The permission switch opens in Android settings. Noraway does not install anything without your confirmation.</p>' +
    '</div>';
  }

  function patchTexts() {
    if (!view) return;
    var ps = view.querySelectorAll('p.small');
    for (var i = 0; i < ps.length; i++) {
      if (ps[i].textContent.indexOf('has no internet permission') >= 0) {
        ps[i].textContent = 'Settings are saved on this phone only. They do not go to a server. Noraway uses the internet only to check GitHub Releases for updates and to download a new APK.';
      }
    }
    var notes = view.querySelectorAll('.note');
    for (var j = 0; j < notes.length; j++) {
      if (notes[j].textContent.indexOf('Noraway asks only for the "Display over other apps" permission') >= 0) {
        notes[j].textContent = 'Honest limits on the phone: the crosshair overlay, custom editor, presets view, touch tester, controller check, UI scaling, colour styles, in-app updates and the phone optimizer are real. Sending keys or mouse clicks to other apps (macros, triggers, F10 stop) and the game priority optimizer need the PC build. Noraway asks for "Display over other apps" for the crosshair overlay, the internet for update checks and downloads, and "Install unknown apps" only when you install an update.';
      }
    }
    var active = document.querySelector('#tabs button.active');
    if (active && active.getAttribute('data-tab') === 'credits') {
      var badges = view.querySelectorAll('.badge');
      for (var k = 0; k < badges.length; k++) {
        if (badges[k].textContent.trim() === 'Rust core · MIT') {
          badges[k].textContent = 'v' + APP_VERSION + ' · release ' + RELEASE_VERSION;
        }
      }
    }
  }

  function ensureSettingsCard() {
    if (!settingsActive() || !view) return;
    if (!document.getElementById('updCard')) {
      view.insertAdjacentHTML('beforeend', updateCardHtml());
    }
    var card = document.getElementById('updCard');
    bindUpdateButtons(card, 'updCard');
  }

  function rebuildSettingsCard() {
    if (!settingsActive() || !view) return;
    var old = document.getElementById('updCard');
    if (old && old.parentNode) old.parentNode.removeChild(old);
    view.insertAdjacentHTML('beforeend', updateCardHtml());
    bindUpdateButtons(document.getElementById('updCard'), 'updCard');
  }

  function liveUpdateSettings() {
    if (!settingsActive()) return;
    var st = updateStatus();
    var box = document.getElementById('updCardStatus');
    var bd = document.getElementById('updCardBadge');
    if (box) { box.className = 'note ' + st.cls; box.innerHTML = esc(st.text); }
    if (bd) { bd.className = 'badge ' + st.badgeCls; bd.textContent = st.badge; }
  }

  function refresh(full) {
    renderBanner();
    if (full) rebuildSettingsCard();
    else liveUpdateSettings();
  }

  function onChecked(res) {
    update.lastCheck = Date.now();
    if (res && res.ok) {
      update.info = res;
      update.error = '';
      if (res.available) {
        update.phase = 'available';
        update.dismissed = false;
      } else {
        update.phase = 'uptodate';
      }
    } else {
      update.phase = 'failed';
      update.error = (res && res.error) ? res.error : 'The check failed.';
    }
    savePrefs();
    refresh(true);
  }

  function checkForUpdate(manual) {
    if (update.phase === 'checking' || update.phase === 'downloading' || update.phase === 'installing') return;
    update.phase = 'checking';
    update.error = '';
    refresh(true);
    if (manual) toast('Checking GitHub Releases for updates…');
    var n = nativeBridge();
    if (n && n.checkForUpdate) {
      try { n.checkForUpdate(RELEASE_VERSION); } catch (e) {
        onChecked({ ok: false, error: 'The app could not start the update check.' });
      }
      return;
    }
    // Browser preview: ask GitHub directly. The phone app uses the native bridge.
    if (typeof fetch !== 'function') {
      onChecked({ ok: false, error: 'This browser cannot check for updates.' });
      return;
    }
    fetch(UPDATE_API, { headers: { 'Accept': 'application/vnd.github+json' } })
      .then(function (r) {
        if (!r.ok) throw new Error(r.status === 403 || r.status === 429 ? 'GitHub refused the update check for now (rate limit). Try again later.' : ('GitHub answered with error ' + r.status + '.'));
        return r.json();
      })
      .then(function (rel) {
        var latest = cleanVersion(rel && rel.tag_name);
        if (!latest) throw new Error('GitHub sent a release without a usable version.');
        var assets = (rel && rel.assets) || [];
        var apk = null;
        for (var i = 0; i < assets.length; i++) {
          if (/\.apk$/i.test(assets[i].name || '')) { apk = assets[i]; break; }
        }
        onChecked({
          ok: true, latest: latest, current: RELEASE_VERSION,
          available: compareVersions(latest, RELEASE_VERSION) > 0,
          tag: rel.tag_name || '', htmlUrl: rel.html_url || '', notes: rel.body || '',
          assetName: apk ? apk.name : '', assetUrl: apk ? apk.browser_download_url : '', size: apk ? (apk.size || 0) : 0
        });
      })
      .catch(function (e) { onChecked({ ok: false, error: (e && e.message) ? e.message : 'Could not reach GitHub.' }); });
  }

  function startUpdate() {
    if (update.phase === 'downloading' || update.phase === 'installing') return;
    var info = update.info;
    if (!info || !info.assetUrl) {
      update.phase = 'available';
      update.error = 'This release has no APK file to install.';
      refresh(true);
      return;
    }
    var n = nativeBridge();
    if (!n || !n.downloadUpdate) {
      update.phase = 'available';
      update.error = 'Downloading and installing work in the Noraway Android app. Open this page there to update.';
      refresh(true);
      return;
    }
    update.phase = 'downloading';
    update.progress = 0;
    update.total = Number(info.size) || 0;
    update.error = '';
    update.dismissed = false;
    savePrefs();
    refresh(true);
    try { n.downloadUpdate(info.assetUrl, info.assetName || 'Noraway-android-update.apk'); } catch (e) {
      update.phase = 'available';
      update.error = 'The app could not start the download.';
      refresh(true);
    }
  }

  function installDownloadedUpdate() {
    var n = nativeBridge();
    if (!n || !n.installUpdate) return;
    if (!update.downloadedPath) {
      update.phase = 'available';
      update.error = 'The update file is not ready. Press Update now to download it again.';
      refresh(true);
      return;
    }
    update.phase = 'installing';
    refresh(true);
    try { n.installUpdate(update.downloadedPath); } catch (e) {
      update.phase = 'needPermission';
      refresh(true);
    }
  }

  window.onNativeUpdateInstalling = function () {
    update.phase = 'installing';
    update.error = '';
    refresh(true);
  };

  window.onNativeUpdateCheck = function (json) {
    var res = null;
    try { res = typeof json === 'string' ? JSON.parse(json) : json; } catch (e) { res = null; }
    onChecked(res && res.ok ? res : { ok: false, error: (res && res.error) ? res.error : 'GitHub sent an answer Noraway could not read.' });
  };

  window.onNativeUpdateProgress = function (done, total) {
    update.progress = Number(done) || 0;
    update.total = Number(total) || update.total;
    update.phase = 'downloading';
    refresh(false);
  };

  window.onNativeUpdateDownloaded = function (path) {
    update.downloadedPath = String(path || '');
    installDownloadedUpdate();
  };

  window.onNativeUpdateNeedPermission = function () {
    update.phase = 'needPermission';
    refresh(true);
    toast('Allow "Install unknown apps" for Noraway, then tap Install update again.');
  };

  window.onNativeUpdateError = function (msg) {
    update.phase = update.info && update.info.available ? 'available' : 'failed';
    update.error = String(msg || 'The update failed.');
    refresh(true);
    toast(update.error);
  };

  if (view) {
    new MutationObserver(function () {
      patchTexts();
      ensureSettingsCard();
    }).observe(view, { childList: true });
  }
  if (tabsEl) {
    tabsEl.addEventListener('click', function () {
      setTimeout(function () { patchTexts(); ensureSettingsCard(); renderBanner(); }, 0);
    });
  }

  patchTexts();
  ensureSettingsCard();
  renderBanner();
  if (!update.lastCheck || Date.now() - update.lastCheck >= CHECK_MS) checkForUpdate(false);
})();
