// The keyboard as the screen's one object: each cap says what it does now.
import type { KeyboardEvent, MouseEvent } from 'react';
import { useState } from 'react';
import { chordsOf, pressed, sameAction, switchers, type Action, type Keymap, type KeyName, type Term } from '../model/keymap.ts';
import { LAYOUTS, neighbour, placeOf, type Cap } from '../model/keys.ts';
import { chordsWait, runningAction } from '../store/inforce.ts';
import { actionAt, canEdit, chosenKeys, draftOf, type State } from '../store/state.ts';
import { named, type Words } from '../words/words.ts';
import { useApp, useStore, useWords } from './context.ts';
import { byKeyboard, EAR, focusField, focusOn } from './focus.ts';

interface Legend {
  main: string;
  front?: string;
}

function legend(action: Action, words: Words): Legend {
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

/** The keys that hold the conditions on screen: they are down meanwhile. */
function holders(keymap: Keymap, s: State): KeyName[] {
  return s.when.flatMap((term) => (term.is === 'layer' && term.on ? switchers(keymap, term.layer).flatMap(pressed) : []));
}

/** What the key does on the keyboard now, if that is not what the picture says. */
function runningOf(cap: Cap & { key: KeyName }, now: Legend, s: State, words: Words): string | null {
  const runs = runningAction(s, cap.key);
  if (!runs) return null;
  const { action } = runs;
  if (sameAction(action, actionAt(s, cap.key))) return null;
  const main = (action && legend(action, words).main) || cap.print;
  return main === now.main ? words.t.board.notYet : words.t.board.runs(main);
}

/** The chords of a key under these conditions, and those that always work. */
function chordsAt(s: State, key: KeyName) {
  const under = (when: Term[]) => chordsOf(draftOf(s), s.match, when, key);
  return s.when.length ? [...under(s.when), ...under([])] : under([]);
}

function lookOf(cap: Cap & { key: KeyName }, s: State, words: Words): KeyLook {
  const { t } = words;
  const { key } = cap;
  const keymap = draftOf(s);
  const here = actionAt(s, key);
  const usual = s.when.length ? actionAt(s, key, []) : null;
  const owner = !here && holders(keymap, s).includes(key);
  const action = here ?? (owner ? null : usual);
  const shown = action ? legend(action, words) : { main: cap.print };
  if (owner) shown.front = t.board.onlyNow;
  const same = s.when.length > 0 && !here && !owner;
  const chords = chordsAt(s, key);
  const others = chords[0] ? pressed(chords[0]).filter((k) => k !== key).map(words.key) : [];
  const chord = chords.length > 1 ? `${t.chords.mark} ${chords.length}` : others.length ? `+${others.join('+')}` : null;
  const says = here || !same ? words.rule(keymap, { key, with: [], when: [] }, here) : `${words.spokenKey(key)}: ${t.board.sameAsUsual}`;
  const main = shown.main || cap.print;
  const notYet = runningOf(cap, { main }, s, words) ?? (chordsWait(s, key) ? t.board.notYet : null);
  const className = [
    'cap', here && 'changed', same && 'same', owner && 'owner', chosenKeys(s).includes(key) && 'selected', s.lit.includes(key) && 'lit', notYet && 'pending', s.down.includes(key) && 'down',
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

export function Board() {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { layout } = s.prefs;
  const [at, setAt] = useState<KeyName>('CapsLock');
  // One stop for Tab; the arrow keys go from key to key.
  const stop = placeOf(layout, at) ? at : 'Escape';

  function pick(event: MouseEvent, key: KeyName) {
    setAt(key);
    const gathers = s.gathering !== null;
    store.pick(key);
    if (gathers && byKeyboard(event)) return;
    if (byKeyboard(event)) focusOn(canEdit(s) ? '#panel [data-first]' : '#panel h2');
    else focusField(EAR);
  }

  function move(event: KeyboardEvent, key: KeyName) {
    const way = WAYS[event.key];
    if (!way) return;
    event.preventDefault();
    const next = neighbour(layout, key, way);
    setAt(next);
    document.querySelector<HTMLElement>(`#board [data-key="${next}"]`)?.focus();
  }

  return (
    <>
      <p className="slide hint">{words.t.board.slide}</p>
      <div className="plate">
        <div id="board" role="group" aria-label={words.t.board.label}>
          {LAYOUTS[layout].map((row, i) => (
            <div className="row" key={i}>
              {row.map((cap, j) => {
                const { key } = cap;
                if (key === null) return <span key={j} className="gap" style={{ '--w': cap.width }} />;
                const { className, says, shown, was, chord } = lookOf({ ...cap, key }, s, words);
                return (
                  <button key={key} type="button" className={className} style={{ '--w': cap.width }} data-key={key} aria-label={says}
                    aria-pressed={chosenKeys(s).includes(key)} tabIndex={key === stop ? 0 : -1} onClick={(e) => pick(e, key)} onKeyDown={(e) => move(e, key)}>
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
