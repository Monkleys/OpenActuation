const GAP = 0.06, TAPER = 0.11;   // keycap geometry of the renders, in key units
const MIN_ACT = 0.2;
const $ = id => document.getElementById(id);
const send = m => window.ipc.postMessage(JSON.stringify(m));

let ART = null;                   // art.json: how the renders are laid out
let U = 40, K = 1;                // on-screen pixels per key unit, and per rendered pixel
let deviceId, layout = null;      // the connected keyboard
const keys = {};                  // key id -> {el, lg, val, ring, size, x, y, w, h, frame, name}
let order = [];                   // key ids in reading order
const selected = new Set();

// ---- settings state ----
let S = {actuation_mm: 2.6, release_gap_mm: 0.3, full_travel_mm: 3.6, per_key: {}, mac_modifiers: 'standard', run_as_admin: true};
let startup = {enabled: false, admin: false}, busy = false, paused = false;
const actOf = c => S.per_key[c] ?? S.actuation_mm;
const relOf = v => Math.max(0.1, v - S.release_gap_mm);
const mmOf = d => d / 255 * S.full_travel_mm;
const mm = v => v.toFixed(2) + ' mm';
const round = v => +(Math.round(v / 0.05) * 0.05).toFixed(2);

// ---- keyboard: drawn from the connected keyboard's layout ----
const FULL_SIZE = {width: 22.5, height: 6.25};  // the empty case while no keyboard is connected

/// The rendered keycap for a key size, or the nearest one for sizes that weren't rendered.
function sizeFor(w, h) {
  if (ART.sizes[`${w}x${h}`]) return ART.sizes[`${w}x${h}`];
  let best = null, dist = Infinity;
  for (const [name, size] of Object.entries(ART.sizes)) {
    const [sw, sh] = name.split('x').map(Number);
    const d = Math.abs(sw - w) + 4 * Math.abs(sh - h);
    if (d < dist) { dist = d; best = size; }
  }
  return best;
}

function buildBoard(device, info) {
  deviceId = device ? device.id : null;
  layout = null; selected.clear();
  for (const id of Object.keys(keys)) {
    keys[id].el.remove(); keys[id].ring.remove(); keys[id].hit.remove(); delete keys[id];
  }
  if (device) {
    const ks = device.layout.keys;
    layout = {keys: ks, width: Math.max(...ks.map(k => k.x + k.w)), height: Math.max(...ks.map(k => k.y + k.h))};
    for (const lk of ks) {
      const ki = info[lk.id] || {name: `Key ${lk.id}`, legend: '', tone: 'dark'};
      const size = sizeFor(lk.w, lk.h), slate = ki.tone !== 'light';
      const el = document.createElement('button');
      el.className = 'key' + (slate ? ' slate' : '');
      el.tabIndex = -1;
      el.style.backgroundImage = `url("assets/${size[slate ? 'slate' : 'ivory']}")`;
      el.setAttribute('aria-label', ki.name);
      el.setAttribute('aria-pressed', 'false');
      el.innerHTML = '<span class="lg"></span><span class="val num"></span>';
      el.firstChild.textContent = ki.legend;
      el.onclick = () => toggleKey(String(lk.id));   // Enter or Space from the keyboard
      $('keys').appendChild(el);
      const ring = document.createElement('span');
      ring.className = 'ring';
      $('rings').appendChild(ring);
      const hit = document.createElement('span');
      hit.className = 'hit';
      hit.title = ki.name;
      hit.onclick = () => toggleKey(String(lk.id));
      $('hits').appendChild(hit);
      el.addEventListener('focus', () => ring.classList.toggle('focus', el.matches(':focus-visible')));
      el.addEventListener('blur', () => ring.classList.remove('focus'));
      keys[lk.id] = {el, ring, hit, lg: el.firstChild, val: el.lastChild, size,
                     x: lk.x, y: lk.y, w: lk.w, h: lk.h, frame: -1, name: ki.name};
    }
    order = Object.keys(keys).sort((a, b) => keys[a].y - keys[b].y || keys[a].x - keys[b].x);
    if (order.length) keys[order[0]].el.tabIndex = 0;
  }
  $('noDevice').hidden = !!device;
  $('device').textContent = device ? device.name : 'No keyboard';
  layoutBoard();
}

