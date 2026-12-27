/* Noraway for Android - Crosshair and Optimizer screens.
 * app.js runs this source inside its own scope (window.NORAWAY_SCREENS_SRC),
 * so these screens share the state and helpers of app.js.
 */
window.NORAWAY_SCREENS_SRC = function () {
  function renderCrosshair() {
    refreshOverlayAllowed();
    var cfg = activeCrosshair();
    var c = state.crosshair;
    var mode = previewMode;
    var presets = DATA.crosshairPresets || [];
    var galleryItems = DATA.crosshairGallery || [];
    // Only the shapes and colours that really occur in the preset list.
    var usedShapes = [];
    var usedColors = [];
    presets.forEach(function (p) {
      var pc = p.config || {};
      var sh = pc.shape || 'plus';
      if (usedShapes.indexOf(sh) < 0) usedShapes.push(sh);
      if (pc.color && usedColors.indexOf(pc.color) < 0) usedColors.push(pc.color);
    });
    if (gallery.shape !== 'all' && usedShapes.indexOf(gallery.shape) < 0) gallery.shape = 'all';
    if (gallery.color !== 'all' && !usedColors.some(function (col) { return String(col).toLowerCase() === gallery.color; })) gallery.color = 'all';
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
      if (OPACITY_KEYS.indexOf(key) >= 0 && cfg[key] == null) v = 1;
      if (key === 'scale' && cfg[key] == null) v = 1;
      var hide = !sliderRelevant(key, cfg.shape || 'plus', !!cfg.dot, !!cfg.outline);
      var shown = OPACITY_KEYS.indexOf(key) >= 0 ? opacityPct(v) : fmt(v, step < 1 ? 2 : 0);
      return '<div class="slider-row" data-slider="' + key + '"' + (hide ? ' hidden' : '') + '><div class="lab"><span>' + esc(label) + '</span><b id="val-' + key + '">' + shown + '</b></div>' +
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
        '<div class="row between"><span class="badge ' + (c.enabled ? 'good pulse' : '') + '" id="crOverlayBadge">' + (c.enabled ? 'Overlay ON' : 'Overlay OFF') + '</span>' +
        '<span class="small" id="crOverlayInfo">' + esc(shapeLabel(cfg.shape)) + ' · ' + esc(String(cfg.color || '').toUpperCase()) + ' · ' + Math.round((cfg.opacity == null ? 1 : Number(cfg.opacity)) * 100) + '%</span></div>';
    }

    var customCfg = state.crosshair.custom || {};
    var presetTiles = '<button class="preset-tile' + (c.selectedId === 'custom' ? ' on' : '') + '" data-id="custom" data-custom="1">' +
      '<canvas width="152" height="152" data-tile="custom"></canvas><span class="nm">Custom crosshair</span>' +
      '<span class="meta">' + esc(shapeLabel(customCfg.shape || 'plus')) + ' · Your values</span></button>';
    presets.forEach(function (p) {
      var pc = p.config || {};
      var pshape = pc.shape || 'plus';
      var pcol = pc.color || '';
      presetTiles += '<button class="preset-tile' + (c.selectedId === p.id ? ' on' : '') + '" data-id="' + esc(p.id) + '"' +
        ' data-name="' + esc(p.name) + '" data-shape="' + esc(pshape) + '" data-pcolor="' + esc(String(pcol).toLowerCase()) + '">' +
        '<canvas width="152" height="152" data-tile="' + esc(p.id) + '"></canvas>' +
        '<span class="nm">' + esc(p.name) + '</span>' +
        '<span class="meta">' + esc(shapeLabel(pshape)) + ' · ' + esc(String(pcol).toUpperCase()) + '</span></button>';
    });

    // Gallery: 12 ready-made designs with a small picture preview each. One tap
    // copies the design into the custom editor and onto the live crosshair.
    var galleryTiles = '';
    galleryItems.forEach(function (g) {
      var gc = g.config || {};
      var gOn = c.selectedId === 'custom' && JSON.stringify(customCfg) === JSON.stringify(gc);
      galleryTiles += '<button class="preset-tile' + (gOn ? ' on' : '') + '" data-gallery="' + esc(g.id) + '">' +
        '<canvas width="152" height="152" data-gallery-canvas="' + esc(g.id) + '"></canvas>' +
        '<span class="nm">' + esc(g.name) + '</span>' +
        '<span class="meta">' + esc(shapeLabel(gc.shape || 'plus')) + ' · ' + Math.round((gc.opacity == null ? 1 : Number(gc.opacity)) * 100) + '% opacity</span></button>';
    });

    var shapeButtons = '<button class="filter-chip' + (gallery.shape === 'all' ? ' on' : '') + '" data-gshape="all">All shapes</button>';
    SHAPES.forEach(function (s) {
      if (usedShapes.indexOf(s[0]) < 0) return;
      shapeButtons += '<button class="filter-chip' + (gallery.shape === s[0] ? ' on' : '') + '" data-gshape="' + esc(s[0]) + '">' + esc(s[1]) + '</button>';
    });
    var colorButtons = '<button class="color-chip all' + (gallery.color === 'all' ? ' on' : '') + '" data-gcolor="all" data-all="1" aria-label="All colours">All</button>';
    usedColors.forEach(function (col) {
      var lc = String(col).toLowerCase();
      colorButtons += '<button class="color-chip' + (gallery.color === lc ? ' on' : '') + '" data-gcolor="' + esc(lc) + '" style="background:' + esc(col) + '" title="' + esc(col) + '" aria-label="Colour ' + esc(col) + '"></button>';
    });

    var opScale = clampOverlayScale(c.overlayScalePortrait);
    var olScale = clampOverlayScale(c.overlayScaleLandscape);
    var overlaySize =
      '<div class="overlay-size">' +
        '<div class="slider-row"><div class="lab"><span>Portrait overlay size</span><b id="val-overlayScalePortrait">' + fmt(opScale, 2) + '×</b></div>' +
        '<input type="range" data-ok="overlayScalePortrait" min="0.5" max="2" step="0.05" value="' + opScale + '" aria-label="Portrait overlay size"></div>' +
        '<div class="slider-row"><div class="lab"><span>Landscape overlay size</span><b id="val-overlayScaleLandscape">' + fmt(olScale, 2) + '×</b></div>' +
        '<input type="range" data-ok="overlayScaleLandscape" min="0.5" max="2" step="0.05" value="' + olScale + '" aria-label="Landscape overlay size"></div>' +
        '<p class="small">Android does not let an app see which game is in front, so the overlay uses the portrait size in portrait and the landscape size in landscape. It changes when the phone turns.</p>' +
      '</div>';

    var topOverlaySwitch = (nativeBridge() && overlayAllowed)
      ? '<div class="row between"><span class="small">Overlay over other apps</span>' +
        '<button class="switch' + (c.enabled ? ' on' : '') + '" id="overlaySwitchTop" aria-label="Show crosshair over other apps"></button></div>'
      : '';
    view.innerHTML =
      '<div class="card">' +
        '<div class="card-h"><h2>Crosshair</h2><span class="badge" id="crShapeBadge">' + esc(shapeLabel(cfg.shape)) + '</span></div>' +
        topOverlaySwitch +
        '<div class="seg" id="previewSeg">' + PREVIEW_MODES.map(function (m) {
          return '<button data-mode="' + m[0] + '" class="' + (mode === m[0] ? 'on' : '') + '">' + esc(m[1]) + '</button>';
        }).join('') + '</div>' +
        '<div class="preview-wrap ' + esc(mode) + '"><canvas id="previewCanvas" width="480" height="480" style="width:230px;height:230px"></canvas></div>' +
        '<p>Live preview of <span id="crName">' + esc(activePresetName()) + '</span>. Pick a preset or change any value and the preview updates at once. The outline flips to the opposite tone so it stays visible on dark and bright areas.</p>' +
      '</div>' +
      '<div class="card">' +
        '<div class="card-h"><h2>Overlay over other apps</h2><span class="badge ' + (overlayAllowed ? 'good' : 'warn') + '">' + (overlayAllowed ? 'Permission on' : 'Permission needed') + '</span></div>' +
        overlayBlock +
        overlaySize +
        (nativeBridge() ? '<p class="small">On Android 13 and newer, add the Noraway crosshair Quick Settings tile to switch the overlay on and off fast. Android shows the "Crosshair overlay is on" notification only when notifications are allowed for Noraway.</p>' : '') +
        '<div class="note warn">Ban risk: a crosshair overlay can break the rules of competitive games and can lead to a ban. No app can promise that an overlay is undetectable. Noraway only draws a picture in its own transparent system window above the screen. Use it at your own risk.</div>' +
      '</div>' +
      '<div class="card">' +
        '<div class="card-h"><h2>Gallery</h2><span class="badge">' + galleryItems.length + ' ready-made</span></div>' +
        '<p class="small">Tap one to put it in the custom editor and on the live crosshair (preview and overlay). They use the existing shapes and the whole-crosshair Opacity slider.</p>' +
        '<div class="preset-grid" id="galleryGrid">' + galleryTiles + '</div>' +
      '</div>' +
      '<div class="card">' +
        '<div class="card-h"><h2>Presets gallery</h2><span class="badge">' + presets.length + ' presets</span></div>' +
        '<p class="small">Tap a preset to use it. Search by name or pick a shape and a colour to narrow the list.</p>' +
        '<div class="gallery-tools">' +
          '<input type="search" id="gallerySearch" class="gallery-search" placeholder="Search presets" aria-label="Search presets" value="' + esc(gallery.query) + '" autocomplete="off" autocapitalize="off" spellcheck="false">' +
          '<div class="chip-row" id="galleryShapeRow" role="group" aria-label="Filter by shape">' + shapeButtons + '</div>' +
          '<div class="color-row" id="galleryColorRow" role="group" aria-label="Filter by colour">' + colorButtons + '</div>' +
          '<div class="row between">' +
            '<span class="small" id="galleryCount" aria-live="polite"></span>' +
            '<button class="filter-chip" id="galleryClear" type="button">Clear filters</button>' +
          '</div>' +
        '</div>' +
        '<div class="preset-grid" id="presetGrid">' + presetTiles + '</div>' +
        '<div class="note gallery-empty" id="galleryEmpty" hidden>No preset matches. Change the search text or pick another filter.</div>' +
      '</div>' +
      '<div class="card">' +
        '<div class="card-h"><h2>Custom editor</h2><span class="badge" id="edBadge">' + (c.selectedId === 'custom' ? 'Editing custom' : 'Edits move to custom') + '</span></div>' +
        '<p class="small">Your own values are saved on the phone and used by the overlay.</p>' +
        '<div class="field"><label>Shape</label><select id="edShape">' + shapes + '</select></div>' +
        '<div class="field"><label>Colour</label><div class="swatches" id="edColors">' + swatches + '</div></div>' +
        slider('opacity', 'Opacity', 0, 1, 0.01) +
        '<div class="check"><div class="t"><b>Center dot</b><span>Adds a dot on top of the shape.</span></div>' +
          '<button class="switch' + (cfg.dot ? ' on' : '') + '" data-toggle="dot" aria-label="Center dot"></button></div>' +
        slider('dotOpacity', 'Center dot opacity', 0, 1, 0.01) +
        slider('dotSize', 'Dot size', 1, 20, 0.5) +
        '<div class="check"><div class="t"><b>Outline</b><span>Draws a thin line around the crosshair in the opposite tone.</span></div>' +
          '<button class="switch' + (cfg.outline ? ' on' : '') + '" data-toggle="outline" aria-label="Outline"></button></div>' +
        slider('outlineOpacity', 'Outline opacity', 0, 1, 0.01) +
        slider('outlineThickness', 'Outline thickness', 0.5, 6, 0.5) +
        slider('armTop', 'Top arm', 0, 60, 1) +
        slider('armBottom', 'Bottom arm', 0, 60, 1) +
        slider('armLeft', 'Left arm', 0, 60, 1) +
        slider('armRight', 'Right arm', 0, 60, 1) +
        slider('thickness', 'Thickness', 1, 12, 0.5) +
        slider('gap', 'Gap', 0, 40, 0.5) +
        slider('rotation', 'Rotation', 0, 360, 1) +
        slider('scale', 'Scale', 0.5, 3, 0.05) +
        '<p class="small" id="editorHelp">' + esc(editorHelpText(cfg.shape || 'plus', !!cfg.dot, !!cfg.outline)) + '</p>' +
        '<div class="share-box">' +
          '<div class="field"><label>Share code</label>' +
          '<input type="text" id="shareCode" placeholder="NAW1-…" value="" autocomplete="off" autocapitalize="off" spellcheck="false"></div>' +
          '<div class="row"><button class="btn" id="shareCopy" type="button">Copy code</button>' +
          '<button class="btn" id="sharePaste" type="button">Paste</button>' +
          '<button class="btn primary" id="shareApply" type="button">Apply code</button></div>' +
          '<p class="small">The share code holds your custom crosshair only. Send it to a friend, or paste a code from the PC build. Paste fills the box from the clipboard. With the box empty, Apply code also tries the clipboard. Theme codes start with NAWT1- and go in Settings.</p>' +
        '</div>' +
      '</div>';

    drawPreviewAndTiles();
    applyGalleryFilter();
    lastRenderAllowed = overlayAllowed;

    var search = document.getElementById('gallerySearch');
    if (search) {
      // Filter in place while typing: no page rebuild, so the box keeps focus.
      search.addEventListener('input', function () {
        gallery.query = search.value || '';
        applyGalleryFilter();
      });
    }
    var shapeRow = document.getElementById('galleryShapeRow');
    if (shapeRow) {
      shapeRow.addEventListener('click', function (ev) {
        var b = ev.target.closest ? ev.target.closest('button[data-gshape]') : null;
        if (!b) return;
        gallery.shape = b.getAttribute('data-gshape') || 'all';
        applyGalleryFilter();
      });
    }
    var colorRow = document.getElementById('galleryColorRow');
    if (colorRow) {
      colorRow.addEventListener('click', function (ev) {
        var b = ev.target.closest ? ev.target.closest('button[data-gcolor]') : null;
        if (!b) return;
        gallery.color = b.getAttribute('data-gcolor') || 'all';
        applyGalleryFilter();
      });
    }
    var clearBtn = document.getElementById('galleryClear');
    if (clearBtn) {
      clearBtn.addEventListener('click', function () {
        gallery.query = '';
        gallery.shape = 'all';
        gallery.color = 'all';
        var box = document.getElementById('gallerySearch');
        if (box) box.value = '';
        applyGalleryFilter();
      });
    }

    var seg = document.getElementById('previewSeg');
    if (seg) {
      seg.addEventListener('click', function (ev) {
        var b = ev.target.closest ? ev.target.closest('button[data-mode]') : null;
        if (!b) return;
        previewMode = b.getAttribute('data-mode');
        state.crosshair.preview = previewMode;
        save();
        var segBtns = seg.querySelectorAll('button[data-mode]');
        for (var si = 0; si < segBtns.length; si++) {
          segBtns[si].className = segBtns[si].getAttribute('data-mode') === previewMode ? 'on' : '';
        }
        var wrap = view.querySelector('.preview-wrap');
        if (wrap) wrap.className = 'preview-wrap ' + previewMode;
        syncCrosshairView();
      });
    }
    var allow = document.getElementById('btnAllow');
    if (allow) {
      allow.addEventListener('click', function () {
        var n = nativeBridge();
        if (n) n.openOverlaySettings();
      });
    }
    var toggleOverlay = function () {
      state.crosshair.enabled = !state.crosshair.enabled;
      save();
      syncOverlay();
      syncCrosshairView();
      toast(state.crosshair.enabled ? 'Crosshair overlay is on.' : 'Crosshair overlay is off.');
    };
    var sw = document.getElementById('overlaySwitch');
    if (sw) sw.addEventListener('click', toggleOverlay);
    var swTop = document.getElementById('overlaySwitchTop');
    if (swTop) swTop.addEventListener('click', toggleOverlay);
    var grid = document.getElementById('presetGrid');
    if (grid) {
      grid.addEventListener('click', function (ev) {
        var b = ev.target.closest ? ev.target.closest('button[data-id]') : null;
        if (!b) return;
        var picked = b.getAttribute('data-id');
        state.crosshair.selectedId = picked;
        var pickedName = 'Custom crosshair';
        if (picked !== 'custom') {
          for (var pi = 0; pi < presets.length; pi++) {
            if (presets[pi].id === picked) { pickedName = presets[pi].name; break; }
          }
        }
        save();
        syncOverlay();
        syncCrosshairView();
        toast('Preset: ' + pickedName + '.');
      });
    }
    var ggrid = document.getElementById('galleryGrid');
    if (ggrid) {
      ggrid.addEventListener('click', function (ev) {
        var b = ev.target.closest ? ev.target.closest('button[data-gallery]') : null;
        if (!b) return;
        var gid = b.getAttribute('data-gallery');
        var hit = null;
        for (var gi = 0; gi < galleryItems.length; gi++) if (galleryItems[gi].id === gid) { hit = galleryItems[gi]; break; }
        if (!hit) return;
        state.crosshair.custom = JSON.parse(JSON.stringify(hit.config));
        state.crosshair.selectedId = 'custom';
        save();
        syncOverlay();
        renderCrosshair();
        toast('Gallery: ' + hit.name + ' loaded in the editor and live crosshair.');
      });
    }
    bindEditor();
  }

  // Smooth preview updates: the shown crosshair eases toward the new values.
  var previewShown = null, previewGoal = null, previewRaf = 0;
  // Overlay permission at the last full Crosshair page build (null = not built yet).
  var lastRenderAllowed = null;
  var PREVIEW_NUMS = ['dotSize', 'armTop', 'armBottom', 'armLeft', 'armRight', 'thickness', 'gap', 'outlineThickness', 'opacity', 'outlineOpacity', 'dotOpacity', 'rotation', 'scale'];
  var PREVIEW_DEF = { dotSize: 4, armTop: 0, armBottom: 0, armLeft: 0, armRight: 0, thickness: 2, gap: 0, outlineThickness: 1, opacity: 1, outlineOpacity: 1, dotOpacity: 1, rotation: 0, scale: 1 };
  var OPACITY_KEYS = ['opacity', 'outlineOpacity', 'dotOpacity'];

  function opacityPct(v) {
    var n = Number(v);
    if (!isFinite(n)) n = 1;
    return Math.round(Math.max(0, Math.min(1, n)) * 100) + '%';
  }

  function previewCopy(cfg) { return JSON.parse(JSON.stringify(cfg || {})); }

  function smoothPreview(cfg) {
    var pv = document.getElementById('previewCanvas');
    if (!pv) return;
    if (heavyPaused) {
      // During a boost, skip the easing and show the new values at once.
      previewShown = previewCopy(cfg);
      previewGoal = previewCopy(cfg);
      drawCrosshair(pv, cfg);
      return;
    }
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
    var gcanvases = document.querySelectorAll('canvas[data-gallery-canvas]');
    for (var gi = 0; gi < gcanvases.length; gi++) {
      var gid = gcanvases[gi].getAttribute('data-gallery-canvas');
      for (var gj = 0; gj < galleryItems.length; gj++) {
        if (galleryItems[gj].id === gid) { drawCrosshair(gcanvases[gi], galleryItems[gj].config); break; }
      }
    }
  }

  // Sliders that do not change the current shape are hidden in the editor.
  function sliderRelevant(key, shape, dot, outline) {
    var isDot = shape === 'dot';
    var ring = shape === 'circle' || shape === 'circle-dot';
    var arms = !isDot && !ring;
    if (key === 'dotSize') return isDot || shape === 'circle-dot' || !!dot;
    if (key === 'armTop' || key === 'armLeft' || key === 'armRight') return arms;
    if (key === 'armBottom') return arms && shape !== 't';
    if (key === 'thickness') return !isDot;
    if (key === 'gap') return arms;
    if (key === 'outlineThickness' || key === 'outlineOpacity') return !!outline;
    // A separate center dot has its own slider; for a Dot shape the dot is the main part.
    if (key === 'dotOpacity') return shape === 'circle-dot' || (!!dot && shape !== 'dot');
    if (key === 'rotation') return arms;
    return true;
  }

  function editorHelpText(shape, dot, outline) {
    var parts = [];
    if (sliderRelevant('gap', shape, dot, outline)) parts.push('Gap moves the arms away from the center.');
    parts.push('Scale multiplies the whole crosshair.');
    if (sliderRelevant('rotation', shape, dot, outline)) parts.push('Rotation turns it in degrees.');
    return 'Only the controls that change this shape are shown. ' + parts.join(' ');
  }

  function setTextIfChanged(id, text) {
    var el = document.getElementById(id);
    if (el && el.textContent !== text) el.textContent = text;
  }

  // Update the labels, tiles and editor controls in place, with no page rebuild.
  function syncCrosshairMeta() {
    var cfg = activeCrosshair() || {};
    var c = state.crosshair;
    var shape = cfg.shape || 'plus';
    var dot = !!cfg.dot;
    var outline = !!cfg.outline;
    setTextIfChanged('crShapeBadge', shapeLabel(shape));
    setTextIfChanged('crName', activePresetName());
    setTextIfChanged('crOverlayInfo', shapeLabel(shape) + ' · ' + String(cfg.color || '').toUpperCase() + ' · ' + Math.round((cfg.opacity == null ? 1 : Number(cfg.opacity)) * 100) + '%');
    setTextIfChanged('edBadge', c.selectedId === 'custom' ? 'Editing custom' : 'Edits move to custom');
    var ob = document.getElementById('crOverlayBadge');
    if (ob) {
      ob.className = 'badge ' + (c.enabled ? 'good pulse' : '');
      var ot = c.enabled ? 'Overlay ON' : 'Overlay OFF';
      if (ob.textContent !== ot) ob.textContent = ot;
    }
    var sw = document.getElementById('overlaySwitch');
    if (sw) sw.className = 'switch' + (c.enabled ? ' on' : '');
    var swTop = document.getElementById('overlaySwitchTop');
    if (swTop) swTop.className = 'switch' + (c.enabled ? ' on' : '');
    var tiles = view.querySelectorAll('.preset-tile');
    for (var i = 0; i < tiles.length; i++) {
      var tileId = tiles[i].getAttribute('data-id');
      if (tileId == null) continue; // gallery tiles update when the page is drawn again
      var on = tileId === c.selectedId;
      if (tiles[i].classList.contains('on') !== on) tiles[i].classList.toggle('on', on);
    }
    var sel = document.getElementById('edShape');
    if (sel && sel.value !== shape) sel.value = shape;
    var swatches = view.querySelectorAll('.swatch[data-color]');
    for (var s = 0; s < swatches.length; s++) {
      var colOn = !!(cfg.color && String(cfg.color).toLowerCase() === String(swatches[s].getAttribute('data-color')).toLowerCase());
      if (swatches[s].classList.contains('on') !== colOn) swatches[s].classList.toggle('on', colOn);
    }
    var toggles = view.querySelectorAll('[data-toggle]');
    for (var t = 0; t < toggles.length; t++) {
      var key = toggles[t].getAttribute('data-toggle');
      var tgOn = !!cfg[key];
      if (toggles[t].classList.contains('on') !== tgOn) toggles[t].classList.toggle('on', tgOn);
    }
    var rows = view.querySelectorAll('.slider-row[data-slider]');
    for (var r = 0; r < rows.length; r++) {
      var k = rows[r].getAttribute('data-slider');
      var show = sliderRelevant(k, shape, dot, outline);
      if (show) rows[r].removeAttribute('hidden');
      else rows[r].setAttribute('hidden', '');
      if (!show) continue;
      var v = Number(cfg[k]) || 0;
      if (OPACITY_KEYS.indexOf(k) >= 0 && cfg[k] == null) v = 1;
      if (k === 'scale' && cfg[k] == null) v = 1;
      var input = rows[r].querySelector('input[type="range"]');
      var steps = input ? Number(input.step) : 1;
      if (input && document.activeElement !== input) input.value = String(v);
      setTextIfChanged('val-' + k, OPACITY_KEYS.indexOf(k) >= 0 ? opacityPct(v) : fmt(v, steps < 1 ? 2 : 0));
    }
    setTextIfChanged('editorHelp', editorHelpText(shape, dot, outline));
  }

  // Redraw the preview at once and refresh the rest of the screen in place.
  function syncCrosshairView() {
    var cfg = activeCrosshair() || {};
    var pv = document.getElementById('previewCanvas');
    if (pv) {
      if (previewRaf) { try { cancelAnimationFrame(previewRaf); } catch (e) { /* ignore */ } previewRaf = 0; }
      previewShown = previewCopy(cfg);
      previewGoal = previewCopy(cfg);
      drawCrosshair(pv, cfg);
    }
    syncCrosshairMeta();
  }

  // When the app comes back to the front, update the screen without a rebuild.
  function refreshCrosshair() {
    if (tab !== 'crosshair') return;
    refreshOverlayAllowed();
    if (lastRenderAllowed !== overlayAllowed) {
      renderCrosshair();
      return;
    }
    syncCrosshairView();
  }

  function copyText(text, done) {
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

  function readClipboardText(done) {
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

  function applyShareText(text) {
    try {
      var shared = configFromShareCode(text);
      ensureCustom();
      state.crosshair.custom = shared;
      state.crosshair.selectedId = 'custom';
      save();
      syncOverlay();
      syncCrosshairView();
      toast('Share code applied.');
    } catch (err) {
      toast((err && err.message) ? err.message : 'That share code is not valid.');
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
      if (t && t.tagName === 'INPUT' && t.type === 'range' && t.getAttribute('data-ok')) {
        var okey = t.getAttribute('data-ok');
        state.crosshair[okey] = clampOverlayScale(t.value);
        var olab = document.getElementById('val-' + okey);
        if (olab) olab.textContent = fmt(state.crosshair[okey], 2) + '×';
        save();
        syncOverlay();
        return;
      }
      if (!t || t.tagName !== 'INPUT' || t.type !== 'range' || !t.getAttribute('data-k')) return;
      var key = t.getAttribute('data-k');
      ensureCustom();
      state.crosshair.custom[key] = Number(t.value);
      var lab = document.getElementById('val-' + key);
      if (lab) lab.textContent = OPACITY_KEYS.indexOf(key) >= 0 ? opacityPct(t.value) : fmt(t.value, Number(t.step) < 1 ? 2 : 0);
      smoothPreview(activeCrosshair());
      syncOverlay();
      save();
      syncCrosshairMeta();
    });
    view.addEventListener('change', function (ev) {
      var t = ev.target;
      if (t && t.id === 'edShape') {
        ensureCustom();
        state.crosshair.custom.shape = t.value;
        save();
        syncOverlay();
        syncCrosshairView();
      }
    });
    view.addEventListener('click', function (ev) {
      var t = ev.target;
      if (!t || !t.closest) return;
      if (t.closest('#shareCopy')) {
        ensureCustom();
        var code = shareCodeFromConfig(state.crosshair.custom);
        var box = document.getElementById('shareCode');
        if (box) { box.value = code; try { box.focus(); box.select(); } catch (e) { /* ignore */ } }
        syncCrosshairMeta();
        copyText(code, function (ok) {
          toast(ok ? 'Share code copied. Paste it on the PC or phone.' : 'Share code is in the box. Long-press to copy it.');
        });
        return;
      }
      if (t.closest('#sharePaste')) {
        var pbox = document.getElementById('shareCode');
        readClipboardText(function (text) {
          var clean = String(text || '').trim();
          if (!clean) {
            toast('The clipboard is empty or not readable. Long-press the box and paste by hand.');
            return;
          }
          if (pbox) pbox.value = clean;
          toast('Code pasted. Tap Apply code.');
        });
        return;
      }
      if (t.closest('#shareApply')) {
        var sbox = document.getElementById('shareCode');
        var typed = sbox ? sbox.value.trim() : '';
        if (typed) {
          applyShareText(typed);
          return;
        }
        readClipboardText(function (text) {
          var clean = String(text || '').trim();
          if (!clean) {
            toast('The box is empty. Tap Paste to read the clipboard, or long-press the box and paste.');
            return;
          }
          if (sbox) sbox.value = clean;
          applyShareText(clean);
        });
        return;
      }
      var sw = t.closest('[data-color]');
      if (sw) {
        ensureCustom();
        state.crosshair.custom.color = sw.getAttribute('data-color');
        save();
        syncOverlay();
        syncCrosshairView();
        return;
      }
      var tg = t.closest('[data-toggle]');
      if (tg) {
        var key = tg.getAttribute('data-toggle');
        ensureCustom();
        state.crosshair.custom[key] = !state.crosshair.custom[key];
        save();
        syncOverlay();
        syncCrosshairView();
      }
    });
  }

  // Read-only phone state as plain text. Used for the first draw and for the live refresh.
  function phoneStateText(s) {
    if (!s) s = perfSnapshot();
    var sig = gamingSignal();
    var ramPct = (s.ramTotalMb && s.ramFreeMb != null) ? Math.round(s.ramFreeMb * 100 / s.ramTotalMb) : null;
    var therm = s.thermalStatus ? ('Android thermal status: ' + s.thermalStatus) : '';
    var cpuT = (s.cpuTempC != null) ? (s.cpuTempC + ' °C') : 'not readable';
    var battT = (s.batteryTempC != null) ? (s.batteryTempC + ' °C') : '';
    return {
      ram: s.ramFreeMb != null ? fmtMb(s.ramFreeMb) + ' of ' + fmtMb(s.ramTotalMb) + (ramPct != null ? ' · ' + ramPct + '%' : '') : 'not readable',
      battery: s.batteryPct != null ? s.batteryPct + '% · ' + (s.charging ? 'charging' : 'on battery') : 'not readable',
      saver: s.saver == null ? '—' : (s.saver ? 'On' : 'Off'),
      refresh: s.refreshHz != null ? (s.refreshHz + ' Hz now · max ' + (s.maxRefreshHz != null ? s.maxRefreshHz + ' Hz' : '—')) : 'not readable',
      cores: s.cores ? (s.cores + ' cores' + (s.cpuMaxMhz ? ' · up to ' + Math.round(s.cpuMaxMhz) + ' MHz' : '')) : 'not readable',
      temp: cpuT + (battT ? ' · battery ' + battT : '') + (therm ? ' · ' + therm : ''),
      signal: sig ? sig : 'Not gaming',
      device: (s.device || 'Unknown') + (s.android ? ' · Android ' + s.android : '')
    };
  }

  // [span id, label, key in phoneStateText(). The ids let the live refresh update the text in place.]
  var STATE_ROWS = [
    ['ps-ram', 'RAM free', 'ram'],
    ['ps-battery', 'Battery', 'battery'],
    ['ps-saver', 'Battery saver', 'saver'],
    ['ps-refresh', 'Refresh rate', 'refresh'],
    ['ps-cores', 'CPU cores', 'cores'],
    ['ps-temp', 'Temperature', 'temp'],
    ['gameSignal', 'Gaming signal now', 'signal'],
    ['ps-device', 'Device', 'device']
  ];

  // Called while the Optimizer tab is open: new values go into the same spans, so the page does not rebuild.
  function updateOptimizerState() {
    if (typeof tab === 'undefined' || tab !== 'optimizer') return;
    if (typeof inBackground !== 'undefined' && inBackground) return;
    var st = phoneStateText();
    for (var i = 0; i < STATE_ROWS.length; i++) {
      var el = document.getElementById(STATE_ROWS[i][0]);
      if (!el) continue;
      var v = st[STATE_ROWS[i][2]];
      if (el.textContent !== v) el.textContent = v;
    }
  }

  // Scroll the Before / After card up under the top bar after a manual Optimize tap.
  function showBeforeAfter() {
    if (tab !== 'optimizer') return;
    var card = document.querySelector('#view .card.inset');
    if (!card) return;
    var top = document.getElementById('topbar');
    var head = top ? top.getBoundingClientRect().bottom : 0;
    // 28 px leaves the normal gap after the entry animation (it starts 12 px lower).
    var y = Math.max(0, card.getBoundingClientRect().top + window.scrollY - head - 28);
    try {
      window.scrollTo({ top: y, behavior: animationsOn() ? 'smooth' : 'auto' });
    } catch (e) {
      window.scrollTo(0, y);
    }
  }

  function renderOptimizer() {
    var s = perfSnapshot();
    var isNative = !!nativeBridge();
    var st = phoneStateText(s);
    var statusRows = STATE_ROWS.map(function (r) {
      return '<div><span>' + esc(r[1]) + '</span><span id="' + r[0] + '">' + esc(st[r[2]]) + '</span></div>';
    }).join('');

    var ba = '';
    if (boost.active || boost.after) {
      var b = boost.before || {};
      var a = boost.after || {};
      var ramBefore = b.ramFreeMb != null ? fmtMb(b.ramFreeMb) : '—';
      var ramAfter = a.ramFreeMb != null ? fmtMb(a.ramFreeMb) : '…';
      ba = '<div class="card inset">' +
        '<div class="card-h"><h2>Before / After</h2><span class="badge ' + (boost.active ? 'good pulse' : '') + '">' + (boost.active ? (boost.auto ? 'Boost on (auto)' : 'Boost on') : 'Last boost') + '</span></div>' +
        '<div class="seq">' +
          '<div><span>Free RAM</span><span>' + ramBefore + ' → ' + ramAfter + '</span></div>' +
          '<div><span>Noraway cache cleared</span><span>' + fmtBytes(boost.cacheFreed) + '</span></div>' +
          '<div><span>Overlay update interval</span><span>' + boost.rateBefore + ' ms → ' + overlayRateMs + ' ms</span></div>' +
          '<div><span>Preview smoothing</span><span>on → ' + (heavyPaused ? 'off' : 'back on') + '</span></div>' +
          '<div><span>Battery saver</span><span>' + (b.saver == null ? '—' : (b.saver ? 'On' : 'Off')) + ' → unchanged</span></div>' +
          '<div><span>Refresh rate</span><span>' + (b.refreshHz != null ? b.refreshHz + ' Hz' : '—') + ' → unchanged</span></div>' +
          '<div><span>Other apps and game priority</span><span>not touched</span></div>' +
        '</div>' +
        (boost.active ? '<div class="row"><button class="btn" id="baStop" type="button">Stop boost</button></div>' : '') +
        '<p class="small">Free RAM is read again right after the boost and changes all the time, so the small change above is normal. Android can give freed memory to other apps at any time. Noraway cannot free other apps\' memory and cannot raise the priority of a game.</p>' +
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
      '<div class="card">' +
        '<div class="card-h"><h2>Optimize</h2><span class="badge ' + (boost.active ? 'good pulse' : '') + '">' + (boost.active ? 'Boost on' : 'Idle') + '</span></div>' +
        '<p>One tap runs a short in-app boost: it clears Noraway\'s own temporary cache, slows the overlay update rate from 250 ms to 1000 ms and turns off preview smoothing. The Before / After readout shows what changed. The boost ends when you tap Stop boost, switch tab or leave the app.</p>' +
        '<div class="row"><button class="btn ' + (boost.active ? '' : 'primary') + '" id="boostBtn">' + (boost.active ? 'Stop boost' : 'Optimize') + '</button></div>' +
        '<div class="check"><div class="t"><b>Optimize while gaming</b><span>Starts the boost when the crosshair overlay is on and Noraway is in the background. Ends it when you come back to Noraway.</span></div>' +
        '<button class="switch' + (state.phone.gamingWatch ? ' on' : '') + '" id="gamingWatch" aria-label="Optimize while gaming"></button></div>' +
        '<p class="small">Android does not let an app see which other app is in front. So the gaming signal is the crosshair overlay being on while Noraway is in the background. Watching one chosen game would need the Usage Access permission, which Noraway does not request.</p>' +
      '</div>' +
      ba +
      '<div class="note warn"><b>What the phone optimizer can and cannot do.</b> Android does not let an app raise the priority of another game or change its settings. Noraway changes only its own work: it clears its own cache, slows its own overlay updates and turns off preview smoothing while the boost runs. It does not claim FPS gains, does not use root and does not ask for risky permissions.</div>' +
      '<div class="card">' +
        '<div class="card-h"><h2>Phone state</h2><span class="badge">Read only</span></div>' +
        (!isNative ? '<div class="note">Phone state is available in the Noraway Android app. Open this page in the app to read RAM, battery, refresh rate and temperatures.</div>' : '') +
        '<div class="seq">' + statusRows + '</div>' +
      '</div>' +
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
    var bs = document.getElementById('baStop');
    if (bs) bs.addEventListener('click', function () { stopBoost(false, false); });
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
    // A manual boost has boost.after === null only between the tap and the 500 ms snapshot.
    if (boost.active && !boost.auto && boost.after === null) showBeforeAfter();
  }

  // Phone state refresh while the Optimizer tab is open. It pauses in the background.
  setInterval(updateOptimizerState, 3000);

  return {
    renderCrosshair: renderCrosshair,
    refreshCrosshair: refreshCrosshair,
    renderOptimizer: renderOptimizer,
    updateOptimizerState: updateOptimizerState
  };
};
