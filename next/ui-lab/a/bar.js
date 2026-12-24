// The one bar for changes: how many, what they are in words, and the way back.
import { describe, heldSet, name } from './words.js';
import { h } from './dom.js';

function item(change, ui, store) {
  const where = change.view === 'base' ? '' : `${heldSet(change.holder, ui.layout)}: `;
  return h('li', {},
    h('span', {}, `${where}${name(change.key, ui.layout)} → ${describe(change.rule, change.key, ui.layout)}`),
    h('button', { type: 'button', class: 'link', onclick: () => store.revert(change) }, '取り消す'));
}

function apply(ui, store) {
  Object.assign(ui, { listOpen: false, note: '反映しました（見本なので、本物のキーボードは変わりません）' });
  store.apply();
}

/** The main button: opens the list, or confirms a return to normal at once. */
function drawReview(ui, store, changes, redraw) {
  const review = document.getElementById('review');
  const restoring = changes.length > 0 && !Object.keys(store.config.base).length;
  if (!changes.length || restoring) ui.listOpen = false;
  review.textContent = !changes.length ? '変更はありません' : restoring ? '反映する（見本） — 元に戻す' : `変更 ${changes.length}件 — キーボードに反映する`;
  review.disabled = !changes.length;
  review.setAttribute('aria-expanded', String(ui.listOpen));
  review.onclick = () => {
    if (restoring) return apply(ui, store);
    ui.listOpen = !ui.listOpen;
    redraw();
  };
}

export function drawBar(ui, store, redraw) {
  const changes = store.changes();
  const list = document.getElementById('list');
  drawReview(ui, store, changes, redraw);
  document.getElementById('undo').disabled = !store.canUndo;
  document.getElementById('undo').onclick = () => { ui.note = 'ひとつ戻しました'; store.undo(); };
  document.getElementById('reset').disabled = !Object.keys(store.config.base).length;
  document.getElementById('reset').onclick = () => {
    Object.assign(ui, { view: 'base', selected: null, note: '' });
    store.reset();
    ui.note = store.changes().length ? '元に戻しました。あと1回『反映する』を押すと終わりです' : '全部元に戻しました（「ひとつ戻す」で取り消せます）';
    redraw();
  };
  document.getElementById('bar-note').textContent = ui.note;
  list.hidden = !ui.listOpen;
  if (!ui.listOpen) return list.replaceChildren();
  list.replaceChildren(
    h('h3', {}, 'これから反映する内容'),
    h('ul', {}, changes.map((c) => item(c, ui, store))),
    h('button', { type: 'button', id: 'apply', onclick: () => apply(ui, store) }, '反映する（見本）'),
  );
}
