// "Keep this?" It lies over the field for choosing, which rests meanwhile, so
// that nothing on the screen moves: the point is to go on typing.
import { useEffect, type KeyboardEvent } from 'react';
import { works } from '../store/state.ts';
import { useApp, useStore, useWords } from './context.ts';
import { focusOn } from './focus.ts';

/** Seconds at which a screen reader is told. */
const TELL = [15, 10, 5];

/** The focus is on nothing, or on a button that this question takes away. */
const isLost = (): boolean => {
  const { activeElement } = document;
  return activeElement === null || activeElement === document.body || ['apply', 'keep', 'back'].includes(activeElement.id);
};

/** An Enter that is still held from the button before is no answer. */
const newPress = (event: KeyboardEvent) => { if (event.repeat) event.preventDefault(); };

export function Trial() {
  const s = useApp();
  const { status, busy } = s;
  const store = useStore();
  const { t } = useWords();
  const { trialLeft } = status;
  const asks = trialLeft !== null && !busy;
  // Whoever applied with the keyboard finds the answer at once, and what holds
  // when it is answered; whoever types into the field goes on there.
  useEffect(() => {
    if (asks) {
      if (isLost()) focusOn('#keep');
      return () => { if (isLost()) focusOn('#running'); };
    }
    return undefined;
  }, [asks]);
  // While this window decides by itself, there is no question.
  if (trialLeft === null || busy) return null;
  const left = Math.ceil(trialLeft);
  // The seconds go on in a pause, too, but nothing is tried then.
  const title = works(s) ? t.trial.title : t.trial.titleStopped;
  const back = (s.trial?.before ?? s.before)?.stopped ? t.trial.leftStopped : t.trial.left;
  return (
    <section className="trial" aria-label={title}>
      <p><strong>{title}</strong></p>
      <p className="left" aria-hidden="true">{back(left)}</p>
      <button type="button" id="keep" className="main" onKeyDown={newPress} onClick={() => void store.keep()}>{t.trial.keep}</button>
      <button type="button" id="back" onKeyDown={newPress} onClick={() => void store.back()}>{t.trial.back}</button>
      <p className="sr" role="status" aria-atomic="false"><span>{title} </span>{TELL.includes(left) && <span>{back(left)}</span>}</p>
    </section>
  );
}
