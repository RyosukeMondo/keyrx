// An element that receives real key presses. Exactly one can listen: the armed
// one that has focus. Focus arriving by Tab does not arm it, so Tab never traps.
import { keyFromCode } from '../shared/keys.js';
import { el } from './dom.js';

const BADGE = { on: 'この欄で受付中', off: 'クリック / Enter で受付' };

/**
 * listener({ id, content, layout: () => 'jis', onKey(name, press), onCommit(names), onStop() })
 * onCommit gets the keys pressed together, once all of them are up.
 */
export function listener({ id, className = '', content, name, layout, onKey, onCommit, onStop }) {
  const badge = el('span', { class: 'badge' }, BADGE.off);
  const node = el('button', { type: 'button', id, class: `listener ${className}`, 'data-armed': 'false', 'aria-label': name }, el('span', { class: 'what' }, content), badge);
  const down = new Set();
  let pressed = [];

  function arm(on) {
    node.dataset.armed = String(on);
    badge.textContent = on ? BADGE.on : BADGE.off;
    node.setAttribute('aria-label', on ? `${name}（この欄で受付中。Shift+Tabで抜ける）` : name);
    if (on) return;
    down.clear();
    pressed = [];
    onStop?.();
  }
  const armed = () => node.dataset.armed === 'true';

  function handle(event, press) {
    if (!armed()) return;
    // Shift+Tab is the keyboard way out.
    if (event.code === 'Tab' && event.shiftKey) return arm(false);
    const key = keyFromCode(event.code, layout());
    if (!key) return;
    event.preventDefault();
    if (event.repeat || (press ? down.has(key) : !down.has(key))) return;
    if (press) down.add(key);
    else down.delete(key);
    if (press) pressed.push(key);
    onKey?.(key, press);
    if (!press && !down.size) finish();
  }

  function finish() {
    const names = pressed;
    pressed = [];
    if (!onCommit) return;
    arm(false);
    onCommit(names);
  }

  node.addEventListener('click', () => { node.focus(); arm(true); });
  node.addEventListener('keydown', (event) => handle(event, true));
  node.addEventListener('keyup', (event) => handle(event, false));
  node.addEventListener('blur', () => armed() && arm(false));
  return node;
}

/** Focuses a listener and starts listening. */
export function listenTo(id) {
  document.getElementById(id)?.click();
}