function layoutBoard() {
  const c = ART.case, [wx0, wy0, wx1, wy1] = c.well, [mx, my] = c.wellMargin;
  const L = wx0, T = wy0, R = c.w - wx1, B = c.h - wy1;   // image slices around the plate
  const dims = layout || FULL_SIZE;
  // the case spans its fixed borders plus the layout: solve for pixels per key unit
  U = $('board').clientWidth / ((L + R) / ART.px + dims.width + 2 * mx);
  K = U / ART.px;
  const innerW = (dims.width + 2 * mx) * U, innerH = (dims.height + 2 * my) * ART.pitch * U;
  const W = L * K + innerW + R * K, H = T * K + innerH + B * K;
  Object.assign($('case').style, {
    width: W + 'px', height: H + 'px',
    borderWidth: `${T * K}px ${R * K}px ${B * K}px ${L * K}px`,
    borderImageSource: `url("assets/${c.file}")`,
    borderImageSlice: `${T} ${R} ${B} ${L} fill`,
  });
  $('board').style.height = H + 'px';
  $('board').style.setProperty('--u', U + 'px');
  // the badge and the lamps sit centred on the strip of case above the keys
  const faceMid = (c.topFace[0] + c.topFace[1]) / 2 * K;
  Object.assign($('badge').style, {left: L * K + 0.1 * U + 'px', top: faceMid - ART.badge.h * K / 2 + 'px', width: ART.badge.w * K + 'px'});
  Object.assign($('lamps').style, {right: R * K + 0.4 * U + 'px', top: faceMid - $('lamps').offsetHeight / 2 + 'px'});
  Object.assign($('noDevice').style, {top: T * K + innerH / 2 - 20 + 'px'});
  const ox = L * K + c.origin[0] * K, oy = T * K + c.origin[1] * K;
  const o = ART.capOutline;
  for (const [id, k] of Object.entries(keys)) {
    const rowCentre = k.y + (k.h - 1) / 2;
    const keyLeft = ox + (k.x - ART.pad) * U;
    const keyTop = oy + rowCentre * ART.pitch * U - k.size.labelTop[0] * k.size.h * K;
    Object.assign(k.el.style, {
      left: keyLeft + 'px',
      top: keyTop + 'px',
      width: k.size.w * K + 'px', height: k.size.h * K + 'px',
      backgroundSize: `${ART.frames * 100}% 100%`,
      fontSize: Math.max(9, 0.2 * U) + 'px',
    });
    const left = (ART.pad + GAP / 2 + TAPER + 0.07) * U + 'px';
    k.lg.style.left = left; k.val.style.left = left;
    // The outline of the keycap in the render, in rendered pixels from the frame's edges. Rows
    // overlap in the render: a key with another directly below it shows only down to where that
    // key's cap starts, so the outline stops there instead of running onto the next row.
    // The outline is drawn on the cap's own ink line (`inset` rendered pixels inside its outer
    // edge), so outlines on neighbouring keys keep the gap between the caps and never touch.
    const inset = 3;
    const below = Object.values(keys).some(b => Math.abs(b.y - (k.y + k.h)) < 0.01
      && b.x < k.x + k.w - 0.01 && b.x + b.w > k.x + 0.01);
    const top = o.top + inset;
    const bottom = below ? o.top + k.h * ART.pitch * ART.px - inset - 2 : k.size.h - o.bottom - inset;
    k.ringH = (bottom - top) * K;
    k.ringCut = below;   // pressing sinks the cap, but the edge of the row below stays put
    k.ringRel = top * K;   // the outline's top, from the key's own top
    k.ringTop = keyTop + k.ringRel;
    Object.assign(k.ring.style, {
      left: keyLeft + (o.left + inset) * K + 'px', width: (k.size.w - o.left - o.right - 2 * inset) * K + 'px',
      height: k.ringH + 'px', borderRadius: o.radius * K + 'px',
      borderWidth: Math.max(2, 5 * K) + 'px',
    });
    // the click area: the whole cap, down to where the row below starts, so a click anywhere on a
    // key's visible cap selects that key and never the one under it
    const hitBottom = below ? o.top + k.h * ART.pitch * ART.px : k.size.h - o.bottom;
    Object.assign(k.hit.style, {
      left: keyLeft + o.left * K + 'px', width: (k.size.w - o.left - o.right) * K + 'px',
      top: keyTop + o.top * K + 'px', height: (hitBottom - o.top) * K + 'px',
    });
    k.frame = -1; setFrame(id, 0);
  }
}

