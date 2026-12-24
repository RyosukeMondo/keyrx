// The whole configuration as sentences, and the bar of changes.
import { el, button, chips } from './dom.js';
import { listener } from './capture.js';
import { rulesOf, ruleAt, ruleId } from './store.js';
import { label, layerTitle, sentenceParts, changeText, plain } from './words.js';

export function createLists(app) {
  const { store, ui } = app;

  const involves = (at, key) => {
    const a = ruleAt(store.config, at);
    return at.key === key || a.tap === key || a.hold === key || a.keys?.includes(key);
  };

  function row(at) {
    const action = ruleAt(store.config, at);
    const parts = sentenceParts(at, action, ui.layout);
    const marked = ui.marked === ruleId(at);
    const owner = at.layer ? at.layer.slice(5) : at.key;
    return el('li', { class: marked ? 'marked' : '', 'data-rule': ruleId(at) },
      marked && el('span', { class: 'cause' }, 'この文が原因'),
      button(chips(parts), () => app.open(owner), { class: 'line', 'aria-label': `直す: ${plain(parts)}` }),
      button('消す', () => { store.set(at, null); app.render(); }, { class: 'quiet', 'aria-label': `消す: ${plain(parts)}` }));
  }

  function groups() {
    const all = rulesOf(store.config).filter((at) => !ui.search || involves(at, ui.search));
    const names = [null, ...Object.keys(store.config.layers)];
    return names.map((layer) => {
      const rows = all.filter((at) => at.layer === layer);
      if (!rows.length) return '';
      return el('section', {}, el('h3', {}, layer ? layerTitle(layer, ui.layout) : 'いつも'), el('ul', {}, rows.map(row)));
    });
  }

  function search() {
    const found = (names) => { ui.search = names[names.length - 1]; app.render(); };
    document.getElementById('search').replaceChildren(
      listener({ id: 'find-rule', className: 'small', content: 'キーを押して文を探す', name: 'キーを押して文を探す', layout: () => ui.layout, onCommit: found }),
      ui.search ? el('p', {}, el('kbd', {}, label(ui.search, ui.layout)), ' の文だけ表示中 ', button('すべて表示', () => { ui.search = null; app.render(); }, { class: 'quiet' })) : '');
  }

  function list() {
    const count = rulesOf(store.config).length;
    const shown = groups();
    const empty = !count ? 'まだ何も変えていません。どのキーも刻印どおりです。' : shown.every((s) => !s) && 'このキーの文はありません。';
    document.getElementById('list').replaceChildren(...(empty ? [el('p', { class: 'empty' }, empty)] : shown));
  }

  function changeRow(at) {
    const text = ruleAt(store.config, at)
      ? changeText(store.config, at, ui.layout)
      : `消す: ${changeText(store.applied, at, ui.layout)}`;
    return el('li', {}, el('span', {}, text), button('取り消す', () => { store.revert(at); app.render(); }, { class: 'quiet', 'aria-label': `取り消す: ${text}` }));
  }

  function changes() {
    const box = document.getElementById('changes');
    const list = store.changes();
    box.hidden = !list.length && !store.canUndo;
    const act = (fn) => () => { fn(); app.render(); };
    box.replaceChildren(
      el('ul', { 'aria-label': '変更の一覧' }, list.map(changeRow)),
      el('div', { class: 'actions' },
        button('ひとつ戻す', act(store.undo), { id: 'undo', disabled: !store.canUndo }),
        button('全部元に戻す', act(store.revertAll), { id: 'revert', disabled: !list.length }),
        button(`変更 ${list.length}件 — キーボードに反映する`, () => { store.apply(); app.render(); app.notice('反映したことにしました（見本なので、キーボードは変わっていません）'); }, { id: 'apply', class: 'primary', disabled: !list.length })));
    document.body.style.setProperty('--bar', box.hidden ? '0px' : `${box.offsetHeight}px`);
  }

  return () => { search(); list(); changes(); };
}
