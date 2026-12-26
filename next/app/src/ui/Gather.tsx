// Which keys are pressed together: chosen with real keys or on the picture.
import type { MouseEvent } from 'react';
import { ruleAt } from '../model/keymap.ts';
import { gatheredAt } from '../store/chord-edit.ts';
import { draftOf } from '../store/state.ts';
import { named } from '../words/words.ts';
import { useApp, useStore, useWords } from './context.ts';
import { byKeyboard, EAR, focusField, focusOn } from './focus.ts';

/** With the mouse the next thing is a real key; else the focus stays near. */
export const goOn = (event: MouseEvent, selector: string): void => (byKeyboard(event) ? focusOn(selector) : focusField(EAR));

/** The way to a rule for several keys. */
export function ToGather({ text }: { text: string }) {
  const store = useStore();
  return <button type="button" className="wide" data-gather onClick={(e) => { store.gather(true); goOn(e, '#panel h2'); }}>{text}</button>;
}

export function Gather() {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { t } = words;
  const keys = s.gathering ?? [];
  const at = gatheredAt(s);
  // Its own keys are no other rule.
  const exists = at !== null && ruleAt(draftOf(s), at) !== undefined;
  const back = s.selected === null ? '#panel h2' : '#panel [data-first]';
  return (
    <>
      {s.when.length > 0 && <p className="where">{words.set(draftOf(s), s.when)}</p>}
      <h2 tabIndex={-1}>{t.chords.gather}</h2>
      <p className="hint">{t.chords.lead}</p>
      <ul className="chips gathered" aria-label={t.chords.chosen}>
        {keys.map((key) => (
          <li key={key}>
            <button type="button" className="chip" data-mate={key} aria-label={named(words.key(key), t.chords.leave(words.spokenKey(key)))} onClick={() => { store.pick(key); focusOn('#panel h2'); }}>
              {words.key(key)} <span aria-hidden="true">×</span>
            </button>
          </li>
        ))}
      </ul>
      {keys.length < 2 && <p className="hint">{t.chords.tooFew}</p>}
      {exists && <p className="hint">{t.chords.exists(words.chord(keys))}</p>}
      <p className="ways">
        <button type="button" className="main" data-gathered disabled={at === null} onClick={(e) => { store.gathered(); goOn(e, back); }}>{exists ? t.chords.openIt : t.chords.decide}</button>
        <button type="button" data-ungather onClick={() => { store.gather(false); focusOn('#panel h2'); }}>{t.cancel}</button>
      </p>
    </>
  );
}
