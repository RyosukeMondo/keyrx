// "You nearly had it": a limit that would have read a recent press the other
// way. Every offer is checked by judging the same typing with the new limit.
import type { Card } from '../backend/types.ts';
import type { KeyName } from '../model/keymap.ts';

export const SHORTEST = 80;
export const LONGEST = 500;
const MARGIN = 80;

const ms = (micros: number) => Math.round(micros / 1000);

interface Found {
  held: number;
  to: number;
  want: 'tap' | 'hold';
  other: KeyName | null;
}

export interface Offer extends Found {
  id: number;
  key: KeyName;
  /** It would undo what an earlier offer mended. */
  blocked: boolean;
}

/** A hold that was only just too long, or a quick roll that only just missed. */
function near(cards: Card[], card: Card, after: number): Found | null {
  if (card.released === null) return null;
  const { pressed, released } = card;
  const held = ms(released - pressed);
  const others = cards.filter((o) => o !== card && o.pressed > pressed && o.pressed < released);
  if (card.kind === 'hold' && !others.length && held - after < MARGIN) {
    return { held, want: 'tap', to: Math.min(LONGEST, Math.ceil((held + 20) / 10) * 10), other: null };
  }
  if (card.kind === 'tap' && others.length && after - held < MARGIN) {
    const to = Math.max(SHORTEST, Math.floor((held - 20) / 10) * 10);
    return to < held ? { held, want: 'hold', to, other: others[0]?.key ?? null } : null;
  }
  return null;
}

export interface Advisor {
  offer: (cards: Card[], key: KeyName, after: number, judge: (after: number) => Card[]) => Offer | null;
  accept: (offer: Offer) => void;
  clear: () => void;
}

export function createAdvisor(): Advisor {
  // Presses that an accepted offer turned into what was meant.
  let fixed: { id: number; key: KeyName; want: 'tap' | 'hold' }[] = [];
  return {
    offer(cards, key, after, judge) {
      for (let id = cards.length - 1; id >= Math.max(0, cards.length - 12); id -= 1) {
        const card = cards[id];
        const found = card?.key === key ? near(cards, card, after) : null;
        if (!found) continue;
        const then = judge(found.to);
        if (then[id]?.kind !== found.want) continue;
        const undoes = (f: (typeof fixed)[number]) => f.key === key && cards[f.id]?.kind === f.want && then[f.id]?.kind !== f.want;
        return { ...found, id, key, blocked: fixed.some(undoes) };
      }
      return null;
    },
    accept: ({ id, key, want }) => void fixed.push({ id, key, want }),
    clear: () => {
      fixed = [];
    },
  };
}