function setFrame(id, f) {
  const k = keys[id];
  if (k.frame === f) return;
  k.frame = f;
  k.el.style.backgroundPosition = `${f / (ART.frames - 1) * 100}% 0`;
  // legend near the top left of the key top, sinking with the key; the value sits under it
  const sink = (k.size.labelTop[f] - k.size.labelTop[0]) * k.size.h * K;
  const top = (k.size.labelTop[f] * k.size.h - 0.13 * ART.px) * K;
  k.lg.style.top = top + 'px';
  // the value sits under the legend, but never lower than the part of the cap that can be seen
  const visibleBottom = k.ringCut ? k.ringRel + k.ringH : k.size.h * K;
  const line = Math.max(9, 0.2 * U) * 1.3;
  const edge = Math.max(2, 5 * K) + 2;   // the outline's width, and a little air
  k.val.style.top = Math.min(top + 0.3 * U, visibleBottom - line - edge) + 'px';
  // the outline's top sinks with the cap; where a key below hides the cap's lower part, the
  // outline's bottom stays at that key's edge, so it never runs onto it
  k.ring.style.top = k.ringTop + sink + 'px';
  k.ring.style.height = (k.ringCut ? k.ringH - sink : k.ringH) + 'px';
}

function toggleKey(id) {
  if (selected.has(id)) selected.delete(id); else selected.add(id);
  for (const k of Object.values(keys)) k.el.tabIndex = -1;
  keys[id].el.tabIndex = 0;
  render();
}
function clearSelection() { selected.clear(); render(); }

// Arrow keys move across the board; Enter or Space selects. One key is in the tab order at a time.
$('keys').addEventListener('keydown', e => {
  const cur = Object.keys(keys).find(id => keys[id].el === document.activeElement);
  if (cur == null) return;
  const k = keys[cur], cx = k.x + k.w / 2, cy = k.y + k.h / 2;
  let next = null;
  if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
    const i = order.indexOf(cur) + (e.key === 'ArrowRight' ? 1 : -1);
    next = order[Math.max(0, Math.min(order.length - 1, i))];
  } else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
    const dir = e.key === 'ArrowDown' ? 1 : -1;
    let best = Infinity;
    for (const id of order) {
      const o = keys[id], dy = (o.y + o.h / 2 - cy) * dir;
      if (dy <= 0.1) continue;
      const d = dy * 4 + Math.abs(o.x + o.w / 2 - cx);
      if (d < best) { best = d; next = id; }
    }
  } else return;
  e.preventDefault();
  if (next != null) { k.el.tabIndex = -1; keys[next].el.tabIndex = 0; keys[next].el.focus(); }
});
addEventListener('keydown', e => { if (e.key === 'Escape' && selected.size) clearSelection(); });

// ---- editing: the selected keys, or the shared point when nothing is selected ----
const editedValue = () => selected.size ? actOf([...selected][0]) : S.actuation_mm;

function setActuation(v) {
  v = round(Math.min(S.full_travel_mm, Math.max(MIN_ACT, v)));
  if (!selected.size) S.actuation_mm = v;
  else for (const id of selected) S.per_key[id] = v;
  save();
}

let saveTimer = null;
function save() {
  render();
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => send({cmd: 'save', settings: S}), 150);
}

const setSwitch = (el, on) => el.setAttribute('aria-checked', on ? 'true' : 'false');

