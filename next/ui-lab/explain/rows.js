// The list of pressed keys: one line each, the reasons of the open one below.
import { keyLabel } from '../shared/keys.js';

const KINDS = { tap: '軽く押した', hold: '押し続けた', undecided: '待っている', nothing: '何も送らず', rule: '規則どおり', unchanged: 'そのまま' };

/** A new pause of this many microseconds starts a new group with its own scale. */
const PAUSE = 700_000;

const el = (tag, className, text) => {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
};

const label = (name) => (name.startsWith('#') ? '隠したキー' : keyLabel(name, 'jis'));
const ms = (us) => Math.floor(us / 1000);
/** A press this close to its limit (microseconds) is probably a misfire. */
const CLOSE = 60_000;

/** How far a tap or hold was from being the other one; null if not judged by time. */
function margin(card) {
  if (!card.limit || card.released === null) return null;
  const off = ms(card.released - card.pressed) - ms(card.limit);
  return Math.abs(off) * 1000 <= CLOSE ? off : null;
}

const seconds = (us) => (us / 1e6).toFixed(3);

/** Start and length of the group each card belongs to. */
function groups(cards) {
  let group = null;
  return cards.map((card) => {
    if (!group || card.pressed - group.end > PAUSE) group = { start: card.pressed, end: card.pressed };
    group.end = Math.max(group.end, card.released ?? card.pressed + 200_000);
    return group;
  });
}

function caps(sent) {
  const box = el('span', 'sent');
  if (!sent.length) box.append(el('span', 'none', '何も届かない'));
  box.append(...sent.map((name) => el('kbd', '', label(name))));
  return box;
}

function lane(card, group) {
  const span = Math.max(400_000, group.end - group.start);
  const percent = (us) => `${(100 * us) / span}%`;
  const box = el('span', 'lane');
  const bar = el('span', `bar ${card.kind}`);
  const length = (card.released ?? group.end) - card.pressed;
  bar.style.left = percent(card.pressed - group.start);
  bar.style.width = percent(length);
  if (card.waited) {
    const waited = el('span', 'waited');
    waited.style.width = `${Math.min(100, (100 * card.waited) / length)}%`;
    bar.append(waited);
  }
  const text = el('span', 'length', card.released === null ? '押したまま' : `${ms(length)} ms`);
  // Beside the bar, on the side with room.
  const after = card.pressed - group.start + length;
  if (after > span * 0.75) text.style.right = percent(span - (card.pressed - group.start));
  else text.style.left = percent(after);
  box.append(bar, text);
  return box;
}

/** The number to change when the key was judged the other way than meant. */
function limitField(card, other, set) {
  const box = el('label', 'limit', '「軽く押した」と「押し続けた」の境目を変えてみる ');
  const input = el('input');
  Object.assign(input, { type: 'number', min: 50, max: 1000, step: 10, value: ms((other ?? card).limit) });
  input.onchange = () => set(card.line, Number(input.value));
  box.append(input, ' ミリ秒（Enter で結果が変わります）');
  return box;
}

function steps(card, other, set) {
  const box = el('div', 'steps');
  const list = el('ol');
  list.append(...card.steps.map((step) => {
    const item = el('li');
    item.append(el('time', '', `+${ms(step.at - card.pressed)} ms`), el('span', '', step.text));
    return item;
  }));
  box.append(list);
  if (card.limit && card.line) box.prepend(limitField(card, other, set));
  return box;
}

function row(card, other, group, open, at, set) {
  const changed = other && (other.sent.join() !== card.sent.join() || other.kind !== card.kind);
  const item = el('li', `${open ? 'open' : ''} ${changed ? 'changed' : ''}`);
  const button = el('button');
  button.type = 'button';
  button.setAttribute('aria-expanded', String(open));
  const keys = el('span', 'keys');
  keys.append(el('kbd', 'pressed', label(card.key)), el('span', 'arrow', '→'), caps(card.sent));
  keys.append(el('span', `kind ${card.kind}`, KINDS[card.kind]));
  const off = margin(card);
  if (off !== null) keys.append(el('span', 'close', off < 0 ? `境目まで ${-off} ms` : `境目を ${off} ms 過ぎた`));
  if (changed) {
    keys.append(el('span', 'arrow becomes', '書き替えると'), caps(other.sent), el('span', `kind ${other.kind}`, KINDS[other.kind]));
  }
  button.append(el('time', '', seconds(card.pressed)), keys, lane(card, group), el('span', 'because', card.because));
  if (changed) button.append(el('span', 'because otherwhy', `書き替えると: ${other.because}`));
  item.append(button);
  if (open) item.append(steps(card, other, set));
  button.dataset.at = at;
  return item;
}

export function rows(list, cards, other, open, choose, set) {
  const group = groups(cards);
  list.replaceChildren(...cards.map((card, at) => {
    const item = row(card, other?.[at], group[at], at === open, at, set);
    if (at && group[at] !== group[at - 1]) item.classList.add('pause');
    item.querySelector('button').onclick = () => choose(at);
    return item;
  }));
}
