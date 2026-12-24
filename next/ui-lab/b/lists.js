// The whole configuration as sentences, and the bar of changes.
import { el, button, chips } from './dom.js';
import { listener, listenTo } from './capture.js';
import { rulesOf, ruleAt, ruleId, ownerOf } from './store.js';
import { label, layerTitle, sentenceParts, changeText, plain } from './words.js';

const involves = (config, at, key) => {
  const a = ruleAt(config, at);
  return at.key === key || a.tap === key || a.hold === key || Boolean(a.keys?.includes(key));
};

function row(app, at) {
  const { store, ui } = app;
  const parts = sentenceParts(at, ruleAt(store.config, at), ui.layout);
  const marked = ui.marked === ruleId(at);
  const owner = at.layer ? ownerOf(at.layer) : at.key;
  return el('li', { class: marked ? 'marked' : '', 'data-rule': ruleId(at) },
    marked && el('span', { class: 'cause' }, 'この文が原因'),
    button(chips(parts), () => app.open(owner), { class: 'line', 'aria-label': `直す: ${plain(parts)}` }),
    button('消す', () => { store.set(at, null); app.render(); }, { class: 'quiet', 'aria-label': `消す: ${plain(parts)}` }));
}

function groups(app) {
  const { store, ui } = app;
  const all = rulesOf(store.config).filter((at) => !ui.search || involves(store.config, at, ui.search));
  return [null, ...Object.keys(store.config.layers)].flatMap((layer) => {
    const rows = all.filter((at) => at.layer === layer);
    if (!rows.length) return [];
    return [el('section', {}, el('h3', {}, layer ? layerTitle(layer, ui.layout) : 'いつも'), el('ul', {}, rows.map((at) => row(app, at))))];
  });
}

function search(app) {
  const { ui } = app;
  const found = (names) => { ui.search = names[names.length - 1]; app.render(); };
  const clear = () => button('すべて表示', () => { ui.search = null; app.render(); }, { class: 'quiet' });
  document.getElementById('search').replaceChildren(
    listener({ id: 'find-rule', className: 'small', content: 'キーを押して文を探す', name: 'キーを押して文を探す', layout: () => ui.layout, onCommit: found }),
    ui.search ? el('p', {}, el('kbd', {}, label(ui.search, ui.layout)), ' の文だけ表示中 ', clear()) : '');
}

function list(app) {
  const shown = groups(app);
  const none = rulesOf(app.store.config).length ? 'このキーの文はありません。' : 'まだ何も変えていません。どのキーも刻印どおりです。';
  document.getElementById('list').replaceChildren(...(shown.length ? shown : [el('p', { class: 'empty' }, none)]));
}

function changeRow(app, at) {
  const { store, ui } = app;
  const text = ruleAt(store.config, at)
    ? changeText(store.config, at, ui.layout)
    : `消す: ${changeText(store.applied, at, ui.layout)}`;
  return el('li', {}, el('span', {}, text), button('取り消す', () => { store.revert(at); app.render(); }, { class: 'quiet', 'aria-label': `取り消す: ${text}` }));
}

function applyText(count, sentences) {
  if (!count) return sentences ? '変更はありません' : 'まだ何も変えていません';
  return sentences ? `変更 ${count}件 — キーボードに反映する（見本）` : `変更 ${count}件（全部元に戻す）— 反映する（見本）`;
}

function changeActions(app, count) {
  const { store } = app;
  const act = (fn) => () => { fn(); app.render(); };
  const revertAll = () => { app.close(); store.revertAll(); app.render(); listenTo('find'); };
  const sentences = rulesOf(store.config).length;
  const apply = () => { store.apply(); app.render(); app.notice('反映したことにしました（見本なので、キーボードは変わっていません）'); };
  return el('div', { class: 'actions' },
    button('ひとつ戻す', act(store.undo), { id: 'undo', disabled: !store.canUndo }),
    button('全部元に戻す', revertAll, { id: 'revert', disabled: !sentences }),
    button(applyText(count, sentences), apply, { id: 'apply', disabled: !count }));
}

function changes(app) {
  const box = document.getElementById('changes');
  const all = app.store.changes();
  box.hidden = !all.length && !app.store.canUndo && !rulesOf(app.store.config).length;
  box.replaceChildren(el('ul', { 'aria-label': '変更の一覧' }, all.map((at) => changeRow(app, at))), changeActions(app, all.length));
  document.body.style.setProperty('--bar', box.hidden ? '0px' : `${box.offsetHeight}px`);
}

export function renderLists(app) {
  search(app);
  list(app);
  changes(app);
}