function render() {
  for (const [c, k] of Object.entries(keys)) {
    k.val.textContent = c in S.per_key ? S.per_key[c].toFixed(2) : '';
    k.el.setAttribute('aria-pressed', selected.has(c) ? 'true' : 'false');
    k.ring.classList.toggle('on', selected.has(c));
  }

  const n = selected.size, ids = [...selected];
  if (!n) {
    $('target').textContent = 'All keys';
    const own = Object.keys(S.per_key).length;
    $('targetHint').textContent = own
      ? `${own === 1 ? '1 key has its' : own + ' keys have their'} own point, written on the key${own === 1 ? '' : 's'}. Select keys to change it.`
      : 'Select keys on the keyboard to give them their own point';
  } else {
    $('target').textContent = ids.slice(0, 6).map(id => keys[id].name).join(', ') + (n > 6 ? ` and ${n - 6} more` : '');
    const vals = new Set(ids.map(actOf)), anyOwn = ids.some(id => id in S.per_key);
    $('targetHint').textContent = vals.size > 1 ? 'These keys have different points. A new value sets them all.'
      : anyOwn ? (n === 1 ? 'This key has its own point' : 'These keys have their own point')
      : `${n === 1 ? 'Uses' : 'Use'} the shared ${mm(S.actuation_mm)}. Change it to give ${n === 1 ? 'it its' : 'them their'} own.`;
  }
  $('useShared').hidden = !ids.some(id => id in S.per_key);
  $('done').hidden = !n;

  const v = editedValue();
  $('nAct').max = S.full_travel_mm;
  if (document.activeElement !== $('nAct')) $('nAct').value = v.toFixed(2);
  $('tube').setAttribute('aria-valuemax', S.full_travel_mm);
  $('tube').setAttribute('aria-valuenow', v);
  $('tube').setAttribute('aria-valuetext', mm(v));

  if (document.activeElement !== $('nGap')) $('nGap').value = S.release_gap_mm.toFixed(2);
  if (document.activeElement !== $('nFull')) $('nFull').value = S.full_travel_mm.toFixed(2);
  setSwitch($('kMac'), S.mac_modifiers === 'ctrl_is_command');
  setSwitch($('kStart'), startup.enabled);
  setSwitch($('kAdmin'), startup.enabled ? startup.admin : S.run_as_admin);
  setSwitch($('kPause'), paused);
  $('kStart').disabled = $('kAdmin').disabled = busy;
  $('startHint').textContent = busy ? 'Changing…' : '';
  drawLines();
  dirty = true;
}

// ---- depth tube ----
const EXT = 1.2;  // the tube runs 20% past the sensor's range, so "at the limit" never looks like "fully down"
const TUBE = 340;
const at = v => Math.max(0, v) / (S.full_travel_mm * EXT) * TUBE;

function drawLines() {
  const v = editedValue(), rel = relOf(v);
  $('lnAct').style.top = $('tAct').style.top = at(v) + 'px';
  $('lnRel').style.top = at(rel) + 'px';
  $('tRel').style.top = Math.min(at(rel), at(v) - 18) + 'px';   // keep the two labels apart
  $('tAct').innerHTML = `<b>Fires ${mm(v)}</b>`;
  $('tRel').textContent = `Releases ${mm(rel)}`;
  const limitTop = at(S.full_travel_mm);
  $('limit').style.height = (TUBE - limitTop) + 'px';
  $('tLimit').style.top = (limitTop + TUBE) / 2 + 'px';
  const sc = $('scale');
  if (sc.dataset.f == S.full_travel_mm) return;
  sc.dataset.f = S.full_travel_mm; sc.innerHTML = '';
  for (let x = 0; x <= S.full_travel_mm * EXT + 1e-6; x += 0.5) {
    const t = document.createElement('span'); t.className = 'num';
    t.style.top = at(x) + 'px'; t.textContent = x.toFixed(1);
    sc.appendChild(t);
  }
}

