// The one bar for changes: how many, what they are in words, and the way back.
import { describe, name, whileHeld } from './words.js';
import { layerKeys } from './store.js';
import { h } from './dom.js';

function item(change, ui, store) {
  const owner = layerKeys(store.config)[change.view] ?? store.config.owners[change.view];
  const where = change.view === 'base' ? '' : `${whileHeld(owner, ui.layout)}の `;
  const key = change.view === 'base' ? change.key : owner;
  return h('li', {},
    h('span', {}, `${where}${name(change.key, ui.layout)} → ${describe(change.rule, change.view === 'base' ? change.key : key, ui.layout)}`),
    h('button', { type: 'button', class: 'link', onclick: () => store.revert(change) }, '取り消す'));
}

export function drawBar(ui, store, redraw) {
  const changes = store.changes();
  const review = document.getElementById('review');
  const list = document.getElementById('list');
  if (!changes.length) ui.listOpen = false;
  review.textContent = changes.length ? `変更 ${changes.length}件 — キーボードに反映する` : '変更はありません';
  review.disabled = !changes.length;
  review.setAttribute('aria-expanded', String(ui.listOpen));
  review.onclick = () => { ui.listOpen = !ui.listOpen; redraw(); };
  document.getElementById('undo').disabled = !store.canUndo;
  document.getElementById('undo').onclick = () => { ui.note = 'ひとつ戻しました'; store.undo(); };
  const clean = !Object.keys(store.config.base).length;
  document.getElementById('reset').disabled = clean;
  document.getElementById('reset').onclick = () => {
    Object.assign(ui, { view: 'base', selected: null, note: '全部元に戻しました（「ひとつ戻す」で取り消せます）' });
    store.reset();
  };
  document.getElementById('bar-note').textContent = ui.note;
  list.hidden = !ui.listOpen;
  if (!ui.listOpen) return list.replaceChildren();
  list.replaceChildren(
    h('h3', {}, 'これから反映する内容'),
    h('ul', {}, changes.map((c) => item(c, ui, store))),
    h('button', { type: 'button', class: 'primary', id: 'apply', onclick: () => {
      Object.assign(ui, { listOpen: false, note: '反映しました（見本なので、本物のキーボードは変わりません）' });
      store.apply();
    } }, '反映する（見本）'),
  );
}
