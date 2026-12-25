// Every sentence of an explanation against the table of `next/journal`, which
// was written by somebody else: the names, the blanks and the words. What the
// screen says otherwise is here, with the reason.
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { enWhy } from '../../src/words/en-why.ts';
import { jaWhy } from '../../src/words/ja-why.ts';

const table = readFileSync(new URL('../../../journal/tests/truth/table.rs', import.meta.url), 'utf8').split('];')[0] ?? '';
const rows = [...table.matchAll(/\(\s*"(\w+)",\s*"((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)",?\s*\)/g)].map(([, name = '', en = '', ja = '']) => ({ name, en, ja }));

/** A screen has no layers with names, but the keys that switch them. */
const OWN = {
  ja: { layer_on: '{layer}に切り替わった。', layer_off: '{layer}が終わった。', layer_stays: '{layer}のまま。ほかの操作でもオンになっている。' },
  en: { layer_on: '{layer} came on.', layer_off: '{layer} ended.', layer_stays: '{layer} stays on: something else keeps it on.' },
};
/** One word for a rule, the keyboard by its name, and conditions that say
 * "was" themselves. */
const WORDS = {
  ja: [['規則', 'ルール'], ['レイヤーは切り替わり', '割り当ては切り替わり'], ['このキーボードでは', '{here}では'], ['{but}だったため', '{but}ため']],
  en: [['switch the layer on', 'switch the keys'], ['on this keyboard', '{here}']],
};

describe('the sentences of the screen', () => {
  it.each([['ja', jaWhy], ['en', enWhy]] as const)('are those of the engine, in %s', (language, why) => {
    const own: Record<string, string> = OWN[language];
    const words = (text: string) => WORDS[language].reduce((all, [from = '', to = '']) => all.replaceAll(from, to), text);
    expect(rows.length).toBeGreaterThan(50);
    const theirs = Object.fromEntries(rows.map((row) => [row.name, own[row.name] ?? words(row[language])]));
    // The table is of recordings in which every key is named, and of one set of
    // rules: the service adds that others came (`service-words.test.ts`).
    const { hidden, never_rules, rules_changed, ...said } = why.said;
    expect([hidden, never_rules, rules_changed]).not.toContain('');
    expect(said).toEqual(theirs);
  });
});
