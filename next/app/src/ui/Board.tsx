// The editor adds pending changes and live key feedback to the shared picture.
import type { MouseEvent } from 'react';
import { sameAction, type KeyName } from '../model/keymap.ts';
import type { Cap } from '../model/keys.ts';
import { compareRunning } from '../store/inforce.ts';
import { actionAt, canEdit, chosenKeys, draftOf } from '../store/state.ts';
import { Picture, legend, type Legend } from './Picture.tsx';
import { useApp, useStore, useWords } from './context.ts';
import { byKeyboard, EAR, focusField, focusOn } from './focus.ts';

export function Board() {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const compare = compareRunning(s);

  function pending(cap: Cap & { key: KeyName }, shown: Legend) {
    const runs = compare.action(cap.key);
    if (runs && !sameAction(runs.action, actionAt(s, cap.key))) {
      const main = (runs.action && legend(runs.action, words).main) || cap.print;
      return main === shown.main ? words.t.board.notYet : words.t.board.runs(main);
    }
    return compare.chordsWait(cap.key) ? words.t.board.notYet : null;
  }

  function pick(event: MouseEvent, key: KeyName) {
    const gathers = s.gathering !== null;
    store.pick(key);
    if (gathers && byKeyboard(event)) return;
    if (byKeyboard(event)) focusOn(canEdit(s) ? '#panel [data-first]' : '#panel h2');
    else focusField(EAR);
  }

  return (
    <Picture id="board" words={words} keymap={draftOf(s)} match={s.match} when={s.when} selected={chosenKeys(s)}
      lit={s.lit} down={s.down} onPick={pick} pending={pending} />
  );
}
