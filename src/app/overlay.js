/* RapidBot RS — floating control overlay.
 * BIREBIR port of referansbotu/resources/app/dist/electron/preload.js.
 * Exact reference CSS/HTML are injected by the Rust build via the two
 * placeholder tokens declared below. All interactions (drag, hide/show,
 * aspect lock, mode/config dropdowns, chips, flags row, preview animation,
 * select-location shortcut, GIF/folder sequencing, canvas overlay preview)
 * behave identically to the reference Electron overlay.
 * IPC bridge: window.ipc.postMessage(JSON {cmd,...}) / window.__ppEvent(obj).
 */
(function () {
  'use strict';

  // ---- Sag tik menusu kapali ----
  document.addEventListener('contextmenu', function (e) {
    e.preventDefault();
    e.stopPropagation();
  }, true);

  // ---- DevTools & view-source shortcuts disabled (capture phase) ----
  function isDevCombo(e) {
    if (e.key === 'F12') return true;
    var k = (e.key || '').toLowerCase();
    if ((e.ctrlKey || e.metaKey) && e.shiftKey && (k === 'i' || k === 'j' || k === 'c')) return true;
    if ((e.ctrlKey || e.metaKey) && k === 'u') return true; // view-source
    return false;
  }
  document.addEventListener('keydown', function (e) {
    if (isDevCombo(e)) { e.preventDefault(); e.stopPropagation(); }
  }, true);

  var LOGO_B64 = '__LOGO_B64__';
  var STYLE_CSS = __STYLE_CSS__;
  var WRAP_HTML = __WRAP_HTML__;

  function pretty(value) {
    return value
      .toLowerCase()
      .split('_')
      .map(function (word) { return word.charAt(0).toUpperCase() + word.slice(1); })
      .join(' ');
  }

  function send(msg) {
    try {
      if (!window.ipc || !window.ipc.postMessage) {
        console.error('IPC koprusu yok!');
        return;
      }
      window.ipc.postMessage(JSON.stringify(msg));
    } catch (e) { console.error('ipc', e); }
  }

  // ---------------------------------------------------------------- //
  // GIF frame extraction (reference preload.js, unchanged)            //
  // ---------------------------------------------------------------- //

  function loadImage(src) {
    return new Promise(function (r) { var i = new Image(); i.onload = function () { r(i); }; i.onerror = function () { r(null); }; i.src = src; });
  }

  function extractGifFrames(file) {
    return new Promise(function (resolve) {
      var reader = new FileReader();
      reader.onload = function () {
        try {
          var u8 = new Uint8Array(reader.result);
          var off = 0;
          var sig = String.fromCharCode(u8[0], u8[1], u8[2]);
          if (sig !== 'GIF') { resolve([]); return; }
          off = 6;
          var cw = u8[off] | (u8[off+1] << 8); off += 2;
          var ch = u8[off] | (u8[off+1] << 8); off += 2;
          var packed = u8[off++];
          off += 2;
          var frames = [], gce = null;
          var canvas = document.createElement('canvas'); canvas.width = cw; canvas.height = ch;
          var ctx = canvas.getContext('2d');
          ctx.fillStyle = '#FFFFFF'; ctx.fillRect(0, 0, cw, ch);
          var frameCanvas = document.createElement('canvas');
          var gct = null;
          if ((packed >> 7) & 1) {
            var gctSize = 2 << (packed & 7);
            gct = []; for (var i = 0; i < gctSize * 3; i += 3) gct.push([u8[off+i], u8[off+i+1], u8[off+i+2]]);
            off += gctSize * 3;
          }
          while (off < u8.length) {
            var block = u8[off++];
            if (block === 0x21) {
              var label = u8[off++];
              if (label === 0xF9) {
                off++; var gcePacked = u8[off++];
                var delay = (u8[off] | (u8[off+1] << 8)) * 10; off += 2;
                gce = { disposal: (gcePacked >> 2) & 7, delay: delay, transIdx: (gcePacked & 1) ? u8[off] : -1 };
                off += 2;
              } else { while (true) { var sz = u8[off++]; if (!sz) break; off += sz; } }
            } else if (block === 0x2C) {
              var left = u8[off] | (u8[off+1] << 8); off += 2;
              var top = u8[off] | (u8[off+1] << 8); off += 2;
              var fw = u8[off] | (u8[off+1] << 8); off += 2;
              var fh = u8[off] | (u8[off+1] << 8); off += 2;
              var ip = u8[off++];
              var lctFlag = (ip >> 7) & 1, interlaced = (ip >> 6) & 1, lctS = lctFlag ? (2 << (ip & 7)) : 0;
              var lct = null;
              if (lctFlag) { lct = []; for (var j = 0; j < lctS * 3; j += 3) lct.push([u8[off+j], u8[off+j+1], u8[off+j+2]]); off += lctS * 3; }
              var minCode = u8[off++];
              var lzwData = [];
              while (true) { var szz = u8[off++]; if (!szz) break; for (var q = 0; q < szz; q++) lzwData.push(u8[off++]); }
              var indices = lzwDecode(minCode, lzwData);
              var palette = lct || gct;
              if (palette && fw > 0 && fh > 0) {
                frameCanvas.width = fw; frameCanvas.height = fh;
                var fctx = frameCanvas.getContext('2d');
                var imgData = fctx.createImageData(fw, fh);
                var px = imgData.data;
                var transIdx = gce ? gce.transIdx : -1;
                for (var y = 0; y < fh; y++) {
                  var sr = interlaced ? deinterlaceRow(y, fh) : y;
                  for (var x = 0; x < fw; x++) {
                    var ci = indices[y * fw + x] || 0;
                    var pi = (sr * fw + x) * 4;
                    if (ci === transIdx) continue;
                    if (palette[ci]) { px[pi] = palette[ci][0]; px[pi+1] = palette[ci][1]; px[pi+2] = palette[ci][2]; px[pi+3] = 255; }
                  }
                }
                fctx.putImageData(imgData, 0, 0);
                if (gce && gce.disposal === 2) ctx.clearRect(left, top, fw, fh);
                ctx.drawImage(frameCanvas, left, top);
                if (gce && gce.disposal === 3) ctx.clearRect(left, top, fw, fh);
                frames.push(canvas.toDataURL('image/png'));
              }
              gce = null;
            } else if (block === 0x3B) break;
          }
          resolve(frames);
        } catch (e) { resolve([]); }
      };
      reader.onerror = function () { resolve([]); };
      reader.readAsArrayBuffer(file);
    });
  }

  function lzwDecode(minCodeSize, data) {
    var clearCode = 1 << minCodeSize, eoiCode = clearCode + 1, codeSize = minCodeSize + 1;
    var dict = [];
    for (var i = 0; i < clearCode; i++) dict[i] = [i];
    var available = clearCode + 2;
    var out = [];
    var bitPos = 0, bits = 0, bitCount = 0, prev = -1;
    function readCode() {
      while (bitCount < codeSize) { bits |= (data[bitPos] << bitCount); bitCount += 8; bitPos++; }
      var code = bits & ((1 << codeSize) - 1);
      bits >>= codeSize; bitCount -= codeSize;
      return code;
    }
    for (;;) {
      var code = readCode();
      if (code === eoiCode) break;
      if (code === clearCode) {
        codeSize = minCodeSize + 1;
        dict = []; for (var c = 0; c < clearCode; c++) dict[c] = [c];
        available = clearCode + 2;
        prev = -1; continue;
      }
      var entry;
      if (code < clearCode) {
        entry = dict[code];
      } else if (code >= clearCode + 2 && code < available) {
        entry = dict[code];
      } else if (code === available && prev >= 0) {
        entry = dict[prev].concat(dict[prev][0]);
      } else { break; }
      for (var k = 0; k < entry.length; k++) out.push(entry[k]);
      if (prev >= 0) {
        dict[available] = dict[prev].concat(entry[0]);
        available++;
      }
      prev = code;
      if (available >= (1 << codeSize) && codeSize < 12) codeSize++;
    }
    return out;
  }

  function deinterlaceRow(y, h) {
    var map = [0, 8, 4, 12, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 7, 15];
    return Math.floor(y / 16) * 16 + map[y % 16];
  }

  // ---------------------------------------------------------------- //
  // State (reference globals)                                         //
  // ---------------------------------------------------------------- //

  var gifFrames = null;
  var gifFrameIndex = 0;
  var folderImages = null;
  var folderImageIndex = 0;
  var folderFileNames = null;
  var cachedImageBase64 = null;
  var folderTimerId = null;
  var gifTimerId = null;
  var drawCancelled = false;

  // ---------------------------------------------------------------- //
  // Injection                                                         //
  // ---------------------------------------------------------------- //

  function injectOverlay() {
    if (document.getElementById('ppjs-root-host'))
      return;
    var host = document.createElement('div');
    host.id = 'ppjs-root-host';
    host.style.position = 'fixed';
    host.style.top = '16px';
    host.style.left = "".concat(window.innerWidth - 16 - 420, "px");
    host.style.zIndex = '2147483647';
    host.style.pointerEvents = 'none';
    document.documentElement.appendChild(host);
    var shadow = host.attachShadow({ mode: 'open' });
    var style = document.createElement('style');
    style.textContent = STYLE_CSS;
    var wrap = document.createElement('div');
    wrap.className = 'ppjs-wrap';
    wrap.innerHTML = WRAP_HTML;
    shadow.appendChild(style);
    shadow.appendChild(wrap);
    // Tab odaklanmasini kapat (referans davranis)
    var focusables = wrap.querySelectorAll('button, input, select, textarea, a, [tabindex]');
    for (var f = 0; f < focusables.length; f++)
      focusables[f].setAttribute('tabindex', '-1');
    var logoImg = wrap.querySelector('#ppjs-logo-img');
    if (logoImg && LOGO_B64 && LOGO_B64.indexOf('__') !== 0) {
      logoImg.src = 'data:image/png;base64,' + LOGO_B64;
    }
    // ---- PPS gostergesi global referans (referans preload davranisi) ----
    window.__ppjsPpsEl = wrap.querySelector('#ppjs-pps');
    window.__ppjsSendEl = wrap.querySelector('#ppjs-send');
    window.__ppjsConfirmEl = wrap.querySelector('#ppjs-confirm');
    setupOverlay(shadow);
  }

  // ---------------------------------------------------------------- //
  // Setup (faithful port of reference setupOverlay)                   //
  // ---------------------------------------------------------------- //

  function setupOverlay(root) {
    var activeStatus = root.getElementById('ppjs-active-status');
    var activePosition = root.getElementById('ppjs-active-position');
    var activeSize = root.getElementById('ppjs-active-size');
    var activeMode = root.getElementById('ppjs-active-mode');
    var activeConfigs = root.getElementById('ppjs-active-configs');
    var activeImage = root.getElementById('ppjs-active-image');
    var imageUpload = root.getElementById('ppjs-image-upload');
    var fileName = root.getElementById('ppjs-file-name');
    var previewBox = root.getElementById('ppjs-preview-box');
    var previewMeta = root.getElementById('ppjs-preview-meta');
    var widthInput = root.getElementById('ppjs-width');
    var heightInput = root.getElementById('ppjs-height');
    var xInput = root.getElementById('ppjs-x');
    var yInput = root.getElementById('ppjs-y');
    var modeSelect = root.getElementById('ppjs-mode');
    var dropdown = root.getElementById('ppjs-dropdown');
    var dropdownBtn = root.getElementById('ppjs-dropdown-btn');
    var dropdownText = root.getElementById('ppjs-dropdown-text');
    var selectedConfigs = root.getElementById('ppjs-selected-configs');
    var previewBtn = root.getElementById('ppjs-preview-btn');
    var selectBtn = root.getElementById('ppjs-select-btn');
    var selectKeyBtn = root.getElementById('ppjs-select-key-btn');
    var drawBtn = root.getElementById('ppjs-draw-btn');
    var toggleBtn = root.getElementById('ppjs-toggle');
    var body = root.getElementById('ppjs-body');
    var configCheckboxes = Array.from(root.querySelectorAll('#ppjs-dropdown-menu input[type="checkbox"]'));
    var host = document.getElementById('ppjs-root-host');
    var titlebar = root.querySelector('.ppjs-titlebar');
    var pauseBtn = root.getElementById('ppjs-pause-btn');
    var cancelBtn = root.getElementById('ppjs-cancel-btn');
    var protect = root.getElementById('ppjs-protect');
    var force = root.getElementById('ppjs-force');
    var preclaim = root.getElementById('ppjs-preclaim');
    var aggressive = root.getElementById('ppjs-aggressive');
    // Preclaim yalnizca Protect seciliyken gorunur (ADIM 130)
    var preclaimLabel = root.getElementById('ppjs-preclaim-label');
    function updateDependentVisibility() {
      var show = protect.checked;
      if (preclaimLabel) preclaimLabel.style.display = show ? '' : 'none';
    }
    protect.addEventListener('change', updateDependentVisibility);
    updateDependentVisibility();
    var overlayCheckbox = root.getElementById('ppjs-overlay-checkbox');
    var folderInput = root.getElementById('ppjs-folder-upload');
    var folderBtn = root.getElementById('ppjs-folder-btn');
    var folderDelayInput = root.getElementById('ppjs-folder-delay-input');
    var folderDelaySec = parseFloat(folderDelayInput.value) || 1;
    if (folderDelayInput) {
        folderDelayInput.addEventListener('change', function () {
            folderDelaySec = Math.max(0.1, parseFloat(folderDelayInput.value) || 1);
        });
    }
    var folderInfo = root.getElementById('ppjs-folder-info');
    var aspectBtn = root.getElementById('ppjs-aspect-btn');
    var htmlQuickBtn = root.getElementById('ppjs-html-quick-btn');
    var htmlUpload = root.getElementById('ppjs-html-upload');
    var objectUrl = '';
    var selectedFile = null;
    var originalImage = null;
    var previewCanvas = null;
    var _overlayCanvas = null;
    var _overlayStyleInjected = false;

    // ---- canvas overlay preview (#painting-move icine) ----
    function ensureOverlayCanvas() {
      if (_overlayCanvas && _overlayCanvas.parentNode) return _overlayCanvas;
      if (!_overlayStyleInjected) {
        var s = document.createElement('style');
        s.textContent = '#ppjs-overlay{position:absolute;pointer-events:none;opacity:0.75;outline:2px solid transparent;image-rendering:pixelated}';
        document.head.appendChild(s);
        _overlayStyleInjected = true;
      }
      var moveEl = document.querySelector('#painting-move');
      var canvasEl = document.querySelector('#canvas');
      if (!moveEl || !canvasEl) return null;
      _overlayCanvas = document.createElement('canvas');
      _overlayCanvas.id = 'ppjs-overlay';
      _overlayCanvas.width = canvasEl.width;
      _overlayCanvas.height = canvasEl.height;
      _overlayCanvas.style.opacity = '0';
      moveEl.insertBefore(_overlayCanvas, moveEl.firstChild);
      return _overlayCanvas;
    }
    function updateCanvasOverlay() {
      var oc = ensureOverlayCanvas();
      if (!oc) return;
      if (!originalImage) {
        oc.style.opacity = '0';
        return;
      }
      var x = parseInt(xInput.value);
      var y = parseInt(yInput.value);
      var w = parseInt(widthInput.value);
      var h = parseInt(heightInput.value);
      if (isNaN(x) || isNaN(y) || isNaN(w) || isNaN(h)) {
        oc.style.opacity = '0';
        return;
      }
      var ctx = oc.getContext('2d');
      ctx.imageSmoothingEnabled = false;
      ctx.clearRect(0, 0, oc.width, oc.height);
      if (w > 0 && h > 0) {
        ctx.drawImage(originalImage, x, y, w, h);
      }
      if (overlayCheckbox && !overlayCheckbox.checked) {
        oc.style.opacity = '0';
        return;
      }
      oc.style.opacity = '';
    }
    overlayCheckbox.addEventListener('change', function () {
      updateCanvasOverlay();
    });

    // ---- drag ----
    var dragging = false;
    var dragOffsetX = 0;
    var dragOffsetY = 0;
    var activeTab = 'images';
    var isPaused = false;
    var currentDrawState = null;
    var lastDrawPayload = null;
    var previewPixels = null;
    var previewBaseCanvas = null;
    var previewAnimationFrame = null;
    var previewRequestId = 0;
    var aspectLocked = false;
    var lockRatio = null;

    function hasActiveDraw() {
      return currentDrawState !== null && currentDrawState.status !== 'Cancelled';
    }
    function updateDrawButton() {
      drawBtn.textContent = hasActiveDraw() ? 'Stop' : 'Draw';
    }
    function clearActiveDrawUi() {
      drawCancelled = true;
      currentDrawState = null;
      isPaused = false;
      if (gifTimerId) { clearTimeout(gifTimerId); gifTimerId = null; }
      if (folderTimerId) { clearTimeout(folderTimerId); folderTimerId = null; }
      gifFrameIndex = 0;
      folderImageIndex = 0;
      updatePauseButton();
      updateDrawButton();
      updateActivePanel();
    }
    function fallbackLoadGif(file) {
      if (objectUrl) URL.revokeObjectURL(objectUrl);
      objectUrl = URL.createObjectURL(file);
      var img = new Image();
      img.onload = function () {
        gifFrames = null; gifFrameIndex = 0;
        originalImage = img; widthInput.value = img.width; heightInput.value = img.height;
        renderPreviewCanvas(); updateCanvasOverlay();
      };
      img.onerror = function () { selectedFile = null; originalImage = null; clearPreview('Failed to load image'); };
      img.src = objectUrl;
    }
    function startGifFrame(index) {
      drawCancelled = false;
      if (!gifFrames || index >= gifFrames.length) return;
      var frameDataUrl = gifFrames[index];
      var base64Data = frameDataUrl.split(',')[1];
      var w = clampDimension(widthInput.value);
      var h = clampDimension(heightInput.value);
      loadImage(frameDataUrl).then(function (img) {
        if (!img) return;
        originalImage = img;
        renderPreviewCanvas();
        updateCanvasOverlay();
        var payload = {
          x: Number(xInput.value),
          y: Number(yInput.value),
          width: w,
          height: h,
          mode: modeSelect.value,
          modeConfigs: getSelectedConfigs(),
          hasImage: true,
          protect: protect.checked,
          force: force.checked,
          preclaim: preclaim.checked,
          aggressive_mode: aggressive.checked,
          isCycle: false,
          imageData: base64Data
        };
        lastDrawPayload = payload;
        currentDrawState = {
          status: 'Drawing' + (gifFrames.length > 1 ? ' [' + (index + 1) + '/' + gifFrames.length + ']' : ''),
          x: payload.x, y: payload.y, width: payload.width, height: payload.height,
          mode: payload.mode, configs: payload.modeConfigs,
          fileName: selectedFile ? selectedFile.name : null
        };
        isPaused = false;
        updatePauseButton(); updateDrawButton(); updateActivePanel();
        send({ cmd: 'draw', payload: payload });
      });
    }
    function startFolderImage(index) {
      drawCancelled = false;
      if (!folderImages || index >= folderImages.length) return;
      var base64Data = folderImages[index];
      var w = clampDimension(widthInput.value);
      var h = clampDimension(heightInput.value);
      var img = new Image();
      img.onload = function () {
        originalImage = img;
        renderPreviewCanvas();
        updateCanvasOverlay();
        var payload = {
          x: Number(xInput.value),
          y: Number(yInput.value),
          width: w,
          height: h,
          mode: modeSelect.value,
          modeConfigs: getSelectedConfigs(),
          hasImage: true,
          protect: protect.checked,
          force: force.checked,
          preclaim: preclaim.checked,
          aggressive_mode: aggressive.checked,
          isCycle: false,
          imageData: base64Data
        };
        lastDrawPayload = payload;
        var total = folderImages.length;
        currentDrawState = {
          status: 'Drawing [' + (index + 1) + '/' + total + ']',
          x: payload.x, y: payload.y, width: payload.width, height: payload.height,
          mode: payload.mode, configs: payload.modeConfigs,
          fileName: folderFileNames ? folderFileNames[index] : null
        };
        isPaused = false;
        updatePauseButton(); updateDrawButton(); updateActivePanel();
        send({ cmd: 'draw', payload: payload });
      };
      img.onerror = function () { startFolderImage(index + 1); };
      img.src = 'data:image/png;base64,' + base64Data;
    }
    function renderActiveConfigs(configs) {
      if (!activeConfigs) return;
      activeConfigs.innerHTML = '';
      if (!configs.length) {
        activeConfigs.innerHTML = "<div class=\"ppjs-file-name\">No configs selected</div>";
        return;
      }
      for (var i = 0; i < configs.length; i++) {
        var chip = document.createElement('div');
        chip.className = 'ppjs-chip';
        chip.innerHTML = "<span>".concat(pretty(configs[i]), "</span>");
        activeConfigs.appendChild(chip);
      }
    }
    function updateControlButtons() {
      var active = hasActiveDraw();
      if (pauseBtn) pauseBtn.disabled = !active;
      if (cancelBtn) cancelBtn.disabled = !active;
    }
    function updatePauseButton() {
      if (!pauseBtn) return;
      var txt = pauseBtn.querySelector('#ppjs-pause-text');
      if (txt) txt.textContent = isPaused ? 'Start' : 'Pause';
      pauseBtn.classList.toggle('ppjs-paused', isPaused);
    }
    function setDrawStatus(status) {
      if (!currentDrawState)
        return;
      currentDrawState.status = status;
      updateActivePanel();
    }
    function updateActivePanel() {
      if (!currentDrawState) {
        if (activeStatus) activeStatus.textContent = 'Idle';
        if (activePosition) activePosition.textContent = '-';
        if (activeSize) activeSize.textContent = '-';
        if (activeMode) activeMode.textContent = '-';
        if (activeImage) activeImage.textContent = 'No active image';
        if (activeConfigs) activeConfigs.innerHTML = "<div class=\"ppjs-file-name\">No configs selected</div>";
        updateControlButtons();
        return;
      }
      if (activeStatus) activeStatus.textContent = currentDrawState.status;
      if (activePosition) activePosition.textContent = "".concat(currentDrawState.x, ", ").concat(currentDrawState.y);
      if (activeSize) activeSize.textContent = "".concat(currentDrawState.width, " \u00D7 ").concat(currentDrawState.height);
      if (activeMode) activeMode.textContent = pretty(currentDrawState.mode);
      if (activeImage) activeImage.textContent = currentDrawState.fileName != null ? currentDrawState.fileName : 'No active image';
      if (activeConfigs) renderActiveConfigs(currentDrawState.configs);
      updateControlButtons();
    }
    function clamp(value, min, max) {
      return Math.min(Math.max(value, min), max);
    }
    if (pauseBtn) pauseBtn.addEventListener('click', function () {
      if (!currentDrawState)
        return;
      isPaused = !isPaused;
      updatePauseButton();
      setDrawStatus(isPaused ? 'Paused' : 'Drawing');
      send({ cmd: isPaused ? 'pause' : 'start' });
    });
    if (cancelBtn) cancelBtn.addEventListener('click', function () {
      if (!currentDrawState)
        return;
      send({ cmd: 'cancel' });
      clearActiveDrawUi();
    });

    titlebar.addEventListener('mousedown', function (e) {
      var target = e.target;
      if (target.closest('button, input, select, label'))
        return;
      dragging = true;
      var rect = host.getBoundingClientRect();
      dragOffsetX = e.clientX - rect.left;
      dragOffsetY = e.clientY - rect.top;
      document.body.style.userSelect = 'none';
    });
    window.addEventListener('mousemove', function (e) {
      if (!dragging)
        return;
      var rect = host.getBoundingClientRect();
      var maxLeft = window.innerWidth - rect.width;
      var maxTop = window.innerHeight - rect.height;
      var nextLeft = clamp(e.clientX - dragOffsetX, 0, Math.max(0, maxLeft));
      var nextTop = clamp(e.clientY - dragOffsetY, 0, Math.max(0, maxTop));
      host.style.left = "".concat(nextLeft, "px");
      host.style.top = "".concat(nextTop, "px");
      host.style.right = 'auto';
    });
    window.addEventListener('mouseup', function () {
      dragging = false;
      document.body.style.userSelect = '';
    });

    function clampDimension(value) {
      var n = Number(value);
      if (!Number.isFinite(n))
        return 1;
      return Math.max(1, Math.floor(n));
    }

    var configSelectionOrder = [];
    function getSelectedConfigs() {
      return configSelectionOrder.slice();
    }
    function updateDropdownText() {
      var selected = getSelectedConfigs();
      if (selected.length === 0) {
        dropdownText.textContent = 'Select mode configs';
      }
      else if (selected.length === 1) {
        dropdownText.textContent = pretty(selected[0]);
      }
      else {
        dropdownText.textContent = "".concat(selected.length, " configs selected");
      }
    }
    function renderChips() {
      var selected = getSelectedConfigs();
      selectedConfigs.innerHTML = '';
      var loop = function (value) {
        var chip = document.createElement('div');
        chip.className = 'ppjs-chip';
        chip.innerHTML = "<span>".concat(pretty(value), "</span>");
        var remove = document.createElement('button');
        remove.type = 'button';
        remove.textContent = '\u00D7';
        remove.addEventListener('click', function () {
          var checkbox = configCheckboxes.find(function (input) { return input.value === value; });
          if (checkbox)
            checkbox.checked = false;
          syncConfigUi();
        });
        chip.appendChild(remove);
        selectedConfigs.appendChild(chip);
      };
      for (var i = 0; i < selected.length; i++) loop(selected[i]);
    }
    function updateMeta() {
      var width = clampDimension(widthInput.value);
      var height = clampDimension(heightInput.value);
      var mode = (modeSelect.options[modeSelect.selectedIndex] && modeSelect.options[modeSelect.selectedIndex].text) || 'Rows';
      var configs = getSelectedConfigs();
      var text = "".concat(width, " \u00D7 ").concat(height, " \u2022 ").concat(mode);
      if (configs.length)
        text += " \u2022 ".concat(configs.length, " config").concat(configs.length > 1 ? 's' : '');
      previewMeta.textContent = text;
    }
    function syncConfigUi() {
      updateDropdownText();
      renderChips();
      updateMeta();
    }
    function clearPreview(message) {
      if (message === void 0) { message = 'No image loaded'; }
      previewBox.innerHTML = "<span>".concat(message, "</span>");
      previewCanvas = null;
    }
    function scaleCanvasToFit() {
      if (!previewCanvas)
        return;
      var boxWidth = Math.max(1, previewBox.clientWidth - 32);
      var boxHeight = Math.max(1, previewBox.clientHeight - 32);
      var scale = Math.max(1, Math.min(boxWidth / previewCanvas.width, boxHeight / previewCanvas.height));
      previewCanvas.style.width = "".concat(Math.max(1, Math.floor(previewCanvas.width * scale)), "px");
      previewCanvas.style.height = "".concat(Math.max(1, Math.floor(previewCanvas.height * scale)), "px");
    }
    function renderPreviewCanvas() {
      if (!originalImage) {
        clearPreview();
        return;
      }
      var width = clampDimension(widthInput.value);
      var height = clampDimension(heightInput.value);
      previewBox.innerHTML = '';
      var canvas = document.createElement('canvas');
      canvas.className = 'ppjs-canvas';
      canvas.width = width;
      canvas.height = height;
      var ctx = canvas.getContext('2d');
      if (!ctx)
        return;
      ctx.imageSmoothingEnabled = false;
      ctx.clearRect(0, 0, width, height);
      ctx.drawImage(originalImage, 0, 0, width, height);
      previewCanvas = canvas;
      previewBox.appendChild(canvas);
      scaleCanvasToFit();
      updateMeta();
      updateCanvasOverlay();
    }
    function stopPreviewAnimation() {
      if (previewAnimationFrame !== null) {
        cancelAnimationFrame(previewAnimationFrame);
        previewAnimationFrame = null;
      }
    }
    function buildBasePreviewData(width, height) {
      if (!originalImage)
        return null;
      var canvas = document.createElement('canvas');
      canvas.width = width;
      canvas.height = height;
      var ctx = canvas.getContext('2d');
      if (!ctx)
        return null;
      ctx.imageSmoothingEnabled = false;
      ctx.clearRect(0, 0, width, height);
      ctx.drawImage(originalImage, 0, 0, width, height);
      var imageData = ctx.getImageData(0, 0, width, height);
      previewBaseCanvas = canvas;
      return imageData.data;
    }
    function renderSortedPreview(coords) {
      if (!originalImage) {
        clearPreview();
        return;
      }
      var width = clampDimension(widthInput.value);
      var height = clampDimension(heightInput.value);
      var sourcePixels = buildBasePreviewData(width, height);
      if (!sourcePixels) {
        clearPreview('Failed to build preview');
        return;
      }
      stopPreviewAnimation();
      previewRequestId += 1;
      var requestId = previewRequestId;
      previewBox.innerHTML = '';
      var canvas = document.createElement('canvas');
      canvas.className = 'ppjs-canvas';
      canvas.width = width;
      canvas.height = height;
      var ctx = canvas.getContext('2d');
      if (!ctx)
        return;
      ctx.imageSmoothingEnabled = false;
      var output = new Uint8ClampedArray(width * height * 4);
      var imageData = new ImageData(output, width, height);
      previewCanvas = canvas;
      previewBox.appendChild(canvas);
      scaleCanvasToFit();
      var durationMs = 5000;
      var totalSteps = Math.max(1, coords.length);
      function copyPixel(x, y) {
        if (x < 0 || y < 0 || x >= width || y >= height)
          return;
        var idx = (y * width + x) * 4;
        output[idx] = sourcePixels[idx];
        output[idx + 1] = sourcePixels[idx + 1];
        output[idx + 2] = sourcePixels[idx + 2];
        output[idx + 3] = sourcePixels[idx + 3];
      }
      var drawnCount = 0;
      var start = performance.now();
      function frame(now) {
        if (requestId !== previewRequestId)
          return;
        var elapsed = now - start;
        var progress = Math.min(1, elapsed / durationMs);
        var targetCount = Math.floor(progress * totalSteps);
        while (drawnCount < targetCount) {
          var coord = coords[drawnCount];
          if (coord) {
            copyPixel(coord[0], coord[1]);
          }
          drawnCount += 1;
        }
        ctx.putImageData(imageData, 0, 0);
        if (progress < 1) {
          previewAnimationFrame = requestAnimationFrame(frame);
        }
        else {
          while (drawnCount < totalSteps) {
            var coord2 = coords[drawnCount];
            if (coord2) {
              copyPixel(coord2[0], coord2[1]);
            }
            drawnCount += 1;
          }
          ctx.putImageData(imageData, 0, 0);
          previewAnimationFrame = null;
        }
      }
      previewAnimationFrame = requestAnimationFrame(frame);
    }

    dropdownBtn.addEventListener('click', function (e) {
      e.stopPropagation();
      dropdown.classList.toggle('ppjs-open');
    });
    root.addEventListener('click', function (e) {
      var path = e.composedPath();
      if (!path.includes(dropdown)) {
        dropdown.classList.remove('ppjs-open');
      }
    });
    configCheckboxes.forEach(function (input) {
      input.addEventListener('change', function () {
        if (input.checked) {
          if (!configSelectionOrder.includes(input.value)) {
            configSelectionOrder.push(input.value);
          }
        }
        else {
          configSelectionOrder = configSelectionOrder.filter(function (value) { return value !== input.value; });
        }
        syncConfigUi();
      });
    });
    previewBox.addEventListener('click', function () { imageUpload.click(); });

    async function fileToB64(file) {
      var buf = await file.arrayBuffer();
      var bytes = new Uint8Array(buf);
      var bin = '';
      var chunk = 0x8000;
      for (var i = 0; i < bytes.length; i += chunk) {
        bin += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk));
      }
      return btoa(bin);
    }

    imageUpload.addEventListener('change', function (e) {
      var file = e.target.files && e.target.files[0];
      if (!file)
        return;
      selectedFile = file;
      cachedImageBase64 = null;
      gifFrames = null;
      gifFrameIndex = 0;
      folderImages = null;
      folderImageIndex = 0;
      folderFileNames = null;
      if (folderInfo) folderInfo.textContent = '';
      if (/\.gif$/i.test(file.name) || file.type === 'image/gif') {
        extractGifFrames(file).then(function (frames) {
          if (frames && frames.length > 0) {
            gifFrames = frames;
            gifFrameIndex = 0;
            loadImage(frames[0]).then(function (img) {
              if (img) { originalImage = img; widthInput.value = img.width; heightInput.value = img.height; renderPreviewCanvas(); updateCanvasOverlay(); }
              else { fallbackLoadGif(file); }
            });
          } else {
            fallbackLoadGif(file);
          }
        });
      } else {
        if (objectUrl) URL.revokeObjectURL(objectUrl);
        objectUrl = URL.createObjectURL(file);
        var img = new Image();
        img.onload = function () {
          originalImage = img;
          widthInput.value = img.width;
          heightInput.value = img.height;
          renderPreviewCanvas();
          updateCanvasOverlay();
          if (/\.webp$/i.test(file.name) || file.type === 'image/webp') {
            var c = document.createElement('canvas');
            c.width = img.width;
            c.height = img.height;
            var ctx = c.getContext('2d');
            if (ctx) { ctx.drawImage(img, 0, 0); cachedImageBase64 = c.toDataURL('image/png').split(',')[1]; }
          }
        };
        img.onerror = function () {
          selectedFile = null;
          originalImage = null;
          clearPreview('Failed to load image');
        };
        img.src = objectUrl;
      }
    });
    folderInput.addEventListener('change', function (e) {
      selectedFile = null;
      cachedImageBase64 = null;
      gifFrames = null;
      gifFrameIndex = 0;
      var files = Array.from(e.target.files || []);
      var imageFiles = files.filter(function (f) { return /\.(png|jpg|jpeg|gif|bmp|webp)$/i.test(f.name); }).sort(function (a, b) { return a.lastModified - b.lastModified; });
      if (!imageFiles.length) { folderInfo.textContent = 'No images found'; return; }
      folderInfo.textContent = 'Reading ' + imageFiles.length + ' images...';
      var readers = imageFiles.map(function (f) {
        return new Promise(function (resolve) {
          var r = new FileReader();
          r.onload = function () { resolve({ name: f.name, data: r.result.split(',')[1] }); };
          r.readAsDataURL(f);
        });
      });
      Promise.all(readers).then(function (results) {
        folderImages = results.map(function (r) { return r.data; });
        folderFileNames = results.map(function (r) { return r.name; });
        folderImageIndex = 0;
        folderInfo.textContent = folderImages.length + ' images loaded';
        selectedFile = null;
        var first = results[0];
        var img = new Image();
        img.onload = function () {
          originalImage = img;
          widthInput.value = img.width;
          heightInput.value = img.height;
          renderPreviewCanvas();
          updateCanvasOverlay();
          previewMeta.textContent = folderImages.length + ' images \u2022 ' + img.width + ' \u00D7 ' + img.height;
        };
        img.onerror = function () { clearPreview('Failed to load first image'); };
        img.src = 'data:image/png;base64,' + first.data;
      });
    });
    folderBtn.addEventListener('click', function () { folderInput.click(); });

    htmlQuickBtn.addEventListener('click', function () { htmlUpload.click(); });
    htmlUpload.addEventListener('change', function (e) {
      var file = e.target.files && e.target.files[0];
      if (!file) return;
      var reader = new FileReader();
      reader.onload = function () {
        var htmlContent = reader.result;
        send({ cmd: 'render-html', payload: { html: htmlContent, fileName: file.name } });
      };
      reader.onerror = function () { clearPreview('Failed to read HTML file'); };
      reader.readAsText(file);
    });

    var aspectUpdating = false;
    function updateAspect(sourceIsWidth) {
      if (!aspectLocked || aspectUpdating || !lockRatio) return;
      aspectUpdating = true;
      if (sourceIsWidth) {
        heightInput.value = Math.max(1, Math.round(clampDimension(widthInput.value) / lockRatio));
      } else {
        widthInput.value = Math.max(1, Math.round(clampDimension(heightInput.value) * lockRatio));
      }
      aspectUpdating = false;
    }
    function onWidthChange() { updateAspect(true); renderPreviewCanvas(); updateCanvasOverlay(); }
    function onHeightChange() { updateAspect(false); renderPreviewCanvas(); updateCanvasOverlay(); }
    widthInput.addEventListener('input', onWidthChange);
    widthInput.addEventListener('change', onWidthChange);
    heightInput.addEventListener('input', onHeightChange);
    heightInput.addEventListener('change', onHeightChange);

    var linkIcon = root.getElementById('ppjs-link-icon');
    var unlinkIcon = root.getElementById('ppjs-unlink-icon');
    aspectBtn.addEventListener('click', function () {
      aspectLocked = !aspectLocked;
      aspectBtn.title = aspectLocked ? 'Unlock aspect ratio' : 'Lock aspect ratio';
      linkIcon.style.display = aspectLocked ? '' : 'none';
      unlinkIcon.style.display = aspectLocked ? 'none' : '';
      if (aspectLocked) {
        lockRatio = clampDimension(widthInput.value) / clampDimension(heightInput.value);
      } else {
        lockRatio = null;
      }
    });
    xInput.addEventListener('input', updateCanvasOverlay);
    yInput.addEventListener('input', updateCanvasOverlay);
    modeSelect.addEventListener('change', updateMeta);

    previewBtn.addEventListener('click', async function () {
      var imageData = null;
      if (cachedImageBase64) {
        imageData = cachedImageBase64;
      } else if (selectedFile) {
        imageData = await fileToB64(selectedFile);
        cachedImageBase64 = imageData;
      }
      var payload = {
        width: clampDimension(widthInput.value),
        height: clampDimension(heightInput.value),
        mode: modeSelect.value,
        modeConfigs: getSelectedConfigs(),
        hasImage: !!selectedFile,
        imageData: imageData
      };
      if (!payload.hasImage || !payload.imageData) {
        clearPreview('No image loaded');
        return;
      }
      stopPreviewAnimation();
      clearPreview('Sorting preview...');
      var modeLabel = (modeSelect.options[modeSelect.selectedIndex] && modeSelect.options[modeSelect.selectedIndex].text) || 'Rows';
      var configs = payload.modeConfigs;
      var metaText = "".concat(payload.width, " \u00D7 ").concat(payload.height, " \u2022 ").concat(modeLabel);
      if (configs.length)
        metaText += " \u2022 ".concat(configs.length, " config").concat(configs.length > 1 ? 's' : '');
      metaText += ' \u2022 Previewing';
      previewMeta.textContent = metaText;
      send({ cmd: 'sort', payload: payload });
    });

    var selecting = false;
    function updateSelecting() {
      var cursor = document.getElementById('cursor');
      if (!cursor)
        return;
      var existing = cursor.querySelector('#ppjs-info');
      if (existing) existing.remove();
      if (selecting) {
        var ele = document.createElement('div');
        ele.id = 'ppjs-info';
        ele.innerText = 'Selecting Location';
        cursor.appendChild(ele);
      }
    }
    selectBtn.addEventListener('click', function () {
      selecting = !selecting;
      updateSelecting();
    });
    var selectShortcutKey = 'b';
    var capturingKey = false;
    function applySelectShortcut(key) {
      selectShortcutKey = key;
      if (selectKeyBtn)
        selectKeyBtn.textContent = key.toUpperCase();
    }
    document.addEventListener('keydown', function (e) {
      if (capturingKey) {
        e.preventDefault();
        e.stopPropagation();
        if (e.key && e.key.length === 1) {
          capturingKey = false;
          applySelectShortcut(e.key.toLowerCase());
          selectKeyBtn.classList.remove('ppjs-key-capturing');
        }
        else if (e.key === 'Escape') {
          capturingKey = false;
          selectKeyBtn.classList.remove('ppjs-key-capturing');
        }
        return;
      }
      if (e.key && e.key.toLowerCase() === selectShortcutKey && !e.ctrlKey && !e.metaKey && !e.altKey) {
        var tag = document.activeElement ? document.activeElement.tagName : '';
        if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT')
          return;
        selecting = !selecting;
        updateSelecting();
      }
    }, true);
    if (selectKeyBtn) {
      selectKeyBtn.addEventListener('click', function () {
        capturingKey = true;
        selectKeyBtn.textContent = '...';
        selectKeyBtn.classList.add('ppjs-key-capturing');
      });
    }

    drawBtn.addEventListener('click', async function () {
      if (hasActiveDraw()) {
        send({ cmd: 'cancel' });
        clearActiveDrawUi();
        return;
      }
      if (gifFrames && gifFrames.length > 0) {
        startGifFrame(gifFrameIndex);
        return;
      }
      if (folderImages && folderImages.length > 0) {
        startFolderImage(folderImageIndex);
        return;
      }
      drawCancelled = false;
      var imageData = null;
      if (cachedImageBase64) {
        imageData = cachedImageBase64;
      } else if (selectedFile) {
        imageData = await fileToB64(selectedFile);
        cachedImageBase64 = imageData;
      }
      var payload = {
        x: Number(xInput.value),
        y: Number(yInput.value),
        width: clampDimension(widthInput.value),
        height: clampDimension(heightInput.value),
        mode: modeSelect.value,
        modeConfigs: getSelectedConfigs(),
        hasImage: !!selectedFile,
        protect: protect.checked,
        force: force.checked,
        preclaim: preclaim.checked,
        aggressive_mode: aggressive.checked,
        isCycle: !folderImages && !gifFrames,
        imageData: imageData
      };
      lastDrawPayload = payload;
      currentDrawState = {
        status: 'Drawing',
        x: payload.x,
        y: payload.y,
        width: payload.width,
        height: payload.height,
        mode: payload.mode,
        configs: payload.modeConfigs,
        fileName: (selectedFile && selectedFile.name) != null ? selectedFile.name : null
      };
      isPaused = false;
      updatePauseButton();
      updateDrawButton();
      updateActivePanel();
      send({ cmd: 'draw', payload: payload });
    });

    toggleBtn.addEventListener('click', function () {
      var hidden = body.style.display === 'none';
      body.style.display = hidden ? '' : 'none';
      toggleBtn.textContent = hidden ? 'Hide' : 'Show';
    });
    window.addEventListener('resize', function () {
      scaleCanvasToFit();
      var rect = host.getBoundingClientRect();
      var maxLeft = Math.max(0, window.innerWidth - rect.width);
      var maxTop = Math.max(0, window.innerHeight - rect.height);
      host.style.left = "".concat(clamp(rect.left, 0, maxLeft), "px");
      host.style.top = "".concat(clamp(rect.top, 0, maxTop), "px");
      host.style.right = 'auto';
    });

    syncConfigUi();
    updateMeta();
    clearPreview();
    updatePauseButton();
    updateDrawButton();
    updateActivePanel();

    function waitForObj(propName, options) {
      var scope = (options && options.root) || window;
      return new Promise(function (resolve, reject) {
        if (scope[propName] !== undefined) {
          return resolve(scope[propName]);
        }
        var value;
        try {
          Object.defineProperty(scope, propName, {
            configurable: true,
            enumerable: true,
            set: function (v) {
              value = v;
              delete scope[propName];
              scope[propName] = v;
              resolve(v);
            },
            get: function () {
              return value;
            }
          });
        }
        catch (err) {
          reject(err);
        }
      });
    }
    waitForObj('painting').then(function (painting) {
      updateCanvasOverlay();
      painting.addEventListener('click', function (e) {
        if (selecting) {
          selecting = false;
          updateSelecting();
          e.stopPropagation();
          var coordsEl = document.getElementById('coordinates');
          var parts = ((coordsEl && coordsEl.innerText) || '').split(',');
          xInput.value = parts[0];
          yInput.value = parts[1];
          updateCanvasOverlay();
        }
      });
    }).catch(function () { /* site farkli davranirsa sessizce atla */ });

    window.__ppjsHandleSortedPreview = function (coords) {
      if (!Array.isArray(coords))
        return;
      renderSortedPreview(coords);
    };
    window.__ppjsClearActiveDrawUi = clearActiveDrawUi;
    window.__ppjsStartGifFrame = startGifFrame;
    window.__ppjsStartFolderImage = startFolderImage;
    window.__ppjsRedraw = function () {
      if (lastDrawPayload) {
        // CYCLE (dahili ozellik, her zaman acik): ayni payload yeniden
        // gonderilir. Cekirdek AKILLI cycle yapar: dogru pikseller
        // basilmaz+koruma tazelenir, sadece bozuklar/eksikler 94pps ile
        // basilir. Force checkbox isaretliyse tam baskim yapilir.
        send({ cmd: 'draw', payload: lastDrawPayload });
      } else {
        currentDrawState = null;
        isPaused = false;
        gifFrameIndex = 0;
        folderImageIndex = 0;
        updatePauseButton();
        updateDrawButton();
        updateActivePanel();
      }
    };

    // ---- core events ----
    window.__ppEvent = function (ev) {
      switch (ev.type) {
        case 'pps': {
          if (window.__ppjsPpsEl) window.__ppjsPpsEl.textContent = ev.value + ' pps';
          break;
        }
        case 'stats': {
          // ppjs-send/ppjs-confirm referansta yok; pps gostergesi confirm degerini alir
          if (window.__ppjsPpsEl && typeof ev.confirm === 'number') {
            window.__ppjsPpsEl.textContent = ev.confirm + ' pps';
          }
          break;
        }
        case 'sorted': {
          var handler = window.__ppjsHandleSortedPreview;
          if (handler) handler(ev.coords);
          break;
        }
        case 'draw_finished': {
          if (drawCancelled) { drawCancelled = false; break; }
          if (gifFrames && gifFrames.length > 1 && gifFrameIndex + 1 < gifFrames.length) {
            gifFrameIndex++;
            gifTimerId = setTimeout(function () { gifTimerId = null; var fn = window.__ppjsStartGifFrame; if (fn) fn(gifFrameIndex); }, 500);
          } else if (gifFrames && gifFrames.length > 1) {
            gifFrameIndex = 0;
            gifTimerId = setTimeout(function () { gifTimerId = null; var fn = window.__ppjsStartGifFrame; if (fn) fn(gifFrameIndex); }, 500);
          } else if (folderImages && folderImages.length > 1 && folderImageIndex + 1 < folderImages.length) {
            folderImageIndex++;
            folderTimerId = setTimeout(function () { folderTimerId = null; var fn = window.__ppjsStartFolderImage; if (fn) fn(folderImageIndex); }, folderDelaySec * 1000);
          } else if (folderImages && folderImages.length > 1) {
            folderImageIndex = 0;
            folderTimerId = setTimeout(function () { folderTimerId = null; var fn = window.__ppjsStartFolderImage; if (fn) fn(folderImageIndex); }, folderDelaySec * 1000);
          } else {
            var redraw = window.__ppjsRedraw;
            if (redraw) {
              // Core 0 piksel döndürürse draw_finished gelmeyecek; yine de güvenlik için gecikme
              setTimeout(redraw, 500);
            }
          }
          break;
        }
        case 'html_rendered': {
          selectedFile = null;
          cachedImageBase64 = null;
          gifFrames = null;
          gifFrameIndex = 0;
          folderImages = null;
          folderImageIndex = 0;
          folderFileNames = null;
          if (folderInfo) folderInfo.textContent = '';
          if (typeof ev.value === 'string' && ev.value.indexOf('ERROR:') === 0) {
            originalImage = null;
            clearPreview('HTML error: ' + ev.value.slice(6));
            break;
          }
          var img = new Image();
          img.onload = function () {
            originalImage = img;
            widthInput.value = img.width;
            heightInput.value = img.height;
            renderPreviewCanvas();
            updateCanvasOverlay();
          };
          img.onerror = function () {
            selectedFile = null;
            originalImage = null;
            clearPreview('Failed to render HTML');
          };
          img.src = 'data:image/png;base64,' + ev.value;
          break;
        }
        case 'close': {
          window.location.reload();
          break;
        }
        case 'status': {
          if (!hasActiveDraw() && previewMeta) previewMeta.textContent = ev.msg;
          break;
        }
        case 'init_ok': {
          if (previewMeta) previewMeta.textContent = 'Bagli /' + ev.board + ' \u2022 hazir';
          break;
        }
        case 'init_fail': {
          clearPreview(ev.msg || 'Init failed');
          break;
        }
        default: {
          console.log('<UNIMPLEMENTED>', ev.type, ev);
          break;
        }
      }
    };

    // ---- init handshake (preload.js DOMContentLoaded equivalent) ----
    function postInit() {
      var boardID = Number(location.pathname.substring(1).split("-")[0]);
      var cookieParts = document.cookie.split(";").map(function (k) { return k.trim().split("="); });
      var cookies = {};
      for (var i = 0; i < cookieParts.length; i++) {
        var p = cookieParts[i];
        if (!p[0]) continue;
        cookies[p[0]] = p.length > 2 ? p.slice(1).join('=') : (p[1] || '');
      }
      send({
        cmd: 'init',
        boardID: boardID,
        cookies: cookies,
        ua: navigator.userAgent
      });
    }
    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', postInit);
    else postInit();

    window.addEventListener('beforeunload', function () {
      send({ cmd: 'close' });
    });
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', injectOverlay);
  else injectOverlay();
})();
