// The keyboard as the screen's one object: each cap says what it does now.
import type { KeyboardEvent, MouseEvent } from 'react';
import { useState } from 'react';
import { chordsOf, pressed, ruleAt, switchers, type Action, type Keymap, type KeyName, type Term } from '../model/keymap.ts';
import { LAYOUTS, neighbour, placeOf, type Cap } from '../model/keys.ts';
import { named, type Words } from '../words/words.ts';

export interface Legend {
  main: string;
  front?: string;
}

export function legend(action: Action, words: Words): Legend {
  const { t } = words;
  switch (action.do) {
    case 'keys': return { main: words.chord(action.keys) };
    case 'unshifted': return { main: words.chord(action.keys), front: t.board.unshifted };
    case 'type': return { main: action.keys.map(words.key).join(' '), front: t.board.type };
    case 'layer': return { main: '', front: t.board.set };
    case 'toggle': return { main: '', front: t.board.toggle };
    case 'once': return { main: '', front: t.board.once(words.chord([action.modifier]).replace(/^[左右]|^(left|right) /, '')) };
    case 'tap_hold': {
      const front = 'key' in action.hold ? (t.shortModifier[action.hold.key] ?? words.key(action.hold.key)) : t.board.set;
      return { main: action.tap.length ? words.chord(action.tap) : '—', front };
    }
  }
}

interface KeyLook {
  className: string;
  says: string;
  shown: Legend;
  was: string | null;
  /** The other keys of its chords, in short. */
  chord: string | null;
}

interface PictureProps {
  id: string;
  words: Words;
  keymap: Keymap;
  match: string;
  when: Term[];
  selected: KeyName[];
  onPick: (event: MouseEvent, key: KeyName) => void;
  lit?: KeyName[];
  down?: KeyName[];
  pending?: (cap: Cap & { key: KeyName }, shown: Legend) => string | null;
}

function lookOf(cap: Cap & { key: KeyName }, props: PictureProps, holders: KeyName[]): KeyLook {
  const { words, keymap, match, when, selected, lit, down, pending } = props;
  const { t } = words;
  const { key } = cap;
  const at = (under: Term[]) => ruleAt(keymap, { match, key, with: [], when: under })?.action ?? null;
  const here = at(when);
  const usual = when.length ? at([]) : null;
  const owner = !here && holders.includes(key);
  const action = here ?? (owner ? null : usual);
  const shown = action ? legend(action, words) : { main: cap.print };
  if (owner) shown.front = t.board.onlyNow;
  const same = when.length > 0 && !here && !owner;
  const chords = chordsOf(keymap, match, when, key);
  if (when.length) chords.push(...chordsOf(keymap, match, [], key));
  const others = chords[0] ? pressed(chords[0]).filter((k) => k !== key).map(words.key) : [];
  const chord = chords.length > 1 ? `${t.chords.mark} ${chords.length}` : others.length ? `+${others.join('+')}` : null;
  const says = here || !same ? words.rule(keymap, { key, with: [], when: [] }, here) : `${words.spokenKey(key)}: ${t.board.sameAsUsual}`;
  const main = shown.main || cap.print;
  const notYet = pending?.(cap, { main }) ?? null;
  const className = [
    'cap', here && 'changed', same && 'same', owner && 'owner', selected.includes(key) && 'selected', lit?.includes(key) && 'lit', notYet && 'pending', down?.includes(key) && 'down',
    main.length > 4 * cap.width && 'long', main.length > 8 * cap.width && 'longer',
  ];
  const was = notYet ?? (action && main !== cap.print ? t.board.was(cap.print) : null);
  const sentence = [
    owner ? `${words.spokenKey(key)}: ${t.board.holdThis}` : says,
    ...chords.map((c) => words.rule(keymap, { ...c, when: [] }, c.action)),
  ].join(' / ');
  return {
    className: className.filter(Boolean).join(' '),
    says: named([was, main, shown.front, chord].filter(Boolean).join(' '), sentence),
    shown: { ...shown, main },
    was,
    chord,
  };
}

const WAYS: Record<string, 'Left' | 'Right' | 'Up' | 'Down'> = { ArrowLeft: 'Left', ArrowRight: 'Right', ArrowUp: 'Up', ArrowDown: 'Down' };

export function Picture(props: PictureProps) {
  const { id, words, keymap, when, selected, onPick } = props;
  const { layout } = words;
  const holders = when.flatMap((term) => (term.is === 'layer' && term.on ? switchers(keymap, term.layer).flatMap(pressed) : []));
  const [at, setAt] = useState<KeyName>('CapsLock');
  // One stop for Tab; the arrow keys go from key to key.
  const stop = placeOf(layout, at) ? at : 'Escape';

  function move(event: KeyboardEvent, key: KeyName) {
    const way = WAYS[event.key];
    if (!way) return;
    event.preventDefault();
    const next = neighbour(layout, key, way);
    setAt(next);
    document.querySelector<HTMLElement>(`#${id} [data-key="${next}"]`)?.focus();
  }

  return (
    <>
      <p className="slide hint">{words.t.board.slide}</p>
      <div className="plate">
        <div id={id} className="keyboard-picture" role="group" aria-label={words.t.board.label}>
          {LAYOUTS[layout].map((row, i) => (
            <div className="row" key={i}>
              {row.map((cap, j) => {
                const { key } = cap;
                if (key === null) return <span key={j} className="gap" style={{ '--w': cap.width }} />;
                const { className, says, shown, was, chord } = lookOf({ ...cap, key }, props, holders);
                return (
                  <button key={key} type="button" className={className} style={{ '--w': cap.width }} data-key={key} aria-label={says}
                    aria-pressed={selected.includes(key)} tabIndex={key === stop ? 0 : -1} onClick={(e) => { setAt(key); onPick(e, key); }} onKeyDown={(e) => move(e, key)}>
                    {was && <span className="was">{was}</span>}{' '}
                    <span className="legend">{shown.main}</span>{' '}
                    {shown.front && <span className="front">{shown.front}</span>}{' '}
                    {chord && <span className="chord">{chord}</span>}
                  </button>
                );
              })}
            </div>
          ))}
        </div>
      </div>
    </>
  );
}