// drag the red line, or use the arrow keys on the tube
function fromPointer(e) {
  const r = $('tube').getBoundingClientRect();
  setActuation((e.clientY - r.top) / TUBE * S.full_travel_mm * EXT);
}
$('tube').addEventListener('pointerdown', e => { $('tube').setPointerCapture(e.pointerId); fromPointer(e); });
$('tube').addEventListener('pointermove', e => { if ($('tube').hasPointerCapture(e.pointerId)) fromPointer(e); });
$('tube').addEventListener('keydown', e => {
  const step = {ArrowDown: 0.05, ArrowUp: -0.05, PageDown: 0.5, PageUp: -0.5}[e.key];
  if (step == null) return;
  e.preventDefault();
  setActuation(editedValue() + step);
});

// ---- live data ----
let depth = {}, held = new Set(), last = null, dirty = true, limitUntil = 0;
const curPeak = {}, lastPeak = {};

function onLive(m) {
  const next = m.d;
  for (const k of Object.keys(next)) {
    if (!(k in depth) && keys[k]) { curPeak[k] = 0; last = k; }   // a new press starts
    curPeak[k] = Math.max(curPeak[k] || 0, next[k]);
    if (next[k] >= 255) limitUntil = performance.now() + 400;
  }
  for (const k of Object.keys(depth)) if (!(k in next)) lastPeak[k] = curPeak[k];
  depth = next; held = new Set(m.h.map(String)); dirty = true;
}

function frame() {
  if (dirty) {
    dirty = false;
    for (const [c, k] of Object.entries(keys)) {
      setFrame(c, Math.round((depth[c] || 0) / 255 * (ART.frames - 1)));
      k.el.classList.toggle('hit', held.has(c));
    }
    if (last != null && keys[last]) {
      const d = depth[last] || 0, p = d ? curPeak[last] : (lastPeak[last] || 0);
      $('tube').querySelector('.fill').style.height = at(mmOf(d)) + 'px';
      $('tube').classList.toggle('hit', held.has(last));
      $('lnPk').hidden = !p;
      $('lnPk').style.top = at(mmOf(p)) + 'px';
      // the pressed key fires somewhere other than the line being edited
      const own = actOf(last), differs = Math.abs(own - editedValue()) > 1e-6, name = keys[last].name;
      $('lnOther').hidden = $('tOther').hidden = !differs;
      $('lnOther').style.top = at(own) + 'px';
      // keep its label clear of the "Fires" label
      const gap = at(own) - at(editedValue());
      $('tOther').style.top = at(own) + (Math.abs(gap) < 18 ? (gap < 0 ? -18 - gap : 18 - gap) : 0) + 'px';
      $('tOther').textContent = `${name} fires here`;
      $('rKey').textContent = name;
      $('rNow').textContent = mm(mmOf(d));
      $('rPeak').textContent = mm(mmOf(p)) + (p >= 255 ? ', the bottom of the sensor' : '');
      $('rSet').textContent = mm(own) + (last in S.per_key ? ', its own point' : ', shared');
    }
  }
  $('lamp-limit').classList.toggle('on', performance.now() < limitUntil);
  requestAnimationFrame(frame);
}

// ---- link to the app ----
const NO_DEVICE = $('noDevice').innerHTML;
let lastStatus = 'starting', errorUntil = 0, errorTimer = null;

/// The engine's status (see app.rs) in words for the header, and how it should look.
function describe(st) {
  const why = st.includes(': ') ? st.slice(st.indexOf(': ') + 2) : '';
  if (st === 'active') return {text: 'Active', tone: ''};
  if (st.startsWith('paused')) return {text: why ? `Paused: ${why}` : 'Paused', tone: ''};
  if (st === 'waiting for keyboard') return {text: 'Looking for a supported keyboard', tone: ''};
  if (st.startsWith('waiting for keyboard')) return {text: `Can't use the keyboard: ${why}`, tone: 'bad', why};
  if (st === 'reconnecting') return {text: 'Keyboard disconnected, reconnecting', tone: ''};
  return {text: st.charAt(0).toUpperCase() + st.slice(1), tone: ''};
}

