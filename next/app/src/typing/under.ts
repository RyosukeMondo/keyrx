// Which modifiers were down when a key was sent, from the facts of the service.
// They have times and no common order. Where many are sent in one moment, their
// order is that in which the keys were pressed and released, and a one-shot
// modifier ends after the key it was for.
import type { RawCard } from '../backend/types.ts';
import type { KeyName } from '../model/keymap.ts';
import { isModifier } from '../model/keys.ts';

interface Sent {
  at: number;
  /** When somebody pressed or released the key that led to it. */
  moved: number;
  card: number;
  key: KeyName;
  press: boolean;
  /** The end of a one-shot modifier that a key used up. */
  usedUp: boolean;
}

function sentBy(cards: RawCard[]): Sent[] {
  const all = cards.flatMap(({ facts, pressed, released }, card) =>
    facts.flatMap((fact, i): Sent[] => {
      if (fact.what !== 'sent') return [];
      const before = facts[i - 1];
      return [{ at: fact.at, moved: fact.press ? pressed : released ?? fact.at, card, key: fact.key, press: fact.press, usedUp: !fact.press && before?.what === 'unlatched' && before.why === 'used' }];
    }));
  return all.sort((a, b) => a.at - b.at || a.moved - b.moved || a.card - b.card);
}

/** A used-up modifier goes after the next key that was typed. */
function inOrder(all: Sent[]): Sent[] {
  let order: Sent[] = [];
  let late: Sent[] = [];
  for (const one of all) {
    if (one.usedUp) {
      late.push(one);
      continue;
    }
    if (late[0] && late[0].at < one.at) [order, late] = [[...order, ...late], []];
    order.push(one);
    if (one.press && !isModifier(one.key)) [order, late] = [[...order, ...late], []];
  }
  return [...order, ...late];
}

export function withUnder<C extends RawCard>(cards: C[]): (C & { under: KeyName[] })[] {
  const down = new Set<KeyName>();
  const under = cards.map(() => new Set<KeyName>());
  for (const { key, press, card } of inOrder(sentBy(cards))) {
    if (!isModifier(key)) {
      if (press) down.forEach((k) => under[card]?.add(k));
    } else if (press) down.add(key);
    else down.delete(key);
  }
  return cards.map((card, i) => ({ ...card, under: [...(under[i] ?? [])] }));
}
