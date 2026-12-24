// One row of the "why" log: what a key did, and on request the steps.
import { el, button } from './dom.js';
import { ruleAt, ruleId } from './store.js';
import { label, humanize, switchOnly } from './words.js';

export function logRow({ app, open, redraw }, entry, number) {
  const { ui } = app;
  const { card } = entry;
  const id = `${card.pressed}-${card.key}`;
  const at = entry.lines.get(card.line);
  const toggle = () => {
    if (open.delete(id)) ui.marked = null;
    else { open.add(id); ui.marked = at ? ruleId(at) : null; }
    redraw();
    app.render();
    const row = document.querySelector(`[data-card="${id}"]`);
    row?.focus({ preventScroll: true });
    row?.parentElement.scrollIntoView({ block: 'nearest' });
  };
  const out = card.sent.length ? card.sent.map((n) => label(n, ui.layout)).join(' + ') : silent(card, entry.config, ui.layout);
  const kind = { tap: '軽く押した', hold: '押し続けた', rule: '文のとおり', unchanged: '刻印どおり', nothing: '何もなし', undecided: '判定中' }[card.kind];
  const old = JSON.stringify(entry.config) !== JSON.stringify(app.store.config);
  return el('li', { value: number },
    button([el('kbd', {}, label(card.key, ui.layout)), el('span', { class: 'arrow' }, '→'), el('span', { class: 'out' }, out), el('span', { class: 'kind' }, old && el('span', { class: 'old' }, '前の設定での結果'), kind)], toggle, { class: 'row', 'aria-expanded': String(open.has(id)), 'data-card': id }),
    open.has(id) && detail(app, card, at, entry.config));
}

/** A key that sent nothing, in words. */
function silent(card, config, layout) {
  if (card.kind === 'undecided') return 'まだ待っています';
  return card.kind === 'hold' && config.base[card.key]?.holdLayer ? switchOnly(card.key, layout) : '何も届かない';
}

function causeNote(app, at, then) {
  if (!at) return 'このキーに関係する文はありません。';
  const now = ruleAt(app.store.config, at);
  if (!now) return '原因の文は、その後消されました。';
  const changed = JSON.stringify(now) !== JSON.stringify(ruleAt(then, at));
  return changed ? '原因の文は、その後変わりました（印の文は今の内容です）。' : '原因の文は「いまの設定」で印を付けています。';
}

function detail(app, card, at, then) {
  const { ui } = app;
  return el('div', { class: 'detail' },
    el('p', {}, humanize(card.because, ui.layout)),
    el('ol', {}, card.steps.map((s) => el('li', {}, el('time', {}, `${Math.floor((s.at - card.pressed) / 1000)}ms`), humanize(s.text, ui.layout)))),
    el('p', { class: 'note' }, causeNote(app, at, then)));
}
