// Which modifiers were down when a key was sent, from the facts of the service:
// `n` is the one order of what was sent for all keys.
import type { RawCard } from '../backend/types.ts';
import type { KeyName } from '../model/keymap.ts';
import { isModifier } from '../model/keys.ts';

export function withUnder<C extends RawCard>(cards: C[]): (C & { under: KeyName[] })[] {
  const sent = cards.flatMap(({ facts }, card) => facts.flatMap((fact) => (fact.what === 'sent' ? [{ ...fact, card }] : [])));
  const down = new Set<KeyName>();
  const under = cards.map(() => new Set<KeyName>());
  for (const { key, press, card } of sent.sort((a, b) => a.n - b.n)) {
    if (!isModifier(key)) {
      if (press) down.forEach((k) => under[card]?.add(k));
    } else if (press) down.add(key);
    else down.delete(key);
  }
  return cards.map((card, i) => ({ ...card, under: [...(under[i] ?? [])] }));
}
