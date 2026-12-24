// The strip at the bottom: what was pressed, what arrived, and why.
import { combo, name, plain, whileHeld } from './words.js';
import { h } from './dom.js';

const ms = (us) => Math.round(us / 1000);
const KIND = { tap: '軽く', hold: '押し続け' };

function arrived(card, rule, layout) {
  if (card.kind === 'undecided') return '判定中…';
  if (card.sent.length) return combo(card.sent, layout);
  if (card.kind === 'hold' && rule?.holdLayer) return '（配列の切り替えだけ）';
  return '（何も届かない）';
}

function row(card, id, view) {
  const { layout, config, layers, open, onToggle } = view;
  const length = card.released === null ? null : ms(card.released - card.pressed);
  const steps = card.steps.map((s) => h('li', {}, h('time', {}, `+${ms(s.at - card.pressed)}`), plain(s.text, layers, layout)));
  return h('li', { 'data-key': card.key, 'data-sent': card.sent.join(' '), 'data-kind': card.kind },
    h('button', { type: 'button', 'aria-expanded': String(open === id), onclick: () => onToggle(id, card) },
      h('span', {}, h('kbd', {}, name(card.key, layout)), KIND[card.kind] ? h('small', {}, KIND[card.kind]) : null),
      h('span', { class: card.sent.length ? 'got' : 'got none' }, arrived(card, config.base[card.key], layout)),
      h('span', { class: 'why' }, plain(card.because, layers, layout), h('u', {}, open === id ? '閉じる' : 'なぜ？')),
      h('span', { class: 'time' }, length === null ? '押下中' : `${length}ミリ秒`)),
    open === id ? h('ol', { class: 'trace', 'aria-label': '判定の順番（ミリ秒）' }, steps) : null);
}

export function drawRows(root, cards, view) {
  const focused = root.contains(document.activeElement) ? document.activeElement.closest('li').dataset.id : null;
  const rows = cards.map((card, id) => {
    const node = row(card, id, view);
    node.dataset.id = id;
    return node;
  }).reverse();
  const empty = h('li', { class: 'empty' }, 'まだ何も打っていません。上の「ためす」をクリックして、キーを打ってください。');
  root.replaceChildren(...(rows.length ? rows : [empty]));
  root.querySelector('.trace')?.parentElement.scrollIntoView({ block: 'nearest' });
  if (focused !== null) root.querySelector(`[data-id="${focused}"] button`)?.focus();
}

/** A tap that was only just read as a hold suggests a longer limit. */
export function suggestion(cards, key, after) {
  const MARGIN = 80;
  const near = [...cards].reverse().find((c) => {
    if (c.key !== key || c.kind !== 'hold' || c.released === null) return false;
    const alone = !cards.some((o) => o !== c && o.pressed > c.pressed && o.pressed < c.released);
    return alone && ms(c.released - c.pressed) - after < MARGIN;
  });
  if (!near) return null;
  const held = ms(near.released - near.pressed);
  return { held, to: Math.min(500, Math.ceil((held + 20) / 10) * 10) };
}

export const tryQuestion = (ui, layers) => (ui.view === 'base' ? 'ふつうに打ってください' : `${whileHeld(layers[ui.view], ui.layout)}に打ってみてください`);
