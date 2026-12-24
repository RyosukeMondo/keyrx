// Help with a tap-hold misfire: a new limit, shown only after the engine
// confirms it judges the latest press the other way.
import { el, button } from './dom.js';
import { ruleAt } from './store.js';
import { listenTo } from './capture.js';
import { label } from './words.js';

const NEAR_HOLD = 100; // ms past the limit: probably meant as a tap
const SURELY_HELD = 300; // ms; below this a hold may be a tap, whatever the limit
const NEAR_TAP = 40; // ms before the limit: maybe meant as a hold

/** A new limit that would have judged this press the other way, if close. */
function proposal(card, action) {
  const took = (card.released - card.pressed) / 1000;
  const byTime = card.because.startsWith('押し続けた扱い: 境目');
  if (card.kind === 'hold' && byTime && took < Math.max(action.after + NEAR_HOLD, SURELY_HELD)) return { took, after: Math.ceil((took + 20) / 10) * 10, want: 'tap' };
  if (card.kind === 'tap' && action.after - took <= NEAR_TAP) return { took, after: Math.floor((took - 20) / 10) * 10, want: 'hold' };
  return null;
}

/** `first` is the index of the first card judged by this configuration. */
function findOffer({ typing, cards, first, lines, config, fixed }) {
  const index = cards.findLastIndex((c, i) => i >= first && (c.kind === 'tap' || c.kind === 'hold'));
  const card = cards[index];
  const at = card && card.released !== null && index >= cards.length - 2 && lines.get(card.line);
  const action = at && ruleAt(config, at);
  const offer = action?.after && proposal(card, action);
  if (!offer || offer.after < 50) return null;
  const next = structuredClone(config);
  next.base[at.key].after = offer.after;
  const now = typing.compare(config);
  const then = typing.compare(next);
  if (then[index]?.kind !== offer.want) return null;
  return { ...offer, at, action, key: card.key, pressed: card.pressed, other: cards.slice(index + 1).find((c) => c.key !== card.key)?.key,
    ...effects(now, then, index, fixed) };
}

/**
 * What else the new limit changes: `undone` is a press an accepted offer had
 * fixed and this one would break again; `also` counts the other presses.
 */
function effects(now, then, index, fixed) {
  // Keys that merely follow a tap-hold key (H becoming ← or not) are left out.
  const judged = (kind) => ['tap', 'hold', 'nothing'].includes(kind);
  const changed = then.map((c, i) => ({ ...c, was: now[i]?.kind }))
    .filter((c, i) => i !== index && c.kind !== c.was && judged(c.kind) && judged(c.was));
  const undone = changed.find((c) => fixed.some((f) => f.pressed === c.pressed && f.kind === c.was));
  const also = new Map();
  for (const { key, kind } of changed) also.set(`${key} ${kind}`, { key, kind, times: (also.get(`${key} ${kind}`)?.times ?? 0) + 1 });
  return { undone, also: [...also.values()] };
}

const KINDS = { tap: '軽く押した', hold: '押し続けた', nothing: '何もなし', undecided: '判定中' };

/** What to do instead, in words. */
function otherRemedy({ want, key, other, action }, layout) {
  const held = label(key, layout);
  if (want === 'tap') return `軽く押したい時は、${action.after}ミリ秒より早く離してください。`;
  if (action.typing === 'ignored') return `押し続けたい時は、${action.after}ミリ秒より長く押してください。`;
  const next = other ? `${label(other, layout)} ` : 'ほかのキー';
  return `${next}を離すまで ${held} を押していると、時間に関係なく「押し続けた」になります。`;
}

function refusal(offer, layout) {
  const { key, kind, pressed, released } = offer.undone;
  const then = Math.floor((released - pressed) / 1000);
  return el('div', { class: 'offer' }, el('p', {},
    `境目を ${offer.after} ミリ秒にすると、前に直した ${label(key, layout)}（${then}ミリ秒）がまた「${KINDS[kind]}」になります。直した打ち方と今の打ち方は境目だけでは両立できないので、境目は変えないほうがよいです。`,
    otherRemedy(offer, layout)));
}

/** What the new limit costs. */
function price({ key, after, action }, layout) {
  if (after > action.after) return `押し続けた扱いになるまで、${after}ミリ秒待つようになります。`;
  const lost = action.tap ? `${label(action.tap, layout)}は出なくなります` : '軽く押した扱いではなくなります';
  return `${label(key, layout)} を${after}ミリ秒より長く押すと、${lost}。`;
}

function advice(app, offer) {
  const meant = KINDS[offer.want];
  const also = offer.also.map(({ key, kind, times }) => `前に打った ${label(key, app.ui.layout)} ${times}回も「${KINDS[kind]}」に変わります。`).join('');
  const accept = () => {
    app.askRetry(`境目を ${offer.after} ミリ秒にしました。もう一度、同じように打ってみてください。`, { pressed: offer.pressed, kind: offer.want });
    app.ui.after = offer.after;
    app.store.set(offer.at, { ...offer.action, after: offer.after });
    app.render();
    listenTo('try');
  };
  return el('div', { class: 'offer' },
    el('p', {}, `${meant}つもりでしたか？（押していた時間 ${Math.floor(offer.took)}ミリ秒）境目を ${offer.action.after} → ${offer.after} ミリ秒にすると、今の入力は「${meant}」になります。`,
      el('span', { class: 'price' }, price(offer, app.ui.layout)), also && el('strong', {}, also)),
    button(`境目を ${offer.after} ミリ秒にする`, accept, { id: 'accept-offer' }));
}

/** New advice is scrolled clear of the bottom bar, once. */
function show(node) {
  const box = document.getElementById('offer');
  const text = node?.textContent ?? '';
  const fresh = text && box.textContent !== text;
  box.replaceChildren(...(node ? [node] : []));
  if (fresh) box.scrollIntoView({ block: 'nearest' });
}

export function showOffer(state) {
  const { app, retry } = state;
  if (retry) return show(el('p', { class: 'retry', role: 'status' }, retry));
  const offer = findOffer(state);
  if (!offer) return show(null);
  show(offer.undone ? refusal(offer, app.ui.layout) : advice(app, offer));
}
