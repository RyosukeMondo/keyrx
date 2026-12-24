// The strip at the bottom: what was pressed, what arrived, and why. Rows are in
// the order the computer got the keys (the engine handles waiting keys in the
// order they were pressed), oldest first.
import { combo, name, plain, whileHeld } from './words.js';
import { h } from './dom.js';

const ms = (us) => Math.round(us / 1000);
const KIND = { tap: '軽く', hold: '押し続け' };

function arrived(card, holdsLayer, layout) {
  if (card.kind === 'undecided') return '判定中…';
  if (card.sent.length) return combo(card.sent, layout);
  if (card.kind === 'hold' && holdsLayer) return '（割り当ての切り替えだけ）';
  return '（何も届かない）';
}

/** For each card, when the first key of its try went down. */
function tryStarts(cards) {
  let start = 0;
  let until = -1;
  return cards.map((card) => {
    if (card.pressed >= until) start = card.pressed;
    until = Math.max(until, card.released ?? Infinity);
    return start;
  });
}

function trace(entry, start, layout) {
  const steps = entry.card.steps.map((s) => h('li', {}, h('time', {}, `+${ms(s.at - start)}`), plain(s.text, entry.owners, layout)));
  return h('ol', { class: 'trace', 'aria-label': 'この組で最初のキーを押してからの、判定の順番（ミリ秒）' }, steps);
}

function row(entry, id, start, view) {
  const { card, owners, holdsLayer, now } = entry;
  const { layout, config, open, onToggle } = view;
  const length = card.released === null ? null : ms(card.released - card.pressed);
  const got = arrived(card, holdsLayer, layout);
  const today = arrived(now, Boolean(config.base[now.key]?.holdLayer), layout);
  const differs = now.kind !== 'undecided' && today !== got;
  const classes = [start === card.pressed && 'start', open === id && 'open'].filter(Boolean).join(' ');
  return h('li', { class: classes, 'data-id': id, 'data-key': card.key, 'data-sent': card.sent.join(' '), 'data-kind': card.kind },
    h('button', { type: 'button', 'aria-expanded': String(open === id), onclick: () => onToggle(id, entry) },
      h('span', {}, h('kbd', {}, name(card.key, layout)), KIND[card.kind] ? h('small', {}, KIND[card.kind]) : null),
      h('span', { class: card.sent.length ? 'got' : 'got none' }, got, differs ? h('span', { class: 'then' }, `いまの設定なら ${today}`) : null),
      h('span', { class: 'why' }, plain(card.because, owners, layout), h('u', {}, open === id ? '閉じる' : 'なぜ？')),
      h('span', { class: 'time' }, length === null ? '押下中' : `${length}ミリ秒`)),
    open === id ? trace(entry, start, layout) : null);
}

export function drawRows(root, entries, view) {
  const focused = root.contains(document.activeElement) ? document.activeElement.closest('li').dataset.id : null;
  const starts = tryStarts(entries.map((e) => e.card));
  const rows = entries.map((entry, id) => row(entry, id, starts[id], view));
  const empty = h('li', { class: 'empty' }, 'まだ何も打っていません。上の「ためす」をクリックして、キーを打ってください。');
  root.replaceChildren(...(rows.length ? rows : [empty]));
  const opened = root.querySelector('li.open');
  if (opened) opened.scrollIntoView({ block: 'nearest' });
  else root.scrollTop = root.scrollHeight;
  if (focused !== null) root.querySelector(`[data-id="${focused}"] button`)?.focus();
}

export const tryQuestion = (ui, layers) => (ui.view === 'base' ? 'ふつうに打ってください' : `${whileHeld(layers[ui.view], ui.layout)}に打ってみてください`);
