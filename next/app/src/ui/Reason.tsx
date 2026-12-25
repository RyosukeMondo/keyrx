// A reason, with its keys drawn as keys and its rule as a link.
import { Fragment } from 'react';
import type { RuleRef } from '../backend/facts.ts';
import { addressAt, EVERY_KEYBOARD, pressed, ruleRef, type Address, type Keymap, type KeyName, type Term } from '../model/keymap.ts';
import type { Entry } from '../typing/log.ts';
import type { Filling, Said } from '../typing/why.ts';
import type { Words } from '../words/words.ts';
import type { State } from '../store/state.ts';
import { useApp, useStore, useWords } from './context.ts';
import { focusRule } from './focus.ts';

/** Whether it was known which application was in front. */
export type Front = 'known' | 'unknown';

/** The page never knows it; the service says whether it does now. */
export const frontOf = (s: State): Front => (s.source === 'record' && !s.status.appRulesOff ? 'known' : 'unknown');

type Piece = { text: string } | { key: KeyName } | { rule: string; at: Address };

const layerSet = (keymap: Keymap, layer: string, words: Words) => words.set(keymap, [{ is: 'layer', layer, on: true }]);

/** A recording does not say which keyboard it was. */
const hereText = ({ setting }: Entry, { t }: Words) => (setting.match === null ? t.why.hereUnknown : t.why.here(setting.match === EVERY_KEYBOARD ? null : setting.match));

/** The condition as it was, which is not as `term` wants it. */
function otherwise(term: Term, keymap: Keymap, words: Words, front: Front): string {
  const { why, view, apps } = words.t;
  switch (term.is) {
    case 'layer': return why.layer(layerSet(keymap, term.layer, words), !term.on);
    case 'ime': return why.ime(!term.on);
    case 'language': return why.language(term.language, !term.on);
    case 'app': {
      const names = term.apps.map(view.quote).join(view.orNamed);
      if (front === 'unknown') return apps.wasUnknown;
      return term.on ? apps.was(names) : apps.wasOne(names);
    }
    case 'device': return why.device(term.device);
  }
}

/** Micros as milliseconds; the first ten with a tenth. */
function msText(micros: number): string {
  if (micros === 0) return '0';
  return micros < 10_000 ? (Math.floor(micros / 100) / 10).toFixed(1) : String(Math.floor(micros / 1000));
}

function rulePiece(ref: RuleRef, { keymap }: Entry, words: Words): Piece {
  const [at, rule] = [addressAt(keymap, ref), ruleRef(keymap, ref)];
  return at && rule ? { rule: words.t.view.quote(words.rule(keymap, at, rule.action)), at } : { text: words.t.why.someRule };
}

function fill(it: Filling, entry: Entry, words: Words, front: Front): Piece[] {
  if ('key' in it) return [it.key === '•' ? { text: it.key } : { key: it.key }];
  if ('keys' in it) return [{ text: words.chord(it.keys) }];
  if ('chords' in it) return [{ text: it.chords.flatMap((ref) => { const rule = ruleRef(entry.keymap, ref); return rule ? [words.chord(pressed(rule))] : []; }).join(words.t.why.between) }];
  if ('ms' in it) return [{ text: msText(it.ms) }];
  if ('rule' in it) return [rulePiece(it.rule, entry, words)];
  if ('layer' in it) return [{ text: words.t.why.set(layerSet(entry.keymap, it.layer, words)) }];
  if ('here' in it) return [{ text: hereText(entry, words) }];
  const term = ruleRef(entry.keymap, it.not)?.when[it.term];
  return term ? [{ text: otherwise(term, entry.keymap, words, front) }] : [];
}

const pieces = (said: Said, entry: Entry, words: Words, front: Front): Piece[] =>
  words.t.why.said[said.say].split(/\{(\w+)\}/).flatMap((part, i): Piece[] => {
    const filling = i % 2 ? said.with[part] : undefined;
    if (filling) return fill(filling, entry, words, front);
    return part ? [{ text: part }] : [];
  });

/** The same in one line of text, for a screen reader. */
export const reasonText = (said: Said[], entry: Entry, words: Words, front: Front): string =>
  said
    .map((one) => pieces(one, entry, words, front).map((p) => ('text' in p ? p.text : 'key' in p ? words.spokenKey(p.key) : p.rule)).join(''))
    .join(words.language === 'en' ? ' ' : '');

export function Reason({ said, entry }: { said: Said[]; entry: Entry }) {
  const store = useStore();
  const words = useWords();
  const front = frontOf(useApp());
  return said.map((one, n) => (
    <Fragment key={n}>
      {n > 0 && words.language === 'en' && ' '}
      {pieces(one, entry, words, front).map((piece, i) => {
        if ('text' in piece) return <Fragment key={i}>{piece.text}</Fragment>;
        if ('key' in piece) return <b key={i}>{words.key(piece.key)}</b>;
        const { at } = piece;
        return <a key={i} href="#panel" title={words.t.tryIt.toRule} data-to-rule={at.key} onClick={(e) => { e.preventDefault(); store.lookAt(at); focusRule(); }}>{piece.rule}</a>;
      })}
    </Fragment>
  ));
}