function showStatus(st) {
  lastStatus = st;
  if (performance.now() < errorUntil) return;   // an error the user hasn't had time to read
  const d = describe(st);
  $('status').textContent = d.text;
  $('status').classList.toggle('bad', d.tone === 'bad');
  // with no keyboard in use, say why where the keys would be
  $('noDevice').innerHTML = d.why
    ? '<b>Found a keyboard but can\'t use it</b><span></span>' : NO_DEVICE;
  if (d.why) $('noDevice').lastChild.textContent = d.why;
}

window.oa = {
  state(j) {
    const st = j.status;
    showStatus(st);
    $('lamp-active').classList.toggle('on', st === 'active');
    $('lamp-paused').classList.toggle('on', st.startsWith('paused'));
    S = j.settings; startup = j.startup; busy = j.startupBusy; paused = j.paused;
    $('ver').textContent = j.version;
    if ((j.device ? j.device.id : null) !== deviceId) buildBoard(j.device, j.keys || {});
    $('macRow').hidden = j.platform !== 'macos';
    $('adminRow').hidden = j.platform !== 'windows';
    render();
  },
  live: onLive,
  // Errors (a setting the app refused, start at login failing) stay up for a few seconds; the app
  // sends a state update straight after, which would otherwise replace them at once.
  error(message) {
    $('status').textContent = message.charAt(0).toUpperCase() + message.slice(1);
    $('status').classList.add('bad');
    errorUntil = performance.now() + 8000;
    clearTimeout(errorTimer);
    errorTimer = setTimeout(() => { errorUntil = 0; showStatus(lastStatus); }, 8000);
  },
};

function bindNumber(el, apply) {
  el.addEventListener('change', () => { const v = parseFloat(el.value); if (Number.isFinite(v)) apply(v); else render(); });
  el.addEventListener('keydown', e => { if (e.key === 'Enter') el.blur(); });
  el.addEventListener('blur', render);
}

/// Where each stretched image may be stretched, from art.json (written by the art scripts), so a
/// re-rendered part fits without editing this page. Shown at half the rendered size.
function useSlices() {
  for (const part of ['panel', 'field', 'btn-up', 'btn-down']) {
    const slice = ART.parts && ART.parts[`${part}Slice`];
    if (!slice) continue;
    document.documentElement.style.setProperty(`--${part}-slice`, slice.join(' '));
    document.documentElement.style.setProperty(`--${part}-edge`, slice.map(v => v / 2 + 'px').join(' '));
  }
}

fetch('assets/art.json').then(r => r.json()).then(art => {
  ART = art;
  useSlices();
  bindNumber($('nAct'), setActuation);
  // the same limits as DeviceSettings::validate
  bindNumber($('nGap'), v => { S.release_gap_mm = round(Math.min(2, Math.max(0.05, v))); save(); });
  bindNumber($('nFull'), v => {
    S.full_travel_mm = round(Math.min(6, Math.max(1, v)));
    // actuation can't be deeper than the travel; bring any that would be back inside it
    const fit = mm => Math.min(mm, S.full_travel_mm);
    S.actuation_mm = fit(S.actuation_mm);
    for (const id of Object.keys(S.per_key)) S.per_key[id] = fit(S.per_key[id]);
    save();
  });
  $('useShared').onclick = () => { for (const id of selected) delete S.per_key[id]; save(); };
  $('done').onclick = clearSelection;
  $('kMac').onclick = () => { S.mac_modifiers = S.mac_modifiers === 'ctrl_is_command' ? 'standard' : 'ctrl_is_command'; save(); };
  $('kStart').onclick = () => send({cmd: 'startup', enabled: !startup.enabled, admin: startup.enabled ? startup.admin : S.run_as_admin});
  $('kAdmin').onclick = () => {
    const admin = !(startup.enabled ? startup.admin : S.run_as_admin);
    if (startup.enabled) send({cmd: 'startup', enabled: true, admin});
    else { S.run_as_admin = admin; save(); }
  };
  $('kPause').onclick = () => { paused = !paused; send({cmd: 'pause', paused}); render(); };
  addEventListener('resize', () => { layoutBoard(); render(); });
  buildBoard(null, {});
  render();
  send({cmd: 'init'});
  requestAnimationFrame(frame);
});
