// Who gets the real keyboard: only the two listening boxes, never the rest of
// the page, so Tab and Enter work everywhere else.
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
      const held = Math.round(performance.now() - since);
      const text = document.getElementById('held');
      if (text) text.textContent = `さっきは ${held}ミリ秒 押しました。`;
      since = null;
    },
  };
}

export function listen({ ui, typing, chosen, redraw }) {
  const ear = document.getElementById('ear');
  const pad = document.getElementById('trypad');
  const bar = meter(ui);
  const held = new Set();
  let escape = null;
  ear.addEventListener('keydown', (event) => {
    event.preventDefault();
    if (event.repeat) return;
    if (MODS[event.code]) held.add(MODS[event.code]);
    chosen(event.code, held);
  });
  ear.addEventListener('keyup', (event) => {
    event.preventDefault();
    held.delete(MODS[event.code]);
  });
  const press = (down) => (event) => {
    const key = keyFromCode(event.code, ui.layout);
    if (!key) return;
    event.preventDefault();
    if (event.repeat) return;
    if (key === 'Escape') {
      clearTimeout(escape);
      if (down) escape = setTimeout(() => pad.blur(), ESCAPE_HOLD_MS);
    }
    typing.key(key, down);
    if (down) bar.down(key);
    else bar.up(key);
  };
  pad.addEventListener('keydown', press(true));
  pad.addEventListener('keyup', press(false));
  pad.addEventListener('blur', () => {
    clearTimeout(escape);
    bar.up(ui.selected);
    typing.releaseAll();
  });
  for (const node of [ear, pad]) {
    node.addEventListener('focus', redraw);
    node.addEventListener('blur', () => { held.clear(); redraw(); });
  }
}
