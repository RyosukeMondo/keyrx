// Help with a tap-hold misfire: a new limit, shown only after the engine
// confirms it judges the same typing the other way.
import { el, button } from './dom.js';
import { ruleAt } from './store.js';

const NEAR_HOLD = 100; // ms past the limit: probably meant as a tap
const NEAR_TAP = 40; // ms before the limit: maybe meant as a hold

/** A new limit that would have judged this press the other way, if close. */
function proposal(card, action) {
  const took = (card.released - card.pressed) / 1000;
  const byTime = card.because.startsWith('押し続けた扱い: 境目');
  if (card.kind === 'hold' && byTime && took < action.after + NEAR_HOLD) return { took, after: Math.ceil((took + 20) / 10) * 10, want: 'tap' };
  if (card.kind === 'tap' && action.after - took <= NEAR_TAP) return { took, after: Math.floor((took - 20) / 10) * 10, want: 'hold' };
  return null;
}

/** `first` is the index of the first card judged by this configuration. */
function findOffer({ typing, cards, first, lines, config }) {
  const index = cards.findLastIndex((c, i) => i >= first && (c.kind === 'tap' || c.kind === 'hold'));
  const card = cards[index];
  const at = card && card.released !== null && index >= cards.length - 2 && lines.get(card.line);
  const action = at && ruleAt(config, at);
  const offer = action?.after && proposal(card, action);
  if (!offer || offer.after < 50) return null;
  const next = structuredClone(config);
  next.base[at.key].after = offer.after;
  return typing.compare(next)[index]?.kind === offer.want ? { ...offer, at, action } : null;
}

export function showOffer(state) {
  const { app } = state;
  const offer = findOffer(state);
  const box = document.getElementById('offer');
  if (!offer) return box.replaceChildren();
  const meant = offer.want === 'tap' ? '軽く押した' : '押し続けた';
  const accept = () => {
    app.ui.after = offer.after;
    app.store.set(offer.at, { ...offer.action, after: offer.after });
    app.render();
  };
  box.replaceChildren(el('div', { class: 'offer' },
    el('p', {}, `${meant}つもりでしたか？（押していた時間 ${Math.round(offer.took)}ミリ秒）境目を ${offer.action.after} → ${offer.after} ミリ秒にすると、今の入力は「${meant}」になります。`),
    button(`境目を ${offer.after} ミリ秒にする`, accept, { id: 'accept-offer' })));
}
