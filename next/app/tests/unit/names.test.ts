// What a hand or more rules of a file are called, and the keys of the picture
// for a screen reader.
import { beforeAll, describe, expect, it } from 'vitest';
import type { EditChange } from '../../src/backend/changes.ts';
import { changeText, thereText } from '../../src/ui/change-text.ts';
import { createWords } from '../../src/words/words.ts';
import { engineFromDisk } from './engine.ts';

beforeAll(engineFromDisk);

describe.each<['ja' | 'en', string[], string, string[]]>([
  ['ja', ['F を打つ手: 左', 'F を打つ手は、ふつうどおり'], 'ほかのルールが 2個ある', ['コロン', 'アットマーク']],
  ['en', ['F: left hand', 'F: the usual hand'], '2 more rules', ['colon', 'at sign']],
])('in %s', (language, hands, more, keys) => {
  const words = createWords(language, 'jis');
  const hand: EditChange = { what: 'hand', match: '*', key: 'F', was: null, now: 'left' };
  it('a hand, now and before', () => {
    expect([changeText(words, { keyboards: [] }, hand, true), changeText(words, { keyboards: [] }, hand, false)]).toEqual(hands);
    expect(thereText(words, { keyboards: [] }, hand, { hand: 'left' })).toBe(hands[0]);
  });
  it('rules that nobody here knew of', () => {
    expect(thereText(words, { keyboards: [] }, { what: 'keyboard', match: 'x', was: { before: null }, now: null }, { more_rules: 2 })).toBe(more);
  });
  it('the keys as they are printed on a JIS keyboard, not on a US one', () => {
    expect([words.spokenKey('Quote'), words.spokenKey('LeftBracket')]).toEqual(keys);
    expect(createWords(language, 'us').spokenKey('Quote')).not.toBe(keys[0]);
  });
});
