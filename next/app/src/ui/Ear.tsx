// The field above the picture: a real key chooses the key to change, and then
// what it should give.
import { useRef } from 'react';
import type { KeyName } from '../model/keymap.ts';
import { isModifier, keyFromCode } from '../model/keys.ts';
import { canEdit, draftOf, type State } from '../store/state.ts';
import type { Words } from '../words/words.ts';
import { useApp, useStore, useWords } from './context.ts';
import { Either } from './Either.tsx';
import { EAR, focusField, PAD } from './focus.ts';
import { useKeys } from './useKeys.ts';

function question(s: State, words: Words): string {
  const { ear } = words.t;
  if (!canEdit(s)) return ear.readOnly;
  if (s.gathering) return ear.askTogether;
  if (s.selected === null || !s.editing?.slot) {
    if (s.selected !== null) return ear.askPickOther;
    return s.when.length ? ear.askPickIn(words.phrase(draftOf(s), s.when)) : ear.askPick;
  }
  const key = words.chord([s.selected, ...s.mates]);
  switch (s.editing.slot) {
    case 'out': return s.editing.kind === 'swap' ? ear.askOut(key) : ear.askShortcut;
    case 'tap': return ear.askTap(key);
    case 'hold': return ear.askHold(key);
    case 'list': return ear.askList;
    case 'modifier': return ear.askModifier;
    default: return ear.askPickOther;
  }
}

export function Ear() {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { t } = words;
  const held = useRef(new Set<KeyName>());
  /** A modifier alone counts when it is let go: it may begin Shift+Tab. */
  const alone = useRef<KeyName | null>(null);

  function hear(key: KeyName, modifiers: KeyName[]) {
    const before = store.get();
    store.hear(key, modifiers);
    const after = store.get();
    if (before.docs === after.docs || after.editing?.slot) return;
    // In a set of keys one goes on with the next key; otherwise one tries it.
    if (after.when.length) store.unselect();
    else focusField(PAD);
  }

  const field = useKeys(
    'ear',
    (code, press) => {
      const key = keyFromCode(code, s.prefs.layout);
      if (!key) return;
      if (isModifier(key)) {
        if (press) held.current.add(key);
        else held.current.delete(key);
        if (!press && alone.current === key) hear(key, []);
        alone.current = press ? key : null;
      } else if (press) {
        alone.current = null;
        hear(key, [...held.current]);
      }
    },
    () => {
      held.current.clear();
      alone.current = null;
    },
  );
  const deciding = !s.gathering && s.selected !== null && s.editing?.slot != null;
  const asks = question(s, words);
  return (
    <div id={EAR} className="field ear" role="application" aria-label={asks} aria-describedby="ear-hint" data-on={field.listening} {...field.props}>
      <strong>{deciding ? t.ear.decide : t.ear.pick}</strong>
      <span className="ask"><Either one={field.listening} yes={asks} no={t.ear.idle} /></span>
      <small id="ear-hint"><Either one={field.listening} yes={t.ear.on} no={t.ear.off} /></small>
    </div>
  );
}
