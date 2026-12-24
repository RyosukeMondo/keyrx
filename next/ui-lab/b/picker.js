// Choosing a key from a list, for keys that are not at hand.
import { LAYOUTS, OUTPUTS } from '../shared/keys.js';
import { el, button } from './dom.js';
import { label } from './words.js';

const COMBO = ['LCtrl', 'LShift', 'LAlt', 'LMeta'];

/** The physical keys of this keyboard. */
export const physicalGroups = (layout) => [['このキーボードのキー', [...new Set(LAYOUTS[layout].flat().map(([name]) => name).filter(Boolean))]]];

/** Resolves to the chosen key names, or null. `combos` adds Ctrl, Shift... */
export function pick({ title, layout, groups = OUTPUTS, combos = false }) {
  const dialog = document.getElementById('picker');
  const held = new Set();
  return new Promise((resolve) => {
    let chosen = null;
    const choose = (name) => {
      chosen = [...COMBO.filter((m) => held.has(m) && m !== name), name];
      dialog.close();
    };
    const boxes = combos && el('fieldset', { class: 'combo' }, el('legend', {}, '一緒に押す（ショートカットにする時）'),
      COMBO.map((m) => el('label', {}, el('input', { type: 'checkbox', value: m, onchange: (e) => (e.target.checked ? held.add(m) : held.delete(m)) }), label(m, layout))));
    const lists = groups.map(([name, keys]) => el('section', {}, el('h3', {}, name),
      el('div', { class: 'keys' }, keys.map((key) => button(label(key, layout), () => choose(key), { 'data-key': key })))));
    dialog.replaceChildren(el('div', { class: 'picker-head' }, el('h2', {}, title), button('閉じる', () => dialog.close())), ...[boxes || ''], ...lists);
    dialog.addEventListener('close', () => resolve(chosen), { once: true });
    dialog.showModal();
  });
}
