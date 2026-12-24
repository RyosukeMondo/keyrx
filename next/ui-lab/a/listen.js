// Who gets the real keyboard: only the two listening boxes, never the rest of
// the page. A box reached with Tab does not listen until Enter or a click, and
// holding Esc always leaves, so no keyboard user is trapped.
import { keyFromCode } from '../shared/keys.js';
import { METER_MS } from './inspector.js';

const ESCAPE_HOLD_MS = 1500;
const MODS = { ControlLeft: 'LCtrl', ControlRight: 'LCtrl', ShiftLeft: 'LShift', ShiftRight: 'LShift', AltLeft: 'LAlt', AltRight: 'LAlt', MetaLeft: 'LMeta', MetaRight: 'LMeta' };

function meter(ui) {
  let since = null;
  let frame = 0;
  const tick = () => {
    const held = performance.now() - since;
    const fill = document.getElementById('fill');
    const text = document.getElementById('held');
    if (fill) fill.style.transform = `scaleX(${Math.min(1, held / METER_MS)})`;
    if (text) {
      const limit = Number(document.getElementById('after').value);
      text.textContent = `${Math.round(held)}ミリ秒 押しています — ${held < limit ? '今離すと「軽く」' : '「押し続け」になりました'}`;
    }
    frame = requestAnimationFrame(tick);
  };
  return {
    down(key) {
      if (key !== ui.selected || since !== null) return;
      since = performance.now();
      tick();
    },
    up(key) {
      if (key !== ui.selected || since === null) return;
      cancelAnimationFrame(frame);
      const text = document.getElementById('held');
      if (text) text.textContent = '離しました。判定は下の一覧に出ます。';
      since = null;
    },
  };
}

export const listening = (node) => document.activeElement === node && node.dataset.armed === 'yes';

/** Arms a box on click or program focus, but not when Tab walks onto it. */
function arming(node, redraw, onLeave) {
  let tabbed = false;
  document.addEventListener('keydown', (e) => { tabbed = e.code === 'Tab' && !listening(e.target); }, true);
  const arm = (on) => { node.dataset.armed = on ? 'yes' : 'no'; redraw(); };
  node.addEventListener('focus', () => { arm(!tabbed); tabbed = false; });
  node.addEventListener('mousedown', () => { tabbed = false; arm(true); });
  node.addEventListener('blur', () => { onLeave(); arm(false); });
  node.addEventListener('keydown', (event) => {
    if (listening(node) || event.code !== 'Enter') return;
    event.preventDefault();
    event.stopImmediatePropagation();
    arm(true);
  });
}

/** Calls `handle(code, down, event)` for real keys while `node` listens. */
function keys(node, handle) {
  let escape = null;
  const on = (down) => (event) => {
    if (!listening(node)) return;
    event.preventDefault();
    if (event.code === 'Escape') {
      if (down && !event.repeat) escape = setTimeout(() => node.blur(), ESCAPE_HOLD_MS);
      if (!down) clearTimeout(escape);
    }
    if (!event.repeat) handle(event.code, down);
  };
  node.addEventListener('keydown', on(true));
  node.addEventListener('keyup', on(false));
  node.addEventListener('blur', () => clearTimeout(escape));
}

/** The "choose" box: Esc counts on release, since holding it means leaving. */
function chooser(ear, chosen) {
  const held = new Set();
  let escaping = false;
  ear.addEventListener('blur', () => { held.clear(); escaping = false; });
  keys(ear, (code, down) => {
    if (code === 'Escape') {
      if (!down && escaping) chosen(code, held);
      escaping = down;
    } else if (down) {
      if (MODS[code]) held.add(MODS[code]);
      chosen(code, held);
    } else {
      held.delete(MODS[code]);
    }
  });
}

export function listen({ ui, typing, chosen, redraw }) {
  const ear = document.getElementById('ear');
  const pad = document.getElementById('trypad');
  const bar = meter(ui);
  arming(ear, redraw, () => {});
  arming(pad, redraw, () => { bar.up(ui.selected); typing.releaseAll(); });
  chooser(ear, chosen);
  keys(pad, (code, down) => {
    const key = keyFromCode(code, ui.layout);
    if (!key) return;
    typing.key(key, down);
    if (down) bar.down(key);
    else bar.up(key);
  });
}
