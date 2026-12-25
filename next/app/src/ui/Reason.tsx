// A reason of the engine, with its keys drawn as keys and its rule as a link.
import { Fragment } from 'react';
import { EVERY_KEYBOARD, ruleAt, type Keymap } from '../model/keymap.ts';
import { allKeyNames } from '../backend/engine.ts';
import type { Entry } from '../typing/log.ts';
import { reasonParts, type ReasonPart } from '../words/reason.ts';
import type { Words } from '../words/words.ts';
import { useStore, useWords } from './context.ts';
import { focusRule } from './focus.ts';

let names: Set<string> | null = null;
const isKey = (name: string) => (names ??= new Set(allKeyNames())).has(name);

const layerText = (part: Extract<ReasonPart, { layer: string }>, keymap: Keymap, words: Words) =>
  words.t.why[part.state](words.set(keymap, [{ is: 'layer', layer: part.layer, on: true }]));

/** A recording does not say which keyboard it was: then the text stays. */
const hereText = ({ setting }: Entry, { t }: Words) => (setting.match === null ? t.why.hereUnknown : t.why.here(setting.match === EVERY_KEYBOARD ? null : setting.match));

const quoted = (text: string, words: Words) => (words.language === 'ja' ? `「${text}」` : `“${text}”`);

function ruleText(line: number, entry: Entry, words: Words): string | null {
  const at = entry.rules[line];
  const rule = at && ruleAt(entry.keymap, at);
  return at && rule ? quoted(words.rule(entry.keymap, at, rule.action), words) : null;
}

/** The rule is not known for sure: its line is all there is to say. */
function ruleOrLine(line: number, entry: Entry, words: Words): string {
  return ruleText(line, entry, words) ?? words.t.tryIt.ruleInLine(line);
}

/** The same in one line of text, for a screen reader. */
export const reasonText = (text: string, entry: Entry, words: Words): string =>
  reasonParts(text, isKey)
    .map((part) => {
      if ('text' in part) return part.text;
      if ('key' in part) return words.spokenKey(part.key);
      if ('here' in part) return hereText(entry, words);
      return 'rule' in part ? ruleOrLine(part.rule, entry, words) : layerText(part, entry.keymap, words);
    })
    .join('');

export function Reason({ text, entry }: { text: string; entry: Entry }) {
  const store = useStore();
  const words = useWords();
  return reasonParts(text, isKey).map((part, i) => {
    if ('text' in part) return <Fragment key={i}>{part.text}</Fragment>;
    if ('key' in part) return <b key={i}>{words.key(part.key)}</b>;
    if ('here' in part) return <Fragment key={i}>{hereText(entry, words)}</Fragment>;
    if ('layer' in part) return <Fragment key={i}>{layerText(part, entry.keymap, words)}</Fragment>;
    const at = entry.rules[part.rule];
    const said = ruleText(part.rule, entry, words);
    if (!at || said === null) return <Fragment key={i}>{ruleOrLine(part.rule, entry, words)}</Fragment>;
    return (
      <a key={i} href="#panel" title={words.t.tryIt.toRule} data-to-rule={at.key} onClick={(e) => { e.preventDefault(); store.lookAt(at); focusRule(at); }}>{said}</a>
    );
  });
}
