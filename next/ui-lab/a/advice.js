// "You nearly had it": a limit that would have read a recent press the other
// way. Every offer is checked by judging the same typing with the new limit.
import { name } from './words.js';

const MARGIN = 80;
const ms = (us) => Math.round(us / 1000);

/** The keys pressed while `card` was down. */
const during = (cards, card) => cards.filter((o) => o !== card && o.pressed > card.pressed && o.pressed < card.released);

/** A hold that was only just too long, or a quick roll that only just missed. */
function near(cards, card, after) {
  if (card.released === null) return null;
  const held = ms(card.released - card.pressed);
  const others = during(cards, card);
  if (card.kind === 'hold' && !others.length && held - after < MARGIN) {
    return { held, want: 'tap', to: Math.min(500, Math.ceil((held + 20) / 10) * 10) };
  }
  if (card.kind === 'tap' && others.length && after - held < MARGIN) {
    const to = Math.max(80, Math.floor((held - 20) / 10) * 10);
    return to < held ? { held, want: 'hold', to, other: others[0].key } : null;
  }
  return null;
}

function sentence(found, key, layout, blocked) {
  const it = name(key, layout);
  const { held, to, want } = found;
  if (blocked && want === 'hold') return `境目を ${to}ミリ秒にすると、前に直した「軽く押した」がまた「押し続け」になります。境目はこのままにして、${name(found.other, layout)} を離すまで ${it} を押し続けてください。`;
  if (blocked) return `境目を ${to}ミリ秒にすると、前に直した「押し続け」がまた「軽く」になります。境目はこのままにして、軽く押す時は早めに離してください。`;
  if (want === 'hold') return `さっきは ${it} を ${held}ミリ秒で離したので「軽く」になりました。押し続けたつもりなら境目を下げます。ただし ${it} を ${to}ミリ秒より長く押すと、${it} は出なくなります。`;
  return `さっき ${held}ミリ秒で離した入力は「押し続け」になりました。軽く押したつもりなら境目を上げます。ただし押し続けにするには ${to}ミリ秒より長く押すことになります。`;
}

/** `judge(key, after)` returns the cards of the same typing with that limit. */
export function createAdvisor(judge) {
  // Presses that an accepted offer turned into what was meant.
  let fixed = [];
  return {
    offer(cards, key, after, layout) {
      for (let id = cards.length - 1; id >= 0; id -= 1) {
        const found = cards[id].key === key ? near(cards, cards[id], after) : null;
        if (!found) continue;
        const then = judge(key, found.to);
        if (then[id]?.kind !== found.want) continue;
        // Only fixes still in force can be undone.
        const blocked = fixed.some((f) => f.key === key && cards[f.id]?.kind === f.want && then[f.id]?.kind !== f.want);
        return { ...found, id, key, blocked, text: sentence(found, key, layout, blocked) };
      }
      return null;
    },
    accept({ id, key, want }) { fixed.push({ id, key, want }); },
    clear() { fixed = []; },
  };
}
